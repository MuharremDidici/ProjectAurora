//! **Widget Galerisi** Studio page:
//! - Top prominent Desktop Widget Edit Mode launcher (`Masaüstü Widget'larını Düzenle`)
//!   + `Widget Konumlarını Kilitle` lock toggle
//! - 6-surface **Masaüstü Widget Teması (6 Yüzey)** elevated skin card (`SetDesktopWidgetSkin`)
//! - 66 Dock/Island widgets with 4-Zone pills (`En Sol` | `Sol` | `Sağ` | `En Sağ`),
//!   Stil/Variant selector (`SetDockWidgetVariant`), and `◀` / `▶` reorder buttons
//! - 23 Desktop (`HWND_BOTTOM`) widgets with per-widget Stil/Variant selectors,
//!   6 Zero-Overlap Presets, and grouped conditional/cycling/SDK settings card.

use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::model::{WidgetGalleryFilter, DESKTOP_PRESETS};
use crate::pages::config_flow_bar::render_config_flow_bar;
use crate::pages::rows::PageCtx;
use crate::pages::widgets_gallery_rows::draw_widget_catalog_row;
use crate::pages::widgets_skin_bar::{
    render_desktop_skin_bar, render_desktop_variant_tip, render_dock_interaction_tip,
};
use crate::studio_palette::{draw_elevated_card, draw_pill_chip, StudioRadii};
use crate::widgets_catalog::{
    desktop_widget_variant_options, filtered_widget_entries, DESKTOP_WIDGET_CATALOG,
    DOCK_WIDGET_CATALOG,
};

const DESC_CONDITIONAL: &str =
    "Pil, Bluetooth veya aktif medya yokken gereksiz çipleri otomatik olarak gizler.";
const DESC_CYCLING: &str =
    "Tek Dock yuvasında fare tekerleği veya zamanlayıcıyla birden çok widget döndürür.";
const DESC_SDK: &str =
    "Korumalı tipografi ve tema belirteçleriyle yerel özel widget manifesti içe aktarın.";

/// Renders the **66 Dock/Island & 23 Desktop Widgets Gallery** page.
pub fn render_widgets_gallery_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let pal = ctx.palette();
    let enabled_n = ctx.state.enabled_dock_widgets.len();
    let total_dock = DOCK_WIDGET_CATALOG.len();
    let enabled_desk = ctx.state.enabled_desktop_widgets.len();
    let total_desktop = DESKTOP_WIDGET_CATALOG.len();
    let subtitle = format!(
        "{enabled_n}/{total_dock} Dock/Ada · {enabled_desk}/{total_desktop} Masaüstü widget'ı aktif · 4 bölge · stil/varyant"
    );
    let mut y = ctx.draw_page_header(start_y, "Widget Galerisi", &subtitle, false);

    // 0. Calm 4-Step Modular Configuration Guide Bar
    y = render_config_flow_bar(ctx, y);

    // 0a. Elevated Desktop Widget Edit Mode Launcher + Lock Toggle Action Bar
    y = render_desktop_edit_action_bar(ctx, y);

    // 0b. Elevated Masaüstü Widget Teması (6 Yüzey) Skin & Theme Sync Card
    y = render_desktop_skin_bar(ctx, y);

    // 1. Full-Pill Category Filter Strip
    y = render_widget_filter_strip(ctx, y);

    // 2. Framed 2-Column Widget Grid with 4-Zone Pills + Stil Picker + ◀/▶ Reorder Arrows
    let entries = filtered_widget_entries(ctx.state.widget_filter);
    let is_desktop_view = ctx.state.widget_filter == WidgetGalleryFilter::Desktop19;
    let heading = if is_desktop_view {
        format!(
            "{} · {} Masaüstü Widget'ı (Stil seçicili pro kartlar)",
            ctx.state.widget_filter.label_tr(),
            entries.len()
        )
    } else {
        format!(
            "{} · {} Dock Widget'ı (Açık olanlarda bölge, stil ve sıralama seçin)",
            ctx.state.widget_filter.label_tr(),
            entries.len()
        )
    };
    y = ctx.draw_kicker(y, &heading);

    if matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some(
            "widgets-dock-zones"
                | "widgets-dock-variants"
                | "widgets-desktop-23"
                | "widgets-desktop-media-styles"
                | "widgets-desktop-clock-styles"
                | "widgets-desktop-world-clock"
                | "widgets-desktop-storage"
                | "widgets-desktop-network"
                | "widgets-desktop-habits"
        )
    ) {
        let hi = RectF::new(ctx.content_x() - 4.0, y - 22.0, ctx.content_w() + 8.0, 22.0);
        ctx.painter
            .fill_rounded_rect(hi, StudioRadii::CONTROL, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(hi, StudioRadii::CONTROL, pal.primary, 1.0, false);
    }

    // 2b. Helpful Turkish live-interaction tip for Dock or Desktop widgets
    if is_desktop_view {
        y = render_desktop_variant_tip(ctx, y);
    } else {
        y = render_dock_interaction_tip(ctx, y);
    }

    let list_cols = if ctx.content_w() >= 680.0 { 2 } else { 1 };
    let gap_x = 12.0_f32;
    let gap_y = 10.0_f32;
    let cw = (ctx.content_w() - gap_x * (list_cols as f32 - 1.0)) / list_cols as f32;
    let mut row_y = y;

    for chunk in entries.chunks(list_cols) {
        let row_h = if is_desktop_view {
            if chunk
                .iter()
                .any(|e| desktop_widget_variant_options(e.id).len() > 1)
            {
                86.0
            } else {
                54.0
            }
        } else if chunk
            .iter()
            .any(|e| ctx.state.enabled_dock_widgets.contains(e.id))
        {
            112.0
        } else {
            52.0
        };

        for (col, entry) in chunk.iter().enumerate() {
            let r = RectF::new(
                ctx.content_x() + col as f32 * (cw + gap_x),
                row_y,
                cw,
                row_h,
            );
            draw_widget_catalog_row(ctx, r, entry, is_desktop_view);
        }
        row_y += row_h + gap_y;
    }

    // 3. 6 Zero-Overlap Desktop Presets
    let mut y = ctx.draw_kicker(row_y + 10.0, "6 Masaüstü Düzen Ön Ayarı (Çakışmasız)");
    y = render_desktop_presets_grid(ctx, y);

    // 4. Grouped Elevated Card: Smart Conditional Visibility, Cycling Groups & Custom SDK
    let inset = 16.0_f32;
    let card_pad_v = 8.0_f32;
    let h1 = ctx.setting_row_height(DESC_CONDITIONAL, 54.0, inset);
    let h2 = ctx.setting_row_height(DESC_CYCLING, 54.0, inset);
    let h3 = ctx.setting_row_height(DESC_SDK, 50.0, inset);
    let card_rect = RectF::new(
        ctx.content_x(),
        y,
        ctx.content_w(),
        card_pad_v * 2.0 + h1 + h2 + h3,
    );
    ctx.draw_grouped_card_bg(card_rect);
    let end_y = ctx.with_inset(inset, |c| {
        let mut ry = y + card_pad_v;
        ry = c.draw_toggle_row(
            ry,
            "widgets-conditional",
            "Koşullu Akıllı Görünürlük (HardwareNeed)",
            DESC_CONDITIONAL,
            c.state.conditional_visibility_enabled,
            StudioHitTarget::ToggleConditionalVisibility,
            true,
        );
        ry = c.draw_toggle_row(
            ry,
            "widgets-cycling",
            "Widget Döngü Grupları (Slot Cycling)",
            DESC_CYCLING,
            c.state.cycling_groups_enabled,
            StudioHitTarget::ToggleCyclingGroups,
            true,
        );
        ry = c.draw_action_row(
            ry,
            "widgets-sdk",
            "Özel Widget SDK (Deklaratif JSON)",
            DESC_SDK,
            "JSON İçe Aktar",
            false,
            StudioHitTarget::ImportCustomWidget,
            false,
        );
        ry + card_pad_v
    });

    end_y + 18.0
}

fn render_desktop_edit_action_bar(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let pal = ctx.palette();
    let x = ctx.content_x();
    let w = ctx.content_w();
    let stacked = w < 630.0;
    let bar_h = if stacked { 104.0 } else { 62.0 };
    let bar = RectF::new(x, y, w, bar_h);

    let hl = matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("widgets-desktop-edit" | "widgets-locked")
    );
    draw_elevated_card(ctx.painter, bar, StudioRadii::CARD_OUTER, &pal, false);
    if hl {
        ctx.painter
            .fill_rounded_rect(bar, StudioRadii::CARD_OUTER, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(bar, StudioRadii::CARD_OUTER, pal.primary, 1.6, false);
    }

    let (edit_r, lock_r) = if stacked {
        (
            RectF::new(bar.x + 12.0, bar.y + 10.0, bar.w - 24.0, 38.0),
            RectF::new(bar.x + 12.0, bar.y + 56.0, bar.w - 24.0, 38.0),
        )
    } else {
        let lock_w = 248.0_f32.min(bar.w * 0.39);
        let edit_w = (bar.w - lock_w - 34.0).max(240.0);
        (
            RectF::new(bar.x + 12.0, bar.y + 12.0, edit_w, 38.0),
            RectF::new(bar.right() - lock_w - 12.0, bar.y + 12.0, lock_w, 38.0),
        )
    };

    // Primary Desktop Widget Edit Mode CTA button
    let edit_active = ctx.state.desktop_widgets_edit_active;
    let edit_target = StudioHitTarget::ToggleDesktopWidgetsEdit;
    let edit_st = ctx.interaction(edit_target, edit_active);
    let base_btn = if edit_active {
        pal.success
    } else {
        pal.primary
    };
    let btn_bg = match edit_st {
        InteractionState::Hover => base_btn.lerp(pal.text_primary, 0.08),
        InteractionState::Pressed => base_btn.lerp(pal.text_primary, 0.14),
        _ => base_btn,
    };
    let btn_ink = if edit_active {
        pick_readable_ink_color(btn_bg)
    } else {
        pal.on_primary
    };
    ctx.painter
        .fill_rounded_rect(edit_r, StudioRadii::CONTROL, btn_bg);
    if pal.is_high_contrast {
        ctx.painter.stroke_rounded_rect(
            edit_r,
            StudioRadii::CONTROL,
            pal.outline_strong,
            1.5,
            false,
        );
    }
    if edit_st == InteractionState::FocusVisible {
        ctx.painter
            .draw_focus_ring(edit_r, StudioRadii::CONTROL, ctx.theme);
    }
    ctx.painter.draw_icon(
        if edit_active {
            IconKind::Check
        } else {
            IconKind::Sliders
        },
        edit_r.x + 16.0,
        edit_r.center_y(),
        14.0,
        btn_ink,
    );
    let edit_label = if edit_active {
        "Düzenleme Modu Aktif — Masaüstünde Sürükle / Bitir"
    } else {
        "Masaüstü Widget'larını Düzenle (Sürükle / Boyutlandır)"
    };
    ctx.painter.draw_text_role(
        edit_label,
        RectF::new(edit_r.x + 30.0, edit_r.y, edit_r.w - 38.0, edit_r.h),
        TypeRole::RowTitle,
        btn_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        edit_target,
        edit_r,
        A11yRole::Button,
        edit_label,
        None,
        edit_active,
    );

    // Recessed lock toggle box: Widget Konumlarını Kilitle
    let locked = ctx.state.widgets_locked;
    let lock_target = StudioHitTarget::TogglePref(PrefToggleId::WidgetsLocked);
    let lock_st = ctx.interaction(lock_target, false);
    let lock_bg = match lock_st {
        InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.05),
        InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.10),
        _ => pal.surface_card_inset,
    };
    ctx.painter
        .fill_rounded_rect(lock_r, StudioRadii::CONTROL, lock_bg);
    ctx.painter.stroke_rounded_rect(
        lock_r,
        StudioRadii::CONTROL,
        if lock_st == InteractionState::Hover {
            pal.outline_strong
        } else {
            pal.outline_variant
        },
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
    if lock_st == InteractionState::FocusVisible {
        ctx.painter
            .draw_focus_ring(lock_r, StudioRadii::CONTROL, ctx.theme);
    }
    ctx.painter.draw_icon(
        IconKind::Lock,
        lock_r.x + 14.0,
        lock_r.center_y(),
        13.0,
        if locked {
            pal.primary
        } else {
            pal.text_secondary
        },
    );
    ctx.painter.draw_text_role(
        "Widget Konumlarını Kilitle",
        RectF::new(lock_r.x + 26.0, lock_r.y, lock_r.w - 76.0, lock_r.h),
        TypeRole::Control,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let sw = RectF::new(lock_r.right() - 46.0, lock_r.center_y() - 9.5, 36.0, 19.0);
    ctx.painter
        .draw_toggle_switch(sw, locked, lock_st, ctx.theme);
    ctx.push_node(
        lock_target,
        lock_r,
        A11yRole::ToggleButton,
        "Widget Konumlarını Kilitle",
        Some(if locked {
            "Kilitli".into()
        } else {
            "Serbest".into()
        }),
        locked,
    );

    bar.bottom() + 12.0
}

fn render_desktop_presets_grid(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let pal = ctx.palette();
    let cols = ctx.layout.gallery_columns.max(1);
    let gap = 10.0_f32;
    let pw = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let ph = 58.0_f32;
    for (idx, preset) in DESKTOP_PRESETS.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let r = RectF::new(
            ctx.content_x() + col as f32 * (pw + gap),
            y + row as f32 * (ph + gap),
            pw,
            ph,
        );
        let active = ctx.state.active_desktop_preset == preset.id;
        let target = StudioHitTarget::SelectDesktopPreset(idx as u8);
        let st = ctx.interaction(target, active);
        draw_elevated_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
        if active {
            ctx.painter
                .stroke_rounded_rect(r, StudioRadii::NESTED_CARD, pal.primary, 2.0, false);
        } else if st == InteractionState::Hover {
            ctx.painter.stroke_rounded_rect(
                r,
                StudioRadii::NESTED_CARD,
                pal.outline_strong,
                1.2,
                false,
            );
        }
        if st == InteractionState::FocusVisible {
            ctx.painter
                .draw_focus_ring(r, StudioRadii::NESTED_CARD, ctx.theme);
        }
        ctx.painter.draw_text_role(
            preset.label_tr,
            RectF::new(r.x + 14.0, r.y + 10.0, r.w - 28.0, 18.0),
            TypeRole::RowTitle,
            if active {
                pal.primary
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
            preset.summary_tr,
            RectF::new(r.x + 14.0, r.y + 30.0, r.w - 28.0, 16.0),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, r, A11yRole::Button, preset.label_tr, None, active);
    }
    let preset_rows = DESKTOP_PRESETS.len().div_ceil(cols);
    y + preset_rows as f32 * (ph + gap) + 12.0
}

fn render_widget_filter_strip(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let pal = ctx.palette();
    let x = ctx.content_x();
    let max_x = x + ctx.content_w();
    let mut cx = x;
    let mut cy = y;
    let pill_h = 26.0_f32;
    for &filter in &WidgetGalleryFilter::ALL {
        let label = filter.label_tr();
        let pill_w = (label.chars().count() as f32 * 7.4 + 26.0).clamp(72.0, 168.0);
        if cx + pill_w > max_x && cx > x {
            cx = x;
            cy += pill_h + 7.0;
        }
        let r = RectF::new(cx, cy, pill_w, pill_h);
        let active = ctx.state.widget_filter == filter;
        let target = StudioHitTarget::SetWidgetFilter(filter);
        let st = ctx.interaction(target, active);
        draw_pill_chip(
            ctx.painter,
            r,
            label,
            active,
            st,
            &pal,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, r, A11yRole::TabItem, label, None, active);
        cx += pill_w + 6.0;
    }
    cy + pill_h + 14.0
}
