//! Inline in-row 2-step destructive Power & Session confirmation painter (`<= 160` prod LOC).

use aurora_design::{
    pick_readable_ink_color, InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::focus::FocusManager;
use crate::omni::OmniSearchState;

/// Retained [`NodeId`] for the clickable `ESC` pill button inside the OmniSearch input bar.
pub const NODE_OMNI_ESC: NodeId = NodeId(4_002);
/// Retained [`NodeId`] for the in-row confirmation **`Onayla`** pill (`z_index: 9`).
pub const NODE_OMNI_CONFIRM_OK: NodeId = NodeId(4_003);
/// Retained [`NodeId`] for the in-row confirmation **`İptal`** pill (`z_index: 9`).
pub const NODE_OMNI_CONFIRM_CANCEL: NodeId = NodeId(4_004);

/// Renders 2-step destructive Power/Session confirmation directly INSIDE the armed result row
/// (`row_r`) with zero top banner shift and clickable **`Onayla`** / **`İptal`** pills at `z_index: 9`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_omni_inline_confirm_row(
    painter: &Painter<'_>,
    row_r: RectF,
    clip_r: RectF,
    icon: IconKind,
    title: &str,
    radii: SurfaceRadii,
    state: &OmniSearchState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi: f32,
    gen_tok: u64,
    tc: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let danger = theme.state_danger;
    painter.fill_rounded_rect(row_r, radii.card, danger.with_alpha(0.18));
    painter.stroke_rounded_rect(row_r, radii.card, danger, 1.5, false);

    let ico_r = RectF::new(row_r.x + 10.0, row_r.center_y() - 14.0, 28.0, 28.0);
    painter.fill_rounded_rect(ico_r, 7.0, danger.with_alpha(0.24));
    painter.draw_icon(icon, ico_r.center_x(), ico_r.center_y(), 14.0, danger);

    let btn_y = row_r.center_y() - 14.0;
    let cancel_r = RectF::new(row_r.right() - 66.0, btn_y, 58.0, 28.0);
    let ok_r = RectF::new(cancel_r.x - 80.0, btn_y, 74.0, 28.0);
    let text_x = ico_r.right() + 10.0;
    let text_w = (ok_r.x - text_x - 10.0).max(40.0);

    let txt = |tc: &mut TextLayoutCache, s: &str, r: RectF, role: TypeRole, col, align| {
        painter.draw_text_role(s, r, role, col, align, true, false, dpi, tc);
    };
    let prompt = format!("{title} — Emin misiniz?");
    txt(
        tc,
        &prompt,
        RectF::new(text_x, row_r.y + 5.0, text_w, 18.0),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
    );
    txt(
        tc,
        "Enter ile onayla · Esc ile iptal",
        RectF::new(text_x, row_r.y + 23.0, text_w, 15.0),
        TypeRole::Caption,
        theme.text_secondary,
        TextAlign::Left,
    );

    let ok_a11y = format!("{title} işlemini onayla");
    let pills = [
        (
            ok_r,
            NODE_OMNI_CONFIRM_OK,
            "Onayla",
            ok_a11y.as_str(),
            "Onayla (Enter)",
            58u32,
            true,
        ),
        (
            cancel_r,
            NODE_OMNI_CONFIRM_CANCEL,
            "İptal",
            "İptal (Esc)",
            "İptal (Esc)",
            59u32,
            false,
        ),
    ];
    for (r, id, label, a11y_name, tip, order, is_danger) in pills {
        let st = focus.resolve_state(
            id,
            state.hovered_node,
            state.pressed_node,
            false,
            false,
            false,
        );
        let (fill, border, ink) = if is_danger {
            let f = match st {
                InteractionState::Pressed => danger.with_alpha(0.82),
                InteractionState::Hover => danger.with_alpha(0.92),
                _ => danger,
            };
            (f, danger, pick_readable_ink_color(danger))
        } else {
            let f = match st {
                InteractionState::Pressed => theme.control_pressed,
                InteractionState::Hover => theme.control_hover,
                _ => theme.surface_elevated,
            };
            (f, theme.border_strong, theme.text_primary)
        };
        painter.fill_rounded_rect(r, radii.micro, fill);
        painter.stroke_rounded_rect(r, radii.micro, border, 1.0, false);
        if st.shows_focus_ring() {
            painter.draw_focus_ring(r, radii.micro, theme);
        }
        txt(tc, label, r, TypeRole::Control, ink, TextAlign::Center);
        if let Some(vis) = r.intersect(clip_r) {
            let a11y = A11yNode::new(A11yRole::Button, a11y_name, gen_tok).with_state(A11yState {
                focused: focus.focused() == Some(id),
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            });
            builder.push_node(LayoutNode {
                id,
                bounds: vis,
                clip: Some(clip_r),
                z_index: 9,
                interactive: true,
                focusable: true,
                focus_order: Some(order),
                action: HitAction::Invoke(id.0),
                a11y,
                tooltip: Some(tip.into()),
            });
        }
    }
}
