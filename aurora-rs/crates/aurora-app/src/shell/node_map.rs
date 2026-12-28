//! Canonical `NodeId` and `FlyoutTarget` mapping translating retained `LayoutFrame` hits
//! into strongly-typed `aurora_ui::UiAction` values.

use aurora_core::SnipMode;
use aurora_design::IconLook;
use aurora_render::NodeId;
use aurora_ui::{
    crown_node_action, dispatch_dock_right_click, dock_quick_menu_action_anchored,
    tray_footer_action, A11yCommand, FlyoutKind, FlyoutTarget, QuickControlKind, UiAction,
    WindowHubStyle, NODE_DOCK_CLOCK, NODE_DOCK_TRAY_CHEVRON,
};
use aurora_win32::{
    HOTKEY_CROWN_DECK, HOTKEY_EYEDROPPER, HOTKEY_GIF_RECORDER, HOTKEY_OCR_SNIP, HOTKEY_OMNI_SEARCH,
};
use chrono::Datelike;

use crate::commands::window_cmds::resolve_group_local_exe_path;
use crate::state::AppState;

use super::surfaces::{ShellSurfaces, FLYOUT_WIN_ID, OMNI_WIN_ID};

/// Maps a registered global Win32 hotkey ID into its typed [`UiAction`].
pub fn map_hotkey_action(id: i32) -> Option<UiAction> {
    match id {
        HOTKEY_OMNI_SEARCH => Some(UiAction::ToggleStartLauncher),
        HOTKEY_CROWN_DECK => Some(UiAction::ToggleIslandExpanded),
        HOTKEY_OCR_SNIP => Some(UiAction::StartSnipTool(SnipMode::Ocr)),
        HOTKEY_EYEDROPPER => Some(UiAction::StartSnipTool(SnipMode::Eyedropper)),
        HOTKEY_GIF_RECORDER => Some(UiAction::StartSnipTool(SnipMode::GifRegion)),
        _ => None,
    }
}

/// Routes keyboard `KeyDown` across OmniSearch, text-focused Flyouts, and Esc dismissal.
pub fn handle_key_down_event(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    win_id: usize,
    vk: u16,
    ctrl: bool,
    shift: bool,
    actions: &mut Vec<UiAction>,
) -> (bool, bool) {
    let mut needs_demand_sync = false;
    let mut handled_escape = false;
    if vk == 0x1B && surfaces.omni.open {
        actions.push(UiAction::CloseOmniSearch);
        handled_escape = true;
        state.bump_flyout();
    } else if win_id == OMNI_WIN_ID && surfaces.omni.open {
        if let Some(act) = surfaces.omni.handle_key_down(vk, ctrl, shift) {
            actions.push(act);
        }
        state.bump_flyout();
    } else if win_id == FLYOUT_WIN_ID
        && surfaces.flyout.is_open()
        && surfaces.flyout.has_text_focus()
    {
        if let Some(act) = surfaces.flyout.handle_key_down(u32::from(vk), ctrl) {
            actions.push(act);
        }
        if vk == 0x1B {
            handled_escape = true;
        }
        surfaces.sync_flyout_text_activation(true);
        state.bump_flyout();
    } else if vk == 0x1B {
        handled_escape = true;
        if surfaces.flyout.handle_escape() {
            actions.push(UiAction::CloseActiveOverlay);
        } else if surfaces.crown.state.on_escape() {
            state.crown_expanded = false;
            state.bump_crown();
            needs_demand_sync = true;
        }
    }
    (needs_demand_sync, handled_escape)
}

/// Routes Dock and System Tray popover right-click events into typed [`UiAction`]s.
pub fn handle_right_click_event(
    surfaces: &ShellSurfaces,
    win_id: usize,
    x_dip: f32,
    y_dip: f32,
    actions: &mut Vec<UiAction>,
) {
    if let Some(d) = surfaces.docks.iter().find(|d| d.win_id == win_id) {
        if let Some(ref lay) = d.last_layout {
            let frame = d.window.current_frame();
            let sr = d.window.screen_rect_px();
            if let Some(act) = dispatch_dock_right_click(
                &frame,
                lay,
                (sr.x, sr.y),
                d.window.dpi_scale,
                x_dip,
                y_dip,
            ) {
                actions.push(act);
            }
        }
    } else if win_id == FLYOUT_WIN_ID {
        if let Some(fw) = surfaces.flyout_win.as_ref() {
            let sr = fw.screen_rect_px();
            if let Some(act) =
                surfaces
                    .flyout
                    .handle_right_click(x_dip, y_dip, (sr.x, sr.y), fw.dpi_scale)
            {
                actions.push(act);
            }
        }
    }
}

pub fn primary_mon_brightness_id(state: &AppState) -> String {
    state
        .media_audio
        .monitors_brightness
        .first()
        .map(|m| m.id.clone())
        .unwrap_or_else(|| "internal".into())
}

pub fn push_slider_action(
    slider_id: u64,
    frac: f32,
    state: &AppState,
    actions: &mut Vec<UiAction>,
) {
    let pct = (frac * 100.0).round().clamp(0.0, 100.0) as u8;
    match slider_id {
        5_104 => actions.push(UiAction::MediaSeekRatio(frac)),
        5_201 => actions.push(UiAction::SetMasterVolume(pct)),
        5_202 => actions.push(UiAction::SetMicVolume(pct)),
        5_203 => actions.push(UiAction::SetMonitorBrightness {
            monitor_id: primary_mon_brightness_id(state),
            percent: pct,
        }),
        pid if pid > 0 && pid < u64::from(u32::MAX) => actions.push(UiAction::SetAppAudioVolume {
            pid: pid as u32,
            volume_percent: pct,
        }),
        _ => {}
    }
}

pub fn map_dock_node(nid: NodeId, state: &AppState) -> Option<UiAction> {
    match nid.0 {
        100 | 101 => Some(UiAction::ToggleStartLauncher),
        id if id == NODE_DOCK_TRAY_CHEVRON.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::SystemTray,
            anchor: None,
        }),
        id if id == NODE_DOCK_CLOCK.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::CalendarAgenda,
            anchor: None,
        }),
        id if (1_000..2_000).contains(&id) => {
            let idx = (id - 1_000) as usize;
            state
                .shell
                .dock_groups
                .get(idx)
                .map(|g| UiAction::ActivateAppGroup {
                    group_key: g.group_key.clone(),
                })
        }
        _ => None,
    }
}

pub fn map_node_click(nid: NodeId, surfaces: &ShellSurfaces, state: &AppState) -> Option<UiAction> {
    if let Some(act) = map_dock_node(nid, state) {
        return Some(act);
    }
    if matches!(surfaces.flyout.kind, FlyoutKind::DockQuickMenu) {
        if let Some(act) = dock_quick_menu_action_anchored(nid, surfaces.flyout.last_open_anchor_px)
        {
            return Some(act);
        }
    }
    match nid.0 {
        5_000 => Some(UiAction::ToggleIslandExpanded),
        5_101 => Some(UiAction::MediaPrevious),
        5_102 => Some(UiAction::MediaPlayPause),
        5_103 => Some(UiAction::MediaNext),
        5_110 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::Wifi,
        }),
        5_111 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::Bluetooth,
        }),
        5_112 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::FocusMode,
        }),
        5_113 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::KeepAwake,
        }),
        id if (6_000..6_200).contains(&id) => {
            let idx = ((id - 6_000) / 2) as usize;
            let app = state.notifications.tray_apps.get(idx)?;
            if id % 2 == 0 {
                Some(UiAction::ActivateTrayApp {
                    app_id: app.id.clone(),
                })
            } else {
                Some(UiAction::TrayAppAction {
                    app_id: app.id.clone(),
                    op: aurora_ui::TrayAppOperation::TogglePromote,
                })
            }
        }
        id if (6_200..6_300).contains(&id) => {
            let app_key = state.notifications.active_tray_menu_key.clone()?;
            let idx = (id - 6_200) as usize;
            let item = state
                .notifications
                .active_tray_menu
                .as_ref()?
                .items
                .get(idx)?;
            if item.kind == "separator" || item.disabled || item.id.trim().is_empty() {
                return None;
            }
            Some(UiAction::InvokeTrayMenuItem {
                app_key,
                item_id: item.id.clone(),
            })
        }
        id if (6_301..=6_305).contains(&id) => {
            let app_id = state.notifications.active_tray_menu_key.clone()?;
            tray_footer_action(&app_id, nid)
        }
        id if (6_500..6_600).contains(&id) => {
            let app_key = state.notifications.active_jump_list_group_key.clone()?;
            Some(UiAction::InvokeJumpListItem {
                app_key,
                item_id: format!("jl-{}", id - 6_500),
            })
        }
        id if (6_600..6_606).contains(&id) => {
            let look = IconLook::ALL.get((id - 6_600) as usize).copied()?;
            let app_key = match &surfaces.flyout.kind {
                FlyoutKind::AppContextMenu { group_key } => group_key.clone(),
                _ => return None,
            };
            Some(UiAction::SetAppIconLook {
                app_key,
                look: Some(look),
            })
        }
        6_701 => match &surfaces.flyout.kind {
            FlyoutKind::AppContextMenu { group_key } => {
                let pinned = state
                    .shell
                    .dock_groups
                    .iter()
                    .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
                    .is_some_and(|g| g.is_pinned);
                Some(UiAction::TogglePinApp {
                    group_key: group_key.clone(),
                    pin: !pinned,
                })
            }
            _ => None,
        },
        6_702 => match &surfaces.flyout.kind {
            FlyoutKind::AppContextMenu { group_key } => {
                let g = state
                    .shell
                    .dock_groups
                    .iter()
                    .find(|g| g.group_key.eq_ignore_ascii_case(group_key))?;
                let local = resolve_group_local_exe_path(&state.shell, g)
                    .unwrap_or_else(|| g.executable_path.clone());
                Some(UiAction::LaunchApp {
                    path: local,
                    arguments: String::new(),
                    aumid: g.aumid.clone(),
                })
            }
            _ => None,
        },
        6_703 => match &surfaces.flyout.kind {
            FlyoutKind::AppContextMenu { group_key } => Some(UiAction::CloseAllAppWindows {
                group_key: group_key.clone(),
            }),
            _ => None,
        },
        7_100 => Some(UiAction::ClearAllNotifications),
        id if (7_500..7_508).contains(&id) => aurora_ui::flyout_extras::quick_wheel_action(nid),
        _ => None,
    }
}

pub fn map_flyout_target(target: FlyoutTarget, state: &AppState) -> FlyoutKind {
    match target {
        FlyoutTarget::SystemTray => FlyoutKind::SystemTray,
        FlyoutTarget::Notifications => FlyoutKind::Notifications,
        FlyoutTarget::ClipboardVault => FlyoutKind::ClipboardVault,
        FlyoutTarget::DockWidgetPicker => FlyoutKind::DockWidgetPicker,
        FlyoutTarget::DropShelf => FlyoutKind::DropShelf,
        FlyoutTarget::QuickWheel => FlyoutKind::QuickWheel,
        FlyoutTarget::FolderStack { folder_path } => FlyoutKind::FolderStack { folder_path },
        FlyoutTarget::CalendarAgenda => {
            let today = chrono::Local::now();
            FlyoutKind::CalendarAgenda {
                year: today.year(),
                month: today.month(),
                today: today.day(),
                selected: today.day(),
            }
        }
        FlyoutTarget::WindowHub { group_key } => {
            let style = match state.shell.prefs.effective_dock_hub_style() {
                "fan3d" => WindowHubStyle::Fan3D,
                "cards" => WindowHubStyle::Cards,
                "radial" => WindowHubStyle::Radial,
                _ => WindowHubStyle::Dendritic,
            };
            FlyoutKind::WindowHub { group_key, style }
        }
        FlyoutTarget::WidgetDetail { kind } => FlyoutKind::WidgetDetail { kind },
    }
}

/// Maps UIA [`A11yCommand`] invocations from screen readers into typed [`UiAction`]s.
pub fn handle_a11y_command(
    surfaces: &ShellSurfaces,
    state: &AppState,
    cmd: A11yCommand,
) -> Option<UiAction> {
    match cmd {
        A11yCommand::Invoke { node_id, .. } | A11yCommand::Toggle { node_id, .. } => {
            let vm = state.project_shell_view_model(&surfaces.crown.monitor_id);
            crown_node_action(node_id, &vm).or_else(|| map_node_click(node_id, surfaces, state))
        }
        A11yCommand::SetRangeValue {
            node_id,
            value_0_100,
            ..
        } => {
            let pct = value_0_100.clamp(0.0, 100.0).round() as u8;
            match node_id.0 {
                5_201 => Some(UiAction::SetMasterVolume(pct)),
                5_202 => Some(UiAction::SetMicVolume(pct)),
                5_203 => Some(UiAction::SetMonitorBrightness {
                    monitor_id: primary_mon_brightness_id(state),
                    percent: pct,
                }),
                _ => None,
            }
        }
        A11yCommand::SetFocus { .. }
        | A11yCommand::Select { .. }
        | A11yCommand::SetTextValue { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::{DockAppGroup, ShellRuntimePreferences};

    #[test]
    fn slider_mapping_clamps_percentages_and_routes_master_mic_brightness_and_app_pid() {
        let state = AppState::in_memory_default(ShellRuntimePreferences::default());
        let mut actions = Vec::new();
        push_slider_action(5_201, 1.35, &state, &mut actions);
        push_slider_action(5_202, -0.2, &state, &mut actions);
        push_slider_action(5_203, 0.5, &state, &mut actions);
        push_slider_action(9_876, 0.72, &state, &mut actions);

        assert!(matches!(actions[0], UiAction::SetMasterVolume(100)));
        assert!(matches!(actions[1], UiAction::SetMicVolume(0)));
        assert!(matches!(
            &actions[2],
            UiAction::SetMonitorBrightness { monitor_id, percent: 50 } if monitor_id == "internal"
        ));
        assert!(matches!(
            actions[3],
            UiAction::SetAppAudioVolume {
                pid: 9_876,
                volume_percent: 72
            }
        ));
    }

    #[test]
    fn dock_node_and_flyout_target_mapping_preserve_group_and_hub_style() {
        let prefs = ShellRuntimePreferences {
            dock_hub_style: "fan3d".into(),
            ..Default::default()
        };
        let mut state = AppState::in_memory_default(prefs);
        state.shell.dock_groups.push(DockAppGroup {
            group_key: "code".into(),
            display_name: "VS Code".into(),
            executable_path: r"C:\Apps\Code.exe".into(),
            is_pinned: true,
            pin_id: None,
            has_active: false,
            needs_attention: false,
            progress_percent: None,
            aumid: None,
            audio_pid: None,
            audio_volume: None,
            audio_muted: false,
            windows: Vec::new(),
        });

        assert!(matches!(
            map_dock_node(NodeId(100), &state),
            Some(UiAction::ToggleStartLauncher)
        ));
        assert!(matches!(
            map_dock_node(NODE_DOCK_TRAY_CHEVRON, &state),
            Some(UiAction::OpenFlyout {
                target: FlyoutTarget::SystemTray,
                anchor: None,
            })
        ));
        assert!(matches!(
            map_dock_node(NODE_DOCK_CLOCK, &state),
            Some(UiAction::OpenFlyout {
                target: FlyoutTarget::CalendarAgenda,
                anchor: None,
            })
        ));
        assert_eq!(
            map_flyout_target(FlyoutTarget::ClipboardVault, &state),
            FlyoutKind::ClipboardVault
        );
        assert_eq!(
            map_flyout_target(FlyoutTarget::DockWidgetPicker, &state),
            FlyoutKind::DockWidgetPicker
        );
        assert!(matches!(
            map_dock_node(NodeId(1_000), &state),
            Some(UiAction::ActivateAppGroup { ref group_key }) if group_key == "code"
        ));
        assert!(map_dock_node(NodeId(1_005), &state).is_none());

        assert!(matches!(
            map_flyout_target(
                FlyoutTarget::WindowHub {
                    group_key: "code".into()
                },
                &state
            ),
            FlyoutKind::WindowHub {
                group_key,
                style: WindowHubStyle::Fan3D
            } if group_key == "code"
        ));
    }
}
