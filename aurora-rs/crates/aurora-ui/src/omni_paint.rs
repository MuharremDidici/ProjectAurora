//! Pure Native Direct2D renderer for the centered `Frosted Mica` OmniSearch modal.

use aurora_core::Color;
use aurora_design::{
    IconLook, InteractionState, MaterialKind, MaterialSpec, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, FontFamily, HitAction, IconAtlas, IconKind, LayoutFrame,
    LayoutNode, NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::UiAction;
use crate::focus::FocusManager;
use crate::icon_draw::draw_atlas_icon_with_fallback;
use crate::omni::{OmniSearchState, OmniTab};
use crate::omni_chrome::{
    draw_omni_filter_pills, draw_omni_keycap_footer, draw_omni_search_header, draw_omni_smart_card,
};
use crate::omni_confirm::draw_omni_inline_confirm_row;
pub use crate::omni_confirm::{NODE_OMNI_CONFIRM_CANCEL, NODE_OMNI_CONFIRM_OK, NODE_OMNI_ESC};

/// Base [`NodeId`] for 1-click Dock pin/unpin buttons on OmniSearch result rows (`z_index: 9`).
pub const NODE_OMNI_PIN_BASE: u64 = 4_300;

fn badge_tint(badge: &str, theme: &ThemeSnapshot) -> Color {
    match badge {
        "UYGULAMA" => Color::from_hex("#60A5FA"),
        "AYAR" => Color::from_hex("#38BDF8"),
        "ARAÇ" => Color::from_hex("#F59E0B"),
        "PENCERE" => Color::from_hex("#A78BFA"),
        "DOSYA" => Color::from_hex("#34D399"),
        "KOMUT" => Color::from_hex("#FBBF24"),
        _ => theme.accent_primary,
    }
}

/// Renders the centered `Frosted Mica` Pure Native OmniSearch modal into `painter`.
// Entrypoint wires GPU surface, model state, focus manager, atlas, and layout cache directly.
#[allow(clippy::too_many_arguments)]
pub fn render_omnisearch(
    painter: &Painter<'_>,
    viewport_dip: RectF,
    dpi_scale: f32,
    revision: u64,
    generation_token: u64,
    state: &mut OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    text_cache: &mut TextLayoutCache,
) -> LayoutFrame {
    let mut builder = LayoutFrame::builder(revision, generation_token, viewport_dip, dpi_scale);
    if !state.open {
        return builder.build();
    }

    let txt = |tc: &mut TextLayoutCache, s: &str, r: RectF, role: TypeRole, col, align| {
        painter.draw_text_role(s, r, role, col, align, true, false, dpi_scale, tc);
    };
    let modal_w = 656.0_f32.min(viewport_dip.w - 32.0);
    let has_smart = state.last_eval.smart_card.is_some();
    let total_rows = state.last_eval.items.len();
    let max_modal_h = (viewport_dip.h - 64.0).min(546.0);
    let list_rows_h = if total_rows == 0 {
        56.0
    } else {
        (total_rows as f32 * 46.0).min(368.0)
    };
    let modal_h = (128.0 + if has_smart { 86.0 } else { 0.0 } + list_rows_h + 34.0)
        .min(max_modal_h)
        .max(220.0);
    let modal_y = (viewport_dip.y + (viewport_dip.h - modal_h) * 0.42).max(viewport_dip.y + 44.0);
    let modal_r = RectF::new(
        viewport_dip.center_x() - modal_w * 0.5,
        modal_y,
        modal_w,
        modal_h,
    );
    let radii = SurfaceRadii::for_omnisearch();
    let mat = MaterialSpec::resolve(
        MaterialKind::FrostedMica,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        true,
    );
    builder.push_opaque_shell(modal_r);
    painter.draw_crystal_surface(modal_r, radii.outer, theme, &mat, true);

    // Frameless edge-to-edge search header (Raycast x Linear style).
    let header_r = RectF::new(modal_r.x, modal_r.y, modal_r.w, 56.0);
    draw_omni_search_header(
        painter,
        modal_r,
        header_r,
        radii,
        state,
        theme,
        focus,
        dpi_scale,
        generation_token,
        text_cache,
        &mut builder,
    );

    let tabs_r = RectF::new(
        modal_r.x + 16.0,
        header_r.bottom() + 12.0,
        modal_r.w - 32.0,
        32.0,
    );
    draw_omni_filter_pills(
        painter,
        modal_r,
        tabs_r,
        state,
        theme,
        focus,
        dpi_scale,
        text_cache,
        &mut builder,
    );

    let mut y = tabs_r.bottom() + 12.0;
    let smart_is_armed = state.pending_confirm.as_ref().is_some_and(|(cmd, _)| {
        state.selected_index == 0
            && matches!(
                &state.last_eval.smart_action,
                Some(UiAction::RunOmniCommand { command }) if command.eq_ignore_ascii_case(cmd)
            )
    });
    if let Some(ref smart) = state.last_eval.smart_card {
        y = draw_omni_smart_card(
            painter,
            modal_r,
            y,
            smart,
            state.selected_index == 0,
            smart_is_armed,
            radii,
            state,
            theme,
            focus,
            dpi_scale,
            generation_token,
            text_cache,
            &mut builder,
        );
    }

    let fy = modal_r.bottom() - 32.0;
    let list_r = RectF::new(
        modal_r.x + 16.0,
        y,
        modal_r.w - 32.0,
        (fy - 6.0 - y).max(46.0),
    );
    let row_step = 46.0_f32;
    let content_h = state.last_eval.items.len() as f32 * row_step;
    state.scroll.set_metrics(content_h, list_r.h);
    let scroll_off = state.scroll.offset_dip;
    let has_scrollbar = state.scroll.max_offset() > 1.0;
    let row_w = if has_scrollbar {
        list_r.w - 10.0
    } else {
        list_r.w
    };

    if state.last_eval.items.is_empty() {
        let msg = if state.active_tab == OmniTab::Files {
            "Dosya bulunamadı — Masaüstü, Belgeler, İndirilenler taranıyor"
        } else {
            "Sonuç bulunamadı"
        };
        txt(
            text_cache,
            msg,
            list_r,
            TypeRole::Caption,
            theme.text_muted,
            TextAlign::Center,
        );
    } else {
        let clipped = painter.push_rounded_clip(list_r, 6.0);
        for (idx, item) in state.last_eval.items.iter().enumerate() {
            let ry = list_r.y + idx as f32 * row_step - scroll_off;
            let row_r = RectF::new(list_r.x, ry, row_w, 44.0);
            if row_r.bottom() < list_r.y || row_r.y > list_r.bottom() {
                continue;
            }
            let sel_idx = idx + usize::from(has_smart);
            let selected = state.selected_index == sel_idx;
            let nid = NodeId(4_200 + idx as u64);
            let pin_nid = NodeId(NODE_OMNI_PIN_BASE + idx as u64);
            let row_is_armed = !smart_is_armed
                && state.pending_confirm.as_ref().is_some_and(|(cmd, _)| {
                    matches!(
                        &item.action,
                        UiAction::RunOmniCommand { command } if command.eq_ignore_ascii_case(cmd)
                    )
                });
            if let Some(vis_bounds) = row_r.intersect(list_r) {
                builder.push_node(LayoutNode {
                    id: nid,
                    bounds: vis_bounds,
                    clip: Some(list_r),
                    z_index: 7,
                    interactive: true,
                    focusable: true,
                    focus_order: Some(30 + idx as u32),
                    action: HitAction::Invoke(nid.0),
                    a11y: A11yNode::new(A11yRole::ListItem, item.title.clone(), generation_token)
                        .with_state(A11yState {
                            selected: selected || row_is_armed,
                            ..Default::default()
                        }),
                    tooltip: None,
                });
            }
            if row_is_armed {
                draw_omni_inline_confirm_row(
                    painter,
                    row_r,
                    list_r,
                    item.icon,
                    &item.title,
                    radii,
                    state,
                    theme,
                    focus,
                    dpi_scale,
                    generation_token,
                    text_cache,
                    &mut builder,
                );
                continue;
            }

            let row_hovered =
                state.hovered_node == Some(nid) || state.hovered_node == Some(pin_nid);
            if selected {
                painter.fill_rounded_rect(row_r, radii.card, theme.accent_primary.with_alpha(0.11));
                painter.stroke_rounded_rect(
                    row_r,
                    radii.card,
                    theme.border_subtle.with_alpha(0.36),
                    0.85,
                    false,
                );
                let bar = RectF::new(row_r.x + 2.0, row_r.y + 10.0, 3.0, row_r.h - 20.0);
                painter.fill_rounded_rect(bar, 1.5, theme.accent_primary);
            } else if row_hovered {
                painter.fill_rounded_rect(row_r, radii.card, theme.control_hover);
            }
            let ico_box = RectF::new(row_r.x + 12.0, row_r.center_y() - 14.0, 28.0, 28.0);
            let drew_real = item.icon_key.as_deref().is_some_and(|key| {
                draw_atlas_icon_with_fallback(
                    painter,
                    atlas,
                    device_generation,
                    &[key],
                    IconLook::Original,
                    theme,
                    ico_box,
                )
            });
            let bcol = badge_tint(item.badge, theme);
            if !drew_real {
                painter.fill_rounded_rect(ico_box, 8.0, bcol.with_alpha(0.14));
                painter.stroke_rounded_rect(ico_box, 8.0, bcol.with_alpha(0.28), 0.8, false);
                painter.draw_icon(
                    item.icon,
                    ico_box.center_x(),
                    ico_box.center_y(),
                    14.0,
                    bcol.lerp(theme.text_primary, 0.25),
                );
            }
            let has_pin = item.pin_action.is_some();
            let badge_w =
                (painter.measure_text_width(item.badge, 9.5, 700, FontFamily::Ui) + 14.0).max(50.0);
            let badge_x = row_r.right() - if has_pin { 42.0 } else { 10.0 } - badge_w;
            let text_w = (badge_x - (ico_box.right() + 12.0) - 10.0).max(40.0);
            txt(
                text_cache,
                &item.title,
                RectF::new(ico_box.right() + 12.0, row_r.y + 5.0, text_w, 18.0),
                TypeRole::RowTitle,
                theme.text_primary,
                TextAlign::Left,
            );
            txt(
                text_cache,
                &item.subtitle,
                RectF::new(ico_box.right() + 12.0, row_r.y + 23.0, text_w, 15.0),
                TypeRole::Caption,
                theme.text_secondary,
                TextAlign::Left,
            );

            // Frosted semantic micro-pill badge (`UYGULAMA`, `DOSYA`, `KOMUT`, `PENCERE`).
            let badge_r = RectF::new(badge_x, row_r.center_y() - 9.5, badge_w, 19.0);
            painter.fill_rounded_rect(badge_r, 9.5, bcol.with_alpha(0.11));
            painter.stroke_rounded_rect(badge_r, 9.5, bcol.with_alpha(0.24), 0.75, false);
            txt(
                text_cache,
                item.badge,
                badge_r,
                TypeRole::MicroBadge,
                bcol.lerp(theme.text_primary, 0.32),
                TextAlign::Center,
            );

            if let Some((is_pinned, _)) = item.pin_action.as_ref() {
                let pin_r = RectF::new(row_r.right() - 34.0, row_r.center_y() - 13.0, 26.0, 26.0);
                let p_state = focus.resolve_state(
                    pin_nid,
                    state.hovered_node,
                    state.pressed_node,
                    *is_pinned,
                    false,
                    false,
                );
                let show_chrome = *is_pinned
                    || selected
                    || row_hovered
                    || matches!(
                        p_state,
                        InteractionState::Hover
                            | InteractionState::Pressed
                            | InteractionState::FocusVisible
                    );
                if show_chrome {
                    // Quiet ghost pin icon: borderless soft wash only when pinned or hovered.
                    if *is_pinned {
                        painter.fill_rounded_rect(
                            pin_r,
                            pin_r.h * 0.5,
                            theme.accent_primary.with_alpha(0.12),
                        );
                    } else if matches!(p_state, InteractionState::Hover | InteractionState::Pressed)
                    {
                        let f = if p_state == InteractionState::Pressed {
                            theme.control_pressed
                        } else {
                            theme.control_hover
                        };
                        painter.fill_rounded_rect(pin_r, pin_r.h * 0.5, f);
                    }
                    if p_state.shows_focus_ring() {
                        painter.draw_focus_ring(pin_r, pin_r.h * 0.5, theme);
                    }
                    let p_ink = if *is_pinned {
                        theme.accent_primary
                    } else if matches!(p_state, InteractionState::Hover | InteractionState::Pressed)
                    {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    };
                    painter.draw_icon(
                        IconKind::Pin,
                        pin_r.center_x(),
                        pin_r.center_y(),
                        12.5,
                        p_ink,
                    );
                }
                if let Some(vis_pin) = pin_r.intersect(list_r) {
                    let p_label = if *is_pinned {
                        "Dock'tan Kaldır"
                    } else {
                        "Dock'a Sabitle"
                    };
                    builder.push_node(LayoutNode {
                        id: pin_nid,
                        bounds: vis_pin,
                        clip: Some(list_r),
                        z_index: 9,
                        interactive: true,
                        focusable: true,
                        focus_order: Some(60 + idx as u32),
                        action: HitAction::Toggle(pin_nid.0),
                        a11y: A11yNode::new(A11yRole::ToggleButton, p_label, generation_token)
                            .with_state(A11yState {
                                checked: *is_pinned,
                                selected: *is_pinned,
                                focused: focus.focused() == Some(pin_nid),
                                pressed: p_state == InteractionState::Pressed,
                                ..Default::default()
                            }),
                        tooltip: Some(p_label.into()),
                    });
                }
            }
        }
        if clipped {
            painter.pop_rounded_clip();
        }
        state.scroll.draw_scrollbar(painter, list_r, theme);
    }

    draw_omni_keycap_footer(
        painter, modal_r, fy, total_rows, theme, dpi_scale, text_cache,
    );

    builder.build()
}
