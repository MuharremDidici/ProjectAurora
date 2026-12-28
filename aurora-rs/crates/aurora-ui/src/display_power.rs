//! Display-power wake detection across all 3 Windows display power GUIDs and RAII guards
//! for Win32 power notification & GDI region handles.
//!
//! Ported from `aurora-app/src/webview_host.rs` Wave-1 stability hardening so Pure Native
//! `ShellOverlayWindow` v2 retains identical Modern Standby / display-wake resilience.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use aurora_core::PhysicalRect;
use aurora_win32::{
    attach_desktop_owner, detach_desktop_owner, register_ole_drop_target, revoke_ole_drop_target,
    DropTargetCallbacks,
};
use crossbeam_channel::Sender;
use windows::core::GUID;
use windows::Win32::Foundation::{HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, ScreenToClient, SetWindowRgn, HRGN, RGN_OR,
};
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::Shell::DragAcceptFiles;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetWindowRect, SetWindowLongPtrW, DEVICE_NOTIFY_WINDOW_HANDLE, GWLP_USERDATA,
};

use crate::actions::WindowEvent;
use crate::window_proc::WndBridge;

/// Windows `GUID_CONSOLE_DISPLAY_STATE` (`0` = off, `1` = on, `2` = dimmed).
pub const GUID_CONSOLE_DISPLAY_STATE: GUID =
    GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
/// Windows `GUID_SESSION_DISPLAY_STATUS` (`0` = off, `1` = on, `2` = dimmed).
pub const GUID_SESSION_DISPLAY_STATUS: GUID =
    GUID::from_u128(0x2b84c20e_ad23_4ddf_93db_05ffbd7efca5);
/// Windows `GUID_MONITOR_POWER_ON` (`0` = off, `1` = on).
pub const GUID_MONITOR_POWER_ON: GUID = GUID::from_u128(0x02731015_4510_4526_99e6_e5a17ebd1aea);

/// All three Windows display power setting GUIDs registered on `ShellOverlayWindow` v2.
pub const DISPLAY_POWER_GUIDS: [GUID; 3] = [
    GUID_CONSOLE_DISPLAY_STATE,
    GUID_SESSION_DISPLAY_STATUS,
    GUID_MONITOR_POWER_ON,
];

/// Tracks per-GUID display power states independently so interleaved console/session/monitor
/// off -> on transitions always emit accurate display-wake signals without false positives on
/// initial registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayPowerTracker {
    console_display_state: u8,
    session_display_status: u8,
    monitor_power_on: u8,
}

impl Default for DisplayPowerTracker {
    fn default() -> Self {
        Self {
            console_display_state: u8::MAX,
            session_display_status: u8::MAX,
            monitor_power_on: u8::MAX,
        }
    }
}

/// Outcome of recording a `PBT_POWERSETTINGCHANGE` notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayPowerTransition {
    pub source: &'static str,
    pub previous: Option<u8>,
    pub next: u8,
    pub is_wake: bool,
    pub is_display_off: bool,
}

impl DisplayPowerTracker {
    /// Records an observed state byte for one of the three Windows display power GUIDs.
    /// Returns `None` for unrelated GUIDs.
    pub fn record(&mut self, guid: &GUID, next: u8) -> Option<DisplayPowerTransition> {
        let (source, slot) = if *guid == GUID_CONSOLE_DISPLAY_STATE {
            ("console", &mut self.console_display_state)
        } else if *guid == GUID_SESSION_DISPLAY_STATUS {
            ("session", &mut self.session_display_status)
        } else if *guid == GUID_MONITOR_POWER_ON {
            ("monitor", &mut self.monitor_power_on)
        } else {
            return None;
        };
        let previous = if *slot == u8::MAX { None } else { Some(*slot) };
        *slot = next;
        Some(DisplayPowerTransition {
            source,
            previous,
            next,
            is_wake: is_display_power_wake(previous, next),
            is_display_off: next == 0,
        })
    }

    /// Returns `true` if any tracked display source currently reports off (`0`).
    pub fn any_display_off(&self) -> bool {
        self.console_display_state == 0
            || self.session_display_status == 0
            || self.monitor_power_on == 0
    }
}

/// Returns `true` when `wparam` of `WM_POWERBROADCAST` is `PBT_APMRESUMESUSPEND` or
/// `PBT_APMRESUMEAUTOMATIC`.
pub const fn is_power_resume_wparam(evt: usize) -> bool {
    evt == 0x07 || evt == 0x12
}

/// Returns `true` when `wparam` of `WM_WTSSESSION_CHANGE` signals console/remote reconnect or unlock.
pub const fn is_session_resume_event(evt: usize) -> bool {
    matches!(evt, 0x1 | 0x3 | 0x8)
}

/// Returns `true` strictly on `Off(0)/Dim(2) -> On(1)` transitions (ignoring initial registration).
pub const fn is_display_power_wake(prev: Option<u8>, next: u8) -> bool {
    next == 1 && matches!(prev, Some(0) | Some(2))
}

/// RAII wrapper around `HPOWERNOTIFY` guaranteeing deterministic unregistration on drop.
pub struct PowerNotifyGuard(HPOWERNOTIFY);

impl PowerNotifyGuard {
    /// Registers a `PBT_POWERSETTINGCHANGE` subscription for `guid` on `hwnd`.
    pub fn register(hwnd: HWND, guid: &GUID) -> Option<Self> {
        if hwnd.0.is_null() {
            return None;
        }
        // SAFETY: `hwnd` is a valid Win32 window handle; `guid` points to a valid static `GUID`;
        // `DEVICE_NOTIFY_WINDOW_HANDLE` routes notifications to `hwnd`'s WndProc.
        let handle = unsafe {
            RegisterPowerSettingNotification(HANDLE(hwnd.0), guid, DEVICE_NOTIFY_WINDOW_HANDLE)
        }
        .ok()?;
        Some(Self(handle))
    }
}

impl Drop for PowerNotifyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was obtained from `RegisterPowerSettingNotification` and is
            // unregistered exactly once when `PowerNotifyGuard` drops.
            unsafe {
                let _ = UnregisterPowerSettingNotification(self.0);
            }
        }
    }
}

/// RAII wrapper around a Win32 `HRGN` preventing GDI object leaks on early returns or failed
/// `SetWindowRgn` calls. Call [`HrgnGuard::into_transferred`] only AFTER `SetWindowRgn` succeeds.
pub struct HrgnGuard(HRGN);

impl HrgnGuard {
    pub fn new(hrgn: HRGN) -> Option<Self> {
        if hrgn.is_invalid() || hrgn.0.is_null() {
            None
        } else {
            Some(Self(hrgn))
        }
    }

    pub fn raw(&self) -> HRGN {
        self.0
    }

    /// Relinquishes ownership after Windows takes ownership via successful `SetWindowRgn`.
    pub fn into_transferred(mut self) {
        self.0 = HRGN::default();
    }
}

impl Drop for HrgnGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            // SAFETY: `self.0` is an owned GDI region handle not transferred to the OS.
            unsafe {
                let _ = DeleteObject(self.0);
            }
        }
    }
}

/// RAII owner for the Win32 overlay `HWND`, WTS session registration, and boxed `WndBridge`.
///
/// Created immediately after `create_overlay_hwnd` succeeds and stored as the **last** field of
/// [`crate::ShellOverlayWindow`] so both partial-init `Err` unwinds and normal drops release COM
/// surfaces, WinRT glass, UIA, and power notifications before `DestroyWindow` and bridge cleanup.
pub(crate) struct OverlayHandleGuard {
    hwnd: HWND,
    wts_registered: bool,
    desktop_owner_attached: Cell<bool>,
    ole_drop_registered: bool,
    bridge_ptr: *mut WndBridge,
}

impl OverlayHandleGuard {
    pub(crate) fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            wts_registered: false,
            desktop_owner_attached: Cell::new(false),
            ole_drop_registered: false,
            bridge_ptr: std::ptr::null_mut(),
        }
    }

    pub(crate) fn attach_desktop_owner(&self) -> bool {
        let attached = attach_desktop_owner(self.hwnd);
        if attached {
            self.desktop_owner_attached.set(true);
        }
        attached
    }

    pub(crate) fn enable_ole_drop_target(
        &mut self,
        win_id: usize,
        dpi_scale_bits: Arc<AtomicU32>,
        tx: Sender<WindowEvent>,
    ) -> bool {
        if self.ole_drop_registered {
            return true;
        }
        let hwnd_raw = self.hwnd.0 as isize;
        let to_local_dip = move |sx: i32, sy: i32, bits: &AtomicU32| -> (f32, f32) {
            let mut pt = POINT { x: sx, y: sy };
            // SAFETY: `hwnd_raw` stays live until `revoke_ole_drop_target` runs in `Drop`.
            let _ = unsafe { ScreenToClient(HWND(hwnd_raw as *mut std::ffi::c_void), &mut pt) };
            let scale = f32::from_bits(bits.load(Ordering::Relaxed)).max(1.0);
            (pt.x as f32 / scale, pt.y as f32 / scale)
        };
        let (tx_over, bits_over) = (tx.clone(), Arc::clone(&dpi_scale_bits));
        let tx_leave = tx.clone();
        let (tx_drop, bits_drop) = (tx, dpi_scale_bits);
        let callbacks = DropTargetCallbacks::new(
            move |sx, sy| {
                let (x_dip, y_dip) = to_local_dip(sx, sy, &bits_over);
                let _ = tx_over.try_send(WindowEvent::DragHover {
                    win_id,
                    x_dip,
                    y_dip,
                });
            },
            move || {
                let _ = tx_leave.try_send(WindowEvent::DragLeave { win_id });
            },
            move |paths, sx, sy| {
                let (x_dip, y_dip) = to_local_dip(sx, sy, &bits_drop);
                let _ = tx_drop.try_send(WindowEvent::FilesDroppedAt {
                    win_id,
                    paths,
                    x_dip,
                    y_dip,
                });
            },
        );
        self.ole_drop_registered = register_ole_drop_target(self.hwnd, callbacks);
        self.ole_drop_registered
    }

    pub(crate) fn attach_bridge(&mut self, bridge: Box<WndBridge>) {
        let ptr = Box::into_raw(bridge);
        // SAFETY: `self.hwnd` is owned exclusively by this guard; `ptr` stays valid until
        // `OverlayHandleGuard::drop` clears `GWLP_USERDATA` to `0` and destroys `self.hwnd`.
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, ptr as isize);
            DragAcceptFiles(self.hwnd, true);
            if !self.bridge_ptr.is_null() {
                drop(Box::from_raw(self.bridge_ptr));
            }
        }
        self.bridge_ptr = ptr;
    }

    pub(crate) fn register_wts(&mut self) {
        if self.wts_registered {
            return;
        }
        // SAFETY: `self.hwnd` is a valid top-level Win32 window registered for session events.
        self.wts_registered =
            unsafe { WTSRegisterSessionNotification(self.hwnd, NOTIFY_FOR_THIS_SESSION).is_ok() };
    }

    pub(crate) fn window_rect_px(&self, fallback: PhysicalRect) -> PhysicalRect {
        let mut rc = RECT::default();
        // SAFETY: `self.hwnd` is valid for the lifetime of `OverlayHandleGuard`.
        if unsafe { GetWindowRect(self.hwnd, &mut rc) }.is_ok() {
            PhysicalRect::new(
                rc.left,
                rc.top,
                (rc.right - rc.left).max(1),
                (rc.bottom - rc.top).max(1),
            )
        } else {
            fallback
        }
    }

    pub(crate) fn bridge_ptr(&self) -> *mut WndBridge {
        self.bridge_ptr
    }

    /// Updates kernel `SetWindowRgn` for `self.hwnd` using deterministic RAII `HrgnGuard`s.
    pub(crate) fn apply_window_region(&self, rects: &[PhysicalRect]) {
        if let Some(combined) = build_combined_hrgn(rects) {
            // SAFETY: `self.hwnd` is live and `combined.raw()` is a valid `HRGN`; ownership
            // transfers to Windows only when `SetWindowRgn` returns non-zero.
            if unsafe { SetWindowRgn(self.hwnd, combined.raw(), true) } != 0 {
                combined.into_transferred();
            }
        }
    }
}

/// Builds a combined GDI `HRGN` from physical-pixel interactive region rectangles using `RGN_OR`.
pub(crate) fn build_combined_hrgn(rects: &[PhysicalRect]) -> Option<HrgnGuard> {
    // SAFETY: Every `CreateRectRgn` result is wrapped in RAII `HrgnGuard` before `CombineRgn`.
    unsafe {
        let mk = |r: PhysicalRect| HrgnGuard::new(CreateRectRgn(r.x, r.y, r.right(), r.bottom()));
        let combined = rects
            .first()
            .copied()
            .and_then(mk)
            .or_else(|| HrgnGuard::new(CreateRectRgn(0, 0, 0, 0)))?;
        for &r in rects.iter().skip(1) {
            if let Some(next) = mk(r) {
                let _ = CombineRgn(combined.raw(), combined.raw(), next.raw(), RGN_OR);
            }
        }
        Some(combined)
    }
}

impl Drop for OverlayHandleGuard {
    fn drop(&mut self) {
        if self.ole_drop_registered {
            let _ = revoke_ole_drop_target(self.hwnd);
            self.ole_drop_registered = false;
        }
        if self.desktop_owner_attached.replace(false) {
            detach_desktop_owner(self.hwnd);
        }
        // SAFETY: Releases WTS subscription, clears `GWLP_USERDATA`, destroys `hwnd`, and reclaims
        // `Box<WndBridge>` once no further WndProc messages can arrive.
        unsafe {
            if self.wts_registered {
                let _ = WTSUnRegisterSessionNotification(self.hwnd);
                self.wts_registered = false;
            }
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            if !self.bridge_ptr.is_null() {
                drop(Box::from_raw(self.bridge_ptr));
                self.bridge_ptr = std::ptr::null_mut();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_power_tracker_handles_all_three_guids_and_interleaved_wakes() {
        let mut tracker = DisplayPowerTracker::default();
        // Initial registration never produces spurious wakes
        for (guid, expected_src) in [
            (GUID_CONSOLE_DISPLAY_STATE, "console"),
            (GUID_SESSION_DISPLAY_STATUS, "session"),
            (GUID_MONITOR_POWER_ON, "monitor"),
        ] {
            let tr = tracker.record(&guid, 1);
            assert_eq!(
                tr,
                Some(DisplayPowerTransition {
                    source: expected_src,
                    previous: None,
                    next: 1,
                    is_wake: false,
                    is_display_off: false,
                })
            );
        }
        assert!(!tracker.any_display_off());

        // Interleaved console off -> session off -> console on -> session on
        let off = tracker.record(&GUID_CONSOLE_DISPLAY_STATE, 0);
        assert!(off.is_some_and(|t| t.is_display_off && !t.is_wake));
        assert!(tracker.any_display_off());

        let sess_off = tracker.record(&GUID_SESSION_DISPLAY_STATUS, 0);
        assert!(sess_off.is_some_and(|t| t.is_display_off && !t.is_wake));

        let console_wake = tracker.record(&GUID_CONSOLE_DISPLAY_STATE, 1);
        assert!(console_wake.is_some_and(|t| t.is_wake && t.previous == Some(0)));

        let sess_wake = tracker.record(&GUID_SESSION_DISPLAY_STATUS, 1);
        assert!(sess_wake.is_some_and(|t| t.is_wake && t.previous == Some(0)));

        // Dim (2) -> On (1) also counts as display wake
        let _ = tracker.record(&GUID_MONITOR_POWER_ON, 2);
        let mon_wake = tracker.record(&GUID_MONITOR_POWER_ON, 1);
        assert!(mon_wake.is_some_and(|t| t.is_wake && t.previous == Some(2)));

        // Unrelated GUID is ignored
        let other = GUID::from_u128(0x1111_2222_3333_4444_5555_6666_7777_8888);
        assert_eq!(tracker.record(&other, 1), None);
    }

    #[test]
    fn power_and_session_resume_predicates_match_win32_constants() {
        assert!(is_power_resume_wparam(0x07));
        assert!(is_power_resume_wparam(0x12));
        assert!(!is_power_resume_wparam(0x0A));
        assert!(is_session_resume_event(0x1));
        assert!(is_session_resume_event(0x3));
        assert!(is_session_resume_event(0x8));
        assert!(!is_session_resume_event(0x7));
    }

    #[test]
    fn overlay_handle_guard_destroys_hwnd_and_reclaims_bridge_on_early_drop() {
        use std::cell::Cell;
        use std::sync::Arc;

        use aurora_core::PhysicalRect;
        use aurora_render::{LayoutFrame, RectF};
        use parking_lot::RwLock;
        use windows::Win32::UI::WindowsAndMessaging::IsWindow;

        use crate::a11y::A11yBridge;
        use crate::window_proc::create_overlay_hwnd;

        let hwnd = create_overlay_hwnd(PhysicalRect::new(-32000, -32000, 16, 16), false).unwrap();
        let (tx, _rx) = crossbeam_channel::bounded(4);
        let (a11y_tx, _a11y_rx) = crossbeam_channel::bounded(4);
        let initial = LayoutFrame::builder(0, 1, RectF::new(0.0, 0.0, 16.0, 16.0), 1.0).build();
        let frame = Arc::new(RwLock::new(initial.clone()));
        let a11y = A11yBridge::new(hwnd, "TestOverlay", initial, a11y_tx);
        assert_eq!(Arc::strong_count(&frame), 1);
        {
            let mut guard = OverlayHandleGuard::new(hwnd);
            guard.attach_bridge(Box::new(WndBridge {
                win_id: 99,
                dpi_scale: 1.0,
                dpi_scale_bits: Arc::new(AtomicU32::new(1.0_f32.to_bits())),
                allow_activate: false,
                capture_on_drag: false,
                pin_to_bottom: false,
                mouse_down: false,
                press_origin_px: None,
                tracking_leave: false,
                taskbar_created_msg: 0,
                power_tracker: Cell::new(DisplayPowerTracker::default()),
                frame: Arc::clone(&frame),
                a11y,
                tx,
            }));
            guard.register_wts();
            assert_eq!(Arc::strong_count(&frame), 2);
            // SAFETY: `IsWindow` queries handle validity for a newly created test window.
            assert!(unsafe { IsWindow(hwnd).as_bool() });
            assert!(!guard.bridge_ptr().is_null());
            // Dropping `guard` simulates `CompositionSurface::new(...)` returning `Err`.
        }
        // SAFETY: `IsWindow` safely returns `FALSE` for a destroyed `HWND`.
        assert!(!unsafe { IsWindow(hwnd).as_bool() });
        assert_eq!(Arc::strong_count(&frame), 1);
    }
}
