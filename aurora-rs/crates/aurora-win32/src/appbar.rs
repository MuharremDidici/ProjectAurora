use aurora_core::PhysicalRect;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, AtomicU64, AtomicU8, Ordering};
use std::sync::{Once, OnceLock};
use std::time::Instant;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS,
    ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABN_FULLSCREENAPP, ABN_POSCHANGED, ABS_AUTOHIDE,
    APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, FindWindowExW, GetClassNameW,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, RegisterClassW, RegisterWindowMessageW, SendNotifyMessageW,
    SetLayeredWindowAttributes, SetWindowPos, ShowWindow, ShowWindowAsync, SystemParametersInfoW,
    GWL_EXSTYLE, GWL_STYLE, HTTRANSPARENT, HWND_BOTTOM, HWND_BROADCAST, LWA_ALPHA, MA_NOACTIVATE,
    SET_WINDOW_POS_FLAGS, SPIF_SENDCHANGE, SPI_SETWORKAREA, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED,
    SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WM_MOUSEACTIVATE, WM_NCHITTEST, WM_SETTINGCHANGE, WNDCLASSW, WS_CAPTION, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_POPUP, WS_THICKFRAME,
};

use crate::monitors::{enumerate_monitors, is_real_valid_monitor};

static APPBAR_CLASS_INIT: Once = Once::new();
static APPBAR_WAKE_HWND: AtomicIsize = AtomicIsize::new(0);
static APPBAR_FULLSCREEN_EVENT_SEQ: AtomicU64 = AtomicU64::new(0);
static APPBAR_FULLSCREEN_LAST_STATE: AtomicU8 = AtomicU8::new(0); // 0=unknown, 1=exiting, 2=entering
static APPBAR_FULLSCREEN_LAST_MS: AtomicU64 = AtomicU64::new(0);
static APPBAR_POSCHANGED_SEQ: AtomicU64 = AtomicU64::new(0);
static APPBAR_MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();
const APPBAR_SLOT_CLASS: PCWSTR = w!("ProjectAurora_NativeAppBarSlot");

#[inline]
fn appbar_monotonic_ms() -> u64 {
    APPBAR_MONOTONIC_ORIGIN
        .get_or_init(Instant::now)
        .elapsed()
        .as_millis() as u64
}

const DEFAULT_RECONCILE_MAX_ATTEMPTS: u32 = 3;
const DEFAULT_RECONCILE_BASE_BACKOFF_MS: u64 = 2_500;
const DEFAULT_RECONCILE_STABLE_RESET_MS: u64 = 10_000;

/// Pure decision returned by [`WorkAreaReconciler::decide`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconcileDecision {
    SkipNoop,
    Attempt { attempt_num: u32 },
    BackoffWait { remaining_ms: u64 },
    PausedAfterMaxAttempts,
}

/// Pure circuit-breaker & exponential backoff guard preventing endless AppBar / `SPI_SETWORKAREA`
/// oscillation when Explorer or a third-party bar fights Aurora after display wake.
///
/// Resets attempts ONLY when:
/// - the topology/settings signature changes,
/// - `force` / `reset()` is explicitly invoked (wake, Explorer restart, user setting change), OR
/// - the work area has remained continuously healthy for `stable_reset_ms`.
#[derive(Debug, Clone)]
pub struct WorkAreaReconciler {
    signature: Option<String>,
    attempts: u32,
    next_attempt_at_ms: u64,
    healthy_since_ms: Option<u64>,
    max_attempts: u32,
    base_backoff_ms: u64,
    stable_reset_ms: u64,
    paused: bool,
}

impl Default for WorkAreaReconciler {
    fn default() -> Self {
        Self::new(
            DEFAULT_RECONCILE_MAX_ATTEMPTS,
            DEFAULT_RECONCILE_BASE_BACKOFF_MS,
            DEFAULT_RECONCILE_STABLE_RESET_MS,
        )
    }
}

impl WorkAreaReconciler {
    pub fn new(max_attempts: u32, base_backoff_ms: u64, stable_reset_ms: u64) -> Self {
        Self {
            signature: None,
            attempts: 0,
            next_attempt_at_ms: 0,
            healthy_since_ms: None,
            max_attempts: max_attempts.max(1),
            base_backoff_ms: base_backoff_ms.max(1),
            stable_reset_ms,
            paused: false,
        }
    }

    pub fn reset(&mut self) {
        self.attempts = 0;
        self.next_attempt_at_ms = 0;
        self.healthy_since_ms = None;
        self.paused = false;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    pub fn decide(
        &mut self,
        sig: &str,
        healthy: bool,
        now_ms: u64,
        force: bool,
    ) -> ReconcileDecision {
        if self.signature.as_deref() != Some(sig) {
            self.signature = Some(sig.to_string());
            self.reset();
        }
        if force {
            self.reset();
        }
        if healthy && !force {
            let since = *self.healthy_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) >= self.stable_reset_ms {
                self.reset();
            }
            return ReconcileDecision::SkipNoop;
        }
        self.healthy_since_ms = None;
        if self.paused && !force {
            return ReconcileDecision::PausedAfterMaxAttempts;
        }
        if !force && now_ms < self.next_attempt_at_ms {
            return ReconcileDecision::BackoffWait {
                remaining_ms: self.next_attempt_at_ms - now_ms,
            };
        }
        self.attempts = self.attempts.saturating_add(1);
        ReconcileDecision::Attempt {
            attempt_num: self.attempts,
        }
    }

    pub fn record_outcome(&mut self, converged: bool, now_ms: u64) {
        if converged {
            self.healthy_since_ms = Some(now_ms);
        } else {
            self.healthy_since_ms = None;
        }
        if self.attempts >= self.max_attempts {
            self.paused = true;
            self.next_attempt_at_ms = u64::MAX;
        } else {
            let shift = self.attempts.saturating_sub(1).min(4);
            let delay = self
                .base_backoff_ms
                .saturating_mul(1u64 << shift)
                .min(30_000);
            self.next_attempt_at_ms = now_ms.saturating_add(delay);
        }
    }
}

/// Structured result of [`NativeAppBarManager::apply_dock_reservation_detailed`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppBarSyncOutcome {
    /// True only when at least one real monitor's work area actually changed (or cleanly transitioned).
    pub work_area_changed: bool,
    /// True when every real monitor's live work area matches its desired work area after this call.
    pub converged: bool,
    /// Optional concise diagnostic note for `PrivacySafeLogger`.
    pub log_event: Option<String>,
}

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

fn resolve_initial_recovery_snapshot(
    existing: Option<&AppBarRecoveryState>,
    live_state: i32,
    live_work_areas: &HashMap<String, RECT>,
) -> (i32, HashMap<String, RECT>) {
    if let Some(prev) = existing {
        let prev_areas: HashMap<String, RECT> = prev
            .saved_work_areas
            .iter()
            .map(|(k, sr)| {
                (
                    k.clone(),
                    RECT {
                        left: sr.left,
                        top: sr.top,
                        right: sr.right,
                        bottom: sr.bottom,
                    },
                )
            })
            .collect();
        let areas = if prev_areas.is_empty() {
            live_work_areas.clone()
        } else {
            prev_areas
        };
        (prev.original_state, areas)
    } else {
        (live_state, live_work_areas.clone())
    }
}

fn autohide_transition_settled(
    current_monitors: &[(String, PhysicalRect, PhysicalRect)],
    previous_work_areas: &HashMap<String, RECT>,
) -> bool {
    if current_monitors.is_empty() {
        return true;
    }
    current_monitors.iter().all(|(dev, bounds, wa)| {
        if *wa == *bounds {
            return true;
        }
        previous_work_areas.get(dev).is_some_and(|prev| {
            let prev_area = i64::from(prev.right.saturating_sub(prev.left))
                .saturating_mul(i64::from(prev.bottom.saturating_sub(prev.top)));
            let cur_area = i64::from(wa.width).saturating_mul(i64::from(wa.height));
            cur_area > prev_area
        })
    })
}

fn capture_live_work_areas() -> HashMap<String, RECT> {
    enumerate_monitors()
        .into_iter()
        .filter(|m| is_real_valid_monitor(&m.descriptor))
        .map(|m| {
            let w = m.descriptor.work_area;
            (
                m.descriptor.device_id,
                RECT {
                    left: w.x,
                    top: w.y,
                    right: w.right(),
                    bottom: w.bottom(),
                },
            )
        })
        .collect()
}

fn wait_for_autohide_work_area_settle(
    previous_work_areas: &HashMap<String, RECT>,
    max_wait_ms: u64,
) {
    let deadline = Instant::now() + std::time::Duration::from_millis(max_wait_ms);
    loop {
        let cur: Vec<(String, PhysicalRect, PhysicalRect)> = enumerate_monitors()
            .into_iter()
            .filter(|m| is_real_valid_monitor(&m.descriptor))
            .map(|m| {
                (
                    m.descriptor.device_id,
                    m.descriptor.bounds,
                    m.descriptor.work_area,
                )
            })
            .collect();
        if autohide_transition_settled(&cur, previous_work_areas) || Instant::now() >= deadline {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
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
    spi_fallback_devices: HashSet<String>,
    saved_work_areas: HashMap<String, RECT>,
    last_signature: Option<String>,
    last_desired_work_areas: HashMap<String, PhysicalRect>,
    last_dock_edge: String,
    refit_applied_cache: HashMap<isize, (PhysicalRect, u8)>,
    reconciler: WorkAreaReconciler,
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
            spi_fallback_devices: HashSet::new(),
            saved_work_areas: HashMap::new(),
            last_signature: None,
            last_desired_work_areas: HashMap::new(),
            last_dock_edge: "Bottom".into(),
            refit_applied_cache: HashMap::new(),
            reconciler: WorkAreaReconciler::default(),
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

    pub fn poschanged_event_seq() -> u64 {
        APPBAR_POSCHANGED_SEQ.load(Ordering::Relaxed)
    }

    pub fn reset_reconciler(&mut self) {
        self.reconciler.reset();
        self.refit_applied_cache.clear();
    }

    /// Re-checks Explorer's taskbar AppBar state (`ABM_GETSTATE`) and re-applies `ABS_AUTOHIDE`
    /// if Windows drifted back to non-autohide after display off/on or shell state reset.
    /// Returns `true` when `ABS_AUTOHIDE` had to be restored.
    pub fn ensure_native_taskbar_autohide(&self) -> bool {
        if !self.native_suppressed {
            return false;
        }
        // SAFETY: Queries and restores `ABS_AUTOHIDE` on Explorer's `Shell_TrayWnd` using
        // stack-allocated `APPBARDATA` structs with exact `cbSize`.
        unsafe {
            let primary = find_explorer_tray_wnd();
            if primary.0.is_null() {
                return false;
            }
            let mut get_abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: primary,
                ..Default::default()
            };
            let cur_state = SHAppBarMessage(ABM_GETSTATE, &mut get_abd) as u32;
            if (cur_state & ABS_AUTOHIDE) != 0 {
                return false;
            }
            let _ = EnableWindow(primary, true);
            let mut set_abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: primary,
                lParam: LPARAM(ABS_AUTOHIDE as isize),
                ..Default::default()
            };
            SHAppBarMessage(ABM_SETSTATE, &mut set_abd);
            true
        }
    }

    pub fn hide_native_taskbar(&mut self) {
        let rec_path = appbar_recovery_path();
        let existing_rec = load_recovery_state_from(&rec_path);
        self.capture_original_work_areas_if_empty();
        let mut transitioned_to_autohide = false;
        let mut pre_autohide_areas: HashMap<String, RECT> = HashMap::new();
        // SAFETY: Snapshots Explorer's `ABM_GETSTATE` flag, enables `ABS_AUTOHIDE`, and hides
        // Explorer taskbar windows without modifying Explorer memory or registry blobs.
        unsafe {
            let primary = find_explorer_tray_wnd();
            if !primary.0.is_null() {
                let mut get_abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: primary,
                    ..Default::default()
                };
                let live_state = SHAppBarMessage(ABM_GETSTATE, &mut get_abd) as i32;
                if !self.native_suppressed {
                    let (orig_state, orig_areas) = resolve_initial_recovery_snapshot(
                        existing_rec.as_ref(),
                        live_state,
                        &self.saved_work_areas,
                    );
                    self.original_state = orig_state;
                    self.saved_work_areas = orig_areas;
                }
                if (live_state as u32 & ABS_AUTOHIDE) == 0 {
                    transitioned_to_autohide = true;
                    pre_autohide_areas = capture_live_work_areas();
                }
                let _ = EnableWindow(primary, true);
                let mut abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: primary,
                    lParam: LPARAM(ABS_AUTOHIDE as isize),
                    ..Default::default()
                };
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
            } else if !self.native_suppressed {
                let (orig_state, orig_areas) = resolve_initial_recovery_snapshot(
                    existing_rec.as_ref(),
                    self.original_state,
                    &self.saved_work_areas,
                );
                self.original_state = orig_state;
                self.saved_work_areas = orig_areas;
            }
            suppress_all_tray_windows();
        }
        if transitioned_to_autohide {
            wait_for_autohide_work_area_settle(&pre_autohide_areas, 250);
        }
        self.native_suppressed = true;
        self.last_signature = None;
        self.spi_fallback_devices.clear();
        self.refit_applied_cache.clear();
        self.reconciler.reset();
        persist_recovery_state_to(&rec_path, self.original_state, &self.saved_work_areas);
    }

    pub fn enforce_native_taskbar_suppressed(&self, changed_hwnd: Option<HWND>) {
        if !self.native_suppressed {
            return;
        }
        // SAFETY: Guards on `VK_MENU` and re-hides visible Explorer taskbar windows asynchronously.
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
        self.last_desired_work_areas.clear();
        self.spi_fallback_devices.clear();
        self.refit_applied_cache.clear();
        self.reconciler.reset();
        self.release_all_slots();

        // SAFETY: Restores visibility, original `ABM_SETSTATE` flags, saved work areas, and
        // broadcasts `WM_SETTINGCHANGE` across Explorer taskbar windows.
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
                    SWP_SHOWWINDOW
                        | SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | SWP_ASYNCWINDOWPOS,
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
        dock_bar_layout: &str,
    ) -> bool {
        if !self.native_suppressed {
            return false;
        }
        // SAFETY: Re-applies `ABS_AUTOHIDE` and suppresses visible Explorer taskbar windows after
        // Explorer restarts (`TaskbarCreated`).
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
                // SAFETY: Validates `slot.hwnd` via `IsWindow` before re-registering `ABM_NEW`.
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
        self.spi_fallback_devices.clear();
        self.refit_applied_cache.clear();
        self.reconciler.reset();
        self.apply_dock_reservation(
            dock_edge,
            dock_scale_percent,
            reserve,
            dock_density,
            shell_architecture,
            dock_bar_layout,
            true,
        )
    }

    /// Applies or releases per-monitor native Win32 AppBar WorkArea slots strictly on UI thread.
    /// Returns `true` when an actual work-area state transition occurred.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_dock_reservation(
        &mut self,
        dock_edge: &str,
        dock_scale_percent: i32,
        reserve: bool,
        dock_density: &str,
        shell_architecture: &str,
        dock_bar_layout: &str,
        force_reapply: bool,
    ) -> bool {
        self.apply_dock_reservation_detailed(
            dock_edge,
            dock_scale_percent,
            reserve,
            dock_density,
            shell_architecture,
            dock_bar_layout,
            force_reapply,
            false,
        )
        .work_area_changed
    }

    /// Circuit-broken, `ABS_AUTOHIDE`-verified per-monitor AppBar reconciliation returning
    /// structured convergence and diagnostic details for logging & safe window refitting.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_dock_reservation_detailed(
        &mut self,
        dock_edge: &str,
        dock_scale_percent: i32,
        reserve: bool,
        dock_density: &str,
        shell_architecture: &str,
        dock_bar_layout: &str,
        force_reapply: bool,
        reapply_autohide: bool,
    ) -> AppBarSyncOutcome {
        if !self.native_suppressed {
            return AppBarSyncOutcome::default();
        }
        self.capture_original_work_areas_if_empty();
        let all_monitors = enumerate_monitors();
        let monitors: Vec<_> = all_monitors
            .into_iter()
            .filter(|m| is_real_valid_monitor(&m.descriptor))
            .collect();
        // Never wipe real monitor slots or call SHAppBarMessage/SPI_SETWORKAREA with PRIMARY_FALLBACK
        // or degenerate tiny rects while physical displays are momentarily asleep/disconnected.
        if monitors.is_empty() {
            return AppBarSyncOutcome {
                work_area_changed: false,
                converged: false,
                log_event: Some("skipped_no_real_monitors".into()),
            };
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
        let sig = format!(
            "{reserve}|{dock_edge}|{dock_scale_percent}|{dock_density}|{shell_architecture}|{dock_bar_layout}|{mon_sig}"
        );

        if force_reapply || self.last_signature.as_deref() != Some(sig.as_str()) {
            self.spi_fallback_devices.clear();
            self.refit_applied_cache.clear();
        }
        let sig_changed = self.last_signature.as_deref() != Some(sig.as_str());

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
                let slot_ok = self.slots.get(&m.descriptor.device_id).is_some_and(|s| {
                    // SAFETY: `IsWindow` safely checks whether the cached AppBar slot HWND is live.
                    unsafe { IsWindow(s.hwnd).as_bool() }
                });
                let is_spi_fallback = self.spi_fallback_devices.contains(&m.descriptor.device_id);
                let desired_wa = compute_effective_dock_work_area(
                    m.descriptor.bounds,
                    m.descriptor.scale_factor(),
                    dock_edge,
                    dock_scale_percent,
                    true,
                    dock_density,
                    shell_architecture,
                    dock_bar_layout,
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
                is_monitor_reservation_healthy(slot_ok, is_spi_fallback, wa_ok)
            })
        };

        let now_ms = appbar_monotonic_ms();
        let attempt_num = match self.reconciler.decide(&sig, healthy, now_ms, force_reapply) {
            ReconcileDecision::SkipNoop => {
                if reapply_autohide {
                    let restored = self.ensure_native_taskbar_autohide();
                    // SAFETY: Re-hides any Explorer taskbar window that re-appeared while suppressed.
                    unsafe {
                        suppress_all_tray_windows();
                    }
                    return AppBarSyncOutcome {
                        work_area_changed: false,
                        converged: true,
                        log_event: restored.then(|| "autohide_restored".to_string()),
                    };
                }
                return AppBarSyncOutcome {
                    work_area_changed: false,
                    converged: true,
                    log_event: None,
                };
            }
            ReconcileDecision::BackoffWait { remaining_ms } => {
                return AppBarSyncOutcome {
                    work_area_changed: false,
                    converged: false,
                    log_event: Some(format!("backoff_wait_ms={remaining_ms}")),
                };
            }
            ReconcileDecision::PausedAfterMaxAttempts => {
                return AppBarSyncOutcome {
                    work_area_changed: false,
                    converged: false,
                    log_event: None,
                };
            }
            ReconcileDecision::Attempt { attempt_num } => attempt_num,
        };

        let mut notes: Vec<String> = Vec::new();
        // Always ensure Explorer stays in ABS_AUTOHIDE and hidden BEFORE negotiating AppBar strips
        // so ABM_QUERYPOS does not stack Aurora's strip on top of a resurrected 48/60px taskbar!
        let pre_autohide_areas = capture_live_work_areas();
        if self.ensure_native_taskbar_autohide() {
            wait_for_autohide_work_area_settle(&pre_autohide_areas, 250);
            notes.push("autohide_restored".into());
        }
        // SAFETY: Hides Explorer taskbar windows before negotiating per-monitor AppBar slots.
        unsafe {
            suppress_all_tray_windows();
        }

        self.last_signature = Some(sig);
        self.last_dock_edge = dock_edge.to_string();
        self.last_desired_work_areas.clear();

        if !reserve {
            let mut changed = !self.slots.is_empty();
            self.release_all_slots();
            let mut all_ok = true;
            for m in &monitors {
                let b = m.descriptor.bounds;
                self.last_desired_work_areas
                    .insert(m.descriptor.device_id.clone(), b);
                if let Some(live) = try_get_monitor_work_area(m.hmonitor) {
                    if live.left != b.x
                        || live.top != b.y
                        || live.right != b.right()
                        || live.bottom != b.bottom()
                    {
                        let mut full = RECT {
                            left: b.x,
                            top: b.y,
                            right: b.right(),
                            bottom: b.bottom(),
                        };
                        // SAFETY: `full` is a valid stack `RECT` passed to `SPI_SETWORKAREA`.
                        unsafe {
                            let _ = SystemParametersInfoW(
                                SPI_SETWORKAREA,
                                0,
                                Some(&mut full as *mut _ as *mut _),
                                SPIF_SENDCHANGE,
                            );
                        }
                        if try_get_monitor_work_area(m.hmonitor) != Some(live) {
                            changed = true;
                        }
                        if let Some(after) = try_get_monitor_work_area(m.hmonitor) {
                            if after.left != b.x
                                || after.top != b.y
                                || after.right != b.right()
                                || after.bottom != b.bottom()
                            {
                                all_ok = false;
                            }
                        }
                    }
                }
            }
            self.reconciler.record_outcome(all_ok, now_ms);
            if !all_ok && self.reconciler.is_paused() {
                notes.push(format!("backoff_paused attempt={attempt_num}"));
            }
            return AppBarSyncOutcome {
                work_area_changed: changed,
                converged: all_ok,
                log_event: (!notes.is_empty()).then(|| notes.join(",")),
            };
        }

        // Release stale Explorer AppBar slot registrations whenever monitor topology/DPI/signature
        // changes with a forced reapply so newly attached office displays negotiate cleanly.
        if force_reapply && reserve && sig_changed && !self.slots.is_empty() {
            self.release_all_slots();
            notes.push("slots_reset_for_topology".into());
        }

        // Remove unplugged real monitors
        let stale: Vec<String> = self
            .slots
            .keys()
            .filter(|k| {
                !monitors
                    .iter()
                    .any(|m| m.descriptor.device_id.eq_ignore_ascii_case(k))
            })
            .cloned()
            .collect();
        for id in stale {
            self.release_slot(&id);
        }
        self.spi_fallback_devices.retain(|k| {
            monitors
                .iter()
                .any(|m| m.descriptor.device_id.eq_ignore_ascii_case(k))
        });

        let edge_u32 = if dock_edge.eq_ignore_ascii_case("Left") {
            ABE_LEFT
        } else if dock_edge.eq_ignore_ascii_case("Right") {
            ABE_RIGHT
        } else {
            ABE_BOTTOM
        };

        let mut work_area_changed = false;
        let mut all_converged = true;

        for m in &monitors {
            let strip = compute_effective_appbar_strip_rect(
                m.descriptor.bounds,
                m.descriptor.scale_factor(),
                dock_edge,
                dock_scale_percent,
                dock_density,
                shell_architecture,
                dock_bar_layout,
            );
            let desired_wa = compute_effective_dock_work_area(
                m.descriptor.bounds,
                m.descriptor.scale_factor(),
                dock_edge,
                dock_scale_percent,
                true,
                dock_density,
                shell_architecture,
                dock_bar_layout,
            );
            self.last_desired_work_areas
                .insert(m.descriptor.device_id.clone(), desired_wa);

            let live_before = try_get_monitor_work_area(m.hmonitor);
            let over_reserved = live_before.is_some_and(|lb| match edge_u32 {
                ABE_LEFT => lb.left > desired_wa.x + 2,
                ABE_RIGHT => lb.right < desired_wa.right() - 2,
                _ => lb.bottom < desired_wa.bottom() - 2,
            });
            // Never call SPI_SETWORKAREA(full) behind an active slot's back (causes full -> desired_wa
            // grow/shrink bounce on every retry!). Cleanly ABM_REMOVE our own slot first so Explorer
            // drops any stale/double-reserved reservation before re-negotiating.
            if over_reserved {
                self.release_slot(&m.descriptor.device_id);
                notes.push(format!("over_reserved_reset:{}", m.descriptor.device_id));
            }

            let registered = self.ensure_and_position_slot(
                &m.descriptor.device_id,
                m.descriptor.bounds,
                edge_u32,
                strip,
            );
            let mut live_after_appbar = try_get_monitor_work_area(m.hmonitor);
            if registered {
                // Allow Windows 11 Explorer's async ABM_SETPOS work-area commit up to 75 ms
                // to settle before triggering SPI_SETWORKAREA fallback.
                for _ in 0..5 {
                    let settled = live_after_appbar.is_some_and(|live| {
                        let live_pr = PhysicalRect::new(
                            live.left,
                            live.top,
                            live.right - live.left,
                            live.bottom - live.top,
                        );
                        !is_work_area_edge_mismatched(live_pr, desired_wa, dock_edge)
                    });
                    if settled {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(15));
                    live_after_appbar = try_get_monitor_work_area(m.hmonitor);
                }
            }
            let live_after_pr = live_after_appbar.map(|live| {
                PhysicalRect::new(
                    live.left,
                    live.top,
                    live.right - live.left,
                    live.bottom - live.top,
                )
            });
            let needs_fallback = if !registered {
                true
            } else if let Some(live_pr) = live_after_pr {
                is_work_area_edge_mismatched(live_pr, desired_wa, dock_edge)
            } else {
                false
            };

            let mut slot_kept = false;
            let live_final = if needs_fallback {
                // Keep the registered AppBar slot alive when Explorer merely left rcWork
                // under-reserved (1440 vs 1393); release only on registration failure or
                // genuine over-reservation conflicts!
                let release = should_release_slot_on_fallback(
                    registered,
                    live_after_pr,
                    desired_wa,
                    dock_edge,
                );
                if release {
                    self.release_slot(&m.descriptor.device_id);
                } else {
                    slot_kept = true;
                }
                let (after_edge, want_edge) = match edge_u32 {
                    ABE_LEFT => (live_after_appbar.map(|r| r.left), desired_wa.x),
                    ABE_RIGHT => (live_after_appbar.map(|r| r.right), desired_wa.right()),
                    _ => (live_after_appbar.map(|r| r.bottom), desired_wa.bottom()),
                };
                let diag = if !registered {
                    format!(
                        "fallback_spi:{}(reg=false,want={want_edge},slot_kept={slot_kept})",
                        m.descriptor.device_id
                    )
                } else {
                    match after_edge {
                        Some(a) => format!(
                            "fallback_spi:{}(after={a},want={want_edge},slot_kept={slot_kept})",
                            m.descriptor.device_id
                        ),
                        None => format!(
                            "fallback_spi:{}(after=none,want={want_edge},slot_kept={slot_kept})",
                            m.descriptor.device_id
                        ),
                    }
                };
                notes.push(diag);
                let mut rc = RECT {
                    left: desired_wa.x,
                    top: desired_wa.y,
                    right: desired_wa.right(),
                    bottom: desired_wa.bottom(),
                };
                // SAFETY: `rc` is a valid stack `RECT` passed to `SPI_SETWORKAREA`.
                // Pass `fWinIni = 0` (no synchronous `SPIF_SENDCHANGE` broadcast) so Windows 11
                // Explorer (`ABS_AUTOHIDE` + 0 AppBars) does not immediately reset `rcWork` back
                // to full monitor bounds before `SystemParametersInfoW` returns; maximized user
                // apps are notified and refit directly via `refit_mismatched_maximized_windows_once`.
                unsafe {
                    let _ = SystemParametersInfoW(
                        SPI_SETWORKAREA,
                        0,
                        Some(&mut rc as *mut _ as *mut _),
                        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                    );
                }
                try_get_monitor_work_area(m.hmonitor)
            } else {
                live_after_appbar
            };

            if live_final != live_before {
                work_area_changed = true;
            }
            let mon_ok = live_final.is_some_and(|live| {
                let live_pr = PhysicalRect::new(
                    live.left,
                    live.top,
                    live.right - live.left,
                    live.bottom - live.top,
                );
                !is_work_area_edge_mismatched(live_pr, desired_wa, dock_edge)
            });
            if needs_fallback && mon_ok {
                self.spi_fallback_devices
                    .insert(m.descriptor.device_id.clone());
            } else {
                self.spi_fallback_devices.remove(&m.descriptor.device_id);
            }
            if !mon_ok {
                all_converged = false;
            }
        }

        if work_area_changed {
            self.refit_applied_cache.clear();
        }
        self.reconciler.record_outcome(all_converged, now_ms);
        if self.reconciler.is_paused() {
            notes.push(format!(
                "backoff_paused attempt={attempt_num} converged={all_converged}"
            ));
        } else if !all_converged {
            notes.push(format!("retry_scheduled attempt={attempt_num}"));
        }

        AppBarSyncOutcome {
            work_area_changed,
            converged: all_converged,
            log_event: (!notes.is_empty()).then(|| notes.join(",")),
        }
    }

    fn ensure_and_position_slot(
        &mut self,
        device_id: &str,
        mon_bounds: PhysicalRect,
        u_edge: u32,
        strip: PhysicalRect,
    ) -> bool {
        ensure_appbar_window_class();
        let valid_existing = self.slots.get(device_id).is_some_and(|s| {
            // SAFETY: `IsWindow` safely validates the stored AppBar slot window handle.
            unsafe { IsWindow(s.hwnd).as_bool() }
        });
        if !valid_existing {
            self.release_slot(device_id);
            // SAFETY: Creates the invisible per-monitor AppBar slot window on the UI thread and
            // registers it via `ABM_NEW`, destroying `hwnd` immediately if `ABM_NEW` fails.
            unsafe {
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let title = HSTRING::from(format!("ProjectAurora_DockSlot_{device_id}"));
                let Ok(hwnd) = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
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
                // Alpha = 1/255 (~0.39% visually invisible) instead of 0 + WS_EX_TRANSPARENT so
                // Windows 11 Explorer recognizes the realized AppBar surface during `ABM_SETPOS`
                // while `appbar_slot_wndproc` keeps it 100% click-through via `HTTRANSPARENT`.
                let _ = SetLayeredWindowAttributes(
                    hwnd,
                    windows::Win32::Foundation::COLORREF(0),
                    1,
                    LWA_ALPHA,
                );
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

                let msg_name =
                    HSTRING::from(format!("ProjectAurora_AppBarCb_{:x}", hwnd.0 as usize));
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
                self.slots.insert(
                    device_id.to_string(),
                    DockAppBarSlot {
                        hwnd,
                        callback_msg: cb_msg,
                    },
                );
            }
        }

        let Some(slot) = self.slots.get(device_id) else {
            return false;
        };
        // SAFETY: `slot.hwnd` is a live AppBar window owned by `self`; `abd.cbSize` is initialized.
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
            // SAFETY: Unregisters the owned AppBar slot (`ABM_REMOVE`) and destroys its HWND if live.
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
        self.spi_fallback_devices.clear();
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
            if !is_real_valid_monitor(&m.descriptor) {
                continue;
            }
            let b = m.descriptor.bounds;
            let w = m.descriptor.work_area;
            if w != b {
                self.saved_work_areas.insert(
                    m.descriptor.device_id,
                    RECT {
                        left: w.x,
                        top: w.y,
                        right: w.right(),
                        bottom: w.bottom(),
                    },
                );
            }
        }
    }

    fn restore_saved_work_areas(&mut self) {
        for (_, mut rc) in self.saved_work_areas.drain() {
            // SAFETY: `rc` is a valid stack `RECT` passed to `SPI_SETWORKAREA`.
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
    /// Only refits on monitors whose live OS `rcWork` matches Aurora's settled desired work area,
    /// and attempts each stubborn HWND at most twice per settled `work_area`.
    pub fn refit_mismatched_maximized_windows_once(&mut self, skip_monitors: &HashSet<String>) {
        if !self.native_suppressed || self.last_desired_work_areas.is_empty() {
            return;
        }
        let mut ctx = RefitCtx {
            own_pid: std::process::id(),
            skip_monitors,
            desired_work_areas: &self.last_desired_work_areas,
            dock_edge: &self.last_dock_edge,
            refit_cache: &mut self.refit_applied_cache,
        };
        // SAFETY: `ctx` lives on the stack across the synchronous single-threaded `EnumWindows`
        // callback on the UI thread; no other alias exists during enumeration.
        unsafe {
            let _ = EnumWindows(
                Some(refit_enum_proc),
                LPARAM(&mut ctx as *mut RefitCtx<'_> as isize),
            );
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
    desired_work_areas: &'a HashMap<String, PhysicalRect>,
    dock_edge: &'a str,
    refit_cache: &'a mut HashMap<isize, (PhysicalRect, u8)>,
}

/// Records a maximized-window refit attempt for `hwnd_raw` under `work_area`, allowing at most
/// 2 attempts per settled `work_area` so stubborn apps that resist `SetWindowPos` are NEVER
/// hammered repeatedly with `WM_SETTINGCHANGE` + `SWP_FRAMECHANGED`.
pub fn record_refit_attempt_for_hwnd(
    cache: &mut HashMap<isize, (PhysicalRect, u8)>,
    hwnd_raw: isize,
    work_area: PhysicalRect,
) -> bool {
    const MAX_REFIT_ATTEMPTS_PER_WA: u8 = 2;
    const MAX_CACHE_ENTRIES: usize = 256;
    if !cache.contains_key(&hwnd_raw) && cache.len() >= MAX_CACHE_ENTRIES {
        cache.clear();
    }
    let entry = cache.entry(hwnd_raw).or_insert((work_area, 0));
    if entry.0 != work_area {
        *entry = (work_area, 1);
        return true;
    }
    if entry.1 >= MAX_REFIT_ATTEMPTS_PER_WA {
        return false;
    }
    entry.1 = entry.1.saturating_add(1);
    true
}

/// Returns `true` when a monitor's reservation is healthy: the live OS `rcWork` matches
/// `desired_wa` AND either its AppBar slot HWND is live OR it is explicitly tracked in
/// `spi_fallback_devices` after a converged `SPI_SETWORKAREA` fallback.
pub fn is_monitor_reservation_healthy(slot_ok: bool, is_spi_fallback: bool, wa_ok: bool) -> bool {
    wa_ok && (slot_ok || is_spi_fallback)
}

/// Validates that the live OS `rcWork` matches Aurora's desired work area before `refit_enum_proc`
/// moves any maximized window — prevents snapping windows to transient full or double-reserved rects.
pub fn should_apply_refit_for_live_work_area(
    live_wa: PhysicalRect,
    desired_wa: Option<PhysicalRect>,
    dock_edge: &str,
) -> bool {
    let Some(desired) = desired_wa else {
        return false;
    };
    !is_work_area_edge_mismatched(live_wa, desired, dock_edge)
        && (live_wa.x - desired.x).abs() <= 4
        && (live_wa.y - desired.y).abs() <= 4
        && (live_wa.right() - desired.right()).abs() <= 4
        && (live_wa.bottom() - desired.bottom()).abs() <= 4
}

/// Physical-pixel hairline clearance added above/beside a floating Dock pill (`Unified` /
/// `Split3Zone`) so maximized apps sit cleanly separated without overlap (`FullWidth` uses `0 px`
/// for 100% pixel-flush contact).
pub const DOCK_WORK_AREA_BREATHING_PX: i32 = 2;

/// Returns the exact logical DIP painted Dock shell thickness matching
/// `aurora_core::dock_resolved_dimensions_dip` and `aurora_ui::dock_layout::compute_dock_layout`.
pub fn dock_painted_thickness_dip(
    shell_architecture: &str,
    dock_density: &str,
    dock_scale_percent: i32,
) -> f64 {
    f64::from(
        aurora_core::dock_resolved_dimensions_dip(
            shell_architecture,
            dock_density,
            dock_scale_percent,
            0,
        )
        .0,
    )
}

/// Returns the logical DIP floating outer margin between the monitor physical edge and the Dock
/// pill for every canonical Project Aurora Dock architecture (matching `DockStyleSpec`).
pub fn dock_floating_margin_dip(shell_architecture: &str) -> f64 {
    match shell_architecture.trim().to_ascii_lowercase().as_str() {
        "fluent-mica" | "fluent-aurora" | "linear-studio" | "swiss-editorial" | "cockpit-hud"
        | "peninsula-tab" | "horizon-ribbon" | "horizon-strip" => 0.0,
        "shelf-pedestal" | "podium-shelf" | "command-rail" | "neon-monorail" => 6.0,
        "floating-cards" => 10.0,
        _ => 8.0,
    }
}

/// Computes the exact pixel-flush physical WorkArea reserved for the Pure Native Dock using ONE
/// unified formula matching `aurora_ui::dock_layout::compute_dock_layout` pixel-for-pixel:
/// - `FullWidth`: `margin = 0.0 DIP`, `breathing = 0 px` -> `ceil(thick_dip * dpi)` (100% flush!)
/// - Floating (`Unified` / `Split3Zone`): `ceil((thick_dip + margin_dip) * dpi) + 2 px` hairline.
#[allow(clippy::too_many_arguments)]
pub fn compute_effective_dock_work_area(
    monitor_bounds: PhysicalRect,
    scale_factor: f64,
    dock_edge: &str,
    dock_scale_percent: i32,
    reserve: bool,
    dock_density: &str,
    shell_architecture: &str,
    dock_bar_layout: &str,
) -> PhysicalRect {
    if !reserve || monitor_bounds.width <= 0 || monitor_bounds.height <= 0 {
        return monitor_bounds;
    }
    let norm_density = if dock_density.eq_ignore_ascii_case("Relaxed") {
        "Cozy"
    } else {
        dock_density
    };
    let dpi = scale_factor.max(1.0);
    let thick_dip =
        dock_painted_thickness_dip(shell_architecture, norm_density, dock_scale_percent);
    let is_full_width = matches!(
        dock_bar_layout.trim().to_ascii_lowercase().as_str(),
        "fullwidth" | "full-width" | "full" | "flush" | "edge-to-edge"
    );
    let (margin_dip, breathing_px) = if is_full_width {
        (0.0, 0)
    } else {
        (
            dock_floating_margin_dip(shell_architecture),
            DOCK_WORK_AREA_BREATHING_PX,
        )
    };
    let inset_px = ((thick_dip + margin_dip) * dpi).ceil() as i32 + breathing_px;

    let mut left = monitor_bounds.x;
    let top = monitor_bounds.y;
    let mut right = monitor_bounds.right();
    let mut bottom = monitor_bounds.bottom();

    if dock_edge.eq_ignore_ascii_case("Left") {
        left = (right - 320).min(left.saturating_add(inset_px));
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        right = (left + 320).max(right.saturating_sub(inset_px));
    } else {
        bottom = (top + 240).max(bottom.saturating_sub(inset_px));
    }

    PhysicalRect::new(left, top, (right - left).max(1), (bottom - top).max(1))
}

/// Computes the physical-pixel AppBar reservation strip matching [`compute_effective_dock_work_area`].
pub fn compute_effective_appbar_strip_rect(
    monitor_bounds: PhysicalRect,
    scale_factor: f64,
    dock_edge: &str,
    dock_scale_percent: i32,
    dock_density: &str,
    shell_architecture: &str,
    dock_bar_layout: &str,
) -> PhysicalRect {
    let wa = compute_effective_dock_work_area(
        monitor_bounds,
        scale_factor,
        dock_edge,
        dock_scale_percent,
        true,
        dock_density,
        shell_architecture,
        dock_bar_layout,
    );
    if dock_edge.eq_ignore_ascii_case("Left") {
        PhysicalRect::new(
            monitor_bounds.x,
            monitor_bounds.y,
            (wa.x - monitor_bounds.x).max(1),
            monitor_bounds.height,
        )
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        PhysicalRect::new(
            wa.right(),
            monitor_bounds.y,
            (monitor_bounds.right() - wa.right()).max(1),
            monitor_bounds.height,
        )
    } else {
        PhysicalRect::new(
            monitor_bounds.x,
            wa.bottom(),
            monitor_bounds.width,
            (monitor_bounds.bottom() - wa.bottom()).max(1),
        )
    }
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

fn infer_dock_edge_from_rects(mon_bounds: PhysicalRect, work_area: PhysicalRect) -> &'static str {
    if work_area.x > mon_bounds.x + 4 {
        "Left"
    } else if work_area.right() < mon_bounds.right() - 4 {
        "Right"
    } else if work_area.y > mon_bounds.y + 4 && work_area.bottom() >= mon_bounds.bottom() - 4 {
        "Top"
    } else {
        "Bottom"
    }
}

/// Dock-edge-aware refit predicate: ONLY returns `true` when a maximized window's **Dock-facing
/// edge** genuinely violates `work_area` (overlapping the Dock by `> 4 px` OR stuck with an old
/// taller reservation leaving a `> 20 px` gap). Never refits due to non-dock DWM shadow/DPI drift!
pub fn should_refit_maximized_window_for_edge(
    vis_rc: PhysicalRect,
    mon_bounds: PhysicalRect,
    work_area: PhysicalRect,
    style: u32,
    is_zoomed: bool,
    class_name: &str,
    dock_edge: &str,
) -> bool {
    if !is_zoomed {
        return false;
    }
    let edge_violated = if dock_edge.eq_ignore_ascii_case("Left") {
        vis_rc.x < work_area.x - 4 || vis_rc.x - work_area.x > 20
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        vis_rc.right() > work_area.right() + 4 || work_area.right() - vis_rc.right() > 20
    } else if dock_edge.eq_ignore_ascii_case("Top") {
        vis_rc.y < work_area.y - 4 || vis_rc.y - work_area.y > 20
    } else {
        vis_rc.bottom() > work_area.bottom() + 4 || work_area.bottom() - vis_rc.bottom() > 20
    };
    if !edge_violated {
        return false;
    }

    let is_uwp_or_winui = class_name.eq_ignore_ascii_case("ApplicationFrameWindow")
        || class_name.eq_ignore_ascii_case("WinUIDesktopWin32WindowClass");
    if is_uwp_or_winui {
        return (style & (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0)) != 0;
    }
    if class_name.eq_ignore_ascii_case("Chrome_WidgetWin_1")
        && (style & WS_THICKFRAME.0) != 0
        && (style & WS_MAXIMIZEBOX.0) != 0
    {
        return true;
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

/// Class-aware extension of [`should_refit_maximized_window`] delegating to
/// [`should_refit_maximized_window_for_edge`] using the inferred Dock edge.
pub fn should_refit_maximized_window_with_class(
    vis_rc: PhysicalRect,
    mon_bounds: PhysicalRect,
    work_area: PhysicalRect,
    style: u32,
    is_zoomed: bool,
    class_name: &str,
) -> bool {
    let edge = infer_dock_edge_from_rects(mon_bounds, work_area);
    should_refit_maximized_window_for_edge(
        vis_rc, mon_bounds, work_area, style, is_zoomed, class_name, edge,
    )
}

unsafe extern "system" fn refit_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to stack-owned mutable `RefitCtx` in
    // `refit_mismatched_maximized_windows_once` for the synchronous single-threaded duration of
    // `EnumWindows`; all Win32/DWM calls use stack buffers.
    unsafe {
        let ctx = &mut *(lparam.0 as *mut RefitCtx<'_>);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || !IsZoomed(hwnd).as_bool()
        {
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
        if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let Some((dev_id, mon_rc, wa)) = try_get_monitor_info(hmon) else {
            return BOOL(1);
        };
        if ctx
            .skip_monitors
            .iter()
            .any(|m| m.eq_ignore_ascii_case(&dev_id))
        {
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
        let vis_pr = PhysicalRect::new(
            vis.left,
            vis.top,
            vis.right - vis.left,
            vis.bottom - vis.top,
        );
        let mon_pr = PhysicalRect::new(
            mon_rc.left,
            mon_rc.top,
            mon_rc.right - mon_rc.left,
            mon_rc.bottom - mon_rc.top,
        );
        let wa_pr = PhysicalRect::new(wa.left, wa.top, wa.right - wa.left, wa.bottom - wa.top);
        let desired_wa = ctx
            .desired_work_areas
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&dev_id))
            .map(|(_, v)| *v);
        if !should_apply_refit_for_live_work_area(wa_pr, desired_wa, ctx.dock_edge) {
            return BOOL(1);
        }
        let mut cls_buf = [0u16; 64];
        let cls_len = GetClassNameW(hwnd, &mut cls_buf) as usize;
        let cls_name = String::from_utf16_lossy(&cls_buf[..cls_len.min(cls_buf.len())]);
        if !should_refit_maximized_window_for_edge(
            vis_pr,
            mon_pr,
            wa_pr,
            style,
            true,
            &cls_name,
            ctx.dock_edge,
        ) {
            return BOOL(1);
        }
        if !record_refit_attempt_for_hwnd(ctx.refit_cache, hwnd.0 as isize, wa_pr) {
            return BOOL(1);
        }

        let pad_l = if has_dwm {
            (vis.left - win_rc.left).clamp(0, 32)
        } else {
            0
        };
        let pad_t = if has_dwm {
            (vis.top - win_rc.top).clamp(0, 32)
        } else {
            0
        };
        let pad_r = if has_dwm {
            (win_rc.right - vis.right).clamp(0, 32)
        } else {
            0
        };
        let pad_b = if has_dwm {
            (win_rc.bottom - vis.bottom).clamp(0, 32)
        } else {
            0
        };

        let _ = SendNotifyMessageW(
            hwnd,
            WM_SETTINGCHANGE,
            WPARAM(SPI_SETWORKAREA.0 as usize),
            LPARAM(0),
        );
        let _ = SetWindowPos(
            hwnd,
            None,
            wa.left - pad_l,
            wa.top - pad_t,
            (wa.right - wa.left) + pad_l + pad_r,
            (wa.bottom - wa.top) + pad_t + pad_b,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_FRAMECHANGED,
        );
        BOOL(1)
    }
}

fn ensure_appbar_window_class() {
    APPBAR_CLASS_INIT.call_once(|| {
        // SAFETY: Registers the static `APPBAR_SLOT_CLASS` Win32 window class once per process.
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(appbar_slot_wndproc),
                hInstance: hinst.into(),
                lpszClassName: APPBAR_SLOT_CLASS,
                ..Default::default()
            };
            RegisterClassW(&wc);
        }
    });
}

unsafe extern "system" fn appbar_slot_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if msg >= 0x0400 {
        match wparam.0 as u32 {
            ABN_POSCHANGED => {
                APPBAR_POSCHANGED_SEQ.fetch_add(1, Ordering::Relaxed);
                // SAFETY: Keeps the invisible AppBar slot window at `HWND_BOTTOM` without activating.
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_BOTTOM,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
                    );
                }
                return LRESULT(0);
            }
            ABN_FULLSCREENAPP => {
                let next_state: u8 = if lparam.0 != 0 { 2 } else { 1 };
                let now_ms = appbar_monotonic_ms();
                let prev_state = APPBAR_FULLSCREEN_LAST_STATE.swap(next_state, Ordering::Relaxed);
                let prev_ms = APPBAR_FULLSCREEN_LAST_MS.load(Ordering::Relaxed);
                let should_bump = prev_state != next_state || now_ms.saturating_sub(prev_ms) >= 150;
                if should_bump {
                    APPBAR_FULLSCREEN_LAST_MS.store(now_ms, Ordering::Relaxed);
                    APPBAR_FULLSCREEN_EVENT_SEQ.fetch_add(1, Ordering::Relaxed);
                }
                // SAFETY: Keeps the invisible AppBar slot window at `HWND_BOTTOM` without activating.
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_BOTTOM,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
                    );
                }
                if should_bump {
                    let wake = APPBAR_WAKE_HWND.load(Ordering::Relaxed);
                    if wake != 0 {
                        crate::post_wake_ui(wake);
                    }
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    // SAFETY: Delegates unhandled messages to standard Win32 `DefWindowProcW`.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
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
            let left = queried
                .left
                .clamp(mon_bounds.x, mon_bounds.right().saturating_sub(w));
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
            let top = queried
                .top
                .clamp(mon_bounds.y, mon_bounds.bottom().saturating_sub(h));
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
    // SAFETY: `hmon` is non-null and `mi.monitorInfo.cbSize` is initialized to `size_of::<MONITORINFOEXW>()`.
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
    // SAFETY: Enumerates top-level `Shell_TrayWnd` windows read-only and skips Aurora's own PID.
    unsafe {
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
    }
    HWND::default()
}

/// Returns all Explorer-owned taskbar HWNDs (`Shell_TrayWnd` and `Shell_SecondaryTrayWnd`).
///
/// # Safety
/// Calls Win32 window enumeration APIs (`FindWindowExW`, `GetWindowThreadProcessId`).
pub unsafe fn enumerate_all_tray_windows() -> Vec<HWND> {
    let mut list = Vec::with_capacity(4);
    // SAFETY: Locates primary and secondary Explorer taskbar windows read-only.
    unsafe {
        let primary = find_explorer_tray_wnd();
        if !primary.0.is_null() {
            list.push(primary);
        }
        let mut sec = HWND::default();
        while let Ok(next) = FindWindowExW(HWND::default(), sec, w!("Shell_SecondaryTrayWnd"), None)
        {
            if next.0.is_null() {
                break;
            }
            list.push(next);
            sec = next;
        }
    }
    list
}

/// Checks whether a given HWND belongs to the Windows native taskbar without heap allocation.
///
/// # Safety
/// Caller must pass a valid or null `HWND`.
pub unsafe fn is_native_taskbar_window(hwnd: HWND) -> bool {
    const SHELL_TRAY_UTF16: [u16; 13] = [
        b'S' as u16,
        b'h' as u16,
        b'e' as u16,
        b'l' as u16,
        b'l' as u16,
        b'_' as u16,
        b'T' as u16,
        b'r' as u16,
        b'a' as u16,
        b'y' as u16,
        b'W' as u16,
        b'n' as u16,
        b'd' as u16,
    ];
    const SHELL_SEC_UTF16: [u16; 22] = [
        b'S' as u16,
        b'h' as u16,
        b'e' as u16,
        b'l' as u16,
        b'l' as u16,
        b'_' as u16,
        b'S' as u16,
        b'e' as u16,
        b'c' as u16,
        b'o' as u16,
        b'n' as u16,
        b'd' as u16,
        b'a' as u16,
        b'r' as u16,
        b'y' as u16,
        b'T' as u16,
        b'r' as u16,
        b'a' as u16,
        b'y' as u16,
        b'W' as u16,
        b'n' as u16,
        b'd' as u16,
    ];
    let mut buf = [0u16; 64];
    // SAFETY: `buf` is a 64-unit stack UTF-16 buffer for `GetClassNameW`, and `pid` is a stack out-param.
    unsafe {
        let len = GetClassNameW(hwnd, &mut buf) as usize;
        let slice = &buf[..len.min(buf.len())];
        if slice != SHELL_TRAY_UTF16 && slice != SHELL_SEC_UTF16 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid != std::process::id()
    }
}

unsafe fn hide_tray_window(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    // SAFETY: Asynchronously hides and lowers the verified Explorer taskbar `hwnd`.
    unsafe {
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
}

unsafe fn suppress_all_tray_windows() {
    // SAFETY: Checks `VK_MENU` and asynchronously hides visible Explorer taskbar windows.
    unsafe {
        if (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 {
            return;
        }
        for h in enumerate_all_tray_windows() {
            if IsWindowVisible(h).as_bool() {
                hide_tray_window(h);
            }
        }
    }
}

/// Returns `true` when `live` encroaches strictly MORE than `desired` on `dock_edge` by `> 2 px`.
pub fn is_work_area_over_reserved(
    live: PhysicalRect,
    desired: PhysicalRect,
    dock_edge: &str,
) -> bool {
    if dock_edge.eq_ignore_ascii_case("Left") {
        live.x > desired.x + 2
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        live.right() < desired.right() - 2
    } else {
        live.bottom() < desired.bottom() - 2
    }
}

/// Decides whether fallback `SPI_SETWORKAREA` must unregister the AppBar slot first.
///
/// Only release the slot when registration failed OR when the live work area is genuinely
/// over-reserved (conflicting bar). When `registered == true` and Explorer simply hasn't shrunk
/// `rcWork` yet (under-reserved, e.g. `1440` vs `1393`), **keep** the registered slot alive so
/// Explorer stops wiping `rcWork` back to full monitor bounds every ~30s!
pub fn should_release_slot_on_fallback(
    registered: bool,
    live_after_appbar: Option<PhysicalRect>,
    desired_wa: PhysicalRect,
    dock_edge: &str,
) -> bool {
    if !registered {
        return true;
    }
    live_after_appbar.is_some_and(|l| is_work_area_over_reserved(l, desired_wa, dock_edge))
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

    // SAFETY: Waits briefly for restored Explorer taskbar windows, queries their rectangles into
    // stack `RECT`s, and restores monitor work areas via `SPI_SETWORKAREA`.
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
                    if GetWindowRect(h, &mut tr).is_ok() && tr.right > tr.left && tr.bottom > tr.top
                    {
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
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn detects_both_over_and_under_reserved_work_area() {
        let desired_bottom = PhysicalRect::new(0, 0, 2560, 1388); // 52px bottom dock
        let over_reserved = PhysicalRect::new(0, 0, 2560, 1336); // 104px gap bug!
        let under_reserved = PhysicalRect::new(0, 0, 2560, 1440); // 0px reserved
        let exact = PhysicalRect::new(0, 0, 2560, 1388);

        assert!(is_work_area_edge_mismatched(
            over_reserved,
            desired_bottom,
            "Bottom"
        ));
        assert!(is_work_area_edge_mismatched(
            under_reserved,
            desired_bottom,
            "Bottom"
        ));
        assert!(!is_work_area_edge_mismatched(
            exact,
            desired_bottom,
            "Bottom"
        ));

        let desired_left = PhysicalRect::new(58, 0, 2502, 1440);
        let over_left = PhysicalRect::new(116, 0, 2444, 1440);
        assert!(is_work_area_edge_mismatched(
            over_left,
            desired_left,
            "Left"
        ));
        assert!(!is_work_area_edge_mismatched(
            desired_left,
            desired_left,
            "Left"
        ));

        let desired_right = PhysicalRect::new(0, 0, 2502, 1440);
        let over_right = PhysicalRect::new(0, 0, 2444, 1440);
        assert!(is_work_area_edge_mismatched(
            over_right,
            desired_right,
            "Right"
        ));
        assert!(!is_work_area_edge_mismatched(
            desired_right,
            desired_right,
            "Right"
        ));
    }

    #[test]
    fn appbar_recovery_state_roundtrip_preserves_autohide_and_work_areas() {
        let tmp = std::env::temp_dir().join(format!(
            "aurora_appbar_rec_test_{}.json",
            std::process::id()
        ));
        let mut areas = HashMap::new();
        areas.insert(
            r"\\.\DISPLAY1".to_string(),
            RECT {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1392,
            },
        );
        persist_recovery_state_to(&tmp, ABS_AUTOHIDE as i32, &areas);

        let loaded = load_recovery_state_from(&tmp).expect("recovery JSON must load cleanly");
        assert_eq!(loaded.original_state, ABS_AUTOHIDE as i32);
        let r = loaded
            .saved_work_areas
            .get(r"\\.\DISPLAY1")
            .expect("display entry must exist");
        assert_eq!((r.left, r.top, r.right, r.bottom), (0, 0, 2560, 1392));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn finalize_appbar_query_rect_respects_querypos_shift_and_strip_thickness() {
        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        let strip_bottom = PhysicalRect::new(0, 1028, 1920, 52);
        // Simulate ABM_QUERYPOS shifting bottom edge up by 40px due to another bar.
        let queried = RECT {
            left: 0,
            top: 1028,
            right: 1920,
            bottom: 1040,
        };
        let res = finalize_appbar_query_rect(queried, strip_bottom, mon, ABE_BOTTOM);
        assert_eq!(res.bottom, 1040);
        assert_eq!(res.top, 1040 - 52);
        assert_eq!(res.left, 0);
        assert_eq!(res.right, 1920);

        // Left edge shifted right by 30px
        let strip_left = PhysicalRect::new(0, 0, 58, 1080);
        let queried_l = RECT {
            left: 30,
            top: 0,
            right: 58,
            bottom: 1080,
        };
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
        assert!(!should_refit_maximized_window(
            near_wa, mon, wa, std_style, true
        ));
        // Non-zoomed window -> skip
        assert!(!should_refit_maximized_window(
            mon, mon, wa, std_style, false
        ));
        // Borderless fullscreen (WS_POPUP, no WS_CAPTION, no WS_THICKFRAME) with lingering WS_MAXIMIZE -> skip
        assert!(!should_refit_maximized_window(
            mon, mon, wa, WS_POPUP.0, true
        ));
        // Captionless fullscreen covering mon (WS_THICKFRAME only, no WS_CAPTION) -> skip
        assert!(!should_refit_maximized_window(
            mon,
            mon,
            wa,
            WS_THICKFRAME.0,
            true
        ));
    }

    #[test]
    fn reconciler_backs_off_pauses_on_persistent_mismatch_and_resets_safely() {
        let mut rec = WorkAreaReconciler::new(3, 2_500, 10_000);
        let sig = "true|Bottom|100|Standard|command-rail|DISPLAY3";

        // Attempt 1 fails -> backoff 2500ms
        assert_eq!(
            rec.decide(sig, false, 0, false),
            ReconcileDecision::Attempt { attempt_num: 1 }
        );
        rec.record_outcome(false, 0);
        assert_eq!(
            rec.decide(sig, false, 1_000, false),
            ReconcileDecision::BackoffWait {
                remaining_ms: 1_500
            }
        );

        // Attempt 2 temporarily converges, then Explorer reverts -> MUST NOT reset attempts yet!
        assert_eq!(
            rec.decide(sig, false, 2_500, false),
            ReconcileDecision::Attempt { attempt_num: 2 }
        );
        rec.record_outcome(true, 2_500);
        assert_eq!(
            rec.decide(sig, false, 3_000, false),
            ReconcileDecision::BackoffWait {
                remaining_ms: 4_500
            }
        );

        // Attempt 3 fails -> circuit breaker pauses!
        assert_eq!(
            rec.decide(sig, false, 7_500, false),
            ReconcileDecision::Attempt { attempt_num: 3 }
        );
        rec.record_outcome(false, 7_500);
        assert_eq!(
            rec.decide(sig, false, 99_999, false),
            ReconcileDecision::PausedAfterMaxAttempts
        );

        // Topology/signature change clears pause cleanly
        let sig2 = "true|Bottom|100|Standard|command-rail|DISPLAY3;DISPLAY1";
        assert_eq!(
            rec.decide(sig2, false, 100_000, false),
            ReconcileDecision::Attempt { attempt_num: 1 }
        );
        rec.record_outcome(true, 100_000);
        assert_eq!(
            rec.decide(sig2, true, 101_000, false),
            ReconcileDecision::SkipNoop
        );
        assert_eq!(rec.attempts(), 1);
        // After 10s continuous health, attempts reset to 0
        assert_eq!(
            rec.decide(sig2, true, 111_000, false),
            ReconcileDecision::SkipNoop
        );
        assert_eq!(rec.attempts(), 0);
    }

    #[test]
    fn refit_live_work_area_guard_rejects_transient_full_double_reserved_and_missing_targets() {
        let desired = PhysicalRect::new(0, 0, 2560, 1384);
        let transient_full = PhysicalRect::new(0, 0, 2560, 1440);
        let double_reserved = PhysicalRect::new(0, 0, 2560, 1336);
        let close_enough = PhysicalRect::new(0, 0, 2560, 1386);

        assert!(should_apply_refit_for_live_work_area(
            desired,
            Some(desired),
            "Bottom"
        ));
        assert!(should_apply_refit_for_live_work_area(
            close_enough,
            Some(desired),
            "Bottom"
        ));
        assert!(!should_apply_refit_for_live_work_area(
            transient_full,
            Some(desired),
            "Bottom"
        ));
        assert!(!should_apply_refit_for_live_work_area(
            double_reserved,
            Some(desired),
            "Bottom"
        ));
        assert!(!should_apply_refit_for_live_work_area(
            desired, None, "Bottom"
        ));
    }

    #[test]
    fn monitor_reservation_health_accepts_converged_spi_fallback_only_when_wa_ok() {
        assert!(is_monitor_reservation_healthy(true, false, true));
        assert!(is_monitor_reservation_healthy(false, true, true));
        assert!(!is_monitor_reservation_healthy(false, false, true));
        assert!(!is_monitor_reservation_healthy(true, false, false));
        assert!(!is_monitor_reservation_healthy(false, true, false));
    }

    #[test]
    fn effective_work_area_is_pixel_flush_on_fullwidth_and_hairline_spaced_when_floating() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        // Tahoe Glass (52 DIP pill + 8 DIP floating margin) at 150% DPI Split3Zone -> 90 + 2 = 92 px
        let wa_tahoe = compute_effective_dock_work_area(
            mon,
            1.5,
            "Bottom",
            100,
            true,
            "Standard",
            "tahoe-glass",
            "Split3Zone",
        );
        assert_eq!(mon.bottom() - wa_tahoe.bottom(), 92);
        let strip_tahoe = compute_effective_appbar_strip_rect(
            mon,
            1.5,
            "Bottom",
            100,
            "Standard",
            "tahoe-glass",
            "Split3Zone",
        );
        assert_eq!(strip_tahoe.height, 92);
        assert_eq!(strip_tahoe.y, wa_tahoe.bottom());

        // FullWidth layout is 100% pixel-flush (0 DIP margin, 0 px dead breathing gap!)
        let wa_tahoe_fw = compute_effective_dock_work_area(
            mon,
            1.5,
            "Bottom",
            100,
            true,
            "Standard",
            "tahoe-glass",
            "FullWidth",
        );
        assert_eq!(mon.bottom() - wa_tahoe_fw.bottom(), 78);

        // Fluent Mica (52 DIP flush bar) at 100% DPI FullWidth -> exact 52 px flush
        let wa_flush = compute_effective_dock_work_area(
            mon,
            1.0,
            "Bottom",
            100,
            true,
            "Standard",
            "fluent-mica",
            "FullWidth",
        );
        assert_eq!(mon.bottom() - wa_flush.bottom(), 52);

        // Relaxed alias matches Cozy across scales & floating-cards (66 DIP + 10 DIP margin + 2 px)
        let wa_relaxed = compute_effective_dock_work_area(
            mon,
            1.0,
            "Bottom",
            100,
            true,
            "Relaxed",
            "floating-cards",
            "Split3Zone",
        );
        let wa_cozy = compute_effective_dock_work_area(
            mon,
            1.0,
            "Bottom",
            100,
            true,
            "Cozy",
            "floating-cards",
            "Split3Zone",
        );
        assert_eq!(wa_relaxed, wa_cozy);
        assert_eq!(mon.bottom() - wa_relaxed.bottom(), 66 + 10 + 2);

        // Left & Right edges use the exact same unified formula (no double-addition!)
        let wa_left_float = compute_effective_dock_work_area(
            mon,
            1.0,
            "Left",
            100,
            true,
            "Standard",
            "tahoe-glass",
            "Unified",
        );
        assert_eq!(wa_left_float.x - mon.x, 52 + 8 + 2);
        let wa_left_fw = compute_effective_dock_work_area(
            mon,
            1.0,
            "Left",
            100,
            true,
            "Standard",
            "tahoe-glass",
            "FullWidth",
        );
        assert_eq!(wa_left_fw.x - mon.x, 52);

        // Zero protrusion guarantee across bar layouts, densities, scales, and DPIs
        for (arch, density, scale_pct, bar_layout) in [
            ("peninsula-tab", "Compact", 111, "FullWidth"),
            ("peninsula-tab", "Compact", 75, "Unified"),
            ("tahoe-glass", "Standard", 100, "Split3Zone"),
            ("tahoe-glass", "Cozy", 135, "FullWidth"),
            ("origami-prism", "Standard", 100, "Split3Zone"),
            ("origami-prism", "Cozy", 125, "Unified"),
            ("linear-studio", "Compact", 75, "FullWidth"),
            ("linear-studio", "Standard", 111, "Unified"),
            ("shelf-pedestal", "Cozy", 115, "Split3Zone"),
            ("floating-cards", "Cozy", 120, "Split3Zone"),
        ] {
            for dpi in [1.0_f64, 1.25, 1.5] {
                let wa = compute_effective_dock_work_area(
                    mon, dpi, "Bottom", scale_pct, true, density, arch, bar_layout,
                );
                let painted_h_dip = dock_painted_thickness_dip(arch, density, scale_pct);
                let margin_dip = if bar_layout == "FullWidth" {
                    0.0
                } else {
                    dock_floating_margin_dip(arch)
                };
                let expected_gap = if bar_layout == "FullWidth" {
                    0
                } else {
                    DOCK_WORK_AREA_BREATHING_PX
                };
                let painted_top_px =
                    mon.bottom() - ((painted_h_dip + margin_dip) * dpi).ceil() as i32;
                assert_eq!(
                    painted_top_px - wa.bottom(),
                    expected_gap,
                    "WorkArea mismatch for arch={arch} density={density} scale={scale_pct}% layout={bar_layout} dpi={dpi}"
                );
            }
        }
    }

    #[test]
    fn edge_aware_refit_ignores_non_dock_shadow_drift_and_caps_attempts_per_work_area() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        let wa_bottom = PhysicalRect::new(0, 0, 2560, 1380);
        let style = WS_CAPTION.0 | WS_THICKFRAME.0;

        // 5px DWM shadow / DPI rounding on Left/Right borders while Bottom is aligned -> NEVER refit!
        let shadow_drift = PhysicalRect::new(-5, 0, 2570, 1380);
        assert!(!should_refit_maximized_window_for_edge(
            shadow_drift,
            mon,
            wa_bottom,
            style,
            true,
            "Chrome_WidgetWin_1",
            "Bottom",
        ));
        // Small 10px benign bottom clearance (<= 20px) -> NEVER refit!
        let benign_short = PhysicalRect::new(0, 0, 2560, 1370);
        assert!(!should_refit_maximized_window_for_edge(
            benign_short,
            mon,
            wa_bottom,
            style,
            true,
            "Chrome_WidgetWin_1",
            "Bottom",
        ));
        // Overlapping Dock by > 4px -> MUST refit!
        let overlapping = PhysicalRect::new(0, 0, 2560, 1386);
        assert!(should_refit_maximized_window_for_edge(
            overlapping,
            mon,
            wa_bottom,
            style,
            true,
            "Chrome_WidgetWin_1",
            "Bottom",
        ));
        // Stuck with an old taller reservation (> 20px gap) -> MUST refit!
        let old_taller = PhysicalRect::new(0, 0, 2560, 1350);
        assert!(should_refit_maximized_window_for_edge(
            old_taller,
            mon,
            wa_bottom,
            style,
            true,
            "Chrome_WidgetWin_1",
            "Bottom",
        ));

        // Left edge dock checks
        let wa_left = PhysicalRect::new(60, 0, 2500, 1440);
        assert!(!should_refit_maximized_window_for_edge(
            PhysicalRect::new(60, 0, 2506, 1446),
            mon,
            wa_left,
            style,
            true,
            "Notepad",
            "Left",
        ));
        assert!(should_refit_maximized_window_for_edge(
            PhysicalRect::new(50, 0, 2510, 1440),
            mon,
            wa_left,
            style,
            true,
            "Notepad",
            "Left",
        ));

        // Right edge dock checks
        let wa_right = PhysicalRect::new(0, 0, 2500, 1440);
        assert!(!should_refit_maximized_window_for_edge(
            PhysicalRect::new(-6, 0, 2506, 1440),
            mon,
            wa_right,
            style,
            true,
            "Notepad",
            "Right",
        ));
        assert!(should_refit_maximized_window_for_edge(
            PhysicalRect::new(0, 0, 2510, 1440),
            mon,
            wa_right,
            style,
            true,
            "Notepad",
            "Right",
        ));

        // Refit cache caps stubborn HWNDs at 2 attempts per work_area and resets on work_area change
        let mut cache = HashMap::new();
        assert!(record_refit_attempt_for_hwnd(&mut cache, 0x1001, wa_bottom));
        assert!(record_refit_attempt_for_hwnd(&mut cache, 0x1001, wa_bottom));
        assert!(!record_refit_attempt_for_hwnd(
            &mut cache, 0x1001, wa_bottom
        ));
        let wa_bottom_new = PhysicalRect::new(0, 0, 2560, 1388);
        assert!(record_refit_attempt_for_hwnd(
            &mut cache,
            0x1001,
            wa_bottom_new
        ));
    }

    #[test]
    fn uwp_and_winui3_maximized_windows_like_whatsapp_are_never_skipped_by_refit() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        let wa = PhysicalRect::new(0, 0, 2560, 1346);
        // Custom-titlebar WinUI3/UWP app lacking WS_CAPTION but zoomed across full monitor
        let custom_winui_style = WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0;
        assert!(should_refit_maximized_window_with_class(
            mon,
            mon,
            wa,
            custom_winui_style,
            true,
            "ApplicationFrameWindow",
        ));
        assert!(should_refit_maximized_window_with_class(
            mon,
            mon,
            wa,
            custom_winui_style,
            true,
            "WinUIDesktopWin32WindowClass",
        ));
        // Already-aligned UWP window is skipped cleanly (no oscillation)
        assert!(!should_refit_maximized_window_with_class(
            wa,
            mon,
            wa,
            custom_winui_style,
            true,
            "ApplicationFrameWindow",
        ));
        // Custom-titlebar Chromium/Electron desktop window (e.g. Antigravity, VS Code) without WS_CAPTION
        assert!(should_refit_maximized_window_with_class(
            mon,
            mon,
            wa,
            custom_winui_style,
            true,
            "Chrome_WidgetWin_1",
        ));
        // Borderless Chromium F11 / popup window without WS_THICKFRAME stays skipped
        assert!(!should_refit_maximized_window_with_class(
            mon,
            mon,
            wa,
            WS_POPUP.0,
            true,
            "Chrome_WidgetWin_1",
        ));
        // Borderless non-UWP fullscreen game stays skipped
        assert!(!should_refit_maximized_window_with_class(
            mon,
            mon,
            wa,
            WS_POPUP.0,
            true,
            "UnrealWindow",
        ));
    }

    #[test]
    fn tahoe_glass_compact_111_fullwidth_reserves_exact_49px_and_catches_3px_drift() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        let prefs = aurora_core::ShellRuntimePreferences {
            shell_architecture: "tahoe-glass".into(),
            dock_density: "Compact".into(),
            dock_scale_percent: 111,
            dock_bar_layout: "FullWidth".into(),
            dock_edge: "Bottom".into(),
            ..Default::default()
        };
        let eff_layout = prefs.effective_dock_bar_layout();
        assert_eq!(eff_layout, "FullWidth");

        // 100% DPI: 44.0 * 1.11 = 48.84 DIP -> ceil(48.84 * 1.0) = 49 px -> rcWork.bottom == 1391 (NOT 1381!)
        let wa_100 = compute_effective_dock_work_area(
            mon,
            1.0,
            prefs.effective_dock_edge(),
            prefs.dock_scale_percent,
            true,
            prefs.effective_dock_density(),
            prefs.effective_shell_architecture(),
            eff_layout,
        );
        assert_eq!(mon.bottom() - wa_100.bottom(), 49);
        assert_eq!(wa_100.bottom(), 1391);
        let strip_100 = compute_effective_appbar_strip_rect(
            mon,
            1.0,
            prefs.effective_dock_edge(),
            prefs.dock_scale_percent,
            prefs.effective_dock_density(),
            prefs.effective_shell_architecture(),
            eff_layout,
        );
        assert_eq!(strip_100, PhysicalRect::new(0, 1391, 2560, 49));

        // 125% DPI: ceil(48.84 * 1.25) = ceil(61.05) = 62 px -> rcWork.bottom == 1378
        let wa_125 = compute_effective_dock_work_area(
            mon,
            1.25,
            "Bottom",
            111,
            true,
            "Compact",
            "tahoe-glass",
            eff_layout,
        );
        assert_eq!(mon.bottom() - wa_125.bottom(), 62);
        assert_eq!(wa_125.bottom(), 1378);

        // 150% DPI: ceil(48.84 * 1.5) = ceil(73.26) = 74 px -> rcWork.bottom == 1366
        let wa_150 = compute_effective_dock_work_area(
            mon,
            1.5,
            "Bottom",
            111,
            true,
            "Compact",
            "tahoe-glass",
            eff_layout,
        );
        assert_eq!(mon.bottom() - wa_150.bottom(), 74);
        assert_eq!(wa_150.bottom(), 1366);

        // Contrast with Unified/Centered floating reservation (59 px -> 1381) so regression is impossible
        let wa_unified = compute_effective_dock_work_area(
            mon,
            1.0,
            "Bottom",
            111,
            true,
            "Compact",
            "tahoe-glass",
            "Unified",
        );
        assert_eq!(wa_unified.bottom(), 1381);

        // Mismatch detector catches even > 2 px drift on FullWidth (so ABM_SETPOS drift triggers exact fallback)
        assert!(is_work_area_edge_mismatched(
            PhysicalRect::new(0, 0, 2560, 1388),
            wa_100,
            "Bottom"
        ));
        assert!(is_work_area_edge_mismatched(
            PhysicalRect::new(0, 0, 2560, 1394),
            wa_100,
            "Bottom"
        ));
        assert!(!is_work_area_edge_mismatched(
            PhysicalRect::new(0, 0, 2560, 1389),
            wa_100,
            "Bottom"
        ));
    }

    #[test]
    fn hide_recovery_snapshot_preserves_existing_pre_aurora_state_across_crashes() {
        let mut saved = HashMap::new();
        saved.insert(
            r"\\.\DISPLAY1".to_string(),
            SavedRectSerde {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1392,
            },
        );
        let existing = AppBarRecoveryState {
            original_state: 0,
            saved_work_areas: saved,
        };
        let empty_live: HashMap<String, RECT> = HashMap::new();

        // After an unclean exit where Explorer stays in ABS_AUTOHIDE with empty live work areas,
        // the pre-Aurora snapshot must be preserved verbatim.
        let (st, areas) =
            resolve_initial_recovery_snapshot(Some(&existing), ABS_AUTOHIDE as i32, &empty_live);
        assert_eq!(st, 0);
        let r = areas
            .get(r"\\.\DISPLAY1")
            .expect("DISPLAY1 work area must be preserved");
        assert_eq!((r.left, r.top, r.right, r.bottom), (0, 0, 2560, 1392));

        // When no prior recovery file exists, capture the live OS state and work areas.
        let mut live_areas = HashMap::new();
        live_areas.insert(
            r"\\.\DISPLAY1".to_string(),
            RECT {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1392,
            },
        );
        let (st_fresh, areas_fresh) =
            resolve_initial_recovery_snapshot(None, ABS_AUTOHIDE as i32, &live_areas);
        assert_eq!(st_fresh, ABS_AUTOHIDE as i32);
        let rf = areas_fresh
            .get(r"\\.\DISPLAY1")
            .expect("live DISPLAY1 work area must be captured");
        assert_eq!((rf.left, rf.top, rf.right, rf.bottom), (0, 0, 2560, 1392));

        // Existing entry with empty saved_work_areas keeps original_state while falling back to live areas.
        let existing_empty_areas = AppBarRecoveryState {
            original_state: 0,
            saved_work_areas: HashMap::new(),
        };
        let (st_fb, areas_fb) = resolve_initial_recovery_snapshot(
            Some(&existing_empty_areas),
            ABS_AUTOHIDE as i32,
            &live_areas,
        );
        assert_eq!(st_fb, 0);
        assert_eq!(areas_fb.len(), 1);
    }

    #[test]
    fn autohide_settle_predicate_detects_full_and_expanded_work_areas() {
        let full = PhysicalRect::new(0, 0, 2560, 1440);
        let pre_wa = PhysicalRect::new(0, 0, 2560, 1392);
        let expanded_with_top_bar = PhysicalRect::new(0, 24, 2560, 1416); // area grew from 3563520 -> 3624960
        let mut prev = HashMap::new();
        prev.insert(
            r"\\.\DISPLAY1".to_string(),
            RECT {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 1392,
            },
        );

        assert!(autohide_transition_settled(&[], &prev));
        assert!(autohide_transition_settled(
            &[(r"\\.\DISPLAY1".into(), full, full)],
            &prev
        ));
        assert!(!autohide_transition_settled(
            &[(r"\\.\DISPLAY1".into(), full, pre_wa)],
            &prev
        ));
        assert!(autohide_transition_settled(
            &[(r"\\.\DISPLAY1".into(), full, expanded_with_top_bar)],
            &prev
        ));
    }

    #[test]
    fn fallback_slot_policy_keeps_registered_under_reserved_slot_and_releases_conflicts() {
        let desired = PhysicalRect::new(0, 0, 2560, 1393);
        let under_reserved = PhysicalRect::new(0, 0, 2560, 1440);
        let over_reserved = PhysicalRect::new(0, 0, 2560, 1345);

        assert!(!is_work_area_over_reserved(
            under_reserved,
            desired,
            "Bottom"
        ));
        assert!(is_work_area_over_reserved(over_reserved, desired, "Bottom"));
        assert!(!is_work_area_over_reserved(desired, desired, "Bottom"));

        // Registration failed -> release
        assert!(should_release_slot_on_fallback(
            false,
            Some(under_reserved),
            desired,
            "Bottom"
        ));
        // Over-reserved conflict -> release
        assert!(should_release_slot_on_fallback(
            true,
            Some(over_reserved),
            desired,
            "Bottom"
        ));
        // Registered but Explorer simply hasn't shrunk rcWork yet -> KEEP slot alive!
        assert!(!should_release_slot_on_fallback(
            true,
            Some(under_reserved),
            desired,
            "Bottom"
        ));
        assert!(!should_release_slot_on_fallback(
            true, None, desired, "Bottom"
        ));

        // Left & Right edge checks
        let desired_left = PhysicalRect::new(56, 0, 2504, 1440);
        assert!(is_work_area_over_reserved(
            PhysicalRect::new(104, 0, 2456, 1440),
            desired_left,
            "Left"
        ));
        assert!(!is_work_area_over_reserved(
            PhysicalRect::new(0, 0, 2560, 1440),
            desired_left,
            "Left"
        ));
        let desired_right = PhysicalRect::new(0, 0, 2504, 1440);
        assert!(is_work_area_over_reserved(
            PhysicalRect::new(0, 0, 2456, 1440),
            desired_right,
            "Right"
        ));
        assert!(!is_work_area_over_reserved(
            PhysicalRect::new(0, 0, 2560, 1440),
            desired_right,
            "Right"
        ));
    }
}
