//! **Bağımsız Renk Özelleştirici** elevated Material 3 card inside **Tasarım Stüdyosu**.
//!
//! Automatically adapts between:
//! - Single-column reference-HTML flow inside the narrow 5/12 right column (`inner_w < 580 DIP`)
//! - Balanced internal 2-column workbench on wider 1-column viewports (`inner_w >= 580 DIP`).

use aurora_core::Color;
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::model::ColorSlot;
use crate::model_tabs::QUICK_COLOR_SWATCHES;
use crate::pages::rows::PageCtx;
use crate::pages::themes_hsv_pad::{
    draw_hsv_action_chip, draw_hsv_hue_bar, draw_hsv_sv_pad, render_readability_meter_strip,
};
use crate::studio_palette::{draw_elevated_card, StudioRadii};

const ROLE_CARD_H_DIP: f32 = 42.0;
const ROLE_CARD_GAP_DIP: f32 = 5.0;
const ROLES_COL_H_DIP: f32 = 17.0 + 4.0 * ROLE_CARD_H_DIP + 3.0 * ROLE_CARD_GAP_DIP;

/// Renders the elevated **Bağımsız Renk Özelleştirici** card within `(x, y, w)` and returns next Y.
pub(crate) fn render_independent_color_workbench_in(
    ctx: &mut PageCtx<'_, '_>,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let pal = ctx.palette();
    let pad = 14.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(220.0);
    let two_col = inner_w >= 580.0;
    let col_gap = 16.0_f32;
    let left_w = if two_col {
        (inner_w - col_gap) * 0.48
    } else {
        inner_w
    };
    let right_x = if two_col {
        inner_x + left_w + col_gap
    } else {
        inner_x
    };
    let right_w = if two_col {
        inner_w - left_w - col_gap
    } else {
        inner_w
    };

    let wrap_sub = inner_w < 350.0;
    let sub_h = if wrap_sub { 30.0 } else { 16.0 };
    let sv_h = if two_col { 78.0 } else { 86.0 };
    let picker_h = 18.0 + 62.0 + sv_h + 8.0 + 13.0 + 9.0 + 28.0;
    let body_y = y + 35.0 + sub_h;
    let meter_y = if two_col {
        body_y + ROLES_COL_H_DIP.max(picker_h) + 10.0
    } else {
        body_y + ROLES_COL_H_DIP + 12.0 + picker_h + 10.0
    };
    let meter_h = 30.0_f32;
    let card = RectF::new(x, y, w, (meter_y + meter_h + pad) - y);

    let hl = matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("hsv-color-studio" | "wallpaper-accent")
    );
    draw_elevated_card(ctx.painter, card, StudioRadii::CARD_OUTER, &pal, false);
    if hl {
        ctx.painter.fill_rounded_rect(
            card,
            StudioRadii::CARD_OUTER,
            pal.primary_soft.with_alpha(0.35),
        );
        ctx.painter
            .stroke_rounded_rect(card, StudioRadii::CARD_OUTER, pal.primary, 1.6, false);
    }

    ctx.painter.draw_text_role(
        "Bağımsız Renk Özelleştirici",
        RectF::new(inner_x, y + 14.0, inner_w, 20.0),
        TypeRole::SectionTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Boyanacak alanı seç ve tema üstüne istediğin rengi uygula.",
        RectF::new(inner_x, y + 33.0, inner_w, sub_h),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        !wrap_sub,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    render_role_cards_column(ctx, inner_x, body_y, left_w);

    let picker_y = if two_col {
        let div_x = inner_x + left_w + col_gap * 0.5;
        ctx.painter.draw_hairline_divider(
            div_x,
            body_y + 4.0,
            div_x,
            body_y + ROLES_COL_H_DIP - 4.0,
            ctx.theme,
            ctx.dpi_scale,
        );
        body_y
    } else {
        let div_y = body_y + ROLES_COL_H_DIP + 6.0;
        ctx.painter.draw_line(
            inner_x,
            div_y,
            inner_x + inner_w,
            div_y,
            pal.outline_variant,
            1.0,
            false,
        );
        body_y + ROLES_COL_H_DIP + 12.0
    };
    render_palette_and_hsv_column(ctx, right_x, picker_y, right_w, sv_h);

    render_readability_meter_strip(ctx, RectF::new(inner_x, meter_y, inner_w, meter_h));
    card.bottom() + 14.0
}

fn render_role_cards_column(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32) {
    let pal = ctx.palette();
    ctx.painter.draw_text_role(
        "Nereyi boyamak istiyorsun?",
        RectF::new(x, y, w, 16.0),
        TypeRole::SectionKicker,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let start_y = y + 17.0;
    for (i, &slot) in ColorSlot::ALL.iter().enumerate() {
        let sr = RectF::new(
            x,
            start_y + i as f32 * (ROLE_CARD_H_DIP + ROLE_CARD_GAP_DIP),
            w,
            ROLE_CARD_H_DIP,
        );
        let active = ctx.state.hsv_slot == slot;
        let target = StudioHitTarget::SelectColorSlot(slot);
        let st = ctx.interaction(target, active);
        let live_col = slot.live_color(ctx.theme);
        let hex_str = live_col.to_hex_rgb();

        let fill = if active {
            pal.chip_selected_fill
        } else if st == InteractionState::Hover {
            pal.surface_card_inset.lerp(pal.text_primary, 0.04)
        } else {
            pal.surface_card_inset
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.56 })
        };
        let (b_col, b_w) = if active {
            (
                pal.chip_selected_border,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
            )
        } else if st == InteractionState::Hover {
            (pal.outline_strong, 1.0)
        } else {
            (
                pal.outline_variant,
                if pal.is_high_contrast { 1.5 } else { 0.85 },
            )
        };
        ctx.painter.fill_rounded_rect(sr, 10.0, fill);
        ctx.painter.stroke_rounded_rect(sr, 10.0, b_col, b_w, false);
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, 10.0, ctx.theme);
        }
        // Soft left 3px color bar for calm tonal identification (no heavy orange box border).
        ctx.painter.fill_rounded_rect(
            RectF::new(sr.x + 4.0, sr.y + 8.0, 3.0, sr.h - 16.0),
            1.5,
            if active {
                live_col
            } else {
                live_col.with_alpha(0.65)
            },
        );

        let sw = RectF::new(sr.x + 14.0, sr.center_y() - 9.0, 18.0, 18.0);
        let sw_rim = if pal.is_high_contrast {
            pal.outline_strong
        } else if pal.is_light {
            Color::rgba(15, 23, 42, 0.22)
        } else {
            Color::WHITE.with_alpha(0.28)
        };
        ctx.painter.fill_rounded_rect(sw, 5.0, live_col);
        ctx.painter.stroke_rounded_rect(sw, 5.0, sw_rim, 0.9, false);
        if active {
            ctx.painter.draw_icon(
                IconKind::Check,
                sw.center_x(),
                sw.center_y(),
                9.5,
                pick_readable_ink_color(live_col),
            );
        }

        // Right full-pill monospace #HEX tag
        let hex_pill = RectF::new(sr.right() - 68.0, sr.y + 4.5, 60.0, 17.0);
        ctx.painter.fill_rounded_rect(
            hex_pill,
            hex_pill.h * 0.5,
            if active {
                pal.surface_card
                    .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.72 })
            } else {
                pal.surface_track
            },
        );
        ctx.painter.stroke_rounded_rect(
            hex_pill,
            hex_pill.h * 0.5,
            pal.outline_variant,
            0.85,
            false,
        );
        ctx.painter.draw_text_role(
            &hex_str,
            hex_pill,
            TypeRole::ControlNumeric,
            pal.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );

        let text_x = sw.right() + 9.0;
        let title_w = (hex_pill.x - text_x - 6.0).max(76.0);
        let desc_w = (sr.right() - text_x - 8.0).max(100.0);
        ctx.painter.draw_text_role(
            slot.label_tr(),
            RectF::new(text_x, sr.y + 4.0, title_w, 17.0),
            TypeRole::RowTitle,
            if active {
                pal.chip_selected_ink
            } else {
                pal.text_primary
            },
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            slot.description_tr(),
            RectF::new(text_x, sr.y + 22.0, desc_w, 16.0),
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
            sr,
            A11yRole::TabItem,
            slot.label_tr(),
            Some(format!("{} · {hex_str}", slot.description_tr())),
            active,
        );
    }
}

fn render_palette_and_hsv_column(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32, sv_h: f32) {
    let pal = ctx.palette();
    let active_slot = ctx.state.hsv_slot;
    let active_hex = ctx.state.hsv.to_hex();

    ctx.painter.draw_text_role(
        "Hızlı Renk Paleti (Tek Tık)",
        RectF::new(x, y, (w - 134.0).max(116.0), 16.0),
        TypeRole::SectionKicker,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        active_slot.label_tr(),
        RectF::new(x + w - 136.0, y, 136.0, 16.0),
        TypeRole::MicroBadge,
        pal.primary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    // 12 circular swatches (2 rows x 6)
    let sw_y = y + 18.0;
    let cols = 6usize;
    let diameter = 24.0_f32;
    let step_x = (w - diameter) / (cols as f32 - 1.0);
    let row_step_y = 29.0_f32;
    let radius = diameter * 0.5;

    for (idx, &(hex, name_tr)) in QUICK_COLOR_SWATCHES.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = x + radius + col as f32 * step_x;
        let cy = sw_y + radius + row as f32 * row_step_y;
        let hit_r = RectF::new(cx - 15.0, cy - 15.0, 30.0, 30.0);
        let target = StudioHitTarget::PickQuickSwatch(idx as u8);
        let swatch_col = Color::from_hex(hex);
        let selected = active_hex.eq_ignore_ascii_case(hex);
        let st = ctx.interaction(target, selected);

        if selected {
            ctx.painter
                .stroke_circle(cx, cy, radius + 2.5, pal.primary, 2.0, false);
        } else if st == InteractionState::Hover {
            ctx.painter
                .stroke_circle(cx, cy, radius + 2.0, pal.outline_strong, 1.4, false);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(hit_r, 15.0, ctx.theme);
        }
        ctx.painter.fill_circle(cx, cy, radius, swatch_col);
        ctx.painter.stroke_circle(
            cx,
            cy,
            radius,
            if pal.is_light {
                Color::rgba(15, 23, 42, 0.22)
            } else {
                Color::rgba(255, 255, 255, 0.26)
            },
            1.0,
            false,
        );
        if selected {
            ctx.painter.draw_icon(
                IconKind::Check,
                cx,
                cy,
                11.5,
                pick_readable_ink_color(swatch_col),
            );
        }
        ctx.push_node(
            target,
            hit_r,
            A11yRole::Button,
            name_tr,
            Some(hex.to_string()),
            selected,
        );
    }

    let pad_r = RectF::new(x, sw_y + 62.0, w, sv_h);
    draw_hsv_sv_pad(ctx, pad_r, ctx.state.hsv);
    ctx.push_node(
        StudioHitTarget::HsvSvPad,
        pad_r,
        A11yRole::Slider,
        "2B Renk Doygunluğu ve Parlaklığı",
        Some(active_hex),
        false,
    );

    let hue_r = RectF::new(x, pad_r.bottom() + 8.0, w, 13.0);
    draw_hsv_hue_bar(ctx, hue_r, ctx.state.hsv.h_deg);
    ctx.push_node(
        StudioHitTarget::HsvHueBar,
        hue_r.outset(0.0, 5.0),
        A11yRole::Slider,
        "Renk Tonu Çubuğu",
        Some(format!("{:.0}°", ctx.state.hsv.h_deg)),
        false,
    );

    let btn_y = hue_r.bottom() + 9.0;
    let btn_gap = 8.0_f32;
    let btn_w = (w - btn_gap) * 0.5;
    let wp_btn = RectF::new(x, btn_y, btn_w, 28.0);
    let rst_btn = RectF::new(wp_btn.right() + btn_gap, btn_y, btn_w, 28.0);

    draw_hsv_action_chip(
        ctx,
        wp_btn,
        StudioHitTarget::ExtractWallpaperAccent,
        "Duvar Kağıdından Al",
        true,
    );
    draw_hsv_action_chip(
        ctx,
        rst_btn,
        StudioHitTarget::ResetCustomColors,
        "Tema Renklerine Dön",
        false,
    );
}
