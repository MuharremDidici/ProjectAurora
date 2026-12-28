//! Optical primitives for Aurora Crystal v9 hardware materials.
//!
//! Includes the Rec. 709 zero-readback Adaptive Luminance Limiter, Snell (`n = 1.5`)
//! directional rim catchlight, subtle top sheen (`<= 10%` alpha), and dual elevation shadows.

use aurora_core::tokens::Color;
use serde::{Deserialize, Serialize};

use crate::contrast::relative_luminance_color;

/// Canonical optical crown-glass index of refraction for Snell rim highlights.
pub const SNELL_GLASS_IOR: f32 = 1.5;
/// Structural WinRT Composition effect-graph debounce interval (`DESIGN_SYSTEM.md` §2.1).
pub const EFFECT_GRAPH_DEBOUNCE_MS: u32 = 150;
/// Maximum permitted top-edge specular sheen opacity (`DESIGN_SYSTEM.md` Law 3).
pub const MAX_SHEEN_ALPHA: f32 = 0.10;

/// Rec. 709 per-pixel GPU Adaptive Luminance Limiter parameters (`DESIGN_SYSTEM.md` §3.3).
///
/// - Dark surfaces clamp bright peaks via `B_out = B - k * B * L`.
/// - Light surfaces lift dark troughs via `B_out = 1 - (1 - B) * (1 - k * (1 - L))`.
///
/// Here `L = 0.2126 * R + 0.7152 * G + 0.0722 * B`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LuminanceLimiterSpec {
    pub enabled: bool,
    pub min_luma: f32,
    pub max_luma: f32,
    pub coefficient_k: f32,
    pub is_light_lift: bool,
}

impl LuminanceLimiterSpec {
    pub const DISABLED: Self = Self {
        enabled: false,
        min_luma: 0.0,
        max_luma: 1.0,
        coefficient_k: 0.0,
        is_light_lift: false,
    };

    /// Evaluates the Rec. 709 limiter equation on a single normalized sRGB pixel.
    #[inline]
    pub fn apply_rgb(self, r: f32, g: f32, b: f32) -> (f32, f32, f32) {
        let r = r.clamp(0.0, 1.0);
        let g = g.clamp(0.0, 1.0);
        let b = b.clamp(0.0, 1.0);
        if !self.enabled || self.coefficient_k <= 0.0 {
            return (r, g, b);
        }
        let k = self.coefficient_k.clamp(0.0, 1.0);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if self.is_light_lift {
            let f = 1.0 - k * (1.0 - luma);
            (
                (1.0 - (1.0 - r) * f).clamp(0.0, 1.0),
                (1.0 - (1.0 - g) * f).clamp(0.0, 1.0),
                (1.0 - (1.0 - b) * f).clamp(0.0, 1.0),
            )
        } else {
            let f = 1.0 - k * luma;
            (
                (r * f).clamp(0.0, 1.0),
                (g * f).clamp(0.0, 1.0),
                (b * f).clamp(0.0, 1.0),
            )
        }
    }

    /// Computes worst-case post-limiter WCAG relative luminance across all 8 sRGB cube corners.
    pub fn worst_case_relative_luminance(self) -> (f64, f64) {
        let mut min_l = 1.0_f64;
        let mut max_l = 0.0_f64;
        for &r in &[0.0_f32, 1.0] {
            for &g in &[0.0_f32, 1.0] {
                for &b in &[0.0_f32, 1.0] {
                    let (or, og, ob) = self.apply_rgb(r, g, b);
                    let l = relative_luminance_color(Color {
                        r: or,
                        g: og,
                        b: ob,
                        a: 1.0,
                    });
                    min_l = min_l.min(l);
                    max_l = max_l.max(l);
                }
            }
        }
        (min_l, max_l)
    }

    /// Analytically solves `k` for dark surfaces so all 8 sRGB cube corners satisfy `L <= target_max_luma`.
    pub fn solve_dark(target_max_luma: f32) -> Self {
        let clamped = target_max_luma.clamp(0.02, 0.95);
        let target = f64::from(clamped);
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        for _ in 0..20 {
            let mid = 0.5 * (lo + hi);
            let probe = Self {
                enabled: true,
                min_luma: 0.0,
                max_luma: clamped,
                coefficient_k: mid,
                is_light_lift: false,
            };
            if probe.worst_case_relative_luminance().1 <= target {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Self {
            enabled: true,
            min_luma: 0.0,
            max_luma: clamped,
            coefficient_k: hi,
            is_light_lift: false,
        }
    }

    /// Analytically solves `k` for light surfaces so all 8 sRGB cube corners satisfy `L >= target_min_luma`.
    pub fn solve_light(target_min_luma: f32) -> Self {
        let clamped = target_min_luma.clamp(0.05, 0.98);
        let target = f64::from(clamped);
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        for _ in 0..20 {
            let mid = 0.5 * (lo + hi);
            let probe = Self {
                enabled: true,
                min_luma: clamped,
                max_luma: 1.0,
                coefficient_k: mid,
                is_light_lift: true,
            };
            if probe.worst_case_relative_luminance().0 >= target {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Self {
            enabled: true,
            min_luma: clamped,
            max_luma: 1.0,
            coefficient_k: hi,
            is_light_lift: true,
        }
    }
}

/// Snell (`n = 1.5`) directional optical edge catchlight and optional cursor glint specification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnellRimSpec {
    pub ior: f32,
    pub stroke_dip: f32,
    pub bezel_dip: f32,
    pub key_light_color: Color,
    pub exit_light_color: Color,
    pub key_angle_deg: f32,
    pub cursor_glint_enabled: bool,
    pub cursor_glint_alpha: f32,
}

impl SnellRimSpec {
    /// Evaluates Schlick's Fresnel reflectance approximation for incidence cosine `cos_theta` (`0..=1`).
    pub fn fresnel_reflectance(self, cos_theta: f32) -> f32 {
        let c = cos_theta.clamp(0.0, 1.0);
        let n = self.ior.max(1.0);
        let r0_root = (1.0 - n) / (1.0 + n);
        let r0 = r0_root * r0_root;
        let om = 1.0 - c;
        (r0 + (1.0 - r0) * om * om * om * om * om).clamp(0.0, 1.0)
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            ior: self.ior + (other.ior - self.ior) * t,
            stroke_dip: self.stroke_dip + (other.stroke_dip - self.stroke_dip) * t,
            bezel_dip: self.bezel_dip + (other.bezel_dip - self.bezel_dip) * t,
            key_light_color: self.key_light_color.lerp(other.key_light_color, t),
            exit_light_color: self.exit_light_color.lerp(other.exit_light_color, t),
            key_angle_deg: self.key_angle_deg + (other.key_angle_deg - self.key_angle_deg) * t,
            cursor_glint_enabled: if t < 0.5 {
                self.cursor_glint_enabled
            } else {
                other.cursor_glint_enabled
            },
            cursor_glint_alpha: self.cursor_glint_alpha
                + (other.cursor_glint_alpha - self.cursor_glint_alpha) * t,
        }
    }
}

/// Subtle optical top-edge glass sheen specification (capped at `<= 10%` alpha per Law 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheenSpec {
    pub enabled: bool,
    pub top_color: Color,
    pub height_dip: f32,
}

impl SheenSpec {
    pub const NONE: Self = Self {
        enabled: false,
        top_color: Color::TRANSPARENT,
        height_dip: 0.0,
    };

    pub fn new(color: Color, height_dip: f32) -> Self {
        Self {
            enabled: color.a > 0.001 && height_dip > 0.0,
            top_color: color.with_alpha(color.a.min(MAX_SHEEN_ALPHA)),
            height_dip: height_dip.max(0.0),
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let top_color = self.top_color.lerp(other.top_color, t);
        let height_dip = self.height_dip + (other.height_dip - self.height_dip) * t;
        Self {
            enabled: top_color.a > 0.001 && height_dip > 0.0,
            top_color: top_color.with_alpha(top_color.a.min(MAX_SHEEN_ALPHA)),
            height_dip,
        }
    }
}

/// Dual-layer hardware elevation shadow specification (contact + ambient lift).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowLayerSpec {
    pub offset_y_dip: f32,
    pub blur_dip: f32,
    pub color: Color,
}

impl ShadowLayerSpec {
    pub const NONE: Self = Self {
        offset_y_dip: 0.0,
        blur_dip: 0.0,
        color: Color::TRANSPARENT,
    };

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            offset_y_dip: self.offset_y_dip + (other.offset_y_dip - self.offset_y_dip) * t,
            blur_dip: self.blur_dip + (other.blur_dip - self.blur_dip) * t,
            color: self.color.lerp(other.color, t),
        }
    }
}
