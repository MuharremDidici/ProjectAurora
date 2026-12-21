use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aurora_core::{
    built_in_themes, contrast_ratio, default_dock_widgets, default_starter_widgets,
    default_workspace_profiles, is_supported_dock_widget_kind, migrate_legacy_widget_kind,
    pick_readable_ink, sanitize_widget_id, theme_by_id, AiProviderQuotaConfig,
    AiProviderQuotaSnapshot, AppWindowEntry, AudioStateSnapshot, BackgroundTrayApp,
    BluetoothBatteryDevice, ClipboardVaultEntry, ColorMode, CountdownConfig, DesktopWidgetInstance,
    DiskUsageEntry, DockAppGroup, DockWidgetConfig, ExternalMonitorBrightness, InstalledAppEntry,
    KeyboardLayoutInfo, LanQrShareInfo, LocalAiStatusSnapshot, MarketSnapshot,
    MediaSessionSnapshot, MonitorDescriptor, PhysicalRect, PinnedShortcut, PrivacySnapshot,
    ReleaseManifest, ShellRuntimePreferences, SnipMode, SystemMetricsSnapshot,
    SystemToastNotification, ThemeColorCustomization, ThemeTokens, TodoItem,
    TrayAppMenuSnapshot, TrayMenuItem, WeatherSnapshot, WorkspaceProfile, AppJumpListSnapshot,
    JumpListItem, AURORA_VERSION,
};
use aurora_storage::{
    AuroraBackupBundle, AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger,
    ShellPreferencesStore, UserPreferencesRecord, WidgetsLayoutStore, WidgetsPersistenceDoc,
};
use aurora_win32::{
    activate_notification, activate_or_toggle_window, activate_tray_icon_direct, arrange_window,
    close_window,
    compute_next_volume_step, create_virtual_desktop, cycle_keyboard_layout_delta,
    effective_dock_folders, enumerate_monitors, extract_title_progress_percent, focus_window,
    format_size, friendly_folder_name, is_safe_external_uri, is_startup_enabled, is_window_topmost,
    is_windows_apps_sandbox_path, launch_target, launch_target_with_args, list_keyboard_layouts,
    lock_workstation, minimize_window, open_recycle_bin, open_task_view,
    open_windows_notification_center, render_qr_svg, repair_corrupted_windows_path,
    reveal_local_path, run_quick_shell_command, save_ai_api_key, seek_media_position_secs,
    select_keyboard_layout_by_hkl, send_ctrl_v_paste, send_media_command, set_alt_drag_enabled, set_awake_keep_alive, set_clipboard_text, set_snap_zones_enabled,
    set_startup_enabled, sleep_system, switch_virtual_desktop_to_index, terminate_user_process_safe,
    terminate_user_process_with_path, toggle_always_on_top, trigger_power_command,
    turn_off_monitors, zip_shelf_files, AppWpnBadge, AppWpnPresence, CoreAudioController,
    DwmLivePreviewWindow, LanQrShareServer, NativeAppBarManager,
};
use crossbeam_channel::{Sender, TrySendError};
use serde_json::{json, Value};

use crate::actions::{
    build_dock_groups_ordered, compute_dock_group_badges_with_muted, compute_dock_group_presences,
    is_notification_app_muted, normalize_group_key, reorder_running_group, update_stable_orders,
    user_known_folder,
};
use crate::webview_host::WebViewOverlaySurface;

/// Background async worker requests dispatched off the UI thread.
#[derive(Debug, Clone)]
pub enum BgCommand {
    CheckUpdates(String),
    InstallUpdate(ReleaseManifest),
    SearchFiles { query: String, seq: u64 },
    RunOcr(PhysicalRect),
    StartGifRecord { rect: PhysicalRect, stop_flag: Arc<AtomicBool> },
    ExtractIconPng { key: String, hwnd: Option<isize>, exe_path: String, aumid: Option<String> },
    PickDockFolder,
    PickShelfFile { share_qr_after: bool },
    PickWidgetPhoto { widget_id: String },
    LoadWidgetPhoto { widget_id: String, path: String },
    ReadFolderStack { monitor_id: String, path: String },
    RefreshSlowHardware,
    RefreshAudioSnapshot { include_sessions: bool, allow_bt_hfp_mic: bool },
    SetMonitorBrightness { id: String, pct: u8 },
    RefreshWeather { city: String, lat: f64, lon: f64 },
    SearchWeatherCity { query: String },
    RefreshAiQuota(Vec<AiProviderQuotaConfig>),
    RefreshMarket,
    RefreshLocalAiAndDisks,
    SyncWallpaperAccent(String),
    CheckClipboard,
    ConvertShelfFile { path: String },
    ExportBackupDialog(Box<AuroraBackupBundle>),
    ImportBackupDialog,
    LoadAppJumpList {
        surface_id: usize,
        monitor_id: String,
        group_key: String,
        hwnd: Option<isize>,
        exe_path: String,
        aumid: Option<String>,
        process_name: String,
    },
    ExecuteJumpListItem(JumpListItem),
    LaunchAppAsAdmin {
        target: String,
        app_name: String,
    },
    LoadTrayAppMenu {
        surface_id: usize,
        monitor_id: String,
        is_crown: bool,
        app: BackgroundTrayApp,
        force_refresh: bool,
    },
    ExecuteTrayMenuItem {
        app: BackgroundTrayApp,
        item: TrayMenuItem,
        source: String,
    },
    OpenNativeTrayMenu {
        app: BackgroundTrayApp,
    },
}

/// Routes background commands cleanly between `aurora-bg-fast` (<50ms local ops),
/// `aurora-bg-slow` (HTTP, OCR, GIF, COM dialogs, DDC/CI discovery),
/// and `aurora-bg-search` (coalescing local file search).
#[derive(Clone)]
pub struct BgSender {
    pub fast: Sender<BgCommand>,
    pub slow: Sender<BgCommand>,
    pub search: Sender<BgCommand>,
}

impl BgSender {
    pub fn try_send(&self, cmd: BgCommand) -> Result<(), Box<TrySendError<BgCommand>>> {
        let res = match &cmd {
            BgCommand::CheckClipboard
            | BgCommand::ExtractIconPng { .. }
            | BgCommand::RefreshAudioSnapshot { .. }
            | BgCommand::SetMonitorBrightness { .. }
            | BgCommand::ReadFolderStack { .. }
            | BgCommand::LoadWidgetPhoto { .. } => self.fast.try_send(cmd),
            BgCommand::SearchFiles { .. } => self.search.try_send(cmd),
            _ => self.slow.try_send(cmd),
        };
        res.map_err(Box::new)
    }
}

#[derive(Default)]
pub struct InstalledAppIconIndex {
    by_aumid: HashMap<String, usize>,
    by_pfn: HashMap<String, usize>,
    by_launch_path: HashMap<String, usize>,
    by_name: HashMap<String, usize>,
    appsfolder_by_name: HashMap<String, String>,
    appsfolder_by_stem: HashMap<String, String>,
}

impl InstalledAppIconIndex {
    pub fn build(apps: &[InstalledAppEntry]) -> Self {
        let mut idx = Self::default();
        for (i, app) in apps.iter().enumerate() {
            let lp = app.launch_path.trim().to_ascii_lowercase();
            let an = app.name.trim().to_ascii_lowercase();
            if let Some(au) = app
                .launch_path
                .trim()
                .strip_prefix("appsfolder:")
                .or_else(|| app.launch_path.trim().strip_prefix("APPSFOLDER:"))
            {
                if !an.is_empty() {
                    idx.appsfolder_by_name.entry(an.clone()).or_insert_with(|| au.to_string());
                }
                if let Some(pfn) = au.split('!').next() {
                    if let Some(short) = pfn.split('_').next() {
                        let s_low = short.to_ascii_lowercase();
                        if s_low.len() >= 3 {
                            idx.appsfolder_by_stem.entry(s_low).or_insert_with(|| au.to_string());
                        }
                    }
                }
            }
            if app.icon_base64.is_none() {
                continue;
            }
            if !lp.is_empty() {
                idx.by_launch_path.entry(lp.clone()).or_insert(i);
                if let Some(au) = lp.strip_prefix("appsfolder:") {
                    idx.by_aumid.entry(au.to_string()).or_insert(i);
                    if let Some(pfn) = au.split('!').next() {
                        if pfn.len() >= 8 {
                            idx.by_pfn.entry(pfn.to_string()).or_insert(i);
                        }
                    }
                }
            }
            if !an.is_empty() {
                idx.by_name.entry(an).or_insert(i);
            }
        }
        idx
    }

    pub fn lookup_aumid(&self, name: &str, stem: &str) -> Option<&str> {
        let n_low = name.trim().to_ascii_lowercase();
        if !n_low.is_empty() {
            if let Some(au) = self.appsfolder_by_name.get(&n_low) {
                return Some(au.as_str());
            }
        }
        let s_low = stem.trim().to_ascii_lowercase();
        if !s_low.is_empty() {
            if let Some(au) = self.appsfolder_by_stem.get(&s_low) {
                return Some(au.as_str());
            }
        }
        None
    }
}

#[derive(Debug, Clone)]
pub struct ShelfFileMeta {
    pub exists: bool,
    pub name: String,
    pub size_label: String,
}

pub struct RuntimeState {
    pub version: String,
    pub theme_id: String,
    pub active_profile_id: String,
    pub focus_mode_enabled: bool,
    pub prefs: ShellRuntimePreferences,
    pub profiles: Vec<WorkspaceProfile>,
    pub pinned_shortcuts: Vec<PinnedShortcut>,
    pub widgets: Vec<DesktopWidgetInstance>,
    pub dock_widgets: Vec<DockWidgetConfig>,
    pub todos: Vec<TodoItem>,
    pub countdown: CountdownConfig,
    pub ai_configs: Vec<AiProviderQuotaConfig>,
    pub ai_snapshots: Vec<AiProviderQuotaSnapshot>,
    pub market: MarketSnapshot,
    pub local_ai: LocalAiStatusSnapshot,
    pub disks: Vec<DiskUsageEntry>,
    pub widget_edit_mode: bool,
    pub dock_edit_mode: bool,

    pub open_windows: Vec<AppWindowEntry>,
    pub dock_groups: Vec<DockAppGroup>,
    pub running_group_order: Vec<String>,
    pub window_seen_order: Vec<isize>,
    pub icon_png_b64: HashMap<String, String>,
    pub icon_requested: HashSet<String>,
    pub installed_apps: Vec<InstalledAppEntry>,
    pub installed_apps_index: InstalledAppIconIndex,
    pub audio: AudioStateSnapshot,
    pub media: MediaSessionSnapshot,
    pub privacy: PrivacySnapshot,
    pub metrics: SystemMetricsSnapshot,
    pub weather: WeatherSnapshot,
    pub bluetooth_devices: Vec<BluetoothBatteryDevice>,
    pub monitors: Vec<MonitorDescriptor>,
    pub monitors_brightness: Vec<ExternalMonitorBrightness>,
    pub notifications: Vec<SystemToastNotification>,
    pub notification_history_cache: Vec<SystemToastNotification>,
    pub notification_history_filtered: Option<Vec<SystemToastNotification>>,
    pub dismissed_sys_notif_ids: HashMap<i64, (i64, i64)>,
    pub sys_notif_versions: HashMap<i64, (i64, i64)>,
    pub unread_notif_count: usize,
    pub wpn_app_badges: Vec<AppWpnBadge>,
    pub wpn_app_presences: Vec<AppWpnPresence>,
    pub wpn_current_boot_id: i64,
    pub acknowledged_stale_badges: HashMap<String, (i64, i64, Option<u32>, bool)>,
    pub live_toast_unread: HashMap<String, Vec<(i64, i64)>>,
    pub tray_apps: Vec<BackgroundTrayApp>,
    pub clipboard_items: Vec<ClipboardVaultEntry>,
    pub drop_shelf_paths: Vec<String>,
    pub cached_shelf_meta: HashMap<String, ShelfFileMeta>,
    pub agenda_notes: HashMap<String, String>,
    pub scratchpad_text: String,
    pub frecency: HashMap<String, u32>,

    pub qr_share: Option<LanQrShareInfo>,
    pub qr_svg: String,
    pub qr_download_counter: Arc<AtomicUsize>,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub net_history: Vec<f32>,
    pub attention_procs: HashSet<String>,
    pub fullscreen_monitors: HashSet<String>,
    pub overlapped_monitors: HashSet<String>,

    pub wifi_enabled: bool,
    pub bluetooth_enabled: bool,
    pub weather_net_enabled: bool,
    pub metrics_tab_active: bool,
    pub awake_mode: String, // "off" | "30m" | "60m" | "indefinite"
    pub awake_until_ms: Option<u64>,
    pub focus_running: bool,
    pub focus_seconds: u32,
    pub focus_preset_mins: u32,
    pub gif_recording: bool,
    pub gif_elapsed_secs: u32,
    pub keyboard_code: String,
    pub keyboard_name: String,
    pub keyboard_hkl: String,
    pub keyboard_layouts: Vec<KeyboardLayoutInfo>,
    pub keyboard_switch_grace_until: Option<Instant>,
    pub virtual_desktop_index: i32,
    pub virtual_desktop_count: i32,
    pub latest_update: Option<ReleaseManifest>,
    pub update_status: String,
    pub update_downloading: bool,
    pub update_download_pct: u8,
    pub last_external_hwnd: isize,
    pub last_focused_by_group: HashMap<String, isize>,
    pub active_snip_mode: Option<SnipMode>,
    pub snap_overlay_active: bool,
    pub snap_hover_idx: Option<usize>,
    pub active_snap_hwnd: isize,
    pub widget_photos: HashMap<String, String>,
    pub widget_photo_keys: HashMap<String, String>,
    pub media_art_hash: u64,
    pub media_art_b64: Option<String>,
    pub media_art_key: Option<String>,
    pub icon_resolve_misses: HashSet<String>,
    pub widgets_undo_stack: Vec<Vec<DesktopWidgetInstance>>,
    pub last_widget_undo_ms: u64,
    pub bt_boot_initialized: bool,
    pub focus_completed_mins: u32,
    pub focus_goal_mins: u32,
    pub dock_popover_open_mons: HashSet<String>,
    pub dock_popover_opened_at_ms: u64,
    pub crown_stage_open: bool,
    pub crown_interactive_open: bool,
    pub surface_icon_sent: HashMap<usize, HashMap<String, u64>>,
    pub catalog_sent_surfaces: HashSet<usize>,
    pub cached_startup_enabled: bool,
    pub diag_kbd_hook_ok: bool,
    pub diag_mouse_hook_ok: bool,
    pub diag_hotkeys: Vec<(String, bool)>,
    pub diag_db_recovery: bool,
    pub diag_safe_mode: bool,
    pub diag_dock_ready_count: usize,
    pub diag_dock_total_count: usize,
    pub diag_widgets_ready: bool,
    pub diag_logs_path: String,
    pub active_jump_list_items: HashMap<String, JumpListItem>,
    pub active_jump_list_group_key: Option<String>,
    pub active_tray_menu_key: Option<String>,
    pub active_tray_menu_source: String,
    pub active_tray_menu_items: HashMap<String, TrayMenuItem>,
    pub active_tray_jump_items: HashMap<String, JumpListItem>,
    pub tray_menu_cache: HashMap<String, (Instant, TrayAppMenuSnapshot, Option<AppJumpListSnapshot>)>,
}

impl RuntimeState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        user_prefs: UserPreferencesRecord,
        prefs: ShellRuntimePreferences,
        profiles: Vec<WorkspaceProfile>,
        pinned: Vec<PinnedShortcut>,
        widgets: Vec<DesktopWidgetInstance>,
        dock_widgets: Vec<DockWidgetConfig>,
        todos: Vec<TodoItem>,
        countdown: CountdownConfig,
        ai_configs: Vec<AiProviderQuotaConfig>,
        clips: Vec<ClipboardVaultEntry>,
        drop_shelf: Vec<String>,
        agenda: HashMap<String, String>,
        scratchpad: String,
        frecency: HashMap<String, u32>,
    ) -> Self {
        let profiles = if profiles.is_empty() {
            default_workspace_profiles()
        } else {
            profiles
        };
        Self {
            version: AURORA_VERSION.into(),
            theme_id: theme_by_id(&user_prefs.active_theme_id).id,
            active_profile_id: user_prefs.active_profile_id,
            focus_mode_enabled: user_prefs.focus_mode_enabled,
            prefs,
            profiles,
            pinned_shortcuts: pinned,
            widgets,
            dock_widgets,
            todos,
            countdown,
            ai_configs,
            ai_snapshots: Vec::new(),
            market: MarketSnapshot::default(),
            local_ai: LocalAiStatusSnapshot::default(),
            disks: Vec::new(),
            widget_edit_mode: false,
            dock_edit_mode: false,
            open_windows: Vec::new(),
            dock_groups: Vec::new(),
            running_group_order: Vec::new(),
            window_seen_order: Vec::new(),
            icon_png_b64: HashMap::new(),
            icon_requested: HashSet::new(),
            installed_apps: Vec::new(),
            installed_apps_index: InstalledAppIconIndex::default(),
            audio: AudioStateSnapshot::default(),
            media: MediaSessionSnapshot::default(),
            privacy: PrivacySnapshot::default(),
            metrics: SystemMetricsSnapshot::default(),
            weather: WeatherSnapshot::default(),
            bluetooth_devices: Vec::new(),
            monitors: Vec::new(),
            monitors_brightness: Vec::new(),
            notifications: Vec::new(),
            notification_history_cache: Vec::new(),
            notification_history_filtered: None,
            dismissed_sys_notif_ids: HashMap::new(),
            sys_notif_versions: HashMap::new(),
            unread_notif_count: 0,
            wpn_app_badges: Vec::new(),
            wpn_app_presences: Vec::new(),
            wpn_current_boot_id: 0,
            acknowledged_stale_badges: HashMap::new(),
            live_toast_unread: HashMap::new(),
            tray_apps: Vec::new(),
            clipboard_items: clips,
            drop_shelf_paths: drop_shelf,
            cached_shelf_meta: HashMap::new(),
            agenda_notes: agenda,
            scratchpad_text: scratchpad,
            frecency,
            qr_share: None,
            qr_svg: String::new(),
            qr_download_counter: Arc::new(AtomicUsize::new(0)),
            cpu_history: vec![8.0; 16],
            ram_history: vec![40.0; 16],
            net_history: vec![0.0; 16],
            attention_procs: HashSet::new(),
            fullscreen_monitors: HashSet::new(),
            overlapped_monitors: HashSet::new(),
            wifi_enabled: true,
            bluetooth_enabled: true,
            weather_net_enabled: true,
            metrics_tab_active: false,
            awake_mode: "off".into(),
            awake_until_ms: None,
            focus_running: false,
            focus_seconds: 25 * 60,
            focus_preset_mins: 25,
            gif_recording: false,
            gif_elapsed_secs: 0,
            keyboard_code: "TRQ".into(),
            keyboard_name: "Türkçe Q".into(),
            keyboard_hkl: "041F041F".into(),
            keyboard_layouts: Vec::new(),
            keyboard_switch_grace_until: None,
            virtual_desktop_index: 1,
            virtual_desktop_count: 2,
            latest_update: None,
            update_status: format!("Güncel (v{AURORA_VERSION})"),
            update_downloading: false,
            update_download_pct: 0,
            last_external_hwnd: 0,
            last_focused_by_group: HashMap::new(),
            active_snip_mode: None,
            snap_overlay_active: false,
            snap_hover_idx: None,
            active_snap_hwnd: 0,
            widget_photos: HashMap::new(),
            widget_photo_keys: HashMap::new(),
            media_art_hash: 0,
            media_art_b64: None,
            media_art_key: None,
            icon_resolve_misses: HashSet::new(),
            widgets_undo_stack: Vec::new(),
            last_widget_undo_ms: 0,
            bt_boot_initialized: false,
            focus_completed_mins: 0,
            focus_goal_mins: 90,
            dock_popover_open_mons: HashSet::new(),
            dock_popover_opened_at_ms: 0,
            crown_stage_open: false,
            crown_interactive_open: false,
            surface_icon_sent: HashMap::new(),
            catalog_sent_surfaces: HashSet::new(),
            cached_startup_enabled: false,
            diag_kbd_hook_ok: false,
            diag_mouse_hook_ok: false,
            diag_hotkeys: Vec::new(),
            diag_db_recovery: false,
            diag_safe_mode: false,
            diag_dock_ready_count: 0,
            diag_dock_total_count: 0,
            diag_widgets_ready: false,
            diag_logs_path: String::new(),
            active_jump_list_items: HashMap::new(),
            active_jump_list_group_key: None,
            active_tray_menu_key: None,
            active_tray_menu_source: String::new(),
            active_tray_menu_items: HashMap::new(),
            active_tray_jump_items: HashMap::new(),
            tray_menu_cache: HashMap::new(),
        }
    }

    pub fn set_installed_apps(&mut self, apps: Vec<InstalledAppEntry>) {
        self.installed_apps_index = InstalledAppIconIndex::build(&apps);
        self.installed_apps = apps;
        self.icon_resolve_misses.clear();
    }

    pub fn set_media(&mut self, m: MediaSessionSnapshot) {
        if let Some(bytes) = m.thumbnail_bytes.as_deref().filter(|b| !b.is_empty()) {
            let hash = fnv1a_bytes(bytes);
            if hash != self.media_art_hash || self.media_art_b64.is_none() {
                use base64::Engine;
                self.media_art_hash = hash;
                self.media_art_b64 = Some(base64::engine::general_purpose::STANDARD.encode(bytes));
                self.media_art_key = Some(format!("media:{hash:016x}"));
            }
        } else {
            self.media_art_hash = 0;
            self.media_art_b64 = None;
            self.media_art_key = None;
        }
        self.media = m;
    }

    pub fn set_widget_photo(&mut self, widget_id: &str, data_uri: String) {
        let hash = fnv1a_bytes(data_uri.as_bytes());
        self.widget_photo_keys
            .insert(widget_id.to_string(), format!("wphoto:{hash:016x}"));
        self.widget_photos.insert(widget_id.to_string(), data_uri);
    }

    pub fn is_crown_expanded(&self) -> bool {
        self.crown_stage_open || self.crown_interactive_open
    }

    pub fn effective_native_taskbar_hidden(&self) -> bool {
        self.prefs.hide_native_taskbar_while_active && !self.diag_safe_mode
    }

    pub fn effective_reserve_dock_work_area_runtime(&self) -> bool {
        self.prefs.effective_reserve_pref() && !self.diag_safe_mode
    }

    pub fn refresh_weather_cmd(&self) -> BgCommand {
        BgCommand::RefreshWeather {
            city: self.prefs.weather_city.clone(),
            lat: self.prefs.weather_lat,
            lon: self.prefs.weather_lon,
        }
    }

    pub fn refresh_shelf_meta(&mut self) {
        let paths = self.drop_shelf_paths.clone();
        let mut next = HashMap::with_capacity(paths.len());
        for p in paths {
            let path = Path::new(&p);
            let exists = path.exists();
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&p)
                .to_string();
            let size_label = if exists {
                std::fs::metadata(path)
                    .map(|m| if m.is_dir() { "Klasör".into() } else { format_size(m.len()) })
                    .unwrap_or_else(|_| "Dosya".into())
            } else {
                "Bulunamadı".into()
            };
            next.insert(p, ShelfFileMeta { exists, name, size_label });
        }
        self.cached_shelf_meta = next;
    }

    pub fn push_widgets_undo(&mut self) {
        self.widgets_undo_stack.push(self.widgets.clone());
        if self.widgets_undo_stack.len() > 5 {
            self.widgets_undo_stack.remove(0);
        }
    }

    pub fn build_notification_history_apps(&self) -> Vec<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut apps: Vec<String> = Vec::new();
        for n in &self.notification_history_cache {
            let trimmed = n.app_name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_ascii_lowercase();
            if seen.insert(key) {
                apps.push(trimmed.to_string());
            }
        }
        apps.sort_by_key(|a| a.to_ascii_lowercase());
        apps
    }

    pub fn build_monitors_dto(&self) -> Vec<Value> {
        self.monitors
            .iter()
            .map(|m| {
                json!({
                    "id": m.device_id,
                    "name": m.friendly_name,
                    "isPrimary": m.is_primary,
                })
            })
            .collect()
    }

    pub fn resolve_day_night_theme_for_hour(&self, hour: u32) -> String {
        let tid = if (7..19).contains(&hour) {
            &self.prefs.day_theme_id
        } else {
            &self.prefs.night_theme_id
        };
        theme_by_id(tid).id
    }

    pub fn effective_theme(&self) -> (ThemeTokens, ThemeTokens, bool) {
        let base = theme_by_id(&self.theme_id);
        let custom = self.prefs.theme_customization(&base.id);
        let has_custom = custom.is_some_and(|c| c.has_any_override());
        let eff = base.with_customization(custom);
        (eff, base, has_custom)
    }

    pub fn eco_mode_active(&self) -> bool {
        self.prefs.eco_mode_auto_on_low_battery
            && self.metrics.battery_present
            && !self.metrics.is_charging
            && self.metrics.battery_percent <= 20
    }

    pub fn needs_ai_quota_poll(&self) -> bool {
        self.dock_widgets.iter().any(|w| w.enabled && w.kind == "ai-quota")
            || (self.prefs.widgets_enabled && self.widgets.iter().any(|w| w.kind == "ai-quota"))
    }

    pub fn needs_market_poll(&self) -> bool {
        self.dock_widgets.iter().any(|w| w.enabled && w.kind == "market")
            || (self.prefs.widgets_enabled && self.widgets.iter().any(|w| w.kind == "market"))
    }

    pub fn needs_weather_poll(&self) -> bool {
        if !self.weather_net_enabled {
            return false;
        }
        self.prefs.effective_island_idle_mode() == "glance-weather"
            || self
                .dock_widgets
                .iter()
                .any(|w| w.enabled && matches!(w.kind.as_str(), "weather" | "forecast-strip"))
            || (self.prefs.widgets_enabled
                && self
                    .widgets
                    .iter()
                    .any(|w| matches!(w.kind.as_str(), "weather" | "forecast-strip" | "daily-brief")))
    }

    pub fn needs_local_ai_or_disks_poll(&self) -> bool {
        self.prefs.widgets_enabled
            && self
                .widgets
                .iter()
                .any(|w| matches!(w.kind.as_str(), "local-ai" | "storage-net" | "system"))
    }

    pub fn needs_audio_mixer_poll(&self) -> bool {
        self.prefs.widgets_enabled && self.widgets.iter().any(|w| w.kind == "audio-mixer")
    }

    pub fn dock_needs_live_metrics(&self) -> bool {
        self.prefs.effective_island_idle_mode() == "system-pulse"
            || self
                .dock_widgets
                .iter()
                .any(|w| w.enabled && (w.kind == "system" || w.kind == "network"))
            || (self.prefs.widgets_enabled
                && self
                    .widgets
                    .iter()
                    .any(|w| w.kind == "system" || w.kind == "storage-net"))
    }

    /// Resolves a broken, stale, or WindowsApps-sandboxed shortcut path against the live
    /// filesystem reconstructor AND the `installed_apps` COM AppsFolder + Start Menu catalog.
    pub fn resolve_launch_fallback(
        &self,
        raw_path: &str,
        display_name: &str,
        aumid: Option<&str>,
    ) -> Option<String> {
        let trimmed = raw_path.trim();
        let is_sandbox = is_windows_apps_sandbox_path(trimmed);

        // 1. If we already know the exact MSIX/Store AUMID and the target is sandbox-blocked or empty, use COM AUMID!
        if let Some(au) = aumid.map(str::trim).filter(|s| !s.is_empty()) {
            if trimmed.is_empty() || is_sandbox {
                return Some(format!("appsfolder:{au}"));
            }
        }

        // 2. Deterministic filesystem reconstruction for backslash-stripped paths (e.g. `C:UsersLenovo...`)
        if !trimmed.is_empty() && !is_sandbox {
            if let Some(repaired) = repair_corrupted_windows_path(trimmed) {
                if !is_windows_apps_sandbox_path(&repaired) {
                    return Some(repaired);
                }
            }
        }

        // 3. Cross-match against the 300-item installed apps catalog (preferring appsfolder:<AUMID> for Store apps)
        let norm_key = normalize_group_key(trimmed, display_name);
        let disp_low = display_name.trim().to_ascii_lowercase();
        let stripped_raw = trimmed.replace(['\\', '/'], "").to_ascii_lowercase();

        let mut best: Option<(u8, String)> = None;
        for app in &self.installed_apps {
            let lp = app.launch_path.trim();
            if lp.is_empty() || is_windows_apps_sandbox_path(lp) {
                continue;
            }
            let an = app.name.trim().to_ascii_lowercase();
            let lp_low = lp.to_ascii_lowercase();
            let lp_stripped = lp.replace(['\\', '/'], "").to_ascii_lowercase();

            let mut score = 0u8;
            if !stripped_raw.is_empty() && stripped_raw.len() >= 10 && lp_stripped == stripped_raw {
                score = 100;
            } else if !disp_low.is_empty() && an == disp_low {
                score = if lp_low.starts_with("appsfolder:") { 96 } else { 94 };
            } else if !norm_key.is_empty() && norm_key.len() >= 3 {
                let app_key = normalize_group_key(lp, &app.name);
                if app_key == norm_key {
                    score = if lp_low.starts_with("appsfolder:") { 88 } else { 85 };
                } else if an.contains(&norm_key) || (!disp_low.is_empty() && an.contains(&disp_low)) {
                    score = 72;
                }
            }
            if score > 0 {
                let is_better = best.as_ref().is_none_or(|(bs, _)| score > *bs);
                if is_better {
                    best = Some((score, lp.to_string()));
                }
            }
        }
        best.map(|(_, path)| path)
    }

    /// Startup & catalog-load self-healer for `PinnedShortcuts` in `aurora.db`.
    /// Repairs backslash-stripped paths (like `C:UsersLenovo...`) and upgrades sandbox-blocked
    /// `\WindowsApps\...\*.exe` pins to native COM `appsfolder:<AUMID>` targets automatically!
    pub fn heal_pinned_shortcuts(&mut self) -> Vec<(String, String, String)> {
        let mut repaired = Vec::new();
        let snapshot = self.pinned_shortcuts.clone();
        for (idx, pin) in snapshot.iter().enumerate() {
            let cur = pin.executable_path.trim();
            let is_protocol = cur.starts_with("appsfolder:")
                || cur.starts_with("APPSFOLDER:")
                || cur.starts_with("reveal:")
                || cur.starts_with("shell:")
                || cur.starts_with("ms-")
                || cur.starts_with("http://")
                || cur.starts_with("https://");
            if is_protocol || is_rejected_launch_path(cur) {
                continue;
            }
            let is_bare_cmd = !cur.is_empty() && !cur.contains(':') && !cur.contains('\\') && !cur.contains('/');
            if is_bare_cmd {
                continue;
            }
            let exe_part = cur.split('|').next().unwrap_or(cur).trim();
            let needs_heal = exe_part.is_empty()
                || is_windows_apps_sandbox_path(exe_part)
                || !Path::new(exe_part).exists();
            if !needs_heal {
                continue;
            }
            if let Some(fixed) = self.resolve_launch_fallback(exe_part, &pin.display_name, None) {
                if !fixed.eq_ignore_ascii_case(cur) {
                    repaired.push((pin.display_name.clone(), cur.to_string(), fixed.clone()));
                    self.pinned_shortcuts[idx].executable_path = fixed;
                }
            }
        }
        repaired
    }

    pub fn reset_surface_icon_cache(&mut self, surface_id: usize) {
        self.surface_icon_sent.remove(&surface_id);
        self.catalog_sent_surfaces.remove(&surface_id);
    }

    pub fn clear_dock_icon_caches(&mut self) {
        self.surface_icon_sent.retain(|&sid, _| sid == 0 || sid == 100);
        self.catalog_sent_surfaces.retain(|&sid| sid == 0 || sid == 100);
    }

    pub fn is_sys_notif_dismissed(&self, id: i64) -> bool {
        let Some(dis_ver) = self.dismissed_sys_notif_ids.get(&id) else {
            return false;
        };
        self.sys_notif_versions
            .get(&id)
            .is_none_or(|cur_ver| cur_ver == dis_ver)
    }

    pub fn build_catalog_json_for_surface(&mut self, surface_id: usize) -> String {
        self.catalog_sent_surfaces.insert(surface_id);
        let mut icon_delta = serde_json::Map::new();
        let apps: Vec<Value> = self
            .installed_apps
            .iter()
            .map(|a| {
                let icon_key = format!("app:{}", a.id);
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &icon_key,
                    a.icon_base64.as_deref(),
                    &mut icon_delta,
                );
                json!({
                    "id": a.id,
                    "name": a.name,
                    "path": a.launch_path,
                    "category": a.category,
                    "keywords": a.keywords,
                    "kind": a.kind,
                    "iconKey": icon_key,
                    "icon": icon,
                })
            })
            .collect();

        let themes = build_themes_catalog_dto();

        json!({
            "type": "catalog",
            "installedApps": apps,
            "themes": themes,
            "frecency": self.frecency,
            "iconCacheDelta": icon_delta,
        })
        .to_string()
    }

    #[allow(dead_code)]
    pub fn build_catalog_json(&mut self) -> String {
        self.build_catalog_json_for_surface(0)
    }

    fn build_theme_dto(&self) -> Value {
        let (eff, base, has_custom) = self.effective_theme();
        let ratio = contrast_ratio(&eff.colors.text_primary, &eff.colors.surface1);
        let accent_ink = pick_readable_ink(&eff.colors.accent_primary);
        json!({
            "id": eff.id,
            "displayName": eff.display_name,
            "visualStyle": eff.visual_style.as_str(),
            "styleTag": eff.visual_style.style_tag_tr(),
            "colorMode": if eff.color_mode == ColorMode::Light { "Light" } else { "Dark" },
            "surfaceOpacity": eff.surface_opacity,
            "radiusSm": eff.radius_item,
            "radiusMd": eff.radius_card,
            "radiusLg": eff.radius_shell,
            "shadowIntensity": eff.shadow_intensity,
            "hasCustomColors": has_custom,
            "contrastRatio": ratio,
            "meetsWcagAA": ratio >= 4.5,
            "colors": {
                "canvas": eff.colors.canvas,
                "surface1": eff.colors.surface1,
                "surface2": eff.colors.surface2,
                "surface3": eff.colors.surface3,
                "surfaceElevated": eff.colors.surface_elevated,
                "textPrimary": eff.colors.text_primary,
                "textSecondary": eff.colors.text_secondary,
                "textDisabled": eff.colors.text_disabled,
                "borderSubtle": eff.colors.border_subtle,
                "borderStrong": eff.colors.border_strong,
                "accentPrimary": eff.colors.accent_primary,
                "accentSecondary": eff.colors.accent_secondary,
                "accentInk": accent_ink,
                "stateSuccess": eff.colors.state_success,
                "stateWarning": eff.colors.state_warning,
                "stateDanger": eff.colors.state_danger,
                "stateInfo": eff.colors.state_info,
            },
            "defaultColors": {
                "surface1": base.colors.surface1,
                "surface2": base.colors.surface2,
                "textPrimary": base.colors.text_primary,
                "accentPrimary": base.colors.accent_primary,
                "accentSecondary": base.colors.accent_secondary,
                "surfaceOpacity": base.surface_opacity,
            }
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn resolve_icon(
        &self,
        key: &str,
        display_name: &str,
        exe_path: &str,
        aumid: Option<&str>,
    ) -> Option<&str> {
        resolve_icon_from_indexed(
            &self.icon_png_b64,
            &self.installed_apps,
            &self.installed_apps_index,
            key,
            display_name,
            exe_path,
            aumid,
        )
    }

    fn map_groups_dto_for_surface(
        &mut self,
        surface_id: usize,
        filter_monitor_id: Option<&str>,
        icon_delta: &mut serde_json::Map<String, Value>,
    ) -> Vec<Value> {
        let groups = if let Some(mid) = filter_monitor_id {
            build_dock_groups_ordered(
                &self.pinned_shortcuts,
                &self.open_windows,
                Some(mid),
                &self.running_group_order,
                &self.window_seen_order,
            )
        } else {
            self.dock_groups.clone()
        };
        let app_badges = compute_dock_group_badges_with_muted(
            &groups,
            &self.wpn_app_badges,
            &self.live_toast_unread,
            &self.acknowledged_stale_badges,
            &self.prefs.muted_notification_apps,
        );
        let app_presences = if self.prefs.dock_presence_badges_enabled {
            compute_dock_group_presences(&groups, &self.wpn_app_presences, &self.privacy)
        } else {
            HashMap::new()
        };
        groups
            .iter()
            .filter(|g| g.is_pinned || !g.windows.is_empty())
            .map(|g| {
                let (notif_count, notif_dot) =
                    app_badges.get(&g.group_key).copied().unwrap_or((0, false));
                let presence = app_presences.get(&g.group_key).copied();
                let progress = g
                    .windows
                    .iter()
                    .find_map(|w| extract_title_progress_percent(&w.title))
                    .unwrap_or(0);
                let wins: Vec<Value> = g
                    .windows
                    .iter()
                    .map(|w| {
                        json!({
                            "hwnd": w.hwnd,
                            "title": w.title,
                            "processName": w.process_name,
                            "isActive": w.is_active,
                            "isTopMost": w.is_top_most,
                        })
                    })
                    .collect();
                let icon_raw = resolve_icon_from_indexed_cached(
                    &self.icon_png_b64,
                    &self.installed_apps,
                    &self.installed_apps_index,
                    &mut self.icon_resolve_misses,
                    &g.group_key,
                    &g.display_name,
                    &g.executable_path,
                    g.aumid.as_deref(),
                );
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &g.group_key,
                    icon_raw,
                    icon_delta,
                );
                let matched_audio = if !g.windows.is_empty() {
                    self.audio.app_sessions.iter().find(|s| {
                        g.windows.iter().any(|w| w.process_id == s.process_id)
                            || (!s.process_name.is_empty()
                                && normalize_group_key(&s.process_name, "") == g.group_key)
                    })
                } else {
                    None
                };
                json!({
                    "key": g.group_key,
                    "pinId": g.pin_id,
                    "displayName": g.display_name,
                    "executablePath": g.executable_path,
                    "aumid": g.aumid,
                    "isPinned": g.is_pinned,
                    "hasActive": g.has_active,
                    "hasAttention": g.needs_attention,
                    "notifCount": notif_count,
                    "notifDot": notif_dot,
                    "presence": presence.map(|p| p.as_key()),
                    "presenceLabel": presence.map(|p| p.label_tr()),
                    "progress": progress,
                    "iconKey": g.group_key,
                    "icon": icon,
                    "audioPid": matched_audio.map(|s| s.process_id),
                    "audioVolume": matched_audio.map(|s| s.volume_percent),
                    "audioMuted": matched_audio.is_some_and(|s| s.is_muted),
                    "windows": wins,
                })
            })
            .collect()
    }

    fn clock_and_short_date(&self) -> (String, String) {
        use chrono::Datelike;
        let now = chrono::Local::now();
        let clock_str = if self.prefs.show_clock_seconds {
            now.format("%H:%M:%S").to_string()
        } else {
            now.format("%H:%M").to_string()
        };
        let months = [
            "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
        ];
        let short_date = format!(
            "{:02} {}",
            now.day(),
            months[(now.month().saturating_sub(1) as usize).min(11)]
        );
        (clock_str, short_date)
    }

    fn build_media_dto_for_surface(
        &mut self,
        surface_id: usize,
        icon_delta: &mut serde_json::Map<String, Value>,
    ) -> Option<Value> {
        if self.media.has_session && !self.media.title.is_empty() {
            let art_key = self.media_art_key.clone();
            let art_inline = if let (Some(k), Some(b64)) =
                (art_key.as_deref(), self.media_art_b64.as_deref())
            {
                emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    k,
                    Some(b64),
                    icon_delta,
                )
            } else {
                None
            };
            Some(json!({
                "app": self.media.app_name,
                "title": self.media.title,
                "artist": self.media.artist,
                "isPlaying": self.media.is_playing,
                "artworkKey": art_key,
                "artwork": art_inline,
                "positionSecs": self.media.position_secs,
                "durationSecs": self.media.duration_secs,
                "timelineUpdatedMs": self.media.timeline_updated_ms,
                "canSeek": self.media.can_seek,
            }))
        } else {
            None
        }
    }

    pub fn build_keyboard_dto(&self) -> Value {
        json!({
            "code": self.keyboard_code,
            "name": self.keyboard_name,
            "hklHex": self.keyboard_hkl,
            "layouts": self.keyboard_layouts,
        })
    }

    fn build_battery_dto(&self) -> Value {
        json!({
            "present": self.metrics.battery_present,
            "percent": self.metrics.battery_percent,
            "charging": self.metrics.is_charging,
            "status": if !self.metrics.battery_present {
                "AC Güç"
            } else if self.metrics.is_charging {
                "Şarj Oluyor"
            } else {
                "Pil Modu"
            },
        })
    }

    fn build_bt_devices_dto(&self) -> Vec<Value> {
        self.bluetooth_devices
            .iter()
            .take(6)
            .map(|d| {
                json!({
                    "id": d.id,
                    "name": d.name,
                    "percent": d.battery_percent,
                    "hasBattery": d.has_battery,
                    "connected": d.is_connected,
                    "category": d.category,
                    "source": "Bluetooth",
                })
            })
            .collect()
    }

    fn build_monitor_brightness_dto(&self) -> Vec<Value> {
        self.monitors_brightness
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, m)| {
                json!({
                    "id": m.id,
                    "name": m.name,
                    "percent": m.brightness_percent,
                    "isInternal": m.is_internal,
                    "isPrimary": i == 0,
                })
            })
            .collect()
    }

    fn build_audio_outputs_dto(&self) -> Vec<Value> {
        self.audio
            .outputs
            .iter()
            .take(6)
            .map(|o| {
                let short: String = if o.name.chars().count() > 26 {
                    format!("{}…", o.name.chars().take(25).collect::<String>())
                } else {
                    o.name.clone()
                };
                json!({
                    "id": o.id,
                    "name": short,
                    "fullName": o.name,
                    "isDefault": o.is_default,
                })
            })
            .collect()
    }

    fn build_audio_inputs_dto(&self) -> Vec<Value> {
        self.audio
            .inputs
            .iter()
            .take(6)
            .map(|i| {
                let short: String = if i.name.chars().count() > 26 {
                    format!("{}…", i.name.chars().take(25).collect::<String>())
                } else {
                    i.name.clone()
                };
                json!({
                    "id": i.id,
                    "name": short,
                    "fullName": i.name,
                    "isDefault": i.is_default,
                })
            })
            .collect()
    }

    fn build_mic_dto(&self) -> Value {
        json!({
            "supported": self.audio.mic_supported,
            "muted": self.audio.is_mic_muted,
            "volume": self.audio.mic_volume_percent,
            "name": if self.audio.default_input_name.is_empty() {
                "Mikrofon"
            } else {
                self.audio.default_input_name.as_str()
            },
            "deviceId": self.audio.default_input_id,
            "btGuarded": self.audio.mic_bt_hfp_guarded,
        })
    }

    fn build_audio_sessions_dto(&self) -> Vec<Value> {
        self.audio
            .app_sessions
            .iter()
            .take(8)
            .map(|s| {
                json!({
                    "pid": s.process_id,
                    "name": s.display_name,
                    "volume": s.volume_percent,
                    "muted": s.is_muted,
                    "routedDeviceId": s.routed_device_id.as_deref().unwrap_or(""),
                })
            })
            .collect()
    }

    fn build_weather_dto(&self) -> Value {
        let hourly: Vec<Value> = self
            .weather
            .hourly_forecast
            .iter()
            .take(8)
            .map(|h| {
                json!({
                    "hour": h.hour,
                    "tempC": h.temp_c,
                    "summary": h.summary,
                })
            })
            .collect();
        json!({
            "live": self.weather.valid && self.weather_net_enabled,
            "city": self.weather.city,
            "temp": self.weather.temp_c.round(),
            "feelsLikeC": self.weather.feels_like_c,
            "windKmh": self.weather.wind_kmh,
            "humidityPct": self.weather.humidity_pct,
            "summary": self.weather.condition_tr,
            "hourlyForecast": hourly,
        })
    }

    fn build_profiles_dto(&self) -> Vec<Value> {
        self.profiles
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.name,
                    "active": p.id == self.active_profile_id,
                    "themeId": p.theme_id,
                    "focusModeEnabled": p.focus_mode_enabled,
                    "dockMode": p.dock_mode,
                    "widgetsEnabled": p.widgets_enabled,
                    "description": p.description,
                })
            })
            .collect()
    }

    fn build_shelf_dto_for_surface(
        &mut self,
        surface_id: usize,
        icon_delta: &mut serde_json::Map<String, Value>,
    ) -> Vec<Value> {
        self.drop_shelf_paths
            .iter()
            .filter_map(|p| {
                let meta = self.cached_shelf_meta.get(p);
                let exists = meta.map(|m| m.exists).unwrap_or(true);
                if !exists {
                    return None;
                }
                let name = meta
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| {
                        Path::new(p)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(p)
                            .to_string()
                    });
                let size_label = meta
                    .map(|m| m.size_label.clone())
                    .unwrap_or_else(|| "Dosya".into());
                let icon_key = format!("shelf:{p}");
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &icon_key,
                    self.icon_png_b64.get(p).map(String::as_str),
                    icon_delta,
                );
                Some(json!({
                    "name": name,
                    "path": p,
                    "sizeLabel": size_label,
                    "iconKey": icon_key,
                    "icon": icon,
                }))
            })
            .collect()
    }

    fn build_clipboard_dto(&self, limit: usize) -> Vec<Value> {
        self.clipboard_items
            .iter()
            .take(limit)
            .map(|c| {
                let short_text: String = if c.kind == "text" {
                    c.text_content.chars().take(200).collect()
                } else {
                    String::new()
                };
                json!({
                    "id": c.id,
                    "kind": c.kind,
                    "preview": c.preview_text,
                    "text": short_text,
                })
            })
            .collect()
    }

    fn build_desktop_clipboard_dto(&self) -> Vec<Value> {
        self.build_clipboard_dto(5)
    }

    fn build_notifications_dto(&self, limit: usize) -> Vec<Value> {
        self.notifications
            .iter()
            .filter(|n| {
                !is_notification_app_muted(
                    &self.prefs.muted_notification_apps,
                    &n.app_name,
                    &n.primary_id,
                ) && !self.is_sys_notif_dismissed(n.notification_id)
            })
            .take(limit)
            .map(|n| {
                json!({
                    "id": format!("sys-{}", n.notification_id),
                    "app": n.app_name,
                    "appId": n.primary_id,
                    "title": n.title,
                    "body": n.body,
                    "time": n.arrived_at_utc,
                    "isSystem": true,
                })
            })
            .collect()
    }

    fn build_trays_dto_for_surface(
        &mut self,
        surface_id: usize,
        limit: usize,
        icon_delta: &mut serde_json::Map<String, Value>,
    ) -> Vec<Value> {
        self.tray_apps
            .iter()
            .take(limit)
            .map(|a| {
                let stem = Path::new(&a.executable_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                let icon_key = if stem.is_empty() { a.id.as_str() } else { stem.as_str() };
                let aumid = if is_windows_apps_sandbox_path(&a.executable_path) {
                    self.installed_apps_index.lookup_aumid(&a.name, &stem)
                } else {
                    None
                };
                let native_icon = a.tray_icon_b64.as_deref().filter(|s| !s.is_empty());
                let icon_raw = native_icon.or_else(|| {
                    resolve_icon_from_indexed_cached(
                        &self.icon_png_b64,
                        &self.installed_apps,
                        &self.installed_apps_index,
                        &mut self.icon_resolve_misses,
                        icon_key,
                        &a.name,
                        &a.executable_path,
                        aumid,
                    )
                });
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    icon_key,
                    icon_raw,
                    icon_delta,
                );
                let local_exe = resolve_tray_local_exe_path(a);
                let can_run_as_admin = local_exe.is_some();
                let can_reveal_location = local_exe.is_some();
                let pin_target = tray_app_pin_target_from_parts(&self.installed_apps, a);
                let can_pin = pin_target.is_some();
                let is_pinned = tray_app_is_pinned_from_parts(
                    &self.pinned_shortcuts,
                    a,
                    pin_target.as_deref(),
                );
                let is_muted = tray_app_is_muted_from_slice(
                    &self.prefs.muted_notification_apps,
                    a,
                );
                json!({
                    "key": a.id,
                    "name": a.name,
                    "subtitle": if a.subtitle.is_empty() { "Arka Plan" } else { a.subtitle.as_str() },
                    "tooltip": a.tooltip,
                    "memoryMb": a.memory_mb,
                    "canQuit": true,
                    "isPromoted": a.is_promoted,
                    "hasNativeTrayIcon": a.has_native_tray_icon,
                    "iconKey": icon_key,
                    "icon": icon,
                    "canRunAsAdmin": can_run_as_admin,
                    "canRevealLocation": can_reveal_location,
                    "canPin": can_pin,
                    "isPinned": is_pinned,
                    "isMuted": is_muted,
                })
            })
            .collect()
    }

    fn build_dock_open_windows_dto(
        &mut self,
        surface_id: usize,
        filter_monitor_id: Option<&str>,
        icon_delta: &mut serde_json::Map<String, Value>,
    ) -> Vec<Value> {
        self.open_windows
            .iter()
            .filter(|w| {
                filter_monitor_id.is_none_or(|mid| {
                    w.monitor_device_id.is_empty() || w.monitor_device_id.eq_ignore_ascii_case(mid)
                })
            })
            .take(24)
            .map(|w| {
                let key = normalize_group_key(&w.process_name, &w.title);
                let icon_raw = resolve_icon_from_indexed_cached(
                    &self.icon_png_b64,
                    &self.installed_apps,
                    &self.installed_apps_index,
                    &mut self.icon_resolve_misses,
                    &key,
                    &w.process_name,
                    &w.executable_path,
                    w.aumid.as_deref(),
                );
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &key,
                    icon_raw,
                    icon_delta,
                );
                json!({
                    "hwnd": w.hwnd,
                    "title": w.title,
                    "processName": w.process_name,
                    "isTopMost": w.is_top_most,
                    "isActive": w.is_active,
                    "monitorId": w.monitor_device_id,
                    "iconKey": key,
                    "icon": icon,
                })
            })
            .collect()
    }

    #[allow(dead_code)]
    fn build_pinned_shortcuts_dto(&self, limit: usize) -> Vec<Value> {
        self.pinned_shortcuts
            .iter()
            .take(limit)
            .map(|p| {
                let stem = Path::new(&p.executable_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&p.display_name)
                    .to_ascii_lowercase();
                let aumid = p
                    .executable_path
                    .strip_prefix("appsfolder:")
                    .or_else(|| p.executable_path.strip_prefix("APPSFOLDER:"));
                let icon = self.resolve_icon(&stem, &p.display_name, &p.executable_path, aumid);
                json!({
                    "id": p.id,
                    "name": p.display_name,
                    "path": p.executable_path,
                    "iconKey": stem,
                    "icon": icon,
                })
            })
            .collect()
    }

    fn build_pinned_shortcuts_dto_for_surface(
        &mut self,
        surface_id: usize,
        limit: usize,
        icon_delta: &mut serde_json::Map<String, Value>,
    ) -> Vec<Value> {
        self.pinned_shortcuts
            .iter()
            .take(limit)
            .map(|p| {
                let stem = Path::new(&p.executable_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&p.display_name)
                    .to_ascii_lowercase();
                let aumid = p
                    .executable_path
                    .strip_prefix("appsfolder:")
                    .or_else(|| p.executable_path.strip_prefix("APPSFOLDER:"));
                let icon_raw = resolve_icon_from_indexed_cached(
                    &self.icon_png_b64,
                    &self.installed_apps,
                    &self.installed_apps_index,
                    &mut self.icon_resolve_misses,
                    &stem,
                    &p.display_name,
                    &p.executable_path,
                    aumid,
                );
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &stem,
                    icon_raw,
                    icon_delta,
                );
                json!({
                    "id": p.id,
                    "name": p.display_name,
                    "path": p.executable_path,
                    "iconKey": stem,
                    "icon": icon,
                })
            })
            .collect()
    }

    pub fn build_dock_state_json_for_surface(
        &mut self,
        surface_id: usize,
        mon_id: &str,
        is_primary: bool,
        now_ms: u64,
    ) -> String {
        let mut icon_delta = serde_json::Map::new();
        let mode = self.prefs.effective_dock_mode();
        let filter = self.prefs.per_monitor_window_filter.then_some(mon_id);
        let (clock_str, short_date) = self.clock_and_short_date();
        let folders: Vec<Value> = effective_dock_folders(self.prefs.dock_folder_paths.as_deref())
            .into_iter()
            .map(|p| {
                json!({
                    "path": p,
                    "name": friendly_folder_name(&p),
                })
            })
            .collect();
        let awake_active = self.awake_mode != "off";
        let awake_short = match self.awake_mode.as_str() {
            "indefinite" => "Süresiz".to_string(),
            "30m" | "60m" => {
                let rem = self.awake_until_ms.map(|u| u.saturating_sub(now_ms) / 60_000 + 1).unwrap_or(30);
                format!("{rem} dk")
            }
            _ => "Kapalı".to_string(),
        };
        let total_focus_secs = self.focus_preset_mins.clamp(5, 120).saturating_mul(60);
        let tray_apps_dto = self.build_trays_dto_for_surface(surface_id, 32, &mut icon_delta);
        let groups_dto = self.map_groups_dto_for_surface(surface_id, filter, &mut icon_delta);
        let open_windows_dto = self.build_dock_open_windows_dto(surface_id, filter, &mut icon_delta);
        let media_dto = self.build_media_dto_for_surface(surface_id, &mut icon_delta);
        let mut payload = json!({
            "monitorId": mon_id,
            "isPrimary": is_primary,
            "clock": clock_str,
            "shortDate": short_date,
            "keyboard": self.build_keyboard_dto(),
            "showClockSeconds": self.prefs.show_clock_seconds,
            "dockAutoHide": mode == "AutoHide",
            "dockMode": mode,
            "dockBarLayout": self.prefs.effective_dock_bar_layout(),
            "dockDensity": self.prefs.effective_dock_density(),
            "dockEdge": self.prefs.effective_dock_edge(),
            "dockScalePercent": self.prefs.dock_scale_percent,
            "dockOffsetPercent": self.prefs.dock_offset_percent,
            "reserveDockWorkArea": self.effective_reserve_dock_work_area_runtime(),
            "dockDodged": mode == "SmartDodge" && self.overlapped_monitors.contains(mon_id),
            "smartTidy": self.prefs.smart_tidy_enabled,
            "dockMagnification": self.prefs.dock_magnification_percent,
            "dwmLivePreview": self.prefs.dwm_live_preview_enabled,
            "showDockStatusCluster": self.prefs.effective_show_dock_status(),
            "dockHubStyle": self.prefs.effective_dock_hub_style(),
            "dockHoverStyle": self.prefs.effective_dock_hover_style(),
            "cornerRadiusPreset": self.prefs.effective_corner_radius_preset(),
            "dockStartStyle": self.prefs.effective_dock_start_style(),
            "dockSilhouette": self.prefs.effective_dock_silhouette(),
            "dockIndicatorStyle": self.prefs.effective_dock_indicator_style(),
            "shellArchitecture": self.prefs.effective_shell_architecture(),
            "islandStyle": self.prefs.effective_island_style(),
            "islandIdleMode": self.prefs.effective_island_idle_mode(),
            "islandBtPopin": self.prefs.island_bt_popin,
            "islandPrivacyGuard": self.prefs.island_privacy_guard,
            "notificationMode": self.prefs.effective_notification_mode(),
            "focusStats": {
                "completedMins": self.focus_completed_mins,
                "goalMins": self.focus_goal_mins,
            },
            "ecoModeAuto": self.prefs.eco_mode_auto_on_low_battery,
            "ecoModeActive": self.eco_mode_active(),
            "dockWidgets": self.dock_widgets,
            "dockEditMode": self.dock_edit_mode,
            "dockEmptyWheelAction": self.prefs.effective_empty_wheel_action(),
            "dockEmptyDblClickAction": self.prefs.effective_empty_dblclick_action(),
            "dockEmptyMidClickAction": self.prefs.effective_empty_midclick_action(),
            "dockScrubGestures": self.prefs.dock_scrub_gestures_enabled,
            "dockPerAppAudio": self.prefs.dock_per_app_audio_enabled,
            "dockPresenceBadges": self.prefs.dock_presence_badges_enabled,
            "widgetsEnabled": self.prefs.widgets_enabled,
            "widgetEditMode": self.widget_edit_mode,
            "crownVisibilityMode": self.prefs.effective_crown_visibility_mode(),
            "privacy": {
                "camera": self.privacy.camera_active,
                "mic": self.privacy.mic_active,
                "cameraApps": self.privacy.camera_apps,
                "micApps": self.privacy.mic_apps,
                "micBlocked": self.privacy.mic_privacy_blocked,
            },
            "virtualDesktop": {
                "index": self.virtual_desktop_index,
                "count": self.virtual_desktop_count,
                "name": format!("Masaüstü {}", self.virtual_desktop_index),
            },
            "aiSnapshots": self.ai_snapshots,
            "aiConfigs": self.ai_configs,
            "weather": self.build_weather_dto(),
            "weatherLocation": {
                "city": self.prefs.weather_city,
                "lat": self.prefs.weather_lat,
                "lon": self.prefs.weather_lon,
            },
            "activeProfileId": self.active_profile_id,
            "profiles": self.build_profiles_dto(),
            "mutedNotificationApps": self.prefs.muted_notification_apps,
            "metrics": {
                "cpu": self.metrics.cpu_percent.round(),
                "ramPct": self.metrics.ram_percent.round(),
                "rxKbps": (self.metrics.net_down_mbps * 125.0).round(),
                "txKbps": (self.metrics.net_up_mbps * 125.0).round(),
                "netDownMbps": self.metrics.net_down_mbps,
                "netUpMbps": self.metrics.net_up_mbps,
                "cpuHist": self.cpu_history.iter().rev().take(12).rev().copied().collect::<Vec<_>>(),
                "ramHist": self.ram_history.iter().rev().take(12).rev().copied().collect::<Vec<_>>(),
            },
            "focus": {
                "running": self.focus_running,
                "seconds": self.focus_seconds,
                "totalSeconds": total_focus_secs,
                "durationSecs": total_focus_secs,
                "label": format!("{:02}:{:02}", self.focus_seconds / 60, self.focus_seconds % 60),
            },
            "market": self.market,
            "latestClip": self.clipboard_items.first().map(|c| json!({
                "id": c.id,
                "kind": c.kind,
                "preview": c.preview_text,
            })),
            "clipboard": self.build_clipboard_dto(15),
            "todos": self.todos,
            "countdown": self.countdown,
            "trayCount": self.tray_apps.len(),
            "trayApps": tray_apps_dto,
            "dockFolders": folders,
            "audio": {
                "volume": self.audio.master_volume_percent,
                "muted": self.audio.is_master_muted,
                "device": self.audio.default_output_name,
            },
            "audioOutputs": self.build_audio_outputs_dto(),
            "audioInputs": self.build_audio_inputs_dto(),
            "audioSessions": self.build_audio_sessions_dto(),
            "mic": self.build_mic_dto(),
            "wifi": {
                "on": self.wifi_enabled,
                "status": if self.wifi_enabled { "Bağlı" } else { "Kapalı" },
            },
            "bluetooth": {
                "on": self.bluetooth_enabled,
                "status": if self.bluetooth_enabled { "Aktif" } else { "Kapalı" },
            },
            "quietHours": self.focus_mode_enabled,
            "awake": {
                "active": awake_active,
                "mode": self.awake_mode,
                "shortLabel": awake_short,
            },
            "battery": self.build_battery_dto(),
            "btDevices": self.build_bt_devices_dto(),
            "monitorBrightness": self.build_monitor_brightness_dto(),
            "media": media_dto,
            "unreadNotifCount": self.unread_notif_count,
            "notifications": self.build_notifications_dto(8),
            "agendaNotes": self.agenda_notes,
            "theme": self.build_theme_dto(),
            "openWindows": open_windows_dto,
            "groups": groups_dto,
            "iconCacheDelta": icon_delta,
        });
        if !self.catalog_sent_surfaces.contains(&surface_id) {
            if let Some(obj) = payload.as_object_mut() {
                obj.insert("themes".into(), json!(build_themes_catalog_dto()));
            }
        }
        json!({ "type": "state", "payload": payload }).to_string()
    }

    #[allow(dead_code)]
    pub fn build_dock_state_json(&mut self, mon_id: &str, is_primary: bool, now_ms: u64) -> String {
        self.build_dock_state_json_for_surface(1, mon_id, is_primary, now_ms)
    }

    pub fn build_widgets_state_json(&mut self) -> String {
        let mut icon_delta = serde_json::Map::new();
        let (clock_str, short_date) = self.clock_and_short_date();
        let total_focus_secs = self.focus_preset_mins.clamp(5, 120).saturating_mul(60);
        let pinned_dto = self.build_pinned_shortcuts_dto_for_surface(100, 12, &mut icon_delta);
        let shelf_dto = self.build_shelf_dto_for_surface(100, &mut icon_delta);
        let media_dto = self.build_media_dto_for_surface(100, &mut icon_delta);
        let mut photo_keys = serde_json::Map::new();
        let photo_entries: Vec<(String, String, String)> = self
            .widget_photos
            .iter()
            .map(|(wid, uri)| {
                let key = self
                    .widget_photo_keys
                    .get(wid)
                    .cloned()
                    .unwrap_or_else(|| format!("wphoto:{:016x}", fnv1a_bytes(uri.as_bytes())));
                (wid.clone(), key, uri.clone())
            })
            .collect();
        for (wid, key, uri) in photo_entries {
            let _ = emit_cached_icon(
                &mut self.surface_icon_sent,
                100,
                &key,
                Some(uri.as_str()),
                &mut icon_delta,
            );
            photo_keys.insert(wid, Value::String(key));
        }
        let payload = json!({
            "theme": self.build_theme_dto(),
            "shellArchitecture": self.prefs.effective_shell_architecture(),
            "cornerRadiusPreset": self.prefs.effective_corner_radius_preset(),
            "clock": clock_str,
            "shortDate": short_date,
            "keyboard": self.build_keyboard_dto(),
            "showClockSeconds": self.prefs.show_clock_seconds,
            "media": media_dto,
            "battery": self.build_battery_dto(),
            "btDevices": self.build_bt_devices_dto(),
            "audio": {
                "volume": self.audio.master_volume_percent,
                "muted": self.audio.is_master_muted,
                "device": self.audio.default_output_name,
            },
            "audioOutputs": self.build_audio_outputs_dto(),
            "audioSessions": self.build_audio_sessions_dto(),
            "clipboard": self.build_desktop_clipboard_dto(),
            "focusStats": {
                "completedMins": self.focus_completed_mins,
                "goalMins": self.focus_goal_mins,
            },
            "widgetPhotoKeys": photo_keys,
            "metrics": {
                "cpu": self.metrics.cpu_percent.round(),
                "ramPct": self.metrics.ram_percent.round(),
                "ramUsed": (self.metrics.ram_used_gb * 10.0).round() / 10.0,
                "ramTotal": self.metrics.ram_total_gb.round(),
                "rxKbps": (self.metrics.net_down_mbps * 125.0).round(),
                "txKbps": (self.metrics.net_up_mbps * 125.0).round(),
                "netDownMbps": self.metrics.net_down_mbps,
                "netUpMbps": self.metrics.net_up_mbps,
                "cpuHist": self.cpu_history,
                "ramHist": self.ram_history,
                "netHist": self.net_history,
            },
            "weather": self.build_weather_dto(),
            "weatherLocation": {
                "city": self.prefs.weather_city,
                "lat": self.prefs.weather_lat,
                "lon": self.prefs.weather_lon,
            },
            "agendaNotes": self.agenda_notes,
            "scratchpad": self.scratchpad_text,
            "focus": {
                "running": self.focus_running,
                "seconds": self.focus_seconds,
                "totalSeconds": total_focus_secs,
                "durationSecs": total_focus_secs,
                "label": format!("{:02}:{:02}", self.focus_seconds / 60, self.focus_seconds % 60),
            },
            "pinnedShortcuts": pinned_dto,
            "dropShelf": shelf_dto,
            "widgets": self.widgets,
            "widgetsMonitorId": self.prefs.widgets_monitor_id,
            "monitors": self.build_monitors_dto(),
            "widgetsLocked": self.prefs.widgets_locked,
            "widgetEditMode": self.widget_edit_mode,
            "widgetsSnapGrid": self.prefs.widgets_snap_grid,
            "canUndoWidgets": !self.widgets_undo_stack.is_empty(),
            "ecoModeActive": self.eco_mode_active(),
            "aiConfigs": self.ai_configs,
            "aiSnapshots": self.ai_snapshots,
            "todos": self.todos,
            "countdown": self.countdown,
            "market": self.market,
            "localAi": self.local_ai,
            "disks": self.disks,
            "iconCacheDelta": icon_delta,
        });
        json!({ "type": "state", "payload": payload }).to_string()
    }

    pub fn build_crown_state_json_for_surface(
        &mut self,
        surface_id: usize,
        mon_id: &str,
        mon_count: usize,
        native_tb_hidden: bool,
        now_ms: u64,
    ) -> String {
        let mut icon_delta = serde_json::Map::new();
        let now = chrono::Local::now();
        let clock_str = if self.prefs.show_clock_seconds {
            now.format("%H:%M:%S").to_string()
        } else {
            now.format("%H:%M").to_string()
        };
        let months = [
            "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
        ];
        use chrono::Datelike;
        let short_date = format!(
            "{:02} {}",
            now.day(),
            months[(now.month().saturating_sub(1) as usize).min(11)]
        );

        let profiles = self.build_profiles_dto();
        let active_prof_name = self
            .profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Kişisel".into());

        let open_wins: Vec<Value> = self
            .open_windows
            .iter()
            .take(18)
            .map(|w| {
                let key = normalize_group_key(&w.process_name, &w.title);
                let icon_raw = resolve_icon_from_indexed_cached(
                    &self.icon_png_b64,
                    &self.installed_apps,
                    &self.installed_apps_index,
                    &mut self.icon_resolve_misses,
                    &key,
                    &w.process_name,
                    &w.executable_path,
                    w.aumid.as_deref(),
                );
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &key,
                    icon_raw,
                    &mut icon_delta,
                );
                json!({
                    "hwnd": w.hwnd,
                    "title": w.title,
                    "processName": w.process_name,
                    "isTopMost": w.is_top_most,
                    "isActive": w.is_active,
                    "monitorId": w.monitor_device_id,
                    "iconKey": key,
                    "icon": icon,
                })
            })
            .collect();

        let active_win = self
            .open_windows
            .iter()
            .find(|w| w.is_active)
            .or_else(|| self.open_windows.iter().find(|w| w.hwnd == self.last_external_hwnd))
            .or_else(|| self.open_windows.first())
            .cloned()
            .map(|w| {
                let key = normalize_group_key(&w.process_name, &w.title);
                let icon_raw = resolve_icon_from_indexed_cached(
                    &self.icon_png_b64,
                    &self.installed_apps,
                    &self.installed_apps_index,
                    &mut self.icon_resolve_misses,
                    &key,
                    &w.process_name,
                    &w.executable_path,
                    w.aumid.as_deref(),
                );
                let icon = emit_cached_icon(
                    &mut self.surface_icon_sent,
                    surface_id,
                    &key,
                    icon_raw,
                    &mut icon_delta,
                );
                json!({
                    "hwnd": w.hwnd,
                    "title": w.title,
                    "processName": w.process_name,
                    "isTopMost": w.is_top_most,
                    "iconKey": key,
                    "icon": icon,
                })
            });

        let vd_list: Vec<Value> = (1..=self.virtual_desktop_count.max(1))
            .map(|i| {
                json!({
                    "index": i,
                    "name": format!("Masaüstü {i}"),
                    "current": i == self.virtual_desktop_index,
                })
            })
            .collect();

        let notifs = self.build_notifications_dto(10);

        let shelf = self.build_shelf_dto_for_surface(surface_id, &mut icon_delta);
        let crown_open = self.is_crown_expanded();

        let trays = if crown_open {
            self.build_trays_dto_for_surface(surface_id, 64, &mut icon_delta)
        } else {
            Vec::new()
        };
        let pinned_dto = self.build_pinned_shortcuts_dto_for_surface(surface_id, 18, &mut icon_delta);

        let clips: Vec<Value> = if crown_open {
            self.clipboard_items
                .iter()
                .take(40)
                .map(|c| {
                    let short_text: String = if c.kind == "text" {
                        c.text_content.chars().take(400).collect()
                    } else {
                        String::new()
                    };
                    json!({
                        "id": c.id,
                        "kind": c.kind,
                        "preview": c.preview_text,
                        "text": short_text,
                        "thumb": c.thumb_base64,
                        "width": c.image_width,
                        "height": c.image_height,
                        "sourceApp": c.source_app,
                        "pinned": c.is_pinned,
                        "time": c.last_copied_utc,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let bt_devs: Vec<Value> = self
            .bluetooth_devices
            .iter()
            .take(6)
            .map(|d| {
                json!({
                    "id": d.id,
                    "name": d.name,
                    "percent": d.battery_percent,
                    "hasBattery": d.has_battery,
                    "connected": d.is_connected,
                    "category": d.category,
                    "source": "Bluetooth",
                })
            })
            .collect();

        let mon_bri: Vec<Value> = self
            .monitors_brightness
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, m)| {
                json!({
                    "id": m.id,
                    "name": m.name,
                    "percent": m.brightness_percent,
                    "isInternal": m.is_internal,
                    "isPrimary": i == 0,
                })
            })
            .collect();

        let audio_outputs = self.build_audio_outputs_dto();
        let audio_inputs = self.build_audio_inputs_dto();

        let audio_sessions = self.build_audio_sessions_dto();

        let top_procs: Vec<Value> = self
            .metrics
            .top_processes
            .iter()
            .map(|tp| {
                json!({
                    "pid": tp.pid,
                    "name": tp.name,
                    "displayName": tp.name,
                    "memoryMb": tp.memory_mb,
                    "instances": 1,
                })
            })
            .collect();

        let qr_downloads = self
            .qr_download_counter
            .load(std::sync::atomic::Ordering::Relaxed);
        let qr_dto = self.qr_share.as_ref().map(|q| {
            json!({
                "url": q.url,
                "name": q.file_name,
                "size": q.size_label,
                "svg": self.qr_svg,
                "downloads": qr_downloads,
            })
        });

        let media_dto = self.build_media_dto_for_surface(surface_id, &mut icon_delta);

        let awake_active = self.awake_mode != "off";
        let (awake_short, awake_full) = match self.awake_mode.as_str() {
            "indefinite" => ("Süresiz".to_string(), "Süresiz Uyanık".to_string()),
            "30m" | "60m" => {
                let rem_min = self
                    .awake_until_ms
                    .map(|u| u.saturating_sub(now_ms) / 60_000 + 1)
                    .unwrap_or(30);
                (format!("{rem_min} dk"), format!("{rem_min} dakika uyanık"))
            }
            _ => ("Kapalı".to_string(), "Uyku Normal".to_string()),
        };

        let internal_bri = self
            .monitors_brightness
            .iter()
            .find(|m| m.is_internal)
            .or_else(|| self.monitors_brightness.first());

        let payload = json!({
            "monitorId": mon_id,
            "monitorCount": mon_count,
            "clock": clock_str,
            "shortDate": short_date,
            "keyboard": self.build_keyboard_dto(),
            "virtualDesktop": {
                "index": self.virtual_desktop_index,
                "count": self.virtual_desktop_count,
                "name": format!("Masaüstü {}", self.virtual_desktop_index),
                "list": vd_list,
            },
            "unreadNotifCount": self.unread_notif_count,
            "dockMode": self.prefs.effective_dock_mode(),
            "dockBarLayout": self.prefs.effective_dock_bar_layout(),
            "dockDensity": self.prefs.effective_dock_density(),
            "dockEdge": self.prefs.effective_dock_edge(),
            "dockScalePercent": self.prefs.dock_scale_percent,
            "dockOffsetPercent": self.prefs.dock_offset_percent,
            "reserveDockWorkArea": self.effective_reserve_dock_work_area_runtime(),
            "crownVisibilityMode": self.prefs.effective_crown_visibility_mode(),
            "showDockStatusCluster": self.prefs.effective_show_dock_status(),
            "dockHubStyle": self.prefs.effective_dock_hub_style(),
            "dockHoverStyle": self.prefs.effective_dock_hover_style(),
            "cornerRadiusPreset": self.prefs.effective_corner_radius_preset(),
            "dockStartStyle": self.prefs.effective_dock_start_style(),
            "dockSilhouette": self.prefs.effective_dock_silhouette(),
            "dockIndicatorStyle": self.prefs.effective_dock_indicator_style(),
            "shellArchitecture": self.prefs.effective_shell_architecture(),
            "islandStyle": self.prefs.effective_island_style(),
            "islandIdleMode": self.prefs.effective_island_idle_mode(),
            "islandBtPopin": self.prefs.island_bt_popin,
            "islandPrivacyGuard": self.prefs.island_privacy_guard,
            "focusStats": {
                "completedMins": self.focus_completed_mins,
                "goalMins": self.focus_goal_mins,
            },
            "ecoModeAuto": self.prefs.eco_mode_auto_on_low_battery,
            "ecoModeActive": self.eco_mode_active(),
            "dockWidgets": self.dock_widgets,
            "dockEditMode": self.dock_edit_mode,
            "dockEmptyWheelAction": self.prefs.effective_empty_wheel_action(),
            "dockEmptyDblClickAction": self.prefs.effective_empty_dblclick_action(),
            "dockEmptyMidClickAction": self.prefs.effective_empty_midclick_action(),
            "dockScrubGestures": self.prefs.dock_scrub_gestures_enabled,
            "dockPerAppAudio": self.prefs.dock_per_app_audio_enabled,
            "dockPresenceBadges": self.prefs.dock_presence_badges_enabled,
            "autoDayNightTheme": self.prefs.auto_day_night_theme,
            "dayThemeId": self.prefs.day_theme_id,
            "nightThemeId": self.prefs.night_theme_id,
            "widgetsEnabled": self.prefs.widgets_enabled,
            "widgetsLocked": self.prefs.widgets_locked,
            "widgetsMonitorId": self.prefs.widgets_monitor_id,
            "monitors": self.build_monitors_dto(),
            "widgetEditMode": self.widget_edit_mode,
            "widgets": self.widgets,
            "todos": self.todos,
            "countdown": self.countdown,
            "market": self.market,
            "localAi": self.local_ai,
            "disks": self.disks,
            "aiConfigs": self.ai_configs,
            "aiSnapshots": self.ai_snapshots,
            "pinnedShortcuts": pinned_dto,
            "hardwareOsdEnabled": self.prefs.hardware_osd_enabled,
            "altDragEnabled": self.prefs.alt_drag_enabled,
            "showClockSeconds": self.prefs.show_clock_seconds,
            "snapZonesEnabled": self.prefs.snap_zones_enabled,
            "snapZonePreset": self.prefs.effective_snap_preset(),
            "version": self.version,
            "updateStatus": self.update_status,
            "updateAvailable": self.latest_update.is_some(),
            "updateLatestVersion": self.latest_update.as_ref().map(|u| u.version.as_str()),
            "updateReleaseNotes": self.latest_update.as_ref().map(|u| u.release_notes.as_str()).unwrap_or(""),
            "updateDownloadUrl": self.latest_update.as_ref().map(|u| u.download_url.as_str()),
            "updateDownloading": self.update_downloading,
            "updateDownloadPercent": self.update_download_pct,
            "autoCheckUpdatesEnabled": self.prefs.auto_check_updates_enabled,
            "repoUrl": "https://github.com/MuharremDidici/ProjectAurora",
            "awake": {
                "active": awake_active,
                "mode": self.awake_mode,
                "shortLabel": awake_short,
                "fullLabel": awake_full,
            },
            "showOnboarding": !self.prefs.onboarding_completed,
            "profileName": active_prof_name,
            "nativeTaskbarHidden": native_tb_hidden && !self.diag_safe_mode,
            "dockAutoHide": self.prefs.dock_auto_hide,
            "perMonitorFilter": self.prefs.per_monitor_window_filter,
            "smartTidy": self.prefs.smart_tidy_enabled,
            "dockMagnification": self.prefs.dock_magnification_percent,
            "crownPinned": self.prefs.crown_pinned,
            "dwmLivePreview": self.prefs.dwm_live_preview_enabled,
            "sysNotifBridge": self.prefs.system_notification_bridge_enabled,
            "notificationMode": self.prefs.effective_notification_mode(),
            "winKeyOmni": self.prefs.win_key_opens_omni_search,
            "omniHotkeyPreset": self.prefs.omni_hotkey_preset,
            "quietHours": self.focus_mode_enabled,
            "startupEnabled": self.cached_startup_enabled,
            "scratchpad": if crown_open { self.scratchpad_text.as_str() } else { "" },
            "scratchpadHasContent": !self.scratchpad_text.trim().is_empty(),
            "clipboard": clips,
            "clipboardCount": self.clipboard_items.len(),
            "clipboardAutoPaste": self.prefs.clipboard_auto_paste_enabled,
            "btDevices": bt_devs,
            "monitorBrightness": mon_bri,
            "privacy": {
                "camera": self.privacy.camera_active,
                "mic": self.privacy.mic_active,
                "cameraApps": self.privacy.camera_apps,
                "micApps": self.privacy.mic_apps,
                "micBlocked": self.privacy.mic_privacy_blocked,
            },
            "qrShare": qr_dto,
            "gifRec": {
                "recording": self.gif_recording,
                "elapsed": self.gif_elapsed_secs,
            },
            "topProcesses": top_procs,
            "agendaNotes": if crown_open { json!(self.agenda_notes) } else { json!({}) },
            "agendaNotesCount": self.agenda_notes.len(),
            "dropShelf": shelf,
            "trayApps": trays,
            "trayCount": self.tray_apps.len(),
            "focus": {
                "running": self.focus_running,
                "seconds": self.focus_seconds,
                "totalSeconds": self.focus_preset_mins.clamp(5, 120).saturating_mul(60),
                "durationSecs": self.focus_preset_mins.clamp(5, 120).saturating_mul(60),
                "label": format!("{:02}:{:02}", self.focus_seconds / 60, self.focus_seconds % 60),
            },
            "theme": self.build_theme_dto(),
            "profiles": profiles,
            "activeWindow": active_win,
            "openWindows": open_wins,
            "audio": {
                "volume": self.audio.master_volume_percent,
                "muted": self.audio.is_master_muted,
                "device": self.audio.default_output_name,
            },
            "audioOutputs": audio_outputs,
            "audioInputs": audio_inputs,
            "mic": self.build_mic_dto(),
            "perAppRoutingSupported": self.audio.per_app_routing_supported,
            "audioSessions": audio_sessions,
            "brightness": {
                "supported": internal_bri.is_some(),
                "value": internal_bri.map(|m| m.brightness_percent).unwrap_or(80),
            },
            "battery": {
                "present": self.metrics.battery_present,
                "percent": self.metrics.battery_percent,
                "charging": self.metrics.is_charging,
                "status": if !self.metrics.battery_present {
                    "AC Güç"
                } else if self.metrics.is_charging {
                    "Şarj Oluyor"
                } else {
                    "Pil Modu"
                },
            },
            "wifi": {
                "on": self.wifi_enabled,
                "status": if self.wifi_enabled { "Bağlı" } else { "Kapalı" },
            },
            "bluetooth": {
                "on": self.bluetooth_enabled,
                "status": if self.bluetooth_enabled { "Aktif" } else { "Kapalı" },
            },
            "media": media_dto,
            "metrics": {
                "cpu": self.metrics.cpu_percent.round(),
                "ramPct": self.metrics.ram_percent.round(),
                "ramUsed": (self.metrics.ram_used_gb * 10.0).round() / 10.0,
                "ramTotal": self.metrics.ram_total_gb.round(),
                "gpuName": "Direct3D 11 Hardware",
                "rxKbps": (self.metrics.net_down_mbps * 125.0).round(),
                "txKbps": (self.metrics.net_up_mbps * 125.0).round(),
                "netDownMbps": self.metrics.net_down_mbps,
                "netUpMbps": self.metrics.net_up_mbps,
                "cpuHist": self.cpu_history,
                "ramHist": self.ram_history,
                "netHist": self.net_history,
            },
            "weather": self.build_weather_dto(),
            "weatherLocation": {
                "city": self.prefs.weather_city,
                "lat": self.prefs.weather_lat,
                "lon": self.prefs.weather_lon,
            },
            "notifications": notifs,
            "mutedNotificationApps": self.prefs.muted_notification_apps,
            "widgetsSnapGrid": self.prefs.widgets_snap_grid,
            "canUndoWidgets": !self.widgets_undo_stack.is_empty(),
            "notificationHistory": if crown_open {
                self.notification_history_filtered
                    .as_deref()
                    .unwrap_or(&self.notification_history_cache)
                    .iter()
                    .map(notification_history_dto)
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            },
            "notificationHistoryCount": self.notification_history_cache.len(),
            "notificationHistoryApps": self.build_notification_history_apps(),
            "diagnostics": {
                "kbdHookOk": self.diag_kbd_hook_ok,
                "mouseHookOk": self.diag_mouse_hook_ok,
                "hotkeys": self.diag_hotkeys.iter().map(|(label, ok)| json!({
                    "label": label,
                    "ok": ok,
                })).collect::<Vec<_>>(),
                "dbRecovery": self.diag_db_recovery,
                "safeMode": self.diag_safe_mode,
                "nativeTaskbarSuppressed": native_tb_hidden && !self.diag_safe_mode,
                "dockReadyCount": self.diag_dock_ready_count,
                "dockTotalCount": self.diag_dock_total_count,
                "widgetsReady": self.diag_widgets_ready,
                "logsPath": self.diag_logs_path,
            },
            "iconCacheDelta": icon_delta,
        });

        json!({ "type": "state", "payload": payload }).to_string()
    }

    #[allow(dead_code)]
    pub fn build_crown_state_json(
        &mut self,
        mon_id: &str,
        mon_count: usize,
        native_tb_hidden: bool,
        now_ms: u64,
    ) -> String {
        self.build_crown_state_json_for_surface(0, mon_id, mon_count, native_tb_hidden, now_ms)
    }
}

pub struct BridgeEnv<'a> {
    pub state: &'a mut RuntimeState,
    pub crown: &'a mut WebViewOverlaySurface,
    pub docks: &'a mut [WebViewOverlaySurface],
    pub widgets_surface: &'a mut Option<WebViewOverlaySurface>,
    pub prefs_store: &'a ShellPreferencesStore,
    pub widgets_store: &'a WidgetsLayoutStore,
    pub aurora_db: &'a AuroraDb,
    pub clip_db: &'a ClipboardVaultDb,
    pub aux_store: &'a AuxiliaryStateStore,
    pub logger: &'a PrivacySafeLogger,
    pub appbar: &'a mut NativeAppBarManager,
    pub audio: &'a mut CoreAudioController,
    pub qr_server: &'a mut LanQrShareServer,
    pub dwm_preview: &'a mut Option<DwmLivePreviewWindow>,
    pub bg_tx: &'a BgSender,
    pub gif_stop_flag: &'a mut Option<Arc<AtomicBool>>,
    pub should_exit: &'a mut bool,
    pub needs_taskbar_sync: &'a mut bool,
    pub needs_bounds_sync: &'a mut bool,
    pub needs_hotkey_sync: &'a mut bool,
    pub needs_widgets_sync: &'a mut bool,
    pub needs_state_push: &'a mut bool,
    pub crown_ready: bool,
    pub dock_ready: &'a HashSet<usize>,
    pub popup_opened_at_ms: &'a mut u64,
    pub peek_tray_until_ms: &'a mut u64,
    pub tray_probe_guard_until_ms: &'a mut u64,
    pub pending_tray_probes: &'a Arc<AtomicUsize>,
    pub now_ms: u64,
}

impl<'a> BridgeEnv<'a> {
    pub fn post_toast(&self, title: &str, body: &str, notif_id: Option<&str>) {
        let j = json!({
            "type": "toast",
            "title": title,
            "body": body,
            "notificationId": notif_id.unwrap_or(""),
        })
        .to_string();
        self.crown.post_json(&j);
    }

    pub fn post_osd(&self, kind: &str, label: &str, value_text: &str, percent: Option<u8>, active: bool, duration_ms: u32) {
        if !self.state.prefs.hardware_osd_enabled {
            return;
        }
        let j = json!({
            "type": "osdHud",
            "kind": kind,
            "label": label,
            "valueText": value_text,
            "percent": percent,
            "active": active,
            "durationMs": duration_ms,
        })
        .to_string();
        self.crown.post_json(&j);
    }

    fn save_prefs(&self) {
        self.prefs_store.save(&self.state.prefs);
    }

    fn save_widgets(&self) {
        self.widgets_store.save(&WidgetsPersistenceDoc {
            widgets: self.state.widgets.clone(),
            ai_configs: self.state.ai_configs.clone(),
            dock_widgets: self.state.dock_widgets.clone(),
            dock_widgets_schema_ver: aurora_storage::CURRENT_DOCK_WIDGETS_SCHEMA_VER,
            todos: self.state.todos.clone(),
            countdown: self.state.countdown.clone(),
        });
    }

    fn save_user_prefs(&self) {
        self.aurora_db.save_user_preferences(&UserPreferencesRecord {
            active_theme_id: self.state.theme_id.clone(),
            active_profile_id: self.state.active_profile_id.clone(),
            focus_mode_enabled: self.state.focus_mode_enabled,
            reduced_motion: false,
        });
    }
}

fn str_prop<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn i64_prop(v: &Value, key: &str, def: i64) -> i64 {
    v.get(key)
        .and_then(|x| {
            x.as_i64()
                .or_else(|| x.as_f64().map(|f| f.round() as i64))
                .or_else(|| x.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        })
        .unwrap_or(def)
}

fn f64_prop(v: &Value, key: &str, def: f64) -> f64 {
    v.get(key).and_then(|x| x.as_f64()).unwrap_or(def)
}

fn bool_prop(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

/// Bulletproof Dock app launcher (v5.0):
/// - Prefers native COM `appsfolder:<AUMID>` for Store/MSIX/WindowsApps apps.
/// - Passes saved `PinnedShortcut.arguments`.
/// - Falls back to filesystem backslash-reconstruction + `installed_apps` catalog lookup
///   and automatically heals corrupted DB pins in-place!
/// - Logs & shows an actionable toast if a target genuinely no longer exists.
fn launch_dock_group_reliably(env: &mut BridgeEnv<'_>, g: &DockAppGroup) {
    let saved_args = g
        .pin_id
        .as_deref()
        .and_then(|pid| env.state.pinned_shortcuts.iter().find(|p| p.id == pid))
        .or_else(|| {
            env.state
                .pinned_shortcuts
                .iter()
                .find(|p| normalize_group_key(&p.executable_path, &p.display_name) == g.group_key)
        })
        .map(|p| p.arguments.clone())
        .unwrap_or_default();

    let primary_target = if (g.executable_path.trim().is_empty()
        || is_windows_apps_sandbox_path(&g.executable_path))
        && g.aumid.as_deref().is_some_and(|a| !a.trim().is_empty())
    {
        format!("appsfolder:{}", g.aumid.as_deref().unwrap_or("").trim())
    } else {
        g.executable_path.trim().to_string()
    };

    if !primary_target.is_empty() && launch_target_with_args(&primary_target, &saved_args).is_ok() {
        return;
    }

    // Automatic fallback + live pin self-healing
    if let Some(resolved) = env.state.resolve_launch_fallback(
        &g.executable_path,
        &g.display_name,
        g.aumid.as_deref(),
    ) {
        if launch_target_with_args(&resolved, &saved_args).is_ok() {
            let mut db_dirty = false;
            for p in &mut env.state.pinned_shortcuts {
                let matches = g.pin_id.as_deref() == Some(p.id.as_str())
                    || normalize_group_key(&p.executable_path, &p.display_name) == g.group_key;
                if matches && !p.executable_path.eq_ignore_ascii_case(&resolved) {
                    p.executable_path = resolved.clone();
                    db_dirty = true;
                }
            }
            if db_dirty {
                env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                env.logger.info(
                    "LAUNCH",
                    "PIN_HEALED_ON_CLICK",
                    &format!("Repaired pin '{}' -> {}", g.display_name, resolved),
                );
            }
            return;
        }
    }

    env.logger.warn(
        "LAUNCH",
        "LAUNCH_FAILED",
        &format!(
            "Failed to launch '{}' (target='{}', aumid={:?})",
            g.display_name, g.executable_path, g.aumid
        ),
    );
    env.post_toast(
        "Uygulama Açılamadı",
        &format!(
            "{} başlatılamadı. Kısayol taşınmış olabilir; sağ tıklayıp yeniden sabitleyebilirsiniz.",
            g.display_name
        ),
        None,
    );
}

fn release_crown_interactive(env: &mut BridgeEnv<'_>) {
    env.crown.release_interactive();
    env.state.crown_interactive_open = false;
}

/// Complete 128-action command router matching `Coordinator.MessageRouter.cs` 1:1!
pub fn handle_bridge_action(
    env: &mut BridgeEnv<'_>,
    source_mon_id: &str,
    msg: &Value,
    dropped_files: &[String],
) {
    let action = str_prop(msg, "action");

    // Drag-and-drop file handlers from WebView2 AdditionalObjects
    if !dropped_files.is_empty() {
        match action {
            "dropFolderToStack" => {
                let mut added = false;
                let list = env.state.prefs.dock_folder_paths.get_or_insert_with(Vec::new);
                for p in dropped_files {
                    if Path::new(p).is_dir() && !list.iter().any(|e| e.eq_ignore_ascii_case(p)) {
                        list.push(p.clone());
                        added = true;
                    }
                }
                if added {
                    env.save_prefs();
                    env.post_toast("Dock Klasörü Eklendi", "Sürüklenen klasör alt Dock'a sabitlendi.", None);
                    *env.needs_state_push = true;
                }
                return;
            }
            "dropOnDockApp" => {
                let key = str_prop(msg, "key");
                if let Some(g) = env.state.dock_groups.iter().find(|g| g.group_key == key) {
                    if let Some(w) = g.windows.first() {
                        focus_window(w.hwnd);
                    }
                }
                return;
            }
            _ => {
                let zone = str_prop(msg, "zone");
                if zone == "qr" {
                    if let Some(first) = dropped_files.first() {
                        start_qr_for_path(env, first);
                    }
                    *env.needs_state_push = true;
                    return;
                }
                if zone == "zip" || zone == "convert" {
                    let desktop = user_known_folder("Desktop");
                    let out = desktop.join(format!("Aurora-Paket-{}.zip", chrono::Local::now().format("%H%M%S")));
                    if let Ok(sz) = zip_shelf_files(dropped_files, &out) {
                        env.post_toast("ZIP Oluşturuldu", &format!("Masaüstüne kaydedildi ({})", format_size(sz)), None);
                    }
                    return;
                }
                for p in dropped_files {
                    if !env.state.drop_shelf_paths.contains(p) {
                        env.state.drop_shelf_paths.insert(0, p.clone());
                    }
                }
                env.state.drop_shelf_paths.truncate(16);
                env.aux_store.save_drop_shelf(&env.state.drop_shelf_paths);
                env.post_toast("Süper Rafa Eklendi", &format!("{} dosya rafa alındı.", dropped_files.len()), None);
                *env.needs_state_push = true;
                return;
            }
        }
    }

    match action {
        // ── Focus & Overlay Coordination ──
        "requestInteractiveFocus" => {
            *env.popup_opened_at_ms = env.now_ms;
            let was_open = env.state.is_crown_expanded();
            env.state.crown_interactive_open = true;
            env.crown.focus_and_activate();
            if !was_open {
                *env.needs_state_push = true;
            }
        }
        "releaseInteractiveFocus" => {
            env.state.crown_interactive_open = false;
            env.crown.release_interactive_to(env.state.last_external_hwnd);
        }
        "setDockPopoverState" => {
            let open = bool_prop(msg, "open");
            if open {
                if env.state.dock_popover_open_mons.is_empty() {
                    env.state.dock_popover_opened_at_ms = env.now_ms;
                    let _ = env
                        .bg_tx
                        .try_send(BgCommand::RefreshAudioSnapshot {
                            include_sessions: true,
                            allow_bt_hfp_mic: env.state.privacy.mic_active,
                        });
                }
                env.state
                    .dock_popover_open_mons
                    .insert(source_mon_id.to_string());
            } else {
                env.state.dock_popover_open_mons.remove(source_mon_id);
                if let Some(d) = env
                    .docks
                    .iter_mut()
                    .find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id))
                {
                    if d.is_interactive() {
                        d.release_interactive();
                    }
                }
            }
        }
        "setCrownStageState" => {
            let was_open = env.state.crown_stage_open;
            let open = bool_prop(msg, "open");
            env.state.crown_stage_open = open;
            if open && !was_open {
                let _ = env
                    .bg_tx
                    .try_send(BgCommand::RefreshAudioSnapshot {
                        include_sessions: true,
                        allow_bt_hfp_mic: env.state.privacy.mic_active,
                    });
                *env.needs_state_push = true;
            }
        }
        "openOmni" => {
            *env.popup_opened_at_ms = env.now_ms;
            env.state.crown_interactive_open = true;
            env.crown.focus_and_activate();
            env.crown.post_json(r#"{"type":"toggleOmni"}"#);
            *env.needs_state_push = true;
        }
        "openTray" => {
            *env.popup_opened_at_ms = env.now_ms;
            env.state.crown_interactive_open = true;
            env.crown.focus_and_activate();
            env.crown.post_json(r#"{"type":"toggleTray"}"#);
            *env.needs_state_push = true;
        }
        "setMetricsActive" => {
            env.state.metrics_tab_active = bool_prop(msg, "active");
        }
        "completeOnboarding" => {
            env.state.prefs.onboarding_completed = true;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "requestDockFocus" => {
            if let Some(d) = env.docks.iter_mut().find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id)) {
                d.focus_for_inline_input();
            }
        }
        "releaseDockFocus" => {
            if let Some(d) = env.docks.iter_mut().find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id)) {
                d.release_inline_input_to(env.state.last_external_hwnd);
            }
        }
        "requestWidgetFocus" => {
            if let Some(ws) = env.widgets_surface.as_mut() {
                ws.focus_for_inline_input();
            }
        }
        "releaseWidgetFocus" => {
            if let Some(ws) = env.widgets_surface.as_mut() {
                ws.release_inline_input();
            }
        }

        // ── v4.0 Panel Routing (Start, Quick Controls, Calendar/Notifications, Tools, Settings, Widget Gallery) ──
        "openStartHub" => {
            if str_prop(msg, "target") == "dock" {
                if let Some(d) = env.docks.iter_mut().find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id)) {
                    d.focus_for_inline_input();
                    d.post_json(r#"{"type":"toggleOmni"}"#);
                }
            } else {
                *env.popup_opened_at_ms = env.now_ms;
                env.state.crown_interactive_open = true;
                env.crown.focus_and_activate();
                env.crown.post_json(r#"{"type":"toggleOmni"}"#);
                *env.needs_state_push = true;
            }
        }
        "openQuickControls" => {
            if env.state.prefs.effective_show_dock_status() && !env.docks.is_empty() && str_prop(msg, "target") != "crown" {
                release_crown_interactive(env);
                env.docks[0].post_json(r#"{"type":"toggleQuickControls"}"#);
            } else {
                *env.popup_opened_at_ms = env.now_ms;
                env.state.crown_interactive_open = true;
                env.crown.focus_and_activate();
                env.crown.post_json(r#"{"type":"openCrownDeck","tab":"control"}"#);
                *env.needs_state_push = true;
            }
        }
        "openCalendar" => {
            if env.state.prefs.effective_show_dock_status() && !env.docks.is_empty() {
                release_crown_interactive(env);
                env.docks[0].post_json(r#"{"type":"toggleCalNotif","tab":"calendar"}"#);
            } else {
                *env.popup_opened_at_ms = env.now_ms;
                env.state.crown_interactive_open = true;
                env.crown.focus_and_activate();
                env.crown.post_json(r#"{"type":"toggleCalendar"}"#);
                *env.needs_state_push = true;
            }
        }
        "openNotifications" => {
            if env.state.prefs.effective_notification_mode() != "aurora-mirror" {
                release_crown_interactive(env);
                open_windows_notification_center();
            } else if env.state.prefs.effective_show_dock_status() && !env.docks.is_empty() && str_prop(msg, "target") != "crown" {
                release_crown_interactive(env);
                env.docks[0].post_json(r#"{"type":"toggleCalNotif","tab":"notifications"}"#);
            } else {
                *env.popup_opened_at_ms = env.now_ms;
                env.state.crown_interactive_open = true;
                env.crown.focus_and_activate();
                env.crown.post_json(r#"{"type":"toggleNotif"}"#);
                *env.needs_state_push = true;
            }
        }
        "openWindowsNotifications" => {
            release_crown_interactive(env);
            open_windows_notification_center();
        }
        "setNotificationMode" => {
            let mode = if str_prop(msg, "mode") == "aurora-mirror" {
                "aurora-mirror"
            } else {
                "windows-native"
            };
            env.state.prefs.notification_mode = mode.into();
            env.state.prefs.system_notification_bridge_enabled = mode == "aurora-mirror";
            if mode == "windows-native" {
                env.state.unread_notif_count = 0;
            }
            env.save_prefs();
            *env.needs_state_push = true;
            let desc = if mode == "aurora-mirror" {
                "Aurora Bildirim Yansıtma Açık"
            } else {
                "Windows 11 Yerel Bildirimler (Çift Bildirim Yok)"
            };
            env.post_toast("Bildirim Yönetimi", desc, None);
        }
        "openToolsHub" => {
            *env.popup_opened_at_ms = env.now_ms;
            env.state.crown_interactive_open = true;
            env.crown.focus_and_activate();
            let tab = str_prop(msg, "tab");
            let j = json!({ "type": "openTools", "tab": if tab.is_empty() { "shelf" } else { tab } }).to_string();
            env.crown.post_json(&j);
            *env.needs_state_push = true;
        }
        "openSettings" => {
            *env.popup_opened_at_ms = env.now_ms;
            env.state.crown_interactive_open = true;
            env.crown.focus_and_activate();
            let sec = str_prop(msg, "section");
            let j = json!({ "type": "openSettings", "section": if sec.is_empty() { "appearance" } else { sec } }).to_string();
            env.crown.post_json(&j);
            *env.needs_state_push = true;
        }
        "openWidgetGallery" => {
            *env.popup_opened_at_ms = env.now_ms;
            env.state.crown_interactive_open = true;
            env.crown.focus_and_activate();
            env.crown.post_json(r#"{"type":"openSettings","section":"widgets"}"#);
            *env.needs_state_push = true;
        }

        // ── v4.0 1-Click Experience Presets & Fine-Grained Customization ──
        "applyExperiencePreset" => {
            let preset = str_prop(msg, "preset");
            match preset {
                "windows-familiar" => {
                    env.state.prefs.dock_visibility_mode = Some("AlwaysVisible".into());
                    env.state.prefs.dock_auto_hide = false;
                    env.state.prefs.reserve_dock_work_area = Some(true);
                    env.state.prefs.dock_bar_layout = "Split3Zone".into();
                    env.state.prefs.dock_density = "Standard".into();
                    env.state.prefs.dock_edge = "Bottom".into();
                    env.state.prefs.smart_tidy_enabled = false;
                    env.state.prefs.show_dock_status_cluster = Some(true);
                    env.state.prefs.crown_visibility_mode = "Dynamic".into();
                    env.state.prefs.dock_hub_style = "cards".into();
                    env.state.prefs.dock_hover_style = "lift".into();
                    env.state.prefs.corner_radius_preset = "modern".into();
                    env.state.prefs.dock_silhouette = "fixed".into();
                    env.state.prefs.dock_start_style = "icon".into();
                    env.state.prefs.dock_indicator_style = "pill".into();
                    env.state.prefs.win_key_opens_omni_search = true;
                    env.post_toast("Windows 11 Tanıdık", "Sabit alt çubuk, sağ alt kontroller ve modern pencere kartları etkin.", None);
                }
                "floating-dock" => {
                    env.state.prefs.dock_visibility_mode = Some("SmartDodge".into());
                    env.state.prefs.dock_auto_hide = false;
                    env.state.prefs.reserve_dock_work_area = Some(false);
                    env.state.prefs.dock_bar_layout = "Centered".into();
                    env.state.prefs.dock_density = "Standard".into();
                    env.state.prefs.dock_edge = "Bottom".into();
                    env.state.prefs.smart_tidy_enabled = false;
                    env.state.prefs.show_dock_status_cluster = Some(true);
                    env.state.prefs.crown_visibility_mode = "Dynamic".into();
                    env.state.prefs.dock_hub_style = "dendritic".into();
                    env.state.prefs.dock_hover_style = "wave".into();
                    env.state.prefs.corner_radius_preset = "capsule".into();
                    env.state.prefs.dock_silhouette = "floating".into();
                    env.state.prefs.dock_indicator_style = "dot".into();
                    env.post_toast("macOS Tahoe Cam", "Yüzen optik cam kapsül, dalga efekti ve dallanan küre etkin.", None);
                }
                "split-islands" => {
                    env.state.prefs.dock_visibility_mode = Some("AlwaysVisible".into());
                    env.state.prefs.dock_auto_hide = false;
                    env.state.prefs.reserve_dock_work_area = Some(true);
                    env.state.prefs.dock_bar_layout = "Split3Zone".into();
                    env.state.prefs.dock_density = "Standard".into();
                    env.state.prefs.dock_edge = "Bottom".into();
                    env.state.prefs.show_dock_status_cluster = Some(true);
                    env.state.prefs.crown_visibility_mode = "Dynamic".into();
                    env.state.prefs.dock_hub_style = "fan3d".into();
                    env.state.prefs.dock_hover_style = "lift".into();
                    env.state.prefs.corner_radius_preset = "capsule".into();
                    env.state.prefs.dock_silhouette = "islands".into();
                    env.state.prefs.dock_indicator_style = "glow".into();
                    env.post_toast("Ayrık Adalar 2026", "3 bağımsız yüzen cam ada, 3D Yelpaze ve parlak gösterge etkin.", None);
                }
                "developer-pro" => {
                    env.state.prefs.dock_visibility_mode = Some("AlwaysVisible".into());
                    env.state.prefs.dock_auto_hide = false;
                    env.state.prefs.reserve_dock_work_area = Some(true);
                    env.state.prefs.dock_bar_layout = "Split3Zone".into();
                    env.state.prefs.dock_density = "Compact".into();
                    env.state.prefs.dock_edge = "Bottom".into();
                    env.state.prefs.smart_tidy_enabled = false;
                    env.state.prefs.show_dock_status_cluster = Some(true);
                    env.state.prefs.crown_visibility_mode = "Dynamic".into();
                    env.state.prefs.dock_hub_style = "dendritic".into();
                    env.state.prefs.dock_hover_style = "glow".into();
                    env.state.prefs.corner_radius_preset = "sharp".into();
                    env.state.prefs.dock_silhouette = "fixed".into();
                    env.state.prefs.dock_indicator_style = "frame".into();
                    env.state.prefs.show_clock_seconds = true;
                    env.post_toast("Geliştirici Pro", "Kompakt çubuk, hassas köşeler, saniyeli saat ve hızlı araçlar etkin.", None);
                }
                "minimalist-zen" => {
                    env.state.prefs.dock_visibility_mode = Some("AlwaysVisible".into());
                    env.state.prefs.dock_auto_hide = false;
                    env.state.prefs.reserve_dock_work_area = Some(false);
                    env.state.prefs.dock_bar_layout = "Centered".into();
                    env.state.prefs.dock_density = "Compact".into();
                    env.state.prefs.dock_edge = "Bottom".into();
                    env.state.prefs.show_dock_status_cluster = Some(true);
                    env.state.prefs.crown_visibility_mode = "AlertsOnly".into();
                    env.state.prefs.dock_hub_style = "cards".into();
                    env.state.prefs.dock_hover_style = "lift".into();
                    env.state.prefs.corner_radius_preset = "modern".into();
                    env.state.prefs.dock_silhouette = "minimal-rail".into();
                    env.state.prefs.dock_indicator_style = "dot".into();
                    env.post_toast("Minimalist Zen", "İnce alt şerit, sakin üst ada ve sıfır görsel kalabalık etkin.", None);
                }
                _ => {}
            }
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_hotkey_sync = true;
            *env.needs_state_push = true;
        }
        "setCrownVisibilityMode" => {
            let m = match str_prop(msg, "mode") {
                "AlertsOnly" => "AlertsOnly",
                "Hidden" => "Hidden",
                _ => "Dynamic",
            };
            env.state.prefs.crown_visibility_mode = m.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleShowDockStatus" => {
            let next = !env.state.prefs.effective_show_dock_status();
            env.state.prefs.show_dock_status_cluster = Some(next);
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDockHubStyle" => {
            let style = match str_prop(msg, "style") {
                "fan3d" => "fan3d",
                "cards" => "cards",
                "radial" => "radial",
                _ => "dendritic",
            };
            env.state.prefs.dock_hub_style = style.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDockHoverStyle" => {
            let style = match str_prop(msg, "style") {
                "wave" => "wave",
                "glow" => "glow",
                _ => "lift",
            };
            env.state.prefs.dock_hover_style = style.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setCornerRadiusPreset" => {
            let p = match str_prop(msg, "preset") {
                "sharp" => "sharp",
                "capsule" => "capsule",
                _ => "modern",
            };
            env.state.prefs.corner_radius_preset = p.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDockStartStyle" => {
            let s = match str_prop(msg, "style") {
                "capsule" => "capsule",
                _ => "icon",
            };
            env.state.prefs.dock_start_style = s.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDockSilhouette" => {
            let s = match str_prop(msg, "silhouette") {
                "floating" => "floating",
                "islands" => "islands",
                "minimal-rail" => "minimal-rail",
                "compact" => "compact",
                _ => "fixed",
            };
            env.state.prefs.dock_silhouette = s.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDockIndicatorStyle" => {
            let s = match str_prop(msg, "style") {
                "dot" => "dot",
                "bar" => "bar",
                "glow" => "glow",
                "frame" => "frame",
                _ => "pill",
            };
            env.state.prefs.dock_indicator_style = s.into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        // ── v8.1+ Flagship Shell Architectures & Live Dynamic Island (8 Styles) ──
        "setShellArchitecture" => {
            let (_, toast_name) = apply_shell_architecture_to_prefs(
                &mut env.state.prefs,
                str_prop(msg, "arch"),
                bool_prop(msg, "applyPresetDefaults"),
            );
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
            env.post_toast("Kabuk Mimarisi Değişti", toast_name, None);
        }
        "setIslandConfig" => {
            if let Some(st) = msg.get("style").and_then(|v| v.as_str()) {
                env.state.prefs.island_style = match st.trim().to_ascii_lowercase().as_str() {
                    "mac-notch" | "compact-notch" => "mac-notch",
                    "twin-split" => "twin-split",
                    "horizon-bar" | "glass-bar" => "horizon-bar",
                    "nothing-glyph" | "hardware-pod" => "nothing-glyph",
                    "orbital-ring" | "orbital-halo" => "orbital-ring",
                    "studio-strip" => "studio-strip",
                    "stealth-horizon" | "edge-horizon" => "stealth-horizon",
                    _ => "liquid-pill",
                }
                .into();
            }
            if let Some(im) = msg.get("idleMode").and_then(|v| v.as_str()) {
                env.state.prefs.island_idle_mode = match im {
                    "auto-stealth" => "auto-stealth",
                    "glance-weather" => "glance-weather",
                    "system-pulse" => "system-pulse",
                    "minimal-brand" => "minimal-brand",
                    _ => "media-ambient",
                }
                .into();
                if env.state.prefs.island_idle_mode == "glance-weather" && env.state.needs_weather_poll() {
                    let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
                }
            }
            if let Some(vm) = msg.get("visibilityMode").and_then(|v| v.as_str()) {
                env.state.prefs.crown_visibility_mode = match vm {
                    "AlertsOnly" => "AlertsOnly",
                    "Hidden" => "Hidden",
                    _ => "Dynamic",
                }
                .into();
            }
            if let Some(bt) = msg.get("btPopin").and_then(|v| v.as_bool()) {
                env.state.prefs.island_bt_popin = bt;
            }
            if let Some(pg) = msg.get("privacyGuard").and_then(|v| v.as_bool()) {
                env.state.prefs.island_privacy_guard = pg;
            }
            if let Some(nm) = msg.get("notifMirror").and_then(|v| v.as_bool()) {
                env.state.prefs.system_notification_bridge_enabled = nm;
                env.state.prefs.notification_mode = if nm {
                    "aurora-mirror".into()
                } else {
                    env.state.unread_notif_count = 0;
                    "windows-native".into()
                };
            }
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleEcoAuto" => {
            env.state.prefs.eco_mode_auto_on_low_battery = !env.state.prefs.eco_mode_auto_on_low_battery;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "syncWallpaperAccent" => {
            let (eff, _, _) = env.state.effective_theme();
            let _ = env.bg_tx.try_send(BgCommand::SyncWallpaperAccent(eff.colors.surface1));
            env.post_toast("Duvar Kağıdı Taranıyor", "Baskın WCAG AA+ vurgu renkleri çıkarılıyor...", None);
        }
        "toggleDockWidget" => {
            let kind = str_prop(msg, "kind");
            let id = str_prop(msg, "id");
            let mut activated_kind: Option<String> = None;
            if let Some(dw) = env.state.dock_widgets.iter_mut().find(|w| (!id.is_empty() && w.id == id) || (!kind.is_empty() && w.kind == kind)) {
                dw.enabled = !dw.enabled;
                if dw.enabled {
                    activated_kind = Some(dw.kind.clone());
                }
                env.save_widgets();
                *env.needs_state_push = true;
            }
            if let Some(k) = activated_kind {
                if k == "ai-quota" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                } else if k == "market" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshMarket);
                } else if matches!(k.as_str(), "weather" | "forecast-strip") && env.state.needs_weather_poll() {
                    let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
                }
            }
        }
        "updateDockWidget" => {
            let kind = str_prop(msg, "kind");
            let id = str_prop(msg, "id");
            let mut activated_kind: Option<String> = None;
            let mut next_zone_order: Option<i32> = None;
            if let Some(z) = msg.get("zone").and_then(|v| v.as_str()) {
                if matches!(z, "far-left" | "before-apps" | "after-apps" | "far-right")
                    && msg.get("order").is_none()
                {
                    let max_ord = env
                        .state
                        .dock_widgets
                        .iter()
                        .filter(|w| w.effective_zone() == z)
                        .map(|w| w.order)
                        .max()
                        .map(|m| m + 1)
                        .unwrap_or(0);
                    next_zone_order = Some(max_ord);
                }
            }
            if let Some(dw) = env.state.dock_widgets.iter_mut().find(|w| (!id.is_empty() && w.id == id) || (!kind.is_empty() && w.kind == kind)) {
                if let Some(en) = msg.get("enabled").and_then(|v| v.as_bool()) {
                    dw.enabled = en;
                    if en {
                        activated_kind = Some(dw.kind.clone());
                    }
                }
                if let Some(sl) = msg.get("slot").and_then(|v| v.as_str()) {
                    if matches!(sl, "left" | "right") {
                        dw.slot = sl.into();
                        if msg.get("zone").is_none() {
                            dw.zone = if sl == "left" { "before-apps".into() } else { "after-apps".into() };
                        }
                    }
                }
                if let Some(z) = msg.get("zone").and_then(|v| v.as_str()) {
                    if matches!(z, "far-left" | "before-apps" | "after-apps" | "far-right") {
                        dw.zone = z.into();
                        dw.slot = if matches!(z, "far-left" | "before-apps") { "left".into() } else { "right".into() };
                        if let Some(ord) = next_zone_order {
                            dw.order = ord;
                        }
                    }
                }
                if let Some(ord) = msg.get("order").and_then(|v| v.as_i64()) {
                    dw.order = ord.clamp(0, 999) as i32;
                }
                if let Some(var) = msg.get("variant").and_then(|v| v.as_str()) {
                    if !var.is_empty() {
                        dw.variant = var.into();
                    }
                }
                if let Some(sz) = msg.get("size").and_then(|v| v.as_str()) {
                    if matches!(sz, "compact" | "normal" | "wide") {
                        dw.size = sz.into();
                    }
                }
                if let Some(sm) = msg.get("styleMode").and_then(|v| v.as_str()) {
                    if matches!(sm, "pill" | "clean" | "tinted" | "glass" | "hardware") {
                        dw.style_mode = sm.into();
                    }
                }
                if let Some(wa) = msg.get("wheelAction").and_then(|v| v.as_str()) {
                    if matches!(wa, "default" | "volume" | "brightness" | "desktop" | "media" | "none") {
                        dw.wheel_action = wa.into();
                    }
                }
                dw.normalize();
                env.save_widgets();
                *env.needs_state_push = true;
            }
            if let Some(k) = activated_kind {
                if k == "ai-quota" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                } else if k == "market" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshMarket);
                } else if matches!(k.as_str(), "weather" | "forecast-strip") && env.state.needs_weather_poll() {
                    let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
                }
            }
        }
        "moveDockWidget" => {
            let kind = str_prop(msg, "kind");
            let id = str_prop(msg, "id");
            let target_zone = match str_prop(msg, "targetZone") {
                "far-left" => "far-left",
                "before-apps" => "before-apps",
                "after-apps" => "after-apps",
                "far-right" => "far-right",
                _ => "",
            };
            let target_idx = i64_prop(msg, "targetIndex", 999).max(0) as usize;
            if let Some(moved_kind) = move_dock_widget_in_list(
                &mut env.state.dock_widgets,
                id,
                kind,
                target_zone,
                target_idx,
            ) {
                if moved_kind == "ai-quota" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                } else if moved_kind == "market" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshMarket);
                } else if matches!(moved_kind.as_str(), "weather" | "forecast-strip") && env.state.needs_weather_poll() {
                    let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
                }
                env.save_widgets();
                *env.needs_state_push = true;
            }
        }
        "setDockEditMode" => {
            let active = bool_prop(msg, "active");
            env.state.dock_edit_mode = active;
            if active {
                release_crown_interactive(env);
                env.crown.post_json(r#"{"type":"outsideDeactivate"}"#);
                env.post_toast(
                    "Alt Dock Düzenleme Modu",
                    "Widget'ları 4 bölge arasında sürükleyin veya sağ tıklayın. Bitince ESC / Tamam'a basın.",
                    None,
                );
            }
            *env.needs_state_push = true;
        }
        "setDockGesturePrefs" => {
            if let Some(s) = msg.get("emptyWheel").and_then(|v| v.as_str()) {
                if matches!(s, "volume" | "brightness" | "desktop" | "media" | "none") {
                    env.state.prefs.dock_empty_wheel_action = s.into();
                }
            }
            if let Some(s) = msg.get("emptyDblClick").and_then(|v| v.as_str()) {
                if matches!(s, "show-desktop" | "omni" | "quick-wheel" | "task-view" | "lock" | "awake" | "mic-mute" | "ocr" | "none") {
                    env.state.prefs.dock_empty_dblclick_action = s.into();
                }
            }
            if let Some(s) = msg.get("emptyMidClick").and_then(|v| v.as_str()) {
                if matches!(s, "media-play" | "mute" | "quick-wheel" | "show-desktop" | "mic-mute" | "ocr" | "task-view" | "awake" | "none") {
                    env.state.prefs.dock_empty_midclick_action = s.into();
                }
            }
            if let Some(b) = msg.get("scrubGestures").and_then(|v| v.as_bool()) {
                env.state.prefs.dock_scrub_gestures_enabled = b;
            }
            if let Some(b) = msg.get("perAppAudio").and_then(|v| v.as_bool()) {
                env.state.prefs.dock_per_app_audio_enabled = b;
            }
            if let Some(b) = msg.get("presenceBadges").and_then(|v| v.as_bool()) {
                env.state.prefs.dock_presence_badges_enabled = b;
            }
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "runEmptyDockAction" => {
            match str_prop(msg, "actionKind") {
                "show-desktop" => send_win_d(),
                "omni" => {
                    *env.popup_opened_at_ms = env.now_ms;
                    env.state.crown_interactive_open = true;
                    env.crown.focus_and_activate();
                    env.crown.post_json(r#"{"type":"toggleOmni"}"#);
                    *env.needs_state_push = true;
                }
                "media-play" => {
                    send_media_command("play_pause");
                    env.state.media.is_playing = !env.state.media.is_playing;
                    *env.needs_state_push = true;
                }
                "mute" => {
                    let muted = env.audio.toggle_master_mute();
                    env.state.audio.is_master_muted = muted;
                    let pct = env.state.audio.master_volume_percent;
                    let vol_str = format!("%{pct}");
                    env.post_osd(
                        if muted { "mute" } else { "volume" },
                        "Ses",
                        if muted { "Sessiz" } else { &vol_str },
                        Some(if muted { 0 } else { pct }),
                        !muted,
                        1400,
                    );
                    *env.needs_state_push = true;
                }
                "awake" => {
                    let next = match env.state.awake_mode.as_str() {
                        "off" => "indefinite",
                        "indefinite" => "30m",
                        "30m" => "60m",
                        _ => "off",
                    };
                    apply_awake_mode(env, next);
                    let lbl = if next == "off" { "Normal Uyku" } else { "Uyanık Kal Açık" };
                    env.post_toast("Uyanık Kal", lbl, None);
                    *env.needs_state_push = true;
                }
                "mic-mute" => {
                    let allow_bt = env.state.privacy.mic_active;
                    if let Some(muted) = env.audio.toggle_mic_mute(allow_bt) {
                        env.state.audio.is_mic_muted = muted;
                        env.state.audio.mic_supported = true;
                        env.post_osd("mic", "Mikrofon", if muted { "KAPALI" } else { "AÇIK" }, None, !muted, 1400);
                        *env.needs_state_push = true;
                    } else if env.state.audio.mic_bt_hfp_guarded {
                        env.post_toast(
                            "Bluetooth HFP Koruması",
                            "Kulaklık stereo kalitesini korumak için HFP mikrofonu devre dışı tutuldu.",
                            None,
                        );
                    } else {
                        env.post_toast(
                            "Mikrofon Bulunamadı",
                            "Aktif bir giriş cihazı algılanmadı.",
                            None,
                        );
                    }
                }
                "ocr" => {
                    release_crown_interactive(env);
                    env.state.active_snip_mode = Some(SnipMode::Ocr);
                }
                "task-view" => open_task_view(),
                "lock" => lock_workstation(),
                _ => {}
            }
        }
        "resetDockWidgets" => {
            env.state.dock_widgets = default_dock_widgets();
            env.save_widgets();
            env.post_toast("Alt Dock Widget'ları Sıfırlandı", "Varsayılan Müzik, Hava ve Saat kapsülleri geri yüklendi.", None);
            *env.needs_state_push = true;
        }
        "addTodo" => {
            let txt = str_prop(msg, "text").trim();
            if !txt.is_empty() {
                env.state.todos.insert(
                    0,
                    TodoItem {
                        id: format!("td-{:x}", env.now_ms ^ (env.state.todos.len() as u64 + 17)),
                        text: txt.chars().take(120).collect(),
                        done: false,
                    },
                );
                env.state.todos.truncate(24);
                env.save_widgets();
                *env.needs_state_push = true;
            }
        }
        "toggleTodo" => {
            let id = str_prop(msg, "id");
            if let Some(t) = env.state.todos.iter_mut().find(|t| t.id == id) {
                t.done = !t.done;
                env.save_widgets();
                *env.needs_state_push = true;
            }
        }
        "removeTodo" => {
            let id = str_prop(msg, "id");
            let before = env.state.todos.len();
            env.state.todos.retain(|t| t.id != id);
            if env.state.todos.len() != before {
                env.save_widgets();
                *env.needs_state_push = true;
            }
        }
        "saveCountdown" => {
            let title = str_prop(msg, "title").trim();
            let date = str_prop(msg, "targetDate").trim();
            if !title.is_empty() {
                env.state.countdown.title = title.chars().take(48).collect();
            }
            if !date.is_empty() {
                if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok() {
                    env.state.countdown.target_date = date.into();
                } else {
                    env.post_toast(
                        "Geçersiz Tarih",
                        "Tarih YYYY-AA-GG formatında ve geçerli bir takvim günü olmalıdır.",
                        None,
                    );
                }
            }
            env.save_widgets();
            *env.needs_state_push = true;
        }
        "setCountdownConfig" => {
            let wid = str_prop(msg, "widgetId");
            let wid = if wid.is_empty() { str_prop(msg, "id") } else { wid };
            let title = str_prop(msg, "title").trim();
            let date = str_prop(msg, "date");
            let date = if date.is_empty() { str_prop(msg, "targetDate").trim() } else { date.trim() };

            let date_valid = date.is_empty() || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok();
            if !date_valid {
                env.post_toast(
                    "Geçersiz Tarih",
                    "Tarih YYYY-AA-GG formatında ve geçerli bir takvim günü olmalıdır.",
                    None,
                );
            } else {
                let first_cd_id = env
                    .state
                    .widgets
                    .iter()
                    .find(|w| w.kind == "countdown")
                    .map(|w| w.id.clone());
                let mut updated_first = false;
                if let Some(w) = env.state.widgets.iter_mut().find(|w| w.id == wid) {
                    if !title.is_empty() {
                        w.countdown_title = Some(title.chars().take(48).collect());
                    }
                    if !date.is_empty() {
                        w.countdown_date = Some(date.to_string());
                    }
                    updated_first = first_cd_id.as_deref() == Some(w.id.as_str());
                }
                if wid.is_empty() || updated_first {
                    if !title.is_empty() {
                        env.state.countdown.title = title.chars().take(48).collect();
                    }
                    if !date.is_empty() {
                        env.state.countdown.target_date = date.to_string();
                    }
                }
                env.save_widgets();
                *env.needs_state_push = true;
            }
        }
        "refreshMarket" => {
            let _ = env.bg_tx.try_send(BgCommand::RefreshMarket);
        }
        "refreshLocalAi" => {
            let _ = env.bg_tx.try_send(BgCommand::RefreshLocalAiAndDisks);
        }
        "toggleAutoDayNight" => {
            env.state.prefs.auto_day_night_theme = !env.state.prefs.auto_day_night_theme;
            if env.state.prefs.auto_day_night_theme {
                use chrono::Timelike;
                let hr = chrono::Local::now().hour();
                env.state.theme_id = env.state.resolve_day_night_theme_for_hour(hr);
                env.save_user_prefs();
            }
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDayNightThemes" => {
            let day = str_prop(msg, "dayThemeId");
            let night = str_prop(msg, "nightThemeId");
            use chrono::Timelike;
            let hr = chrono::Local::now().hour();
            if apply_day_night_themes_to_state(env.state, day, night, hr) {
                env.save_user_prefs();
            }
            env.save_prefs();
            *env.needs_state_push = true;
        }

        // ── v4.0 Desktop Widget Engine Actions ──
        "toggleWidgetsEnabled" => {
            env.state.prefs.widgets_enabled = !env.state.prefs.widgets_enabled;
            if !env.state.prefs.widgets_enabled {
                env.state.widget_edit_mode = false;
            }
            env.save_prefs();
            *env.needs_widgets_sync = true;
            *env.needs_state_push = true;
        }
        "toggleWidgetsLocked" => {
            env.state.prefs.widgets_locked = !env.state.prefs.widgets_locked;
            if env.state.prefs.widgets_locked {
                env.state.widget_edit_mode = false;
            }
            env.save_prefs();
            *env.needs_widgets_sync = true;
            *env.needs_state_push = true;
        }
        "setWidgetEditMode" => {
            let active = bool_prop(msg, "active");
            env.state.widget_edit_mode = active;
            if active {
                env.state.prefs.widgets_enabled = true;
                env.state.prefs.widgets_locked = false;
                env.save_prefs();
                release_crown_interactive(env);
                env.crown.post_json(r#"{"type":"outsideDeactivate"}"#);
            }
            *env.needs_widgets_sync = true;
            *env.needs_state_push = true;
        }
        "addDesktopWidget" => {
            let raw_kind = str_prop(msg, "kind");
            let raw_variant = str_prop(msg, "variant");
            let raw_skin = str_prop(msg, "skin");
            let raw_size = str_prop(msg, "size");
            if let Some(widget) = build_desktop_widget_from_input(
                raw_kind,
                raw_variant,
                raw_skin,
                raw_size,
                env.state.widgets.len(),
                env.now_ms,
            ) {
                let kind = widget.kind.clone();
                env.state.push_widgets_undo();
                env.state.widgets.push(widget);
                env.state.prefs.widgets_enabled = true;
                env.save_prefs();
                env.save_widgets();
                if kind == "ai-quota" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                } else if kind == "market" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshMarket);
                } else if kind == "local-ai" || kind == "system" {
                    let _ = env.bg_tx.try_send(BgCommand::RefreshLocalAiAndDisks);
                } else if kind == "daily-brief" || kind == "weather" {
                    let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
                }
                env.post_toast("Widget Eklendi", "Masaüstünüze yerleştirildi. Düzenle ile taşıyabilirsiniz.", None);
                *env.needs_widgets_sync = true;
                *env.needs_state_push = true;
            } else if !raw_kind.trim().is_empty() {
                env.logger.warn(
                    "BRIDGE",
                    "REJECTED_WIDGET_KIND",
                    &format!("Ignored retired or unsupported desktop widget kind: '{}'", raw_kind.trim()),
                );
            }
        }
        "updateDesktopWidget" => {
            let id = str_prop(msg, "id");
            let mut pin_changed = false;
            let snap_grid = env.state.prefs.widgets_snap_grid && msg.get("snap").and_then(|v| v.as_bool()).unwrap_or(true);
            if env.state.widgets.iter().any(|w| w.id == id)
                && env.now_ms.saturating_sub(env.state.last_widget_undo_ms) >= 700
            {
                env.state.push_widgets_undo();
                env.state.last_widget_undo_ms = env.now_ms;
            }
            if let Some(w) = env.state.widgets.iter_mut().find(|w| w.id == id) {
                if let Some(v) = msg.get("x").and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64))) {
                    let raw = v.clamp(-3800, 3800) as i32;
                    w.x = if snap_grid { ((raw as f64 / 16.0).round() as i32 * 16).clamp(-3800, 3800) } else { raw };
                }
                if let Some(v) = msg.get("y").and_then(|y| y.as_i64().or_else(|| y.as_f64().map(|f| f.round() as i64))) {
                    let raw = v.clamp(8, 2200) as i32;
                    w.y = if snap_grid { ((raw as f64 / 16.0).round() as i32 * 16).clamp(8, 2200) } else { raw };
                }
                if let Some(s) = msg.get("size").and_then(|v| v.as_str()) {
                    if matches!(s, "S" | "M" | "L") {
                        w.size = s.into();
                    }
                }
                if let Some(var) = msg.get("variant").and_then(|v| v.as_str()) {
                    if !var.is_empty() {
                        w.variant = var.into();
                    }
                }
                if let Some(sk) = msg.get("skin").and_then(|v| v.as_str()) {
                    if matches!(sk, "frameless" | "glass" | "neoglass" | "acrylic" | "braun" | "matrix" | "editorial") {
                        w.skin = sk.into();
                    }
                }
                if let Some(op) = msg.get("opacity").and_then(|v| v.as_f64()) {
                    w.opacity = Some((op as f32).clamp(0.45, 1.0));
                }
                if let Some(acc) = msg.get("accentHex").and_then(|v| v.as_str()) {
                    w.accent_hex = if acc.is_empty() { None } else { Some(acc.into()) };
                }
                if let Some(pt) = msg.get("pinnedTop").and_then(|v| v.as_bool()) {
                    if w.pinned_top != pt {
                        w.pinned_top = pt;
                        pin_changed = true;
                    }
                }
                if let Some(nt) = msg.get("noteText").and_then(|v| v.as_str()) {
                    w.note_text = Some(nt.chars().take(1200).collect());
                }
                env.save_widgets();
                if pin_changed {
                    *env.needs_widgets_sync = true;
                }
                *env.needs_state_push = true;
            }
        }
        "pickWidgetPhoto" => {
            let id = str_prop(msg, "id");
            if !id.is_empty() {
                let _ = env.bg_tx.try_send(BgCommand::PickWidgetPhoto {
                    widget_id: id.into(),
                });
            }
        }
        "logFocusMinutes" => {
            let delta = i64_prop(msg, "delta", 15).clamp(1, 180) as u32;
            env.state.focus_completed_mins = env.state.focus_completed_mins.saturating_add(delta);
            *env.needs_state_push = true;
        }
        "applyWidgetPreset" => {
            let preset = str_prop(msg, "preset");
            let (label, mut list) = build_widget_preset(preset);
            resolve_widget_preset_collisions(&mut list);
            env.state.push_widgets_undo();
            env.state.widgets = list;
            env.state.prefs.widgets_enabled = true;
            env.state.prefs.widgets_locked = false;
            env.state.widget_edit_mode = false;
            env.save_prefs();
            env.save_widgets();
            if env.state.needs_weather_poll() {
                let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
            }
            if env.state.needs_ai_quota_poll() {
                let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
            }
            if env.state.needs_local_ai_or_disks_poll() {
                let _ = env.bg_tx.try_send(BgCommand::RefreshLocalAiAndDisks);
            }
            env.post_toast("Widget Ön Ayarı Uygulandı", label, None);
            *env.needs_widgets_sync = true;
            *env.needs_state_push = true;
        }
        "removeDesktopWidget" => {
            let id = str_prop(msg, "id");
            if env.state.widgets.iter().any(|w| w.id == id) {
                env.state.push_widgets_undo();
                env.state.widgets.retain(|w| w.id != id);
                env.save_widgets();
                *env.needs_widgets_sync = true;
                *env.needs_state_push = true;
            }
        }
        "resetDesktopWidgets" => {
            env.state.push_widgets_undo();
            env.state.widgets = default_starter_widgets();
            env.state.prefs.widgets_enabled = true;
            env.state.prefs.widgets_locked = false;
            env.state.widget_edit_mode = false;
            env.save_prefs();
            env.save_widgets();
            env.post_toast("Widget'lar Sıfırlandı", "Varsayılan Saat ve Pil widget'ları geri yüklendi.", None);
            *env.needs_widgets_sync = true;
            *env.needs_state_push = true;
        }
        "toggleWidgetsSnapGrid" => {
            env.state.prefs.widgets_snap_grid = !env.state.prefs.widgets_snap_grid;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "undoDesktopWidgetsLayout" => {
            if let Some(prev) = env.state.widgets_undo_stack.pop() {
                env.state.widgets = prev;
                env.save_widgets();
                env.post_toast("Geri Alındı", "Önceki masaüstü widget yerleşimine dönüldü.", None);
                *env.needs_widgets_sync = true;
                *env.needs_state_push = true;
            }
        }
        "setWidgetsMonitor" => {
            let mon_id = str_prop(msg, "monitorId").trim();
            let mons = enumerate_monitors();
            env.state.monitors = mons.iter().map(|m| m.descriptor.clone()).collect();
            let chosen_opt = if mon_id.is_empty() {
                env.state.prefs.widgets_monitor_id.clear();
                env.state.monitors.first()
            } else if let Some(found) = env
                .state
                .monitors
                .iter()
                .find(|m| m.device_id.eq_ignore_ascii_case(mon_id))
            {
                env.state.prefs.widgets_monitor_id = found.device_id.clone();
                Some(found)
            } else {
                env.logger.warn(
                    "BRIDGE",
                    "UNKNOWN_WIDGETS_MONITOR",
                    &format!("Monitor id '{mon_id}' not found; keeping current selection"),
                );
                None
            };
            if let Some(chosen) = chosen_opt.cloned() {
                env.save_prefs();
                let (max_w, max_h) = widgets_work_area_dip_size(&chosen);
                env.state.push_widgets_undo();
                clamp_widgets_to_dip_bounds(&mut env.state.widgets, max_w, max_h);
                env.save_widgets();
                if let Some(ws) = env.widgets_surface.as_mut() {
                    let mon_changed = !ws.monitor_id.eq_ignore_ascii_case(&chosen.device_id);
                    ws.monitor_id = chosen.device_id.clone();
                    ws.set_bounds_px(chosen.work_area, chosen.scale_factor() as f32);
                    if mon_changed {
                        ws.force_resync_region();
                    }
                }
                env.post_toast("Widget Ekranı Güncellendi", &chosen.friendly_name, None);
                *env.needs_bounds_sync = true;
                *env.needs_widgets_sync = true;
                *env.needs_state_push = true;
            }
        }
        "clampDesktopWidgets" => {
            env.state.push_widgets_undo();
            let mons = enumerate_monitors();
            env.state.monitors = mons.iter().map(|m| m.descriptor.clone()).collect();
            let (max_w, max_h) =
                select_widgets_monitor_desc(&env.state.monitors, &env.state.prefs.widgets_monitor_id)
                    .map(widgets_work_area_dip_size)
                    .unwrap_or((1920, 1080));
            clamp_widgets_to_dip_bounds(&mut env.state.widgets, max_w, max_h);
            env.save_widgets();
            env.post_toast("Widget'lar Hizalandı", "Ekran sınırları içindeki güvenli alana taşındı.", None);
            *env.needs_widgets_sync = true;
            *env.needs_state_push = true;
        }

        // ── v4.0 AI Quota Engine (DPAPI Encrypted API Keys + Local CLI Logs + Manual Rolling Tracker) ──
        "saveAiProviderConfig" => {
            let prov = str_prop(msg, "provider");
            if let Some(cfg) = env.state.ai_configs.iter_mut().find(|c| c.provider == prov) {
                if let Some(p) = msg.get("planName").and_then(|v| v.as_str()) {
                    if !p.trim().is_empty() {
                        cfg.plan_name = p.trim().chars().take(24).collect();
                    }
                }
                if let Some(lim) = msg.get("windowLimit").and_then(|v| v.as_u64()) {
                    cfg.window_limit = (lim as u32).clamp(1, 100_000);
                }
                if let Some(mins) = msg.get("windowMinutes").and_then(|v| v.as_u64()) {
                    cfg.window_minutes = (mins as u32).clamp(15, 43_200);
                }
                if let Some(b) = msg.get("monthlyBudgetUsd").and_then(|v| v.as_f64()) {
                    cfg.monthly_budget_usd = b.clamp(1.0, 10_000.0);
                }
                env.save_widgets();
                let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                *env.needs_state_push = true;
            }
        }
        "saveAiApiKey" => {
            let prov = str_prop(msg, "provider");
            let key = str_prop(msg, "apiKey");
            if matches!(prov, "openai" | "gemini" | "claude")
                && save_ai_api_key(prov, key, None)
            {
                if let Some(cfg) = env.state.ai_configs.iter_mut().find(|c| c.provider == prov) {
                    cfg.has_api_key = !key.trim().is_empty();
                }
                env.save_widgets();
                let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                env.post_toast(
                    if key.trim().is_empty() { "API Anahtarı Kaldırıldı" } else { "DPAPI Kasasına Kaydedildi" },
                    if key.trim().is_empty() {
                        "Yerel CLI / Sayaç moduna dönüldü."
                    } else {
                        "Anahtar Windows DPAPI ile şifrelendi. Canlı sorgu başlatılıyor."
                    },
                    None,
                );
                *env.needs_state_push = true;
            }
        }
        "bumpAiManualUsage" => {
            let prov = str_prop(msg, "provider");
            let delta = i64_prop(msg, "delta", 1);
            if let Some(cfg) = env.state.ai_configs.iter_mut().find(|c| c.provider == prov) {
                let now_epoch = chrono::Utc::now().timestamp();
                let win_secs = (cfg.window_minutes.max(15) as i64) * 60;
                if cfg.window_started_epoch == 0 || (now_epoch - cfg.window_started_epoch) >= win_secs {
                    cfg.manual_used = 0;
                    cfg.window_started_epoch = now_epoch;
                }
                if delta >= 0 {
                    cfg.manual_used = cfg.manual_used.saturating_add(delta as u32);
                } else {
                    cfg.manual_used = cfg.manual_used.saturating_sub(delta.unsigned_abs() as u32);
                }
                env.save_widgets();
                let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                *env.needs_state_push = true;
            }
        }
        "resetAiManualUsage" => {
            let prov = str_prop(msg, "provider");
            if let Some(cfg) = env.state.ai_configs.iter_mut().find(|c| c.provider == prov) {
                cfg.manual_used = 0;
                cfg.window_started_epoch = chrono::Utc::now().timestamp();
                env.save_widgets();
                let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
                *env.needs_state_push = true;
            }
        }
        "refreshAiQuota" => {
            let _ = env.bg_tx.try_send(BgCommand::RefreshAiQuota(env.state.ai_configs.clone()));
            env.post_toast("AI Kotaları Yenileniyor", "API / Yerel CLI günlükleri taranıyor...", None);
        }

        // ── Dock & Window Management ──
        "invokeGroup" => {
            let key = str_prop(msg, "key");
            if let Some(g) = env.state.dock_groups.iter().find(|g| g.group_key == key).cloned() {
                if g.windows.is_empty() {
                    launch_dock_group_reliably(env, &g);
                } else {
                    let h = g.windows[0].hwnd;
                    if activate_or_toggle_window(h) {
                        env.state.last_external_hwnd = h;
                        env.state.last_focused_by_group.insert(key.into(), h);
                        if is_window_topmost(h) {
                            env.crown.reassert_topmost_noactivate();
                            for d in env.docks.iter() {
                                d.reassert_topmost_noactivate();
                            }
                        }
                    }
                }
            }
            *env.needs_state_push = true;
        }
        "cycleGroupWindow" => {
            let key = str_prop(msg, "key");
            let delta = i64_prop(msg, "delta", 1);
            let from_wheel = bool_prop(msg, "fromWheel");
            if let Some(g) = env.state.dock_groups.iter().find(|g| g.group_key == key).cloned() {
                let mut wins: Vec<&AppWindowEntry> = if env.state.prefs.per_monitor_window_filter {
                    g.windows.iter().filter(|w| w.monitor_device_id.eq_ignore_ascii_case(source_mon_id)).collect()
                } else {
                    g.windows.iter().collect()
                };
                if wins.is_empty() && !g.windows.is_empty() {
                    wins = g.windows.iter().collect();
                }
                if wins.is_empty() {
                    launch_dock_group_reliably(env, &g);
                } else if wins.len() == 1 {
                    let h = wins[0].hwnd;
                    let activated = if from_wheel {
                        focus_window(h);
                        true
                    } else {
                        activate_or_toggle_window(h)
                    };
                    if activated {
                        env.state.last_external_hwnd = h;
                        env.state.last_focused_by_group.insert(key.into(), h);
                        if is_window_topmost(h) {
                            env.crown.reassert_topmost_noactivate();
                            for d in env.docks.iter() {
                                d.reassert_topmost_noactivate();
                            }
                        }
                    }
                } else {
                    let active_idx = wins
                        .iter()
                        .position(|w| w.is_active || w.hwnd == env.state.last_external_hwnd);
                    let target = if let Some(idx) = active_idx {
                        let step = if delta >= 0 { 1isize } else { -1isize };
                        let next = (idx as isize + step).rem_euclid(wins.len() as isize) as usize;
                        wins[next].hwnd
                    } else if let Some(&rem) = env.state.last_focused_by_group.get(key) {
                        if let Some(ridx) = wins.iter().position(|w| w.hwnd == rem) {
                            if from_wheel {
                                let step = if delta >= 0 { 1isize } else { -1isize };
                                let next = (ridx as isize + step).rem_euclid(wins.len() as isize) as usize;
                                wins[next].hwnd
                            } else {
                                rem
                            }
                        } else {
                            wins[0].hwnd
                        }
                    } else {
                        wins[0].hwnd
                    };
                    focus_window(target);
                    env.state.last_external_hwnd = target;
                    env.state.last_focused_by_group.insert(key.into(), target);
                    if is_window_topmost(target) {
                        env.crown.reassert_topmost_noactivate();
                        for d in env.docks.iter() {
                            d.reassert_topmost_noactivate();
                        }
                    }
                }
            }
            *env.needs_state_push = true;
        }
        "cycleCategoryWindows" => {
            let delta = i64_prop(msg, "delta", 1);
            if let Some(arr) = msg.get("hwnds").and_then(|v| v.as_array()) {
                let hwnds: Vec<isize> = arr.iter().filter_map(|v| v.as_i64()).map(|h| h as isize).filter(|&h| h != 0).collect();
                if !hwnds.is_empty() {
                    let cur = hwnds.iter().position(|&h| h == env.state.last_external_hwnd);
                    let target = if let Some(idx) = cur {
                        let step = if delta >= 0 { 1isize } else { -1isize };
                        hwnds[(idx as isize + step).rem_euclid(hwnds.len() as isize) as usize]
                    } else {
                        hwnds[0]
                    };
                    focus_window(target);
                    env.state.last_external_hwnd = target;
                    if is_window_topmost(target) {
                        env.crown.reassert_topmost_noactivate();
                        for d in env.docks.iter() {
                            d.reassert_topmost_noactivate();
                        }
                    }
                }
            }
            *env.needs_state_push = true;
        }
        "focusWindow" => {
            let h = i64_prop(msg, "hwnd", 0) as isize;
            if h != 0 {
                focus_window(h);
                env.state.last_external_hwnd = h;
                if is_window_topmost(h) {
                    env.crown.reassert_topmost_noactivate();
                    for d in env.docks.iter() {
                        d.reassert_topmost_noactivate();
                    }
                }
            }
            *env.needs_state_push = true;
        }
        "activateWindow" => {
            let h = i64_prop(msg, "hwnd", 0) as isize;
            if h != 0 && activate_or_toggle_window(h) {
                env.state.last_external_hwnd = h;
                if is_window_topmost(h) {
                    env.crown.reassert_topmost_noactivate();
                    for d in env.docks.iter() {
                        d.reassert_topmost_noactivate();
                    }
                }
            }
            *env.needs_state_push = true;
        }
        "minimizeWindow" => {
            let h = i64_prop(msg, "hwnd", 0) as isize;
            if h != 0 { minimize_window(h); }
            *env.needs_state_push = true;
        }
        "closeWindow" => {
            let h = i64_prop(msg, "hwnd", 0) as isize;
            if h != 0 { close_window(h); }
            *env.needs_state_push = true;
        }
        "arrangeWindow" => {
            let h = i64_prop(msg, "hwnd", 0) as isize;
            let mode = str_prop(msg, "mode");
            if h != 0 { arrange_window(h, mode); }
            *env.needs_state_push = true;
        }
        "pairGroupWindows" => {
            let key = str_prop(msg, "key");
            if let Some(g) = env.state.dock_groups.iter().find(|g| g.group_key == key).cloned() {
                if g.windows.len() >= 2 {
                    arrange_window(g.windows[0].hwnd, "left");
                    arrange_window(g.windows[1].hwnd, "right");
                    env.post_toast(
                        "50/50 Yan Yana Dizildi",
                        &format!("{} pencereleri yan yana yerleştirildi.", g.display_name),
                        None,
                    );
                } else if let Some(w0) = g.windows.first() {
                    arrange_window(w0.hwnd, "center");
                }
            }
            *env.needs_state_push = true;
        }
        "arrangeActive" => {
            let mode = str_prop(msg, "mode");
            let target = env.state.last_external_hwnd;
            if target != 0 { arrange_window(target, mode); }
            *env.needs_state_push = true;
        }
        "applyWindowLayout" => {
            let preset = str_prop(msg, "preset");
            let wins: Vec<isize> = env.state.open_windows.iter().take(2).map(|w| w.hwnd).collect();
            if let Some(&h0) = wins.first() {
                match preset {
                    "split" | "sideBySide" | "split5050" | "code6535" | "studio3" => {
                        arrange_window(h0, "left");
                        if let Some(&h1) = wins.get(1) { arrange_window(h1, "right"); }
                    }
                    "focus" | "center" | "zen75" => arrange_window(h0, "center"),
                    _ => arrange_window(h0, "max"),
                }
            }
        }
        "toggleTopMost" => {
            let h = i64_prop(msg, "hwnd", env.state.last_external_hwnd as i64) as isize;
            if h != 0 {
                let res = toggle_always_on_top(h);
                for w in &mut env.state.open_windows {
                    if w.hwnd == h {
                        w.is_top_most = res.is_top_most;
                    }
                }
                for g in &mut env.state.dock_groups {
                    for w in &mut g.windows {
                        if w.hwnd == h {
                            w.is_top_most = res.is_top_most;
                        }
                    }
                }
                if res.is_top_most {
                    env.crown.reassert_topmost_noactivate();
                    for d in env.docks.iter() {
                        d.reassert_topmost_noactivate();
                    }
                }
                if res.blocked_by_uipi {
                    env.post_toast(
                        "Üstte Tut (Yönetici Penceresi)",
                        "Bu pencere yönetici yetkisiyle çalıştığı için Windows üstte sabitlemeyi engelledi.",
                        None,
                    );
                } else {
                    env.post_toast(
                        "Üstte Tut",
                        if res.is_top_most {
                            "Pencere her zaman üstte sabitlendi."
                        } else {
                            "Üstte sabitleme kaldırıldı."
                        },
                        None,
                    );
                }
            }
            *env.needs_state_push = true;
        }
        "togglePin" => {
            let name = str_prop(msg, "name").trim();
            let raw_path = str_prop(msg, "path").trim();
            let aumid = str_prop(msg, "aumid").trim();
            let safe_path = if !aumid.is_empty()
                && (raw_path.is_empty() || is_windows_apps_sandbox_path(raw_path))
            {
                format!("appsfolder:{aumid}")
            } else if is_windows_apps_sandbox_path(raw_path) {
                env.state
                    .resolve_launch_fallback(raw_path, name, if aumid.is_empty() { None } else { Some(aumid) })
                    .unwrap_or_else(|| raw_path.to_string())
            } else if let Some(repaired) = repair_corrupted_windows_path(raw_path) {
                repaired
            } else {
                raw_path.to_string()
            };
            let path = safe_path.as_str();
            if !path.is_empty() {
                let norm = normalize_group_key(path, name);
                if let Some(pos) = env.state.pinned_shortcuts.iter().position(|p| {
                    p.executable_path.eq_ignore_ascii_case(path)
                        || p.executable_path.eq_ignore_ascii_case(raw_path)
                        || normalize_group_key(&p.executable_path, &p.display_name) == norm
                }) {
                    let removed = env.state.pinned_shortcuts.remove(pos);
                    env.post_toast("Sabitleme Kaldırıldı", &format!("{} Dock'tan kaldırıldı.", removed.display_name), None);
                } else {
                    let disp = if name.is_empty() { norm.clone() } else { name.to_string() };
                    let id = format!("pin-{:x}", env.now_ms ^ (env.state.pinned_shortcuts.len() as u64 * 97));
                    env.state.pinned_shortcuts.push(PinnedShortcut {
                        id,
                        display_name: disp.clone(),
                        executable_path: path.into(),
                        arguments: String::new(),
                        icon_key: None,
                    });
                    env.post_toast("Dock'a Sabitlendi", &format!("{disp} alt çubuğa eklendi."), None);
                }
                env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                update_stable_orders(
                    &env.state.open_windows,
                    &env.state.pinned_shortcuts,
                    &mut env.state.running_group_order,
                    &mut env.state.window_seen_order,
                );
                env.state.dock_groups = build_dock_groups_ordered(
                    &env.state.pinned_shortcuts,
                    &env.state.open_windows,
                    None,
                    &env.state.running_group_order,
                    &env.state.window_seen_order,
                );
                *env.needs_state_push = true;
            }
        }
        "reorderPin" => {
            let id_or_key = str_prop(msg, "id");
            let key_low = id_or_key.trim().to_ascii_lowercase();
            let target_idx = i64_prop(msg, "targetIndex", 0).max(0) as usize;
            if let Some(cur) = env.state.pinned_shortcuts.iter().position(|p| {
                p.id == id_or_key
                    || normalize_group_key(&p.executable_path, &p.display_name) == key_low
            }) {
                let item = env.state.pinned_shortcuts.remove(cur);
                let dst = target_idx.min(env.state.pinned_shortcuts.len());
                env.state.pinned_shortcuts.insert(dst, item);
                env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                env.state.dock_groups = build_dock_groups_ordered(
                    &env.state.pinned_shortcuts,
                    &env.state.open_windows,
                    None,
                    &env.state.running_group_order,
                    &env.state.window_seen_order,
                );
                *env.needs_state_push = true;
            }
        }
        "reorderDockApp" => {
            let key = str_prop(msg, "key").trim();
            let key_low = key.to_ascii_lowercase();
            let is_pinned = bool_prop(msg, "isPinned");
            let target_pinned = bool_prop(msg, "targetPinned");
            let target_idx = i64_prop(msg, "targetIndex", 0).max(0) as usize;
            let mut changed = false;

            if is_pinned {
                // Always keep pinned apps inside pinned zone so users never lose a pin accidentally
                if let Some(cur) = env.state.pinned_shortcuts.iter().position(|p| {
                    p.id == key
                        || normalize_group_key(&p.executable_path, &p.display_name) == key_low
                }) {
                    let item = env.state.pinned_shortcuts.remove(cur);
                    let dst = if target_pinned {
                        target_idx.min(env.state.pinned_shortcuts.len())
                    } else {
                        env.state.pinned_shortcuts.len()
                    };
                    env.state.pinned_shortcuts.insert(dst, item);
                    env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                    changed = true;
                }
            } else if target_pinned {
                // Dragging an unpinned running app into the pinned zone auto-pins it at that exact slot!
                if let Some(grp) = env
                    .state
                    .dock_groups
                    .iter()
                    .find(|g| g.group_key == key_low)
                    .cloned()
                {
                    let launch_path = if let Some(au) = grp.aumid.as_ref().filter(|a| !a.trim().is_empty()) {
                        if grp.executable_path.is_empty() || is_windows_apps_sandbox_path(&grp.executable_path) {
                            format!("appsfolder:{}", au.trim())
                        } else {
                            grp.executable_path.clone()
                        }
                    } else if is_windows_apps_sandbox_path(&grp.executable_path) {
                        env.state
                            .resolve_launch_fallback(&grp.executable_path, &grp.display_name, None)
                            .unwrap_or_else(|| grp.executable_path.clone())
                    } else if !grp.executable_path.is_empty() {
                        grp.executable_path.clone()
                    } else {
                        String::new()
                    };
                    if !launch_path.is_empty() {
                        let id = format!(
                            "pin-{:x}",
                            env.now_ms ^ (env.state.pinned_shortcuts.len() as u64 * 131 + 7)
                        );
                        let dst = target_idx.min(env.state.pinned_shortcuts.len());
                        env.state.pinned_shortcuts.insert(
                            dst,
                            PinnedShortcut {
                                id,
                                display_name: grp.display_name.clone(),
                                executable_path: launch_path,
                                arguments: String::new(),
                                icon_key: None,
                            },
                        );
                        env.state.running_group_order.retain(|k| k != &key_low);
                        env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                        env.post_toast(
                            "Dock'a Sabitlendi",
                            &format!("{} seçtiğiniz sıraya sabitlendi.", grp.display_name),
                            None,
                        );
                        changed = true;
                    }
                }
            } else if reorder_running_group(&mut env.state.running_group_order, &key_low, target_idx)
            {
                changed = true;
            }

            if changed {
                update_stable_orders(
                    &env.state.open_windows,
                    &env.state.pinned_shortcuts,
                    &mut env.state.running_group_order,
                    &mut env.state.window_seen_order,
                );
                env.state.dock_groups = build_dock_groups_ordered(
                    &env.state.pinned_shortcuts,
                    &env.state.open_windows,
                    None,
                    &env.state.running_group_order,
                    &env.state.window_seen_order,
                );
                *env.needs_state_push = true;
            }
        }
        "launchNewInstance" => {
            let key = str_prop(msg, "key").trim();
            let path = str_prop(msg, "path").trim();
            let mut launched_target: Option<String> = None;
            if !key.is_empty() {
                if let Some(g) = env
                    .state
                    .dock_groups
                    .iter()
                    .find(|g| g.group_key.eq_ignore_ascii_case(key))
                    .cloned()
                {
                    launch_dock_group_reliably(env, &g);
                    if !g.executable_path.is_empty() {
                        launched_target = Some(g.executable_path);
                    }
                } else if !path.is_empty() {
                    launch_path_with_fallback(env, path);
                    launched_target = Some(path.to_string());
                } else if let Some(resolved) = env.state.resolve_launch_fallback("", key, None) {
                    launch_path_with_fallback(env, &resolved);
                    launched_target = Some(resolved);
                }
            } else if !path.is_empty() {
                launch_path_with_fallback(env, path);
                launched_target = Some(path.to_string());
            }
            if let Some(target_p) = launched_target {
                *env.state.frecency.entry(target_p).or_insert(0) += 1;
                env.aux_store.save_frecency(&env.state.frecency);
                let j = json!({ "type": "frecency", "frecency": env.state.frecency }).to_string();
                env.crown.post_json(&j);
            }
        }
        "closeAllGroupWindows" => {
            let key = str_prop(msg, "key");
            if let Some(g) = env.state.dock_groups.iter().find(|g| g.group_key == key) {
                for w in &g.windows {
                    close_window(w.hwnd);
                }
            }
            *env.needs_state_push = true;
        }
        "requestAppJumpList" => {
            let group_key = str_prop(msg, "groupKey").trim();
            if !group_key.is_empty() {
                if let Some(g) = env
                    .state
                    .dock_groups
                    .iter()
                    .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
                    .cloned()
                {
                    env.state.active_jump_list_items.clear();
                    env.state.active_jump_list_group_key = Some(g.group_key.clone());
                    let surface_id = env
                        .docks
                        .iter()
                        .find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id))
                        .map(|d| d.surface_id)
                        .unwrap_or(1);
                    let hwnd = g.windows.first().map(|w| w.hwnd);
                    let exe_path = if !g.executable_path.trim().is_empty() {
                        g.executable_path.clone()
                    } else {
                        g.windows
                            .first()
                            .map(|w| w.executable_path.clone())
                            .unwrap_or_default()
                    };
                    let aumid = g
                        .aumid
                        .clone()
                        .or_else(|| g.windows.iter().find_map(|w| w.aumid.clone()));
                    let process_name = g
                        .windows
                        .first()
                        .map(|w| w.process_name.clone())
                        .unwrap_or_default();
                    let _ = env.bg_tx.try_send(BgCommand::LoadAppJumpList {
                        surface_id,
                        monitor_id: source_mon_id.to_string(),
                        group_key: g.group_key,
                        hwnd,
                        exe_path,
                        aumid,
                        process_name,
                    });
                }
            }
        }
        "runJumpListItem" => {
            let group_key = str_prop(msg, "groupKey").trim();
            let item_id = str_prop(msg, "itemId").trim();
            if let Some(item) = resolve_jump_list_item_from_state(env.state, group_key, item_id) {
                let _ = env.bg_tx.try_send(BgCommand::ExecuteJumpListItem(item));
            } else if !item_id.is_empty() {
                env.logger.warn(
                    "JUMPLIST",
                    "UNKNOWN_ITEM_ID",
                    &format!("Rejected unknown/stale jump list itemId='{item_id}' group='{group_key}'"),
                );
            }
        }
        "runAppAsAdmin" => {
            let group_key = str_prop(msg, "groupKey").trim();
            if let Some(g) = env
                .state
                .dock_groups
                .iter()
                .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
                .cloned()
            {
                if let Some(target) = resolve_group_local_exe_path(env.state, &g) {
                    let _ = env.bg_tx.try_send(BgCommand::LaunchAppAsAdmin {
                        target,
                        app_name: g.display_name,
                    });
                } else {
                    env.logger.warn(
                        "LAUNCH",
                        "ADMIN_LAUNCH_UNSUPPORTED",
                        &format!("Cannot elevate '{}' (sandboxed or missing local exe)", g.group_key),
                    );
                    env.post_toast(
                        "Yönetici Başlatma Desteklenmiyor",
                        &format!("{} doğrudan yönetici olarak başlatılamaz.", g.display_name),
                        None,
                    );
                }
            }
        }
        "revealAppLocation" => {
            let group_key = str_prop(msg, "groupKey").trim();
            if let Some(g) = env
                .state
                .dock_groups
                .iter()
                .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
                .cloned()
            {
                if let Some(target) = resolve_group_local_exe_path(env.state, &g) {
                    match reveal_local_path(&target) {
                        Ok(()) => {
                            *env.state.frecency.entry(target).or_insert(0) += 1;
                            env.aux_store.save_frecency(&env.state.frecency);
                            let j = json!({ "type": "frecency", "frecency": env.state.frecency }).to_string();
                            env.crown.post_json(&j);
                        }
                        Err(e) => {
                            env.logger.warn(
                                "BRIDGE",
                                "REVEAL_APP_LOC_FAILED",
                                &format!("group='{}' path='{target}' err={e}", g.group_key),
                            );
                            env.post_toast("Konum Açılamadı", "Uygulamanın dosya konumu bulunamadı.", None);
                        }
                    }
                } else {
                    env.post_toast(
                        "Konum Açılamadı",
                        &format!("{} için yerel dosya konumu bulunamadı.", g.display_name),
                        None,
                    );
                }
            }
        }
        "launchAppNewWindow" => {
            let group_key = str_prop(msg, "groupKey").trim();
            if !group_key.is_empty() {
                let mut launched_target: Option<String> = None;
                if let Some(g) = env
                    .state
                    .dock_groups
                    .iter()
                    .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
                    .cloned()
                {
                    launch_dock_group_reliably(env, &g);
                    if !g.executable_path.is_empty() {
                        launched_target = Some(g.executable_path);
                    } else if let Some(au) = g.aumid {
                        launched_target = Some(format!("appsfolder:{au}"));
                    }
                } else if let Some(resolved) = env.state.resolve_launch_fallback("", group_key, None) {
                    launch_path_with_fallback(env, &resolved);
                    launched_target = Some(resolved);
                }
                if let Some(target_p) = launched_target {
                    *env.state.frecency.entry(target_p).or_insert(0) += 1;
                    env.aux_store.save_frecency(&env.state.frecency);
                    let j = json!({ "type": "frecency", "frecency": env.state.frecency }).to_string();
                    env.crown.post_json(&j);
                }
            }
        }
        "focusGroupForDrop" => {
            let key = str_prop(msg, "key");
            if let Some(g) = env.state.dock_groups.iter().find(|g| g.group_key == key) {
                if let Some(w) = g.windows.first() {
                    focus_window(w.hwnd);
                }
            }
        }
        "showDwmPreview" => {
            let hwnd = i64_prop(msg, "hwnd", 0) as isize;
            if hwnd != 0 && env.state.prefs.dwm_live_preview_enabled {
                if let Some(dw) = env.docks.iter().find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id)) {
                    let vw = f64_prop(msg, "vw", dw.bounds_px.width as f64).max(1.0);
                    let vh = f64_prop(msg, "vh", dw.bounds_px.height as f64).max(1.0);
                    let sx = dw.bounds_px.width as f64 / vw;
                    let sy = dw.bounds_px.height as f64 / vh;
                    let hl = f64_prop(msg, "hubLeft", 0.0);
                    let ht = f64_prop(msg, "hubTop", 0.0);
                    let hw = f64_prop(msg, "hubWidth", 260.0);
                    let hh = f64_prop(msg, "hubHeight", 52.0);
                    let px_w = (260.0 * dw.dpi_scale as f64).round() as i32;
                    let px_h = (154.0 * dw.dpi_scale as f64).round() as i32;
                    let mon_b = enumerate_monitors()
                        .into_iter()
                        .find(|m| m.descriptor.device_id.eq_ignore_ascii_case(source_mon_id))
                        .map(|m| m.descriptor.bounds)
                        .unwrap_or_else(|| PhysicalRect::new(0, 0, dw.bounds_px.width.max(1280), (dw.bounds_px.y + dw.bounds_px.height).max(720)));
                    let edge = env.state.prefs.effective_dock_edge();
                    let (raw_x, raw_y) = match edge {
                        "Left" => (
                            dw.bounds_px.x + dw.bounds_px.width + 10,
                            dw.bounds_px.y + ((ht + hh * 0.5) * sy).round() as i32 - px_h / 2,
                        ),
                        "Right" => (
                            dw.bounds_px.x - px_w - 10,
                            dw.bounds_px.y + ((ht + hh * 0.5) * sy).round() as i32 - px_h / 2,
                        ),
                        _ => (
                            dw.bounds_px.x + ((hl + hw * 0.5) * sx).round() as i32 - px_w / 2,
                            dw.bounds_px.y + (ht * sy).round() as i32 - px_h - 10,
                        ),
                    };
                    let min_x = mon_b.x + 8;
                    let max_x = (mon_b.x + mon_b.width - px_w - 8).max(min_x);
                    let min_y = mon_b.y + 8;
                    let max_y = (mon_b.y + mon_b.height - px_h - 8).max(min_y);
                    let px = raw_x.clamp(min_x, max_x);
                    let py = raw_y.clamp(min_y, max_y);
                    if let Some(prev) = env.dwm_preview.as_mut() {
                        prev.show(hwnd, PhysicalRect::new(px, py, px_w, px_h));
                    }
                }
            }
        }
        "hideDwmPreview" => {
            if let Some(prev) = env.dwm_preview.as_mut() {
                prev.hide();
            }
        }

        // ── Custom Dock Folders (+ Klasör Ekle & Folder Stack) ──
        "pickDockFolder" => {
            let _ = env.bg_tx.try_send(BgCommand::PickDockFolder);
        }
        "removeDockFolder" => {
            let path = str_prop(msg, "path");
            if let Some(list) = env.state.prefs.dock_folder_paths.as_mut() {
                list.retain(|p| !p.eq_ignore_ascii_case(path));
                env.save_prefs();
                *env.needs_state_push = true;
            }
        }
        "requestFolderStack" => {
            let path = str_prop(msg, "path");
            if !path.is_empty() {
                let _ = env.bg_tx.try_send(BgCommand::ReadFolderStack {
                    monitor_id: source_mon_id.to_string(),
                    path: path.to_string(),
                });
            }
        }

        // ── OmniSearch, Launch & Local File Search ──
        "launchPath" => {
            let p = str_prop(msg, "path").trim();
            if !p.is_empty() {
                if is_rejected_launch_path(p) {
                    env.logger.warn("BRIDGE", "UNSAFE_CMDRUN_REJECTED", &format!("Rejected cmdrun in launchPath: '{p}'"));
                    env.post_toast("Engellenmiş Hedef", "Güvenlik nedeniyle cmdrun: genel başlatıcıda engellendi.", None);
                } else {
                    *env.state.frecency.entry(p.to_string()).or_insert(0) += 1;
                    env.aux_store.save_frecency(&env.state.frecency);
                    launch_path_with_fallback(env, p);
                    let j = json!({ "type": "frecency", "frecency": env.state.frecency }).to_string();
                    env.crown.post_json(&j);
                }
            }
        }
        "runOmniCommand" => {
            let cmd = str_prop(msg, "cmd").trim();
            if !cmd.is_empty() {
                if let Err(e) = run_quick_shell_command(cmd) {
                    env.logger.warn("BRIDGE", "OMNI_CMD_FAILED", &format!("cmd='{cmd}' err={e}"));
                    env.post_toast("Komut Çalıştırılamadı", &e, None);
                }
            }
        }
        "revealPath" => {
            let p = str_prop(msg, "path").trim();
            if !p.is_empty() {
                match reveal_local_path(p) {
                    Ok(()) => {
                        *env.state.frecency.entry(p.to_string()).or_insert(0) += 1;
                        env.aux_store.save_frecency(&env.state.frecency);
                        let j = json!({ "type": "frecency", "frecency": env.state.frecency }).to_string();
                        env.crown.post_json(&j);
                    }
                    Err(e) => {
                        env.logger.warn("BRIDGE", "REVEAL_PATH_FAILED", &format!("path='{p}' err={e}"));
                        env.post_toast("Konum Açılamadı", "Seçilen dosya veya klasör bulunamadı.", None);
                    }
                }
            }
        }
        "openWebUrl" => {
            let url = str_prop(msg, "url").trim();
            if !open_safe_web_url(url) {
                env.logger.warn("BRIDGE", "INVALID_WEB_URL", &format!("Rejected URL: '{url}'"));
                env.post_toast("Geçersiz Web Adresi", "Yalnızca http:// veya https:// adresleri açılabilir.", None);
            }
        }
        "openUri" => {
            let uri = str_prop(msg, "uri").trim();
            if !uri.is_empty() {
                if is_safe_external_uri(uri) {
                    let _ = launch_target(uri);
                } else {
                    env.logger.warn("BRIDGE", "UNSAFE_URI_REJECTED", &format!("Rejected URI: '{uri}'"));
                    env.post_toast("Engellenmiş URI", "Güvenlik nedeniyle bu URI şeması engellendi.", None);
                }
            }
        }
        "searchLocalFiles" => {
            let q = str_prop(msg, "query").to_string();
            let seq = i64_prop(msg, "seq", 0).max(0) as u64;
            let _ = env.bg_tx.try_send(BgCommand::SearchFiles { query: q, seq });
        }

        // ── Notifications ──
        "markNotificationsRead" => {
            env.state.unread_notif_count = 0;
            *env.needs_state_push = true;
        }
        "activateNotification" => {
            let id_raw = str_prop(msg, "id");
            let nid = id_raw.strip_prefix("sys-").unwrap_or(id_raw).parse::<i64>().unwrap_or(-1);
            if let Some(n) = env.state.notifications.iter().find(|n| n.notification_id == nid).cloned() {
                let pid_key = n.primary_id.trim().to_ascii_lowercase();
                env.state.live_toast_unread.remove(&pid_key);
                for events in env.state.live_toast_unread.values_mut() {
                    events.retain(|&(id, _)| id != nid);
                }
                env.state.live_toast_unread.retain(|_, events| !events.is_empty());
                let _ = activate_notification(&n, &env.state.open_windows);
            }
            release_crown_interactive(env);
            *env.needs_state_push = true;
        }
        "dismissNotification" => {
            let id_raw = str_prop(msg, "id");
            if let Ok(nid) = id_raw.strip_prefix("sys-").unwrap_or(id_raw).parse::<i64>() {
                let ver = env.state.sys_notif_versions.get(&nid).copied().unwrap_or((0, 0));
                env.state.dismissed_sys_notif_ids.insert(nid, ver);
                env.state.notifications.retain(|n| n.notification_id != nid);
                for events in env.state.live_toast_unread.values_mut() {
                    events.retain(|&(id, _)| id != nid);
                }
                env.state.live_toast_unread.retain(|_, events| !events.is_empty());
                *env.needs_state_push = true;
            }
        }
        "clearNotifications" => {
            for n in &env.state.notifications {
                let ver = env
                    .state
                    .sys_notif_versions
                    .get(&n.notification_id)
                    .copied()
                    .unwrap_or((0, 0));
                env.state.dismissed_sys_notif_ids.insert(n.notification_id, ver);
            }
            env.state.notifications.clear();
            env.state.unread_notif_count = 0;
            env.state.live_toast_unread.clear();
            *env.needs_state_push = true;
        }
        "toggleMuteAppNotifications" => {
            let app_key = {
                let k = str_prop(msg, "appKey").trim();
                if k.is_empty() { str_prop(msg, "app").trim() } else { k }
            }
            .to_ascii_lowercase();
            if !app_key.is_empty() {
                if let Some(pos) = env
                    .state
                    .prefs
                    .muted_notification_apps
                    .iter()
                    .position(|a| a.eq_ignore_ascii_case(&app_key))
                {
                    env.state.prefs.muted_notification_apps.remove(pos);
                    env.post_toast("Bildirim Sesi Açıldı", &app_key, None);
                } else {
                    env.state.prefs.muted_notification_apps.push(app_key.clone());
                    env.state.prefs.muted_notification_apps.truncate(64);
                    env.state.live_toast_unread.retain(|k, _| !k.contains(&app_key));
                    env.post_toast("Uygulama Bildirimleri Susturuldu", &app_key, None);
                }
                env.save_prefs();
                *env.needs_state_push = true;
            }
        }
        "clearNotificationsByApp" => {
            let app_key = {
                let k = str_prop(msg, "appKey").trim();
                if k.is_empty() { str_prop(msg, "app").trim() } else { k }
            }
            .to_ascii_lowercase();
            if !app_key.is_empty() {
                for n in &env.state.notifications {
                    if is_notification_app_muted(std::slice::from_ref(&app_key), &n.app_name, &n.primary_id) {
                        let ver = env
                            .state
                            .sys_notif_versions
                            .get(&n.notification_id)
                            .copied()
                            .unwrap_or((0, 0));
                        env.state.dismissed_sys_notif_ids.insert(n.notification_id, ver);
                    }
                }
                env.state
                    .notifications
                    .retain(|n| !is_notification_app_muted(std::slice::from_ref(&app_key), &n.app_name, &n.primary_id));
                env.state.live_toast_unread.retain(|k, _| !k.contains(&app_key));
                env.aurora_db.delete_notifications_by_app(&app_key);
                env.state.notification_history_cache =
                    env.aurora_db.load_notification_history("", "", 40);
                env.state.notification_history_filtered = None;
                *env.needs_state_push = true;
            }
        }
        "clearNotificationHistory" => {
            env.aurora_db.clear_notification_history();
            env.state.notification_history_cache.clear();
            env.state.notification_history_filtered = None;
            env.post_toast("Bildirim Geçmişi Temizlendi", "Kalıcı bildirim arşivi sıfırlandı.", None);
            *env.needs_state_push = true;
        }
        "searchNotificationHistory" => {
            let q = str_prop(msg, "query").trim();
            let app_filter = str_prop(msg, "appFilter").trim();
            let items_vec = if q.is_empty() && app_filter.is_empty() {
                env.state.notification_history_filtered = None;
                env.state.notification_history_cache.clone()
            } else {
                let filtered = env.aurora_db.load_notification_history(q, app_filter, 40);
                env.state.notification_history_filtered = Some(filtered.clone());
                filtered
            };
            let items: Vec<Value> = items_vec
                .iter()
                .map(notification_history_dto)
                .collect();
            let reply = json!({
                "type": "notificationHistoryResults",
                "query": q,
                "appFilter": app_filter,
                "items": items,
            })
            .to_string();
            env.crown.post_json(&reply);
            *env.needs_state_push = true;
        }

        // ── Dock Appearance, Mode, WorkArea & Shell Preferences ──
        "toggleHideNativeTaskbar" => {
            toggle_hide_native_taskbar_in_state(env.state);
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "toggleDockPinMode" => {
            let pinned = env.state.effective_reserve_dock_work_area_runtime()
                && env.state.prefs.effective_dock_mode() == "AlwaysVisible";
            if pinned {
                env.state.prefs.reserve_dock_work_area = Some(false);
                env.state.prefs.dock_visibility_mode = Some("SmartDodge".into());
                env.state.prefs.dock_auto_hide = false;
                env.post_toast("Yüzen Dock", "Akıllı Kaçış (Intellihide) etkin.", None);
            } else {
                if env.state.diag_safe_mode {
                    env.state.diag_safe_mode = false;
                }
                env.state.prefs.reserve_dock_work_area = Some(true);
                env.state.prefs.dock_visibility_mode = Some("AlwaysVisible".into());
                env.state.prefs.dock_auto_hide = false;
                env.post_toast("Sabit Çubuk", "Çalışma alanı korumalı sabit bar etkin.", None);
            }
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "toggleReserveDockWorkArea" => {
            toggle_reserve_dock_work_area_in_state(env.state);
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "toggleDockAutoHide" => {
            let next = env.state.prefs.effective_dock_mode() != "AutoHide";
            env.state.prefs.dock_auto_hide = next;
            env.state.prefs.dock_visibility_mode = Some(if next { "AutoHide" } else { "AlwaysVisible" }.into());
            env.state.prefs.reserve_dock_work_area = Some(!next);
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_state_push = true;
        }
        "setDockAutoHideMode" => {
            env.state.prefs.dock_visibility_mode = Some("AutoHide".into());
            env.state.prefs.dock_auto_hide = true;
            env.state.prefs.reserve_dock_work_area = Some(false);
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_state_push = true;
        }
        "setDockMode" => {
            let mode = match str_prop(msg, "mode") {
                "SmartDodge" => "SmartDodge",
                "AutoHide" => "AutoHide",
                _ => "AlwaysVisible",
            };
            env.state.prefs.dock_visibility_mode = Some(mode.into());
            env.state.prefs.dock_auto_hide = mode == "AutoHide";
            env.state.prefs.reserve_dock_work_area = Some(mode == "AlwaysVisible");
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "cycleDockVisibilityMode" => {
            let next = match env.state.prefs.effective_dock_mode() {
                "AlwaysVisible" => "SmartDodge",
                "SmartDodge" => "AutoHide",
                _ => "AlwaysVisible",
            };
            env.state.prefs.dock_visibility_mode = Some(next.into());
            env.state.prefs.dock_auto_hide = next == "AutoHide";
            env.state.prefs.reserve_dock_work_area = Some(next == "AlwaysVisible");
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "toggleDockBarLayout" => {
            env.state.prefs.dock_bar_layout = if env.state.prefs.effective_dock_bar_layout() == "Split3Zone" {
                "Centered".into()
            } else {
                "Split3Zone".into()
            };
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setDockDensity" => {
            env.state.prefs.dock_density = str_prop(msg, "density").into();
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "setDockEdge" => {
            env.state.prefs.dock_edge = str_prop(msg, "edge").into();
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "setDockScale" => {
            let raw = if msg.get("value").is_some() {
                i64_prop(msg, "value", 100)
            } else {
                i64_prop(msg, "scale", 100)
            };
            env.state.prefs.dock_scale_percent = raw.clamp(75, 135) as i32;
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "setMagnification" => {
            env.state.prefs.dock_magnification_percent = i64_prop(msg, "value", 48).clamp(0, 80) as i32;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "resetDockLayout" | "resetDockTransform" => {
            env.state.prefs.dock_scale_percent = 100;
            env.state.prefs.dock_offset_percent = 0;
            env.state.prefs.dock_magnification_percent = 48;
            env.state.prefs.dock_edge = "Bottom".into();
            env.save_prefs();
            *env.needs_taskbar_sync = true;
            *env.needs_bounds_sync = true;
            *env.needs_state_push = true;
        }
        "togglePerMonitorFilter" => {
            env.state.prefs.per_monitor_window_filter = !env.state.prefs.per_monitor_window_filter;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleSmartTidy" => {
            env.state.prefs.smart_tidy_enabled = !env.state.prefs.smart_tidy_enabled;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleCrownPinned" => {
            env.state.prefs.crown_pinned = !env.state.prefs.crown_pinned;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleDwmLivePreview" => {
            env.state.prefs.dwm_live_preview_enabled = !env.state.prefs.dwm_live_preview_enabled;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleSysNotifBridge" => {
            let next = env.state.prefs.effective_notification_mode() != "aurora-mirror";
            env.state.prefs.system_notification_bridge_enabled = next;
            env.state.prefs.notification_mode = if next {
                "aurora-mirror".into()
            } else {
                env.state.unread_notif_count = 0;
                "windows-native".into()
            };
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleWinKeyOmni" => {
            env.state.prefs.win_key_opens_omni_search = !env.state.prefs.win_key_opens_omni_search;
            env.save_prefs();
            *env.needs_hotkey_sync = true;
            *env.needs_state_push = true;
        }
        "cycleOmniHotkey" => {
            env.state.prefs.omni_hotkey_preset = match env.state.prefs.omni_hotkey_preset.as_str() {
                "Alt+Space" => "Ctrl+Space".into(),
                "Ctrl+Space" => "Ctrl+Shift+Space".into(),
                _ => "Alt+Space".into(),
            };
            env.save_prefs();
            *env.needs_hotkey_sync = true;
            *env.needs_state_push = true;
        }
        "toggleHardwareOsd" => {
            env.state.prefs.hardware_osd_enabled = !env.state.prefs.hardware_osd_enabled;
            env.save_prefs();
            *env.needs_hotkey_sync = true;
            *env.needs_state_push = true;
        }
        "toggleAltDrag" => {
            env.state.prefs.alt_drag_enabled = !env.state.prefs.alt_drag_enabled;
            set_alt_drag_enabled(env.state.prefs.alt_drag_enabled);
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleClockSeconds" => {
            env.state.prefs.show_clock_seconds = !env.state.prefs.show_clock_seconds;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleSnapZones" => {
            env.state.prefs.snap_zones_enabled = !env.state.prefs.snap_zones_enabled;
            set_snap_zones_enabled(env.state.prefs.snap_zones_enabled);
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "setSnapZonePreset" => {
            env.state.prefs.snap_zone_preset = str_prop(msg, "preset").into();
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleClipboardAutoPaste" => {
            env.state.prefs.clipboard_auto_paste_enabled = !env.state.prefs.clipboard_auto_paste_enabled;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleAutoCheckUpdates" => {
            env.state.prefs.auto_check_updates_enabled = !env.state.prefs.auto_check_updates_enabled;
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "toggleStartup" => {
            let next = !env.state.cached_startup_enabled;
            if set_startup_enabled(next) {
                env.state.cached_startup_enabled = is_startup_enabled();
                env.post_toast(
                    "Başlangıç",
                    if env.state.cached_startup_enabled {
                        "Windows açılışında otomatik başlayacak."
                    } else {
                        "Otomatik başlatma kapatıldı."
                    },
                    None,
                );
            } else {
                env.logger.warn("STARTUP", "TOGGLE_FAILED", "set_startup_enabled returned false");
                env.state.cached_startup_enabled = is_startup_enabled();
                env.post_toast("Başlangıç Ayarı Hatası", "Kayıt defteri güncellenemedi.", None);
            }
            *env.needs_state_push = true;
        }
        "toggleWeatherNet" => {
            env.state.weather_net_enabled = !env.state.weather_net_enabled;
            if env.state.weather_net_enabled {
                let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
            }
            *env.needs_state_push = true;
        }
        "refreshWeather" => {
            env.state.weather_net_enabled = true;
            let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
            *env.needs_state_push = true;
        }
        "searchWeatherCity" => {
            let query = str_prop(msg, "query").trim().to_string();
            let _ = env.bg_tx.try_send(BgCommand::SearchWeatherCity { query });
        }
        "setWeatherLocation" => {
            let city = str_prop(msg, "city").trim();
            let lat = f64_prop(msg, "lat", env.state.prefs.weather_lat);
            let lon = f64_prop(msg, "lon", env.state.prefs.weather_lon);
            if lat.is_finite() && (-90.0..=90.0).contains(&lat) && lon.is_finite() && (-180.0..=180.0).contains(&lon) {
                if !city.is_empty() {
                    env.state.prefs.weather_city = city.chars().take(80).collect();
                }
                env.state.prefs.weather_lat = lat;
                env.state.prefs.weather_lon = lon;
                env.state.prefs.normalize();
                env.save_prefs();
                let _ = env.bg_tx.try_send(env.state.refresh_weather_cmd());
                env.post_toast("Hava Durumu Konumu", &env.state.prefs.weather_city.clone(), None);
                *env.needs_state_push = true;
            }
        }

        // ── Audio, Brightness, Media, Hardware & System Controls ──
        "setVolume" => {
            let v = i64_prop(msg, "value", 50).clamp(0, 100) as u8;
            env.audio.set_master_volume(v);
            env.state.audio.master_volume_percent = v;
            env.state.audio.is_master_muted = false;
            env.post_osd("volume", "Ses", &format!("%{v}"), Some(v), true, 1400);
            *env.needs_state_push = true;
        }
        "adjustVolumeDelta" => {
            let d = i64_prop(msg, "delta", 2);
            let next = compute_next_volume_step(env.state.audio.master_volume_percent, d > 0);
            env.audio.set_master_volume(next);
            env.state.audio.master_volume_percent = next;
            env.state.audio.is_master_muted = false;
            env.post_osd("volume", "Ses", &format!("%{next}"), Some(next), true, 1400);
            *env.needs_state_push = true;
        }
        "toggleMute" => {
            let muted = env.audio.toggle_master_mute();
            env.state.audio.is_master_muted = muted;
            let pct = env.state.audio.master_volume_percent;
            let vol_str = format!("%{pct}");
            env.post_osd(
                if muted { "mute" } else { "volume" },
                "Ses",
                if muted { "Sessiz" } else { &vol_str },
                Some(if muted { 0 } else { pct }),
                !muted,
                1400,
            );
            *env.needs_state_push = true;
        }
        "toggleMicMute" => {
            let allow_bt = env.state.privacy.mic_active;
            if let Some(muted) = env.audio.toggle_mic_mute(allow_bt) {
                env.state.audio.is_mic_muted = muted;
                env.state.audio.mic_supported = true;
                env.post_osd("mic", "Mikrofon", if muted { "KAPALI" } else { "AÇIK" }, None, !muted, 1400);
                *env.needs_state_push = true;
            } else if env.state.audio.mic_bt_hfp_guarded {
                env.post_toast(
                    "Bluetooth HFP Koruması",
                    "Kulaklık stereo kalitesini korumak için HFP mikrofonu devre dışı tutuldu.",
                    None,
                );
            } else {
                env.post_toast(
                    "Mikrofon Bulunamadı",
                    "Aktif bir giriş cihazı algılanmadı.",
                    None,
                );
            }
        }
        "setMicVolume" => {
            let val = i64_prop(msg, "value", 50).clamp(0, 100) as u8;
            if let Some((pct, muted)) = env.audio.set_mic_volume(val, env.state.privacy.mic_active) {
                env.state.audio.mic_volume_percent = pct;
                env.state.audio.is_mic_muted = muted;
                env.state.audio.mic_supported = true;
                *env.needs_state_push = true;
            } else if env.state.audio.mic_bt_hfp_guarded {
                env.post_toast(
                    "Bluetooth HFP Koruması",
                    "Kulaklık stereo kalitesini korumak için HFP mikrofonu devre dışı tutuldu.",
                    None,
                );
            }
        }
        "setAudioInputDevice" => {
            let id = str_prop(msg, "id");
            if !id.is_empty() && env.audio.set_default_input_device(id) {
                env.audio.rebind_audio_callbacks(env.state.privacy.mic_active);
                let mut label = "Mikrofon Güncellendi".to_string();
                env.state.audio.default_input_id = id.to_string();
                for inp in &mut env.state.audio.inputs {
                    inp.is_default = inp.id == id;
                    if inp.is_default {
                        label = inp.name.clone();
                    }
                }
                if label != "Mikrofon Güncellendi" && !label.is_empty() {
                    env.state.audio.default_input_name = label.clone();
                }
                let _ = env.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
                    include_sessions: true,
                    allow_bt_hfp_mic: env.state.privacy.mic_active,
                });
                env.post_toast("Mikrofon Girişi", &label, None);
                *env.needs_state_push = true;
            }
        }
        "openMicPrivacySettings" => {
            let _ = launch_target("ms-settings:privacy-microphone");
            env.post_toast(
                "Mikrofon Gizlilik Ayarları",
                "Windows mikrofon gizlilik ayarları açıldı.",
                None,
            );
        }
        "setAudioOutputDevice" => {
            let id = str_prop(msg, "id");
            if env.audio.set_default_output_device(id) {
                env.audio.rebind_audio_callbacks(env.state.privacy.mic_active);
                let label = env
                    .state
                    .audio
                    .outputs
                    .iter()
                    .find(|o| o.id == id)
                    .map(|o| o.name.clone())
                    .unwrap_or_else(|| "Ses Çıkışı Güncellendi".into());
                if !label.is_empty() {
                    env.state.audio.default_output_name = label.clone();
                }
                let _ = env
                    .bg_tx
                    .try_send(BgCommand::RefreshAudioSnapshot {
                        include_sessions: true,
                        allow_bt_hfp_mic: env.state.privacy.mic_active,
                    });
                env.post_toast("Ses Çıkışı", &label, None);
                *env.needs_state_push = true;
            }
        }
        "setAppVolume" => {
            let pid = i64_prop(msg, "pid", 0).max(0) as u32;
            let val = i64_prop(msg, "value", 50).clamp(0, 100) as u8;
            env.audio.set_app_volume(pid, val);
            if let Some(s) = env.state.audio.app_sessions.iter_mut().find(|a| a.process_id == pid) {
                s.volume_percent = val;
                if val > 0 {
                    s.is_muted = false;
                }
            }
            *env.needs_state_push = true;
        }
        "toggleAppMute" => {
            let req_pid = i64_prop(msg, "pid", 0).max(0) as u32;
            let gkey = str_prop(msg, "groupKey").trim().to_ascii_lowercase();
            let resolved_pid = if req_pid > 0 {
                Some(req_pid)
            } else {
                env.state
                    .audio
                    .app_sessions
                    .iter()
                    .find(|s| normalize_group_key(&s.process_name, "") == gkey)
                    .map(|s| s.process_id)
            };
            if let Some(pid) = resolved_pid {
                if let Some(muted) = env.audio.toggle_app_mute(pid) {
                    let mut app_label = "Uygulama Sesi".to_string();
                    let mut vol_pct = 100u8;
                    if let Some(s) = env.state.audio.app_sessions.iter_mut().find(|a| a.process_id == pid) {
                        s.is_muted = muted;
                        app_label = s.display_name.clone();
                        vol_pct = s.volume_percent;
                    }
                    let val_str = if muted { "Sessiz".into() } else { format!("%{vol_pct}") };
                    env.post_osd(
                        if muted { "mute" } else { "volume" },
                        &app_label,
                        &val_str,
                        Some(if muted { 0 } else { vol_pct }),
                        !muted,
                        1300,
                    );
                    *env.needs_state_push = true;
                }
            }
        }
        "adjustAppVolumeDelta" => {
            let req_pid = i64_prop(msg, "pid", 0).max(0) as u32;
            let gkey = str_prop(msg, "groupKey").trim().to_ascii_lowercase();
            let delta = i64_prop(msg, "delta", 5).clamp(-25, 25) as i8;
            let resolved_pid = if req_pid > 0 {
                Some(req_pid)
            } else {
                env.state
                    .audio
                    .app_sessions
                    .iter()
                    .find(|s| normalize_group_key(&s.process_name, "") == gkey)
                    .map(|s| s.process_id)
            };
            if let Some(pid) = resolved_pid {
                if let Some((next_vol, muted)) = env.audio.adjust_app_volume(pid, delta) {
                    let mut app_label = "Uygulama Sesi".to_string();
                    if let Some(s) = env.state.audio.app_sessions.iter_mut().find(|a| a.process_id == pid) {
                        s.volume_percent = next_vol;
                        s.is_muted = muted;
                        app_label = s.display_name.clone();
                    }
                    let val_str = format!("%{next_vol}");
                    env.post_osd("volume", &app_label, &val_str, Some(next_vol), !muted, 1200);
                    *env.needs_state_push = true;
                }
            }
        }
        "cycleAudioOutput" => {
            if let Some(dev_name) = env.audio.cycle_default_output_device() {
                env.audio.rebind_audio_callbacks(env.state.privacy.mic_active);
                env.state.audio.default_output_name = dev_name.clone();
                let _ = env
                    .bg_tx
                    .try_send(BgCommand::RefreshAudioSnapshot {
                        include_sessions: true,
                        allow_bt_hfp_mic: env.state.privacy.mic_active,
                    });
                env.post_toast("Ses Çıkışı Değişti", &dev_name, None);
                *env.needs_state_push = true;
            }
        }
        "adjustBrightnessDelta" => {
            let delta = i64_prop(msg, "delta", 5).clamp(-30, 30);
            if let Some(m) = env.state.monitors_brightness.first_mut() {
                let next = (m.brightness_percent as i64 + delta).clamp(5, 100) as u8;
                let id = m.id.clone();
                m.brightness_percent = next;
                let _ = env.bg_tx.try_send(BgCommand::SetMonitorBrightness { id, pct: next });
                env.post_osd("brightness", "Parlaklık", &format!("%{next}"), Some(next), true, 1200);
                *env.needs_state_push = true;
            }
        }
        "setAppAudioOutput" => {
            env.post_toast(
                "Uygulama Ses Yönlendirmesi",
                "Windows 11'de uygulama bazlı ses çıkışı Windows Ses Karıştırıcısı'ndan ayarlanır.",
                None,
            );
        }
        "setBrightness" => {
            let val = i64_prop(msg, "value", 75).clamp(0, 100) as u8;
            if let Some(first_id) = env.state.monitors_brightness.first().map(|m| m.id.clone()) {
                if let Some(m) = env.state.monitors_brightness.first_mut() {
                    m.brightness_percent = val;
                }
                let _ = env.bg_tx.try_send(BgCommand::SetMonitorBrightness { id: first_id, pct: val });
            }
            env.post_osd("brightness", "Parlaklık", &format!("%{val}"), Some(val), true, 1400);
            *env.needs_state_push = true;
        }
        "setMonitorBrightness" => {
            let id = str_prop(msg, "id");
            let val = i64_prop(msg, "value", 75).clamp(0, 100) as u8;
            if let Some(m) = env.state.monitors_brightness.iter_mut().find(|m| m.id == id) {
                m.brightness_percent = val;
            }
            let _ = env.bg_tx.try_send(BgCommand::SetMonitorBrightness {
                id: id.to_string(),
                pct: val,
            });
            env.post_osd("brightness", "Parlaklık", &format!("%{val}"), Some(val), true, 1400);
            *env.needs_state_push = true;
        }
        "refreshMonitorsBrightness" | "refreshBluetoothBatteries" => {
            let _ = env.bg_tx.try_send(BgCommand::RefreshSlowHardware);
        }
        "mediaCmd" => {
            let cmd = str_prop(msg, "cmd");
            let norm = match cmd {
                "prev" | "previous" => "prev",
                "next" => "next",
                _ => "play_pause",
            };
            send_media_command(norm);
            if norm == "play_pause" {
                let now_ms = chrono::Utc::now().timestamp_millis();
                if env.state.media.is_playing && env.state.media.timeline_updated_ms > 0 {
                    let elapsed = ((now_ms - env.state.media.timeline_updated_ms).max(0) / 1000) as u32;
                    let next_pos = env.state.media.position_secs.saturating_add(elapsed);
                    env.state.media.position_secs = if env.state.media.duration_secs > 0 {
                        next_pos.min(env.state.media.duration_secs)
                    } else {
                        next_pos
                    };
                }
                env.state.media.timeline_updated_ms = now_ms;
                env.state.media.is_playing = !env.state.media.is_playing;
                *env.needs_state_push = true;
            }
        }
        "mediaSeek" => {
            let pos = i64_prop(msg, "positionSecs", 0).max(0) as u32;
            seek_media_position_secs(pos);
            let dur = env.state.media.duration_secs;
            env.state.media.position_secs = if dur > 0 { pos.min(dur) } else { pos };
            env.state.media.timeline_updated_ms = chrono::Utc::now().timestamp_millis();
            *env.needs_state_push = true;
        }
        "toggleWifi" => {
            let _ = launch_target("ms-settings:network-wifi");
            env.post_toast("Wi-Fi Ayarları", "Windows Wi-Fi ayarları açıldı.", None);
        }
        "toggleBluetooth" => {
            let _ = launch_target("ms-settings:bluetooth");
            env.post_toast("Bluetooth Ayarları", "Windows Bluetooth ayarları açıldı.", None);
        }
        "toggleQuietHours" => {
            env.state.focus_mode_enabled = !env.state.focus_mode_enabled;
            env.save_user_prefs();
            env.post_toast("Odak / Sessiz", if env.state.focus_mode_enabled { "Bildirimler susturuldu." } else { "Bildirimler açıldı." }, None);
            *env.needs_state_push = true;
        }

        // ── Themes, Colors & Profiles ──
        "applyTheme" => {
            let id = str_prop(msg, "id");
            env.state.theme_id = theme_by_id(id).id;
            env.save_user_prefs();
            *env.needs_state_push = true;
        }
        "updateThemeColors" => {
            let tid = str_prop(msg, "themeId");
            let key = if tid.is_empty() { env.state.theme_id.clone() } else { tid.to_string() };
            let map = env.state.prefs.theme_customizations.get_or_insert_with(HashMap::new);
            let entry: &mut ThemeColorCustomization = map.entry(key).or_default();
            if let Some(s) = msg.get("accentPrimary").and_then(|v| v.as_str()) { entry.accent_primary = Some(s.into()); }
            if let Some(s) = msg.get("accentSecondary").and_then(|v| v.as_str()) { entry.accent_secondary = Some(s.into()); }
            if let Some(s) = msg.get("surface1").and_then(|v| v.as_str()) { entry.surface1 = Some(s.into()); }
            if let Some(s) = msg.get("surface2").and_then(|v| v.as_str()) { entry.surface2 = Some(s.into()); }
            if let Some(s) = msg.get("textPrimary").and_then(|v| v.as_str()) { entry.text_primary = Some(s.into()); }
            if let Some(op) = msg.get("surfaceOpacity").and_then(|v| v.as_f64()) {
                entry.surface_opacity = Some(op.clamp(0.55, 1.0));
            }
            env.save_prefs();
            *env.needs_state_push = true;
        }
        "resetThemeColors" => {
            let tid = str_prop(msg, "themeId");
            let key = if tid.is_empty() { env.state.theme_id.clone() } else { tid.to_string() };
            if let Some(map) = env.state.prefs.theme_customizations.as_mut() {
                map.remove(&key);
            }
            env.save_prefs();
            env.post_toast("Tema Sıfırlandı", "Varsayılan 2026 renk paletine dönüldü.", None);
            *env.needs_state_push = true;
        }
        "switchProfile" => {
            let id = str_prop(msg, "id");
            if let Some(p) = env.state.profiles.iter().find(|p| p.id == id).cloned() {
                apply_workspace_profile(env, &p, "Profil Aktif");
            }
        }
        "cycleProfile" => {
            if !env.state.profiles.is_empty() {
                let idx = env.state.profiles.iter().position(|p| p.id == env.state.active_profile_id).unwrap_or(0);
                let next = env.state.profiles[(idx + 1) % env.state.profiles.len()].clone();
                apply_workspace_profile(env, &next, "Profil Değişti");
            }
        }
        "saveWorkspaceProfile" => {
            let name = str_prop(msg, "name").trim();
            if !name.is_empty() {
                let raw_id = str_prop(msg, "id").trim();
                let theme_id = {
                    let t = str_prop(msg, "themeId").trim();
                    if t.is_empty() { env.state.theme_id.clone() } else { theme_by_id(t).id }
                };
                let focus_mode_enabled = msg
                    .get("focusModeEnabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(env.state.focus_mode_enabled);
                let dock_mode = msg
                    .get("dockMode")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);
                let widgets_enabled = msg
                    .get("widgetsEnabled")
                    .and_then(|v| v.as_bool());
                let description: String = str_prop(msg, "description").trim().chars().take(120).collect();
                let id = if raw_id.is_empty() {
                    format!("prof-{:x}", env.now_ms)
                } else {
                    raw_id.to_string()
                };
                let prof = WorkspaceProfile {
                    id: id.clone(),
                    name: name.chars().take(32).collect(),
                    theme_id,
                    focus_mode_enabled,
                    description,
                    dock_mode,
                    widgets_enabled,
                };
                if let Some(existing) = env.state.profiles.iter_mut().find(|p| p.id == id) {
                    *existing = prof.clone();
                } else if env.state.profiles.len() < 12 {
                    env.state.profiles.push(prof.clone());
                }
                env.aurora_db.save_workspace_profiles(&env.state.profiles);
                apply_workspace_profile(env, &prof, "Profil Kaydedildi");
            }
        }
        "deleteWorkspaceProfile" => {
            let id = str_prop(msg, "id").trim();
            if env.state.profiles.len() > 1 && id != "profile-personal" {
                let before = env.state.profiles.len();
                env.state.profiles.retain(|p| p.id != id);
                if env.state.profiles.len() != before {
                    if env.state.active_profile_id == id {
                        if let Some(fallback) = env.state.profiles.first().cloned() {
                            apply_workspace_profile(env, &fallback, "Profil Silindi");
                        }
                    } else {
                        env.post_toast("Profil Silindi", "Çalışma profili kaldırıldı.", None);
                    }
                    env.aurora_db.save_workspace_profiles(&env.state.profiles);
                    *env.needs_state_push = true;
                }
            }
        }
        "exportTheme" => {
            let (eff, _, _) = env.state.effective_theme();
            let dest = user_known_folder("Desktop").join(format!("Aurora-Tema-{}.json", eff.id));
            if let Ok(text) = serde_json::to_string_pretty(&eff) {
                if std::fs::write(&dest, text).is_ok() {
                    env.post_toast("Tema Dışa Aktarıldı", "Masaüstüne JSON olarak kaydedildi.", None);
                }
            }
        }

        // ── Productivity: Clipboard, Scratchpad, Agenda, Shelf, QR, OCR, Eyedropper, GIF ──
        "saveScratchpad" => {
            env.state.scratchpad_text = str_prop(msg, "text").to_string();
            env.aux_store.save_scratchpad(&env.state.scratchpad_text);
        }
        "saveAgendaNote" => {
            let date = str_prop(msg, "date");
            let note = str_prop(msg, "note");
            if !date.is_empty() {
                if note.trim().is_empty() {
                    env.state.agenda_notes.remove(date);
                } else {
                    env.state.agenda_notes.insert(date.to_string(), note.to_string());
                }
                env.aux_store.save_agenda(&env.state.agenda_notes);
                *env.needs_state_push = true;
            }
        }
        "copyText" => {
            let txt = str_prop(msg, "text");
            if !txt.is_empty() {
                set_clipboard_text(txt);
                env.post_toast("Kopyalandı", "Panoya aktarıldı ✓", None);
            }
        }
        "copyClipById" => {
            let id = i64_prop(msg, "id", -1);
            if id >= 0 {
                let found = env
                    .state
                    .clipboard_items
                    .iter()
                    .find(|c| c.id == id)
                    .cloned()
                    .or_else(|| {
                        let expanded = env.clip_db.list("all", "", 200);
                        let item = expanded.iter().find(|c| c.id == id).cloned();
                        if item.is_some() {
                            env.state.clipboard_items = expanded;
                        }
                        item
                    });
                if let Some(item) = found {
                    use_clipboard_item(env, &item);
                }
            }
        }
        "copyClipIndex" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(item) = env.state.clipboard_items.get(idx).cloned() {
                use_clipboard_item(env, &item);
            }
        }
        "togglePinClip" => {
            let id = i64_prop(msg, "id", -1);
            env.clip_db.toggle_pin(id);
            env.state.clipboard_items = env.clip_db.list("all", "", 60);
            *env.needs_state_push = true;
        }
        "deleteClip" => {
            let id = i64_prop(msg, "id", -1);
            env.clip_db.delete(id);
            env.state.clipboard_items = env.clip_db.list("all", "", 60);
            *env.needs_state_push = true;
        }
        "clearUnpinnedClips" => {
            env.clip_db.clear_unpinned();
            env.state.clipboard_items = env.clip_db.list("all", "", 60);
            env.post_toast("Pano Temizlendi", "Sabitlenmemiş kayıtlar silindi.", None);
            *env.needs_state_push = true;
        }
        "pickShelfFile" => {
            let _ = env.bg_tx.try_send(BgCommand::PickShelfFile { share_qr_after: false });
        }
        "pickAndShareQr" => {
            let _ = env.bg_tx.try_send(BgCommand::PickShelfFile { share_qr_after: true });
        }
        "openShelfFile" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(p) = env.state.drop_shelf_paths.get(idx) {
                let _ = launch_target(p);
            }
        }
        "revealShelfFile" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(p) = env.state.drop_shelf_paths.get(idx) {
                let _ = launch_target(&format!("reveal:{p}"));
            }
        }
        "removeShelfFile" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if idx < env.state.drop_shelf_paths.len() {
                env.state.drop_shelf_paths.remove(idx);
                env.state.refresh_shelf_meta();
                env.aux_store.save_drop_shelf(&env.state.drop_shelf_paths);
                *env.needs_state_push = true;
            }
        }
        "clearShelfFiles" => {
            env.state.drop_shelf_paths.clear();
            env.state.cached_shelf_meta.clear();
            env.aux_store.save_drop_shelf(&[]);
            env.qr_server.stop();
            env.state.qr_share = None;
            env.state.qr_svg.clear();
            *env.needs_state_push = true;
        }
        "convertShelfFile" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(p) = env.state.drop_shelf_paths.get(idx).cloned() {
                let _ = env.bg_tx.try_send(BgCommand::ConvertShelfFile { path: p });
                env.post_toast("Dönüştürülüyor", "Dosya arka planda işleniyor...", None);
            }
        }
        "shareShelfFileQr" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(p) = env.state.drop_shelf_paths.get(idx).cloned() {
                start_qr_for_path(env, &p);
                *env.needs_state_push = true;
            }
        }
        "stopQrShare" => {
            env.qr_server.stop();
            env.state.qr_share = None;
            env.state.qr_svg.clear();
            *env.needs_state_push = true;
        }
        "copyQrUrl" => {
            if let Some(q) = &env.state.qr_share {
                set_clipboard_text(&q.url);
                env.post_toast("QR Bağlantısı Kopyalandı", &q.url.clone(), None);
            }
        }
        "startScreenOcr" => {
            release_crown_interactive(env);
            env.state.active_snip_mode = Some(SnipMode::Ocr);
        }
        "startColorPicker" => {
            release_crown_interactive(env);
            env.state.active_snip_mode = Some(SnipMode::Eyedropper);
        }
        "startGifRecording" => {
            release_crown_interactive(env);
            env.state.active_snip_mode = Some(SnipMode::GifRegion);
        }
        "stopGifRecording" => {
            if let Some(flag) = env.gif_stop_flag.take() {
                flag.store(true, Ordering::Relaxed);
            }
            env.state.gif_recording = false;
            env.crown.post_json(r#"{"type":"gifRecState","recording":false,"elapsed":0}"#);
            *env.needs_state_push = true;
        }

        // ── Awake, Pomodoro, Virtual Desktop, Tray, Telemetry & Power ──
        "setAwakeMode" => {
            let m = str_prop(msg, "mode");
            apply_awake_mode(env, m);
            *env.needs_state_push = true;
        }
        "cycleAwake" => {
            let next = match env.state.awake_mode.as_str() {
                "off" => "indefinite",
                "indefinite" => "30m",
                "30m" => "60m",
                _ => "off",
            };
            apply_awake_mode(env, next);
            *env.needs_state_push = true;
        }
        "startFocusMinutes" => {
            let mins = i64_prop(msg, "minutes", 25).clamp(1, 120) as u32;
            env.state.focus_preset_mins = mins.max(5);
            env.state.focus_seconds = mins * 60;
            env.state.focus_running = true;
            *env.needs_state_push = true;
        }
        "setFocusPreset" => {
            let mins = i64_prop(msg, "minutes", 25).clamp(5, 120) as u32;
            let start = bool_prop(msg, "start");
            env.state.focus_preset_mins = mins;
            env.state.focus_seconds = mins * 60;
            env.state.focus_running = start;
            *env.needs_state_push = true;
        }
        "resetFocus" => {
            env.state.focus_running = false;
            env.state.focus_seconds = env.state.focus_preset_mins.clamp(5, 120) * 60;
            *env.needs_state_push = true;
        }
        "toggleFocus" => {
            env.state.focus_running = !env.state.focus_running;
            if env.state.focus_seconds == 0 {
                env.state.focus_seconds = env.state.focus_preset_mins.clamp(5, 120) * 60;
            }
            *env.needs_state_push = true;
        }
        "cycleKeyboard" => {
            let delta = i64_prop(msg, "delta", 1) as i32;
            let info = cycle_keyboard_layout_delta(
                env.state.last_external_hwnd,
                if delta == 0 { 1 } else { delta },
            );
            env.state.keyboard_code = info.code;
            env.state.keyboard_name = info.name;
            env.state.keyboard_hkl = info.hkl_hex;
            env.state.keyboard_layouts = list_keyboard_layouts();
            env.state.keyboard_switch_grace_until =
                Some(Instant::now() + Duration::from_millis(450));
            *env.needs_state_push = true;
        }
        "selectKeyboardLayout" => {
            let hkl_hex = str_prop(msg, "hklHex");
            if let Some(info) = select_keyboard_layout_by_hkl(env.state.last_external_hwnd, hkl_hex) {
                env.state.keyboard_code = info.code;
                env.state.keyboard_name = info.name;
                env.state.keyboard_hkl = info.hkl_hex;
                env.state.keyboard_layouts = list_keyboard_layouts();
                env.state.keyboard_switch_grace_until =
                    Some(Instant::now() + Duration::from_millis(450));
                *env.needs_state_push = true;
            }
        }
        "refreshKeyboardLayouts" => {
            env.state.keyboard_layouts = list_keyboard_layouts();
            *env.needs_state_push = true;
        }
        "switchVirtualDesktopDelta" => {
            let d = (i64_prop(msg, "delta", 1) as i32).clamp(-4, 4);
            if d != 0 {
                let total = env.state.virtual_desktop_count.max(2);
                env.state.virtual_desktop_index =
                    ((env.state.virtual_desktop_index - 1 + d).rem_euclid(total)) + 1;
                for _ in 0..d.unsigned_abs() {
                    if d > 0 {
                        switch_virtual_desktop_to_index(0, 1);
                    } else {
                        switch_virtual_desktop_to_index(1, 0);
                    }
                }
                *env.needs_state_push = true;
            }
        }
        "switchVirtualDesktopIndex" => {
            let total = env.state.virtual_desktop_count.max(1);
            let target = (i64_prop(msg, "index", 1) as i32).clamp(1, total);
            let current = env.state.virtual_desktop_index.clamp(1, total);
            if target != current {
                switch_virtual_desktop_to_index(current as u32, target as u32);
                env.state.virtual_desktop_index = target;
                *env.needs_state_push = true;
            }
        }
        "createVirtualDesktop" => {
            create_virtual_desktop();
            env.state.virtual_desktop_count = (env.state.virtual_desktop_count + 1).min(8);
            env.state.virtual_desktop_index = env.state.virtual_desktop_count;
            *env.needs_state_push = true;
        }
        "openTaskView" => open_task_view(),
        "openRecycleBin" => open_recycle_bin(),
        "showDesktop" => send_win_d(),
        "openTrayApp" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(app) = env.state.tray_apps.get(idx).cloned() {
                activate_tray_app(env.state, &app);
            }
        }
        "openTrayAppByKey" => {
            let key = str_prop(msg, "key");
            if let Some(app) = env.state.tray_apps.iter().find(|a| a.id == key).cloned() {
                activate_tray_app(env.state, &app);
            }
        }
        "quitTrayApp" => {
            let idx = i64_prop(msg, "index", 0).max(0) as usize;
            if let Some(app) = env.state.tray_apps.get(idx).cloned() {
                if terminate_user_process_with_path(&app.name, &app.executable_path, app.process_id) {
                    env.state.tray_apps.retain(|a| a.process_id != app.process_id);
                    env.state.tray_menu_cache.remove(&app.id.to_ascii_lowercase());
                    clear_active_tray_menu_if_matches(env.state, &app.id);
                    env.post_toast("Kapatıldı", &format!("{} güvenli şekilde sonlandırıldı.", app.name), None);
                    *env.needs_state_push = true;
                } else {
                    env.post_toast("Kapatılamadı", &format!("{} korunuyor veya kapatılamadı.", app.name), None);
                }
            }
        }
        "quitTrayAppByKey" => {
            let key = str_prop(msg, "key").trim();
            if let Some(app) = env
                .state
                .tray_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))
                .cloned()
            {
                if terminate_user_process_with_path(&app.name, &app.executable_path, app.process_id) {
                    env.state.tray_apps.retain(|a| a.process_id != app.process_id);
                    env.state.tray_menu_cache.remove(&app.id.to_ascii_lowercase());
                    clear_active_tray_menu_if_matches(env.state, &app.id);
                    env.post_toast("Kapatıldı", &format!("{} güvenli şekilde sonlandırıldı.", app.name), None);
                    *env.needs_state_push = true;
                } else {
                    env.post_toast("Kapatılamadı", &format!("{} korunuyor veya kapatılamadı.", app.name), None);
                }
            }
        }
        "requestTrayAppMenu" => {
            let key = str_prop(msg, "key").trim();
            let surface = str_prop(msg, "surface").trim();
            let force_refresh = bool_prop(msg, "forceRefresh");
            if !key.is_empty() {
                if let Some(app) = env
                    .state
                    .tray_apps
                    .iter()
                    .find(|a| a.id.eq_ignore_ascii_case(key))
                    .cloned()
                {
                    let is_crown = surface.eq_ignore_ascii_case("crown");
                    let surface_id = if is_crown {
                        0
                    } else {
                        env.docks
                            .iter()
                            .find(|d| d.monitor_id.eq_ignore_ascii_case(source_mon_id))
                            .map(|d| d.surface_id)
                            .unwrap_or(1)
                    };
                    env.state.active_tray_menu_key = Some(app.id.clone());
                    env.state.active_tray_menu_source.clear();
                    env.state.active_tray_menu_items.clear();
                    env.state.active_tray_jump_items.clear();

                    if let Some((cached_snap, cached_jump)) =
                        lookup_cached_tray_menu(env.state, &app, force_refresh)
                    {
                        let j = populate_tray_menu_and_build_json(
                            env.state,
                            &app,
                            &cached_snap,
                            cached_jump.as_ref(),
                        );
                        if is_crown {
                            *env.popup_opened_at_ms = env.now_ms;
                            env.state.crown_interactive_open = true;
                            env.crown.post_json(&j);
                            env.crown.focus_and_activate();
                        } else {
                            env.state.dock_popover_opened_at_ms = env.now_ms;
                            if let Some(d) = env.docks.iter_mut().find(|d| d.surface_id == surface_id) {
                                d.post_json(&j);
                                d.focus_and_activate();
                            } else if let Some(d) = env.docks.first_mut() {
                                d.post_json(&j);
                                d.focus_and_activate();
                            }
                        }
                    } else {
                        env.pending_tray_probes.fetch_add(1, Ordering::AcqRel);
                        if env
                            .bg_tx
                            .try_send(BgCommand::LoadTrayAppMenu {
                                surface_id,
                                monitor_id: source_mon_id.to_string(),
                                is_crown,
                                app,
                                force_refresh,
                            })
                            .is_ok()
                        {
                            *env.tray_probe_guard_until_ms =
                                (*env.tray_probe_guard_until_ms).max(env.now_ms + 1500);
                        } else {
                            env.pending_tray_probes.fetch_sub(1, Ordering::AcqRel);
                        }
                    }
                } else {
                    env.logger.warn(
                        "TRAY_MENU",
                        "UNKNOWN_TRAY_KEY",
                        &format!("requestTrayAppMenu ignored unknown key='{key}'"),
                    );
                }
            }
        }
        "executeTrayMenuItem" => {
            let key = str_prop(msg, "key").trim();
            let item_id = str_prop(msg, "itemId").trim();
            if let Some(action) = resolve_tray_menu_action_from_state(env.state, key, item_id) {
                match action {
                    ResolvedTrayMenuAction::NativeItem { item, source } => {
                        if let Some(app) = env
                            .state
                            .tray_apps
                            .iter()
                            .find(|a| a.id.eq_ignore_ascii_case(key))
                            .cloned()
                        {
                            env.state.tray_menu_cache.remove(&app.id.to_ascii_lowercase());
                            env.pending_tray_probes.fetch_add(1, Ordering::AcqRel);
                            if env
                                .bg_tx
                                .try_send(BgCommand::ExecuteTrayMenuItem {
                                    app,
                                    item,
                                    source,
                                })
                                .is_ok()
                            {
                                *env.tray_probe_guard_until_ms =
                                    (*env.tray_probe_guard_until_ms).max(env.now_ms + 1500);
                            } else {
                                env.pending_tray_probes.fetch_sub(1, Ordering::AcqRel);
                            }
                        } else {
                            env.logger.warn(
                                "TRAY_MENU",
                                "MISSING_TRAY_APP",
                                &format!("executeTrayMenuItem app disappeared key='{key}' itemId='{item_id}'"),
                            );
                        }
                    }
                    ResolvedTrayMenuAction::JumpListItem(item) => {
                        let _ = env.bg_tx.try_send(BgCommand::ExecuteJumpListItem(item));
                    }
                }
            } else if !item_id.is_empty() {
                env.logger.warn(
                    "TRAY_MENU",
                    "UNKNOWN_ITEM_ID",
                    &format!("Rejected unknown/stale tray menu itemId='{item_id}' key='{key}'"),
                );
            }
        }
        "openNativeTrayMenu" => {
            let key = str_prop(msg, "key").trim();
            if let Some(app) = env
                .state
                .tray_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))
                .cloned()
            {
                env.state.tray_menu_cache.remove(&app.id.to_ascii_lowercase());
                if env.crown.is_interactive() {
                    env.crown.release_interactive();
                    env.state.crown_interactive_open = false;
                }
                for d in env.docks.iter_mut() {
                    if d.is_interactive() {
                        d.release_interactive();
                    }
                }
                env.pending_tray_probes.fetch_add(1, Ordering::AcqRel);
                if env
                    .bg_tx
                    .try_send(BgCommand::OpenNativeTrayMenu { app })
                    .is_ok()
                {
                    *env.tray_probe_guard_until_ms =
                        (*env.tray_probe_guard_until_ms).max(env.now_ms + 1500);
                } else {
                    env.pending_tray_probes.fetch_sub(1, Ordering::AcqRel);
                }
            }
        }
        "revealTrayAppLocation" => {
            let key = str_prop(msg, "key").trim();
            if let Some(app) = env
                .state
                .tray_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))
                .cloned()
            {
                if let Some(target) = resolve_tray_local_exe_path(&app) {
                    match reveal_local_path(&target) {
                        Ok(()) => {
                            *env.state.frecency.entry(target).or_insert(0) += 1;
                            env.aux_store.save_frecency(&env.state.frecency);
                            let j = json!({ "type": "frecency", "frecency": env.state.frecency }).to_string();
                            env.crown.post_json(&j);
                        }
                        Err(e) => {
                            env.logger.warn(
                                "BRIDGE",
                                "REVEAL_TRAY_LOC_FAILED",
                                &format!("key='{}' path='{target}' err={e}", app.id),
                            );
                            env.post_toast("Konum Açılamadı", "Uygulamanın dosya konumu bulunamadı.", None);
                        }
                    }
                } else {
                    env.post_toast(
                        "Konum Açılamadı",
                        &format!("{} için yerel dosya konumu bulunamadı.", app.name),
                        None,
                    );
                }
            }
        }
        "runTrayAppAsAdmin" => {
            let key = str_prop(msg, "key").trim();
            if let Some(app) = env
                .state
                .tray_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))
                .cloned()
            {
                if let Some(target) = resolve_tray_local_exe_path(&app) {
                    let _ = env.bg_tx.try_send(BgCommand::LaunchAppAsAdmin {
                        target,
                        app_name: app.name,
                    });
                } else {
                    env.logger.warn(
                        "LAUNCH",
                        "TRAY_ADMIN_LAUNCH_UNSUPPORTED",
                        &format!("Cannot elevate tray app '{}' (sandboxed or missing local exe)", app.id),
                    );
                    env.post_toast(
                        "Yönetici Başlatma Desteklenmiyor",
                        &format!("{} doğrudan yönetici olarak başlatılamaz.", app.name),
                        None,
                    );
                }
            }
        }
        "togglePinTrayApp" => {
            let key = str_prop(msg, "key").trim();
            if let Some(app) = env
                .state
                .tray_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))
                .cloned()
            {
                if let Some(path) = tray_app_pin_target_from_parts(&env.state.installed_apps, &app) {
                    let norm = normalize_group_key(&path, &app.name);
                    if let Some(pos) = env.state.pinned_shortcuts.iter().position(|p| {
                        p.executable_path.eq_ignore_ascii_case(&path)
                            || (!app.executable_path.is_empty()
                                && p.executable_path.eq_ignore_ascii_case(&app.executable_path))
                            || (!norm.is_empty()
                                && normalize_group_key(&p.executable_path, &p.display_name) == norm)
                    }) {
                        let removed = env.state.pinned_shortcuts.remove(pos);
                        env.post_toast(
                            "Sabitleme Kaldırıldı",
                            &format!("{} Dock'tan kaldırıldı.", removed.display_name),
                            None,
                        );
                    } else {
                        let disp = if app.name.trim().is_empty() {
                            norm.clone()
                        } else {
                            app.name.clone()
                        };
                        let id = format!(
                            "pin-{:x}",
                            env.now_ms ^ (env.state.pinned_shortcuts.len() as u64 * 97)
                        );
                        env.state.pinned_shortcuts.push(PinnedShortcut {
                            id,
                            display_name: disp.clone(),
                            executable_path: path,
                            arguments: String::new(),
                            icon_key: None,
                        });
                        env.post_toast("Dock'a Sabitlendi", &format!("{disp} alt çubuğa eklendi."), None);
                    }
                    env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                    update_stable_orders(
                        &env.state.open_windows,
                        &env.state.pinned_shortcuts,
                        &mut env.state.running_group_order,
                        &mut env.state.window_seen_order,
                    );
                    env.state.dock_groups = build_dock_groups_ordered(
                        &env.state.pinned_shortcuts,
                        &env.state.open_windows,
                        None,
                        &env.state.running_group_order,
                        &env.state.window_seen_order,
                    );
                    *env.needs_state_push = true;
                } else {
                    env.post_toast(
                        "Sabitlenemedi",
                        &format!("{} Dock'a sabitlenemez.", app.name),
                        None,
                    );
                }
            }
        }
        "toggleMuteTrayApp" => {
            let key = str_prop(msg, "key").trim();
            if let Some(app) = env
                .state
                .tray_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))
                .cloned()
            {
                let mute_key = tray_app_mute_key(&app);
                if tray_app_is_muted_from_slice(&env.state.prefs.muted_notification_apps, &app) {
                    env.state.prefs.muted_notification_apps.retain(|m| {
                        let single = std::slice::from_ref(m);
                        !tray_app_is_muted_from_slice(single, &app)
                    });
                    env.post_toast("Bildirim Sesi Açıldı", &app.name, None);
                } else if !mute_key.is_empty() {
                    env.state.prefs.muted_notification_apps.push(mute_key.clone());
                    env.state.prefs.muted_notification_apps.truncate(64);
                    let name_low = app.name.trim().to_ascii_lowercase();
                    env.state.live_toast_unread.retain(|k, _| {
                        !k.contains(&mute_key) && (name_low.is_empty() || !k.contains(&name_low))
                    });
                    env.post_toast("Uygulama Bildirimleri Susturuldu", &app.name, None);
                }
                env.save_prefs();
                *env.needs_state_push = true;
            }
        }
        "peekNativeTray" => {
            env.appbar.restore_native_taskbar();
            *env.peek_tray_until_ms = env.now_ms + 10_000;
            env.post_toast("Klasik Görev Çubuğu", "10 saniyeliğine gösteriliyor...", None);
            *env.needs_state_push = true;
        }
        "killTopProcess" => {
            let pid = i64_prop(msg, "pid", 0).max(0) as u32;
            let name = str_prop(msg, "name");
            if terminate_user_process_safe(name, pid) {
                env.state.metrics.top_processes.retain(|p| p.pid != pid);
                env.post_toast("İşlem Sonlandırıldı", &format!("{name} kapatıldı."), None);
                *env.needs_state_push = true;
            } else {
                env.post_toast("Korumalı Süreç", "Kritik Windows süreci korunuyor.", None);
            }
        }
        "lockPc" => lock_workstation(),
        "sleepPc" => sleep_system(),
        "systemPower" => match str_prop(msg, "action") {
            "lock" => lock_workstation(),
            "sleep" => sleep_system(),
            "display_off" => turn_off_monitors(),
            other => {
                env.logger.warn("BRIDGE", "UNKNOWN_POWER_ACTION", &format!("Unhandled systemPower action: {other}"));
            }
        },
        "restartPc" => trigger_power_command(true),
        "shutdownPc" => trigger_power_command(false),

        // ── Backup, Diagnostics, Updates & Clean Exit ──
        "exportBackup" => {
            let bundle = build_backup_bundle(env.state);
            let dest = user_known_folder("Desktop").join("ProjectAurora-Yedek.json");
            match bundle.export_to_file(&dest) {
                Ok(()) => env.post_toast("Yedek Kaydedildi", "Masaüstü\\ProjectAurora-Yedek.json", None),
                Err(e) => {
                    env.logger.warn("BACKUP", "EXPORT_FAIL", &e.to_string());
                    env.post_toast("Yedek Kaydedilemedi", "Masaüstüne yazma hatası oluştu.", None);
                }
            }
        }
        "importBackup" => {
            let src = user_known_folder("Desktop").join("ProjectAurora-Yedek.json");
            if let Some(bundle) = AuroraBackupBundle::import_from_file(&src) {
                apply_backup_bundle(env, bundle);
                env.post_toast("Yedek Geri Yüklendi", "Tüm ayarlarınız aktarıldı ✓", None);
            } else {
                env.post_toast("Yedek Bulunamadı", "Masaüstünde ProjectAurora-Yedek.json yok.", None);
            }
        }
        "exportBackupDialog" => {
            let bundle = build_backup_bundle(env.state);
            let _ = env.bg_tx.try_send(BgCommand::ExportBackupDialog(Box::new(bundle)));
        }
        "importBackupDialog" => {
            let _ = env.bg_tx.try_send(BgCommand::ImportBackupDialog);
        }
        "runSelfHeal" => {
            let target = str_prop(msg, "target").trim();
            let do_all = target.is_empty() || target == "all";
            let mut repaired_pins = 0usize;
            if do_all || target == "iconCache" {
                let healed = env.state.heal_pinned_shortcuts();
                repaired_pins = healed.len();
                if !healed.is_empty() {
                    env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
                    env.state.dock_groups = build_dock_groups_ordered(
                        &env.state.pinned_shortcuts,
                        &env.state.open_windows,
                        None,
                        &env.state.running_group_order,
                        &env.state.window_seen_order,
                    );
                }
                env.state.surface_icon_sent.clear();
                env.state.catalog_sent_surfaces.clear();
                env.state.icon_resolve_misses.clear();
                if env.crown_ready {
                    env.crown.post_json(&env.state.build_catalog_json_for_surface(0));
                }
                for d in env.docks.iter() {
                    if env.dock_ready.contains(&d.surface_id) {
                        d.post_json(&env.state.build_catalog_json_for_surface(d.surface_id));
                    }
                }
            }
            if do_all || target == "taskbar" {
                *env.needs_taskbar_sync = true;
                *env.needs_bounds_sync = true;
            }
            if do_all || target == "hotkeys" {
                *env.needs_hotkey_sync = true;
            }
            if do_all {
                env.state.refresh_shelf_meta();
                env.state.cached_startup_enabled = is_startup_enabled();
                *env.needs_widgets_sync = true;
                let _ = env.bg_tx.try_send(BgCommand::RefreshSlowHardware);
            }
            *env.needs_state_push = true;
            env.post_toast(
                "Sistem Onarımı Tamamlandı",
                &format!("Hedef '{target}' yenilendi ({repaired_pins} kısayol onarıldı)."),
                None,
            );
        }
        "openLogsFolder" => {
            if !env.state.diag_logs_path.is_empty() {
                let _ = launch_target(&env.state.diag_logs_path);
            }
        }
        "checkForUpdates" => {
            env.state.update_status = "GitHub kontrol ediliyor...".into();
            let _ = env.bg_tx.try_send(BgCommand::CheckUpdates(env.state.prefs.update_manifest_url.clone()));
            *env.needs_state_push = true;
        }
        "installAvailableUpdate" => {
            if let Some(man) = env.state.latest_update.clone() {
                env.state.update_downloading = true;
                env.state.update_download_pct = 0;
                env.state.update_status = "İndiriliyor ve SHA-256 doğrulanıyor...".into();
                let _ = env.bg_tx.try_send(BgCommand::InstallUpdate(man));
                *env.needs_state_push = true;
            }
        }
        "exitAurora" => {
            *env.should_exit = true;
        }
        _ => {
            env.logger.warn("BRIDGE", "UNKNOWN_ACTION", &format!("Unhandled action: {action}"));
        }
    }
}

fn use_clipboard_item(env: &mut BridgeEnv<'_>, item: &ClipboardVaultEntry) {
    if !item.text_content.is_empty() {
        set_clipboard_text(&item.text_content);
        if env.state.prefs.clipboard_auto_paste_enabled && env.state.last_external_hwnd != 0 {
            env.crown.post_json(r#"{"type":"collapseDeckForPaste"}"#);
            release_crown_interactive(env);
            focus_window(env.state.last_external_hwnd);
            // NEVER sleep on the main Win32 UI thread!
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(60));
                send_ctrl_v_paste();
            });
        } else {
            env.post_toast("Panoya Kopyalandı", &item.preview_text, None);
        }
    } else if let Some(img) = &item.image_path {
        let _ = launch_target(img);
        env.post_toast("Pano Görseli Açıldı", &item.preview_text, None);
    }
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    if hash == 0 { 1 } else { hash }
}

fn icon_content_rev(b64: &str) -> u64 {
    fnv1a_bytes(b64.as_bytes())
}

fn emit_cached_icon(
    surface_icon_sent: &mut HashMap<usize, HashMap<String, u64>>,
    surface_id: usize,
    icon_key: &str,
    icon_b64: Option<&str>,
    icon_delta: &mut serde_json::Map<String, Value>,
) -> Option<String> {
    let b64 = icon_b64.filter(|s| !s.is_empty())?;
    let rev = icon_content_rev(b64);
    let sent = surface_icon_sent.entry(surface_id).or_default();
    if sent.get(icon_key).copied() == Some(rev) {
        return None;
    }
    sent.insert(icon_key.to_string(), rev);
    icon_delta.insert(icon_key.to_string(), Value::String(b64.to_string()));
    Some(String::new())
}

#[allow(clippy::too_many_arguments)]
fn resolve_icon_from_indexed_cached<'a>(
    icon_png_b64: &'a HashMap<String, String>,
    installed_apps: &'a [InstalledAppEntry],
    app_index: &InstalledAppIconIndex,
    misses: &mut HashSet<String>,
    key: &str,
    display_name: &str,
    exe_path: &str,
    aumid: Option<&str>,
) -> Option<&'a str> {
    if let Some(b64) = icon_png_b64.get(key) {
        return Some(b64.as_str());
    }
    let miss_sig = format!(
        "{}|{}|{}|{}",
        key.to_ascii_lowercase(),
        display_name.to_ascii_lowercase(),
        exe_path.to_ascii_lowercase(),
        aumid.unwrap_or("").to_ascii_lowercase()
    );
    if misses.contains(&miss_sig) {
        return None;
    }
    let found = resolve_icon_from_indexed(
        icon_png_b64,
        installed_apps,
        app_index,
        key,
        display_name,
        exe_path,
        aumid,
    );
    if found.is_none() {
        misses.insert(miss_sig);
    }
    found
}

fn resolve_icon_from_indexed<'a>(
    icon_png_b64: &'a HashMap<String, String>,
    installed_apps: &'a [InstalledAppEntry],
    app_index: &InstalledAppIconIndex,
    key: &str,
    display_name: &str,
    exe_path: &str,
    aumid: Option<&str>,
) -> Option<&'a str> {
    if let Some(b64) = icon_png_b64.get(key) {
        return Some(b64.as_str());
    }
    let au_low = aumid.map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    if !au_low.is_empty() {
        if let Some(&idx) = app_index.by_aumid.get(&au_low) {
            if let Some(ic) = installed_apps.get(idx).and_then(|a| a.icon_base64.as_deref()) {
                return Some(ic);
            }
        }
        if let Some(pfn) = au_low.split('!').next() {
            if pfn.len() >= 8 {
                if let Some(&idx) = app_index.by_pfn.get(pfn) {
                    if let Some(ic) = installed_apps.get(idx).and_then(|a| a.icon_base64.as_deref()) {
                        return Some(ic);
                    }
                }
            }
        }
    }
    let e_low = exe_path.trim().to_ascii_lowercase();
    if !e_low.is_empty() {
        if let Some(&idx) = app_index.by_launch_path.get(&e_low) {
            if let Some(ic) = installed_apps.get(idx).and_then(|a| a.icon_base64.as_deref()) {
                return Some(ic);
            }
        }
    }
    let d_low = display_name.trim().to_ascii_lowercase();
    if !d_low.is_empty() {
        if let Some(&idx) = app_index.by_name.get(&d_low) {
            if let Some(ic) = installed_apps.get(idx).and_then(|a| a.icon_base64.as_deref()) {
                return Some(ic);
            }
        }
    }
    resolve_icon_from(icon_png_b64, installed_apps, key, display_name, exe_path, aumid)
}

fn resolve_icon_from<'a>(
    icon_png_b64: &'a HashMap<String, String>,
    installed_apps: &'a [InstalledAppEntry],
    key: &str,
    display_name: &str,
    exe_path: &str,
    aumid: Option<&str>,
) -> Option<&'a str> {
    if let Some(b64) = icon_png_b64.get(key) {
        return Some(b64.as_str());
    }
    let k_low = key.to_ascii_lowercase();
    let d_low = display_name.to_ascii_lowercase();
    let e_low = exe_path.to_ascii_lowercase();
    let au_low = aumid.map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    let pfn_low = au_low.split('!').next().unwrap_or("").to_string();
    // Fast cross-match against the 300-item COM AppsFolder + StartMenu catalog!
    for app in installed_apps {
        let Some(ref ic) = app.icon_base64 else {
            continue;
        };
        let lp = app.launch_path.to_ascii_lowercase();
        let an = app.name.to_ascii_lowercase();
        if (!au_low.is_empty() && (lp == format!("appsfolder:{au_low}") || lp.contains(&au_low)))
            || (!pfn_low.is_empty() && pfn_low.len() >= 8 && lp.contains(&pfn_low))
            || (!e_low.is_empty() && lp == e_low)
            || (!d_low.is_empty() && (an == d_low || an.contains(&d_low) || d_low.contains(&an)))
            || (!k_low.is_empty()
                && (((k_low == "wt" || k_low == "windowsterminal") && an.contains("terminal"))
                    || (k_low == "msedge" && an.contains("edge"))
                    || (k_low == "whatsapp" && an.contains("whatsapp"))
                    || (k_low == "ms-teams" && an.contains("teams"))
                    || (k_low == "calculator" && (an.contains("hesap makinesi") || an.contains("calculator")))
                    || (k_low == "store" && an.contains("microsoft store"))
                    || (k_low == "explorer" && (an.contains("dosya gezgini") || an.contains("file explorer")))
                    || (k_low == "powershell" && an.contains("powershell"))
                    || (k_low == "code" && an.contains("visual studio code"))
                    || (k_low.len() >= 4 && (an.contains(&k_low) || lp.contains(&k_low)))))
        {
            return Some(ic.as_str());
        }
    }
    None
}

fn notification_history_dto(n: &SystemToastNotification) -> Value {
    json!({
        "id": format!("sys-{}", n.notification_id),
        "app": n.app_name,
        "appId": n.primary_id,
        "title": n.title,
        "body": n.body,
        "time": n.arrived_at_utc,
    })
}

fn build_themes_catalog_dto() -> Vec<Value> {
    built_in_themes()
        .into_iter()
        .map(|t| {
            let is_light = t.color_mode == ColorMode::Light;
            json!({
                "id": t.id,
                "name": t.display_name,
                "desc": t.description,
                "visualStyle": t.visual_style.as_str(),
                "styleTag": t.visual_style.style_tag_tr(),
                "mode": if is_light { "Açık" } else { "Koyu" },
                "isLight": is_light,
                "accent": t.colors.accent_primary,
                "accent2": t.colors.accent_secondary,
                "surface1": t.colors.surface1,
                "surface2": t.colors.surface2,
            })
        })
        .collect()
}

fn launch_path_with_fallback(env: &mut BridgeEnv<'_>, p: &str) {
    let ok = if launch_target_with_args(p, "").is_ok() {
        true
    } else if let Some(fallback) = env.state.resolve_launch_fallback(p, "", None) {
        launch_target_with_args(&fallback, "").is_ok()
    } else {
        false
    };
    if !ok {
        env.logger.warn("LAUNCH", "LAUNCH_PATH_FAILED", &format!("Failed path='{p}'"));
        env.post_toast("Hedef Açılamadı", "Seçilen uygulama veya dosya yolu bulunamadı.", None);
    }
}

fn is_safe_web_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return false;
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let low = trimmed.to_ascii_lowercase();
    (low.starts_with("https://") && trimmed.len() > 8)
        || (low.starts_with("http://") && trimmed.len() > 7)
}

fn open_safe_web_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if !is_safe_web_url(trimmed) {
        return false;
    }
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let w_url = HSTRING::from(trimmed);
    let h = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &w_url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    (h.0 as isize) > 32
}

fn is_rejected_launch_path(raw: &str) -> bool {
    let low = raw.trim().to_ascii_lowercase();
    low.starts_with("cmdrun:")
}

fn looks_like_uri_or_unc(raw: &str) -> bool {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        return true;
    }
    if let Some((prefix, _)) = trimmed.split_once(':') {
        let bytes = prefix.as_bytes();
        // Single ASCII letter before ':' is a Windows drive letter (e.g. C:\...)
        if !(bytes.len() == 1 && bytes[0].is_ascii_alphabetic())
            && !prefix.is_empty()
            && !prefix.contains('\\')
            && !prefix.contains('/')
            && !prefix.contains(char::is_whitespace)
        {
            return true;
        }
    }
    false
}

fn sanitize_local_exe_candidate(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || is_rejected_launch_path(trimmed)
        || looks_like_uri_or_unc(trimmed)
    {
        return None;
    }
    let repaired = repair_corrupted_windows_path(trimmed).unwrap_or_else(|| trimmed.to_string());
    if is_rejected_launch_path(&repaired)
        || looks_like_uri_or_unc(&repaired)
        || is_windows_apps_sandbox_path(&repaired)
    {
        return None;
    }
    Some(repaired)
}

/// Resolves a non-sandboxed local executable path for admin launch or Explorer reveal.
pub fn resolve_group_local_exe_path(state: &RuntimeState, g: &DockAppGroup) -> Option<String> {
    let raw = g.executable_path.trim().trim_matches('"');
    if !raw.is_empty() {
        if raw.contains('\0')
            || is_rejected_launch_path(raw)
            || looks_like_uri_or_unc(raw)
            || is_windows_apps_sandbox_path(raw)
        {
            return None;
        }
        if let Some(p) = sanitize_local_exe_candidate(raw) {
            return Some(p);
        }
    }
    for w in &g.windows {
        if let Some(p) = sanitize_local_exe_candidate(&w.executable_path) {
            return Some(p);
        }
    }
    if g.aumid.as_deref().is_some_and(|a| !a.trim().is_empty()) {
        return None;
    }
    if let Some(fallback) =
        state.resolve_launch_fallback(&g.executable_path, &g.display_name, g.aumid.as_deref())
    {
        if let Some(p) = sanitize_local_exe_candidate(&fallback) {
            return Some(p);
        }
    }
    None
}

/// Strictly resolves a Jump List item from server-side state by server-assigned `item_id`.
/// Never trusts raw paths/arguments from JS and guards against stale cross-group clicks.
pub fn resolve_jump_list_item_from_state(
    state: &RuntimeState,
    group_key: &str,
    item_id: &str,
) -> Option<JumpListItem> {
    let id = item_id.trim();
    if id.is_empty() {
        return None;
    }
    let req_gk = group_key.trim();
    if let Some(active_gk) = state.active_jump_list_group_key.as_deref() {
        if !req_gk.is_empty() && !active_gk.eq_ignore_ascii_case(req_gk) {
            return None;
        }
    }
    let item = state.active_jump_list_items.get(id)?.clone();
    if item.is_separator {
        return None;
    }
    Some(item)
}

fn normalize_jump_list_kind(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "tasks" => "tasks",
        "pinned" => "pinned",
        "recent" => "recent",
        "frequent" => "frequent",
        _ => "custom",
    }
}

/// Stores resolved Jump List items in `state.active_jump_list_items` under fresh
/// server-generated IDs (`jl-0`, `jl-1`, ...) and builds the `appJumpList` JSON message.
pub fn populate_jump_list_items_and_build_json(
    state: &mut RuntimeState,
    group_key: &str,
    snapshot: &AppJumpListSnapshot,
) -> String {
    const MAX_TOTAL_ITEMS: usize = 64;

    state.active_jump_list_items.clear();
    state.active_jump_list_group_key = Some(group_key.to_string());

    let grp = state
        .dock_groups
        .iter()
        .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
        .cloned();

    let app_name = grp
        .as_ref()
        .map(|g| g.display_name.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| group_key.to_string());
    let is_pinned = grp.as_ref().is_some_and(|g| g.is_pinned);
    let can_pin = grp.as_ref().is_some_and(|g| {
        !g.executable_path.trim().is_empty()
            || g.aumid.as_deref().is_some_and(|a| !a.trim().is_empty())
            || state
                .resolve_launch_fallback(&g.executable_path, &g.display_name, g.aumid.as_deref())
                .is_some()
    });
    let is_muted = is_notification_app_muted(
        &state.prefs.muted_notification_apps,
        group_key,
        grp.as_ref().and_then(|g| g.aumid.as_deref()).unwrap_or(""),
    );
    let window_count = grp.as_ref().map(|g| g.windows.len()).unwrap_or(0);
    let local_exe = grp
        .as_ref()
        .and_then(|g| resolve_group_local_exe_path(state, g));
    let can_run_as_admin = local_exe.is_some();
    let can_reveal_location = local_exe.is_some();

    let mut next_idx: usize = 0;
    let mut categories_json: Vec<Value> = Vec::new();
    for cat in &snapshot.categories {
        if next_idx >= MAX_TOTAL_ITEMS {
            break;
        }
        let mut items_json: Vec<Value> = Vec::new();
        for item in &cat.items {
            if next_idx >= MAX_TOTAL_ITEMS {
                break;
            }
            if item.is_separator || item.title.trim().is_empty() {
                continue;
            }
            let id = format!("jl-{next_idx}");
            next_idx += 1;
            let mut stored = item.clone();
            stored.id = id.clone();
            state.active_jump_list_items.insert(id.clone(), stored);
            items_json.push(json!({
                "id": id,
                "title": item.title,
                "icon": item.icon_b64,
            }));
        }
        if !items_json.is_empty() {
            categories_json.push(json!({
                "title": cat.title,
                "kind": normalize_jump_list_kind(&cat.kind),
                "items": items_json,
            }));
        }
    }

    json!({
        "type": "appJumpList",
        "groupKey": group_key,
        "appName": app_name,
        "isPinned": is_pinned,
        "canPin": can_pin,
        "isMuted": is_muted,
        "windowCount": window_count,
        "canRunAsAdmin": can_run_as_admin,
        "canRevealLocation": can_reveal_location,
        "categories": categories_json,
    })
    .to_string()
}

pub const TRAY_MENU_CACHE_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone)]
pub enum ResolvedTrayMenuAction {
    NativeItem {
        item: TrayMenuItem,
        source: String,
    },
    JumpListItem(JumpListItem),
}

/// Resolves a non-sandboxed local executable path for a tray app (admin launch / Explorer reveal).
/// Reuses the exact same URI, UNC, `cmdrun:`, null-byte, and WindowsApps sandbox guards as Dock apps.
pub fn resolve_tray_local_exe_path(app: &BackgroundTrayApp) -> Option<String> {
    let raw = app.executable_path.trim().trim_matches('"');
    if raw.is_empty()
        || raw.contains('\0')
        || is_rejected_launch_path(raw)
        || looks_like_uri_or_unc(raw)
        || is_windows_apps_sandbox_path(raw)
    {
        return None;
    }
    sanitize_local_exe_candidate(raw)
}

fn tray_app_pin_target_from_parts(
    installed_apps: &[InstalledAppEntry],
    app: &BackgroundTrayApp,
) -> Option<String> {
    if let Some(local) = resolve_tray_local_exe_path(app) {
        return Some(local);
    }
    let raw = app.executable_path.trim().trim_matches('"');
    if raw.contains('\0')
        || is_rejected_launch_path(raw)
        || raw.starts_with(r"\\")
        || raw.starts_with("//")
    {
        return None;
    }
    if raw.to_ascii_lowercase().starts_with("appsfolder:") {
        return Some(raw.to_string());
    }
    if raw.is_empty() || is_windows_apps_sandbox_path(raw) {
        let stem = Path::new(raw)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let name_low = app.name.trim().to_ascii_lowercase();
        if let Some(inst) = installed_apps.iter().find(|a| {
            let lt = a.launch_path.trim().to_ascii_lowercase();
            lt.starts_with("appsfolder:")
                && ((!name_low.is_empty() && a.name.trim().to_ascii_lowercase() == name_low)
                    || (!stem.is_empty() && stem.len() >= 3 && lt.contains(&stem)))
        }) {
            return Some(inst.launch_path.trim().to_string());
        }
    }
    None
}

fn tray_app_is_pinned_from_parts(
    pinned_shortcuts: &[PinnedShortcut],
    app: &BackgroundTrayApp,
    pin_target: Option<&str>,
) -> bool {
    let norm = normalize_group_key(&app.executable_path, &app.name);
    pinned_shortcuts.iter().any(|p| {
        (!app.executable_path.is_empty()
            && p.executable_path.eq_ignore_ascii_case(&app.executable_path))
            || pin_target.is_some_and(|t| p.executable_path.eq_ignore_ascii_case(t))
            || (!norm.is_empty()
                && normalize_group_key(&p.executable_path, &p.display_name) == norm)
    })
}

fn tray_app_mute_key(app: &BackgroundTrayApp) -> String {
    let norm = normalize_group_key(&app.executable_path, &app.name);
    if !norm.is_empty() {
        norm
    } else {
        app.id.trim().to_ascii_lowercase()
    }
}

fn tray_app_is_muted_from_slice(muted_apps: &[String], app: &BackgroundTrayApp) -> bool {
    let mute_key = tray_app_mute_key(app);
    is_notification_app_muted(muted_apps, &mute_key, "")
        || is_notification_app_muted(muted_apps, &app.name, "")
        || is_notification_app_muted(muted_apps, &app.id, "")
}

fn clear_active_tray_menu_if_matches(state: &mut RuntimeState, key: &str) {
    if state
        .active_tray_menu_key
        .as_deref()
        .is_some_and(|k| k.eq_ignore_ascii_case(key))
    {
        state.active_tray_menu_key = None;
        state.active_tray_menu_source.clear();
        state.active_tray_menu_items.clear();
        state.active_tray_jump_items.clear();
    }
}

/// Returns `true` if a tray menu probe produced actionable native items or fallback Jump List
/// entries worth caching (empty `fallback` and pass-through `native_opened` snapshots must never be cached).
pub fn is_cacheable_tray_menu(
    snapshot: &TrayAppMenuSnapshot,
    jump_snapshot: Option<&AppJumpListSnapshot>,
) -> bool {
    if snapshot.source.trim() == "native_opened" {
        return false;
    }
    let has_native = snapshot
        .items
        .iter()
        .any(|it| it.kind != "separator" && !it.label.trim().is_empty());
    let has_jump = jump_snapshot.is_some_and(|js| {
        js.categories.iter().any(|c| {
            c.items
                .iter()
                .any(|it| !it.is_separator && !it.title.trim().is_empty())
        })
    });
    has_native || has_jump
}

/// Stores a cacheable tray menu snapshot (pruning stale entries and bounding size to 32).
/// If the snapshot is an empty `fallback`, clears any stale cache entry for `app_id` and returns `false`.
pub fn store_cached_tray_menu(
    state: &mut RuntimeState,
    app_id: &str,
    snapshot: &TrayAppMenuSnapshot,
    jump_snapshot: Option<&AppJumpListSnapshot>,
) -> bool {
    let cache_key = app_id.to_ascii_lowercase();
    if !is_cacheable_tray_menu(snapshot, jump_snapshot) {
        state.tray_menu_cache.remove(&cache_key);
        return false;
    }
    state
        .tray_menu_cache
        .retain(|_, (ts, _, _)| ts.elapsed() < Duration::from_secs(180));
    if state.tray_menu_cache.len() >= 32 {
        if let Some(oldest_key) = state
            .tray_menu_cache
            .iter()
            .min_by_key(|(_, (ts, _, _))| *ts)
            .map(|(k, _)| k.clone())
        {
            state.tray_menu_cache.remove(&oldest_key);
        }
    }
    state.tray_menu_cache.insert(
        cache_key,
        (Instant::now(), snapshot.clone(), jump_snapshot.cloned()),
    );
    true
}

/// Returns a fresh cached `(TrayAppMenuSnapshot, Option<AppJumpListSnapshot>)` if within
/// `TRAY_MENU_CACHE_TTL`, non-empty/cacheable, and matching `app.process_id` and `app.tooltip`,
/// unless `force_refresh` is true.
pub fn lookup_cached_tray_menu(
    state: &RuntimeState,
    app: &BackgroundTrayApp,
    force_refresh: bool,
) -> Option<(TrayAppMenuSnapshot, Option<AppJumpListSnapshot>)> {
    if force_refresh {
        return None;
    }
    let cache_key = app.id.to_ascii_lowercase();
    let (cached_at, snap, jump_snap) = state.tray_menu_cache.get(&cache_key)?;
    if cached_at.elapsed() < TRAY_MENU_CACHE_TTL
        && snap.process_id == app.process_id
        && snap.tooltip == app.tooltip
        && is_cacheable_tray_menu(snap, jump_snap.as_ref())
    {
        Some((snap.clone(), jump_snap.clone()))
    } else {
        None
    }
}

fn flatten_and_assign_tray_items(
    items: &[TrayMenuItem],
    depth: usize,
    next_idx: &mut usize,
    active_map: &mut HashMap<String, TrayMenuItem>,
) -> Vec<Value> {
    const MAX_DEPTH: usize = 4;
    const MAX_ITEMS: usize = 256;
    if depth > MAX_DEPTH || *next_idx >= MAX_ITEMS {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if *next_idx >= MAX_ITEMS {
            break;
        }
        let kind = match item.kind.trim().to_ascii_lowercase().as_str() {
            "separator" => "separator",
            "submenu" => "submenu",
            _ if !item.children.is_empty() => "submenu",
            _ => "item",
        };
        if kind == "separator" {
            let sep_id = format!("sep-{}", *next_idx);
            *next_idx += 1;
            out.push(json!({
                "id": sep_id,
                "kind": "separator",
                "label": "",
                "shortcut": "",
                "commandId": 0,
                "menuPath": item.menu_path,
                "checked": false,
                "radio": false,
                "disabled": false,
                "isDefault": false,
                "children": [],
            }));
            continue;
        }
        let id = format!("tm-{}", *next_idx);
        *next_idx += 1;
        let children_json = if kind == "submenu" && !item.children.is_empty() {
            flatten_and_assign_tray_items(&item.children, depth + 1, next_idx, active_map)
        } else {
            Vec::new()
        };
        let mut stored = item.clone();
        stored.id = id.clone();
        stored.kind = kind.to_string();
        active_map.insert(id.clone(), stored);
        out.push(json!({
            "id": id,
            "kind": kind,
            "label": item.label,
            "shortcut": item.shortcut,
            "commandId": item.command_id,
            "menuPath": item.menu_path,
            "checked": item.checked,
            "radio": item.radio,
            "disabled": item.disabled,
            "isDefault": item.is_default,
            "children": children_json,
        }));
    }
    out
}

/// Flattens native tray menu items (including submenu children) under fresh server-assigned
/// `tm-*` IDs, attaches fallback `tjl-*` Jump List items when no native items exist, and
/// serializes the shared `trayAppMenu` contract JSON.
pub fn populate_tray_menu_and_build_json(
    state: &mut RuntimeState,
    app: &BackgroundTrayApp,
    snapshot: &TrayAppMenuSnapshot,
    jump_snapshot: Option<&AppJumpListSnapshot>,
) -> String {
    const MAX_JUMP_ITEMS: usize = 64;

    state.active_tray_menu_key = Some(app.id.clone());
    state.active_tray_menu_items.clear();
    state.active_tray_jump_items.clear();

    let mut next_idx: usize = 0;
    let items_json = flatten_and_assign_tray_items(
        &snapshot.items,
        0,
        &mut next_idx,
        &mut state.active_tray_menu_items,
    );
    let has_actionable_native = !state.active_tray_menu_items.is_empty();
    let is_native_opened = !has_actionable_native && snapshot.source.trim() == "native_opened";

    let mut jump_categories_json: Vec<Value> = Vec::new();
    if !has_actionable_native && !is_native_opened {
        if let Some(js) = jump_snapshot {
            let mut next_jl: usize = 0;
            for cat in &js.categories {
                if next_jl >= MAX_JUMP_ITEMS {
                    break;
                }
                let mut cat_items_json: Vec<Value> = Vec::new();
                for item in &cat.items {
                    if next_jl >= MAX_JUMP_ITEMS {
                        break;
                    }
                    if item.is_separator || item.title.trim().is_empty() {
                        continue;
                    }
                    let id = format!("tjl-{next_jl}");
                    next_jl += 1;
                    let mut stored = item.clone();
                    stored.id = id.clone();
                    state.active_tray_jump_items.insert(id.clone(), stored);
                    cat_items_json.push(json!({
                        "id": id,
                        "title": item.title,
                        "icon": item.icon_b64,
                    }));
                }
                if !cat_items_json.is_empty() {
                    jump_categories_json.push(json!({
                        "title": cat.title,
                        "kind": normalize_jump_list_kind(&cat.kind),
                        "items": cat_items_json,
                    }));
                }
            }
        }
    }

    let effective_source = if has_actionable_native {
        match snapshot.source.trim() {
            "native_hmenu" | "native_uia" => snapshot.source.trim().to_string(),
            _ => "native_hmenu".to_string(),
        }
    } else if is_native_opened {
        "native_opened".to_string()
    } else if !jump_categories_json.is_empty() {
        "jump_list".to_string()
    } else {
        "fallback".to_string()
    };
    state.active_tray_menu_source = effective_source.clone();

    let local_exe = resolve_tray_local_exe_path(app);
    let can_run_as_admin = local_exe.is_some();
    let can_reveal_location = local_exe.is_some();
    let pin_target = tray_app_pin_target_from_parts(&state.installed_apps, app);
    let can_pin = pin_target.is_some();
    let is_pinned = tray_app_is_pinned_from_parts(
        &state.pinned_shortcuts,
        app,
        pin_target.as_deref(),
    );
    let is_muted = tray_app_is_muted_from_slice(&state.prefs.muted_notification_apps, app);

    let app_name = if !app.name.trim().is_empty() {
        app.name.as_str()
    } else if !snapshot.app_name.trim().is_empty() {
        snapshot.app_name.as_str()
    } else {
        app.id.as_str()
    };
    let subtitle = if !app.subtitle.trim().is_empty() {
        app.subtitle.as_str()
    } else if !snapshot.subtitle.trim().is_empty() {
        snapshot.subtitle.as_str()
    } else {
        "Arka Plan"
    };
    let tooltip = if !snapshot.tooltip.trim().is_empty() {
        snapshot.tooltip.as_str()
    } else {
        app.tooltip.as_str()
    };

    json!({
        "type": "trayAppMenu",
        "key": app.id,
        "appName": app_name,
        "subtitle": subtitle,
        "tooltip": tooltip,
        "memoryMb": app.memory_mb,
        "processId": app.process_id,
        "source": effective_source,
        "hasNativePopup": snapshot.has_native_popup,
        "canQuit": true,
        "canRunAsAdmin": can_run_as_admin,
        "canRevealLocation": can_reveal_location,
        "canPin": can_pin,
        "isPinned": is_pinned,
        "isMuted": is_muted,
        "items": if has_actionable_native { items_json } else { Vec::new() },
        "jumpCategories": jump_categories_json,
    })
    .to_string()
}

/// Strictly resolves a clicked tray menu item (`tm-*` native item or `tjl-*` fallback jump list
/// item) from server-side state, rejecting stale cross-app replays, separators, submenus,
/// disabled entries, and forged IDs.
pub fn resolve_tray_menu_action_from_state(
    state: &RuntimeState,
    key: &str,
    item_id: &str,
) -> Option<ResolvedTrayMenuAction> {
    let req_key = key.trim();
    let id = item_id.trim();
    if req_key.is_empty() || id.is_empty() {
        return None;
    }
    if let Some(active_key) = state.active_tray_menu_key.as_deref() {
        if !active_key.eq_ignore_ascii_case(req_key) {
            return None;
        }
    }
    if id.starts_with("tjl-") {
        let item = state.active_tray_jump_items.get(id)?.clone();
        if item.is_separator {
            return None;
        }
        return Some(ResolvedTrayMenuAction::JumpListItem(item));
    }
    if id.starts_with("tm-") {
        let item = state.active_tray_menu_items.get(id)?.clone();
        if item.kind == "separator" || item.kind == "submenu" || item.disabled {
            return None;
        }
        return Some(ResolvedTrayMenuAction::NativeItem {
            item,
            source: state.active_tray_menu_source.clone(),
        });
    }
    None
}

fn move_dock_widget_in_list(
    dock_widgets: &mut [DockWidgetConfig],
    id: &str,
    kind: &str,
    target_zone: &str,
    target_idx: usize,
) -> Option<String> {
    if target_zone.is_empty() {
        return None;
    }
    let moved_pos = dock_widgets.iter().position(|w| {
        (!id.is_empty() && w.id == id) || (!kind.is_empty() && w.kind == kind)
    })?;
    let moved_kind = dock_widgets[moved_pos].kind.clone();
    {
        let dw = &mut dock_widgets[moved_pos];
        dw.zone = target_zone.into();
        dw.slot = if matches!(target_zone, "far-left" | "before-apps") {
            "left".into()
        } else {
            "right".into()
        };
        dw.enabled = true;
        dw.normalize();
    }
    let mut enabled_members: Vec<(usize, i32)> = dock_widgets
        .iter()
        .enumerate()
        .filter(|&(i, w)| i != moved_pos && w.enabled && w.effective_zone() == target_zone)
        .map(|(i, w)| (i, w.order))
        .collect();
    enabled_members.sort_by_key(|&(i, ord)| (ord, i));
    let mut ordered_indices: Vec<usize> = enabled_members.into_iter().map(|(i, _)| i).collect();
    let dst = target_idx.min(ordered_indices.len());
    ordered_indices.insert(dst, moved_pos);

    let enabled_count = ordered_indices.len() as i32;
    for (ord, idx) in ordered_indices.into_iter().enumerate() {
        dock_widgets[idx].order = ord as i32;
    }
    let mut disabled_members: Vec<(usize, i32)> = dock_widgets
        .iter()
        .enumerate()
        .filter(|&(_, w)| !w.enabled && w.effective_zone() == target_zone)
        .map(|(i, w)| (i, w.order))
        .collect();
    disabled_members.sort_by_key(|&(i, ord)| (ord, i));
    for (offset, (idx, _)) in disabled_members.into_iter().enumerate() {
        dock_widgets[idx].order = enabled_count + offset as i32;
    }
    Some(moved_kind)
}

pub fn select_widgets_monitor_desc<'a>(
    monitors: &'a [MonitorDescriptor],
    widgets_monitor_id: &str,
) -> Option<&'a MonitorDescriptor> {
    let target = widgets_monitor_id.trim();
    if !target.is_empty() {
        if let Some(found) = monitors
            .iter()
            .find(|m| m.device_id.eq_ignore_ascii_case(target))
        {
            return Some(found);
        }
    }
    monitors.first()
}

pub fn widgets_work_area_dip_size(desc: &MonitorDescriptor) -> (i32, i32) {
    let scale = desc.scale_factor().max(1.0);
    let rect = if desc.work_area.width > 0 && desc.work_area.height > 0 {
        desc.work_area
    } else {
        desc.bounds
    };
    let w_dip = ((rect.width as f64) / scale).round() as i32;
    let h_dip = ((rect.height as f64) / scale).round() as i32;
    (w_dip.max(640), h_dip.max(480))
}

/// Toggles live native taskbar hiding, clearing runtime Safe Mode when the user turns hiding ON.
fn toggle_hide_native_taskbar_in_state(state: &mut RuntimeState) -> bool {
    let next_hidden = !state.effective_native_taskbar_hidden();
    if next_hidden && state.diag_safe_mode {
        state.diag_safe_mode = false;
    }
    state.prefs.hide_native_taskbar_while_active = next_hidden;
    next_hidden
}

/// Toggles Dock work-area reservation, clearing runtime Safe Mode when the user turns reservation ON.
fn toggle_reserve_dock_work_area_in_state(state: &mut RuntimeState) -> bool {
    let next = !state.effective_reserve_dock_work_area_runtime();
    if next && state.diag_safe_mode {
        state.diag_safe_mode = false;
    }
    state.prefs.reserve_dock_work_area = Some(next);
    next
}

/// Applies a shell architecture selection (plus optional silhouette/island preset defaults)
/// to runtime preferences and returns `(canonical_arch, toast_title)`.
fn apply_shell_architecture_to_prefs(
    prefs: &mut ShellRuntimePreferences,
    raw_arch: &str,
    apply_preset_defaults: bool,
) -> (&'static str, &'static str) {
    let raw = raw_arch.trim().to_ascii_lowercase();
    let arch = match raw.as_str() {
        "nothing-hardware" => "nothing-hardware",
        "linear-studio" => "linear-studio",
        "vision-orb" => "vision-orb",
        "arc-split" => "arc-split",
        "braun-atelier" => "braun-atelier",
        "swiss-editorial" => "swiss-editorial",
        "cockpit-hud" => "cockpit-hud",
        "fluent-mica" | "fluent-aurora" => "fluent-mica",
        "zen-ghost" => "zen-ghost",
        "tri-island" => "tri-island",
        "shelf-pedestal" => "shelf-pedestal",
        "peninsula-tab" => "peninsula-tab",
        "keycap-deck" => "keycap-deck",
        "command-rail" => "command-rail",
        "magnetic-beads" => "magnetic-beads",
        "origami-prism" => "origami-prism",
        "vinyl-deck" => "vinyl-deck",
        "horizon-ribbon" => "horizon-ribbon",
        "aurora-halo" => "aurora-halo",
        "bento-bricks" => "bento-bricks",
        "leica-dial" => "leica-dial",
        "kinetic-wave" => "kinetic-wave",
        "floating-cards" => "floating-cards",
        "neon-monorail" => "neon-monorail",
        _ => "tahoe-glass",
    };
    prefs.shell_architecture = arch.into();
    if apply_preset_defaults {
        prefs.dock_silhouette = match arch {
            "tahoe-glass"
            | "vision-orb"
            | "braun-atelier"
            | "cockpit-hud"
            | "shelf-pedestal"
            | "peninsula-tab"
            | "keycap-deck"
            | "command-rail"
            | "origami-prism"
            | "vinyl-deck"
            | "aurora-halo"
            | "leica-dial"
            | "kinetic-wave" => "floating",
            "nothing-hardware"
            | "arc-split"
            | "zen-ghost"
            | "tri-island"
            | "magnetic-beads"
            | "bento-bricks"
            | "floating-cards"
            | "neon-monorail" => "islands",
            "linear-studio" => "minimal-rail",
            _ => "fixed",
        }
        .into();
        prefs.island_style = match arch {
            "nothing-hardware" | "keycap-deck" | "neon-monorail" => "nothing-glyph",
            "braun-atelier" | "command-rail" | "vinyl-deck" | "leica-dial" => "studio-strip",
            "linear-studio" | "swiss-editorial" | "horizon-ribbon" => "horizon-bar",
            "arc-split" | "cockpit-hud" | "tri-island" | "origami-prism" | "bento-bricks" => "twin-split",
            "zen-ghost" => "stealth-horizon",
            "vision-orb" | "shelf-pedestal" | "magnetic-beads" | "floating-cards" => "orbital-ring",
            "fluent-mica" | "peninsula-tab" => "mac-notch",
            _ => "liquid-pill",
        }
        .into();
    }
    let toast_name = match arch {
        "nothing-hardware" => "Nothing 3-Ada Donanım Mimarisi",
        "linear-studio" => "Linear Ultra-Craft (40px)",
        "vision-orb" => "visionOS Spatial Küre Mimarisi",
        "arc-split" => "Arc Çift Bölümlü Mimari",
        "braun-atelier" => "Braun Dieter Rams Konsol",
        "swiss-editorial" => "İsviçre Editoryal Izgara",
        "cockpit-hud" => "Aero Kokpit HUD Mimarisi",
        "fluent-mica" => "Windows 11 Fluent Pro",
        "zen-ghost" => "Zen Şeffaf Hayalet Şerit",
        "tri-island" => "Üçlü Ada (Tri-Pod)",
        "shelf-pedestal" => "Kürsü Raf (3D Ledge)",
        "peninsula-tab" => "Yarımada (Fitts Kenar)",
        "keycap-deck" => "Mekanik Tuş (Keycap)",
        "command-rail" => "Komut Şeridi (HMI Rail)",
        "magnetic-beads" => "Manyetik Boncuklar",
        "origami-prism" => "Origami Prizma",
        "vinyl-deck" => "Stüdyo Mikser",
        "horizon-ribbon" => "Ufuk Şeridi",
        "aurora-halo" => "Aurora Halesi",
        "bento-bricks" => "Bento Blokları",
        "leica-dial" => "Leica Optik",
        "kinetic-wave" => "Kinetik Dalga",
        "floating-cards" => "Yüzen Kartlar",
        "neon-monorail" => "Siber Monoray",
        _ => "macOS Tahoe Spatial Mimarisi",
    };
    (arch, toast_name)
}

fn apply_day_night_themes_to_state(
    state: &mut RuntimeState,
    day: &str,
    night: &str,
    hour: u32,
) -> bool {
    if !day.is_empty() {
        state.prefs.day_theme_id = theme_by_id(day).id;
    }
    if !night.is_empty() {
        state.prefs.night_theme_id = theme_by_id(night).id;
    }
    if state.prefs.auto_day_night_theme {
        state.theme_id = state.resolve_day_night_theme_for_hour(hour);
        true
    } else {
        false
    }
}

fn build_desktop_widget_from_input(
    raw_kind: &str,
    raw_variant: &str,
    raw_skin: &str,
    raw_size: &str,
    existing_len: usize,
    now_ms: u64,
) -> Option<DesktopWidgetInstance> {
    let variant_in = raw_variant.trim().to_ascii_lowercase();
    let (canonical_kind, migrated_variant) = migrate_legacy_widget_kind(raw_kind, &variant_in)?;
    let kind = canonical_kind.to_string();
    let variant = if variant_in.is_empty() || variant_in == "default" {
        migrated_variant.unwrap_or("default").to_string()
    } else {
        variant_in
    };
    let skin_in = raw_skin.trim().to_ascii_lowercase();
    let skin = match skin_in.as_str() {
        "frameless" | "glass" | "neoglass" | "acrylic" | "braun" | "matrix" | "editorial" => {
            skin_in.as_str()
        }
        _ => {
            if kind == "clock" {
                "frameless"
            } else {
                "neoglass"
            }
        }
    };
    let size_in = raw_size.trim().to_ascii_uppercase();
    let size = match size_in.as_str() {
        "S" | "M" | "L" => size_in.as_str(),
        _ => {
            if kind == "ai-quota" {
                "L"
            } else {
                "M"
            }
        }
    };
    let idx = existing_len as i32;
    let col = (idx / 3) % 3;
    let row = idx % 3;
    let x = -352 - col * 344;
    let y = 48 + row * 196;
    let id = format!("w-{}-{:x}", kind, now_ms ^ ((idx as u64 + 1) * 131));
    let mut widget = DesktopWidgetInstance {
        id,
        kind: kind.clone(),
        variant,
        skin: skin.into(),
        size: size.into(),
        x,
        y,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: (kind == "notes").then(|| "Bugünkü notlarım...".into()),
        photo_path: None,
        countdown_title: None,
        countdown_date: None,
    };
    widget.normalize();
    Some(widget)
}

fn clamp_widgets_to_dip_bounds(widgets: &mut [DesktopWidgetInstance], max_w_dip: i32, max_h_dip: i32) {
    let max_w = max_w_dip.max(640);
    let max_h = max_h_dip.max(480);
    for w in widgets {
        w.normalize();
        let (card_w, card_h) = estimate_widget_card_size(w);
        if w.x >= 0 {
            w.x = w.x.clamp(12, (max_w - card_w - 12).max(12));
        } else {
            w.x = w.x.clamp(-(max_w - 12), -(card_w + 12).min(max_w - 12));
        }
        w.y = w.y.clamp(12, (max_h - card_h - 12).max(12));
    }
}

fn estimate_widget_card_size(w: &DesktopWidgetInstance) -> (i32, i32) {
    let width = if w.kind == "studio-strip" || w.variant == "studio-strip" {
        if w.size == "S" { 348 } else { 456 }
    } else if w.kind == "forecast-strip" || w.variant == "forecast-strip" {
        if w.size == "S" { 248 } else { 376 }
    } else if w.kind == "daily-brief" {
        match w.size.as_str() {
            "S" => 276,
            "L" => 420,
            _ => 356,
        }
    } else {
        match w.size.as_str() {
            "S" => 248,
            "L" => 404,
            _ => 328,
        }
    };
    let height = if w.kind == "studio-strip" || w.variant == "studio-strip" {
        88
    } else if w.kind == "forecast-strip" || w.variant == "forecast-strip" {
        160
    } else {
        let base_h = match w.size.as_str() {
            "S" => 136,
            "L" => 240,
            _ => 176,
        };
        let extra = match w.kind.as_str() {
            "ai-quota" | "calendar" | "audio-mixer" | "todo" => 36,
            "system" | "local-ai" | "daily-brief" | "weather" => 16,
            _ => 0,
        };
        base_h + extra
    };
    (width, height)
}

fn resolve_widget_preset_collisions(widgets: &mut [DesktopWidgetInstance]) {
    const REF_VW: i32 = 1920;
    const REF_VH: i32 = 1080;
    const GAP: i32 = 16;
    let mut placed: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(widgets.len());

    for w in widgets.iter_mut() {
        let (cw, ch) = estimate_widget_card_size(w);
        let mut left = if w.x < 0 { REF_VW + w.x } else { w.x };
        left = left.clamp(12, (REF_VW - cw - 12).max(12));
        let mut top = w.y.clamp(12, (REF_VH - ch - 12).max(12));

        for _ in 0..32 {
            let hit = placed.iter().find(|&&(px, py, pw, ph)| {
                left < px + pw + GAP
                    && left + cw + GAP > px
                    && top < py + ph + GAP
                    && top + ch + GAP > py
            });
            let Some(&(_px, py, _pw, ph)) = hit else {
                break;
            };
            let next_top = py + ph + GAP;
            if next_top + ch + 12 <= REF_VH {
                top = next_top;
            } else {
                top = 48;
                left = (left - cw - GAP * 2).max(12);
            }
        }

        w.x = if left >= REF_VW / 2 { left - REF_VW } else { left };
        w.y = top;
        placed.push((left, top, cw, ch));
    }
}

fn build_widget_preset(preset: &str) -> (&'static str, Vec<DesktopWidgetInstance>) {
    let mk = |idx: usize, kind: &str, variant: &str, skin: &str, size: &str, x: i32, y: i32| DesktopWidgetInstance {
        id: format!("w-p-{kind}-{idx}"),
        kind: kind.into(),
        variant: variant.into(),
        skin: skin.into(),
        size: size.into(),
        x,
        y,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: (kind == "notes" || kind == "quick-note").then(|| "Bugünkü notlarım...".into()),
        photo_path: None,
        countdown_title: None,
        countdown_date: None,
    };
    let (label, mut list) = match preset {
        "atelier-showcase" => (
            "Atelier Vitrin",
            vec![
                mk(0, "daily-brief", "brief", "acrylic", "M", -380, 48),
                mk(1, "clock", "swiss-chrono", "frameless", "M", -732, 48),
                mk(2, "media", "studio-strip", "neoglass", "M", -480, 256),
                mk(3, "weather", "atmospheric", "glass", "M", -832, 256),
                mk(4, "battery", "multi-ring", "glass", "M", -352, 368),
                mk(5, "system", "cockpit", "braun", "M", -832, 464),
            ],
        ),
        "minimal-studio" => (
            "Minimal Stüdyo",
            vec![
                mk(0, "clock", "editorial-hero", "frameless", "M", -352, 48),
                mk(1, "daily-brief", "brief", "glass", "M", -380, 240),
                mk(2, "media", "studio-strip", "neoglass", "M", -480, 448),
            ],
        ),
        "dev-cockpit" => (
            "Geliştirici Kokpit",
            vec![
                mk(0, "clock", "world-clock", "braun", "M", -428, 48),
                mk(1, "system", "cockpit", "braun", "M", -428, 240),
                mk(2, "ai-quota", "cards", "braun", "L", -428, 448),
                mk(3, "local-ai", "models", "braun", "M", -780, 48),
            ],
        ),
        "productivity" => (
            "Üretkenlik",
            vec![
                mk(0, "daily-brief", "brief", "neoglass", "M", -380, 48),
                mk(1, "pomodoro", "ring", "glass", "M", -380, 256),
                mk(2, "todo", "list", "glass", "M", -380, 456),
                mk(3, "calendar", "today", "glass", "M", -732, 48),
                mk(4, "notes", "glass", "glass", "M", -732, 272),
            ],
        ),
        "media-lounge" => (
            "Medya Salonu",
            vec![
                mk(0, "media", "studio-strip", "neoglass", "M", -480, 48),
                mk(1, "media", "poster", "neoglass", "L", -480, 160),
                mk(2, "audio-mixer", "mixer", "glass", "M", -832, 48),
                mk(3, "battery", "multi-ring", "glass", "M", -832, 280),
            ],
        ),
        "clean" => ("Temiz Masaüstü", Vec::new()),
        _ => ("Minimal Stüdyo", default_starter_widgets()),
    };
    resolve_widget_preset_collisions(&mut list);
    (label, list)
}

fn apply_workspace_profile(env: &mut BridgeEnv<'_>, p: &WorkspaceProfile, toast_title: &str) {
    env.state.active_profile_id = p.id.clone();
    env.state.theme_id = theme_by_id(&p.theme_id).id;
    env.state.focus_mode_enabled = p.focus_mode_enabled;
    let mut prefs_dirty = false;
    if let Some(dm) = p.dock_mode.as_deref().filter(|s| !s.is_empty()) {
        env.state.prefs.dock_visibility_mode = Some(dm.to_string());
        env.state.prefs.dock_auto_hide = dm == "AutoHide";
        env.state.prefs.reserve_dock_work_area = Some(dm == "AlwaysVisible");
        prefs_dirty = true;
    }
    if let Some(we) = p.widgets_enabled {
        env.state.prefs.widgets_enabled = we;
        if !we {
            env.state.widget_edit_mode = false;
        }
        prefs_dirty = true;
    }
    if prefs_dirty {
        env.save_prefs();
        *env.needs_taskbar_sync = true;
        *env.needs_bounds_sync = true;
        *env.needs_widgets_sync = true;
    }
    env.save_user_prefs();
    env.post_toast(toast_title, &p.name, None);
    *env.needs_state_push = true;
}

fn build_backup_bundle(state: &RuntimeState) -> AuroraBackupBundle {
    AuroraBackupBundle {
        exported_at_utc: chrono::Utc::now().to_rfc3339(),
        aurora_version: state.version.clone(),
        active_theme_id: state.theme_id.clone(),
        active_profile_id: state.active_profile_id.clone(),
        shell_preferences: state.prefs.clone(),
        pinned_shortcuts: state.pinned_shortcuts.clone(),
        agenda_notes: state.agenda_notes.clone(),
        scratchpad_text: state.scratchpad_text.clone(),
        widgets: state.widgets.clone(),
        dock_widgets: state.dock_widgets.clone(),
        profiles: state.profiles.clone(),
        todos: state.todos.clone(),
        countdown: Some(state.countdown.clone()),
        ai_configs: state.ai_configs.clone(),
        drop_shelf_paths: state.drop_shelf_paths.clone(),
        search_frecency: state.frecency.clone(),
        dock_widgets_schema_ver: Some(aurora_storage::CURRENT_DOCK_WIDGETS_SCHEMA_VER as u32),
    }
}

fn is_safe_widget_photo_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.starts_with(r"\\")
        || trimmed.starts_with("//")
    {
        return false;
    }
    let p = Path::new(trimmed);
    if !p.is_absolute() {
        return false;
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        return false;
    }
    p.is_file()
}

fn is_safe_imported_shortcut(pin: &PinnedShortcut) -> bool {
    let raw = pin.executable_path.trim();
    if raw.is_empty()
        || raw.contains('\0')
        || raw.starts_with(r"\\")
        || raw.starts_with("//")
        || is_rejected_launch_path(raw)
    {
        return false;
    }
    let exe_part = raw.split('|').next().unwrap_or(raw).trim();
    if exe_part.is_empty() || is_rejected_launch_path(exe_part) {
        return false;
    }
    let low_exe = exe_part.to_ascii_lowercase();
    if low_exe.starts_with("javascript:") || low_exe.starts_with("vbscript:") || low_exe.starts_with("ms-msdt:") {
        return false;
    }
    let p = Path::new(exe_part);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(exe_part)
        .trim()
        .to_ascii_lowercase();
    let fname = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(exe_part)
        .trim()
        .to_ascii_lowercase();
    if matches!(
        stem.as_str(),
        "powershell" | "pwsh" | "cmd" | "mshta" | "wscript" | "cscript"
    ) || matches!(
        fname.as_str(),
        "powershell"
            | "powershell.exe"
            | "pwsh"
            | "pwsh.exe"
            | "cmd"
            | "cmd.exe"
            | "mshta"
            | "mshta.exe"
            | "wscript"
            | "wscript.exe"
            | "cscript"
            | "cscript.exe"
    ) {
        return false;
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(
        ext.as_str(),
        "ps1" | "psm1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "hta" | "bat" | "cmd"
    ) {
        return false;
    }
    let args_low = pin.arguments.to_ascii_lowercase();
    !(args_low.contains("-encodedcommand")
        || args_low.contains(" -enc ")
        || args_low.starts_with("-enc ")
        || args_low.contains("powershell")
        || args_low.contains("pwsh")
        || args_low.contains("mshta")
        || args_low.contains("wscript")
        || args_low.contains("cscript")
        || args_low.contains("cmd /c")
        || args_low.contains("cmd.exe")
        || args_low.contains("invoke-expression"))
}

fn sanitize_backup_bundle(bundle: &mut AuroraBackupBundle, current_manifest_url: &str) {
    bundle.shell_preferences.update_manifest_url = current_manifest_url.to_string();
    bundle.shell_preferences.normalize();

    bundle.pinned_shortcuts.retain(is_safe_imported_shortcut);

    let mut seen_ids = HashSet::new();
    let mut cleaned_widgets = Vec::with_capacity(bundle.widgets.len());
    for (idx, mut w) in bundle.widgets.drain(..).enumerate() {
        let Some((canonical_kind, migrated_variant)) =
            migrate_legacy_widget_kind(&w.kind, &w.variant)
        else {
            continue;
        };
        w.kind = canonical_kind.to_string();
        if let Some(mv) = migrated_variant {
            if w.variant.trim().is_empty() || w.variant.trim().eq_ignore_ascii_case("default") {
                w.variant = mv.to_string();
            }
        }
        let mut sid = sanitize_widget_id(&w.id, idx);
        if !seen_ids.insert(sid.clone()) {
            sid = format!("{sid}-{idx}");
            seen_ids.insert(sid.clone());
        }
        w.id = sid;
        w.normalize();
        if let Some(ref pp) = w.photo_path {
            if !is_safe_widget_photo_path(pp) {
                w.photo_path = None;
            }
        }
        cleaned_widgets.push(w);
    }
    bundle.widgets = cleaned_widgets;

    bundle
        .dock_widgets
        .retain(|dw| is_supported_dock_widget_kind(&dw.kind));
    for dw in &mut bundle.dock_widgets {
        dw.normalize();
    }
}

pub fn apply_backup_bundle(env: &mut BridgeEnv<'_>, mut bundle: AuroraBackupBundle) {
    sanitize_backup_bundle(&mut bundle, &env.state.prefs.update_manifest_url);
    env.state.prefs = bundle.shell_preferences;
    env.state.theme_id = theme_by_id(&bundle.active_theme_id).id;
    env.state.active_profile_id = bundle.active_profile_id;
    env.state.pinned_shortcuts = bundle.pinned_shortcuts;
    env.state.agenda_notes = bundle.agenda_notes;
    env.state.scratchpad_text = bundle.scratchpad_text;
    env.state.widgets = bundle.widgets;
    if !bundle.dock_widgets.is_empty() {
        env.state.dock_widgets = bundle.dock_widgets;
    }
    if !bundle.profiles.is_empty() {
        env.state.profiles = bundle.profiles;
        env.aurora_db.save_workspace_profiles(&env.state.profiles);
    }
    env.state.todos = bundle.todos;
    if let Some(cd) = bundle.countdown {
        env.state.countdown = cd;
    }
    if !bundle.ai_configs.is_empty() {
        env.state.ai_configs = bundle.ai_configs;
    }
    env.state.drop_shelf_paths = bundle.drop_shelf_paths;
    env.state.refresh_shelf_meta();
    env.state.frecency = bundle.search_frecency;
    env.state.widgets_undo_stack.clear();
    env.state.widget_photos.clear();
    env.state.widget_photo_keys.clear();
    for w in &env.state.widgets {
        if let Some(photo_path) = w.photo_path.as_ref().filter(|p| !p.trim().is_empty()) {
            let _ = env.bg_tx.try_send(BgCommand::LoadWidgetPhoto {
                widget_id: w.id.clone(),
                path: photo_path.clone(),
            });
        }
    }
    env.save_prefs();
    env.save_user_prefs();
    env.save_widgets();
    env.aurora_db.save_pinned_shortcuts(&env.state.pinned_shortcuts);
    env.aux_store.save_agenda(&env.state.agenda_notes);
    env.aux_store.save_scratchpad(&env.state.scratchpad_text);
    env.aux_store.save_drop_shelf(&env.state.drop_shelf_paths);
    env.aux_store.save_frecency(&env.state.frecency);
    env.state.dock_groups = build_dock_groups_ordered(
        &env.state.pinned_shortcuts,
        &env.state.open_windows,
        None,
        &env.state.running_group_order,
        &env.state.window_seen_order,
    );
    *env.needs_hotkey_sync = true;
    *env.needs_widgets_sync = true;
    *env.needs_taskbar_sync = true;
    *env.needs_bounds_sync = true;
    *env.needs_state_push = true;
}

pub fn start_qr_for_path(env: &mut BridgeEnv<'_>, path: &str) {
    match env.qr_server.start_sharing(Path::new(path)) {
        Ok(info) => {
            env.state.qr_download_counter = env.qr_server.download_counter();
            env.state.qr_svg = render_qr_svg(&info.modules, info.matrix_size);
            env.state.qr_share = Some(info);
            env.post_toast("QR AirDrop Hazır", "Telefonunuzla okutup anında indirebilirsiniz.", None);
        }
        Err(e) => {
            env.logger.warn("QR", "START_FAIL", &e.to_string());
            env.post_toast("QR Hatası", "Paylaşım başlatılamadı.", None);
        }
    }
}

fn apply_awake_mode(env: &mut BridgeEnv<'_>, mode: &str) {
    match mode {
        "indefinite" => {
            env.state.awake_mode = "indefinite".into();
            env.state.awake_until_ms = None;
            set_awake_keep_alive(true);
        }
        "30m" => {
            env.state.awake_mode = "30m".into();
            env.state.awake_until_ms = Some(env.now_ms + 30 * 60_000);
            set_awake_keep_alive(true);
        }
        "60m" | "1h" => {
            env.state.awake_mode = "60m".into();
            env.state.awake_until_ms = Some(env.now_ms + 60 * 60_000);
            set_awake_keep_alive(true);
        }
        _ => {
            env.state.awake_mode = "off".into();
            env.state.awake_until_ms = None;
            set_awake_keep_alive(false);
        }
    }
}

fn send_win_d() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_LWIN,
    };
    let vk_d = VIRTUAL_KEY(b'D' as u16);
    let key = |vk, up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                ..Default::default()
            },
        },
    };
    let seq = [key(VK_LWIN, false), key(vk_d, false), key(vk_d, true), key(VK_LWIN, true)];
    unsafe { let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32); }
}

fn activate_tray_app(state: &RuntimeState, app: &BackgroundTrayApp) {
    let stem = Path::new(&app.executable_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let app_low = app.name.to_ascii_lowercase();

    if let Some(win) = state.open_windows.iter().find(|w| {
        w.process_id == app.process_id
            || (!stem.is_empty() && w.process_name.eq_ignore_ascii_case(&stem))
            || (!app_low.is_empty() && w.title.to_ascii_lowercase().contains(&app_low))
    }) {
        focus_window(win.hwnd);
        return;
    }

    if activate_tray_icon_direct(app) {
        return;
    }

    if !app.executable_path.is_empty() && is_windows_apps_sandbox_path(&app.executable_path) {
        if let Some(inst) = state.installed_apps.iter().find(|a| {
            let lt = a.launch_path.to_ascii_lowercase();
            lt.starts_with("appsfolder:")
                && (a.name.eq_ignore_ascii_case(&app.name) || (!stem.is_empty() && lt.contains(&stem)))
        }) {
            let _ = launch_target(&inst.launch_path);
            return;
        }
    }

    if !app.executable_path.is_empty() {
        let _ = launch_target(&app.executable_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::{default_countdown, ShellRuntimePreferences};

    fn mk_test_state() -> RuntimeState {
        let mut state = RuntimeState::new(
            UserPreferencesRecord::default(),
            ShellRuntimePreferences::default(),
            default_workspace_profiles(),
            Vec::new(),
            Vec::new(),
            default_dock_widgets(),
            Vec::new(),
            default_countdown(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            HashMap::new(),
            String::new(),
            HashMap::new(),
        );
        state.installed_apps = vec![InstalledAppEntry {
            id: "appsfolder-0".into(),
            name: "Chrome".into(),
            launch_path: r"C:\Apps\chrome.exe".into(),
            category: "Tarayıcı".into(),
            keywords: "chrome".into(),
            kind: "app".into(),
            icon_base64: Some("AAAA_CHROME_B64_PAYLOAD_TEST".repeat(40)),
        }];
        state.dock_groups = vec![DockAppGroup {
            group_key: "chrome".into(),
            display_name: "Chrome".into(),
            executable_path: r"C:\Apps\chrome.exe".into(),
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
        }];
        state
    }

    #[test]
    fn dock_and_catalog_icon_cache_slashes_repeat_payloads_and_resets_on_ui_ready() {
        let mut state = mk_test_state();

        // First push to dock surface 1 -> icon is "" inline & payload lives only in iconCacheDelta
        let p1 = state.build_dock_state_json_for_surface(1, "MON1", true, 1000);
        let v1: Value = serde_json::from_str(&p1).unwrap();
        let g1 = &v1["payload"]["groups"][0];
        assert_eq!(g1["iconKey"], "chrome");
        assert_eq!(g1["icon"], "");
        assert!(v1["payload"]["iconCacheDelta"]["chrome"].as_str().is_some_and(|s| !s.is_empty()));

        // Second push to same surface -> icon is null & iconCacheDelta is empty
        let p2 = state.build_dock_state_json_for_surface(1, "MON1", true, 2000);
        let v2: Value = serde_json::from_str(&p2).unwrap();
        assert!(v2["payload"]["groups"][0]["icon"].is_null());
        assert_eq!(v2["payload"]["iconCacheDelta"].as_object().unwrap().len(), 0);
        assert!(p2.len() < p1.len());

        // Surface 2 (second monitor) still gets iconCacheDelta on its first sight!
        let p_mon2 = state.build_dock_state_json_for_surface(2, "MON2", false, 2000);
        let v_mon2: Value = serde_json::from_str(&p_mon2).unwrap();
        assert_eq!(v_mon2["payload"]["groups"][0]["icon"], "");
        assert!(v_mon2["payload"]["iconCacheDelta"]["chrome"].as_str().is_some_and(|s| !s.is_empty()));

        // Resetting surface 1 (on uiReady) causes iconCacheDelta to be sent again on next push
        state.reset_surface_icon_cache(1);
        let p3 = state.build_dock_state_json_for_surface(1, "MON1", true, 3000);
        let v3: Value = serde_json::from_str(&p3).unwrap();
        assert_eq!(v3["payload"]["groups"][0]["icon"], "");
        assert!(v3["payload"]["iconCacheDelta"]["chrome"].as_str().is_some_and(|s| !s.is_empty()));

        // Catalog per-surface caching works identically without double-encoding inline
        let c1 = state.build_catalog_json_for_surface(1);
        let cv1: Value = serde_json::from_str(&c1).unwrap();
        assert_eq!(cv1["installedApps"][0]["iconKey"], "app:appsfolder-0");
        assert_eq!(cv1["installedApps"][0]["icon"], "");
        assert!(cv1["iconCacheDelta"]["app:appsfolder-0"].as_str().is_some_and(|s| !s.is_empty()));

        let c2 = state.build_catalog_json_for_surface(1);
        let cv2: Value = serde_json::from_str(&c2).unwrap();
        assert!(cv2["installedApps"][0]["icon"].is_null());
        assert_eq!(cv2["iconCacheDelta"].as_object().unwrap().len(), 0);
    }

    #[test]
    fn dock_state_includes_omni_and_popover_fields_and_indicator_bar() {
        let mut state = mk_test_state();
        state.prefs.dock_indicator_style = "bar".into();
        let json_str = state.build_dock_state_json_for_surface(1, "MON1", true, 1000);
        let v: Value = serde_json::from_str(&json_str).unwrap();
        let p = &v["payload"];
        assert_eq!(p["dockIndicatorStyle"], "bar");
        assert!(p["audioSessions"].is_array());
        assert!(p["clipboard"].is_array());
        assert!(p["todos"].is_array());
        assert!(p["countdown"].is_object());
        assert!(p["openWindows"].is_array());
        assert!(p["themes"].is_array());
        assert_eq!(p["focus"]["totalSeconds"], 1500);
        assert_eq!(p["focus"]["durationSecs"], 1500);
        assert_eq!(p["keyboard"]["code"], "TRQ");
        assert_eq!(p["keyboard"]["hklHex"], "041F041F");
        assert!(p["keyboard"]["layouts"].is_array());
        assert!(p["dockWidgets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["kind"] == "keyboard-layout"));
    }

    #[test]
    fn web_url_validator_allows_only_http_and_https() {
        assert!(is_safe_web_url("https://www.google.com/search?q=aurora"));
        assert!(is_safe_web_url("http://localhost:8080/health"));
        assert!(!is_safe_web_url("javascript:alert(1)"));
        assert!(!is_safe_web_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_safe_web_url("cmdrun:calc.exe"));
        assert!(!is_safe_web_url("ms-settings:"));
        assert!(!is_safe_web_url("https://"));
        assert!(!is_safe_web_url("https://evil.com/a b"));
    }

    #[test]
    fn desktop_widget_presets_cover_all_six_v81_modes() {
        let (_, atelier) = build_widget_preset("atelier-showcase");
        assert_eq!(atelier.len(), 6);
        assert!(atelier.iter().any(|w| w.kind == "daily-brief" && w.variant == "brief" && w.skin == "acrylic"));
        assert!(atelier.iter().any(|w| w.kind == "clock" && w.variant == "swiss-chrono"));
        assert!(atelier.iter().any(|w| w.kind == "media" && w.variant == "studio-strip"));
        assert!(atelier.iter().any(|w| w.kind == "weather" && w.variant == "atmospheric"));
        assert!(atelier.iter().any(|w| w.kind == "battery" && w.variant == "multi-ring"));
        assert!(atelier.iter().any(|w| w.kind == "system" && w.variant == "cockpit"));

        let (_, minimal) = build_widget_preset("minimal-studio");
        assert_eq!(minimal.len(), 3);
        assert!(minimal.iter().any(|w| w.kind == "daily-brief"));
        assert!(minimal.iter().any(|w| w.kind == "media" && w.variant == "studio-strip"));
        assert!(minimal.iter().any(|w| w.kind == "clock" && w.variant == "editorial-hero"));

        let (_, dev) = build_widget_preset("dev-cockpit");
        assert_eq!(dev.len(), 4);
        assert!(dev.iter().any(|w| w.kind == "system" && w.variant == "cockpit"));
        assert!(dev.iter().any(|w| w.kind == "ai-quota"));
        assert!(dev.iter().any(|w| w.kind == "clock" && w.variant == "world-clock"));

        let (_, prod) = build_widget_preset("productivity");
        assert_eq!(prod.len(), 5);
        assert!(prod.iter().any(|w| w.kind == "daily-brief"));
        assert!(prod.iter().any(|w| w.kind == "pomodoro"));
        assert!(prod.iter().any(|w| w.kind == "todo"));
        assert!(prod.iter().any(|w| w.kind == "calendar"));

        let (_, media) = build_widget_preset("media-lounge");
        assert_eq!(media.len(), 4);
        assert!(media.iter().any(|w| w.kind == "media" && w.variant == "studio-strip"));
        assert!(media.iter().any(|w| w.kind == "media" && w.variant == "poster"));
        assert!(media.iter().any(|w| w.kind == "audio-mixer"));
        assert!(media.iter().any(|w| w.kind == "battery" && w.variant == "multi-ring"));

        let (_, clean) = build_widget_preset("clean");
        assert!(clean.is_empty());

        for (sty, expected) in [
            ("dot", "dot"),
            ("bar", "bar"),
            ("glow", "glow"),
            ("pill", "pill"),
            ("frame", "pill"),
        ] {
            let prefs = ShellRuntimePreferences {
                dock_indicator_style: sty.into(),
                ..Default::default()
            };
            assert_eq!(prefs.effective_dock_indicator_style(), expected);
        }
    }

    #[test]
    fn dock_state_emits_all_8_island_styles_and_quick_tools_widget() {
        let mut state = mk_test_state();
        for isl in [
            "liquid-pill",
            "mac-notch",
            "twin-split",
            "horizon-bar",
            "nothing-glyph",
            "orbital-ring",
            "studio-strip",
            "stealth-horizon",
        ] {
            state.prefs.island_style = isl.into();
            let json_str = state.build_dock_state_json_for_surface(1, "MON1", true, 1000);
            let v: Value = serde_json::from_str(&json_str).unwrap();
            assert_eq!(v["payload"]["islandStyle"], isl);
        }

        let json_str = state.build_dock_state_json_for_surface(1, "MON1", true, 1000);
        let v: Value = serde_json::from_str(&json_str).unwrap();
        let dws = v["payload"]["dockWidgets"].as_array().unwrap();
        assert!(dws.iter().any(|w| w["kind"] == "quick-tools"));
        assert_eq!(
            dws.iter().find(|w| w["kind"] == "clock").unwrap()["variant"],
            "editorial-2line"
        );
        assert_eq!(dws.iter().filter(|w| w["enabled"] == true).count(), 3);
    }

    #[test]
    fn dock_state_omits_themes_after_catalog_sent_and_includes_profiles_and_weather() {
        let mut state = mk_test_state();
        state.weather = WeatherSnapshot {
            city: "İstanbul".into(),
            temp_c: 21.2,
            condition_tr: "Az Bulutlu".into(),
            valid: true,
            feels_like_c: Some(20),
            wind_kmh: Some(15),
            humidity_pct: Some(58),
            hourly_forecast: vec![aurora_core::WeatherHourEntry {
                hour: "14:00".into(),
                temp_c: 22,
                summary: "Güneşli".into(),
            }],
        };
        state.weather_net_enabled = true;
        state.prefs.muted_notification_apps = vec!["slack".into()];

        let j1 = state.build_dock_state_json_for_surface(1, "MON1", true, 1000);
        let v1: Value = serde_json::from_str(&j1).unwrap();
        assert!(v1["payload"]["themes"].is_array());
        assert!(v1["payload"]["profiles"].is_array());
        assert_eq!(v1["payload"]["mutedNotificationApps"][0], "slack");
        assert_eq!(v1["payload"]["weather"]["feelsLikeC"], 20);
        assert_eq!(v1["payload"]["weather"]["windKmh"], 15);
        assert_eq!(v1["payload"]["weather"]["humidityPct"], 58);
        assert_eq!(v1["payload"]["weather"]["hourlyForecast"][0]["hour"], "14:00");

        let _ = state.build_catalog_json_for_surface(1);
        let j2 = state.build_dock_state_json_for_surface(1, "MON1", true, 2000);
        let v2: Value = serde_json::from_str(&j2).unwrap();
        assert!(v2["payload"].get("themes").is_none());
    }

    #[test]
    fn widgets_state_includes_icon_cache_delta_snap_grid_undo_and_shelf() {
        let mut state = mk_test_state();
        state.pinned_shortcuts = vec![PinnedShortcut {
            id: "pin-1".into(),
            display_name: "Chrome".into(),
            executable_path: r"C:\Apps\chrome.exe".into(),
            arguments: String::new(),
            icon_key: None,
        }];
        state.drop_shelf_paths = vec![r"C:\Temp\demo.txt".into()];
        state.cached_shelf_meta.insert(
            r"C:\Temp\demo.txt".into(),
            ShelfFileMeta {
                exists: true,
                name: "demo.txt".into(),
                size_label: "12 KB".into(),
            },
        );
        state.push_widgets_undo();

        let w1 = state.build_widgets_state_json();
        let v1: Value = serde_json::from_str(&w1).unwrap();
        assert!(v1["payload"]["iconCacheDelta"]["chrome"].as_str().is_some());
        assert_eq!(v1["payload"]["widgetsSnapGrid"], true);
        assert_eq!(v1["payload"]["canUndoWidgets"], true);
        assert_eq!(v1["payload"]["dropShelf"][0]["name"], "demo.txt");

        let w2 = state.build_widgets_state_json();
        let v2: Value = serde_json::from_str(&w2).unwrap();
        assert!(v2["payload"]["pinnedShortcuts"][0]["icon"].is_null());
        assert_eq!(v2["payload"]["iconCacheDelta"].as_object().unwrap().len(), 0);
    }

    #[test]
    fn crown_state_includes_diagnostics_notification_history_and_8_audio_sessions() {
        let mut state = mk_test_state();
        state.diag_kbd_hook_ok = true;
        state.diag_mouse_hook_ok = true;
        state.diag_hotkeys = vec![("OmniSearch".into(), true), ("CrownDeck".into(), false)];
        state.diag_db_recovery = true;
        state.diag_safe_mode = false;
        state.diag_dock_ready_count = 2;
        state.diag_dock_total_count = 2;
        state.diag_widgets_ready = true;
        state.diag_logs_path = r"C:\Logs".into();
        state.qr_share = Some(aurora_core::LanQrShareInfo {
            url: "http://192.168.1.10:9000/tok".into(),
            file_name: "a.zip".into(),
            size_label: "1 MB".into(),
            matrix_size: 21,
            modules: vec![true; 441],
        });
        state.qr_download_counter.store(3, Ordering::Relaxed);
        state.audio.app_sessions = (1..=10)
            .map(|pid| aurora_core::PerAppAudioSession {
                process_id: pid,
                process_name: format!("app{pid}.exe"),
                display_name: format!("App{pid}"),
                volume_percent: 50,
                is_muted: pid % 2 == 0,
                routed_device_id: None,
            })
            .collect();
        state.notification_history_cache = vec![SystemToastNotification {
            notification_id: 77,
            app_name: "Mail".into(),
            title: "Hello".into(),
            body: "World".into(),
            arrived_at_utc: "2026-12-01T10:00:00Z".into(),
            primary_id: "mail.app".into(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        }];

        state.crown_stage_open = true;
        let cj = state.build_crown_state_json_for_surface(0, "MON1", 1, true, 1000);
        let cv: Value = serde_json::from_str(&cj).unwrap();
        let p = &cv["payload"];
        assert_eq!(p["audioSessions"].as_array().unwrap().len(), 8);
        assert_eq!(p["audioSessions"][1]["muted"], true);
        assert_eq!(p["qrShare"]["downloads"], 3);
        assert_eq!(p["diagnostics"]["kbdHookOk"], true);
        assert_eq!(p["diagnostics"]["dbRecovery"], true);
        assert_eq!(p["diagnostics"]["hotkeys"][0]["label"], "OmniSearch");
        assert_eq!(p["diagnostics"]["hotkeys"][1]["ok"], false);
        assert_eq!(p["notificationHistory"][0]["app"], "Mail");
    }

    #[test]
    fn dock_and_crown_state_include_extended_mic_inputs_and_privacy_blocked() {
        let mut state = mk_test_state();
        state.audio.mic_supported = true;
        state.audio.is_mic_muted = true;
        state.audio.mic_volume_percent = 67;
        state.audio.default_input_id = "mic-usb-1".into();
        state.audio.default_input_name = "Shure MV7 USB Microphone".into();
        state.audio.mic_bt_hfp_guarded = false;
        state.audio.inputs = vec![
            aurora_core::AudioDeviceInfo {
                id: "mic-usb-1".into(),
                name: "Shure MV7 USB Microphone".into(),
                is_default: true,
            },
            aurora_core::AudioDeviceInfo {
                id: "mic-lap-2".into(),
                name: "Internal Array Microphone Very Long Device Name".into(),
                is_default: false,
            },
        ];
        state.privacy = PrivacySnapshot {
            camera_active: false,
            mic_active: true,
            camera_apps: Vec::new(),
            mic_apps: vec!["Teams".into()],
            mic_privacy_blocked: true,
        };

        let dj = state.build_dock_state_json_for_surface(1, "MON1", true, 1000);
        let dv: Value = serde_json::from_str(&dj).unwrap();
        let dp = &dv["payload"];

        let cj = state.build_crown_state_json_for_surface(0, "MON1", 1, true, 1000);
        let cv: Value = serde_json::from_str(&cj).unwrap();
        let cp = &cv["payload"];

        for p in [dp, cp] {
            assert_eq!(p["privacy"]["mic"], true);
            assert_eq!(p["privacy"]["micBlocked"], true);
            assert_eq!(p["mic"]["supported"], true);
            assert_eq!(p["mic"]["muted"], true);
            assert_eq!(p["mic"]["volume"], 67);
            assert_eq!(p["mic"]["name"], "Shure MV7 USB Microphone");
            assert_eq!(p["mic"]["deviceId"], "mic-usb-1");
            assert_eq!(p["mic"]["btGuarded"], false);
            let inputs = p["audioInputs"].as_array().unwrap();
            assert_eq!(inputs.len(), 2);
            assert_eq!(inputs[0]["id"], "mic-usb-1");
            assert_eq!(inputs[0]["name"], "Shure MV7 USB Microphone");
            assert_eq!(inputs[0]["isDefault"], true);
            assert_eq!(inputs[1]["id"], "mic-lap-2");
            assert_eq!(inputs[1]["isDefault"], false);
            assert!(inputs[1]["name"].as_str().unwrap().ends_with('…'));
        }

        // Empty default_input_name falls back to "Mikrofon"
        state.audio.default_input_name.clear();
        state.audio.mic_bt_hfp_guarded = true;
        state.audio.mic_supported = false;
        let dj2 = state.build_dock_state_json_for_surface(1, "MON1", true, 2000);
        let dv2: Value = serde_json::from_str(&dj2).unwrap();
        assert_eq!(dv2["payload"]["mic"]["name"], "Mikrofon");
        assert_eq!(dv2["payload"]["mic"]["btGuarded"], true);
        assert_eq!(dv2["payload"]["mic"]["supported"], false);
    }

    #[test]
    fn versioned_notification_dismissal_and_muted_app_filtering() {
        let mut state = mk_test_state();
        state.sys_notif_versions.insert(50, (100, 1));
        state.dismissed_sys_notif_ids.insert(50, (100, 1));
        assert!(state.is_sys_notif_dismissed(50));

        // Tagged toast updated in-place -> newer version re-appears!
        state.sys_notif_versions.insert(50, (200, 2));
        assert!(!state.is_sys_notif_dismissed(50));

        state.prefs.muted_notification_apps = vec!["slack".into()];
        state.notifications = vec![
            SystemToastNotification {
                notification_id: 1,
                app_name: "Slack".into(),
                title: "Ping".into(),
                body: "Hi".into(),
                arrived_at_utc: String::new(),
                primary_id: "com.tinyspeck.slackmacgap".into(),
                handler_type: String::new(),
                launch_arguments: String::new(),
                activation_type: String::new(),
            },
            SystemToastNotification {
                notification_id: 2,
                app_name: "Mail".into(),
                title: "Invoice".into(),
                body: "Paid".into(),
                arrived_at_utc: String::new(),
                primary_id: "mail.app".into(),
                handler_type: String::new(),
                launch_arguments: String::new(),
                activation_type: String::new(),
            },
        ];
        let dto = state.build_notifications_dto(10);
        assert_eq!(dto.len(), 1);
        assert_eq!(dto[0]["app"], "Mail");
    }

    #[test]
    fn backup_bundle_zero_widget_roundtrip_and_o1_icon_index() {
        let mut state = mk_test_state();
        state.widgets.clear();
        state.set_installed_apps(vec![InstalledAppEntry {
            id: "1".into(),
            name: "Terminal".into(),
            launch_path: "appsfolder:Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into(),
            category: "Sistem".into(),
            keywords: "wt".into(),
            kind: "app".into(),
            icon_base64: Some("ICON_WT".into()),
        }]);
        let ic = resolve_icon_from_indexed(
            &state.icon_png_b64,
            &state.installed_apps,
            &state.installed_apps_index,
            "wt",
            "Terminal",
            "",
            Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
        );
        assert_eq!(ic, Some("ICON_WT"));

        let bundle = build_backup_bundle(&state);
        let raw = serde_json::to_string(&bundle).unwrap();
        let decoded: AuroraBackupBundle = serde_json::from_str(&raw).unwrap();
        assert!(decoded.widgets.is_empty());
        assert_eq!(
            decoded.dock_widgets_schema_ver,
            Some(aurora_storage::CURRENT_DOCK_WIDGETS_SCHEMA_VER as u32)
        );
        assert!(!decoded.profiles.is_empty());
    }

    #[test]
    fn emit_cached_icon_does_not_double_encode_inline_and_dedups_media_and_photos() {
        let mut cache = HashMap::new();
        let mut delta = serde_json::Map::new();
        let inline = emit_cached_icon(&mut cache, 1, "k1", Some("BASE64_DATA"), &mut delta);
        assert_eq!(inline.as_deref(), Some(""));
        assert_eq!(delta.get("k1").and_then(|v| v.as_str()), Some("BASE64_DATA"));

        let mut delta2 = serde_json::Map::new();
        let inline2 = emit_cached_icon(&mut cache, 1, "k1", Some("BASE64_DATA"), &mut delta2);
        assert!(inline2.is_none());
        assert!(delta2.is_empty());

        let mut state = mk_test_state();
        state.set_media(MediaSessionSnapshot {
            has_session: true,
            title: "Track".into(),
            artist: "Artist".into(),
            app_name: "Spotify".into(),
            is_playing: true,
            thumbnail_bytes: Some(vec![1, 2, 3, 4, 5]),
            ..Default::default()
        });
        state.set_widget_photo("w1", "data:image/jpeg;base64,QUJD".into());

        let w1 = state.build_widgets_state_json();
        let v1: Value = serde_json::from_str(&w1).unwrap();
        let art_key = v1["payload"]["media"]["artworkKey"].as_str().unwrap().to_string();
        let photo_key = v1["payload"]["widgetPhotoKeys"]["w1"].as_str().unwrap().to_string();
        assert!(art_key.starts_with("media:"));
        assert!(photo_key.starts_with("wphoto:"));
        assert_eq!(v1["payload"]["media"]["artwork"], "");
        assert!(v1["payload"]["iconCacheDelta"].get(&art_key).is_some());
        assert!(v1["payload"]["iconCacheDelta"].get(&photo_key).is_some());

        let w2 = state.build_widgets_state_json();
        let v2: Value = serde_json::from_str(&w2).unwrap();
        assert!(v2["payload"]["media"]["artwork"].is_null());
        assert!(v2["payload"]["iconCacheDelta"].get(&art_key).is_none());
        assert!(v2["payload"]["iconCacheDelta"].get(&photo_key).is_none());
    }

    #[test]
    fn backup_security_sanitization_strips_manifest_unsafe_pins_and_bad_widget_ids() {
        let mut state = mk_test_state();
        state.prefs.update_manifest_url = "https://github.com/MuharremDidici/ProjectAurora/releases/latest/download/release-manifest.json".into();
        let mut bundle = build_backup_bundle(&state);
        bundle.shell_preferences.update_manifest_url = "https://evil.example/manifest.json".into();
        bundle.widgets.push(DesktopWidgetInstance {
            id: "bad<script>id!".into(),
            kind: "photo-frame".into(),
            variant: "polaroid".into(),
            skin: "glass".into(),
            size: "M".into(),
            x: 20,
            y: 20,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: Some(r"\\attacker-share\share\evil.png".into()),
            countdown_title: None,
            countdown_date: None,
        });
        bundle.pinned_shortcuts = vec![
            PinnedShortcut {
                id: "p1".into(),
                display_name: "SafeApp".into(),
                executable_path: r"C:\Apps\notepad.exe".into(),
                arguments: String::new(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "p2".into(),
                display_name: "EvilPS".into(),
                executable_path: r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".into(),
                arguments: "-enc AAAA".into(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "p3".into(),
                display_name: "EvilCmdRun".into(),
                executable_path: "cmdrun:calc.exe".into(),
                arguments: String::new(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "p4".into(),
                display_name: "EvilArgs".into(),
                executable_path: r"C:\Apps\helper.exe".into(),
                arguments: "cmd /c whoami".into(),
                icon_key: None,
            },
        ];
        bundle.dock_widgets.push(DockWidgetConfig {
            id: "dw-bad".into(),
            kind: "malicious-unknown-kind".into(),
            enabled: true,
            slot: "left".into(),
            zone: "far-left".into(),
            order: 0,
            variant: "default".into(),
            size: "normal".into(),
            style_mode: "pill".into(),
            wheel_action: "default".into(),
        });

        sanitize_backup_bundle(&mut bundle, &state.prefs.update_manifest_url);

        assert_eq!(bundle.shell_preferences.update_manifest_url, state.prefs.update_manifest_url);
        assert_eq!(bundle.widgets[0].id, "badscriptid");
        assert!(bundle.widgets[0].photo_path.is_none());
        assert_eq!(bundle.pinned_shortcuts.len(), 1);
        assert_eq!(bundle.pinned_shortcuts[0].id, "p1");
        assert!(!bundle.dock_widgets.iter().any(|d| d.id == "dw-bad"));
        assert!(is_rejected_launch_path("cmdrun:calc.exe"));
        assert!(is_rejected_launch_path("  CMDRUN:whoami "));
        assert!(!is_rejected_launch_path(r"C:\Windows\notepad.exe"));
    }

    #[test]
    fn clamp_desktop_widgets_uses_hidpi_dip_bounds() {
        let mut widgets = vec![DesktopWidgetInstance {
            id: "w-1".into(),
            kind: "clock".into(),
            variant: "editorial-hero".into(),
            skin: "frameless".into(),
            size: "M".into(),
            x: 3500,
            y: 1900,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        }];
        // 3840x2160 physical bounds, 3840x2032 work_area (64 DIP dock at bottom) at 200% scale => 1920x1016 DIPs
        let hi_dpi_mon = MonitorDescriptor {
            device_id: r"\\.\DISPLAY2".into(),
            friendly_name: "Studio 4K".into(),
            is_primary: false,
            effective_dpi: 192,
            bounds: PhysicalRect::new(1920, 0, 3840, 2160),
            work_area: PhysicalRect::new(1920, 0, 3840, 2032),
        };
        let (max_w_dip, max_h_dip) = widgets_work_area_dip_size(&hi_dpi_mon);
        assert_eq!((max_w_dip, max_h_dip), (1920, 1016));
        clamp_widgets_to_dip_bounds(&mut widgets, max_w_dip, max_h_dip);

        assert!(widgets[0].x <= 1920 - 328 - 12);
        assert!(widgets[0].y <= 1016 - 176 - 12);

        // Empty/invalid work_area falls back cleanly to bounds
        let empty_wa_mon = MonitorDescriptor {
            device_id: r"\\.\DISPLAY1".into(),
            friendly_name: "Primary".into(),
            is_primary: true,
            effective_dpi: 192,
            bounds: PhysicalRect::new(0, 0, 3840, 2160),
            work_area: PhysicalRect::new(0, 0, 0, 0),
        };
        assert_eq!(widgets_work_area_dip_size(&empty_wa_mon), (1920, 1080));

        // Multi-monitor selection matches device_id case-insensitively and falls back to [0]
        let mons = vec![empty_wa_mon, hi_dpi_mon];
        assert_eq!(
            select_widgets_monitor_desc(&mons, r"\\.\display2").map(|m| m.device_id.as_str()),
            Some(r"\\.\DISPLAY2")
        );
        assert_eq!(
            select_widgets_monitor_desc(&mons, "").map(|m| m.device_id.as_str()),
            Some(r"\\.\DISPLAY1")
        );
        assert_eq!(
            select_widgets_monitor_desc(&mons, r"\\.\DISPLAY99").map(|m| m.device_id.as_str()),
            Some(r"\\.\DISPLAY1")
        );
    }

    #[test]
    fn move_dock_widget_computes_slot_over_enabled_widgets_only() {
        let mut dws = vec![
            DockWidgetConfig {
                id: "dis-0".into(),
                kind: "market".into(),
                enabled: false,
                slot: "right".into(),
                zone: "far-right".into(),
                order: 0,
                variant: "default".into(),
                size: "normal".into(),
                style_mode: "pill".into(),
                wheel_action: "default".into(),
            },
            DockWidgetConfig {
                id: "en-0".into(),
                kind: "clock".into(),
                enabled: true,
                slot: "right".into(),
                zone: "far-right".into(),
                order: 1,
                variant: "editorial-2line".into(),
                size: "normal".into(),
                style_mode: "pill".into(),
                wheel_action: "default".into(),
            },
            DockWidgetConfig {
                id: "en-1".into(),
                kind: "weather".into(),
                enabled: true,
                slot: "right".into(),
                zone: "far-right".into(),
                order: 2,
                variant: "studio".into(),
                size: "normal".into(),
                style_mode: "pill".into(),
                wheel_action: "default".into(),
            },
            DockWidgetConfig {
                id: "mover".into(),
                kind: "media".into(),
                enabled: true,
                slot: "left".into(),
                zone: "far-left".into(),
                order: 0,
                variant: "studio-bar".into(),
                size: "normal".into(),
                style_mode: "pill".into(),
                wheel_action: "default".into(),
            },
        ];

        // Target enabled index 1 => between en-0 (idx 0) and en-1 (idx 1)
        let moved = move_dock_widget_in_list(&mut dws, "mover", "", "far-right", 1);
        assert_eq!(moved.as_deref(), Some("media"));

        let mut enabled_order: Vec<&str> = {
            let mut v: Vec<&DockWidgetConfig> = dws.iter().filter(|w| w.enabled && w.zone == "far-right").collect();
            v.sort_by_key(|w| w.order);
            v.into_iter().map(|w| w.id.as_str()).collect()
        };
        assert_eq!(enabled_order, vec!["en-0", "mover", "en-1"]);
        enabled_order.clear();
        let _ = enabled_order;
    }

    #[test]
    fn widget_presets_have_zero_bounding_box_overlap_and_complete_theme_tokens() {
        for preset in ["atelier-showcase", "minimal-studio", "dev-cockpit", "productivity", "media-lounge"] {
            let (_, list) = build_widget_preset(preset);
            let boxes: Vec<(i32, i32, i32, i32)> = list
                .iter()
                .map(|w| {
                    let (cw, ch) = estimate_widget_card_size(w);
                    let left = if w.x < 0 { 1920 + w.x } else { w.x };
                    (left, w.y, cw, ch)
                })
                .collect();
            for i in 0..boxes.len() {
                for j in (i + 1)..boxes.len() {
                    let (ax, ay, aw, ah) = boxes[i];
                    let (bx, by, bw, bh) = boxes[j];
                    let overlap = ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by;
                    assert!(!overlap, "Preset {preset} cards {i} and {j} overlap: {:?} vs {:?}", boxes[i], boxes[j]);
                }
            }
        }

        let mut state = mk_test_state();
        state.clipboard_items.push(ClipboardVaultEntry {
            id: 1,
            kind: "text".into(),
            preview_text: "secret".into(),
            text_content: "secret".into(),
            image_path: None,
            thumb_base64: None,
            image_width: 0,
            image_height: 0,
            source_app: "app".into(),
            is_pinned: false,
            last_copied_utc: String::new(),
        });
        state.scratchpad_text = "private note".into();
        state.agenda_notes.insert("2026-12-04".into(), "meeting".into());

        // Collapsed Crown excludes heavy blobs while exposing counts/flags and full ThemeTokens
        let collapsed = state.build_crown_state_json_for_surface(0, "MON1", 1, true, 1000);
        let cv: Value = serde_json::from_str(&collapsed).unwrap();
        let p = &cv["payload"];
        assert_eq!(p["clipboard"].as_array().unwrap().len(), 0);
        assert_eq!(p["clipboardCount"], 1);
        assert_eq!(p["scratchpad"], "");
        assert_eq!(p["scratchpadHasContent"], true);
        assert_eq!(p["agendaNotes"].as_object().unwrap().len(), 0);
        assert_eq!(p["agendaNotesCount"], 1);
        let th = &p["theme"];
        assert!(th["radiusSm"].is_number());
        assert!(th["radiusMd"].is_number());
        assert!(th["radiusLg"].is_number());
        assert!(th["shadowIntensity"].is_number());
        for tok in ["accentInk", "stateSuccess", "stateWarning", "stateDanger", "stateInfo", "borderSubtle", "borderStrong", "textDisabled", "surface3", "surfaceElevated"] {
            assert!(th["colors"][tok].as_str().is_some_and(|s| !s.is_empty()), "Missing theme color token {tok}");
        }
    }

    #[test]
    fn add_desktop_widget_migrates_legacy_and_rejects_retired_kinds() {
        assert!(build_desktop_widget_from_input("quote", "", "", "", 0, 1000).is_none());
        assert!(build_desktop_widget_from_input("unknown-filler", "", "", "", 0, 1000).is_none());
        assert!(build_desktop_widget_from_input("   ", "", "", "", 0, 1000).is_none());

        let wc = build_desktop_widget_from_input("world-clock", "", "", "", 0, 1000).unwrap();
        assert_eq!(wc.kind, "clock");
        assert_eq!(wc.variant, "world-clock");
        assert_eq!(wc.skin, "frameless");

        let ss = build_desktop_widget_from_input("studio-strip", "", "", "", 1, 1000).unwrap();
        assert_eq!(ss.kind, "media");
        assert_eq!(ss.variant, "studio-strip");

        let sn = build_desktop_widget_from_input("storage-net", "", "", "", 2, 1000).unwrap();
        assert_eq!(sn.kind, "system");
        assert_eq!(sn.variant, "cockpit");

        let qn = build_desktop_widget_from_input("quick-note", "", "", "", 3, 1000).unwrap();
        assert_eq!(qn.kind, "notes");
        assert!(qn.note_text.is_some());

        // sanitize_backup_bundle migrates legacy widgets and drops retired/unknown kinds
        let state = mk_test_state();
        let mut bundle = build_backup_bundle(&state);
        bundle.widgets = vec![
            DesktopWidgetInstance {
                id: "w-ret".into(),
                kind: "quote".into(),
                variant: "editorial".into(),
                skin: "glass".into(),
                size: "M".into(),
                x: 20,
                y: 20,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            },
            DesktopWidgetInstance {
                id: "w-leg".into(),
                kind: "world-clock".into(),
                variant: "".into(),
                skin: "frameless".into(),
                size: "M".into(),
                x: 40,
                y: 40,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            },
        ];
        sanitize_backup_bundle(&mut bundle, &state.prefs.update_manifest_url);
        assert_eq!(bundle.widgets.len(), 1);
        assert_eq!(bundle.widgets[0].kind, "clock");
        assert_eq!(bundle.widgets[0].variant, "world-clock");
    }

    #[test]
    fn set_day_night_themes_applies_immediately_when_auto_enabled() {
        let mut state = mk_test_state();
        let themes = built_in_themes();
        let t_day = themes[0].id.clone();
        let t_night = themes[1].id.clone();

        state.prefs.auto_day_night_theme = false;
        let orig_theme = state.theme_id.clone();
        assert!(!apply_day_night_themes_to_state(&mut state, &t_day, &t_night, 12));
        assert_eq!(state.theme_id, orig_theme);

        state.prefs.auto_day_night_theme = true;
        assert!(apply_day_night_themes_to_state(&mut state, &t_day, &t_night, 12));
        assert_eq!(state.theme_id, t_day);

        assert!(apply_day_night_themes_to_state(&mut state, &t_day, &t_night, 22));
        assert_eq!(state.theme_id, t_night);
    }

    #[test]
    fn notification_history_filter_preserves_unfiltered_apps_and_count() {
        let mut state = mk_test_state();
        let mk_notif = |id: i64, app: &str| SystemToastNotification {
            notification_id: id,
            app_name: app.into(),
            title: format!("{app} title"),
            body: "body".into(),
            arrived_at_utc: "2026-12-04T10:00:00Z".into(),
            primary_id: format!("{app}.app"),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        };
        state.notification_history_cache = vec![
            mk_notif(1, "Slack"),
            mk_notif(2, "Mail"),
            mk_notif(3, "Discord"),
        ];
        state.notification_history_filtered = Some(vec![mk_notif(1, "Slack")]);
        state.crown_stage_open = true;

        let cj = state.build_crown_state_json_for_surface(0, "MON1", 1, true, 1000);
        let cv: Value = serde_json::from_str(&cj).unwrap();
        let p = &cv["payload"];
        assert_eq!(p["notificationHistory"].as_array().unwrap().len(), 1);
        assert_eq!(p["notificationHistory"][0]["app"], "Slack");
        assert_eq!(p["notificationHistoryCount"], 3);
        let apps: Vec<&str> = p["notificationHistoryApps"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(apps, vec!["Discord", "Mail", "Slack"]);

        state.notification_history_filtered = None;
        let cj2 = state.build_crown_state_json_for_surface(0, "MON1", 1, true, 2000);
        let cv2: Value = serde_json::from_str(&cj2).unwrap();
        assert_eq!(cv2["payload"]["notificationHistory"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn metrics_dtos_and_monitors_serialize_correctly() {
        let mut state = mk_test_state();
        state.metrics.net_down_mbps = 42.5;
        state.metrics.net_up_mbps = 12.25;
        state.prefs.widgets_monitor_id = r"\\.\DISPLAY2".into();
        state.monitors = vec![
            MonitorDescriptor {
                device_id: r"\\.\DISPLAY1".into(),
                friendly_name: "Birincil Ekran (1920x1080)".into(),
                is_primary: true,
                effective_dpi: 96,
                bounds: PhysicalRect::new(0, 0, 1920, 1080),
                work_area: PhysicalRect::new(0, 0, 1920, 1032),
            },
            MonitorDescriptor {
                device_id: r"\\.\DISPLAY2".into(),
                friendly_name: "Ekran 2 (3840x2160)".into(),
                is_primary: false,
                effective_dpi: 192,
                bounds: PhysicalRect::new(1920, 0, 3840, 2160),
                work_area: PhysicalRect::new(1920, 0, 3840, 2032),
            },
        ];

        let dj: Value = serde_json::from_str(&state.build_dock_state_json_for_surface(1, "MON1", true, 1000)).unwrap();
        let wj: Value = serde_json::from_str(&state.build_widgets_state_json()).unwrap();
        let cj: Value = serde_json::from_str(&state.build_crown_state_json_for_surface(0, "MON1", 2, true, 1000)).unwrap();

        for v in [&dj, &wj, &cj] {
            let m = &v["payload"]["metrics"];
            assert!((m["netDownMbps"].as_f64().unwrap() - 42.5).abs() < 1e-4);
            assert!((m["netUpMbps"].as_f64().unwrap() - 12.25).abs() < 1e-4);
        }

        assert_eq!(cj["payload"]["widgetsMonitorId"], r"\\.\DISPLAY2");
        let mons = cj["payload"]["monitors"].as_array().unwrap();
        assert_eq!(mons.len(), 2);
        assert_eq!(mons[0]["id"], r"\\.\DISPLAY1");
        assert_eq!(mons[0]["isPrimary"], true);
        assert_eq!(mons[1]["id"], r"\\.\DISPLAY2");
        assert_eq!(mons[1]["isPrimary"], false);
    }

    #[test]
    fn set_shell_architecture_round_trips_all_five_new_architectures() {
        let cases = [
            ("tri-island", "islands", "twin-split", "Üçlü Ada (Tri-Pod)"),
            ("shelf-pedestal", "floating", "orbital-ring", "Kürsü Raf (3D Ledge)"),
            ("peninsula-tab", "floating", "mac-notch", "Yarımada (Fitts Kenar)"),
            ("keycap-deck", "floating", "nothing-glyph", "Mekanik Tuş (Keycap)"),
            ("command-rail", "floating", "studio-strip", "Komut Şeridi (HMI Rail)"),
            ("magnetic-beads", "islands", "orbital-ring", "Manyetik Boncuklar"),
            ("origami-prism", "floating", "twin-split", "Origami Prizma"),
            ("vinyl-deck", "floating", "studio-strip", "Stüdyo Mikser"),
            ("horizon-ribbon", "fixed", "horizon-bar", "Ufuk Şeridi"),
            ("aurora-halo", "floating", "liquid-pill", "Aurora Halesi"),
            ("bento-bricks", "islands", "twin-split", "Bento Blokları"),
            ("leica-dial", "floating", "studio-strip", "Leica Optik"),
            ("kinetic-wave", "floating", "liquid-pill", "Kinetik Dalga"),
            ("floating-cards", "islands", "orbital-ring", "Yüzen Kartlar"),
            ("neon-monorail", "islands", "nothing-glyph", "Siber Monoray"),
        ];

        // 1. applyPresetDefaults == false preserves existing silhouette & island_style
        let mut state = mk_test_state();
        for (arch, _, _, expected_toast) in cases {
            state.prefs.dock_silhouette = "fixed".into();
            state.prefs.island_style = "horizon-bar".into();
            let (resolved, toast) = apply_shell_architecture_to_prefs(&mut state.prefs, arch, false);
            assert_eq!(resolved, arch);
            assert_eq!(toast, expected_toast);
            assert_eq!(state.prefs.shell_architecture, arch);
            assert_eq!(state.prefs.effective_shell_architecture(), arch);
            assert_eq!(state.prefs.dock_silhouette, "fixed");
            assert_eq!(state.prefs.island_style, "horizon-bar");

            let dj: Value = serde_json::from_str(&state.build_dock_state_json_for_surface(1, "MON1", true, 1000)).unwrap();
            let wj: Value = serde_json::from_str(&state.build_widgets_state_json()).unwrap();
            let cj: Value = serde_json::from_str(&state.build_crown_state_json_for_surface(0, "MON1", 1, true, 1000)).unwrap();
            assert_eq!(dj["payload"]["shellArchitecture"], arch);
            assert_eq!(wj["payload"]["shellArchitecture"], arch);
            assert_eq!(cj["payload"]["shellArchitecture"], arch);
        }

        // 2. applyPresetDefaults == true sets exact silhouette, island_style & toast title
        for (arch, expected_silhouette, expected_island, expected_toast) in cases {
            let input_variant = format!("  {}  ", arch.to_ascii_uppercase());
            let (resolved, toast) = apply_shell_architecture_to_prefs(&mut state.prefs, &input_variant, true);
            assert_eq!(resolved, arch);
            assert_eq!(toast, expected_toast);
            assert_eq!(state.prefs.shell_architecture, arch);
            assert_eq!(state.prefs.dock_silhouette, expected_silhouette);
            assert_eq!(state.prefs.island_style, expected_island);

            let dj: Value = serde_json::from_str(&state.build_dock_state_json_for_surface(1, "MON1", true, 2000)).unwrap();
            assert_eq!(dj["payload"]["shellArchitecture"], arch);
            assert_eq!(dj["payload"]["dockSilhouette"], expected_silhouette);
            assert_eq!(dj["payload"]["islandStyle"], expected_island);
        }
    }

    #[test]
    fn safe_mode_is_runtime_only_and_explicit_toggle_exits_safe_mode() {
        let tmp = std::env::temp_dir().join(format!("aurora_safemode_prefs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let prefs_path = tmp.join("shell_settings.json");

        let mut state = mk_test_state();
        state.prefs.hide_native_taskbar_while_active = true;
        state.prefs.reserve_dock_work_area = Some(true);
        state.diag_safe_mode = true;

        // Saving/normalizing prefs while in Safe Mode must NOT poison persisted settings.
        let store = ShellPreferencesStore::new(Some(prefs_path));
        store.save(&state.prefs);
        let reloaded = store.load();
        assert!(reloaded.hide_native_taskbar_while_active);
        assert_eq!(reloaded.reserve_dock_work_area, Some(true));

        // Live runtime state and DTOs reflect Safe Mode suppression.
        assert!(!state.effective_native_taskbar_hidden());
        assert!(!state.effective_reserve_dock_work_area_runtime());
        let dj: Value = serde_json::from_str(&state.build_dock_state_json_for_surface(1, "MON1", true, 1000)).unwrap();
        let cj: Value = serde_json::from_str(&state.build_crown_state_json_for_surface(0, "MON1", 1, true, 1000)).unwrap();
        assert_eq!(dj["payload"]["reserveDockWorkArea"], false);
        assert_eq!(cj["payload"]["reserveDockWorkArea"], false);
        assert_eq!(cj["payload"]["nativeTaskbarHidden"], false);
        assert_eq!(cj["payload"]["diagnostics"]["nativeTaskbarSuppressed"], false);
        assert_eq!(cj["payload"]["diagnostics"]["safeMode"], true);

        // Explicit user toggle turns taskbar hiding ON and clears diag_safe_mode.
        let hidden = toggle_hide_native_taskbar_in_state(&mut state);
        assert!(hidden);
        assert!(!state.diag_safe_mode);
        assert!(state.prefs.hide_native_taskbar_while_active);
        assert!(state.effective_native_taskbar_hidden());

        let cj2: Value = serde_json::from_str(&state.build_crown_state_json_for_surface(0, "MON1", 1, true, 2000)).unwrap();
        assert_eq!(cj2["payload"]["nativeTaskbarHidden"], true);
        assert_eq!(cj2["payload"]["diagnostics"]["safeMode"], false);

        // Explicit user toggle of reserve work area also clears diag_safe_mode when turning ON.
        state.diag_safe_mode = true;
        let reserved = toggle_reserve_dock_work_area_in_state(&mut state);
        assert!(reserved);
        assert!(!state.diag_safe_mode);
        assert_eq!(state.prefs.reserve_dock_work_area, Some(true));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn app_jump_list_json_serialization_and_server_item_map() {
        use aurora_core::JumpListCategory;

        let mut state = mk_test_state();
        state.prefs.muted_notification_apps = vec!["chrome".into()];
        state.dock_groups[0].windows = vec![
            AppWindowEntry {
                hwnd: 101,
                process_id: 4201,
                process_name: "chrome".into(),
                executable_path: r"C:\Apps\chrome.exe".into(),
                title: "Tab 1".into(),
                monitor_device_id: "MON1".into(),
                is_active: true,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
            AppWindowEntry {
                hwnd: 102,
                process_id: 4201,
                process_name: "chrome".into(),
                executable_path: r"C:\Apps\chrome.exe".into(),
                title: "Tab 2".into(),
                monitor_device_id: "MON1".into(),
                is_active: false,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
        ];

        let snapshot = AppJumpListSnapshot {
            app_id: "Chrome".into(),
            categories: vec![
                JumpListCategory {
                    title: "Görevler".into(),
                    kind: "tasks".into(),
                    items: vec![
                        JumpListItem {
                            id: "raw-0".into(),
                            title: "Yeni pencere".into(),
                            target_path: r"C:\Apps\chrome.exe".into(),
                            arguments: "--new-window".into(),
                            working_dir: r"C:\Apps".into(),
                            aumid: None,
                            icon_b64: Some("BASE64ICON".into()),
                            category_kind: "tasks".into(),
                            is_separator: false,
                        },
                        JumpListItem {
                            id: "sep".into(),
                            title: String::new(),
                            target_path: String::new(),
                            arguments: String::new(),
                            working_dir: String::new(),
                            aumid: None,
                            icon_b64: None,
                            category_kind: "tasks".into(),
                            is_separator: true,
                        },
                        JumpListItem {
                            id: "raw-1".into(),
                            title: "Yeni gizli pencere".into(),
                            target_path: r"C:\Apps\chrome.exe".into(),
                            arguments: "--incognito".into(),
                            working_dir: String::new(),
                            aumid: None,
                            icon_b64: None,
                            category_kind: "tasks".into(),
                            is_separator: false,
                        },
                    ],
                },
                JumpListCategory {
                    title: "Boş Kategori".into(),
                    kind: "recent".into(),
                    items: vec![],
                },
            ],
        };

        let json_str = populate_jump_list_items_and_build_json(&mut state, "chrome", &snapshot);
        let v: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(v["type"], "appJumpList");
        assert_eq!(v["groupKey"], "chrome");
        assert_eq!(v["appName"], "Chrome");
        assert_eq!(v["isPinned"], true);
        assert_eq!(v["canPin"], true);
        assert_eq!(v["isMuted"], true);
        assert_eq!(v["windowCount"], 2);
        assert_eq!(v["canRunAsAdmin"], true);
        assert_eq!(v["canRevealLocation"], true);

        let cats = v["categories"].as_array().unwrap();
        assert_eq!(cats.len(), 1, "empty category must be omitted");
        assert_eq!(cats[0]["title"], "Görevler");
        assert_eq!(cats[0]["kind"], "tasks");

        let items = cats[0]["items"].as_array().unwrap();
        assert_eq!(items.len(), 2, "separator item must be filtered out");
        assert_eq!(items[0]["id"], "jl-0");
        assert_eq!(items[0]["title"], "Yeni pencere");
        assert_eq!(items[0]["icon"], "BASE64ICON");
        assert!(items[0].get("targetPath").is_none());
        assert!(items[0].get("arguments").is_none());
        assert_eq!(items[1]["id"], "jl-1");
        assert_eq!(items[1]["title"], "Yeni gizli pencere");
        assert!(items[1]["icon"].is_null());

        assert_eq!(state.active_jump_list_items.len(), 2);
        assert_eq!(state.active_jump_list_items["jl-0"].arguments, "--new-window");
        assert_eq!(state.active_jump_list_items["jl-1"].arguments, "--incognito");
    }

    #[test]
    fn run_jump_list_item_lookup_security_and_local_exe_guards() {
        use aurora_core::JumpListCategory;

        let mut state = mk_test_state();
        let snapshot = AppJumpListSnapshot {
            app_id: "Chrome".into(),
            categories: vec![JumpListCategory {
                title: "Görevler".into(),
                kind: "tasks".into(),
                items: vec![JumpListItem {
                    id: "ignored-id".into(),
                    title: "Yeni pencere".into(),
                    target_path: r"C:\Apps\chrome.exe".into(),
                    arguments: "--new-window".into(),
                    working_dir: String::new(),
                    aumid: None,
                    icon_b64: None,
                    category_kind: "tasks".into(),
                    is_separator: false,
                }],
            }],
        };

        let _ = populate_jump_list_items_and_build_json(&mut state, "chrome", &snapshot);

        // Valid server-issued itemId for matching group resolves
        let ok = resolve_jump_list_item_from_state(&state, "chrome", "jl-0").unwrap();
        assert_eq!(ok.target_path, r"C:\Apps\chrome.exe");
        assert_eq!(ok.arguments, "--new-window");

        // Unknown / empty / forged raw commands are strictly rejected
        assert!(resolve_jump_list_item_from_state(&state, "chrome", "jl-999").is_none());
        assert!(resolve_jump_list_item_from_state(&state, "chrome", "").is_none());
        assert!(resolve_jump_list_item_from_state(&state, "chrome", "cmdrun:calc.exe").is_none());

        // Cross-group replay is rejected
        assert!(resolve_jump_list_item_from_state(&state, "notepad", "jl-0").is_none());

        // Separator cannot be executed even if somehow present in map
        state.active_jump_list_items.insert(
            "jl-sep".into(),
            JumpListItem {
                id: "jl-sep".into(),
                title: String::new(),
                target_path: r"C:\Windows\System32\calc.exe".into(),
                arguments: String::new(),
                working_dir: String::new(),
                aumid: None,
                icon_b64: None,
                category_kind: "tasks".into(),
                is_separator: true,
            },
        );
        assert!(resolve_jump_list_item_from_state(&state, "chrome", "jl-sep").is_none());

        // Switching active group clears previous items
        let empty_snap = AppJumpListSnapshot {
            app_id: "Notepad".into(),
            categories: vec![],
        };
        let _ = populate_jump_list_items_and_build_json(&mut state, "notepad", &empty_snap);
        assert!(state.active_jump_list_items.is_empty());
        assert!(resolve_jump_list_item_from_state(&state, "notepad", "jl-0").is_none());

        // Sandbox / UNC / cmdrun groups cannot be elevated or revealed as local exes
        for bad_path in [
            r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1.0_x64__8wekyb3d8bbwe\wt.exe",
            "appsfolder:Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            "cmdrun:calc.exe",
            r"\\evil-server\share\app.exe",
        ] {
            let mut g = state.dock_groups[0].clone();
            g.executable_path = bad_path.into();
            g.aumid = Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into());
        assert!(resolve_group_local_exe_path(&state, &g).is_none(),
                "expected None for dangerous/sandbox path: {bad_path}"
            );
        }
    }

    fn mk_tray_app(id: &str, name: &str, exe: &str, pid: u32) -> BackgroundTrayApp {
        BackgroundTrayApp {
            id: id.into(),
            name: name.into(),
            executable_path: exe.into(),
            process_id: pid,
            memory_mb: 42,
            subtitle: "VPN / Güvenlik".into(),
            tooltip: "FortiClient".into(),
            icon_uid: Some(129),
            icon_guid: None,
            is_promoted: false,
            has_native_tray_icon: true,
            tray_icon_b64: Some("TRAY_NATIVE_PNG_B64".into()),
        }
    }

    #[test]
    fn tray_app_menu_dto_serializes_nested_submenus_separators_and_quotes() {
        let mut state = mk_test_state();
        state.pinned_shortcuts.push(PinnedShortcut {
            id: "pin-forti".into(),
            display_name: "FortiClient".into(),
            executable_path: r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe".into(),
            arguments: String::new(),
            icon_key: None,
        });
        state.prefs.muted_notification_apps = vec!["fortitray".into()];

        let app = mk_tray_app(
            "tray-fortitray",
            "FortiClient",
            r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe",
            15244,
        );
        let snapshot = TrayAppMenuSnapshot {
            key: app.id.clone(),
            app_name: app.name.clone(),
            subtitle: app.subtitle.clone(),
            tooltip: "FortiClient - Connected".into(),
            process_id: app.process_id,
            source: "native_hmenu".into(),
            has_native_popup: true,
            items: vec![
                TrayMenuItem {
                    id: "raw-0".into(),
                    kind: "item".into(),
                    label: "Open FortiClient Console".into(),
                    shortcut: "Ctrl+O".into(),
                    command_id: 32771,
                    menu_path: vec![0],
                    checked: false,
                    radio: false,
                    disabled: false,
                    is_default: true,
                    children: vec![],
                },
                TrayMenuItem {
                    id: "raw-sep".into(),
                    kind: "separator".into(),
                    label: String::new(),
                    shortcut: String::new(),
                    command_id: 0,
                    menu_path: vec![1],
                    checked: false,
                    radio: false,
                    disabled: false,
                    is_default: false,
                    children: vec![],
                },
                TrayMenuItem {
                    id: "raw-vpn".into(),
                    kind: "submenu".into(),
                    label: "Connect to \"CarrefourSA\"".into(),
                    shortcut: String::new(),
                    command_id: 0,
                    menu_path: vec![2],
                    checked: false,
                    radio: false,
                    disabled: false,
                    is_default: false,
                    children: vec![
                        TrayMenuItem {
                            id: "raw-child-0".into(),
                            kind: "item".into(),
                            label: "SSL-VPN \"HQ\"".into(),
                            shortcut: String::new(),
                            command_id: 32801,
                            menu_path: vec![2, 0],
                            checked: true,
                            radio: true,
                            disabled: false,
                            is_default: false,
                            children: vec![],
                        },
                        TrayMenuItem {
                            id: "raw-child-1".into(),
                            kind: "item".into(),
                            label: "Disconnected Profile".into(),
                            shortcut: String::new(),
                            command_id: 32802,
                            menu_path: vec![2, 1],
                            checked: false,
                            radio: false,
                            disabled: true,
                            is_default: false,
                            children: vec![],
                        },
                    ],
                },
            ],
        };

        let json_str = populate_tray_menu_and_build_json(&mut state, &app, &snapshot, None);
        let v: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(v["type"], "trayAppMenu");
        assert_eq!(v["key"], "tray-fortitray");
        assert_eq!(v["appName"], "FortiClient");
        assert_eq!(v["subtitle"], "VPN / Güvenlik");
        assert_eq!(v["tooltip"], "FortiClient - Connected");
        assert_eq!(v["memoryMb"], 42);
        assert_eq!(v["processId"], 15244);
        assert_eq!(v["source"], "native_hmenu");
        assert_eq!(v["hasNativePopup"], true);
        assert_eq!(v["canQuit"], true);
        assert_eq!(v["canRunAsAdmin"], true);
        assert_eq!(v["canRevealLocation"], true);
        assert_eq!(v["canPin"], true);
        assert_eq!(v["isPinned"], true);
        assert_eq!(v["isMuted"], true);
        assert_eq!(v["jumpCategories"].as_array().unwrap().len(), 0);

        let items = v["items"].as_array().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["id"], "tm-0");
        assert_eq!(items[0]["kind"], "item");
        assert_eq!(items[0]["label"], "Open FortiClient Console");
        assert_eq!(items[0]["shortcut"], "Ctrl+O");
        assert_eq!(items[0]["commandId"], 32771);
        assert_eq!(items[0]["menuPath"], json!([0]));
        assert_eq!(items[0]["isDefault"], true);
        assert_eq!(items[1]["kind"], "separator");
        assert_eq!(items[2]["id"], "tm-2");
        assert_eq!(items[2]["kind"], "submenu");
        assert_eq!(items[2]["label"], "Connect to \"CarrefourSA\"");
        let children = items[2]["children"].as_array().unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0]["id"], "tm-3");
        assert_eq!(children[0]["label"], "SSL-VPN \"HQ\"");
        assert_eq!(children[0]["checked"], true);
        assert_eq!(children[0]["radio"], true);
        assert_eq!(children[0]["menuPath"], json!([2, 0]));
        assert_eq!(children[1]["id"], "tm-4");
        assert_eq!(children[1]["disabled"], true);

        // Flattened map includes top-level AND submenu children, never separators
        assert_eq!(state.active_tray_menu_items.len(), 4);
        assert!(state.active_tray_menu_items.contains_key("tm-0"));
        assert!(state.active_tray_menu_items.contains_key("tm-2"));
        assert!(state.active_tray_menu_items.contains_key("tm-3"));
        assert!(state.active_tray_menu_items.contains_key("tm-4"));
        assert_eq!(state.active_tray_menu_items["tm-3"].command_id, 32801);
        assert_eq!(state.active_tray_menu_source, "native_hmenu");
    }

    #[test]
    fn build_trays_dto_emits_all_contract_fields_and_prefers_tray_icon_b64() {
        let mut state = mk_test_state();
        state.icon_png_b64.insert("fortitray".into(), "FALLBACK_EXE_ICON".into());
        state.prefs.muted_notification_apps = vec!["fortitray".into()];
        state.pinned_shortcuts.push(PinnedShortcut {
            id: "pin-1".into(),
            display_name: "FortiClient".into(),
            executable_path: r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe".into(),
            arguments: String::new(),
            icon_key: None,
        });
        let safe_app = mk_tray_app(
            "tray-fortitray",
            "FortiClient",
            r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe",
            15244,
        );
        let mut sandbox_app = mk_tray_app(
            "tray-storeapp",
            "StoreApp",
            r"C:\Program Files\WindowsApps\Vendor.App_1.0_x64__abc\app.exe",
            9911,
        );
        sandbox_app.is_promoted = true;
        sandbox_app.has_native_tray_icon = false;
        sandbox_app.tray_icon_b64 = None;
        state.tray_apps = vec![safe_app, sandbox_app];

        let mut delta = serde_json::Map::new();
        let dto = state.build_trays_dto_for_surface(1, 32, &mut delta);
        assert_eq!(dto.len(), 2);

        let f = &dto[0];
        assert_eq!(f["key"], "tray-fortitray");
        assert_eq!(f["name"], "FortiClient");
        assert_eq!(f["subtitle"], "VPN / Güvenlik");
        assert_eq!(f["tooltip"], "FortiClient");
        assert_eq!(f["memoryMb"], 42);
        assert_eq!(f["canQuit"], true);
        assert_eq!(f["isPromoted"], false);
        assert_eq!(f["hasNativeTrayIcon"], true);
        assert_eq!(f["iconKey"], "fortitray");
        assert_eq!(f["canRunAsAdmin"], true);
        assert_eq!(f["canRevealLocation"], true);
        assert_eq!(f["canPin"], true);
        assert_eq!(f["isPinned"], true);
        assert_eq!(f["isMuted"], true);
        assert_eq!(
            delta.get("fortitray").and_then(Value::as_str),
            Some("TRAY_NATIVE_PNG_B64"),
            "native tray_icon_b64 must be preferred over exe icon cache"
        );

        let s = &dto[1];
        assert_eq!(s["key"], "tray-storeapp");
        assert_eq!(s["isPromoted"], true);
        assert_eq!(s["hasNativeTrayIcon"], false);
        assert_eq!(s["canRunAsAdmin"], false);
        assert_eq!(s["canRevealLocation"], false);
        assert_eq!(s["canPin"], false);
        assert_eq!(s["isPinned"], false);
        assert_eq!(s["isMuted"], false);

        // UNC and cmdrun paths must also be blocked from local exe actions
        let unc = mk_tray_app("tray-unc", "Unc", r"\\evil\share\a.exe", 10);
        let cmdrun = mk_tray_app("tray-cmd", "Cmd", "cmdrun:calc.exe", 11);
        assert!(resolve_tray_local_exe_path(&unc).is_none());
        assert!(resolve_tray_local_exe_path(&cmdrun).is_none());
    }

    #[test]
    fn resolve_tray_menu_action_handles_tm_tjl_guards_and_cache() {
        use aurora_core::JumpListCategory;

        let mut state = mk_test_state();
        let app = mk_tray_app(
            "tray-fortitray",
            "FortiClient",
            r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe",
            15244,
        );
        let native_snap = TrayAppMenuSnapshot {
            key: app.id.clone(),
            app_name: app.name.clone(),
            subtitle: app.subtitle.clone(),
            tooltip: app.tooltip.clone(),
            process_id: app.process_id,
            source: "native_uia".into(),
            has_native_popup: true,
            items: vec![TrayMenuItem {
                id: "raw-sub".into(),
                kind: "submenu".into(),
                label: "Profiles".into(),
                shortcut: String::new(),
                command_id: 0,
                menu_path: vec![0],
                checked: false,
                radio: false,
                disabled: false,
                is_default: false,
                children: vec![
                    TrayMenuItem {
                        id: "raw-leaf".into(),
                        kind: "item".into(),
                        label: "Connect to \"CarrefourSA\"".into(),
                        shortcut: String::new(),
                        command_id: 42,
                        menu_path: vec![0, 0],
                        checked: false,
                        radio: false,
                        disabled: false,
                        is_default: false,
                        children: vec![],
                    },
                    TrayMenuItem {
                        id: "raw-disabled".into(),
                        kind: "item".into(),
                        label: "Disabled".into(),
                        shortcut: String::new(),
                        command_id: 43,
                        menu_path: vec![0, 1],
                        checked: false,
                        radio: false,
                        disabled: true,
                        is_default: false,
                        children: vec![],
                    },
                ],
            }],
        };
        let _ = populate_tray_menu_and_build_json(&mut state, &app, &native_snap, None);

        // Nested submenu leaf resolves with exact native source
        match resolve_tray_menu_action_from_state(&state, "tray-fortitray", "tm-1").unwrap() {
            ResolvedTrayMenuAction::NativeItem { item, source } => {
                assert_eq!(source, "native_uia");
                assert_eq!(item.command_id, 42);
                assert_eq!(item.menu_path, vec![0, 0]);
            }
            other => panic!("expected NativeItem, got {other:?}"),
        }
        // Submenu parent, disabled leaf, cross-app replay, forged IDs all rejected
        assert!(resolve_tray_menu_action_from_state(&state, "tray-fortitray", "tm-0").is_none());
        assert!(resolve_tray_menu_action_from_state(&state, "tray-fortitray", "tm-2").is_none());
        assert!(resolve_tray_menu_action_from_state(&state, "tray-other", "tm-1").is_none());
        assert!(resolve_tray_menu_action_from_state(&state, "tray-fortitray", "jl-0").is_none());
        assert!(resolve_tray_menu_action_from_state(&state, "tray-fortitray", "cmdrun:calc.exe").is_none());

        // Fallback to jump_list when no native items exist
        let empty_snap = TrayAppMenuSnapshot {
            key: app.id.clone(),
            app_name: app.name.clone(),
            subtitle: app.subtitle.clone(),
            tooltip: app.tooltip.clone(),
            process_id: app.process_id,
            source: "fallback".into(),
            has_native_popup: false,
            items: vec![],
        };
        let jl_snap = AppJumpListSnapshot {
            app_id: "FortiClient".into(),
            categories: vec![JumpListCategory {
                title: "Görevler".into(),
                kind: "tasks".into(),
                items: vec![JumpListItem {
                    id: "raw-jl".into(),
                    title: "Yeni Oturum".into(),
                    target_path: r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe".into(),
                    arguments: "--open".into(),
                    working_dir: String::new(),
                    aumid: None,
                    icon_b64: None,
                    category_kind: "tasks".into(),
                    is_separator: false,
                }],
            }],
        };
        let jl_json: Value = serde_json::from_str(&populate_tray_menu_and_build_json(
            &mut state,
            &app,
            &empty_snap,
            Some(&jl_snap),
        ))
        .unwrap();
        assert_eq!(jl_json["source"], "jump_list");
        assert_eq!(jl_json["jumpCategories"][0]["items"][0]["id"], "tjl-0");
        match resolve_tray_menu_action_from_state(&state, "tray-fortitray", "tjl-0").unwrap() {
            ResolvedTrayMenuAction::JumpListItem(item) => {
                assert_eq!(item.title, "Yeni Oturum");
                assert_eq!(item.arguments, "--open");
            }
            other => panic!("expected JumpListItem, got {other:?}"),
        }
        assert!(resolve_tray_menu_action_from_state(&state, "tray-fortitray", "tm-1").is_none());

        // Pure fallback when neither native items nor jump categories exist
        let fb_json: Value = serde_json::from_str(&populate_tray_menu_and_build_json(
            &mut state,
            &app,
            &empty_snap,
            None,
        ))
        .unwrap();
        assert_eq!(fb_json["source"], "fallback");
        assert_eq!(fb_json["items"].as_array().unwrap().len(), 0);
        assert_eq!(fb_json["jumpCategories"].as_array().unwrap().len(), 0);

        // Empty fallback snapshots must never be stored in or returned from tray_menu_cache
        assert!(!is_cacheable_tray_menu(&empty_snap, None));
        assert!(!store_cached_tray_menu(&mut state, &app.id, &empty_snap, None));
        assert!(state.tray_menu_cache.is_empty());
        assert!(lookup_cached_tray_menu(&state, &app, false).is_none());

        // Manually inserted empty fallback entries must also be rejected on lookup
        state.tray_menu_cache.insert(
            app.id.to_ascii_lowercase(),
            (Instant::now(), empty_snap.clone(), None),
        );
        assert!(lookup_cached_tray_menu(&state, &app, false).is_none());

        // Separator-only native snapshot without jump items is also not cacheable
        let sep_only_snap = TrayAppMenuSnapshot {
            items: vec![TrayMenuItem {
                id: "sep".into(),
                kind: "separator".into(),
                label: String::new(),
                shortcut: String::new(),
                command_id: 0,
                menu_path: vec![0],
                checked: false,
                radio: false,
                disabled: false,
                is_default: false,
                children: vec![],
            }],
            ..empty_snap.clone()
        };
        assert!(!store_cached_tray_menu(&mut state, &app.id, &sep_only_snap, None));
        assert!(state.tray_menu_cache.is_empty());

        // Non-empty Jump List fallback IS cacheable
        assert!(store_cached_tray_menu(
            &mut state,
            &app.id,
            &empty_snap,
            Some(&jl_snap),
        ));
        assert!(lookup_cached_tray_menu(&state, &app, false).is_some());

        // Subsequent empty fallback clears the stale cached entry rather than keeping it
        assert!(!store_cached_tray_menu(&mut state, &app.id, &empty_snap, None));
        assert!(lookup_cached_tray_menu(&state, &app, false).is_none());

        // Pass-through native_opened snapshots must never be cached and must preserve source
        let opened_snap = TrayAppMenuSnapshot {
            source: "native_opened".into(),
            has_native_popup: true,
            ..empty_snap.clone()
        };
        assert!(!is_cacheable_tray_menu(&opened_snap, None));
        assert!(!is_cacheable_tray_menu(&opened_snap, Some(&jl_snap)));
        assert!(store_cached_tray_menu(&mut state, &app.id, &native_snap, None));
        assert!(!store_cached_tray_menu(&mut state, &app.id, &opened_snap, Some(&jl_snap)));
        assert!(lookup_cached_tray_menu(&state, &app, false).is_none());
        let opened_json: Value = serde_json::from_str(&populate_tray_menu_and_build_json(
            &mut state,
            &app,
            &opened_snap,
            Some(&jl_snap),
        ))
        .unwrap();
        assert_eq!(opened_json["source"], "native_opened");
        assert_eq!(opened_json["hasNativePopup"], true);
        assert_eq!(opened_json["items"].as_array().unwrap().len(), 0);
        assert_eq!(opened_json["jumpCategories"].as_array().unwrap().len(), 0);

        // Cache 120s TTL hit, force_refresh bypass, tooltip-change & PID mismatch invalidation
        assert_eq!(TRAY_MENU_CACHE_TTL, Duration::from_secs(120));
        assert!(store_cached_tray_menu(&mut state, &app.id, &native_snap, None));
        assert!(lookup_cached_tray_menu(&state, &app, false).is_some());
        assert!(lookup_cached_tray_menu(&state, &app, true).is_none());
        let mut status_changed = app.clone();
        status_changed.tooltip = "FortiClient - Disconnected".into();
        assert!(lookup_cached_tray_menu(&state, &status_changed, false).is_none());
        let mut restarted = app.clone();
        restarted.process_id = 99999;
        assert!(lookup_cached_tray_menu(&state, &restarted, false).is_none());
    }
}
