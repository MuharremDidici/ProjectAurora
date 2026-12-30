//! Calm editorial Settings Studio card, tile, pill chip, and status badge drawing primitives.

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::studio_palette::StudioPalette;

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

/// Draws a full-pill selectable filter/choice chip with calm tinted selection states.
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
            InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.06),
            InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.11),
            _ => pal
                .surface_card_inset
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.85 }),
        };
        let (bcol, bw) = match state {
            InteractionState::Hover | InteractionState::Pressed => (pal.outline_strong, 1.0),
            _ => (
                pal.outline_variant.with_alpha(if pal.is_high_contrast {
                    1.0
                } else {
                    pal.outline_variant.a * 0.72
                }),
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
