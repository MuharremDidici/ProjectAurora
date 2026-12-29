//! **Bölüm 3 — Bağımsız Renk Özelleştirici** inside the unified **Tasarım Stüdyosu** workbench:
//! "Temanın Üstüne İstediğin Rengi Giydir".
//!
//! 2-column professional color workbench:
//! - Left column: 4 crystal-clear Turkish role cards (`Butonlar & Seçili Öğe`,
//!   `Widget & Rozet Rengi`, `Dock & Panel Zemini`, `Kart & İkincil Yüzey`) with large `26×26 DIP`
//!   live rounded swatches, "Nereyi boyar?" descriptions, `#HEX` pills, and active highlight ring.
//! - Right column: 12 curated 1-click color swatches (`2×6` circles), compact smooth 2D HSV pad +
//!   Hue bar, `Duvar Kağıdından Al` + `Tema Renklerine Dön` buttons.
//! - Full-width live WCAG readability meter strip (`Okunabilirlik: Mükemmel · AAA 17.3:1`) +
//!   live example active button preview.

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::model::ColorSlot;
use crate::model_tabs::QUICK_COLOR_SWATCHES;
use crate::pages::rows::PageCtx;
use crate::pages::themes_hsv_pad::{
    draw_hsv_hue_bar, draw_hsv_sv_pad, render_readability_meter_strip,
};

/// Renders **Bölüm 3 — Bağımsız Renk Özelleştirici** and returns the next Y coordinate.
pub(crate) fn render_independent_color_workbench(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let pad = 11.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(240.0);
    let two_col = inner_w >= 580.0;
    let col_gap = 18.0_f32;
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

    let body_y = y + 48.0;
    let left_h = 236.0_f32;
    let right_h = 236.0_f32;
    let meter_y = if two_col {
        body_y + left_h.max(right_h) + 9.0
    } else {
        body_y + left_h + 12.0 + right_h + 9.0
    };
    let meter_h = 31.0_f32;
    let card_h = (meter_y + meter_h + pad) - y;
    let card = RectF::new(x, y, w, card_h);

    let hl = matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("hsv-color-studio" | "wallpaper-accent")
    );
    let card_bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 12.0, card_bg);
    ctx.painter.stroke_rounded_rect(
        card,
        12.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_subtle
        },
        if hl { 1.4 } else { 1.0 },
        false,
    );

    // Card header: clear title + empowering subtitle
    ctx.painter.draw_text_role(
        "Bağımsız Renk Özelleştirici",
        RectF::new(inner_x, y + 9.0, inner_w, 19.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Temanın üstüne istediğin rengi giydir — soldan boyamak istediğin alanı seç, sağdan rengini belirle.",
        RectF::new(inner_x, y + 29.0, inner_w, 15.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    render_role_cards_column(ctx, inner_x, body_y, left_w, is_light);

    let picker_y = if two_col {
        let div_x = inner_x + left_w + col_gap * 0.5;
        ctx.painter.draw_hairline_divider(
            div_x,
            body_y + 4.0,
            div_x,
            body_y + left_h - 4.0,
            ctx.theme,
            ctx.dpi_scale,
        );
        body_y
    } else {
        body_y + left_h + 12.0
    };
    render_palette_and_hsv_column(ctx, right_x, picker_y, right_w, is_light);

    render_readability_meter_strip(
        ctx,
        RectF::new(inner_x, meter_y, inner_w, meter_h),
        is_light,
    );

    card.bottom() + 10.0
}

fn render_role_cards_column(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32, is_light: bool) {
    ctx.painter.draw_text_role(
        "Nereyi boyamak istiyorsun?",
        RectF::new(x, y, w, 16.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let card_h = 50.0_f32;
    let gap = 5.5_f32;
    let start_y = y + 19.0;

    for (i, &slot) in ColorSlot::ALL.iter().enumerate() {
        let sr = RectF::new(x, start_y + i as f32 * (card_h + gap), w, card_h);
        let active = ctx.state.hsv_slot == slot;
        let target = StudioHitTarget::SelectColorSlot(slot);
        let st = ctx.interaction(target, active);
        let live_col = slot.live_color(ctx.theme);
        let hex_str = live_col.to_hex_rgb();

        let fill = if active {
            ctx.theme
                .accent_primary
                .with_alpha(if is_light { 0.11 } else { 0.16 })
        } else if st == InteractionState::Hover {
            ctx.theme.control_hover
        } else if is_light {
            ctx.theme.surface2.with_alpha(0.72)
        } else {
            ctx.theme.surface_recessed.with_alpha(0.86)
        };
        ctx.painter.fill_rounded_rect(sr, 9.5, fill);
        let (b_col, b_w) = if active {
            (ctx.theme.accent_primary, 1.8)
        } else if st == InteractionState::Hover {
            (ctx.theme.border_strong, 1.1)
        } else {
            (ctx.theme.border_subtle, 1.0)
        };
        ctx.painter.stroke_rounded_rect(sr, 9.5, b_col, b_w, false);
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, 9.5, ctx.theme);
        }

        // Large 26x26 DIP live rounded color swatch on the left
        let sw = RectF::new(sr.x + 10.0, sr.center_y() - 13.0, 26.0, 26.0);
        ctx.painter.fill_rounded_rect(sw, 7.0, live_col);
        ctx.painter
            .stroke_rounded_rect(sw, 7.0, ctx.theme.border_strong, 1.0, false);
        if active {
            ctx.painter.draw_icon(
                IconKind::Check,
                sw.center_x(),
                sw.center_y(),
                12.0,
                pick_readable_ink_color(live_col),
            );
        }

        // Top-right crisp #HEX pill aligned with title so caption below gets full width!
        let hex_pill = RectF::new(sr.right() - 68.0, sr.y + 5.0, 60.0, 18.0);
        ctx.painter.fill_rounded_rect(
            hex_pill,
            5.5,
            if is_light {
                ctx.theme.surface_elevated
            } else {
                ctx.theme.surface1.with_alpha(0.85)
            },
        );
        ctx.painter
            .stroke_rounded_rect(hex_pill, 5.5, ctx.theme.border_subtle, 0.8, false);
        ctx.painter.draw_text_role(
            &hex_str,
            hex_pill,
            TypeRole::ControlNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );

        // Bold Turkish role title + crystal-clear "Nereyi boyar?" description
        let text_x = sw.right() + 10.0;
        let title_w = (hex_pill.x - text_x - 6.0).max(80.0);
        let desc_w = (sr.right() - text_x - 8.0).max(110.0);
        ctx.painter.draw_text_role(
            slot.label_tr(),
            RectF::new(text_x, sr.y + 5.0, title_w, 18.0),
            TypeRole::RowTitle,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            slot.description_tr(),
            RectF::new(text_x, sr.y + 25.0, desc_w, 20.0),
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
            sr,
            A11yRole::TabItem,
            slot.label_tr(),
            Some(format!("{} · {hex_str}", slot.description_tr())),
            active,
        );
    }
}

fn render_palette_and_hsv_column(
    ctx: &mut PageCtx<'_, '_>,
    x: f32,
    y: f32,
    w: f32,
    is_light: bool,
) {
    let active_slot = ctx.state.hsv_slot;
    let active_hex = ctx.state.hsv.to_hex();

    // Kicker row: "Hızlı Renk Paleti (Tek Tık)" + live selected slot badge
    ctx.painter.draw_text_role(
        "Hızlı Renk Paleti (Tek Tık)",
        RectF::new(x, y, (w - 130.0).max(120.0), 16.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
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
        ctx.theme.accent_primary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    // 12 Curated 1-Click Color Swatches (2 rows x 6 crisp rounded circles)
    let sw_y = y + 19.0;
    let cols = 6usize;
    let diameter = 25.0_f32;
    let step_x = (w - diameter) / (cols as f32 - 1.0);
    let row_step_y = 30.0_f32;
    let radius = diameter * 0.5;

    for (idx, &(hex, name_tr)) in QUICK_COLOR_SWATCHES.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = x + radius + col as f32 * step_x;
        let cy = sw_y + radius + row as f32 * row_step_y;
        let hit_r = RectF::new(cx - 14.5, cy - 14.5, 29.0, 29.0);
        let target = StudioHitTarget::PickQuickSwatch(idx as u8);
        let swatch_col = Color::from_hex(hex);
        let selected = active_hex.eq_ignore_ascii_case(hex);
        let st = ctx.interaction(target, selected);

        if selected {
            ctx.painter
                .stroke_circle(cx, cy, radius + 2.5, ctx.theme.accent_primary, 1.8, false);
        } else if st == InteractionState::Hover {
            ctx.painter
                .stroke_circle(cx, cy, radius + 2.0, ctx.theme.border_strong, 1.4, false);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(hit_r, 14.5, ctx.theme);
        }
        ctx.painter.fill_circle(cx, cy, radius, swatch_col);
        ctx.painter.stroke_circle(
            cx,
            cy,
            radius,
            if is_light {
                Color::rgba(15, 23, 42, 0.24)
            } else {
                Color::rgba(255, 255, 255, 0.28)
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

    // Compact smooth 2D HSV Pad + Horizontal Hue Bar directly beneath the quick swatches
    let pad_r = RectF::new(x, sw_y + 62.0, w, 86.0);
    draw_hsv_sv_pad(ctx, pad_r, ctx.state.hsv);
    ctx.push_node(
        StudioHitTarget::HsvSvPad,
        pad_r,
        A11yRole::Slider,
        "2B Renk Doygunluğu ve Parlaklığı",
        Some(active_hex),
        false,
    );

    let hue_r = RectF::new(x, pad_r.bottom() + 9.0, w, 15.0);
    draw_hsv_hue_bar(ctx, hue_r, ctx.state.hsv.h_deg);
    ctx.push_node(
        StudioHitTarget::HsvHueBar,
        hue_r.outset(0.0, 5.0),
        A11yRole::Slider,
        "Renk Tonu Çubuğu",
        Some(format!("{:.0}°", ctx.state.hsv.h_deg)),
        false,
    );

    // Balanced 2-button Action Row (`Duvar Kağıdından Al` | `Tema Renklerine Dön`)
    let btn_y = hue_r.bottom() + 9.0;
    let btn_gap = 8.0_f32;
    let btn_w = (w - btn_gap) * 0.5;
    let wp_btn = RectF::new(x, btn_y, btn_w, 28.0);
    let rst_btn = RectF::new(wp_btn.right() + btn_gap, btn_y, btn_w, 28.0);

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

    let rst_st = ctx.interaction(StudioHitTarget::ResetCustomColors, false);
    let rst_style = ctx
        .painter
        .draw_interaction_frame(rst_btn, 7.5, rst_st, false, ctx.theme);
    ctx.painter.draw_text_role(
        "Tema Renklerine Dön",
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
        "Tema Renklerine Dön",
        None,
        false,
    );
}
