//! Typed in-memory [`ShellViewModel`] consumed directly by Pure Native `aurora-ui` renderers.
//!
//! Replaces `v8.4.9`'s ~1,500 LOC JSON DTO serialization layer: every surface borrows
//! `&ShellViewModel` directly with monotonic revision tracking for zero-cost dirty invalidation.

use std::collections::{BTreeMap, HashMap};

use aurora_core::{
    AiProviderQuotaSnapshot, AppJumpListSnapshot, AudioStateSnapshot, BackgroundTrayApp,
    BluetoothBatteryDevice, ClipboardVaultEntry, CurrencyRates, DiskUsageEntry, DockAppGroup,
    DockWidgetConfig, ExternalMonitorBrightness, HardwareOsdEvent, InstalledAppEntry,
    KeyboardLayoutInfo, LanQrShareInfo, LocalAiStatusSnapshot, MarketSnapshot,
    MediaSessionSnapshot, PrivacySnapshot, ShellRuntimePreferences, SystemMetricsSnapshot,
    SystemToastNotification, TodoItem, TrayAppMenuSnapshot, WeatherSnapshot,
};
use aurora_design::IconLook;
use aurora_win32::AppPresenceStatus;

/// Deduplicated unread-notification source layer (`DESIGN_SYSTEM.md` §7: 4-layer priority).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UnreadBadgeLayer {
    #[default]
    None,
    /// Layer 1: Active Windows Push Notification toast.
    WpnToast,
    /// Layer 2: Windows Push Notification numeric badge row.
    WpnBadge,
    /// Layer 3: Win32 `HSHELL_FLASH` taskbar attention flash.
    ShellFlash,
    /// Layer 4: Window title unread count (e.g. `(3) WhatsApp`).
    TitleCount,
}

/// Deduplicated 4-layer unread badge resolved for one Dock application group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnreadBadgeInfo {
    pub count: u32,
    pub is_dot: bool,
    pub layer: UnreadBadgeLayer,
}

impl UnreadBadgeInfo {
    /// Resolves the highest-priority non-empty badge across all 4 deduplicated sources.
    pub fn resolve(
        wpn_toast: u32,
        wpn_badge: Option<u32>,
        wpn_dot: bool,
        flash: bool,
        title: u32,
    ) -> Self {
        let mk = |count, is_dot, layer| Self {
            count,
            is_dot,
            layer,
        };
        if let Some(c) = wpn_badge.filter(|&n| n > 0) {
            return mk(c.max(wpn_toast), false, UnreadBadgeLayer::WpnBadge);
        }
        if wpn_toast > 0 {
            return mk(wpn_toast, false, UnreadBadgeLayer::WpnToast);
        }
        if title > 0 {
            return mk(title, false, UnreadBadgeLayer::TitleCount);
        }
        if wpn_dot {
            return mk(0, true, UnreadBadgeLayer::WpnBadge);
        }
        if flash {
            return mk(0, true, UnreadBadgeLayer::ShellFlash);
        }
        Self::default()
    }

    pub const fn is_visible(self) -> bool {
        self.count > 0 || self.is_dot
    }
}

/// Enriched Dock application slot combining `aurora_core::DockAppGroup` with native UI metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct DockAppView {
    pub group: DockAppGroup,
    pub icon_key: String,
    pub icon_look_override: Option<IconLook>,
    pub unread: UnreadBadgeInfo,
    pub presence: Option<AppPresenceStatus>,
    pub has_jump_list: bool,
}

impl DockAppView {
    pub fn effective_icon_look(&self, global: IconLook) -> IconLook {
        self.icon_look_override.unwrap_or(global)
    }

    pub fn is_running(&self) -> bool {
        !self.group.windows.is_empty()
    }

    /// Returns `true` when this app has a local, non-sandboxed executable candidate suitable for
    /// Run as administrator, Open file location, and Windows Properties.
    pub fn supports_local_file_actions(&self) -> bool {
        let is_valid_local = |raw: &str| {
            let trimmed = raw.trim().trim_matches('"');
            if trimmed.is_empty()
                || trimmed.contains('\0')
                || trimmed.starts_with(r"\\")
                || trimmed.starts_with("//")
            {
                return false;
            }
            if let Some((prefix, _)) = trimmed.split_once(':') {
                let is_drive = prefix.len() == 1 && prefix.as_bytes()[0].is_ascii_alphabetic();
                if !is_drive {
                    return false;
                }
            }
            let low = trimmed.to_ascii_lowercase();
            !low.contains(r"\windowsapps\") && !low.contains("/windowsapps/")
        };
        is_valid_local(&self.group.executable_path)
            || self
                .group
                .windows
                .iter()
                .any(|w| is_valid_local(&w.executable_path))
    }
}

/// Enriched System Tray item view combining [`BackgroundTrayApp`] with a GPU [`IconAtlas`] key.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayItemView {
    pub app: BackgroundTrayApp,
    pub icon_key: String,
}

impl TrayItemView {
    pub fn from_background_app(app: BackgroundTrayApp) -> Self {
        let icon_key = canonical_tray_icon_key(&app);
        Self { app, icon_key }
    }

    pub fn with_icon_key(app: BackgroundTrayApp, icon_key: impl Into<String>) -> Self {
        Self {
            app,
            icon_key: icon_key.into(),
        }
    }
}

/// Returns the deterministic canonical `IconAtlas` lookup key for a System Tray app.
pub fn canonical_tray_icon_key(app: &BackgroundTrayApp) -> String {
    let id = app.id.trim();
    if !id.is_empty() {
        format!("tray:{}", id.to_ascii_lowercase())
    } else {
        app.executable_path.trim().to_ascii_lowercase()
    }
}

/// Quick Control Center toggle state shown inside the Control Center & Dynamic Island.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuickControlsView {
    pub wifi_enabled: bool,
    pub wifi_connected: bool,
    pub wifi_ssid: String,
    pub wifi_signal_percent: u8,
    pub wifi_band: String,
    pub bluetooth_enabled: bool,
    pub focus_mode_enabled: bool,
    pub keep_awake_enabled: bool,
    pub awake_mode: String,
    pub night_light_enabled: bool,
    pub eco_mode_active: bool,
    pub notification_bridge_enabled: bool,
}

/// Active Bluetooth pop-in alert banner for the Dynamic Island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothPopInView {
    pub device_name: String,
    pub category: String,
    pub battery_percent: Option<u8>,
    pub connected: bool,
    pub is_low_battery: bool,
}

/// Active live toast morphed into the Dynamic Island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IslandToastView {
    pub notification_id: i64,
    pub app_name: String,
    pub title: String,
    pub body: String,
}

/// Live 4-zone Dock widget slot projected from enabled `aurora-widgets` instances.
#[derive(Debug, Clone, PartialEq)]
pub struct DockWidgetSlotView {
    pub id: String,
    pub kind: String,
    /// One of `"far-left"` | `"apps-left"` (`"before-apps"`) | `"apps-right"` (`"after-apps"`) | `"far-right"`.
    pub zone: String,
    pub width_dip: f32,
    /// Visual style variant ID (default `"default"`).
    pub variant: String,
}

impl Default for DockWidgetSlotView {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: String::new(),
            zone: "apps-right".into(),
            width_dip: 88.0,
            variant: "default".into(),
        }
    }
}

/// Pinned folder stack entry displayed directly on the Dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockFolderView {
    pub path: String,
    pub label: String,
}

/// File entry displayed inside a pinned Dock Folder Stack flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderStackEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_label: String,
}

/// Snapshot of a pinned Dock folder stack.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FolderStackView {
    pub folder_path: String,
    pub display_name: String,
    pub entries: Vec<FolderStackEntry>,
}

/// Upcoming agenda note/event displayed inside the Calendar/Agenda flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgendaEntryView {
    pub id: String,
    pub date_iso: String,
    pub time_hhmm: String,
    pub title: String,
    pub completed: bool,
}

/// Staged file inside the Drop Shelf flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropShelfItemView {
    pub id: String,
    pub file_name: String,
    pub path: String,
    pub size_label: String,
}

/// Indexed local file candidate for OmniSearch's `files` tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmniFileEntry {
    pub name: String,
    pub path: String,
    pub parent_label: String,
    pub ext_badge: String,
}

/// Built-in quick command entry for OmniSearch's `commands` tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmniCommandEntry {
    pub command: String,
    pub title: String,
    pub subtitle: String,
    pub shortcut_hint: String,
}

/// Read-only in-memory shell view model borrowed directly by all Pure Native `aurora-ui` surfaces.
#[derive(Debug, Clone, Default)]
pub struct ShellViewModel {
    pub revision: u64,
    pub monitor_id: String,
    pub clock_hhmm: String,
    pub clock_hhmmss: String,
    pub date_short: String,
    pub preferences: ShellRuntimePreferences,
    pub global_icon_look: IconLook,
    pub dock_apps: Vec<DockAppView>,
    pub dock_widgets: Vec<DockWidgetConfig>,
    pub dock_widget_slots: Vec<DockWidgetSlotView>,
    pub dock_folders: Vec<DockFolderView>,
    pub installed_apps: Vec<InstalledAppEntry>,
    pub omni_files: Vec<OmniFileEntry>,
    pub omni_commands: Vec<OmniCommandEntry>,
    pub omni_frecency: HashMap<String, u32>,
    pub currency_rates: CurrencyRates,
    pub media: MediaSessionSnapshot,
    pub audio: AudioStateSnapshot,
    pub monitors_brightness: Vec<ExternalMonitorBrightness>,
    pub bluetooth_devices: Vec<BluetoothBatteryDevice>,
    pub privacy: PrivacySnapshot,
    pub metrics: SystemMetricsSnapshot,
    pub weather: WeatherSnapshot,
    pub quick_controls: QuickControlsView,
    pub active_bt_popin: Option<BluetoothPopInView>,
    pub active_island_toast: Option<IslandToastView>,
    pub tray_apps: Vec<BackgroundTrayApp>,
    pub tray_items: Vec<TrayItemView>,
    pub active_tray_menu: Option<TrayAppMenuSnapshot>,
    pub active_jump_list: Option<AppJumpListSnapshot>,
    pub active_jump_list_group_key: Option<String>,
    pub active_jump_list_loading: bool,
    pub notifications: Vec<SystemToastNotification>,
    pub muted_notification_apps: Vec<String>,
    pub folder_stacks: Vec<FolderStackView>,
    pub agenda_entries: Vec<AgendaEntryView>,
    pub drop_shelf_items: Vec<DropShelfItemView>,
    pub active_qr_share: Option<LanQrShareInfo>,
    pub active_osd: Option<HardwareOsdEvent>,
    pub reduced_motion: bool,
    pub clipboard_entries: Vec<ClipboardVaultEntry>,
    pub agenda_notes: BTreeMap<String, Vec<String>>,
    pub todos: Vec<TodoItem>,
    pub scratchpad_text: String,
    pub countdown_title: String,
    pub countdown_days_left: i32,
    pub pomodoro_label: String,
    pub pomodoro_running: bool,
    pub pomodoro_minutes: u32,
    pub qr_share_active: bool,
    pub qr_share_url: String,
    pub qr_share_file_name: String,
    pub qr_share_matrix: Vec<bool>,
    pub qr_share_size: usize,
    pub enabled_dock_widget_ids: Vec<String>,
    pub media_artwork_key: Option<String>,
    pub storage_drives: Vec<DiskUsageEntry>,
    pub ai_providers: Vec<AiProviderQuotaSnapshot>,
    pub local_ai: LocalAiStatusSnapshot,
    pub market: MarketSnapshot,
    pub keyboard_layouts: Vec<KeyboardLayoutInfo>,
    pub active_keyboard_hkl: String,
    pub virtual_desktop_index: usize,
    pub virtual_desktop_count: usize,
    pub power_mode: String,
    pub local_ip: String,
    pub vpn_connected: bool,
    pub ping_ms: Option<u32>,
    pub gpu_percent: f32,
    pub gpu_temp_c: Option<u8>,
    pub uptime_secs: u64,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub net_history: Vec<f32>,
}

impl ShellViewModel {
    /// Returns the default built-in Turkish/English OmniSearch shell commands.
    pub fn default_omni_commands() -> Vec<OmniCommandEntry> {
        crate::omni_commands::default_omni_commands()
    }

    pub fn app_by_key(&self, key: &str) -> Option<&DockAppView> {
        self.dock_apps
            .iter()
            .find(|a| a.group.group_key.eq_ignore_ascii_case(key))
    }

    /// Returns the loaded Windows Jump List only if it belongs to `group_key` (or has no group
    /// key assigned yet in legacy test fixtures).
    pub fn jump_list_for_group(&self, group_key: &str) -> Option<&AppJumpListSnapshot> {
        let jl = self.active_jump_list.as_ref()?;
        match self.active_jump_list_group_key.as_deref() {
            None | Some("") => Some(jl),
            Some(active) if active.eq_ignore_ascii_case(group_key) => Some(jl),
            Some(_) => None,
        }
    }

    /// Returns `true` when the Jump List for `group_key` is currently loading in the background.
    pub fn is_jump_list_loading_for_group(&self, group_key: &str) -> bool {
        self.active_jump_list_loading
            && self
                .active_jump_list_group_key
                .as_deref()
                .is_some_and(|active| active.eq_ignore_ascii_case(group_key))
    }

    pub fn is_notification_app_muted(&self, app_name: &str) -> bool {
        self.muted_notification_apps
            .iter()
            .any(|m| m.eq_ignore_ascii_case(app_name))
    }

    /// Returns enriched [`TrayItemView`] entries, preferring explicit `tray_items` and falling
    /// back cleanly to wrapping `tray_apps` with [`canonical_tray_icon_key`].
    pub fn effective_tray_items(&self) -> Vec<TrayItemView> {
        if !self.tray_items.is_empty() {
            self.tray_items.clone()
        } else {
            self.tray_apps
                .iter()
                .cloned()
                .map(TrayItemView::from_background_app)
                .collect()
        }
    }
}

/// Dock screen-edge placement parsed from user preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockEdge {
    Bottom,
    Top,
    Left,
    Right,
}

impl DockEdge {
    pub fn from_pref(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" => Self::Top,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => Self::Bottom,
        }
    }
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// Dock bar layout mode (`Split3Zone` / `Unified` / `FullWidth`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockBarLayout {
    Split3Zone,
    Unified,
    FullWidth,
}

impl DockBarLayout {
    pub fn from_pref(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "split3zone" | "split-3-zone" | "split" | "islands" => Self::Split3Zone,
            "fullwidth" | "full-width" | "full" | "flush" => Self::FullWidth,
            _ => Self::Unified,
        }
    }
}

/// 4-zone Dock widget placement (`far-left` / `apps-left` / `apps-right` / `far-right`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockWidgetZone {
    FarLeft,
    AppsLeft,
    AppsRight,
    FarRight,
}

impl DockWidgetZone {
    pub fn from_str_zone(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "far-left" | "left" => Self::FarLeft,
            "apps-left" | "before-apps" => Self::AppsLeft,
            "apps-right" | "after-apps" => Self::AppsRight,
            _ => Self::FarRight,
        }
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FarLeft => "far-left",
            Self::AppsLeft => "apps-left",
            Self::AppsRight => "apps-right",
            Self::FarRight => "far-right",
        }
    }
}

/// Multi-window hover preview hub style (`dendritic` / `fan3d` / `cards` / `radial`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowHubStyle {
    Dendritic,
    Fan3D,
    Cards,
    Radial,
}

impl WindowHubStyle {
    pub const ALL: [Self; 4] = [Self::Dendritic, Self::Fan3D, Self::Cards, Self::Radial];
    pub fn from_pref(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fan3d" => Self::Fan3D,
            "cards" => Self::Cards,
            "radial" => Self::Radial,
            _ => Self::Dendritic,
        }
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dendritic => "dendritic",
            Self::Fan3D => "fan3d",
            Self::Cards => "cards",
            Self::Radial => "radial",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unread_badge_4_layer_priority_deduplicates_cleanly() {
        // WPN numeric badge wins and takes max with toast count
        let b1 = UnreadBadgeInfo::resolve(2, Some(5), false, true, 1);
        assert_eq!(b1.count, 5);
        assert_eq!(b1.layer, UnreadBadgeLayer::WpnBadge);
        assert!(!b1.is_dot);

        // WPN toast beats title count and shell flash
        let b2 = UnreadBadgeInfo::resolve(3, None, false, true, 1);
        assert_eq!(b2.count, 3);
        assert_eq!(b2.layer, UnreadBadgeLayer::WpnToast);

        // Title count beats dot/flash
        let b3 = UnreadBadgeInfo::resolve(0, None, true, true, 4);
        assert_eq!(b3.count, 4);
        assert_eq!(b3.layer, UnreadBadgeLayer::TitleCount);

        // Shell flash produces dot indicator
        let b4 = UnreadBadgeInfo::resolve(0, None, false, true, 0);
        assert!(b4.is_visible() && b4.is_dot);
        assert_eq!(b4.layer, UnreadBadgeLayer::ShellFlash);

        assert!(!UnreadBadgeInfo::resolve(0, None, false, false, 0).is_visible());
    }
}
