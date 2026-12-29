//! Token cascade input layers (`BasePalette`, `WindowsSystemPalette`, `UserOverrides`)
//! and lazy time-evaluated `220 ms` cubic-ease-out `ThemeTransition`.

use aurora_core::tokens::{Color, ColorMode, ThemeColorCustomization};
use serde::{Deserialize, Serialize};

use crate::geometry::RadiusProfile;
use crate::material::{MaterialKind, EFFECT_GRAPH_DEBOUNCE_MS};
use crate::theme::ThemeSnapshot;

/// Default smooth theme transition duration in milliseconds (`DESIGN_SYSTEM.md` §2.1).
pub const THEME_CROSSFADE_DURATION_MS: f32 = 220.0;

/// Layer 1: Stock polarity base palette (Obsidian Dark or Porcelain Light).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BasePalette {
    pub color_mode: ColorMode,
    pub canvas: Color,
    pub surface1: Color,
    pub surface2: Color,
    pub surface3: Color,
    pub surface_elevated: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_disabled: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub accent_primary: Color,
    pub accent_secondary: Color,
    pub state_success: Color,
    pub state_warning: Color,
    pub state_danger: Color,
    pub state_info: Color,
}

impl BasePalette {
    pub fn obsidian_dark() -> Self {
        Self {
            color_mode: ColorMode::Dark,
            canvas: Color::from_hex("#0A0F1D"),
            surface1: Color::from_hex("#0F172A"),
            surface2: Color::from_hex("#162038"),
            surface3: Color::from_hex("#1E2C4A"),
            surface_elevated: Color::from_hex("#1A2744"),
            text_primary: Color::from_hex("#F8FAFC"),
            text_secondary: Color::from_hex("#B6C4D8"),
            text_disabled: Color::from_hex("#64748B"),
            border_subtle: Color::from_hex("#2A3A5C"),
            border_strong: Color::from_hex("#47608E"),
            accent_primary: Color::from_hex("#38BDF8"),
            accent_secondary: Color::from_hex("#818CF8"),
            state_success: Color::from_hex("#34D399"),
            state_warning: Color::from_hex("#FBBF24"),
            state_danger: Color::from_hex("#FB7185"),
            state_info: Color::from_hex("#60A5FA"),
        }
    }

    pub fn porcelain_light() -> Self {
        Self {
            color_mode: ColorMode::Light,
            canvas: Color::from_hex("#ECE9E2"),
            surface1: Color::from_hex("#F7F5F0"),
            surface2: Color::from_hex("#ECE8E0"),
            surface3: Color::from_hex("#E2DDD3"),
            surface_elevated: Color::from_hex("#FFFFFF"),
            text_primary: Color::from_hex("#14161A"),
            text_secondary: Color::from_hex("#4A515E"),
            text_disabled: Color::from_hex("#757E8C"),
            border_subtle: Color::from_hex("#D6D2C8"),
            border_strong: Color::from_hex("#B5AFA3"),
            accent_primary: Color::from_hex("#2563EB"),
            accent_secondary: Color::from_hex("#0369A1"),
            state_success: Color::from_hex("#059669"),
            state_warning: Color::from_hex("#D97706"),
            state_danger: Color::from_hex("#E11D48"),
            state_info: Color::from_hex("#2563EB"),
        }
    }

    pub fn for_mode(mode: ColorMode) -> Self {
        match mode {
            ColorMode::Dark => Self::obsidian_dark(),
            ColorMode::Light => Self::porcelain_light(),
        }
    }
}

/// Layer 2: Windows OS accent, transparency preference, and Forced High Contrast parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowsSystemPalette {
    /// Windows system accent color (`DwmGetColorizationColor` / `UISettings`).
    pub system_accent: Option<Color>,
    /// When `true`, allows Windows system accent to seed Layer 2 before user overrides.
    pub use_system_accent: bool,
    /// Mirrors `HKCU\...\Themes\Personalize\EnableTransparency`.
    pub transparency_enabled: bool,
    /// Mirrors `SPI_GETHIGHCONTRAST`.
    pub forced_high_contrast: bool,
    /// Win32 system colors active under Forced High Contrast.
    pub hc_window: Color,
    pub hc_window_text: Color,
    pub hc_highlight: Color,
    pub hc_highlight_text: Color,
}

impl Default for WindowsSystemPalette {
    fn default() -> Self {
        Self {
            system_accent: None,
            use_system_accent: false,
            transparency_enabled: true,
            forced_high_contrast: false,
            hc_window: Color::from_hex("#0A0A0A"),
            hc_window_text: Color::WHITE,
            hc_highlight: Color::from_hex("#00E5FF"),
            hc_highlight_text: Color::from_hex("#050B16"),
        }
    }
}

/// Layer 4: User Theme Studio live overrides (highest precedence except OS Forced High Contrast).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserOverrides {
    #[serde(default)]
    pub colors: ThemeColorCustomization,
    #[serde(default)]
    pub material: Option<MaterialKind>,
    #[serde(default)]
    pub blur_sigma: Option<f32>,
    #[serde(default)]
    pub radius_profile: Option<RadiusProfile>,
    #[serde(default)]
    pub contrast_boost: f32,
}

/// Lazy time-evaluated `220 ms` cubic-ease-out theme crossfade (`0 ms` when reduced motion is active).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeTransition {
    pub from: ThemeSnapshot,
    pub to: ThemeSnapshot,
    pub duration_ms: f32,
    pub backdrop_debounce_ms: f32,
}

impl ThemeTransition {
    pub fn new(from: ThemeSnapshot, to: ThemeSnapshot, reduced_motion: bool) -> Self {
        Self {
            from,
            to,
            duration_ms: if reduced_motion {
                0.0
            } else {
                THEME_CROSSFADE_DURATION_MS
            },
            backdrop_debounce_ms: if reduced_motion {
                0.0
            } else {
                EFFECT_GRAPH_DEBOUNCE_MS as f32
            },
        }
    }

    /// Returns `true` while the crossfade is still animating (render loop may request frames).
    pub fn is_active(&self, elapsed_ms: f32) -> bool {
        self.duration_ms > 0.0 && elapsed_ms.is_finite() && elapsed_ms < self.duration_ms
    }

    /// Evaluates the interpolated [`ThemeSnapshot`] at `elapsed_ms` using cubic ease-out.
    pub fn evaluate(&self, elapsed_ms: f32) -> ThemeSnapshot {
        if self.duration_ms <= 0.0 || !elapsed_ms.is_finite() || elapsed_ms >= self.duration_ms {
            return self.to.clone();
        }
        let u = (elapsed_ms / self.duration_ms).clamp(0.0, 1.0);
        let inv = 1.0 - u;
        let eased = 1.0 - inv * inv * inv;
        self.from.lerp(&self.to, eased)
    }

    /// Returns `true` once the `150 ms` effect-graph debounce interval has elapsed and the
    /// structural backdrop material differs between `from` and `to`.
    pub fn should_rebuild_backdrop_graph(&self, elapsed_ms: f32) -> bool {
        let structural_changed = self.from.material.kind != self.to.material.kind
            || (self.from.material.blur_sigma - self.to.material.blur_sigma).abs() > 0.1
            || (self.from.material.saturation - self.to.material.saturation).abs() > 0.01
            || self.from.material.luminance_limiter != self.to.material.luminance_limiter;
        structural_changed && elapsed_ms >= self.backdrop_debounce_ms
    }
}
