//! Adapter bridging `aurora_storage::GlassCrashGuard` (single persistent source of truth for
//! `glass_guard.json`) into `aurora_render::GlassPolicy` for `OpticalGlassHost`.

use std::path::PathBuf;

use aurora_render::{probe_glass_environment, GlassDegradeReason, GlassEnvironment, GlassPolicy};
use aurora_storage::{
    GlassCrashGuard, GlassDecision, GlassEnvironmentCheck, GlassFallbackReason, GlassGuardStatus,
};

/// Persistent WinRT optical glass policy adapting `aurora_storage::GlassCrashGuard` to
/// `aurora_render::GlassPolicy`.
///
/// Enforces the 20-second stabilization trial window, tracks `dwm.exe` PID stability, downgrades
/// cleanly on unclean prior trial crashes or repeated `DXGI_ERROR_DEVICE_REMOVED` resets, and
/// honors transient RDP / WARP / High Contrast / Transparency-Off / Eco-Mode flags without
/// poisoning persisted `Verified` status.
pub struct StorageGlassPolicy {
    guard: GlassCrashGuard,
    env: GlassEnvironment,
    eco_mode: bool,
    last_decision: GlassDecision,
    compositor_unavailable: bool,
}

impl StorageGlassPolicy {
    /// Creates a policy backed by `%LOCALAPPDATA%\ProjectAurora\data\glass_guard.json`
    /// (or `custom_dir` when provided) and probes the live Windows environment.
    pub fn new(custom_dir: Option<PathBuf>, is_warp: bool, eco_mode: bool) -> Self {
        let env = probe_glass_environment(is_warp);
        Self::with_guard_and_env(GlassCrashGuard::new(custom_dir), env, eco_mode)
    }

    /// Creates a policy with an explicit [`GlassCrashGuard`] and [`GlassEnvironment`]
    /// (ideal for deterministic unit tests).
    pub fn with_guard_and_env(
        guard: GlassCrashGuard,
        env: GlassEnvironment,
        eco_mode: bool,
    ) -> Self {
        let initial = if !env.is_live_glass_supported() || eco_mode {
            GlassDecision::UseOpaqueFallback {
                reason: GlassFallbackReason::EnvironmentUnsupported,
            }
        } else {
            match guard.load_state().status {
                GlassGuardStatus::OpaqueFallback => GlassDecision::UseOpaqueFallback {
                    reason: guard
                        .load_state()
                        .fallback_reason
                        .unwrap_or(GlassFallbackReason::UncleanCrashDuringTrial),
                },
                GlassGuardStatus::TrialActive => GlassDecision::AllowLiveGlass { in_trial: true },
                GlassGuardStatus::Untested | GlassGuardStatus::Verified => {
                    GlassDecision::AllowLiveGlass { in_trial: false }
                }
            }
        };

        Self {
            guard,
            env,
            eco_mode,
            last_decision: initial,
            compositor_unavailable: false,
        }
    }

    pub fn guard(&self) -> &GlassCrashGuard {
        &self.guard
    }

    pub fn environment(&self) -> GlassEnvironment {
        self.env
    }

    pub fn set_environment(&mut self, env: GlassEnvironment, eco_mode: bool) {
        self.env = env;
        self.eco_mode = eco_mode;
    }

    pub fn set_eco_mode(&mut self, eco_mode: bool) {
        self.eco_mode = eco_mode;
    }

    pub fn last_decision(&self) -> GlassDecision {
        self.last_decision
    }

    /// Returns the concrete [`GlassDegradeReason`] whenever live backdrop glass is disallowed.
    pub fn degrade_reason(&self) -> Option<GlassDegradeReason> {
        if self.compositor_unavailable {
            return Some(GlassDegradeReason::CompositorUnavailable);
        }
        if let Some(env_reason) = self.env.degrade_reason() {
            return Some(env_reason);
        }
        if self.eco_mode {
            return Some(GlassDegradeReason::TransparencyDisabled);
        }
        match self.last_decision {
            GlassDecision::AllowLiveGlass { .. } => None,
            GlassDecision::UseOpaqueFallback { reason } => Some(map_fallback_reason(reason)),
        }
    }

    /// Evaluates startup trial with explicit `(dwm_pid, now_ms)` for deterministic callers/tests.
    pub fn begin_trial_at(&mut self, dwm_pid: Option<u32>, now_ms: i64) -> GlassDecision {
        let decision = self
            .guard
            .begin_startup_trial(dwm_pid, self.storage_env_check(), now_ms);
        self.last_decision = decision;
        decision
    }

    /// Polls the active 20 s stabilization trial against live `dwm.exe` PID and clock.
    pub fn poll_trial_now(&mut self) -> GlassDecision {
        let decision = self.guard.poll_trial_now();
        self.last_decision = decision;
        decision
    }

    /// Deterministic trial poll accepting explicit `(dwm_pid, now_ms)`.
    pub fn poll_trial_at(&mut self, dwm_pid: Option<u32>, now_ms: i64) -> GlassDecision {
        let decision = self.guard.poll_trial(dwm_pid, now_ms);
        self.last_decision = decision;
        decision
    }

    /// Records a recoverable `DXGI_ERROR_DEVICE_REMOVED` / `DXGI_ERROR_DEVICE_RESET` event.
    pub fn record_device_loss(&mut self) -> GlassDecision {
        let decision = self.guard.record_device_loss();
        self.last_decision = decision;
        decision
    }

    /// Clears any in-flight `TrialActive` marker on clean shutdown so next launch is not penalized.
    pub fn mark_clean_shutdown(&self) {
        self.guard.mark_clean_shutdown();
    }

    /// Resets a persisted `OpaqueFallback` state back to `Untested` for a fresh trial.
    pub fn reset_fallback(&mut self) {
        self.guard.reset_fallback();
        self.compositor_unavailable = false;
        self.last_decision = GlassDecision::AllowLiveGlass { in_trial: false };
    }

    fn storage_env_check(&self) -> GlassEnvironmentCheck {
        GlassEnvironmentCheck {
            is_rdp_session: self.env.is_rdp,
            is_warp_adapter: self.env.is_warp,
            high_contrast_enabled: self.env.is_high_contrast,
            transparency_disabled: !self.env.transparency_enabled,
            eco_mode_active: self.eco_mode,
        }
    }
}

impl GlassPolicy for StorageGlassPolicy {
    fn begin_live_glass_trial(&mut self) -> bool {
        if self.compositor_unavailable {
            return false;
        }
        let decision = self.guard.begin_startup_trial_now(self.storage_env_check());
        self.last_decision = decision;
        decision.allows_live_glass()
    }

    fn is_live_glass_allowed(&self) -> bool {
        !self.compositor_unavailable
            && self.env.is_live_glass_supported()
            && !self.eco_mode
            && self.last_decision.allows_live_glass()
    }

    fn mark_compositor_unavailable(&mut self) {
        self.compositor_unavailable = true;
        self.last_decision = GlassDecision::UseOpaqueFallback {
            reason: GlassFallbackReason::EnvironmentUnsupported,
        };
    }
}

fn map_fallback_reason(reason: GlassFallbackReason) -> GlassDegradeReason {
    match reason {
        GlassFallbackReason::UncleanCrashDuringTrial => GlassDegradeReason::UnverifiedPriorTrial,
        GlassFallbackReason::DwmRestarted | GlassFallbackReason::DwmUnavailable => {
            GlassDegradeReason::DwmRestartDetected
        }
        GlassFallbackReason::RepeatedDeviceLoss => GlassDegradeReason::CompositorUnavailable,
        GlassFallbackReason::EnvironmentUnsupported | GlassFallbackReason::ManualOverride => {
            GlassDegradeReason::TransparencyDisabled
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn clean_env() -> GlassEnvironment {
        GlassEnvironment {
            is_warp: false,
            is_rdp: false,
            is_high_contrast: false,
            transparency_enabled: true,
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "aurora_ui_glass_policy_{tag}_{}_{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn storage_glass_policy_graduates_trial_and_handles_crash_and_device_loss() {
        let dir = temp_dir("lifecycle");
        let mut policy = StorageGlassPolicy::with_guard_and_env(
            GlassCrashGuard::new(Some(dir.clone())),
            clean_env(),
            false,
        );

        // Start 20s trial cleanly
        let d1 = policy.begin_trial_at(Some(2048), 10_000);
        assert_eq!(d1, GlassDecision::AllowLiveGlass { in_trial: true });
        assert!(policy.is_live_glass_allowed());

        // Graduate after 20s
        let d2 = policy.poll_trial_at(Some(2048), 30_000);
        assert_eq!(d2, GlassDecision::AllowLiveGlass { in_trial: false });
        assert_eq!(policy.degrade_reason(), None);

        // First device loss tolerated, second triggers fallback
        assert!(policy.record_device_loss().allows_live_glass());
        assert!(!policy.record_device_loss().allows_live_glass());
        assert!(!policy.is_live_glass_allowed());
        assert_eq!(
            policy.degrade_reason(),
            Some(GlassDegradeReason::CompositorUnavailable)
        );

        // Reset restores eligibility
        policy.reset_fallback();
        assert!(policy
            .begin_trial_at(Some(2048), 40_000)
            .allows_live_glass());

        // Simulate crash (new instance without clean shutdown) -> UnverifiedPriorTrial
        let mut crashed = StorageGlassPolicy::with_guard_and_env(
            GlassCrashGuard::new(Some(dir.clone())),
            clean_env(),
            false,
        );
        assert!(!crashed
            .begin_trial_at(Some(2048), 45_000)
            .allows_live_glass());
        assert_eq!(
            crashed.degrade_reason(),
            Some(GlassDegradeReason::UnverifiedPriorTrial)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_glass_policy_respects_warp_rdp_and_eco_without_poisoning_verified() {
        let dir = temp_dir("env");
        let mut policy = StorageGlassPolicy::with_guard_and_env(
            GlassCrashGuard::new(Some(dir.clone())),
            clean_env(),
            false,
        );
        assert!(policy.begin_trial_at(Some(4096), 0).allows_live_glass());
        assert!(policy.poll_trial_at(Some(4096), 25_000).allows_live_glass());

        policy.set_eco_mode(true);
        assert!(!policy.is_live_glass_allowed());
        policy.set_eco_mode(false);
        assert!(policy.is_live_glass_allowed());

        policy.set_environment(
            GlassEnvironment {
                is_rdp: true,
                ..clean_env()
            },
            false,
        );
        assert_eq!(
            policy.degrade_reason(),
            Some(GlassDegradeReason::RdpSession)
        );
        assert!(!policy.is_live_glass_allowed());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
