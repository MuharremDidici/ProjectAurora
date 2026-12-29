//! Win32 window class registration and WndProc dispatch for [`crate::ShellOverlayWindow`] v2.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use anyhow::Result;
use aurora_core::PhysicalRect;
use aurora_render::LayoutFrame;
use aurora_win32::WM_AURORA_WAKE;
use crossbeam_channel::Sender;
use parking_lot::RwLock;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::POWERBROADCAST_SETTING;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::Shell::HDROP;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, GetWindowLongPtrW, LoadCursorW, RegisterClassW,
    CS_DBLCLKS, GWLP_USERDATA, HTCLIENT, HTTRANSPARENT, HWND_BOTTOM, IDC_ARROW, MA_ACTIVATE,
    MA_NOACTIVATE, OBJID_CLIENT, SWP_NOZORDER, WA_INACTIVE, WINDOWPOS, WM_ACTIVATE, WM_CANCELMODE,
    WM_CAPTURECHANGED, WM_CHAR, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND,
    WM_GETOBJECT, WM_HOTKEY, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_POWERBROADCAST, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_WINDOWPOSCHANGING, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_EX_ACCEPTFILES, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::a11y::A11yBridge;
pub use crate::actions::{OverlayEvent, WindowEvent};
use crate::display_power::{is_power_resume_wparam, is_session_resume_event, DisplayPowerTracker};
use crate::ime_input::query_ime_composition;

const WM_MOUSELEAVE: u32 = 0x02A3;
const PBT_APMPOWERSTATUSCHANGE: usize = 0x0A;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const MK_LBUTTON_MASK: usize = 0x0001;
const MK_SHIFT_MASK: usize = 0x0004;
const MK_CONTROL_MASK: usize = 0x0008;

pub(crate) struct WndBridge {
    pub(crate) win_id: usize,
    pub(crate) dpi_scale: f32,
    pub(crate) dpi_scale_bits: Arc<AtomicU32>,
    pub(crate) allow_activate: bool,
    pub(crate) capture_on_drag: bool,
    pub(crate) pin_to_bottom: bool,
    pub(crate) mouse_down: bool,
    pub(crate) press_origin_px: Option<(i16, i16)>,
    pub(crate) tracking_leave: bool,
    pub(crate) taskbar_created_msg: u32,
    pub(crate) power_tracker: Cell<DisplayPowerTracker>,
    pub(crate) frame: Arc<RwLock<LayoutFrame>>,
    pub(crate) a11y: A11yBridge,
    pub(crate) tx: Sender<WindowEvent>,
}

pub(crate) fn create_overlay_hwnd(bounds_px: PhysicalRect, pin_to_bottom: bool) -> Result<HWND> {
    // SAFETY: Registers a standard Win32 window class and creates a `WS_EX_NOREDIRECTIONBITMAP`
    // popup window with zero GDI redirection bitmap overhead.
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let cls = w!("ProjectAuroraNativeOverlayV9");
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(overlay_v2_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let mut ex =
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_ACCEPTFILES;
        if !pin_to_bottom {
            ex |= WS_EX_TOPMOST;
        }
        let hwnd = CreateWindowExW(
            ex,
            cls,
            w!("Project Aurora"),
            WS_POPUP,
            bounds_px.x,
            bounds_px.y,
            bounds_px.width.max(4),
            bounds_px.height.max(4),
            None,
            None,
            hinst,
            None,
        )?;
        Ok(hwnd)
    }
}

fn unpack_xy(lparam: LPARAM) -> (i16, i16) {
    let raw = lparam.0 as u32;
    ((raw & 0xFFFF) as i16, ((raw >> 16) & 0xFFFF) as i16)
}

fn mouse_modifiers(wparam: WPARAM) -> (bool, bool) {
    (
        (wparam.0 & MK_SHIFT_MASK) != 0,
        (wparam.0 & MK_CONTROL_MASK) != 0,
    )
}

fn client_dip(hwnd: HWND, lparam: Option<LPARAM>, dpi_scale: f32) -> (f32, f32) {
    let mut pt = POINT::default();
    if let Some(lp) = lparam {
        let (sx, sy) = unpack_xy(lp);
        (pt.x, pt.y) = (i32::from(sx), i32::from(sy));
    } else {
        // SAFETY: `GetCursorPos` writes into a valid stack-allocated `POINT`.
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return (0.0, 0.0);
        }
    }
    // SAFETY: `hwnd` is a live overlay window handle; `pt` is stack-allocated.
    let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
    let s = dpi_scale.max(1.0);
    (pt.x as f32 / s, pt.y as f32 / s)
}

/// Minimum pointer movement in physical pixels while holding LMB before engaging `SetCapture`
/// on drag-capable windows (`allow_activate || capture_on_drag`). Passive clicks NEVER capture.
pub(crate) const DRAG_CAPTURE_THRESHOLD_PX: i32 = 12;

fn should_capture_on_move(
    allow_activate: bool,
    capture_on_drag: bool,
    mouse_down: bool,
    press_origin_px: Option<(i16, i16)>,
    cur_px: (i16, i16),
) -> bool {
    if !mouse_down || !(allow_activate || capture_on_drag) {
        return false;
    }
    let Some((ox, oy)) = press_origin_px else {
        return false;
    };
    (i32::from(cur_px.0) - i32::from(ox)).abs() >= DRAG_CAPTURE_THRESHOLD_PX
        || (i32::from(cur_px.1) - i32::from(oy)).abs() >= DRAG_CAPTURE_THRESHOLD_PX
}

fn mouse_btn_capture_op(msg: u32) -> i8 {
    -i8::from(msg == WM_LBUTTONUP)
}

macro_rules! mouse_ev {
    ($v:ident, $w:expr, $x:expr, $y:expr, $s:expr, $c:expr) => {
        OverlayEvent::$v {
            win_id: $w,
            x_dip: $x,
            y_dip: $y,
            shift_down: $s,
            ctrl_down: $c,
        }
    };
}

pub(crate) fn frame_hit_test_is_client(frame: &LayoutFrame, x_dip: f32, y_dip: f32) -> bool {
    if frame.opaque_shells().is_empty() && frame.nodes().is_empty() {
        return false;
    }
    frame
        .opaque_shells()
        .iter()
        .any(|r| r.contains(x_dip, y_dip))
        || frame.hit_test(x_dip, y_dip).is_some()
}

/// Returns the explicit `WM_MOUSEACTIVATE` result: `MA_ACTIVATE` when the surface accepts focus,
/// or `MA_NOACTIVATE` for passive overlays — NEVER `MA_ACTIVATEANDEAT` or `MA_NOACTIVATEANDEAT`.
pub(crate) fn mouse_activate_result(allow_activate: bool) -> isize {
    if allow_activate {
        MA_ACTIVATE as isize
    } else {
        MA_NOACTIVATE as isize
    }
}

unsafe extern "system" fn overlay_v2_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: `GWLP_USERDATA` holds either `0` or the live `*mut WndBridge` set by `create`.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WndBridge };
    if ptr.is_null() {
        // SAFETY: Standard Win32 fallback when bridge is not attached yet or tearing down.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let mut capture_op: i8 = 0; // 1 = SetCapture, -1 = ReleaseCapture
    {
        // SAFETY: Scoped strictly before `DefWindowProcW` and `SetCapture`/`ReleaseCapture`
        // (which synchronously dispatch `WM_CAPTURECHANGED`) to prevent re-entrant aliasing.
        let b = unsafe { &mut *ptr };
        let win_id = b.win_id;
        if msg == b.taskbar_created_msg && b.taskbar_created_msg != 0 {
            let _ = b.tx.try_send(WindowEvent::TaskbarRecreated);
            return LRESULT(0);
        }
        match msg {
            WM_AURORA_WAKE => return LRESULT(0),
            WM_ERASEBKGND => return LRESULT(1),
            WM_GETOBJECT if (lparam.0 as i32) == OBJID_CLIENT.0 => {
                return b.a11y.handle_wm_getobject(hwnd, wparam, lparam);
            }
            WM_WINDOWPOSCHANGING if b.pin_to_bottom && lparam.0 != 0 => {
                // SAFETY: `lparam` points to a mutable `WINDOWPOS` struct during `WM_WINDOWPOSCHANGING`.
                let wp = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
                pin_windowpos_to_bottom(wp);
            }
            WM_NCHITTEST => {
                let (dx, dy) = client_dip(hwnd, Some(lparam), b.dpi_scale);
                let frame = b.frame.read();
                let h = if frame_hit_test_is_client(&frame, dx, dy) {
                    HTCLIENT as isize
                } else {
                    HTTRANSPARENT as isize
                };
                return LRESULT(h);
            }
            WM_MOUSEACTIVATE => return LRESULT(mouse_activate_result(b.allow_activate)),
            WM_ACTIVATE if ((wparam.0 & 0xFFFF) as u32) == WA_INACTIVE => {
                let _ = b.tx.try_send(WindowEvent::Deactivated { win_id });
            }
            WM_MOUSEMOVE => {
                if !b.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    // SAFETY: `tme.cbSize` matches `size_of::<TRACKMOUSEEVENT>()`.
                    let _ = unsafe { TrackMouseEvent(&mut tme) };
                    b.tracking_leave = true;
                }
                let ((x, y), s) = (unpack_xy(lparam), b.dpi_scale.max(1.0));
                let (shift_down, ctrl_down) = mouse_modifiers(wparam);
                b.mouse_down = (wparam.0 & MK_LBUTTON_MASK) != 0;
                if !b.mouse_down {
                    b.press_origin_px = None;
                } else if should_capture_on_move(
                    b.allow_activate,
                    b.capture_on_drag,
                    b.mouse_down,
                    b.press_origin_px,
                    (x, y),
                ) {
                    // SAFETY: `GetCapture` reads thread-local capture state without dispatching.
                    if unsafe { GetCapture() != hwnd } {
                        capture_op = 1;
                    }
                }
                let (x_dip, y_dip) = (f32::from(x) / s, f32::from(y) / s);
                let _ = b.tx.try_send(OverlayEvent::MouseMove {
                    win_id,
                    x_dip,
                    y_dip,
                    button_down: b.mouse_down,
                    shift_down,
                    ctrl_down,
                });
                if capture_op == 0 {
                    return LRESULT(0);
                }
            }
            WM_MOUSELEAVE => {
                b.tracking_leave = false;
                // SAFETY: `GetCapture` reads thread-local capture state without dispatching messages.
                if unsafe { GetCapture() != hwnd } {
                    b.mouse_down = false;
                    b.press_origin_px = None;
                }
                let _ = b.tx.try_send(OverlayEvent::MouseLeave { win_id });
                return LRESULT(0);
            }
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                b.press_origin_px = None;
                if b.mouse_down {
                    b.mouse_down = false;
                    let (x_dip, y_dip) = client_dip(hwnd, None, b.dpi_scale);
                    let _ =
                        b.tx.try_send(mouse_ev!(LeftUp, win_id, x_dip, y_dip, false, false));
                }
                if msg == WM_CANCELMODE {
                    capture_op = -1;
                } else {
                    return LRESULT(0);
                }
            }
            WM_MBUTTONDOWN | WM_RBUTTONDOWN => return LRESULT(0),
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_MBUTTONUP | WM_RBUTTONUP => {
                let ((x, y), s) = (unpack_xy(lparam), b.dpi_scale.max(1.0));
                let (xd, yd) = (f32::from(x) / s, f32::from(y) / s);
                let (sh, ct) = mouse_modifiers(wparam);
                capture_op = mouse_btn_capture_op(msg);
                let ev = match msg {
                    WM_LBUTTONDOWN => {
                        b.mouse_down = true;
                        b.press_origin_px = Some((x, y));
                        mouse_ev!(LeftDown, win_id, xd, yd, sh, ct)
                    }
                    WM_LBUTTONUP => {
                        b.mouse_down = false;
                        b.press_origin_px = None;
                        mouse_ev!(LeftUp, win_id, xd, yd, sh, ct)
                    }
                    WM_LBUTTONDBLCLK => {
                        b.mouse_down = true;
                        b.press_origin_px = Some((x, y));
                        mouse_ev!(DoubleClick, win_id, xd, yd, sh, ct)
                    }
                    WM_MBUTTONUP => mouse_ev!(MiddleClick, win_id, xd, yd, sh, ct),
                    _ => mouse_ev!(RightClick, win_id, xd, yd, sh, ct),
                };
                let _ = b.tx.try_send(ev);
                if capture_op == 0 {
                    return LRESULT(0);
                }
            }
            WM_MOUSEWHEEL => {
                let delta = i32::from(((wparam.0 >> 16) & 0xFFFF) as i16);
                let (shift_down, ctrl_down) = mouse_modifiers(wparam);
                let (x_dip, y_dip) = client_dip(hwnd, Some(lparam), b.dpi_scale);
                let _ = b.tx.try_send(OverlayEvent::Wheel {
                    win_id,
                    delta,
                    x_dip,
                    y_dip,
                    shift_down,
                    ctrl_down,
                });
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                let (c_vk, s_vk) = (i32::from(VK_CONTROL.0), i32::from(VK_SHIFT.0));
                // SAFETY: `GetKeyState` queries synchronous modifier state on the UI thread.
                let (ctrl, shift) = unsafe {
                    (
                        (GetKeyState(c_vk) as u16 & 0x8000) != 0,
                        (GetKeyState(s_vk) as u16 & 0x8000) != 0,
                    )
                };
                let vk = (wparam.0 & 0xFFFF) as u16;
                let _ = b.tx.try_send(WindowEvent::KeyDown {
                    win_id,
                    vk,
                    ctrl,
                    shift,
                });
                return LRESULT(0);
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32((wparam.0 & 0xFFFF) as u32) {
                    let _ = b.tx.try_send(WindowEvent::CharInput { win_id, ch });
                }
                return LRESULT(0);
            }
            WM_IME_COMPOSITION => {
                let (composition, committed) = query_ime_composition(hwnd, lparam.0 as u32);
                if composition.is_some() || committed.is_some() {
                    let _ = b.tx.try_send(WindowEvent::ImeComposition {
                        win_id,
                        composition,
                        committed,
                    });
                }
            }
            WM_IME_ENDCOMPOSITION => {
                let _ = b.tx.try_send(WindowEvent::ImeEnd { win_id });
            }
            WM_HOTKEY => {
                let id = wparam.0 as i32;
                let _ = b.tx.try_send(WindowEvent::Hotkey { id });
                return LRESULT(0);
            }
            WM_DROPFILES => {
                let hdrop = HDROP(wparam.0 as *mut std::ffi::c_void);
                let paths = aurora_win32::extract_dropped_files(hdrop);
                if !paths.is_empty() {
                    let _ = b.tx.try_send(WindowEvent::FilesDropped { win_id, paths });
                }
                return LRESULT(0);
            }
            WM_DPICHANGED if lparam.0 != 0 => {
                let dpi_scale = (f32::from(((wparam.0 & 0xFFFF) as u16).max(96)) / 96.0).max(1.0);
                // SAFETY: `lparam` points to Windows' suggested `RECT` for `WM_DPICHANGED`.
                let rc = unsafe { *(lparam.0 as *const RECT) };
                let (w, h) = ((rc.right - rc.left).max(4), (rc.bottom - rc.top).max(4));
                let suggested_bounds_px = PhysicalRect::new(rc.left, rc.top, w, h);
                b.dpi_scale = dpi_scale;
                b.dpi_scale_bits
                    .store(dpi_scale.to_bits(), Ordering::Relaxed);
                let _ = b.tx.try_send(WindowEvent::DpiChanged {
                    win_id,
                    dpi_scale,
                    suggested_bounds_px,
                });
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE => {
                let _ = b.tx.try_send(WindowEvent::DisplayChanged);
            }
            WM_WTSSESSION_CHANGE if is_session_resume_event(wparam.0) => {
                let _ = b.tx.try_send(WindowEvent::SessionUnlocked);
            }
            WM_POWERBROADCAST => handle_power_broadcast(b, wparam, lparam),
            _ => {}
        }
    }
    if capture_op != 0 {
        // SAFETY: `hwnd` is a live overlay window on this UI thread and `&mut WndBridge` was
        // dropped above, so synchronous `WM_CAPTURECHANGED` re-entry cannot alias `WndBridge`.
        unsafe {
            if capture_op > 0 {
                SetCapture(hwnd);
            } else if GetCapture() == hwnd {
                let _ = ReleaseCapture();
            }
        }
        return LRESULT(0);
    }
    // SAFETY: Standard Win32 default message processing after releasing mutable bridge borrow.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn pin_windowpos_to_bottom(wp: &mut WINDOWPOS) {
    wp.hwndInsertAfter = HWND_BOTTOM;
    wp.flags &= !SWP_NOZORDER;
}

fn handle_power_broadcast(b: &WndBridge, wparam: WPARAM, lparam: LPARAM) {
    let evt = wparam.0;
    if evt == PBT_APMPOWERSTATUSCHANGE {
        let _ = b.tx.try_send(WindowEvent::PowerChanged);
    } else if is_power_resume_wparam(evt) {
        let _ = b.tx.try_send(WindowEvent::PowerResumed);
    } else if evt == PBT_POWERSETTINGCHANGE && lparam.0 != 0 {
        // SAFETY: `lparam` points to `POWERBROADCAST_SETTING` during `PBT_POWERSETTINGCHANGE`.
        let pbs = unsafe { &*(lparam.0 as *const POWERBROADCAST_SETTING) };
        if pbs.DataLength < 1 {
            return;
        }
        let mut tracker = b.power_tracker.get();
        let Some(tr) = tracker.record(&pbs.PowerSetting, pbs.Data[0]) else {
            return;
        };
        b.power_tracker.set(tracker);
        let (source, is_display_off, is_wake) = (tr.source, tr.is_display_off, tr.is_wake);
        let _ = b.tx.try_send(WindowEvent::DisplayPowerChanged {
            source,
            is_display_off,
            is_wake,
        });
        if is_wake {
            let _ = b.tx.try_send(WindowEvent::PowerResumed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_guards_block_passive_clicks_and_engage_only_after_drag_threshold() {
        assert_eq!(WM_CAPTURECHANGED, 0x0215);
        assert_eq!(WM_CANCELMODE, 0x001F);
        // Passive LMB press NEVER triggers immediate SetCapture; LMB up always releases.
        assert_eq!(mouse_btn_capture_op(WM_LBUTTONDOWN), 0);
        assert_eq!(mouse_btn_capture_op(WM_LBUTTONUP), -1);
        assert_eq!(mouse_btn_capture_op(WM_RBUTTONUP), 0);

        // Non-activating passive overlay (allow_activate=false, capture_on_drag=false) NEVER captures.
        assert!(!should_capture_on_move(
            false,
            false,
            true,
            Some((10, 10)),
            (40, 10)
        ));
        // Drag-enabled overlay requires >= 12px movement while mouse_down is true.
        assert!(!should_capture_on_move(
            false,
            true,
            true,
            Some((10, 10)),
            (21, 20)
        ));
        assert!(should_capture_on_move(
            false,
            true,
            true,
            Some((10, 10)),
            (22, 10)
        ));
        assert!(should_capture_on_move(
            true,
            false,
            true,
            Some((10, 10)),
            (10, 22)
        ));
        assert!(!should_capture_on_move(
            true,
            true,
            false,
            Some((10, 10)),
            (40, 40)
        ));

        // Negative client coordinates occur during `SetCapture` drags above/left of window origin.
        let lparam = LPARAM((((-42i16 as u16) as u32) | (((-18i16 as u16) as u32) << 16)) as isize);
        assert_eq!(unpack_xy(lparam), (-42, -18));
        assert_eq!(
            mouse_modifiers(WPARAM(MK_SHIFT_MASK | MK_CONTROL_MASK)),
            (true, true)
        );
        assert_eq!(mouse_modifiers(WPARAM(0)), (false, false));

        // Verify WM_MOUSEACTIVATE never eats clicks (`MA_ACTIVATE` / `MA_NOACTIVATE` only).
        assert_eq!(mouse_activate_result(true), MA_ACTIVATE as isize);
        assert_eq!(mouse_activate_result(false), MA_NOACTIVATE as isize);
        assert_ne!(mouse_activate_result(true), 2); // MA_ACTIVATEANDEAT
        assert_ne!(mouse_activate_result(false), 4); // MA_NOACTIVATEANDEAT

        // Empty LayoutFrame returns false (`HTTRANSPARENT`) so stale bounds never eat clicks.
        let empty = LayoutFrame::builder(0, 0, aurora_render::RectF::default(), 1.0).build();
        assert!(!frame_hit_test_is_client(&empty, 10.0, 10.0));

        // Verify WM_WINDOWPOSCHANGING pins DesktopBottom overlays cleanly to HWND_BOTTOM
        // (preserving DefView owner Z-order above wallpaper during Win+D).
        let mut wp = WINDOWPOS {
            flags: SWP_NOZORDER,
            ..Default::default()
        };
        pin_windowpos_to_bottom(&mut wp);
        assert_eq!(wp.hwndInsertAfter, HWND_BOTTOM);
        assert_eq!(wp.flags & SWP_NOZORDER, Default::default());
    }
}
