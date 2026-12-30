//! Calm editorial Settings Studio card, tile, pill chip, and status badge drawing primitives.

use aurora_core::Color;
use aurora_design::{composite_over, ensure_min_contrast, InteractionState, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::studio_palette::StudioPalette;

/// Semantic frosted medallion hue families shared across Settings Studio cards and KPI tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MedallionHue {
    Primary,
    Amber,
    Violet,
    Sky,
    Emerald,
    Teal,
    Sapphire,
}

impl MedallionHue {
    /// Resolves a calm dark/light-aware semantic tint color for icon medallions.
    pub fn resolve(self, pal: &StudioPalette) -> Color {
        if pal.is_high_contrast {
            return pal.text_primary;
        }
        match (self, pal.is_light) {
            (Self::Primary, _) => pal.primary,
            (Self::Amber, true) => Color::from_hex("#B45309"),
            (Self::Amber, false) => Color::from_hex("#F59E0B"),
            (Self::Violet, true) => Color::from_hex("#6D28D9"),
            (Self::Violet, false) => Color::from_hex("#A78BFA"),
            (Self::Sky, true) => Color::from_hex("#0369A1"),
            (Self::Sky, false) => Color::from_hex("#38BDF8"),
            (Self::Emerald, true) => Color::from_hex("#047857"),
            (Self::Emerald, false) => Color::from_hex("#34D399"),
            (Self::Teal, true) => Color::from_hex("#0F766E"),
            (Self::Teal, false) => Color::from_hex("#2DD4BF"),
            (Self::Sapphire, true) => Color::from_hex("#1D4ED8"),
            (Self::Sapphire, false) => Color::from_hex("#60A5FA"),
        }
    }
}

/// Draws an elevated Studio card with a soft 3-layer ambient shadow and top catchlight hairline.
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
        let (base, spreads) = if is_stage {
            (
                pal.stage_shadow,
                [(2.5, 8.0, 0.28), (1.0, 4.0, 0.45), (0.0, 1.5, 0.72)],
            )
        } else {
            (
                pal.card_shadow,
                [(2.0, 6.0, 0.26), (0.8, 3.0, 0.44), (0.0, 1.0, 0.72)],
            )
        };
        for (ox, oy, a) in spreads {
            let sr = RectF::new(r.x - ox, r.y + oy, r.w + ox * 2.0, r.h);
            p.fill_rounded_rect(sr, radius + ox, base.with_alpha(base.a * a));
        }
    }
    p.fill_rounded_rect(r, radius, pal.surface_card);
    if !pal.is_high_contrast && r.w > radius * 1.6 {
        let hx = r.x + radius * 0.65;
        let hw = r.right() - radius * 0.65;
        p.draw_line(
            hx,
            r.y + 0.75,
            hw,
            r.y + 0.75,
            pal.card_top_highlight,
            1.0,
            false,
        );
    }
    p.stroke_rounded_rect(
        r,
        radius,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
}

/// Draws an elevated Atelier active card with whisper hairline, soft ambient top-left glow,
/// and either a delicate `2.5 DIP` left active accent bar (list/widget cards) or a refined
/// `1.5 DIP` luminous rim (selection gallery cards).
pub fn draw_atelier_selected_card(
    p: &Painter<'_>,
    r: RectF,
    radius: f32,
    pal: &StudioPalette,
    show_left_bar: bool,
) {
    if r.is_empty() {
        return;
    }
    draw_elevated_card(p, r, radius, pal, false);
    if pal.is_high_contrast {
        p.stroke_rounded_rect(r, radius, pal.outline_strong, 1.75, false);
        return;
    }
    let clipped = p.push_rounded_clip(r, radius);
    let glow_a = if pal.is_light { 0.045 } else { 0.065 };
    p.fill_radial_glow(
        r.x + 28.0,
        r.y + 22.0,
        (r.w * 0.48).max(76.0),
        (r.h * 0.90).max(52.0),
        pal.primary.with_alpha(glow_a),
    );
    if show_left_bar {
        let inset_v = (r.h * 0.16).clamp(10.0, 14.0);
        let bar = RectF::new(
            r.x + 1.5,
            r.y + inset_v,
            2.5,
            (r.h - inset_v * 2.0).max(12.0),
        );
        p.fill_rounded_rect(
            bar,
            1.25,
            pal.primary
                .with_alpha(if pal.is_light { 0.78 } else { 0.85 }),
        );
    }
    if clipped {
        p.pop_rounded_clip();
    }
    if !show_left_bar {
        p.stroke_rounded_rect(
            r,
            radius,
            pal.primary
                .with_alpha(if pal.is_light { 0.56 } else { 0.64 }),
            1.5,
            false,
        );
    }
}

/// Draws a frosted circular checkmark badge anchored in the top-right corner of selected cards.
pub fn draw_frosted_checkmark_badge(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    radius: f32,
    pal: &StudioPalette,
) {
    let (bg, rim, ico) = if pal.is_high_contrast {
        (pal.primary, pal.outline_strong, pal.on_primary)
    } else if pal.is_light {
        (
            Color::WHITE.with_alpha(0.88),
            pal.primary.with_alpha(0.72),
            pal.primary,
        )
    } else {
        (
            Color::rgba(9, 12, 20, 0.58),
            pal.primary.with_alpha(0.78),
            Color::WHITE,
        )
    };
    p.fill_circle(cx, cy, radius, bg);
    p.stroke_circle(cx, cy, radius, rim, 1.1, false);
    p.draw_icon(IconKind::Check, cx, cy, (radius * 1.12).max(8.0), ico);
}

/// Draws a frosted semantic icon medallion (`size x size` squircle) with guaranteed contrast.
// Painter primitives carry explicit geometry, state, and palette parameters without wrapper structs.
#[allow(clippy::too_many_arguments)]
pub fn draw_icon_medallion(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    size: f32,
    icon: IconKind,
    hue: MedallionHue,
    active: bool,
    pal: &StudioPalette,
) {
    let half = size * 0.5;
    let rect = RectF::new(cx - half, cy - half, size, size);
    let rad = (size * 0.30).clamp(5.0, 10.0);
    let tint = hue.resolve(pal);
    let (bg_a, rim_a) = if pal.is_high_contrast {
        (0.0, 1.0)
    } else if active {
        if pal.is_light {
            (0.11, 0.24)
        } else {
            (0.15, 0.28)
        }
    } else if pal.is_light {
        (0.065, 0.14)
    } else {
        (0.09, 0.18)
    };
    let bg = if pal.is_high_contrast {
        pal.surface_card_inset
    } else {
        composite_over(tint.with_alpha(bg_a), pal.surface_card)
    };
    let rim = if pal.is_high_contrast {
        pal.outline_strong
    } else {
        tint.with_alpha(rim_a)
    };
    let ico = if pal.is_high_contrast {
        pal.text_primary
    } else if active {
        ensure_min_contrast(tint, bg, 4.5)
    } else {
        ensure_min_contrast(tint.lerp(pal.text_secondary, 0.42), bg, 4.5)
    };
    p.fill_rounded_rect(rect, rad, bg);
    p.stroke_rounded_rect(
        rect,
        rad,
        rim,
        if pal.is_high_contrast { 1.25 } else { 0.85 },
        false,
    );
    p.draw_icon(icon, cx, cy, (size * 0.50).clamp(11.0, 16.0), ico);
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
        (
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.primary.with_alpha(0.68)
            },
            if pal.is_high_contrast { 1.75 } else { 1.5 },
        )
    } else if hovered {
        (pal.outline_strong, 1.1)
    } else {
        (pal.outline_variant, 1.0)
    };
    p.stroke_rounded_rect(r, radius, border, width, false);
}

/// Draws a full-pill selectable filter/choice chip with calm tinted selection states.
// Stateless D2D painter helper accepting rect, state, palette, DPI, and shared text cache directly.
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
            pal.chip_selected_fill.with_alpha(alpha),
            pal.chip_selected_border.with_alpha(alpha),
            if pal.is_high_contrast { 1.5 } else { 1.0 },
            pal.chip_selected_ink.with_alpha(alpha),
        )
    } else {
        let base = match state {
            InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.05),
            InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.10),
            _ => {
                if pal.is_high_contrast {
                    pal.surface_card_inset
                } else if pal.is_light {
                    pal.surface_card_inset.with_alpha(0.58)
                } else {
                    pal.surface_card_inset.with_alpha(0.76)
                }
            }
        };
        let (bcol, bw) = match state {
            InteractionState::Hover | InteractionState::Pressed => (pal.outline_strong, 1.0),
            _ => (
                pal.outline_variant,
                if pal.is_high_contrast { 1.5 } else { 0.85 },
            ),
        };
        (
            base.with_alpha(base.a * alpha),
            bcol.with_alpha(bcol.a * alpha),
            bw,
            pal.text_secondary
                .lerp(
                    pal.text_primary,
                    if state == InteractionState::Hover {
                        1.0
                    } else {
                        0.65
                    },
                )
                .with_alpha(alpha),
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

/// Draws a full-pill status badge using `success_container` or `warning_container`.
// Stateless D2D painter helper accepting rect, badge copy, icon, palette, DPI, and text cache directly.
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
                pal.success.with_alpha(0.20)
            },
        )
    } else {
        (
            pal.warning_container,
            pal.on_warning_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.warning.with_alpha(0.24)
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
