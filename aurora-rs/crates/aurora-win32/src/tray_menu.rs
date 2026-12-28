use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aurora_core::{BackgroundTrayApp, TrayAppMenuSnapshot, TrayMenuItem, TrayMenuSource};
use parking_lot::Mutex;
use windows::core::VARIANT;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationTogglePattern, TreeScope_Children, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_MenuControlTypeId,
    UIA_MenuItemControlTypeId, UIA_SeparatorControlTypeId, UIA_TogglePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, VK_ESCAPE, VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetMenuItemCount, GetMenuItemInfoW, GetMenuItemRect, GetMenuStringW, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, PostMessageW, SendMessageTimeoutW,
    SetCursorPos, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HMENU,
    MENUITEMINFOW, MFS_CHECKED, MFS_DEFAULT, MFS_DISABLED, MFS_GRAYED, MFT_RADIOCHECK,
    MFT_SEPARATOR, MF_BYPOSITION, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU,
    SMTO_ABORTIFHUNG, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    WM_CANCELMODE, WM_CONTEXTMENU, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_RBUTTONUP, WS_EX_TRANSPARENT,
};
#[cfg(test)]
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, SetMenuItemInfoW, MF_POPUP, MF_SEPARATOR, MF_STRING,
};

use crate::privacy_and_metrics::extract_exe_stem;
use crate::tray_proxy::{find_live_tray_icon_for_app, LiveTrayIcon};
use crate::windows_catalog::query_process_image;

const MN_GETHMENU: u32 = 0x01E1;
const MN_SELECTITEM: u32 = 0x01E5;
const NIN_SELECT: u32 = 0x0400;
const MAX_MENU_DEPTH: usize = 3;
const MAX_ITEMS_PER_LEVEL: usize = 64;
const MAX_MENU_STRING_CHARS: usize = 512;
const POPUP_WAIT_TIMEOUT: Duration = Duration::from_millis(350);
const POPUP_POLL_INTERVAL: Duration = Duration::from_millis(3);

static TRAY_PROBE_ACTIVE: AtomicBool = AtomicBool::new(false);
static TRAY_PROBE_MUTEX: Mutex<()> = Mutex::new(());
static LAST_TRAY_PROBE_DIAG: Mutex<String> = Mutex::new(String::new());

fn set_probe_diag(diag: impl Into<String>) {
    *LAST_TRAY_PROBE_DIAG.lock() = diag.into();
}

/// Returns a short diagnostic string describing the outcome/stage of the most recent
/// tray menu probe or execution (e.g. `ok:native_hmenu:8`, `ok:native_uia:4`,
/// `ok:native_opened`, `proxy_no_icon`, `foreign_popup:<stem>`, `popup_timeout`, `hmenu_empty`).
pub fn last_tray_probe_diag() -> String {
    LAST_TRAY_PROBE_DIAG.lock().clone()
}

/// Returns `true` while Aurora is actively probing or executing a native Windows system tray menu.
/// Callers in `aurora-app` use this to pause `ExternalClick` and `Deactivated` auto-close during
/// the brief direct-callback capture window.
pub fn is_tray_probe_active() -> bool {
    TRAY_PROBE_ACTIVE.load(Ordering::Acquire)
}

struct ProbeGuard;

impl ProbeGuard {
    fn new() -> Self {
        TRAY_PROBE_ACTIVE.store(true, Ordering::Release);
        Self
    }
}

impl Drop for ProbeGuard {
    fn drop(&mut self) {
        TRAY_PROBE_ACTIVE.store(false, Ordering::Release);
    }
}

struct ComGuard(bool);

impl ComGuard {
    unsafe fn init_sta() -> Self {
        // SAFETY: Initializes COM STA on the calling thread; `Drop` calls `CoUninitialize` only
        // when `CoInitializeEx` succeeded (`S_OK` / `S_FALSE`).
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balanced with the successful `CoInitializeEx` on this exact thread.
            unsafe { CoUninitialize() };
        }
    }
}

struct CursorGuard(Option<POINT>);

impl CursorGuard {
    fn save() -> Self {
        let mut pt = POINT::default();
        // SAFETY: `pt` is a stack-allocated `POINT` out-parameter for `GetCursorPos`.
        let saved = unsafe { GetCursorPos(&mut pt).is_ok() }.then_some(pt);
        Self(saved)
    }

    fn with_fallback(preferred: Option<POINT>) -> Self {
        if preferred.is_some() {
            Self(preferred)
        } else {
            Self::save()
        }
    }

    fn restore_now(&mut self) {
        if let Some(pt) = self.0.take() {
            // SAFETY: Restores the cursor to the coordinates saved before synthetic menu interaction.
            unsafe {
                let _ = SetCursorPos(pt.x, pt.y);
            }
        }
    }
}

impl Drop for CursorGuard {
    fn drop(&mut self) {
        self.restore_now();
    }
}

struct OwnWindowsClickThroughGuard {
    saved: Vec<(HWND, isize)>,
}

unsafe extern "system" fn collect_own_visible_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to stack-owned `Vec<(HWND, isize)>` in `activate()` for the
    // synchronous duration of `EnumWindows`.
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                let out = &mut *(lparam.0 as *mut Vec<(HWND, isize)>);
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                if (ex & (WS_EX_TRANSPARENT.0 as isize)) == 0 {
                    out.push((hwnd, ex));
                }
            }
        }
    }
    BOOL(1)
}

impl OwnWindowsClickThroughGuard {
    fn activate() -> Self {
        let mut saved: Vec<(HWND, isize)> = Vec::new();
        // SAFETY: Enumerates Aurora's own visible windows into stack `saved` and temporarily sets
        // `WS_EX_TRANSPARENT`, restored deterministically by `restore_now`/`Drop`.
        unsafe {
            let _ = EnumWindows(
                Some(collect_own_visible_windows_proc),
                LPARAM(&mut saved as *mut _ as isize),
            );
            for &(hwnd, ex) in &saved {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_TRANSPARENT.0 as isize));
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
        }
        Self { saved }
    }

    fn restore_now(&mut self) {
        if self.saved.is_empty() {
            return;
        }
        let items = std::mem::take(&mut self.saved);
        // SAFETY: Validates each saved Aurora `HWND` via `IsWindow` before restoring `GWL_EXSTYLE`.
        unsafe {
            for (hwnd, ex) in items {
                if IsWindow(hwnd).as_bool() {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                    );
                }
            }
        }
    }
}

impl Drop for OwnWindowsClickThroughGuard {
    fn drop(&mut self) {
        self.restore_now();
    }
}

#[inline]
fn make_wparam_pt(pt: POINT) -> WPARAM {
    let x = (pt.x as i16 as u16) as usize;
    let y = (pt.y as i16 as u16) as usize;
    WPARAM(x | (y << 16))
}

#[inline]
fn make_lparam_v4(msg: u32, uid: u32) -> LPARAM {
    LPARAM(((msg & 0xFFFF) | ((uid & 0xFFFF) << 16)) as isize)
}

unsafe fn send_tray_icon_context_menu_mode(icon: &LiveTrayIcon, pt: POINT, use_v4: bool) -> bool {
    if icon.hwnd == 0 || icon.callback_msg == 0 {
        return false;
    }
    let target = HWND(icon.hwnd as *mut _);
    // SAFETY: Validates `target` with `IsWindow` before posting asynchronous `NOTIFYICON` messages.
    unsafe {
        if !IsWindow(target).as_bool() {
            return false;
        }
        let _ = AllowSetForegroundWindow(icon.pid);
        let _ = SetForegroundWindow(target);

        if use_v4 {
            let wp = make_wparam_pt(pt);
            let ok1 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                make_lparam_v4(WM_RBUTTONUP, icon.uid),
            )
            .is_ok();
            let ok2 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                make_lparam_v4(WM_CONTEXTMENU, icon.uid),
            )
            .is_ok();
            ok1 || ok2
        } else {
            let wp = WPARAM(icon.uid as usize);
            let ok =
                PostMessageW(target, icon.callback_msg, wp, LPARAM(WM_RBUTTONUP as isize)).is_ok();
            if icon.version == 3 {
                let _ = PostMessageW(
                    target,
                    icon.callback_msg,
                    wp,
                    LPARAM(WM_CONTEXTMENU as isize),
                );
            }
            ok
        }
    }
}

/// Posts a real Windows `NOTIFYICON` context-menu notification directly to the owning app's
/// hidden message window — zero Explorer touch, zero `Win+B`, zero cursor jump.
unsafe fn send_tray_icon_context_menu(icon: &LiveTrayIcon, pt: POINT) -> bool {
    // SAFETY: Forwards live proxy icon descriptor to `send_tray_icon_context_menu_mode`.
    unsafe { send_tray_icon_context_menu_mode(icon, pt, icon.version >= 4) }
}

/// Directly activates (left-clicks / selects) a live proxy-captured system tray icon without
/// touching Explorer or moving the cursor. Returns `true` if a live tray callback was posted.
pub fn activate_tray_icon_direct(app: &BackgroundTrayApp) -> bool {
    let Some(icon) = find_live_tray_icon_for_app(app) else {
        return false;
    };
    if icon.hwnd == 0 || icon.callback_msg == 0 {
        return false;
    }
    // SAFETY: Validates `target` via `IsWindow` before posting asynchronous tray-click notifications.
    unsafe {
        let target = HWND(icon.hwnd as *mut _);
        if !IsWindow(target).as_bool() {
            return false;
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = AllowSetForegroundWindow(icon.pid);
        let _ = SetForegroundWindow(target);

        if icon.version >= 4 {
            let wp = make_wparam_pt(pt);
            let ok1 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                make_lparam_v4(WM_LBUTTONDOWN, icon.uid),
            )
            .is_ok();
            let ok2 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                make_lparam_v4(WM_LBUTTONUP, icon.uid),
            )
            .is_ok();
            let ok3 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                make_lparam_v4(NIN_SELECT, icon.uid),
            )
            .is_ok();
            ok1 || ok2 || ok3
        } else {
            let wp = WPARAM(icon.uid as usize);
            let ok1 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                LPARAM(WM_LBUTTONDOWN as isize),
            )
            .is_ok();
            let ok2 =
                PostMessageW(target, icon.callback_msg, wp, LPARAM(WM_LBUTTONUP as isize)).is_ok();
            let ok3 = PostMessageW(
                target,
                icon.callback_msg,
                wp,
                LPARAM(WM_LBUTTONDBLCLK as isize),
            )
            .is_ok();
            ok1 || ok2 || ok3
        }
    }
}

/// Parses a Win32 menu item string into `(label, shortcut)`:
/// - Splits on the first `\t` tab delimiter (shortcut accelerator text).
/// - Unescapes mnemonic ampersands (`&&` -> `&`, lone `&` stripped).
pub fn parse_menu_label_and_shortcut(raw: &str) -> (String, String) {
    let (raw_label, raw_shortcut) = match raw.split_once('\t') {
        Some((l, s)) => (l, s),
        None => (raw, ""),
    };
    let mut label = String::with_capacity(raw_label.len());
    let mut chars = raw_label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if chars.peek() == Some(&'&') {
                label.push('&');
                chars.next();
            }
        } else {
            label.push(ch);
        }
    }
    (label.trim().to_string(), raw_shortcut.trim().to_string())
}

/// Removes leading/trailing separators, collapses consecutive separators, and recursively
/// normalizes submenu children without mutating preserved Win32 `menu_path` indices.
pub fn normalize_tray_menu_items(items: Vec<TrayMenuItem>) -> Vec<TrayMenuItem> {
    let mut out: Vec<TrayMenuItem> = Vec::with_capacity(items.len());
    for mut item in items {
        if item.kind == "separator" {
            if out.is_empty() || out.last().is_some_and(|prev| prev.kind == "separator") {
                continue;
            }
            item.label.clear();
            item.shortcut.clear();
            out.push(item);
        } else {
            if !item.children.is_empty() {
                item.children = normalize_tray_menu_items(item.children);
            }
            if item.label.trim().is_empty() && item.children.is_empty() {
                continue;
            }
            out.push(item);
        }
    }
    while out.last().is_some_and(|last| last.kind == "separator") {
        out.pop();
    }
    out
}

fn is_boundary_char(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '-' | '–' | '—' | '·' | ':' | '(' | ')' | '[' | ']' | '|' | '/' | '\\' | ',' | '.'
        )
}

fn starts_with_at_boundary(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || !haystack.starts_with(needle) {
        return false;
    }
    match haystack[needle.len()..].chars().next() {
        None => true,
        Some(ch) => is_boundary_char(ch),
    }
}

fn contains_at_boundaries(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let end = idx + needle.len();
        let before_ok = haystack[..idx]
            .chars()
            .next_back()
            .is_none_or(is_boundary_char);
        let after_ok = haystack[end..].chars().next().is_none_or(is_boundary_char);
        if before_ok && after_ok {
            return true;
        }
        start = idx + needle.chars().next().map_or(1, char::len_utf8);
        if start >= haystack.len() {
            break;
        }
    }
    false
}

fn tokenize_match_words(s: &str) -> Vec<&str> {
    const GENERIC: &[&str] = &[
        "app",
        "tray",
        "client",
        "helper",
        "windows",
        "service",
        "host",
        "agent",
        "desktop",
        "microsoft",
        "system",
        "main",
        "root",
        "exe",
        "icon",
        "overlay",
        "vpn",
        "update",
        "updater",
        "background",
        "server",
        "player",
        "control",
        "manager",
        "panel",
        "settings",
    ];
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|tok| tok.chars().count() >= 3 && !GENERIC.contains(tok))
        .collect()
}

/// Scores how confidently a live tray tooltip matches `app`.
pub fn score_tray_button_match(app: &BackgroundTrayApp, button_name: &str) -> i32 {
    let btn_raw = button_name.trim();
    if btn_raw.is_empty() {
        return 0;
    }
    let btn = btn_raw.to_lowercase();
    let tip = app.tooltip.trim().to_lowercase();
    let name = app.name.trim().to_lowercase();
    let exe_source = if !app.executable_path.trim().is_empty() {
        app.executable_path.as_str()
    } else if let Some(stripped) = app.id.strip_prefix("tray-") {
        stripped
    } else {
        app.name.as_str()
    };
    let stem = extract_exe_stem(exe_source).to_lowercase();

    if !tip.is_empty() && btn == tip {
        return 1000;
    }
    if !name.is_empty() && btn == name {
        return 950;
    }
    if stem.chars().count() >= 3 && btn == stem {
        return 860;
    }
    if !tip.is_empty() && starts_with_at_boundary(&btn, &tip) {
        return 840;
    }
    if !name.is_empty() && starts_with_at_boundary(&btn, &name) {
        return 820;
    }
    if stem.chars().count() >= 4 && starts_with_at_boundary(&btn, &stem) {
        return 760;
    }
    if btn.chars().count() >= 4 && !tip.is_empty() && starts_with_at_boundary(&tip, &btn) {
        return 750;
    }
    if btn.chars().count() >= 4 && !name.is_empty() && starts_with_at_boundary(&name, &btn) {
        return 720;
    }
    if tip.chars().count() >= 4 && contains_at_boundaries(&btn, &tip) {
        return 620;
    }
    if name.chars().count() >= 4 && contains_at_boundaries(&btn, &name) {
        return 580;
    }
    if stem.chars().count() >= 4 && contains_at_boundaries(&btn, &stem) {
        return 520;
    }
    let btn_tokens = tokenize_match_words(&btn);
    if !btn_tokens.is_empty() {
        let app_tokens: HashSet<&str> = tokenize_match_words(&tip)
            .into_iter()
            .chain(tokenize_match_words(&name))
            .chain(tokenize_match_words(&stem))
            .collect();
        if !app_tokens.is_empty() {
            let mut matched_len = 0usize;
            let mut matched_count = 0usize;
            for tok in &btn_tokens {
                if app_tokens.contains(tok) {
                    matched_count += 1;
                    matched_len = matched_len.max(tok.chars().count());
                }
            }
            if matched_count > 0 {
                if btn_tokens.len() == 1 && matched_len >= 5 {
                    return 480;
                }
                if matched_count >= 2 {
                    return 460;
                }
                if matched_len >= 8 {
                    return 470;
                }
                if matched_len >= 5 {
                    return 300 + (matched_len.min(10) as i32) * 10;
                }
                return 220;
            }
        }
    }
    0
}

#[cfg(test)]
fn clamp_popup_pos(cursor: POINT, menu_w: i32, menu_h: i32, work_area: RECT) -> (i32, i32) {
    let w = menu_w.max(1);
    let h = menu_h.max(1);
    let max_x = (work_area.right - w).max(work_area.left);
    let max_y = (work_area.bottom - h).max(work_area.top);
    let mut x = cursor.x;
    let mut y = cursor.y - h;
    if y < work_area.top {
        y = cursor.y;
    }
    x = x.clamp(work_area.left, max_x);
    y = y.clamp(work_area.top, max_y);
    (x, y)
}

unsafe fn get_window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: `buf` is a 128-unit stack UTF-16 buffer for `GetClassNameW`.
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    if len == 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..len])
    }
}

struct EnumVisiblePopupsCtx {
    items: Vec<(isize, u32, String)>,
}

unsafe extern "system" fn enum_visible_popups_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to stack-owned `EnumVisiblePopupsCtx` in `snapshot_visible_popups`
    // for the synchronous duration of `EnumWindows`.
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let cls = get_window_class(hwnd);
            if cls != "Shell_TrayWnd"
                && cls != "Shell_SecondaryTrayWnd"
                && cls != "TopLevelWindowForOverflowXamlIsland"
            {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != 0 && pid != std::process::id() {
                    let ctx = &mut *(lparam.0 as *mut EnumVisiblePopupsCtx);
                    ctx.items.push((hwnd.0 as isize, pid, cls));
                }
            }
        }
    }
    BOOL(1)
}

fn snapshot_visible_popups() -> Vec<(isize, u32, String)> {
    let mut ctx = EnumVisiblePopupsCtx { items: Vec::new() };
    // SAFETY: `ctx` lives on the stack across the synchronous `EnumWindows` callback.
    unsafe {
        let _ = EnumWindows(
            Some(enum_visible_popups_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    ctx.items
}

fn normalize_app_dir(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"').replace('/', "\\");
    let Some(parent) = std::path::Path::new(&trimmed).parent() else {
        return String::new();
    };
    let s = parent
        .to_string_lossy()
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    if s.is_empty()
        || s.ends_with("\\windows")
        || s.ends_with("\\windows\\system32")
        || s.ends_with("\\windows\\syswow64")
    {
        String::new()
    } else {
        s
    }
}

fn is_target_family_pid(pid: u32, target_pid: u32, target_stem: &str, target_dir: &str) -> bool {
    if pid == 0 {
        return false;
    }
    if target_pid != 0 && pid == target_pid {
        return true;
    }
    let (live_stem, live_path) = query_process_image(pid);
    if !target_stem.is_empty()
        && !live_stem.is_empty()
        && live_stem.eq_ignore_ascii_case(target_stem)
    {
        return true;
    }
    if !target_dir.is_empty() && !live_path.is_empty() {
        let live_dir = normalize_app_dir(&live_path);
        if !live_dir.is_empty() && live_dir == target_dir {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Copy)]
enum DetectedPopup {
    Hmenu(HWND),
    UiaPopup(HWND, u32),
}

fn wait_for_new_popup_timeout(
    before: &HashSet<isize>,
    target_pid: u32,
    target_stem: &str,
    target_dir: &str,
    timeout: Duration,
) -> Option<DetectedPopup> {
    let start = Instant::now();
    let deadline = start + timeout;
    let mut foreign_seen: Option<String> = None;

    while Instant::now() < deadline {
        let now_windows = snapshot_visible_popups();

        // Priority 1: newly visible #32768 menu strictly belonging to target PID / stem / install dir.
        for &(raw, pid, ref cls) in &now_windows {
            if !before.contains(&raw)
                && cls == "#32768"
                && is_target_family_pid(pid, target_pid, target_stem, target_dir)
            {
                return Some(DetectedPopup::Hmenu(HWND(raw as *mut _)));
            }
        }

        // Priority 2: after short grace period for #32768, accept target-family non-#32768 popup.
        if start.elapsed() >= Duration::from_millis(60) {
            for &(raw, pid, ref cls) in &now_windows {
                if !before.contains(&raw)
                    && cls != "#32768"
                    && is_target_family_pid(pid, target_pid, target_stem, target_dir)
                {
                    return Some(DetectedPopup::UiaPopup(HWND(raw as *mut _), pid));
                }
            }
        }

        if foreign_seen.is_none() {
            for &(raw, pid, ref cls) in &now_windows {
                if !before.contains(&raw) && cls == "#32768" {
                    let (live_stem, _) = query_process_image(pid);
                    if target_stem == "explorer" || !live_stem.eq_ignore_ascii_case("explorer") {
                        foreign_seen = Some(live_stem);
                        break;
                    }
                }
            }
        }

        std::thread::sleep(POPUP_POLL_INTERVAL);
    }
    if let Some(fstem) = foreign_seen {
        set_probe_diag(format!("foreign_popup:{fstem}"));
    }
    None
}

fn wait_for_new_popup(
    before: &HashSet<isize>,
    target_pid: u32,
    target_stem: &str,
    target_dir: &str,
) -> Option<DetectedPopup> {
    wait_for_new_popup_timeout(
        before,
        target_pid,
        target_stem,
        target_dir,
        POPUP_WAIT_TIMEOUT,
    )
}

unsafe fn query_hmenu_from_hwnd(menu_hwnd: HWND) -> Option<HMENU> {
    let mut result = 0usize;
    // SAFETY: Queries `MN_GETHMENU` with `SMTO_ABORTIFHUNG` into stack `result`.
    let ok = unsafe {
        SendMessageTimeoutW(
            menu_hwnd,
            MN_GETHMENU,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            250,
            Some(&mut result),
        )
    };
    if ok.0 != 0 && result != 0 {
        Some(HMENU(result as *mut _))
    } else {
        None
    }
}

unsafe fn read_hmenu_item_raw(hmenu: HMENU, index: u32) -> Option<(u32, u32, u32, HMENU, String)> {
    // SAFETY: Caller supplies a live `HMENU`; `MENUITEMINFOW::cbSize` is initialized and all
    // UTF-16 string buffers match the capacities passed to `GetMenuItemInfoW`/`GetMenuStringW`.
    unsafe {
        let mut info = MENUITEMINFOW {
            cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING | MIIM_SUBMENU,
            ..Default::default()
        };
        if GetMenuItemInfoW(hmenu, index, true, &mut info).is_err() {
            return None;
        }
        let mut text = if (info.fType.0 & MFT_SEPARATOR.0) != 0 || info.cch == 0 {
            String::new()
        } else {
            let cap = (info.cch as usize).min(MAX_MENU_STRING_CHARS) + 1;
            let mut buf = vec![0u16; cap];
            let mut info2 = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STRING,
                dwTypeData: windows::core::PWSTR(buf.as_mut_ptr()),
                cch: cap as u32,
                ..Default::default()
            };
            if GetMenuItemInfoW(hmenu, index, true, &mut info2).is_ok() {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                String::from_utf16_lossy(&buf[..len])
            } else {
                String::new()
            }
        };
        if text.is_empty() && (info.fType.0 & MFT_SEPARATOR.0) == 0 {
            let mut fb = [0u16; MAX_MENU_STRING_CHARS + 1];
            let copied = GetMenuStringW(hmenu, index, Some(&mut fb), MF_BYPOSITION);
            if copied > 0 {
                let n = (copied as usize).min(fb.len());
                text = String::from_utf16_lossy(&fb[..n]);
            }
        }
        Some((info.fType.0, info.fState.0, info.wID, info.hSubMenu, text))
    }
}

unsafe fn walk_hmenu_recursive(
    hmenu: HMENU,
    parent_path: &[u32],
    depth: usize,
    next_id: &mut usize,
) -> Vec<TrayMenuItem> {
    if depth > MAX_MENU_DEPTH || hmenu.0.is_null() {
        return Vec::new();
    }
    // SAFETY: Caller supplies a non-null live `HMENU`; traversal is bounded by `MAX_MENU_DEPTH`
    // and `MAX_ITEMS_PER_LEVEL`.
    unsafe {
        let count_raw = GetMenuItemCount(hmenu);
        if count_raw <= 0 {
            return Vec::new();
        }
        let count = (count_raw as usize).min(MAX_ITEMS_PER_LEVEL);
        let mut items = Vec::with_capacity(count);
        for idx in 0..count {
            let Some((ftype, fstate, cmd_id, submenu, raw_text)) =
                read_hmenu_item_raw(hmenu, idx as u32)
            else {
                continue;
            };
            let mut path = parent_path.to_vec();
            path.push(idx as u32);
            let id = format!("tm-{}", *next_id);
            *next_id += 1;

            if (ftype & MFT_SEPARATOR.0) != 0 {
                items.push(TrayMenuItem {
                    id,
                    kind: "separator".into(),
                    label: String::new(),
                    shortcut: String::new(),
                    command_id: 0,
                    menu_path: path,
                    checked: false,
                    radio: false,
                    disabled: false,
                    is_default: false,
                    children: Vec::new(),
                });
                continue;
            }

            let (label, shortcut) = parse_menu_label_and_shortcut(&raw_text);
            let checked = (fstate & MFS_CHECKED.0) != 0;
            let radio = (ftype & MFT_RADIOCHECK.0) != 0;
            let disabled = (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) != 0;
            let is_default = (fstate & MFS_DEFAULT.0) != 0;

            let (kind, children) = if !submenu.0.is_null() {
                let sub_items = if depth < MAX_MENU_DEPTH {
                    walk_hmenu_recursive(submenu, &path, depth + 1, next_id)
                } else {
                    Vec::new()
                };
                ("submenu".to_string(), sub_items)
            } else {
                ("item".to_string(), Vec::new())
            };

            items.push(TrayMenuItem {
                id,
                kind,
                label,
                shortcut,
                command_id: cmd_id,
                menu_path: path,
                checked,
                radio,
                disabled,
                is_default,
                children,
            });
        }
        normalize_tray_menu_items(items)
    }
}

unsafe fn walk_uia_menu_recursive(
    uia: &IUIAutomation,
    container: &IUIAutomationElement,
    parent_path: &[u32],
    depth: usize,
    next_id: &mut usize,
) -> Vec<TrayMenuItem> {
    if depth > MAX_MENU_DEPTH {
        return Vec::new();
    }
    // SAFETY: Caller supplies live COM UIAutomation interfaces on a COM-initialized thread.
    unsafe {
        let true_cond = match uia.CreateTrueCondition() {
            Ok(c) => c,
            Err(_) => return Vec::new(),
        };
        let children = match container.FindAll(TreeScope_Children, &true_cond) {
            Ok(c) => c,
            Err(_) => return Vec::new(),
        };
        let count = children.Length().unwrap_or(0).max(0) as usize;
        let mut items = Vec::with_capacity(count.min(MAX_ITEMS_PER_LEVEL));

        for idx in 0..count.min(MAX_ITEMS_PER_LEVEL) {
            let Ok(el) = children.GetElement(idx as i32) else {
                continue;
            };
            let ct = el.CurrentControlType().map(|c| c.0).unwrap_or(0);
            if ct == UIA_SeparatorControlTypeId.0 {
                let mut path = parent_path.to_vec();
                path.push(idx as u32);
                let id = format!("tm-{}", *next_id);
                *next_id += 1;
                items.push(TrayMenuItem {
                    id,
                    kind: "separator".into(),
                    label: String::new(),
                    shortcut: String::new(),
                    command_id: 0,
                    menu_path: path,
                    checked: false,
                    radio: false,
                    disabled: false,
                    is_default: false,
                    children: Vec::new(),
                });
                continue;
            }
            if ct == UIA_MenuControlTypeId.0 {
                let nested = walk_uia_menu_recursive(uia, &el, parent_path, depth, next_id);
                items.extend(nested);
                continue;
            }
            if ct != UIA_MenuItemControlTypeId.0 {
                continue;
            }
            let raw_name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let (label, shortcut) = parse_menu_label_and_shortcut(&raw_name);
            let disabled = !el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
            let checked = el
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .ok()
                .and_then(|tp| tp.CurrentToggleState().ok())
                .is_some_and(|st| st.0 == 1);

            let mut path = parent_path.to_vec();
            path.push(idx as u32);
            let id = format!("tm-{}", *next_id);
            *next_id += 1;
            let sub_items = if depth < MAX_MENU_DEPTH {
                walk_uia_menu_recursive(uia, &el, &path, depth + 1, next_id)
            } else {
                Vec::new()
            };
            let kind = if !sub_items.is_empty() {
                "submenu"
            } else {
                "item"
            };
            items.push(TrayMenuItem {
                id,
                kind: kind.into(),
                label,
                shortcut,
                command_id: 0,
                menu_path: path,
                checked,
                radio: false,
                disabled,
                is_default: false,
                children: sub_items,
            });
        }
        normalize_tray_menu_items(items)
    }
}

unsafe fn extract_uia_items_from_hwnd(uia: &IUIAutomation, hwnd: HWND) -> Vec<TrayMenuItem> {
    // SAFETY: Caller supplies a live COM `IUIAutomation` interface on a COM-initialized thread.
    unsafe {
        let Ok(root) = uia.ElementFromHandle(hwnd) else {
            return Vec::new();
        };
        let mut next_id = 0usize;
        let direct = walk_uia_menu_recursive(uia, &root, &[], 0, &mut next_id);
        if !direct.is_empty() {
            return direct;
        }
        let cond_mi = match uia.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_MenuItemControlTypeId.0),
        ) {
            Ok(c) => c,
            Err(_) => return Vec::new(),
        };
        let Ok(arr) = root.FindAll(TreeScope_Descendants, &cond_mi) else {
            return Vec::new();
        };
        let count = arr.Length().unwrap_or(0).max(0) as usize;
        let mut out = Vec::new();
        for idx in 0..count.min(MAX_ITEMS_PER_LEVEL) {
            let Ok(el) = arr.GetElement(idx as i32) else {
                continue;
            };
            let raw_name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let (label, shortcut) = parse_menu_label_and_shortcut(&raw_name);
            if label.is_empty() {
                continue;
            }
            let disabled = !el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
            let checked = el
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .ok()
                .and_then(|tp| tp.CurrentToggleState().ok())
                .is_some_and(|st| st.0 == 1);
            let id = format!("tm-{}", next_id);
            next_id += 1;
            out.push(TrayMenuItem {
                id,
                kind: "item".into(),
                label,
                shortcut,
                command_id: 0,
                menu_path: vec![idx as u32],
                checked,
                radio: false,
                disabled,
                is_default: false,
                children: Vec::new(),
            });
        }
        normalize_tray_menu_items(out)
    }
}

unsafe fn dismiss_popup_window(menu_hwnd: HWND, expected_pid: u32) {
    // SAFETY: Validates `menu_hwnd` with `IsWindow` before posting `WM_CANCELMODE`.
    unsafe {
        if menu_hwnd.0.is_null() || !IsWindow(menu_hwnd).as_bool() {
            return;
        }
        let _ = PostMessageW(menu_hwnd, WM_CANCELMODE, WPARAM(0), LPARAM(0));
        finish_dismiss_popup_window(menu_hwnd, expected_pid);
    }
}

unsafe fn finish_dismiss_popup_window(menu_hwnd: HWND, expected_pid: u32) {
    // SAFETY: Validates `menu_hwnd` with `IsWindow` before dismissing via `WM_KEY*`/`SendInput`.
    unsafe {
        if menu_hwnd.0.is_null() || !IsWindow(menu_hwnd).as_bool() {
            return;
        }
        let deadline = Instant::now() + Duration::from_millis(50);
        while Instant::now() < deadline {
            if !IsWindow(menu_hwnd).as_bool() || !IsWindowVisible(menu_hwnd).as_bool() {
                return;
            }
            std::thread::sleep(POPUP_POLL_INTERVAL);
        }
        let _ = PostMessageW(
            menu_hwnd,
            WM_KEYDOWN,
            WPARAM(VK_ESCAPE.0 as usize),
            LPARAM(0),
        );
        let _ = PostMessageW(menu_hwnd, WM_KEYUP, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
        std::thread::sleep(Duration::from_millis(16));
        if IsWindow(menu_hwnd).as_bool() && IsWindowVisible(menu_hwnd).as_bool() {
            let fg = GetForegroundWindow();
            let mut fg_pid = 0u32;
            if !fg.0.is_null() {
                GetWindowThreadProcessId(fg, Some(&mut fg_pid));
            }
            if fg == menu_hwnd || (expected_pid != 0 && fg_pid == expected_pid) {
                let seq = [
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VK_ESCAPE,
                                ..Default::default()
                            },
                        },
                    },
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VK_ESCAPE,
                                dwFlags: KEYEVENTF_KEYUP,
                                ..Default::default()
                            },
                        },
                    },
                ];
                let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
            }
        }
    }
}

unsafe fn dismiss_popup_pair(cur_hwnd: HWND, root_hwnd: HWND, expected_pid: u32) {
    // SAFETY: Dismisses validated popup windows asynchronously.
    unsafe {
        dismiss_popup_window(cur_hwnd, expected_pid);
        if root_hwnd != cur_hwnd {
            dismiss_popup_window(root_hwnd, expected_pid);
        }
    }
}

fn empty_fallback_snapshot(app: &BackgroundTrayApp, has_native_popup: bool) -> TrayAppMenuSnapshot {
    TrayAppMenuSnapshot {
        key: app.id.clone(),
        app_name: app.name.clone(),
        subtitle: app.subtitle.clone(),
        tooltip: app.tooltip.clone(),
        process_id: app.process_id,
        source: TrayMenuSource::Fallback.as_str().into(),
        has_native_popup,
        items: Vec::new(),
    }
}

/// Captures a live Windows system tray context menu directly via Aurora's invisible
/// `Shell_TrayWnd` `WM_COPYDATA` proxy callback (`PostMessageW` to `icon.hwnd`), with ZERO
/// Explorer interaction, ZERO `Win+B`, and ZERO cursor jump.
///
/// Calls `on_ready(&snap, &diag)` **exactly once**:
/// - When `#32768` / UIA `MenuItem` entries are captured, posts `WM_CANCELMODE` and calls
///   `on_ready` immediately before waiting for popup dismissal confirmation.
/// - When a non-`#32768` custom popup/dialog (e.g. GlobalProtect `#32770`) opens with zero UIA
///   `MenuItem`s, **leaves it open** at the user's cursor and calls `on_ready` with
///   `source = "native_opened"`, `has_native_popup = true`, `diag = "ok:native_opened"`.
/// - When the app has no live proxy icon, returns immediately (`< 1ms`) with `diag = "proxy_no_icon"`.
pub fn query_tray_app_menu_streaming<F>(
    app: &BackgroundTrayApp,
    _force_refresh: bool,
    on_ready: F,
) -> TrayAppMenuSnapshot
where
    F: FnOnce(&TrayAppMenuSnapshot, &str),
{
    let mut on_ready = Some(on_ready);
    let Some(icon) = find_live_tray_icon_for_app(app) else {
        let diag = "proxy_no_icon";
        set_probe_diag(diag);
        let snap = empty_fallback_snapshot(app, false);
        if let Some(cb) = on_ready.take() {
            cb(&snap, diag);
        }
        return snap;
    };

    let _lock = TRAY_PROBE_MUTEX.lock();
    let _probe = ProbeGuard::new();
    set_probe_diag("started");
    // SAFETY: Initializes COM STA on this thread; `ComGuard::drop` balances `CoUninitialize`.
    let _com = unsafe { ComGuard::init_sta() };

    let before: HashSet<isize> = snapshot_visible_popups()
        .into_iter()
        .map(|(h, _, _)| h)
        .collect();
    let mut cursor_pt = POINT::default();
    // SAFETY: `cursor_pt` is a stack-allocated `POINT` out-parameter for `GetCursorPos`.
    unsafe {
        let _ = GetCursorPos(&mut cursor_pt);
    }

    let primary_v4 = icon.version >= 4;
    // SAFETY: Posts tray context-menu callback to live proxy icon window.
    let posted = unsafe { send_tray_icon_context_menu_mode(&icon, cursor_pt, primary_v4) };
    if !posted {
        let diag = "callback_post_failed";
        set_probe_diag(diag);
        let snap = empty_fallback_snapshot(app, false);
        if let Some(cb) = on_ready.take() {
            cb(&snap, diag);
        }
        return snap;
    }

    let target_dir = normalize_app_dir(&icon.exe_path);
    let popup = match wait_for_new_popup_timeout(
        &before,
        icon.pid,
        &icon.exe_stem,
        &target_dir,
        Duration::from_millis(120),
    ) {
        Some(p) => Some(p),
        None => {
            // Try the alternate NOTIFYICON packing once (handles apps that misreport version).
            // SAFETY: Posts alternate tray context-menu callback packing to live proxy icon window.
            if unsafe { send_tray_icon_context_menu_mode(&icon, cursor_pt, !primary_v4) } {
                wait_for_new_popup_timeout(
                    &before,
                    icon.pid,
                    &icon.exe_stem,
                    &target_dir,
                    Duration::from_millis(230),
                )
            } else {
                None
            }
        }
    };
    let Some(popup) = popup else {
        if !last_tray_probe_diag().starts_with("foreign_popup:") {
            set_probe_diag("popup_timeout");
        }
        let diag = last_tray_probe_diag();
        let snap = empty_fallback_snapshot(app, true);
        if let Some(cb) = on_ready.take() {
            cb(&snap, &diag);
        }
        return snap;
    };

    let mut snap = empty_fallback_snapshot(app, true);
    let mut dismiss_hwnd: Option<HWND> = None;

    // SAFETY: COM STA is active via `_com`; inspects detected popup window via HMENU/UIAutomation
    // and cancels transient context menu cleanly.
    unsafe {
        match popup {
            DetectedPopup::Hmenu(menu_hwnd) => {
                if let Some(hmenu) = query_hmenu_from_hwnd(menu_hwnd) {
                    let mut next_id = 0usize;
                    let items = walk_hmenu_recursive(hmenu, &[], 0, &mut next_id);
                    if !items.is_empty() {
                        snap.source = TrayMenuSource::NativeHmenu.as_str().into();
                        snap.items = items;
                    }
                }
                if snap.items.is_empty() {
                    if let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(
                        &CUIAutomation,
                        None,
                        CLSCTX_INPROC_SERVER,
                    ) {
                        let uia_items = extract_uia_items_from_hwnd(&uia, menu_hwnd);
                        if !uia_items.is_empty() {
                            snap.source = TrayMenuSource::NativeUia.as_str().into();
                            snap.items = uia_items;
                        } else {
                            set_probe_diag("hmenu_empty");
                        }
                    } else {
                        set_probe_diag("hmenu_empty");
                    }
                }
                let _ = PostMessageW(menu_hwnd, WM_CANCELMODE, WPARAM(0), LPARAM(0));
                dismiss_hwnd = Some(menu_hwnd);
            }
            DetectedPopup::UiaPopup(menu_hwnd, popup_pid) => {
                // Skip Win32 dialog boxes (#32770) whose only UIA MenuItem is the titlebar "Sistem"/"System" menu.
                let cls = get_window_class(menu_hwnd);
                let uia_items = if cls == "#32770" {
                    Vec::new()
                } else if let Ok(uia) =
                    CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                {
                    let items = extract_uia_items_from_hwnd(&uia, menu_hwnd);
                    let only_sys_menu = items.len() == 1
                        && matches!(
                            items[0].label.trim().to_ascii_lowercase().as_str(),
                            "system" | "sistem"
                        );
                    if only_sys_menu {
                        Vec::new()
                    } else {
                        items
                    }
                } else {
                    Vec::new()
                };
                if !uia_items.is_empty() {
                    snap.source = TrayMenuSource::NativeUia.as_str().into();
                    snap.items = uia_items;
                    let _ = PostMessageW(menu_hwnd, WM_CANCELMODE, WPARAM(0), LPARAM(0));
                    dismiss_hwnd = Some(menu_hwnd);
                } else {
                    // Custom interactive tray dialog (e.g. GlobalProtect #32770 / Steam VGUI):
                    // keep it open & focused at the cursor for direct user interaction!
                    snap.source = "native_opened".into();
                    snap.has_native_popup = true;
                    let _ = AllowSetForegroundWindow(popup_pid);
                    let _ = SetForegroundWindow(menu_hwnd);
                    set_probe_diag("ok:native_opened");
                }
            }
        }
    }

    let diag = if !snap.items.is_empty() {
        let d = format!("ok:{}:{}", snap.source, snap.items.len());
        set_probe_diag(d.clone());
        d
    } else {
        last_tray_probe_diag()
    };

    if let Some(cb) = on_ready.take() {
        cb(&snap, &diag);
    }

    if let Some(hwnd) = dismiss_hwnd {
        // SAFETY: Dismisses the transient captured popup window owned by `icon.pid`.
        unsafe {
            finish_dismiss_popup_window(hwnd, icon.pid);
        }
    }
    snap
}

/// Captures a live Windows system tray context menu directly via Aurora's tray proxy.
pub fn query_tray_app_menu(app: &BackgroundTrayApp) -> TrayAppMenuSnapshot {
    query_tray_app_menu_streaming(app, false, |_, _| {})
}

unsafe fn send_left_click_at(x: i32, y: i32) -> bool {
    // SAFETY: Moves cursor to the verified menu item center and sends a balanced left-button pair.
    unsafe {
        if SetCursorPos(x, y).is_err() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(12));
        let seq = [
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: MOUSEEVENTF_LEFTDOWN,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: MOUSEEVENTF_LEFTUP,
                        ..Default::default()
                    },
                },
            },
        ];
        SendInput(&seq, std::mem::size_of::<INPUT>() as i32) == 2
    }
}

unsafe fn resolve_leaf_hmenu_index(hmenu: HMENU, target: &TrayMenuItem) -> Option<u32> {
    // SAFETY: Caller supplies a live `HMENU`; indices are bounded by `GetMenuItemCount`.
    unsafe {
        let count_raw = GetMenuItemCount(hmenu);
        if count_raw <= 0 {
            return None;
        }
        let count = (count_raw as usize).min(MAX_ITEMS_PER_LEVEL) as u32;
        let target_label_norm = target.label.trim().to_lowercase();

        if let Some(&orig_idx) = target.menu_path.last() {
            if orig_idx < count {
                if let Some((ftype, fstate, cmd_id, _, raw_text)) =
                    read_hmenu_item_raw(hmenu, orig_idx)
                {
                    if (ftype & MFT_SEPARATOR.0) == 0
                        && (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) == 0
                    {
                        let (lbl, _) = parse_menu_label_and_shortcut(&raw_text);
                        let id_ok = target.command_id != 0 && cmd_id == target.command_id;
                        let lbl_ok = !target_label_norm.is_empty()
                            && lbl.trim().to_lowercase() == target_label_norm;
                        if id_ok || lbl_ok {
                            return Some(orig_idx);
                        }
                    }
                }
            }
        }

        if target.command_id != 0 && !target_label_norm.is_empty() {
            for idx in 0..count {
                if let Some((ftype, fstate, cmd_id, _, raw_text)) = read_hmenu_item_raw(hmenu, idx)
                {
                    if (ftype & MFT_SEPARATOR.0) == 0
                        && (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) == 0
                        && cmd_id == target.command_id
                    {
                        let (lbl, _) = parse_menu_label_and_shortcut(&raw_text);
                        if lbl.trim().to_lowercase() == target_label_norm {
                            return Some(idx);
                        }
                    }
                }
            }
        }

        if !target_label_norm.is_empty() {
            for idx in 0..count {
                if let Some((ftype, fstate, _, _, raw_text)) = read_hmenu_item_raw(hmenu, idx) {
                    if (ftype & MFT_SEPARATOR.0) == 0
                        && (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) == 0
                    {
                        let (lbl, _) = parse_menu_label_and_shortcut(&raw_text);
                        if lbl.trim().to_lowercase() == target_label_norm {
                            return Some(idx);
                        }
                    }
                }
            }
        }
        None
    }
}

unsafe fn execute_hmenu_item(
    root_hwnd: HWND,
    item: &TrayMenuItem,
    icon: &LiveTrayIcon,
    target_dir: &str,
    orig_cursor: Option<POINT>,
) -> Result<(), String> {
    // SAFETY: Caller supplies a live `#32768` menu popup HWND; walks validated submenu paths
    // with `SMTO_ABORTIFHUNG`, activates the leaf item, and dismisses menus on every path.
    unsafe {
        if item.menu_path.is_empty() {
            dismiss_popup_window(root_hwnd, icon.pid);
            return Err("Boş menü yolu".into());
        }
        let mut cur_hwnd = root_hwnd;

        for &sub_idx in &item.menu_path[..item.menu_path.len() - 1] {
            let Some(cur_hmenu) = query_hmenu_from_hwnd(cur_hwnd) else {
                dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
                return Err("HMENU alınamadı".to_string());
            };
            let Some((ftype, fstate, _, submenu, _)) = read_hmenu_item_raw(cur_hmenu, sub_idx)
            else {
                dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
                return Err("Alt menü öğesi bulunamadı".into());
            };
            if (ftype & MFT_SEPARATOR.0) != 0
                || (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) != 0
                || submenu.0.is_null()
            {
                dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
                return Err("Alt menü artık kullanılabilir değil".into());
            }
            let before_sub: HashSet<isize> = snapshot_visible_popups()
                .into_iter()
                .map(|(h, _, _)| h)
                .collect();
            let mut _res = 0usize;
            let _ = SendMessageTimeoutW(
                cur_hwnd,
                MN_SELECTITEM,
                WPARAM(sub_idx as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                200,
                Some(&mut _res),
            );
            std::thread::sleep(Duration::from_millis(16));
            let _ = PostMessageW(cur_hwnd, WM_KEYDOWN, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));
            let _ = PostMessageW(cur_hwnd, WM_KEYUP, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));

            let deadline = Instant::now() + Duration::from_millis(260);
            let mut next_hwnd = None;
            while Instant::now() < deadline {
                let now_popups = snapshot_visible_popups();
                for &(raw, pid, ref cls) in &now_popups {
                    if !before_sub.contains(&raw)
                        && cls == "#32768"
                        && is_target_family_pid(pid, icon.pid, &icon.exe_stem, target_dir)
                    {
                        next_hwnd = Some(HWND(raw as *mut _));
                        break;
                    }
                }
                if next_hwnd.is_some() {
                    break;
                }
                std::thread::sleep(POPUP_POLL_INTERVAL);
            }
            cur_hwnd = match next_hwnd {
                Some(h) => h,
                None => {
                    dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
                    return Err("Alt menü açılamadı".into());
                }
            };
        }

        let Some(leaf_hmenu) = query_hmenu_from_hwnd(cur_hwnd) else {
            dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
            return Err("Hedef HMENU alınamadı".to_string());
        };
        let Some(resolved_idx) = resolve_leaf_hmenu_index(leaf_hmenu, item) else {
            dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
            return Err("Menü öğesi değişti veya devre dışı".into());
        };

        let mut _res = 0usize;
        let _ = SendMessageTimeoutW(
            cur_hwnd,
            MN_SELECTITEM,
            WPARAM(resolved_idx as usize),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            200,
            Some(&mut _res),
        );
        std::thread::sleep(Duration::from_millis(16));
        let _ = PostMessageW(
            cur_hwnd,
            WM_KEYDOWN,
            WPARAM(VK_RETURN.0 as usize),
            LPARAM(0),
        );
        let _ = PostMessageW(cur_hwnd, WM_KEYUP, WPARAM(VK_RETURN.0 as usize), LPARAM(0));

        let deadline = Instant::now() + Duration::from_millis(120);
        while Instant::now() < deadline {
            if !IsWindow(cur_hwnd).as_bool() || !IsWindowVisible(cur_hwnd).as_bool() {
                return Ok(());
            }
            std::thread::sleep(POPUP_POLL_INTERVAL);
        }

        let mut rc = RECT::default();
        if GetMenuItemRect(HWND::default(), leaf_hmenu, resolved_idx, &mut rc).is_ok()
            && rc.right > rc.left
            && rc.bottom > rc.top
        {
            let _click_through = OwnWindowsClickThroughGuard::activate();
            let mut click_cursor = CursorGuard::with_fallback(orig_cursor);
            let clicked = send_left_click_at(
                rc.left + (rc.right - rc.left) / 2,
                rc.top + (rc.bottom - rc.top) / 2,
            );
            if clicked {
                std::thread::sleep(Duration::from_millis(20));
            }
            click_cursor.restore_now();
            std::thread::sleep(Duration::from_millis(50));
            if !IsWindow(cur_hwnd).as_bool() || !IsWindowVisible(cur_hwnd).as_bool() {
                return Ok(());
            }
        }

        dismiss_popup_pair(cur_hwnd, root_hwnd, icon.pid);
        Ok(())
    }
}

unsafe fn execute_uia_menu_item(
    uia: &IUIAutomation,
    menu_hwnd: HWND,
    item: &TrayMenuItem,
    expected_pid: u32,
) -> Result<(), String> {
    // SAFETY: Caller supplies a live COM `IUIAutomation` interface on a COM-initialized thread.
    unsafe {
        let root = uia
            .ElementFromHandle(menu_hwnd)
            .map_err(|_| "UIA menü kök öğesi alınamadı".to_string())?;
        let cond = uia
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_MenuItemControlTypeId.0),
            )
            .map_err(|_| "UIA koşulu oluşturulamadı".to_string())?;
        let arr = root
            .FindAll(TreeScope_Descendants, &cond)
            .map_err(|_| "UIA menü öğeleri okunamadı".to_string())?;
        let count = arr.Length().unwrap_or(0).max(0) as usize;
        let target_norm = item.label.trim().to_lowercase();

        let mut matched_el: Option<IUIAutomationElement> = None;
        for idx in 0..count {
            let Ok(el) = arr.GetElement(idx as i32) else {
                continue;
            };
            let raw_name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let (lbl, _) = parse_menu_label_and_shortcut(&raw_name);
            if !target_norm.is_empty() && lbl.trim().to_lowercase() == target_norm {
                matched_el = Some(el);
                break;
            }
        }
        if matched_el.is_none() {
            if let Some(&idx) = item.menu_path.last() {
                if (idx as usize) < count {
                    matched_el = arr.GetElement(idx as i32).ok();
                }
            }
        }

        let Some(el) = matched_el else {
            dismiss_popup_window(menu_hwnd, expected_pid);
            return Err("UIA menü öğesi bulunamadı".into());
        };
        if !el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true) {
            dismiss_popup_window(menu_hwnd, expected_pid);
            return Err("Menü öğesi devre dışı".into());
        }
        if let Ok(inv) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            inv.Invoke()
                .map_err(|e| format!("UIA Invoke başarısız: {e}"))?;
            return Ok(());
        }
        if let Ok(tog) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            tog.Toggle()
                .map_err(|e| format!("UIA Toggle başarısız: {e}"))?;
            return Ok(());
        }
        dismiss_popup_window(menu_hwnd, expected_pid);
        Err("UIA öğesi çalıştırılabilir desen desteklemiyor".into())
    }
}

/// Re-opens the live native tray context menu directly via Aurora's proxy callback and executes
/// `item` safely via `MN_SELECTITEM` + `VK_RETURN` (or UIA `InvokePattern` / `TogglePattern`).
pub fn execute_tray_menu_item(
    app: &BackgroundTrayApp,
    item: &TrayMenuItem,
    source: &str,
) -> Result<(), String> {
    if item.disabled {
        return Err("Menü öğesi devre dışı".into());
    }
    if item.kind == "separator" {
        return Err("Ayırıcı çalıştırılamaz".into());
    }
    let icon = find_live_tray_icon_for_app(app).ok_or_else(|| {
        set_probe_diag("proxy_no_icon");
        "Canlı sistem tepsisi simgesi bulunamadı".to_string()
    })?;

    let _lock = TRAY_PROBE_MUTEX.lock();
    let _probe = ProbeGuard::new();
    set_probe_diag("exec:started");
    // SAFETY: Initializes COM STA on this thread; `ComGuard::drop` balances `CoUninitialize`.
    let _com = unsafe { ComGuard::init_sta() };

    let mut orig_cursor_pt = POINT::default();
    // SAFETY: `orig_cursor_pt` is a stack-allocated `POINT` out-parameter for `GetCursorPos`.
    let orig_cursor =
        unsafe { GetCursorPos(&mut orig_cursor_pt).is_ok() }.then_some(orig_cursor_pt);
    let before: HashSet<isize> = snapshot_visible_popups()
        .into_iter()
        .map(|(h, _, _)| h)
        .collect();

    // SAFETY: Posts tray context-menu callback to live proxy icon window.
    if !unsafe { send_tray_icon_context_menu(&icon, orig_cursor_pt) } {
        set_probe_diag("callback_post_failed");
        return Err("Tepsi menüsü çağrısı gönderilemedi".into());
    }

    let target_dir = normalize_app_dir(&icon.exe_path);
    let popup =
        wait_for_new_popup(&before, icon.pid, &icon.exe_stem, &target_dir).ok_or_else(|| {
            if !last_tray_probe_diag().starts_with("foreign_popup:") {
                set_probe_diag("popup_timeout");
            }
            "Uygulamanın tepsi menüsü açılamadı".to_string()
        })?;

    // SAFETY: COM STA is initialized via `_com`; executes the target item on the live detected popup.
    let result = unsafe {
        match (popup, source) {
            (DetectedPopup::Hmenu(hwnd), "native_uia") => {
                let uia = CoCreateInstance::<_, IUIAutomation>(
                    &CUIAutomation,
                    None,
                    CLSCTX_INPROC_SERVER,
                )
                .map_err(|e| format!("UIAutomation başlatılamadı: {e}"))?;
                execute_uia_menu_item(&uia, hwnd, item, icon.pid)
            }
            (DetectedPopup::Hmenu(hwnd), _) => {
                execute_hmenu_item(hwnd, item, &icon, &target_dir, orig_cursor)
            }
            (DetectedPopup::UiaPopup(hwnd, popup_pid), _) => {
                let uia = CoCreateInstance::<_, IUIAutomation>(
                    &CUIAutomation,
                    None,
                    CLSCTX_INPROC_SERVER,
                )
                .map_err(|e| format!("UIAutomation başlatılamadı: {e}"))?;
                execute_uia_menu_item(&uia, hwnd, item, popup_pid)
            }
        }
    };

    if result.is_ok() {
        set_probe_diag("ok:exec");
    }
    result
}

/// Triggers the application's real native tray context menu directly at the user's cursor and
/// leaves it open for direct interaction (`< 5ms`, zero Explorer touch).
pub fn open_native_tray_menu(app: &BackgroundTrayApp) -> Result<(), String> {
    let icon = find_live_tray_icon_for_app(app).ok_or_else(|| {
        set_probe_diag("proxy_no_icon");
        "Canlı sistem tepsisi simgesi bulunamadı".to_string()
    })?;

    let _lock = TRAY_PROBE_MUTEX.lock();
    let _probe = ProbeGuard::new();
    let mut cursor_pt = POINT::default();
    // SAFETY: `cursor_pt` is a stack-allocated `POINT` out-parameter for `GetCursorPos`.
    unsafe {
        let _ = GetCursorPos(&mut cursor_pt);
    }
    // SAFETY: Posts tray context-menu callback to live proxy icon window.
    if !unsafe { send_tray_icon_context_menu(&icon, cursor_pt) } {
        set_probe_diag("callback_post_failed");
        return Err("Doğal tepsi menüsü çağrısı gönderilemedi".into());
    }
    set_probe_diag("ok:open_native");
    Ok(())
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn sample_app(id: &str, name: &str, exe: &str, tooltip: &str) -> BackgroundTrayApp {
        BackgroundTrayApp {
            id: id.into(),
            name: name.into(),
            executable_path: exe.into(),
            process_id: 1234,
            memory_mb: 42,
            subtitle: "VPN / Güvenlik".into(),
            tooltip: tooltip.into(),
            icon_uid: Some(129),
            icon_guid: None,
            is_promoted: false,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        }
    }

    #[test]
    fn parses_mnemonics_escaped_ampersands_quotes_and_shortcuts() {
        assert_eq!(
            parse_menu_label_and_shortcut("&Open FortiClient Console"),
            ("Open FortiClient Console".into(), "".into())
        );
        assert_eq!(
            parse_menu_label_and_shortcut("Save && &Exit\tCtrl+Q"),
            ("Save & Exit".into(), "Ctrl+Q".into())
        );
        assert_eq!(
            parse_menu_label_and_shortcut("Connect to \"CarrefourSA\""),
            ("Connect to \"CarrefourSA\"".into(), "".into())
        );
        assert_eq!(
            parse_menu_label_and_shortcut("&&&Settings\tCtrl+,"),
            ("&Settings".into(), "Ctrl+,".into())
        );
        assert_eq!(
            parse_menu_label_and_shortcut("Trailing&"),
            ("Trailing".into(), "".into())
        );
    }

    #[test]
    fn normalizes_leading_trailing_and_consecutive_separators() {
        let sep = |id: &str, idx: u32| TrayMenuItem {
            id: id.into(),
            kind: "separator".into(),
            menu_path: vec![idx],
            ..Default::default()
        };
        let item = |id: &str, idx: u32, label: &str| TrayMenuItem {
            id: id.into(),
            kind: "item".into(),
            label: label.into(),
            menu_path: vec![idx],
            ..Default::default()
        };

        let normalized = normalize_tray_menu_items(vec![
            sep("s0", 0),
            sep("s1", 1),
            item("i1", 2, "Open"),
            sep("s2", 3),
            sep("s3", 4),
            TrayMenuItem {
                id: "sub".into(),
                kind: "submenu".into(),
                label: "Profiles".into(),
                menu_path: vec![5],
                children: vec![sep("cs0", 0), item("ci0", 1, "Work"), sep("cs1", 2)],
                ..Default::default()
            },
            sep("s4", 6),
        ]);

        assert_eq!(normalized.len(), 3);
        assert_eq!(normalized[0].id, "i1");
        assert_eq!(normalized[0].menu_path, vec![2]);
        assert_eq!(normalized[1].kind, "separator");
        assert_eq!(normalized[2].id, "sub");
        assert_eq!(normalized[2].children.len(), 1);
        assert_eq!(normalized[2].children[0].menu_path, vec![1]);
    }

    #[test]
    fn fuzzy_button_matcher_scores_exact_prefix_and_rejects_unrelated() {
        let forti = sample_app(
            "tray-fortitray",
            "FortiClient",
            r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe",
            "FortiClient",
        );
        assert_eq!(score_tray_button_match(&forti, "FortiClient"), 1000);
        assert!(score_tray_button_match(&forti, "FortiClient - Connected") >= 450);
        assert_eq!(score_tray_button_match(&forti, "Bluetooth Aygıtları"), 0);

        let sec = sample_app(
            "tray-securityhealthsystray",
            "Windows Güvenliği",
            r"C:\Windows\System32\SecurityHealthSystray.exe",
            "",
        );
        assert!(
            score_tray_button_match(
                &sec,
                "Windows Güvenliği - Eylem gerekmiyor. Windows Güvenliği - Eylemler önerildi."
            ) >= 450
        );

        let teams = sample_app("tray-ms-teams", "Microsoft Teams", "ms-teams.exe", "");
        assert!(score_tray_button_match(&teams, "Teams") >= 450);

        let gp = sample_app("tray-pangpa", "GlobalProtect VPN", "PanGPA.exe", "");
        assert!(score_tray_button_match(&gp, "GlobalProtect Disconnected") >= 450);
        assert_eq!(score_tray_button_match(&gp, "FortiClient - Connected"), 0);
    }

    #[test]
    fn walk_hmenu_recursive_reads_real_win32_popup_menu() {
        use windows::core::PCWSTR;
        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(std::iter::once(0)).collect()
        }
        // SAFETY: Creates test popup menus, populates them with NUL-terminated UTF-16 labels,
        // walks them read-only, and destroys `root` (and attached `sub`) via `DestroyMenu`.
        unsafe {
            let root = CreatePopupMenu().expect("CreatePopupMenu root");
            let sub = CreatePopupMenu().expect("CreatePopupMenu sub");

            let open_w = wide("&Open FortiClient Console");
            let connect_w = wide("Connect to \"CarrefourSA\"\tCtrl+K");
            let sub_item_w = wide("Save && &Exit\tCtrl+Q");
            let sub_lbl_w = wide("&Profiles");

            AppendMenuW(root, MF_SEPARATOR, 0, PCWSTR::null()).unwrap();
            AppendMenuW(root, MF_STRING, 32770, PCWSTR(open_w.as_ptr())).unwrap();
            AppendMenuW(root, MF_SEPARATOR, 0, PCWSTR::null()).unwrap();
            AppendMenuW(root, MF_STRING, 32771, PCWSTR(connect_w.as_ptr())).unwrap();
            AppendMenuW(sub, MF_STRING, 32780, PCWSTR(sub_item_w.as_ptr())).unwrap();
            AppendMenuW(root, MF_POPUP, sub.0 as usize, PCWSTR(sub_lbl_w.as_ptr())).unwrap();

            let def_info = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STATE,
                fState: MFS_DEFAULT,
                ..Default::default()
            };
            SetMenuItemInfoW(root, 1, true, &def_info).unwrap();

            let chk_info = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STATE | MIIM_FTYPE,
                fType: MFT_RADIOCHECK,
                fState: MFS_CHECKED,
                ..Default::default()
            };
            SetMenuItemInfoW(root, 3, true, &chk_info).unwrap();

            let dis_info = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STATE,
                fState: MFS_DISABLED,
                ..Default::default()
            };
            SetMenuItemInfoW(sub, 0, true, &dis_info).unwrap();

            let mut next_id = 0usize;
            let items = walk_hmenu_recursive(root, &[], 0, &mut next_id);

            assert_eq!(items.len(), 4);
            assert_eq!(items[0].label, "Open FortiClient Console");
            assert_eq!(items[0].menu_path, vec![1]);
            assert!(items[0].is_default);
            assert_eq!(items[1].kind, "separator");
            assert_eq!(items[2].label, "Connect to \"CarrefourSA\"");
            assert_eq!(items[2].shortcut, "Ctrl+K");
            assert_eq!(items[2].command_id, 32771);
            assert_eq!(items[2].menu_path, vec![3]);
            assert!(items[2].checked);
            assert!(items[2].radio);
            assert_eq!(items[3].kind, "submenu");
            assert_eq!(items[3].children[0].label, "Save & Exit");
            assert_eq!(items[3].children[0].shortcut, "Ctrl+Q");
            assert!(items[3].children[0].disabled);
            assert_eq!(items[3].children[0].menu_path, vec![4, 0]);

            assert_eq!(resolve_leaf_hmenu_index(root, &items[2]), Some(3));
            let mut moved = items[2].clone();
            moved.menu_path = vec![0];
            assert_eq!(resolve_leaf_hmenu_index(root, &moved), Some(3));
            assert_eq!(resolve_leaf_hmenu_index(sub, &items[3].children[0]), None);

            let _ = DestroyMenu(root);
        }
    }

    #[test]
    fn tray_menu_item_and_snapshot_serialize_in_camel_case_roundtrip() {
        let snap = TrayAppMenuSnapshot {
            key: "tray-fortitray".into(),
            app_name: "FortiClient".into(),
            subtitle: "VPN / Güvenlik".into(),
            tooltip: "FortiClient".into(),
            process_id: 15244,
            source: TrayMenuSource::NativeHmenu.as_str().into(),
            has_native_popup: true,
            items: vec![TrayMenuItem {
                id: "tm-3".into(),
                kind: "item".into(),
                label: "Connect to \"CarrefourSA\"".into(),
                shortcut: "Ctrl+K".into(),
                command_id: 32771,
                menu_path: vec![3],
                checked: true,
                radio: false,
                disabled: false,
                is_default: true,
                children: Vec::new(),
            }],
        };

        let json = serde_json::to_string(&snap).unwrap();
        assert!(json.contains("\"appName\":\"FortiClient\""));
        assert!(json.contains("\"source\":\"native_hmenu\""));
        let roundtrip: TrayAppMenuSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, snap);
    }

    #[test]
    fn clamp_popup_pos_keeps_menu_inside_work_area() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        assert_eq!(
            clamp_popup_pos(POINT { x: 1900, y: 1030 }, 240, 300, work),
            (1680, 730)
        );
        assert_eq!(
            clamp_popup_pos(POINT { x: 10, y: 20 }, 240, 300, work),
            (10, 20)
        );
    }

    #[test]
    #[ignore = "Interacts with live desktop tray proxy; run explicitly with --ignored --nocapture"]
    fn live_forticlient_tray_discovery_and_menu_capture() {
        use crate::appbar::find_explorer_tray_wnd;
        use crate::tray_proxy::{snapshot_live_tray_icons, start_tray_proxy, stop_tray_proxy};
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

        // SAFETY: Locates Explorer's taskbar window read-only for the live integration test.
        let exp_tray = unsafe { find_explorer_tray_wnd() };
        // SAFETY: `exp_tray` is checked non-null before querying visibility.
        let exp_was_vis = !exp_tray.0.is_null() && unsafe { IsWindowVisible(exp_tray).as_bool() };
        if !exp_tray.0.is_null() && exp_was_vis {
            // SAFETY: Temporarily hides Explorer's taskbar during the manual ignored test and restores it at exit.
            unsafe {
                let _ = ShowWindow(exp_tray, SW_HIDE);
            }
            std::thread::sleep(Duration::from_millis(60));
        }

        let started = start_tray_proxy();
        assert!(started, "start_tray_proxy must succeed");
        let wait_deadline = Instant::now() + Duration::from_millis(3000);
        while Instant::now() < wait_deadline {
            let cur = snapshot_live_tray_icons();
            if cur
                .iter()
                .any(|ic| ic.exe_stem == "fortitray" && ic.callback_msg != 0)
                && cur.len() >= 7
            {
                std::thread::sleep(Duration::from_millis(200));
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        let live_icons = snapshot_live_tray_icons();
        eprintln!("PROXY_LIVE_ICONS count={}", live_icons.len());
        for ic in &live_icons {
            eprintln!(
                "  ICON pid={} stem='{}' hwnd=0x{:X} uid={} cbMsg=0x{:X} ver={} hidden={} icon_b64={} tip='{}'",
                ic.pid,
                ic.exe_stem,
                ic.hwnd,
                ic.uid,
                ic.callback_msg,
                ic.version,
                ic.hidden,
                ic.icon_b64.as_ref().map_or(0, String::len),
                ic.tooltip
            );
        }

        let trays = crate::privacy_and_metrics::query_background_tray_apps(&HashSet::new());
        let forti = trays
            .iter()
            .find(|t| t.id == "tray-fortitray" || t.name.eq_ignore_ascii_case("FortiClient"))
            .expect("FortiClient should be discovered");

        let forti_icon = find_live_tray_icon_for_app(forti)
            .expect("FortiClient live proxy icon must be captured via WM_COPYDATA");
        assert!(
            forti_icon.callback_msg != 0,
            "callback_msg must be captured"
        );
        assert_eq!(forti_icon.uid, 129, "FortiClient UID should be 129");

        // Verify Explorer's Shell_TrayWnd and TopLevelWindowForOverflowXamlIsland stay hidden!
        // SAFETY: `exp_tray` is checked non-null before querying visibility.
        let exp_vis_before =
            !exp_tray.0.is_null() && unsafe { IsWindowVisible(exp_tray).as_bool() };
        let t0 = Instant::now();
        let mut t_items_ms = 0u128;
        let mut cb_count = 0usize;
        let snap = query_tray_app_menu_streaming(forti, true, |_s, _d| {
            cb_count += 1;
            t_items_ms = t0.elapsed().as_millis();
        });
        let t_total_ms = t0.elapsed().as_millis();
        // SAFETY: `exp_tray` is checked non-null before querying visibility.
        let exp_vis_after = !exp_tray.0.is_null() && unsafe { IsWindowVisible(exp_tray).as_bool() };

        let mut ov_vis = false;
        // SAFETY: `ov_vis` lives on the stack across the synchronous `EnumWindows` check.
        unsafe {
            unsafe extern "system" fn chk_ov(h: HWND, lp: LPARAM) -> BOOL {
                // SAFETY: `lp` points to stack `ov_vis` for the synchronous duration of `EnumWindows`.
                unsafe {
                    if get_window_class(h) == "TopLevelWindowForOverflowXamlIsland"
                        && IsWindowVisible(h).as_bool()
                    {
                        *(lp.0 as *mut bool) = true;
                        return BOOL(0);
                    }
                }
                BOOL(1)
            }
            let _ = EnumWindows(Some(chk_ov), LPARAM(&mut ov_vis as *mut _ as isize));
        }

        eprintln!(
            "PROXY_FORTI_MENU: t_to_items_ms={t_items_ms} t_total_ms={t_total_ms} diag='{}' source={} has_native_popup={} items={} exp_vis_before={exp_vis_before} exp_vis_after={exp_vis_after} ov_vis={ov_vis}",
            last_tray_probe_diag(),
            snap.source,
            snap.has_native_popup,
            snap.items.len()
        );
        for it in &snap.items {
            eprintln!(
                "  [{}] kind={} cmd={} path={:?} label='{}'",
                it.id, it.kind, it.command_id, it.menu_path, it.label
            );
        }

        assert_eq!(cb_count, 1, "on_ready must fire exactly once");
        assert!(
            !exp_vis_after,
            "Explorer Shell_TrayWnd must NEVER be shown by proxy capture"
        );
        assert!(
            !ov_vis,
            "TopLevelWindowForOverflowXamlIsland must NEVER be opened"
        );
        assert!(
            snap.items.len() >= 3,
            "Must capture real FortiClient items via proxy"
        );

        // Probe GlobalProtect / Windows Güvenliği if captured via proxy.
        for id in ["tray-securityhealthsystray", "tray-pangpa"] {
            if let Some(app) = trays.iter().find(|t| t.id == id) {
                let before_dlg: HashSet<isize> = snapshot_visible_popups()
                    .into_iter()
                    .map(|(h, _, _)| h)
                    .collect();
                let t1 = Instant::now();
                let snap_c = query_tray_app_menu(app);
                let dt = t1.elapsed().as_millis();
                eprintln!(
                    "PROXY_OTHER ({}): t_ms={dt} diag='{}' source={} has_native_popup={} items={}",
                    app.name,
                    last_tray_probe_diag(),
                    snap_c.source,
                    snap_c.has_native_popup,
                    snap_c.items.len()
                );
                for it in &snap_c.items {
                    eprintln!("  [{}] cmd={} label='{}'", it.id, it.command_id, it.label);
                }
                if snap_c.source == "native_opened" {
                    // Close custom dialog politely after verifying so desktop stays tidy.
                    for (raw, pid, _) in snapshot_visible_popups() {
                        if !before_dlg.contains(&raw) && pid == app.process_id {
                            // SAFETY: Dismisses the test-opened popup window belonging to `app.process_id`.
                            unsafe { dismiss_popup_window(HWND(raw as *mut _), pid) };
                        }
                    }
                }
            }
        }

        stop_tray_proxy();
        if !exp_tray.0.is_null() && exp_was_vis {
            // SAFETY: Restores Explorer's taskbar visibility captured at the start of the test.
            unsafe {
                let _ = ShowWindow(
                    exp_tray,
                    windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
                );
            }
        }
        let _ = w!("Shell_TrayWnd");
    }
}
