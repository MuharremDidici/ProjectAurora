//! Canonical `NodeId` and `FlyoutTarget` mapping translating retained `LayoutFrame` hits
//! into strongly-typed `aurora_ui::UiAction` values.

use aurora_core::SnipMode;
use aurora_design::IconLook;
use aurora_render::NodeId;
use aurora_ui::{
    crown_node_action, dispatch_dock_left_click_with_subhit, dispatch_dock_pressed_node_fallback,
    dispatch_dock_right_click, dock_quick_menu_action_anchored, tray_footer_action, A11yCommand,
    FlyoutKind, FlyoutTarget, QuickControlKind, UiAction, WindowHubStyle, NODE_DOCK_CLOCK,
    NODE_DOCK_CONTROL_CENTER, NODE_DOCK_TRAY_CHEVRON,
};
use aurora_widgets::dock_media_controls_sub_hit;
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
    let omni_active = surfaces.omni.open || surfaces.omni_win.as_ref().is_some_and(|w| w.visible);
    if vk == 0x1B && omni_active {
        if surfaces.omni.open {
            if let Some(act) = surfaces.omni.handle_key_down(vk, ctrl, shift) {
                actions.push(act);
            }
        } else {
            actions.push(UiAction::CloseOmniSearch);
        }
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
        id @ 9_300..=9_307 => {
            if let Some(m) = state
                .media_audio
                .monitors_brightness
                .get((id - 9_300) as usize)
            {
                actions.push(UiAction::SetMonitorBrightness {
                    monitor_id: m.id.clone(),
                    percent: pct,
                });
            }
        }
        pid if pid > 0 && pid < u64::from(u32::MAX) => actions.push(UiAction::SetAppAudioVolume {
            pid: pid as u32,
            volume_percent: pct,
        }),
        _ => {}
    }
}

pub fn handle_dock_left_down(
    d: &mut super::surfaces::DockSurfaceEntry,
    state: &AppState,
    x_dip: f32,
    y_dip: f32,
    shift_down: bool,
) -> Option<UiAction> {
    let (frame, sr) = (d.window.current_frame(), d.window.screen_rect_px());
    let win = ((sr.x, sr.y), d.window.dpi_scale);
    let ptr = (x_dip, y_dip, shift_down);
    dispatch_dock_left_down_inner(
        &frame,
        d.last_layout.as_ref(),
        &mut d.state,
        state,
        win,
        ptr,
    )
}

pub(crate) fn dispatch_dock_left_down_inner(
    frame: &aurora_render::LayoutFrame,
    layout: Option<&aurora_ui::DockComputedLayout>,
    dock_state: &mut aurora_ui::DockState,
    state: &AppState,
    (origin_px, dpi_scale): ((i32, i32), f32),
    (x_dip, y_dip, shift_down): (f32, f32, bool),
) -> Option<UiAction> {
    dock_state.suppress_next_left_up = false;
    dock_state.clear_hover_hub();
    let node = frame.hit_test(x_dip, y_dip)?;
    dock_state.pressed_node = Some(node.id);
    let immediate = if let Some(lay) = layout {
        if let Some(slot) = lay.app_by_node_id(node.id) {
            dock_state.begin_app_drag(slot.app_index, (x_dip, y_dip));
            None
        } else if let Some(w) = lay.widget_by_node_id(node.id) {
            let sub = w
                .kind
                .eq_ignore_ascii_case("media")
                .then(|| dock_media_controls_sub_hit(w.bounds, &w.variant, x_dip, y_dip))
                .flatten();
            if let Some(cmd) = sub {
                Some(UiAction::DockWidgetTransport {
                    widget_id: w.widget_id.clone(),
                    command: cmd.to_string(),
                })
            } else {
                dock_state.begin_widget_drag(w.widget_id.clone(), w.zone, (x_dip, y_dip));
                None
            }
        } else {
            resolve_dock_click_inner(
                frame,
                Some(lay),
                (origin_px, dpi_scale),
                state,
                (x_dip, y_dip, shift_down),
                Some(node.id),
            )
        }
    } else if !(1_000..2_500).contains(&node.id.0) {
        map_dock_node(node.id, state)
    } else {
        None
    };
    if immediate.is_some() {
        dock_state.suppress_next_left_up = true;
    }
    immediate
}

/// Resolves a Dock left-click or rapid double-click on an item, falling back to `pressed` if
/// cursor drift or hover magnification shifted bounds between `LeftDown` and `LeftUp`.
pub fn resolve_dock_click(
    d: &super::surfaces::DockSurfaceEntry,
    state: &AppState,
    x_dip: f32,
    y_dip: f32,
    shift_down: bool,
    pressed: Option<NodeId>,
) -> Option<UiAction> {
    let (frame, sr) = (d.window.current_frame(), d.window.screen_rect_px());
    resolve_dock_click_inner(
        &frame,
        d.last_layout.as_ref(),
        ((sr.x, sr.y), d.window.dpi_scale),
        state,
        (x_dip, y_dip, shift_down),
        pressed,
    )
}

fn resolve_dock_click_inner(
    frame: &aurora_render::LayoutFrame,
    layout: Option<&aurora_ui::DockComputedLayout>,
    (origin_px, dpi_scale): ((i32, i32), f32),
    state: &AppState,
    (x_dip, y_dip, shift_down): (f32, f32, bool),
    pressed: Option<NodeId>,
) -> Option<UiAction> {
    let Some(lay) = layout else {
        return frame
            .hit_test(x_dip, y_dip)
            .and_then(|n| map_dock_node(n.id, state))
            .or_else(|| pressed.and_then(|nid| map_dock_node(nid, state)));
    };
    dispatch_dock_left_click_with_subhit(
        frame,
        lay,
        origin_px,
        dpi_scale,
        x_dip,
        y_dip,
        shift_down,
        |r, kind, variant, x, y| {
            kind.eq_ignore_ascii_case("media")
                .then(|| dock_media_controls_sub_hit(r, variant, x, y))
                .flatten()
        },
    )
    .or_else(|| {
        pressed.and_then(|nid| {
            dispatch_dock_pressed_node_fallback(lay, origin_px, dpi_scale, nid, x_dip, shift_down)
                .or_else(|| map_dock_node(nid, state))
        })
    })
}

pub fn map_dock_node(nid: NodeId, state: &AppState) -> Option<UiAction> {
    match nid.0 {
        100 | 101 => Some(UiAction::ToggleStartLauncher),
        id if id == NODE_DOCK_TRAY_CHEVRON.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::SystemTray,
            anchor: None,
        }),
        id if id == NODE_DOCK_CONTROL_CENTER.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::ControlCenter,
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
    let qc = |kind| Some(UiAction::ToggleQuickControl { kind });
    match nid.0 {
        5_000 => Some(UiAction::ToggleIslandExpanded),
        5_101 => Some(UiAction::MediaPrevious),
        5_102 => Some(UiAction::MediaPlayPause),
        5_103 => Some(UiAction::MediaNext),
        5_110 => qc(QuickControlKind::Wifi),
        5_111 => qc(QuickControlKind::Bluetooth),
        5_112 => qc(QuickControlKind::FocusMode),
        5_113 => qc(QuickControlKind::KeepAwake),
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
        FlyoutTarget::ControlCenter => FlyoutKind::ControlCenter,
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

    #[test]
    fn dock_left_down_fires_non_draggable_controls_and_media_subhits_immediately_without_double_fire(
    ) {
        use aurora_render::{A11yNode, A11yRole, HitAction, LayoutFrame, LayoutNode, RectF};
        use aurora_ui::snapshot::{DockFolderView, DockWidgetSlotView};
        use aurora_ui::{
            compute_dock_layout, DockAppView, DockDragState, DockState, ShellViewModel,
        };

        let prefs = ShellRuntimePreferences {
            smart_tidy_enabled: true,
            ..Default::default()
        };
        let state = AppState::in_memory_default(prefs.clone());
        let mut vm = ShellViewModel {
            preferences: prefs,
            ..Default::default()
        };
        vm.dock_apps.push(DockAppView {
            group: DockAppGroup {
                group_key: "code".into(),
                display_name: "VS Code".into(),
                executable_path: r"C:\Apps\Code.exe".into(),
                is_pinned: false,
                pin_id: None,
                has_active: true,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
                audio_pid: None,
                audio_volume: None,
                audio_muted: false,
                windows: Vec::new(),
            },
            icon_key: "code".into(),
            icon_look_override: None,
            unread: Default::default(),
            presence: None,
            has_jump_list: false,
        });
        vm.dock_widget_slots.push(DockWidgetSlotView {
            id: "dw-media".into(),
            kind: "media".into(),
            zone: "apps-left".into(),
            width_dip: 160.0,
            variant: "default".into(),
        });
        vm.dock_widget_slots.push(DockWidgetSlotView {
            id: "dw-weather".into(),
            kind: "weather".into(),
            zone: "far-left".into(),
            width_dip: 88.0,
            variant: "default".into(),
        });
        vm.dock_folders.push(DockFolderView {
            path: r"C:\Users\Demo\Downloads".into(),
            label: "İndirilenler".into(),
        });

        let vp = RectF::new(0.0, 0.0, 1440.0, 80.0);
        let mut dock_state = DockState::new();
        let lay = compute_dock_layout(vp, &vm, &dock_state);

        let mut b = LayoutFrame::builder(1, 1, vp, 1.0);
        let mut push = |id: NodeId, bounds: RectF| {
            b.push_node(LayoutNode {
                id,
                bounds,
                clip: None,
                z_index: 3,
                interactive: true,
                focusable: true,
                focus_order: None,
                action: HitAction::Invoke(id.0),
                a11y: A11yNode::new(A11yRole::Button, "btn", 1),
                tooltip: None,
            });
        };
        push(NodeId(100), lay.start_rect);
        push(NodeId(101), lay.search_rect);
        push(NODE_DOCK_TRAY_CHEVRON, lay.tray_chevron_rect);
        push(NODE_DOCK_CLOCK, lay.clock_rect);
        for s in &lay.app_slots {
            push(s.node_id, s.visual_rect);
        }
        for w in &lay.widget_slots {
            push(w.node_id, w.bounds);
        }
        for f in &lay.folder_slots {
            push(f.node_id, f.rect);
        }
        for h in &lay.tidy_headers {
            push(h.node_id, h.rect);
        }
        let frame = b.build();

        // Non-draggable controls fire IMMEDIATELY on LeftDown and suppress trailing LeftUp!
        for (rect, check) in [
            (lay.start_rect, "start"),
            (lay.search_rect, "search"),
            (lay.tray_chevron_rect, "tray"),
            (lay.clock_rect, "clock"),
            (lay.folder_slots[0].rect, "folder"),
            (lay.tidy_headers[0].rect, "tidy"),
        ] {
            let act = dispatch_dock_left_down_inner(
                &frame,
                Some(&lay),
                &mut dock_state,
                &state,
                ((0, 1000), 1.0),
                (rect.center_x(), rect.center_y(), false),
            );
            assert!(
                act.is_some(),
                "non-draggable control '{check}' must fire on LeftDown"
            );
            assert!(
                dock_state.suppress_next_left_up,
                "non-draggable control '{check}' must suppress trailing LeftUp"
            );
        }

        // Dock Media Prev/PlayPause/Next sub-hits fire IMMEDIATELY on LeftDown!
        let media_slot = lay.widget_slots.iter().find(|w| w.kind == "media").unwrap();
        let mut found_transport = false;
        for step in 1..20 {
            let tx = media_slot.bounds.x + media_slot.bounds.w * (step as f32 / 20.0);
            let ty = media_slot.bounds.center_y();
            if dock_media_controls_sub_hit(media_slot.bounds, &media_slot.variant, tx, ty).is_some()
            {
                let act = dispatch_dock_left_down_inner(
                    &frame,
                    Some(&lay),
                    &mut dock_state,
                    &state,
                    ((0, 1000), 1.0),
                    (tx, ty, false),
                );
                assert!(matches!(act, Some(UiAction::DockWidgetTransport { .. })));
                assert!(dock_state.suppress_next_left_up);
                found_transport = true;
                break;
            }
        }
        assert!(
            found_transport,
            "media widget must expose transport sub-hits"
        );

        // Draggable app icon & non-transport widget arm drag state and wait for LeftUp!
        let app_r = lay.app_slots[0].visual_rect;
        assert_eq!(
            dispatch_dock_left_down_inner(
                &frame,
                Some(&lay),
                &mut dock_state,
                &state,
                ((0, 1000), 1.0),
                (app_r.center_x(), app_r.center_y(), false),
            ),
            None
        );
        assert!(!dock_state.suppress_next_left_up);
        assert_eq!(dock_state.pressed_node, Some(lay.app_slots[0].node_id));
        assert!(matches!(
            dock_state.drag,
            DockDragState::ReorderingApp {
                activated: false,
                ..
            }
        ));

        let weather_slot = lay
            .widget_slots
            .iter()
            .find(|w| w.kind == "weather")
            .unwrap();
        assert_eq!(
            dispatch_dock_left_down_inner(
                &frame,
                Some(&lay),
                &mut dock_state,
                &state,
                ((0, 1000), 1.0),
                (
                    weather_slot.bounds.center_x(),
                    weather_slot.bounds.center_y(),
                    false
                ),
            ),
            None
        );
        assert!(!dock_state.suppress_next_left_up);
        assert!(matches!(
            dock_state.drag,
            DockDragState::ReorderingWidget {
                activated: false,
                ..
            }
        ));
    }
}
