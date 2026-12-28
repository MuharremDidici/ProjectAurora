use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::Graphics::Gdi::{
    EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS,
    MONITORINFOEXW, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

const DEFAULT_REFRESH_HZ: u32 = 60;
const ECO_MAX_HZ: u32 = 60;
const MIN_REFRESH_HZ: u32 = 30;
const MAX_REFRESH_HZ: u32 = 360;

/// Queries Windows OS reduced-motion setting (`SPI_GETCLIENTAREAANIMATION == 0`).
pub fn query_os_reduced_motion() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: `SystemParametersInfoW` writes a 4-byte BOOL into `enabled` when queried with
    // `SPI_GETCLIENTAREAANIMATION`; pointer and size match the Win32 ABI contract.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && enabled == 0
}

/// Queries the active display refresh rate (`60 / 120 / 144 / 240 Hz`, etc.) for `hwnd`
/// (or the primary desktop compositor when `hwnd` is `None`). Never panics; falls back to 60 Hz.
pub fn query_monitor_refresh_hz(hwnd: Option<HWND>) -> u32 {
    if let Some(h) = hwnd {
        if let Some(hz) = query_display_settings_for_hwnd(h) {
            return hz;
        }
    }
    if let Some(hz) = query_dwm_refresh_hz() {
        return hz;
    }
    if let Some(hz) = query_primary_display_hz() {
        return hz;
    }
    DEFAULT_REFRESH_HZ
}

fn query_display_settings_for_hwnd(hwnd: HWND) -> Option<u32> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `MonitorFromWindow` accepts any valid HWND and returns an HMONITOR handle without
    // transferring ownership.
    let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY) };
    if hmon.is_invalid() {
        return None;
    }
    // SAFETY: `info.monitorInfo` is the first field of `MONITORINFOEXW` (`#[repr(C)]`) and
    // `cbSize` equals `size_of::<MONITORINFOEXW>()`, as required by `GetMonitorInfoW`.
    let got_info = unsafe { GetMonitorInfoW(hmon, &mut info.monitorInfo) };
    if !got_info.as_bool() {
        return None;
    }

    let mut devmode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: `info.szDevice` is a NUL-terminated UTF-16 device name populated by `GetMonitorInfoW`;
    // `devmode.dmSize` is set to `size_of::<DEVMODEW>()`.
    let ok = unsafe {
        EnumDisplaySettingsW(
            PCWSTR(info.szDevice.as_ptr()),
            ENUM_CURRENT_SETTINGS,
            &mut devmode,
        )
    };
    if ok.as_bool() && devmode.dmDisplayFrequency >= MIN_REFRESH_HZ {
        Some(
            devmode
                .dmDisplayFrequency
                .clamp(MIN_REFRESH_HZ, MAX_REFRESH_HZ),
        )
    } else {
        None
    }
}

fn query_dwm_refresh_hz() -> Option<u32> {
    let mut timing = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `DwmGetCompositionTimingInfo` requires `hwnd = NULL` on Windows 8+ and
    // `timing.cbSize == size_of::<DWM_TIMING_INFO>()`.
    let ok = unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut timing) };
    if ok.is_err() {
        return None;
    }
    let num = timing.rateRefresh.uiNumerator;
    let den = timing.rateRefresh.uiDenominator;
    if num > 0 && den > 0 {
        let hz = (num as f64 / den as f64).round() as u32;
        if (MIN_REFRESH_HZ..=MAX_REFRESH_HZ).contains(&hz) {
            return Some(hz);
        }
    }
    None
}

fn query_primary_display_hz() -> Option<u32> {
    let mut devmode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: Passing `None` queries the primary display device; `devmode.dmSize` matches ABI.
    let ok = unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut devmode) };
    if ok.as_bool() && devmode.dmDisplayFrequency >= MIN_REFRESH_HZ {
        Some(
            devmode
                .dmDisplayFrequency
                .clamp(MIN_REFRESH_HZ, MAX_REFRESH_HZ),
        )
    } else {
        None
    }
}

/// Rest-only physical pixel snapping (`DESIGN_SYSTEM.md` §6.2):
/// - While `velocity != 0.0`, keeps sub-pixel coordinates to avoid 1 px tail stair-stepping.
/// - Once settled (`velocity == 0.0`), snaps cleanly to physical device pixels.
pub fn snap_if_rest(value_dip: f32, velocity: f32, dpi_scale: f32) -> f32 {
    if velocity != 0.0 {
        return value_dip;
    }
    let scale = dpi_scale.max(0.5);
    (value_dip * scale).round() / scale
}

/// VBlank-paced refresh-rate adaptive frame scheduler with a strict zero-idle-frame guarantee.
/// Parks immediately to `None` wait timeout (infinite kernel wait / 0 idle frames) the instant
/// all active springs settle (`vel == 0.0`) and no dirty frame is pending.
#[derive(Debug, Clone)]
pub struct FrameScheduler {
    native_hz: u32,
    eco_mode: bool,
    reduced_motion: bool,
    active_springs: u32,
    theme_crossfade_active: bool,
    live_visualizer_active: bool,
    dirty_pending: bool,
    last_frame_at: Option<Instant>,
    presented_frames: u64,
}

impl Default for FrameScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameScheduler {
    pub fn new() -> Self {
        Self {
            native_hz: query_monitor_refresh_hz(None),
            eco_mode: false,
            reduced_motion: query_os_reduced_motion(),
            active_springs: 0,
            theme_crossfade_active: false,
            live_visualizer_active: false,
            dirty_pending: false,
            last_frame_at: None,
            presented_frames: 0,
        }
    }

    pub fn with_hz(native_hz: u32) -> Self {
        Self {
            native_hz: native_hz.clamp(MIN_REFRESH_HZ, MAX_REFRESH_HZ),
            eco_mode: false,
            reduced_motion: false,
            active_springs: 0,
            theme_crossfade_active: false,
            live_visualizer_active: false,
            dirty_pending: false,
            last_frame_at: None,
            presented_frames: 0,
        }
    }

    pub fn refresh_from_monitor(&mut self, hwnd: Option<HWND>) -> u32 {
        self.native_hz = query_monitor_refresh_hz(hwnd);
        self.effective_hz()
    }

    pub fn native_hz(&self) -> u32 {
        self.native_hz
    }

    pub fn set_native_hz(&mut self, hz: u32) {
        self.native_hz = hz.clamp(MIN_REFRESH_HZ, MAX_REFRESH_HZ);
    }

    pub fn set_eco_mode(&mut self, eco: bool) {
        self.eco_mode = eco;
    }

    pub fn eco_mode(&self) -> bool {
        self.eco_mode
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Effective cadence in Hz (`60 / 120 / 144 / 240 Hz`), capped at `60 Hz` in Eco Mode.
    pub fn effective_hz(&self) -> u32 {
        if self.eco_mode {
            self.native_hz.min(ECO_MAX_HZ)
        } else {
            self.native_hz
        }
    }

    pub fn frame_interval(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.effective_hz().max(1) as f64)
    }

    pub fn set_active_springs(&mut self, count: u32) {
        self.active_springs = count;
    }

    /// Updates active spring count directly from spring velocities; parks immediately when every
    /// velocity reaches `0.0`.
    pub fn update_from_spring_velocities(&mut self, velocities: &[f32]) {
        self.active_springs = velocities.iter().filter(|&&v| v != 0.0).count() as u32;
    }

    pub fn set_theme_crossfade_active(&mut self, active: bool) {
        self.theme_crossfade_active = active;
    }

    pub fn set_live_visualizer_active(&mut self, active: bool) {
        self.live_visualizer_active = active;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty_pending = true;
    }

    pub fn is_animating(&self) -> bool {
        !self.reduced_motion
            && (self.active_springs > 0
                || self.theme_crossfade_active
                || self.live_visualizer_active)
    }

    /// Returns `false` when parked (0 idle frames, 0% idle GPU/CPU).
    pub fn needs_frame(&self) -> bool {
        self.dirty_pending || self.is_animating()
    }

    /// Returns `None` when completely idle (caller should sleep with `INFINITE`), or `Some(ms)`
    /// until the next VBlank-paced frame.
    pub fn next_wait_timeout_ms(&self, now: Instant) -> Option<u32> {
        if !self.needs_frame() {
            return None;
        }
        if self.dirty_pending && !self.is_animating() {
            return Some(0);
        }
        let interval = self.frame_interval();
        match self.last_frame_at {
            None => Some(0),
            Some(prev) => {
                let elapsed = now.saturating_duration_since(prev);
                if elapsed >= interval {
                    Some(0)
                } else {
                    let rem = interval.saturating_sub(elapsed);
                    Some((rem.as_millis() as u32).max(1))
                }
            }
        }
    }

    /// Records a presented frame and clears one-shot dirty state.
    pub fn record_frame_presented(&mut self, now: Instant) {
        self.dirty_pending = false;
        self.last_frame_at = Some(now);
        self.presented_frames = self.presented_frames.saturating_add(1);
    }

    pub fn presented_frames(&self) -> u64 {
        self.presented_frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eco_mode_caps_high_refresh_monitors_to_60hz() {
        let mut sched = FrameScheduler::with_hz(240);
        assert_eq!(sched.effective_hz(), 240);
        assert!(sched.frame_interval() <= Duration::from_micros(4200));

        sched.set_eco_mode(true);
        assert_eq!(sched.effective_hz(), 60);
        assert!(sched.frame_interval() >= Duration::from_millis(16));

        sched.set_native_hz(144);
        assert_eq!(sched.effective_hz(), 60);
        sched.set_eco_mode(false);
        assert_eq!(sched.effective_hz(), 144);
    }

    #[test]
    fn scheduler_parks_immediately_to_zero_idle_frames_when_springs_settle() {
        let mut sched = FrameScheduler::with_hz(120);
        let t0 = Instant::now();
        assert!(!sched.needs_frame());
        assert_eq!(sched.next_wait_timeout_ms(t0), None);

        sched.update_from_spring_velocities(&[12.4, 0.0, -3.2]);
        assert!(sched.needs_frame());
        assert_eq!(sched.next_wait_timeout_ms(t0), Some(0));

        sched.record_frame_presented(t0);
        assert_eq!(sched.presented_frames(), 1);
        let wait_ms = sched.next_wait_timeout_ms(t0);
        assert!(matches!(wait_ms, Some(1..=10)));

        // The instant every spring reaches velocity == 0.0, park completely!
        sched.update_from_spring_velocities(&[0.0, 0.0, 0.0]);
        assert!(!sched.needs_frame());
        assert_eq!(sched.next_wait_timeout_ms(t0), None);
    }

    #[test]
    fn reduced_motion_suppresses_animation_ticks_but_allows_dirty_paint() {
        let mut sched = FrameScheduler::with_hz(144);
        sched.set_active_springs(3);
        sched.set_reduced_motion(true);
        assert!(!sched.is_animating());
        assert!(!sched.needs_frame());

        sched.mark_dirty();
        assert!(sched.needs_frame());
        assert_eq!(sched.next_wait_timeout_ms(Instant::now()), Some(0));
        sched.record_frame_presented(Instant::now());
        assert!(!sched.needs_frame());
    }

    #[test]
    fn snap_if_rest_preserves_subpixel_motion_and_snaps_at_rest() {
        // Moving -> exact subpixel float preserved
        assert_eq!(snap_if_rest(12.37, 5.2, 1.5), 12.37);
        // At rest (150% DPI -> 1/1.5 = 0.6667 DIP grid): 12.37 * 1.5 = 18.555 -> 19 / 1.5 = 12.6667
        let snapped = snap_if_rest(12.37, 0.0, 1.5);
        assert!((snapped - (19.0 / 1.5)).abs() < 1e-4);
        assert_eq!(snap_if_rest(12.37, 0.0, 1.0), 12.0);
    }
}
