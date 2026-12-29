//! **Widget Galerisi** Studio page:
//! - Top prominent Desktop Widget Edit Mode launcher (`Masaüstü Widget'larını Düzenle`)
//!   + `Widget Konumlarını Kilitle` lock toggle
//! - 6-surface **Masaüstü Widget Teması (6 Yüzey)** segmented pill bar (`SetDesktopWidgetSkin`)
//! - 66 Dock/Island widgets with 4-Zone placement pills (`En Sol` | `Sol` | `Sağ` | `En Sağ`),
//!   Stil/Variant selector (`SetDockWidgetVariant`), and `◀` / `▶` reorder buttons (`MoveDockWidgetOrder`)
//! - 23 Desktop (`HWND_BOTTOM`) widgets with per-widget Stil/Variant selectors,
//!   6 Zero-Overlap Presets, and Custom JSON SDK import.

use aurora_core::ColorMode;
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
use crate::widgets_catalog::{
    desktop_widget_variant_options, filtered_widget_entries, DESKTOP_WIDGET_CATALOG,
    DOCK_WIDGET_CATALOG,
};

/// Renders the **66 Dock/Island & 23 Desktop Widgets Gallery** page.
pub fn render_widgets_gallery_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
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

    // 0a. Top Prominent Desktop Widget Edit Launcher + Lock Toggle Action Bar
    y = render_desktop_edit_action_bar(ctx, y);

    // 0b. BUG #5: Masaüstü Widget Teması (6 Yüzey) 1-Click Segmented Pill Bar
    y = render_desktop_skin_bar(ctx, y);

    // 1. Category Filter Strip
    y = render_widget_filter_strip(ctx, y);

    // 2. Filterable Widget Grid with 4-Zone Pills + Stil Picker + ◀/▶ Reorder Arrows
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
            .fill_rounded_rect(hi, 6.0, ctx.theme.accent_soft);
    }

    // 2b. Helpful Turkish live-interaction tip for Dock or Desktop widgets
    if is_desktop_view {
        y = render_desktop_variant_tip(ctx, y);
    } else {
        y = render_dock_interaction_tip(ctx, y);
    }

    let list_cols = if ctx.content_w() >= 680.0 { 2 } else { 1 };
    let gap = 12.0_f32;
    let cw = (ctx.content_w() - gap * (list_cols as f32 - 1.0)) / list_cols as f32;
    let mut row_y = y;

    for chunk in entries.chunks(list_cols) {
        let row_h = if is_desktop_view {
            let has_variants = chunk
                .iter()
                .any(|e| desktop_widget_variant_options(e.id).len() > 1);
            if has_variants {
                80.0
            } else {
                50.0
            }
        } else {
            let row_has_controls = chunk
                .iter()
                .any(|e| ctx.state.enabled_dock_widgets.contains(e.id));
            if row_has_controls {
                106.0
            } else {
                48.0
            }
        };

        for (col, entry) in chunk.iter().enumerate() {
            let r = RectF::new(ctx.content_x() + col as f32 * (cw + gap), row_y, cw, row_h);
            draw_widget_catalog_row(ctx, r, entry, is_desktop_view);
        }
        row_y += row_h + 2.0;
    }

    // 3. 6 Zero-Overlap Desktop Presets
    let mut y = ctx.draw_kicker(row_y + 12.0, "6 Masaüstü Düzen Ön Ayarı (Çakışmasız)");
    y = render_desktop_presets_grid(ctx, y);

    // 4. Smart Conditional Visibility, Cycling Groups & Custom SDK
    y = ctx.draw_toggle_row(
        y,
        "widgets-conditional",
        "Koşullu Akıllı Görünürlük (HardwareNeed)",
        "Pil, Bluetooth veya aktif medya yokken gereksiz çipleri otomatik olarak gizler.",
        ctx.state.conditional_visibility_enabled,
        StudioHitTarget::ToggleConditionalVisibility,
        true,
    );
    y = ctx.draw_toggle_row(
        y,
        "widgets-cycling",
        "Widget Döngü Grupları (Slot Cycling)",
        "Tek Dock yuvasında fare tekerleği veya zamanlayıcıyla birden çok widget döndürür.",
        ctx.state.cycling_groups_enabled,
        StudioHitTarget::ToggleCyclingGroups,
        true,
    );
    y = ctx.draw_action_row(
        y,
        "widgets-sdk",
        "Özel Widget SDK (Deklaratif JSON)",
        "Korumalı tipografi ve tema belirteçleriyle yerel özel widget manifesti içe aktarın.",
        "JSON İçe Aktar",
        false,
        StudioHitTarget::ImportCustomWidget,
        false,
    );

    y + 18.0
}

fn render_desktop_edit_action_bar(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let stacked = w < 630.0;
    let bar_h = if stacked { 96.0 } else { 56.0 };
    let bar = RectF::new(x, y, w, bar_h);

    let hl = matches!(
        ctx.state.highlighted_setting_id.as_deref(),
        Some("widgets-desktop-edit" | "widgets-locked")
    );
    let bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.82)
    };
    ctx.painter.fill_rounded_rect(bar, 12.0, bg);
    ctx.painter.stroke_rounded_rect(
        bar,
        12.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_strong.with_alpha(0.65)
        },
        if hl { 1.5 } else { 1.0 },
        false,
    );

    let (edit_r, lock_r) = if stacked {
        (
            RectF::new(bar.x + 10.0, bar.y + 9.0, bar.w - 20.0, 36.0),
            RectF::new(bar.x + 10.0, bar.y + 52.0, bar.w - 20.0, 34.0),
        )
    } else {
        let lock_w = 246.0_f32.min(bar.w * 0.39);
        let edit_w = (bar.w - lock_w - 30.0).max(240.0);
        (
            RectF::new(bar.x + 10.0, bar.y + 10.0, edit_w, 36.0),
            RectF::new(bar.right() - lock_w - 10.0, bar.y + 10.0, lock_w, 36.0),
        )
    };

    // Bright primary Desktop Widget Edit Mode button
    let edit_active = ctx.state.desktop_widgets_edit_active;
    let edit_target = StudioHitTarget::ToggleDesktopWidgetsEdit;
    let edit_st = ctx.interaction(edit_target, edit_active);
    let btn_bg = if edit_active {
        ctx.theme.state_success
    } else if edit_st == InteractionState::Hover {
        ctx.theme.accent_primary.with_alpha(0.90)
    } else {
        ctx.theme.accent_primary
    };
    let btn_ink = pick_readable_ink_color(btn_bg);
    ctx.painter.fill_rounded_rect(edit_r, 8.5, btn_bg);
    if edit_st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(edit_r, 8.5, ctx.theme);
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

    // Right lock toggle pill: Widget Konumlarını Kilitle
    let locked = ctx.state.widgets_locked;
    let lock_target = StudioHitTarget::TogglePref(PrefToggleId::WidgetsLocked);
    let lock_st = ctx.interaction(lock_target, false);
    ctx.painter.fill_rounded_rect(
        lock_r,
        8.5,
        if is_light {
            ctx.theme.surface2
        } else {
            ctx.theme.surface_recessed
        },
    );
    ctx.painter
        .stroke_rounded_rect(lock_r, 8.5, ctx.theme.border_subtle, 1.0, false);
    ctx.painter.draw_icon(
        IconKind::Lock,
        lock_r.x + 14.0,
        lock_r.center_y(),
        13.0,
        if locked {
            ctx.theme.accent_primary
        } else {
            ctx.theme.text_secondary
        },
    );
    ctx.painter.draw_text_role(
        "Widget Konumlarını Kilitle",
        RectF::new(lock_r.x + 26.0, lock_r.y, lock_r.w - 76.0, lock_r.h),
        TypeRole::Control,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let sw = RectF::new(lock_r.right() - 44.0, lock_r.center_y() - 9.5, 36.0, 19.0);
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

    bar.bottom() + 10.0
}

fn render_desktop_presets_grid(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let cols = ctx.layout.gallery_columns.max(1);
    let gap = 10.0_f32;
    let pw = (ctx.content_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let ph = 52.0_f32;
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
        let style = ctx
            .painter
            .draw_interaction_frame(r, 9.0, st, false, ctx.theme);
        if active {
            ctx.painter
                .stroke_rounded_rect(r, 9.0, ctx.theme.accent_primary, 1.5, false);
        }
        ctx.painter.draw_text_role(
            preset.label_tr,
            RectF::new(r.x + 12.0, r.y + 8.0, r.w - 24.0, 17.0),
            TypeRole::RowTitle,
            style.ink,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            preset.summary_tr,
            RectF::new(r.x + 12.0, r.y + 26.0, r.w - 24.0, 15.0),
            TypeRole::Caption,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, r, A11yRole::Button, preset.label_tr, None, active);
    }
    let preset_rows = DESKTOP_PRESETS.len().div_ceil(cols);
    y + preset_rows as f32 * (ph + gap) + 10.0
}

fn render_widget_filter_strip(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let max_x = x + ctx.content_w();
    let mut cx = x;
    let mut cy = y;
    for &filter in &WidgetGalleryFilter::ALL {
        let label = filter.label_tr();
        let pill_w = (label.chars().count() as f32 * 6.8 + 20.0).clamp(68.0, 146.0);
        if cx + pill_w > max_x && cx > x {
            cx = x;
            cy += 28.0;
        }
        let r = RectF::new(cx, cy, pill_w, 23.0);
        let active = ctx.state.widget_filter == filter;
        let target = StudioHitTarget::SetWidgetFilter(filter);
        let st = ctx.interaction(target, active);
        let style = ctx
            .painter
            .draw_interaction_frame(r, 7.0, st, active, ctx.theme);
        ctx.painter.draw_text_role(
            label,
            r,
            TypeRole::MicroBadge,
            style.ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, r, A11yRole::TabItem, label, None, active);
        cx += pill_w + 6.0;
    }
    cy + 34.0
}
