//! Widgets state slice: canonical `WidgetRegistry` (66 Dock/Island + 23 Desktop),
//! interactive `DesktopCanvas`, todos, countdown, habits, AI quota providers, pomodoro, agenda,
//! scratchpad, clipboard preview, and `--bench-66-widgets` full activation helper.

use std::collections::{BTreeMap, HashMap};

use aurora_core::{
    AiProviderQuotaConfig, AiProviderQuotaSnapshot, ClipboardVaultEntry, CountdownConfig,
    DesktopWidgetInstance, DockWidgetConfig, TodoItem,
};
use aurora_design::BgraSurface;
use aurora_ui::AgendaEntryView;
use aurora_widgets::{
    resolve_zero_overlap, DesktopCanvas, HabitEntry, PomodoroState, WidgetDemand, WidgetRegistry,
};

/// State slice owning the Pure Native Widget Engine, Desktop Canvas, and productivity data.
pub struct WidgetsSlice {
    pub registry: WidgetRegistry,
    pub canvas: DesktopCanvas,
    pub dock_widgets: Vec<DockWidgetConfig>,
    pub active_bench_dock_ids: Option<Vec<String>>,
    pub todos: Vec<TodoItem>,
    pub countdown: CountdownConfig,
    pub ai_configs: Vec<AiProviderQuotaConfig>,
    pub ai_snapshots: Vec<AiProviderQuotaSnapshot>,
    pub clipboard_entries: Vec<ClipboardVaultEntry>,
    pub agenda_notes: HashMap<String, String>,
    pub scratchpad_text: String,
    pub pomodoro: PomodoroState,
    pub habits: Vec<HabitEntry>,
    pub focus_completed_mins: u32,
    pub focus_goal_mins: u32,
    pub calendar_month_offset: i32,
    pub widget_photos: HashMap<String, BgraSurface>,
}

impl WidgetsSlice {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        desktop_widgets: Vec<DesktopWidgetInstance>,
        dock_widgets: Vec<DockWidgetConfig>,
        todos: Vec<TodoItem>,
        countdown: CountdownConfig,
        ai_configs: Vec<AiProviderQuotaConfig>,
        clipboard_entries: Vec<ClipboardVaultEntry>,
        agenda_notes: HashMap<String, String>,
        scratchpad_text: String,
    ) -> Self {
        Self::new_with_viewport(
            desktop_widgets,
            dock_widgets,
            todos,
            countdown,
            ai_configs,
            clipboard_entries,
            agenda_notes,
            scratchpad_text,
            1440.0,
            900.0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_viewport(
        desktop_widgets: Vec<DesktopWidgetInstance>,
        dock_widgets: Vec<DockWidgetConfig>,
        todos: Vec<TodoItem>,
        countdown: CountdownConfig,
        ai_configs: Vec<AiProviderQuotaConfig>,
        clipboard_entries: Vec<ClipboardVaultEntry>,
        agenda_notes: HashMap<String, String>,
        scratchpad_text: String,
        viewport_w_dip: f32,
        viewport_h_dip: f32,
    ) -> Self {
        let registry = WidgetRegistry::new();
        let mut canvas = DesktopCanvas::new(viewport_w_dip, viewport_h_dip);
        canvas.widgets = desktop_widgets;
        for w in &mut canvas.widgets {
            w.normalize();
        }
        canvas.clamp_all();
        Self {
            registry,
            canvas,
            dock_widgets,
            active_bench_dock_ids: None,
            todos,
            countdown,
            ai_configs,
            ai_snapshots: Vec::new(),
            clipboard_entries,
            agenda_notes,
            scratchpad_text,
            pomodoro: PomodoroState {
                running: false,
                is_break: false,
                remaining_secs: 25 * 60,
                total_secs: 25 * 60,
                sessions_completed: 0,
            },
            habits: vec![
                HabitEntry {
                    id: "water".into(),
                    label_tr: "Su".into(),
                    label_en: "Water".into(),
                    count: 0,
                    goal: 8,
                    color_hex: "#38BDF8".into(),
                },
                HabitEntry {
                    id: "focus".into(),
                    label_tr: "Derin Odak".into(),
                    label_en: "Deep Focus".into(),
                    count: 0,
                    goal: 6,
                    color_hex: "#8B5CF6".into(),
                },
                HabitEntry {
                    id: "move".into(),
                    label_tr: "Hareket".into(),
                    label_en: "Move".into(),
                    count: 0,
                    goal: 6,
                    color_hex: "#22C55E".into(),
                },
            ],
            focus_completed_mins: 0,
            focus_goal_mins: 90,
            calendar_month_offset: 0,
            widget_photos: HashMap::new(),
        }
    }

    /// Returns currently enabled Dock/Island widget IDs (all 66 when `--bench-66-widgets` is active).
    pub fn enabled_dock_widget_ids(&self) -> Vec<&str> {
        if let Some(ref all) = self.active_bench_dock_ids {
            return all.iter().map(String::as_str).collect();
        }
        self.dock_widgets
            .iter()
            .filter(|w| w.enabled)
            .map(|w| w.kind.as_str())
            .collect()
    }

    /// Returns currently mounted Desktop widget kinds.
    pub fn active_desktop_kinds(&self) -> Vec<&str> {
        self.canvas
            .widgets
            .iter()
            .map(|w| w.kind.as_str())
            .collect()
    }

    /// Computes exact [`WidgetDemand`] bitmask for all active Dock & non-occluded Desktop widgets.
    pub fn compute_widget_demand(
        &self,
        widgets_enabled: bool,
        display_awake: bool,
    ) -> WidgetDemand {
        let dock_ids = self.enabled_dock_widget_ids();
        let desktop_kinds: Vec<&str> = if widgets_enabled {
            self.active_desktop_kinds()
        } else {
            Vec::new()
        };
        let occluded = !widgets_enabled || self.canvas.occluded;
        self.registry
            .compute_active_demand(&dock_ids, &desktop_kinds, occluded, display_awake)
    }

    /// Activates ALL 66 registered Dock/Island widgets and ALL 23 registered Desktop widgets
    /// simultaneously in a deterministic zero-overlap grid (`--bench-66-widgets` mode).
    pub fn enable_all_66_dock_and_23_desktop_widgets(
        &mut self,
        viewport_w_dip: f32,
        viewport_h_dip: f32,
    ) {
        let all_dock_ids: Vec<String> = self.registry.dock_widget_ids().to_vec();
        self.dock_widgets = all_dock_ids
            .iter()
            .enumerate()
            .map(|(i, id)| DockWidgetConfig {
                id: format!("bench-dw-{i}"),
                kind: id.clone(),
                enabled: true,
                slot: if i % 2 == 0 {
                    "left".into()
                } else {
                    "right".into()
                },
                zone: match i % 4 {
                    0 => "far-left".into(),
                    1 => "before-apps".into(),
                    2 => "after-apps".into(),
                    _ => "far-right".into(),
                },
                order: i as i32,
                variant: self
                    .registry
                    .dock_widget(id)
                    .map(|w| w.meta().default_variant.to_string())
                    .unwrap_or_else(|| "default".into()),
                size: "normal".into(),
                style_mode: "clean".into(),
                wheel_action: "default".into(),
            })
            .collect();
        self.active_bench_dock_ids = Some(all_dock_ids);

        self.canvas.set_viewport(viewport_w_dip, viewport_h_dip);
        let all_desktop_kinds: Vec<String> = self.registry.desktop_widget_kinds().to_vec();
        let cols = 5usize;
        let mut instances = Vec::with_capacity(all_desktop_kinds.len());
        for (idx, kind) in all_desktop_kinds.into_iter().enumerate() {
            let meta = self.registry.desktop_widget(&kind).map(|w| w.meta());
            let col = (idx % cols) as i32;
            let row = (idx / cols) as i32;
            let mut inst = DesktopWidgetInstance {
                id: format!("bench-desk-{idx}-{kind}"),
                kind,
                variant: meta
                    .map(|m| m.default_variant.to_string())
                    .unwrap_or_else(|| "default".into()),
                skin: meta
                    .map(|m| m.default_skin.as_str().to_string())
                    .unwrap_or_else(|| "clear-crystal".into()),
                size: "S".into(),
                x: 24 + col * 268,
                y: 24 + row * 156,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: Some("Aurora v9.0".into()),
                countdown_date: Some("2027-01-15".into()),
            };
            inst.normalize();
            instances.push(inst);
        }
        resolve_zero_overlap(
            &mut instances,
            viewport_w_dip.round() as i32,
            viewport_h_dip.round() as i32,
        );
        self.canvas.widgets = instances;
        self.canvas.clamp_all();
    }

    pub fn agenda_notes_btree(&self) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        for (date_key, raw) in &self.agenda_notes {
            let lines: Vec<String> = raw
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
            if !lines.is_empty() {
                out.insert(date_key.clone(), lines);
            }
        }
        out
    }

    pub fn add_agenda_note(&mut self, date_key: &str, text: &str) -> bool {
        let key = date_key.trim();
        let clean = text
            .replace(['\r', '\n'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if key.is_empty() || clean.is_empty() {
            return false;
        }
        let slot = self.agenda_notes.entry(key.to_string()).or_default();
        if slot.trim().is_empty() {
            *slot = clean;
        } else {
            slot.push('\n');
            slot.push_str(&clean);
        }
        true
    }

    pub fn delete_agenda_note(&mut self, date_key: &str, index: usize) -> bool {
        let key = date_key.trim();
        let Some(raw) = self.agenda_notes.get(key) else {
            return false;
        };
        let mut lines: Vec<String> = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        if index >= lines.len() {
            return false;
        }
        lines.remove(index);
        if lines.is_empty() {
            self.agenda_notes.remove(key);
        } else {
            self.agenda_notes.insert(key.to_string(), lines.join("\n"));
        }
        true
    }

    pub fn pomodoro_label(&self) -> String {
        let rem = self.pomodoro.remaining_secs;
        format!("{:02}:{:02}", rem / 60, rem % 60)
    }

    pub fn pomodoro_minutes(&self) -> u32 {
        (self.pomodoro.total_secs / 60).max(1)
    }

    pub fn countdown_days_left(&self, today: chrono::NaiveDate) -> i32 {
        chrono::NaiveDate::parse_from_str(self.countdown.target_date.trim(), "%Y-%m-%d")
            .map(|d| (d - today).num_days().clamp(-9999, 9999) as i32)
            .unwrap_or(0)
    }

    pub fn agenda_views(&self) -> Vec<AgendaEntryView> {
        let mut entries: Vec<AgendaEntryView> = Vec::new();
        for (date_iso, lines) in self.agenda_notes_btree() {
            for (idx, title) in lines.into_iter().enumerate() {
                entries.push(AgendaEntryView {
                    id: format!("ag-{date_iso}-{idx}"),
                    date_iso: date_iso.clone(),
                    time_hhmm: "09:00".into(),
                    title,
                    completed: false,
                });
            }
        }
        entries
    }

    pub fn tick_pomodoro_second(&mut self) -> bool {
        if !self.pomodoro.running {
            return false;
        }
        if self.pomodoro.remaining_secs > 0 {
            self.pomodoro.remaining_secs -= 1;
            if self.pomodoro.remaining_secs == 0 {
                self.pomodoro.running = false;
                if !self.pomodoro.is_break {
                    self.pomodoro.sessions_completed =
                        self.pomodoro.sessions_completed.saturating_add(1);
                    self.focus_completed_mins = self
                        .focus_completed_mins
                        .saturating_add(self.pomodoro.total_secs / 60);
                }
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::default_countdown;

    #[test]
    fn bench_66_widgets_activates_every_registered_dock_and_desktop_widget() {
        let mut slice = WidgetsSlice::new(
            Vec::new(),
            Vec::new(),
            Vec::new(),
            default_countdown(),
            Vec::new(),
            Vec::new(),
            HashMap::new(),
            String::new(),
        );
        slice.enable_all_66_dock_and_23_desktop_widgets(1920.0, 1080.0);
        assert_eq!(slice.registry.dock_widget_count(), 66);
        assert_eq!(slice.registry.desktop_widget_count(), 23);
        assert_eq!(slice.enabled_dock_widget_ids().len(), 66);
        assert_eq!(slice.canvas.widgets.len(), 23);
        let demand = slice.compute_widget_demand(true, true);
        assert!(demand.contains(WidgetDemand::DISPLAY_AWAKE));
        assert!(demand.contains(WidgetDemand::SYSTEM_METRICS));
        assert!(demand.contains(WidgetDemand::MEDIA));
    }
}
