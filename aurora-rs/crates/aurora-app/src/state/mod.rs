//! Typed, revision-tracked in-memory `AppState` projecting directly to `aurora_ui::ShellViewModel`
//! and `aurora_widgets::WidgetDataSnapshot` with ZERO JSON IPC serialization!

pub mod badge_matching;
pub mod badges;
pub mod dock_projection;
pub mod grouping;
pub mod live_widget_data;
pub mod media_audio;
pub mod notifications;
pub mod shell;
pub mod telemetry;
pub mod widgets;

use std::collections::HashMap;
use std::time::Instant;

use aurora_core::{CurrencyRates, DockAppGroup, ShellRuntimePreferences};
use aurora_storage::{
    AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, ShellPreferencesStore, WidgetsLayoutStore,
};
use aurora_ui::{DockAppView, ShellViewModel, TrayItemView};
use aurora_widgets::WidgetDataSnapshot;
use aurora_win32::DataDemand;
use chrono::{Datelike, Local};

use self::badges::{compute_dock_group_badges_with_hold, compute_dock_group_presences};
use self::dock_projection::turkish_month_short;
use self::grouping::{build_dock_groups_ordered, update_stable_orders};
use self::media_audio::MediaAudioSlice;
use self::notifications::NotificationsSlice;
use self::shell::ShellSlice;
use self::telemetry::TelemetrySlice;
use self::widgets::WidgetsSlice;

/// Root in-memory state composed of 6 cohesive slices with per-surface monotonic revisions.
pub struct AppState {
    pub shell: ShellSlice,
    pub media_audio: MediaAudioSlice,
    pub telemetry: TelemetrySlice,
    pub widgets: WidgetsSlice,
    pub notifications: NotificationsSlice,
    pub dock_revision: u64,
    pub crown_revision: u64,
    pub widgets_revision: u64,
    pub flyout_revision: u64,
    pub reduced_motion: bool,
    pub crown_expanded: bool,
    pub flyout_open: bool,
    pub omni_open: bool,
}

impl AppState {
    /// Hydrates `AppState` directly from the canonical storage layer (`aurora-storage`).
    pub fn load_from_stores(
        prefs_store: &ShellPreferencesStore,
        aurora_db: &AuroraDb,
        clip_db: &ClipboardVaultDb,
        aux_store: &AuxiliaryStateStore,
        widgets_store: &WidgetsLayoutStore,
        safe_mode: bool,
    ) -> Self {
        let prefs = prefs_store.load();
        let user_prefs = aurora_db.load_user_preferences();
        let aux = aux_store.load();
        let wdoc = widgets_store.load();
        let pinned = aurora_db.load_pinned_shortcuts();
        let clips = clip_db.list("all", "", 24);
        let history = aurora_db.load_notification_history("", "", 40);

        let focus_mode = user_prefs.focus_mode_enabled;
        let reduced_motion = user_prefs.reduced_motion;
        let mut shell = ShellSlice::new(
            user_prefs,
            prefs,
            pinned,
            aux.drop_shelf_paths,
            aux.search_frecency,
        );
        shell.diag_safe_mode = safe_mode;
        shell.diag_db_recovery = aurora_db.entered_recovery || clip_db.entered_recovery;

        let (vp_w, vp_h) = crate::commands::studio_desktop_widgets::active_desktop_viewport_dip(
            &shell.prefs.widgets_monitor_id,
        );
        let mut widgets = WidgetsSlice::new_with_viewport(
            wdoc.widgets,
            wdoc.dock_widgets,
            wdoc.todos,
            wdoc.countdown,
            wdoc.ai_configs,
            clips,
            aux.agenda_notes,
            aux.scratchpad_text,
            vp_w as f32,
            vp_h as f32,
        );
        widgets.canvas.set_locked(shell.prefs.widgets_locked);
        widgets.canvas.snap_enabled = shell.prefs.widgets_snap_grid;
        widgets
            .canvas
            .set_sync_theme_to_widgets(shell.prefs.sync_theme_to_widgets);
        if let Some(enabled_ids) = shell.prefs.effective_enabled_dock_widget_ids() {
            for dw in &mut widgets.dock_widgets {
                dw.enabled = enabled_ids
                    .iter()
                    .any(|id| id.eq_ignore_ascii_case(&dw.kind));
            }
        }

        Self {
            shell,
            media_audio: MediaAudioSlice::new(focus_mode),
            telemetry: TelemetrySlice::new(),
            widgets,
            notifications: NotificationsSlice::new(history),
            dock_revision: 1,
            crown_revision: 1,
            widgets_revision: 1,
            flyout_revision: 1,
            reduced_motion,
            crown_expanded: false,
            flyout_open: false,
            omni_open: false,
        }
    }

    /// Creates a clean in-memory state for smoke tests, benchmarks, and unit tests.
    pub fn in_memory_default(prefs: ShellRuntimePreferences) -> Self {
        let shell = ShellSlice::new(
            Default::default(),
            prefs,
            aurora_storage::default_pinned_shortcuts(),
            Vec::new(),
            HashMap::new(),
        );
        let mut widgets = WidgetsSlice::new(
            Vec::new(),
            aurora_core::default_dock_widgets(),
            Vec::new(),
            aurora_core::default_countdown(),
            aurora_core::default_ai_quota_configs(),
            Vec::new(),
            HashMap::new(),
            String::new(),
        );
        widgets
            .canvas
            .set_sync_theme_to_widgets(shell.prefs.sync_theme_to_widgets);
        Self {
            shell,
            media_audio: MediaAudioSlice::new(false),
            telemetry: TelemetrySlice::new(),
            widgets,
            notifications: NotificationsSlice::new(Vec::new()),
            dock_revision: 1,
            crown_revision: 1,
            widgets_revision: 1,
            flyout_revision: 1,
            reduced_motion: false,
            crown_expanded: false,
            flyout_open: false,
            omni_open: false,
        }
    }

    pub fn bump_dock(&mut self) {
        self.dock_revision = self.dock_revision.wrapping_add(1).max(1);
    }

    pub fn bump_crown(&mut self) {
        self.crown_revision = self.crown_revision.wrapping_add(1).max(1);
    }

    pub fn bump_widgets(&mut self) {
        self.widgets_revision = self.widgets_revision.wrapping_add(1).max(1);
    }

    pub fn bump_flyout(&mut self) {
        self.flyout_revision = self.flyout_revision.wrapping_add(1).max(1);
    }

    pub fn bump_all(&mut self) {
        self.bump_dock();
        self.bump_crown();
        self.bump_widgets();
        self.bump_flyout();
    }

    pub fn eco_mode_active(&self) -> bool {
        self.shell.prefs.eco_mode_auto_on_low_battery
            && self.telemetry.metrics.battery_present
            && !self.telemetry.metrics.is_charging
            && self.telemetry.metrics.battery_percent <= 20
    }

    /// Rebuilds stable Dock groups from current open windows and pinned shortcuts.
    pub fn rebuild_dock_groups(&mut self) {
        update_stable_orders(
            &self.shell.open_windows,
            &self.shell.pinned_shortcuts,
            &mut self.shell.running_group_order,
            &mut self.shell.window_seen_order,
        );
        let mut groups = build_dock_groups_ordered(
            &self.shell.pinned_shortcuts,
            &self.shell.open_windows,
            None,
            &self.shell.running_group_order,
            &self.shell.window_seen_order,
        );
        self.attach_per_app_audio(&mut groups);
        self.shell.dock_groups = groups;
        let now_ms = self.notifications.monotonic_ms();
        self.notifications
            .reconcile_with_dock_groups(&self.shell.dock_groups, now_ms);
        self.bump_dock();
    }

    fn attach_per_app_audio(&self, groups: &mut [DockAppGroup]) {
        if !self.shell.prefs.dock_per_app_audio_enabled {
            return;
        }
        for g in groups {
            for sess in &self.media_audio.audio.app_sessions {
                let matches = g.windows.iter().any(|w| w.process_id == sess.process_id)
                    || g.group_key.eq_ignore_ascii_case(&sess.process_name);
                if matches {
                    g.audio_pid = Some(sess.process_id);
                    g.audio_volume = Some(sess.volume_percent);
                    g.audio_muted = sess.is_muted;
                    break;
                }
            }
        }
    }

    /// Computes the authoritative `aurora_win32::DataDemand` bitmask from active widgets,
    /// Dynamic Island state, notifications bridge, and display-awake status.
    pub fn compute_active_demand(&self, display_awake: bool) -> DataDemand {
        let w_demand = self
            .widgets
            .compute_widget_demand(self.shell.prefs.widgets_enabled, display_awake);
        let mut d = DataDemand::from_bits_truncate(w_demand.to_win32_demand_bits());
        if display_awake {
            d |= DataDemand::DISPLAY_AWAKE;
        } else {
            d.remove(DataDemand::DISPLAY_AWAKE);
        }

        if self.shell.prefs.system_notification_bridge_enabled {
            d |= DataDemand::NOTIFICATIONS;
        }
        if self.shell.prefs.island_privacy_guard || self.crown_expanded {
            d |= DataDemand::PRIVACY;
        }
        if self.crown_expanded || self.shell.prefs.effective_island_idle_mode() == "media-ambient" {
            d |= DataDemand::MEDIA;
        }
        if self.crown_expanded || self.flyout_open {
            d |= DataDemand::AUDIO | DataDemand::PRIVACY | DataDemand::NETWORK_SPEED;
        }
        if self.telemetry.metrics_tab_active {
            d |= DataDemand::SYSTEM_METRICS | DataDemand::TOP_PROCESSES | DataDemand::NETWORK_SPEED;
        }
        if self.shell.prefs.effective_island_idle_mode() == "system-pulse" {
            d |= DataDemand::SYSTEM_METRICS;
        }
        if self.telemetry.weather_net_enabled
            && self.shell.prefs.effective_island_idle_mode() == "glance-weather"
        {
            d |= DataDemand::WEATHER;
        }
        if !display_awake {
            d.remove(DataDemand::DISPLAY_AWAKE);
        }
        d
    }

    /// Projects directly to `aurora_ui::ShellViewModel` in memory (zero JSON serialization).
    pub fn project_shell_view_model(&self, monitor_id: &str) -> ShellViewModel {
        let now = Local::now();
        let groups = if self.shell.prefs.per_monitor_window_filter && !monitor_id.is_empty() {
            build_dock_groups_ordered(
                &self.shell.pinned_shortcuts,
                &self.shell.open_windows,
                Some(monitor_id),
                &self.shell.running_group_order,
                &self.shell.window_seen_order,
            )
        } else {
            self.shell.dock_groups.clone()
        };

        let badges = compute_dock_group_badges_with_hold(
            &groups,
            &self.notifications.wpn_badges,
            &self.notifications.live_toast_unread,
            &self.notifications.acknowledged_stale_badges,
            &self.notifications.title_badge_hold,
            self.notifications.monotonic_ms(),
            &self.shell.prefs.muted_notification_apps,
        );
        let presences = if self.shell.prefs.dock_presence_badges_enabled {
            compute_dock_group_presences(
                &groups,
                &self.notifications.wpn_presences,
                &self.media_audio.privacy,
            )
        } else {
            HashMap::new()
        };

        let dock_apps: Vec<DockAppView> = groups
            .into_iter()
            .map(|group| {
                let unread = badges.get(&group.group_key).copied().unwrap_or_default();
                let presence = presences.get(&group.group_key).copied();
                let icon_look_override = self
                    .shell
                    .icon_look_overrides
                    .get(&group.group_key)
                    .copied();
                let icon_key = group.group_key.clone();
                DockAppView {
                    group,
                    icon_key,
                    icon_look_override,
                    unread,
                    presence,
                    has_jump_list: true,
                }
            })
            .collect();

        let currency_rates = CurrencyRates {
            usd_try: self.telemetry.market.usd_try.max(1.0),
            eur_try: self.telemetry.market.eur_try.max(1.0),
            gbp_try: (self.telemetry.market.eur_try * 1.17).max(1.0),
            ..CurrencyRates::default()
        };

        let widget_data = self.project_widget_data_snapshot();
        let dock_widget_slots =
            dock_projection::project_dock_widget_slots(&self.widgets, &widget_data);
        let dock_folders = dock_projection::project_dock_folders(&self.shell.prefs);
        let (qr_share_active, qr_share_url, qr_share_file_name, qr_share_matrix, qr_share_size) =
            self.shell.qr_share_vm_fields();
        let enabled_dock_widget_ids = self
            .widgets
            .enabled_dock_widget_ids()
            .into_iter()
            .map(str::to_string)
            .collect();

        let mut vm = ShellViewModel {
            revision: self
                .dock_revision
                .wrapping_add(self.crown_revision)
                .wrapping_add(self.flyout_revision),
            monitor_id: monitor_id.to_string(),
            clock_hhmm: now.format("%H:%M").to_string(),
            clock_hhmmss: now.format("%H:%M:%S").to_string(),
            date_short: format!("{} {}", now.day(), turkish_month_short(now.month())),
            preferences: self.shell.prefs.clone(),
            global_icon_look: self.shell.global_icon_look,
            dock_apps,
            dock_widgets: self.widgets.dock_widgets.clone(),
            dock_widget_slots,
            dock_folders,
            installed_apps: self.shell.installed_apps.clone(),
            omni_files: self.shell.omni_files.clone(),
            omni_commands: ShellViewModel::default_omni_commands(),
            omni_frecency: self.shell.frecency.clone(),
            currency_rates,
            media: self.media_audio.live_media_info(Instant::now()),
            audio: self.media_audio.audio.clone(),
            monitors_brightness: self.media_audio.monitors_brightness.clone(),
            bluetooth_devices: self.media_audio.bluetooth_devices.clone(),
            privacy: self.media_audio.privacy.clone(),
            metrics: self.telemetry.metrics.clone(),
            weather: self.telemetry.weather.clone(),
            quick_controls: self.media_audio.quick_controls_view(
                &self.telemetry.wifi,
                self.eco_mode_active(),
                self.shell.prefs.system_notification_bridge_enabled,
            ),
            active_bt_popin: self.media_audio.active_bt_popin.clone(),
            active_island_toast: self.notifications.active_island_toast.clone(),
            tray_apps: self.notifications.tray_apps.clone(),
            tray_items: self
                .notifications
                .tray_apps
                .iter()
                .cloned()
                .map(TrayItemView::from_background_app)
                .collect(),
            active_tray_menu: self.notifications.active_tray_menu.clone(),
            active_jump_list: self.notifications.active_jump_list.clone(),
            active_jump_list_group_key: self.notifications.active_jump_list_group_key.clone(),
            active_jump_list_loading: self.notifications.active_jump_list_loading,
            notifications: self.notifications.notification_history.clone(),
            muted_notification_apps: self.shell.prefs.muted_notification_apps.clone(),
            folder_stacks: self.shell.folder_stacks.clone(),
            agenda_entries: self.widgets.agenda_views(),
            drop_shelf_items: self.shell.drop_shelf_views(),
            active_qr_share: self.shell.qr_share.clone(),
            active_osd: self.media_audio.active_osd.clone(),
            reduced_motion: self.reduced_motion,
            clipboard_entries: self
                .widgets
                .clipboard_entries
                .iter()
                .take(24)
                .cloned()
                .collect(),
            agenda_notes: self.widgets.agenda_notes_btree(),
            todos: self.widgets.todos.clone(),
            scratchpad_text: self.widgets.scratchpad_text.clone(),
            countdown_title: self.widgets.countdown.title.clone(),
            countdown_days_left: self.widgets.countdown_days_left(now.date_naive()),
            pomodoro_label: self.widgets.pomodoro_label(),
            pomodoro_running: self.widgets.pomodoro.running,
            pomodoro_minutes: self.widgets.pomodoro_minutes(),
            qr_share_active,
            qr_share_url,
            qr_share_file_name,
            qr_share_matrix,
            qr_share_size,
            enabled_dock_widget_ids,
            ..ShellViewModel::default()
        };
        dock_projection::populate_extended_vm_fields(self, &mut vm);
        vm
    }

    /// Projects directly to `aurora_widgets::WidgetDataSnapshot` in memory (zero JSON serialization).
    pub fn project_widget_data_snapshot(&self) -> WidgetDataSnapshot {
        dock_projection::project_widget_data_snapshot(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_projects_directly_to_shell_view_model_and_widget_snapshot_with_demand_gating() {
        let mut st = AppState::in_memory_default(ShellRuntimePreferences::default());
        st.rebuild_dock_groups();
        let vm = st.project_shell_view_model("MON1");
        assert!(!vm.dock_apps.is_empty());
        assert_eq!(vm.monitor_id, "MON1");

        let ws = st.project_widget_data_snapshot();
        assert_eq!(ws.launcher_apps.len(), st.shell.pinned_shortcuts.len());

        // Display sleep clears DISPLAY_AWAKE across every demand slice
        let asleep = st.compute_active_demand(false);
        assert!(!asleep.is_display_awake());
        assert_eq!(asleep.effective(), DataDemand::NONE);

        let awake = st.compute_active_demand(true);
        assert!(awake.is_display_awake());
    }

    #[test]
    fn load_from_stores_applies_effective_enabled_dock_widget_ids_matching_hot_reload() {
        let dir =
            std::env::temp_dir().join(format!("aurora_state_load_dock_ids_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));

        let mut prefs = prefs_store.load();
        prefs.enabled_dock_widget_ids = Some(vec!["clock".into(), "weather".into()]);
        prefs_store.save(&prefs);

        // Save widgets_layout.json with `media` enabled, diverging from `prefs`
        let mut wdoc = widgets_store.load();
        for dw in &mut wdoc.dock_widgets {
            dw.enabled = matches!(dw.kind.as_str(), "media" | "clock");
        }
        widgets_store.save(&wdoc);

        let loaded = AppState::load_from_stores(
            &prefs_store,
            &aurora_db,
            &clip_db,
            &aux_store,
            &widgets_store,
            false,
        );
        let enabled: Vec<&str> = loaded.widgets.enabled_dock_widget_ids();
        assert!(enabled.contains(&"clock"));
        assert!(enabled.contains(&"weather"));
        assert!(
            !enabled.contains(&"media"),
            "load_from_stores must honor prefs.effective_enabled_dock_widget_ids()"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
