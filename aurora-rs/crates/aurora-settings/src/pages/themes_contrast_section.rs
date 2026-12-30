//! Frameless **Kontrast Güçlendirme**, **Yüzey Opaklığı**, and **Cam Bulanıklığı** sub-panels
//! rendered cleanly inside the unified **Cam, Kontrast & İkon Görünümü** card.

use aurora_design::{InteractionState, MaterialKind, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::hsv::WcagBadgeSummary;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{draw_status_pill, StudioRadii};

const CONTRAST_PRESETS: [(&str, u8, f32); 3] = [
    ("Standart", 0, 0.0),
    ("Yüksek", 1, 0.5),
    ("Maksimum", 2, 1.0),
];

/// Exact vertical height required for **Kontrast Güçlendirme** at width `w`.
pub(crate) fn contrast_boost_height(w: f32) -> f32 {
    if w < 610.0 {
        106.0
    } else {
        74.0
    }
}

/// Exact vertical height required for **Yüzey Opaklığı & Cam Bulanıklığı** at width `w`.
pub(crate) fn opacity_and_blur_height(w: f32) -> f32 {
    if w >= 540.0 {
        56.0
    } else {
        118.0
    }
}

/// Renders **Kontrast Güçlendirme** cleanly within `(x, y, w)` and returns the next Y coordinate.
pub(crate) fn draw_contrast_boost_section_in(
    ctx: &mut PageCtx<'_, '_>,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let pal = ctx.palette();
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
    let h = contrast_boost_height(w);
    if ctx.state.highlighted_setting_id.as_deref() == Some("theme-contrast-boost") {
        let hl = RectF::new(x - 6.0, y - 4.0, w + 12.0, h + 6.0);
        ctx.painter
            .fill_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary, 1.2, false);
    }

    // Header row: Title + live Material 3 full-pill WCAG status badge
    let wcag = WcagBadgeSummary::from_theme(ctx.theme);
    let wb_w = 136.0_f32.min(w * 0.44);
    let wb = RectF::new(x + w - wb_w, y, wb_w, 22.0);
    draw_status_pill(
        ctx.painter,
        wb,
        &wcag.studio_badge_text(),
        Some(IconKind::Check),
        wcag.passes_v9_contract,
        &pal,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Kontrast Güçlendirme",
        RectF::new(x, y + 1.0, (w - wb_w - 10.0).max(120.0), 19.0),
        TypeRole::RowTitle,
        pal.text_primary,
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
        ctx.painter.fill_circle(x + 4.0, y + 29.0, 3.0, pal.primary);
        ctx.painter.draw_text_role(
            &live_note,
            RectF::new(x + 12.0, y + 21.0, (w - 12.0).max(140.0), 16.0),
            TypeRole::Caption,
            pal.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    } else {
        ctx.painter.draw_text_role(
            "Herhangi bir temada metin, yüzey ve kenar netliğini bağımsız olarak artırın.",
            RectF::new(x, y + 21.0, w, 16.0),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    // 3-way calm full-pill segmented bar in pal.surface_track + smooth slider
    let ctrl_y = y + 43.0;
    let pills_box = RectF::new(x, ctrl_y, if stacked { w } else { 260.0 }, 29.0);
    let box_rad = pills_box.h * 0.5;
    ctx.painter
        .fill_rounded_rect(pills_box, box_rad, pal.surface_track);
    ctx.painter.stroke_rounded_rect(
        pills_box,
        box_rad,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );

    let p_inner = pills_box.inset(3.0, 3.0);
    let cap_rad = p_inner.h * 0.5;
    let seg_w = (p_inner.w - 6.0) / 3.0;
    for (i, &(label, preset_idx, _val)) in CONTRAST_PRESETS.iter().enumerate() {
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
                .fill_rounded_rect(sr, cap_rad, pal.chip_selected_fill);
            ctx.painter.stroke_rounded_rect(
                sr,
                cap_rad,
                pal.chip_selected_border,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
                false,
            );
        } else if st == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(sr, cap_rad, pal.surface_card_inset.with_alpha(0.75));
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, cap_rad, ctx.theme);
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
                pal.chip_selected_ink
            } else {
                pal.text_secondary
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
        (x, ctrl_y + 38.0, w)
    } else {
        (
            pills_box.right() + 16.0,
            ctrl_y + 6.0,
            (x + w - (pills_box.right() + 16.0)).max(120.0),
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
            .fill_rounded_rect(ro_rect, StudioRadii::SEGMENT_INNER, pal.primary_soft);
        ctx.painter.stroke_rounded_rect(
            ro_rect,
            StudioRadii::SEGMENT_INNER,
            pal.primary.with_alpha(0.65),
            1.0,
            false,
        );
    }
    ctx.painter.draw_text_role(
        &readout,
        ro_rect,
        TypeRole::ControlNumeric,
        pal.text_primary,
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
    y + h
}

/// Renders **Yüzey Opaklığı (%50–%100)** and **Cam Bulanıklığı (0–32 DIP)** within `(x, y, w)`.
pub(crate) fn render_opacity_and_blur_in(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32) -> f32 {
    let pal = ctx.palette();
    let side_by_side = w >= 540.0;
    let h = opacity_and_blur_height(w);
    if matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("surface-opacity" | "blur-sigma")
    ) {
        let hl = RectF::new(x - 6.0, y - 4.0, w + 12.0, h + 6.0);
        ctx.painter
            .fill_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary, 1.2, false);
    }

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
        let col_w = (w - gap) * 0.5;
        let left_r = RectF::new(x, y + 1.0, col_w, 53.0);
        let right_r = RectF::new(x + col_w + gap, y + 1.0, col_w, 53.0);
        let div_x = x + col_w + gap * 0.5;
        ctx.painter.draw_hairline_divider(
            div_x,
            y + 2.0,
            div_x,
            y + h - 2.0,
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
        let top_r = RectF::new(x, y + 1.0, w, 53.0);
        let bot_r = RectF::new(x, y + 63.0, w, 53.0);
        ctx.painter.draw_line(
            x,
            y + 58.0,
            x + w,
            y + 58.0,
            pal.outline_variant,
            1.0,
            false,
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

    y + h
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
    let pal = ctx.palette();
    let title_w = 138.0_f32.min(cell.w * 0.52);
    ctx.painter.draw_text_role(
        title,
        RectF::new(cell.x, cell.y, title_w, 17.0),
        TypeRole::RowTitle,
        pal.text_primary,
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
            pal.text_secondary
        } else {
            pal.text_primary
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
        pal.text_secondary,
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
