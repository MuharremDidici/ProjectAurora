//! Deterministic rich fixture builder for `WidgetDataSnapshot::sample_showcase()`.

use std::collections::{BTreeMap, HashMap};

use aurora_core::{
    AiProviderQuotaSnapshot, AudioDeviceInfo, AudioStateSnapshot, BluetoothBatteryDevice,
    CountdownConfig, DiskUsageEntry, ExternalMonitorBrightness, KeyboardLayoutInfo,
    LocalAiStatusSnapshot, MarketSnapshot, MediaSessionSnapshot, PerAppAudioSession,
    PrivacySnapshot, SystemMetricsSnapshot, TodoItem, TopProcessInfo, WeatherHourEntry,
    WeatherSnapshot,
};

use crate::data::{
    AmbientMixerState, CalendarEventEntry, CiBuildState, DiskIoTelemetry, FocusRingsState,
    GitRepoState, GpuTelemetry, HabitEntry, HydrationHabitState, LockLedsState, MeetingEntry,
    PingState, PomodoroState, PortListenerEntry, PowerModeKind, ScreenTimeSnapshot, StopwatchState,
    ThermalTelemetry, VpnState, WidgetDataSnapshot, WifiState, WorldClockEntry, WslDockerState,
};

fn mk_ai(row: (&str, &str, &str, &str, u8, u64, u64, u64)) -> AiProviderQuotaSnapshot {
    let (provider, display, plan, badge, rem, used, limit, tokens) = row;
    AiProviderQuotaSnapshot {
        provider: provider.into(),
        display_name: display.into(),
        plan_name: plan.into(),
        source_badge: badge.into(),
        remaining_percent: rem,
        primary_label: format!("{rem}%"),
        secondary_label: format!("{used}/{limit} · {plan}"),
        used_count: used,
        limit_count: limit,
        tokens_today: tokens,
        api_spend_usd: Some(4.20),
        has_api_key: true,
        usage_url: String::new(),
        updated_at_hhmm: "14:28".into(),
    }
}

fn mk_bt(id: &str, name: &str, pct: u8, cat: &str) -> BluetoothBatteryDevice {
    BluetoothBatteryDevice {
        id: id.into(),
        name: name.into(),
        battery_percent: pct,
        category: cat.into(),
        is_low: pct < 20,
        has_battery: true,
        is_connected: true,
    }
}

fn mk_app_audio(
    pid: u32,
    proc_name: &str,
    display: &str,
    vol: u8,
    muted: bool,
) -> PerAppAudioSession {
    PerAppAudioSession {
        process_id: pid,
        process_name: proc_name.into(),
        display_name: display.into(),
        volume_percent: vol,
        is_muted: muted,
        routed_device_id: None,
    }
}

fn mk_hour(hour: &str, temp_c: i32, summary: &str) -> WeatherHourEntry {
    WeatherHourEntry {
        hour: hour.into(),
        temp_c,
        summary: summary.into(),
    }
}

fn mk_world(city: &str, time: &str, off: &str) -> WorldClockEntry {
    WorldClockEntry {
        city: city.into(),
        time_hhmm: time.into(),
        offset_label: off.into(),
    }
}

pub(crate) fn build_showcase_snapshot() -> WidgetDataSnapshot {
    let ai_rows = [
        ("claude", "Claude", "Max", "CLI Log", 78, 22, 100, 142_000),
        ("codex", "Codex", "Pro", "CLI Log", 84, 16, 100, 88_400),
        (
            "gemini",
            "Gemini",
            "Ultra",
            "API Canlı",
            91,
            9,
            100,
            210_500,
        ),
        ("copilot", "Copilot", "Pro", "Sayaç", 67, 33, 100, 54_000),
        (
            "opencode", "OpenCode", "Local", "CLI Log", 95, 5, 100, 31_200,
        ),
        ("cursor", "Cursor", "Pro", "Sayaç", 62, 190, 500, 96_000),
        (
            "deepseek",
            "DeepSeek",
            "API",
            "API Canlı",
            88,
            12,
            100,
            64_000,
        ),
        ("openai", "OpenAI", "Plus", "API Canlı", 74, 21, 80, 118_000),
        (
            "anthropic",
            "Anthropic",
            "API",
            "API Canlı",
            81,
            19,
            100,
            135_000,
        ),
    ];

    WidgetDataSnapshot {
        hour: 14,
        minute: 28,
        second: 9,
        month: 12,
        minute_of_day: 14 * 60 + 28,
        date_short_tr: "28 Ara Pzt".into(),
        date_short_en: "Mon Dec 28".into(),
        weekday_tr: "Pazartesi".into(),
        weekday_en: "Monday".into(),
        day_of_year: 362,
        days_in_year: 365,
        sunrise_min: 8 * 60 + 26,
        sunset_min: 17 * 60 + 44,
        world_clocks: vec![
            mk_world("İstanbul", "14:28", "UTC+3"),
            mk_world("Londra", "11:28", "UTC+0"),
            mk_world("New York", "06:28", "UTC-5"),
            mk_world("Tokyo", "20:28", "UTC+9"),
        ],
        metrics: SystemMetricsSnapshot {
            cpu_percent: 24.4,
            ram_percent: 58.0,
            ram_used_gb: 18.6,
            ram_total_gb: 32.0,
            net_down_mbps: 142.8,
            net_up_mbps: 28.4,
            battery_present: true,
            battery_percent: 86,
            is_charging: false,
            top_processes: vec![
                TopProcessInfo {
                    pid: 4120,
                    name: "rustc.exe".into(),
                    memory_mb: 1840,
                },
                TopProcessInfo {
                    pid: 2844,
                    name: "firefox.exe".into(),
                    memory_mb: 1260,
                },
            ],
        },
        cpu_history: vec![
            16.0, 21.0, 29.0, 25.0, 34.0, 42.0, 31.0, 27.0, 22.0, 26.0, 24.0,
        ],
        ram_history: vec![
            54.0, 55.0, 56.0, 58.0, 57.0, 59.0, 58.0, 58.0, 57.0, 58.0, 58.0,
        ],
        net_down_history: vec![
            48.0, 82.0, 118.0, 96.0, 164.0, 192.0, 138.0, 155.0, 129.0, 148.0, 142.8,
        ],
        net_up_history: vec![
            12.0, 18.0, 24.0, 21.0, 34.0, 29.0, 22.0, 31.0, 26.0, 30.0, 28.4,
        ],
        gpu: GpuTelemetry {
            name: "RTX 4070".into(),
            util_percent: 18,
            vram_used_gb: 3.4,
            vram_total_gb: 12.0,
            temp_c: 49,
        },
        disk_io: DiskIoTelemetry {
            read_mb_s: 128.4,
            write_mb_s: 42.1,
            active_percent: 14,
        },
        disks: vec![
            DiskUsageEntry {
                drive: "C:\\".into(),
                free_gb: 412.0,
                total_gb: 1000.0,
                used_percent: 59,
            },
            DiskUsageEntry {
                drive: "D:\\".into(),
                free_gb: 318.0,
                total_gb: 2000.0,
                used_percent: 84,
            },
        ],
        thermals: ThermalTelemetry {
            cpu_temp_c: 54,
            gpu_temp_c: 49,
            fan_rpm: 1640,
        },
        power_mode: PowerModeKind::Balanced,
        keep_awake_active: true,
        keep_awake_mins_left: 45,
        lock_leds: LockLedsState {
            caps: false,
            num: true,
            scroll: false,
        },
        active_window_title: "aurora-widgets — VS Code".into(),
        active_window_app: "VS Code".into(),
        uptime_secs: 4 * 3600 + 38 * 60 + 12,
        screen_time: ScreenTimeSnapshot {
            active_minutes_today: 264,
            focus_minutes_today: 188,
            top_app: "VS Code".into(),
        },
        audio: AudioStateSnapshot {
            master_volume_percent: 72,
            is_master_muted: false,
            default_output_id: "out-xm5".into(),
            default_output_name: "Sony WH-1000XM5".into(),
            mic_supported: true,
            is_mic_muted: false,
            mic_volume_percent: 64,
            default_input_id: "in-shure".into(),
            default_input_name: "Shure MV7".into(),
            mic_bt_hfp_guarded: true,
            outputs: vec![
                AudioDeviceInfo {
                    id: "out-xm5".into(),
                    name: "Sony WH-1000XM5".into(),
                    is_default: true,
                },
                AudioDeviceInfo {
                    id: "out-dac".into(),
                    name: "Studio DAC USB".into(),
                    is_default: false,
                },
            ],
            inputs: vec![],
            app_sessions: vec![
                mk_app_audio(1200, "spotify.exe", "Spotify", 84, false),
                mk_app_audio(2844, "firefox.exe", "Firefox", 62, false),
                mk_app_audio(3912, "discord.exe", "Discord", 45, true),
            ],
            per_app_routing_supported: true,
        },
        media: MediaSessionSnapshot {
            is_playing: true,
            has_session: true,
            title: "Midnight City".into(),
            artist: "M83".into(),
            app_name: "Spotify".into(),
            thumbnail_bytes: None,
            position_secs: 134,
            duration_secs: 243,
            timeline_updated_ms: 0,
            can_seek: true,
        },
        media_artwork_key: Some("__media_art__".into()),
        media_accent_hex: Some("#8B5CF6".into()),
        brightness_percent: 80,
        monitors_brightness: vec![ExternalMonitorBrightness {
            id: "mon-1".into(),
            name: "Dell U2723QE".into(),
            brightness_percent: 80,
            is_internal: false,
        }],
        privacy: PrivacySnapshot::default(),
        spectrum_bars: [0.35, 0.72, 0.56, 0.91, 0.68, 0.44, 0.78, 0.40],
        ambient: AmbientMixerState {
            playing: true,
            active_scene_tr: "Yağmur".into(),
            active_scene_en: "Rain".into(),
            volume_percent: 40,
        },
        wallpaper_name: "Tahoe Dusk".into(),
        wifi: WifiState {
            connected: true,
            ssid: "Aurora-5G".into(),
            signal_percent: 92,
            band: "Wi-Fi 6E".into(),
        },
        vpn: VpnState {
            connected: true,
            provider: "Tailscale".into(),
            exit_node: "FRA-02".into(),
        },
        local_ip: "192.168.1.42".into(),
        ping: PingState {
            host: "1.1.1.1".into(),
            latency_ms: 11,
            jitter_ms: 2,
            reachable: true,
        },
        bluetooth_devices: vec![
            mk_bt("bt-xm5", "Sony XM5", 82, "headset"),
            mk_bt("bt-mx", "MX Master 3S", 64, "mouse"),
            mk_bt("bt-key", "Keychron Q1", 91, "keyboard"),
        ],
        hotspot_active: false,
        airplane_mode: false,
        dns_server: "1.1.1.1 DoH".into(),
        dns_latency_ms: 9,
        weather: WeatherSnapshot {
            city: "İstanbul".into(),
            temp_c: 19.0,
            condition_tr: "Parçalı Bulutlu".into(),
            valid: true,
            feels_like_c: Some(18),
            wind_kmh: Some(14),
            humidity_pct: Some(58),
            hourly_forecast: vec![
                mk_hour("15:00", 19, "Açık"),
                mk_hour("18:00", 17, "Bulutlu"),
                mk_hour("21:00", 14, "Serin"),
                mk_hour("00:00", 12, "Açık"),
            ],
        },
        market: MarketSnapshot {
            usd_try: 35.42,
            eur_try: 38.18,
            btc_usd: 94_280.0,
            btc_change_24h: 2.4,
            updated_at_hhmm: "14:25".into(),
            valid: true,
        },
        ai_providers: ai_rows.into_iter().map(mk_ai).collect(),
        local_ai: LocalAiStatusSnapshot {
            ollama_running: true,
            ollama_models: vec!["qwen2.5-coder:14b".into(), "llama3.2:8b".into()],
            lmstudio_running: true,
            lmstudio_models: vec!["gemma-3-12b".into()],
            checked_at_hhmm: "14:27".into(),
        },
        local_ai_tps: 46.8,
        git: GitRepoState {
            repo_name: "ProjectAurora".into(),
            branch: "v9-native".into(),
            dirty_files: 3,
            ahead: 2,
            behind: 0,
        },
        wsl_docker: WslDockerState {
            wsl_running: true,
            wsl_distro: "Ubuntu-24".into(),
            docker_containers_running: 4,
        },
        ports: vec![
            PortListenerEntry {
                port: 3000,
                process: "vite".into(),
            },
            PortListenerEntry {
                port: 5432,
                process: "postgres".into(),
            },
            PortListenerEntry {
                port: 11434,
                process: "ollama".into(),
            },
        ],
        ci: CiBuildState {
            pipeline: "release.yml".into(),
            status: "Geçti".into(),
            passing: true,
            duration_label: "2m 14s".into(),
        },
        epoch_secs: 1_798_468_089,
        dev_hash_preview: "a9f4c2e1".into(),
        virtual_desktops_count: 4,
        active_desktop_index: 2,
        pomodoro: PomodoroState {
            running: true,
            is_break: false,
            remaining_secs: 18 * 60 + 42,
            total_secs: 25 * 60,
            sessions_completed: 3,
        },
        stopwatch: StopwatchState {
            running: true,
            elapsed_ms: (4 * 60 + 18) * 1000 + 340,
            lap_count: 2,
        },
        countdown: CountdownConfig {
            title: "v9.0 Lansman".into(),
            target_date: "2027-01-15".into(),
        },
        countdown_days_left: 18,
        clipboard_latest: "cargo test -p aurora".into(),
        clipboard_count: 24,
        keyboard_layout: KeyboardLayoutInfo {
            hkl_hex: "041F041F".into(),
            code: "TRQ".into(),
            lang_code: "TR".into(),
            variant: "Q".into(),
            name: "Türkçe Q".into(),
        },
        scratchpad_preview: "v9.0 GPU <= 25 MB RAM".into(),
        color_swatch_hex: "#38BDF8".into(),
        next_meeting: Some(MeetingEntry {
            title: "Tasarım İncelemesi".into(),
            starts_in_mins: 18,
            time_label: "14:45".into(),
        }),
        pinned_folders: vec!["Projeler".into(), "İndirilenler".into(), "Ekranlar".into()],
        hydration: HydrationHabitState {
            cups_today: 6,
            daily_goal: 8,
            streak_days: 12,
        },
        todos: vec![
            TodoItem {
                id: "t-1".into(),
                text: "65+ yerel GPU widget kataloğu".into(),
                done: true,
            },
            TodoItem {
                id: "t-2".into(),
                text: "Atelier masaüstü tuvali doğrulama".into(),
                done: false,
            },
            TodoItem {
                id: "t-3".into(),
                text: "Özel SDK güvenlik testleri".into(),
                done: false,
            },
        ],
        calendar_events: vec![
            CalendarEventEntry {
                time_hhmm: "14:45".into(),
                title: "Tasarım İncelemesi".into(),
            },
            CalendarEventEntry {
                time_hhmm: "16:30".into(),
                title: "v9.0 Performans Ölçümü".into(),
            },
        ],
        agenda_notes: BTreeMap::new(),
        agenda_day: 28,
        agenda_month_tr: "Aralık".into(),
        agenda_year: 2026,
        focus_rings: FocusRingsState {
            deep_work_pct: 84,
            focus_goal_pct: 76,
            hydration_pct: 75,
        },
        habits: vec![
            HabitEntry {
                id: "water".into(),
                label_tr: "Su".into(),
                label_en: "Water".into(),
                count: 6,
                goal: 8,
                color_hex: "#38BDF8".into(),
            },
            HabitEntry {
                id: "focus".into(),
                label_tr: "Derin Odak".into(),
                label_en: "Deep Focus".into(),
                count: 4,
                goal: 6,
                color_hex: "#8B5CF6".into(),
            },
            HabitEntry {
                id: "move".into(),
                label_tr: "Hareket".into(),
                label_en: "Move".into(),
                count: 5,
                goal: 6,
                color_hex: "#22C55E".into(),
            },
        ],
        drop_shelf_files: vec!["aurora-v9-spec.pdf".into(), "tahoe-icon.png".into()],
        launcher_apps: vec![
            "Terminal".into(),
            "VS Code".into(),
            "Firefox".into(),
            "Figma".into(),
            "Spotify".into(),
            "Dosyalar".into(),
        ],
        custom_payloads: HashMap::new(),
    }
}
