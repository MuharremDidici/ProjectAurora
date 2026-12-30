//! Grid tile and detailed list row painters for the System Tray popover.

use aurora_core::{BackgroundTrayApp, Color};
use aurora_design::{IconLook, InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, FontFamily, HitAction, IconAtlas, IconKind, LayoutFrameBuilder,
    LayoutNode, NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::focus::FocusManager;
use crate::icon_draw::{draw_atlas_icon_with_fallback, draw_icon_monogram_fallback};
use crate::snapshot::TrayItemView;
use crate::tray_popover::{pick, rf, TrayRowHit, TRAY_ROW_HIT_TAG};

fn compact_tray_tile_label(painter: &Painter<'_>, raw: &str, max_w: f32) -> String {
    let trimmed = raw.trim();
    if painter.measure_text_width(trimmed, 10.5, 500, FontFamily::Ui) <= max_w {
        return trimmed.to_string();
    }
    // Drop generic trailing suffixes like " Desktop" / " App" before letting DirectWrite ellipsize.
    for suffix in [" Desktop", " Client", " Helper", " Tray", " App"] {
        if let Some(stem) = trimmed.strip_suffix(suffix) {
            if !stem.trim().is_empty()
                && painter.measure_text_width(stem.trim(), 10.5, 500, FontFamily::Ui) <= max_w
            {
                return stem.trim().to_string();
            }
        }
    }
    trimmed.to_string()
}

// Grid tile painter wires atlas, layout builder, focus manager, and theme snapshot directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tray_grid_tile(
    painter: &Painter<'_>,
    body_vp: RectF,
    tile_r: RectF,
    idx: usize,
    item: &TrayItemView,
    global_look: IconLook,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> TrayRowHit {
    let app = &item.app;
    let row_id = NodeId(6_000 + idx as u64 * 2);
    let pin_id = NodeId(6_001 + idx as u64 * 2);
    let st = focus.resolve_state(row_id, hovered, pressed, false, false, false);
    let is_hov = matches!(st, InteractionState::Hover | InteractionState::Pressed)
        || hovered == Some(pin_id);

    let (top_fill, bot_fill, bd) = match st {
        InteractionState::Pressed => (
            theme.control_pressed,
            theme.surface_recessed.with_alpha(0.55),
            theme.accent_primary.with_alpha(0.45),
        ),
        InteractionState::Hover => (
            theme.control_hover,
            theme.surface_elevated.with_alpha(0.48),
            theme.border_subtle.with_alpha(0.65),
        ),
        _ => (
            theme.surface_elevated.with_alpha(0.32),
            theme.surface_recessed.with_alpha(0.42),
            theme.border_subtle.with_alpha(0.36),
        ),
    };
    painter.fill_linear_gradient_rounded(tile_r, 13.0, top_fill, bot_fill, true);
    painter.stroke_rounded_rect(tile_r, 13.0, bd, 0.85, false);
    if !theme.is_high_contrast {
        painter.fill_rect(
            rf(tile_r.x + 11.0, tile_r.y + 0.6, tile_r.w - 22.0, 0.8),
            Color::WHITE.with_alpha(0.08),
        );
    }
    if st.shows_focus_ring() {
        painter.draw_focus_ring(tile_r, 13.0, theme);
    }

    let badge = rf(tile_r.center_x() - 14.0, tile_r.y + 9.0, 28.0, 28.0);
    if !draw_atlas_icon_with_fallback(
        painter,
        atlas,
        device_generation,
        &[
            item.icon_key.as_str(),
            app.id.as_str(),
            app.executable_path.as_str(),
        ],
        global_look,
        theme,
        badge,
    ) {
        draw_icon_monogram_fallback(
            painter,
            badge,
            8.0,
            &app.name,
            "T",
            TypeRole::ChipPrimary,
            theme.accent_primary,
            theme,
            dpi_scale,
            text_cache,
        );
    }

    let label_r = rf(tile_r.x + 3.0, tile_r.y + 42.0, tile_r.w - 6.0, 17.0);
    let label = compact_tray_tile_label(painter, &app.name, label_r.w);
    painter.draw_text_role(
        &label,
        label_r,
        TypeRole::ChipSecondary,
        theme.text_primary.with_alpha(0.92),
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    // Subtle pinned corner jewel at rest; ghost pin button on hover.
    let pin_r = rf(tile_r.right() - 17.0, tile_r.y + 3.0, 14.0, 14.0);
    if is_hov {
        painter.fill_circle(
            pin_r.center_x(),
            pin_r.center_y(),
            7.5,
            if app.is_promoted {
                theme.accent_primary.with_alpha(0.18)
            } else {
                theme.control_hover
            },
        );
        painter.draw_icon(
            IconKind::Pin,
            pin_r.center_x(),
            pin_r.center_y(),
            9.0,
            pick(app.is_promoted, theme.accent_primary, theme.text_secondary),
        );
    } else if app.is_promoted {
        let jx = tile_r.right() - 8.5;
        let jy = tile_r.y + 8.5;
        painter.fill_radial_glow(jx, jy, 5.5, 5.5, theme.accent_primary.with_alpha(0.36));
        painter.fill_circle(jx, jy, 2.5, theme.accent_primary.lerp(Color::WHITE, 0.25));
    }

    let vis_top = tile_r.y.max(body_vp.y);
    let vis_bot = tile_r.bottom().min(body_vp.bottom());
    let vis_r = rf(tile_r.x, vis_top, tile_r.w, (vis_bot - vis_top).max(1.0));
    push_tray_item_nodes(builder, body_vp, row_id, pin_id, vis_r, pin_r, idx, app);
    TrayRowHit {
        node_id: row_id,
        app_key: app.id.clone(),
        icon_key: item.icon_key.clone(),
        bounds_dip: vis_r,
    }
}

// List row painter wires atlas, layout builder, focus manager, and theme snapshot directly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tray_list_row(
    painter: &Painter<'_>,
    body_vp: RectF,
    row_r: RectF,
    idx: usize,
    item: &TrayItemView,
    global_look: IconLook,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> TrayRowHit {
    let app = &item.app;
    let row_id = NodeId(6_000 + idx as u64 * 2);
    let pin_id = NodeId(6_001 + idx as u64 * 2);
    let st = focus.resolve_state(row_id, hovered, pressed, false, false, false);
    let (fill, bd) = match st {
        InteractionState::Pressed => (theme.control_pressed, theme.accent_primary.with_alpha(0.45)),
        InteractionState::Hover => (theme.control_hover, theme.border_subtle.with_alpha(0.50)),
        _ => (
            theme.surface_recessed.with_alpha(0.36),
            theme.border_subtle.with_alpha(0.28),
        ),
    };
    painter.fill_rounded_rect(row_r, 10.0, fill);
    painter.stroke_rounded_rect(row_r, 10.0, bd, 0.85, false);
    if st.shows_focus_ring() {
        painter.draw_focus_ring(row_r, 10.0, theme);
    }

    let tile_bg = rf(row_r.x + 7.0, row_r.center_y() - 14.0, 28.0, 28.0);
    painter.fill_rounded_rect(tile_bg, 8.0, theme.surface_elevated.with_alpha(0.55));
    let badge = tile_bg.inset(2.0, 2.0);
    if !draw_atlas_icon_with_fallback(
        painter,
        atlas,
        device_generation,
        &[
            item.icon_key.as_str(),
            app.id.as_str(),
            app.executable_path.as_str(),
        ],
        global_look,
        theme,
        badge,
    ) {
        draw_icon_monogram_fallback(
            painter,
            badge,
            6.0,
            &app.name,
            "T",
            TypeRole::ChipPrimary,
            theme.accent_primary,
            theme,
            dpi_scale,
            text_cache,
        );
    }

    let sub = if !app.subtitle.is_empty() {
        app.subtitle.clone()
    } else if app.memory_mb > 0 {
        format!("{} MB · Çalışıyor", app.memory_mb)
    } else {
        "Arka planda aktif".to_string()
    };
    let tx = tile_bg.right() + 10.0;
    let tw = (row_r.w - 86.0).max(60.0);
    painter.draw_text_role(
        &app.name,
        rf(tx, row_r.y + 4.0, tw, 17.0),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    painter.draw_text_role(
        &sub,
        rf(tx, row_r.y + 21.0, tw, 15.0),
        TypeRole::Caption,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let pin_r = rf(row_r.right() - 31.0, row_r.center_y() - 12.0, 24.0, 24.0);
    if app.is_promoted {
        painter.fill_circle(
            pin_r.center_x(),
            pin_r.center_y(),
            11.0,
            theme.accent_primary.with_alpha(0.14),
        );
    }
    let pin_col = pick(app.is_promoted, theme.accent_primary, theme.text_muted);
    painter.draw_icon(
        IconKind::Pin,
        pin_r.center_x(),
        pin_r.center_y(),
        11.5,
        pin_col,
    );

    let vis_top = row_r.y.max(body_vp.y);
    let vis_bot = row_r.bottom().min(body_vp.bottom());
    let vis_r = rf(row_r.x, vis_top, row_r.w, (vis_bot - vis_top).max(1.0));
    push_tray_item_nodes(builder, body_vp, row_id, pin_id, vis_r, pin_r, idx, app);
    TrayRowHit {
        node_id: row_id,
        app_key: app.id.clone(),
        icon_key: item.icon_key.clone(),
        bounds_dip: vis_r,
    }
}

// Node registration helper keeps grid and list hit targets strictly synchronized.
#[allow(clippy::too_many_arguments)]
fn push_tray_item_nodes(
    builder: &mut LayoutFrameBuilder,
    body_vp: RectF,
    row_id: NodeId,
    pin_id: NodeId,
    vis_r: RectF,
    pin_r: RectF,
    idx: usize,
    app: &BackgroundTrayApp,
) {
    builder.push_node(LayoutNode {
        id: row_id,
        bounds: vis_r,
        clip: Some(body_vp),
        z_index: 6,
        interactive: true,
        focusable: true,
        focus_order: Some(10 + idx as u32),
        action: HitAction::Custom {
            tag: TRAY_ROW_HIT_TAG,
            id: idx as u64,
        },
        a11y: A11yNode::new(A11yRole::MenuItem, app.name.clone(), 0),
        tooltip: Some(app.tooltip.clone()),
    });
    builder.push_node(LayoutNode {
        id: pin_id,
        bounds: pin_r.outset(2.0, 2.0),
        clip: Some(body_vp),
        z_index: 8,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Toggle(pin_id.0),
        a11y: A11yNode::new(A11yRole::ToggleButton, format!("{} sabitle", app.name), 0).with_state(
            A11yState {
                checked: app.is_promoted,
                ..Default::default()
            },
        ),
        tooltip: Some("Dock'ta Göster".to_string()),
    });
}
