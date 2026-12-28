//! Pure Native Direct2D renderer for the centered `Frosted Mica` OmniSearch modal.

use aurora_design::{
    IconLook, InteractionState, MaterialKind, MaterialSpec, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, LayoutFrame, LayoutNode, NodeId, Painter,
    RectF, TextAlign, TextLayoutCache,
};

use crate::controls::{ControlCtx, SegmentOption, SegmentedControl};
use crate::focus::FocusManager;
use crate::icon_draw::draw_atlas_icon_with_fallback;
use crate::omni::{OmniSearchState, OmniTab};

/// Retained [`NodeId`] for the clickable `ESC` pill button inside the OmniSearch input bar.
pub const NODE_OMNI_ESC: NodeId = NodeId(4_002);

/// Renders the centered `Frosted Mica` Pure Native OmniSearch modal into `painter`.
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

    let modal_w = 640.0_f32.min(viewport_dip.w - 32.0);
    let has_smart = state.last_eval.smart_card.is_some();
    let visible_rows = state.last_eval.items.len().min(6);
    let modal_h = (128.0 + if has_smart { 74.0 } else { 0.0 } + visible_rows as f32 * 48.0 + 34.0)
        .min(viewport_dip.h - 48.0);
    let modal_r = RectF::new(
        viewport_dip.center_x() - modal_w * 0.5,
        viewport_dip.y + (viewport_dip.h - modal_h) * 0.34,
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

    let input_r = RectF::new(modal_r.x + 16.0, modal_r.y + 16.0, modal_r.w - 32.0, 44.0);
    let _ = state.input.render(
        painter,
        input_r,
        radii.control,
        NodeId(4_001),
        "OmniSearch arama kutusu",
        TypeRole::SectionTitle,
        InteractionState::FocusVisible,
        theme,
        dpi_scale,
        text_cache,
        &mut builder,
    );
    let esc_r = RectF::new(
        input_r.right() - 46.0,
        input_r.center_y() - 12.0,
        38.0,
        24.0,
    );
    let esc_state = focus.resolve_state(
        NODE_OMNI_ESC,
        state.hovered_node,
        state.pressed_node,
        false,
        false,
        false,
    );
    let esc_fill = match esc_state {
        InteractionState::Pressed => theme.control_pressed,
        InteractionState::Hover => theme.control_hover,
        _ => theme.surface_recessed,
    };
    let esc_border = if matches!(
        esc_state,
        InteractionState::Hover | InteractionState::Pressed
    ) {
        theme.border_strong
    } else {
        theme.border_subtle
    };
    painter.fill_rounded_rect(esc_r, radii.micro, esc_fill);
    painter.stroke_rounded_rect(esc_r, radii.micro, esc_border, 1.0, false);
    if esc_state.shows_focus_ring() {
        painter.draw_focus_ring(esc_r, radii.micro, theme);
    }
    painter.draw_text_role(
        "ESC",
        esc_r,
        TypeRole::ControlNumeric,
        if matches!(
            esc_state,
            InteractionState::Hover | InteractionState::Pressed
        ) {
            theme.text_primary
        } else {
            theme.text_secondary
        },
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    builder.push_node(LayoutNode {
        id: NODE_OMNI_ESC,
        bounds: esc_r,
        clip: Some(modal_r),
        z_index: 10,
        interactive: true,
        focusable: true,
        focus_order: Some(2),
        action: HitAction::Invoke(NODE_OMNI_ESC.0),
        a11y: A11yNode::new(A11yRole::Button, "OmniSearch kapat (ESC)", generation_token)
            .with_state(A11yState {
                focused: focus.focused() == Some(NODE_OMNI_ESC),
                pressed: esc_state == InteractionState::Pressed,
                ..Default::default()
            }),
        tooltip: Some("Kapat (Esc)".into()),
    });

    let seg_options = [
        SegmentOption {
            id: NodeId(4_010),
            label: OmniTab::All.label_tr(),
            action: HitAction::Toggle(0),
        },
        SegmentOption {
            id: NodeId(4_011),
            label: OmniTab::Apps.label_tr(),
            action: HitAction::Toggle(1),
        },
        SegmentOption {
            id: NodeId(4_012),
            label: OmniTab::Windows.label_tr(),
            action: HitAction::Toggle(2),
        },
        SegmentOption {
            id: NodeId(4_013),
            label: OmniTab::Files.label_tr(),
            action: HitAction::Toggle(3),
        },
        SegmentOption {
            id: NodeId(4_014),
            label: OmniTab::Commands.label_tr(),
            action: HitAction::Toggle(4),
        },
    ];
    let tabs_r = RectF::new(
        modal_r.x + 16.0,
        input_r.bottom() + 12.0,
        modal_r.w - 32.0,
        32.0,
    );
    {
        let mut ctx = ControlCtx {
            painter,
            theme,
            dpi_scale,
            text_cache,
            frame: &mut builder,
            focus,
            hovered: state.hovered_node,
            pressed: state.pressed_node,
            clip: Some(modal_r),
            z_index: 6,
        };
        let seg = SegmentedControl {
            segments: &seg_options,
            active_index: state.active_tab.index(),
            radius: radii.control,
            base_focus_order: 10,
        };
        seg.draw(&mut ctx, tabs_r);
    }

    let mut y = tabs_r.bottom() + 12.0;
    painter.draw_hairline_divider(
        modal_r.x + 16.0,
        y,
        modal_r.right() - 16.0,
        y,
        theme,
        dpi_scale,
    );
    y += 10.0;

    if let Some(ref smart) = state.last_eval.smart_card {
        let card_r = RectF::new(modal_r.x + 16.0, y, modal_r.w - 32.0, 62.0);
        let selected = state.selected_index == 0;
        let fill = if selected {
            theme.selection_fill
        } else {
            theme.surface_elevated
        };
        painter.fill_rounded_rect(card_r, radii.card, fill);
        painter.stroke_rounded_rect(
            card_r,
            radii.card,
            if selected {
                theme.accent_primary
            } else {
                theme.border_subtle
            },
            if selected { 1.5 } else { 1.0 },
            false,
        );
        let badge_r = RectF::new(card_r.x + 14.0, card_r.center_y() - 11.0, 62.0, 22.0);
        painter.fill_rounded_rect(badge_r, 6.0, theme.accent_primary);
        painter.draw_text_role(
            smart.badge,
            badge_r,
            TypeRole::MicroBadge,
            theme.accent_ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            &smart.display_title,
            RectF::new(
                badge_r.right() + 14.0,
                card_r.y + 10.0,
                card_r.w - 236.0,
                24.0,
            ),
            TypeRole::WidgetMetric,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            &smart.subtitle,
            RectF::new(
                badge_r.right() + 14.0,
                card_r.y + 36.0,
                card_r.w - 236.0,
                16.0,
            ),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        let hint = if smart.is_copy_value {
            "Enter · Kopyala"
        } else {
            "Enter · Çalıştır"
        };
        painter.draw_text_role(
            hint,
            RectF::new(card_r.right() - 156.0, card_r.y, 142.0, card_r.h),
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Right,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: NodeId(4_100),
            bounds: card_r,
            clip: Some(modal_r),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(20),
            action: HitAction::Invoke(4_100),
            a11y: A11yNode::new(
                A11yRole::ListItem,
                smart.display_title.clone(),
                generation_token,
            )
            .with_state(A11yState {
                selected,
                ..Default::default()
            }),
            tooltip: None,
        });
        y = card_r.bottom() + 10.0;
    }

    for (idx, item) in state.last_eval.items.iter().take(6).enumerate() {
        let sel_idx = idx + usize::from(has_smart);
        let selected = state.selected_index == sel_idx;
        let row_r = RectF::new(modal_r.x + 16.0, y, modal_r.w - 32.0, 44.0);
        if row_r.bottom() > modal_r.bottom() - 30.0 {
            break;
        }
        let nid = NodeId(4_200 + idx as u64);
        if selected {
            painter.fill_rounded_rect(row_r, radii.card, theme.selection_fill);
            painter.stroke_rounded_rect(row_r, radii.card, theme.accent_primary, 1.3, false);
        } else if state.hovered_node == Some(nid) {
            painter.fill_rounded_rect(row_r, radii.card, theme.control_hover);
        }

        let ico_box = RectF::new(row_r.x + 10.0, row_r.center_y() - 14.0, 28.0, 28.0);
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
        if !drew_real {
            painter.fill_rounded_rect(ico_box, 7.0, theme.surface_elevated);
            painter.draw_icon(
                item.icon,
                ico_box.center_x(),
                ico_box.center_y(),
                14.0,
                theme.accent_primary,
            );
        }

        painter.draw_text_role(
            &item.title,
            RectF::new(ico_box.right() + 12.0, row_r.y + 5.0, row_r.w - 140.0, 18.0),
            TypeRole::RowTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            &item.subtitle,
            RectF::new(
                ico_box.right() + 12.0,
                row_r.y + 23.0,
                row_r.w - 140.0,
                15.0,
            ),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            item.badge,
            RectF::new(row_r.right() - 88.0, row_r.y, 76.0, row_r.h),
            TypeRole::ControlNumeric,
            theme.text_muted,
            TextAlign::Right,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: nid,
            bounds: row_r,
            clip: Some(modal_r),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(30 + idx as u32),
            action: HitAction::Invoke(nid.0),
            a11y: A11yNode::new(A11yRole::ListItem, item.title.clone(), generation_token)
                .with_state(A11yState {
                    selected,
                    ..Default::default()
                }),
            tooltip: None,
        });
        y += 46.0;
    }

    let fy = modal_r.bottom() - 28.0;
    painter.draw_hairline_divider(
        modal_r.x + 16.0,
        fy,
        modal_r.right() - 16.0,
        fy,
        theme,
        dpi_scale,
    );
    painter.draw_text_role(
        "↑↓ Gezin  ·  Tab Sekme  ·  Enter Aç / Çalıştır  ·  > Komut  ·  Esc Kapat",
        RectF::new(modal_r.x + 16.0, fy + 4.0, modal_r.w - 32.0, 20.0),
        TypeRole::Caption,
        theme.text_muted,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    builder.build()
}
