//! Pure safe Rust 2D HSV <-> sRGB color math and live WCAG AAA/AA verification badge computation.

use aurora_core::Color;
use aurora_design::{classify_contrast, ContrastReport, ContrastTier, ThemeSnapshot};
use aurora_render::RectF;

/// HSV color representation used by the interactive 2D Color & Material Studio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HsvColor {
    /// Hue angle in degrees `[0.0, 360.0)`.
    pub h_deg: f32,
    /// Saturation in `[0.0, 1.0]`.
    pub s: f32,
    /// Value / brightness in `[0.0, 1.0]`.
    pub v: f32,
}

impl Default for HsvColor {
    fn default() -> Self {
        Self {
            h_deg: 199.0,
            s: 0.77,
            v: 0.97,
        }
    }
}

impl HsvColor {
    pub fn new(h_deg: f32, s: f32, v: f32) -> Self {
        let h = if h_deg.is_finite() {
            h_deg.rem_euclid(360.0)
        } else {
            0.0
        };
        Self {
            h_deg: h,
            s: if s.is_finite() {
                s.clamp(0.0, 1.0)
            } else {
                0.0
            },
            v: if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    }

    pub fn from_color(c: Color) -> Self {
        color_to_hsv(c)
    }

    pub fn from_hex(hex: &str) -> Self {
        color_to_hsv(Color::from_hex(hex))
    }

    pub fn to_color(self) -> Color {
        hsv_to_color(self)
    }

    pub fn to_hex(self) -> String {
        hsv_to_color(self).to_hex_rgb()
    }

    /// Pure hue color (`s = 1.0, v = 1.0`) for painting the 2D S/V gradient pad corner.
    pub fn pure_hue_color(self) -> Color {
        hsv_to_color(Self::new(self.h_deg, 1.0, 1.0))
    }
}

/// Converts [`HsvColor`] into an opaque sRGB [`Color`].
pub fn hsv_to_color(hsv: HsvColor) -> Color {
    let h = if hsv.h_deg.is_finite() {
        hsv.h_deg.rem_euclid(360.0)
    } else {
        0.0
    };
    let s = if hsv.s.is_finite() {
        hsv.s.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let v = if hsv.v.is_finite() {
        hsv.v.clamp(0.0, 1.0)
    } else {
        0.0
    };

    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    Color {
        r: (r1 + m).clamp(0.0, 1.0),
        g: (g1 + m).clamp(0.0, 1.0),
        b: (b1 + m).clamp(0.0, 1.0),
        a: 1.0,
    }
}

/// Converts an sRGB [`Color`] into [`HsvColor`].
pub fn color_to_hsv(color: Color) -> HsvColor {
    let r = color.r.clamp(0.0, 1.0);
    let g = color.g.clamp(0.0, 1.0);
    let b = color.b.clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta <= 1e-6 {
        0.0
    } else if (max - r).abs() <= 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() <= 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max <= 1e-6 { 0.0 } else { delta / max };
    HsvColor::new(h, s, max)
}

/// Maps a pointer position inside the 2D Saturation/Value pad to `(s, v)`.
/// X-axis = Saturation `0..=1` (left -> right), Y-axis = Value `1..=0` (top -> bottom).
pub fn sv_from_pad_point(pad: RectF, px: f32, py: f32) -> (f32, f32) {
    if pad.w <= 1.0 || pad.h <= 1.0 {
        return (1.0, 1.0);
    }
    let s = ((px - pad.x) / pad.w).clamp(0.0, 1.0);
    let v = (1.0 - (py - pad.y) / pad.h).clamp(0.0, 1.0);
    (s, v)
}

/// Maps `(s, v)` back to logical DIP coordinates inside the 2D pad for drawing the crosshair.
pub fn pad_point_from_sv(pad: RectF, s: f32, v: f32) -> (f32, f32) {
    let x = pad.x + s.clamp(0.0, 1.0) * pad.w;
    let y = pad.y + (1.0 - v.clamp(0.0, 1.0)) * pad.h;
    (x, y)
}

/// Maps a pointer position along a horizontal Hue bar to `[0.0, 360.0)`.
pub fn hue_from_bar_point(bar: RectF, px: f32) -> f32 {
    if bar.w <= 1.0 {
        return 0.0;
    }
    let t = ((px - bar.x) / bar.w).clamp(0.0, 0.999);
    t * 360.0
}

/// Maps a Hue angle `[0.0, 360.0)` to horizontal X inside the Hue bar.
pub fn bar_x_from_hue(bar: RectF, h_deg: f32) -> f32 {
    let norm = h_deg.rem_euclid(360.0) / 360.0;
    bar.x + norm * bar.w
}

/// Live computed WCAG 2.1 contrast badge summary derived directly from
/// [`aurora_design::ThemeSnapshot::contrast_report`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WcagBadgeSummary {
    pub report: ContrastReport,
    pub primary_tier: ContrastTier,
    pub secondary_tier: ContrastTier,
    pub accent_tier: ContrastTier,
    pub accent_ink_tier: ContrastTier,
    pub passes_v9_contract: bool,
}

impl WcagBadgeSummary {
    pub fn from_theme(theme: &ThemeSnapshot) -> Self {
        let report = theme.contrast_report();
        Self {
            report,
            primary_tier: classify_contrast(report.primary_on_surface1),
            secondary_tier: classify_contrast(report.secondary_on_surface2),
            accent_tier: classify_contrast(report.accent_on_surface1),
            accent_ink_tier: classify_contrast(report.accent_ink_on_accent),
            passes_v9_contract: report.passes_v9_contract(),
        }
    }

    /// Short compact pill label such as `"AAA 17.1:1"` or `"AA 5.8:1"`.
    pub fn compact_badge_text(&self) -> String {
        format!(
            "{} {:.1}:1",
            self.primary_tier.as_badge(),
            self.report.primary_on_surface1
        )
    }

    /// Detailed studio header badge such as `"WCAG AAA · 17.1:1"`.
    pub fn studio_badge_text(&self) -> String {
        format!(
            "WCAG {} · {:.1}:1",
            self.primary_tier.as_badge(),
            self.report.primary_on_surface1
        )
    }

    /// Short status line indicating full v9 contrast contract pass or warning.
    pub const fn contract_status_tr(&self) -> &'static str {
        if self.passes_v9_contract {
            "WCAG 2.1 Tam Uyumlu"
        } else {
            "Kontrast Uyarısı"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};

    #[test]
    fn hsv_rgb_hex_roundtrip_is_accurate_across_spectrum() {
        let samples = [
            "#38BDF8", "#2563EB", "#F97316", "#EF4444", "#34D399", "#A78BFA", "#FFFFFF", "#000000",
            "#808080",
        ];
        for hex in samples {
            let orig = Color::from_hex(hex);
            let hsv = color_to_hsv(orig);
            let back = hsv_to_color(hsv);
            assert!((orig.r - back.r).abs() <= 0.01, "R mismatch for {hex}");
            assert!((orig.g - back.g).abs() <= 0.01, "G mismatch for {hex}");
            assert!((orig.b - back.b).abs() <= 0.01, "B mismatch for {hex}");
            assert_eq!(hsv.to_hex(), hex);
        }
    }

    #[test]
    fn pad_and_hue_coordinate_mapping_clamps_cleanly() {
        let pad = RectF::new(100.0, 200.0, 160.0, 100.0);
        assert_eq!(sv_from_pad_point(pad, 100.0, 200.0), (0.0, 1.0));
        assert_eq!(sv_from_pad_point(pad, 260.0, 300.0), (1.0, 0.0));
        assert_eq!(sv_from_pad_point(pad, 180.0, 250.0), (0.5, 0.5));
        assert_eq!(pad_point_from_sv(pad, 0.5, 0.5), (180.0, 250.0));

        let bar = RectF::new(100.0, 310.0, 180.0, 16.0);
        assert!((hue_from_bar_point(bar, 190.0) - 180.0).abs() < 0.01);
        assert!((bar_x_from_hue(bar, 180.0) - 190.0).abs() < 0.01);
    }

    #[test]
    fn wcag_badge_verifies_dark_and_porcelain_light_flagships() {
        let win = WindowsSystemPalette::default();
        let dark = resolve_theme_by_id("aurora-glass-dark", &win, None);
        let dark_badge = WcagBadgeSummary::from_theme(&dark);
        assert_eq!(dark_badge.primary_tier, ContrastTier::Aaa);
        assert!(dark_badge.passes_v9_contract);
        assert!(dark_badge.studio_badge_text().starts_with("WCAG AAA"));

        let light = resolve_theme_by_id("aurora-glass-light", &win, None);
        let light_badge = WcagBadgeSummary::from_theme(&light);
        assert_eq!(light_badge.primary_tier, ContrastTier::Aaa);
        assert!(light_badge.passes_v9_contract);
        assert!(light_badge.report.primary_on_surface1 >= 15.0);
    }
}
