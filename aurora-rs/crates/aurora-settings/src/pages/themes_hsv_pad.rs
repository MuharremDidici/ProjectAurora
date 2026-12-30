//! Reusable 2D HSV pad (`rounded-12`), rainbow Hue bar (full-pill), and Material 3 live WCAG
//! readability meter strip for **Bağımsız Renk Özelleştirici** (`themes_hsv_tab.rs`).

use aurora_core::Color;
use aurora_design::{
    composite_over, ensure_min_contrast, ContrastTier, InteractionState, TypeRole,
};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::hsv::{bar_x_from_hue, hsv_to_color, pad_point_from_sv, HsvColor, WcagBadgeSummary};
use crate::pages::rows::PageCtx;
use crate::studio_palette::StudioRadii;

/// Renders the full-width Material 3 WCAG readability meter strip with an example primary pill.
pub(crate) fn render_readability_meter_strip(ctx: &mut PageCtx<'_, '_>, rect: RectF) {
    let pal = ctx.palette();
    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let (bg, fg, border) = if wcag.passes_v9_contract {
        (
            pal.success_container,
            pal.on_success_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.success.with_alpha(0.30)
            },
        )
    } else {
        (
            pal.warning_container,
            pal.on_warning_container,
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.warning.with_alpha(0.34)
            },
        )
    };
    let grade_tr = match wcag.primary_tier {
        ContrastTier::Aaa => "Mükemmel",
        ContrastTier::Aa => "İyi",
        _ => "Düşük",
    };
    let label = format!(
        "Okunabilirlik: {grade_tr} · {} {:.1}:1",
        wcag.primary_tier.as_badge(),
        wcag.report.primary_on_surface1
    );

    let rad = rect.h * 0.5;
    ctx.painter.fill_rounded_rect(rect, rad, bg);
    ctx.painter.stroke_rounded_rect(
        rect,
        rad,
        border,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
    ctx.painter
        .draw_icon(IconKind::Check, rect.x + 14.0, rect.center_y(), 12.0, fg);

    let proof_w = if rect.w >= 360.0 { 92.0 } else { 0.0 };
    let text_w = (rect.w - 40.0 - proof_w).max(120.0);
    ctx.painter.draw_text_role(
        &label,
        RectF::new(rect.x + 27.0, rect.y, text_w, rect.h),
        TypeRole::Control,
        fg,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    if proof_w > 0.0 {
        let proof = RectF::new(
            rect.right() - proof_w - 5.0,
            rect.y + 4.0,
            proof_w,
            rect.h - 8.0,
        );
        ctx.painter
            .fill_rounded_rect(proof, proof.h * 0.5, pal.chip_selected_fill);
        ctx.painter
            .stroke_rounded_rect(proof, proof.h * 0.5, pal.chip_selected_border, 1.0, false);
        ctx.painter.draw_text_role(
            "Örnek Buton",
            proof,
            TypeRole::MicroBadge,
            pal.chip_selected_ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
}

/// Renders the smooth 2D Saturation/Value gradient pad (`rounded-12`) with live crosshair handle.
pub(crate) fn draw_hsv_sv_pad(ctx: &PageCtx<'_, '_>, pad: RectF, hsv: HsvColor) {
    let pal = ctx.palette();
    let rad = StudioRadii::NESTED_CARD;
    let clipped = ctx.painter.push_rounded_clip(pad, rad);
    ctx.painter
        .fill_linear_gradient_rounded(pad, 0.0, Color::WHITE, hsv.pure_hue_color(), false);
    ctx.painter.fill_linear_gradient_rounded(
        pad,
        0.0,
        Color::BLACK.with_alpha(0.0),
        Color::BLACK,
        true,
    );
    if clipped {
        ctx.painter.pop_rounded_clip();
    }
    ctx.painter
        .stroke_rounded_rect(pad, rad, pal.outline_variant, 1.0, false);

    let (cx, cy) = pad_point_from_sv(pad, hsv.s, hsv.v);
    ctx.painter
        .stroke_circle(cx, cy, 6.8, Color::BLACK.with_alpha(0.65), 2.0, false);
    ctx.painter
        .stroke_circle(cx, cy, 5.6, Color::WHITE, 1.8, false);
}

/// Renders the 6-segment continuous Hue spectrum bar (full-pill) with circular thumb.
pub(crate) fn draw_hsv_hue_bar(ctx: &PageCtx<'_, '_>, bar: RectF, h_deg: f32) {
    let pal = ctx.palette();
    let clipped = ctx.painter.push_rounded_clip(bar, bar.h * 0.5);
    let sw = bar.w / 6.0;
    for i in 0..6 {
        let h0 = i as f32 * 60.0;
        let h1 = (i + 1) as f32 * 60.0;
        let seg = RectF::new(bar.x + i as f32 * sw, bar.y, sw + 0.75, bar.h);
        ctx.painter.fill_linear_gradient_rounded(
            seg,
            0.0,
            hsv_to_color(HsvColor::new(h0, 1.0, 1.0)),
            hsv_to_color(HsvColor::new(h1, 1.0, 1.0)),
            false,
        );
    }
    if clipped {
        ctx.painter.pop_rounded_clip();
    }
    ctx.painter
        .stroke_rounded_rect(bar, bar.h * 0.5, pal.outline_variant, 1.0, false);

    let hx = bar_x_from_hue(bar, h_deg).clamp(bar.x + 7.0, bar.right() - 7.0);
    ctx.painter
        .fill_circle(hx, bar.center_y(), 7.0, Color::WHITE);
    ctx.painter.stroke_circle(
        hx,
        bar.center_y(),
        7.0,
        Color::BLACK.with_alpha(0.55),
        1.4,
        false,
    );
}

/// Draws a calm secondary tonal pill (with accent icon) or quiet ghost pill for HSV actions.
pub(crate) fn draw_hsv_action_chip(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    target: StudioHitTarget,
    label: &str,
    accented: bool,
) {
    let pal = ctx.palette();
    let st = ctx.interaction(target, false);
    let rad = rect.h * 0.5;
    let (fill, border, ink) = if accented {
        let base_a = if pal.is_light { 0.065 } else { 0.095 };
        let soft_fill = composite_over(pal.primary.with_alpha(base_a), pal.surface_card_inset);
        let fill = if pal.is_high_contrast {
            pal.surface_card_inset
        } else if st == InteractionState::Hover {
            composite_over(
                pal.primary.with_alpha(base_a + 0.045),
                pal.surface_card_inset,
            )
        } else {
            soft_fill
        };
        let border = if pal.is_high_contrast {
            pal.outline_strong
        } else if st == InteractionState::Hover {
            pal.primary.with_alpha(0.36)
        } else {
            pal.primary
                .with_alpha(if pal.is_light { 0.22 } else { 0.26 })
        };
        let ink = if pal.is_high_contrast {
            pal.text_primary
        } else {
            ensure_min_contrast(
                pal.primary
                    .lerp(pal.text_primary, if pal.is_light { 0.36 } else { 0.42 }),
                fill,
                4.5,
            )
        };
        (fill, border, ink)
    } else {
        (
            if st == InteractionState::Hover {
                pal.surface_card_inset.lerp(pal.text_primary, 0.06)
            } else {
                pal.surface_card_inset
                    .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.58 })
            },
            if st == InteractionState::Hover {
                pal.outline_strong
            } else {
                pal.outline_variant
            },
            pal.text_primary,
        )
    };
    ctx.painter.fill_rounded_rect(rect, rad, fill);
    ctx.painter.stroke_rounded_rect(
        rect,
        rad,
        border,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(rect, rad, ctx.theme);
    }
    if accented {
        let icon_col = if pal.is_high_contrast {
            pal.on_primary
        } else {
            pal.primary
        };
        ctx.painter.draw_icon(
            IconKind::Sparkles,
            rect.x + 15.0,
            rect.center_y(),
            11.5,
            icon_col,
        );
        let tr = RectF::new(rect.x + 24.0, rect.y, (rect.w - 32.0).max(16.0), rect.h);
        ctx.painter.draw_text_role(
            label,
            tr,
            TypeRole::Control,
            ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    } else {
        ctx.painter.draw_text_role(
            label,
            rect,
            TypeRole::Control,
            ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
    ctx.push_node(target, rect, A11yRole::Button, label, None, false);
}
