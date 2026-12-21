use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aurora_core::{BackgroundTrayApp, TrayAppMenuSnapshot, TrayMenuItem, TrayMenuSource};
use parking_lot::Mutex;
use windows::core::{w, BSTR, VARIANT};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationTogglePattern, TreeScope_Children, TreeScope_Descendants,
    UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_InvokePatternId,
    UIA_MenuControlTypeId, UIA_MenuItemControlTypeId, UIA_SeparatorControlTypeId,
    UIA_TogglePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEINPUT, VK_ESCAPE, VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetMenuItemCount, GetMenuItemInfoW, GetMenuItemRect, GetWindowRect, GetWindowThreadProcessId,
    IsWindow, IsWindowVisible, PostMessageW, SendMessageTimeoutW, SetCursorPos, SetWindowPos,
    ShowWindow, HMENU, MENUITEMINFOW, MFS_CHECKED, MFS_DEFAULT, MFS_DISABLED, MFS_GRAYED,
    MFT_RADIOCHECK, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU,
    SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE,
    WM_CANCELMODE, WM_KEYDOWN, WM_KEYUP,
};
#[cfg(test)]
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, SetMenuItemInfoW, MF_POPUP, MF_SEPARATOR,
    MF_STRING,
};

use crate::privacy_and_metrics::extract_exe_stem;
use crate::windows_catalog::query_process_image;

const MN_GETHMENU: u32 = 0x01E1;
const MN_SELECTITEM: u32 = 0x01E5;
const MAX_MENU_DEPTH: usize = 3;
const MAX_ITEMS_PER_LEVEL: usize = 64;
const MAX_MENU_STRING_CHARS: usize = 512;
const MIN_BUTTON_MATCH_SCORE: i32 = 450;
const OVERFLOW_WAIT_TIMEOUT: Duration = Duration::from_millis(350);
const POPUP_WAIT_TIMEOUT: Duration = Duration::from_millis(500);
const POLL_INTERVAL: Duration = Duration::from_millis(15);

static TRAY_PROBE_ACTIVE: AtomicBool = AtomicBool::new(false);
static TRAY_PROBE_MUTEX: Mutex<()> = Mutex::new(());

/// Returns `true` while Aurora is actively probing or executing a native Windows system tray menu.
/// Callers in `aurora-app` use this to pause `Shell_TrayWnd` suppression, `ExternalClick`, and
/// `Deactivated` auto-close during the short UI Automation probe window.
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
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

struct CursorGuard(Option<POINT>);

impl CursorGuard {
    fn save() -> Self {
        let mut pt = POINT::default();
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

    fn original(&self) -> Option<POINT> {
        self.0
    }

    fn restore_now(&mut self) {
        if let Some(pt) = self.0.take() {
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

struct TrayVisibilityGuard {
    hwnd: HWND,
    was_hidden: bool,
}

impl TrayVisibilityGuard {
    fn ensure_visible() -> Self {
        let hwnd = unsafe { FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default() };
        if hwnd.0.is_null() {
            return Self {
                hwnd,
                was_hidden: false,
            };
        }
        let was_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        if !was_visible {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            std::thread::sleep(Duration::from_millis(75));
        }
        Self {
            hwnd,
            was_hidden: !was_visible,
        }
    }

    fn restore_now(&mut self) {
        if self.was_hidden && !self.hwnd.0.is_null() {
            self.was_hidden = false;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for TrayVisibilityGuard {
    fn drop(&mut self) {
        self.restore_now();
    }
}

struct OverflowGuard {
    opened_by_us: bool,
}

unsafe extern "system" fn post_esc_to_child_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
    let _ = PostMessageW(hwnd, WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0x0001_0001));
    let _ = PostMessageW(hwnd, WM_KEYUP, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0xC001_0001u32 as isize));
    BOOL(1)
}

impl OverflowGuard {
    fn none() -> Self {
        Self { opened_by_us: false }
    }

    fn mark_opened(&mut self) {
        self.opened_by_us = true;
    }

    fn close_now(&mut self) {
        if !self.opened_by_us {
            return;
        }
        self.opened_by_us = false;
        unsafe {
            let overflow = find_overflow_hwnd();
            if overflow.0.is_null() || !IsWindowVisible(overflow).as_bool() {
                return;
            }
            // On Win11 26320, TopLevelWindowForOverflowXamlIsland hosts XAML input in child
            // DesktopWindowContentBridge/InputSite windows; posting VK_ESCAPE with scan code
            // to the children closes the flyout reliably without disturbing a foreign #32768 menu.
            let _ = PostMessageW(overflow, WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0x0001_0001));
            let _ = PostMessageW(overflow, WM_KEYUP, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0xC001_0001u32 as isize));
            let _ = EnumChildWindows(overflow, Some(post_esc_to_child_proc), LPARAM(0));
            let deadline = Instant::now() + Duration::from_millis(240);
            while Instant::now() < deadline {
                if !IsWindowVisible(overflow).as_bool() {
                    return;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            // Fallback: toggle the Explorer overflow chevron via UIA InvokePattern only if still visible.
            if IsWindowVisible(overflow).as_bool() {
                if let Ok(uia) =
                    CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                {
                    let tray_hwnd = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
                    if !tray_hwnd.0.is_null() {
                        if let Ok(tray_el) = uia.ElementFromHandle(tray_hwnd) {
                            if let Some(chevron) = find_first_by_automation_id(&uia, &tray_el, "SystemTrayIcon") {
                                if let Ok(inv) =
                                    chevron.GetCurrentPatternAs::<IUIAutomationInvokePattern>(
                                        UIA_InvokePatternId,
                                    )
                                {
                                    let _ = inv.Invoke();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Drop for OverflowGuard {
    fn drop(&mut self) {
        self.close_now();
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
            // Single '&' marks the Win32 mnemonic underline and is stripped for clean display.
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
    ch.is_whitespace() || matches!(ch, '-' | '–' | '—' | '·' | ':' | '(' | ')' | '[' | ']' | '|' | '/' | '\\' | ',' | '.')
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
        let before_ok = haystack[..idx].chars().next_back().is_none_or(is_boundary_char);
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
        "app", "tray", "client", "helper", "windows", "service", "host", "agent", "desktop",
        "microsoft", "system", "main", "root", "exe", "icon", "overlay", "vpn", "update",
        "updater", "background", "server", "player", "control", "manager", "panel", "settings",
    ];
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|tok| tok.chars().count() >= 3 && !GENERIC.contains(tok))
        .collect()
}

/// Scores how confidently a live Explorer `NotifyItemIcon` UIA `Name` matches `app`.
/// Returns `0` for unrelated buttons; callers require `>= MIN_BUTTON_MATCH_SCORE` before clicking.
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
    // Handle multi-word friendly names whose distinct trailing token matches the short tray label
    // (e.g. app.name = "Microsoft Teams", button_name = "Teams").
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
#[derive(Debug, Clone)]
enum RawMenuNode {
    Separator { index: u32 },
    Item {
        index: u32,
        raw_text: String,
        command_id: u32,
        checked: bool,
        radio: bool,
        disabled: bool,
        is_default: bool,
        children: Option<Vec<RawMenuNode>>,
    },
}

#[cfg(test)]
fn build_menu_items_from_raw(
    nodes: &[RawMenuNode],
    parent_path: &[u32],
    depth: usize,
    next_id: &mut usize,
) -> Vec<TrayMenuItem> {
    if depth > MAX_MENU_DEPTH {
        return Vec::new();
    }
    let mut out = Vec::new();
    for node in nodes.iter().take(MAX_ITEMS_PER_LEVEL) {
        match node {
            RawMenuNode::Separator { index } => {
                let mut path = parent_path.to_vec();
                path.push(*index);
                let id = format!("tm-{}", *next_id);
                *next_id += 1;
                out.push(TrayMenuItem {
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
            }
            RawMenuNode::Item {
                index,
                raw_text,
                command_id,
                checked,
                radio,
                disabled,
                is_default,
                children,
            } => {
                let mut path = parent_path.to_vec();
                path.push(*index);
                let (label, shortcut) = parse_menu_label_and_shortcut(raw_text);
                let id = format!("tm-{}", *next_id);
                *next_id += 1;
                let (kind, built_children) = if let Some(sub) = children {
                    let ch = if depth < MAX_MENU_DEPTH {
                        build_menu_items_from_raw(sub, &path, depth + 1, next_id)
                    } else {
                        Vec::new()
                    };
                    ("submenu".to_string(), ch)
                } else {
                    ("item".to_string(), Vec::new())
                };
                out.push(TrayMenuItem {
                    id,
                    kind,
                    label,
                    shortcut,
                    command_id: *command_id,
                    menu_path: path,
                    checked: *checked,
                    radio: *radio,
                    disabled: *disabled,
                    is_default: *is_default,
                    children: built_children,
                });
            }
        }
    }
    normalize_tray_menu_items(out)
}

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
    let len = GetClassNameW(hwnd, &mut buf) as usize;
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
    BOOL(1)
}

fn snapshot_visible_popups() -> Vec<(isize, u32, String)> {
    let mut ctx = EnumVisiblePopupsCtx { items: Vec::new() };
    unsafe {
        let _ = EnumWindows(
            Some(enum_visible_popups_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    ctx.items
}

fn is_target_family_pid(pid: u32, target_pid: u32, target_stem: &str) -> bool {
    if pid == 0 {
        return false;
    }
    if target_pid != 0 && pid == target_pid {
        return true;
    }
    if !target_stem.is_empty() {
        let (live_stem, _) = query_process_image(pid);
        if !live_stem.is_empty() && live_stem.eq_ignore_ascii_case(target_stem) {
            return true;
        }
    }
    false
}

fn target_exe_stem(app: &BackgroundTrayApp) -> String {
    let src = if !app.executable_path.trim().is_empty() {
        app.executable_path.as_str()
    } else if let Some(s) = app.id.strip_prefix("tray-") {
        s
    } else {
        app.name.as_str()
    };
    extract_exe_stem(src).to_ascii_lowercase()
}

unsafe fn find_first_by_automation_id(
    uia: &IUIAutomation,
    root: &IUIAutomationElement,
    automation_id: &str,
) -> Option<IUIAutomationElement> {
    let val = VARIANT::from(BSTR::from(automation_id));
    let cond = uia
        .CreatePropertyCondition(UIA_AutomationIdPropertyId, &val)
        .ok()?;
    root.FindFirst(TreeScope_Descendants, &cond).ok()
}

unsafe fn find_best_notify_button_in(
    uia: &IUIAutomation,
    root: &IUIAutomationElement,
    app: &BackgroundTrayApp,
) -> Option<(i32, IUIAutomationElement, RECT)> {
    let val = VARIANT::from(BSTR::from("NotifyItemIcon"));
    let cond = uia
        .CreatePropertyCondition(UIA_AutomationIdPropertyId, &val)
        .ok()?;
    let arr = root.FindAll(TreeScope_Descendants, &cond).ok()?;
    let count = arr.Length().ok()?;
    let mut best: Option<(i32, IUIAutomationElement, RECT)> = None;
    for i in 0..count {
        let Ok(el) = arr.GetElement(i) else { continue };
        let Ok(name_bstr) = el.CurrentName() else {
            continue;
        };
        let score = score_tray_button_match(app, &name_bstr.to_string());
        if score < MIN_BUTTON_MATCH_SCORE {
            continue;
        }
        let Ok(rect) = el.CurrentBoundingRectangle() else {
            continue;
        };
        if rect.right <= rect.left || rect.bottom <= rect.top {
            continue;
        }
        if best.as_ref().is_none_or(|(s, _, _)| score > *s) {
            best = Some((score, el, rect));
        }
    }
    best
}

struct FindOverflowCtx {
    visible: isize,
    any: isize,
}

unsafe extern "system" fn find_overflow_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if get_window_class(hwnd) == "TopLevelWindowForOverflowXamlIsland" {
        let ctx = &mut *(lparam.0 as *mut FindOverflowCtx);
        if IsWindowVisible(hwnd).as_bool() {
            ctx.visible = hwnd.0 as isize;
            return BOOL(0);
        }
        if ctx.any == 0 {
            ctx.any = hwnd.0 as isize;
        }
    }
    BOOL(1)
}

/// Locates Explorer's `TopLevelWindowForOverflowXamlIsland` via `EnumWindows`
/// (on Win11 26320 `FindWindowW` can return NULL for this window band).
fn find_overflow_hwnd() -> HWND {
    let mut ctx = FindOverflowCtx { visible: 0, any: 0 };
    unsafe {
        let _ = EnumWindows(
            Some(find_overflow_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    let raw = if ctx.visible != 0 { ctx.visible } else { ctx.any };
    HWND(raw as *mut _)
}

unsafe fn locate_tray_button(
    uia: &IUIAutomation,
    app: &BackgroundTrayApp,
    overflow_guard: &mut OverflowGuard,
) -> Option<RECT> {
    let tray_hwnd = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
    if tray_hwnd.0.is_null() {
        return None;
    }
    let tray_el = uia.ElementFromHandle(tray_hwnd).ok()?;

    // 1. Check promoted icons directly in Shell_TrayWnd.
    if let Some((_score, _el, rect)) = find_best_notify_button_in(uia, &tray_el, app) {
        return Some(rect);
    }

    // 2. If overflow flyout is already visible, search it immediately.
    let overflow_existing = find_overflow_hwnd();
    if !overflow_existing.0.is_null() && IsWindowVisible(overflow_existing).as_bool() {
        if let Ok(ov_el) = uia.ElementFromHandle(overflow_existing) {
            if let Some((_score, _el, rect)) = find_best_notify_button_in(uia, &ov_el, app) {
                return Some(rect);
            }
        }
    }

    // 3. Otherwise invoke the overflow chevron (SystemTrayIcon) and poll for the XAML flyout.
    let chevron = find_first_by_automation_id(uia, &tray_el, "SystemTrayIcon")?;
    let inv = chevron
        .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
        .ok()?;
    inv.Invoke().ok()?;
    overflow_guard.mark_opened();

    let deadline = Instant::now() + OVERFLOW_WAIT_TIMEOUT;
    while Instant::now() < deadline {
        let ov_hwnd = find_overflow_hwnd();
        if !ov_hwnd.0.is_null() && IsWindowVisible(ov_hwnd).as_bool() {
            if let Ok(ov_el) = uia.ElementFromHandle(ov_hwnd) {
                if let Some((_score, _el, rect)) = find_best_notify_button_in(uia, &ov_el, app) {
                    return Some(rect);
                }
            }
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    None
}

unsafe fn send_right_click_at(rect: RECT) -> bool {
    let cx = rect.left + (rect.right - rect.left) / 2;
    let cy = rect.top + (rect.bottom - rect.top) / 2;
    if SetCursorPos(cx, cy).is_err() {
        return false;
    }
    std::thread::sleep(Duration::from_millis(25));
    let down = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: MOUSEEVENTF_RIGHTDOWN,
                ..Default::default()
            },
        },
    };
    let up = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: MOUSEEVENTF_RIGHTUP,
                ..Default::default()
            },
        },
    };
    let sent_down = SendInput(&[down], std::mem::size_of::<INPUT>() as i32);
    std::thread::sleep(Duration::from_millis(25));
    let sent_up = SendInput(&[up], std::mem::size_of::<INPUT>() as i32);
    sent_down == 1 && sent_up == 1
}

unsafe fn send_left_click_at(x: i32, y: i32) -> bool {
    if SetCursorPos(x, y).is_err() {
        return false;
    }
    std::thread::sleep(Duration::from_millis(20));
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

#[derive(Debug, Clone, Copy)]
enum DetectedPopup {
    Hmenu(HWND),
    UiaPopup(HWND),
}

fn wait_for_new_popup(
    before: &HashSet<isize>,
    app: &BackgroundTrayApp,
    target_stem: &str,
) -> Option<DetectedPopup> {
    let start = Instant::now();
    let deadline = start + POPUP_WAIT_TIMEOUT;
    let target_pid = app.process_id;

    while Instant::now() < deadline {
        let now_windows = snapshot_visible_popups();

        // Priority 1: newly visible #32768 menu owned by target PID / exe family.
        for &(raw, pid, ref cls) in &now_windows {
            if !before.contains(&raw)
                && cls == "#32768"
                && is_target_family_pid(pid, target_pid, target_stem)
            {
                return Some(DetectedPopup::Hmenu(HWND(raw as *mut _)));
            }
        }

        // Priority 2: newly visible #32768 menu from a helper/broker process (skip Explorer unless target is Explorer).
        for &(raw, pid, ref cls) in &now_windows {
            if !before.contains(&raw) && cls == "#32768" {
                let (live_stem, _) = query_process_image(pid);
                if target_stem == "explorer" || !live_stem.eq_ignore_ascii_case("explorer") {
                    return Some(DetectedPopup::Hmenu(HWND(raw as *mut _)));
                }
            }
        }

        // Priority 3: after a short grace period for #32768, accept newly visible target-family non-#32768 popup (Qt/WPF/WinUI3).
        if start.elapsed() >= Duration::from_millis(120) {
            for &(raw, pid, ref cls) in &now_windows {
                if !before.contains(&raw)
                    && cls != "#32768"
                    && is_target_family_pid(pid, target_pid, target_stem)
                {
                    return Some(DetectedPopup::UiaPopup(HWND(raw as *mut _)));
                }
            }
        }

        std::thread::sleep(POLL_INTERVAL);
    }
    None
}

unsafe fn query_hmenu_from_hwnd(menu_hwnd: HWND) -> Option<HMENU> {
    let mut result = 0usize;
    let ok = SendMessageTimeoutW(
        menu_hwnd,
        MN_GETHMENU,
        WPARAM(0),
        LPARAM(0),
        SMTO_ABORTIFHUNG,
        250,
        Some(&mut result),
    );
    if ok.0 != 0 && result != 0 {
        Some(HMENU(result as *mut _))
    } else {
        None
    }
}

unsafe fn read_hmenu_item_raw(hmenu: HMENU, index: u32) -> Option<(u32, u32, u32, HMENU, String)> {
    let mut info = MENUITEMINFOW {
        cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING | MIIM_SUBMENU,
        ..Default::default()
    };
    if GetMenuItemInfoW(hmenu, index, true, &mut info).is_err() {
        return None;
    }
    let text = if (info.fType.0 & MFT_SEPARATOR.0) != 0 || info.cch == 0 {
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
    Some((info.fType.0, info.fState.0, info.wID, info.hSubMenu, text))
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
            // Unwrap nested Menu wrapper container transparently.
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

unsafe fn extract_uia_items_from_hwnd(uia: &IUIAutomation, hwnd: HWND) -> Vec<TrayMenuItem> {
    let Ok(root) = uia.ElementFromHandle(hwnd) else {
        return Vec::new();
    };
    let mut next_id = 0usize;
    let direct = walk_uia_menu_recursive(uia, &root, &[], 0, &mut next_id);
    if !direct.is_empty() {
        return direct;
    }
    // Some Qt/WPF/WinUI3 popups nest MenuItem controls beneath wrapper panes.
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

unsafe fn dismiss_popup_window(menu_hwnd: HWND, expected_pid: u32) {
    if menu_hwnd.0.is_null() || !IsWindow(menu_hwnd).as_bool() {
        return;
    }
    let _ = PostMessageW(menu_hwnd, WM_CANCELMODE, WPARAM(0), LPARAM(0));
    let deadline = Instant::now() + Duration::from_millis(80);
    while Instant::now() < deadline {
        if !IsWindow(menu_hwnd).as_bool() || !IsWindowVisible(menu_hwnd).as_bool() {
            return;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    let _ = PostMessageW(menu_hwnd, WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
    let _ = PostMessageW(menu_hwnd, WM_KEYUP, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
    std::thread::sleep(Duration::from_millis(40));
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

/// Captures a live Windows 11 system tray app's context menu via UI Automation + documented
/// Win32 `#32768` / `MN_GETHMENU` APIs (or UIA `MenuItem` fallback for Qt/WPF/WinUI3 popups),
/// then cleanly dismisses the popup and restores cursor/overflow/taskbar visibility.
///
/// When no native items can be extracted, returns `source = "fallback"` (with `items = []`);
/// callers may attach `crate::jump_lists::query_app_jump_list` items if desired.
pub fn query_tray_app_menu(app: &BackgroundTrayApp) -> TrayAppMenuSnapshot {
    let _lock = TRAY_PROBE_MUTEX.lock();
    let _probe = ProbeGuard::new();
    let _com = unsafe { ComGuard::init_sta() };
    let mut cursor_guard = CursorGuard::save();
    let mut vis_guard = TrayVisibilityGuard::ensure_visible();
    let mut overflow_guard = OverflowGuard::none();

    let uia = match unsafe {
        CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
    } {
        Ok(u) => u,
        Err(_) => return empty_fallback_snapshot(app, false),
    };

    let Some(btn_rect) = (unsafe { locate_tray_button(&uia, app, &mut overflow_guard) }) else {
        return empty_fallback_snapshot(app, false);
    };

    let before: HashSet<isize> = snapshot_visible_popups()
        .into_iter()
        .map(|(h, _, _)| h)
        .collect();
    let target_stem = target_exe_stem(app);

    let clicked = unsafe { send_right_click_at(btn_rect) };
    if clicked {
        // Brief settle so Explorer's XAML island hit-tests RIGHTUP before cursor jumps back.
        std::thread::sleep(Duration::from_millis(35));
    }
    cursor_guard.restore_now();
    if !clicked {
        return empty_fallback_snapshot(app, true);
    }

    let Some(popup) = wait_for_new_popup(&before, app, &target_stem) else {
        return empty_fallback_snapshot(app, true);
    };

    let mut snap = empty_fallback_snapshot(app, true);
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
                    let uia_items = extract_uia_items_from_hwnd(&uia, menu_hwnd);
                    if !uia_items.is_empty() {
                        snap.source = TrayMenuSource::NativeUia.as_str().into();
                        snap.items = uia_items;
                    }
                }
                dismiss_popup_window(menu_hwnd, app.process_id);
            }
            DetectedPopup::UiaPopup(menu_hwnd) => {
                let uia_items = extract_uia_items_from_hwnd(&uia, menu_hwnd);
                if !uia_items.is_empty() {
                    snap.source = TrayMenuSource::NativeUia.as_str().into();
                    snap.items = uia_items;
                }
                dismiss_popup_window(menu_hwnd, app.process_id);
            }
        }
    }

    overflow_guard.close_now();
    vis_guard.restore_now();
    snap
}

unsafe fn resolve_leaf_hmenu_index(hmenu: HMENU, target: &TrayMenuItem) -> Option<u32> {
    let count_raw = GetMenuItemCount(hmenu);
    if count_raw <= 0 {
        return None;
    }
    let count = (count_raw as usize).min(MAX_ITEMS_PER_LEVEL) as u32;
    let target_label_norm = target.label.trim().to_lowercase();

    // 1. Check original index first when command_id or label still matches.
    if let Some(&orig_idx) = target.menu_path.last() {
        if orig_idx < count {
            if let Some((ftype, fstate, cmd_id, _, raw_text)) = read_hmenu_item_raw(hmenu, orig_idx) {
                if (ftype & MFT_SEPARATOR.0) == 0 && (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) == 0
                {
                    let (lbl, _) = parse_menu_label_and_shortcut(&raw_text);
                    let id_ok = target.command_id != 0 && cmd_id == target.command_id;
                    let lbl_ok =
                        !target_label_norm.is_empty() && lbl.trim().to_lowercase() == target_label_norm;
                    if id_ok || lbl_ok {
                        return Some(orig_idx);
                    }
                }
            }
        }
    }

    // 2. Dynamic menu reordered: require exact command_id + label match first.
    if target.command_id != 0 && !target_label_norm.is_empty() {
        for idx in 0..count {
            if let Some((ftype, fstate, cmd_id, _, raw_text)) = read_hmenu_item_raw(hmenu, idx) {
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

    // 3. Fallback: exact normalized label match (non-separator, enabled).
    if !target_label_norm.is_empty() {
        for idx in 0..count {
            if let Some((ftype, fstate, _, _, raw_text)) = read_hmenu_item_raw(hmenu, idx) {
                if (ftype & MFT_SEPARATOR.0) == 0 && (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) == 0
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

unsafe fn dismiss_popup_pair(cur_hwnd: HWND, root_hwnd: HWND, expected_pid: u32) {
    dismiss_popup_window(cur_hwnd, expected_pid);
    if root_hwnd != cur_hwnd {
        dismiss_popup_window(root_hwnd, expected_pid);
    }
}

unsafe fn execute_hmenu_item(
    root_hwnd: HWND,
    item: &TrayMenuItem,
    app: &BackgroundTrayApp,
    target_stem: &str,
    orig_cursor: Option<POINT>,
) -> Result<(), String> {
    if item.menu_path.is_empty() {
        dismiss_popup_window(root_hwnd, app.process_id);
        return Err("Boş menü yolu".into());
    }
    let mut cur_hwnd = root_hwnd;

    // Walk intermediate submenus via MN_SELECTITEM + VK_RIGHT.
    for &sub_idx in &item.menu_path[..item.menu_path.len() - 1] {
        let Some(cur_hmenu) = query_hmenu_from_hwnd(cur_hwnd) else {
            dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
            return Err("HMENU alınamadı".to_string());
        };
        let Some((ftype, fstate, _, submenu, _)) = read_hmenu_item_raw(cur_hmenu, sub_idx) else {
            dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
            return Err("Alt menü öğesi bulunamadı".into());
        };
        if (ftype & MFT_SEPARATOR.0) != 0
            || (fstate & (MFS_DISABLED.0 | MFS_GRAYED.0)) != 0
            || submenu.0.is_null()
        {
            dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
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
        std::thread::sleep(Duration::from_millis(20));
        let _ = PostMessageW(cur_hwnd, WM_KEYDOWN, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));
        let _ = PostMessageW(cur_hwnd, WM_KEYUP, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));

        let deadline = Instant::now() + Duration::from_millis(300);
        let mut next_hwnd = None;
        while Instant::now() < deadline {
            let now_popups = snapshot_visible_popups();
            for &(raw, pid, ref cls) in &now_popups {
                if !before_sub.contains(&raw)
                    && cls == "#32768"
                    && is_target_family_pid(pid, app.process_id, target_stem)
                {
                    next_hwnd = Some(HWND(raw as *mut _));
                    break;
                }
            }
            if next_hwnd.is_some() {
                break;
            }
            for &(raw, _, ref cls) in &now_popups {
                if !before_sub.contains(&raw) && cls == "#32768" {
                    next_hwnd = Some(HWND(raw as *mut _));
                    break;
                }
            }
            if next_hwnd.is_some() {
                break;
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        cur_hwnd = match next_hwnd {
            Some(h) => h,
            None => {
                dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
                return Err("Alt menü açılamadı".into());
            }
        };
    }

    let Some(leaf_hmenu) = query_hmenu_from_hwnd(cur_hwnd) else {
        dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
        return Err("Hedef HMENU alınamadı".to_string());
    };
    let Some(resolved_idx) = resolve_leaf_hmenu_index(leaf_hmenu, item) else {
        dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
        return Err("Menü öğesi değişti veya devre dışı".into());
    };

    // Select via MN_SELECTITEM + confirm via VK_RETURN so user32!xxxMenuWindowProc executes
    // BOTH TrackPopupMenuEx(TPM_RETURNCMD) and classic WM_COMMAND tray handlers.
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
    std::thread::sleep(Duration::from_millis(20));
    let _ = PostMessageW(cur_hwnd, WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
    let _ = PostMessageW(cur_hwnd, WM_KEYUP, WPARAM(VK_RETURN.0 as usize), LPARAM(0));

    let deadline = Instant::now() + Duration::from_millis(120);
    while Instant::now() < deadline {
        if !IsWindow(cur_hwnd).as_bool() || !IsWindowVisible(cur_hwnd).as_bool() {
            return Ok(());
        }
        std::thread::sleep(POLL_INTERVAL);
    }

    // Fallback: physical click on the resolved leaf item rect if VK_RETURN did not trigger it.
    let mut rc = RECT::default();
    if GetMenuItemRect(HWND::default(), leaf_hmenu, resolved_idx, &mut rc).is_ok()
        && rc.right > rc.left
        && rc.bottom > rc.top
    {
        let mut click_cursor = CursorGuard::with_fallback(orig_cursor);
        let clicked = send_left_click_at(
            rc.left + (rc.right - rc.left) / 2,
            rc.top + (rc.bottom - rc.top) / 2,
        );
        if clicked {
            std::thread::sleep(Duration::from_millis(35));
        }
        click_cursor.restore_now();
        std::thread::sleep(Duration::from_millis(60));
        if !IsWindow(cur_hwnd).as_bool() || !IsWindowVisible(cur_hwnd).as_bool() {
            return Ok(());
        }
    }

    dismiss_popup_pair(cur_hwnd, root_hwnd, app.process_id);
    Ok(())
}

unsafe fn execute_uia_menu_item(
    uia: &IUIAutomation,
    menu_hwnd: HWND,
    item: &TrayMenuItem,
    app: &BackgroundTrayApp,
) -> Result<(), String> {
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
        dismiss_popup_window(menu_hwnd, app.process_id);
        return Err("UIA menü öğesi bulunamadı".into());
    };
    if !el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true) {
        dismiss_popup_window(menu_hwnd, app.process_id);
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
    dismiss_popup_window(menu_hwnd, app.process_id);
    Err("UIA öğesi çalıştırılabilir desen desteklemiyor".into())
}

/// Re-opens the live native system tray menu for `app` and executes `item` safely.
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

    let _lock = TRAY_PROBE_MUTEX.lock();
    let _probe = ProbeGuard::new();
    let _com = unsafe { ComGuard::init_sta() };
    let mut cursor_guard = CursorGuard::save();
    let orig_cursor = cursor_guard.original();
    let mut vis_guard = TrayVisibilityGuard::ensure_visible();
    let mut overflow_guard = OverflowGuard::none();

    let uia = unsafe {
        CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
    }
    .map_err(|e| format!("UIAutomation başlatılamadı: {e}"))?;

    let btn_rect = unsafe { locate_tray_button(&uia, app, &mut overflow_guard) }
        .ok_or_else(|| "Uygulamanın sistem tepsisi simgesi bulunamadı".to_string())?;

    let before: HashSet<isize> = snapshot_visible_popups()
        .into_iter()
        .map(|(h, _, _)| h)
        .collect();
    let target_stem = target_exe_stem(app);

    let clicked = unsafe { send_right_click_at(btn_rect) };
    if clicked {
        std::thread::sleep(Duration::from_millis(35));
    }
    cursor_guard.restore_now();
    if !clicked {
        return Err("Tepsi simgesine sağ tık gönderilemedi".into());
    }

    let popup = wait_for_new_popup(&before, app, &target_stem)
        .ok_or_else(|| "Uygulamanın tepsi menüsü açılamadı".to_string())?;

    let result = unsafe {
        match (popup, source) {
            (DetectedPopup::Hmenu(hwnd), "native_hmenu") => {
                execute_hmenu_item(hwnd, item, app, &target_stem, orig_cursor)
            }
            (DetectedPopup::Hmenu(hwnd), "native_uia") => {
                execute_uia_menu_item(&uia, hwnd, item, app)
            }
            (DetectedPopup::UiaPopup(hwnd), _) => execute_uia_menu_item(&uia, hwnd, item, app),
            (DetectedPopup::Hmenu(hwnd), _) => {
                execute_hmenu_item(hwnd, item, app, &target_stem, orig_cursor)
            }
        }
    };

    overflow_guard.close_now();
    vis_guard.restore_now();
    result
}

/// Triggers the application's real native Windows tray context menu and leaves it open for
/// direct user interaction, repositioning `#32768` menus near the user's current cursor.
pub fn open_native_tray_menu(app: &BackgroundTrayApp) -> Result<(), String> {
    let _lock = TRAY_PROBE_MUTEX.lock();
    let _probe = ProbeGuard::new();
    let _com = unsafe { ComGuard::init_sta() };
    let mut cursor_guard = CursorGuard::save();
    let orig_cursor = cursor_guard.original();
    let mut vis_guard = TrayVisibilityGuard::ensure_visible();
    let mut overflow_guard = OverflowGuard::none();

    let uia = unsafe {
        CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
    }
    .map_err(|e| format!("UIAutomation başlatılamadı: {e}"))?;

    let btn_rect = unsafe { locate_tray_button(&uia, app, &mut overflow_guard) }
        .ok_or_else(|| "Uygulamanın sistem tepsisi simgesi bulunamadı".to_string())?;

    let before: HashSet<isize> = snapshot_visible_popups()
        .into_iter()
        .map(|(h, _, _)| h)
        .collect();
    let target_stem = target_exe_stem(app);

    let clicked = unsafe { send_right_click_at(btn_rect) };
    if clicked {
        std::thread::sleep(Duration::from_millis(35));
    }
    cursor_guard.restore_now();
    if !clicked {
        return Err("Tepsi simgesine sağ tık gönderilemedi".into());
    }

    let popup = wait_for_new_popup(&before, app, &target_stem)
        .ok_or_else(|| "Uygulamanın doğal tepsi menüsü açılamadı".to_string())?;

    if let (DetectedPopup::Hmenu(menu_hwnd), Some(cursor)) = (popup, orig_cursor) {
        unsafe {
            let mut mrect = RECT::default();
            if GetWindowRect(menu_hwnd, &mut mrect).is_ok() {
                let mw = mrect.right - mrect.left;
                let mh = mrect.bottom - mrect.top;
                let hmon = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    let (nx, ny) = clamp_popup_pos(cursor, mw, mh, mi.rcWork);
                    let _ = SetWindowPos(
                        menu_hwnd,
                        None,
                        nx,
                        ny,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }

    overflow_guard.close_now();
    vis_guard.restore_now();
    Ok(())
}

#[cfg(test)]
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
        assert_eq!(parse_menu_label_and_shortcut("Trailing&"), ("Trailing".into(), "".into()));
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
                children: vec![
                    sep("cs0", 0),
                    item("ci0", 1, "Work"),
                    sep("cs1", 2),
                    sep("cs2", 3),
                ],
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
        assert_eq!(normalized[2].children[0].label, "Work");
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
        assert!(score_tray_button_match(&forti, "FortiClient - Connected") >= MIN_BUTTON_MATCH_SCORE);
        assert_eq!(score_tray_button_match(&forti, "Bluetooth Aygıtları"), 0);
        assert!(score_tray_button_match(&forti, "Windows Güvenliği - Eylem gerekmiyor") < MIN_BUTTON_MATCH_SCORE);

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
            ) >= MIN_BUTTON_MATCH_SCORE
        );
        assert_eq!(score_tray_button_match(&sec, "Bluetooth Aygıtları"), 0);

        let teams = sample_app("tray-ms-teams", "Microsoft Teams", "ms-teams.exe", "");
        assert!(score_tray_button_match(&teams, "Teams") >= MIN_BUTTON_MATCH_SCORE);
    }

    #[test]
    fn recursive_builder_enforces_depth_cap_and_preserves_menu_paths() {
        let tree = vec![
            RawMenuNode::Separator { index: 0 },
            RawMenuNode::Item {
                index: 1,
                raw_text: "L0".into(),
                command_id: 1,
                checked: false,
                radio: false,
                disabled: false,
                is_default: false,
                children: Some(vec![
                    RawMenuNode::Separator { index: 0 },
                    RawMenuNode::Item {
                        index: 1,
                        raw_text: "L1".into(),
                        command_id: 2,
                        checked: false,
                        radio: false,
                        disabled: false,
                        is_default: false,
                        children: Some(vec![RawMenuNode::Item {
                            index: 2,
                            raw_text: "L2".into(),
                            command_id: 3,
                            checked: false,
                            radio: false,
                            disabled: false,
                            is_default: false,
                            children: Some(vec![RawMenuNode::Item {
                                index: 3,
                                raw_text: "L3".into(),
                                command_id: 4,
                                checked: false,
                                radio: false,
                                disabled: false,
                                is_default: false,
                                children: Some(vec![RawMenuNode::Item {
                                    index: 4,
                                    raw_text: "L4-should-be-capped".into(),
                                    command_id: 5,
                                    checked: false,
                                    radio: false,
                                    disabled: false,
                                    is_default: false,
                                    children: None,
                                }]),
                            }]),
                        }]),
                    },
                ]),
            },
            RawMenuNode::Separator { index: 2 },
        ];

        let mut next_id = 0;
        let built = build_menu_items_from_raw(&tree, &[], 0, &mut next_id);
        assert_eq!(built.len(), 1);
        assert_eq!(built[0].menu_path, vec![1], "raw Win32 index must survive leading separator removal");
        let l1 = &built[0].children[0];
        assert_eq!(l1.menu_path, vec![1, 1]);
        let l2 = &l1.children[0];
        assert_eq!(l2.menu_path, vec![1, 1, 2]);
        let l3 = &l2.children[0];
        assert_eq!(l3.menu_path, vec![1, 1, 2, 3]);
        assert!(l3.children.is_empty(), "depth > MAX_MENU_DEPTH must be capped");
    }

    #[test]
    fn walk_hmenu_recursive_reads_real_win32_popup_menu() {
        use windows::core::PCWSTR;
        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(std::iter::once(0)).collect()
        }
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

            // Mark Open as default and Connect as checked + radio; disable submenu child.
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
            assert_eq!(items[3].label, "Profiles");
            assert_eq!(items[3].children.len(), 1);
            assert_eq!(items[3].children[0].label, "Save & Exit");
            assert_eq!(items[3].children[0].shortcut, "Ctrl+Q");
            assert!(items[3].children[0].disabled);
            assert_eq!(items[3].children[0].menu_path, vec![4, 0]);

            // Verify dynamic leaf resolution matches by original index and rejects disabled items.
            assert_eq!(resolve_leaf_hmenu_index(root, &items[2]), Some(3));
            let mut moved = items[2].clone();
            moved.menu_path = vec![0]; // simulated reorder
            assert_eq!(resolve_leaf_hmenu_index(root, &moved), Some(3));
            assert_eq!(resolve_leaf_hmenu_index(sub, &items[3].children[0]), None);

            let _ = DestroyMenu(root); // also destroys attached submenu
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
        assert!(json.contains("\"processId\":15244"));
        assert!(json.contains("\"source\":\"native_hmenu\""));
        assert!(json.contains("\"hasNativePopup\":true"));
        assert!(json.contains("\"commandId\":32771"));
        assert!(json.contains("\"menuPath\":[3]"));
        assert!(json.contains("\"isDefault\":true"));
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
    #[ignore = "Interacts with live desktop tray UI; run explicitly with --ignored --nocapture"]
    fn live_forticlient_tray_discovery_and_menu_capture() {
        let trays = crate::privacy_and_metrics::query_background_tray_apps(&HashSet::new());
        let forti = trays
            .iter()
            .find(|t| t.id == "tray-fortitray" || t.name.eq_ignore_ascii_case("FortiClient"))
            .expect("FortiClient should be discovered by query_background_tray_apps");
        eprintln!(
            "LIVE_FORTI_APP: id={} name={} pid={} exe={} tip='{}' uid={:?} promoted={} has_native={} snap_b64_len={}",
            forti.id,
            forti.name,
            forti.process_id,
            forti.executable_path,
            forti.tooltip,
            forti.icon_uid,
            forti.is_promoted,
            forti.has_native_tray_icon,
            forti.tray_icon_b64.as_ref().map_or(0, String::len)
        );
        assert!(
            !forti.executable_path.starts_with('{'),
            "KnownFolder GUID must be expanded: {}",
            forti.executable_path
        );
        assert!(
            forti.tray_icon_b64.as_deref().is_some_and(|s| s.len() > 100),
            "IconSnapshot PNG base64 should be populated"
        );

        assert!(!is_tray_probe_active());
        let mut cursor_probe = POINT::default();
        let cursor_ok = unsafe { GetCursorPos(&mut cursor_probe).is_ok() };
        let fg_hwnd = unsafe { GetForegroundWindow() };
        let logonui_running = crate::privacy_and_metrics::snapshot_running_process_names().contains("logonui");
        let desktop_interactive = cursor_ok && !fg_hwnd.0.is_null() && !logonui_running;
        let snap = query_tray_app_menu(forti);
        assert!(!is_tray_probe_active(), "ProbeGuard must reset atomic flag on exit");
        let ov_after = find_overflow_hwnd();
        let ov_still_vis = !ov_after.0.is_null() && unsafe { IsWindowVisible(ov_after).as_bool() };
        eprintln!(
            "LIVE_FORTI_MENU (visible Shell_TrayWnd): cursor_ok={cursor_ok} pos=({},{}) fg={:?} logonui={logonui_running} interactive={desktop_interactive} source={} has_native_popup={} items={} overflow_still_vis={ov_still_vis}",
            cursor_probe.x,
            cursor_probe.y,
            fg_hwnd.0,
            snap.source,
            snap.has_native_popup,
            snap.items.len()
        );
        for it in &snap.items {
            eprintln!(
                "  [{}] kind={} cmd={} path={:?} def={} dis={} chk={} label='{}' shortcut='{}' children={}",
                it.id, it.kind, it.command_id, it.menu_path, it.is_default, it.disabled, it.checked, it.label, it.shortcut, it.children.len()
            );
        }
        assert!(snap.has_native_popup, "Should locate FortiClient's tray button");
        assert!(!ov_still_vis, "OverflowGuard must close TopLevelWindowForOverflowXamlIsland");
        if desktop_interactive {
            assert!(!snap.items.is_empty(), "Should extract real FortiClient menu items on interactive desktop");
        } else {
            eprintln!("LIVE_NOTE: Desktop is locked/non-interactive (LogonUI/SetCursorPos gated); UIA overflow button lookup & cleanup verified.");
        }

        // Also empirically test while Shell_TrayWnd is briefly hidden (simulating Aurora hiding taskbar!).
        let tray_hwnd = unsafe { FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default() };
        if !tray_hwnd.0.is_null() && unsafe { IsWindowVisible(tray_hwnd).as_bool() } {
            unsafe {
                let _ = ShowWindow(tray_hwnd, SW_HIDE);
            }
            std::thread::sleep(Duration::from_millis(60));
            let snap_hidden = query_tray_app_menu(forti);
            let restored_hidden = !unsafe { IsWindowVisible(tray_hwnd).as_bool() };
            unsafe {
                let _ = ShowWindow(tray_hwnd, SW_SHOWNOACTIVATE);
            }
            let ov_after_h = find_overflow_hwnd();
            let ov_still_vis_h =
                !ov_after_h.0.is_null() && unsafe { IsWindowVisible(ov_after_h).as_bool() };
            eprintln!(
                "LIVE_FORTI_MENU (hidden Shell_TrayWnd): source={} has_native_popup={} items={} re_hid={restored_hidden} overflow_still_vis={ov_still_vis_h}",
                snap_hidden.source,
                snap_hidden.has_native_popup,
                snap_hidden.items.len(),
            );
            assert!(restored_hidden, "TrayVisibilityGuard must restore hidden state");
            assert!(snap_hidden.has_native_popup, "Should locate FortiClient even when Shell_TrayWnd started hidden");
            assert!(!ov_still_vis_h, "OverflowGuard must close overflow when Shell_TrayWnd started hidden");
            if desktop_interactive {
                assert!(!snap_hidden.items.is_empty(), "Should also capture when Shell_TrayWnd started hidden");
            }
        }
    }
}
