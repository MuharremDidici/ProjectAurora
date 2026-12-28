use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::{atomic_write_bytes, aurora_data_dir, read_json_or_rotate, storage_logger};

/// Canonical filename persisted under `%LOCALAPPDATA%\ProjectAurora\data\`.
pub const GLASS_GUARD_FILE_NAME: &str = "glass_guard.json";

/// Stabilization window (in seconds) required before a live WinRT Composition
/// backdrop trial graduates to `Verified`.
pub const GLASS_TRIAL_WINDOW_SECS: u64 = 20;

/// Stabilization window in milliseconds.
pub const GLASS_TRIAL_WINDOW_MS: i64 = (GLASS_TRIAL_WINDOW_SECS as i64) * 1_000;

/// Number of `DXGI_ERROR_DEVICE_REMOVED` / `DXGI_ERROR_DEVICE_RESET` events
/// tolerated outside an active trial before automatically downgrading to opaque fallback.
pub const MAX_DEVICE_LOSS_BEFORE_FALLBACK: u32 = 2;

/// Lifecycle state persisted atomically in `glass_guard.json`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GlassGuardStatus {
    /// No verified live-glass session recorded yet; eligible to start a 20 s trial.
    #[default]
    Untested,
    /// A 20 s live-glass verification trial is currently in flight.
    /// Finding this state on startup means the previous process terminated uncleanly during trial.
    TrialActive,
    /// Live WinRT backdrop glass survived the full stabilization window with stable `dwm.exe`.
    Verified,
    /// Automatically downgraded to opaque `Porcelain Matte` / `OLED Ink` fallback.
    OpaqueFallback,
}

/// Specific cause recorded when live backdrop glass is downgraded to opaque fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GlassFallbackReason {
    /// A prior process exited abnormally before graduating from `TrialActive`.
    UncleanCrashDuringTrial,
    /// `dwm.exe` restarted (PID changed) while live glass was under trial or active.
    DwmRestarted,
    /// `dwm.exe` was no longer observable during an active trial.
    DwmUnavailable,
    /// GPU adapter reported `DXGI_ERROR_DEVICE_REMOVED` / `DXGI_ERROR_DEVICE_RESET`.
    RepeatedDeviceLoss,
    /// Runtime environment cannot or should not host live blur (RDP, WARP, High Contrast, Eco, transparency off).
    EnvironmentUnsupported,
    /// Explicitly forced to opaque fallback by caller or user diagnostics.
    ManualOverride,
}

/// Ephemeral runtime environment flags that gate live backdrop blur without
/// permanently poisoning a `Verified` persisted state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlassEnvironmentCheck {
    pub is_rdp_session: bool,
    pub is_warp_adapter: bool,
    pub high_contrast_enabled: bool,
    pub transparency_disabled: bool,
    pub eco_mode_active: bool,
}

impl GlassEnvironmentCheck {
    /// Returns `true` only when every runtime condition permits live hardware backdrop blur.
    pub fn allows_live_glass(&self) -> bool {
        !self.is_rdp_session
            && !self.is_warp_adapter
            && !self.high_contrast_enabled
            && !self.transparency_disabled
            && !self.eco_mode_active
    }
}

/// Result returned by `GlassCrashGuard` directing the renderer whether to attach
/// WinRT Composition backdrop blur or fall back to crisp opaque materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassDecision {
    /// Safe to enable live WinRT `HostBackdropBrush` compositing.
    AllowLiveGlass {
        /// `true` while inside the 20 s stabilization trial window.
        in_trial: bool,
    },
    /// Must render opaque `Porcelain Matte` / `OLED Ink` / `ForcedHighContrast` fallback.
    UseOpaqueFallback { reason: GlassFallbackReason },
}

impl GlassDecision {
    pub fn allows_live_glass(&self) -> bool {
        matches!(self, Self::AllowLiveGlass { .. })
    }
}

/// On-disk atomic schema for `glass_guard.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassGuardState {
    #[serde(default)]
    pub status: GlassGuardStatus,
    #[serde(default)]
    pub fallback_reason: Option<GlassFallbackReason>,
    #[serde(default)]
    pub trial_started_at_ms: Option<i64>,
    #[serde(default)]
    pub trial_dwm_pid: Option<u32>,
    #[serde(default)]
    pub verified_at_ms: Option<i64>,
    #[serde(default)]
    pub verified_dwm_pid: Option<u32>,
    #[serde(default)]
    pub device_loss_count: u32,
    #[serde(default)]
    pub unclean_trial_count: u32,
    #[serde(default)]
    pub last_updated_utc: String,
}

/// Crash-loop and compositor-restart protection for WinRT `HostBackdropBrush` optical glass.
///
/// Persists trial markers atomically to `%LOCALAPPDATA%\ProjectAurora\data\glass_guard.json`
/// (or an injected path for deterministic tests), enforces a 20-second verification window
/// while tracking `dwm.exe`'s PID, and downgrades automatically to opaque fallback if the
/// host crashes or DWM restarts during verification.
pub struct GlassCrashGuard {
    path: PathBuf,
    verification_window_ms: i64,
}

impl GlassCrashGuard {
    /// Creates a guard storing `glass_guard.json` inside `custom_dir` (or `%LOCALAPPDATA%\ProjectAurora\data\`).
    pub fn new(custom_dir: Option<PathBuf>) -> Self {
        let dir = custom_dir.unwrap_or_else(aurora_data_dir);
        Self {
            path: dir.join(GLASS_GUARD_FILE_NAME),
            verification_window_ms: GLASS_TRIAL_WINDOW_MS,
        }
    }

    /// Creates a guard backed by an exact injectable file path (ideal for deterministic tests).
    pub fn with_path(path: PathBuf) -> Self {
        Self {
            path,
            verification_window_ms: GLASS_TRIAL_WINDOW_MS,
        }
    }

    /// Overrides the stabilization window duration in seconds (minimum 1 second).
    pub fn with_verification_window_secs(mut self, secs: u64) -> Self {
        let clamped_secs = secs.max(1);
        let millis = i64::try_from(clamped_secs)
            .unwrap_or(i64::MAX / 1_000)
            .saturating_mul(1_000);
        self.verification_window_ms = millis;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn verification_window_ms(&self) -> i64 {
        self.verification_window_ms
    }

    /// Loads the persisted state safely, rotating corrupt JSON files automatically.
    pub fn load_state(&self) -> GlassGuardState {
        read_json_or_rotate(&self.path, "glass_guard")
    }

    /// Evaluates startup eligibility and writes an atomic `TrialActive` marker before
    /// the renderer attaches any live `HostBackdropBrush` effect graph.
    pub fn begin_startup_trial(
        &self,
        dwm_pid: Option<u32>,
        env: GlassEnvironmentCheck,
        now_ms: i64,
    ) -> GlassDecision {
        let mut state = self.load_state();

        // 1. Detect unclean crash/termination from an unfinished prior trial first.
        if state.status == GlassGuardStatus::TrialActive {
            state.unclean_trial_count = state.unclean_trial_count.saturating_add(1);
            state.status = GlassGuardStatus::OpaqueFallback;
            state.fallback_reason = Some(GlassFallbackReason::UncleanCrashDuringTrial);
            state.trial_started_at_ms = None;
            state.trial_dwm_pid = None;
            self.persist_state(&mut state);
            storage_logger().warn(
                "glass_guard",
                "GLASS_UNCLEAN_TRIAL_DOWNGRADE",
                "Previous boot ended during live-glass trial; downgrading to opaque fallback.",
            );
            return GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::UncleanCrashDuringTrial,
            };
        }

        // 2. Stay in opaque fallback if previously downgraded until explicitly reset.
        if state.status == GlassGuardStatus::OpaqueFallback {
            let reason = state
                .fallback_reason
                .unwrap_or(GlassFallbackReason::UncleanCrashDuringTrial);
            return GlassDecision::UseOpaqueFallback { reason };
        }

        // 3. Respect transient environment constraints without poisoning persisted Verified status.
        if !env.allows_live_glass() {
            return GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::EnvironmentUnsupported,
            };
        }

        // 4. Same Windows session (identical live `dwm.exe` PID) and already verified -> fast path.
        if state.status == GlassGuardStatus::Verified
            && dwm_pid.is_some()
            && state.verified_dwm_pid == dwm_pid
        {
            return GlassDecision::AllowLiveGlass { in_trial: false };
        }

        // 5. Enter a fresh 20-second verification trial (first boot or new DWM session after reboot/driver update).
        state.status = GlassGuardStatus::TrialActive;
        state.fallback_reason = None;
        state.trial_started_at_ms = Some(now_ms);
        state.trial_dwm_pid = dwm_pid;
        self.persist_state(&mut state);
        GlassDecision::AllowLiveGlass { in_trial: true }
    }

    /// Convenience wrapper using the live `dwm.exe` PID and current UTC clock.
    pub fn begin_startup_trial_now(&self, env: GlassEnvironmentCheck) -> GlassDecision {
        self.begin_startup_trial(query_current_dwm_pid(), env, Utc::now().timestamp_millis())
    }

    /// Checks whether an active trial has survived the 20-second stabilization window
    /// with an unchanged `dwm.exe` PID, graduating cleanly or downgrading on DWM restart.
    pub fn poll_trial(&self, current_dwm_pid: Option<u32>, now_ms: i64) -> GlassDecision {
        let mut state = self.load_state();

        match state.status {
            GlassGuardStatus::OpaqueFallback => GlassDecision::UseOpaqueFallback {
                reason: state
                    .fallback_reason
                    .unwrap_or(GlassFallbackReason::UncleanCrashDuringTrial),
            },
            GlassGuardStatus::Untested => GlassDecision::AllowLiveGlass { in_trial: false },
            GlassGuardStatus::Verified => {
                if let (Some(verified_pid), Some(cur_pid)) =
                    (state.verified_dwm_pid, current_dwm_pid)
                {
                    if verified_pid != cur_pid {
                        return self.downgrade(
                            &mut state,
                            GlassFallbackReason::DwmRestarted,
                            "GLASS_DWM_RESTART_VERIFIED",
                            "dwm.exe PID changed while live glass was active; switching to opaque fallback.",
                        );
                    }
                }
                GlassDecision::AllowLiveGlass { in_trial: false }
            }
            GlassGuardStatus::TrialActive => {
                if let Some(start_pid) = state.trial_dwm_pid {
                    match current_dwm_pid {
                        Some(cur_pid) if cur_pid != start_pid => {
                            return self.downgrade(
                                &mut state,
                                GlassFallbackReason::DwmRestarted,
                                "GLASS_DWM_RESTART_TRIAL",
                                "dwm.exe restarted during 20s live-glass trial; downgrading to opaque fallback.",
                            );
                        }
                        None => {
                            return self.downgrade(
                                &mut state,
                                GlassFallbackReason::DwmUnavailable,
                                "GLASS_DWM_MISSING_TRIAL",
                                "dwm.exe unavailable during 20s live-glass trial; downgrading to opaque fallback.",
                            );
                        }
                        Some(_) => {}
                    }
                }

                let started_ms = state.trial_started_at_ms.unwrap_or(now_ms);
                let elapsed_ms = now_ms.saturating_sub(started_ms);
                if elapsed_ms >= self.verification_window_ms {
                    state.status = GlassGuardStatus::Verified;
                    state.fallback_reason = None;
                    state.verified_at_ms = Some(now_ms);
                    state.verified_dwm_pid = current_dwm_pid.or(state.trial_dwm_pid);
                    state.trial_started_at_ms = None;
                    state.trial_dwm_pid = None;
                    state.device_loss_count = 0;
                    self.persist_state(&mut state);
                    storage_logger().info(
                        "glass_guard",
                        "GLASS_TRIAL_GRADUATED",
                        "Live WinRT backdrop glass survived stabilization window and graduated.",
                    );
                    GlassDecision::AllowLiveGlass { in_trial: false }
                } else {
                    GlassDecision::AllowLiveGlass { in_trial: true }
                }
            }
        }
    }

    /// Convenience wrapper polling with the live `dwm.exe` PID and current UTC clock.
    pub fn poll_trial_now(&self) -> GlassDecision {
        self.poll_trial(query_current_dwm_pid(), Utc::now().timestamp_millis())
    }

    /// Records a GPU device loss (`DXGI_ERROR_DEVICE_REMOVED` / `DXGI_ERROR_DEVICE_RESET`).
    /// Any device loss during an active trial or repeated losses post-graduation downgrade to opaque fallback.
    pub fn record_device_loss(&self) -> GlassDecision {
        let mut state = self.load_state();
        if state.status == GlassGuardStatus::OpaqueFallback {
            return GlassDecision::UseOpaqueFallback {
                reason: state
                    .fallback_reason
                    .unwrap_or(GlassFallbackReason::RepeatedDeviceLoss),
            };
        }

        state.device_loss_count = state.device_loss_count.saturating_add(1);
        let during_trial = state.status == GlassGuardStatus::TrialActive;
        if during_trial || state.device_loss_count >= MAX_DEVICE_LOSS_BEFORE_FALLBACK {
            self.downgrade(
                &mut state,
                GlassFallbackReason::RepeatedDeviceLoss,
                "GLASS_DEVICE_LOSS_DOWNGRADE",
                "GPU device reset/removal triggered live-glass opaque fallback.",
            )
        } else {
            self.persist_state(&mut state);
            GlassDecision::AllowLiveGlass { in_trial: false }
        }
    }

    /// Clears an in-flight `TrialActive` marker on a deliberate clean exit so the next
    /// startup does not misclassify an early user shutdown as a compositor crash.
    pub fn mark_clean_shutdown(&self) {
        let mut state = self.load_state();
        if state.status == GlassGuardStatus::TrialActive {
            state.status = GlassGuardStatus::Untested;
            state.trial_started_at_ms = None;
            state.trial_dwm_pid = None;
            self.persist_state(&mut state);
        }
    }

    /// Forces opaque fallback explicitly (e.g., diagnostics or user preference).
    pub fn force_opaque_fallback(&self, reason: GlassFallbackReason) {
        let mut state = self.load_state();
        let _ = self.downgrade(
            &mut state,
            reason,
            "GLASS_FORCED_OPAQUE",
            "Live backdrop glass explicitly switched to opaque fallback.",
        );
    }

    /// Resets an `OpaqueFallback` state back to `Untested` so the next launch can run a fresh 20 s trial.
    pub fn reset_fallback(&self) {
        let mut state = self.load_state();
        state.status = GlassGuardStatus::Untested;
        state.fallback_reason = None;
        state.trial_started_at_ms = None;
        state.trial_dwm_pid = None;
        state.device_loss_count = 0;
        self.persist_state(&mut state);
    }

    fn downgrade(
        &self,
        state: &mut GlassGuardState,
        reason: GlassFallbackReason,
        event_code: &str,
        message: &str,
    ) -> GlassDecision {
        state.status = GlassGuardStatus::OpaqueFallback;
        state.fallback_reason = Some(reason);
        state.trial_started_at_ms = None;
        state.trial_dwm_pid = None;
        self.persist_state(state);
        storage_logger().warn("glass_guard", event_code, message);
        GlassDecision::UseOpaqueFallback { reason }
    }

    fn persist_state(&self, state: &mut GlassGuardState) {
        state.last_updated_utc = Utc::now().to_rfc3339();
        match serde_json::to_vec_pretty(state) {
            Ok(bytes) => {
                if let Err(err) = atomic_write_bytes(&self.path, &bytes) {
                    storage_logger().error(
                        "glass_guard",
                        "GLASS_GUARD_SAVE_FAILED",
                        &format!("Failed to persist glass_guard.json: {err}"),
                    );
                }
            }
            Err(err) => {
                storage_logger().error(
                    "glass_guard",
                    "GLASS_GUARD_SERIALIZE_FAILED",
                    &format!("Failed to serialize glass_guard.json: {err}"),
                );
            }
        }
    }
}

/// Queries the running `dwm.exe` process ID using Win32 Toolhelp32 with deterministic RAII cleanup.
#[cfg(windows)]
pub fn query_current_dwm_pid() -> Option<u32> {
    win32_dwm::query_dwm_pid()
}

#[cfg(not(windows))]
pub fn query_current_dwm_pid() -> Option<u32> {
    None
}

#[cfg(windows)]
mod win32_dwm {
    use std::mem::size_of;

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;
    const MAX_PATH: usize = 260;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; MAX_PATH],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    struct SnapshotGuard(isize);

    impl Drop for SnapshotGuard {
        fn drop(&mut self) {
            if self.0 != 0 && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: `self.0` is a valid Win32 Toolhelp32 snapshot handle owned exclusively
                // by `SnapshotGuard` and closed exactly once on drop.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    pub fn query_dwm_pid() -> Option<u32> {
        // SAFETY: `CreateToolhelp32Snapshot` takes plain value arguments and returns either
        // a valid snapshot handle or `INVALID_HANDLE_VALUE` (-1).
        let raw_handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if raw_handle == 0 || raw_handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let guard = SnapshotGuard(raw_handle);

        let struct_size = u32::try_from(size_of::<ProcessEntry32W>()).ok()?;
        let mut entry = ProcessEntry32W {
            dw_size: struct_size,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0u16; MAX_PATH],
        };

        // SAFETY: `guard.0` is a valid snapshot handle and `entry` is properly initialized
        // with `dw_size == size_of::<ProcessEntry32W>()`, matching the Win32 `PROCESSENTRY32W` ABI.
        let mut ok = unsafe { Process32FirstW(guard.0, &mut entry) };
        while ok != 0 {
            let nul_pos = entry
                .sz_exe_file
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(entry.sz_exe_file.len());
            let name = String::from_utf16_lossy(&entry.sz_exe_file[..nul_pos]);
            if name.eq_ignore_ascii_case("dwm.exe") && entry.th32_process_id != 0 {
                return Some(entry.th32_process_id);
            }
            // SAFETY: `guard.0` remains valid until `guard` drops; `entry` has valid `dw_size`.
            ok = unsafe { Process32NextW(guard.0, &mut entry) };
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_guard_dir(label: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "aurora_glass_guard_{label}_{}_{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn trial_graduates_cleanly_after_20_second_window() {
        let dir = temp_guard_dir("graduate");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        let start = guard.begin_startup_trial(Some(4200), GlassEnvironmentCheck::default(), 10_000);
        assert_eq!(start, GlassDecision::AllowLiveGlass { in_trial: true });
        assert_eq!(guard.load_state().status, GlassGuardStatus::TrialActive);
        assert_eq!(guard.load_state().trial_dwm_pid, Some(4200));

        // 1 ms short of 20 s remains in trial.
        let mid = guard.poll_trial(Some(4200), 29_999);
        assert_eq!(mid, GlassDecision::AllowLiveGlass { in_trial: true });
        assert_eq!(guard.load_state().status, GlassGuardStatus::TrialActive);

        // Exactly at 20 s graduates cleanly.
        let done = guard.poll_trial(Some(4200), 30_000);
        assert_eq!(done, GlassDecision::AllowLiveGlass { in_trial: false });
        let st = guard.load_state();
        assert_eq!(st.status, GlassGuardStatus::Verified);
        assert_eq!(st.verified_dwm_pid, Some(4200));
        assert_eq!(st.verified_at_ms, Some(30_000));
        assert!(st.trial_started_at_ms.is_none());

        // Same DWM PID restart fast-paths directly to verified without re-trial.
        let restart =
            guard.begin_startup_trial(Some(4200), GlassEnvironmentCheck::default(), 40_000);
        assert_eq!(restart, GlassDecision::AllowLiveGlass { in_trial: false });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unclean_crash_during_trial_downgrades_to_opaque_fallback() {
        let dir = temp_guard_dir("crash");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        let d1 = guard.begin_startup_trial(Some(1010), GlassEnvironmentCheck::default(), 1_000);
        assert_eq!(d1, GlassDecision::AllowLiveGlass { in_trial: true });

        // Simulate crash: process restarts without graduating or clean shutdown.
        let d2 = guard.begin_startup_trial(Some(1010), GlassEnvironmentCheck::default(), 5_000);
        assert_eq!(
            d2,
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::UncleanCrashDuringTrial
            }
        );
        let st = guard.load_state();
        assert_eq!(st.status, GlassGuardStatus::OpaqueFallback);
        assert_eq!(st.unclean_trial_count, 1);

        // Subsequent boots stay downgraded until explicitly reset.
        let d3 = guard.begin_startup_trial(Some(1010), GlassEnvironmentCheck::default(), 90_000);
        assert_eq!(
            d3,
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::UncleanCrashDuringTrial
            }
        );

        // Reset allows a new trial after driver upgrade.
        guard.reset_fallback();
        let d4 = guard.begin_startup_trial(Some(2020), GlassEnvironmentCheck::default(), 100_000);
        assert_eq!(d4, GlassDecision::AllowLiveGlass { in_trial: true });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dwm_pid_change_during_trial_or_verified_downgrades_immediately() {
        let dir = temp_guard_dir("dwm_restart");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        // Case A: dwm.exe restarts 4 s into trial.
        assert_eq!(
            guard.begin_startup_trial(Some(3000), GlassEnvironmentCheck::default(), 1_000),
            GlassDecision::AllowLiveGlass { in_trial: true }
        );
        let decision = guard.poll_trial(Some(3099), 5_000);
        assert_eq!(
            decision,
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::DwmRestarted
            }
        );
        assert_eq!(guard.load_state().status, GlassGuardStatus::OpaqueFallback);

        // Case B: dwm.exe restarts while already Verified.
        guard.reset_fallback();
        assert_eq!(
            guard.begin_startup_trial(Some(5000), GlassEnvironmentCheck::default(), 10_000),
            GlassDecision::AllowLiveGlass { in_trial: true }
        );
        assert_eq!(
            guard.poll_trial(Some(5000), 31_000),
            GlassDecision::AllowLiveGlass { in_trial: false }
        );
        assert_eq!(
            guard.poll_trial(Some(5555), 50_000),
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::DwmRestarted
            }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dwm_disappearing_during_trial_downgrades_safely() {
        let dir = temp_guard_dir("dwm_missing");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        assert_eq!(
            guard.begin_startup_trial(Some(777), GlassEnvironmentCheck::default(), 0),
            GlassDecision::AllowLiveGlass { in_trial: true }
        );
        assert_eq!(
            guard.poll_trial(None, 3_000),
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::DwmUnavailable
            }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_early_shutdown_during_trial_does_not_poison_next_launch() {
        let dir = temp_guard_dir("clean_shutdown");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        assert_eq!(
            guard.begin_startup_trial(Some(800), GlassEnvironmentCheck::default(), 1_000),
            GlassDecision::AllowLiveGlass { in_trial: true }
        );
        guard.mark_clean_shutdown();
        assert_eq!(guard.load_state().status, GlassGuardStatus::Untested);

        // Next launch starts a fresh trial rather than downgrading.
        assert_eq!(
            guard.begin_startup_trial(Some(800), GlassEnvironmentCheck::default(), 20_000),
            GlassDecision::AllowLiveGlass { in_trial: true }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repeated_device_loss_triggers_opaque_fallback() {
        let dir = temp_guard_dir("device_loss");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        // Graduate first.
        guard.begin_startup_trial(Some(900), GlassEnvironmentCheck::default(), 0);
        guard.poll_trial(Some(900), GLASS_TRIAL_WINDOW_MS);
        assert_eq!(guard.load_state().status, GlassGuardStatus::Verified);

        // First device loss after graduation is tolerated (allows recovery).
        assert_eq!(
            guard.record_device_loss(),
            GlassDecision::AllowLiveGlass { in_trial: false }
        );
        // Second device loss triggers opaque fallback.
        assert_eq!(
            guard.record_device_loss(),
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::RepeatedDeviceLoss
            }
        );

        // Device loss during an active trial downgrades immediately.
        guard.reset_fallback();
        guard.begin_startup_trial(Some(900), GlassEnvironmentCheck::default(), 50_000);
        assert_eq!(
            guard.record_device_loss(),
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::RepeatedDeviceLoss
            }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transient_environment_constraints_preserve_verified_state() {
        let dir = temp_guard_dir("env_gate");
        let guard = GlassCrashGuard::new(Some(dir.clone()));

        guard.begin_startup_trial(Some(1234), GlassEnvironmentCheck::default(), 0);
        guard.poll_trial(Some(1234), GLASS_TRIAL_WINDOW_MS);
        assert_eq!(guard.load_state().status, GlassGuardStatus::Verified);

        let rdp = GlassEnvironmentCheck {
            is_rdp_session: true,
            ..GlassEnvironmentCheck::default()
        };
        assert_eq!(
            guard.begin_startup_trial(Some(1234), rdp, 40_000),
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::EnvironmentUnsupported
            }
        );
        // Persisted state remains Verified when user leaves RDP.
        assert_eq!(guard.load_state().status, GlassGuardStatus::Verified);
        assert_eq!(
            guard.begin_startup_trial(Some(1234), GlassEnvironmentCheck::default(), 50_000),
            GlassDecision::AllowLiveGlass { in_trial: false }
        );

        // New Windows boot (different DWM PID) starts a clean re-verification trial.
        assert_eq!(
            guard.begin_startup_trial(Some(9999), GlassEnvironmentCheck::default(), 60_000),
            GlassDecision::AllowLiveGlass { in_trial: true }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_glass_guard_json_rotates_and_recovers_without_panic() {
        let dir = temp_guard_dir("corrupt");
        let path = dir.join(GLASS_GUARD_FILE_NAME);
        assert!(std::fs::write(&path, "{broken glass guard").is_ok());

        let guard = GlassCrashGuard::with_path(path);
        let decision =
            guard.begin_startup_trial(Some(600), GlassEnvironmentCheck::default(), 1_000);
        assert_eq!(decision, GlassDecision::AllowLiveGlass { in_trial: true });

        let has_bak = std::fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with("glass_guard.json.corrupt.") && name.ends_with(".bak")
            });
        assert!(has_bak, "corrupt glass_guard.json must be rotated to .bak");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_current_dwm_pid_does_not_panic() {
        // On interactive Windows desktops this returns Some(pid > 0); in headless sessions None is also valid.
        if let Some(pid) = query_current_dwm_pid() {
            assert!(pid > 0);
        }
    }
}
