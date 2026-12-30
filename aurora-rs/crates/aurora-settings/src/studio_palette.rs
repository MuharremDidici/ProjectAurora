//! Material 3 Atelier Studio semantic palette, corner radii, and shared card/pill primitives.
//!
//! Derives every color purely from [`ThemeSnapshot`] so all 25 built-in themes and Windows High
//! Contrast remain legible and consistent without hardcoded theme-breaking overrides.

use aurora_core::{Color, ColorMode};
use aurora_design::{composite_over, ensure_min_contrast, ThemeSnapshot};

pub use crate::studio_primitives::{
    draw_atelier_selected_card, draw_elevated_card, draw_frosted_checkmark_badge,
    draw_icon_medallion, draw_inset_tile, draw_pill_chip, draw_status_pill, MedallionHue,
};

/// Canonical Material 3 Atelier Studio corner radii in logical DIPs.
pub struct StudioRadii;

impl StudioRadii {
    pub const STAGE_OUTER: f32 = 18.0;
    pub const CARD_OUTER: f32 = 16.0;
    pub const NESTED_CARD: f32 = 12.0;
    pub const CONTROL: f32 = 8.0;
    pub const SEGMENT_INNER: f32 = 6.0;
    pub const SWATCH: f32 = 5.0;
    pub const PILL: f32 = 999.0;
}

/// Pre-resolved Material 3 Atelier Studio palette derived purely from [`ThemeSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioPalette {
    pub surface_canvas: Color,
    pub surface_rail: Color,
    pub surface_header: Color,
    pub surface_card: Color,
    pub surface_card_inset: Color,
    pub surface_track: Color,
    pub surface_active_nav: Color,
    pub nav_active_fill: Color,
    pub chip_selected_fill: Color,
    pub chip_selected_border: Color,
    pub chip_selected_ink: Color,
    pub card_top_highlight: Color,
    pub outline_variant: Color,
    pub outline_strong: Color,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_soft: Color,
    pub secondary: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub success: Color,
    pub success_container: Color,
    pub on_success_container: Color,
    pub warning: Color,
    pub warning_container: Color,
    pub on_warning_container: Color,
    pub card_shadow: Color,
    pub stage_shadow: Color,
    pub is_light: bool,
    pub is_high_contrast: bool,
}

impl StudioPalette {
    /// Resolves a complete [`StudioPalette`] from a finalized [`ThemeSnapshot`].
    pub fn from_theme(theme: &ThemeSnapshot) -> Self {
        let is_light = theme.color_mode == ColorMode::Light;
        let is_high_contrast = theme.is_high_contrast;

        if is_high_contrast {
            return Self {
                surface_canvas: theme.surface1,
                surface_rail: theme.surface1,
                surface_header: theme.surface1,
                surface_card: theme.surface1,
                surface_card_inset: theme.surface1,
                surface_track: theme.surface1,
                surface_active_nav: theme.surface1,
                nav_active_fill: theme.surface1,
                chip_selected_fill: theme.accent_primary,
                chip_selected_border: theme.border_strong,
                chip_selected_ink: theme.accent_ink,
                card_top_highlight: Color::TRANSPARENT,
                outline_variant: theme.border_strong,
                outline_strong: theme.border_strong,
                primary: theme.accent_primary,
                on_primary: theme.accent_ink,
                primary_soft: theme.accent_soft,
                secondary: theme.accent_secondary,
                text_primary: theme.text_primary,
                text_secondary: theme.text_secondary,
                success: theme.text_primary,
                success_container: theme.surface1,
                on_success_container: theme.text_primary,
                warning: theme.text_primary,
                warning_container: theme.surface1,
                on_warning_container: theme.text_primary,
                card_shadow: Color::TRANSPARENT,
                stage_shadow: Color::TRANSPARENT,
                is_light,
                is_high_contrast: true,
            };
        }

        let (
            surface_canvas,
            surface_rail,
            surface_header,
            surface_card,
            surface_card_inset,
            surface_track,
            outline_variant,
            outline_strong,
            card_top_highlight,
            card_shadow,
            stage_shadow,
        ) = if is_light {
            // Luminous alabaster gallery hierarchy: whisper theme warmth without muddy beige.
            let canvas = Color::from_hex("#F7F6F4").lerp(theme.surface1, 0.18);
            let sr = Color::from_hex("#F2F1EE").lerp(theme.surface2, 0.15);
            let sh = Color::from_hex("#FAF9F7").lerp(canvas, 0.40);
            let sc = Color::WHITE;
            let sci = Color::from_hex("#F3F2EF").lerp(theme.surface1, 0.16);
            let track = Color::from_hex("#E9E7E3").lerp(theme.surface2, 0.12);
            (
                canvas,
                sr,
                sh,
                sc,
                sci,
                track,
                Color::rgba(15, 23, 42, 0.06),
                Color::rgba(15, 23, 42, 0.14),
                Color::WHITE.with_alpha(0.85),
                Color::rgba(15, 23, 42, 0.04),
                Color::rgba(15, 23, 42, 0.075),
            )
        } else {
            let sr = theme.canvas.lerp(theme.surface1, 0.64);
            let sc = theme.surface1.lerp(theme.surface2, 0.50);
            let sci = theme.surface2.lerp(theme.surface3, 0.28);
            let ov = Color::WHITE
                .lerp(theme.border_subtle, 0.25)
                .with_alpha(0.068);
            let os = Color::WHITE
                .lerp(theme.border_strong, 0.25)
                .with_alpha(0.16);
            (
                theme.canvas.lerp(theme.surface1, 0.34),
                sr,
                sr,
                sc,
                sci,
                theme.surface_recessed,
                ov,
                os,
                Color::WHITE.with_alpha(0.075),
                Color::rgba(0, 0, 0, 0.26),
                Color::rgba(0, 0, 0, 0.40),
            )
        };
        let (chip_alpha, nav_alpha, border_alpha, ink_mix) = if is_light {
            (0.085, 0.08, 0.22, theme.text_primary)
        } else {
            (0.14, 0.115, 0.32, Color::WHITE)
        };
        let chip_base = if is_light {
            surface_card
        } else {
            surface_card_inset
        };
        let chip_selected_fill =
            composite_over(theme.accent_primary.with_alpha(chip_alpha), chip_base);
        let chip_selected_border = theme.accent_primary.with_alpha(border_alpha);
        let chip_selected_ink = ensure_min_contrast(
            theme
                .accent_primary
                .lerp(ink_mix, if is_light { 0.25 } else { 0.28 }),
            chip_selected_fill,
            4.5,
        );
        let nav_active_fill =
            composite_over(theme.accent_primary.with_alpha(nav_alpha), surface_rail);
        let (
            success,
            success_container,
            on_success_container,
            warning,
            warning_container,
            on_warning_container,
        ) = if is_light {
            let sc = Color::from_hex("#DCFCE7");
            let wc = theme.state_warning.lerp(Color::WHITE, 0.84);
            let owc = ensure_min_contrast(theme.state_warning.lerp(Color::BLACK, 0.55), wc, 7.0);
            (
                ensure_min_contrast(Color::from_hex("#15803D"), surface_card, 4.5),
                sc,
                Color::from_hex("#14532D"),
                ensure_min_contrast(theme.state_warning, surface_card, 4.5),
                wc,
                owc,
            )
        } else {
            let sc = theme.state_success.lerp(theme.surface1, 0.80);
            let osc = ensure_min_contrast(theme.state_success.lerp(Color::WHITE, 0.35), sc, 7.0);
            let wc = theme.state_warning.lerp(theme.surface1, 0.78);
            let owc = ensure_min_contrast(theme.state_warning.lerp(Color::WHITE, 0.35), wc, 7.0);
            (theme.state_success, sc, osc, theme.state_warning, wc, owc)
        };
        Self {
            surface_canvas,
            surface_rail,
            surface_header,
            surface_card,
            surface_card_inset,
            surface_track,
            surface_active_nav: nav_active_fill,
            nav_active_fill,
            chip_selected_fill,
            chip_selected_border,
            chip_selected_ink,
            card_top_highlight,
            outline_variant,
            outline_strong,
            primary: theme.accent_primary,
            on_primary: theme.accent_ink,
            primary_soft: theme.accent_soft,
            secondary: theme.accent_secondary,
            text_primary: theme.text_primary,
            text_secondary: theme.text_secondary,
            success,
            success_container,
            on_success_container,
            warning,
            warning_container,
            on_warning_container,
            card_shadow,
            stage_shadow,
            is_light,
            is_high_contrast: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_design::{
        built_in_theme_packs, contrast_ratio_colors, WindowsSystemPalette, WCAG_AAA_NORMAL,
        WCAG_AA_NORMAL,
    };

    #[test]
    fn studio_palette_meets_aaa_status_and_text_readability_across_all_themes() {
        let win = WindowsSystemPalette::default();
        let packs = built_in_theme_packs();
        assert_eq!(packs.len(), 25);

        for pack in &packs {
            let snap = ThemeSnapshot::resolve(pack, &win, None);
            let pal = StudioPalette::from_theme(&snap);

            let ok_ratio = contrast_ratio_colors(pal.on_success_container, pal.success_container);
            assert!(
                ok_ratio >= WCAG_AAA_NORMAL - 0.05,
                "theme '{}' success pill contrast {ok_ratio:.2} < 7.0",
                pack.id
            );

            let warn_ratio = contrast_ratio_colors(pal.on_warning_container, pal.warning_container);
            assert!(
                warn_ratio >= WCAG_AAA_NORMAL - 0.05,
                "theme '{}' warning pill contrast {warn_ratio:.2} < 7.0",
                pack.id
            );

            let p_card = contrast_ratio_colors(pal.text_primary, pal.surface_card);
            assert!(
                p_card >= WCAG_AAA_NORMAL - 0.1,
                "theme '{}' text_primary on surface_card {p_card:.2} < 7.0",
                pack.id
            );

            let s_card = contrast_ratio_colors(pal.text_secondary, pal.surface_card);
            assert!(
                s_card >= WCAG_AA_NORMAL - 0.1,
                "theme '{}' text_secondary on surface_card {s_card:.2} < 4.5",
                pack.id
            );

            let chip_r = contrast_ratio_colors(pal.chip_selected_ink, pal.chip_selected_fill);
            assert!(
                chip_r >= WCAG_AA_NORMAL - 0.05,
                "theme '{}' chip {chip_r:.2}",
                pack.id
            );
        }
    }

    #[test]
    fn studio_palette_handles_forced_high_contrast() {
        let win = WindowsSystemPalette {
            forced_high_contrast: true,
            hc_window: Color::BLACK,
            hc_window_text: Color::WHITE,
            hc_highlight: Color::from_hex("#1AEBFF"),
            hc_highlight_text: Color::BLACK,
            ..Default::default()
        };
        let pack = &built_in_theme_packs()[0];
        let snap = ThemeSnapshot::resolve(pack, &win, None);
        let pal = StudioPalette::from_theme(&snap);

        assert!(pal.is_high_contrast);
        assert_eq!(pal.surface_canvas, Color::BLACK);
        assert_eq!(pal.surface_rail, Color::BLACK);
        assert_eq!(pal.surface_card, Color::BLACK);
        assert_eq!(pal.card_shadow, Color::TRANSPARENT);
        assert_eq!(pal.stage_shadow, Color::TRANSPARENT);
        assert_eq!(pal.success_container, Color::BLACK);
        assert_eq!(pal.on_success_container, Color::WHITE);
        assert_eq!(pal.warning_container, Color::BLACK);
        assert_eq!(pal.on_warning_container, Color::WHITE);
        assert!(contrast_ratio_colors(pal.text_primary, pal.surface_card) >= WCAG_AAA_NORMAL);
    }
}
