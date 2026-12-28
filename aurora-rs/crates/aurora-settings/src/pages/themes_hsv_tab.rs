//! Sub-tab 3 (**Özel Renk (2B HSV)**) of **Temalar ve Optik**:
//! Uncrowded 2D HSV picker + Hue spectrum bar + `Duvar Kağıdından Al` + plain-Turkish
//! readability status (`Okunaklılık: Mükemmel · AAA 16.5:1`) + `Varsayılan Renklere Dön`.

use aurora_core::Color;
use aurora_design::{classify_contrast, ContrastTier, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::hsv::{bar_x_from_hue, hsv_to_color, pad_point_from_sv, HsvColor, WcagBadgeSummary};
use crate::model::ColorSlot;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;

/// Sub-tab 3: **Özel Renk (2B HSV)**
pub(crate) fn render_custom_colors_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let y = render_live_preview_stage(ctx, start_y, 134.0);
    let x = ctx.content_x();
    let w = ctx.content_w();
    let two_col = w >= 640.0;
    let gap = 24.0_f32;
    let left_w = if two_col { (w - gap) * 0.54 } else { w };
    let right_x = if two_col { x + left_w + gap } else { x };
    let right_w = if two_col { w - left_w - gap } else { w };

    let left_end = render_hsv_picker_column(ctx, x, y, left_w);
    if two_col {
        let div_x = x + left_w + gap * 0.5;
        ctx.painter.draw_hairline_divider(
            div_x,
            y + 4.0,
            div_x,
            left_end - 8.0,
            ctx.theme,
            ctx.dpi_scale,
        );
        let right_end = render_readability_column(ctx, right_x, y, right_w);
        left_end.max(right_end)
    } else {
        render_readability_column(ctx, right_x, left_end + 14.0, right_w)
    }
}

fn render_hsv_picker_column(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32) -> f32 {
    ctx.painter.draw_text_role(
        "Değiştirmek istediğiniz rengi seçin",
        RectF::new(x, y, w, 18.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let slot_gap = 6.0_f32;
    let slot_w = (w - slot_gap * 3.0) / 4.0;
    for (i, &slot) in ColorSlot::ALL.iter().enumerate() {
        let sr = RectF::new(x + i as f32 * (slot_w + slot_gap), y + 24.0, slot_w, 26.0);
        let active = ctx.state.hsv_slot == slot;
        let target = StudioHitTarget::SelectColorSlot(slot);
        let st = ctx.interaction(target, active);
        if active {
            ctx.painter
                .fill_rounded_rect(sr, 7.0, ctx.theme.accent_primary);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(sr, 7.0, st, false, ctx.theme);
        }
        ctx.painter.draw_text_role(
            slot.label_tr(),
            sr,
            TypeRole::ChipSecondary,
            if active {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_primary
            },
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, sr, A11yRole::TabItem, slot.label_tr(), None, active);
    }

    let pad_r = RectF::new(x, y + 60.0, w, 138.0);
    draw_hsv_sv_pad(ctx, pad_r, ctx.state.hsv);
    ctx.push_node(
        StudioHitTarget::HsvSvPad,
        pad_r,
        A11yRole::Slider,
        "2B Renk Doygunluğu ve Parlaklığı",
        Some(ctx.state.hsv.to_hex()),
        false,
    );

    let hue_r = RectF::new(x, pad_r.bottom() + 12.0, w, 18.0);
    draw_hsv_hue_bar(ctx, hue_r, ctx.state.hsv.h_deg);
    ctx.push_node(
        StudioHitTarget::HsvHueBar,
        hue_r.outset(0.0, 5.0),
        A11yRole::Slider,
        "Renk Tonu Çubuğu",
        Some(format!("{:.0}°", ctx.state.hsv.h_deg)),
        false,
    );

    let row_y = hue_r.bottom() + 14.0;
    let sw_r = RectF::new(x, row_y + 3.0, 24.0, 24.0);
    ctx.painter
        .fill_rounded_rect(sw_r, 6.0, ctx.state.hsv.to_color());
    ctx.painter
        .stroke_rounded_rect(sw_r, 6.0, ctx.theme.border_strong, 1.0, false);
    ctx.painter.draw_text_role(
        &ctx.state.hsv.to_hex(),
        RectF::new(sw_r.right() + 8.0, row_y + 3.0, 74.0, 24.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let wp_btn = RectF::new(x + w - 148.0, row_y, 148.0, 30.0);
    let wp_st = ctx.interaction(StudioHitTarget::ExtractWallpaperAccent, false);
    let wp_style = ctx
        .painter
        .draw_interaction_frame(wp_btn, 7.5, wp_st, true, ctx.theme);
    ctx.painter.draw_text_role(
        "Duvar Kağıdından Al",
        wp_btn,
        TypeRole::Control,
        wp_style.ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        StudioHitTarget::ExtractWallpaperAccent,
        wp_btn,
        A11yRole::Button,
        "Duvar Kağıdından Al",
        None,
        false,
    );

    let rst_y = wp_btn.bottom() + 10.0;
    let rst_btn = RectF::new(x, rst_y, w, 30.0);
    let rst_st = ctx.interaction(StudioHitTarget::ResetCustomColors, false);
    let rst_style = ctx
        .painter
        .draw_interaction_frame(rst_btn, 7.5, rst_st, false, ctx.theme);
    ctx.painter.draw_text_role(
        "Varsayılan Renklere Dön",
        rst_btn,
        TypeRole::Control,
        rst_style.ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        StudioHitTarget::ResetCustomColors,
        rst_btn,
        A11yRole::Button,
        "Varsayılan Renklere Dön",
        None,
        false,
    );

    rst_btn.bottom() + 8.0
}

fn render_readability_column(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32) -> f32 {
    ctx.painter.draw_text_role(
        "Canlı Okunaklılık Kontrolü",
        RectF::new(x, y, w, 18.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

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
    let headline = format!(
        "Okunaklılık: {grade_tr} · {} {:.1}:1",
        wcag.primary_tier.as_badge(),
        wcag.report.primary_on_surface1
    );
    let subline = if wcag.passes_v9_contract {
        "Yazılar ve butonlar bu renkle net okunur."
    } else {
        "Daha rahat okuma için rengi biraz açın veya koyulaştırın."
    };

    let banner = RectF::new(x, y + 24.0, w, 54.0);
    ctx.painter
        .fill_rounded_rect(banner, 10.0, status_col.with_alpha(0.16));
    ctx.painter
        .stroke_rounded_rect(banner, 10.0, status_col, 1.3, false);
    ctx.painter.draw_icon(
        IconKind::Check,
        banner.x + 16.0,
        banner.y + 19.0,
        14.0,
        status_col,
    );
    ctx.painter.draw_text_role(
        &headline,
        RectF::new(banner.x + 32.0, banner.y + 8.0, banner.w - 40.0, 19.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        subline,
        RectF::new(banner.x + 32.0, banner.y + 28.0, banner.w - 40.0, 18.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let mut cy = banner.bottom() + 14.0;
    for &(label, ratio) in &[
        ("Ana Yazı Okunaklılığı", wcag.report.primary_on_surface1),
        ("Yardımcı Yazılar", wcag.report.secondary_on_surface2),
        ("Vurgu Buton Yazısı", wcag.report.accent_ink_on_accent),
        ("Klavye Odak Çerçevesi", wcag.report.focus_on_surface1),
    ] {
        let tier = classify_contrast(ratio);
        let desc = format!("{ratio:.1}:1 ({})", tier.as_badge());
        ctx.painter.draw_text_role(
            label,
            RectF::new(x, cy, w - 102.0, 20.0),
            TypeRole::Control,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            &desc,
            RectF::new(x + w - 102.0, cy, 102.0, 20.0),
            TypeRole::ControlNumeric,
            ctx.theme.text_primary,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        cy += 28.0;
    }

    let proof = RectF::new(x, cy + 8.0, w, 34.0);
    ctx.painter
        .fill_rounded_rect(proof, 8.0, ctx.theme.accent_primary);
    ctx.painter.draw_text_role(
        "Örnek Aktif Buton · Metin böyle görünür",
        proof,
        TypeRole::RowTitle,
        ctx.theme.accent_ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    proof.bottom() + 8.0
}

fn draw_hsv_sv_pad(ctx: &PageCtx<'_, '_>, pad: RectF, hsv: HsvColor) {
    let clipped = ctx.painter.push_rounded_clip(pad, 9.0);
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
        .stroke_rounded_rect(pad, 9.0, ctx.theme.border_strong, 1.0, false);

    let (cx, cy) = pad_point_from_sv(pad, hsv.s, hsv.v);
    ctx.painter
        .stroke_circle(cx, cy, 7.0, Color::BLACK.with_alpha(0.65), 2.2, false);
    ctx.painter
        .stroke_circle(cx, cy, 6.0, Color::WHITE, 2.0, false);
}

fn draw_hsv_hue_bar(ctx: &PageCtx<'_, '_>, bar: RectF, h_deg: f32) {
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
        .fill_circle(hx, bar.center_y(), 7.5, Color::WHITE);
    ctx.painter.stroke_circle(
        hx,
        bar.center_y(),
        7.5,
        Color::BLACK.with_alpha(0.55),
        1.5,
        false,
    );
}
