//! Independent **Kontrast Güçlendirme** control rendered inside **Cam ve Materyal**:
//! `Standart (%0)` · `Yüksek (%50)` · `Maksimum (%100)` quick pills + smooth slider `0%..100%`
//! + live WCAG AAA/AA readability ratio badge.

use aurora_design::{InteractionState, MaterialKind, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::hsv::WcagBadgeSummary;
use crate::pages::rows::PageCtx;

const CONTRAST_PRESETS: [(&str, u8, f32); 3] = [
    ("Standart", 0, 0.0),
    ("Yüksek", 1, 0.5),
    ("Maksimum", 2, 1.0),
];

/// Renders the independent **Kontrast Güçlendirme** panel and returns the next Y coordinate.
pub(crate) fn draw_contrast_boost_section(
    ctx: &mut PageCtx<'_, '_>,
    y: f32,
    is_light: bool,
) -> f32 {
    let (x, w) = (ctx.content_x(), ctx.content_w());
    let boost = ctx.state.prefs.theme_contrast_boost.clamp(0.0, 1.0);
    let boost_pct = (boost * 100.0).round() as u32;
    let exact_preset: Option<u8> = if boost_pct == 0 {
        Some(0)
    } else if (48..=52).contains(&boost_pct) {
        Some(1)
    } else if boost_pct == 100 {
        Some(2)
    } else {
        None
    };
    let stacked = w < 610.0;
    let card = RectF::new(x, y, w, if stacked { 114.0 } else { 80.0 });
    let hl = ctx.state.highlighted_setting_id.as_deref() == Some("theme-contrast-boost");
    let bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 11.0, bg);
    ctx.painter.stroke_rounded_rect(
        card,
        11.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_subtle
        },
        if hl { 1.4 } else { 1.0 },
        false,
    );

    // Top row: Title + live WCAG ratio badge
    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let wcag_col = if wcag.passes_v9_contract {
        ctx.theme.state_success
    } else {
        ctx.theme.state_warning
    };
    let wb = RectF::new(card.right() - 144.0, card.y + 8.0, 132.0, 22.0);
    ctx.painter.fill_rounded_rect(
        wb,
        7.0,
        wcag_col.with_alpha(if is_light { 0.14 } else { 0.18 }),
    );
    ctx.painter
        .stroke_rounded_rect(wb, 7.0, wcag_col.with_alpha(0.72), 1.0, false);
    ctx.painter
        .fill_circle(wb.x + 11.0, wb.center_y(), 3.2, wcag_col);
    ctx.painter.draw_text_role(
        &wcag.studio_badge_text(),
        RectF::new(wb.x + 18.0, wb.y, wb.w - 22.0, wb.h),
        TypeRole::MicroBadge,
        if is_light {
            ctx.theme.text_primary
        } else {
            wcag_col
        },
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Kontrast Güçlendirme",
        RectF::new(card.x + 12.0, card.y + 8.0, (w - 168.0).max(160.0), 19.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if boost > 0.005 {
        let border_dip = ctx.theme.material.border_width_dip.max(1.0 + boost * 0.65);
        let live_note = format!(
            "Canlı etki: Metin {:.1}:1 ({}) · İkincil {:.1}:1 · Kenarlık {:.2} DIP",
            wcag.report.primary_on_surface1,
            wcag.primary_tier.as_badge(),
            wcag.report.secondary_on_surface2,
            border_dip
        );
        ctx.painter
            .fill_circle(card.x + 15.0, card.y + 34.0, 3.0, ctx.theme.accent_primary);
        ctx.painter.draw_text_role(
            &live_note,
            RectF::new(card.x + 23.0, card.y + 26.0, (w - 36.0).max(180.0), 16.0),
            TypeRole::Caption,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    } else {
        ctx.painter.draw_text_role(
            "Herhangi bir temada metin, yüzey ve kenar netliğini bağımsız olarak artırın.",
            RectF::new(card.x + 12.0, card.y + 26.0, (w - 24.0).max(180.0), 16.0),
            TypeRole::Caption,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    // Quick presets (`Standart` / `Yüksek` / `Maksimum`) + smooth slider (`0%..100%`)
    let ctrl_y = card.y + 44.0;
    let pills_box = RectF::new(
        card.x + 12.0,
        ctrl_y,
        if stacked { w - 24.0 } else { 258.0 },
        27.0,
    );
    ctx.painter.fill_rounded_rect(
        pills_box,
        8.0,
        if is_light {
            ctx.theme.surface2
        } else {
            ctx.theme.surface_recessed
        },
    );
    ctx.painter
        .stroke_rounded_rect(pills_box, 8.0, ctx.theme.border_subtle, 1.0, false);

    let p_inner = pills_box.inset(2.0, 2.0);
    let seg_w = (p_inner.w - 6.0) / 3.0;
    for (i, &(label, preset_idx, _target_val)) in CONTRAST_PRESETS.iter().enumerate() {
        let sr = RectF::new(
            p_inner.x + i as f32 * (seg_w + 3.0),
            p_inner.y,
            seg_w,
            p_inner.h,
        );
        let selected = exact_preset == Some(preset_idx);
        let target = StudioHitTarget::SetContrastPreset(preset_idx);
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter
                .fill_rounded_rect(sr, 6.0, ctx.theme.accent_primary);
        } else if st == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(sr, 6.0, ctx.theme.control_hover);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, 6.0, ctx.theme);
        }
        ctx.painter.draw_text_role(
            label,
            sr,
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            if selected {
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
        ctx.push_node(target, sr, A11yRole::TabItem, label, None, selected);
    }

    let (sl_x, sl_y, sl_w) = if stacked {
        (card.x + 12.0, ctrl_y + 36.0, w - 24.0)
    } else {
        (
            pills_box.right() + 16.0,
            ctrl_y + 5.0,
            (card.right() - 12.0 - (pills_box.right() + 16.0)).max(120.0),
        )
    };
    let readout_w = 112.0_f32;
    let slider_r = RectF::new(sl_x, sl_y, (sl_w - readout_w - 8.0).max(72.0), 18.0);
    let sl_st = ctx.interaction(StudioHitTarget::ContrastSlider, false);
    ctx.painter.draw_slider(slider_r, boost, sl_st, ctx.theme);
    let readout = match exact_preset {
        Some(0) => "%0 · Standart".to_string(),
        Some(1) => format!("%{boost_pct} · Yüksek"),
        Some(2) => "%100 · Maksimum".to_string(),
        _ => format!("%{boost_pct} · Özel"),
    };
    let ro_rect = RectF::new(slider_r.right() + 8.0, sl_y - 2.0, readout_w, 22.0);
    if exact_preset.is_none() {
        ctx.painter
            .fill_rounded_rect(ro_rect, 6.0, ctx.theme.accent_soft);
        ctx.painter.stroke_rounded_rect(
            ro_rect,
            6.0,
            ctx.theme.accent_primary.with_alpha(0.60),
            1.0,
            false,
        );
    }
    ctx.painter.draw_text_role(
        &readout,
        ro_rect,
        TypeRole::ControlNumeric,
        ctx.theme.text_primary,
        if exact_preset.is_none() {
            TextAlign::Center
        } else {
            TextAlign::Right
        },
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        StudioHitTarget::ContrastSlider,
        slider_r.outset(2.0, 5.0),
        A11yRole::Slider,
        "Kontrast Güçlendirme",
        Some(readout),
        false,
    );
    card.bottom() + 6.0
}

/// Renders the compact side-by-side **Yüzey Opaklığı (%50–%100)** and **Cam Bulanıklığı (0–32 DIP)** card.
pub(crate) fn render_opacity_and_blur_card(
    ctx: &mut PageCtx<'_, '_>,
    y: f32,
    is_light: bool,
) -> f32 {
    let (x, w) = (ctx.content_x(), ctx.content_w());
    let pad = 10.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);
    let side_by_side = inner_w >= 540.0;
    let card_h = if side_by_side { 66.0 } else { 128.0 };
    let card = RectF::new(x, y, w, card_h);

    let hl = matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("surface-opacity" | "blur-sigma")
    );
    let bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 11.0, bg);
    ctx.painter.stroke_rounded_rect(
        card,
        11.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_subtle
        },
        if hl { 1.4 } else { 1.0 },
        false,
    );

    let is_hc =
        ctx.theme.is_high_contrast || ctx.state.active_material == MaterialKind::ForcedHighContrast;
    let is_opaque_mat = matches!(
        ctx.state.active_material,
        MaterialKind::PorcelainMatte | MaterialKind::OledInk
    );

    let op_val = ctx.state.surface_opacity.clamp(0.35, 1.0);
    let op_pct = (op_val * 100.0).round() as u32;
    let op_frac = ((op_val - 0.50) / 0.50).clamp(0.0, 1.0);
    let op_readout = if is_hc {
        "%100 · Sabit".to_string()
    } else if is_opaque_mat {
        format!("%{op_pct} · Opak")
    } else {
        format!("%{op_pct}")
    };
    let op_cue = if is_hc {
        "Yüksek Kontrast — sabit tam opak yüzey"
    } else if is_opaque_mat {
        "Opak materyal — <%93 kaydırarak cam aç"
    } else if ctx.state.user_overrides.colors.surface_opacity.is_some() {
        "%50–%100 · Özel yüzey opaklığı (canlı)"
    } else {
        "%50–%100 · Materyal varsayılanı (canlı)"
    };

    let blur_val = if is_opaque_mat || is_hc {
        0.0
    } else {
        ctx.state.blur_sigma.clamp(0.0, 32.0)
    };
    let blur_frac = (blur_val / 32.0).clamp(0.0, 1.0);
    let blur_dip = blur_val.round() as u32;
    let blur_readout = if is_hc {
        "0 DIP · Sabit".to_string()
    } else if is_opaque_mat {
        "0 DIP · Opak".to_string()
    } else {
        format!("{blur_dip} DIP")
    };
    let blur_cue = if is_hc {
        "0 DIP (Yüksek Kontrast — bulanıklık kapalı)"
    } else if is_opaque_mat {
        "0 DIP (Opak — kaydırarak cam aç)"
    } else if blur_val <= 0.5 {
        "0 DIP · Saf berrak cam (bulanıklık kapalı)"
    } else {
        "0–32 DIP · Canlı GPU arka plan bulanıklığı"
    };

    if side_by_side {
        let gap = 24.0_f32;
        let col_w = (inner_w - gap) * 0.5;
        let left_r = RectF::new(inner_x, y + 6.0, col_w, 53.0);
        let right_r = RectF::new(inner_x + col_w + gap, y + 6.0, col_w, 53.0);
        let div_x = inner_x + col_w + gap * 0.5;
        ctx.painter.draw_hairline_divider(
            div_x,
            y + 7.0,
            div_x,
            card.bottom() - 7.0,
            ctx.theme,
            ctx.dpi_scale,
        );
        draw_compact_slider_cell(
            ctx,
            left_r,
            "Yüzey Opaklığı",
            op_cue,
            op_frac,
            &op_readout,
            is_opaque_mat || is_hc,
            StudioHitTarget::OpacitySlider,
        );
        draw_compact_slider_cell(
            ctx,
            right_r,
            "Cam Bulanıklığı",
            blur_cue,
            blur_frac,
            &blur_readout,
            is_opaque_mat || is_hc,
            StudioHitTarget::BlurSlider,
        );
    } else {
        let top_r = RectF::new(inner_x, y + 6.0, inner_w, 53.0);
        let bot_r = RectF::new(inner_x, y + 69.0, inner_w, 53.0);
        ctx.painter.draw_hairline_divider(
            inner_x,
            y + 63.0,
            inner_x + inner_w,
            y + 63.0,
            ctx.theme,
            ctx.dpi_scale,
        );
        draw_compact_slider_cell(
            ctx,
            top_r,
            "Yüzey Opaklığı",
            op_cue,
            op_frac,
            &op_readout,
            is_opaque_mat || is_hc,
            StudioHitTarget::OpacitySlider,
        );
        draw_compact_slider_cell(
            ctx,
            bot_r,
            "Cam Bulanıklığı",
            blur_cue,
            blur_frac,
            &blur_readout,
            is_opaque_mat || is_hc,
            StudioHitTarget::BlurSlider,
        );
    }

    card.bottom() + 6.0
}

#[allow(clippy::too_many_arguments)]
fn draw_compact_slider_cell(
    ctx: &mut PageCtx<'_, '_>,
    cell: RectF,
    title: &str,
    cue: &str,
    frac: f32,
    readout: &str,
    opaque_cue: bool,
    target: StudioHitTarget,
) {
    let title_w = 138.0_f32.min(cell.w * 0.52);
    ctx.painter.draw_text_role(
        title,
        RectF::new(cell.x, cell.y, title_w, 17.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        readout,
        RectF::new(
            cell.x + title_w + 4.0,
            cell.y,
            (cell.w - title_w - 4.0).max(48.0),
            17.0,
        ),
        TypeRole::ControlNumeric,
        if opaque_cue {
            ctx.theme.text_secondary
        } else {
            ctx.theme.text_primary
        },
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let slider_r = RectF::new(cell.x, cell.y + 18.0, cell.w, 18.0);
    let raw_st = ctx.interaction(target, false);
    let draw_st = if opaque_cue && raw_st == InteractionState::Default {
        InteractionState::Disabled
    } else {
        raw_st
    };
    ctx.painter.draw_slider(slider_r, frac, draw_st, ctx.theme);
    ctx.painter.draw_text_role(
        cue,
        RectF::new(cell.x, cell.y + 37.0, cell.w, 15.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        target,
        slider_r.outset(2.0, 4.0),
        A11yRole::Slider,
        title,
        Some(format!("{readout} · {cue}")),
        false,
    );
}
