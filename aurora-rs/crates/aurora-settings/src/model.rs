//! Complete Settings Studio state (`StudioState`), sections, live zero-worker preview fixture,
//! and typed `StudioCommand`s. Hydration & preference lookup live in `model_hydrate.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aurora_core::{ColorMode, ShellRuntimePreferences, WorkspaceProfile};
use aurora_design::{
    canonical_theme_id, resolve_theme_by_id, IconLook, MaterialKind, MaterialSpec, ThemeSnapshot,
    UserOverrides, WindowsSystemPalette,
};
use aurora_render::{IconKind, NodeId};
use aurora_storage::{GlassFallbackReason, GlassGuardStatus};

use crate::hsv::HsvColor;
pub use crate::model_tabs::{ColorSlot, DockSubTab, ThemeGalleryFilter, ThemesSubTab};
pub use crate::studio_updater::StudioUpdatePhase;
pub use crate::widgets_catalog::{
    DesktopWidgetSkinSpec, WidgetCatalogEntry, WidgetGalleryFilter, DESKTOP_PRESETS,
    DESKTOP_WIDGET_SKINS,
};

/// All 8 top-level navigation sections of the On-Demand Settings Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StudioSection {
    Overview,
    ThemesAndOptics,
    DockAndShell,
    DynamicIsland,
    WidgetsGallery,
    ToolsAndPrivacy,
    SystemAndRecovery,
    Onboarding,
}

impl StudioSection {
    pub const ALL: [Self; 8] = [
        Self::Overview,
        Self::ThemesAndOptics,
        Self::DockAndShell,
        Self::DynamicIsland,
        Self::WidgetsGallery,
        Self::ToolsAndPrivacy,
        Self::SystemAndRecovery,
        Self::Onboarding,
    ];

    pub const PRIMARY: [Self; 6] = [
        Self::Overview,
        Self::ThemesAndOptics,
        Self::DockAndShell,
        Self::DynamicIsland,
        Self::WidgetsGallery,
        Self::ToolsAndPrivacy,
    ];

    pub const FOOTER: [Self; 2] = [Self::SystemAndRecovery, Self::Onboarding];

    pub const fn index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::ThemesAndOptics => 1,
            Self::DockAndShell => 2,
            Self::DynamicIsland => 3,
            Self::WidgetsGallery => 4,
            Self::ToolsAndPrivacy => 5,
            Self::SystemAndRecovery => 6,
            Self::Onboarding => 7,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn title_tr(self) -> &'static str {
        match self {
            Self::Overview => "Genel Bakış",
            Self::ThemesAndOptics => "Tasarım Stüdyosu",
            Self::DockAndShell => "Dock ve Kabuk",
            Self::DynamicIsland => "Dynamic Island",
            Self::WidgetsGallery => "Widget Galerisi",
            Self::ToolsAndPrivacy => "Araçlar ve Gizlilik",
            Self::SystemAndRecovery => "Sistem ve Kurtarma",
            Self::Onboarding => "Başlangıç Sihirbazı",
        }
    }

    pub const fn icon(self) -> IconKind {
        match self {
            Self::Overview => IconKind::Activity,
            Self::ThemesAndOptics => IconKind::Palette,
            Self::DockAndShell => IconKind::Layers,
            Self::DynamicIsland => IconKind::Sparkles,
            Self::WidgetsGallery => IconKind::Grid,
            Self::ToolsAndPrivacy => IconKind::Sliders,
            Self::SystemAndRecovery => IconKind::Refresh,
            Self::Onboarding => IconKind::Bolt,
        }
    }
}

/// Pure cached fixture driving the interactive live Preview Stage (spawns ZERO extra workers!).
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewFixture {
    pub clock_hhmmss: String,
    pub date_short: String,
    pub weather_temp: String,
    pub weather_city: String,
    pub media_title: String,
    pub media_artist: String,
    pub battery_percent: u8,
    pub bt_device_label: String,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub teams_unread: u32,
    pub clipboard_count: u32,
    pub notification_count: u32,
    pub aurora_version: String,
    pub update_status_label: String,
}

impl Default for PreviewFixture {
    fn default() -> Self {
        Self {
            clock_hhmmss: "14:28:09".into(),
            date_short: "28 Ara Pzt".into(),
            weather_temp: "19°C".into(),
            weather_city: "İstanbul".into(),
            media_title: "Aurora Nocturne".into(),
            media_artist: "Hans Zimmer".into(),
            battery_percent: 86,
            bt_device_label: "XM5 · %79".into(),
            cpu_percent: 24,
            ram_percent: 41,
            teams_unread: 3,
            clipboard_count: 148,
            notification_count: 12,
            aurora_version: format!("v{}", aurora_core::AURORA_VERSION),
            update_status_label: "Henüz denetlenmedi · SHA-256 & WinVerifyTrust korumalı".into(),
        }
    }
}

/// Typed action emitted by the Settings Studio to the host shell (`aurora-app`).
#[derive(Debug, Clone, PartialEq)]
pub enum StudioCommand {
    SelectTheme(String),
    ApplyThemeWallpaper(String),
    RestoreOriginalWallpaper,
    ToggleDarkLight(ColorMode),
    UpdateCustomColor { slot: ColorSlot, hex: String },
    ResetCustomColors,
    ExtractWallpaperAccent,
    SetMaterial(MaterialKind),
    SetBlurSigma(f32),
    SetSurfaceOpacity(f32),
    SetContrastBoost(f32),
    SetIconLook(IconLook),
    SetShellArchitecture(String),
    SetDockBarLayout(String),
    SetIslandStyle(String),
    SetIslandIdleMode(String),
    SetIslandVisibilityMode(String),
    SetIslandHoverOpen(bool),
    SetDockEdge(String),
    SetDockDensity(String),
    SetDockVisibilityMode(String),
    SetDockScale(i32),
    SetDockIconSize(i32),
    SetDockMagnification(i32),
    SetDockHubStyle(String),
    SetControlCenterStyle(String),
    SetDockStatusStyle(String),
    SetNotificationToastStyle(String),
    SetDockIndicatorStyle(String),
    SetDockHoverStyle(String),
    SetReserveWorkArea(bool),
    SetPerMonitorFilter(bool),
    SetEmptyDockDoubleClick(String),
    SetEmptyDockMiddleClick(String),
    SetEmptyDockWheel(String),
    SetAppMiddleClick(String),
    SetDockScrubEnabled(bool),
    AddDockFolder,
    RemoveDockFolder(String),
    TogglePreference { key: String, enabled: bool },
    ToggleDockWidget { widget_id: String, enabled: bool },
    ToggleDesktopWidget { widget_id: String, enabled: bool },
    SetDockWidgetZone { widget_id: String, zone: String },
    SetDockWidgetVariant { widget_id: String, variant: String },
    SetDesktopWidgetVariant { widget_id: String, variant: String },
    MoveDockWidgetOrder { widget_id: String, delta: i32 },
    SetDesktopWidgetSkin(String),
    ToggleDesktopWidgetsEdit,
    SetWidgetsLocked(bool),
    SetCyclingGroupsEnabled(bool),
    SetConditionalVisibilityEnabled(bool),
    ApplyDesktopPreset(String),
    ImportCustomWidgetManifest,
    SelectWorkspaceProfile(String),
    RunSelfHeal,
    ExportBackup,
    ImportBackup,
    RestoreWindowsTaskbar,
    LaunchSafeMode,
    ResetGlassGuard,
    CheckForUpdates,
    DownloadAndInstallUpdate(aurora_core::ReleaseManifest),
    OpenReleasePage,
    CompleteOnboarding,
    ResetSectionDefaults(StudioSection),
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
}

/// Authoritative in-memory state for the Pure Native On-Demand Settings & Theme Studio.
#[derive(Debug, Clone)]
pub struct StudioState {
    pub prefs: ShellRuntimePreferences,
    pub active_theme_id: String,
    pub windows_palette: WindowsSystemPalette,
    pub user_overrides: UserOverrides,
    pub active_material: MaterialKind,
    pub blur_sigma: f32,
    pub surface_opacity: f32,
    pub icon_look: IconLook,
    pub dock_bar_layout: String,
    pub dock_hub_style: String,
    pub control_center_style: String,
    pub dock_status_style: String,
    pub notification_toast_style: String,
    pub dock_indicator_style: String,
    pub dock_hover_style: String,
    pub dock_folders: Vec<String>,
    pub widgets_locked: bool,
    pub desktop_widgets_edit_active: bool,
    pub desktop_widget_skin: String,
    pub dock_widget_zones: BTreeMap<String, String>,
    pub dock_widget_variants: HashMap<String, String>,
    pub desktop_widget_variants: HashMap<String, String>,
    pub hsv_slot: ColorSlot,
    pub hsv: HsvColor,
    pub active_section: StudioSection,
    pub themes_sub_tab: ThemesSubTab,
    pub dock_sub_tab: DockSubTab,
    pub theme_filter: ThemeGalleryFilter,
    pub arch_filter: u8,
    pub widget_filter: WidgetGalleryFilter,
    pub enabled_dock_widgets: BTreeSet<String>,
    pub enabled_desktop_widgets: BTreeSet<String>,
    pub cycling_groups_enabled: bool,
    pub conditional_visibility_enabled: bool,
    pub active_desktop_preset: String,
    pub profiles: Vec<WorkspaceProfile>,
    pub active_profile_id: String,
    pub onboarding_step: u8,
    pub search_query: String,
    pub search_focused: bool,
    pub highlighted_setting_id: Option<String>,
    pub viewport_w_dip: f32,
    pub viewport_h_dip: f32,
    pub is_maximized: bool,
    pub scroll_y: f32,
    pub max_scroll_y: f32,
    pub(crate) design_section_anchors: [f32; 4],
    pub hovered_node: Option<NodeId>,
    pub pressed_node: Option<NodeId>,
    pub focused_node: Option<NodeId>,
    pub keyboard_focus_visible: bool,
    pub glass_guard_status: GlassGuardStatus,
    pub glass_fallback_reason: Option<GlassFallbackReason>,
    pub live_toast: Option<String>,
    pub status_banner: Option<String>,
    pub wallpaper_status_msg: Option<String>,
    pub update_phase: StudioUpdatePhase,
    pub preview: PreviewFixture,
    pub revision: u64,
    pub(crate) pending_commands: Vec<StudioCommand>,
}

impl Default for StudioState {
    fn default() -> Self {
        Self::from_preferences(
            &ShellRuntimePreferences::default(),
            "aurora-glass-dark",
            &[],
        )
    }
}

impl StudioState {
    pub fn new(prefs: ShellRuntimePreferences, theme_id: &str) -> Self {
        Self::from_preferences(&prefs, theme_id, &[])
    }

    pub fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn drain_commands(&mut self) -> Vec<StudioCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    pub fn resolved_theme(&self) -> ThemeSnapshot {
        let canonical = canonical_theme_id(&self.active_theme_id);
        let mut overrides = self.user_overrides.clone();
        overrides.contrast_boost = self.prefs.theme_contrast_boost.clamp(0.0, 1.0);
        if let Some(custom) = self.prefs.theme_customization(canonical) {
            if overrides.colors.accent_primary.is_none() {
                overrides.colors.accent_primary = custom.accent_primary.clone();
            }
            if overrides.colors.accent_secondary.is_none() {
                overrides.colors.accent_secondary = custom.accent_secondary.clone();
            }
            if overrides.colors.surface1.is_none() {
                overrides.colors.surface1 = custom.surface1.clone();
            }
            if overrides.colors.surface2.is_none() {
                overrides.colors.surface2 = custom.surface2.clone();
            }
        }
        if overrides.blur_sigma.is_none() {
            overrides.blur_sigma = self.prefs.effective_blur_sigma_override();
        }
        if overrides.colors.surface_opacity.is_none() {
            if let Some(op) = self.prefs.effective_surface_opacity_override() {
                overrides.colors.surface_opacity = Some(f64::from(op));
            }
        }
        if overrides.material.is_none() {
            overrides.material = self
                .prefs
                .effective_material_override()
                .map(MaterialKind::from_str_lossy);
        }
        resolve_theme_by_id(canonical, &self.windows_palette, Some(&overrides))
    }

    /// Resolves the Settings Studio window's own high-legibility material (`FrostedMica` in dark,
    /// `PorcelainMatte` / `FrostedMica` in light, `ForcedHighContrast` when OS HC is active).
    pub fn resolved_studio_material(&self, theme: &ThemeSnapshot) -> MaterialSpec {
        let kind = if theme.is_high_contrast {
            MaterialKind::ForcedHighContrast
        } else if theme.color_mode == ColorMode::Light
            && theme.material.kind == MaterialKind::PorcelainMatte
        {
            MaterialKind::PorcelainMatte
        } else {
            MaterialKind::FrostedMica
        };
        MaterialSpec::resolve(
            kind,
            theme.color_mode,
            theme.surface1,
            theme.border_strong,
            theme.is_high_contrast,
            self.windows_palette.transparency_enabled,
        )
    }
}
