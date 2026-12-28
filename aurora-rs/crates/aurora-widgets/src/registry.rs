//! Canonical widget registry, demand-union calculator, `ShrinkPriority` overflow solver,
//! and `WidgetCycleGroup` (timer / scroll-wheel / PageUp-PageDown shared Dock slot cycling).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::custom_sdk::{CustomWidgetManifest, CustomWidgetRuntime};
use crate::data::WidgetDataSnapshot;
use crate::desktop::all_desktop_widgets;
use crate::dock_catalog::all_dock_widgets;
use crate::traits::{
    DesktopWidget, DockWidget, DockWidgetMeta, ShrinkPriority, VisibilityCondition, WidgetCategory,
    WidgetDemand,
};

/// Result of deterministic Dock overflow allocation for a list of visible widgets.
#[derive(Debug, Clone, PartialEq)]
pub struct AllocatedChipSlot {
    pub widget_id: String,
    pub allocated_width_dip: f32,
    pub compact: bool,
    pub priority: ShrinkPriority,
}

/// Multiple Dock/Island widgets sharing a single slot via timer, scroll wheel, or PageUp/PageDown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetCycleGroup {
    pub id: String,
    pub member_ids: Vec<String>,
    pub active_index: usize,
    /// Optional automatic rotation cadence in seconds (`0` disables timer cycling).
    pub auto_cycle_secs: u32,
    #[serde(skip)]
    pub elapsed_secs: f32,
}

impl WidgetCycleGroup {
    pub fn new(id: impl Into<String>, member_ids: Vec<String>, auto_cycle_secs: u32) -> Self {
        Self {
            id: id.into(),
            member_ids,
            active_index: 0,
            auto_cycle_secs,
            elapsed_secs: 0.0,
        }
    }

    pub fn active_widget_id(&self) -> Option<&str> {
        if self.member_ids.is_empty() {
            return None;
        }
        let idx = self.active_index % self.member_ids.len();
        self.member_ids.get(idx).map(String::as_str)
    }

    /// Advances forward by 1 slot (`PageDown` or negative wheel step).
    pub fn cycle_next(&mut self) -> Option<&str> {
        self.cycle_by(1)
    }

    /// Steps backward by 1 slot (`PageUp` or positive wheel step).
    pub fn cycle_prev(&mut self) -> Option<&str> {
        self.cycle_by(-1)
    }

    /// Handles mouse-wheel rotation over a shared cycling slot.
    pub fn cycle_wheel(&mut self, delta_steps: i32) -> Option<&str> {
        if delta_steps == 0 {
            return self.active_widget_id();
        }
        self.cycle_by(if delta_steps > 0 { 1 } else { -1 })
    }

    /// Handles `PageUp` (`is_page_up = true`) / `PageDown` (`false`) keyboard cycling.
    pub fn handle_page_key(&mut self, is_page_up: bool) -> Option<&str> {
        if is_page_up {
            self.cycle_prev()
        } else {
            self.cycle_next()
        }
    }

    /// Steps the cycle index by `delta` (wrapping cleanly across member bounds).
    pub fn cycle_by(&mut self, delta: i32) -> Option<&str> {
        let len = self.member_ids.len();
        if len == 0 {
            return None;
        }
        let cur = (self.active_index % len) as isize;
        let step = delta as isize;
        let next = (cur + step).rem_euclid(len as isize) as usize;
        self.active_index = next;
        self.elapsed_secs = 0.0;
        self.member_ids.get(next).map(String::as_str)
    }

    /// Advances timer rotation when `auto_cycle_secs > 0`. Returns `true` if the active widget changed.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if self.auto_cycle_secs == 0 || self.member_ids.len() <= 1 || !dt_secs.is_finite() {
            return false;
        }
        self.elapsed_secs += dt_secs.max(0.0);
        let period = self.auto_cycle_secs as f32;
        if self.elapsed_secs >= period {
            let steps = (self.elapsed_secs / period).floor() as i32;
            self.elapsed_secs %= period;
            let prev = self.active_index;
            let _ = self.cycle_by(steps.max(1));
            return self.active_index != prev;
        }
        false
    }

    /// Resolves the first currently visible member starting from `active_index`.
    pub fn active_visible_widget_id<'a>(
        &'a self,
        registry: &WidgetRegistry,
        overrides: &HashMap<String, VisibilityCondition>,
        data: &WidgetDataSnapshot,
    ) -> Option<&'a str> {
        let len = self.member_ids.len();
        if len == 0 {
            return None;
        }
        for offset in 0..len {
            let idx = (self.active_index + offset) % len;
            let Some(id) = self.member_ids.get(idx) else {
                continue;
            };
            if let Some(widget) = registry.dock_widget(id) {
                let cond = overrides
                    .get(id)
                    .copied()
                    .unwrap_or_else(|| widget.meta().default_visibility);
                if widget.is_visible(&cond, data) {
                    return Some(id.as_str());
                }
            }
        }
        None
    }
}

/// Central pure-safe-Rust registry holding all 66 Dock/Island widgets, all 23 Desktop
/// widgets, and any validated sandboxed Custom SDK widgets.
pub struct WidgetRegistry {
    dock_order: Vec<String>,
    dock_map: HashMap<String, Box<dyn DockWidget>>,
    desktop_order: Vec<String>,
    desktop_map: HashMap<String, Box<dyn DesktopWidget>>,
}

impl Default for WidgetRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetRegistry {
    /// Builds the complete canonical registry with all built-in Dock/Island and Desktop widgets.
    pub fn new() -> Self {
        let mut reg = Self {
            dock_order: Vec::with_capacity(72),
            dock_map: HashMap::with_capacity(72),
            desktop_order: Vec::with_capacity(24),
            desktop_map: HashMap::with_capacity(24),
        };
        for w in all_dock_widgets() {
            reg.register_dock_widget(w);
        }
        for w in all_desktop_widgets() {
            reg.register_desktop_widget(w);
        }
        reg
    }

    pub fn register_dock_widget(&mut self, widget: Box<dyn DockWidget>) {
        let id = widget.meta().id.to_string();
        if !self.dock_map.contains_key(&id) {
            self.dock_order.push(id.clone());
        }
        self.dock_map.insert(id, widget);
    }

    pub fn register_desktop_widget(&mut self, widget: Box<dyn DesktopWidget>) {
        let kind = widget.meta().kind.to_string();
        if !self.desktop_map.contains_key(&kind) {
            self.desktop_order.push(kind.clone());
        }
        self.desktop_map.insert(kind, widget);
    }

    /// Registers a validated declarative Custom SDK widget into the Dock registry.
    pub fn register_custom_widget(&mut self, manifest: CustomWidgetManifest) -> String {
        let id = manifest.id.clone();
        let runtime = CustomWidgetRuntime::new(manifest);
        if !self.dock_map.contains_key(&id) {
            self.dock_order.push(id.clone());
        }
        self.dock_map.insert(id.clone(), Box::new(runtime));
        id
    }

    pub fn dock_widget_count(&self) -> usize {
        self.dock_map.len()
    }

    pub fn desktop_widget_count(&self) -> usize {
        self.desktop_map.len()
    }

    pub fn dock_widget(&self, id: &str) -> Option<&dyn DockWidget> {
        self.dock_map.get(id).map(Box::as_ref)
    }

    pub fn desktop_widget(&self, kind: &str) -> Option<&dyn DesktopWidget> {
        self.desktop_map.get(kind).map(Box::as_ref)
    }

    pub fn dock_widget_ids(&self) -> &[String] {
        &self.dock_order
    }

    pub fn desktop_widget_kinds(&self) -> &[String] {
        &self.desktop_order
    }

    pub fn dock_widgets_in_category(&self, category: WidgetCategory) -> Vec<&dyn DockWidget> {
        self.dock_order
            .iter()
            .filter_map(|id| self.dock_map.get(id).map(Box::as_ref))
            .filter(|w| w.meta().category == category)
            .collect()
    }

    pub fn dock_metadata_catalog(&self) -> Vec<DockWidgetMeta> {
        self.dock_order
            .iter()
            .filter_map(|id| self.dock_map.get(id).map(|w| w.meta()))
            .collect()
    }

    /// Computes the exact union of [`WidgetDemand`] bitflags required by active Dock widgets
    /// and active non-occluded Desktop widgets, gated by `display_awake`.
    pub fn compute_active_demand(
        &self,
        active_dock_ids: &[&str],
        active_desktop_kinds: &[&str],
        desktop_occluded: bool,
        display_awake: bool,
    ) -> WidgetDemand {
        let mut demand = WidgetDemand::NONE;
        for id in active_dock_ids {
            if let Some(w) = self.dock_widget(id) {
                demand |= w.demand();
            }
        }
        if !desktop_occluded {
            for kind in active_desktop_kinds {
                if let Some(w) = self.desktop_widget(kind) {
                    demand |= w.demand();
                }
            }
        }
        if display_awake {
            demand |= WidgetDemand::DISPLAY_AWAKE;
            demand
        } else {
            demand.difference(WidgetDemand::DISPLAY_AWAKE)
        }
    }

    /// Filters a list of candidate Dock widgets by their active [`VisibilityCondition`].
    pub fn filter_visible_dock_widgets<'a>(
        &self,
        candidates: &'a [(&'a str, VisibilityCondition)],
        data: &WidgetDataSnapshot,
    ) -> Vec<&'a str> {
        candidates
            .iter()
            .filter_map(|(id, cond)| {
                let w = self.dock_widget(id)?;
                if w.is_visible(cond, data) {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Solves deterministic Dock strip width allocation respecting [`ShrinkPriority`]:
    /// 1. Starts all visible widgets at `preferred_width_dip`.
    /// 2. If total exceeds `max_width_dip`, compresses `First` -> `Medium` -> `High` to
    ///    `min_width_dip` (`compact = true`).
    /// 3. If still overflowing, drops lowest-priority overflow items (`First`, then `Medium`,
    ///    then `High`) while **NEVER** collapsing or dropping `ShrinkPriority::Never` items.
    pub fn allocate_dock_strip(
        &self,
        visible_ids: &[&str],
        max_width_dip: f32,
        gap_dip: f32,
    ) -> Vec<AllocatedChipSlot> {
        let mut slots: Vec<(AllocatedChipSlot, f32)> = visible_ids
            .iter()
            .filter_map(|id| {
                let m = self.dock_widget(id)?.meta();
                Some((
                    AllocatedChipSlot {
                        widget_id: m.id.to_string(),
                        allocated_width_dip: m.preferred_width_dip,
                        compact: false,
                        priority: m.shrink_priority,
                    },
                    m.min_width_dip,
                ))
            })
            .collect();

        let total_w = |items: &[(AllocatedChipSlot, f32)]| -> f32 {
            if items.is_empty() {
                return 0.0;
            }
            let sum: f32 = items.iter().map(|(s, _)| s.allocated_width_dip).sum();
            sum + gap_dip * (items.len().saturating_sub(1) as f32)
        };

        // Pass 1: compact widgets from lowest priority upward.
        for tier in [
            ShrinkPriority::First,
            ShrinkPriority::Medium,
            ShrinkPriority::High,
        ] {
            if total_w(&slots) <= max_width_dip {
                break;
            }
            for idx in 0..slots.len() {
                if slots[idx].0.priority == tier && !slots[idx].0.compact {
                    let min_w = slots[idx].1;
                    slots[idx].0.allocated_width_dip = min_w;
                    slots[idx].0.compact = true;
                    if total_w(&slots) <= max_width_dip {
                        break;
                    }
                }
            }
        }

        // Pass 2: shed collapsible widgets from lowest priority upward, never dropping `Never`.
        for tier in [
            ShrinkPriority::First,
            ShrinkPriority::Medium,
            ShrinkPriority::High,
        ] {
            while total_w(&slots) > max_width_dip {
                if let Some(pos) = slots.iter().rposition(|(s, _)| s.priority == tier) {
                    slots.remove(pos);
                } else {
                    break;
                }
            }
        }

        slots.into_iter().map(|(s, _)| s).collect()
    }
}
