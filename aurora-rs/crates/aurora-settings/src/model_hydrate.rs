//! Live-preference hydration, canonical v9.0 value normalizers, 4-zone Dock widget
//! zone mapping, and theme gallery ordering for [`StudioState`].

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aurora_core::{
    default_dock_widgets, default_workspace_profiles, DesktopWidgetInstance, DockWidgetConfig,
    ShellRuntimePreferences,
};
use aurora_design::{
    built_in_theme_packs, canonical_theme_id, resolve_theme_by_id, IconLook, MaterialKind,
    ThemePack, UserOverrides, WindowsSystemPalette, SIGNATURE_THEME_IDS,
};
use aurora_storage::GlassGuardStatus;

use crate::action_ids::PrefToggleId;
use crate::hsv::HsvColor;
use crate::layout::{STUDIO_DEFAULT_HEIGHT_DIP, STUDIO_DEFAULT_WIDTH_DIP};
use crate::model::{
    ColorSlot, DockSubTab, PreviewFixture, StudioSection, StudioState, StudioUpdatePhase,
    ThemeGalleryFilter, ThemesSubTab, WidgetGalleryFilter,
};
use crate::widgets_catalog::{
    canonical_desktop_widget_skin, canonical_desktop_widget_variant, canonical_dock_widget_variant,
    desktop_widget_variant_options, DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
};

/// Canonicalizes Dock Bar Layout into `"Split3Zone"` | `"Unified"` | `"FullWidth"`.
pub(crate) fn canonical_dock_bar_layout(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "split3zone" | "split-3-zone" | "islands" | "split" => "Split3Zone",
        "fullwidth" | "full-width" | "full" | "edge-to-edge" => "FullWidth",
        "unified" | "centered" | "single" | "divided" => "Unified",
        _ => "Split3Zone",
    }
}
/// Canonicalizes Window Hover Preview Hub style into `"cards"` | `"fan3d"` | `"dendritic"` | `"radial"`.
pub(crate) fn canonical_dock_hub_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "cards" | "win11" => "cards",
        "fan3d" | "fan" => "fan3d",
        "radial" | "prism" => "radial",
        _ => "dendritic",
    }
}
/// Canonicalizes Control Center visual style into one of 5 canonical IDs.
pub(crate) fn canonical_control_center_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "windows-fluent" | "fluent" | "win11" | "windows11" => "windows-fluent",
        "macos-bento" | "bento" | "macos" | "modular" => "macos-bento",
        "atelier-matte" | "atelier" | "matte" | "ceramic" => "atelier-matte",
        "compact-command" | "compact" | "command" | "tactical" => "compact-command",
        _ => "aurora-glass",
    }
}
/// Canonicalizes Dock right-hand Status / Control Center trigger style into one of 5 canonical IDs.
pub(crate) fn canonical_dock_status_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "minimal-glyph" | "minimal" | "glyph" | "clean" => "minimal-glyph",
        "segmented-bento" | "bento" | "segmented" | "tiles" => "segmented-bento",
        "braun-telemetry" | "braun" | "telemetry" | "dial" => "braun-telemetry",
        "aurora-pill" | "aurora" | "pill" | "glow" => "aurora-pill",
        _ => "glass-capsule",
    }
}
/// Canonicalizes top notification toast style into one of 5 canonical IDs.
pub(crate) fn canonical_notification_toast_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "porcelain-card" | "porcelain" | "editorial" | "card" => "porcelain-card",
        "minimal-ticker" | "minimal" | "ticker" | "strip" => "minimal-ticker",
        "braun-signal" | "braun" | "signal" | "industrial" => "braun-signal",
        "neon-prism" | "neon" | "prism" | "glow" => "neon-prism",
        _ => "aurora-island",
    }
}
/// Canonicalizes running-app indicator style into `"glow"` | `"dot"` | `"pill"` | `"line"`.
pub(crate) fn canonical_dock_indicator_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "glow" => "glow",
        "dot" => "dot",
        "line" | "bar" | "underline" => "line",
        _ => "pill",
    }
}
/// Canonicalizes Dock icon hover effect into `"lift"` | `"wave"` | `"glow"` | `"scale"`.
pub(crate) fn canonical_dock_hover_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "wave" => "wave",
        "glow" => "glow",
        "scale" => "scale",
        _ => "lift",
    }
}
/// Canonicalizes 4-zone Dock widget placement into
/// `"far-left"` | `"apps-left"` | `"apps-right"` | `"far-right"`,
/// migrating legacy `"before-apps"` / `"after-apps"` cleanly.
pub(crate) fn canonical_dock_widget_zone(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "far-left" | "left" => "far-left",
        "apps-left" | "before-apps" => "apps-left",
        "apps-right" | "after-apps" => "apps-right",
        "far-right" | "right" => "far-right",
        _ => "far-right",
    }
}

/// Trims, drops empty entries, and deduplicates pinned Dock folder paths case-insensitively.
pub(crate) fn normalize_dock_folders(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for entry in raw {
        let trimmed = entry.trim();
        if !trimmed.is_empty()
            && !out
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
        {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Builds deterministic default 4-zone assignments for all 66 catalog Dock widgets.
pub(crate) fn default_dock_widget_zones() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for entry in DOCK_WIDGET_CATALOG {
        let default_zone = match entry.category {
            WidgetGalleryFilter::System | WidgetGalleryFilter::Network => "far-left",
            WidgetGalleryFilter::Media => "apps-left",
            WidgetGalleryFilter::Productivity => "apps-right",
            WidgetGalleryFilter::Core
            | WidgetGalleryFilter::DeveloperAi
            | WidgetGalleryFilter::All
            | WidgetGalleryFilter::Desktop19 => "far-right",
        };
        map.insert(entry.id.to_string(), default_zone.to_string());
    }
    for cfg in default_dock_widgets() {
        map.insert(
            cfg.kind.clone(),
            canonical_dock_widget_zone(cfg.effective_zone()).to_string(),
        );
    }
    map
}

impl StudioState {
    /// Hydrates `StudioState` directly from persisted `ShellRuntimePreferences`, active theme ID,
    /// and currently enabled Dock widget IDs so `--studio` always opens reflecting live state.
    pub fn from_preferences(
        source_prefs: &ShellRuntimePreferences,
        active_theme_id: &str,
        enabled_widget_ids: &[String],
    ) -> Self {
        let dock_bar_layout = canonical_dock_bar_layout(&source_prefs.dock_bar_layout).to_string();
        let dock_hub_style = canonical_dock_hub_style(&source_prefs.dock_hub_style).to_string();
        let control_center_style =
            canonical_control_center_style(&source_prefs.control_center_style).to_string();
        let dock_status_style =
            canonical_dock_status_style(&source_prefs.dock_status_style).to_string();
        let notification_toast_style =
            canonical_notification_toast_style(&source_prefs.notification_toast_style).to_string();
        let dock_indicator_style =
            canonical_dock_indicator_style(&source_prefs.dock_indicator_style).to_string();
        let dock_hover_style =
            canonical_dock_hover_style(&source_prefs.dock_hover_style).to_string();
        let widgets_locked = source_prefs.widgets_locked;
        let dock_folders =
            normalize_dock_folders(source_prefs.dock_folder_paths.as_deref().unwrap_or(&[]));
        let contrast_boost = source_prefs.theme_contrast_boost.clamp(0.0, 1.0);
        let sync_theme_to_widgets = source_prefs.sync_theme_to_widgets;

        let mut prefs = source_prefs.clone();
        prefs.normalize();
        // Preserve canonical v9.0 values that `ShellRuntimePreferences::normalize` may fold.
        prefs.dock_bar_layout = dock_bar_layout.clone();
        prefs.dock_hub_style = dock_hub_style.clone();
        prefs.control_center_style = control_center_style.clone();
        prefs.dock_status_style = dock_status_style.clone();
        prefs.notification_toast_style = notification_toast_style.clone();
        prefs.dock_indicator_style = dock_indicator_style.clone();
        prefs.dock_hover_style = dock_hover_style.clone();
        prefs.dock_folder_paths = (!dock_folders.is_empty()).then(|| dock_folders.clone());
        prefs.widgets_locked = widgets_locked;
        prefs.theme_contrast_boost = contrast_boost;
        prefs.sync_theme_to_widgets = sync_theme_to_widgets;

        let requested_theme = if !active_theme_id.trim().is_empty() {
            active_theme_id.trim()
        } else {
            prefs
                .effective_active_theme_id()
                .unwrap_or("aurora-glass-dark")
        };
        let canonical = canonical_theme_id(requested_theme).to_string();
        prefs.active_theme_id = Some(canonical.clone());

        let mut user_overrides = UserOverrides {
            contrast_boost: prefs.theme_contrast_boost.clamp(0.0, 1.0),
            ..Default::default()
        };
        if let Some(custom) = prefs.theme_customization(&canonical) {
            user_overrides.colors = custom.clone();
        }
        if let Some(mat_str) = prefs.effective_material_override() {
            user_overrides.material = Some(MaterialKind::from_str_lossy(mat_str));
        }
        if let Some(blur) = prefs.effective_blur_sigma_override() {
            user_overrides.blur_sigma = Some(blur);
        }
        if let Some(op) = prefs.effective_surface_opacity_override() {
            user_overrides.colors.surface_opacity = Some(f64::from(op));
        }

        let win = WindowsSystemPalette::default();
        let snap = resolve_theme_by_id(&canonical, &win, Some(&user_overrides));

        let active_material = user_overrides.material.unwrap_or(snap.material.kind);
        let blur_sigma = user_overrides
            .blur_sigma
            .unwrap_or(snap.material.blur_sigma);
        let surface_opacity = prefs
            .effective_surface_opacity_override()
            .unwrap_or(snap.material.tint_opacity);
        let icon_look = IconLook::from_str_lossy(prefs.effective_icon_look());

        let enabled_dock_widgets: BTreeSet<String> = if !enabled_widget_ids.is_empty() {
            enabled_widget_ids
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        } else if let Some(saved_ids) = prefs.effective_enabled_dock_widget_ids() {
            saved_ids.iter().cloned().collect()
        } else {
            DOCK_WIDGET_CATALOG
                .iter()
                .filter(|w| w.default_enabled)
                .map(|w| w.id.to_string())
                .collect()
        };

        let enabled_desktop_widgets: BTreeSet<String> = DESKTOP_WIDGET_CATALOG
            .iter()
            .filter(|w| w.default_enabled)
            .map(|w| w.id.to_string())
            .collect();

        Self {
            prefs,
            active_theme_id: snap.id.clone(),
            windows_palette: win,
            user_overrides,
            active_material,
            blur_sigma,
            surface_opacity,
            icon_look,
            dock_bar_layout,
            dock_hub_style,
            control_center_style,
            dock_status_style,
            notification_toast_style,
            dock_indicator_style,
            dock_hover_style,
            dock_folders,
            widgets_locked,
            desktop_widgets_edit_active: false,
            desktop_widget_skin: "clear-crystal".to_string(),
            dock_widget_zones: default_dock_widget_zones(),
            dock_widget_variants: HashMap::new(),
            desktop_widget_variants: HashMap::new(),
            hsv_slot: ColorSlot::AccentPrimary,
            hsv: HsvColor::from_color(snap.accent_primary),
            active_section: StudioSection::ThemesAndOptics,
            themes_sub_tab: ThemesSubTab::PresetThemes,
            dock_sub_tab: DockSubTab::DesignStyle,
            theme_filter: ThemeGalleryFilter::Signature,
            arch_filter: 0,
            widget_filter: WidgetGalleryFilter::All,
            enabled_dock_widgets,
            enabled_desktop_widgets,
            cycling_groups_enabled: true,
            conditional_visibility_enabled: true,
            active_desktop_preset: "atelier-showcase".into(),
            profiles: default_workspace_profiles(),
            active_profile_id: "profile-personal".into(),
            onboarding_step: 0,
            search_query: String::new(),
            search_focused: false,
            highlighted_setting_id: None,
            viewport_w_dip: STUDIO_DEFAULT_WIDTH_DIP,
            viewport_h_dip: STUDIO_DEFAULT_HEIGHT_DIP,
            is_maximized: false,
            scroll_y: 0.0,
            max_scroll_y: 0.0,
            design_section_anchors: [0.0, 960.0, 620.0, 1200.0],
            hovered_node: None,
            pressed_node: None,
            focused_node: None,
            keyboard_focus_visible: false,
            glass_guard_status: GlassGuardStatus::Verified,
            glass_fallback_reason: None,
            live_toast: Some("✓ Canlı Uygulandı".into()),
            status_banner: None,
            wallpaper_status_msg: None,
            update_phase: StudioUpdatePhase::Idle,
            preview: PreviewFixture::default(),
            revision: 1,
            pending_commands: Vec::new(),
        }
    }

    /// Overlays persisted Dock widget 4-zone assignments from `widgets_layout.json`.
    pub fn hydrate_dock_widget_zones(&mut self, configs: &[DockWidgetConfig]) {
        for cfg in configs {
            let key = cfg.kind.trim();
            if !key.is_empty() {
                let raw_zone = if cfg.zone.trim().is_empty() {
                    cfg.effective_zone()
                } else {
                    cfg.zone.as_str()
                };
                self.dock_widget_zones.insert(
                    key.to_ascii_lowercase(),
                    canonical_dock_widget_zone(raw_zone).to_string(),
                );
            }
        }
        self.bump_revision();
    }

    /// Hydrates the active Desktop Widget surface skin from persisted desktop widget state.
    pub fn hydrate_desktop_skin(&mut self, skin: &str) {
        self.desktop_widget_skin = canonical_desktop_widget_skin(skin).to_string();
        self.bump_revision();
    }

    /// Replaces the displayed pinned Dock folder paths cleanly (syncing `prefs.dock_folder_paths`).
    pub fn hydrate_dock_folders(&mut self, folders: &[String]) {
        self.dock_folders = normalize_dock_folders(folders);
        self.prefs.dock_folder_paths =
            (!self.dock_folders.is_empty()).then(|| self.dock_folders.clone());
        self.bump_revision();
    }

    /// Builder variant allowing tests or hosts to supply initial pinned Dock folder paths.
    pub fn with_dock_folders<I, S>(mut self, folders: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let raw: Vec<String> = folders.into_iter().map(Into::into).collect();
        self.hydrate_dock_folders(&raw);
        self
    }

    /// Overlays persisted Dock widget visual variants from `widgets_layout.json`.
    pub fn hydrate_dock_widget_variants(&mut self, widgets: &[DockWidgetConfig]) {
        for cfg in widgets {
            let key = cfg.kind.trim().to_ascii_lowercase();
            if !key.is_empty() {
                let c = canonical_dock_widget_variant(&key, &cfg.variant);
                self.dock_widget_variants.insert(key, c.to_string());
            }
        }
        self.bump_revision();
    }

    /// Builder variant allowing tests or hosts to supply the initial Desktop Widget skin.
    pub fn with_desktop_skin(mut self, skin: &str) -> Self {
        self.desktop_widget_skin = canonical_desktop_widget_skin(skin).to_string();
        self
    }

    /// Builder variant allowing tests or hosts to supply explicit `(widget_id, variant)` pairs.
    pub fn with_dock_widget_variants<I, K, V>(mut self, variants: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: AsRef<str>,
    {
        for (k, v) in variants {
            let key = k.into().trim().to_ascii_lowercase();
            if !key.is_empty() {
                let c = canonical_dock_widget_variant(&key, v.as_ref());
                self.dock_widget_variants.insert(key, c.to_string());
            }
        }
        self
    }

    /// Returns the active canonical visual variant for `widget_id` (default `"default"`).
    pub fn dock_widget_variant(&self, widget_id: &str) -> &str {
        self.dock_widget_variants
            .get(widget_id)
            .map(String::as_str)
            .unwrap_or("default")
    }

    /// Overlays persisted Desktop widget variants & mounted kinds from `widgets_layout.json`.
    pub fn hydrate_desktop_widget_variants(&mut self, widgets: &[DesktopWidgetInstance]) {
        self.enabled_desktop_widgets.clear();
        for w in widgets {
            let key = w.kind.trim().to_ascii_lowercase();
            if !key.is_empty() {
                self.enabled_desktop_widgets.insert(key.clone());
                let c = canonical_desktop_widget_variant(&key, &w.variant);
                self.desktop_widget_variants.insert(key, c.to_string());
            }
        }
        self.bump_revision();
    }

    /// Builder variant allowing tests or hosts to supply explicit Desktop `(kind, variant)` pairs.
    pub fn with_desktop_widget_variants<I, K, V>(mut self, variants: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: AsRef<str>,
    {
        for (k, v) in variants {
            let key = k.into().trim().to_ascii_lowercase();
            if !key.is_empty() {
                let c = canonical_desktop_widget_variant(&key, v.as_ref());
                self.desktop_widget_variants.insert(key, c.to_string());
            }
        }
        self
    }

    /// Returns the active canonical Desktop widget visual variant for `kind`.
    pub fn desktop_widget_variant(&self, kind: &str) -> &str {
        let trimmed = kind.trim();
        self.desktop_widget_variants
            .get(trimmed)
            .or_else(|| {
                self.desktop_widget_variants
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(trimmed))
                    .map(|(_, v)| v)
            })
            .map(String::as_str)
            .unwrap_or_else(|| {
                desktop_widget_variant_options(trimmed)
                    .first()
                    .map(|&(id, _)| id)
                    .unwrap_or("default")
            })
    }

    /// Builder variant allowing tests or hosts to supply explicit `(widget_id, zone)` pairs.
    pub fn with_dock_widget_zones<I, K, V>(mut self, zones: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: AsRef<str>,
    {
        for (k, v) in zones {
            let key = k.into();
            if !key.trim().is_empty() {
                self.dock_widget_zones.insert(
                    key.trim().to_ascii_lowercase(),
                    canonical_dock_widget_zone(v.as_ref()).to_string(),
                );
            }
        }
        self
    }

    /// Returns the active canonical 4-zone placement for `widget_id`.
    pub fn dock_widget_zone(&self, widget_id: &str) -> &str {
        self.dock_widget_zones
            .get(widget_id)
            .map(String::as_str)
            .unwrap_or("far-right")
    }

    /// Returns built-in themes sorted flagship-first when filter is `All`, or filtered by category.
    pub fn visible_theme_packs(&self) -> Vec<ThemePack> {
        let all = built_in_theme_packs();
        if self.theme_filter != ThemeGalleryFilter::All {
            return all
                .into_iter()
                .filter(|p| self.theme_filter.matches(p.category))
                .collect();
        }
        const FLAGSHIP_HEAD: &[&str] = &["aurora-glass-dark", "aurora-glass-light"];
        const FLAGSHIP_TAIL: &[&str] = &[
            "oled-obsidian-dark",
            "warm-latte-light",
            "braun-atelier-theme",
            "aurora-high-contrast",
        ];
        let mut ordered = Vec::with_capacity(all.len());
        for &id in FLAGSHIP_HEAD
            .iter()
            .chain(SIGNATURE_THEME_IDS.iter())
            .chain(FLAGSHIP_TAIL.iter())
        {
            if let Some(pack) = all.iter().find(|p| p.id == id) {
                ordered.push(pack.clone());
            }
        }
        for pack in all {
            if !ordered.iter().any(|p| p.id == pack.id) {
                ordered.push(pack);
            }
        }
        ordered
    }

    pub fn pref_value(&self, id: PrefToggleId) -> bool {
        match id {
            PrefToggleId::ReserveWorkArea => self.prefs.effective_reserve_pref(),
            PrefToggleId::PerMonitorFilter => self.prefs.per_monitor_window_filter,
            PrefToggleId::HideNativeTaskbar => self.prefs.hide_native_taskbar_while_active,
            PrefToggleId::TeamsPresence => self.prefs.dock_presence_badges_enabled,
            PrefToggleId::PerAppAudio => self.prefs.dock_per_app_audio_enabled,
            PrefToggleId::ShowClockSeconds => self.prefs.show_clock_seconds,
            PrefToggleId::CrownPinned => self.prefs.crown_pinned,
            PrefToggleId::IslandBtPopin => self.prefs.island_bt_popin,
            PrefToggleId::IslandPrivacyGuard => self.prefs.island_privacy_guard,
            PrefToggleId::HardwareOsd => self.prefs.hardware_osd_enabled,
            PrefToggleId::WinKeyOmni => self.prefs.win_key_opens_omni_search,
            PrefToggleId::ClipboardAutoPaste => self.prefs.clipboard_auto_paste_enabled,
            PrefToggleId::NotificationBridge => self.prefs.system_notification_bridge_enabled,
            PrefToggleId::SnapZones => self.prefs.snap_zones_enabled,
            PrefToggleId::AltDrag => self.prefs.alt_drag_enabled,
            PrefToggleId::EcoLowBattery => self.prefs.eco_mode_auto_on_low_battery,
            PrefToggleId::AutoCheckUpdates => self.prefs.auto_check_updates_enabled,
            PrefToggleId::AutoDayNight => self.prefs.auto_day_night_theme,
            PrefToggleId::WidgetsEnabled => self.prefs.widgets_enabled,
            PrefToggleId::WidgetsSnapGrid => self.prefs.widgets_snap_grid,
            PrefToggleId::IslandHoverOpen => self.prefs.island_hover_open,
            PrefToggleId::DockScrubGestures => self.prefs.dock_scrub_gestures_enabled,
            PrefToggleId::WidgetsLocked => self.widgets_locked,
            PrefToggleId::AutoSyncThemeWallpaper => self.prefs.auto_sync_theme_wallpaper,
            PrefToggleId::SyncThemeToWidgets => self.prefs.sync_theme_to_widgets,
        }
    }
}
