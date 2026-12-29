//! Reusable 2D HSV pad, rainbow Hue bar, and live WCAG readability meter strip
//! for **Bölüm 3 — Bağımsız Renk Özelleştirici** (`themes_hsv_tab.rs`).

use aurora_core::Color;
use aurora_design::{ContrastTier, TypeRole};
use aurora_render::{IconKind, RectF, TextAlign};

use crate::hsv::{bar_x_from_hue, hsv_to_color, pad_point_from_sv, HsvColor, WcagBadgeSummary};
use crate::pages::rows::PageCtx;

/// Renders the full-width live WCAG readability meter strip with an active example button chip.
pub(crate) fn render_readability_meter_strip(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    is_light: bool,
) {
    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let status_col = if wcag.passes_v9_contract {
        ctx.theme.state_success
    } else {
        ctx.theme.state_warning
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

    ctx.painter.fill_rounded_rect(
        rect,
        8.5,
        status_col.with_alpha(if is_light { 0.12 } else { 0.15 }),
    );
    ctx.painter
        .stroke_rounded_rect(rect, 8.5, status_col.with_alpha(0.75), 1.1, false);
    ctx.painter.draw_icon(
        IconKind::Check,
        rect.x + 15.0,
        rect.center_y(),
        13.0,
        status_col,
    );

    let proof_w = if rect.w >= 460.0 { 112.0 } else { 0.0 };
    let text_w = (rect.w - 38.0 - proof_w).max(160.0);
    ctx.painter.draw_text_role(
        &label,
        RectF::new(rect.x + 28.0, rect.y, text_w, rect.h),
        TypeRole::Control,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    if proof_w > 0.0 {
        let proof = RectF::new(
            rect.right() - proof_w - 6.0,
            rect.y + 5.0,
            proof_w,
            rect.h - 10.0,
        );
        ctx.painter
            .fill_rounded_rect(proof, 6.5, ctx.theme.accent_primary);
        ctx.painter.draw_text_role(
            "Örnek Buton",
            proof,
            TypeRole::MicroBadge,
            ctx.theme.accent_ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
}

/// Renders the smooth 2D Saturation/Value gradient pad with live crosshair indicator.
pub(crate) fn draw_hsv_sv_pad(ctx: &PageCtx<'_, '_>, pad: RectF, hsv: HsvColor) {
    let clipped = ctx.painter.push_rounded_clip(pad, 8.0);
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
        .stroke_rounded_rect(pad, 8.0, ctx.theme.border_strong, 1.0, false);

    let (cx, cy) = pad_point_from_sv(pad, hsv.s, hsv.v);
    ctx.painter
        .stroke_circle(cx, cy, 6.8, Color::BLACK.with_alpha(0.65), 2.0, false);
    ctx.painter
        .stroke_circle(cx, cy, 5.6, Color::WHITE, 1.8, false);
}

/// Renders the 6-segment continuous Hue spectrum bar with circular thumb.
pub(crate) fn draw_hsv_hue_bar(ctx: &PageCtx<'_, '_>, bar: RectF, h_deg: f32) {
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
        .stroke_rounded_rect(bar, bar.h * 0.5, ctx.theme.border_subtle, 1.0, false);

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
