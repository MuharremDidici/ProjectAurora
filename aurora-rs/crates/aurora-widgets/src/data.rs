//! Typed in-memory `WidgetDataSnapshot` carrying every live telemetry, media, audio,
//! weather, battery/BT, network, 9-provider AI quota, local AI, developer, productivity,
//! and custom widget payload with zero JSON serialization during GPU rendering.

use std::collections::{BTreeMap, HashMap};

use aurora_core::{
    AiProviderQuotaSnapshot, AudioStateSnapshot, BluetoothBatteryDevice, CountdownConfig,
    DiskUsageEntry, ExternalMonitorBrightness, KeyboardLayoutInfo, LocalAiStatusSnapshot,
    MarketSnapshot, MediaSessionSnapshot, PrivacySnapshot, SystemMetricsSnapshot, TodoItem,
    WeatherSnapshot,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GpuTelemetry {
    pub name: String,
    pub util_percent: u8,
    pub vram_used_gb: f32,
    pub vram_total_gb: f32,
    pub temp_c: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DiskIoTelemetry {
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    pub active_percent: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ThermalTelemetry {
    pub cpu_temp_c: u8,
    pub gpu_temp_c: u8,
    pub fan_rpm: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PowerModeKind {
    Efficiency,
    #[default]
    Balanced,
    Performance,
}

impl PowerModeKind {
    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::Efficiency => "Verimli",
            Self::Balanced => "Dengeli",
            Self::Performance => "Performans",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Efficiency => "Eco",
            Self::Balanced => "Balanced",
            Self::Performance => "Perf",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LockLedsState {
    pub caps: bool,
    pub num: bool,
    pub scroll: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ScreenTimeSnapshot {
    pub active_minutes_today: u32,
    pub focus_minutes_today: u32,
    pub top_app: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WifiState {
    pub connected: bool,
    pub ssid: String,
    pub signal_percent: u8,
    pub band: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct VpnState {
    pub connected: bool,
    pub provider: String,
    pub exit_node: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PingState {
    pub host: String,
    pub latency_ms: u32,
    pub jitter_ms: u32,
    pub reachable: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GitRepoState {
    pub repo_name: String,
    pub branch: String,
    pub dirty_files: u32,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WslDockerState {
    pub wsl_running: bool,
    pub wsl_distro: String,
    pub docker_containers_running: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PortListenerEntry {
    pub port: u16,
    pub process: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CiBuildState {
    pub pipeline: String,
    pub status: String,
    pub passing: bool,
    pub duration_label: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WorldClockEntry {
    pub city: String,
    pub time_hhmm: String,
    pub offset_label: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PomodoroState {
    pub running: bool,
    pub is_break: bool,
    pub remaining_secs: u32,
    pub total_secs: u32,
    pub sessions_completed: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StopwatchState {
    pub running: bool,
    pub elapsed_ms: u64,
    pub lap_count: u16,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MeetingEntry {
    pub title: String,
    pub starts_in_mins: u32,
    pub time_label: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HydrationHabitState {
    pub cups_today: u8,
    pub daily_goal: u8,
    pub streak_days: u16,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AmbientMixerState {
    pub playing: bool,
    pub active_scene_tr: String,
    pub active_scene_en: String,
    pub volume_percent: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CalendarEventEntry {
    pub time_hhmm: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FocusRingsState {
    pub deep_work_pct: u8,
    pub focus_goal_pct: u8,
    pub hydration_pct: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HabitEntry {
    pub id: String,
    pub label_tr: String,
    pub label_en: String,
    pub count: u8,
    pub goal: u8,
    pub color_hex: String,
}

/// Single in-memory read-only snapshot borrowed directly by all 66 Dock widgets and 23 Desktop widgets.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetDataSnapshot {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub month: u8,
    pub minute_of_day: u16,
    pub date_short_tr: String,
    pub date_short_en: String,
    pub weekday_tr: String,
    pub weekday_en: String,
    pub day_of_year: u16,
    pub days_in_year: u16,
    pub sunrise_min: u16,
    pub sunset_min: u16,
    pub world_clocks: Vec<WorldClockEntry>,

    pub metrics: SystemMetricsSnapshot,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub net_down_history: Vec<f32>,
    pub net_up_history: Vec<f32>,
    pub gpu: GpuTelemetry,
    pub disk_io: DiskIoTelemetry,
    pub disks: Vec<DiskUsageEntry>,
    pub thermals: ThermalTelemetry,
    pub power_mode: PowerModeKind,
    pub keep_awake_active: bool,
    pub keep_awake_mins_left: u32,
    pub lock_leds: LockLedsState,
    pub active_window_title: String,
    pub active_window_app: String,
    pub uptime_secs: u64,
    pub screen_time: ScreenTimeSnapshot,

    pub audio: AudioStateSnapshot,
    pub media: MediaSessionSnapshot,
    pub media_artwork_key: Option<String>,
    pub media_accent_hex: Option<String>,
    pub brightness_percent: u8,
    pub monitors_brightness: Vec<ExternalMonitorBrightness>,
    pub privacy: PrivacySnapshot,
    pub spectrum_bars: [f32; 8],
    pub ambient: AmbientMixerState,
    pub wallpaper_name: String,

    pub wifi: WifiState,
    pub vpn: VpnState,
    pub local_ip: String,
    pub ping: PingState,
    pub bluetooth_devices: Vec<BluetoothBatteryDevice>,
    pub hotspot_active: bool,
    pub airplane_mode: bool,
    pub dns_server: String,
    pub dns_latency_ms: u32,

    pub weather: WeatherSnapshot,
    pub market: MarketSnapshot,

    pub ai_providers: Vec<AiProviderQuotaSnapshot>,
    pub local_ai: LocalAiStatusSnapshot,
    pub local_ai_tps: f32,

    pub git: GitRepoState,
    pub wsl_docker: WslDockerState,
    pub ports: Vec<PortListenerEntry>,
    pub ci: CiBuildState,
    pub epoch_secs: i64,
    pub dev_hash_preview: String,

    pub virtual_desktops_count: u8,
    pub active_desktop_index: u8,
    pub pomodoro: PomodoroState,
    pub stopwatch: StopwatchState,
    pub countdown: CountdownConfig,
    pub countdown_days_left: i32,
    pub clipboard_latest: String,
    pub clipboard_count: usize,
    pub keyboard_layout: KeyboardLayoutInfo,
    pub scratchpad_preview: String,
    pub color_swatch_hex: String,
    pub next_meeting: Option<MeetingEntry>,
    pub pinned_folders: Vec<String>,
    pub hydration: HydrationHabitState,
    pub todos: Vec<TodoItem>,
    pub calendar_events: Vec<CalendarEventEntry>,
    pub agenda_notes: BTreeMap<String, Vec<String>>,
    pub agenda_day: u8,
    pub agenda_month_tr: String,
    pub agenda_year: i32,
    pub focus_rings: FocusRingsState,
    pub habits: Vec<HabitEntry>,
    pub drop_shelf_files: Vec<String>,
    pub launcher_apps: Vec<String>,

    pub custom_payloads: HashMap<String, serde_json::Value>,
}

impl Default for WidgetDataSnapshot {
    fn default() -> Self {
        Self::sample_showcase()
    }
}

impl WidgetDataSnapshot {
    /// Finds a specific AI provider snapshot by canonical ID (`claude`, `codex`, `gemini`,
    /// `copilot`, `opencode`, `cursor`, `deepseek`, `openai`, `anthropic`).
    pub fn ai_provider(&self, provider_id: &str) -> Option<&AiProviderQuotaSnapshot> {
        self.ai_providers
            .iter()
            .find(|p| p.provider.eq_ignore_ascii_case(provider_id))
    }

    /// Rich deterministic fixture snapshot used by headless golden showcases and unit tests.
    pub fn sample_showcase() -> Self {
        crate::data_fixtures::build_showcase_snapshot()
    }

    /// Zero-mock clean baseline used by live desktop & dock widgets before OS telemetry arrives.
    pub fn empty_live() -> Self {
        Self {
            hour: 0,
            minute: 0,
            second: 0,
            month: 1,
            minute_of_day: 0,
            date_short_tr: String::new(),
            date_short_en: String::new(),
            weekday_tr: String::new(),
            weekday_en: String::new(),
            day_of_year: 1,
            days_in_year: 365,
            sunrise_min: 0,
            sunset_min: 0,
            world_clocks: Vec::new(),
            metrics: SystemMetricsSnapshot::default(),
            cpu_history: Vec::new(),
            ram_history: Vec::new(),
            net_down_history: Vec::new(),
            net_up_history: Vec::new(),
            gpu: GpuTelemetry::default(),
            disk_io: DiskIoTelemetry::default(),
            disks: Vec::new(),
            thermals: ThermalTelemetry::default(),
            power_mode: PowerModeKind::Balanced,
            keep_awake_active: false,
            keep_awake_mins_left: 0,
            lock_leds: LockLedsState::default(),
            active_window_title: String::new(),
            active_window_app: String::new(),
            uptime_secs: 0,
            screen_time: ScreenTimeSnapshot::default(),
            audio: AudioStateSnapshot::default(),
            media: MediaSessionSnapshot::default(),
            media_artwork_key: None,
            media_accent_hex: None,
            brightness_percent: 0,
            monitors_brightness: Vec::new(),
            privacy: PrivacySnapshot::default(),
            spectrum_bars: [0.12; 8],
            ambient: AmbientMixerState {
                playing: false,
                active_scene_tr: "Kapalı".into(),
                active_scene_en: "Off".into(),
                volume_percent: 0,
            },
            wallpaper_name: String::new(),
            wifi: WifiState::default(),
            vpn: VpnState::default(),
            local_ip: String::new(),
            ping: PingState::default(),
            bluetooth_devices: Vec::new(),
            hotspot_active: false,
            airplane_mode: false,
            dns_server: String::new(),
            dns_latency_ms: 0,
            weather: WeatherSnapshot::default(),
            market: MarketSnapshot::default(),
            ai_providers: Vec::new(),
            local_ai: LocalAiStatusSnapshot::default(),
            local_ai_tps: 0.0,
            git: GitRepoState::default(),
            wsl_docker: WslDockerState::default(),
            ports: Vec::new(),
            ci: CiBuildState::default(),
            epoch_secs: 0,
            dev_hash_preview: String::new(),
            virtual_desktops_count: 1,
            active_desktop_index: 1,
            pomodoro: PomodoroState {
                running: false,
                is_break: false,
                remaining_secs: 25 * 60,
                total_secs: 25 * 60,
                sessions_completed: 0,
            },
            stopwatch: StopwatchState::default(),
            countdown: aurora_core::default_countdown(),
            countdown_days_left: 0,
            clipboard_latest: String::new(),
            clipboard_count: 0,
            keyboard_layout: KeyboardLayoutInfo {
                hkl_hex: String::new(),
                code: String::new(),
                lang_code: String::new(),
                variant: String::new(),
                name: String::new(),
            },
            scratchpad_preview: String::new(),
            color_swatch_hex: String::new(),
            next_meeting: None,
            pinned_folders: Vec::new(),
            hydration: HydrationHabitState {
                cups_today: 0,
                daily_goal: 8,
                streak_days: 0,
            },
            todos: Vec::new(),
            calendar_events: Vec::new(),
            agenda_notes: BTreeMap::new(),
            agenda_day: 1,
            agenda_month_tr: String::new(),
            agenda_year: 2026,
            focus_rings: FocusRingsState::default(),
            habits: Vec::new(),
            drop_shelf_files: Vec::new(),
            launcher_apps: Vec::new(),
            custom_payloads: HashMap::new(),
        }
    }
}
