//! Deterministic Dock pointer hit-testing and mouse action dispatch.
//!
//! Routes left-click (+ Shift new-instance, 4-zone Dock widget activation, pinned Folder Stack
//! popups), empty-dock double-click, middle-click (app icon vs empty dock), right-click (app
//! context menu vs empty-dock quick menu with exact screen [`AnchorRectPx`]), and mouse wheel
//! (4-zone Dock widget scrubbing vs empty-dock wheel).

use aurora_core::{classify_tidy_category, TidyCategory};
use aurora_render::{LayoutFrame, NodeId, RectF};

use crate::actions::{FlyoutTarget, UiAction};
use crate::anchor::AnchorRectPx;
use crate::dock::{DockDragState, DockState, DOCK_HOVER_HUB_DELAY_MS};
use crate::dock_layout::{
    DockAppSlot, DockComputedLayout, DockFolderSlot, DockWidgetHitSlot, DockWidgetZone,
    TidyHeaderSlot, NODE_DOCK_CLOCK, NODE_DOCK_TRAY_CHEVRON, NODE_DOCK_WIDGET_BASE,
    NODE_FOLDER_STACK_BASE,
};
pub use crate::dock_quick_menu::{
    resolve_empty_dock_double_click, resolve_empty_dock_middle_click, resolve_empty_dock_wheel,
    window_hub_action, window_hub_hovered_hwnd,
};
pub use crate::dock_widget_menu::resolve_widget_drop_target;
use crate::snapshot::ShellViewModel;

/// Dispatches a Dock left-click at logical `(x_dip, y_dip)`.
pub fn dispatch_dock_left_click(
    frame: &LayoutFrame,
    layout: &DockComputedLayout,
    window_origin_px: (i32, i32),
    dpi_scale: f32,
    x_dip: f32,
    y_dip: f32,
    shift_down: bool,
) -> Option<UiAction> {
    dispatch_dock_left_click_with_subhit(
        frame,
        layout,
        window_origin_px,
        dpi_scale,
        x_dip,
        y_dip,
        shift_down,
        |_, _, _, _, _| None,
    )
}

/// Dispatches a Dock left-click with an optional widget sub-control hit resolver (e.g.
/// `aurora_widgets::dock_media_controls_sub_hit` for direct `⏮ / ⏯ / ⏭` Dock Media transport).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_dock_left_click_with_subhit<F>(
    frame: &LayoutFrame,
    layout: &DockComputedLayout,
    window_origin_px: (i32, i32),
    dpi_scale: f32,
    x_dip: f32,
    y_dip: f32,
    shift_down: bool,
    mut widget_transport_hit: F,
) -> Option<UiAction>
where
    F: FnMut(RectF, &str, &str, f32, f32) -> Option<&'static str>,
{
    let node = frame.hit_test(x_dip, y_dip)?;
    if (NODE_DOCK_WIDGET_BASE..NODE_FOLDER_STACK_BASE).contains(&node.id.0) {
        if let Some(w) = layout.widget_by_node_id(node.id) {
            if let Some(cmd) = widget_transport_hit(w.bounds, &w.kind, &w.variant, x_dip, y_dip) {
                return Some(UiAction::DockWidgetTransport {
                    widget_id: w.widget_id.clone(),
                    command: cmd.to_string(),
                });
            }
        }
    }
    let anchor = AnchorRectPx::from_local_dip(window_origin_px, node.bounds, dpi_scale);
    map_dock_node_action(node.id, layout, shift_down, Some((x_dip, anchor)))
}

fn map_dock_node_action(
    node_id: NodeId,
    layout: &DockComputedLayout,
    shift_down: bool,
    pointer: Option<(f32, AnchorRectPx)>,
) -> Option<UiAction> {
    match node_id.0 {
        100 | 101 => Some(UiAction::ToggleStartLauncher),
        id if id == NODE_DOCK_TRAY_CHEVRON.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::SystemTray,
            anchor: pointer.map(|(_, a)| a),
        }),
        id if id == NODE_DOCK_CLOCK.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::CalendarAgenda,
            anchor: pointer.map(|(_, a)| a),
        }),
        id if (1_000..NODE_DOCK_WIDGET_BASE).contains(&id) => {
            let group_key = layout.app_by_node_id(node_id)?.group_key.clone();
            Some(if shift_down {
                UiAction::LaunchNewInstance { group_key }
            } else {
                UiAction::ActivateAppGroup { group_key }
            })
        }
        id if (NODE_DOCK_WIDGET_BASE..NODE_FOLDER_STACK_BASE).contains(&id) => {
            let w = layout.widget_by_node_id(node_id)?;
            Some(match pointer {
                Some((x_dip, anchor)) => UiAction::InvokeDockWidgetAt {
                    widget_id: w.widget_id.clone(),
                    kind: w.kind.clone(),
                    rel_x: ((x_dip - w.bounds.x) / w.bounds.w.max(1.0)).clamp(0.0, 1.0),
                    anchor,
                },
                None => UiAction::InvokeDockWidget {
                    widget_id: w.widget_id.clone(),
                    kind: w.kind.clone(),
                    anchor: AnchorRectPx::default(),
                },
            })
        }
        id if (NODE_FOLDER_STACK_BASE..3_000).contains(&id) => {
            let f = layout.folder_by_node_id(node_id)?;
            Some(UiAction::OpenFolderStack {
                folder_path: f.path.clone(),
                anchor: pointer.map_or_else(AnchorRectPx::default, |(_, a)| a),
            })
        }
        id if (3_000..3_100).contains(&id) => {
            let hdr = layout.tidy_by_node_id(node_id)?;
            Some(UiAction::ToggleTidyCategory {
                category_id: tidy_category_id(hdr.category).to_string(),
            })
        }
        _ => None,
    }
}

/// Dispatches a Dock double-click at logical `(x_dip, y_dip)`.
/// Empty Dock surface double-click emits [`UiAction::EmptyDockDoubleClick`].
pub fn dispatch_dock_double_click(
    frame: &LayoutFrame,
    layout: &DockComputedLayout,
    x_dip: f32,
    y_dip: f32,
) -> Option<UiAction> {
    if frame.hit_test(x_dip, y_dip).is_none() && layout.is_on_shell(x_dip, y_dip) {
        Some(UiAction::EmptyDockDoubleClick)
    } else {
        None
    }
}

/// Dispatches a Dock middle-click at logical `(x_dip, y_dip)`.
/// - App icon middle-click -> [`UiAction::AppMiddleClick`]
/// - Empty Dock surface middle-click -> [`UiAction::EmptyDockMiddleClick`]
pub fn dispatch_dock_middle_click(
    frame: &LayoutFrame,
    layout: &DockComputedLayout,
    x_dip: f32,
    y_dip: f32,
) -> Option<UiAction> {
    if let Some(node) = frame.hit_test(x_dip, y_dip) {
        if (1_000..NODE_DOCK_WIDGET_BASE).contains(&node.id.0) {
            let slot = layout.app_by_node_id(node.id)?;
            return Some(UiAction::AppMiddleClick {
                group_key: slot.group_key.clone(),
            });
        }
        return None;
    }
    if layout.is_on_shell(x_dip, y_dip) {
        Some(UiAction::EmptyDockMiddleClick)
    } else {
        None
    }
}

/// Dispatches a Dock right-click (app menu, widget menu, folder stack, or empty-dock quick menu).
pub fn dispatch_dock_right_click(
    frame: &LayoutFrame,
    layout: &DockComputedLayout,
    window_origin_px: (i32, i32),
    dpi_scale: f32,
    x_dip: f32,
    y_dip: f32,
) -> Option<UiAction> {
    if let Some(node) = frame.hit_test(x_dip, y_dip) {
        let anchor = AnchorRectPx::from_local_dip(window_origin_px, node.bounds, dpi_scale);
        if (1_000..NODE_DOCK_WIDGET_BASE).contains(&node.id.0) {
            let slot = layout.app_by_node_id(node.id)?;
            return Some(UiAction::OpenAppContextMenu {
                group_key: slot.group_key.clone(),
                anchor,
            });
        }
        if (NODE_DOCK_WIDGET_BASE..NODE_FOLDER_STACK_BASE).contains(&node.id.0) {
            let w = layout.widget_by_node_id(node.id)?;
            return Some(UiAction::OpenDockWidgetMenu {
                widget_id: w.widget_id.clone(),
                kind: w.kind.clone(),
                current_variant: w.variant.clone(),
                current_zone: w.zone.as_str().to_string(),
                anchor,
            });
        }
        if (NODE_FOLDER_STACK_BASE..3_000).contains(&node.id.0) {
            let f = layout.folder_by_node_id(node.id)?;
            return Some(UiAction::OpenFolderStack {
                folder_path: f.path.clone(),
                anchor,
            });
        }
        return None;
    }
    if layout.is_on_shell(x_dip, y_dip) {
        let local_anchor = if layout.edge.is_vertical() {
            RectF::new(layout.shell_rect.x, y_dip - 1.0, layout.shell_rect.w, 2.0)
        } else {
            RectF::new(x_dip - 1.0, layout.shell_rect.y, 2.0, layout.shell_rect.h)
        };
        let anchor = AnchorRectPx::from_local_dip(window_origin_px, local_anchor, dpi_scale);
        Some(UiAction::OpenDockQuickMenu { anchor })
    } else {
        None
    }
}

/// Dispatches a Dock mouse wheel event (`delta` in Win32 wheel units, e.g. `±120`).
/// - Over a registered 4-zone Dock widget slot -> [`UiAction::WidgetWheel`]
/// - Over empty Dock surface -> [`UiAction::EmptyDockWheel`]
pub fn dispatch_dock_wheel(
    frame: &LayoutFrame,
    layout: &DockComputedLayout,
    x_dip: f32,
    y_dip: f32,
    delta: i32,
) -> Option<UiAction> {
    if delta == 0 {
        return None;
    }
    if let Some(widget) = layout.widget_at(x_dip, y_dip) {
        return Some(UiAction::WidgetWheel {
            widget_id: widget.widget_id.clone(),
            delta,
        });
    }
    if frame.hit_test(x_dip, y_dip).is_none() && layout.is_on_shell(x_dip, y_dip) {
        Some(UiAction::EmptyDockWheel { delta })
    } else {
        None
    }
}

fn tidy_category_id(cat: TidyCategory) -> &'static str {
    match cat {
        TidyCategory::Dev => "dev",
        TidyCategory::Web => "web",
        TidyCategory::Comm => "comm",
        TidyCategory::Media => "media",
        TidyCategory::App => "app",
    }
}

/// Convenience helper for mapping a Dock [`NodeId`] directly when only the node ID is known
/// (e.g., Windows UI Automation `Invoke` commands).
pub fn dock_node_id_to_action(
    node_id: NodeId,
    layout: &DockComputedLayout,
    shift_down: bool,
) -> Option<UiAction> {
    map_dock_node_action(node_id, layout, shift_down, None)
}

impl DockState {
    /// Arms a `220 ms` hover-dwell timer whenever hovering a running Dock application icon.
    pub fn update_hover_hub(&mut self, lay: &DockComputedLayout, vm: &ShellViewModel, now: u64) {
        let running = self
            .hovered_node
            .and_then(|nid| lay.app_by_node_id(nid))
            .and_then(|s| {
                vm.dock_apps
                    .get(s.app_index)
                    .filter(|a| a.is_running())
                    .map(|_| (s.group_key.as_str(), s.base_rect))
            });
        match running {
            Some((gk, rect)) => {
                if self.hovered_app_group.as_deref() != Some(gk) {
                    self.hovered_app_group = Some(gk.into());
                    let already = self.hover_hub_emitted_group.as_deref() == Some(gk);
                    self.hover_hub_due_ms =
                        (!already).then(|| now.saturating_add(DOCK_HOVER_HUB_DELAY_MS));
                }
                self.hovered_app_rect = Some(rect);
            }
            None => self.clear_hover_hub(),
        }
    }

    pub fn clear_hover_hub(&mut self) {
        (self.hovered_app_group, self.hovered_app_rect) = (None, None);
        (self.hover_hub_due_ms, self.hover_hub_emitted_group) = (None, None);
    }

    pub fn next_hover_hub_wait_ms(&self, now_ms: u64) -> Option<u32> {
        Some(
            self.hover_hub_due_ms?
                .saturating_sub(now_ms)
                .min(u64::from(u32::MAX)) as u32,
        )
    }

    pub fn poll_hover_hub(
        &mut self,
        now: u64,
        origin_px: (i32, i32),
        dpi: f32,
    ) -> Option<UiAction> {
        if now < self.hover_hub_due_ms? {
            return None;
        }
        let (group_key, rect) = (self.hovered_app_group.clone()?, self.hovered_app_rect?);
        self.hover_hub_due_ms = None;
        self.hover_hub_emitted_group = Some(group_key.clone());
        let anchor = AnchorRectPx::from_local_dip(origin_px, rect, dpi);
        Some(UiAction::OpenWindowHub {
            group_key,
            anchor: Some(anchor),
        })
    }

    pub fn begin_app_drag(&mut self, from_index: usize, pointer_dip: (f32, f32)) {
        self.clear_hover_hub();
        self.drag = DockDragState::ReorderingApp {
            from_index,
            target_index: from_index,
            pointer_dip,
        };
    }

    pub fn update_drag(&mut self, ptr: (f32, f32), slots: &[DockAppSlot], vert: bool) {
        if let DockDragState::ReorderingApp {
            target_index,
            pointer_dip,
            ..
        } = &mut self.drag
        {
            *pointer_dip = ptr;
            let dist = |s: &DockAppSlot| {
                if vert {
                    (s.base_rect.center_y() - ptr.1).abs()
                } else {
                    (s.base_rect.center_x() - ptr.0).abs()
                }
            };
            if let Some(best) = slots.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))) {
                *target_index = best.app_index;
            }
        }
    }

    pub fn update_drag_layout(&mut self, ptr: (f32, f32), lay: &DockComputedLayout) {
        match self.drag {
            DockDragState::ReorderingApp { .. } => {
                self.update_drag(ptr, &lay.app_slots, lay.edge.is_vertical());
            }
            DockDragState::ReorderingWidget { .. } => {
                let _ = self.update_widget_drag(ptr, lay);
            }
            _ => {}
        }
    }

    pub fn finish_drag(&mut self) -> Option<UiAction> {
        match std::mem::replace(&mut self.drag, DockDragState::Idle) {
            DockDragState::ReorderingApp {
                from_index,
                target_index,
                ..
            } if from_index != target_index => Some(UiAction::ReorderDockApp {
                from_index,
                to_index: target_index,
            }),
            DockDragState::ReorderingWidget {
                widget_id,
                target_zone,
                target_order,
                activated: true,
                ..
            } => Some(UiAction::ReorderDockWidget {
                widget_id,
                target_zone: target_zone.as_str().to_string(),
                target_order,
            }),
            DockDragState::DroppingExternalFiles {
                insert_index,
                paths,
            } if !paths.is_empty() => Some(UiAction::DropPinPaths {
                insert_index,
                paths,
            }),
            _ => None,
        }
    }

    pub fn stage_external_drop(&mut self, paths: Vec<String>, insert_index: usize) {
        if !paths.is_empty() {
            self.drag = DockDragState::DroppingExternalFiles {
                insert_index,
                paths,
            };
        }
    }
}

impl DockComputedLayout {
    pub fn is_on_shell(&self, x: f32, y: f32) -> bool {
        self.zone_rects.iter().any(|r| r.contains(x, y)) || self.shell_rect.contains(x, y)
    }
    pub fn app_by_node_id(&self, id: NodeId) -> Option<&DockAppSlot> {
        self.app_slots.iter().find(|s| s.node_id == id)
    }
    pub fn tidy_by_node_id(&self, id: NodeId) -> Option<&TidyHeaderSlot> {
        self.tidy_headers.iter().find(|h| h.node_id == id)
    }
    pub fn widget_by_node_id(&self, id: NodeId) -> Option<&DockWidgetHitSlot> {
        self.widget_slots.iter().find(|w| w.node_id == id)
    }
    pub fn folder_by_node_id(&self, id: NodeId) -> Option<&DockFolderSlot> {
        self.folder_slots.iter().find(|f| f.node_id == id)
    }
    pub fn widget_at(&self, x: f32, y: f32) -> Option<&DockWidgetHitSlot> {
        self.widget_slots
            .iter()
            .rev()
            .find(|w| w.bounds.contains(x, y))
    }
    pub fn push_widget_slot(&mut self, id: impl Into<String>, node_id: NodeId, bounds: RectF) {
        let wid = id.into();
        let slot_index = self.widget_slots.len();
        self.widget_slots.push(DockWidgetHitSlot {
            kind: wid.clone(),
            widget_id: wid,
            variant: "default".into(),
            zone: DockWidgetZone::AppsRight,
            slot_index,
            node_id,
            bounds,
        });
    }
}

pub(crate) fn resolve_visible_apps(
    vm: &ShellViewModel,
    st: &DockState,
) -> (Vec<usize>, Vec<(TidyCategory, usize)>) {
    if !vm.preferences.smart_tidy_enabled {
        return ((0..vm.dock_apps.len()).collect(), Vec::new());
    }
    const CATS: [TidyCategory; 5] = [
        TidyCategory::Dev,
        TidyCategory::Web,
        TidyCategory::Comm,
        TidyCategory::Media,
        TidyCategory::App,
    ];
    let mut vis = Vec::with_capacity(vm.dock_apps.len());
    let mut cats: [Vec<usize>; 5] = Default::default();
    for (idx, app) in vm.dock_apps.iter().enumerate() {
        if app.group.is_pinned {
            vis.push(idx);
        } else {
            let c = classify_tidy_category(&app.group.display_name);
            let ci = CATS.iter().position(|&x| x == c).unwrap_or(4);
            cats[ci].push(idx);
        }
    }
    let mut counts = Vec::new();
    for (ci, &cat) in CATS.iter().enumerate() {
        if !cats[ci].is_empty() {
            counts.push((cat, cats[ci].len()));
            if !st.collapsed_tidy.contains(&cat) {
                vis.extend_from_slice(&cats[ci]);
            }
        }
    }
    (vis, counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::{compute_dock_layout, DockState};
    use crate::snapshot::{DockAppView, DockFolderView, DockWidgetSlotView, ShellViewModel};
    use aurora_core::DockAppGroup;
    use aurora_render::{A11yNode, A11yRole, HitAction, LayoutNode};

    fn test_dock_setup() -> (LayoutFrame, DockComputedLayout) {
        let mut vm = ShellViewModel::default();
        vm.preferences.shell_architecture = "fluent-mica".into();
        vm.preferences.dock_bar_layout = "FullWidth".into();
        vm.dock_apps.push(DockAppView {
            group: DockAppGroup {
                group_key: "vscode".into(),
                display_name: "VS Code".into(),
                executable_path: r"C:\Apps\Code.exe".into(),
                is_pinned: true,
                pin_id: Some("pin-1".into()),
                has_active: true,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
                audio_pid: None,
                audio_volume: None,
                audio_muted: false,
                windows: Vec::new(),
            },
            icon_key: "vscode".into(),
            icon_look_override: None,
            unread: Default::default(),
            presence: None,
            has_jump_list: true,
        });
        vm.dock_widget_slots.push(DockWidgetSlotView {
            id: "volume".into(),
            kind: "volume-slider".into(),
            zone: "apps-right".into(),
            width_dip: 64.0,
            variant: "pill".into(),
        });
        vm.dock_folders.push(DockFolderView {
            path: r"C:\Users\Demo\Downloads".into(),
            label: "İndirilenler".into(),
        });
        let vp = RectF::new(0.0, 0.0, 1280.0, 80.0);
        let state = DockState::new();
        let layout = compute_dock_layout(vp, &vm, &state);

        let mut builder = LayoutFrame::builder(1, 1, vp, 1.0);
        for &z in &layout.zone_rects {
            builder.push_opaque_shell(z);
        }
        for slot in &layout.app_slots {
            builder.push_node(LayoutNode {
                id: slot.node_id,
                bounds: slot.visual_rect,
                clip: None,
                z_index: 3,
                interactive: true,
                focusable: true,
                focus_order: Some(10),
                action: HitAction::Invoke(slot.node_id.0),
                a11y: A11yNode::new(A11yRole::Button, "VS Code", 1),
                tooltip: None,
            });
        }
        for w in &layout.widget_slots {
            builder.push_node(LayoutNode {
                id: w.node_id,
                bounds: w.bounds,
                clip: None,
                z_index: 3,
                interactive: true,
                focusable: true,
                focus_order: Some(400),
                action: HitAction::Invoke(w.node_id.0),
                a11y: A11yNode::new(A11yRole::Button, w.kind.clone(), 1),
                tooltip: None,
            });
        }
        for f in &layout.folder_slots {
            builder.push_node(LayoutNode {
                id: f.node_id,
                bounds: f.rect,
                clip: None,
                z_index: 3,
                interactive: true,
                focusable: true,
                focus_order: Some(300),
                action: HitAction::Invoke(f.node_id.0),
                a11y: A11yNode::new(A11yRole::Button, f.label.clone(), 1),
                tooltip: None,
            });
        }
        builder.push_node(LayoutNode {
            id: NODE_DOCK_TRAY_CHEVRON,
            bounds: layout.tray_chevron_rect,
            clip: None,
            z_index: 2,
            interactive: true,
            focusable: true,
            focus_order: Some(900),
            action: HitAction::Invoke(NODE_DOCK_TRAY_CHEVRON.0),
            a11y: A11yNode::new(A11yRole::Button, "Sistem Tepsisi", 1),
            tooltip: None,
        });
        if !layout.status_tray_only && !layout.clock_rect.is_empty() {
            builder.push_node(LayoutNode {
                id: NODE_DOCK_CLOCK,
                bounds: layout.clock_rect,
                clip: None,
                z_index: 2,
                interactive: true,
                focusable: true,
                focus_order: Some(901),
                action: HitAction::Invoke(NODE_DOCK_CLOCK.0),
                a11y: A11yNode::new(A11yRole::Button, "Saat", 1),
                tooltip: None,
            });
        }
        (builder.build(), layout)
    }

    #[test]
    fn dock_mouse_actions_dispatch_all_empty_app_widget_and_folder_gestures() {
        let (frame, layout) = test_dock_setup();
        let empty_x = 340.0;
        let empty_y = layout.shell_rect.center_y();
        let app_cx = layout.app_slots[0].visual_rect.center_x();
        let app_cy = layout.app_slots[0].visual_rect.center_y();
        let w_cx = layout.widget_slots[0].bounds.center_x();
        let w_cy = layout.widget_slots[0].bounds.center_y();
        let f_cx = layout.folder_slots[0].rect.center_x();
        let f_cy = layout.folder_slots[0].rect.center_y();

        assert_eq!(
            dispatch_dock_double_click(&frame, &layout, empty_x, empty_y),
            Some(UiAction::EmptyDockDoubleClick)
        );
        assert_eq!(
            dispatch_dock_middle_click(&frame, &layout, empty_x, empty_y),
            Some(UiAction::EmptyDockMiddleClick)
        );
        assert_eq!(
            dispatch_dock_wheel(&frame, &layout, empty_x, empty_y, 120),
            Some(UiAction::EmptyDockWheel { delta: 120 })
        );
        let qm = dispatch_dock_right_click(&frame, &layout, (0, 1000), 1.5, empty_x, empty_y);
        assert!(matches!(qm, Some(UiAction::OpenDockQuickMenu { anchor }) if anchor.left > 400));

        assert_eq!(
            dispatch_dock_left_click(&frame, &layout, (0, 1000), 1.0, app_cx, app_cy, false),
            Some(UiAction::ActivateAppGroup {
                group_key: "vscode".into()
            })
        );
        assert_eq!(
            dispatch_dock_left_click(&frame, &layout, (0, 1000), 1.0, app_cx, app_cy, true),
            Some(UiAction::LaunchNewInstance {
                group_key: "vscode".into()
            })
        );
        assert_eq!(
            dispatch_dock_middle_click(&frame, &layout, app_cx, app_cy),
            Some(UiAction::AppMiddleClick {
                group_key: "vscode".into()
            })
        );
        assert!(matches!(
            dispatch_dock_right_click(&frame, &layout, (0, 1000), 1.0, app_cx, app_cy),
            Some(UiAction::OpenAppContextMenu { ref group_key, anchor })
                if group_key == "vscode" && anchor.top >= 1000
        ));
        assert_eq!(
            dispatch_dock_double_click(&frame, &layout, app_cx, app_cy),
            None
        );

        // 4-Zone Dock widget click (`rel_x`), right-click menu, & wheel
        let w_bounds = layout.widget_slots[0].bounds;
        let click_x = w_bounds.x + w_bounds.w * 0.75;
        assert!(matches!(
            dispatch_dock_left_click(&frame, &layout, (0, 1000), 1.0, click_x, w_cy, false),
            Some(UiAction::InvokeDockWidgetAt { ref widget_id, ref kind, rel_x, .. })
                if widget_id == "volume" && kind == "volume-slider" && (rel_x - 0.75).abs() < 0.02
        ));
        // Sub-control transport hit on Dock widget dispatches `DockWidgetTransport` directly
        // while body clicks fall through to `InvokeDockWidgetAt` (opening `WidgetDetail`).
        let transport_act = dispatch_dock_left_click_with_subhit(
            &frame,
            &layout,
            (0, 1000),
            1.0,
            click_x,
            w_cy,
            false,
            |_r, _k, _v, _x, _y| Some("play_pause"),
        );
        assert_eq!(
            transport_act,
            Some(UiAction::DockWidgetTransport {
                widget_id: "volume".into(),
                command: "play_pause".into(),
            })
        );

        assert!(matches!(
            dispatch_dock_right_click(&frame, &layout, (0, 1000), 1.0, w_cx, w_cy),
            Some(UiAction::OpenDockWidgetMenu {
                ref widget_id,
                ref kind,
                ref current_variant,
                ref current_zone,
                ..
            }) if widget_id == "volume"
                && kind == "volume-slider"
                && current_variant == "pill"
                && current_zone == "apps-right"
        ));
        assert_eq!(
            dispatch_dock_wheel(&frame, &layout, w_cx, w_cy, -120),
            Some(UiAction::WidgetWheel {
                widget_id: "volume".into(),
                delta: -120
            })
        );

        // Pinned Folder Stack left-click & right-click (opens FolderStack with safe Remove button)
        assert!(matches!(
            dispatch_dock_left_click(&frame, &layout, (0, 1000), 1.0, f_cx, f_cy, false),
            Some(UiAction::OpenFolderStack { ref folder_path, .. })
                if folder_path == r"C:\Users\Demo\Downloads"
        ));
        assert!(matches!(
            dispatch_dock_right_click(&frame, &layout, (0, 1000), 1.0, f_cx, f_cy),
            Some(UiAction::OpenFolderStack { ref folder_path, .. })
                if folder_path == r"C:\Users\Demo\Downloads"
        ));

        // Distinct Tray Chevron -> SystemTray vs Clock -> CalendarAgenda (Item #4)
        let tc_x = layout.tray_chevron_rect.center_x();
        let tc_y = layout.tray_chevron_rect.center_y();
        let clk_x = layout.clock_rect.center_x();
        let clk_y = layout.clock_rect.center_y();
        assert!(matches!(
            dispatch_dock_left_click(&frame, &layout, (0, 1000), 1.0, tc_x, tc_y, false),
            Some(UiAction::OpenFlyout {
                target: FlyoutTarget::SystemTray,
                anchor: Some(_),
            })
        ));
        assert!(matches!(
            dispatch_dock_left_click(&frame, &layout, (0, 1000), 1.0, clk_x, clk_y, false),
            Some(UiAction::OpenFlyout {
                target: FlyoutTarget::CalendarAgenda,
                anchor: Some(_),
            })
        ));
    }
}
