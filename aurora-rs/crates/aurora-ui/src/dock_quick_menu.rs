//! Pure Native Empty-Dock Right-Click Context Menu (`FlyoutKind::DockQuickMenu`).
//!
//! Styled to macOS Sequoia / visionOS popover craft: luminous frosted shell, recessed icon-size
//! pill trough with elevated active capsule, `32 DIP` rows with `22x22` frosted icon medallions,
//! borderless translucent hover pills, whisper hairline dividers, and soft coral danger tone.

use aurora_core::{ColorMode, ShellRuntimePreferences};
use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::{EmptyDockGesture, UiAction};
use crate::anchor::AnchorRectPx;
use crate::dock_hubs::{
    WindowHubLayout, NODE_WINDOW_HUB_CLOSE_ALL, NODE_WINDOW_HUB_NEW_WINDOW, WINDOW_HUB_CARD_BASE,
    WINDOW_HUB_CARD_STRIDE,
};
use crate::focus::FocusManager;
use crate::surface_material::{
    draw_active_segment_pill, draw_icon_medallion, draw_menu_row_bg, draw_popover_divider,
    draw_recessed_trough, paint_popover_shell, popover_danger_ink, popover_hover_fill,
};

/// NodeId constants for [`render_dock_quick_menu`] entries.
pub const NODE_DOCK_QM_SETTINGS: NodeId = NodeId(6_801);
pub const NODE_DOCK_QM_EDIT_WIDGETS: NodeId = NodeId(6_802);
pub const NODE_DOCK_QM_AUTO_HIDE: NodeId = NodeId(6_803);
pub const NODE_DOCK_QM_SELF_HEAL: NodeId = NodeId(6_804);
pub const NODE_DOCK_QM_RESTORE_TASKBAR: NodeId = NodeId(6_805);
pub const NODE_DOCK_QM_EXIT: NodeId = NodeId(6_806);
pub const NODE_DOCK_QM_WIDGET_PICKER: NodeId = NodeId(6_807);
pub const NODE_DOCK_QM_ADD_FOLDER: NodeId = NodeId(6_808);
pub const NODE_DOCK_QM_ICON_AUTO: NodeId = NodeId(6_810);
pub const NODE_DOCK_QM_ICON_S: NodeId = NodeId(6_811);
pub const NODE_DOCK_QM_ICON_M: NodeId = NodeId(6_812);
pub const NODE_DOCK_QM_ICON_L: NodeId = NodeId(6_813);
pub const NODE_DOCK_QM_ICON_XL: NodeId = NodeId(6_814);

/// Preferred logical DIP dimensions for `FlyoutKind::DockQuickMenu`.
pub const DOCK_QUICK_MENU_SIZE_DIP: (f32, f32) = (304.0, 404.0);

struct QuickMenuEntry {
    id: NodeId,
    icon: IconKind,
    label: &'static str,
    checked: bool,
    accent: bool,
    danger: bool,
    divider_before: bool,
}

/// Renders the Empty-Dock Quick Context Menu inside `rect`.
// Public Direct2D entrypoint wires painter, dock state, focus, theme, DPI, cache, and builder.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_quick_menu(
    painter: &Painter<'_>,
    rect: RectF,
    dock_auto_hide: bool,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    render_dock_quick_menu_with_prefs(
        painter,
        rect,
        dock_auto_hide,
        &ShellRuntimePreferences::default(),
        hovered,
        pressed,
        theme,
        focus,
        dpi_scale,
        text_cache,
        builder,
    );
}

// Internal Direct2D entrypoint adds live ShellRuntimePreferences for material overrides.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_dock_quick_menu_with_prefs(
    painter: &Painter<'_>,
    rect: RectF,
    dock_auto_hide: bool,
    prefs: &ShellRuntimePreferences,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_context_menu();
    paint_popover_shell(painter, rect, radii.outer, theme, prefs, builder);

    painter.draw_text_role(
        "Aurora Dock",
        RectF::new(rect.x + 14.0, rect.y + 9.0, rect.w - 28.0, 18.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    draw_popover_divider(
        painter,
        rect.x + 12.0,
        rect.y + 31.0,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );

    let entries = [
        QuickMenuEntry {
            id: NODE_DOCK_QM_WIDGET_PICKER,
            icon: IconKind::Plus,
            label: "Dock Widget'ları Ekle...",
            checked: false,
            accent: true,
            danger: false,
            divider_before: false,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_ADD_FOLDER,
            icon: IconKind::Folder,
            label: "Dock'a Klasör Ekle...",
            checked: false,
            accent: true,
            danger: false,
            divider_before: false,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_EDIT_WIDGETS,
            icon: IconKind::Grid,
            label: "Masaüstü Widget'larını Düzenle",
            checked: false,
            accent: false,
            danger: false,
            divider_before: false,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_AUTO_HIDE,
            icon: IconKind::Layers,
            label: "Dock Otomatik Gizle",
            checked: dock_auto_hide,
            accent: false,
            danger: false,
            divider_before: false,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_SETTINGS,
            icon: IconKind::Settings,
            label: "Ayarlar Stüdyosunu Aç",
            checked: false,
            accent: true,
            danger: false,
            divider_before: true,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_SELF_HEAL,
            icon: IconKind::Refresh,
            label: "Kabuğu Yenile (Self-Heal)",
            checked: false,
            accent: false,
            danger: false,
            divider_before: false,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_RESTORE_TASKBAR,
            icon: IconKind::Desktop,
            label: "Windows Görev Çubuğunu Geri Getir",
            checked: false,
            accent: false,
            danger: false,
            divider_before: false,
        },
        QuickMenuEntry {
            id: NODE_DOCK_QM_EXIT,
            icon: IconKind::Power,
            label: "Aurora'dan Çık",
            checked: false,
            accent: false,
            danger: true,
            divider_before: true,
        },
    ];

    let mut y = rect.y + 39.0;
    let (_, eff_ico) = aurora_core::dock_resolved_dimensions_dip(
        prefs.effective_shell_architecture(),
        prefs.effective_dock_density(),
        prefs.dock_scale_percent,
        prefs.dock_icon_size_percent,
    );
    let size_readout = if prefs.dock_icon_size_percent <= 0 {
        format!("Oto ({:.0} px)", eff_ico)
    } else {
        format!(
            "{:.0} px (%{})",
            eff_ico,
            prefs.dock_icon_size_percent.clamp(44, 92)
        )
    };
    painter.draw_text_role(
        "Simge Boyutu",
        RectF::new(rect.x + 14.0, y, 120.0, 16.0),
        TypeRole::Caption,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    painter.draw_text_role(
        &size_readout,
        RectF::new(rect.right() - 124.0, y, 110.0, 16.0),
        TypeRole::ControlNumeric,
        theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let icon_presets = [
        ("Oto", 0, NODE_DOCK_QM_ICON_AUTO, "Otomatik simge boyutu"),
        ("S", 50, NODE_DOCK_QM_ICON_S, "Küçük (%50)"),
        ("M", 66, NODE_DOCK_QM_ICON_M, "Normal (%66)"),
        ("L", 78, NODE_DOCK_QM_ICON_L, "Büyük (%78)"),
        ("XL", 90, NODE_DOCK_QM_ICON_XL, "Tam (%90)"),
    ];
    let trough_r = RectF::new(rect.x + 12.0, y + 20.0, (rect.w - 24.0).max(120.0), 30.0);
    draw_recessed_trough(painter, trough_r, 9.5, theme);

    let inner = trough_r.inset(3.0, 3.0);
    let pill_gap = 3.0;
    let pill_w = (inner.w - pill_gap * 4.0) / 5.0;
    for (pidx, (lbl, target_pct, nid, tip)) in icon_presets.iter().enumerate() {
        let pr = RectF::new(
            inner.x + pidx as f32 * (pill_w + pill_gap),
            inner.y,
            pill_w,
            inner.h,
        );
        let selected = prefs.dock_icon_size_percent == *target_pct;
        let st = focus.resolve_state(*nid, hovered, pressed, selected, false, false);
        let ink = if selected {
            let active_ink = draw_active_segment_pill(painter, pr, 7.0, theme);
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(pr, 7.0, theme);
            }
            active_ink
        } else {
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                painter.fill_rounded_rect(
                    pr,
                    7.0,
                    popover_hover_fill(theme, st == InteractionState::Pressed),
                );
            }
            if st == InteractionState::FocusVisible {
                painter.draw_focus_ring(pr, 7.0, theme);
            }
            theme.text_secondary
        };
        painter.draw_text_role(
            lbl,
            pr,
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        builder.push_node(LayoutNode {
            id: *nid,
            bounds: pr,
            clip: Some(rect),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(1 + pidx as u32),
            action: HitAction::Invoke(nid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, *tip, 0).with_state(A11yState {
                checked: selected,
                focused: focus.focused() == Some(*nid),
                ..Default::default()
            }),
            tooltip: Some((*tip).into()),
        });
    }

    draw_popover_divider(
        painter,
        rect.x + 12.0,
        y + 57.0,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );
    y += 63.0;
    let row_h = 32.0;
    let danger_ink = popover_danger_ink(theme);
    let is_light = theme.color_mode == ColorMode::Light;
    for (idx, item) in entries.iter().enumerate() {
        if item.divider_before {
            draw_popover_divider(
                painter,
                rect.x + 12.0,
                y + 4.0,
                rect.right() - 12.0,
                theme,
                dpi_scale,
            );
            y += 10.0;
        }
        let row_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, row_h);
        let st = focus.resolve_state(item.id, hovered, pressed, false, false, false);
        draw_menu_row_bg(painter, row_r, 8.0, st, item.danger, theme);

        let is_hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let icon_col = if item.danger {
            danger_ink
        } else if item.accent || item.checked {
            theme.accent_primary
        } else if is_hot {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        let text_col = if item.danger {
            danger_ink
        } else if is_hot || is_light {
            theme.text_primary
        } else {
            theme.text_primary.with_alpha(0.94)
        };

        draw_icon_medallion(
            painter,
            row_r.x + 17.0,
            row_r.center_y(),
            22.0,
            6.5,
            item.icon,
            12.5,
            item.accent || item.checked,
            item.danger,
            icon_col,
            theme,
        );
        painter.draw_text_role(
            item.label,
            RectF::new(
                row_r.x + 36.0,
                row_r.y,
                (row_r.w - if item.checked { 66.0 } else { 44.0 }).max(40.0),
                row_r.h,
            ),
            TypeRole::Control,
            text_col,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        if item.checked {
            painter.fill_circle(
                row_r.right() - 28.0,
                row_r.center_y(),
                2.5,
                theme.state_success,
            );
            painter.draw_icon(
                IconKind::Check,
                row_r.right() - 14.0,
                row_r.center_y(),
                12.0,
                theme.accent_primary,
            );
        }

        builder.push_node(LayoutNode {
            id: item.id,
            bounds: row_r,
            clip: Some(rect),
            z_index: 7,
            interactive: true,
            focusable: true,
            focus_order: Some(6 + idx as u32),
            action: HitAction::Invoke(item.id.0),
            a11y: A11yNode::new(A11yRole::MenuItem, item.label, 0).with_state(A11yState {
                checked: item.checked,
                focused: focus.focused() == Some(item.id),
                ..Default::default()
            }),
            tooltip: None,
        });
        y += row_h + 1.5;
    }
}

/// Maps a clicked [`NodeId`] inside `FlyoutKind::DockQuickMenu` to its typed [`UiAction`],
/// carrying `anchor` for `OpenDockWidgetPicker`.
pub fn dock_quick_menu_action_anchored(node_id: NodeId, anchor: AnchorRectPx) -> Option<UiAction> {
    match node_id {
        NODE_DOCK_QM_WIDGET_PICKER => Some(UiAction::OpenDockWidgetPicker { anchor }),
        NODE_DOCK_QM_ADD_FOLDER => Some(UiAction::AddDockFolder),
        NODE_DOCK_QM_SETTINGS => Some(UiAction::OpenSettingsStudio {
            initial_section: None,
        }),
        NODE_DOCK_QM_EDIT_WIDGETS => Some(UiAction::ToggleDesktopWidgetsEdit),
        NODE_DOCK_QM_AUTO_HIDE => Some(UiAction::ToggleDockAutoHide),
        NODE_DOCK_QM_ICON_AUTO => Some(UiAction::SetDockIconSize(0)),
        NODE_DOCK_QM_ICON_S => Some(UiAction::SetDockIconSize(50)),
        NODE_DOCK_QM_ICON_M => Some(UiAction::SetDockIconSize(66)),
        NODE_DOCK_QM_ICON_L => Some(UiAction::SetDockIconSize(78)),
        NODE_DOCK_QM_ICON_XL => Some(UiAction::SetDockIconSize(90)),
        NODE_DOCK_QM_SELF_HEAL => Some(UiAction::SelfHealShell),
        NODE_DOCK_QM_RESTORE_TASKBAR => Some(UiAction::RestoreNativeTaskbar),
        NODE_DOCK_QM_EXIT => Some(UiAction::ExitAurora),
        _ => None,
    }
}

/// Backward-compatible wrapper around [`dock_quick_menu_action_anchored`].
pub fn dock_quick_menu_action(node_id: NodeId) -> Option<UiAction> {
    dock_quick_menu_action_anchored(node_id, AnchorRectPx::default())
}

/// Resolves empty-dock wheel, double-click, or middle-click gestures from user preferences.
pub fn resolve_empty_dock_wheel(prefs: &ShellRuntimePreferences, delta: i32) -> Option<UiAction> {
    if delta == 0 {
        return None;
    }
    let up = delta > 0;
    let gesture = match prefs.effective_empty_wheel_action() {
        "volume" if up => EmptyDockGesture::VolumeUp,
        "volume" => EmptyDockGesture::VolumeDown,
        "brightness" if up => EmptyDockGesture::BrightnessUp,
        "brightness" => EmptyDockGesture::BrightnessDown,
        "desktop" if up => EmptyDockGesture::PrevDesktop,
        "desktop" => EmptyDockGesture::NextDesktop,
        "media" if up => EmptyDockGesture::MediaNext,
        "media" => EmptyDockGesture::MediaPrev,
        _ => return None,
    };
    Some(UiAction::InvokeEmptyDockGesture { gesture })
}

pub fn resolve_empty_dock_double_click(prefs: &ShellRuntimePreferences) -> Option<UiAction> {
    let gesture = match prefs.effective_empty_dblclick_action() {
        "show-desktop" => EmptyDockGesture::ShowDesktop,
        "quick-wheel" => EmptyDockGesture::QuickWheel,
        "task-view" => EmptyDockGesture::TaskView,
        "lock" => EmptyDockGesture::LockWorkstation,
        "omni" => EmptyDockGesture::ToggleOmniSearch,
        "awake" => EmptyDockGesture::ToggleAwake,
        "task-manager" => EmptyDockGesture::TaskManager,
        "settings" => EmptyDockGesture::OpenSettingsStudio,
        _ => return None,
    };
    Some(UiAction::InvokeEmptyDockGesture { gesture })
}

pub fn resolve_empty_dock_middle_click(prefs: &ShellRuntimePreferences) -> Option<UiAction> {
    let gesture = match prefs.effective_empty_midclick_action() {
        "media-play" => EmptyDockGesture::MediaPlayPause,
        "mute" => EmptyDockGesture::ToggleMasterMute,
        "quick-wheel" => EmptyDockGesture::QuickWheel,
        "show-desktop" => EmptyDockGesture::ShowDesktop,
        "mic-mute" => EmptyDockGesture::ToggleMicMute,
        "ocr" => EmptyDockGesture::StartOcrSnip,
        "task-view" => EmptyDockGesture::TaskView,
        "omni" => EmptyDockGesture::ToggleOmniSearch,
        _ => return None,
    };
    Some(UiAction::InvokeEmptyDockGesture { gesture })
}

/// Maps any clicked [`NodeId`] inside `WindowHub` to its exact typed [`UiAction`].
pub fn window_hub_action(
    nid: NodeId,
    gk: &str,
    hub: &WindowHubLayout,
    orig: (i32, i32),
    dpi: f32,
) -> Option<UiAction> {
    if nid == NODE_WINDOW_HUB_NEW_WINDOW {
        return Some(UiAction::LaunchNewInstance {
            group_key: gk.into(),
        });
    }
    if nid == NODE_WINDOW_HUB_CLOSE_ALL {
        return Some(UiAction::CloseAllAppWindows {
            group_key: gk.into(),
        });
    }
    if !(WINDOW_HUB_CARD_BASE..NODE_WINDOW_HUB_NEW_WINDOW.0).contains(&nid.0) {
        return None;
    }
    let rel = nid.0 - WINDOW_HUB_CARD_BASE;
    let slot = hub.slots.get((rel / WINDOW_HUB_CARD_STRIDE) as usize)?;
    match rel % WINDOW_HUB_CARD_STRIDE {
        0 => Some(UiAction::FocusWindow { hwnd: slot.hwnd }),
        1 => Some(UiAction::CloseWindow { hwnd: slot.hwnd }),
        2 => Some(UiAction::MinimizeWindow { hwnd: slot.hwnd }),
        3 => Some(UiAction::ToggleMaximizeWindow { hwnd: slot.hwnd }),
        4 => Some(UiAction::OpenAppContextMenu {
            group_key: gk.into(),
            anchor: AnchorRectPx::from_local_dip(orig, slot.jump_rect_dip, dpi),
        }),
        _ => None,
    }
}

/// Returns the `HWND` currently hovered inside `WindowHub` for live taskbar Peek.
pub fn window_hub_hovered_hwnd(hovered: Option<NodeId>, hub: &WindowHubLayout) -> Option<isize> {
    let nid = hovered?.0;
    if !(WINDOW_HUB_CARD_BASE..NODE_WINDOW_HUB_NEW_WINDOW.0).contains(&nid) {
        return None;
    }
    hub.slots
        .get(((nid - WINDOW_HUB_CARD_BASE) / WINDOW_HUB_CARD_STRIDE) as usize)
        .map(|s| s.hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_quick_menu_maps_widget_picker_and_add_folder_actions() {
        let anc = AnchorRectPx::new(500, 1010, 502, 1070);
        assert_eq!(
            dock_quick_menu_action_anchored(NODE_DOCK_QM_WIDGET_PICKER, anc),
            Some(UiAction::OpenDockWidgetPicker { anchor: anc })
        );
        assert_eq!(
            dock_quick_menu_action(NODE_DOCK_QM_ADD_FOLDER),
            Some(UiAction::AddDockFolder)
        );
        assert_eq!(
            dock_quick_menu_action(NODE_DOCK_QM_SETTINGS),
            Some(UiAction::OpenSettingsStudio {
                initial_section: None
            })
        );
        for (nid, expected) in [
            (NODE_DOCK_QM_ICON_AUTO, 0),
            (NODE_DOCK_QM_ICON_S, 50),
            (NODE_DOCK_QM_ICON_M, 66),
            (NODE_DOCK_QM_ICON_L, 78),
            (NODE_DOCK_QM_ICON_XL, 90),
        ] {
            assert_eq!(
                dock_quick_menu_action(nid),
                Some(UiAction::SetDockIconSize(expected))
            );
        }
    }
}
