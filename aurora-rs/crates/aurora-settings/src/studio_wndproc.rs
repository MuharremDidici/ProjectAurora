//! Non-reentrant Win32 WndProc for Settings Studio (`studio_host.rs` owns GPU/glass host state).
//!
//! Drops the `RefCell<StudioHost>` borrow BEFORE every `DefWindowProcW`, `ShowWindow`,
//! `SetWindowPos`, `SendMessageW(SC_MOVE)`, or `on_command` callback so modal resize/move loops
//! and synchronous `WM_SIZE` / `WM_PAINT` dispatches NEVER fail `try_borrow_mut()`.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ScreenToClient, ValidateRect, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetClientRect, GetWindowLongPtrW, IsZoomed, PostQuitMessage, GWLP_USERDATA,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, MA_ACTIVATE, MINMAXINFO, SIZE_MAXIMIZED, SIZE_MINIMIZED, WM_ACTIVATE, WM_CHAR,
    WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_PAINT, WM_SIZE, WM_SIZING,
};

use crate::action_ids::StudioHitTarget;
use crate::layout::{STUDIO_MIN_HEIGHT_DIP, STUDIO_MIN_WIDTH_DIP};
use crate::model::StudioCommand;
use crate::studio_host::{
    execute_deferred_win_action, should_trigger_external_sync, DeferredWinAction, StudioHost,
};
use crate::studio_updater::WM_STUDIO_UPDATE_EVENT;
use crate::studio_window::{handle_studio_char_input, handle_studio_key_event};

const WM_MOUSELEAVE: u32 = 0x02A3;
const RESIZE_BORDER_DIP: f32 = 6.0;

/// Explicitly activates the Studio window WITHOUT eating the activating click (`MA_ACTIVATE`),
/// guaranteeing every button, card, and toggle responds on the VERY FIRST click when unfocused.
pub(crate) fn mouse_activate_response(msg: u32) -> Option<LRESULT> {
    (msg == WM_MOUSEACTIVATE).then_some(LRESULT(MA_ACTIVATE as isize))
}

pub(crate) unsafe extern "system" fn studio_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Handle frameless client calculation & background suppression BEFORE `GWLP_USERDATA` is
    // attached so `CreateWindowExW` and initial `SetWindowPos` never carve an ~8 px `WS_THICKFRAME`
    // non-client inset or flash a GDI background before the first resize.
    if msg == WM_NCCALCSIZE && wparam.0 != 0 {
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }

    // SAFETY: `GWLP_USERDATA` holds either 0 or the live stack-pinned `*const RefCell<StudioHost>`
    // installed by `run_settings_studio` on this STA thread.
    let raw = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    if raw == 0 {
        // SAFETY: Delegates unhandled pre-attach / post-detach messages to `DefWindowProcW`.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = raw as *const RefCell<StudioHost<'static>>;

    let (handled, deferred, callback_cmds, mut detached_cb) = {
        // SAFETY: Non-null pointer is valid while `run_settings_studio` is active on this STA thread.
        let Ok(mut host) = (unsafe { &*cell }).try_borrow_mut() else {
            // SAFETY: Re-entrant callback falls through safely without aliasing `&mut`.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        let mut deferred = Vec::new();
        let mut callback_cmds = Vec::new();
        let handled = dispatch_studio_message(
            &mut host,
            hwnd,
            msg,
            wparam,
            lparam,
            &mut deferred,
            &mut callback_cmds,
        );
        let detached_cb = if callback_cmds.is_empty() {
            None
        } else {
            host.begin_command_callback()
        };
        (handled, deferred, callback_cmds, detached_cb)
    };

    if let Some(ref mut cb) = detached_cb {
        for cmd in &callback_cmds {
            cb(cmd);
        }
    }
    if detached_cb.is_some() || !callback_cmds.is_empty() {
        // SAFETY: Restores the command callback and drains any deferred external sync or disk
        // re-hydration once `host` is no longer borrowed by `cb`.
        if let Ok(mut host) = (unsafe { &*cell }).try_borrow_mut() {
            host.finish_command_callback(detached_cb, &callback_cmds);
        }
    }

    for action in deferred {
        execute_deferred_win_action(hwnd, action);
    }

    if let Some(res) = handled {
        return res;
    }
    // SAFETY: `RefCell` borrow was dropped above; safe to enter Win32 modal move/resize loops.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn dispatch_studio_message(
    host: &mut StudioHost<'_>,
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    deferred: &mut Vec<DeferredWinAction>,
    callback_cmds: &mut Vec<StudioCommand>,
) -> Option<LRESULT> {
    if host.widgets_changed_msg != 0 && msg == host.widgets_changed_msg {
        let _ = host.run_external_sync();
        return Some(LRESULT(0));
    }
    if msg == WM_STUDIO_UPDATE_EVENT {
        host.drain_update_events(deferred);
        return Some(LRESULT(0));
    }

    match msg {
        WM_MOUSEACTIVATE => mouse_activate_response(msg),
        WM_ACTIVATE => {
            if should_trigger_external_sync(msg, wparam.0, host.widgets_changed_msg) {
                let _ = host.run_external_sync();
            }
            // Fall through to `DefWindowProcW` so activation/focus handling stays native.
            None
        }
        WM_ERASEBKGND => Some(LRESULT(1)),
        WM_NCCALCSIZE if wparam.0 != 0 => Some(LRESULT(0)),
        WM_GETMINMAXINFO => {
            handle_get_min_max_info(host, hwnd, lparam);
            Some(LRESULT(0))
        }
        WM_NCHITTEST => Some(LRESULT(hit_test_nc(host, hwnd, lparam) as isize)),
        WM_NCLBUTTONDBLCLK if wparam.0 == HTCAPTION as usize => {
            deferred.push(DeferredWinAction::ToggleMaximize);
            Some(LRESULT(0))
        }
        WM_LBUTTONDBLCLK => {
            let x = ((lparam.0 & 0xFFFF) as i16 as f32) / host.dpi_scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / host.dpi_scale;
            let is_caption = host
                .last_frame
                .as_ref()
                .and_then(|f| f.hit_test(x, y))
                .and_then(|n| StudioHitTarget::from_hit_action(n.action))
                == Some(StudioHitTarget::TitlebarDrag);
            if is_caption {
                deferred.push(DeferredWinAction::ToggleMaximize);
            } else {
                on_left_button_down(host, hwnd, lparam, deferred, callback_cmds);
            }
            Some(LRESULT(0))
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as u32).max(96) as f32;
            host.dpi_scale = new_dpi / 96.0;
            host.surface.set_dpi(new_dpi);
            if lparam.0 != 0 {
                // SAFETY: `WM_DPICHANGED` passes a valid suggested `*const RECT` in `lparam`.
                let rc = unsafe { *(lparam.0 as *const RECT) };
                deferred.push(DeferredWinAction::SetWindowRect(rc));
            }
            host.state.bump_revision();
            host.repaint();
            Some(LRESULT(0))
        }
        WM_SIZING => {
            if lparam.0 != 0 {
                // SAFETY: `WM_SIZING` passes a valid mutable `*mut RECT` in `lparam`.
                let rc = unsafe { &mut *(lparam.0 as *mut RECT) };
                let min_w = (STUDIO_MIN_WIDTH_DIP * host.dpi_scale).round() as i32;
                let min_h = (STUDIO_MIN_HEIGHT_DIP * host.dpi_scale).round() as i32;
                if rc.right - rc.left < min_w {
                    rc.right = rc.left + min_w;
                }
                if rc.bottom - rc.top < min_h {
                    rc.bottom = rc.top + min_h;
                }
            }
            Some(LRESULT(1))
        }
        WM_SIZE => {
            if wparam.0 != SIZE_MINIMIZED as usize {
                let (w, h) = live_client_size(hwnd, lparam);
                if w >= 4 && h >= 4 {
                    // SAFETY: Read-only window zoom query on our owned `hwnd`.
                    let max =
                        wparam.0 == SIZE_MAXIMIZED as usize || unsafe { IsZoomed(hwnd).as_bool() };
                    host.sync_surface_size(w, h, max);
                }
            }
            Some(LRESULT(0))
        }
        WM_EXITSIZEMOVE => {
            let (w, h) = live_client_size(hwnd, LPARAM(0));
            if w >= 4 && h >= 4 {
                // SAFETY: Read-only window zoom query on our owned `hwnd`.
                let max = unsafe { IsZoomed(hwnd).as_bool() };
                host.sync_surface_size(w, h, max);
            }
            Some(LRESULT(0))
        }
        WM_PAINT => {
            host.repaint();
            // SAFETY: Validates client area so `DefWindowProcW` does not paint GDI background.
            unsafe {
                let _ = ValidateRect(hwnd, None);
            }
            Some(LRESULT(0))
        }
        WM_MOUSEMOVE => {
            on_mouse_move(host, hwnd, lparam, deferred, callback_cmds);
            Some(LRESULT(0))
        }
        WM_MOUSELEAVE => {
            host.tracking_leave = false;
            if host.state.hovered_node.take().is_some() {
                host.state.bump_revision();
                host.repaint();
            }
            Some(LRESULT(0))
        }
        WM_LBUTTONDOWN => {
            on_left_button_down(host, hwnd, lparam, deferred, callback_cmds);
            Some(LRESULT(0))
        }
        WM_LBUTTONUP => {
            if host.active_drag.take().is_some() {
                // SAFETY: Releases pointer capture acquired on `WM_LBUTTONDOWN`.
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            if host.state.pressed_node.take().is_some() {
                host.state.bump_revision();
                host.repaint();
            }
            Some(LRESULT(0))
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            let step = -(delta as f32 / 120.0) * 56.0;
            let next = (host.state.scroll_y + step).clamp(0.0, host.state.max_scroll_y);
            if (next - host.state.scroll_y).abs() > 0.5 {
                host.state.scroll_y = next;
                host.state.bump_revision();
                host.repaint();
            }
            Some(LRESULT(0))
        }
        WM_KEYDOWN => {
            // SAFETY: `GetKeyState` is a read-only keyboard modifier query.
            let ctrl = unsafe { (GetKeyState(i32::from(VK_CONTROL.0)) as u16 & 0x8000) != 0 };
            // SAFETY: `GetKeyState` is a read-only keyboard modifier query.
            let shift = unsafe { (GetKeyState(i32::from(VK_SHIFT.0)) as u16 & 0x8000) != 0 };
            let vk = (wparam.0 & 0xFFFF) as u16;
            let frame_clone = host.last_frame.clone();
            let close = handle_studio_key_event(host.state, frame_clone.as_ref(), vk, ctrl, shift);
            host.collect_commands(deferred, callback_cmds);
            if close {
                host.closed = true;
                // SAFETY: Posts quit for clean on-demand Studio teardown on `Esc`.
                unsafe {
                    PostQuitMessage(0);
                }
            } else {
                host.repaint();
            }
            Some(LRESULT(0))
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32((wparam.0 & 0xFFFF) as u32) {
                handle_studio_char_input(host.state, ch);
                host.repaint();
            }
            Some(LRESULT(0))
        }
        WM_CLOSE | WM_DESTROY => {
            host.closed = true;
            // SAFETY: Ends the modal Settings Studio message loop so all GPU/COM objects drop cleanly.
            unsafe {
                PostQuitMessage(0);
            }
            Some(LRESULT(0))
        }
        _ => None,
    }
}

fn handle_get_min_max_info(host: &StudioHost<'_>, hwnd: HWND, lparam: LPARAM) {
    if lparam.0 == 0 {
        return;
    }
    // SAFETY: `WM_GETMINMAXINFO` delivers a valid mutable `*mut MINMAXINFO` in `lparam`.
    let mmi = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
    mmi.ptMinTrackSize.x = (STUDIO_MIN_WIDTH_DIP * host.dpi_scale).round() as i32;
    mmi.ptMinTrackSize.y = (STUDIO_MIN_HEIGHT_DIP * host.dpi_scale).round() as i32;
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Read-only query of the active monitor's work area for frameless maximize.
    let ok = unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        !hmon.is_invalid() && GetMonitorInfoW(hmon, &mut mi).as_bool()
    };
    if ok {
        let work = mi.rcWork;
        let mon = mi.rcMonitor;
        mmi.ptMaxPosition.x = work.left - mon.left;
        mmi.ptMaxPosition.y = work.top - mon.top;
        mmi.ptMaxSize.x = (work.right - work.left).max(mmi.ptMinTrackSize.x);
        mmi.ptMaxSize.y = (work.bottom - work.top).max(mmi.ptMinTrackSize.y);
        mmi.ptMaxTrackSize.x = (mon.right - mon.left).max(3840);
        mmi.ptMaxTrackSize.y = (mon.bottom - mon.top).max(2160);
    }
}

fn live_client_size(hwnd: HWND, lparam: LPARAM) -> (u32, u32) {
    let lp_w = (lparam.0 & 0xFFFF) as u32;
    let lp_h = ((lparam.0 >> 16) & 0xFFFF) as u32;
    if lp_w >= 4 && lp_h >= 4 {
        return (lp_w, lp_h);
    }
    let mut rc = RECT::default();
    // SAFETY: `GetClientRect` writes live client bounds into stack `rc`.
    let _ = unsafe { GetClientRect(hwnd, &mut rc) };
    (
        (rc.right - rc.left).max(0) as u32,
        (rc.bottom - rc.top).max(0) as u32,
    )
}

fn hit_test_nc(host: &StudioHost<'_>, hwnd: HWND, lparam: LPARAM) -> u32 {
    let mut pt = POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    // SAFETY: `hwnd` is valid; `ScreenToClient` converts cursor coordinates into client space.
    unsafe {
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    let x = pt.x as f32 / host.dpi_scale;
    let y = pt.y as f32 / host.dpi_scale;
    let w = host.width_px as f32 / host.dpi_scale;
    let h = host.height_px as f32 / host.dpi_scale;

    // SAFETY: Read-only window zoom check on our owned `hwnd`.
    if !unsafe { IsZoomed(hwnd).as_bool() } {
        let b = RESIZE_BORDER_DIP;
        match (x < b, x > w - b, y < b, y > h - b) {
            (true, _, true, _) => return HTTOPLEFT,
            (_, true, true, _) => return HTTOPRIGHT,
            (true, _, _, true) => return HTBOTTOMLEFT,
            (_, true, _, true) => return HTBOTTOMRIGHT,
            (true, _, _, _) => return HTLEFT,
            (_, true, _, _) => return HTRIGHT,
            (_, _, true, _) => return HTTOP,
            (_, _, _, true) => return HTBOTTOM,
            _ => {}
        }
    }

    let is_caption = host
        .last_frame
        .as_ref()
        .and_then(|f| f.hit_test(x, y))
        .and_then(|n| StudioHitTarget::from_hit_action(n.action))
        == Some(StudioHitTarget::TitlebarDrag);
    if is_caption {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

fn on_mouse_move(
    host: &mut StudioHost<'_>,
    hwnd: HWND,
    lparam: LPARAM,
    deferred: &mut Vec<DeferredWinAction>,
    callback_cmds: &mut Vec<StudioCommand>,
) {
    if !host.tracking_leave {
        let mut tme = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        // SAFETY: `tme.cbSize` matches `size_of::<TRACKMOUSEEVENT>()` for our owned `hwnd`.
        unsafe {
            let _ = TrackMouseEvent(&mut tme);
        }
        host.tracking_leave = true;
    }
    let x = ((lparam.0 & 0xFFFF) as i16 as f32) / host.dpi_scale;
    let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / host.dpi_scale;
    if let Some((drag_target, bounds)) = host.active_drag {
        if host
            .state
            .apply_hit_action(drag_target.to_hit_action(), x, y, bounds)
        {
            host.collect_commands(deferred, callback_cmds);
            host.repaint();
        }
        return;
    }
    let next_hover = host
        .last_frame
        .as_ref()
        .and_then(|f| f.hit_test(x, y))
        .map(|n| n.id);
    if next_hover != host.state.hovered_node {
        host.state.hovered_node = next_hover;
        host.state.bump_revision();
        host.repaint();
    }
}

fn on_left_button_down(
    host: &mut StudioHost<'_>,
    hwnd: HWND,
    lparam: LPARAM,
    deferred: &mut Vec<DeferredWinAction>,
    callback_cmds: &mut Vec<StudioCommand>,
) {
    let x = ((lparam.0 & 0xFFFF) as i16 as f32) / host.dpi_scale;
    let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) / host.dpi_scale;
    host.state.keyboard_focus_visible = false;
    let hit = host
        .last_frame
        .as_ref()
        .and_then(|f| f.hit_test(x, y))
        .map(|n| (n.id, n.action, n.bounds));
    let Some((id, action, bounds)) = hit else {
        host.state.search_focused = false;
        host.state.bump_revision();
        host.repaint();
        return;
    };
    host.state.pressed_node = Some(id);
    if let Some(target) = StudioHitTarget::from_hit_action(action) {
        if target == StudioHitTarget::TitlebarDrag {
            deferred.push(DeferredWinAction::StartCaptionDrag);
            return;
        }
        if matches!(
            target,
            StudioHitTarget::HsvSvPad
                | StudioHitTarget::HsvHueBar
                | StudioHitTarget::BlurSlider
                | StudioHitTarget::OpacitySlider
                | StudioHitTarget::ContrastSlider
                | StudioHitTarget::DockScaleSlider
                | StudioHitTarget::DockIconSizeSlider
                | StudioHitTarget::DockMagSlider
        ) {
            host.active_drag = Some((target, bounds));
            // SAFETY: Captures pointer for smooth continuous HSV/slider drag.
            unsafe {
                let _ = SetCapture(hwnd);
            }
        }
        if target != StudioHitTarget::SearchBox {
            host.state.search_focused = false;
        }
    }
    let _ = host.state.apply_hit_action(action, x, y, bounds);
    host.collect_commands(deferred, callback_cmds);
    host.repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{MA_ACTIVATEANDEAT, WM_MOUSEMOVE};

    #[test]
    fn wm_mouseactivate_returns_ma_activate_without_eating_first_click() {
        let res = mouse_activate_response(WM_MOUSEACTIVATE);
        assert_eq!(res, Some(LRESULT(MA_ACTIVATE as isize)));
        assert_ne!(res, Some(LRESULT(MA_ACTIVATEANDEAT as isize)));
        assert_eq!(mouse_activate_response(WM_MOUSEMOVE), None);
    }
}
