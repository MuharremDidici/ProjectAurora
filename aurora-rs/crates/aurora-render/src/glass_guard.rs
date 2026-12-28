use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SystemParametersInfoW, SM_REMOTESESSION, SPI_GETHIGHCONTRAST,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// Reasons live WinRT Composition `HostBackdropBrush` glass degrades to crisp opaque materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassDegradeReason {
    RdpSession,
    HighContrast,
    TransparencyDisabled,
    WarpAdapter,
    DwmRestartDetected,
    UnverifiedPriorTrial,
    CompositorUnavailable,
}

/// Pure OS display & compositor capability probe (zero filesystem I/O).
///
/// Persistent crash-loop protection (`%LOCALAPPDATA%\ProjectAurora\data\glass_guard.json`) is
/// owned exclusively by `aurora_storage::GlassCrashGuard`; higher layers bridge it into
/// `OpticalGlassHost` via [`GlassPolicy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassEnvironment {
    pub is_warp: bool,
    pub is_rdp: bool,
    pub is_high_contrast: bool,
    pub transparency_enabled: bool,
}

impl GlassEnvironment {
    /// Returns the first environmental condition preventing live backdrop glass, if any.
    pub const fn degrade_reason(self) -> Option<GlassDegradeReason> {
        if self.is_warp {
            Some(GlassDegradeReason::WarpAdapter)
        } else if self.is_rdp {
            Some(GlassDegradeReason::RdpSession)
        } else if self.is_high_contrast {
            Some(GlassDegradeReason::HighContrast)
        } else if !self.transparency_enabled {
            Some(GlassDegradeReason::TransparencyDisabled)
        } else {
            None
        }
    }

    pub const fn is_live_glass_supported(self) -> bool {
        self.degrade_reason().is_none()
    }
}

/// Queries live Windows environment flags affecting hardware backdrop glass safety.
pub fn probe_glass_environment(is_warp: bool) -> GlassEnvironment {
    GlassEnvironment {
        is_warp,
        is_rdp: is_rdp_session(),
        is_high_contrast: is_os_high_contrast(),
        transparency_enabled: is_windows_transparency_enabled(),
    }
}

/// Abstract policy gate consumed by `OpticalGlassHost` so `aurora-render` remains free of
/// storage/SQLite dependencies while `aurora-ui`/`aurora-app` plug in `aurora_storage::GlassCrashGuard`.
pub trait GlassPolicy {
    /// Called immediately before attaching a live `HostBackdropBrush`. Returns `true` if live
    /// hardware backdrop compositing is permitted for this surface.
    fn begin_live_glass_trial(&mut self) -> bool;

    /// Returns `true` if live backdrop glass is currently allowed.
    fn is_live_glass_allowed(&self) -> bool;

    /// Records that the WinRT compositor could not instantiate `HostBackdropBrush` cleanly.
    fn mark_compositor_unavailable(&mut self);
}

/// Pure in-memory [`GlassPolicy`] backed by [`GlassEnvironment`] (for tests, headless tooling,
/// or installers without persistent crash-guard storage).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaticGlassPolicy {
    env: GlassEnvironment,
    degraded_reason: Option<GlassDegradeReason>,
}

impl StaticGlassPolicy {
    pub fn probe(is_warp: bool) -> Self {
        Self::from_environment(probe_glass_environment(is_warp))
    }

    pub const fn from_environment(env: GlassEnvironment) -> Self {
        Self {
            env,
            degraded_reason: env.degrade_reason(),
        }
    }

    pub const fn environment(&self) -> GlassEnvironment {
        self.env
    }

    pub const fn degraded_reason(&self) -> Option<GlassDegradeReason> {
        self.degraded_reason
    }
}

impl GlassPolicy for StaticGlassPolicy {
    fn begin_live_glass_trial(&mut self) -> bool {
        if self.degraded_reason.is_none() {
            self.degraded_reason = self.env.degrade_reason();
        }
        self.degraded_reason.is_none()
    }

    fn is_live_glass_allowed(&self) -> bool {
        self.degraded_reason.is_none()
    }

    fn mark_compositor_unavailable(&mut self) {
        self.degraded_reason = Some(GlassDegradeReason::CompositorUnavailable);
    }
}

pub fn is_rdp_session() -> bool {
    // SAFETY: `GetSystemMetrics(SM_REMOTESESSION)` is a pure read-only Win32 query.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

pub fn is_os_high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `hc.cbSize` matches `size_of::<HIGHCONTRASTW>()` per `SystemParametersInfoW`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&mut hc as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && (hc.dwFlags.0 & HCF_HIGHCONTRASTON.0) != 0
}

pub fn is_windows_transparency_enabled() -> bool {
    let mut val: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: `RegGetValueW` writes a 4-byte REG_DWORD into `val` when present.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows::core::w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut val as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_err() || val != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_glass_policy_gates_warp_rdp_high_contrast_and_compositor_errors() {
        let ok_env = GlassEnvironment {
            is_warp: false,
            is_rdp: false,
            is_high_contrast: false,
            transparency_enabled: true,
        };
        let mut policy = StaticGlassPolicy::from_environment(ok_env);
        assert!(policy.begin_live_glass_trial());
        assert!(policy.is_live_glass_allowed());
        assert_eq!(policy.degraded_reason(), None);

        policy.mark_compositor_unavailable();
        assert!(!policy.is_live_glass_allowed());
        assert_eq!(
            policy.degraded_reason(),
            Some(GlassDegradeReason::CompositorUnavailable)
        );

        let warp = StaticGlassPolicy::from_environment(GlassEnvironment {
            is_warp: true,
            ..ok_env
        });
        assert_eq!(
            warp.degraded_reason(),
            Some(GlassDegradeReason::WarpAdapter)
        );

        let rdp = StaticGlassPolicy::from_environment(GlassEnvironment {
            is_rdp: true,
            ..ok_env
        });
        assert_eq!(rdp.degraded_reason(), Some(GlassDegradeReason::RdpSession));

        let hc = StaticGlassPolicy::from_environment(GlassEnvironment {
            is_high_contrast: true,
            ..ok_env
        });
        assert_eq!(hc.degraded_reason(), Some(GlassDegradeReason::HighContrast));

        let no_trans = StaticGlassPolicy::from_environment(GlassEnvironment {
            transparency_enabled: false,
            ..ok_env
        });
        assert_eq!(
            no_trans.degraded_reason(),
            Some(GlassDegradeReason::TransparencyDisabled)
        );
    }
}
