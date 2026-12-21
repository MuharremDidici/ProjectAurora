use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::Once;
use aurora_core::{
    compute_appbar_strip_rect_for_arch, compute_dock_reserved_work_area_for_arch, PhysicalRect,
};
use serde::{Deserialize, Serialize};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_NEW,
    ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABN_FULLSCREENAPP, ABN_POSCHANGED,
    ABS_AUTOHIDE, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, FindWindowExW,
    GetClassNameW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, RegisterClassW, RegisterWindowMessageW, SendNotifyMessageW,
    SetLayeredWindowAttributes, SetWindowPos, ShowWindow, ShowWindowAsync, SystemParametersInfoW,
    GWL_EXSTYLE, GWL_STYLE, HWND_BOTTOM, HWND_BROADCAST, LWA_ALPHA, SET_WINDOW_POS_FLAGS,
    SPIF_SENDCHANGE, SPI_SETWORKAREA, SWP_ASYNCWINDOWPOS, SWP_HIDEWINDOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, WM_SETTINGCHANGE, WNDCLASSW, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME,
};

use crate::monitors::enumerate_monitors;

static APPBAR_CLASS_INIT: Once = Once::new();
static APPBAR_WAKE_HWND: AtomicIsize = AtomicIsize::new(0);
static APPBAR_FULLSCREEN_EVENT_SEQ: AtomicU64 = AtomicU64::new(0);
const APPBAR_SLOT_CLASS: PCWSTR = w!("ProjectAurora_NativeAppBarSlot");

struct DockAppBarSlot {
    hwnd: HWND,
    #[allow(dead_code)]
    callback_msg: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SavedRectSerde {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AppBarRecoveryState {
    original_state: i32,
    saved_work_areas: HashMap<String, SavedRectSerde>,
}

fn appbar_recovery_path() -> PathBuf {
    aurora_storage::aurora_data_dir().join("appbar_recovery.json")
}

fn persist_recovery_state_to(
    path: &Path,
    original_state: i32,
    saved_work_areas: &HashMap<String, RECT>,
) {
    let payload = AppBarRecoveryState {
        original_state,
        saved_work_areas: saved_work_areas
            .iter()
            .map(|(k, r)| {
                (
                    k.clone(),
                    SavedRectSerde {
                        left: r.left,
                        top: r.top,
                        right: r.right,
                        bottom: r.bottom,
                    },
                )
            })
            .collect(),
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(&payload) {
        let _ = aurora_storage::atomic_write_bytes(path, &bytes);
    }
}

fn load_recovery_state_from(path: &Path) -> Option<AppBarRecoveryState> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Strictly UI-thread-owned Native Win32 Multi-Monitor AppBar & Zero-Peek Taskbar Guard.
/// Solves v2.5.1's ThreadPool HWND creation risk by keeping all AppBar slot HWNDs strictly on
/// the Win32 UI thread with a real custom WndProc handling ABN_POSCHANGED / ABN_FULLSCREENAPP!
pub struct NativeAppBarManager {
    slots: HashMap<String, DockAppBarSlot>,
    saved_work_areas: HashMap<String, RECT>,
    last_signature: Option<String>,
    native_suppressed: bool,
    original_state: i32,
}

impl Default for NativeAppBarManager {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeAppBarManager {
    pub fn new() -> Self {
        Self {
            slots: HashMap::new(),
            saved_work_areas: HashMap::new(),
            last_signature: None,
            native_suppressed: false,
            original_state: 0,
        }
    }

    pub fn is_native_taskbar_suppressed(&self) -> bool {
        self.native_suppressed
    }

    pub fn set_wake_hwnd(&self, wake_hwnd: isize) {
        APPBAR_WAKE_HWND.store(wake_hwnd, Ordering::Relaxed);
    }

    pub fn fullscreen_event_seq() -> u64 {
        APPBAR_FULLSCREEN_EVENT_SEQ.load(Ordering::Relaxed)
    }

    pub fn hide_native_taskbar(&mut self) {
        self.capture_original_work_areas_if_empty();
        unsafe {
            let primary = find_explorer_tray_wnd();
            if !primary.0.is_null() {
                if !self.native_suppressed {
                    let mut get_abd = APPBARDATA {
                        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                        hWnd: primary,
                        ..Default::default()
                    };
                    self.original_state = SHAppBarMessage(ABM_GETSTATE, &mut get_abd) as i32;
                }
                let _ = EnableWindow(primary, true);
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: primary,
                    lParam: LPARAM(ABS_AUTOHIDE as isize),
                    ..Default::default()
                };
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
            }
            suppress_all_tray_windows();
        }
        self.native_suppressed = true;
        self.last_signature = None;
        persist_recovery_state_to(
            &appbar_recovery_path(),
            self.original_state,
            &self.saved_work_areas,
        );
    }

    pub fn enforce_native_taskbar_suppressed(&self, changed_hwnd: Option<HWND>) {
        if !self.native_suppressed {
            return;
        }
        unsafe {
            // Do not send cross-process SW_HIDE to explorer.exe while Alt is held (Alt+Tab switch).
            if (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 {
                return;
            }
            if let Some(h) = changed_hwnd {
                if !h.0.is_null() && is_native_taskbar_window(h) && IsWindowVisible(h).as_bool() {
                    hide_tray_window(h);
                }
                return;
            }
            for h in enumerate_all_tray_windows() {
                if IsWindowVisible(h).as_bool() {
                    hide_tray_window(h);
                }
            }
        }
    }

    pub fn restore_native_taskbar(&mut self) {
        self.native_suppressed = false;
        self.last_signature = None;
        self.release_all_slots();

        unsafe {
            let trays = enumerate_all_tray_windows();
            for h in &trays {
                let _ = EnableWindow(*h, true);
                let _ = ShowWindowAsync(*h, SW_SHOW);
                let _ = SetWindowPos(
                    *h,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
            let primary = find_explorer_tray_wnd();
            if !primary.0.is_null() {
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: primary,
                    lParam: LPARAM(self.original_state as isize),
                    ..Default::default()
                };
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
            }

            if (self.original_state as u32 & ABS_AUTOHIDE) == 0 {
                self.restore_saved_work_areas();
            }
            let _ = SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(0));
        }
        let _ = std::fs::remove_file(appbar_recovery_path());
    }

    /// Re-attaches Aurora's taskbar suppression and AppBar slots after Explorer restarts (`TaskbarCreated`).
    /// Re-applies `ABM_SETSTATE` on the new `Shell_TrayWnd`, re-registers `ABM_NEW` on existing valid
    /// slot HWNDs, and refreshes `ABM_SETPOS` via `apply_dock_reservation(..., force_reapply = true)`.
    pub fn reattach_after_explorer_restart(
        &mut self,
        dock_edge: &str,
        dock_scale_percent: i32,
        reserve: bool,
        dock_density: &str,
        shell_architecture: &str,
    ) -> bool {
        if !self.native_suppressed {
            return false;
        }
        unsafe {
            let primary = find_explorer_tray_wnd();
            if !primary.0.is_null() {
                let _ = EnableWindow(primary, true);
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: primary,
                    lParam: LPARAM(ABS_AUTOHIDE as isize),
                    ..Default::default()
                };
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
            }
            suppress_all_tray_windows();
        }

        // Re-register ABM_NEW on active slot HWNDs for the new Explorer instance; drop any invalid ones
        // so `apply_dock_reservation(..., force_reapply = true)` recreates them cleanly.
        let slot_keys: Vec<String> = self.slots.keys().cloned().collect();
        for key in slot_keys {
            let reregistered = if let Some(slot) = self.slots.get(&key) {
                unsafe {
                    if IsWindow(slot.hwnd).as_bool() {
                        let mut new_abd = APPBARDATA {
                            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                            hWnd: slot.hwnd,
                            uCallbackMessage: slot.callback_msg,
                            ..Default::default()
                        };
                        SHAppBarMessage(ABM_NEW, &mut new_abd) != 0
                    } else {
                        false
                    }
                }
            } else {
                false
            };
            if !reregistered {
                self.release_slot(&key);
            }
        }

        self.last_signature = None;
        self.apply_dock_reservation(
            dock_edge,
            dock_scale_percent,
            reserve,
            dock_density,
            shell_architecture,
            true,
        )
    }

    /// Applies or releases per-monitor native Win32 AppBar WorkArea slots strictly on UI thread.
    /// Returns `true` when an actual state transition occurred.
    pub fn apply_dock_reservation(
        &mut self,
        dock_edge: &str,
        dock_scale_percent: i32,
        reserve: bool,
        dock_density: &str,
        shell_architecture: &str,
        force_reapply: bool,
    ) -> bool {
        if !self.native_suppressed {
            return false;
        }
        self.capture_original_work_areas_if_empty();
        let monitors = enumerate_monitors();
        if monitors.is_empty() {
            return false;
        }

        let mon_sig: String = monitors
            .iter()
            .map(|m| {
                let b = m.descriptor.bounds;
                format!(
                    "{}:{},{},{}x{}@{}",
                    m.descriptor.device_id, b.x, b.y, b.width, b.height, m.descriptor.effective_dpi
                )
            })
            .collect::<Vec<_>>()
            .join(";");
        let sig = format!("{reserve}|{dock_edge}|{dock_scale_percent}|{dock_density}|{shell_architecture}|{mon_sig}");

        if !force_reapply && self.last_signature.as_deref() == Some(sig.as_str()) {
            let healthy = if !reserve {
                self.slots.is_empty()
                    && monitors.iter().all(|m| {
                        let b = m.descriptor.bounds;
                        try_get_monitor_work_area(m.hmonitor).is_some_and(|live| {
                            live.left == b.x
                                && live.top == b.y
                                && live.right == b.right()
                                && live.bottom == b.bottom()
                        })
                    })
            } else {
                monitors.iter().all(|m| {
                    let slot_ok = self
                        .slots
                        .get(&m.descriptor.device_id)
                        .is_some_and(|s| unsafe { IsWindow(s.hwnd).as_bool() });
                    let desired_wa = compute_dock_reserved_work_area_for_arch(
                        m.descriptor.bounds,
                        m.descriptor.scale_factor(),
                        dock_edge,
                        dock_scale_percent,
                        true,
                        dock_density,
                        shell_architecture,
                    );
                    let wa_ok = try_get_monitor_work_area(m.hmonitor).is_some_and(|live| {
                        let live_pr = PhysicalRect::new(
                            live.left,
                            live.top,
                            live.right - live.left,
                            live.bottom - live.top,
                        );
                        !is_work_area_edge_mismatched(live_pr, desired_wa, dock_edge)
                    });
                    slot_ok && wa_ok
                })
            };
            if healthy {
                return false;
            }
        }
        self.last_signature = Some(sig);

        if !reserve {
            self.release_all_slots();
            unsafe { suppress_all_tray_windows(); }
            for m in &monitors {
                let b = m.descriptor.bounds;
                if let Some(live) = try_get_monitor_work_area(m.hmonitor) {
                    if live.left != b.x || live.top != b.y || live.right != b.right() || live.bottom != b.bottom() {
                        let mut full = RECT { left: b.x, top: b.y, right: b.right(), bottom: b.bottom() };
                        unsafe {
                            let _ = SystemParametersInfoW(
                                SPI_SETWORKAREA,
                                0,
                                Some(&mut full as *mut _ as *mut _),
                                SPIF_SENDCHANGE,
                            );
                        }
                    }
                }
            }
            return true;
        }

        // Remove unplugged monitors
        let stale: Vec<String> = self
            .slots
            .keys()
            .filter(|k| !monitors.iter().any(|m| m.descriptor.device_id.eq_ignore_ascii_case(k)))
            .cloned()
            .collect();
        for id in stale {
            self.release_slot(&id);
        }

        let edge_u32 = if dock_edge.eq_ignore_ascii_case("Left") {
            ABE_LEFT
        } else if dock_edge.eq_ignore_ascii_case("Right") {
            ABE_RIGHT
        } else {
            ABE_BOTTOM
        };

        for m in &monitors {
            let strip = compute_appbar_strip_rect_for_arch(
                m.descriptor.bounds,
                m.descriptor.scale_factor(),
                dock_edge,
                dock_scale_percent,
                dock_density,
                shell_architecture,
            );
            let desired_wa = compute_dock_reserved_work_area_for_arch(
                m.descriptor.bounds,
                m.descriptor.scale_factor(),
                dock_edge,
                dock_scale_percent,
                true,
                dock_density,
                shell_architecture,
            );
            // If an external bar or prior buggy reservation over-clipped this monitor's work area,
            // reset its work area cleanly to full monitor bounds before re-applying exact strip!
            if let Some(live_before) = try_get_monitor_work_area(m.hmonitor) {
                let over_reserved = match edge_u32 {
                    ABE_LEFT => live_before.left > desired_wa.x + 2,
                    ABE_RIGHT => live_before.right < desired_wa.right() - 2,
                    _ => live_before.bottom < desired_wa.bottom() - 2,
                };
                if over_reserved {
                    let b = m.descriptor.bounds;
                    let mut full = RECT {
                        left: b.x,
                        top: b.y,
                        right: b.right(),
                        bottom: b.bottom(),
                    };
                    unsafe {
                        let _ = SystemParametersInfoW(
                            SPI_SETWORKAREA,
                            0,
                            Some(&mut full as *mut _ as *mut _),
                            SPIF_SENDCHANGE,
                        );
                    }
                }
            }

            let registered = self.ensure_and_position_slot(&m.descriptor.device_id, m.descriptor.bounds, edge_u32, strip);
            let needs_fallback = if !registered {
                true
            } else if let Some(live) = try_get_monitor_work_area(m.hmonitor) {
                let live_pr = PhysicalRect::new(
                    live.left,
                    live.top,
                    live.right - live.left,
                    live.bottom - live.top,
                );
                is_work_area_edge_mismatched(live_pr, desired_wa, dock_edge)
            } else {
                false
            };
            if needs_fallback {
                let mut rc = RECT {
                    left: desired_wa.x,
                    top: desired_wa.y,
                    right: desired_wa.right(),
                    bottom: desired_wa.bottom(),
                };
                unsafe {
                    let _ = SystemParametersInfoW(
                        SPI_SETWORKAREA,
                        0,
                        Some(&mut rc as *mut _ as *mut _),
                        SPIF_SENDCHANGE,
                    );
                }
            }
        }

        unsafe { suppress_all_tray_windows(); }
        true
    }

    fn ensure_and_position_slot(&mut self, device_id: &str, mon_bounds: PhysicalRect, u_edge: u32, strip: PhysicalRect) -> bool {
        ensure_appbar_window_class();
        let valid_existing = self
            .slots
            .get(device_id)
            .is_some_and(|s| unsafe { IsWindow(s.hwnd).as_bool() });
        if !valid_existing {
            self.release_slot(device_id);
            unsafe {
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let title = HSTRING::from(format!("ProjectAurora_DockSlot_{device_id}"));
                let Ok(hwnd) = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
                    APPBAR_SLOT_CLASS,
                    &title,
                    WS_POPUP,
                    strip.x,
                    strip.y,
                    strip.width,
                    strip.height,
                    None,
                    None,
                    hinst,
                    None,
                ) else {
                    return false;
                };
                let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 0, LWA_ALPHA);
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

                let msg_name = HSTRING::from(format!("ProjectAurora_AppBarCb_{:x}", hwnd.0 as usize));
                let cb_msg = RegisterWindowMessageW(&msg_name);
                let mut new_abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: hwnd,
                    uCallbackMessage: cb_msg,
                    ..Default::default()
                };
                if SHAppBarMessage(ABM_NEW, &mut new_abd) == 0 {
                    let _ = DestroyWindow(hwnd);
                    return false;
                }
                self.slots.insert(device_id.to_string(), DockAppBarSlot { hwnd, callback_msg: cb_msg });
            }
        }

        let Some(slot) = self.slots.get(device_id) else {
            return false;
        };
        unsafe {
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: slot.hwnd,
                uEdge: u_edge,
                rc: RECT {
                    left: strip.x,
                    top: strip.y,
                    right: strip.right(),
                    bottom: strip.bottom(),
                },
                ..Default::default()
            };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc = finalize_appbar_query_rect(abd.rc, strip, mon_bounds, u_edge);
            SHAppBarMessage(ABM_SETPOS, &mut abd);
            let show_flag = if IsWindowVisible(slot.hwnd).as_bool() {
                SET_WINDOW_POS_FLAGS(0)
            } else {
                SWP_SHOWWINDOW
            };
            let _ = SetWindowPos(
                slot.hwnd,
                HWND_BOTTOM,
                abd.rc.left,
                abd.rc.top,
                (abd.rc.right - abd.rc.left).max(1),
                (abd.rc.bottom - abd.rc.top).max(1),
                SWP_NOACTIVATE | SWP_NOSENDCHANGING | show_flag,
            );
        }
        true
    }

    fn release_slot(&mut self, device_id: &str) {
        if let Some(slot) = self.slots.remove(device_id) {
            unsafe {
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: slot.hwnd,
                    ..Default::default()
                };
                SHAppBarMessage(ABM_REMOVE, &mut abd);
                if IsWindow(slot.hwnd).as_bool() {
                    let _ = DestroyWindow(slot.hwnd);
                }
            }
        }
    }

    pub fn release_all_slots(&mut self) {
        let keys: Vec<String> = self.slots.keys().cloned().collect();
        for k in keys {
            self.release_slot(&k);
        }
    }

    fn capture_original_work_areas_if_empty(&mut self) {
        if !self.saved_work_areas.is_empty() {
            return;
        }
        for m in enumerate_monitors() {
            let b = m.descriptor.bounds;
            let w = m.descriptor.work_area;
            if w != b {
                self.saved_work_areas.insert(
                    m.descriptor.device_id,
                    RECT { left: w.x, top: w.y, right: w.right(), bottom: w.bottom() },
                );
            }
        }
    }

    fn restore_saved_work_areas(&mut self) {
        for (_, mut rc) in self.saved_work_areas.drain() {
            unsafe {
                let _ = SystemParametersInfoW(
                    SPI_SETWORKAREA,
                    0,
                    Some(&mut rc as *mut _ as *mut _),
                    SPIF_SENDCHANGE,
                );
            }
        }
    }

    /// One-shot post-transition check using DWMWA_EXTENDED_FRAME_BOUNDS so Electron/WhatsApp/Antigravity
    /// windows snap cleanly ONCE above the Fixed Bar without ever oscillating or shrinking fullscreen apps!
    pub fn refit_mismatched_maximized_windows_once(&self, skip_monitors: &HashSet<String>) {
        if !self.native_suppressed {
            return;
        }
        let ctx = RefitCtx {
            own_pid: std::process::id(),
            skip_monitors,
        };
        unsafe {
            let _ = EnumWindows(Some(refit_enum_proc), LPARAM(&ctx as *const RefitCtx<'_> as isize));
        }
    }
}

impl Drop for NativeAppBarManager {
    fn drop(&mut self) {
        if self.native_suppressed {
            self.restore_native_taskbar();
        } else {
            self.release_all_slots();
        }
    }
}

struct RefitCtx<'a> {
    own_pid: u32,
    skip_monitors: &'a HashSet<String>,
}

/// Pure predicate deciding whether a zoomed window should be refit to `work_area`.
/// Never refits already-aligned windows or borderless/captionless fullscreen windows.
pub fn should_refit_maximized_window(
    vis_rc: PhysicalRect,
    mon_bounds: PhysicalRect,
    work_area: PhysicalRect,
    style: u32,
    is_zoomed: bool,
) -> bool {
    if !is_zoomed {
        return false;
    }
    let aligned = (vis_rc.x - work_area.x).abs() <= 4
        && (vis_rc.y - work_area.y).abs() <= 4
        && (vis_rc.right() - work_area.right()).abs() <= 4
        && (vis_rc.bottom() - work_area.bottom()).abs() <= 4;
    if aligned {
        return false;
    }
    let has_caption = (style & WS_CAPTION.0) != 0;
    let has_thickframe = (style & WS_THICKFRAME.0) != 0;
    if !has_caption && !has_thickframe {
        return false;
    }
    let covers_mon = vis_rc.x <= mon_bounds.x + 2
        && vis_rc.y <= mon_bounds.y + 2
        && vis_rc.right() >= mon_bounds.right() - 2
        && vis_rc.bottom() >= mon_bounds.bottom() - 2;
    !(covers_mon && !has_caption)
}

unsafe extern "system" fn refit_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &*(lparam.0 as *const RefitCtx<'_>);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || !IsZoomed(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == ctx.own_pid || is_native_taskbar_window(hwnd) {
        return BOOL(1);
    }
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    let mut cloaked = 0i32;
    if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok() && cloaked != 0 {
        return BOOL(1);
    }
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let Some((dev_id, mon_rc, wa)) = try_get_monitor_info(hmon) else {
        return BOOL(1);
    };
    if ctx.skip_monitors.iter().any(|m| m.eq_ignore_ascii_case(&dev_id)) {
        return BOOL(1);
    }
    let mut win_rc = RECT::default();
    if GetWindowRect(hwnd, &mut win_rc).is_err() {
        return BOOL(1);
    }
    let mut ext_rc = RECT::default();
    let has_dwm = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut ext_rc as *mut _ as *mut _,
        std::mem::size_of::<RECT>() as u32,
    )
    .is_ok()
        && ext_rc.right > ext_rc.left
        && ext_rc.bottom > ext_rc.top;
    let vis = if has_dwm { ext_rc } else { win_rc };

    let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
    let vis_pr = PhysicalRect::new(vis.left, vis.top, vis.right - vis.left, vis.bottom - vis.top);
    let mon_pr = PhysicalRect::new(
        mon_rc.left,
        mon_rc.top,
        mon_rc.right - mon_rc.left,
        mon_rc.bottom - mon_rc.top,
    );
    let wa_pr = PhysicalRect::new(wa.left, wa.top, wa.right - wa.left, wa.bottom - wa.top);
    if !should_refit_maximized_window(vis_pr, mon_pr, wa_pr, style, true) {
        return BOOL(1);
    }

    let pad_l = if has_dwm { (vis.left - win_rc.left).clamp(0, 32) } else { 0 };
    let pad_t = if has_dwm { (vis.top - win_rc.top).clamp(0, 32) } else { 0 };
    let pad_r = if has_dwm { (win_rc.right - vis.right).clamp(0, 32) } else { 0 };
    let pad_b = if has_dwm { (win_rc.bottom - vis.bottom).clamp(0, 32) } else { 0 };

    let _ = SendNotifyMessageW(hwnd, WM_SETTINGCHANGE, WPARAM(SPI_SETWORKAREA.0 as usize), LPARAM(0));
    let _ = SetWindowPos(
        hwnd,
        None,
        wa.left - pad_l,
        wa.top - pad_t,
        (wa.right - wa.left) + pad_l + pad_r,
        (wa.bottom - wa.top) + pad_t + pad_b,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
    );
    BOOL(1)
}

fn ensure_appbar_window_class() {
    APPBAR_CLASS_INIT.call_once(|| unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(appbar_slot_wndproc),
            hInstance: hinst.into(),
            lpszClassName: APPBAR_SLOT_CLASS,
            ..Default::default()
        };
        RegisterClassW(&wc);
    });
}

unsafe extern "system" fn appbar_slot_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg >= 0x0400 {
        match wparam.0 as u32 {
            ABN_POSCHANGED => {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
                );
                return LRESULT(0);
            }
            ABN_FULLSCREENAPP => {
                APPBAR_FULLSCREEN_EVENT_SEQ.fetch_add(1, Ordering::Relaxed);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
                );
                let wake = APPBAR_WAKE_HWND.load(Ordering::Relaxed);
                if wake != 0 {
                    crate::post_wake_ui(wake);
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Applies Win32 `ABM_QUERYPOS` edge adjustment while preserving exact dock strip thickness
/// and clamping cleanly inside `mon_bounds`.
pub fn finalize_appbar_query_rect(
    queried: RECT,
    desired_strip: PhysicalRect,
    mon_bounds: PhysicalRect,
    u_edge: u32,
) -> RECT {
    let w = desired_strip.width.max(1);
    let h = desired_strip.height.max(1);
    match u_edge {
        ABE_LEFT => {
            let left = queried.left.clamp(mon_bounds.x, mon_bounds.right().saturating_sub(w));
            RECT {
                left,
                top: queried.top.max(mon_bounds.y),
                right: (left + w).min(mon_bounds.right()),
                bottom: queried.bottom.min(mon_bounds.bottom()),
            }
        }
        ABE_RIGHT => {
            let right = queried.right.clamp(mon_bounds.x + w, mon_bounds.right());
            RECT {
                left: (right - w).max(mon_bounds.x),
                top: queried.top.max(mon_bounds.y),
                right,
                bottom: queried.bottom.min(mon_bounds.bottom()),
            }
        }
        ABE_TOP => {
            let top = queried.top.clamp(mon_bounds.y, mon_bounds.bottom().saturating_sub(h));
            RECT {
                left: queried.left.max(mon_bounds.x),
                top,
                right: queried.right.min(mon_bounds.right()),
                bottom: (top + h).min(mon_bounds.bottom()),
            }
        }
        _ => {
            // ABE_BOTTOM
            let bottom = queried.bottom.clamp(mon_bounds.y + h, mon_bounds.bottom());
            RECT {
                left: queried.left.max(mon_bounds.x),
                top: (bottom - h).max(mon_bounds.y),
                right: queried.right.min(mon_bounds.right()),
                bottom,
            }
        }
    }
}

fn try_get_monitor_info(hmon: HMONITOR) -> Option<(String, RECT, RECT)> {
    if hmon.0.is_null() {
        return None;
    }
    unsafe {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _).as_bool() {
            let nul_pos = mi
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(mi.szDevice.len());
            let device_id = String::from_utf16_lossy(&mi.szDevice[..nul_pos]);
            Some((device_id, mi.monitorInfo.rcMonitor, mi.monitorInfo.rcWork))
        } else {
            None
        }
    }
}

fn try_get_monitor_work_area(hmon: HMONITOR) -> Option<RECT> {
    try_get_monitor_info(hmon).map(|(_, _, wa)| wa)
}

/// Enumerates primary and secondary Windows taskbar handles.
///
/// Locates Explorer's real `Shell_TrayWnd`, strictly skipping any window owned by
/// Aurora's own PID (so Aurora's invisible `WM_COPYDATA` tray proxy is never mistaken
/// for Explorer's taskbar).
///
/// # Safety
/// Calls Win32 window enumeration APIs (`FindWindowExW`, `GetWindowThreadProcessId`).
pub unsafe fn find_explorer_tray_wnd() -> HWND {
    let self_pid = std::process::id();
    let mut cur = HWND::default();
    while let Ok(next) = FindWindowExW(HWND::default(), cur, w!("Shell_TrayWnd"), None) {
        if next.0.is_null() {
            break;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(next, Some(&mut pid));
        if pid != 0 && pid != self_pid {
            return next;
        }
        cur = next;
    }
    HWND::default()
}

/// Returns all Explorer-owned taskbar HWNDs (`Shell_TrayWnd` and `Shell_SecondaryTrayWnd`).
///
/// # Safety
/// Calls Win32 window enumeration APIs (`FindWindowExW`, `GetWindowThreadProcessId`).
pub unsafe fn enumerate_all_tray_windows() -> Vec<HWND> {
    let mut list = Vec::with_capacity(4);
    let primary = find_explorer_tray_wnd();
    if !primary.0.is_null() {
        list.push(primary);
    }
    let mut sec = HWND::default();
    while let Ok(next) = FindWindowExW(HWND::default(), sec, w!("Shell_SecondaryTrayWnd"), None) {
        if next.0.is_null() {
            break;
        }
        list.push(next);
        sec = next;
    }
    list
}

/// Checks whether a given HWND belongs to the Windows native taskbar without heap allocation.
///
/// # Safety
/// Caller must pass a valid or null `HWND`.
pub unsafe fn is_native_taskbar_window(hwnd: HWND) -> bool {
    const SHELL_TRAY_UTF16: [u16; 13] = [
        b'S' as u16, b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16, b'_' as u16,
        b'T' as u16, b'r' as u16, b'a' as u16, b'y' as u16, b'W' as u16, b'n' as u16,
        b'd' as u16,
    ];
    const SHELL_SEC_UTF16: [u16; 22] = [
        b'S' as u16, b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16, b'_' as u16,
        b'S' as u16, b'e' as u16, b'c' as u16, b'o' as u16, b'n' as u16, b'd' as u16,
        b'a' as u16, b'r' as u16, b'y' as u16, b'T' as u16, b'r' as u16, b'a' as u16,
        b'y' as u16, b'W' as u16, b'n' as u16, b'd' as u16,
    ];
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf) as usize;
    let slice = &buf[..len.min(buf.len())];
    if slice != SHELL_TRAY_UTF16 && slice != SHELL_SEC_UTF16 {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid != std::process::id()
}

unsafe fn hide_tray_window(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    let _ = ShowWindowAsync(hwnd, SW_HIDE);
    let _ = SetWindowPos(
        hwnd,
        HWND_BOTTOM,
        0,
        0,
        0,
        0,
        SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
    );
}

unsafe fn suppress_all_tray_windows() {
    if (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 {
        return;
    }
    for h in enumerate_all_tray_windows() {
        if IsWindowVisible(h).as_bool() {
            hide_tray_window(h);
        }
    }
}

/// Checks whether a live monitor WorkArea deviates (either over-reserved OR under-reserved)
/// from Aurora's desired pixel-flush dock WorkArea by more than 2 pixels.
pub fn is_work_area_edge_mismatched(
    live: PhysicalRect,
    desired: PhysicalRect,
    dock_edge: &str,
) -> bool {
    if dock_edge.eq_ignore_ascii_case("Left") {
        (live.x - desired.x).abs() > 2
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        (live.right() - desired.right()).abs() > 2
    } else {
        (live.bottom() - desired.bottom()).abs() > 2
    }
}

/// Standalone `--restore-taskbar` recovery helper (invoked by detached crash watchdog or user shortcut).
pub fn restore_taskbar_standalone() {
    let mut mgr = NativeAppBarManager::new();
    let rec_path = appbar_recovery_path();
    let recovered = load_recovery_state_from(&rec_path);
    let mut recovered_devices: std::collections::HashSet<String> = std::collections::HashSet::new();
    let original_state = if let Some(rec) = recovered {
        mgr.original_state = rec.original_state;
        for (dev, sr) in rec.saved_work_areas {
            recovered_devices.insert(dev.clone());
            mgr.saved_work_areas.insert(
                dev,
                RECT {
                    left: sr.left,
                    top: sr.top,
                    right: sr.right,
                    bottom: sr.bottom,
                },
            );
        }
        rec.original_state
    } else {
        0
    };

    mgr.restore_native_taskbar();

    unsafe {
        // Wait up to 150ms (polling every 15ms) for Shell_TrayWnd to become visible after ShowWindowAsync.
        let primary = find_explorer_tray_wnd();
        if !primary.0.is_null() {
            for _ in 0..10 {
                if IsWindowVisible(primary).as_bool() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }

        let was_autohide = (original_state as u32 & ABS_AUTOHIDE) != 0;
        let mut tray_rects: Vec<RECT> = Vec::new();
        if !was_autohide {
            for h in enumerate_all_tray_windows() {
                if IsWindowVisible(h).as_bool() {
                    let mut tr = RECT::default();
                    if GetWindowRect(h, &mut tr).is_ok() && tr.right > tr.left && tr.bottom > tr.top {
                        tray_rects.push(tr);
                    }
                }
            }
        }

        for m in enumerate_monitors() {
            // If `restore_native_taskbar` already restored the exact saved work area for this
            // monitor (when not ABS_AUTOHIDE), preserve it unless no saved area existed.
            if !was_autohide && recovered_devices.contains(&m.descriptor.device_id) {
                continue;
            }
            let b = m.descriptor.bounds;
            let mut wa = RECT {
                left: b.x,
                top: b.y,
                right: b.right(),
                bottom: b.bottom(),
            };
            if !was_autohide {
                for tr in &tray_rects {
                    let cx = (tr.left + tr.right) / 2;
                    let cy = (tr.top + tr.bottom) / 2;
                    if b.contains(cx, cy) {
                        let tw = tr.right - tr.left;
                        let th = tr.bottom - tr.top;
                        if tw >= b.width - 8 && tr.top >= b.y + b.height / 2 {
                            wa.bottom = tr.top.min(wa.bottom);
                        } else if tw >= b.width - 8 && tr.bottom <= b.y + b.height / 2 {
                            wa.top = tr.bottom.max(wa.top);
                        } else if th >= b.height - 8 && tr.left <= b.x + b.width / 2 {
                            wa.left = tr.right.max(wa.left);
                        } else if th >= b.height - 8 && tr.right >= b.x + b.width / 2 {
                            wa.right = tr.left.min(wa.right);
                        }
                    }
                }
            }
            if wa.right > wa.left && wa.bottom > wa.top {
                let _ = SystemParametersInfoW(
                    SPI_SETWORKAREA,
                    0,
                    Some(&mut wa as *mut _ as *mut _),
                    SPIF_SENDCHANGE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_both_over_and_under_reserved_work_area() {
        let desired_bottom = PhysicalRect::new(0, 0, 2560, 1388); // 52px bottom dock
        let over_reserved = PhysicalRect::new(0, 0, 2560, 1336);  // 104px gap bug!
        let under_reserved = PhysicalRect::new(0, 0, 2560, 1440); // 0px reserved
        let exact = PhysicalRect::new(0, 0, 2560, 1388);

        assert!(is_work_area_edge_mismatched(over_reserved, desired_bottom, "Bottom"));
        assert!(is_work_area_edge_mismatched(under_reserved, desired_bottom, "Bottom"));
        assert!(!is_work_area_edge_mismatched(exact, desired_bottom, "Bottom"));

        let desired_left = PhysicalRect::new(58, 0, 2502, 1440);
        let over_left = PhysicalRect::new(116, 0, 2444, 1440);
        assert!(is_work_area_edge_mismatched(over_left, desired_left, "Left"));
        assert!(!is_work_area_edge_mismatched(desired_left, desired_left, "Left"));

        let desired_right = PhysicalRect::new(0, 0, 2502, 1440);
        let over_right = PhysicalRect::new(0, 0, 2444, 1440);
        assert!(is_work_area_edge_mismatched(over_right, desired_right, "Right"));
        assert!(!is_work_area_edge_mismatched(desired_right, desired_right, "Right"));
    }

    #[test]
    fn appbar_recovery_state_roundtrip_preserves_autohide_and_work_areas() {
        let tmp = std::env::temp_dir().join(format!("aurora_appbar_rec_test_{}.json", std::process::id()));
        let mut areas = HashMap::new();
        areas.insert(
            r"\\.\DISPLAY1".to_string(),
            RECT { left: 0, top: 0, right: 2560, bottom: 1392 },
        );
        persist_recovery_state_to(&tmp, ABS_AUTOHIDE as i32, &areas);

        let loaded = load_recovery_state_from(&tmp).expect("recovery JSON must load cleanly");
        assert_eq!(loaded.original_state, ABS_AUTOHIDE as i32);
        let r = loaded.saved_work_areas.get(r"\\.\DISPLAY1").expect("display entry must exist");
        assert_eq!((r.left, r.top, r.right, r.bottom), (0, 0, 2560, 1392));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn finalize_appbar_query_rect_respects_querypos_shift_and_strip_thickness() {
        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        let strip_bottom = PhysicalRect::new(0, 1028, 1920, 52);
        // Simulate ABM_QUERYPOS shifting bottom edge up by 40px due to another bar.
        let queried = RECT { left: 0, top: 1028, right: 1920, bottom: 1040 };
        let res = finalize_appbar_query_rect(queried, strip_bottom, mon, ABE_BOTTOM);
        assert_eq!(res.bottom, 1040);
        assert_eq!(res.top, 1040 - 52);
        assert_eq!(res.left, 0);
        assert_eq!(res.right, 1920);

        // Left edge shifted right by 30px
        let strip_left = PhysicalRect::new(0, 0, 58, 1080);
        let queried_l = RECT { left: 30, top: 0, right: 58, bottom: 1080 };
        let res_l = finalize_appbar_query_rect(queried_l, strip_left, mon, ABE_LEFT);
        assert_eq!(res_l.left, 30);
        assert_eq!(res_l.right, 30 + 58);
    }

    #[test]
    fn should_refit_maximized_window_skips_borderless_fullscreen_and_aligned_windows() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        let wa = PhysicalRect::new(0, 0, 2560, 1384); // 56px Dock inset
        let std_style = WS_CAPTION.0 | WS_THICKFRAME.0;

        // Normal maximized window covering full monitor when Dock is reserved -> MUST refit
        assert!(should_refit_maximized_window(mon, mon, wa, std_style, true));
        // Normal maximized window already aligned with wa (within 4px) -> skip
        assert!(!should_refit_maximized_window(wa, mon, wa, std_style, true));
        let near_wa = PhysicalRect::new(0, 0, 2560, 1387);
        assert!(!should_refit_maximized_window(near_wa, mon, wa, std_style, true));
        // Non-zoomed window -> skip
        assert!(!should_refit_maximized_window(mon, mon, wa, std_style, false));
        // Borderless fullscreen (WS_POPUP, no WS_CAPTION, no WS_THICKFRAME) with lingering WS_MAXIMIZE -> skip
        assert!(!should_refit_maximized_window(mon, mon, wa, WS_POPUP.0, true));
        // Captionless fullscreen covering mon (WS_THICKFRAME only, no WS_CAPTION) -> skip
        assert!(!should_refit_maximized_window(mon, mon, wa, WS_THICKFRAME.0, true));
    }
}
