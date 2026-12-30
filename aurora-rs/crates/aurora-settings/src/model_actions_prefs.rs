//! Preference, mouse-action, widget-toggle, deep-search jump, and reset helpers for [`StudioState`].

use aurora_core::{ShellRuntimePreferences, ThemeColorCustomization};
use aurora_design::{canonical_theme_id, IconLook, UserOverrides};

use crate::action_ids::PrefToggleId;
use crate::hsv::HsvColor;
use crate::model::{
    ColorSlot, DockSubTab, StudioCommand, StudioSection, StudioState, ThemeGalleryFilter,
    ThemesSubTab, WidgetGalleryFilter,
};
use crate::model_tabs::QUICK_COLOR_SWATCHES;
use crate::search::search_settings;

const EMPTY_DBLCLICK_IDS: [&str; 6] = [
    "show-desktop",
    "lock",
    "omni",
    "task-manager",
    "settings",
    "none",
];
const EMPTY_MIDCLICK_IDS: [&str; 7] = [
    "media-play",
    "show-desktop",
    "task-view",
    "mute",
    "omni",
    "none",
    "quick-wheel",
];
const EMPTY_WHEEL_IDS: [&str; 5] = ["volume", "brightness", "desktop", "media", "none"];
const APP_MIDCLICK_IDS: [&str; 4] = ["new-window", "close-window", "toggle-minimize", "none"];

impl StudioState {
    pub(crate) fn jump_to_search_result(&mut self, idx: u16) {
        let matches = search_settings(&self.search_query);
        if let Some(m) = matches.get(usize::from(idx)) {
            self.active_section = m.entry.section;
            self.highlighted_setting_id = Some(m.entry.setting_id.to_string());
            match m.entry.setting_id {
                "theme-gallery" | "auto-day-night" | "theme-wallpaper-sync" => {
                    self.themes_sub_tab = ThemesSubTab::PresetThemes;
                }
                "theme-bosphorus"
                | "theme-obsidian-silk"
                | "theme-alpine-fjord"
                | "theme-amber-atelier"
                | "theme-cobalt-prism"
                | "theme-sage-pavilion"
                | "theme-solar-ceramic"
                | "theme-velvet-nebula" => {
                    self.themes_sub_tab = ThemesSubTab::PresetThemes;
                    self.theme_filter = ThemeGalleryFilter::Signature;
                }
                "material-selector" | "blur-sigma" | "surface-opacity" | "theme-contrast-boost" => {
                    self.themes_sub_tab = ThemesSubTab::GlassAndMaterial;
                }
                "hsv-color-studio" | "wallpaper-accent" => {
                    self.themes_sub_tab = ThemesSubTab::CustomColors;
                }
                "icon-look" => {
                    self.themes_sub_tab = ThemesSubTab::IconAppearance;
                }
                "shell-architectures" | "dock-bar-layout" => {
                    self.dock_sub_tab = DockSubTab::DesignStyle;
                }
                "dock-edge"
                | "dock-density"
                | "dock-visibility"
                | "dock-scale"
                | "dock-icon-size"
                | "dock-icon-size-preset"
                | "dock-magnification"
                | "reserve-workarea"
                | "per-monitor-filter"
                | "hide-native-taskbar"
                | "dock-hub-style"
                | "dock-indicator-style"
                | "dock-hover-style"
                | "teams-presence"
                | "dock-pinned-folders" => {
                    self.dock_sub_tab = DockSubTab::LayoutAndBehavior;
                }
                "dock-empty-dblclick"
                | "dock-empty-midclick"
                | "dock-empty-wheel"
                | "app-midclick"
                | "dock-scrub-enabled"
                | "per-app-audio" => {
                    self.dock_sub_tab = DockSubTab::MouseAndGestures;
                }
                "widgets-desktop-23"
                | "widgets-desktop-media-styles"
                | "widgets-desktop-clock-styles"
                | "widgets-desktop-world-clock"
                | "widgets-desktop-storage"
                | "widgets-desktop-network"
                | "widgets-desktop-habits" => {
                    self.widget_filter = WidgetGalleryFilter::Desktop19;
                }
                _ => {}
            }
            self.search_query.clear();
            self.search_focused = false;
            self.scroll_y = if self.active_section == StudioSection::ThemesAndOptics {
                self.design_section_anchors[self.themes_sub_tab.index()]
            } else {
                0.0
            };
        }
    }

    pub(crate) fn apply_quick_swatch(&mut self, idx: u8) {
        let Some(&(hex, _name)) = QUICK_COLOR_SWATCHES.get(usize::from(idx)) else {
            return;
        };
        self.hsv = HsvColor::from_hex(hex);
        self.apply_custom_color_hex(hex.to_string());
    }

    pub(crate) fn apply_custom_color_hex(&mut self, hex: String) {
        let canonical = canonical_theme_id(&self.active_theme_id).to_string();
        self.hsv_slot
            .set_hex(&mut self.user_overrides.colors, hex.clone());
        let entry = self
            .prefs
            .theme_customizations
            .get_or_insert_with(Default::default)
            .entry(canonical)
            .or_default();
        self.hsv_slot.set_hex(entry, hex.clone());
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::UpdateCustomColor {
                slot: self.hsv_slot,
                hex,
            });
        self.bump_revision();
    }

    pub(crate) fn apply_wallpaper_accent(&mut self) {
        let surface_hex = self.resolved_theme().surface1.to_hex_rgb();
        if let Some((pri, sec)) = aurora_win32::extract_wallpaper_accent_colors(&surface_hex) {
            self.user_overrides.colors.accent_primary = Some(pri.clone());
            self.user_overrides.colors.accent_secondary = Some(sec.clone());
            let entry = self
                .prefs
                .theme_customizations
                .get_or_insert_with(Default::default)
                .entry(self.active_theme_id.clone())
                .or_default();
            entry.accent_primary = Some(pri.clone());
            entry.accent_secondary = Some(sec);
            self.hsv_slot = ColorSlot::AccentPrimary;
            self.hsv = HsvColor::from_hex(&pri);
            self.status_banner = Some(format!("Duvar kağıdı vurgusu uygulandı ({pri})"));
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::ExtractWallpaperAccent);
    }

    pub(crate) fn reset_custom_colors(&mut self) {
        let canonical = canonical_theme_id(&self.active_theme_id).to_string();
        self.user_overrides.colors = ThemeColorCustomization {
            surface_opacity: self.user_overrides.colors.surface_opacity,
            ..Default::default()
        };
        if let Some(map) = &mut self.prefs.theme_customizations {
            map.remove(&canonical);
            map.remove(&self.active_theme_id);
        }
        let snap = self.resolved_theme();
        self.sync_hsv_from_slot(&snap);
        self.mark_live_applied();
        self.pending_commands.push(StudioCommand::ResetCustomColors);
    }

    pub(crate) fn set_dock_edge_idx(&mut self, v: u8) {
        let edge = ["Bottom", "Left", "Right"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("Bottom");
        self.prefs.dock_edge = edge.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockEdge(edge.to_string()));
    }

    pub(crate) fn set_dock_density_idx(&mut self, v: u8) {
        let d = ["Compact", "Standard", "Cozy"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("Standard");
        self.prefs.dock_density = d.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockDensity(d.to_string()));
    }

    pub(crate) fn set_dock_visibility_idx(&mut self, v: u8) {
        let m = ["AlwaysVisible", "SmartDodge", "AutoHide"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("AlwaysVisible");
        self.prefs.dock_visibility_mode = Some(m.to_string());
        self.prefs.dock_auto_hide = m == "AutoHide";
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockVisibilityMode(m.to_string()));
    }

    pub(crate) fn set_dock_bar_layout_idx(&mut self, v: u8) {
        let layout = ["Split3Zone", "Unified", "FullWidth"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("Split3Zone");
        self.dock_bar_layout = layout.to_string();
        self.prefs.dock_bar_layout = layout.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockBarLayout(layout.to_string()));
    }

    pub(crate) fn set_hub_style_idx(&mut self, v: u8) {
        let h = ["cards", "fan3d", "dendritic", "radial"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("cards");
        self.dock_hub_style = h.to_string();
        self.prefs.dock_hub_style = h.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockHubStyle(h.to_string()));
    }

    pub(crate) fn set_control_center_style_idx(&mut self, v: u8) {
        let s = [
            "aurora-glass",
            "windows-fluent",
            "macos-bento",
            "atelier-matte",
            "compact-command",
        ]
        .get(usize::from(v))
        .copied()
        .unwrap_or("aurora-glass");
        self.control_center_style = s.to_string();
        self.prefs.control_center_style = s.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetControlCenterStyle(s.to_string()));
    }

    pub(crate) fn set_dock_status_style_idx(&mut self, v: u8) {
        let s = [
            "glass-capsule",
            "minimal-glyph",
            "segmented-bento",
            "braun-telemetry",
            "aurora-pill",
        ]
        .get(usize::from(v))
        .copied()
        .unwrap_or("glass-capsule");
        self.dock_status_style = s.to_string();
        self.prefs.dock_status_style = s.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockStatusStyle(s.to_string()));
    }

    pub(crate) fn set_notification_toast_style_idx(&mut self, v: u8) {
        let s = [
            "aurora-island",
            "porcelain-card",
            "minimal-ticker",
            "braun-signal",
            "neon-prism",
        ]
        .get(usize::from(v))
        .copied()
        .unwrap_or("aurora-island");
        self.notification_toast_style = s.to_string();
        self.prefs.notification_toast_style = s.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetNotificationToastStyle(s.to_string()));
    }

    pub(crate) fn set_dock_indicator_idx(&mut self, v: u8) {
        let ind = ["glow", "dot", "pill", "line"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("pill");
        self.dock_indicator_style = ind.to_string();
        self.prefs.dock_indicator_style = ind.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockIndicatorStyle(ind.to_string()));
    }

    pub(crate) fn set_dock_hover_idx(&mut self, v: u8) {
        let hov = ["lift", "wave", "glow", "scale"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("lift");
        self.dock_hover_style = hov.to_string();
        self.prefs.dock_hover_style = hov.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetDockHoverStyle(hov.to_string()));
    }

    pub(crate) fn set_island_visibility_idx(&mut self, v: u8) {
        let m = ["Dynamic", "AlertsOnly", "Hidden"]
            .get(usize::from(v))
            .copied()
            .unwrap_or("Dynamic");
        self.prefs.crown_visibility_mode = m.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetIslandVisibilityMode(m.to_string()));
    }

    pub(crate) fn set_island_idle_idx(&mut self, v: u8) {
        let m = [
            "media-ambient",
            "auto-stealth",
            "glance-weather",
            "system-pulse",
            "minimal-brand",
        ]
        .get(usize::from(v))
        .copied()
        .unwrap_or("media-ambient");
        self.prefs.island_idle_mode = m.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetIslandIdleMode(m.to_string()));
    }

    pub(crate) fn set_empty_dblclick_idx(&mut self, v: u8) {
        let act = EMPTY_DBLCLICK_IDS
            .get(usize::from(v))
            .copied()
            .unwrap_or("show-desktop");
        self.prefs.dock_empty_dblclick_action = act.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetEmptyDockDoubleClick(act.to_string()));
    }

    pub(crate) fn set_empty_midclick_idx(&mut self, v: u8) {
        let act = EMPTY_MIDCLICK_IDS
            .get(usize::from(v))
            .copied()
            .unwrap_or("media-play");
        self.prefs.dock_empty_midclick_action = act.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetEmptyDockMiddleClick(act.to_string()));
    }

    pub(crate) fn set_empty_wheel_idx(&mut self, v: u8) {
        let act = EMPTY_WHEEL_IDS
            .get(usize::from(v))
            .copied()
            .unwrap_or("volume");
        self.prefs.dock_empty_wheel_action = act.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetEmptyDockWheel(act.to_string()));
    }

    pub(crate) fn set_app_midclick_idx(&mut self, v: u8) {
        let act = APP_MIDCLICK_IDS
            .get(usize::from(v))
            .copied()
            .unwrap_or("new-window");
        self.prefs.app_midclick_action = act.to_string();
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::SetAppMiddleClick(act.to_string()));
    }

    pub(crate) fn request_add_dock_folder(&mut self) {
        self.status_banner = Some("Dock'a klasör eklemek için klasör seçin...".into());
        self.mark_live_applied();
        self.pending_commands.push(StudioCommand::AddDockFolder);
    }

    pub(crate) fn remove_dock_folder_idx(&mut self, idx: u16) {
        let index = usize::from(idx);
        if index < self.dock_folders.len() {
            let removed = self.dock_folders.remove(index);
            self.prefs.dock_folder_paths =
                (!self.dock_folders.is_empty()).then(|| self.dock_folders.clone());
            self.mark_live_applied();
            self.pending_commands
                .push(StudioCommand::RemoveDockFolder(removed));
        }
    }

    pub(crate) fn toggle_pref(&mut self, id: PrefToggleId) {
        let next = !self.pref_value(id);
        match id {
            PrefToggleId::ReserveWorkArea => {
                self.prefs.reserve_dock_work_area = Some(next);
                self.pending_commands
                    .push(StudioCommand::SetReserveWorkArea(next));
            }
            PrefToggleId::PerMonitorFilter => {
                self.prefs.per_monitor_window_filter = next;
                self.pending_commands
                    .push(StudioCommand::SetPerMonitorFilter(next));
            }
            PrefToggleId::IslandHoverOpen => {
                self.prefs.island_hover_open = next;
                self.pending_commands
                    .push(StudioCommand::SetIslandHoverOpen(next));
            }
            PrefToggleId::DockScrubGestures => {
                self.prefs.dock_scrub_gestures_enabled = next;
                self.pending_commands
                    .push(StudioCommand::SetDockScrubEnabled(next));
            }
            PrefToggleId::WidgetsLocked => {
                self.widgets_locked = next;
                self.prefs.widgets_locked = next;
                self.pending_commands
                    .push(StudioCommand::SetWidgetsLocked(next));
            }
            other => {
                match other {
                    PrefToggleId::HideNativeTaskbar => {
                        self.prefs.hide_native_taskbar_while_active = next;
                    }
                    PrefToggleId::TeamsPresence => self.prefs.dock_presence_badges_enabled = next,
                    PrefToggleId::PerAppAudio => self.prefs.dock_per_app_audio_enabled = next,
                    PrefToggleId::ShowClockSeconds => self.prefs.show_clock_seconds = next,
                    PrefToggleId::CrownPinned => self.prefs.crown_pinned = next,
                    PrefToggleId::IslandBtPopin => self.prefs.island_bt_popin = next,
                    PrefToggleId::IslandPrivacyGuard => self.prefs.island_privacy_guard = next,
                    PrefToggleId::HardwareOsd => self.prefs.hardware_osd_enabled = next,
                    PrefToggleId::WinKeyOmni => self.prefs.win_key_opens_omni_search = next,
                    PrefToggleId::ClipboardAutoPaste => {
                        self.prefs.clipboard_auto_paste_enabled = next;
                    }
                    PrefToggleId::NotificationBridge => {
                        self.prefs.system_notification_bridge_enabled = next;
                    }
                    PrefToggleId::SnapZones => self.prefs.snap_zones_enabled = next,
                    PrefToggleId::AltDrag => self.prefs.alt_drag_enabled = next,
                    PrefToggleId::EcoLowBattery => self.prefs.eco_mode_auto_on_low_battery = next,
                    PrefToggleId::AutoCheckUpdates => self.prefs.auto_check_updates_enabled = next,
                    PrefToggleId::AutoDayNight => self.prefs.auto_day_night_theme = next,
                    PrefToggleId::WidgetsEnabled => self.prefs.widgets_enabled = next,
                    PrefToggleId::WidgetsSnapGrid => self.prefs.widgets_snap_grid = next,
                    PrefToggleId::AutoSyncThemeWallpaper => {
                        self.prefs.auto_sync_theme_wallpaper = next;
                    }
                    PrefToggleId::SyncThemeToWidgets => {
                        self.prefs.sync_theme_to_widgets = next;
                    }
                    PrefToggleId::ReserveWorkArea
                    | PrefToggleId::PerMonitorFilter
                    | PrefToggleId::IslandHoverOpen
                    | PrefToggleId::DockScrubGestures
                    | PrefToggleId::WidgetsLocked => {}
                }
                self.pending_commands.push(StudioCommand::TogglePreference {
                    key: other.key_name().to_string(),
                    enabled: next,
                });
            }
        }
        self.mark_live_applied();
    }

    pub(crate) fn reset_active_section(&mut self) {
        match self.active_section {
            StudioSection::ThemesAndOptics => {
                self.user_overrides = UserOverrides {
                    colors: ThemeColorCustomization::default(),
                    ..Default::default()
                };
                self.prefs.material_override = None;
                self.prefs.blur_sigma_override = None;
                self.prefs.surface_opacity_override = None;
                self.prefs.theme_contrast_boost = 0.0;
                self.prefs.icon_look = "original".into();
                if let Some(map) = &mut self.prefs.theme_customizations {
                    map.remove(&self.active_theme_id);
                }
                self.icon_look = IconLook::Original;
                let snap = self.resolved_theme();
                self.active_material = snap.material.kind;
                self.blur_sigma = snap.material.blur_sigma;
                self.surface_opacity = snap.material.tint_opacity;
                self.sync_hsv_from_slot(&snap);
            }
            StudioSection::DockAndShell => {
                let d = ShellRuntimePreferences::default();
                self.prefs.shell_architecture = d.shell_architecture;
                self.dock_bar_layout = d.dock_bar_layout.clone();
                self.prefs.dock_bar_layout = d.dock_bar_layout;
                self.dock_hub_style = d.dock_hub_style.clone();
                self.prefs.dock_hub_style = d.dock_hub_style;
                self.control_center_style = d.control_center_style.clone();
                self.prefs.control_center_style = d.control_center_style;
                self.dock_status_style = d.dock_status_style.clone();
                self.prefs.dock_status_style = d.dock_status_style;
                self.dock_indicator_style = d.dock_indicator_style.clone();
                self.prefs.dock_indicator_style = d.dock_indicator_style;
                self.dock_hover_style = d.dock_hover_style.clone();
                self.prefs.dock_hover_style = d.dock_hover_style;
                self.prefs.dock_edge = d.dock_edge;
                self.prefs.dock_density = d.dock_density;
                self.prefs.dock_scale_percent = d.dock_scale_percent;
                self.prefs.dock_icon_size_percent = d.dock_icon_size_percent;
                self.prefs.dock_magnification_percent = d.dock_magnification_percent;
                self.prefs.dock_visibility_mode = d.dock_visibility_mode;
                self.prefs.reserve_dock_work_area = d.reserve_dock_work_area;
                self.prefs.per_monitor_window_filter = d.per_monitor_window_filter;
                self.prefs.dock_empty_dblclick_action = d.dock_empty_dblclick_action;
                self.prefs.dock_empty_midclick_action = d.dock_empty_midclick_action;
                self.prefs.dock_empty_wheel_action = d.dock_empty_wheel_action;
                self.prefs.app_midclick_action = d.app_midclick_action;
                self.prefs.dock_scrub_gestures_enabled = d.dock_scrub_gestures_enabled;
            }
            StudioSection::DynamicIsland => {
                let d = ShellRuntimePreferences::default();
                self.prefs.island_style = d.island_style;
                self.prefs.island_idle_mode = d.island_idle_mode;
                self.prefs.crown_visibility_mode = d.crown_visibility_mode;
                self.prefs.crown_pinned = d.crown_pinned;
                self.prefs.island_hover_open = d.island_hover_open;
                self.prefs.island_bt_popin = d.island_bt_popin;
                self.prefs.island_privacy_guard = d.island_privacy_guard;
                self.prefs.hardware_osd_enabled = d.hardware_osd_enabled;
                self.notification_toast_style = d.notification_toast_style.clone();
                self.prefs.notification_toast_style = d.notification_toast_style;
            }
            _ => {}
        }
        self.mark_live_applied();
        self.pending_commands
            .push(StudioCommand::ResetSectionDefaults(self.active_section));
    }
}
