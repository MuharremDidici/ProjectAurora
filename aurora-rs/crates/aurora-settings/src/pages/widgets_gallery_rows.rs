//! Per-widget catalog row renderer for `Widget Galerisi` (strictly `<= 500` prod LOC):
//! renders 4-zone placement pills (`SetDockWidgetZone`), Dock & Desktop Stil/Variant
//! cycle selectors (`SetDockWidgetVariant`, `SetDesktopWidgetVariant`), and `◀` / `▶`
//! reorder controls (`MoveDockWidgetOrder`).

use aurora_core::ColorMode;
use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;
use crate::widgets_catalog::{
    desktop_widget_variant_options, dock_widget_variant_options, WidgetCatalogEntry,
    DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
};

const DOCK_ZONE_PILLS: [(&str, &str, u8); 4] = [
    ("En Sol", "far-left", 0),
    ("Sol", "apps-left", 1),
    ("Sağ", "apps-right", 2),
    ("En Sağ", "far-right", 3),
];

/// Renders one Dock or Desktop widget catalog card, including 4-Zone pills, Stil/Variant
/// selector, and `◀` / `▶` reorder arrows for every enabled Dock widget.
pub(crate) fn draw_widget_catalog_row(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    entry: &WidgetCatalogEntry,
    is_desktop_view: bool,
) {
    let dock_idx = DOCK_WIDGET_CATALOG
        .iter()
        .position(|d| d.id == entry.id)
        .unwrap_or(0) as u16;
    let desktop_idx = DESKTOP_WIDGET_CATALOG
        .iter()
        .position(|d| d.id == entry.id)
        .unwrap_or(0) as u16;
    let enabled = if is_desktop_view {
        ctx.state.enabled_desktop_widgets.contains(entry.id)
    } else {
        ctx.state.enabled_dock_widgets.contains(entry.id)
    };
    let target = if is_desktop_view {
        StudioHitTarget::ToggleDesktopWidget(desktop_idx)
    } else {
        StudioHitTarget::ToggleDockWidget(dock_idx)
    };

    let is_light = ctx.theme.color_mode == ColorMode::Light;
    if is_desktop_view && enabled {
        let card_bg = RectF::new(r.x + 1.0, r.y + 2.0, r.w - 2.0, r.h - 4.0);
        let tint = if is_light {
            ctx.theme.accent_primary.with_alpha(0.055)
        } else {
            ctx.theme.accent_soft.with_alpha(0.24)
        };
        ctx.painter.fill_rounded_rect(card_bg, 8.0, tint);
        ctx.painter.fill_rounded_rect(
            RectF::new(r.x + 2.0, r.y + 9.0, 3.0, (r.h - 18.0).max(16.0)),
            1.5,
            ctx.theme.accent_primary,
        );
    }

    let header_hit = RectF::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, 38.0);
    let st = ctx.interaction(target, false);
    if st == InteractionState::Hover {
        ctx.painter
            .fill_rounded_rect(header_hit, 7.0, ctx.theme.control_hover);
    } else if st == InteractionState::Pressed {
        ctx.painter
            .fill_rounded_rect(header_hit, 7.0, ctx.theme.control_pressed);
    } else if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(header_hit, 7.0, ctx.theme);
    }

    let header_cy = r.y + 22.0;
    ctx.painter.draw_icon(
        entry.icon,
        r.x + 16.0,
        header_cy,
        15.0,
        if enabled {
            ctx.theme.accent_primary
        } else {
            ctx.theme.text_secondary
        },
    );
    ctx.painter.draw_text_role(
        entry.title_tr,
        RectF::new(r.x + 32.0, r.y + 5.0, (r.w - 86.0).max(80.0), 17.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let variant_n = if is_desktop_view {
        desktop_widget_variant_options(entry.id).len()
    } else {
        dock_widget_variant_options(entry.id).len()
    };
    let meta = if is_desktop_view {
        let state_hint = if enabled {
            "Masaüstünde aktif"
        } else {
            "Masaüstü"
        };
        format!("{state_hint} · {variant_n} stil")
    } else {
        format!("{} · {} stil", entry.condition_hint, variant_n)
    };
    ctx.painter.draw_text_role(
        &meta,
        RectF::new(r.x + 32.0, r.y + 22.0, (r.w - 86.0).max(80.0), 15.0),
        TypeRole::ChipSecondary,
        if is_desktop_view && enabled {
            ctx.theme.accent_primary
        } else {
            ctx.theme.text_secondary
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let sw = RectF::new(r.right() - 42.0, header_cy - 9.5, 36.0, 19.0);
    ctx.painter.draw_toggle_switch(sw, enabled, st, ctx.theme);
    ctx.push_node(
        target,
        header_hit,
        A11yRole::ToggleButton,
        entry.title_tr,
        Some(meta),
        enabled,
    );

    if is_desktop_view {
        if variant_n > 1 {
            draw_desktop_variant_controls(ctx, r, entry, desktop_idx, enabled);
        }
    } else if enabled {
        draw_enabled_dock_controls(ctx, r, entry, dock_idx);
    }

    ctx.painter.draw_hairline_divider(
        r.x,
        r.bottom(),
        r.right(),
        r.bottom(),
        ctx.theme,
        ctx.dpi_scale,
    );
}

fn draw_enabled_dock_controls(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    entry: &WidgetCatalogEntry,
    dock_idx: u16,
) {
    let strip_x = r.x + 70.0;
    let strip_right = r.right() - 6.0;
    let strip_w = (strip_right - strip_x).max(160.0);

    // Row 2: 4-Zone placement pills (`En Sol` | `Sol` | `Sağ` | `En Sağ`)
    let active_zone = ctx.state.dock_widget_zone(entry.id).to_string();
    let zone_y = r.y + 44.0;
    let pill_h = 24.0_f32;
    ctx.painter.draw_text_role(
        "Bölge:",
        RectF::new(r.x + 32.0, zone_y, 36.0, pill_h),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let pgap = 4.0_f32;
    let pw = (strip_w - pgap * 3.0) / 4.0;
    for (i, &(zlabel, zid, zidx)) in DOCK_ZONE_PILLS.iter().enumerate() {
        let pr = RectF::new(strip_x + i as f32 * (pw + pgap), zone_y, pw, pill_h);
        let ztarget = StudioHitTarget::SetDockWidgetZone {
            widget_idx: dock_idx,
            zone_idx: zidx,
        };
        let zselected = active_zone == zid;
        let zst = ctx.interaction(ztarget, zselected);
        if zselected {
            ctx.painter
                .fill_rounded_rect(pr, 6.0, ctx.theme.accent_primary);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(pr, 6.0, zst, false, ctx.theme);
        }
        ctx.painter.draw_text_role(
            zlabel,
            pr,
            TypeRole::MicroBadge,
            if zselected {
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
        ctx.push_node(
            ztarget,
            pr,
            A11yRole::TabItem,
            &format!("{} — {}", entry.title_tr, zlabel),
            Some(zid.to_string()),
            zselected,
        );
    }

    // Row 3: Stil/Variant cycle selector + ◀ / ▶ order arrows
    let style_y = r.y + 73.0;
    ctx.painter.draw_text_role(
        "Stil:",
        RectF::new(r.x + 32.0, style_y, 36.0, pill_h),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let arrow_w = 26.0_f32;
    let right_btn = RectF::new(strip_right - arrow_w, style_y, arrow_w, pill_h);
    let left_btn = RectF::new(right_btn.x - 4.0 - arrow_w, style_y, arrow_w, pill_h);
    let style_w = (left_btn.x - 6.0 - strip_x).max(96.0);
    let style_r = RectF::new(strip_x, style_y, style_w, pill_h);

    let options = dock_widget_variant_options(entry.id);
    let active_var = ctx.state.dock_widget_variant(entry.id).to_string();
    let active_idx = options
        .iter()
        .position(|&(id, _)| id == active_var)
        .unwrap_or(0);
    let (_, active_label) = options
        .get(active_idx)
        .copied()
        .unwrap_or(("default", "Standart"));
    let next_idx = ((active_idx + 1) % options.len().max(1)) as u8;

    let vtarget = StudioHitTarget::SetDockWidgetVariant {
        widget_idx: dock_idx,
        variant_idx: next_idx,
    };
    let is_custom_var = active_idx > 0;
    let vst = ctx.interaction(vtarget, false);
    let _ = ctx
        .painter
        .draw_interaction_frame(style_r, 6.0, vst, false, ctx.theme);
    if is_custom_var {
        ctx.painter
            .fill_rounded_rect(style_r, 6.0, ctx.theme.accent_soft);
        ctx.painter.stroke_rounded_rect(
            style_r,
            6.0,
            ctx.theme.accent_primary.with_alpha(0.42),
            1.0,
            false,
        );
    }
    ctx.painter.draw_icon(
        IconKind::Sparkles,
        style_r.x + 11.0,
        style_r.center_y(),
        10.5,
        ctx.theme.accent_primary,
    );
    ctx.painter.draw_text_role(
        active_label,
        RectF::new(
            style_r.x + 21.0,
            style_r.y,
            (style_r.w - 72.0).max(40.0),
            style_r.h,
        ),
        TypeRole::MicroBadge,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let count_badge = format!("({}/{}) ▸", active_idx + 1, options.len());
    ctx.painter.draw_text_role(
        &count_badge,
        RectF::new(style_r.right() - 50.0, style_r.y, 44.0, style_r.h),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        vtarget,
        style_r,
        A11yRole::Button,
        &format!(
            "{} — Stil: {} ({}/{})",
            entry.title_tr,
            active_label,
            active_idx + 1,
            options.len()
        ),
        Some(active_var),
        is_custom_var,
    );

    draw_reorder_arrow(
        ctx,
        left_btn,
        dock_idx,
        -1,
        IconKind::ChevronLeft,
        &format!("{} — Sola Taşı (◀)", entry.title_tr),
    );
    draw_reorder_arrow(
        ctx,
        right_btn,
        dock_idx,
        1,
        IconKind::ChevronRight,
        &format!("{} — Sağa Taşı (▶)", entry.title_tr),
    );
}

fn draw_desktop_variant_controls(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    entry: &WidgetCatalogEntry,
    desktop_idx: u16,
    enabled: bool,
) {
    let pill_h = 25.0_f32;
    let style_y = r.y + 44.0;
    let style_x = r.x + 32.0;
    let style_w = (r.right() - 6.0 - style_x).max(160.0);
    let style_r = RectF::new(style_x, style_y, style_w, pill_h);

    let options = desktop_widget_variant_options(entry.id);
    let active_var = ctx.state.desktop_widget_variant(entry.id).to_string();
    let active_idx = options
        .iter()
        .position(|&(id, _)| id == active_var)
        .unwrap_or(0);
    let (_, active_label) = options
        .get(active_idx)
        .copied()
        .unwrap_or(("default", "Standart"));
    let next_idx = ((active_idx + 1) % options.len().max(1)) as u8;

    let vtarget = StudioHitTarget::SetDesktopWidgetVariant {
        widget_idx: desktop_idx,
        variant_idx: next_idx,
    };
    let is_custom_var = active_idx > 0;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let vst = ctx.interaction(vtarget, false);
    let _ = ctx
        .painter
        .draw_interaction_frame(style_r, 6.5, vst, false, ctx.theme);
    if enabled || is_custom_var {
        let pill_fill = if is_light {
            if enabled {
                ctx.theme.surface_elevated
            } else {
                ctx.theme.accent_primary.with_alpha(0.06)
            }
        } else {
            ctx.theme.accent_soft
        };
        ctx.painter.fill_rounded_rect(style_r, 6.5, pill_fill);
        ctx.painter.stroke_rounded_rect(
            style_r,
            6.5,
            ctx.theme
                .accent_primary
                .with_alpha(if enabled { 0.48 } else { 0.30 }),
            1.0,
            false,
        );
    }
    ctx.painter.draw_icon(
        IconKind::Sparkles,
        style_r.x + 11.0,
        style_r.center_y(),
        10.5,
        ctx.theme.accent_primary,
    );
    let pill_label = format!("Stil: {active_label}");
    ctx.painter.draw_text_role(
        &pill_label,
        RectF::new(
            style_r.x + 21.0,
            style_r.y,
            (style_r.w - 82.0).max(56.0),
            style_r.h,
        ),
        TypeRole::MicroBadge,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let count_badge = format!("({}/{}) ▸", active_idx + 1, options.len());
    ctx.painter.draw_text_role(
        &count_badge,
        RectF::new(style_r.right() - 58.0, style_r.y, 52.0, style_r.h),
        TypeRole::MicroBadge,
        if vst == InteractionState::Hover {
            ctx.theme.accent_primary
        } else {
            ctx.theme.text_secondary
        },
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        vtarget,
        style_r,
        A11yRole::Button,
        &format!(
            "{} — Stil: {} ({}/{})",
            entry.title_tr,
            active_label,
            active_idx + 1,
            options.len()
        ),
        Some(active_var),
        is_custom_var,
    );
}

fn draw_reorder_arrow(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    widget_idx: u16,
    delta: i8,
    icon: IconKind,
    label: &str,
) {
    let target = StudioHitTarget::MoveDockWidgetOrder { widget_idx, delta };
    let st = ctx.interaction(target, false);
    let style = ctx
        .painter
        .draw_interaction_frame(rect, 6.0, st, false, ctx.theme);
    ctx.painter
        .draw_icon(icon, rect.center_x(), rect.center_y(), 12.0, style.ink);
    ctx.push_node(
        target,
        rect,
        A11yRole::Button,
        label,
        Some(if delta < 0 { "-1" } else { "+1" }.into()),
        false,
    );
}
