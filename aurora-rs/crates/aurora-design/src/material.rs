//! Hardware-composited optical material catalog (`ClearCrystal`, `LiquidGlass`, `FrostedMica`,
//! `PorcelainMatte`, `OledInk`, and `ForcedHighContrast`) for Aurora Crystal v9.

use aurora_core::tokens::{Color, ColorMode};
use serde::{Deserialize, Serialize};

use crate::contrast::composite_over;
pub use crate::optics::{
    LuminanceLimiterSpec, ShadowLayerSpec, SheenSpec, SnellRimSpec, EFFECT_GRAPH_DEBOUNCE_MS,
    MAX_SHEEN_ALPHA, SNELL_GLASS_IOR,
};

/// The five Aurora Crystal v9 hardware materials plus OS Forced High Contrast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MaterialKind {
    /// Default Dock & Dynamic Island optical crystal (`sigma = 14 DIP`, crisp Snell rim).
    ClearCrystal,
    /// Refractive luminous convex glass (`sigma = 18 DIP`, rich top sheen, accent edge glow).
    LiquidGlass,
    /// High-legibility satin frosted glass (`sigma = 28 DIP`, silky frosted veil).
    FrostedMica,
    /// Signature warm ceramic light/editorial matte surface (`0` blur, crisp top bevel).
    PorcelainMatte,
    /// Zero-emission OLED black / matte carbon surface (`0` blur, sharpened solid rim).
    OledInk,
    /// Automatic OS high-contrast accessibility mode (`0` blur, `2 DIP` solid outlines).
    ForcedHighContrast,
}

impl MaterialKind {
    pub const ALL: [Self; 6] = [
        Self::ClearCrystal,
        Self::LiquidGlass,
        Self::FrostedMica,
        Self::PorcelainMatte,
        Self::OledInk,
        Self::ForcedHighContrast,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClearCrystal => "clear-crystal",
            Self::LiquidGlass => "liquid-glass",
            Self::FrostedMica => "frosted-mica",
            Self::PorcelainMatte => "porcelain-matte",
            Self::OledInk => "oled-ink",
            Self::ForcedHighContrast => "forced-high-contrast",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "liquid-glass" | "neoglass" => Self::LiquidGlass,
            "frosted-mica" | "acrylic" | "mica" => Self::FrostedMica,
            "porcelain-matte" | "porcelain" | "editorial" => Self::PorcelainMatte,
            "oled-ink" | "oled" | "braun" | "matrix" => Self::OledInk,
            "forced-high-contrast" | "high-contrast" => Self::ForcedHighContrast,
            _ => Self::ClearCrystal,
        }
    }

    /// Returns `true` when this material binds a live `Windows.UI.Composition` `HostBackdropBrush`.
    pub const fn uses_host_backdrop(self) -> bool {
        matches!(
            self,
            Self::ClearCrystal | Self::LiquidGlass | Self::FrostedMica
        )
    }

    /// Returns `true` when this material renders without live backdrop blur.
    pub const fn is_opaque(self) -> bool {
        !self.uses_host_backdrop()
    }
}

/// Complete resolved hardware material specification consumed directly by `aurora-render`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialSpec {
    pub kind: MaterialKind,
    pub blur_sigma: f32,
    pub saturation: f32,
    pub tint_color: Color,
    pub tint_opacity: f32,
    pub atmospheric_hue_alpha: f32,
    pub luminance_limiter: LuminanceLimiterSpec,
    pub rim: SnellRimSpec,
    pub sheen: SheenSpec,
    pub contact_shadow: ShadowLayerSpec,
    pub lift_shadow: ShadowLayerSpec,
    pub border_width_dip: f32,
    pub effect_debounce_ms: u32,
}

impl MaterialSpec {
    /// Resolves a complete [`MaterialSpec`] for a surface polarity, tint, border, and OS flags.
    pub fn resolve(
        requested: MaterialKind,
        mode: ColorMode,
        surface_tint: Color,
        border_color: Color,
        high_contrast: bool,
        transparency_enabled: bool,
    ) -> Self {
        if high_contrast || requested == MaterialKind::ForcedHighContrast {
            return Self::forced_high_contrast(surface_tint, border_color);
        }

        let effective = if !transparency_enabled && requested.uses_host_backdrop() {
            match mode {
                ColorMode::Light => MaterialKind::PorcelainMatte,
                ColorMode::Dark => MaterialKind::OledInk,
            }
        } else {
            requested
        };

        let is_light = mode == ColorMode::Light;
        match effective {
            MaterialKind::ClearCrystal => Self::build_glass(
                MaterialKind::ClearCrystal,
                is_light,
                surface_tint,
                14.0,
                1.18,
                if is_light { 0.68 } else { 0.62 },
                0.0,
                if is_light { 0.58 } else { 0.16 },
                4.0,
                if is_light { 0.74 } else { 0.46 },
                if is_light { 0.18 } else { 0.20 },
                true,
                if is_light { 0.08 } else { 0.06 },
                13.0,
                (2.0, 8.0, if is_light { 0.12 } else { 0.28 }),
                (14.0, 36.0, if is_light { 0.16 } else { 0.42 }),
            ),
            MaterialKind::LiquidGlass => Self::build_glass(
                MaterialKind::LiquidGlass,
                is_light,
                surface_tint,
                18.0,
                1.28,
                if is_light { 0.48 } else { 0.44 },
                0.08,
                if is_light { 0.60 } else { 0.15 },
                12.0,
                if is_light { 0.92 } else { 0.68 },
                if is_light { 0.24 } else { 0.30 },
                true,
                0.10,
                22.0,
                (3.0, 10.0, if is_light { 0.14 } else { 0.30 }),
                (18.0, 44.0, if is_light { 0.18 } else { 0.46 }),
            ),
            MaterialKind::FrostedMica => Self::build_glass(
                MaterialKind::FrostedMica,
                is_light,
                surface_tint,
                28.0,
                1.04,
                if is_light { 0.82 } else { 0.76 },
                0.0,
                if is_light { 0.68 } else { 0.15 },
                1.0,
                if is_light { 0.62 } else { 0.22 },
                if is_light { 0.14 } else { 0.12 },
                false,
                if is_light { 0.06 } else { 0.04 },
                10.0,
                (2.0, 8.0, if is_light { 0.10 } else { 0.24 }),
                (12.0, 32.0, if is_light { 0.14 } else { 0.36 }),
            ),
            MaterialKind::PorcelainMatte => Self {
                kind: MaterialKind::PorcelainMatte,
                blur_sigma: 0.0,
                saturation: 1.0,
                tint_color: surface_tint.with_alpha(0.97),
                tint_opacity: 0.97,
                atmospheric_hue_alpha: 0.0,
                luminance_limiter: LuminanceLimiterSpec::DISABLED,
                rim: SnellRimSpec {
                    ior: 1.0,
                    stroke_dip: 1.0,
                    bezel_dip: 1.0,
                    key_light_color: Color::rgba(255, 255, 255, 0.95),
                    exit_light_color: border_color.with_alpha(0.85),
                    key_angle_deg: 270.0,
                    cursor_glint_enabled: false,
                    cursor_glint_alpha: 0.0,
                },
                sheen: SheenSpec::NONE,
                contact_shadow: ShadowLayerSpec {
                    offset_y_dip: 2.0,
                    blur_dip: 8.0,
                    color: Color::rgba(15, 23, 42, 0.12),
                },
                lift_shadow: ShadowLayerSpec {
                    offset_y_dip: 10.0,
                    blur_dip: 24.0,
                    color: Color::rgba(15, 23, 42, 0.10),
                },
                border_width_dip: 1.0,
                effect_debounce_ms: EFFECT_GRAPH_DEBOUNCE_MS,
            },
            MaterialKind::OledInk => Self {
                kind: MaterialKind::OledInk,
                blur_sigma: 0.0,
                saturation: 1.0,
                tint_color: surface_tint.with_alpha(0.99),
                tint_opacity: 0.99,
                atmospheric_hue_alpha: 0.0,
                luminance_limiter: LuminanceLimiterSpec::DISABLED,
                rim: SnellRimSpec {
                    ior: 1.0,
                    stroke_dip: 1.0,
                    bezel_dip: 1.0,
                    key_light_color: border_color.with_alpha(0.96),
                    exit_light_color: border_color.with_alpha(0.78),
                    key_angle_deg: 270.0,
                    cursor_glint_enabled: false,
                    cursor_glint_alpha: 0.0,
                },
                sheen: SheenSpec::NONE,
                contact_shadow: ShadowLayerSpec {
                    offset_y_dip: 2.0,
                    blur_dip: 6.0,
                    color: Color::rgba(0, 0, 0, 0.30),
                },
                lift_shadow: ShadowLayerSpec::NONE,
                border_width_dip: 1.0,
                effect_debounce_ms: EFFECT_GRAPH_DEBOUNCE_MS,
            },
            MaterialKind::ForcedHighContrast => {
                Self::forced_high_contrast(surface_tint, border_color)
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // Internal builder shared by the 3 translucent glass modes.
    fn build_glass(
        kind: MaterialKind,
        is_light: bool,
        surface_tint: Color,
        blur_sigma: f32,
        saturation: f32,
        tint_opacity: f32,
        atmospheric_hue_alpha: f32,
        limiter_bound: f32,
        bezel_dip: f32,
        key_alpha: f32,
        exit_alpha: f32,
        cursor_glint_enabled: bool,
        sheen_alpha: f32,
        sheen_height: f32,
        contact: (f32, f32, f32),
        lift: (f32, f32, f32),
    ) -> Self {
        let luminance_limiter = if is_light {
            LuminanceLimiterSpec::solve_light(limiter_bound)
        } else {
            LuminanceLimiterSpec::solve_dark(limiter_bound)
        };
        let exit_light_color = if is_light {
            Color::rgba(15, 23, 42, exit_alpha)
        } else {
            Color::rgba(255, 255, 255, exit_alpha)
        };
        Self {
            kind,
            blur_sigma,
            saturation,
            tint_color: surface_tint.with_alpha(tint_opacity),
            tint_opacity,
            atmospheric_hue_alpha,
            luminance_limiter,
            rim: SnellRimSpec {
                ior: SNELL_GLASS_IOR,
                stroke_dip: 1.0,
                bezel_dip,
                key_light_color: Color::rgba(255, 255, 255, key_alpha),
                exit_light_color,
                key_angle_deg: 315.0,
                cursor_glint_enabled,
                cursor_glint_alpha: if !cursor_glint_enabled {
                    0.0
                } else if is_light {
                    0.15
                } else {
                    0.24
                },
            },
            sheen: SheenSpec::new(Color::rgba(255, 255, 255, sheen_alpha), sheen_height),
            contact_shadow: ShadowLayerSpec {
                offset_y_dip: contact.0,
                blur_dip: contact.1,
                color: Color::rgba(0, 0, 0, contact.2),
            },
            lift_shadow: ShadowLayerSpec {
                offset_y_dip: lift.0,
                blur_dip: lift.1,
                color: Color::rgba(0, 0, 0, lift.2),
            },
            border_width_dip: 1.0,
            effect_debounce_ms: EFFECT_GRAPH_DEBOUNCE_MS,
        }
    }

    /// Safe opaque degradation for `GlassCrashGuard`, RDP, WARP fallback, or Eco Mode.
    pub fn degraded_opaque(mode: ColorMode, surface_tint: Color, border_color: Color) -> Self {
        let kind = match mode {
            ColorMode::Light => MaterialKind::PorcelainMatte,
            ColorMode::Dark => MaterialKind::OledInk,
        };
        Self::resolve(kind, mode, surface_tint, border_color, false, false)
    }

    fn forced_high_contrast(surface_tint: Color, border_color: Color) -> Self {
        Self {
            kind: MaterialKind::ForcedHighContrast,
            blur_sigma: 0.0,
            saturation: 1.0,
            tint_color: surface_tint.with_alpha(1.0),
            tint_opacity: 1.0,
            atmospheric_hue_alpha: 0.0,
            luminance_limiter: LuminanceLimiterSpec::DISABLED,
            rim: SnellRimSpec {
                ior: 1.0,
                stroke_dip: 2.0,
                bezel_dip: 0.0,
                key_light_color: border_color.with_alpha(1.0),
                exit_light_color: border_color.with_alpha(1.0),
                key_angle_deg: 270.0,
                cursor_glint_enabled: false,
                cursor_glint_alpha: 0.0,
            },
            sheen: SheenSpec::NONE,
            contact_shadow: ShadowLayerSpec::NONE,
            lift_shadow: ShadowLayerSpec::NONE,
            border_width_dip: 2.0,
            effect_debounce_ms: 0,
        }
    }

    /// Applies a user blur radius override (`0.0..=32.0 DIP`) if this material uses live backdrop blur.
    pub fn with_user_blur(mut self, sigma_dip: f32) -> Self {
        if self.kind.uses_host_backdrop() && sigma_dip.is_finite() {
            self.blur_sigma = sigma_dip.clamp(0.0, 32.0);
        }
        self
    }

    /// Applies a user opacity override while preserving opaque/high-contrast floors.
    pub fn with_user_opacity(mut self, opacity: f32) -> Self {
        if self.kind == MaterialKind::ForcedHighContrast || !opacity.is_finite() {
            return self;
        }
        let min_op = match self.kind {
            MaterialKind::ClearCrystal | MaterialKind::LiquidGlass => 0.22,
            MaterialKind::FrostedMica => 0.35,
            MaterialKind::PorcelainMatte => 0.90,
            MaterialKind::OledInk => 0.95,
            MaterialKind::ForcedHighContrast => 1.0,
        };
        let clamped = opacity.clamp(min_op, 1.0);
        self.tint_opacity = clamped;
        self.tint_color = self.tint_color.with_alpha(clamped);
        self
    }

    /// Evaluates worst-case effective background color after the Adaptive Luminance Limiter and scrim.
    pub fn effective_backdrop_over(&self, wallpaper: Color) -> Color {
        let (r, g, b) = self
            .luminance_limiter
            .apply_rgb(wallpaper.r, wallpaper.g, wallpaper.b);
        composite_over(self.tint_color, Color { r, g, b, a: 1.0 })
    }

    /// Smoothly interpolates paint-only properties while switching structural graph fields cleanly.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let structural = if t < 0.5 { self } else { other };
        let tint_color = self.tint_color.lerp(other.tint_color, t);
        Self {
            kind: structural.kind,
            blur_sigma: self.blur_sigma + (other.blur_sigma - self.blur_sigma) * t,
            saturation: self.saturation + (other.saturation - self.saturation) * t,
            tint_color,
            tint_opacity: tint_color.a,
            atmospheric_hue_alpha: self.atmospheric_hue_alpha
                + (other.atmospheric_hue_alpha - self.atmospheric_hue_alpha) * t,
            luminance_limiter: structural.luminance_limiter,
            rim: self.rim.lerp(other.rim, t),
            sheen: self.sheen.lerp(other.sheen, t),
            contact_shadow: self.contact_shadow.lerp(other.contact_shadow, t),
            lift_shadow: self.lift_shadow.lerp(other.lift_shadow, t),
            border_width_dip: self.border_width_dip
                + (other.border_width_dip - self.border_width_dip) * t,
            effect_debounce_ms: structural.effect_debounce_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{contrast_ratio_colors, WCAG_AAA_NORMAL, WCAG_AA_NORMAL};

    #[test]
    fn dark_and_light_luminance_limiters_bound_all_rgb_corners() {
        let dark = LuminanceLimiterSpec::solve_dark(0.16);
        assert!(dark.enabled && !dark.is_light_lift);
        assert!(dark.worst_case_relative_luminance().1 <= 0.16 + 1e-3);

        let light = LuminanceLimiterSpec::solve_light(0.58);
        assert!(light.enabled && light.is_light_lift);
        assert!(light.worst_case_relative_luminance().0 >= 0.58 - 1e-3);
    }

    #[test]
    fn clear_crystal_guarantees_legibility_over_extreme_wallpapers() {
        let dark_mat = MaterialSpec::resolve(
            MaterialKind::ClearCrystal,
            ColorMode::Dark,
            Color::from_hex("#0F172A"),
            Color::from_hex("#2A3A5C"),
            false,
            true,
        );
        let over_white = dark_mat.effective_backdrop_over(Color::WHITE);
        let p_ratio = contrast_ratio_colors(Color::from_hex("#F8FAFC"), over_white);
        let s_ratio = contrast_ratio_colors(Color::from_hex("#B6C4D8"), over_white);
        assert!(
            p_ratio >= WCAG_AAA_NORMAL,
            "dark ClearCrystal primary over white: {p_ratio:.2}"
        );
        assert!(
            s_ratio >= WCAG_AA_NORMAL,
            "dark ClearCrystal secondary over white: {s_ratio:.2}"
        );

        let light_mat = MaterialSpec::resolve(
            MaterialKind::ClearCrystal,
            ColorMode::Light,
            Color::from_hex("#F4F6F9"),
            Color::from_hex("#CFD7E2"),
            false,
            true,
        );
        let over_black = light_mat.effective_backdrop_over(Color::BLACK);
        let lp_ratio = contrast_ratio_colors(Color::from_hex("#111827"), over_black);
        let ls_ratio = contrast_ratio_colors(Color::from_hex("#475569"), over_black);
        assert!(
            lp_ratio >= WCAG_AAA_NORMAL,
            "light ClearCrystal primary over black: {lp_ratio:.2}"
        );
        assert!(
            ls_ratio >= WCAG_AA_NORMAL,
            "light ClearCrystal secondary over black: {ls_ratio:.2}"
        );
    }

    #[test]
    fn high_contrast_degradation_and_snell_limits_hold() {
        let hc = MaterialSpec::resolve(
            MaterialKind::LiquidGlass,
            ColorMode::Dark,
            Color::from_hex("#0A0A0A"),
            Color::WHITE,
            true,
            true,
        );
        assert_eq!(hc.kind, MaterialKind::ForcedHighContrast);
        assert_eq!(hc.blur_sigma, 0.0);
        assert_eq!(hc.border_width_dip, 2.0);
        assert!(!hc.sheen.enabled);

        let degraded = MaterialSpec::degraded_opaque(
            ColorMode::Light,
            Color::from_hex("#F7F5F0"),
            Color::from_hex("#D6D2C8"),
        );
        assert_eq!(degraded.kind, MaterialKind::PorcelainMatte);
        assert_eq!(degraded.blur_sigma, 0.0);

        let mat = MaterialSpec::resolve(
            MaterialKind::LiquidGlass,
            ColorMode::Dark,
            Color::from_hex("#0F172A"),
            Color::from_hex("#2A3A5C"),
            false,
            true,
        );
        assert!((mat.rim.fresnel_reflectance(1.0) - 0.04).abs() < 1e-3);
        assert!((mat.rim.fresnel_reflectance(0.0) - 1.0).abs() < 1e-5);
        assert!(mat.sheen.top_color.a <= MAX_SHEEN_ALPHA + 1e-6);
    }

    #[test]
    fn all_five_materials_are_distinct_and_honor_explicit_opacity() {
        let tint = Color::from_hex("#141E30");
        let border = Color::from_hex("#3B4D6B");
        let cc = MaterialSpec::resolve(
            MaterialKind::ClearCrystal,
            ColorMode::Dark,
            tint,
            border,
            false,
            true,
        );
        let lg = MaterialSpec::resolve(
            MaterialKind::LiquidGlass,
            ColorMode::Dark,
            tint,
            border,
            false,
            true,
        );
        let fm = MaterialSpec::resolve(
            MaterialKind::FrostedMica,
            ColorMode::Dark,
            tint,
            border,
            false,
            true,
        );
        let pm = MaterialSpec::resolve(
            MaterialKind::PorcelainMatte,
            ColorMode::Light,
            Color::from_hex("#F7F5F0"),
            border,
            false,
            true,
        );
        let oi = MaterialSpec::resolve(
            MaterialKind::OledInk,
            ColorMode::Dark,
            tint,
            border,
            false,
            true,
        );

        assert_eq!(
            (
                cc.blur_sigma,
                lg.blur_sigma,
                fm.blur_sigma,
                pm.blur_sigma,
                oi.blur_sigma
            ),
            (14.0, 18.0, 28.0, 0.0, 0.0)
        );
        assert!(lg.tint_opacity < cc.tint_opacity && cc.tint_opacity < fm.tint_opacity);
        assert!(lg.atmospheric_hue_alpha >= 0.08 && cc.atmospheric_hue_alpha == 0.0);
        assert!(!pm.sheen.enabled && !oi.sheen.enabled);
        assert!(pm.tint_opacity >= 0.97 && oi.tint_opacity >= 0.99);

        // User 50% opacity slider works faithfully across all 3 translucent glass materials.
        for spec in [cc, lg, fm] {
            let custom = spec.with_user_opacity(0.50);
            assert!((custom.tint_opacity - 0.50).abs() < 1e-4);
            assert!((custom.tint_color.a - 0.50).abs() < 1e-4);
        }
    }
}
