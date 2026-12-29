//! Material 3 Atelier Studio semantic palette, corner radii, and shared card/pill primitives.
//!
//! Derives every color purely from [`ThemeSnapshot`] so all 25 built-in themes and Windows High
//! Contrast remain legible and consistent without hardcoded theme-breaking overrides.

use aurora_core::{Color, ColorMode};
use aurora_design::{ensure_min_contrast, InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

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

        if is_light {
            let surface_card = theme.surface_elevated;
            let success_container = Color::from_hex("#DCFCE7");
            let warning_container = theme.state_warning.lerp(Color::WHITE, 0.84);
            let on_warning_container = ensure_min_contrast(
                theme.state_warning.lerp(Color::BLACK, 0.55),
                warning_container,
                7.0,
            );
            Self {
                surface_canvas: theme.surface1,
                surface_rail: theme.surface1.lerp(theme.surface2, 0.35),
                surface_header: theme.surface_elevated,
                surface_card,
                surface_card_inset: theme.surface1.lerp(theme.surface2, 0.45),
                surface_track: theme.surface2,
                surface_active_nav: theme.surface_elevated,
                outline_variant: theme.border_subtle,
                outline_strong: theme.border_strong,
                primary: theme.accent_primary,
                on_primary: theme.accent_ink,
                primary_soft: theme.accent_soft,
                secondary: theme.accent_secondary,
                text_primary: theme.text_primary,
                text_secondary: theme.text_secondary,
                success: ensure_min_contrast(Color::from_hex("#15803D"), surface_card, 4.5),
                success_container,
                on_success_container: Color::from_hex("#14532D"),
                warning: ensure_min_contrast(theme.state_warning, surface_card, 4.5),
                warning_container,
                on_warning_container,
                card_shadow: Color::rgba(30, 27, 25, 0.055),
                stage_shadow: Color::rgba(30, 27, 25, 0.09),
                is_light: true,
                is_high_contrast: false,
            }
        } else {
            let surface_rail = theme.surface1.lerp(theme.surface2, 0.25);
            let success_container = theme.state_success.lerp(theme.surface1, 0.80);
            let on_success_container = ensure_min_contrast(
                theme.state_success.lerp(Color::WHITE, 0.35),
                success_container,
                7.0,
            );
            let warning_container = theme.state_warning.lerp(theme.surface1, 0.78);
            let on_warning_container = ensure_min_contrast(
                theme.state_warning.lerp(Color::WHITE, 0.35),
                warning_container,
                7.0,
            );
            Self {
                surface_canvas: theme.canvas.lerp(theme.surface1, 0.45),
                surface_rail,
                surface_header: surface_rail,
                surface_card: theme.surface1.lerp(theme.surface2, 0.58),
                surface_card_inset: theme.surface2.lerp(theme.surface3, 0.42),
                surface_track: theme.surface_recessed,
                surface_active_nav: theme.surface2.lerp(theme.surface3, 0.50),
                outline_variant: theme.border_subtle.lerp(theme.border_strong, 0.18),
                outline_strong: theme.border_strong,
                primary: theme.accent_primary,
                on_primary: theme.accent_ink,
                primary_soft: theme.accent_soft,
                secondary: theme.accent_secondary,
                text_primary: theme.text_primary,
                text_secondary: theme.text_secondary,
                success: theme.state_success,
                success_container,
                on_success_container,
                warning: theme.state_warning,
                warning_container,
                on_warning_container,
                card_shadow: Color::rgba(0, 0, 0, 0.24),
                stage_shadow: Color::rgba(0, 0, 0, 0.34),
                is_light: false,
                is_high_contrast: false,
            }
        }
    }
}

/// Draws an elevated Material 3 card with a subtle 2-layer ambient shadow (suppressed in HC).
pub fn draw_elevated_card(
    p: &Painter<'_>,
    r: RectF,
    radius: f32,
    pal: &StudioPalette,
    is_stage: bool,
) {
    if r.is_empty() {
        return;
    }
    if !pal.is_high_contrast {
        if is_stage {
            let ambient = RectF::new(r.x - 1.5, r.y + 5.0, r.w + 3.0, r.h + 2.0);
            let contact = RectF::new(r.x - 0.5, r.y + 2.0, r.w + 1.0, r.h + 0.5);
            p.fill_rounded_rect(
                ambient,
                radius + 1.5,
                pal.stage_shadow.with_alpha(pal.stage_shadow.a * 0.55),
            );
            p.fill_rounded_rect(contact, radius + 0.5, pal.stage_shadow);
        } else {
            let ambient = RectF::new(r.x - 1.0, r.y + 3.0, r.w + 2.0, r.h + 1.0);
            let contact = RectF::new(r.x, r.y + 1.0, r.w, r.h);
            p.fill_rounded_rect(
                ambient,
                radius + 1.0,
                pal.card_shadow.with_alpha(pal.card_shadow.a * 0.58),
            );
            p.fill_rounded_rect(contact, radius, pal.card_shadow);
        }
    }
    p.fill_rounded_rect(r, radius, pal.surface_card);
    p.stroke_rounded_rect(
        r,
        radius,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
}

/// Draws a recessed selectable tile inside an elevated Studio card.
pub fn draw_inset_tile(
    p: &Painter<'_>,
    r: RectF,
    radius: f32,
    selected: bool,
    hovered: bool,
    pal: &StudioPalette,
) {
    if r.is_empty() {
        return;
    }
    p.fill_rounded_rect(r, radius, pal.surface_card_inset);
    let (border, width) = if selected {
        (pal.primary, 2.0)
    } else if hovered {
        (pal.outline_strong, 1.2)
    } else {
        (pal.outline_variant, 1.0)
    };
    p.stroke_rounded_rect(r, radius, border, width, false);
}

/// Draws a full-pill selectable filter/choice chip with explicit interaction states.
#[allow(clippy::too_many_arguments)]
pub fn draw_pill_chip(
    p: &Painter<'_>,
    r: RectF,
    label: &str,
    selected: bool,
    state: InteractionState,
    pal: &StudioPalette,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    if r.is_empty() {
        return;
    }
    let rad = r.h * 0.5;
    let alpha = if state == InteractionState::Disabled {
        0.48
    } else {
        1.0
    };
    let draw_r = if state == InteractionState::Pressed {
        r.inset(r.w * 0.01, r.h * 0.03)
    } else {
        r
    };

    let (fill, border, border_w, ink) = if selected {
        (
            pal.primary.with_alpha(alpha),
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                Color::TRANSPARENT
            },
            if pal.is_high_contrast { 1.5 } else { 0.0 },
            pal.on_primary.with_alpha(alpha),
        )
    } else {
        let base = match state {
            InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.06),
            InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.11),
            _ => pal.surface_card_inset,
        };
        let (bcol, bw) = match state {
            InteractionState::Hover | InteractionState::Pressed => (pal.outline_strong, 1.2),
            _ => (
                pal.outline_variant,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
            ),
        };
        (
            base.with_alpha(alpha),
            bcol.with_alpha(alpha),
            bw,
            pal.text_primary.with_alpha(alpha),
        )
    };

    p.fill_rounded_rect(draw_r, rad, fill);
    if border.a > 0.002 && border_w > 0.0 {
        p.stroke_rounded_rect(draw_r, rad, border, border_w, false);
    }
    if state == InteractionState::FocusVisible {
        let ring_col = if pal.is_high_contrast {
            pal.text_primary
        } else {
            pal.primary
        };
        p.stroke_rounded_rect(draw_r.outset(3.0, 3.0), rad + 3.0, ring_col, 2.0, false);
    }
    p.draw_text_role(
        label,
        draw_r,
        if selected {
            TypeRole::RowTitle
        } else {
            TypeRole::Control
        },
        ink,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );
}

/// Draws a full-pill Material 3 status badge using `success_container` or `warning_container`.
#[allow(clippy::too_many_arguments)]
pub fn draw_status_pill(
    p: &Painter<'_>,
    r: RectF,
    label: &str,
    icon: Option<IconKind>,
    is_success: bool,
    pal: &StudioPalette,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    if r.is_empty() {
        return;
    }
    let rad = r.h * 0.5;
    let (bg, fg, border) = if is_success {
        (
            pal.success_container,
            pal.on_success_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.success.with_alpha(0.28)
            },
        )
    } else {
        (
            pal.warning_container,
            pal.on_warning_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.warning.with_alpha(0.32)
            },
        )
    };
    p.fill_rounded_rect(r, rad, bg);
    p.stroke_rounded_rect(
        r,
        rad,
        border,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );

    if let Some(kind) = icon {
        p.draw_icon(kind, r.x + 12.0, r.center_y(), 11.0, fg);
        p.draw_text_role(
            label,
            RectF::new(r.x + 22.0, r.y, (r.w - 30.0).max(8.0), r.h),
            TypeRole::MicroBadge,
            fg,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else {
        p.draw_text_role(
            label,
            r,
            TypeRole::MicroBadge,
            fg,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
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
