//! Projections for live 4-zone Dock Widgets (`ShellViewModel::dock_widget_slots`) and
//! Pinned Dock Folder Stacks (`ShellViewModel::dock_folders`) keeping `state/mod.rs` <= 500 LOC.

use std::time::Instant;

use aurora_core::ShellRuntimePreferences;
use aurora_ui::snapshot::{DockFolderView, DockWidgetSlotView, ShellViewModel};
use aurora_widgets::{
    canonical_dock_widget_kind, preferred_dock_widget_width_dip_variant, CalendarEventEntry,
    FocusRingsState, HydrationHabitState, LockLedsState, PowerModeKind, ScreenTimeSnapshot,
    WidgetDataSnapshot,
};
use aurora_win32::{friendly_folder_name, query_lock_key_states};
use chrono::{Datelike, Local, Timelike, Utc};

use crate::commands::widget_detail_cmds::system_uptime_secs;
use crate::workers::qr_zip::MEDIA_ARTWORK_ATLAS_KEY;

use super::live_widget_data::{
    compute_live_world_clocks, compute_solar_times_min, days_in_year,
    derive_next_meeting_from_agenda, english_weekday, live_short_hash, live_spectrum_bars,
    turkish_weekday,
};
use super::widgets::WidgetsSlice;
use super::AppState;

/// Projects all enabled Dock widgets from `WidgetsSlice` into ordered 4-zone
/// [`DockWidgetSlotView`] entries, honoring `zone` (`far-left`, `apps-left`/`before-apps`,
/// `apps-right`/`after-apps`, `far-right`), `order`, and each widget's `VisibilityCondition`.
pub fn project_dock_widget_slots(
    widgets: &WidgetsSlice,
    data: &WidgetDataSnapshot,
) -> Vec<DockWidgetSlotView> {
    let mut active: Vec<_> = widgets
        .dock_widgets
        .iter()
        .filter(|dw| dw.enabled)
        .filter(|dw| {
            let canon = canonical_dock_widget_kind(&dw.kind);
            widgets
                .registry
                .dock_widget(canon)
                .map(|w| w.is_visible(&w.meta().default_visibility, data))
                .unwrap_or(true)
        })
        .collect();

    active.sort_by(|a, b| {
        zone_sort_rank(a.effective_zone())
            .cmp(&zone_sort_rank(b.effective_zone()))
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.id.cmp(&b.id))
    });

    active
        .into_iter()
        .map(|dw| {
            let variant = if dw.variant.trim().is_empty() {
                "default".to_string()
            } else {
                dw.variant.clone()
            };
            let width_dip = preferred_dock_widget_width_dip_variant(&dw.kind, &variant, data);
            let zone = match dw.effective_zone() {
                "far-left" => "far-left",
                "before-apps" => "apps-left",
                "after-apps" => "apps-right",
                _ => "far-right",
            };
            DockWidgetSlotView {
                id: dw.id.clone(),
                kind: dw.kind.clone(),
                variant,
                zone: zone.to_string(),
                width_dip,
            }
        })
        .collect()
}

/// Projects `ShellRuntimePreferences::dock_folder_paths` into Dock Folder Stack icons.
pub fn project_dock_folders(prefs: &ShellRuntimePreferences) -> Vec<DockFolderView> {
    let Some(paths) = prefs.dock_folder_paths.as_deref() else {
        return Vec::new();
    };
    paths
        .iter()
        .map(|raw| raw.trim())
        .filter(|p| !p.is_empty())
        .take(8)
        .map(|p| DockFolderView {
            path: p.to_string(),
            label: friendly_folder_name(p),
        })
        .collect()
}

fn zone_sort_rank(zone: &str) -> u8 {
    match zone {
        "far-left" => 0,
        "before-apps" | "apps-left" => 1,
        "after-apps" | "apps-right" => 2,
        _ => 3,
    }
}

/// Populates Wave 10 `WidgetDetail`, live album art, storage, network, AI, keyboard, and
/// virtual-desktop fields onto [`ShellViewModel`] cleanly (keeping `state/mod.rs` <= 500 LOC).
pub fn populate_extended_vm_fields(state: &AppState, vm: &mut ShellViewModel) {
    vm.media_artwork_key = state
        .media_audio
        .media_artwork_loaded
        .then(|| MEDIA_ARTWORK_ATLAS_KEY.to_string());
    vm.storage_drives = state.telemetry.disks.clone();
    vm.ai_providers = state.widgets.ai_snapshots.clone();
    vm.local_ai = state.telemetry.local_ai.clone();
    vm.market = state.telemetry.market.clone();
    vm.keyboard_layouts = state.telemetry.keyboard_layouts.clone();
    vm.active_keyboard_hkl = state.telemetry.keyboard_layout.hkl_hex.clone();
    vm.virtual_desktop_index = usize::from(state.telemetry.virtual_desktop_index.max(1));
    vm.virtual_desktop_count = usize::from(state.telemetry.virtual_desktop_count.max(1));
    vm.power_mode = if state.telemetry.power_mode.is_empty() {
        if state.eco_mode_active() {
            "efficiency".into()
        } else {
            "balanced".into()
        }
    } else {
        state.telemetry.power_mode.clone()
    };
    vm.local_ip = state.telemetry.local_ip.clone();
    vm.vpn_connected = state.telemetry.vpn_connected;
    vm.ping_ms = state.telemetry.ping_ms;
    vm.gpu_percent = state.telemetry.gpu_percent;
    vm.gpu_temp_c = state.telemetry.gpu_temp_c;
    vm.uptime_secs = system_uptime_secs();
    vm.cpu_history = state.telemetry.cpu_history.clone();
    vm.ram_history = state.telemetry.ram_history.clone();
    vm.net_history = state.telemetry.net_history.clone();
}

/// Projects directly from live [`AppState`] and real OS state to [`WidgetDataSnapshot`]
/// with zero showcase/mock placeholder data and zero JSON IPC.
pub fn project_widget_data_snapshot(state: &AppState) -> WidgetDataSnapshot {
    let now = Local::now();
    let utc_now = Utc::now();
    let mut snap = WidgetDataSnapshot::empty_live();
    snap.hour = now.hour() as u8;
    snap.minute = now.minute() as u8;
    snap.second = now.second() as u8;
    snap.month = now.month() as u8;
    snap.minute_of_day = (now.hour() * 60 + now.minute()) as u16;
    snap.date_short_tr = format!("{} {}", now.day(), turkish_month_short(now.month()));
    snap.date_short_en = now.format("%d %b").to_string();
    snap.weekday_tr = turkish_weekday(now.weekday()).into();
    snap.weekday_en = english_weekday(now.weekday()).into();
    snap.day_of_year = now.ordinal() as u16;
    snap.days_in_year = days_in_year(now.year());
    let (sr, ss) = compute_solar_times_min(
        state.shell.prefs.weather_lat,
        state.shell.prefs.weather_lon,
        snap.day_of_year,
        now.offset().local_minus_utc(),
    );
    snap.sunrise_min = sr;
    snap.sunset_min = ss;
    snap.world_clocks = compute_live_world_clocks(utc_now);
    snap.epoch_secs = utc_now.timestamp();
    snap.dev_hash_preview = live_short_hash(snap.epoch_secs);

    snap.metrics = state.telemetry.metrics.clone();
    snap.cpu_history = state.telemetry.cpu_history.clone();
    snap.ram_history = state.telemetry.ram_history.clone();
    snap.net_down_history = state.telemetry.net_down_history.clone();
    snap.net_up_history = state.telemetry.net_up_history.clone();
    snap.disks = state.telemetry.disks.clone();
    snap.disk_io = state.telemetry.disk_io.clone();
    snap.gpu = state.telemetry.gpu.clone();
    snap.uptime_secs = system_uptime_secs();
    snap.power_mode = match state.telemetry.power_mode.as_str() {
        "efficiency" => PowerModeKind::Efficiency,
        "performance" => PowerModeKind::Performance,
        _ if state.eco_mode_active() => PowerModeKind::Efficiency,
        _ => PowerModeKind::Balanced,
    };
    snap.keep_awake_active = state.media_audio.keep_awake_active();
    let (caps, num, scroll) = query_lock_key_states();
    snap.lock_leds = LockLedsState { caps, num, scroll };
    if let Some(win) = state
        .shell
        .open_windows
        .iter()
        .find(|w| w.is_active)
        .or_else(|| state.shell.open_windows.first())
    {
        snap.active_window_title = win.title.clone();
        snap.active_window_app = win
            .process_name
            .strip_suffix(".exe")
            .or_else(|| win.process_name.strip_suffix(".EXE"))
            .unwrap_or(&win.process_name)
            .to_string();
    } else {
        snap.active_window_app = "Masaüstü".into();
    }
    snap.screen_time = ScreenTimeSnapshot {
        active_minutes_today: (state.telemetry.screen_time_active_secs / 60) as u32,
        focus_minutes_today: state.widgets.focus_completed_mins,
        top_app: {
            let top = state.telemetry.top_active_app();
            if top.is_empty() {
                snap.active_window_app.clone()
            } else {
                top
            }
        },
    };
    snap.audio = state.media_audio.audio.clone();
    snap.media = state.media_audio.live_media_info(Instant::now());
    snap.media_artwork_key = state
        .media_audio
        .media_artwork_loaded
        .then(|| MEDIA_ARTWORK_ATLAS_KEY.to_string());
    snap.spectrum_bars = live_spectrum_bars(
        snap.media.has_session && snap.media.is_playing,
        snap.audio.is_master_muted,
        u64::from(snap.media.position_secs),
        snap.audio.master_volume_percent,
    );
    snap.wallpaper_name = if state.telemetry.wallpaper_name.is_empty() {
        "Masaüstü".into()
    } else {
        state.telemetry.wallpaper_name.clone()
    };
    snap.brightness_percent = state.media_audio.primary_brightness_percent();
    snap.monitors_brightness = state.media_audio.monitors_brightness.clone();
    snap.privacy = state.media_audio.privacy.clone();
    snap.wifi = state.telemetry.wifi.clone();
    snap.vpn = state.telemetry.vpn.clone();
    snap.local_ip = state.telemetry.local_ip.clone();
    snap.ping = state.telemetry.ping.clone();
    snap.dns_server = state.telemetry.dns_server.clone();
    snap.dns_latency_ms = state.telemetry.dns_latency_ms;
    snap.ports = state.telemetry.ports.clone();
    snap.bluetooth_devices = state.media_audio.bluetooth_devices.clone();
    snap.weather = state.telemetry.weather.clone();
    snap.market = state.telemetry.market.clone();
    snap.ai_providers = state.widgets.ai_snapshots.clone();
    snap.local_ai = state.telemetry.local_ai.clone();
    snap.virtual_desktops_count = state.telemetry.virtual_desktop_count.max(1);
    snap.active_desktop_index = state
        .telemetry
        .virtual_desktop_index
        .clamp(1, snap.virtual_desktops_count);
    snap.pomodoro = state.widgets.pomodoro.clone();
    snap.countdown = state.widgets.countdown.clone();
    snap.countdown_days_left = state.widgets.countdown_days_left(now.date_naive());
    snap.habits = state.widgets.habits.clone();
    let water = state.widgets.habits.iter().find(|h| h.id == "water");
    let (cups, water_goal) = water.map(|h| (h.count, h.goal.max(1))).unwrap_or((0, 8));
    snap.hydration = HydrationHabitState {
        cups_today: cups,
        daily_goal: water_goal,
        streak_days: u16::from(cups >= water_goal),
    };
    snap.clipboard_count = state.widgets.clipboard_entries.len();
    snap.clipboard_latest = state
        .widgets
        .clipboard_entries
        .first()
        .map(|c| c.preview_text.clone())
        .unwrap_or_default();
    snap.keyboard_layout = state.telemetry.keyboard_layout.clone();
    snap.scratchpad_preview = state.widgets.scratchpad_text.clone();
    snap.todos = state.widgets.todos.clone();
    snap.next_meeting = derive_next_meeting_from_agenda(&state.widgets, now.date_naive());
    snap.pinned_folders = state
        .shell
        .prefs
        .dock_folder_paths
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|p| friendly_folder_name(p.trim()))
        .filter(|s| !s.is_empty())
        .take(6)
        .collect();
    snap.calendar_events = state
        .widgets
        .agenda_views()
        .into_iter()
        .map(|e| CalendarEventEntry {
            time_hhmm: e.time_hhmm,
            title: e.title,
        })
        .collect();
    snap.agenda_notes = state.widgets.agenda_notes_btree();
    let total_months =
        now.year() * 12 + (now.month() as i32 - 1) + state.widgets.calendar_month_offset;
    let cal_year = total_months.div_euclid(12);
    let cal_month = (total_months.rem_euclid(12) + 1) as u32;
    snap.agenda_day = now.day() as u8;
    snap.agenda_month_tr = turkish_month_short(cal_month).into();
    snap.agenda_year = cal_year;
    let goal = state.widgets.focus_goal_mins.max(1);
    let todo_pct = if state.widgets.todos.is_empty() {
        0
    } else {
        let done = state.widgets.todos.iter().filter(|t| t.done).count();
        ((done * 100) / state.widgets.todos.len()).min(100) as u8
    };
    let hydration_pct = ((u16::from(cups) * 100) / u16::from(water_goal)).min(100) as u8;
    snap.focus_rings = FocusRingsState {
        deep_work_pct: ((state.widgets.focus_completed_mins * 100) / goal).min(100) as u8,
        focus_goal_pct: todo_pct,
        hydration_pct,
    };
    snap.drop_shelf_files = state.shell.drop_shelf_paths.clone();
    snap.launcher_apps = state
        .shell
        .pinned_shortcuts
        .iter()
        .map(|p| p.display_name.clone())
        .collect();
    snap
}

/// Short Turkish month abbreviation (`1..=12`) for clocks, dates, and calendar widgets.
pub fn turkish_month_short(month: u32) -> &'static str {
    match month {
        1 => "Oca",
        2 => "Şub",
        3 => "Mar",
        4 => "Nis",
        5 => "May",
        6 => "Haz",
        7 => "Tem",
        8 => "Ağu",
        9 => "Eyl",
        10 => "Eki",
        11 => "Kas",
        _ => "Ara",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::{default_countdown, DockWidgetConfig};
    use std::collections::HashMap;

    #[test]
    fn projects_enabled_four_zone_dock_widgets_and_pinned_folders() {
        let mut dw = aurora_core::default_dock_widgets();
        for w in &mut dw {
            w.enabled = matches!(
                w.kind.as_str(),
                "weather" | "media" | "quick-tools" | "clock"
            );
        }
        dw.push(DockWidgetConfig {
            id: "dw-disabled".into(),
            kind: "market".into(),
            slot: "right".into(),
            zone: "far-right".into(),
            order: 9,
            variant: "default".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: false,
        });
        let slice = WidgetsSlice::new(
            Vec::new(),
            dw,
            Vec::new(),
            default_countdown(),
            Vec::new(),
            Vec::new(),
            HashMap::new(),
            String::new(),
        );
        let data = WidgetDataSnapshot::sample_showcase();
        let slots = project_dock_widget_slots(&slice, &data);
        assert!(slots
            .iter()
            .any(|s| s.kind == "weather" && s.zone == "far-left"));
        assert!(slots
            .iter()
            .any(|s| s.kind == "quick-tools" && s.zone == "apps-right"));
        assert!(slots
            .iter()
            .any(|s| s.kind == "clock" && s.zone == "far-right"));
        assert!(!slots.iter().any(|s| s.kind == "market"));
        assert!(slots.iter().all(|s| s.width_dip >= 36.0));

        let prefs = ShellRuntimePreferences {
            dock_folder_paths: Some(vec![r"C:\Users\Demo\Desktop".into(), "  ".into()]),
            ..Default::default()
        };
        let folders = project_dock_folders(&prefs);
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].path, r"C:\Users\Demo\Desktop");
        assert!(!folders[0].label.is_empty());
    }

    #[test]
    fn dock_media_widget_stays_always_visible_when_paused_or_idle_by_default() {
        let slice = WidgetsSlice::new(
            Vec::new(),
            aurora_core::default_dock_widgets(),
            Vec::new(),
            default_countdown(),
            Vec::new(),
            Vec::new(),
            HashMap::new(),
            String::new(),
        );
        let mut idle_data = WidgetDataSnapshot::sample_showcase();
        idle_data.media.has_session = false;
        idle_data.media.is_playing = false;
        idle_data.media.title.clear();

        let slots = project_dock_widget_slots(&slice, &idle_data);
        assert!(
            slots
                .iter()
                .any(|s| s.kind == "media" && s.zone == "apps-left"),
            "Dock media widget must stay visible in apps-left even when paused/idle"
        );
    }

    #[test]
    fn live_widget_projection_never_leaks_showcase_fixture_strings() {
        let st = AppState::in_memory_default(ShellRuntimePreferences::default());
        let snap = project_widget_data_snapshot(&st);
        assert_ne!(snap.gpu.name, "RTX 4070");
        assert_ne!(snap.wifi.ssid, "Aurora-5G");
        assert_ne!(snap.local_ip, "192.168.1.42");
        assert_ne!(snap.vpn.provider, "Tailscale");
        assert_ne!(snap.audio.default_output_name, "Sony WH-1000XM5");
        assert_ne!(snap.active_window_title, "aurora-widgets — VS Code");
        assert_ne!(snap.thermals.fan_rpm, 1640);
        assert_eq!(snap.focus_rings.focus_goal_pct, 0);
        assert_eq!(snap.focus_rings.hydration_pct, 0);
        assert!(snap.ai_providers.is_empty());
        assert!(snap.next_meeting.is_none());
        assert_eq!(snap.world_clocks.len(), 4);
    }
}
