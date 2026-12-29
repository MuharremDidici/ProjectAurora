//! Per-widget catalog card renderer for `Widget Galerisi` (strictly `<= 500` prod LOC):
//! elevated `NESTED_CARD (12.0)` cards with full-pill 4-zone placement pills
//! (`SetDockWidgetZone`), Dock & Desktop Stil/Variant cycle selectors, and `◀`/`▶` reorder buttons.

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{draw_elevated_card, StudioPalette, StudioRadii};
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

/// Renders one elevated Dock or Desktop widget catalog card, including 4-Zone pills,
/// Stil/Variant selector, and `◀` / `▶` reorder arrows for every enabled Dock widget.
pub(crate) fn draw_widget_catalog_row(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    entry: &WidgetCatalogEntry,
    is_desktop_view: bool,
) {
    let pal = ctx.palette();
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

    let variant_n = if is_desktop_view {
        desktop_widget_variant_options(entry.id).len()
    } else {
        dock_widget_variant_options(entry.id).len()
    };
    let has_controls = if is_desktop_view {
        variant_n > 1
    } else {
        enabled
    };

    draw_elevated_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
    if is_desktop_view && enabled {
        ctx.painter
            .stroke_rounded_rect(r, StudioRadii::NESTED_CARD, pal.primary, 1.6, false);
    }

    let header_y = if has_controls {
        r.y + 4.0
    } else {
        r.y + (r.h - 40.0) * 0.5
    };
    let header_hit = RectF::new(r.x + 4.0, header_y, r.w - 8.0, 40.0);
    let st = ctx.interaction(target, false);
    match st {
        InteractionState::Hover => {
            ctx.painter
                .fill_rounded_rect(header_hit, StudioRadii::CONTROL, pal.surface_card_inset);
        }
        InteractionState::Pressed => {
            ctx.painter
                .fill_rounded_rect(header_hit, StudioRadii::CONTROL, pal.surface_track);
        }
        InteractionState::FocusVisible => {
            ctx.painter
                .draw_focus_ring(header_hit, StudioRadii::CONTROL, ctx.theme);
        }
        _ => {}
    }

    let header_cy = header_hit.center_y();
    let icon_col = if enabled {
        pal.primary
    } else {
        pal.text_secondary
    };
    ctx.painter
        .draw_icon(entry.icon, r.x + 20.0, header_cy, 15.0, icon_col);
    let text_w = (r.w - 94.0).max(80.0);
    draw_text(
        ctx,
        RectF::new(r.x + 36.0, header_y + 3.0, text_w, 17.0),
        entry.title_tr,
        TypeRole::RowTitle,
        pal.text_primary,
        TextAlign::Left,
    );
    let meta = if is_desktop_view {
        let hint = if enabled {
            "Masaüstünde aktif"
        } else {
            "Masaüstü"
        };
        format!("{hint} · {variant_n} stil")
    } else {
        format!("{} · {} stil", entry.condition_hint, variant_n)
    };
    let meta_col = if is_desktop_view && enabled {
        pal.primary
    } else {
        pal.text_secondary
    };
    draw_text(
        ctx,
        RectF::new(r.x + 36.0, header_y + 21.0, text_w, 15.0),
        &meta,
        TypeRole::ChipSecondary,
        meta_col,
        TextAlign::Left,
    );

    let sw = RectF::new(r.right() - 48.0, header_cy - 9.5, 36.0, 19.0);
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
            let style_x = r.x + 36.0;
            let style_r = RectF::new(
                style_x,
                r.y + 48.0,
                (r.right() - 12.0 - style_x).max(160.0),
                26.0,
            );
            let options = desktop_widget_variant_options(entry.id);
            let active_var = ctx.state.desktop_widget_variant(entry.id).to_string();
            draw_style_cycler_pill(
                ctx,
                style_r,
                entry.title_tr,
                options,
                &active_var,
                enabled,
                true,
                |next| StudioHitTarget::SetDesktopWidgetVariant {
                    widget_idx: desktop_idx,
                    variant_idx: next,
                },
                &pal,
            );
        }
    } else if enabled {
        draw_enabled_dock_controls(ctx, r, entry, dock_idx, &pal);
    }
}

fn draw_enabled_dock_controls(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    entry: &WidgetCatalogEntry,
    dock_idx: u16,
    pal: &StudioPalette,
) {
    let strip_x = r.x + 70.0;
    let strip_right = r.right() - 12.0;
    let strip_w = (strip_right - strip_x).max(160.0);
    let pill_h = 24.0_f32;

    // Row 2: Full-pill 4-Zone placement pills (`En Sol` | `Sol` | `Sağ` | `En Sağ`)
    let active_zone = ctx.state.dock_widget_zone(entry.id).to_string();
    let zone_y = r.y + 48.0;
    draw_text(
        ctx,
        RectF::new(r.x + 36.0, zone_y, 34.0, pill_h),
        "Bölge:",
        TypeRole::MicroBadge,
        pal.text_secondary,
        TextAlign::Left,
    );
    let pgap = 5.0_f32;
    let pw = (strip_w - pgap * 3.0) / 4.0;
    for (i, &(zlabel, zid, zidx)) in DOCK_ZONE_PILLS.iter().enumerate() {
        let pr = RectF::new(strip_x + i as f32 * (pw + pgap), zone_y, pw, pill_h);
        let ztarget = StudioHitTarget::SetDockWidgetZone {
            widget_idx: dock_idx,
            zone_idx: zidx,
        };
        let zselected = active_zone == zid;
        let zst = ctx.interaction(ztarget, zselected);
        draw_control_pill_bg(ctx, pr, pill_h * 0.5, zselected, false, zst, pal);
        let zink = if zselected {
            pal.on_primary
        } else {
            pal.text_primary
        };
        draw_text(
            ctx,
            pr,
            zlabel,
            TypeRole::MicroBadge,
            zink,
            TextAlign::Center,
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

    // Row 3: Stil/Variant pill cycler + ◀ / ▶ order arrows
    let style_y = r.y + 77.0;
    draw_text(
        ctx,
        RectF::new(r.x + 36.0, style_y, 34.0, pill_h),
        "Stil:",
        TypeRole::MicroBadge,
        pal.text_secondary,
        TextAlign::Left,
    );
    let arrow_w = 26.0_f32;
    let right_btn = RectF::new(strip_right - arrow_w, style_y, arrow_w, pill_h);
    let left_btn = RectF::new(right_btn.x - 5.0 - arrow_w, style_y, arrow_w, pill_h);
    let style_r = RectF::new(
        strip_x,
        style_y,
        (left_btn.x - 6.0 - strip_x).max(96.0),
        pill_h,
    );
    let options = dock_widget_variant_options(entry.id);
    let active_var = ctx.state.dock_widget_variant(entry.id).to_string();
    draw_style_cycler_pill(
        ctx,
        style_r,
        entry.title_tr,
        options,
        &active_var,
        false,
        false,
        |next| StudioHitTarget::SetDockWidgetVariant {
            widget_idx: dock_idx,
            variant_idx: next,
        },
        pal,
    );
    draw_reorder_arrow(
        ctx,
        left_btn,
        dock_idx,
        -1,
        IconKind::ChevronLeft,
        &format!("{} — Sola Taşı (◀)", entry.title_tr),
        pal,
    );
    draw_reorder_arrow(
        ctx,
        right_btn,
        dock_idx,
        1,
        IconKind::ChevronRight,
        &format!("{} — Sağa Taşı (▶)", entry.title_tr),
        pal,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_style_cycler_pill<F>(
    ctx: &mut PageCtx<'_, '_>,
    style_r: RectF,
    title_tr: &str,
    options: &[(&str, &str)],
    active_var: &str,
    force_tint: bool,
    prefix_stil: bool,
    make_target: F,
    pal: &StudioPalette,
) where
    F: FnOnce(u8) -> StudioHitTarget,
{
    let active_idx = options
        .iter()
        .position(|&(id, _)| id == active_var)
        .unwrap_or(0);
    let (_, active_label) = options
        .get(active_idx)
        .copied()
        .unwrap_or(("default", "Standart"));
    let next_idx = ((active_idx + 1) % options.len().max(1)) as u8;
    let vtarget = make_target(next_idx);
    let is_custom = active_idx > 0;
    let vst = ctx.interaction(vtarget, false);
    draw_control_pill_bg(
        ctx,
        style_r,
        style_r.h * 0.5,
        false,
        force_tint || is_custom,
        vst,
        pal,
    );
    ctx.painter.draw_icon(
        IconKind::Sparkles,
        style_r.x + 12.0,
        style_r.center_y(),
        10.5,
        pal.primary,
    );
    let badge_w = if prefix_stil { 50.0 } else { 44.0 };
    let label = if prefix_stil {
        format!("Stil: {active_label}")
    } else {
        active_label.to_string()
    };
    draw_text(
        ctx,
        RectF::new(
            style_r.x + 22.0,
            style_r.y,
            (style_r.w - badge_w - 32.0).max(40.0),
            style_r.h,
        ),
        &label,
        TypeRole::MicroBadge,
        pal.text_primary,
        TextAlign::Left,
    );
    let count_badge = format!("({}/{}) ▸", active_idx + 1, options.len());
    let badge_col = if vst == InteractionState::Hover {
        pal.primary
    } else {
        pal.text_secondary
    };
    draw_text(
        ctx,
        RectF::new(
            style_r.right() - badge_w - 8.0,
            style_r.y,
            badge_w,
            style_r.h,
        ),
        &count_badge,
        TypeRole::MicroBadge,
        badge_col,
        TextAlign::Right,
    );
    ctx.push_node(
        vtarget,
        style_r,
        A11yRole::Button,
        &format!(
            "{title_tr} — Stil: {active_label} ({}/{})",
            active_idx + 1,
            options.len()
        ),
        Some(active_var.to_string()),
        is_custom,
    );
}

fn draw_reorder_arrow(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    widget_idx: u16,
    delta: i8,
    icon: IconKind,
    label: &str,
    pal: &StudioPalette,
) {
    let target = StudioHitTarget::MoveDockWidgetOrder { widget_idx, delta };
    let st = ctx.interaction(target, false);
    draw_control_pill_bg(ctx, rect, rect.h * 0.5, false, false, st, pal);
    ctx.painter.draw_icon(
        icon,
        rect.center_x(),
        rect.center_y(),
        12.0,
        pal.text_primary,
    );
    let val = if delta < 0 { "-1" } else { "+1" };
    ctx.push_node(
        target,
        rect,
        A11yRole::Button,
        label,
        Some(val.into()),
        false,
    );
}

fn draw_control_pill_bg(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    radius: f32,
    selected: bool,
    tinted: bool,
    st: InteractionState,
    pal: &StudioPalette,
) {
    if selected {
        ctx.painter.fill_rounded_rect(r, radius, pal.primary);
        if pal.is_high_contrast {
            ctx.painter
                .stroke_rounded_rect(r, radius, pal.outline_strong, 1.5, false);
        }
    } else {
        let base = if tinted {
            pal.primary_soft
        } else {
            pal.surface_card_inset
        };
        let fill = match st {
            InteractionState::Hover => base.lerp(pal.text_primary, 0.06),
            InteractionState::Pressed => base.lerp(pal.text_primary, 0.11),
            _ => base,
        };
        let (border, bw) = if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            (pal.outline_strong, 1.2)
        } else if tinted {
            (pal.primary.with_alpha(0.45), 1.0)
        } else {
            (
                pal.outline_variant,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
            )
        };
        ctx.painter.fill_rounded_rect(r, radius, fill);
        ctx.painter
            .stroke_rounded_rect(r, radius, border, bw, false);
    }
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(r, radius, ctx.theme);
    }
}

fn draw_text(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    text: &str,
    role: TypeRole,
    color: aurora_core::Color,
    align: TextAlign,
) {
    ctx.painter.draw_text_role(
        text,
        r,
        role,
        color,
        align,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
}
