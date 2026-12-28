use aurora_core::{AppWindowEntry, MonitorDescriptor, PhysicalRect};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, ERROR_SUCCESS, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetMonitorInfoW, MonitorFromWindow,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VK_MENU,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, DestroyIcon, EnumWindows, GetAncestor,
    GetClassNameW, GetForegroundWindow, GetIconInfo, GetLastActivePopup,
    GetLayeredWindowAttributes, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    PostMessageW, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos, ShowWindow,
    ShowWindowAsync, SwitchToThisWindow, ASFW_ANY, GA_ROOTOWNER, GCLP_HICON, GCLP_HICONSM,
    GWL_EXSTYLE, GWL_STYLE, GW_HWNDPREV, GW_OWNER, HICON, HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG,
    ICON_SMALL, ICON_SMALL2, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, SMTO_ABORTIFHUNG,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WM_GETICON, WS_CAPTION,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

use crate::appbar::is_native_taskbar_window;

pub fn get_foreground_hwnd() -> isize {
    // SAFETY: `GetForegroundWindow` takes no arguments and returns a handle or null.
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn enumerate_open_windows(
    owned_hwnds: &HashSet<isize>,
    attention_procs: &HashSet<String>,
) -> Vec<AppWindowEntry> {
    struct Ctx<'a> {
        own_pid: u32,
        fg_hwnd: isize,
        owned: &'a HashSet<isize>,
        attention: &'a HashSet<String>,
        out: Vec<AppWindowEntry>,
        pid_exe_cache: HashMap<u32, (String, String, Option<String>)>,
    }

    let mut ctx = Ctx {
        own_pid: std::process::id(),
        fg_hwnd: get_foreground_hwnd(),
        owned: owned_hwnds,
        attention: attention_procs,
        out: Vec::with_capacity(24),
        pid_exe_cache: HashMap::new(),
    };

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` points to stack-owned `Ctx` in `enumerate_open_windows` for the
        // synchronous duration of `EnumWindows`; all Win32 window queries use stack buffers.
        unsafe {
            let ctx = &mut *(lparam.0 as *mut Ctx<'_>);
            let raw_h = hwnd.0 as isize;
            if raw_h == 0 || ctx.owned.contains(&raw_h) || !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            if is_native_taskbar_window(hwnd) {
                return BOOL(1);
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
                return BOOL(1);
            }
            if (ex & WS_EX_NOACTIVATE.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
                return BOOL(1);
            }
            let mut cloaked = 0i32;
            if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4)
                .is_ok()
                && cloaked != 0
            {
                return BOOL(1);
            }

            // Standard Alt-Tab root owner check — hardened for Java Swing/AWT (`SunAwtFrame` + `SunAwtDialog`):
            // Only skip `hwnd` in favor of `last_popup` when `last_popup` is ALSO a real, titled, non-tool, non-cloaked window!
            let root = GetAncestor(hwnd, GA_ROOTOWNER);
            let last_popup = GetLastActivePopup(root);
            if last_popup != hwnd && IsWindowVisible(last_popup).as_bool() {
                let lp_ex = GetWindowLongPtrW(last_popup, GWL_EXSTYLE) as u32;
                let lp_is_tool =
                    (lp_ex & WS_EX_TOOLWINDOW.0) != 0 && (lp_ex & WS_EX_APPWINDOW.0) == 0;
                let lp_title_len = GetWindowTextW(last_popup, &mut [0u16; 4]);
                let mut lp_cloaked = 0i32;
                let lp_is_cloaked = DwmGetWindowAttribute(
                    last_popup,
                    DWMWA_CLOAKED,
                    &mut lp_cloaked as *mut _ as *mut _,
                    4,
                )
                .is_ok()
                    && lp_cloaked != 0;
                if !lp_is_tool && !lp_is_cloaked && lp_title_len > 0 {
                    return BOOL(1);
                }
            }

            let mut title_buf = [0u16; 256];
            let tlen = GetWindowTextW(hwnd, &mut title_buf) as usize;
            if tlen == 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&title_buf[..tlen])
                .trim()
                .to_string();
            if title.is_empty() || title == "Program Manager" || title == "Windows Input Experience"
            {
                return BOOL(1);
            }

            let mut cls_buf = [0u16; 64];
            let clen = GetClassNameW(hwnd, &mut cls_buf) as usize;
            let cls = String::from_utf16_lossy(&cls_buf[..clen]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Windows.UI.Core.CoreWindow"
                    | "MultitaskingViewFrame"
                    | "XamlExplorerHostIslandWindow"
                    | "TaskListThumbnailWnd"
                    | "ForegroundStaging"
                    | "ApplicationManager_DesktopShellWindow"
                    | "Shell_InputSwitchTopLevelWindow"
            ) {
                return BOOL(1);
            }

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == ctx.own_pid {
                return BOOL(1);
            }

            let (mut proc_name, mut exe_path, mut aumid) = ctx
                .pid_exe_cache
                .entry(pid)
                .or_insert_with(|| query_process_meta(pid))
                .clone();
            // Resolve real UWP / Store app process hosted inside ApplicationFrameHost.exe (WhatsApp, Settings, Teams, etc.)
            if proc_name.eq_ignore_ascii_case("ApplicationFrameHost") {
                if let Some(real_pid) = find_uwp_child_pid(hwnd, pid) {
                    let (rp, re, ra) = ctx
                        .pid_exe_cache
                        .entry(real_pid)
                        .or_insert_with(|| query_process_meta(real_pid))
                        .clone();
                    if !rp.is_empty() && !rp.eq_ignore_ascii_case("ApplicationFrameHost") {
                        pid = real_pid;
                        proc_name = rp;
                        exe_path = re;
                        aumid = ra;
                    }
                }
            }
            if proc_name.is_empty() {
                return BOOL(1);
            }

            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFOEXW::default();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            let monitor_device_id =
                if GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _).as_bool() {
                    let n = mi
                        .szDevice
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(mi.szDevice.len());
                    String::from_utf16_lossy(&mi.szDevice[..n])
                        .trim()
                        .to_string()
                } else {
                    "DISPLAY_1".into()
                };

            let is_active = raw_h == ctx.fg_hwnd
                || (ctx.fg_hwnd != 0
                    && !root.0.is_null()
                    && GetAncestor(HWND(ctx.fg_hwnd as *mut _), GA_ROOTOWNER) == root);
            let is_minimized = IsIconic(hwnd).as_bool();
            let is_top_most = (ex & WS_EX_TOPMOST.0) != 0;
            let needs_attention =
                !is_active && ctx.attention.contains(&proc_name.to_ascii_lowercase());

            ctx.out.push(AppWindowEntry {
                hwnd: raw_h,
                process_id: pid,
                process_name: proc_name,
                executable_path: exe_path,
                title,
                monitor_device_id,
                is_active,
                is_minimized,
                is_top_most,
                needs_attention,
                progress_percent: None,
                aumid,
            });
            BOOL(1)
        }
    }

    // SAFETY: `ctx` lives on the stack across the synchronous `EnumWindows` callback.
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(&mut ctx as *mut Ctx<'_> as isize));
    }
    ctx.out
}

unsafe fn find_uwp_child_pid(parent: HWND, host_pid: u32) -> Option<u32> {
    struct ChildCtx {
        host_pid: u32,
        found: Option<u32>,
    }
    unsafe extern "system" fn child_cb(ch: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: `lp` points to stack-owned `ChildCtx` for the synchronous `EnumChildWindows` call.
        unsafe {
            let c = &mut *(lp.0 as *mut ChildCtx);
            let mut cpid = 0u32;
            GetWindowThreadProcessId(ch, Some(&mut cpid));
            if cpid != 0 && cpid != c.host_pid {
                c.found = Some(cpid);
                return BOOL(0);
            }
            BOOL(1)
        }
    }
    let mut ctx = ChildCtx {
        host_pid,
        found: None,
    };
    // SAFETY: `ctx` outlives the synchronous `EnumChildWindows` enumeration of `parent`.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::EnumChildWindows(
            parent,
            Some(child_cb),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    ctx.found
}

pub fn query_process_image(pid: u32) -> (String, String) {
    let (stem, path, _) = query_process_meta(pid);
    (stem, path)
}

/// Queries executable stem, full image path, AND native MSIX/UWP `AUMID` via `GetApplicationUserModelId`.
/// Resolves Store apps like `WhatsApp.Root.exe` (`5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App`),
/// `ms-teams.exe`, Spotify, Terminal, Calculator, and Microsoft Store cleanly!
pub fn query_process_meta(pid: u32) -> (String, String, Option<String>) {
    // SAFETY: Opens `pid` with `PROCESS_QUERY_LIMITED_INFORMATION`, writes into bounded stack
    // UTF-16 buffers, and unconditionally closes `hproc` via `CloseHandle`.
    unsafe {
        let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (String::new(), String::new(), None);
        };
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            hproc,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();

        let mut aumid_buf = [0u16; 260];
        let mut aumid_len = aumid_buf.len() as u32;
        let aumid =
            if GetApplicationUserModelId(hproc, &mut aumid_len, PWSTR(aumid_buf.as_mut_ptr()))
                == ERROR_SUCCESS
                && aumid_len > 1
            {
                let slice_len = (aumid_len as usize).saturating_sub(1).min(aumid_buf.len());
                let s = String::from_utf16_lossy(&aumid_buf[..slice_len])
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                if s.is_empty() {
                    None
                } else {
                    Some(s)
                }
            } else {
                None
            };

        let _ = windows::Win32::Foundation::CloseHandle(hproc);
        if !ok || size == 0 {
            return (String::new(), String::new(), aumid);
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        let stem = Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        (stem, path, aumid)
    }
}

/// Returns true ONLY if another genuine, titled, opaque, non-topmost, non-tool, non-shell
/// user application window sits above `hwnd` in Z-order and meaningfully overlaps it.
/// Filters out Windows 11 invisible helper/shadow/noactivate/transparent/CoreWindow frames
/// while treating distinct top-level sibling windows of the same PID as real occluders!
unsafe fn is_window_occluded_by_normal_window(hwnd: HWND) -> bool {
    // SAFETY: Walks top-level Z-order above `hwnd` read-only via Win32/DWM window queries using
    // stack-allocated buffers and bounded step count (`steps < 512`).
    unsafe {
        let mut target_rc = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut target_rc as *mut _ as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
            && GetWindowRect(hwnd, &mut target_rc).is_err()
        {
            return false;
        }
        let target_root = GetAncestor(hwnd, GA_ROOTOWNER);
        let target_owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
        let own_pid = std::process::id();
        let mut cur = GetWindow(hwnd, GW_HWNDPREV).unwrap_or_default();
        let mut steps = 0usize;
        while !cur.0.is_null() && steps < 512 {
            steps += 1;
            if IsWindowVisible(cur).as_bool()
                && !IsIconic(cur).as_bool()
                && !is_native_taskbar_window(cur)
            {
                let ex = GetWindowLongPtrW(cur, GWL_EXSTYLE) as u32;
                let is_topmost = (ex & WS_EX_TOPMOST.0) != 0;
                let is_tool = (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0;
                let is_noactivate = (ex & WS_EX_NOACTIVATE.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0;
                let is_transparent = (ex & 0x0000_0020/* WS_EX_TRANSPARENT */) != 0;
                if !is_topmost && !is_tool && !is_noactivate && !is_transparent {
                    let mut cpid = 0u32;
                    GetWindowThreadProcessId(cur, Some(&mut cpid));
                    let cur_root = GetAncestor(cur, GA_ROOTOWNER);
                    let cur_owner = GetWindow(cur, GW_OWNER).unwrap_or_default();
                    let same_tree = cur == hwnd
                        || cur_owner == hwnd
                        || (!target_owner.0.is_null() && cur == target_owner)
                        || (!target_root.0.is_null() && cur_root == target_root);
                    if cpid != 0 && cpid != own_pid && !same_tree {
                        // Must have a real non-empty title & must not be a shell/system/IME helper class
                        let title_len = GetWindowTextW(cur, &mut [0u16; 4]);
                        if title_len > 0 {
                            let mut cls_buf = [0u16; 64];
                            let clen = GetClassNameW(cur, &mut cls_buf) as usize;
                            let cls = String::from_utf16_lossy(&cls_buf[..clen]);
                            let is_shell_helper = matches!(
                                cls.as_str(),
                                "Progman"
                                    | "WorkerW"
                                    | "Windows.UI.Core.CoreWindow"
                                    | "Shell_TrayWnd"
                                    | "Shell_SecondaryTrayWnd"
                                    | "EdgeUiInputTopWndClass"
                                    | "ForegroundStaging"
                                    | "MultitaskingViewFrame"
                                    | "XamlExplorerHostIslandWindow"
                                    | "TaskListThumbnailWnd"
                                    | "Shell_InputSwitchTopLevelWindow"
                                    | "ApplicationManager_DesktopShellWindow"
                            );
                            if !is_shell_helper {
                                let mut cloaked = 0i32;
                                let is_cloaked = DwmGetWindowAttribute(
                                    cur,
                                    DWMWA_CLOAKED,
                                    &mut cloaked as *mut _ as *mut _,
                                    4,
                                )
                                .is_ok()
                                    && cloaked != 0;
                                if !is_cloaked {
                                    let mut rc = RECT::default();
                                    let got_rc = DwmGetWindowAttribute(
                                        cur,
                                        DWMWA_EXTENDED_FRAME_BOUNDS,
                                        &mut rc as *mut _ as *mut _,
                                        std::mem::size_of::<RECT>() as u32,
                                    )
                                    .is_ok()
                                        || GetWindowRect(cur, &mut rc).is_ok();
                                    if got_rc
                                        && rc.right > rc.left + 120
                                        && rc.bottom > rc.top + 100
                                    {
                                        let overlap_w = rc.right.min(target_rc.right)
                                            - rc.left.max(target_rc.left);
                                        let overlap_h = rc.bottom.min(target_rc.bottom)
                                            - rc.top.max(target_rc.top);
                                        if overlap_w > 48 && overlap_h > 48 {
                                            return true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            cur = GetWindow(cur, GW_HWNDPREV).unwrap_or_default();
        }
        false
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TopMostToggleResult {
    pub is_top_most: bool,
    pub changed: bool,
    pub blocked_by_uipi: bool,
}

pub fn is_window_topmost(hwnd_raw: isize) -> bool {
    if hwnd_raw == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    // SAFETY: Validates `hwnd` with `IsWindow` before reading `GWL_EXSTYLE`.
    unsafe {
        IsWindow(hwnd).as_bool()
            && ((GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOPMOST.0) != 0
    }
}

#[inline]
pub(crate) fn should_minimize_on_dock_toggle(
    not_minimized: bool,
    is_fg: bool,
    occluded: bool,
) -> bool {
    not_minimized && is_fg && !occluded
}

/// Constructs a single non-blocking `VK_MENU` key-up `INPUT` event used only as a last-resort
/// Windows 11 foreground-lock unlock when `SetForegroundWindow` + `SwitchToThisWindow` were
/// ignored from a `WS_EX_NOACTIVATE` overlay process (ZERO `AttachThreadInput` per `AGENTS.md` §4.4).
pub(crate) fn build_alt_keyup_unlock_input() -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MENU,
                dwFlags: KEYEVENTF_KEYUP,
                ..Default::default()
            },
        },
    }
}

/// Hardened deadlock-free window activator for Dock & `WindowHub` clicks (ZERO `AttachThreadInput`!):
/// 1. Restores minimized (`IsIconic`) or hidden target windows synchronously when healthy (`SW_RESTORE` / `SW_SHOWNORMAL`).
/// 2. Grants foreground permission (`AllowSetForegroundWindow(pid)` + `ASFW_ANY`) and calls `BringWindowToTop` + `SetForegroundWindow`.
/// 3. If Windows 11 foreground lock resists (common for Chromium/Opera GX clicked from `WS_EX_NOACTIVATE` overlays),
///    lifts Z-order cleanly, invokes `SwitchToThisWindow(target, true)`, and if still not foreground emits a tiny
///    non-blocking `SendInput(VK_MENU, KEYEVENTF_KEYUP)` unlock + `SetForegroundWindow` + `BringWindowToTop`.
pub fn focus_window(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    // SAFETY: Validates `hwnd` and resolved modal popup with `IsWindow` before invoking standard
    // Win32 restore, Z-order lift, foreground transfer, `SwitchToThisWindow`, and single-event
    // stack-allocated `SendInput` fallback without ever calling `AttachThreadInput`.
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return;
        }
        let target = crate::hooks_and_overlays::resolve_active_popup_target(hwnd);
        let hwnd_hung = target != hwnd && IsHungAppWindow(hwnd).as_bool();
        let target_hung = IsHungAppWindow(target).as_bool();

        // Stage 1: Restore iconic or hidden window synchronously when healthy.
        if target != hwnd && IsIconic(hwnd).as_bool() {
            if hwnd_hung {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
        }
        if IsIconic(target).as_bool() {
            if target_hung {
                let _ = ShowWindowAsync(target, SW_RESTORE);
            } else {
                let _ = ShowWindow(target, SW_RESTORE);
            }
        } else if !IsWindowVisible(target).as_bool() {
            if target_hung {
                let _ = ShowWindowAsync(target, SW_SHOWNORMAL);
            } else {
                let _ = ShowWindow(target, SW_SHOWNORMAL);
            }
        }

        // Stage 2: Grant foreground permission + direct raise & focus.
        let mut target_pid = 0u32;
        GetWindowThreadProcessId(target, Some(&mut target_pid));
        if target_pid != 0 {
            let _ = AllowSetForegroundWindow(target_pid);
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);

        // Stage 3: If foreground lock resisted, lift Z-order + SwitchToThisWindow.
        if GetForegroundWindow() != target {
            let lift_z = |w: HWND| {
                if w.0.is_null() || !IsWindow(w).as_bool() {
                    return;
                }
                let hung = IsHungAppWindow(w).as_bool();
                let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                if hung {
                    flags |= SWP_ASYNCWINDOWPOS;
                }
                let was_topmost =
                    ((GetWindowLongPtrW(w, GWL_EXSTYLE) as u32) & WS_EX_TOPMOST.0) != 0;
                if was_topmost {
                    let _ = SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, flags);
                } else if SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, flags).is_ok() {
                    let _ = SetWindowPos(w, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                }
            };
            if target != hwnd {
                lift_z(hwnd);
            }
            lift_z(target);
            SwitchToThisWindow(target, true);
            let _ = BringWindowToTop(target);
            let _ = SetForegroundWindow(target);
        }

        // Stage 4: Tiny non-blocking VK_MENU key-up unlock if still blocked by OS foreground lock.
        if GetForegroundWindow() != target && !target_hung {
            let alt_physically_down = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
            if !alt_physically_down {
                let unlock = [build_alt_keyup_unlock_input()];
                let _ = SendInput(&unlock, std::mem::size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(target);
                let _ = BringWindowToTop(target);
                if GetForegroundWindow() != target {
                    SwitchToThisWindow(target, true);
                }
            }
        }
    }
}

/// Activates/raises `hwnd_raw` cleanly, or minimizes it ONLY when it is genuinely visible, already
/// foreground, and unobstructed. Returns `true` when activated/raised and `false` when minimized.
pub fn activate_or_toggle_window(hwnd_raw: isize) -> bool {
    let hwnd = HWND(hwnd_raw as *mut _);
    // SAFETY: Validates `hwnd` via `IsWindow` before inspecting foreground/occlusion state or
    // posting asynchronous minimize/focus requests.
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return false;
        }
        let target = crate::hooks_and_overlays::resolve_active_popup_target(hwnd);
        let fg = GetForegroundWindow();
        let root_h = GetAncestor(hwnd, GA_ROOTOWNER);
        let fg_root = if !fg.0.is_null() {
            GetAncestor(fg, GA_ROOTOWNER)
        } else {
            HWND::default()
        };
        let is_fg = fg == hwnd || fg == target || (!root_h.0.is_null() && fg_root == root_h);

        let not_minimized = !IsIconic(hwnd).as_bool() && !IsIconic(target).as_bool();
        if should_minimize_on_dock_toggle(
            not_minimized,
            is_fg,
            is_window_occluded_by_normal_window(target),
        ) {
            if target != hwnd {
                let _ = ShowWindowAsync(target, SW_MINIMIZE);
            }
            let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
            false
        } else {
            focus_window(hwnd_raw);
            true
        }
    }
}

pub fn minimize_window(hwnd_raw: isize) {
    // SAFETY: `ShowWindowAsync` safely ignores invalid handles and does not block on hung apps.
    unsafe {
        let _ = ShowWindowAsync(HWND(hwnd_raw as *mut _), SW_MINIMIZE);
    }
}

pub fn close_window(hwnd_raw: isize) {
    // SAFETY: `PostMessageW(WM_CLOSE)` is asynchronous and safely ignores invalid handles.
    unsafe {
        let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

pub fn toggle_always_on_top(hwnd_raw: isize) -> TopMostToggleResult {
    if hwnd_raw == 0 {
        return TopMostToggleResult::default();
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    // SAFETY: Validates `hwnd` with `IsWindow` before toggling its `WS_EX_TOPMOST` Z-order flag.
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return TopMostToggleResult::default();
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let was_topmost = (ex & WS_EX_TOPMOST.0) != 0;
        let want = !was_topmost;
        let hung = IsHungAppWindow(hwnd).as_bool();

        if want && IsIconic(hwnd).as_bool() {
            if hung {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
        }

        let target = crate::hooks_and_overlays::resolve_active_popup_target(hwnd);
        let z_insert = if want { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let flags = if hung {
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS
        } else {
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE
        };
        let _ = SetWindowPos(hwnd, z_insert, 0, 0, 0, 0, flags);
        if !target.0.is_null() && target != hwnd && IsWindow(target).as_bool() {
            if want && IsIconic(target).as_bool() && !IsHungAppWindow(target).as_bool() {
                let _ = ShowWindow(target, SW_RESTORE);
            }
            let _ = SetWindowPos(target, z_insert, 0, 0, 0, 0, flags);
        }

        let actual = ((GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOPMOST.0) != 0;
        TopMostToggleResult {
            is_top_most: actual,
            changed: actual != was_topmost,
            blocked_by_uipi: !hung && actual != want,
        }
    }
}

pub fn arrange_window(hwnd_raw: isize, mode: &str) {
    let hwnd = HWND(hwnd_raw as *mut _);
    // SAFETY: Queries monitor work area into stack `MONITORINFOEXW` (`cbSize` initialized) and
    // repositions `hwnd` asynchronously.
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _).as_bool() {
            return;
        }
        let wa = mi.monitorInfo.rcWork;
        let w = wa.right - wa.left;
        let h = wa.bottom - wa.top;
        if matches!(mode, "max" | "maximize") {
            let _ = ShowWindowAsync(hwnd, SW_MAXIMIZE);
            crate::hooks_and_overlays::force_foreground_window(hwnd);
            return;
        }
        if IsZoomed(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let (x, y, rw, rh) = match mode {
            "left" | "snap_left" => (wa.left, wa.top, w / 2, h),
            "right" | "snap_right" => (wa.left + w / 2, wa.top, w - w / 2, h),
            "center" => (wa.left + w / 8, wa.top + h / 12, (w * 3) / 4, (h * 5) / 6),
            _ => (wa.left, wa.top, w, h),
        };
        let _ = SetWindowPos(hwnd, None, x, y, rw, rh, SWP_NOZORDER | SWP_ASYNCWINDOWPOS);
        crate::hooks_and_overlays::force_foreground_window(hwnd);
    }
}

/// Returns `true` when `style` lacks a full Win32 title-bar caption (`WS_CAPTION`), matching
/// borderless `WS_POPUP` and Chromium/Opera GX/Edge/Firefox HTML5 & F11 fullscreen windows even
/// when `WS_THICKFRAME` or `WS_BORDER` remains set.
#[inline]
pub fn is_borderless_fullscreen_style(style: u32) -> bool {
    (style & WS_CAPTION.0) != WS_CAPTION.0
}

/// Full fullscreen predicate with explicit control over the `is_zoomed` + work-area-inset
/// heuristic so transient work-area updates never trigger false positives on framed maximized windows.
pub fn is_window_fullscreen_on_monitor_with_policy(
    win_rect: PhysicalRect,
    mon_bounds: PhysicalRect,
    mon_work_area: PhysicalRect,
    is_zoomed: bool,
    d3d_exclusive_fs: bool,
    is_borderless_fullscreen: bool,
    allow_zoomed_inset_heuristic: bool,
) -> bool {
    let covers_mon = win_rect.x <= mon_bounds.x + 2
        && win_rect.y <= mon_bounds.y + 2
        && win_rect.right() >= mon_bounds.right() - 2
        && win_rect.bottom() >= mon_bounds.bottom() - 2;
    if !covers_mon {
        return false;
    }
    if d3d_exclusive_fs || is_borderless_fullscreen || !is_zoomed {
        return true;
    }
    if !allow_zoomed_inset_heuristic {
        return false;
    }
    // When Dock or taskbar reserves work area (>=16px inset on any edge), a normal maximized window
    // stops at `mon_work_area` and NEVER covers 100% of `mon_bounds`.
    (mon_work_area.x - mon_bounds.x) >= 16
        || (mon_work_area.y - mon_bounds.y) >= 16
        || (mon_bounds.right() - mon_work_area.right()) >= 16
        || (mon_bounds.bottom() - mon_work_area.bottom()) >= 16
}

/// Pure, deterministic fullscreen predicate distinguishing true fullscreen videos/games
/// (Chromium/Opera/Chrome/Edge/Firefox HTML5 & F11 fullscreen, VLC, UWP video, D3D/borderless games)
/// from normal maximized apps across both Fixed-Bar (work-area reserved) and Floating/AutoHide modes!
pub fn is_window_fullscreen_on_monitor_with_style(
    win_rect: PhysicalRect,
    mon_bounds: PhysicalRect,
    mon_work_area: PhysicalRect,
    is_zoomed: bool,
    d3d_exclusive_fs: bool,
    is_borderless_fullscreen: bool,
) -> bool {
    is_window_fullscreen_on_monitor_with_policy(
        win_rect,
        mon_bounds,
        mon_work_area,
        is_zoomed,
        d3d_exclusive_fs,
        is_borderless_fullscreen,
        true,
    )
}

/// Backward-compatible wrapper preserving callers that do not pass window style flags.
pub fn is_window_fullscreen_on_monitor(
    win_rect: PhysicalRect,
    mon_bounds: PhysicalRect,
    mon_work_area: PhysicalRect,
    is_zoomed: bool,
    d3d_exclusive_fs: bool,
) -> bool {
    is_window_fullscreen_on_monitor_with_style(
        win_rect,
        mon_bounds,
        mon_work_area,
        is_zoomed,
        d3d_exclusive_fs,
        false,
    )
}

/// Detects per-monitor fullscreen videos/games (including Chrome/Opera/Edge/Firefox HTML5 & F11
/// fullscreen on ANY monitor!) AND SmartDodge dock-zone overlap!
pub fn analyze_fullscreen_and_dodge(
    monitors: &[MonitorDescriptor],
    owned_hwnds: &HashSet<isize>,
    dock_edge: &str,
) -> (HashSet<String>, HashSet<String>) {
    analyze_fullscreen_and_dodge_with_grace(monitors, owned_hwnds, dock_edge, false)
}

/// Variant of `analyze_fullscreen_and_dodge` that suppresses the `is_zoomed` + work-area-inset
/// heuristic while `work_area_transition_grace` is true (e.g. immediately after `SPI_SETWORKAREA`
/// or display wake), while keeping instant detection for borderless/F11/D3D fullscreen videos & games.
pub fn analyze_fullscreen_and_dodge_with_grace(
    monitors: &[MonitorDescriptor],
    owned_hwnds: &HashSet<isize>,
    dock_edge: &str,
    work_area_transition_grace: bool,
) -> (HashSet<String>, HashSet<String>) {
    let mut fullscreen_ids = HashSet::new();
    let mut overlapped_ids = HashSet::new();
    let mut seen_top_mon = HashSet::new();

    let fg_hwnd = get_foreground_hwnd();
    // SAFETY: `SHQueryUserNotificationState` takes no pointer arguments and returns the shell state enum.
    let (d3d_exclusive_fs, shell_busy_fs) = unsafe {
        windows::Win32::UI::Shell::SHQueryUserNotificationState()
            .map(|s| {
                (
                    s == windows::Win32::UI::Shell::QUNS_RUNNING_D3D_FULL_SCREEN,
                    s == windows::Win32::UI::Shell::QUNS_BUSY,
                )
            })
            .unwrap_or((false, false))
    };

    // Walk all visible top-level windows in strict front-to-back Z-order:
    // - The FIRST normal visible window on each monitor decides whether that monitor is currently
    //   covered by a true fullscreen video/game (works across multi-monitor setups even when the
    //   user clicks another monitor, and NEVER falsely triggers on normal maximized apps!).
    // - Also computes SmartDodge edge overlap for floating/dodge dock mode.
    struct Ctx<'a> {
        own_pid: u32,
        fg_hwnd: isize,
        d3d_exclusive_fs: bool,
        shell_busy_fs: bool,
        work_area_transition_grace: bool,
        owned: &'a HashSet<isize>,
        monitors: &'a [MonitorDescriptor],
        dock_edge: &'a str,
        fs: &'a mut HashSet<String>,
        seen_top_mon: &'a mut HashSet<String>,
        over: &'a mut HashSet<String>,
    }

    let mut ctx = Ctx {
        own_pid: std::process::id(),
        fg_hwnd,
        d3d_exclusive_fs,
        shell_busy_fs,
        work_area_transition_grace,
        owned: owned_hwnds,
        monitors,
        dock_edge,
        fs: &mut fullscreen_ids,
        seen_top_mon: &mut seen_top_mon,
        over: &mut overlapped_ids,
    };

    unsafe extern "system" fn enum_fs(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` points to stack-owned `Ctx` in `analyze_fullscreen_and_dodge_with_grace`
        // for the synchronous duration of `EnumWindows`; all Win32/DWM queries use stack buffers.
        unsafe {
            let ctx = &mut *(lparam.0 as *mut Ctx<'_>);
            let raw = hwnd.0 as isize;
            if raw == 0
                || ctx.owned.contains(&raw)
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
            {
                return BOOL(1);
            }
            if is_native_taskbar_window(hwnd) {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == ctx.own_pid {
                return BOOL(1);
            }
            let mut cls_buf = [0u16; 64];
            let clen = GetClassNameW(hwnd, &mut cls_buf) as usize;
            let cls = String::from_utf16_lossy(&cls_buf[..clen]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Windows.UI.Core.CoreWindow"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "XamlExplorerHostIslandWindow"
                    | "MultitaskingViewFrame"
                    | "TaskListThumbnailWnd"
                    | "ForegroundStaging"
                    | "ApplicationManager_DesktopShellWindow"
                    | "Shell_InputSwitchTopLevelWindow"
            ) {
                return BOOL(1);
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TOOLWINDOW.0) != 0
                || (ex_style & WS_EX_NOACTIVATE.0) != 0
                || (ex_style & 0x0000_0020/* WS_EX_TRANSPARENT */) != 0
            {
                return BOOL(1);
            }
            if (ex_style & WS_EX_LAYERED.0) != 0 {
                let mut alpha = 255u8;
                let mut lwa_flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
                if GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), Some(&mut lwa_flags))
                    .is_ok()
                    && (lwa_flags.0 & LWA_ALPHA.0) != 0
                    && alpha == 0
                {
                    return BOOL(1);
                }
            }
            let mut cloaked = 0i32;
            if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4)
                .is_ok()
                && cloaked != 0
            {
                return BOOL(1);
            }

            let mut rc = RECT::default();
            let has_valid_ext = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut rc as *mut _ as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
                && rc.right > rc.left
                && rc.bottom > rc.top;
            if !has_valid_ext && GetWindowRect(hwnd, &mut rc).is_err() {
                return BOOL(1);
            }
            let rw = rc.right - rc.left;
            let rh = rc.bottom - rc.top;
            if rw < 160 || rh < 100 {
                return BOOL(1);
            }

            let cx = (rc.left + rc.right) / 2;
            let cy = (rc.top + rc.bottom) / 2;
            let Some(mon) = ctx.monitors.iter().find(|m| m.bounds.contains(cx, cy)) else {
                return BOOL(1);
            };
            let mb = mon.bounds;

            // Per-monitor fullscreen check on the topmost normal user window on this monitor!
            // Skip small WS_EX_TOPMOST overlays (PiP, widgets) and small owned popups so they never
            // mask a fullscreen video/game behind them. Query live rcWork for zoomed framed windows so
            // stale cached monitor work_area values never produce false positives after display wake.
            let win_rect = PhysicalRect::new(rc.left, rc.top, rw, rh);
            let is_zoomed = IsZoomed(hwnd).as_bool();
            let is_fg = raw == ctx.fg_hwnd;
            let is_d3d_fg = is_fg && ctx.d3d_exclusive_fs;
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let is_borderless_fs = is_borderless_fullscreen_style(style);
            let live_work_area = if is_zoomed && !is_d3d_fg && !is_borderless_fs {
                let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFOEXW::default();
                mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
                if GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _).as_bool() {
                    let wr = mi.monitorInfo.rcWork;
                    PhysicalRect::new(wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top)
                } else {
                    mon.work_area
                }
            } else {
                mon.work_area
            };
            let is_fs = is_window_fullscreen_on_monitor_with_policy(
                win_rect,
                mb,
                live_work_area,
                is_zoomed,
                is_d3d_fg,
                is_borderless_fs,
                !ctx.work_area_transition_grace || (is_fg && ctx.shell_busy_fs),
            );
            if is_fs {
                let (proc_stem, _) = query_process_image(pid);
                if matches!(
                    proc_stem.to_ascii_lowercase().as_str(),
                    "lockapp" | "logonui"
                ) {
                    return BOOL(1);
                }
            }
            let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
            let is_small_owned_popup =
                !owner.0.is_null() && !is_fs && rw < (mb.width * 3) / 4 && rh < (mb.height * 3) / 4;
            let is_small_topmost_overlay = (ex_style & WS_EX_TOPMOST.0) != 0 && !is_fs;
            let is_untitled_non_fs_helper =
                !is_fs && !is_fg && GetWindowTextW(hwnd, &mut [0u16; 2]) == 0;
            if is_fs && is_fg {
                ctx.seen_top_mon.insert(mon.device_id.clone());
                ctx.fs.insert(mon.device_id.clone());
            } else if !is_small_topmost_overlay
                && !is_small_owned_popup
                && !is_untitled_non_fs_helper
                && ctx.seen_top_mon.insert(mon.device_id.clone())
                && is_fs
            {
                ctx.fs.insert(mon.device_id.clone());
            }

            // SmartDodge dock-edge overlap check (geometry-based!)
            let scale = mon.scale_factor();
            let zone = (56.0 * scale).round() as i32;
            let overlaps = if ctx.dock_edge.eq_ignore_ascii_case("Left") {
                rc.left < mb.x + zone && rc.right > mb.x
            } else if ctx.dock_edge.eq_ignore_ascii_case("Right") {
                rc.right > mb.right() - zone && rc.left < mb.right()
            } else {
                rc.bottom > mb.bottom() - zone && rc.top < mb.bottom()
            };
            if overlaps {
                ctx.over.insert(mon.device_id.clone());
            }
            BOOL(1)
        }
    }

    // SAFETY: `ctx` lives on the stack across the synchronous `EnumWindows` callback.
    unsafe {
        let _ = EnumWindows(Some(enum_fs), LPARAM(&mut ctx as *mut Ctx<'_> as isize));
    }
    (fullscreen_ids, overlapped_ids)
}

/// Extracts a crisp 32-bit premultiplied BGRA bitmap directly from an HWND or executable path!
/// Uploaded straight to Direct2D GPU memory (zero PNG encoding / zero Base64 JSON overhead!).
pub fn extract_icon_bgra(hwnd_opt: Option<isize>, exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    // SAFETY: Queries window/class/shell icon handles read-only; if `SHGetFileInfoW` allocates a
    // new `HICON` (`owns_icon == true`), it is deterministically freed with `DestroyIcon`.
    unsafe {
        let mut hicon = HICON::default();
        let mut owns_icon = false;

        if let Some(raw) = hwnd_opt.filter(|&h| h != 0) {
            let hwnd = HWND(raw as *mut _);
            let mut res = 0usize;
            for icon_type in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
                if SendMessageTimeoutW(
                    hwnd,
                    WM_GETICON,
                    WPARAM(icon_type as usize),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    40,
                    Some(&mut res),
                )
                .0 != 0
                    && res != 0
                {
                    hicon = HICON(res as *mut _);
                    break;
                }
            }
            if hicon.0.is_null() {
                let c = windows::Win32::UI::WindowsAndMessaging::GetClassLongPtrW(hwnd, GCLP_HICON);
                if c != 0 {
                    hicon = HICON(c as *mut _);
                } else {
                    let cs = windows::Win32::UI::WindowsAndMessaging::GetClassLongPtrW(
                        hwnd,
                        GCLP_HICONSM,
                    );
                    if cs != 0 {
                        hicon = HICON(cs as *mut _);
                    }
                }
            }
        }

        if hicon.0.is_null() && !exe_path.is_empty() {
            let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
            let mut shfi = SHFILEINFOW::default();
            let ret = SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut shfi),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if ret != 0 && !shfi.hIcon.0.is_null() {
                hicon = shfi.hIcon;
                owns_icon = true;
            }
        }

        if hicon.0.is_null() {
            return None;
        }
        let result = hicon_to_premultiplied_bgra(hicon);
        if owns_icon {
            let _ = DestroyIcon(hicon);
        }
        result
    }
}

pub(crate) unsafe fn hicon_to_premultiplied_bgra(hicon: HICON) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Gdi::{GetObjectW, BITMAP};

    // SAFETY: Caller supplies a valid `HICON`. `GetIconInfo` returns freshly owned `hbmColor` and
    // `hbmMask` bitmaps, which are deterministically freed via `DeleteObject` (along with the
    // compatible DC via `DeleteDC`) before returning; pixel buffers are sized to `w * h * 4`.
    let (w, h, ok, any_alpha, mut pixels, mask_pixels) = unsafe {
        let mut info = Default::default();
        if GetIconInfo(hicon, &mut info).is_err() {
            return None;
        }
        let hbm_color = info.hbmColor;
        let hbm_mask = info.hbmMask;

        let mut bm = BITMAP::default();
        let (w, h) = if !hbm_color.0.is_null()
            && GetObjectW(
                hbm_color,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut _),
            ) != 0
        {
            (
                bm.bmWidth.clamp(16, 512),
                bm.bmHeight.saturating_abs().clamp(16, 512),
            )
        } else {
            (32, 32)
        };

        let hdc = CreateCompatibleDC(None);
        if hdc.0.is_null() {
            if !hbm_color.0.is_null() {
                let _ = DeleteObject(hbm_color);
            }
            if !hbm_mask.0.is_null() {
                let _ = DeleteObject(hbm_mask);
            }
            return None;
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut pixels = vec![0u8; byte_len];
        let ok = if !hbm_color.0.is_null() {
            // MSDN: HBITMAP must NOT be selected into the DC when calling GetDIBits.
            let lines = GetDIBits(
                hdc,
                hbm_color,
                0,
                h as u32,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            lines > 0
        } else {
            false
        };

        // Read hbmMask when alpha channel is absent so dark icons keep sharp silhouettes!
        let any_alpha = ok && pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
        let mut mask_pixels = Vec::new();
        if ok && !any_alpha && !hbm_mask.0.is_null() {
            mask_pixels.resize(byte_len, 0u8);
            let mut mask_bmi = bmi;
            let _ = GetDIBits(
                hdc,
                hbm_mask,
                0,
                h as u32,
                Some(mask_pixels.as_mut_ptr() as *mut _),
                &mut mask_bmi,
                DIB_RGB_COLORS,
            );
        }

        let _ = DeleteDC(hdc);
        if !hbm_color.0.is_null() {
            let _ = DeleteObject(hbm_color);
        }
        if !hbm_mask.0.is_null() {
            let _ = DeleteObject(hbm_mask);
        }
        (w, h, ok, any_alpha, pixels, mask_pixels)
    };
    let byte_len = pixels.len();

    if !ok {
        return None;
    }

    // Downsample >128px icons cleanly (preserving straight alpha, then premultiplying).
    if w > 128 || h > 128 {
        let mut rgba = Vec::with_capacity(byte_len);
        for (idx, px) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let a = if !any_alpha {
                let opaque = if mask_pixels.len() >= (idx + 1) * 4 {
                    mask_pixels[idx * 4] == 0
                } else {
                    px[0] != 0 || px[1] != 0 || px[2] != 0
                };
                if opaque {
                    255
                } else {
                    0
                }
            } else {
                px[3]
            };
            rgba.extend_from_slice(&[px[2], px[1], px[0], a]);
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
        let resized = image::DynamicImage::ImageRgba8(img)
            .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let mut out_bgra = Vec::with_capacity(128 * 128 * 4);
        let mut visible_count = 0usize;
        for px in resized.pixels() {
            let a = px[3];
            if a >= 16 {
                visible_count += 1;
            }
            let af = a as f32 / 255.0;
            out_bgra.extend_from_slice(&[
                (px[2] as f32 * af) as u8,
                (px[1] as f32 * af) as u8,
                (px[0] as f32 * af) as u8,
                a,
            ]);
        }
        if visible_count < 12 {
            return None;
        }
        return Some((128, 128, out_bgra));
    }

    let mut visible_count = 0usize;
    for (idx, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if !any_alpha {
            let opaque = if mask_pixels.len() >= (idx + 1) * 4 {
                // In Win32 AND mask, 0 = opaque pixel, 255 = transparent pixel
                mask_pixels[idx * 4] == 0
            } else {
                px[0] != 0 || px[1] != 0 || px[2] != 0
            };
            px[3] = if opaque { 255 } else { 0 };
            if !opaque {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            }
        } else {
            let a = px[3] as f32 / 255.0;
            px[0] = (px[0] as f32 * a) as u8;
            px[1] = (px[1] as f32 * a) as u8;
            px[2] = (px[2] as f32 * a) as u8;
        }
        if px[3] >= 16 {
            visible_count += 1;
        }
    }
    // Reject completely blank/corrupt HICONs so callers fall through to IShellItemImageFactory / AppsFolder!
    if visible_count < 12 {
        return None;
    }
    Some((w as u32, h as u32, pixels))
}

/// Computes exact Snap Zone rectangles for Shift+Drag window snapping (`code6535`, `studio3`, `cols3`, `grid2x2`).
pub fn compute_snap_zones(
    work: PhysicalRect,
    preset: &str,
    gap: i32,
) -> Vec<(&'static str, PhysicalRect)> {
    let x = work.x + gap;
    let y = work.y + gap;
    let w = (work.width - gap * 2).max(200);
    let h = (work.height - gap * 2).max(200);

    match preset {
        "studio3" => {
            let lw = (w * 58) / 100 - gap / 2;
            let rw = w - lw - gap;
            let th = h / 2 - gap / 2;
            let bh = h - th - gap;
            vec![
                ("Ana Sahne (58%)", PhysicalRect::new(x, y, lw, h)),
                ("Üst Sağ", PhysicalRect::new(x + lw + gap, y, rw, th)),
                (
                    "Alt Sağ",
                    PhysicalRect::new(x + lw + gap, y + th + gap, rw, bh),
                ),
            ]
        }
        "cols3" => {
            let cw = (w - gap * 2) / 3;
            vec![
                ("Sol Sütun", PhysicalRect::new(x, y, cw, h)),
                ("Orta Sütun", PhysicalRect::new(x + cw + gap, y, cw, h)),
                (
                    "Sağ Sütun",
                    PhysicalRect::new(x + (cw + gap) * 2, y, w - (cw + gap) * 2, h),
                ),
            ]
        }
        "grid2x2" => {
            let hw = (w - gap) / 2;
            let hh = (h - gap) / 2;
            vec![
                ("Sol Üst", PhysicalRect::new(x, y, hw, hh)),
                (
                    "Sağ Üst",
                    PhysicalRect::new(x + hw + gap, y, w - hw - gap, hh),
                ),
                (
                    "Sol Alt",
                    PhysicalRect::new(x, y + hh + gap, hw, h - hh - gap),
                ),
                (
                    "Sağ Alt",
                    PhysicalRect::new(x + hw + gap, y + hh + gap, w - hw - gap, h - hh - gap),
                ),
            ]
        }
        _ => {
            let lw = (w * 65) / 100 - gap / 2;
            let rw = w - lw - gap;
            vec![
                ("Kod / Ana (65%)", PhysicalRect::new(x, y, lw, h)),
                ("Yan Panel (35%)", PhysicalRect::new(x + lw + gap, y, rw, h)),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_toggle_only_minimizes_when_visible_foreground_and_unoccluded() {
        assert!(should_minimize_on_dock_toggle(true, true, false));
        assert!(!should_minimize_on_dock_toggle(false, true, false));
        assert!(!should_minimize_on_dock_toggle(true, false, false));
        assert!(!should_minimize_on_dock_toggle(true, true, true));
        assert!(!should_minimize_on_dock_toggle(true, false, true));
    }

    #[test]
    fn focus_window_alt_keyup_unlock_is_single_non_blocking_keyup_and_null_safe() {
        focus_window(0);
        let inp = build_alt_keyup_unlock_input();
        assert_eq!(inp.r#type, INPUT_KEYBOARD);
        // SAFETY: `inp` was constructed with `INPUT_KEYBOARD`, so the `ki` union variant is active.
        unsafe {
            assert_eq!(inp.Anonymous.ki.wVk, VK_MENU);
            assert_eq!(inp.Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
        }
    }

    #[test]
    fn fullscreen_policy_suppresses_zoomed_stale_inset_during_grace_but_keeps_true_fullscreen() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        let stale_wa = PhysicalRect::new(0, 0, 2560, 1384); // 56px inset

        // Framed maximized window covering mon during work-area transition grace -> NOT fullscreen!
        assert!(!is_window_fullscreen_on_monitor_with_policy(
            mon, mon, stale_wa, true, false, false, false
        ));
        // Outside grace window, legacy heuristic still catches lingering WS_MAXIMIZE fullscreen apps
        assert!(is_window_fullscreen_on_monitor_with_policy(
            mon, mon, stale_wa, true, false, false, true
        ));
        // True borderless / F11 / D3D fullscreen videos & games ALWAYS trigger even during grace!
        assert!(is_window_fullscreen_on_monitor_with_policy(
            mon, mon, stale_wa, true, false, true, false
        ));
        assert!(is_window_fullscreen_on_monitor_with_policy(
            mon, mon, stale_wa, false, false, false, false
        ));
        assert!(is_window_fullscreen_on_monitor_with_policy(
            mon, mon, stale_wa, true, true, false, false
        ));
    }

    #[test]
    fn chromium_opera_gx_borderless_fullscreen_detected_during_work_area_grace() {
        use windows::Win32::UI::WindowsAndMessaging::{
            WS_BORDER, WS_MAXIMIZE, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
        };

        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        let work_reserved = PhysicalRect::new(0, 0, 2560, 1384);

        // Normal maximized Chromium/Opera GX/IDE retains WS_CAPTION -> NOT borderless fullscreen
        let normal_max_style = (WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_MAXIMIZE).0;
        assert!(!is_borderless_fullscreen_style(normal_max_style));
        assert!(!is_window_fullscreen_on_monitor_with_policy(
            mon,
            mon,
            work_reserved,
            true,
            false,
            is_borderless_fullscreen_style(normal_max_style),
            false, // work_area_grace active!
        ));
        assert!(!is_window_fullscreen_on_monitor_with_policy(
            mon,
            mon,
            mon, // Floating/AutoHide mode
            true,
            false,
            is_borderless_fullscreen_style(normal_max_style),
            true,
        ));

        // Opera GX / Chrome / Edge HTML5 YouTube fullscreen: borderless WS_POPUP (with or without
        // lingering WS_THICKFRAME / WS_MAXIMIZE / WS_BORDER) -> ALWAYS fullscreen even during grace!
        for style in [
            (WS_POPUP | WS_VISIBLE).0,
            (WS_POPUP | WS_VISIBLE | WS_THICKFRAME | WS_MAXIMIZE).0,
            (WS_POPUP | WS_VISIBLE | WS_BORDER | WS_MAXIMIZE).0,
        ] {
            assert!(is_borderless_fullscreen_style(style));
            assert!(is_window_fullscreen_on_monitor_with_policy(
                mon,
                mon,
                work_reserved,
                true,  // lingering WS_MAXIMIZE
                false, // non-D3D HTML5 video
                is_borderless_fullscreen_style(style),
                false, // work_area_grace active!
            ));
            assert!(is_window_fullscreen_on_monitor_with_policy(
                mon,
                mon,
                mon, // Floating/AutoHide mode
                true,
                false,
                is_borderless_fullscreen_style(style),
                false,
            ));
        }
    }
}
