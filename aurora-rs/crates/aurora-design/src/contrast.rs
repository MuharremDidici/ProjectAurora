//! WCAG 2.1 luminance, contrast ratio, readable ink selection, and worst-case scrim validation.

use aurora_core::tokens::{parse_hex_argb, Color};
use serde::{Deserialize, Serialize};

/// WCAG 2.1 Level AA minimum contrast ratio for normal body text.
pub const WCAG_AA_NORMAL: f64 = 4.5;
/// WCAG 2.1 Level AA minimum contrast ratio for large text (`>= 18 pt` or `>= 14 pt` bold).
pub const WCAG_AA_LARGE: f64 = 3.0;
/// WCAG 2.1 Level AA minimum contrast ratio for UI components and focus indicators.
pub const WCAG_AA_NON_TEXT: f64 = 3.0;
/// WCAG 2.1 Level AAA minimum contrast ratio for normal body text.
pub const WCAG_AAA_NORMAL: f64 = 7.0;
/// WCAG 2.1 Level AAA minimum contrast ratio for large text.
pub const WCAG_AAA_LARGE: f64 = 4.5;
/// Relative luminance threshold separating dark and light surface polarity.
pub const LIGHT_SURFACE_LUMINANCE_THRESHOLD: f64 = 0.42;

/// Deep obsidian ink selected over bright accents/surfaces.
pub const DARK_INK_HEX: &str = "#050B16";
/// Pure white ink selected over dark accents/surfaces.
pub const LIGHT_INK_HEX: &str = "#FFFFFF";
/// Pre-resolved dark ink color (`#050B16`).
pub const DARK_INK_COLOR: Color = Color::rgba(5, 11, 22, 1.0);
/// Pre-resolved light ink color (`#FFFFFF`).
pub const LIGHT_INK_COLOR: Color = Color::WHITE;

/// WCAG 2.1 compliance tier classification for a contrast ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ContrastTier {
    Fail,
    AaLarge,
    Aa,
    Aaa,
}

impl ContrastTier {
    pub const fn as_badge(self) -> &'static str {
        match self {
            Self::Fail => "FAIL",
            Self::AaLarge => "AA Large",
            Self::Aa => "AA",
            Self::Aaa => "AAA",
        }
    }
}

/// Converts a normalized sRGB channel (`0.0..=1.0`) to linear light per WCAG 2.1.
#[inline]
pub fn srgb_channel_to_linear(channel: f64) -> f64 {
    let v = channel.clamp(0.0, 1.0);
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative luminance (`0.0..=1.0`) of an sRGB [`Color`].
#[inline]
pub fn relative_luminance_color(color: Color) -> f64 {
    let r = srgb_channel_to_linear(f64::from(color.r));
    let g = srgb_channel_to_linear(f64::from(color.g));
    let b = srgb_channel_to_linear(f64::from(color.b));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Computes WCAG 2.1 relative luminance (`0.0..=1.0`) from a `#RRGGBB` or `#AARRGGBB` hex string.
pub fn relative_luminance_hex(hex: &str) -> f64 {
    let (_, r, g, b) = parse_hex_argb(hex);
    relative_luminance_color(Color::rgba(r, g, b, 1.0))
}

/// Straight-alpha Porter-Duff `source-over` compositing of `fg` over opaque `bg`.
#[inline]
pub fn composite_over(fg: Color, bg: Color) -> Color {
    let a = fg.a.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    Color {
        r: (fg.r * a + bg.r * inv).clamp(0.0, 1.0),
        g: (fg.g * a + bg.g * inv).clamp(0.0, 1.0),
        b: (fg.b * a + bg.b * inv).clamp(0.0, 1.0),
        a: (a + bg.a * inv).clamp(0.0, 1.0),
    }
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two opaque colors.
/// If `fg` is semi-transparent, it is composited over `bg` before evaluation.
pub fn contrast_ratio_colors(fg: Color, bg: Color) -> f64 {
    let effective_fg = if fg.a < 0.999 {
        composite_over(fg, bg)
    } else {
        fg
    };
    let l1 = relative_luminance_color(effective_fg);
    let l2 = relative_luminance_color(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two hex color strings.
pub fn contrast_ratio_hex(fg_hex: &str, bg_hex: &str) -> f64 {
    contrast_ratio_colors(Color::from_hex(fg_hex), Color::from_hex(bg_hex))
}

/// Classifies a WCAG contrast ratio into [`ContrastTier`].
pub fn classify_contrast(ratio: f64) -> ContrastTier {
    if ratio >= WCAG_AAA_NORMAL {
        ContrastTier::Aaa
    } else if ratio >= WCAG_AA_NORMAL {
        ContrastTier::Aa
    } else if ratio >= WCAG_AA_LARGE {
        ContrastTier::AaLarge
    } else {
        ContrastTier::Fail
    }
}

/// Returns `true` when `fg` on `bg` satisfies WCAG 2.1 Level AA.
pub fn meets_wcag_aa(fg: Color, bg: Color, large_text: bool) -> bool {
    let floor = if large_text {
        WCAG_AA_LARGE
    } else {
        WCAG_AA_NORMAL
    };
    contrast_ratio_colors(fg, bg) >= floor
}

/// Returns `true` when `fg` on `bg` satisfies WCAG 2.1 Level AAA.
pub fn meets_wcag_aaa(fg: Color, bg: Color, large_text: bool) -> bool {
    let floor = if large_text {
        WCAG_AAA_LARGE
    } else {
        WCAG_AAA_NORMAL
    };
    contrast_ratio_colors(fg, bg) >= floor
}

/// Returns `true` when a UI control or focus indicator satisfies WCAG AA non-text (`>= 3.0:1`).
pub fn meets_non_text_contrast(fg: Color, bg: Color) -> bool {
    contrast_ratio_colors(fg, bg) >= WCAG_AA_NON_TEXT
}

/// Selects the higher-contrast readable ink (`#050B16` vs `#FFFFFF`) over `bg`.
pub fn pick_readable_ink_color(bg: Color) -> Color {
    if contrast_ratio_colors(DARK_INK_COLOR, bg) >= contrast_ratio_colors(LIGHT_INK_COLOR, bg) {
        DARK_INK_COLOR
    } else {
        LIGHT_INK_COLOR
    }
}

/// Selects the higher-contrast readable ink hex (`"#050B16"` vs `"#FFFFFF"`) over `bg_hex`.
pub fn pick_readable_ink_hex(bg_hex: &str) -> &'static str {
    let bg = Color::from_hex(bg_hex);
    if contrast_ratio_colors(DARK_INK_COLOR, bg) >= contrast_ratio_colors(LIGHT_INK_COLOR, bg) {
        DARK_INK_HEX
    } else {
        LIGHT_INK_HEX
    }
}

/// Adjusts `fg` along a blend toward `#FFFFFF` or `#050B16` until it achieves at least `min_ratio`
/// contrast against `bg` (used for derived focus indicators and custom user overrides).
pub fn ensure_min_contrast(fg: Color, bg: Color, min_ratio: f64) -> Color {
    if contrast_ratio_colors(fg, bg) >= min_ratio {
        return fg;
    }
    let target = pick_readable_ink_color(bg);
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        let candidate = fg.lerp(target, mid);
        if contrast_ratio_colors(candidate, bg) >= min_ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    fg.lerp(target, hi)
}

/// Evaluates the minimum guaranteed contrast of `fg` over a translucent `scrim` composited above
/// an arbitrary backdrop bounded to `[min_backdrop_channel, max_backdrop_channel]` across RGB corners.
pub fn worst_case_scrim_contrast(
    fg: Color,
    scrim: Color,
    min_backdrop_channel: f32,
    max_backdrop_channel: f32,
) -> f64 {
    let lo = min_backdrop_channel.clamp(0.0, 1.0);
    let hi = max_backdrop_channel.clamp(lo, 1.0);
    let corners = [lo, hi];
    let mut min_ratio = f64::MAX;
    for &r in &corners {
        for &g in &corners {
            for &b in &corners {
                let bg = composite_over(scrim, Color { r, g, b, a: 1.0 });
                let ratio = contrast_ratio_colors(fg, bg);
                if ratio < min_ratio {
                    min_ratio = ratio;
                }
            }
        }
    }
    min_ratio
}

/// Complete WCAG 2.1 contrast audit report for a resolved theme snapshot (`DESIGN_SYSTEM.md` §2.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastReport {
    pub primary_on_surface1: f64,
    pub secondary_on_surface2: f64,
    pub accent_on_surface1: f64,
    pub accent_ink_on_accent: f64,
    pub focus_on_surface1: f64,
    pub focus_on_elevated: f64,
    pub accent_secondary_on_surface1: f64,
    pub disabled_on_surface1: f64,
}

impl ContrastReport {
    /// Returns `true` when every pair satisfies the Aurora Crystal v9 WCAG AA+/AAA contract.
    pub fn passes_v9_contract(&self) -> bool {
        self.primary_on_surface1 >= WCAG_AAA_NORMAL
            && self.secondary_on_surface2 >= WCAG_AA_NORMAL
            && self.accent_on_surface1 >= WCAG_AA_NORMAL
            && self.accent_ink_on_accent >= WCAG_AA_NORMAL
            && self.focus_on_surface1 >= WCAG_AA_NON_TEXT
            && self.focus_on_elevated >= WCAG_AA_NON_TEXT
            && self.accent_secondary_on_surface1 >= WCAG_AA_NON_TEXT
            && self.disabled_on_surface1 >= WCAG_AA_NON_TEXT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_and_white_contrast_is_twenty_one_to_one() {
        let ratio = contrast_ratio_colors(Color::WHITE, Color::BLACK);
        assert!((ratio - 21.0).abs() < 1e-6);
        assert_eq!(classify_contrast(ratio), ContrastTier::Aaa);
        assert!(meets_wcag_aaa(Color::WHITE, Color::BLACK, false));
        assert!(meets_wcag_aa(Color::WHITE, Color::BLACK, false));
        assert!(meets_non_text_contrast(Color::WHITE, Color::BLACK));
    }

    #[test]
    fn pick_readable_ink_chooses_accessible_foreground() {
        assert_eq!(pick_readable_ink_hex("#38BDF8"), DARK_INK_HEX);
        assert_eq!(pick_readable_ink_hex("#2563EB"), LIGHT_INK_HEX);
        assert_eq!(pick_readable_ink_hex("#F97316"), DARK_INK_HEX);
        assert_eq!(pick_readable_ink_hex("#000000"), LIGHT_INK_HEX);
        assert_eq!(pick_readable_ink_hex("#FFFFFF"), DARK_INK_HEX);
    }

    #[test]
    fn ensure_min_contrast_lifts_low_contrast_colors() {
        let bg = Color::from_hex("#101217");
        let low = Color::from_hex("#1C2028");
        assert!(!meets_non_text_contrast(low, bg));
        let fixed = ensure_min_contrast(low, bg, WCAG_AA_NORMAL);
        assert!(contrast_ratio_colors(fixed, bg) >= WCAG_AA_NORMAL - 1e-3);
    }

    #[test]
    fn worst_case_scrim_contrast_bounds_translucent_legibility() {
        let fg = Color::from_hex("#F8FAFC");
        let dark_mica_scrim = Color::from_hex("#12151C").with_alpha(0.74);
        let ratio = worst_case_scrim_contrast(fg, dark_mica_scrim, 0.0, 1.0);
        assert!(
            ratio >= WCAG_AAA_NORMAL,
            "dark Frosted Mica scrim must keep primary text AAA even over #FFFFFF (got {ratio:.2})"
        );
    }
}
