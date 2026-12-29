//! Pure Native Windows-11-grade Control Center & Notification Center state machine,
//! 5 visual style definitions, disjoint `NodeId` registry, and deterministic hit routing.

use aurora_core::{normalize_tr, SystemToastNotification};
use aurora_render::NodeId;

use crate::actions::{QuickControlKind, UiAction};
use crate::ime_input::ImeTextInput;
use crate::snapshot::ShellViewModel;

pub const NODE_CC_TAB_BASE: u64 = 9_001;
pub const NODE_CC_STYLE_BASE: u64 = 9_010;
pub const NODE_CC_STYLE_CYCLE: NodeId = NodeId(9_019);
pub const NODE_CC_QC_BASE: u64 = 9_020;
pub const NODE_CC_MASTER_MUTE: NodeId = NodeId(9_030);
pub const NODE_CC_MIC_MUTE: NodeId = NodeId(9_031);
pub const NODE_CC_AUDIO_DRAWER: NodeId = NodeId(9_032);
pub const NODE_CC_MEDIA_PREV: NodeId = NodeId(9_033);
pub const NODE_CC_MEDIA_PLAY: NodeId = NodeId(9_034);
pub const NODE_CC_MEDIA_NEXT: NodeId = NodeId(9_035);
pub const NODE_CC_OPEN_WIFI_SETTINGS: NodeId = NodeId(9_036);
pub const NODE_CC_OPEN_BT_SETTINGS: NodeId = NodeId(9_037);
pub const NODE_CC_OPEN_SOUND_SETTINGS: NodeId = NodeId(9_038);
pub const NODE_CC_JUMP_NOTIFS: NodeId = NodeId(9_039);
pub const NODE_CC_AUDIO_OUT_BASE: u64 = 9_040;
pub const NODE_CC_AUDIO_IN_BASE: u64 = 9_050;
pub const NODE_CC_APP_MUTE_BASE: u64 = 9_060;
pub const NODE_CC_POWER_BASE: u64 = 9_070;

pub const NODE_CC_NOTIF_SEARCH: NodeId = NodeId(9_100);
pub const NODE_CC_NOTIF_CLEAR_ALL: NodeId = NodeId(9_101);
pub const NODE_CC_NOTIF_FILTER_ALL: NodeId = NodeId(9_102);
pub const NODE_CC_NOTIF_FILTER_APP_BASE: u64 = 9_103;
pub const NODE_CC_NOTIF_ROW_BASE: u64 = 9_120;
pub const NODE_CC_NOTIF_ROW_STRIDE: u64 = 3;

pub const NODE_CC_SLIDER_MASTER_VOL: NodeId = NodeId(5_201);
pub const NODE_CC_SLIDER_MIC_VOL: NodeId = NodeId(5_202);
pub const NODE_CC_SLIDER_BRIGHTNESS: NodeId = NodeId(5_203);
pub const NODE_CC_MONITOR_SLIDER_BASE: u64 = 9_300;

pub(crate) const NOTIF_ROW_STEP_DIP: f32 = 58.0;
pub(crate) const MIXER_ROW_STEP_DIP: f32 = 44.0;

/// Selectable visual layout styles for the Pure Native Control Center flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ControlCenterStyle {
    #[default]
    AuroraGlass,
    WindowsFluent,
    MacosBento,
    AtelierMatte,
    CompactCommand,
}

impl ControlCenterStyle {
    pub const ALL: [Self; 5] = [
        Self::AuroraGlass,
        Self::WindowsFluent,
        Self::MacosBento,
        Self::AtelierMatte,
        Self::CompactCommand,
    ];

    pub fn from_pref(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "windows-fluent" | "fluent" | "win11" | "windows11" => Self::WindowsFluent,
            "macos-bento" | "bento" | "macos" | "modular" => Self::MacosBento,
            "atelier-matte" | "atelier" | "matte" | "ceramic" => Self::AtelierMatte,
            "compact-command" | "compact" | "command" | "tactical" => Self::CompactCommand,
            _ => Self::AuroraGlass,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AuroraGlass => "aurora-glass",
            Self::WindowsFluent => "windows-fluent",
            Self::MacosBento => "macos-bento",
            Self::AtelierMatte => "atelier-matte",
            Self::CompactCommand => "compact-command",
        }
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::AuroraGlass => "Tahoe Sıvı Cam",
            Self::WindowsFluent => "Mica Vitrini",
            Self::MacosBento => "Bento Vitrin",
            Self::AtelierMatte => "Braun Atölye",
            Self::CompactCommand => "Kokpit HUD",
        }
    }

    pub const fn short_label_tr(self) -> &'static str {
        match self {
            Self::AuroraGlass => "Tahoe",
            Self::WindowsFluent => "Mica",
            Self::MacosBento => "Bento",
            Self::AtelierMatte => "Braun",
            Self::CompactCommand => "Kokpit",
        }
    }

    pub const fn description_tr(self) -> &'static str {
        match self {
            Self::AuroraGlass => "Yüzen küresel kontroller, sıvı kapsül sürgüler ve prizmatik cam",
            Self::WindowsFluent => {
                "Çift katmanlı Mica bildirim destesi ve bölünmüş Fluent kutuları"
            }
            Self::MacosBento => "Dikey sıvı hap sürgüler, canlı medya kapsülü ve asimetrik bento",
            Self::AtelierMatte => {
                "Nokta matrisli mat yüzey, LED göstergeli tuşlar ve hassas faderlar"
            }
            Self::CompactCommand => {
                "Üçlü dairesel gösterge halkası, ışıklı komut şeridi ve taktik akış"
            }
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::AuroraGlass => Self::WindowsFluent,
            Self::WindowsFluent => Self::MacosBento,
            Self::MacosBento => Self::AtelierMatte,
            Self::AtelierMatte => Self::CompactCommand,
            Self::CompactCommand => Self::AuroraGlass,
        }
    }

    pub const fn size_dip(self) -> (f32, f32) {
        match self {
            Self::AuroraGlass => (396.0, 584.0),
            Self::WindowsFluent => (392.0, 578.0),
            Self::MacosBento => (434.0, 566.0),
            Self::AtelierMatte => (408.0, 630.0),
            Self::CompactCommand => (376.0, 492.0),
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::AuroraGlass => 0,
            Self::WindowsFluent => 1,
            Self::MacosBento => 2,
            Self::AtelierMatte => 3,
            Self::CompactCommand => 4,
        }
    }
}

/// Active view inside the pooled Control Center & Notification Center flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ControlCenterTab {
    #[default]
    Overview,
    Notifications,
    Mixer,
}

impl ControlCenterTab {
    pub const ALL: [Self; 3] = [Self::Overview, Self::Notifications, Self::Mixer];

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::Overview => "Kontrol",
            Self::Notifications => "Bildirimler",
            Self::Mixer => "Mikser",
        }
    }
}

/// Interactive in-memory state for `FlyoutKind::ControlCenter`.
#[derive(Debug, Clone)]
pub struct ControlCenterState {
    pub active_tab: ControlCenterTab,
    pub notif_search: ImeTextInput,
    pub notif_search_focused: bool,
    pub notif_app_filter: Option<String>,
    pub audio_devices_expanded: bool,
    pub notif_scroll: f32,
    pub mixer_scroll: f32,
}

impl Default for ControlCenterState {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlCenterState {
    pub fn new() -> Self {
        Self {
            active_tab: ControlCenterTab::Overview,
            notif_search: ImeTextInput::new("Bildirimlerde ara..."),
            notif_search_focused: false,
            notif_app_filter: None,
            audio_devices_expanded: false,
            notif_scroll: 0.0,
            mixer_scroll: 0.0,
        }
    }

    /// Resets transient scroll/focus while preserving the user's preferred panel context cleanly.
    pub fn reset_for_open(&mut self) {
        self.notif_search_focused = false;
        self.notif_scroll = 0.0;
        self.mixer_scroll = 0.0;
        self.audio_devices_expanded = false;
        if self.notif_search.placeholder.is_empty() {
            self.notif_search.placeholder = "Bildirimlerde ara...".into();
        }
    }

    pub fn has_text_focus(&self) -> bool {
        self.active_tab == ControlCenterTab::Notifications && self.notif_search_focused
    }

    pub fn clear_text_focus(&mut self) {
        self.notif_search_focused = false;
    }

    pub fn handle_wheel(&mut self, delta: i32) -> bool {
        if delta == 0 {
            return false;
        }
        let step = if delta > 0 {
            -NOTIF_ROW_STEP_DIP
        } else {
            NOTIF_ROW_STEP_DIP
        };
        match self.active_tab {
            ControlCenterTab::Notifications => {
                let next = (self.notif_scroll + step).clamp(0.0, 2_000.0);
                let changed = (next - self.notif_scroll).abs() > 0.1;
                self.notif_scroll = next;
                changed
            }
            ControlCenterTab::Mixer => {
                let mstep = if delta > 0 {
                    -MIXER_ROW_STEP_DIP
                } else {
                    MIXER_ROW_STEP_DIP
                };
                let next = (self.mixer_scroll + mstep).clamp(0.0, 1_200.0);
                let changed = (next - self.mixer_scroll).abs() > 0.1;
                self.mixer_scroll = next;
                changed
            }
            ControlCenterTab::Overview => false,
        }
    }

    pub fn handle_key_down(&mut self, vk: u32, ctrl: bool) -> Option<UiAction> {
        if !self.has_text_focus() {
            return None;
        }
        if vk == 0x1B {
            self.notif_search_focused = false;
        } else {
            let _ = self.notif_search.on_key_down(vk as u16, ctrl, false);
            self.notif_scroll = 0.0;
        }
        None
    }

    /// Returns notifications filtered by active app pill and Turkish-normalized search query.
    pub fn filtered_notifications<'a>(
        &self,
        vm: &'a ShellViewModel,
    ) -> Vec<&'a SystemToastNotification> {
        let q = if self.active_tab == ControlCenterTab::Notifications {
            normalize_tr(&self.notif_search.text)
        } else {
            String::new()
        };
        let app_filter = if self.active_tab == ControlCenterTab::Notifications {
            self.notif_app_filter.as_deref()
        } else {
            None
        };
        vm.notifications
            .iter()
            .filter(|n| {
                if let Some(af) = app_filter {
                    if !n.app_name.eq_ignore_ascii_case(af) {
                        return false;
                    }
                }
                q.is_empty()
                    || [&n.app_name, &n.title, &n.body]
                        .iter()
                        .any(|s| normalize_tr(s).contains(&q))
            })
            .collect()
    }

    /// Returns up to 4 distinct notification source app names for quick filter pills.
    pub fn top_notification_apps(vm: &ShellViewModel) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in &vm.notifications {
            let name = n.app_name.trim();
            if name.is_empty() {
                continue;
            }
            if !out
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(name))
            {
                out.push(name.to_string());
            }
            if out.len() >= 4 {
                break;
            }
        }
        out
    }

    /// Computes the first visible filtered notification index matching paint and hit-testing.
    pub fn notif_visible_slice_start(&self, total: usize) -> usize {
        if self.active_tab != ControlCenterTab::Notifications || total == 0 {
            return 0;
        }
        let max_start = total.saturating_sub(1);
        let raw = (self.notif_scroll / NOTIF_ROW_STEP_DIP).floor().max(0.0) as usize;
        raw.min(max_start)
    }

    /// Computes the first visible mixer session index matching paint and hit-testing.
    pub fn mixer_visible_slice_start(&self, total: usize) -> usize {
        if self.active_tab != ControlCenterTab::Mixer || total == 0 {
            return 0;
        }
        let max_start = total.saturating_sub(1);
        let raw = (self.mixer_scroll / MIXER_ROW_STEP_DIP).floor().max(0.0) as usize;
        raw.min(max_start)
    }

    /// Resolves any Control Center `NodeId` click into state mutations or a typed [`UiAction`].
    pub fn handle_node_click(&mut self, nid: NodeId, vm: &ShellViewModel) -> Option<UiAction> {
        if nid == NODE_CC_NOTIF_SEARCH {
            self.notif_search_focused = true;
            return None;
        }
        self.notif_search_focused = false;
        let id = nid.0;

        if let Some(tab_idx) = id.checked_sub(NODE_CC_TAB_BASE).filter(|&i| i < 3) {
            if let Some(&tab) = ControlCenterTab::ALL.get(tab_idx as usize) {
                self.active_tab = tab;
                self.notif_scroll = 0.0;
                self.mixer_scroll = 0.0;
            }
            return None;
        }
        if nid == NODE_CC_JUMP_NOTIFS {
            self.active_tab = ControlCenterTab::Notifications;
            self.notif_scroll = 0.0;
            return None;
        }
        if nid == NODE_CC_STYLE_CYCLE {
            let cur =
                ControlCenterStyle::from_pref(vm.preferences.effective_control_center_style());
            return Some(UiAction::SetControlCenterStyle(cur.next().as_str().into()));
        }
        if let Some(si) = id.checked_sub(NODE_CC_STYLE_BASE).filter(|&i| i < 5) {
            let style = ControlCenterStyle::ALL.get(si as usize)?;
            return Some(UiAction::SetControlCenterStyle(style.as_str().into()));
        }
        if let Some(qi) = id.checked_sub(NODE_CC_QC_BASE).filter(|&i| i < 8) {
            let kind = match qi {
                0 => QuickControlKind::Wifi,
                1 => QuickControlKind::Bluetooth,
                2 => QuickControlKind::FocusMode,
                3 => QuickControlKind::KeepAwake,
                4 => QuickControlKind::NightLight,
                5 => QuickControlKind::EcoMode,
                6 => QuickControlKind::NotificationsBridge,
                _ => QuickControlKind::SettingsStudio,
            };
            return Some(UiAction::ToggleQuickControl { kind });
        }
        match nid {
            NODE_CC_MASTER_MUTE => return Some(UiAction::ToggleMasterMute),
            NODE_CC_MIC_MUTE => return Some(UiAction::ToggleMicMute),
            NODE_CC_AUDIO_DRAWER => {
                self.audio_devices_expanded = !self.audio_devices_expanded;
                return None;
            }
            NODE_CC_MEDIA_PREV => return Some(UiAction::MediaPrevious),
            NODE_CC_MEDIA_PLAY => return Some(UiAction::MediaPlayPause),
            NODE_CC_MEDIA_NEXT => return Some(UiAction::MediaNext),
            NODE_CC_OPEN_WIFI_SETTINGS => {
                return Some(UiAction::OpenWindowsSettingsUri(
                    "ms-settings:network-wifi".into(),
                ));
            }
            NODE_CC_OPEN_BT_SETTINGS => {
                return Some(UiAction::OpenWindowsSettingsUri(
                    "ms-settings:bluetooth".into(),
                ));
            }
            NODE_CC_OPEN_SOUND_SETTINGS => {
                return Some(UiAction::OpenWindowsSettingsUri("ms-settings:sound".into()));
            }
            NODE_CC_NOTIF_CLEAR_ALL => return Some(UiAction::ClearAllNotifications),
            NODE_CC_NOTIF_FILTER_ALL => {
                self.notif_app_filter = None;
                self.notif_scroll = 0.0;
                return None;
            }
            _ => {}
        }
        if let Some(fi) = id
            .checked_sub(NODE_CC_NOTIF_FILTER_APP_BASE)
            .filter(|&i| i < 5)
        {
            let apps = Self::top_notification_apps(vm);
            if let Some(app) = apps.get(fi as usize) {
                if self
                    .notif_app_filter
                    .as_deref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(app))
                {
                    self.notif_app_filter = None;
                } else {
                    self.notif_app_filter = Some(app.clone());
                }
                self.notif_scroll = 0.0;
            }
            return None;
        }
        if let Some(oi) = id.checked_sub(NODE_CC_AUDIO_OUT_BASE).filter(|&i| i < 6) {
            let dev = vm.audio.outputs.get(oi as usize)?;
            return Some(UiAction::SelectAudioOutput {
                device_id: dev.id.clone(),
            });
        }
        if let Some(ii) = id.checked_sub(NODE_CC_AUDIO_IN_BASE).filter(|&i| i < 6) {
            let dev = vm.audio.inputs.get(ii as usize)?;
            return Some(UiAction::SelectAudioInput {
                device_id: dev.id.clone(),
            });
        }
        if let Some(ai) = id.checked_sub(NODE_CC_APP_MUTE_BASE).filter(|&i| i < 8) {
            let start = self.mixer_visible_slice_start(vm.audio.app_sessions.len());
            let sess = vm.audio.app_sessions.get(start + ai as usize)?;
            return Some(UiAction::ToggleAppAudioMute {
                pid: sess.process_id,
            });
        }
        if let Some(pi) = id.checked_sub(NODE_CC_POWER_BASE).filter(|&i| i < 3) {
            let mode = match pi {
                0 => "efficiency",
                1 => "balanced",
                _ => "performance",
            };
            return Some(UiAction::SetPowerMode(mode.into()));
        }
        if let Some(rel) = id.checked_sub(NODE_CC_NOTIF_ROW_BASE).filter(|&i| i < 48) {
            let slot = (rel / NODE_CC_NOTIF_ROW_STRIDE) as usize;
            let op = rel % NODE_CC_NOTIF_ROW_STRIDE;
            let filtered = self.filtered_notifications(vm);
            let start = self.notif_visible_slice_start(filtered.len());
            let n = filtered.get(start + slot)?;
            return Some(match op {
                0 => UiAction::ActivateNotification {
                    notification_id: n.notification_id,
                },
                1 => UiAction::ToggleNotificationAppMute {
                    app_name: n.app_name.clone(),
                },
                _ => UiAction::DismissNotification {
                    notification_id: n.notification_id,
                },
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::FlyoutTarget;
    use crate::flyouts::{FlyoutKind, FlyoutSurface};
    use crate::focus::FocusManager;
    use aurora_core::{
        AudioDeviceInfo, BluetoothBatteryDevice, ExternalMonitorBrightness, PerAppAudioSession,
        SystemMetricsSnapshot,
    };
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{GpuContext, IconAtlas, TextLayoutCache};

    fn rich_cc_vm(style: ControlCenterStyle) -> ShellViewModel {
        let mut vm = ShellViewModel::default();
        vm.preferences.control_center_style = style.as_str().into();
        vm.quick_controls.wifi_connected = true;
        vm.quick_controls.wifi_enabled = true;
        vm.quick_controls.wifi_ssid = "Aurora-5G".into();
        vm.quick_controls.wifi_signal_percent = 92;
        vm.quick_controls.bluetooth_enabled = true;
        vm.quick_controls.focus_mode_enabled = true;
        vm.metrics = SystemMetricsSnapshot {
            battery_present: true,
            battery_percent: 84,
            is_charging: true,
            ..Default::default()
        };
        vm.audio.master_volume_percent = 68;
        vm.audio.mic_volume_percent = 74;
        vm.audio.default_output_id = "out-1".into();
        vm.audio.default_output_name = "Studio Kulaklık".into();
        vm.audio.outputs = vec![
            AudioDeviceInfo {
                id: "out-1".into(),
                name: "Studio Kulaklık".into(),
                is_default: true,
            },
            AudioDeviceInfo {
                id: "out-2".into(),
                name: "Hoparlör".into(),
                is_default: false,
            },
        ];
        vm.audio.inputs = vec![AudioDeviceInfo {
            id: "in-1".into(),
            name: "Yaka Mikrofon".into(),
            is_default: true,
        }];
        vm.audio.app_sessions = vec![PerAppAudioSession {
            process_id: 4200,
            process_name: "spotify.exe".into(),
            display_name: "Spotify".into(),
            volume_percent: 72,
            is_muted: false,
            routed_device_id: None,
        }];
        vm.monitors_brightness = vec![ExternalMonitorBrightness {
            id: "mon-1".into(),
            name: "Dahili Ekran".into(),
            brightness_percent: 78,
            is_internal: true,
        }];
        vm.bluetooth_devices = vec![BluetoothBatteryDevice {
            id: "bt-1".into(),
            name: "WH-1000XM5".into(),
            battery_percent: 76,
            category: "headset".into(),
            is_low: false,
            has_battery: true,
            is_connected: true,
        }];
        vm.notifications = vec![
            SystemToastNotification {
                notification_id: 11,
                app_name: "WhatsApp".into(),
                title: "Ahmet Yılmaz".into(),
                body: "Toplantı 15:00'te başlıyor, hazır mısın?".into(),
                arrived_at_utc: String::new(),
                primary_id: String::new(),
                handler_type: String::new(),
                launch_arguments: String::new(),
                activation_type: String::new(),
            },
            SystemToastNotification {
                notification_id: 22,
                app_name: "Outlook".into(),
                title: "İş Planı".into(),
                body: "Yeni sürüm onayı gönderildi.".into(),
                arrived_at_utc: String::new(),
                primary_id: String::new(),
                handler_type: String::new(),
                launch_arguments: String::new(),
                activation_type: String::new(),
            },
            SystemToastNotification {
                notification_id: 33,
                app_name: "GitHub".into(),
                title: "ProjectAurora".into(),
                body: "CI iş akışı başarıyla tamamlandı.".into(),
                arrived_at_utc: String::new(),
                primary_id: String::new(),
                handler_type: String::new(),
                launch_arguments: String::new(),
                activation_type: String::new(),
            },
        ];
        vm
    }

    #[test]
    fn all_five_styles_render_and_route_tabs_notifications_mute_and_style_cycle() {
        let vm = rich_cc_vm(ControlCenterStyle::AuroraGlass);
        let mut st = ControlCenterState::new();

        // Tab switching
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CC_TAB_BASE + 1), &vm),
            None
        );
        assert_eq!(st.active_tab, ControlCenterTab::Notifications);

        // Turkish search folding ("İ" / "ı" / "ş")
        st.notif_search.text = "iş planı".into();
        let filt = st.filtered_notifications(&vm);
        assert_eq!(filt.len(), 1);
        assert_eq!(filt[0].notification_id, 22);

        // Row click activates, +1 mutes app, +2 dismisses
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CC_NOTIF_ROW_BASE), &vm),
            Some(UiAction::ActivateNotification {
                notification_id: 22
            })
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CC_NOTIF_ROW_BASE + 1), &vm),
            Some(UiAction::ToggleNotificationAppMute {
                app_name: "Outlook".into()
            })
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CC_NOTIF_ROW_BASE + 2), &vm),
            Some(UiAction::DismissNotification {
                notification_id: 22
            })
        );

        // App filter pill
        st.notif_search.text.clear();
        let _ = st.handle_node_click(NodeId(NODE_CC_NOTIF_FILTER_APP_BASE), &vm);
        assert_eq!(st.notif_app_filter.as_deref(), Some("WhatsApp"));
        assert_eq!(st.filtered_notifications(&vm).len(), 1);

        // Style cycling covers all 5 styles
        let mut cur = ControlCenterStyle::AuroraGlass;
        for expected in [
            ControlCenterStyle::WindowsFluent,
            ControlCenterStyle::MacosBento,
            ControlCenterStyle::AtelierMatte,
            ControlCenterStyle::CompactCommand,
            ControlCenterStyle::AuroraGlass,
        ] {
            let mut v = vm.clone();
            v.preferences.control_center_style = cur.as_str().into();
            assert_eq!(
                st.handle_node_click(NODE_CC_STYLE_CYCLE, &v),
                Some(UiAction::SetControlCenterStyle(expected.as_str().into()))
            );
            cur = expected;
        }

        // Verify quick control & settings URI allowlist
        assert_eq!(
            st.handle_node_click(NODE_CC_OPEN_WIFI_SETTINGS, &vm),
            Some(UiAction::OpenWindowsSettingsUri(
                "ms-settings:network-wifi".into()
            ))
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CC_TAB_BASE + 2), &vm),
            None
        );
        assert_eq!(st.active_tab, ControlCenterTab::Mixer);
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CC_APP_MUTE_BASE), &vm),
            Some(UiAction::ToggleAppAudioMute { pid: 4200 })
        );

        // Headless FlyoutSurface render sanity across all 5 styles
        let gpu = GpuContext::new_warp().unwrap();
        let theme = resolve_theme_by_id("obsidian-silk", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut atlas = IconAtlas::new();
        let mut tc = TextLayoutCache::new();
        let mut f = FlyoutSurface::new();
        let _ = FlyoutTarget::ControlCenter;
        for style in ControlCenterStyle::ALL {
            let v = rich_cc_vm(style);
            let (w, h) = style.size_dip();
            f.kind = FlyoutKind::ControlCenter;
            f.active_bounds_dip = aurora_render::RectF::new(0.0, 0.0, w, h);
            f.control_center.active_tab = ControlCenterTab::Overview;
            let _ = gpu;
            let mut frame = None;
            let tmp = std::env::temp_dir().join(format!(
                "aurora_cc_test_{}_{}.png",
                style.as_str(),
                std::process::id()
            ));
            aurora_render::render_offscreen_to_png(
                &gpu,
                w as u32,
                h as u32,
                96.0,
                &tmp,
                |p, pw, ph| {
                    frame = Some(f.render(
                        p,
                        aurora_render::RectF::new(0.0, 0.0, pw, ph),
                        1.0,
                        1,
                        1,
                        &v,
                        &theme,
                        &focus,
                        &mut atlas,
                        1,
                        &mut tc,
                    ));
                },
            )
            .unwrap();
            let _ = std::fs::remove_file(&tmp);
            let fr = frame.unwrap();
            assert!(fr.node_by_id(NODE_CC_STYLE_CYCLE).is_some());
            assert!(fr.node_by_id(NodeId(NODE_CC_QC_BASE)).is_some());
            assert!(fr.node_by_id(NODE_CC_SLIDER_MASTER_VOL).is_some());
        }
    }
}
