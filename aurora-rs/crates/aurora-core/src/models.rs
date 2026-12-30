use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::tokens::{is_valid_hex_color, ThemeColorCustomization};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnipMode {
    Ocr,
    Eyedropper,
    GifRegion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PhysicalRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub const fn right(self) -> i32 {
        self.x + self.width
    }
    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }
    pub const fn contains(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorDescriptor {
    pub device_id: String,
    pub friendly_name: String,
    pub is_primary: bool,
    pub effective_dpi: u32,
    pub bounds: PhysicalRect,
    pub work_area: PhysicalRect,
}

impl MonitorDescriptor {
    pub fn scale_factor(&self) -> f64 {
        (self.effective_dpi.max(96) as f64) / 96.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppWindowEntry {
    pub hwnd: isize,
    pub process_id: u32,
    pub process_name: String,
    pub executable_path: String,
    pub title: String,
    pub monitor_device_id: String,
    pub is_active: bool,
    pub is_minimized: bool,
    pub is_top_most: bool,
    pub needs_attention: bool,
    pub progress_percent: Option<u8>,
    #[serde(default)]
    pub aumid: Option<String>,
}

fn de_null_string<'de, D>(de: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(de)?.unwrap_or_default())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedShortcut {
    pub id: String,
    pub display_name: String,
    #[serde(alias = "targetPath")]
    pub executable_path: String,
    #[serde(default, deserialize_with = "de_null_string")]
    pub arguments: String,
    #[serde(default)]
    pub icon_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockAppGroup {
    pub group_key: String,
    pub display_name: String,
    pub executable_path: String,
    pub is_pinned: bool,
    pub pin_id: Option<String>,
    pub has_active: bool,
    pub needs_attention: bool,
    pub progress_percent: Option<u8>,
    #[serde(default)]
    pub aumid: Option<String>,
    #[serde(default)]
    pub audio_pid: Option<u32>,
    #[serde(default)]
    pub audio_volume: Option<u8>,
    #[serde(default)]
    pub audio_muted: bool,
    pub windows: Vec<AppWindowEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceProfile {
    pub id: String,
    pub name: String,
    pub theme_id: String,
    #[serde(default)]
    pub focus_mode_enabled: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dock_mode: Option<String>,
    #[serde(default)]
    pub widgets_enabled: Option<bool>,
}

pub fn default_workspace_profiles() -> Vec<WorkspaceProfile> {
    vec![
        WorkspaceProfile {
            id: "profile-personal".into(),
            name: "Kişisel".into(),
            theme_id: "aurora-glass-dark".into(),
            focus_mode_enabled: false,
            description: "Günlük masaüstü, medya ve sohbet akışı.".into(),
            dock_mode: None,
            widgets_enabled: None,
        },
        WorkspaceProfile {
            id: "profile-work".into(),
            name: "İş".into(),
            theme_id: "obsidian-pro-dark".into(),
            focus_mode_enabled: false,
            description: "Geliştirme, doküman ve üretkenlik odaklı düzen.".into(),
            dock_mode: None,
            widgets_enabled: None,
        },
        WorkspaceProfile {
            id: "profile-focus".into(),
            name: "Odak".into(),
            theme_id: "mono-matrix-dark".into(),
            focus_mode_enabled: true,
            description: "Bildirimleri susturur, derin çalışma ortamı açar.".into(),
            dock_mode: None,
            widgets_enabled: None,
        },
        WorkspaceProfile {
            id: "profile-game".into(),
            name: "Oyun".into(),
            theme_id: "nebula-dark".into(),
            focus_mode_enabled: true,
            description: "Tam ekran oyunlarda sıfır kesinti ve sıfır gecikme.".into(),
            dock_mode: None,
            widgets_enabled: None,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemToastNotification {
    pub notification_id: i64,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub arrived_at_utc: String,
    #[serde(default)]
    pub primary_id: String,
    #[serde(default)]
    pub handler_type: String,
    #[serde(default)]
    pub launch_arguments: String,
    #[serde(default)]
    pub activation_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardVaultEntry {
    pub id: i64,
    pub kind: String, // "text" | "image"
    pub text_content: String,
    pub preview_text: String,
    pub image_path: Option<String>,
    pub thumb_base64: Option<String>,
    pub image_width: i32,
    pub image_height: i32,
    pub source_app: String,
    pub is_pinned: bool,
    pub last_copied_utc: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerAppAudioSession {
    pub process_id: u32,
    pub process_name: String,
    pub display_name: String,
    pub volume_percent: u8,
    pub is_muted: bool,
    pub routed_device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStateSnapshot {
    pub master_volume_percent: u8,
    pub is_master_muted: bool,
    pub default_output_id: String,
    pub default_output_name: String,
    pub mic_supported: bool,
    pub is_mic_muted: bool,
    #[serde(default)]
    pub mic_volume_percent: u8,
    #[serde(default)]
    pub default_input_id: String,
    #[serde(default)]
    pub default_input_name: String,
    #[serde(default)]
    pub mic_bt_hfp_guarded: bool,
    pub outputs: Vec<AudioDeviceInfo>,
    #[serde(default)]
    pub inputs: Vec<AudioDeviceInfo>,
    pub app_sessions: Vec<PerAppAudioSession>,
    pub per_app_routing_supported: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSessionSnapshot {
    pub is_playing: bool,
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub app_name: String,
    pub thumbnail_bytes: Option<Vec<u8>>,
    #[serde(default)]
    pub position_secs: u32,
    #[serde(default)]
    pub duration_secs: u32,
    #[serde(default)]
    pub timeline_updated_ms: i64,
    #[serde(default)]
    pub can_seek: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothBatteryDevice {
    pub id: String,
    pub name: String,
    pub battery_percent: u8,
    pub category: String, // "headset" | "mouse" | "keyboard" | "gamepad" | "device"
    pub is_low: bool,
    #[serde(default = "default_true_bt")]
    pub has_battery: bool,
    #[serde(default = "default_true_bt")]
    pub is_connected: bool,
}

fn default_true_bt() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalMonitorBrightness {
    pub id: String,
    pub name: String,
    pub brightness_percent: u8,
    pub is_internal: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySnapshot {
    pub camera_active: bool,
    pub mic_active: bool,
    #[serde(default)]
    pub mic_privacy_blocked: bool,
    pub camera_apps: Vec<String>,
    pub mic_apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory_mb: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetricsSnapshot {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub net_down_mbps: f32,
    pub net_up_mbps: f32,
    pub battery_present: bool,
    pub battery_percent: u8,
    pub is_charging: bool,
    pub top_processes: Vec<TopProcessInfo>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherHourEntry {
    pub hour: String,
    pub temp_c: i32,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    pub city: String,
    pub temp_c: f32,
    pub condition_tr: String,
    pub valid: bool,
    #[serde(default)]
    pub feels_like_c: Option<i32>,
    #[serde(default)]
    pub wind_kmh: Option<u16>,
    #[serde(default)]
    pub humidity_pct: Option<u8>,
    #[serde(default)]
    pub hourly_forecast: Vec<WeatherHourEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppEntry {
    pub id: String,
    pub name: String,
    pub launch_path: String,
    pub category: String,
    pub keywords: String,
    pub kind: String, // "app" | "uwp" | "setting" | "tool"
    #[serde(default)]
    pub icon_base64: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundTrayApp {
    pub id: String,
    pub name: String,
    pub executable_path: String,
    pub process_id: u32,
    #[serde(default)]
    pub memory_mb: u64,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub tooltip: String,
    #[serde(default)]
    pub icon_uid: Option<u32>,
    #[serde(default)]
    pub icon_guid: Option<String>,
    #[serde(default)]
    pub is_promoted: bool,
    #[serde(default)]
    pub has_native_tray_icon: bool,
    #[serde(default)]
    pub tray_icon_b64: Option<String>,
}

/// Source backend used to populate a [`TrayAppMenuSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayMenuSource {
    NativeHmenu,
    NativeUia,
    JumpList,
    #[default]
    Fallback,
}

impl TrayMenuSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NativeHmenu => "native_hmenu",
            Self::NativeUia => "native_uia",
            Self::JumpList => "jump_list",
            Self::Fallback => "fallback",
        }
    }
}

/// A single entry in a captured native system tray context menu.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayMenuItem {
    pub id: String,
    /// "item" | "separator" | "submenu"
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub shortcut: String,
    #[serde(default)]
    pub command_id: u32,
    #[serde(default)]
    pub menu_path: Vec<u32>,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub radio: bool,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub children: Vec<TrayMenuItem>,
}

/// Captured live context menu snapshot for a Windows 11 system tray application.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayAppMenuSnapshot {
    #[serde(default)]
    pub key: String,
    pub app_name: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub tooltip: String,
    #[serde(default)]
    pub process_id: u32,
    /// "native_hmenu" | "native_uia" | "jump_list" | "fallback"
    pub source: String,
    #[serde(default)]
    pub has_native_popup: bool,
    #[serde(default)]
    pub items: Vec<TrayMenuItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareOsdEvent {
    pub kind: String, // "volume" | "mute" | "brightness" | "mic" | "caps" | "num"
    pub label: String,
    pub value_text: String,
    pub percent: Option<u8>,
    pub active: bool,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanQrShareInfo {
    pub url: String,
    pub file_name: String,
    pub size_label: String,
    pub matrix_size: usize,
    pub modules: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseManifest {
    pub version: String,
    #[serde(default)]
    pub published_at_utc: String,
    pub download_url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub release_notes: String,
}

fn default_true() -> bool {
    true
}
fn default_mag() -> i32 {
    48
}
fn default_omni_hotkey() -> String {
    "Alt+Space".into()
}
fn default_dock_density() -> String {
    "Standard".into()
}
fn default_snap_preset() -> String {
    "code6535".into()
}
fn default_dock_edge() -> String {
    "Bottom".into()
}
fn default_dock_scale() -> i32 {
    100
}
fn default_dock_layout() -> String {
    "Split3Zone".into()
}
fn default_crown_mode() -> String {
    "Dynamic".into()
}
fn default_dock_hub_style() -> String {
    "dendritic".into()
}
fn default_control_center_style() -> String {
    "aurora-glass".into()
}
fn default_dock_status_style() -> String {
    "glass-capsule".into()
}
fn default_notification_toast_style() -> String {
    "aurora-island".into()
}
fn default_dock_hover_style() -> String {
    "lift".into()
}
fn default_corner_radius_preset() -> String {
    "modern".into()
}
fn default_day_theme_id() -> String {
    "nordic-frost-light".into()
}
fn default_night_theme_id() -> String {
    "aurora-glass-dark".into()
}
fn default_dock_start_style() -> String {
    "icon".into()
}
fn default_dock_silhouette() -> String {
    "fixed".into()
}
fn default_dock_indicator_style() -> String {
    "pill".into()
}
fn default_dw_size() -> String {
    "normal".into()
}
fn default_dw_style() -> String {
    "clean".into()
}
fn default_dw_wheel() -> String {
    "default".into()
}
fn default_empty_wheel() -> String {
    "volume".into()
}
fn default_empty_dblclick() -> String {
    "show-desktop".into()
}
fn default_empty_midclick() -> String {
    "media-play".into()
}
fn default_shell_architecture() -> String {
    "tahoe-glass".into()
}
fn default_island_style() -> String {
    "liquid-pill".into()
}
fn default_island_idle_mode() -> String {
    "media-ambient".into()
}
fn default_notification_mode() -> String {
    "windows-native".into()
}
fn default_icon_look() -> String {
    "original".into()
}
fn default_app_midclick_action() -> String {
    "new-window".into()
}

fn default_widget_variant() -> String {
    "default".into()
}
fn default_widget_size() -> String {
    "M".into()
}
fn default_widget_skin() -> String {
    "glass".into()
}
fn default_ai_budget() -> f64 {
    20.0
}
fn default_ai_window_limit() -> u32 {
    80
}
fn default_ai_window_mins() -> u32 {
    180
}
fn default_weather_city() -> String {
    "İstanbul".into()
}
fn default_weather_lat() -> f64 {
    41.01
}
fn default_weather_lon() -> f64 {
    28.97
}

/// A single user-configurable Desktop Widget instance rendered on the zero-overhead
/// `HWND_BOTTOM` desktop widget canvas (`widgets.html`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopWidgetInstance {
    pub id: String,
    /// Widget category (e.g. "clock" | "media" | "battery" | "ai-quota" | "weather" | "system" | "calendar" | "notes" | "pomodoro" | "launcher" | "audio-mixer" | "focus-rings" | "photo-frame" | "quick-drop")
    pub kind: String,
    /// Visual style variant per widget (e.g. clock: "solar"|"braun-pro"|"dotmatrix-led"|"orbital"|"editorial-poster"|"flip"|"world"|"word"|"dev-hex"|"hero")
    #[serde(default = "default_widget_variant")]
    pub variant: String,
    /// v6.0 Industrial Design Archetype: "frameless" | "glass" | "neoglass" | "braun" | "matrix" | "editorial"
    #[serde(default = "default_widget_skin")]
    pub skin: String,
    /// "S" | "M" | "L"
    #[serde(default = "default_widget_size")]
    pub size: String,
    /// DIP X coordinate on desktop canvas (negative values anchor from right monitor edge!)
    pub x: i32,
    /// DIP Y coordinate on desktop canvas
    pub y: i32,
    /// Custom per-widget glass opacity (0.45..=1.0), None = follow active Aurora theme
    #[serde(default)]
    pub opacity: Option<f32>,
    /// Optional per-widget accent override hex
    #[serde(default)]
    pub accent_hex: Option<String>,
    /// Keep this widget floating above normal windows (when false, stays strictly on desktop layer!)
    #[serde(default)]
    pub pinned_top: bool,
    /// Optional widget-specific note or title
    #[serde(default)]
    pub note_text: Option<String>,
    /// Optional local photo path for `photo-frame` desktop widget
    #[serde(default)]
    pub photo_path: Option<String>,
    /// Optional per-widget countdown title (`countdown` widget)
    #[serde(default)]
    pub countdown_title: Option<String>,
    /// Optional per-widget countdown target ISO date `"YYYY-MM-DD"` (`countdown` widget)
    #[serde(default)]
    pub countdown_date: Option<String>,
}

/// Alias matching callers referring to `DesktopWidget`.
pub type DesktopWidget = DesktopWidgetInstance;

/// Curated list of 23 genuinely distinct supported desktop widget kinds.
pub const SUPPORTED_DESKTOP_WIDGET_KINDS: &[&str] = &[
    "clock",
    "media",
    "weather",
    "battery",
    "system",
    "audio-mixer",
    "quick-drop",
    "daily-brief",
    "calendar",
    "notes",
    "todo",
    "pomodoro",
    "launcher",
    "market",
    "countdown",
    "photo-frame",
    "focus-rings",
    "local-ai",
    "ai-quota",
    "world-clock-desk",
    "storage-desk",
    "network-desk",
    "habits-desk",
];

/// Validates that a desktop widget ID is 1..=64 characters of ASCII alphanumeric, `-`, or `_`.
pub fn validate_widget_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Sanitizes an untrusted widget ID into a valid `1..=64` ASCII `[A-Za-z0-9_-]` identifier.
pub fn sanitize_widget_id(id: &str, fallback_idx: usize) -> String {
    if validate_widget_id(id) {
        return id.to_string();
    }
    let cleaned: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        format!("w-{fallback_idx}")
    } else {
        cleaned
    }
}

/// Migrates legacy/alias desktop widget kinds to the 19 curated canonical kinds.
/// Returns `None` for retired filler widgets (e.g. `quote`) or unrecognized kinds.
pub fn migrate_legacy_widget_kind(
    kind: &str,
    _variant: &str,
) -> Option<(&'static str, Option<&'static str>)> {
    let k = kind.trim().to_ascii_lowercase();
    match k.as_str() {
        "studio-strip" => Some(("media", Some("studio-strip"))),
        "world-clock" => Some(("clock", Some("world-clock"))),
        "forecast-strip" => Some(("weather", Some("forecast-strip"))),
        "habit-ring" => Some(("focus-rings", Some("compact"))),
        "pomodoro-studio" => Some(("pomodoro", None)),
        "currency-ticker" => Some(("market", None)),
        "quick-note" => Some(("notes", None)),
        "focus" => Some(("focus-rings", None)),
        "storage-net" => Some(("system", Some("cockpit"))),
        "quote" => None,
        _ => SUPPORTED_DESKTOP_WIDGET_KINDS
            .iter()
            .copied()
            .find(|&supported| supported == k)
            .map(|canonical| (canonical, None)),
    }
}

impl DesktopWidgetInstance {
    /// Returns `true` if `self.kind` is one of the 23 recognized Aurora desktop widget kinds.
    pub fn is_supported_kind(&self) -> bool {
        let k = self.kind.trim().to_ascii_lowercase();
        SUPPORTED_DESKTOP_WIDGET_KINDS.contains(&k.as_str())
    }

    /// Normalizes widget fields (`kind`, `variant`, `skin`, `size`, coordinates, opacity, accent, note, countdown)
    /// cleanly without panicking.
    pub fn normalize(&mut self) {
        let kind_norm = self.kind.trim().to_ascii_lowercase();
        self.kind = if kind_norm.is_empty() {
            "clock".into()
        } else {
            kind_norm
        };

        let var_norm = self.variant.trim().to_ascii_lowercase();
        self.variant = if var_norm.is_empty() || var_norm == "default" {
            match self.kind.as_str() {
                "clock" | "media" | "weather" | "system" | "world-clock-desk" | "storage-desk"
                | "network-desk" | "habits-desk" => "default".into(),
                "daily-brief" => "brief".into(),
                "battery" => "multi-ring".into(),
                "focus-rings" => "rings".into(),
                "ai-quota" => "cards".into(),
                "calendar" => "today".into(),
                "notes" => "glass".into(),
                "pomodoro" => "ring".into(),
                "launcher" => "grid".into(),
                "audio-mixer" => "mixer".into(),
                "photo-frame" => "polaroid".into(),
                "quick-drop" => "drop".into(),
                "todo" => "list".into(),
                "market" => "cards".into(),
                "countdown" => "card".into(),
                "local-ai" => "status".into(),
                _ => "default".into(),
            }
        } else {
            var_norm
        };

        let skin_norm = self.skin.trim().to_ascii_lowercase();
        self.skin = if matches!(
            skin_norm.as_str(),
            "clear-crystal"
                | "liquid-glass"
                | "porcelain-matte"
                | "frameless"
                | "hardware-dial"
                | "neon-hud"
                | "glass"
                | "neoglass"
                | "acrylic"
                | "braun"
                | "matrix"
                | "editorial"
        ) {
            skin_norm
        } else if self.kind == "clock" {
            "frameless".into()
        } else {
            "clear-crystal".into()
        };

        let size_norm = self.size.trim().to_ascii_uppercase();
        self.size = match size_norm.as_str() {
            "S" | "M" | "L" => size_norm,
            _ => "M".into(),
        };

        self.x = self.x.clamp(-3800, 3800);
        self.y = self.y.clamp(8, 2200);
        self.opacity = self
            .opacity
            .filter(|op| op.is_finite())
            .map(|op| op.clamp(0.45, 1.0));
        self.accent_hex = self
            .accent_hex
            .as_deref()
            .map(str::trim)
            .filter(|hex| is_valid_hex_color(hex))
            .map(|hex| hex.to_uppercase());
        if let Some(note) = &mut self.note_text {
            if note.chars().count() > 1200 {
                *note = note.chars().take(1200).collect();
            }
        }
        self.countdown_title = self
            .countdown_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(64).collect());
        self.countdown_date = self
            .countdown_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(32).collect());
    }
}

/// Tasteful 2-widget first-run desktop starter layout (right-side Frameless Editorial Clock & Flagship Media Studio default ON).
pub fn default_starter_widgets() -> Vec<DesktopWidgetInstance> {
    vec![
        DesktopWidgetInstance {
            id: "w-clock-1".into(),
            kind: "clock".into(),
            variant: "default".into(),
            skin: "frameless".into(),
            size: "M".into(),
            x: -368,
            y: 48,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        },
        DesktopWidgetInstance {
            id: "w-media-1".into(),
            kind: "media".into(),
            variant: "default".into(),
            skin: "liquid-glass".into(),
            size: "M".into(),
            x: -368,
            y: 236,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        },
    ]
}

/// Alias returning the default first-run desktop widget layout (Clock + Media Studio default ON).
pub fn default_desktop_widgets() -> Vec<DesktopWidgetInstance> {
    default_starter_widgets()
}

/// Per-provider configuration for the 3-layer real hybrid AI Quota widget (ChatGPT / Gemini / Claude).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderQuotaConfig {
    /// "openai" | "gemini" | "claude"
    pub provider: String,
    /// Display plan label ("Plus" | "Pro" | "Max" | "API" | "Free")
    pub plan_name: String,
    #[serde(default = "default_ai_budget")]
    pub monthly_budget_usd: f64,
    #[serde(default = "default_ai_window_limit")]
    pub window_limit: u32,
    #[serde(default = "default_ai_window_mins")]
    pub window_minutes: u32,
    #[serde(default)]
    pub manual_used: u32,
    #[serde(default)]
    pub window_started_epoch: i64,
    #[serde(default)]
    pub has_api_key: bool,
}

pub fn default_ai_quota_configs() -> Vec<AiProviderQuotaConfig> {
    vec![
        AiProviderQuotaConfig {
            provider: "openai".into(),
            plan_name: "Plus".into(),
            monthly_budget_usd: 20.0,
            window_limit: 80,
            window_minutes: 180,
            manual_used: 0,
            window_started_epoch: 0,
            has_api_key: false,
        },
        AiProviderQuotaConfig {
            provider: "gemini".into(),
            plan_name: "Pro".into(),
            monthly_budget_usd: 20.0,
            window_limit: 100,
            window_minutes: 1440,
            manual_used: 0,
            window_started_epoch: 0,
            has_api_key: false,
        },
        AiProviderQuotaConfig {
            provider: "claude".into(),
            plan_name: "Pro".into(),
            monthly_budget_usd: 20.0,
            window_limit: 45,
            window_minutes: 300,
            manual_used: 0,
            window_started_epoch: 0,
            has_api_key: false,
        },
    ]
}

/// Live computed snapshot returned by `aurora-win32::ai_quota` for each AI provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderQuotaSnapshot {
    pub provider: String,
    pub display_name: String,
    pub plan_name: String,
    /// Honest source badge: "API Canlı" | "CLI Log" | "Sayaç"
    pub source_badge: String,
    /// Remaining quota percentage (0..=100)
    pub remaining_percent: u8,
    pub primary_label: String,
    pub secondary_label: String,
    pub used_count: u64,
    pub limit_count: u64,
    pub tokens_today: u64,
    pub api_spend_usd: Option<f64>,
    pub has_api_key: bool,
    pub usage_url: String,
    pub updated_at_hhmm: String,
}

/// Live installed Windows keyboard layout descriptor (`HKL` + short badge + friendly name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardLayoutInfo {
    pub hkl_hex: String,
    pub code: String,
    pub lang_code: String,
    pub variant: String,
    pub name: String,
}

/// Modular Pro micro-widget embedded directly inside the bottom Dock (4 zones, free drag-reorder, 0 extra VRAM).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockWidgetConfig {
    pub id: String,
    /// "clock" | "media" | "ai-quota" | "battery" | "weather" | "system" | "network" | "pomodoro"
    /// | "market" | "clipboard" | "volume-slider" | "brightness-slider" | "mic-privacy" | "desktops"
    /// | "quick-tools" | "keyboard-layout"
    pub kind: String,
    /// Legacy v4.1 compatibility ("left" | "right"); mirrored from `zone`.
    #[serde(default)]
    pub slot: String,
    /// v4.2 4-Zone placement: "far-left" | "before-apps" | "after-apps" | "far-right"
    #[serde(default)]
    pub zone: String,
    /// Free drag-and-drop sort index within the zone
    #[serde(default)]
    pub order: i32,
    #[serde(default = "default_widget_variant")]
    pub variant: String,
    /// "compact" | "normal" | "wide"
    #[serde(default = "default_dw_size")]
    pub size: String,
    /// "pill" | "clean" | "tinted"
    #[serde(default = "default_dw_style")]
    pub style_mode: String,
    /// "default" | "volume" | "brightness" | "desktop" | "media" | "none"
    #[serde(default = "default_dw_wheel")]
    pub wheel_action: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// Curated list of supported bottom Dock micro-widget kinds.
pub const SUPPORTED_DOCK_WIDGET_KINDS: &[&str] = &[
    "clock",
    "media",
    "volume-slider",
    "brightness-slider",
    "mic-privacy",
    "desktops",
    "weather",
    "ai-quota",
    "battery",
    "system",
    "network",
    "pomodoro",
    "market",
    "clipboard",
    "quick-tools",
    "keyboard-layout",
];

/// Returns `true` if `kind` is one of the 16 supported Dock micro-widget kinds.
pub fn is_supported_dock_widget_kind(kind: &str) -> bool {
    let k = kind.trim().to_ascii_lowercase();
    SUPPORTED_DOCK_WIDGET_KINDS.contains(&k.as_str())
}

impl DockWidgetConfig {
    pub fn is_supported_kind(&self) -> bool {
        is_supported_dock_widget_kind(&self.kind)
    }

    pub fn effective_zone(&self) -> &'static str {
        match self.zone.as_str() {
            "far-left" => "far-left",
            "before-apps" => "before-apps",
            "after-apps" => "after-apps",
            "far-right" => "far-right",
            _ => {
                if self.slot == "right" {
                    "far-right"
                } else {
                    "far-left"
                }
            }
        }
    }

    pub fn normalize(&mut self) {
        let kind_norm = self.kind.trim().to_ascii_lowercase();
        self.kind = if kind_norm.is_empty() {
            "clock".into()
        } else {
            kind_norm
        };
        let var_norm = self.variant.trim().to_ascii_lowercase();
        self.variant = if var_norm.is_empty() {
            match self.kind.as_str() {
                "clock" => "editorial-2line".into(),
                "media" => "studio-bar".into(),
                "weather" => "studio".into(),
                "quick-tools" => "strip".into(),
                "pomodoro" => "ring".into(),
                "volume-slider" | "brightness-slider" => "bar".into(),
                "mic-privacy" => "pill".into(),
                "desktops" => "pills".into(),
                "ai-quota" => "dots".into(),
                "battery" | "system" => "studio".into(),
                "network" => "speed".into(),
                "market" => "ticker".into(),
                "clipboard" => "latest".into(),
                "keyboard-layout" => "pill".into(),
                _ => "default".into(),
            }
        } else {
            var_norm
        };
        let z = self.effective_zone();
        self.zone = z.into();
        self.slot = if matches!(z, "after-apps" | "far-right") {
            "right".into()
        } else {
            "left".into()
        };
        let sz_norm = self.size.trim().to_ascii_lowercase();
        self.size = if matches!(sz_norm.as_str(), "compact" | "normal" | "wide") {
            sz_norm
        } else {
            "normal".into()
        };
        let sm_norm = self.style_mode.trim().to_ascii_lowercase();
        self.style_mode = if matches!(
            sm_norm.as_str(),
            "pill" | "clean" | "tinted" | "glass" | "hardware"
        ) {
            sm_norm
        } else {
            "clean".into()
        };
        let wa_norm = self.wheel_action.trim().to_ascii_lowercase();
        self.wheel_action = if matches!(
            wa_norm.as_str(),
            "default" | "volume" | "brightness" | "desktop" | "media" | "keyboard" | "none"
        ) {
            wa_norm
        } else {
            "default".into()
        };
    }
}

fn mk_dw(
    id: &str,
    kind: &str,
    zone: &str,
    order: i32,
    variant: &str,
    enabled: bool,
) -> DockWidgetConfig {
    let slot = if matches!(zone, "after-apps" | "far-right") {
        "right"
    } else {
        "left"
    };
    DockWidgetConfig {
        id: id.into(),
        kind: kind.into(),
        slot: slot.into(),
        zone: zone.into(),
        order,
        variant: variant.into(),
        size: "normal".into(),
        style_mode: "clean".into(),
        wheel_action: "default".into(),
        enabled,
    }
}

pub fn default_dock_widgets() -> Vec<DockWidgetConfig> {
    vec![
        mk_dw("dw-media", "media", "before-apps", 0, "default", true),
        mk_dw("dw-weather", "weather", "far-left", 0, "studio", true),
        mk_dw("dw-clock", "clock", "far-right", 0, "editorial-2line", true),
        mk_dw(
            "dw-quick-tools",
            "quick-tools",
            "after-apps",
            0,
            "strip",
            false,
        ),
        mk_dw("dw-volume", "volume-slider", "after-apps", 1, "bar", false),
        mk_dw(
            "dw-brightness",
            "brightness-slider",
            "after-apps",
            2,
            "bar",
            false,
        ),
        mk_dw("dw-mic", "mic-privacy", "before-apps", 1, "pill", false),
        mk_dw("dw-desktops", "desktops", "before-apps", 2, "pills", false),
        mk_dw("dw-ai", "ai-quota", "far-right", 1, "dots", false),
        mk_dw("dw-battery", "battery", "far-right", 2, "studio", false),
        mk_dw("dw-system", "system", "far-left", 1, "studio", false),
        mk_dw("dw-network", "network", "far-left", 2, "speed", false),
        mk_dw("dw-pomodoro", "pomodoro", "before-apps", 3, "ring", false),
        mk_dw("dw-market", "market", "after-apps", 3, "ticker", false),
        mk_dw(
            "dw-clipboard",
            "clipboard",
            "before-apps",
            4,
            "latest",
            false,
        ),
        mk_dw(
            "dw-keyboard",
            "keyboard-layout",
            "far-right",
            3,
            "pill",
            false,
        ),
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountdownConfig {
    pub title: String,
    /// ISO date string "YYYY-MM-DD"
    pub target_date: String,
}

pub fn default_countdown() -> CountdownConfig {
    CountdownConfig {
        title: "Yeni Yıl".into(),
        target_date: "2027-01-01".into(),
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSnapshot {
    pub usd_try: f64,
    pub eur_try: f64,
    pub btc_usd: f64,
    pub btc_change_24h: f64,
    pub updated_at_hhmm: String,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageEntry {
    pub drive: String,
    pub free_gb: f32,
    pub total_gb: f32,
    pub used_percent: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAiStatusSnapshot {
    pub ollama_running: bool,
    pub ollama_models: Vec<String>,
    pub lmstudio_running: bool,
    pub lmstudio_models: Vec<String>,
    pub checked_at_hhmm: String,
}

/// 100% backward-compatible with v2.x/v3.x `%LOCALAPPDATA%\ProjectAurora\data\shell_settings.json`!
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellRuntimePreferences {
    #[serde(default)]
    pub smart_tidy_enabled: bool,
    #[serde(default)]
    pub dock_auto_hide: bool,
    #[serde(default)]
    pub per_monitor_window_filter: bool,
    #[serde(default = "default_mag")]
    pub dock_magnification_percent: i32,
    #[serde(default)]
    pub crown_pinned: bool,
    #[serde(default = "default_true")]
    pub hide_native_taskbar_while_active: bool,
    #[serde(default = "default_true")]
    pub dwm_live_preview_enabled: bool,
    #[serde(default = "default_true")]
    pub system_notification_bridge_enabled: bool,
    #[serde(default = "default_true")]
    pub win_key_opens_omni_search: bool,
    #[serde(default = "default_omni_hotkey")]
    pub omni_hotkey_preset: String,
    #[serde(default)]
    pub dock_visibility_mode: Option<String>,
    #[serde(default)]
    pub dock_folder_paths: Option<Vec<String>>,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default = "default_dock_density")]
    pub dock_density: String,
    #[serde(default)]
    pub show_clock_seconds: bool,
    #[serde(default = "default_true")]
    pub snap_zones_enabled: bool,
    #[serde(default = "default_snap_preset")]
    pub snap_zone_preset: String,
    #[serde(default)]
    pub update_manifest_url: String,
    #[serde(default = "default_true")]
    pub auto_check_updates_enabled: bool,
    #[serde(default = "default_dock_edge")]
    pub dock_edge: String,
    #[serde(default = "default_true")]
    pub hardware_osd_enabled: bool,
    #[serde(default = "default_true")]
    pub alt_drag_enabled: bool,
    #[serde(default = "default_dock_scale")]
    pub dock_scale_percent: i32,
    #[serde(default)]
    pub dock_icon_size_percent: i32,
    #[serde(default)]
    pub dock_offset_percent: i32,
    #[serde(default)]
    pub clipboard_auto_paste_enabled: bool,
    #[serde(default)]
    pub reserve_dock_work_area: Option<bool>,
    #[serde(default = "default_dock_layout")]
    pub dock_bar_layout: String,
    #[serde(default)]
    pub theme_customizations: Option<HashMap<String, ThemeColorCustomization>>,
    // ── v4.0 Flagship UX, Customization & Desktop Widget Engine Preferences ──
    #[serde(default = "default_crown_mode")]
    pub crown_visibility_mode: String,
    #[serde(default)]
    pub show_dock_status_cluster: Option<bool>,
    #[serde(default = "default_dock_hub_style")]
    pub dock_hub_style: String,
    #[serde(default = "default_control_center_style")]
    pub control_center_style: String,
    #[serde(default = "default_dock_status_style")]
    pub dock_status_style: String,
    #[serde(default = "default_notification_toast_style")]
    pub notification_toast_style: String,
    #[serde(default = "default_dock_hover_style")]
    pub dock_hover_style: String,
    #[serde(default = "default_corner_radius_preset")]
    pub corner_radius_preset: String,
    #[serde(default)]
    pub auto_day_night_theme: bool,
    #[serde(default = "default_day_theme_id")]
    pub day_theme_id: String,
    #[serde(default = "default_night_theme_id")]
    pub night_theme_id: String,
    #[serde(default = "default_true")]
    pub widgets_enabled: bool,
    #[serde(default)]
    pub widgets_locked: bool,
    // ── v4.1 Modular Dock Widgets, 5 Silhouettes, Indicators & Eco Guard ──
    #[serde(default = "default_dock_start_style")]
    pub dock_start_style: String,
    #[serde(default = "default_dock_silhouette")]
    pub dock_silhouette: String,
    #[serde(default = "default_dock_indicator_style")]
    pub dock_indicator_style: String,
    #[serde(default = "default_true")]
    pub eco_mode_auto_on_low_battery: bool,
    // ── v4.2 Fluid Zero-Click Gestures, Scrubbing & Per-App Audio Controls ──
    #[serde(default = "default_empty_wheel")]
    pub dock_empty_wheel_action: String,
    #[serde(default = "default_empty_dblclick")]
    pub dock_empty_dblclick_action: String,
    #[serde(default = "default_empty_midclick")]
    pub dock_empty_midclick_action: String,
    #[serde(default = "default_true")]
    pub dock_scrub_gestures_enabled: bool,
    #[serde(default = "default_true")]
    pub dock_per_app_audio_enabled: bool,
    #[serde(default = "default_true")]
    pub dock_presence_badges_enabled: bool,
    // ── v6.0 Next-Gen Shell Architectures & Live Dynamic Island ──
    #[serde(default = "default_shell_architecture")]
    pub shell_architecture: String,
    #[serde(default = "default_island_style")]
    pub island_style: String,
    #[serde(default = "default_island_idle_mode")]
    pub island_idle_mode: String,
    #[serde(default = "default_true")]
    pub island_bt_popin: bool,
    #[serde(default = "default_true")]
    pub island_privacy_guard: bool,
    // ── v7.0 Native Windows Notifications & Architectural Separation ──
    #[serde(default = "default_notification_mode")]
    pub notification_mode: String,
    // ── v8.3+ Notification Mute & Widget Edit Safety ──
    #[serde(default)]
    pub muted_notification_apps: Vec<String>,
    #[serde(default = "default_true")]
    pub widgets_snap_grid: bool,
    #[serde(default)]
    pub widgets_monitor_id: String,
    // ── Weather Location Settings ──
    #[serde(default = "default_weather_city")]
    pub weather_city: String,
    #[serde(default = "default_weather_lat")]
    pub weather_lat: f64,
    #[serde(default = "default_weather_lon")]
    pub weather_lon: f64,
    // ── v9.0 Pure Native Studio Persistence & Live Shell Sync ──
    #[serde(default)]
    pub active_theme_id: Option<String>,
    #[serde(default)]
    pub material_override: Option<String>,
    #[serde(default)]
    pub blur_sigma_override: Option<f32>,
    #[serde(default)]
    pub surface_opacity_override: Option<f32>,
    #[serde(default = "default_icon_look")]
    pub icon_look: String,
    #[serde(default = "default_app_midclick_action")]
    pub app_midclick_action: String,
    #[serde(default = "default_true")]
    pub island_hover_open: bool,
    #[serde(default)]
    pub enabled_dock_widget_ids: Option<Vec<String>>,
    #[serde(default)]
    pub auto_sync_theme_wallpaper: bool,
    #[serde(default)]
    pub saved_original_wallpaper_path: Option<String>,
    #[serde(default = "default_true")]
    pub sync_theme_to_widgets: bool,
    #[serde(default)]
    pub theme_contrast_boost: f32,
}

impl Default for ShellRuntimePreferences {
    fn default() -> Self {
        Self {
            smart_tidy_enabled: false,
            dock_auto_hide: false,
            per_monitor_window_filter: false,
            dock_magnification_percent: 48,
            crown_pinned: false,
            hide_native_taskbar_while_active: true,
            dwm_live_preview_enabled: true,
            system_notification_bridge_enabled: true,
            win_key_opens_omni_search: true,
            omni_hotkey_preset: "Alt+Space".into(),
            dock_visibility_mode: Some("AlwaysVisible".into()),
            dock_folder_paths: None,
            onboarding_completed: false,
            dock_density: "Standard".into(),
            show_clock_seconds: false,
            snap_zones_enabled: true,
            snap_zone_preset: "code6535".into(),
            update_manifest_url: String::new(),
            auto_check_updates_enabled: true,
            dock_edge: "Bottom".into(),
            hardware_osd_enabled: true,
            alt_drag_enabled: true,
            dock_scale_percent: 100,
            dock_icon_size_percent: DOCK_ICON_SIZE_AUTO,
            dock_offset_percent: 0,
            clipboard_auto_paste_enabled: false,
            reserve_dock_work_area: Some(true),
            dock_bar_layout: "Split3Zone".into(),
            theme_customizations: None,
            crown_visibility_mode: "Dynamic".into(),
            show_dock_status_cluster: Some(true),
            dock_hub_style: "dendritic".into(),
            control_center_style: default_control_center_style(),
            dock_status_style: default_dock_status_style(),
            notification_toast_style: default_notification_toast_style(),
            dock_hover_style: "lift".into(),
            corner_radius_preset: "modern".into(),
            auto_day_night_theme: false,
            day_theme_id: "nordic-frost-light".into(),
            night_theme_id: "aurora-glass-dark".into(),
            widgets_enabled: true,
            widgets_locked: false,
            dock_start_style: "icon".into(),
            dock_silhouette: "fixed".into(),
            dock_indicator_style: "pill".into(),
            eco_mode_auto_on_low_battery: true,
            dock_empty_wheel_action: "volume".into(),
            dock_empty_dblclick_action: "show-desktop".into(),
            dock_empty_midclick_action: "media-play".into(),
            dock_scrub_gestures_enabled: true,
            dock_per_app_audio_enabled: true,
            dock_presence_badges_enabled: true,
            shell_architecture: "tahoe-glass".into(),
            island_style: "liquid-pill".into(),
            island_idle_mode: "media-ambient".into(),
            island_bt_popin: true,
            island_privacy_guard: true,
            notification_mode: "windows-native".into(),
            muted_notification_apps: Vec::new(),
            widgets_snap_grid: true,
            widgets_monitor_id: String::new(),
            weather_city: default_weather_city(),
            weather_lat: default_weather_lat(),
            weather_lon: default_weather_lon(),
            active_theme_id: None,
            material_override: None,
            blur_sigma_override: None,
            surface_opacity_override: None,
            icon_look: default_icon_look(),
            app_midclick_action: default_app_midclick_action(),
            island_hover_open: true,
            enabled_dock_widget_ids: None,
            auto_sync_theme_wallpaper: false,
            saved_original_wallpaper_path: None,
            sync_theme_to_widgets: true,
            theme_contrast_boost: 0.0,
        }
    }
}

impl ShellRuntimePreferences {
    /// Returns the explicit Dock icon size percentage inside the existing bar (`44..=92`), or `None` for Auto.
    pub fn effective_dock_icon_size_percent(&self) -> Option<i32> {
        if self.dock_icon_size_percent <= 0 {
            None
        } else {
            Some(
                self.dock_icon_size_percent
                    .clamp(DOCK_ICON_SIZE_MIN_PERCENT, DOCK_ICON_SIZE_MAX_PERCENT),
            )
        }
    }

    pub fn normalize(&mut self) {
        self.dock_magnification_percent = self.dock_magnification_percent.clamp(0, 80);
        if self.dock_scale_percent <= 0 {
            self.dock_scale_percent = 100;
        }
        self.dock_scale_percent = self.dock_scale_percent.clamp(75, 135);
        self.dock_icon_size_percent = if self.dock_icon_size_percent <= 0 {
            DOCK_ICON_SIZE_AUTO
        } else {
            self.dock_icon_size_percent
                .clamp(DOCK_ICON_SIZE_MIN_PERCENT, DOCK_ICON_SIZE_MAX_PERCENT)
        };
        self.dock_offset_percent = self.dock_offset_percent.clamp(-100, 100);
        self.dock_indicator_style = self.effective_dock_indicator_style().into();
        self.control_center_style = self.effective_control_center_style().into();
        self.dock_status_style = self.effective_dock_status_style().into();
        self.notification_toast_style = self.effective_notification_toast_style().into();
        self.widgets_monitor_id = self.widgets_monitor_id.trim().to_string();
        self.shell_architecture = match self.shell_architecture.trim().to_ascii_lowercase().as_str()
        {
            "nothing-hardware" | "braun-atelier" => "braun-atelier".into(),
            "vision-orb" | "tahoe-glass" => "tahoe-glass".into(),
            "swiss-editorial" | "cockpit-hud" | "linear-studio" => "linear-studio".into(),
            "arc-split" => "arc-split".into(),
            "fluent-mica" | "fluent-aurora" => "fluent-mica".into(),
            "zen-ghost" => "zen-ghost".into(),
            "tri-island" => "tri-island".into(),
            "shelf-pedestal" => "shelf-pedestal".into(),
            "peninsula-tab" => "peninsula-tab".into(),
            "keycap-deck" => "keycap-deck".into(),
            "command-rail" => "command-rail".into(),
            "magnetic-beads" => "magnetic-beads".into(),
            "origami-prism" => "origami-prism".into(),
            "vinyl-deck" => "vinyl-deck".into(),
            "horizon-ribbon" => "horizon-ribbon".into(),
            "aurora-halo" => "aurora-halo".into(),
            "bento-bricks" => "bento-bricks".into(),
            "leica-dial" => "leica-dial".into(),
            "kinetic-wave" => "kinetic-wave".into(),
            "floating-cards" => "floating-cards".into(),
            "neon-monorail" => "neon-monorail".into(),
            _ => "tahoe-glass".into(),
        };
        if self.weather_city.trim().is_empty() {
            self.weather_city = default_weather_city();
        }
        if !self.weather_lat.is_finite() {
            self.weather_lat = default_weather_lat();
        } else {
            self.weather_lat = self.weather_lat.clamp(-90.0, 90.0);
        }
        if !self.weather_lon.is_finite() {
            self.weather_lon = default_weather_lon();
        } else {
            self.weather_lon = self.weather_lon.clamp(-180.0, 180.0);
        }
        self.active_theme_id = self
            .active_theme_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.material_override = self.effective_material_override().map(str::to_string);
        self.blur_sigma_override = self.effective_blur_sigma_override();
        self.surface_opacity_override = self.effective_surface_opacity_override();
        self.icon_look = self.effective_icon_look().into();
        self.app_midclick_action = self.effective_app_midclick_action().into();
        if let Some(ids) = &mut self.enabled_dock_widget_ids {
            let mut deduped = Vec::with_capacity(ids.len());
            for raw in ids.drain(..) {
                let trimmed = raw.trim();
                if !trimmed.is_empty()
                    && !deduped.iter().any(|existing: &String| existing == trimmed)
                {
                    deduped.push(trimmed.to_string());
                }
            }
            *ids = deduped;
        }
        self.saved_original_wallpaper_path = self
            .saved_original_wallpaper_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.theme_contrast_boost = self.effective_theme_contrast_boost();
    }

    pub fn effective_theme_contrast_boost(&self) -> f32 {
        if self.theme_contrast_boost.is_finite() {
            self.theme_contrast_boost.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn effective_active_theme_id(&self) -> Option<&str> {
        self.active_theme_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn effective_material_override(&self) -> Option<&'static str> {
        let raw = self
            .material_override
            .as_deref()?
            .trim()
            .to_ascii_lowercase();
        match raw.as_str() {
            "clear-crystal" => Some("clear-crystal"),
            "liquid-glass" => Some("liquid-glass"),
            "frosted-mica" => Some("frosted-mica"),
            "porcelain-matte" => Some("porcelain-matte"),
            "oled-ink" => Some("oled-ink"),
            _ => None,
        }
    }

    pub fn effective_blur_sigma_override(&self) -> Option<f32> {
        self.blur_sigma_override
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 32.0))
    }

    pub fn effective_surface_opacity_override(&self) -> Option<f32> {
        self.surface_opacity_override
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.25, 1.0))
    }

    pub fn effective_icon_look(&self) -> &'static str {
        match self.icon_look.trim().to_ascii_lowercase().as_str() {
            "liquid-glass" => "liquid-glass",
            "frosted" => "frosted",
            "monochrome" => "monochrome",
            "squircle" => "squircle",
            "minimal-line" => "minimal-line",
            _ => "original",
        }
    }

    pub fn effective_app_midclick_action(&self) -> &'static str {
        match self
            .app_midclick_action
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "close-window" => "close-window",
            "toggle-minimize" => "toggle-minimize",
            "none" => "none",
            _ => "new-window",
        }
    }

    pub fn effective_enabled_dock_widget_ids(&self) -> Option<&[String]> {
        self.enabled_dock_widget_ids.as_deref()
    }

    pub fn effective_notification_mode(&self) -> &'static str {
        if self.notification_mode == "aurora-mirror" {
            "aurora-mirror"
        } else {
            "windows-native"
        }
    }

    pub fn effective_shell_architecture(&self) -> &'static str {
        match self.shell_architecture.trim().to_ascii_lowercase().as_str() {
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
        }
    }

    pub fn effective_island_style(&self) -> &'static str {
        match self.island_style.trim().to_ascii_lowercase().as_str() {
            "mac-notch" | "compact-notch" => "mac-notch",
            "twin-split" => "twin-split",
            "horizon-bar" | "glass-bar" => "horizon-bar",
            "nothing-glyph" | "hardware-pod" => "nothing-glyph",
            "orbital-ring" | "orbital-halo" => "orbital-ring",
            "studio-strip" => "studio-strip",
            "stealth-horizon" | "edge-horizon" => "stealth-horizon",
            _ => "liquid-pill",
        }
    }

    pub fn effective_island_idle_mode(&self) -> &'static str {
        match self.island_idle_mode.as_str() {
            "auto-stealth" => "auto-stealth",
            "glance-weather" => "glance-weather",
            "system-pulse" => "system-pulse",
            "minimal-brand" => "minimal-brand",
            _ => "media-ambient",
        }
    }

    pub fn effective_crown_visibility_mode(&self) -> &'static str {
        match self.crown_visibility_mode.as_str() {
            "AlertsOnly" => "AlertsOnly",
            "Hidden" => "Hidden",
            _ => "Dynamic",
        }
    }

    pub fn effective_show_dock_status(&self) -> bool {
        self.show_dock_status_cluster.unwrap_or(true)
    }

    pub fn effective_dock_hub_style(&self) -> &'static str {
        match self.dock_hub_style.as_str() {
            "fan3d" => "fan3d",
            "cards" => "cards",
            "radial" => "radial",
            _ => "dendritic",
        }
    }

    pub fn effective_control_center_style(&self) -> &'static str {
        match self
            .control_center_style
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "windows-fluent" | "fluent" | "win11" | "windows11" => "windows-fluent",
            "macos-bento" | "bento" | "macos" | "modular" => "macos-bento",
            "atelier-matte" | "atelier" | "matte" | "ceramic" => "atelier-matte",
            "compact-command" | "compact" | "command" | "tactical" => "compact-command",
            _ => "aurora-glass",
        }
    }

    pub fn effective_dock_status_style(&self) -> &'static str {
        match self.dock_status_style.trim().to_ascii_lowercase().as_str() {
            "minimal-glyph" | "minimal" | "glyph" | "clean" => "minimal-glyph",
            "segmented-bento" | "bento" | "segmented" | "tiles" => "segmented-bento",
            "braun-telemetry" | "braun" | "telemetry" | "dial" => "braun-telemetry",
            "aurora-pill" | "aurora" | "pill" | "glow" => "aurora-pill",
            _ => "glass-capsule",
        }
    }

    pub fn effective_notification_toast_style(&self) -> &'static str {
        match self
            .notification_toast_style
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "porcelain-card" | "porcelain" | "editorial" | "card" => "porcelain-card",
            "minimal-ticker" | "minimal" | "ticker" | "strip" => "minimal-ticker",
            "braun-signal" | "braun" | "signal" | "industrial" => "braun-signal",
            "neon-prism" | "neon" | "prism" | "glow" => "neon-prism",
            _ => "aurora-island",
        }
    }

    pub fn effective_dock_hover_style(&self) -> &'static str {
        match self.dock_hover_style.as_str() {
            "wave" => "wave",
            "glow" => "glow",
            _ => "lift",
        }
    }

    pub fn effective_corner_radius_preset(&self) -> &'static str {
        match self.corner_radius_preset.as_str() {
            "sharp" => "sharp",
            "capsule" => "capsule",
            _ => "modern",
        }
    }

    pub fn effective_dock_start_style(&self) -> &'static str {
        match self.dock_start_style.as_str() {
            "capsule" => "capsule",
            _ => "icon",
        }
    }

    pub fn effective_dock_silhouette(&self) -> &'static str {
        match self.dock_silhouette.as_str() {
            "floating" => "floating",
            "islands" => "islands",
            "minimal-rail" => "minimal-rail",
            "compact" => "compact",
            _ => "fixed",
        }
    }

    pub fn effective_dock_indicator_style(&self) -> &'static str {
        match self
            .dock_indicator_style
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "dot" => "dot",
            "bar" => "bar",
            "glow" => "glow",
            "pill" | "frame" => "pill",
            _ => "pill",
        }
    }

    pub fn effective_empty_wheel_action(&self) -> &'static str {
        match self.dock_empty_wheel_action.as_str() {
            "brightness" => "brightness",
            "desktop" => "desktop",
            "media" => "media",
            "none" => "none",
            _ => "volume",
        }
    }

    pub fn effective_empty_dblclick_action(&self) -> &'static str {
        match self
            .dock_empty_dblclick_action
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "quick-wheel" => "quick-wheel",
            "task-view" => "task-view",
            "task-manager" => "task-manager",
            "settings" => "settings",
            "lock" => "lock",
            "omni" => "omni",
            "awake" => "awake",
            "none" => "none",
            _ => "show-desktop",
        }
    }

    pub fn effective_empty_midclick_action(&self) -> &'static str {
        match self
            .dock_empty_midclick_action
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "mute" => "mute",
            "quick-wheel" => "quick-wheel",
            "show-desktop" => "show-desktop",
            "mic-mute" => "mic-mute",
            "ocr" => "ocr",
            "task-view" => "task-view",
            "omni" => "omni",
            "none" => "none",
            _ => "media-play",
        }
    }

    pub fn effective_dock_mode(&self) -> &'static str {
        match self.dock_visibility_mode.as_deref() {
            Some("AlwaysVisible") => "AlwaysVisible",
            Some("SmartDodge") => "SmartDodge",
            Some("AutoHide") => "AutoHide",
            _ => {
                if self.dock_auto_hide {
                    "AutoHide"
                } else {
                    "AlwaysVisible"
                }
            }
        }
    }

    pub fn effective_reserve_pref(&self) -> bool {
        self.reserve_dock_work_area.unwrap_or(true)
    }

    pub fn effective_reserve_dock_work_area(&self) -> bool {
        self.effective_reserve_pref() && self.effective_dock_mode() == "AlwaysVisible"
    }

    pub fn effective_dock_density(&self) -> &'static str {
        match self.dock_density.as_str() {
            "Compact" => "Compact",
            "Cozy" => "Cozy",
            _ => "Standard",
        }
    }

    pub fn effective_dock_edge(&self) -> &'static str {
        match self.dock_edge.as_str() {
            "Left" => "Left",
            "Right" => "Right",
            _ => "Bottom",
        }
    }

    pub fn effective_dock_bar_layout(&self) -> &'static str {
        match self.dock_bar_layout.trim().to_ascii_lowercase().as_str() {
            "split3zone" | "split-3-zone" | "split" | "islands" => "Split3Zone",
            "fullwidth" | "full-width" | "full" | "flush" | "edge-to-edge" => "FullWidth",
            _ => "Unified",
        }
    }

    pub fn effective_snap_preset(&self) -> &'static str {
        match self.snap_zone_preset.as_str() {
            "studio3" => "studio3",
            "cols3" => "cols3",
            "grid2x2" => "grid2x2",
            _ => "code6535",
        }
    }

    pub fn theme_customization(&self, theme_id: &str) -> Option<&ThemeColorCustomization> {
        self.theme_customizations
            .as_ref()?
            .iter()
            .find_map(|(k, v)| {
                if k.eq_ignore_ascii_case(theme_id) {
                    Some(v)
                } else {
                    None
                }
            })
    }
}

/// Computes the exact pixel-flush WorkArea rectangle for Aurora's Pinned Fixed Bar
/// (Bottom 44/52/60px, Left/Right 50/58/66px at 100% scale).
pub fn compute_dock_reserved_work_area(
    monitor_bounds: PhysicalRect,
    scale_factor: f64,
    dock_edge: &str,
    dock_scale_percent: i32,
    reserve: bool,
    dock_density: &str,
) -> PhysicalRect {
    if !reserve || monitor_bounds.width <= 0 || monitor_bounds.height <= 0 {
        return monitor_bounds;
    }

    let dpi = scale_factor.max(1.0);
    let mul = (if dock_scale_percent <= 0 {
        100
    } else {
        dock_scale_percent
    })
    .clamp(75, 135) as f64
        / 100.0;
    let compact = dock_density.eq_ignore_ascii_case("Compact");
    let cozy = dock_density.eq_ignore_ascii_case("Cozy");

    let mut left = monitor_bounds.x;
    let top = monitor_bounds.y;
    let mut right = monitor_bounds.right();
    let mut bottom = monitor_bounds.bottom();

    if dock_edge.eq_ignore_ascii_case("Left") {
        let base = if compact {
            50.0
        } else if cozy {
            66.0
        } else {
            58.0
        };
        let inset = ((base * mul).clamp(42.0, 92.0) * dpi).round() as i32;
        left = (right - 320).min(left + inset);
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        let base = if compact {
            50.0
        } else if cozy {
            66.0
        } else {
            58.0
        };
        let inset = ((base * mul).clamp(42.0, 92.0) * dpi).round() as i32;
        right = (left + 320).max(right - inset);
    } else {
        let base = if compact {
            44.0
        } else if cozy {
            60.0
        } else {
            52.0
        };
        let inset = ((base * mul).clamp(38.0, 84.0) * dpi).round() as i32;
        bottom = (top + 240).max(bottom - inset);
    }

    PhysicalRect::new(left, top, right - left, bottom - top)
}

pub fn compute_appbar_strip_rect(
    monitor_bounds: PhysicalRect,
    scale_factor: f64,
    dock_edge: &str,
    dock_scale_percent: i32,
    dock_density: &str,
) -> PhysicalRect {
    let wa = compute_dock_reserved_work_area(
        monitor_bounds,
        scale_factor,
        dock_edge,
        dock_scale_percent,
        true,
        dock_density,
    );
    if dock_edge.eq_ignore_ascii_case("Left") {
        PhysicalRect::new(
            monitor_bounds.x,
            monitor_bounds.y,
            (wa.x - monitor_bounds.x).max(1),
            monitor_bounds.height,
        )
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        PhysicalRect::new(
            wa.right(),
            monitor_bounds.y,
            (monitor_bounds.right() - wa.right()).max(1),
            monitor_bounds.height,
        )
    } else {
        PhysicalRect::new(
            monitor_bounds.x,
            wa.bottom(),
            monitor_bounds.width,
            (monitor_bounds.bottom() - wa.bottom()).max(1),
        )
    }
}

/// Architecture-aware WorkArea reservation matching v6.0+ visual heights
/// (e.g. Linear Studio razor-thin 40px bar, Peninsula flush tab, Shelf Pedestal raised-icon clearance).
pub fn compute_dock_reserved_work_area_for_arch(
    monitor_bounds: PhysicalRect,
    scale_factor: f64,
    dock_edge: &str,
    dock_scale_percent: i32,
    reserve: bool,
    dock_density: &str,
    shell_architecture: &str,
) -> PhysicalRect {
    if !reserve || monitor_bounds.width <= 0 || monitor_bounds.height <= 0 {
        return monitor_bounds;
    }
    if !dock_edge.eq_ignore_ascii_case("Left") && !dock_edge.eq_ignore_ascii_case("Right") {
        let arch = shell_architecture.trim().to_ascii_lowercase();
        let bottom_spec: Option<(f64, f64, f64, f64, f64)> = match arch.as_str() {
            "linear-studio" => Some((36.0, 40.0, 46.0, 34.0, 72.0)),
            "peninsula-tab" | "horizon-ribbon" => Some((42.0, 48.0, 56.0, 32.0, 84.0)),
            // Icons perch -7px above the shelf ledge: +6px logical top clearance over standard (44/52/60).
            "shelf-pedestal" => Some((50.0, 58.0, 66.0, 36.0, 92.0)),
            "tri-island" | "keycap-deck" | "command-rail" => Some((50.0, 56.0, 62.0, 36.0, 88.0)),
            "magnetic-beads" | "origami-prism" | "vinyl-deck" | "aurora-halo" | "bento-bricks"
            | "leica-dial" | "kinetic-wave" => Some((50.0, 56.0, 64.0, 36.0, 88.0)),
            "floating-cards" | "neon-monorail" => Some((52.0, 58.0, 66.0, 36.0, 92.0)),
            _ => None,
        };
        if let Some((compact_h, standard_h, cozy_h, min_h, max_h)) = bottom_spec {
            let dpi = scale_factor.max(1.0);
            let mul = (if dock_scale_percent <= 0 {
                100
            } else {
                dock_scale_percent
            })
            .clamp(75, 135) as f64
                / 100.0;
            let base = if dock_density.eq_ignore_ascii_case("Compact") {
                compact_h
            } else if dock_density.eq_ignore_ascii_case("Cozy") {
                cozy_h
            } else {
                standard_h
            };
            let inset = ((base * mul).clamp(min_h, max_h) * dpi).round() as i32;
            let bottom = (monitor_bounds.y + 240).max(monitor_bounds.bottom() - inset);
            return PhysicalRect::new(
                monitor_bounds.x,
                monitor_bounds.y,
                monitor_bounds.width,
                bottom - monitor_bounds.y,
            );
        }
    }
    compute_dock_reserved_work_area(
        monitor_bounds,
        scale_factor,
        dock_edge,
        dock_scale_percent,
        reserve,
        dock_density,
    )
}

pub fn compute_appbar_strip_rect_for_arch(
    monitor_bounds: PhysicalRect,
    scale_factor: f64,
    dock_edge: &str,
    dock_scale_percent: i32,
    dock_density: &str,
    shell_architecture: &str,
) -> PhysicalRect {
    let wa = compute_dock_reserved_work_area_for_arch(
        monitor_bounds,
        scale_factor,
        dock_edge,
        dock_scale_percent,
        true,
        dock_density,
        shell_architecture,
    );
    if dock_edge.eq_ignore_ascii_case("Left") {
        PhysicalRect::new(
            monitor_bounds.x,
            monitor_bounds.y,
            (wa.x - monitor_bounds.x).max(1),
            monitor_bounds.height,
        )
    } else if dock_edge.eq_ignore_ascii_case("Right") {
        PhysicalRect::new(
            wa.right(),
            monitor_bounds.y,
            (monitor_bounds.right() - wa.right()).max(1),
            monitor_bounds.height,
        )
    } else {
        PhysicalRect::new(
            monitor_bounds.x,
            wa.bottom(),
            monitor_bounds.width,
            (monitor_bounds.bottom() - wa.bottom()).max(1),
        )
    }
}

/// Sentinel value indicating Dock icon size follows the architecture, density, and scale automatically.
pub const DOCK_ICON_SIZE_AUTO: i32 = 0;
/// Minimum explicit Dock icon size as a percentage of the current Dock thickness (`44%`).
pub const DOCK_ICON_SIZE_MIN_PERCENT: i32 = 44;
/// Maximum explicit Dock icon size as a percentage of the current Dock thickness (`92%`).
pub const DOCK_ICON_SIZE_MAX_PERCENT: i32 = 92;

/// Single-source-of-truth resolver returning `(dock_thickness_dip, icon_size_dip)` for any
/// architecture, density, scale percentage, and optional explicit icon percentage (`0` = Auto).
/// `dock_icon_size_percent` NEVER modifies `dock_thickness_dip`.
pub fn dock_resolved_dimensions_dip(
    shell_architecture: &str,
    dock_density: &str,
    dock_scale_percent: i32,
    dock_icon_size_percent: i32,
) -> (f32, f32) {
    let (heights, pad): ([f32; 3], f32) =
        match shell_architecture.trim().to_ascii_lowercase().as_str() {
            "linear-studio" | "swiss-editorial" | "cockpit-hud" => ([36.0, 40.0, 46.0], 4.0),
            "peninsula-tab" | "horizon-ribbon" | "horizon-strip" => ([42.0, 48.0, 56.0], 6.0),
            "tri-island" | "keycap-deck" | "mechanical-keycap" | "command-rail" => {
                ([50.0, 56.0, 62.0], 6.0)
            }
            "shelf-pedestal" | "podium-shelf" => ([50.0, 58.0, 66.0], 6.0),
            "magnetic-beads" | "origami-prism" | "vinyl-deck" | "vinyl-turntable"
            | "aurora-halo" | "bento-bricks" | "leica-dial" | "kinetic-wave" => {
                ([50.0, 56.0, 64.0], 6.0)
            }
            "floating-cards" | "neon-monorail" => ([52.0, 58.0, 66.0], 6.0),
            _ => ([44.0, 52.0, 60.0], 6.0),
        };
    let is_compact = dock_density.eq_ignore_ascii_case("Compact");
    let is_cozy =
        dock_density.eq_ignore_ascii_case("Cozy") || dock_density.eq_ignore_ascii_case("Relaxed");
    let base = if is_compact {
        heights[0]
    } else if is_cozy {
        heights[2]
    } else {
        heights[1]
    };
    let sm = (if dock_scale_percent <= 0 {
        100
    } else {
        dock_scale_percent
    })
    .clamp(75, 135) as f32
        / 100.0;
    let thick = (base * sm).clamp(36.0, 88.0);
    let ico = if dock_icon_size_percent <= 0 {
        (thick - pad * 2.0 - 4.0).clamp(24.0, 56.0)
    } else {
        let pct = dock_icon_size_percent
            .clamp(DOCK_ICON_SIZE_MIN_PERCENT, DOCK_ICON_SIZE_MAX_PERCENT) as f32
            / 100.0;
        let max_inside = (thick - 4.0).max(20.0);
        (thick * pct).round().clamp(16.0, max_inside)
    };
    (thick, ico)
}

/// A single Windows Jump List action, pinned item, recent item, or separator.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpListItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub target_path: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub working_dir: String,
    #[serde(default)]
    pub aumid: Option<String>,
    #[serde(default)]
    pub icon_b64: Option<String>,
    #[serde(default)]
    pub category_kind: String,
    #[serde(default)]
    pub is_separator: bool,
}

/// A Windows Jump List category (`Tasks`, `Pinned`, `Recent`, `Frequent`, or app-defined custom).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpListCategory {
    pub title: String,
    pub kind: String,
    #[serde(default)]
    pub items: Vec<JumpListItem>,
}

/// Complete resolved Jump List snapshot for one Dock application.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppJumpListSnapshot {
    pub app_id: String,
    #[serde(default)]
    pub categories: Vec<JumpListCategory>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_v2_shell_settings_deserialize_safely() {
        let raw = r#"{"dockVisibilityMode":"AlwaysVisible","dockDensity":"Compact","dockEdge":"Bottom","dockScalePercent":999,"dockOffsetPercent":-999}"#;
        let mut prefs: ShellRuntimePreferences = serde_json::from_str(raw).unwrap();
        prefs.normalize();
        assert!(prefs.effective_reserve_pref());
        assert!(prefs.effective_reserve_dock_work_area());
        assert_eq!(prefs.dock_scale_percent, 135);
        assert_eq!(prefs.dock_icon_size_percent, DOCK_ICON_SIZE_AUTO);
        assert_eq!(prefs.effective_dock_icon_size_percent(), None);
        assert_eq!(prefs.dock_offset_percent, -100);
        assert_eq!(prefs.effective_shell_architecture(), "tahoe-glass");
        assert_eq!(prefs.effective_island_style(), "liquid-pill");
        assert_eq!(prefs.effective_island_idle_mode(), "media-ambient");
        assert_eq!(prefs.effective_notification_mode(), "windows-native");
        assert!(prefs.island_bt_popin);
        assert!(prefs.island_privacy_guard);

        let mut legacy = prefs.clone();
        legacy.shell_architecture = "fluent-aurora".into();
        legacy.island_style = "compact-notch".into();
        assert_eq!(legacy.effective_shell_architecture(), "fluent-mica");
        assert_eq!(legacy.effective_island_style(), "mac-notch");
    }

    #[test]
    fn dock_icon_size_normalization_and_dimensions_are_monotonic() {
        let (thick_auto, ico_auto) =
            dock_resolved_dimensions_dip("tahoe-glass", "Standard", 100, 0);
        assert!((thick_auto - 52.0).abs() < 0.01);
        assert!((ico_auto - 36.0).abs() < 0.01);

        let mut prev_ico = 0.0_f32;
        for pct in [44, 50, 66, 78, 90, 92] {
            let (t, i) = dock_resolved_dimensions_dip("tahoe-glass", "Standard", 100, pct);
            assert!(
                (t - thick_auto).abs() < 0.01,
                "thickness must stay invariant for pct={pct}: {t} != {thick_auto}"
            );
            assert!(
                i > prev_ico,
                "expected monotonic icon for pct={pct}: {i} <= {prev_ico}"
            );
            assert!((16.0..=(t - 4.0)).contains(&i));
            prev_ico = i;
        }

        let mut hi = ShellRuntimePreferences {
            dock_icon_size_percent: 999,
            ..Default::default()
        };
        hi.normalize();
        assert_eq!(hi.dock_icon_size_percent, DOCK_ICON_SIZE_MAX_PERCENT);
        assert_eq!(hi.effective_dock_icon_size_percent(), Some(92));

        let mut lo = ShellRuntimePreferences {
            dock_icon_size_percent: 5,
            ..Default::default()
        };
        lo.normalize();
        assert_eq!(lo.dock_icon_size_percent, DOCK_ICON_SIZE_MIN_PERCENT);
        assert_eq!(lo.effective_dock_icon_size_percent(), Some(44));

        let mut neg = ShellRuntimePreferences {
            dock_icon_size_percent: -12,
            ..Default::default()
        };
        neg.normalize();
        assert_eq!(neg.dock_icon_size_percent, DOCK_ICON_SIZE_AUTO);
        assert_eq!(neg.effective_dock_icon_size_percent(), None);
    }

    #[test]
    fn all_v8_architectures_and_8_island_styles_resolve_cleanly() {
        let mut p = ShellRuntimePreferences::default();
        for arch in [
            "tahoe-glass",
            "nothing-hardware",
            "linear-studio",
            "vision-orb",
            "arc-split",
            "braun-atelier",
            "swiss-editorial",
            "cockpit-hud",
            "fluent-mica",
            "zen-ghost",
        ] {
            p.shell_architecture = arch.into();
            assert_eq!(p.effective_shell_architecture(), arch);
        }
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
            p.island_style = isl.into();
            assert_eq!(p.effective_island_style(), isl);
        }
        for (legacy_in, canonical) in [
            ("compact-notch", "mac-notch"),
            ("glass-bar", "horizon-bar"),
            ("hardware-pod", "nothing-glyph"),
            ("orbital-halo", "orbital-ring"),
            ("edge-horizon", "stealth-horizon"),
        ] {
            p.island_style = legacy_in.into();
            assert_eq!(p.effective_island_style(), canonical);
        }
    }

    #[test]
    fn fixed_bar_work_area_matches_44_52_60_exact_pixels() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area(mon, 1.0, "Bottom", 100, true, "Compact")
                    .bottom(),
            44
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area(mon, 1.0, "Bottom", 100, true, "Standard")
                    .bottom(),
            52
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area(mon, 1.0, "Bottom", 100, true, "Cozy").bottom(),
            60
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area(mon, 1.25, "Bottom", 100, true, "Compact")
                    .bottom(),
            55
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Standard",
                    "linear-studio"
                )
                .bottom(),
            40
        );
    }

    #[test]
    fn legacy_v4_desktop_widget_without_skin_deserializes_cleanly() {
        let raw = r#"{"id":"w-1","kind":"clock","variant":"minimal","size":"M","x":-320,"y":48}"#;
        let w: DesktopWidgetInstance = serde_json::from_str(raw).unwrap();
        assert_eq!(w.skin, "glass");
        assert_eq!(w.variant, "minimal");
        assert_eq!(w.size, "M");
        assert_eq!(w.photo_path, None);
    }

    #[test]
    fn widget_id_validation_sanitization_and_curated_migration() {
        assert_eq!(SUPPORTED_DESKTOP_WIDGET_KINDS.len(), 23);
        assert_eq!(SUPPORTED_DOCK_WIDGET_KINDS.len(), 16);

        let defaults = default_desktop_widgets();
        assert_eq!(defaults.len(), 2);
        assert!(defaults
            .iter()
            .any(|w| w.kind == "media" && w.variant == "default"));

        for (kind, variant) in [
            ("media", "default"),
            ("media", "vinyl"),
            ("media", "artwork-hero"),
            ("media", "minimal-wave"),
            ("media", "cassette"),
            ("clock", "default"),
            ("clock", "analog"),
            ("clock", "word-clock"),
            ("clock", "flip"),
            ("weather", "default"),
            ("weather", "compact"),
            ("system", "default"),
            ("system", "rings"),
            ("world-clock-desk", "default"),
            ("storage-desk", "default"),
            ("network-desk", "default"),
            ("habits-desk", "default"),
        ] {
            let mut inst = DesktopWidgetInstance {
                id: format!("w-{kind}-{variant}"),
                kind: kind.into(),
                variant: variant.into(),
                skin: "clear-crystal".into(),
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
            };
            inst.normalize();
            assert!(inst.is_supported_kind(), "{kind} must be supported");
            assert_eq!(inst.variant, variant);
        }

        assert!(validate_widget_id("w-clock-1"));
        assert!(validate_widget_id("A_Z_09-abc"));
        assert!(!validate_widget_id(""));
        assert!(!validate_widget_id(&"a".repeat(65)));
        assert!(!validate_widget_id("bad<script>"));
        assert!(!validate_widget_id("../evil"));

        assert_eq!(sanitize_widget_id("w-clock-1", 0), "w-clock-1");
        let s1 = sanitize_widget_id("<script>alert(1)</script>", 3);
        assert!(validate_widget_id(&s1));
        assert_eq!(sanitize_widget_id("!!@@##", 7), "w-7");
        let s_long = sanitize_widget_id(&"x".repeat(100), 1);
        assert_eq!(s_long.len(), 64);
        assert!(validate_widget_id(&s_long));

        for dock_kind in [
            "clock",
            "media",
            "volume-slider",
            "brightness-slider",
            "mic-privacy",
            "desktops",
            "weather",
            "ai-quota",
            "battery",
            "system",
            "network",
            "pomodoro",
            "market",
            "clipboard",
            "quick-tools",
            "keyboard-layout",
        ] {
            assert!(is_supported_dock_widget_kind(dock_kind));
        }
        assert!(!is_supported_dock_widget_kind("evil-widget"));

        assert_eq!(
            migrate_legacy_widget_kind("studio-strip", ""),
            Some(("media", Some("studio-strip")))
        );
        assert_eq!(
            migrate_legacy_widget_kind("world-clock", ""),
            Some(("clock", Some("world-clock")))
        );
        assert_eq!(
            migrate_legacy_widget_kind("forecast-strip", ""),
            Some(("weather", Some("forecast-strip")))
        );
        assert_eq!(
            migrate_legacy_widget_kind("habit-ring", ""),
            Some(("focus-rings", Some("compact")))
        );
        assert_eq!(
            migrate_legacy_widget_kind("pomodoro-studio", ""),
            Some(("pomodoro", None))
        );
        assert_eq!(
            migrate_legacy_widget_kind("currency-ticker", ""),
            Some(("market", None))
        );
        assert_eq!(
            migrate_legacy_widget_kind("quick-note", ""),
            Some(("notes", None))
        );
        assert_eq!(
            migrate_legacy_widget_kind("focus", ""),
            Some(("focus-rings", None))
        );
        assert_eq!(
            migrate_legacy_widget_kind("storage-net", ""),
            Some(("system", Some("cockpit")))
        );
        assert_eq!(migrate_legacy_widget_kind("quote", ""), None);
        assert_eq!(migrate_legacy_widget_kind("unknown-kind", ""), None);

        for kind in SUPPORTED_DESKTOP_WIDGET_KINDS {
            assert_eq!(migrate_legacy_widget_kind(kind, ""), Some((*kind, None)));
            let mut w = DesktopWidget {
                id: format!("w-{kind}"),
                kind: format!("  {}  ", kind.to_uppercase()),
                variant: String::new(),
                skin: "invalid-skin".into(),
                size: "xl".into(),
                x: -9999,
                y: -50,
                opacity: Some(0.10),
                accent_hex: Some("not-a-hex".into()),
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: Some("  Lansman  ".into()),
                countdown_date: Some("  2027-01-01  ".into()),
            };
            w.normalize();
            assert!(w.is_supported_kind(), "{kind} should be supported");
            assert_eq!(w.kind, *kind);
            assert_eq!(w.size, "M");
            assert_eq!(w.x, -3800);
            assert_eq!(w.y, 8);
            assert_eq!(w.opacity, Some(0.45));
            assert_eq!(w.accent_hex, None);
            assert_eq!(w.countdown_title.as_deref(), Some("Lansman"));
            assert_eq!(w.countdown_date.as_deref(), Some("2027-01-01"));
        }
    }

    #[test]
    fn runtime_preferences_map_legacy_frame_indicator_and_weather_defaults() {
        let mut prefs: ShellRuntimePreferences =
            serde_json::from_str(r#"{"dockIndicatorStyle":"frame"}"#).unwrap();
        assert_eq!(prefs.effective_dock_indicator_style(), "pill");
        prefs.normalize();
        assert_eq!(prefs.dock_indicator_style, "pill");
        assert_eq!(prefs.weather_city, "İstanbul");
        assert!((prefs.weather_lat - 41.01).abs() < 1e-6);
        assert!((prefs.weather_lon - 28.97).abs() < 1e-6);

        let custom: ShellRuntimePreferences = serde_json::from_str(
            r#"{"weatherCity":"Ankara","weatherLat":39.93,"weatherLon":32.86}"#,
        )
        .unwrap();
        assert_eq!(custom.weather_city, "Ankara");
        assert!((custom.weather_lat - 39.93).abs() < 1e-6);
        assert!((custom.weather_lon - 32.86).abs() < 1e-6);

        let mode_roundtrip: SnipMode =
            serde_json::from_str(&serde_json::to_string(&SnipMode::GifRegion).unwrap()).unwrap();
        assert_eq!(mode_roundtrip, SnipMode::GifRegion);
    }

    #[test]
    fn daily_brief_quick_tools_and_v81_variants_normalize_cleanly() {
        let mut brief = DesktopWidget {
            id: "w-brief".into(),
            kind: "  DAILY-BRIEF ".into(),
            variant: "default".into(),
            skin: "ACRYLIC".into(),
            size: "M".into(),
            x: -352,
            y: 48,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        };
        brief.normalize();
        assert!(brief.is_supported_kind());
        assert_eq!(brief.kind, "daily-brief");
        assert_eq!(brief.variant, "brief");
        assert_eq!(brief.skin, "acrylic");

        for (kind, variant) in [
            ("clock", "editorial-hero"),
            ("clock", "swiss-chrono"),
            ("weather", "atmospheric"),
            ("battery", "multi-ring"),
            ("system", "cockpit"),
        ] {
            let mut w = DesktopWidget {
                id: format!("w-{variant}"),
                kind: kind.into(),
                variant: format!("  {}  ", variant.to_uppercase()),
                skin: "glass".into(),
                size: "M".into(),
                x: -352,
                y: 48,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            };
            w.normalize();
            assert!(w.is_supported_kind());
            assert_eq!(w.variant, variant);
        }

        let mut qt = DockWidgetConfig {
            id: "dw-quick-tools".into(),
            kind: " Quick-Tools ".into(),
            slot: String::new(),
            zone: "after-apps".into(),
            order: 0,
            variant: String::new(),
            size: "normal".into(),
            style_mode: "invalid-style".into(),
            wheel_action: "default".into(),
            enabled: true,
        };
        qt.normalize();
        assert!(qt.is_supported_kind());
        assert_eq!(qt.kind, "quick-tools");
        assert_eq!(qt.variant, "strip");
        assert_eq!(qt.style_mode, "clean");
        assert_eq!(qt.slot, "right");

        let mut clk = DockWidgetConfig {
            id: "dw-clock".into(),
            kind: "clock".into(),
            slot: "right".into(),
            zone: "far-right".into(),
            order: 0,
            variant: " Editorial-2Line ".into(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
            enabled: true,
        };
        clk.normalize();
        assert_eq!(clk.variant, "editorial-2line");
        assert!(default_dock_widgets()
            .iter()
            .any(|w| w.kind == "quick-tools"));
        assert!(default_dock_widgets()
            .iter()
            .any(|w| w.kind == "keyboard-layout"));

        let mut kb = DockWidgetConfig {
            id: "dw-keyboard".into(),
            kind: " Keyboard-Layout ".into(),
            slot: String::new(),
            zone: "far-right".into(),
            order: 3,
            variant: String::new(),
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: " Keyboard ".into(),
            enabled: true,
        };
        kb.normalize();
        assert!(kb.is_supported_kind());
        assert_eq!(kb.kind, "keyboard-layout");
        assert_eq!(kb.variant, "pill");
        assert_eq!(kb.wheel_action, "keyboard");
    }

    #[test]
    fn left_and_right_dock_edges_reserve_work_area_accurately() {
        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        let left_wa = compute_dock_reserved_work_area(mon, 1.0, "Left", 100, true, "Standard");
        assert!(left_wa.x > mon.x);
        assert_eq!(left_wa.right(), mon.right());
        assert_eq!(left_wa.height, mon.height);

        let right_wa = compute_dock_reserved_work_area(mon, 1.0, "Right", 100, true, "Standard");
        assert_eq!(right_wa.x, mon.x);
        assert!(right_wa.right() < mon.right());
        assert_eq!(right_wa.height, mon.height);
    }

    #[test]
    fn workspace_profile_and_weather_snapshot_new_fields_deserialize_compatibly() {
        let legacy_profile: WorkspaceProfile = serde_json::from_str(
            r#"{"id":"p1","name":"Test","themeId":"aurora-glass-dark","focusModeEnabled":true}"#,
        )
        .unwrap();
        assert_eq!(legacy_profile.dock_mode, None);
        assert_eq!(legacy_profile.widgets_enabled, None);

        let full_profile: WorkspaceProfile = serde_json::from_str(
            r#"{"id":"p2","name":"Focus","themeId":"mono-matrix-dark","focusModeEnabled":true,"dockMode":"AutoHide","widgetsEnabled":false}"#,
        )
        .unwrap();
        assert_eq!(full_profile.dock_mode.as_deref(), Some("AutoHide"));
        assert_eq!(full_profile.widgets_enabled, Some(false));

        let legacy_weather: WeatherSnapshot = serde_json::from_str(
            r#"{"city":"İstanbul","tempC":21.5,"conditionTr":"Açık","valid":true}"#,
        )
        .unwrap();
        assert_eq!(legacy_weather.feels_like_c, None);
        assert!(legacy_weather.hourly_forecast.is_empty());

        let prefs: ShellRuntimePreferences = serde_json::from_str("{}").unwrap();
        assert!(prefs.muted_notification_apps.is_empty());
        assert!(prefs.widgets_snap_grid);
        assert_eq!(prefs.widgets_monitor_id, "");
    }

    #[test]
    fn retired_architectures_migrate_canonically_and_widgets_monitor_id_defaults() {
        let mut defaults = ShellRuntimePreferences::default();
        assert_eq!(defaults.widgets_monitor_id, "");
        defaults.widgets_monitor_id = "  \\\\.\\DISPLAY2  ".into();
        defaults.normalize();
        assert_eq!(defaults.widgets_monitor_id, "\\\\.\\DISPLAY2");

        let from_empty: ShellRuntimePreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(from_empty.widgets_monitor_id, "");

        for (retired, canonical) in [
            ("nothing-hardware", "braun-atelier"),
            ("vision-orb", "tahoe-glass"),
            ("swiss-editorial", "linear-studio"),
            ("cockpit-hud", "linear-studio"),
            ("  NOTHING-HARDWARE  ", "braun-atelier"),
        ] {
            let mut prefs = ShellRuntimePreferences {
                shell_architecture: retired.into(),
                ..Default::default()
            };
            prefs.normalize();
            assert_eq!(
                prefs.shell_architecture, canonical,
                "failed migration for {retired}"
            );
            assert_eq!(prefs.effective_shell_architecture(), canonical);
        }

        for curated in [
            "tahoe-glass",
            "linear-studio",
            "arc-split",
            "braun-atelier",
            "fluent-mica",
            "zen-ghost",
            "tri-island",
            "shelf-pedestal",
            "peninsula-tab",
            "keycap-deck",
            "command-rail",
            "magnetic-beads",
            "origami-prism",
            "vinyl-deck",
            "horizon-ribbon",
            "aurora-halo",
            "bento-bricks",
            "leica-dial",
            "kinetic-wave",
            "floating-cards",
            "neon-monorail",
        ] {
            let mut prefs = ShellRuntimePreferences {
                shell_architecture: curated.into(),
                ..Default::default()
            };
            prefs.normalize();
            assert_eq!(prefs.shell_architecture, curated);
            assert_eq!(prefs.effective_shell_architecture(), curated);
        }
    }

    #[test]
    fn new_architectures_reserve_exact_work_area_heights() {
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        // peninsula-tab: flush bottom (42 / 48 / 56) scaled by scale * dpi
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Compact",
                    "peninsula-tab"
                )
                .bottom(),
            42
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Standard",
                    "peninsula-tab"
                )
                .bottom(),
            48
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Cozy",
                    "peninsula-tab"
                )
                .bottom(),
            56
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.25,
                    "Bottom",
                    100,
                    true,
                    "Standard",
                    "peninsula-tab"
                )
                .bottom(),
            60
        );

        // shelf-pedestal: +6px logical top clearance over standard (44/52/60 -> 50/58/66)
        for (density, expected_delta) in [("Compact", 50), ("Standard", 58), ("Cozy", 66)] {
            let std_inset = mon.bottom()
                - compute_dock_reserved_work_area(mon, 1.0, "Bottom", 100, true, density).bottom();
            let shelf_inset = mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    density,
                    "shelf-pedestal",
                )
                .bottom();
            assert_eq!(shelf_inset, expected_delta);
            assert_eq!(shelf_inset - std_inset, 6);
        }

        // tri-island, keycap-deck, command-rail: balanced floating work-area (50/56/62)
        for arch in ["tri-island", "keycap-deck", "command-rail"] {
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Compact", arch
                    )
                    .bottom(),
                50
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Standard", arch
                    )
                    .bottom(),
                56
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Cozy", arch
                    )
                    .bottom(),
                62
            );
        }

        // reserve=false or Left/Right edge respects existing behavior
        assert_eq!(
            compute_dock_reserved_work_area_for_arch(
                mon,
                1.0,
                "Bottom",
                100,
                false,
                "Standard",
                "peninsula-tab"
            ),
            mon
        );
        assert_eq!(
            compute_dock_reserved_work_area_for_arch(
                mon,
                1.0,
                "Left",
                100,
                true,
                "Standard",
                "shelf-pedestal"
            )
            .x - mon.x,
            58
        );
    }

    #[test]
    fn all_21_canonical_architectures_normalize_and_reserve_valid_work_areas() {
        let canonical = [
            "tahoe-glass",
            "linear-studio",
            "arc-split",
            "braun-atelier",
            "fluent-mica",
            "zen-ghost",
            "tri-island",
            "shelf-pedestal",
            "peninsula-tab",
            "keycap-deck",
            "command-rail",
            "magnetic-beads",
            "origami-prism",
            "vinyl-deck",
            "horizon-ribbon",
            "aurora-halo",
            "bento-bricks",
            "leica-dial",
            "kinetic-wave",
            "floating-cards",
            "neon-monorail",
        ];
        assert_eq!(canonical.len(), 21);

        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        for arch in canonical {
            let mut prefs = ShellRuntimePreferences {
                shell_architecture: format!("  {}  ", arch.to_ascii_uppercase()),
                ..Default::default()
            };
            prefs.normalize();
            assert_eq!(prefs.shell_architecture, arch);
            assert_eq!(prefs.effective_shell_architecture(), arch);

            for density in ["Compact", "Standard", "Cozy"] {
                let wa = compute_dock_reserved_work_area_for_arch(
                    mon, 1.0, "Bottom", 100, true, density, arch,
                );
                let inset = mon.bottom() - wa.bottom();
                assert!(
                    (36..=88).contains(&inset),
                    "unexpected inset {inset} for {arch} ({density})"
                );
            }
        }

        // horizon-ribbon: slim pinned ribbon (42 / 48 / 56) scaled cleanly
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Compact",
                    "horizon-ribbon"
                )
                .bottom(),
            42
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Standard",
                    "horizon-ribbon"
                )
                .bottom(),
            48
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.0,
                    "Bottom",
                    100,
                    true,
                    "Cozy",
                    "horizon-ribbon"
                )
                .bottom(),
            56
        );
        assert_eq!(
            mon.bottom()
                - compute_dock_reserved_work_area_for_arch(
                    mon,
                    1.25,
                    "Bottom",
                    100,
                    true,
                    "Standard",
                    "horizon-ribbon"
                )
                .bottom(),
            60
        );

        // magnetic-beads, origami-prism, vinyl-deck, aurora-halo, bento-bricks, leica-dial, kinetic-wave: balanced floating (50 / 56 / 64)
        for arch in [
            "magnetic-beads",
            "origami-prism",
            "vinyl-deck",
            "aurora-halo",
            "bento-bricks",
            "leica-dial",
            "kinetic-wave",
        ] {
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Compact", arch
                    )
                    .bottom(),
                50
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Standard", arch
                    )
                    .bottom(),
                56
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Cozy", arch
                    )
                    .bottom(),
                64
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.25, "Bottom", 100, true, "Standard", arch
                    )
                    .bottom(),
                70
            );
        }

        // floating-cards, neon-monorail: comfortable clearance (52 / 58 / 66)
        for arch in ["floating-cards", "neon-monorail"] {
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Compact", arch
                    )
                    .bottom(),
                52
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Standard", arch
                    )
                    .bottom(),
                58
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.0, "Bottom", 100, true, "Cozy", arch
                    )
                    .bottom(),
                66
            );
            assert_eq!(
                mon.bottom()
                    - compute_dock_reserved_work_area_for_arch(
                        mon, 1.25, "Bottom", 100, true, "Standard", arch
                    )
                    .bottom(),
                73
            );
        }
    }

    #[test]
    fn jump_list_models_serialize_in_camel_case_and_roundtrip() {
        let snap = AppJumpListSnapshot {
            app_id: "MSEdge".into(),
            categories: vec![JumpListCategory {
                title: "Görevler".into(),
                kind: "tasks".into(),
                items: vec![JumpListItem {
                    id: "jl-0".into(),
                    title: "Yeni pencere".into(),
                    target_path: r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
                        .into(),
                    arguments: "--new-window".into(),
                    working_dir: String::new(),
                    aumid: Some("MSEdge".into()),
                    icon_b64: Some("iVBOR".into()),
                    category_kind: "tasks".into(),
                    is_separator: false,
                }],
            }],
        };
        let json = serde_json::to_string(&snap).unwrap();
        assert!(json.contains("\"appId\":\"MSEdge\""));
        assert!(json.contains("\"targetPath\""));
        assert!(json.contains("\"workingDir\""));
        assert!(json.contains("\"iconB64\""));
        assert!(json.contains("\"categoryKind\""));
        assert!(json.contains("\"isSeparator\":false"));
        let roundtrip: AppJumpListSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, snap);
    }

    #[test]
    fn v9_studio_persistence_fields_default_normalize_and_roundtrip() {
        // Legacy empty JSON must deserialize with exact backward-compatible v9.0 defaults.
        let from_legacy: ShellRuntimePreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(from_legacy.active_theme_id, None);
        assert_eq!(from_legacy.material_override, None);
        assert_eq!(from_legacy.blur_sigma_override, None);
        assert_eq!(from_legacy.surface_opacity_override, None);
        assert_eq!(from_legacy.icon_look, "original");
        assert_eq!(from_legacy.app_midclick_action, "new-window");
        assert!(from_legacy.island_hover_open);
        assert_eq!(from_legacy.enabled_dock_widget_ids, None);
        assert!(!from_legacy.auto_sync_theme_wallpaper);
        assert_eq!(from_legacy.saved_original_wallpaper_path, None);
        assert!(from_legacy.sync_theme_to_widgets);
        assert!((from_legacy.theme_contrast_boost - 0.0).abs() < 1e-6);

        // Out-of-range, dirty, and non-finite inputs normalize cleanly.
        let mut prefs = ShellRuntimePreferences {
            active_theme_id: Some("  obsidian-pro-dark  ".into()),
            material_override: Some("  LIQUID-GLASS ".into()),
            blur_sigma_override: Some(99.5),
            surface_opacity_override: Some(0.05),
            icon_look: "  SQUIRCLE ".into(),
            app_midclick_action: " Toggle-Minimize ".into(),
            island_hover_open: false,
            enabled_dock_widget_ids: Some(vec![
                " dw-clock ".into(),
                "".into(),
                "dw-media".into(),
                "dw-clock".into(),
            ]),
            auto_sync_theme_wallpaper: true,
            saved_original_wallpaper_path: Some(r"  C:\Users\Test\wall.jpg  ".into()),
            sync_theme_to_widgets: false,
            theme_contrast_boost: 1.75,
            ..Default::default()
        };
        prefs.normalize();
        assert_eq!(prefs.active_theme_id.as_deref(), Some("obsidian-pro-dark"));
        assert_eq!(prefs.effective_active_theme_id(), Some("obsidian-pro-dark"));
        assert_eq!(prefs.material_override.as_deref(), Some("liquid-glass"));
        assert_eq!(prefs.effective_material_override(), Some("liquid-glass"));
        assert_eq!(prefs.blur_sigma_override, Some(32.0));
        assert_eq!(prefs.effective_blur_sigma_override(), Some(32.0));
        assert_eq!(prefs.surface_opacity_override, Some(0.25));
        assert_eq!(prefs.effective_surface_opacity_override(), Some(0.25));
        assert_eq!(prefs.icon_look, "squircle");
        assert_eq!(prefs.effective_icon_look(), "squircle");
        assert_eq!(prefs.app_midclick_action, "toggle-minimize");
        assert_eq!(prefs.effective_app_midclick_action(), "toggle-minimize");
        assert!(!prefs.island_hover_open);
        assert_eq!(
            prefs.effective_enabled_dock_widget_ids(),
            Some(&["dw-clock".to_string(), "dw-media".to_string()][..])
        );
        assert!(prefs.auto_sync_theme_wallpaper);
        assert_eq!(
            prefs.saved_original_wallpaper_path.as_deref(),
            Some(r"C:\Users\Test\wall.jpg")
        );
        assert!(!prefs.sync_theme_to_widgets);
        assert!((prefs.theme_contrast_boost - 1.0).abs() < 1e-6);
        assert!((prefs.effective_theme_contrast_boost() - 1.0).abs() < 1e-6);

        let json = serde_json::to_string(&prefs).unwrap();
        assert!(json.contains("\"activeThemeId\":\"obsidian-pro-dark\""));
        assert!(json.contains("\"materialOverride\":\"liquid-glass\""));
        assert!(json.contains("\"blurSigmaOverride\":32.0"));
        assert!(json.contains("\"surfaceOpacityOverride\":0.25"));
        assert!(json.contains("\"iconLook\":\"squircle\""));
        assert!(json.contains("\"appMidclickAction\":\"toggle-minimize\""));
        assert!(json.contains("\"islandHoverOpen\":false"));
        assert!(json.contains("\"enabledDockWidgetIds\":[\"dw-clock\",\"dw-media\"]"));
        assert!(json.contains("\"autoSyncThemeWallpaper\":true"));
        assert!(json.contains("\"savedOriginalWallpaperPath\":"));
        assert!(json.contains("\"syncThemeToWidgets\":false"));
        assert!(json.contains("\"themeContrastBoost\":1.0"));
        let roundtrip: ShellRuntimePreferences = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, prefs);

        // Invalid values fall back cleanly and NaN/Inf clear to None/0.0.
        let mut invalid = ShellRuntimePreferences {
            active_theme_id: Some("   ".into()),
            material_override: Some("unsupported-material".into()),
            blur_sigma_override: Some(f32::NAN),
            surface_opacity_override: Some(f32::INFINITY),
            icon_look: "not-a-look".into(),
            app_midclick_action: "explode".into(),
            enabled_dock_widget_ids: Some(vec![]),
            saved_original_wallpaper_path: Some("   \t  ".into()),
            theme_contrast_boost: f32::NAN,
            ..Default::default()
        };
        invalid.normalize();
        assert_eq!(invalid.active_theme_id, None);
        assert_eq!(invalid.material_override, None);
        assert_eq!(invalid.blur_sigma_override, None);
        assert_eq!(invalid.surface_opacity_override, None);
        assert_eq!(invalid.icon_look, "original");
        assert_eq!(invalid.app_midclick_action, "new-window");
        assert_eq!(invalid.enabled_dock_widget_ids, Some(vec![]));
        assert_eq!(invalid.saved_original_wallpaper_path, None);
        assert!((invalid.theme_contrast_boost - 0.0).abs() < 1e-6);

        let mut negative_boost = ShellRuntimePreferences {
            theme_contrast_boost: -0.5,
            ..Default::default()
        };
        negative_boost.normalize();
        assert!((negative_boost.theme_contrast_boost - 0.0).abs() < 1e-6);

        // All documented material, icon_look, and app_midclick_action variants round-trip.
        for mat in [
            "clear-crystal",
            "liquid-glass",
            "frosted-mica",
            "porcelain-matte",
            "oled-ink",
        ] {
            let p = ShellRuntimePreferences {
                material_override: Some(mat.into()),
                ..Default::default()
            };
            assert_eq!(p.effective_material_override(), Some(mat));
        }
        for look in [
            "original",
            "liquid-glass",
            "frosted",
            "monochrome",
            "squircle",
            "minimal-line",
        ] {
            let p = ShellRuntimePreferences {
                icon_look: look.into(),
                ..Default::default()
            };
            assert_eq!(p.effective_icon_look(), look);
        }
        for action in ["new-window", "close-window", "toggle-minimize", "none"] {
            let p = ShellRuntimePreferences {
                app_midclick_action: action.into(),
                ..Default::default()
            };
            assert_eq!(p.effective_app_midclick_action(), action);
        }
        for action in ["task-manager", "settings", "show-desktop", "omni", "none"] {
            let p = ShellRuntimePreferences {
                dock_empty_dblclick_action: format!("  {}  ", action.to_uppercase()),
                ..Default::default()
            };
            assert_eq!(p.effective_empty_dblclick_action(), action);
        }
        for action in ["omni", "media-play", "mute", "none"] {
            let p = ShellRuntimePreferences {
                dock_empty_midclick_action: format!("  {}  ", action.to_uppercase()),
                ..Default::default()
            };
            assert_eq!(p.effective_empty_midclick_action(), action);
        }
    }

    #[test]
    fn desktop_v9_skins_and_dock_widget_variants_survive_normalize() {
        for skin in [
            "clear-crystal",
            "liquid-glass",
            "porcelain-matte",
            "frameless",
            "hardware-dial",
            "neon-hud",
            "glass",
            "neoglass",
            "acrylic",
            "braun",
            "matrix",
            "editorial",
        ] {
            let mut w = DesktopWidgetInstance {
                id: format!("w-{skin}"),
                kind: "notes".into(),
                variant: "glass".into(),
                skin: format!("  {}  ", skin.to_uppercase()),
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
            };
            w.normalize();
            assert_eq!(w.skin, skin, "skin `{skin}` must survive normalize()");
        }

        for (kind, variant) in [
            ("brightness-slider", "default"),
            ("brightness-slider", "compact"),
            ("brightness-slider", "pill"),
            ("volume-slider", "pill"),
            ("clock", "seconds"),
            ("clock", "minimal"),
            ("clock", "large"),
            ("media", "controls"),
            ("system", "sparkline"),
            ("battery", "bar"),
            ("weather", "compact"),
            ("mic-privacy", "compact"),
            ("quick-tools", "compact"),
            ("ai-quota", "compact"),
        ] {
            let mut dw = DockWidgetConfig {
                id: format!("dw-{kind}"),
                kind: kind.into(),
                slot: "right".into(),
                zone: "far-right".into(),
                order: 0,
                variant: format!(" {} ", variant.to_uppercase()),
                size: "normal".into(),
                style_mode: "clean".into(),
                wheel_action: "default".into(),
                enabled: true,
            };
            dw.normalize();
            assert_eq!(
                dw.variant, variant,
                "dock widget `{kind}` variant `{variant}` must survive normalize()"
            );
        }
    }

    #[test]
    fn effective_dock_bar_layout_preserves_fullwidth_split3zone_and_unified_aliases() {
        assert_eq!(
            ShellRuntimePreferences::default().effective_dock_bar_layout(),
            "Split3Zone"
        );

        for (raw, expected) in [
            ("FullWidth", "FullWidth"),
            ("fullwidth", "FullWidth"),
            ("full-width", "FullWidth"),
            ("  FULL-WIDTH  ", "FullWidth"),
            ("full", "FullWidth"),
            ("flush", "FullWidth"),
            ("edge-to-edge", "FullWidth"),
            ("Split3Zone", "Split3Zone"),
            ("split3zone", "Split3Zone"),
            ("split-3-zone", "Split3Zone"),
            ("split", "Split3Zone"),
            ("islands", "Split3Zone"),
            ("Unified", "Unified"),
            ("unified", "Unified"),
            ("Centered", "Unified"),
            ("centered", "Unified"),
            ("single", "Unified"),
            ("divided", "Unified"),
            ("", "Unified"),
            ("unknown-layout", "Unified"),
        ] {
            let prefs = ShellRuntimePreferences {
                dock_bar_layout: raw.into(),
                ..Default::default()
            };
            assert_eq!(
                prefs.effective_dock_bar_layout(),
                expected,
                "effective_dock_bar_layout failed for `{raw}`"
            );
        }
    }

    #[test]
    fn control_center_style_defaults_serde_fallback_and_aliases_normalize() {
        assert_eq!(
            ShellRuntimePreferences::default().effective_control_center_style(),
            "aurora-glass"
        );
        let from_empty: ShellRuntimePreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(from_empty.control_center_style, "aurora-glass");
        for (raw, expected) in [
            ("aurora-glass", "aurora-glass"),
            ("windows-fluent", "windows-fluent"),
            ("WIN11", "windows-fluent"),
            ("fluent", "windows-fluent"),
            ("macos-bento", "macos-bento"),
            ("bento", "macos-bento"),
            ("atelier-matte", "atelier-matte"),
            ("ceramic", "atelier-matte"),
            ("compact-command", "compact-command"),
            ("tactical", "compact-command"),
            ("unknown-style", "aurora-glass"),
        ] {
            let mut prefs = ShellRuntimePreferences {
                control_center_style: raw.into(),
                ..Default::default()
            };
            prefs.normalize();
            assert_eq!(prefs.control_center_style, expected, "alias `{raw}`");
        }
    }

    #[test]
    fn dock_status_and_toast_styles_defaults_serde_fallback_and_aliases_normalize() {
        let def = ShellRuntimePreferences::default();
        assert_eq!(def.effective_dock_status_style(), "glass-capsule");
        assert_eq!(def.effective_notification_toast_style(), "aurora-island");

        let from_empty: ShellRuntimePreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(from_empty.dock_status_style, "glass-capsule");
        assert_eq!(from_empty.notification_toast_style, "aurora-island");

        for (raw, expected) in [
            ("glass-capsule", "glass-capsule"),
            ("minimal-glyph", "minimal-glyph"),
            ("minimal", "minimal-glyph"),
            ("segmented-bento", "segmented-bento"),
            ("BENTO", "segmented-bento"),
            ("braun-telemetry", "braun-telemetry"),
            ("dial", "braun-telemetry"),
            ("aurora-pill", "aurora-pill"),
            ("glow", "aurora-pill"),
            ("unknown", "glass-capsule"),
        ] {
            let mut prefs = ShellRuntimePreferences {
                dock_status_style: raw.into(),
                ..Default::default()
            };
            prefs.normalize();
            assert_eq!(prefs.dock_status_style, expected, "status alias `{raw}`");
        }

        for (raw, expected) in [
            ("aurora-island", "aurora-island"),
            ("porcelain-card", "porcelain-card"),
            ("editorial", "porcelain-card"),
            ("minimal-ticker", "minimal-ticker"),
            ("strip", "minimal-ticker"),
            ("braun-signal", "braun-signal"),
            ("industrial", "braun-signal"),
            ("neon-prism", "neon-prism"),
            ("PRISM", "neon-prism"),
            ("invalid", "aurora-island"),
        ] {
            let mut prefs = ShellRuntimePreferences {
                notification_toast_style: raw.into(),
                ..Default::default()
            };
            prefs.normalize();
            assert_eq!(
                prefs.notification_toast_style, expected,
                "toast alias `{raw}`"
            );
        }
    }
}
