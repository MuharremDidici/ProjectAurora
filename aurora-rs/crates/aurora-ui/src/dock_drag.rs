//! Dock hover-dwell WindowHub timer, app/widget/external-file drag state transitions,
//! and Smart Tidy visibility grouping helpers (`aurora-ui`).

use aurora_core::{classify_tidy_category, TidyCategory};
use aurora_render::{NodeId, RectF};

use crate::actions::UiAction;
use crate::anchor::AnchorRectPx;
use crate::dock::{DockDragState, DockState, APP_DRAG_THRESHOLD_DIP, DOCK_HOVER_HUB_DELAY_MS};
use crate::dock_layout::{
    DockAppSlot, DockComputedLayout, DockFolderSlot, DockWidgetHitSlot, DockWidgetZone,
    TidyHeaderSlot,
};
use crate::snapshot::ShellViewModel;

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
            origin_dip: pointer_dip,
            pointer_dip,
            activated: false,
        };
    }

    pub fn update_drag(&mut self, ptr: (f32, f32), slots: &[DockAppSlot], vert: bool) {
        if let DockDragState::ReorderingApp {
            target_index,
            origin_dip,
            pointer_dip,
            activated,
            ..
        } = &mut self.drag
        {
            *pointer_dip = ptr;
            let dx = ptr.0 - origin_dip.0;
            let dy = ptr.1 - origin_dip.1;
            if (dx * dx + dy * dy).sqrt() >= APP_DRAG_THRESHOLD_DIP {
                *activated = true;
            }
            if !*activated {
                return;
            }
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
                activated: true,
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
