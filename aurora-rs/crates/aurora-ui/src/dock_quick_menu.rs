//! Ultra-premium Pure Native Empty-Dock Right-Click Context Menu (`FlyoutKind::DockQuickMenu`).
//!
//! Strictly obeys Aurora Crystal v9 Laws 1–4: single `FrostedMica` outer shell, crisp `1 DIP`
//! hairline section dividers, zero card-in-card nesting, and deterministic Turkish labels.

use aurora_core::ShellRuntimePreferences;
use aurora_design::{InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole};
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
use crate::surface_material::resolve_surface_material;

/// NodeId constants for [`render_dock_quick_menu`] entries.
pub const NODE_DOCK_QM_SETTINGS: NodeId = NodeId(6_801);
pub const NODE_DOCK_QM_EDIT_WIDGETS: NodeId = NodeId(6_802);
pub const NODE_DOCK_QM_AUTO_HIDE: NodeId = NodeId(6_803);
pub const NODE_DOCK_QM_SELF_HEAL: NodeId = NodeId(6_804);
pub const NODE_DOCK_QM_RESTORE_TASKBAR: NodeId = NodeId(6_805);
pub const NODE_DOCK_QM_EXIT: NodeId = NodeId(6_806);
pub const NODE_DOCK_QM_WIDGET_PICKER: NodeId = NodeId(6_807);
pub const NODE_DOCK_QM_ADD_FOLDER: NodeId = NodeId(6_808);

/// Preferred logical DIP dimensions for `FlyoutKind::DockQuickMenu`.
pub const DOCK_QUICK_MENU_SIZE_DIP: (f32, f32) = (284.0, 304.0);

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
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radii.outer, theme, &mat, true);

    painter.draw_text_role(
        "Aurora Dock",
        RectF::new(rect.x + 14.0, rect.y + 8.0, rect.w - 28.0, 18.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    painter.draw_hairline_divider(
        rect.x + 10.0,
        rect.y + 29.0,
        rect.right() - 10.0,
        rect.y + 29.0,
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

    let mut y = rect.y + 34.0;
    let row_h = 30.0;
    for (idx, item) in entries.iter().enumerate() {
        if item.divider_before {
            painter.draw_hairline_divider(
                rect.x + 10.0,
                y + 3.0,
                rect.right() - 10.0,
                y + 3.0,
                theme,
                dpi_scale,
            );
            y += 7.0;
        }
        let row_r = RectF::new(rect.x + 6.0, y, rect.w - 12.0, row_h);
        let st = focus.resolve_state(item.id, hovered, pressed, false, false, false);
        let style = if matches!(st, InteractionState::Default) {
            aurora_design::InteractionStyle::resolve(st, false, theme)
        } else {
            painter.draw_interaction_frame(row_r, radii.card, st, false, theme)
        };
        let icon_col = if item.danger {
            theme.state_danger
        } else if item.accent || item.checked {
            theme.accent_primary
        } else {
            style.ink
        };
        let text_col = if item.danger {
            theme.state_danger
        } else {
            style.ink
        };

        painter.draw_icon(item.icon, row_r.x + 16.0, row_r.center_y(), 13.5, icon_col);
        painter.draw_text_role(
            item.label,
            RectF::new(
                row_r.x + 32.0,
                row_r.y,
                (row_r.w - if item.checked { 56.0 } else { 40.0 }).max(40.0),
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
            focus_order: Some(1 + idx as u32),
            action: HitAction::Invoke(item.id.0),
            a11y: A11yNode::new(A11yRole::MenuItem, item.label, 0).with_state(A11yState {
                checked: item.checked,
                focused: focus.focused() == Some(item.id),
                ..Default::default()
            }),
            tooltip: None,
        });
        y += row_h + 1.0;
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
    }
}
