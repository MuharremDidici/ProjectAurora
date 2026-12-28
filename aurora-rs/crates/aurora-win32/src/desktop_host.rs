//! Read-only desktop `SHELLDLL_DefView` host attachment and widget-preserving `ShowDesktop`
//! toggle (`Item #5`: `Win+D` / ShowDesktop resilience with zero `explorer.exe` tampering).

use std::collections::HashSet;

use windows::core::w;
use windows::Win32::Foundation::{
    GetLastError, SetLastError, BOOL, ERROR_SUCCESS, HWND, LPARAM, RECT,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, GWLP_HWNDPARENT,
    GWL_EXSTYLE, GWL_STYLE, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_MINIMIZE,
    SW_RESTORE, WS_CHILD, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::appbar::is_native_taskbar_window;

const MAX_WORKERW_SCAN: usize = 512;

/// Pure read-only lookup of the desktop `Progman` or `WorkerW` window containing
/// `SHELLDLL_DefView` (zero `explorer.exe` messages, mutation, or injection).
pub fn find_desktop_defview_host() -> Option<HWND> {
    // SAFETY: `FindWindowW` and `FindWindowExW` perform strictly read-only Win32 lookups
    // using static UTF-16 class literals and return null handles when absent.
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), None) {
            if !progman.0.is_null() {
                if let Ok(defview) = FindWindowExW(progman, None, w!("SHELLDLL_DefView"), None) {
                    if !defview.0.is_null() {
                        return Some(progman);
                    }
                }
            }
        }

        let mut prev = HWND::default();
        for _ in 0..MAX_WORKERW_SCAN {
            let Ok(worker) = FindWindowExW(None, prev, w!("WorkerW"), None) else {
                break;
            };
            if worker.0.is_null() {
                break;
            }
            if let Ok(defview) = FindWindowExW(worker, None, w!("SHELLDLL_DefView"), None) {
                if !defview.0.is_null() {
                    return Some(worker);
                }
            }
            prev = worker;
        }
    }
    None
}

/// Attaches `hwnd` (a `WS_POPUP` desktop-bottom overlay) to the desktop `SHELLDLL_DefView`
/// host via `GWLP_HWNDPARENT` owner linkage so DWM keeps desktop widgets **above the
/// wallpaper during `Win+D`** while strictly below every regular application window.
pub fn attach_desktop_owner(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    // SAFETY: `IsWindow` validates handle liveness on the caller thread before querying host.
    if !unsafe { IsWindow(hwnd).as_bool() } {
        return false;
    }
    let Some(host) = find_desktop_defview_host() else {
        return false;
    };
    if host.0.is_null() || host == hwnd {
        return false;
    }
    // SAFETY: Both `hwnd` (caller's `WS_POPUP` overlay) and `host` (`Progman`/`WorkerW`) are
    // verified live windows. Setting `GWLP_HWNDPARENT` on a `WS_POPUP` establishes an owner
    // relationship without mutating `explorer.exe`; `SetWindowPos(HWND_BOTTOM)` reinforces
    // bottom Z-order with `SWP_NOACTIVATE` so focus is never disturbed.
    unsafe {
        if !IsWindow(host).as_bool() {
            return false;
        }
        SetLastError(ERROR_SUCCESS);
        let prev = SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, host.0 as isize);
        if prev == 0 && GetLastError() != ERROR_SUCCESS {
            return false;
        }
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    true
}

/// Detaches `GWLP_HWNDPARENT` from `hwnd` cleanly before teardown (`DestroyWindow`).
pub fn detach_desktop_owner(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    // SAFETY: Clears the owner link back to null (`0`) only if `hwnd` is still a valid window.
    unsafe {
        if IsWindow(hwnd).as_bool() {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
        }
    }
}

/// Returns `true` for desktop, taskbar, and Windows shell window classes that must never be
/// minimized by [`toggle_show_desktop_preserving_widgets`].
pub fn is_desktop_shell_excluded_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "MultitaskingViewFrame"
            | "XamlExplorerHostIslandWindow"
            | "TaskListThumbnailWnd"
            | "ForegroundStaging"
            | "ApplicationManager_DesktopShellWindow"
            | "Shell_InputSwitchTopLevelWindow"
            | "EdgeUiInputTopWndClass"
            | "Shell_Dim"
            | "DummyDWMListenerWindow"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShowDesktopCandidate<'a> {
    pub(crate) hwnd: isize,
    pub(crate) pid: u32,
    pub(crate) visible: bool,
    pub(crate) minimized: bool,
    pub(crate) cloaked: bool,
    pub(crate) is_native_taskbar: bool,
    pub(crate) style: u32,
    pub(crate) ex_style: u32,
    pub(crate) class_name: &'a str,
    pub(crate) title: &'a str,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

pub(crate) fn is_show_desktop_minimize_candidate(
    c: &ShowDesktopCandidate<'_>,
    own_hwnds: &HashSet<isize>,
    own_pid: u32,
) -> bool {
    if c.hwnd == 0 || own_hwnds.contains(&c.hwnd) || c.pid == 0 || c.pid == own_pid {
        return false;
    }
    if !c.visible || c.minimized || c.cloaked || c.is_native_taskbar {
        return false;
    }
    if (c.style & WS_CHILD.0) != 0 {
        return false;
    }
    let is_app_win = (c.ex_style & WS_EX_APPWINDOW.0) != 0;
    if (c.ex_style & WS_EX_TOOLWINDOW.0) != 0 && !is_app_win {
        return false;
    }
    if (c.ex_style & WS_EX_NOACTIVATE.0) != 0 && !is_app_win {
        return false;
    }
    if is_desktop_shell_excluded_class(c.class_name) {
        return false;
    }
    let title = c.title.trim();
    if title.is_empty() || title == "Program Manager" || title == "Windows Input Experience" {
        return false;
    }
    c.width > 0 && c.height > 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShowDesktopPlan {
    Minimize(Vec<isize>),
    Restore(Vec<isize>),
    Noop,
}

pub(crate) fn plan_show_desktop_toggle(
    visible_user_hwnds: &[isize],
    saved_minimized: &mut Vec<isize>,
) -> ShowDesktopPlan {
    if !visible_user_hwnds.is_empty() {
        saved_minimized.clear();
        saved_minimized.extend_from_slice(visible_user_hwnds);
        ShowDesktopPlan::Minimize(visible_user_hwnds.to_vec())
    } else if !saved_minimized.is_empty() {
        let restore_order: Vec<isize> = saved_minimized.iter().rev().copied().collect();
        saved_minimized.clear();
        ShowDesktopPlan::Restore(restore_order)
    } else {
        ShowDesktopPlan::Noop
    }
}

fn enumerate_visible_user_windows(own_hwnds: &HashSet<isize>) -> Vec<isize> {
    struct Ctx<'a> {
        own_pid: u32,
        own_hwnds: &'a HashSet<isize>,
        out: Vec<isize>,
    }

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` points to stack-owned `Ctx` for the synchronous `EnumWindows` call;
        // every Win32 query operates on valid stack buffers and read-only window handles.
        unsafe {
            let ctx = &mut *(lparam.0 as *mut Ctx<'_>);
            let raw = hwnd.0 as isize;
            if raw == 0 || ctx.own_hwnds.contains(&raw) || !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            if IsIconic(hwnd).as_bool() || is_native_taskbar_window(hwnd) {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == ctx.own_pid {
                return BOOL(1);
            }
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let mut cloaked = 0i32;
            let is_cloaked = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut _ as *mut _,
                std::mem::size_of::<i32>() as u32,
            )
            .is_ok()
                && cloaked != 0;
            if is_cloaked {
                return BOOL(1);
            }
            if GetWindowTextLengthW(hwnd) <= 0 {
                return BOOL(1);
            }
            let mut title_buf = [0u16; 128];
            let tlen = GetWindowTextW(hwnd, &mut title_buf) as usize;
            let title = String::from_utf16_lossy(&title_buf[..tlen]);
            let mut cls_buf = [0u16; 64];
            let clen = GetClassNameW(hwnd, &mut cls_buf) as usize;
            let cls = String::from_utf16_lossy(&cls_buf[..clen]);
            let mut rc = RECT::default();
            if GetWindowRect(hwnd, &mut rc).is_err() {
                return BOOL(1);
            }
            let cand = ShowDesktopCandidate {
                hwnd: raw,
                pid,
                visible: true,
                minimized: false,
                cloaked: false,
                is_native_taskbar: false,
                style,
                ex_style,
                class_name: &cls,
                title: &title,
                width: rc.right - rc.left,
                height: rc.bottom - rc.top,
            };
            if is_show_desktop_minimize_candidate(&cand, ctx.own_hwnds, ctx.own_pid) {
                ctx.out.push(raw);
            }
            BOOL(1)
        }
    }

    let mut ctx = Ctx {
        own_pid: std::process::id(),
        own_hwnds,
        out: Vec::with_capacity(24),
    };
    // SAFETY: `ctx` stays pinned on the stack across the synchronous `EnumWindows` traversal.
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(&mut ctx as *mut Ctx<'_> as isize));
    }
    ctx.out
}

/// Toggles "Show Desktop" while preserving Project Aurora's Desktop Widgets 100% visible with
/// zero flicker:
/// - If any visible, non-minimized user top-level app windows exist, snapshots them into
///   `saved_minimized`, minimizes them via `ShowWindowAsync(SW_MINIMIZE)`, and returns `true`.
/// - Otherwise, if `saved_minimized` is non-empty, restores them in reverse Z-order via
///   `ShowWindowAsync(SW_RESTORE)`, clears `saved_minimized`, and returns `false`.
pub fn toggle_show_desktop_preserving_widgets(
    own_hwnds: &HashSet<isize>,
    saved_minimized: &mut Vec<isize>,
) -> bool {
    let visible = enumerate_visible_user_windows(own_hwnds);
    match plan_show_desktop_toggle(&visible, saved_minimized) {
        ShowDesktopPlan::Minimize(list) => {
            for h in list {
                let hwnd = HWND(h as *mut std::ffi::c_void);
                // SAFETY: `ShowWindowAsync` safely posts a non-blocking minimize request to each
                // verified live window handle.
                unsafe {
                    if IsWindow(hwnd).as_bool() {
                        let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
                    }
                }
            }
            true
        }
        ShowDesktopPlan::Restore(list) => {
            for h in list {
                let hwnd = HWND(h as *mut std::ffi::c_void);
                // SAFETY: `ShowWindowAsync` safely restores live previously-minimized handles and
                // skips windows that closed in the meantime.
                unsafe {
                    if IsWindow(hwnd).as_bool() {
                        let _ = ShowWindowAsync(hwnd, SW_RESTORE);
                    }
                }
            }
            false
        }
        ShowDesktopPlan::Noop => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
        WS_EX_TOOLWINDOW, WS_POPUP,
    };

    unsafe extern "system" fn test_def_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: Delegates test window messages to standard Win32 `DefWindowProcW`.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn sample_candidate<'a>() -> ShowDesktopCandidate<'a> {
        ShowDesktopCandidate {
            hwnd: 0x1001,
            pid: 4242,
            visible: true,
            minimized: false,
            cloaked: false,
            is_native_taskbar: false,
            style: 0x14CF_0000,
            ex_style: 0,
            class_name: "Chrome_WidgetWin_1",
            title: "Project Aurora — Docs",
            width: 1280,
            height: 800,
        }
    }

    #[test]
    fn show_desktop_filter_excludes_shell_own_cloaked_and_tool_windows() {
        let mut own = HashSet::new();
        own.insert(0x9001);
        let own_pid = 777;

        let base = sample_candidate();
        assert!(is_show_desktop_minimize_candidate(&base, &own, own_pid));

        let mut own_win = base.clone();
        own_win.hwnd = 0x9001;
        assert!(!is_show_desktop_minimize_candidate(&own_win, &own, own_pid));

        let mut same_pid = base.clone();
        same_pid.pid = own_pid;
        assert!(!is_show_desktop_minimize_candidate(
            &same_pid, &own, own_pid
        ));

        let mut cloaked = base.clone();
        cloaked.cloaked = true;
        assert!(!is_show_desktop_minimize_candidate(&cloaked, &own, own_pid));

        let mut minimized = base.clone();
        minimized.minimized = true;
        assert!(!is_show_desktop_minimize_candidate(
            &minimized, &own, own_pid
        ));

        let mut tool = base.clone();
        tool.ex_style = WS_EX_TOOLWINDOW.0;
        assert!(!is_show_desktop_minimize_candidate(&tool, &own, own_pid));

        // Tool window explicitly promoted with WS_EX_APPWINDOW stays eligible
        let mut app_tool = tool.clone();
        app_tool.ex_style |= WS_EX_APPWINDOW.0;
        assert!(is_show_desktop_minimize_candidate(&app_tool, &own, own_pid));

        for cls in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "MultitaskingViewFrame",
            "XamlExplorerHostIslandWindow",
        ] {
            let mut sh = base.clone();
            sh.class_name = cls;
            assert!(
                !is_show_desktop_minimize_candidate(&sh, &own, own_pid),
                "{cls} must be excluded"
            );
        }

        let mut zero_rect = base.clone();
        zero_rect.width = 0;
        assert!(!is_show_desktop_minimize_candidate(
            &zero_rect, &own, own_pid
        ));

        let mut empty_title = base.clone();
        empty_title.title = "   ";
        assert!(!is_show_desktop_minimize_candidate(
            &empty_title,
            &own,
            own_pid
        ));
    }

    #[test]
    fn show_desktop_toggle_plan_snapshots_minimizes_and_restores_in_reverse_order() {
        let mut saved = Vec::new();
        assert_eq!(
            plan_show_desktop_toggle(&[], &mut saved),
            ShowDesktopPlan::Noop
        );

        // First toggle with 3 visible user windows -> Minimize in enum order & snapshot
        let plan1 = plan_show_desktop_toggle(&[101, 202, 303], &mut saved);
        assert_eq!(plan1, ShowDesktopPlan::Minimize(vec![101, 202, 303]));
        assert_eq!(saved, vec![101, 202, 303]);

        // Second toggle with 0 visible windows -> Restore in reverse order & clear snapshot
        let plan2 = plan_show_desktop_toggle(&[], &mut saved);
        assert_eq!(plan2, ShowDesktopPlan::Restore(vec![303, 202, 101]));
        assert!(saved.is_empty());

        // Third toggle with 0 visible & empty snapshot -> Noop
        assert_eq!(
            plan_show_desktop_toggle(&[], &mut saved),
            ShowDesktopPlan::Noop
        );

        // If user opens a new window while desktop is shown, toggling minimizes the new window
        let _ = plan_show_desktop_toggle(&[101, 202], &mut saved);
        let plan_new = plan_show_desktop_toggle(&[404], &mut saved);
        assert_eq!(plan_new, ShowDesktopPlan::Minimize(vec![404]));
        assert_eq!(saved, vec![404]);
    }

    #[test]
    fn desktop_defview_lookup_and_owner_attach_detach_roundtrip_cleanly() {
        assert!(!attach_desktop_owner(HWND::default()));
        detach_desktop_owner(HWND::default());

        let host = find_desktop_defview_host();
        // SAFETY: Creates a tiny hidden test popup window, exercises owner attach/detach, and destroys it.
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap();
            let cls = w!("AuroraDesktopHostTestWnd");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_def_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                cls,
                w!("Test"),
                WS_POPUP,
                -32000,
                -32000,
                16,
                16,
                None,
                None,
                hinst,
                None,
            )
            .unwrap();
            if let Some(expected_host) = host {
                assert!(attach_desktop_owner(hwnd));
                assert_eq!(
                    GetWindowLongPtrW(hwnd, GWLP_HWNDPARENT),
                    expected_host.0 as isize
                );
                detach_desktop_owner(hwnd);
                assert_eq!(GetWindowLongPtrW(hwnd, GWLP_HWNDPARENT), 0);
            }
            let _ = DestroyWindow(hwnd);
        }
    }
}
