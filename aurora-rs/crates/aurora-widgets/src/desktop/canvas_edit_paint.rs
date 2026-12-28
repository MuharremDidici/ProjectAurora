//! Direct2D rendering of Desktop Canvas Edit Mode chrome:
//! floating top Edit Banner (7 actionable buttons incl. Global Skin cycle),
//! per-card dashed accent outlines, visible **Stil** & **Tema** cycle buttons,
//! top-right delete (`×`), and bottom-right `20x20 DIP` diagonal resize grip.

use aurora_design::{
    InteractionState, MaterialKind, MaterialSpec, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId, Painter,
    RectF, TextAlign, TextLayoutCache,
};

use crate::desktop::canvas::DesktopCanvas;
use crate::desktop::canvas_hit::{
    compute_edit_banner_layout, compute_widget_edit_chrome, CardControlKind, EditBannerButton,
};

/// Paints unmistakable Edit Mode outlines, visible `Stil` & `Tema` cycle pills, delete `×`,
/// lock badge, and `20x20 DIP` bottom-right diagonal resize grip strictly inside `bounds`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_widget_edit_overlay(
    canvas: &DesktopCanvas,
    widget_id: &str,
    idx: usize,
    small: bool,
    bounds: RectF,
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    locale_tr: bool,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_desktop_widget(small);
    let selected = canvas.selected_id.as_deref() == Some(widget_id);
    let hovered = canvas.hovered_id.as_deref() == Some(widget_id);

    let stroke_col = if selected {
        theme.accent_primary
    } else if hovered {
        theme.accent_primary.with_alpha(0.92)
    } else {
        theme.accent_primary.with_alpha(0.68)
    };
    p.stroke_rounded_rect(
        bounds.inset(1.0, 1.0),
        (radii.outer - 1.0).max(4.0),
        stroke_col,
        if selected { 2.0 } else { 1.5 },
        !selected,
    );

    if canvas.locked {
        let lock_r = RectF::new(bounds.x + 8.0, bounds.y + 8.0, 22.0, 22.0);
        p.fill_rounded_rect(lock_r, 7.0, theme.surface_elevated.with_alpha(0.92));
        p.stroke_rounded_rect(lock_r, 7.0, theme.state_warning, 1.0, false);
        p.draw_icon(
            IconKind::Lock,
            lock_r.center_x(),
            lock_r.center_y(),
            12.0,
            theme.state_warning,
        );
        return;
    }

    let chrome = compute_widget_edit_chrome(bounds);
    let hovered_ctrl = canvas
        .interaction
        .hovered_card_ctrl
        .as_ref()
        .filter(|(id, _)| id == widget_id)
        .map(|(_, kind)| *kind);

    // 1. Visible `Stil` (variant cycle) pill button
    let var_hover = hovered_ctrl == Some(CardControlKind::Variant);
    p.fill_rounded_rect(
        chrome.variant_btn,
        7.0,
        if var_hover {
            theme.accent_primary
        } else {
            theme.surface_elevated.with_alpha(0.92)
        },
    );
    p.stroke_rounded_rect(chrome.variant_btn, 7.0, theme.border_strong, 1.0, false);
    p.draw_text_role(
        if locale_tr { "Stil" } else { "Style" },
        chrome.variant_btn,
        TypeRole::MicroBadge,
        if var_hover {
            theme.accent_ink
        } else {
            theme.text_primary
        },
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        tc,
    );

    // 2. Visible `Tema` (skin cycle) pill button
    let skin_hover = hovered_ctrl == Some(CardControlKind::Skin);
    p.fill_rounded_rect(
        chrome.skin_btn,
        7.0,
        if skin_hover {
            theme.accent_primary
        } else {
            theme.surface_elevated.with_alpha(0.92)
        },
    );
    p.stroke_rounded_rect(
        chrome.skin_btn,
        7.0,
        if skin_hover {
            theme.accent_primary
        } else {
            theme.accent_primary.with_alpha(0.55)
        },
        1.0,
        false,
    );
    p.draw_text_role(
        if locale_tr { "Tema" } else { "Skin" },
        chrome.skin_btn,
        TypeRole::MicroBadge,
        if skin_hover {
            theme.accent_ink
        } else {
            theme.text_primary
        },
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        tc,
    );

    // 3. Delete `×` button (top-right corner)
    let del_hover = hovered_ctrl == Some(CardControlKind::Delete);
    p.fill_rounded_rect(
        chrome.delete_btn,
        7.0,
        if del_hover {
            theme.state_danger
        } else {
            theme.surface_elevated.with_alpha(0.92)
        },
    );
    p.stroke_rounded_rect(
        chrome.delete_btn,
        7.0,
        if del_hover {
            theme.state_danger
        } else {
            theme.state_danger.with_alpha(0.65)
        },
        1.0,
        false,
    );
    p.draw_icon(
        IconKind::Close,
        chrome.delete_btn.center_x(),
        chrome.delete_btn.center_y(),
        11.0,
        if del_hover {
            theme.accent_ink
        } else {
            theme.state_danger
        },
    );

    // 4. Bottom-right diagonal resize grip (20x20 DIP)
    let resize_hover = hovered_ctrl == Some(CardControlKind::Resize);
    let grip = chrome.resize_grip;
    p.fill_rounded_rect(
        grip,
        6.0,
        if resize_hover {
            theme.accent_soft
        } else {
            theme.surface_elevated.with_alpha(0.84)
        },
    );
    let grip_col = if resize_hover {
        theme.accent_primary
    } else {
        theme.text_secondary
    };
    for step in [4.5_f32, 9.0, 13.5] {
        p.draw_line(
            grip.right() - step,
            grip.bottom() - 3.0,
            grip.right() - 3.0,
            grip.bottom() - step,
            grip_col,
            1.4,
            false,
        );
    }

    let gen = builder.generation_token();
    let base_id = 20_000 + (idx as u64) * 10;
    builder.push_node(LayoutNode {
        id: NodeId(base_id),
        bounds: chrome.variant_btn,
        clip: None,
        z_index: 119 + idx as i32,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Custom {
            tag: 4,
            id: idx as u64 + 1,
        },
        a11y: A11yNode::new(A11yRole::Button, "Cycle Widget Variant", gen),
        tooltip: Some("Stil Değiştir".into()),
    });
    builder.push_node(LayoutNode {
        id: NodeId(base_id + 1),
        bounds: chrome.skin_btn,
        clip: None,
        z_index: 120 + idx as i32,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Custom {
            tag: 2,
            id: idx as u64 + 1,
        },
        a11y: A11yNode::new(A11yRole::Button, "Cycle Widget Skin", gen),
        tooltip: Some("Tema Değiştir".into()),
    });
    builder.push_node(LayoutNode {
        id: NodeId(base_id + 2),
        bounds: chrome.delete_btn,
        clip: None,
        z_index: 121 + idx as i32,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Custom {
            tag: 3,
            id: idx as u64 + 1,
        },
        a11y: A11yNode::new(A11yRole::Button, "Remove Widget", gen),
        tooltip: Some("Widget'ı Kaldır".into()),
    });
    builder.push_node(LayoutNode {
        id: NodeId(base_id + 3),
        bounds: grip,
        clip: None,
        z_index: 122 + idx as i32,
        interactive: true,
        focusable: false,
        focus_order: None,
        action: HitAction::DragHandle(base_id + 3),
        a11y: A11yNode::new(A11yRole::Pane, "Resize Widget", gen),
        tooltip: Some("Boyutlandır".into()),
    });
}

/// Paints the Floating Top Edit Banner (`Masaüstü Widget Düzenleme Modu` + 7 action buttons)
/// and pushes ONLY the banner rectangle into `opaque_shells` (keeping empty desktop click-through!).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_edit_banner(
    canvas: &DesktopCanvas,
    origin_x: f32,
    origin_y: f32,
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    locale_tr: bool,
    builder: &mut LayoutFrameBuilder,
) {
    let layout = compute_edit_banner_layout(canvas.viewport_w_dip);
    let shift = |r: RectF| RectF::new(r.x + origin_x, r.y + origin_y, r.w, r.h);
    let banner = shift(layout.banner);
    builder.push_opaque_shell(banner);

    let mat = MaterialSpec::resolve(
        MaterialKind::FrostedMica,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        true,
    );
    p.draw_crystal_surface(banner, 22.0, theme, &mat, true);
    p.stroke_rounded_rect(
        banner,
        22.0,
        theme.accent_primary.with_alpha(0.55),
        1.2,
        false,
    );

    let dot_col = if canvas.locked {
        theme.state_warning
    } else {
        theme.accent_primary
    };
    p.fill_circle(banner.x + 16.0, banner.center_y(), 4.2, dot_col);
    let title = if locale_tr {
        if layout.compact_title {
            "Düzenleme Modu"
        } else {
            "Masaüstü Widget Düzenleme Modu"
        }
    } else if layout.compact_title {
        "Edit Mode"
    } else {
        "Desktop Widget Edit Mode"
    };
    let title_r = shift(layout.title_rect);
    p.draw_text_role(
        title,
        RectF::new(
            title_r.x + 12.0,
            title_r.y,
            (title_r.w - 12.0).max(40.0),
            title_r.h,
        ),
        TypeRole::Control,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        tc,
    );

    let active_skin = canvas.active_global_skin();
    let skin_label = if locale_tr {
        format!("Tema: {}", active_skin.label_tr())
    } else {
        format!("Skin: {}", active_skin.label_en())
    };
    let gen = builder.generation_token();
    for (idx, (btn, local_rect)) in layout.buttons.into_iter().enumerate() {
        let r = shift(local_rect);
        let is_hovered = canvas.interaction.hovered_banner_btn == Some(btn);
        let (label, state, primary) = match btn {
            EditBannerButton::AddWidget => (
                if locale_tr { "+ Ekle" } else { "+ Add" },
                if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Default
                },
                false,
            ),
            EditBannerButton::CycleAllSkins => (
                skin_label.as_str(),
                if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Selected
                },
                false,
            ),
            EditBannerButton::GridSnap => (
                if locale_tr { "Izgara" } else { "Grid" },
                if canvas.snap_enabled {
                    InteractionState::Selected
                } else if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Default
                },
                false,
            ),
            EditBannerButton::Undo => (
                if locale_tr { "Geri Al" } else { "Undo" },
                if !canvas.can_undo() {
                    InteractionState::Disabled
                } else if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Default
                },
                false,
            ),
            EditBannerButton::Redo => (
                if locale_tr { "Yinele" } else { "Redo" },
                if !canvas.can_redo() {
                    InteractionState::Disabled
                } else if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Default
                },
                false,
            ),
            EditBannerButton::LockToggle => (
                if canvas.locked {
                    if locale_tr {
                        "Aç"
                    } else {
                        "Unlock"
                    }
                } else if locale_tr {
                    "Kilitle"
                } else {
                    "Lock"
                },
                if canvas.locked {
                    InteractionState::Selected
                } else if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Default
                },
                false,
            ),
            EditBannerButton::Done => (
                if locale_tr { "✓ Bitti" } else { "✓ Done" },
                if is_hovered {
                    InteractionState::Hover
                } else {
                    InteractionState::Default
                },
                true,
            ),
        };

        let style = p.draw_interaction_frame(r, 14.0, state, primary, theme);
        p.draw_text_role(
            label,
            r.inset(4.0, 0.0),
            TypeRole::Control,
            style.ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            tc,
        );
        builder.push_node(LayoutNode {
            id: NodeId(9_001 + idx as u64),
            bounds: r,
            clip: None,
            z_index: 500 + idx as i32,
            interactive: state != InteractionState::Disabled,
            focusable: state != InteractionState::Disabled,
            focus_order: Some(idx as u32),
            action: HitAction::Custom {
                tag: 1,
                id: idx as u64 + 1,
            },
            a11y: A11yNode::new(A11yRole::Button, label, gen),
            tooltip: None,
        });
    }
}
