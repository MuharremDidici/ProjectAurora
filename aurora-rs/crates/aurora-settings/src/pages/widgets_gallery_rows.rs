//! Per-widget catalog card renderer for `Widget Galerisi` (strictly `<= 500` prod LOC):
//! elevated `NESTED_CARD (12.0)` cards with full-pill 4-zone placement pills
//! (`SetDockWidgetZone`), Dock & Desktop Stil/Variant cycle selectors, and `◀`/`▶` reorder buttons.

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{
    draw_atelier_selected_card, draw_elevated_card, draw_icon_medallion, MedallionHue,
    StudioPalette, StudioRadii,
};
use crate::widgets_catalog::{
    desktop_widget_variant_options, dock_widget_variant_options, WidgetCatalogEntry,
    WidgetGalleryFilter, DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
};

const DOCK_ZONE_PILLS: [(&str, &str, u8); 4] = [
    ("En Sol", "far-left", 0),
    ("Sol", "apps-left", 1),
    ("Sağ", "apps-right", 2),
    ("En Sağ", "far-right", 3),
];

fn widget_medallion_hue(entry: &WidgetCatalogEntry) -> MedallionHue {
    match entry.id {
        "clock" | "world-clock-desk" | "countdown" | "pomodoro" => MedallionHue::Amber,
        "media" | "audio-mixer" | "photo-frame" | "music" => MedallionHue::Violet,
        "weather" | "network-desk" | "net-speed" | "ping" => MedallionHue::Sky,
        "battery" | "system" | "storage-desk" | "market" => MedallionHue::Emerald,
        "quick-drop" | "local-ai" | "ai-quota" | "launcher" => MedallionHue::Teal,
        "daily-brief" | "calendar" | "notes" | "todo" | "habits-desk" | "focus-rings" => {
            MedallionHue::Sapphire
        }
        _ => match entry.category {
            WidgetGalleryFilter::Media => MedallionHue::Violet,
            WidgetGalleryFilter::Network => MedallionHue::Sky,
            WidgetGalleryFilter::System => MedallionHue::Emerald,
            WidgetGalleryFilter::DeveloperAi => MedallionHue::Teal,
            WidgetGalleryFilter::Core => MedallionHue::Amber,
            _ => MedallionHue::Sapphire,
        },
    }
}

/// Renders one elevated Dock or Desktop widget catalog card with calm Atelier left-accent
/// selection, frosted semantic icon medallion, 4-Zone pill trough, and quiet recessed style pill.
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

    let st = ctx.interaction(target, false);
    if enabled {
        draw_atelier_selected_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, true);
    } else {
        draw_elevated_card(ctx.painter, r, StudioRadii::NESTED_CARD, &pal, false);
        if st == InteractionState::Hover {
            ctx.painter.stroke_rounded_rect(
                r,
                StudioRadii::NESTED_CARD,
                pal.outline_strong,
                1.0,
                false,
            );
        }
    }

    let header_y = if has_controls {
        r.y + 6.0
    } else {
        r.y + (r.h - 42.0) * 0.5
    };
    let header_hit = RectF::new(r.x + 6.0, header_y, r.w - 12.0, 40.0);
    match st {
        InteractionState::Hover => {
            ctx.painter.fill_rounded_rect(
                header_hit,
                StudioRadii::CONTROL,
                pal.surface_card_inset.with_alpha(0.65),
            );
        }
        InteractionState::Pressed => {
            ctx.painter.fill_rounded_rect(
                header_hit,
                StudioRadii::CONTROL,
                pal.surface_track.with_alpha(0.80),
            );
        }
        InteractionState::FocusVisible => {
            ctx.painter
                .draw_focus_ring(header_hit, StudioRadii::CONTROL, ctx.theme);
        }
        _ => {}
    }

    let header_cy = header_hit.center_y();
    draw_icon_medallion(
        ctx.painter,
        r.x + 28.0,
        header_cy,
        30.0,
        entry.icon,
        widget_medallion_hue(entry),
        enabled,
        &pal,
    );
    let text_x = r.x + 51.0;
    let text_w = (r.w - 110.0).max(80.0);
    draw_text(
        ctx,
        RectF::new(text_x, header_y + 3.0, text_w, 17.0),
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
    let meta_x = if is_desktop_view && enabled {
        ctx.painter
            .fill_circle(text_x + 3.0, header_y + 28.5, 2.3, pal.primary);
        text_x + 9.0
    } else {
        text_x
    };
    draw_text(
        ctx,
        RectF::new(
            meta_x,
            header_y + 21.0,
            (text_w - (meta_x - text_x)).max(40.0),
            15.0,
        ),
        &meta,
        TypeRole::ChipSecondary,
        pal.text_secondary,
        TextAlign::Left,
    );

    let sw = RectF::new(r.right() - 48.0, header_cy - 9.0, 34.0, 18.0);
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
            let style_x = r.x + 13.0;
            let style_r = RectF::new(
                style_x,
                r.y + 50.0,
                (r.right() - 13.0 - style_x).max(160.0),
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
    let strip_x = r.x + 54.0;
    let strip_right = r.right() - 12.0;
    let strip_w = (strip_right - strip_x).max(160.0);
    let pill_h = 24.0_f32;

    // Row 2: Recessed full-pill 4-Zone trough (`En Sol` | `Sol` | `Sağ` | `En Sağ`)
    let active_zone = ctx.state.dock_widget_zone(entry.id).to_string();
    let zone_y = r.y + 49.0;
    draw_text(
        ctx,
        RectF::new(r.x + 14.0, zone_y, 38.0, pill_h),
        "Bölge",
        TypeRole::MicroBadge,
        pal.text_secondary,
        TextAlign::Left,
    );
    let trough = RectF::new(strip_x, zone_y, strip_w, pill_h);
    let trough_rad = trough.h * 0.5;
    ctx.painter
        .fill_rounded_rect(trough, trough_rad, pal.surface_track);
    ctx.painter.stroke_rounded_rect(
        trough,
        trough_rad,
        pal.outline_variant,
        if pal.is_high_contrast { 1.25 } else { 0.85 },
        false,
    );
    let inner = trough.inset(2.0, 2.0);
    let pgap = 2.0_f32;
    let pw = (inner.w - pgap * 3.0) / 4.0;
    for (i, &(zlabel, zid, zidx)) in DOCK_ZONE_PILLS.iter().enumerate() {
        let pr = RectF::new(inner.x + i as f32 * (pw + pgap), inner.y, pw, inner.h);
        let ztarget = StudioHitTarget::SetDockWidgetZone {
            widget_idx: dock_idx,
            zone_idx: zidx,
        };
        let zselected = active_zone == zid;
        let zst = ctx.interaction(ztarget, zselected);
        let cap_rad = pr.h * 0.5;
        if zselected {
            ctx.painter
                .fill_rounded_rect(pr, cap_rad, pal.chip_selected_fill);
            ctx.painter.stroke_rounded_rect(
                pr,
                cap_rad,
                pal.chip_selected_border,
                if pal.is_high_contrast { 1.25 } else { 0.9 },
                false,
            );
        } else if zst == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(pr, cap_rad, pal.surface_card_inset.with_alpha(0.70));
        }
        if zst == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(pr, cap_rad, ctx.theme);
        }
        let zink = if zselected {
            pal.chip_selected_ink
        } else {
            pal.text_secondary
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

    // Row 3: Stil/Variant recessed pill cycler + ◀ / ▶ order arrows
    let style_y = r.y + 78.0;
    draw_text(
        ctx,
        RectF::new(r.x + 14.0, style_y, 38.0, pill_h),
        "Stil",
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

// Shared style-cycler painter for both Dock and Desktop widget catalog rows.
#[allow(clippy::too_many_arguments)]
fn draw_style_cycler_pill<F>(
    ctx: &mut PageCtx<'_, '_>,
    style_r: RectF,
    title_tr: &str,
    options: &[(&str, &str)],
    active_var: &str,
    _force_tint: bool,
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
    draw_quiet_recessed_pill(ctx, style_r, style_r.h * 0.5, vst, pal);
    ctx.painter.draw_icon(
        IconKind::Sparkles,
        style_r.x + 13.0,
        style_r.center_y(),
        10.0,
        if is_custom && !pal.is_high_contrast {
            pal.primary.lerp(pal.text_secondary, 0.30)
        } else {
            pal.text_secondary
        },
    );
    let badge_w = if prefix_stil { 60.0 } else { 54.0 };
    let label = if prefix_stil {
        format!("Stil: {active_label}")
    } else {
        active_label.to_string()
    };
    draw_text(
        ctx,
        RectF::new(
            style_r.x + 24.0,
            style_r.y,
            (style_r.w - badge_w - 34.0).max(40.0),
            style_r.h,
        ),
        &label,
        TypeRole::MicroBadge,
        if pal.is_high_contrast {
            pal.text_primary
        } else {
            pal.text_primary.lerp(pal.text_secondary, 0.14)
        },
        TextAlign::Left,
    );
    let count_badge = format!("{}/{}  ›", active_idx + 1, options.len());
    let badge_col = if vst == InteractionState::Hover {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    draw_text(
        ctx,
        RectF::new(
            style_r.right() - badge_w - 10.0,
            style_r.y,
            badge_w,
            style_r.h,
        ),
        &count_badge,
        TypeRole::ControlNumeric,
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
    draw_quiet_recessed_pill(ctx, rect, rect.h * 0.5, st, pal);
    ctx.painter.draw_icon(
        icon,
        rect.center_x(),
        rect.center_y(),
        11.5,
        pal.text_secondary,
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

fn draw_quiet_recessed_pill(
    ctx: &mut PageCtx<'_, '_>,
    r: RectF,
    radius: f32,
    st: InteractionState,
    pal: &StudioPalette,
) {
    let base = if pal.is_high_contrast {
        pal.surface_card_inset
    } else {
        pal.surface_track.with_alpha(0.76)
    };
    let fill = match st {
        InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.06),
        InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.11),
        _ => base,
    };
    let (border, bw) = if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
        (pal.outline_strong, 1.0)
    } else {
        (
            pal.outline_variant,
            if pal.is_high_contrast { 1.25 } else { 0.85 },
        )
    };
    ctx.painter.fill_rounded_rect(r, radius, fill);
    ctx.painter
        .stroke_rounded_rect(r, radius, border, bw, false);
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
