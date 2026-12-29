//! OmniSearch header ESC pill and live `aurora_core::calc` Smart Card painters.

use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::focus::FocusManager;
use crate::omni::OmniSearchState;
use crate::omni_confirm::{draw_omni_inline_confirm_row, NODE_OMNI_ESC};

/// Draws the clickable `ESC` pill button inside the OmniSearch query input bar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_esc_pill(
    painter: &Painter<'_>,
    modal_r: RectF,
    input_r: RectF,
    radii: SurfaceRadii,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    generation_token: u64,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let esc_r = RectF::new(
        input_r.right() - 46.0,
        input_r.center_y() - 12.0,
        38.0,
        24.0,
    );
    let st = focus.resolve_state(
        NODE_OMNI_ESC,
        state.hovered_node,
        state.pressed_node,
        false,
        false,
        false,
    );
    let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    let fill = match st {
        InteractionState::Pressed => theme.control_pressed,
        InteractionState::Hover => theme.control_hover,
        _ => theme.surface_recessed,
    };
    let border = if hot {
        theme.border_strong
    } else {
        theme.border_subtle
    };
    painter.fill_rounded_rect(esc_r, radii.micro, fill);
    painter.stroke_rounded_rect(esc_r, radii.micro, border, 1.0, false);
    if st.shows_focus_ring() {
        painter.draw_focus_ring(esc_r, radii.micro, theme);
    }
    let ink = if hot {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    painter.draw_text_role(
        "ESC",
        esc_r,
        TypeRole::ControlNumeric,
        ink,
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
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            }),
        tooltip: Some("Kapat (Esc)".into()),
    });
}

/// Draws the live `aurora_core::calc` Smart Card row inside OmniSearch, returning updated `y`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_smart_card(
    painter: &Painter<'_>,
    modal_r: RectF,
    y: f32,
    smart: &aurora_core::OmniParsedResult,
    selected: bool,
    is_armed: bool,
    radii: SurfaceRadii,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    generation_token: u64,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> f32 {
    let card_r = RectF::new(modal_r.x + 16.0, y, modal_r.w - 32.0, 62.0);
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
            selected: selected || is_armed,
            ..Default::default()
        }),
        tooltip: None,
    });
    if is_armed {
        draw_omni_inline_confirm_row(
            painter,
            card_r,
            modal_r,
            IconKind::Power,
            &smart.display_title,
            radii,
            state,
            theme,
            focus,
            dpi_scale,
            generation_token,
            text_cache,
            builder,
        );
        return card_r.bottom() + 10.0;
    }
    let fill = if selected {
        theme.selection_fill
    } else {
        theme.surface_elevated
    };
    let border = if selected {
        theme.accent_primary
    } else {
        theme.border_subtle
    };
    painter.fill_rounded_rect(card_r, radii.card, fill);
    painter.stroke_rounded_rect(
        card_r,
        radii.card,
        border,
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
    card_r.bottom() + 10.0
}
