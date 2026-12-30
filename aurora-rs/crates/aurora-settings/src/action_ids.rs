//! Typed hit-test action encoding shared across chrome, pages, and window event dispatch.

use aurora_design::{IconLook, MaterialKind};
use aurora_render::{HitAction, NodeId};

use crate::model::{
    ColorSlot, DockSubTab, StudioSection, ThemeGalleryFilter, ThemesSubTab, WidgetGalleryFilter,
};

/// High-level semantic action decoded from a `LayoutNode`'s `HitAction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StudioHitTarget {
    WindowMinimize,
    WindowMaximize,
    WindowClose,
    TitlebarDrag,
    SearchBox,
    SearchClear,
    SearchResult(u16),
    ToggleDarkLight,
    SelectSection(StudioSection),
    JumpConfigStep(u8),
    ResetSectionDefaults,
    // Themes & 2D HSV Studio
    SetThemesSubTab(ThemesSubTab),
    SelectTheme(u16),
    SetThemeFilter(ThemeGalleryFilter),
    ApplyThemeWallpaper,
    RestoreOriginalWallpaper,
    SelectColorSlot(ColorSlot),
    PickQuickSwatch(u8),
    HsvSvPad,
    HsvHueBar,
    ExtractWallpaperAccent,
    ResetCustomColors,
    SelectMaterial(MaterialKind),
    BlurSlider,
    OpacitySlider,
    ContrastSlider,
    SetContrastPreset(u8),
    SelectIconLook(IconLook),
    // Dock & Shell + Dynamic Island
    SetDockSubTab(DockSubTab),
    SelectDockArch(u16),
    SetDockBarLayout(u8),
    SetArchFilter(u8),
    SelectIslandStyle(u16),
    SetDockEdge(u8),
    SetDockDensity(u8),
    SetDockVisibility(u8),
    DockScaleSlider,
    DockIconSizeSlider,
    SetDockIconSizePreset(u8),
    DockMagSlider,
    SetHubStyle(u8),
    SetControlCenterStyle(u8),
    SetDockStatusStyle(u8),
    SetNotificationToastStyle(u8),
    SetDockIndicatorStyle(u8),
    SetDockHoverStyle(u8),
    SetIslandVisibility(u8),
    SetIslandIdleMode(u8),
    // Mouse & Gestures (Bug #5)
    SetEmptyDockDoubleClick(u8),
    SetEmptyDockMiddleClick(u8),
    SetEmptyDockWheel(u8),
    SetAppMiddleClick(u8),
    AddDockFolder,
    RemoveDockFolder(u16),
    // Preferences toggles
    TogglePref(PrefToggleId),
    // Widgets Gallery
    SetWidgetFilter(WidgetGalleryFilter),
    ToggleDockWidget(u16),
    ToggleDesktopWidget(u16),
    SetDockWidgetZone { widget_idx: u16, zone_idx: u8 },
    SetDockWidgetVariant { widget_idx: u16, variant_idx: u8 },
    SetDesktopWidgetVariant { widget_idx: u16, variant_idx: u8 },
    MoveDockWidgetOrder { widget_idx: u16, delta: i8 },
    SetDesktopWidgetSkin(u8),
    ToggleDesktopWidgetsEdit,
    ToggleCyclingGroups,
    ToggleConditionalVisibility,
    SelectDesktopPreset(u8),
    ImportCustomWidget,
    // Tools, System & Onboarding
    SelectProfile(u8),
    RunSelfHeal,
    ExportBackup,
    ImportBackup,
    RestoreTaskbar,
    LaunchSafeMode,
    ResetGlassGuard,
    CheckUpdates,
    InstallUpdate,
    OpenReleasePage,
    OnboardingPrev,
    OnboardingNext,
    OnboardingFinish,
}

/// Strongly typed preference toggle identifiers rendered across Settings pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum PrefToggleId {
    ReserveWorkArea = 1,
    PerMonitorFilter = 2,
    HideNativeTaskbar = 3,
    TeamsPresence = 4,
    PerAppAudio = 5,
    ShowClockSeconds = 6,
    CrownPinned = 7,
    IslandBtPopin = 8,
    IslandPrivacyGuard = 9,
    HardwareOsd = 10,
    WinKeyOmni = 11,
    ClipboardAutoPaste = 12,
    NotificationBridge = 13,
    SnapZones = 14,
    AltDrag = 15,
    EcoLowBattery = 16,
    AutoCheckUpdates = 17,
    AutoDayNight = 18,
    WidgetsEnabled = 19,
    WidgetsSnapGrid = 20,
    IslandHoverOpen = 21,
    DockScrubGestures = 22,
    WidgetsLocked = 23,
    AutoSyncThemeWallpaper = 24,
    SyncThemeToWidgets = 25,
}

impl PrefToggleId {
    pub fn from_u16(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::ReserveWorkArea),
            2 => Some(Self::PerMonitorFilter),
            3 => Some(Self::HideNativeTaskbar),
            4 => Some(Self::TeamsPresence),
            5 => Some(Self::PerAppAudio),
            6 => Some(Self::ShowClockSeconds),
            7 => Some(Self::CrownPinned),
            8 => Some(Self::IslandBtPopin),
            9 => Some(Self::IslandPrivacyGuard),
            10 => Some(Self::HardwareOsd),
            11 => Some(Self::WinKeyOmni),
            12 => Some(Self::ClipboardAutoPaste),
            13 => Some(Self::NotificationBridge),
            14 => Some(Self::SnapZones),
            15 => Some(Self::AltDrag),
            16 => Some(Self::EcoLowBattery),
            17 => Some(Self::AutoCheckUpdates),
            18 => Some(Self::AutoDayNight),
            19 => Some(Self::WidgetsEnabled),
            20 => Some(Self::WidgetsSnapGrid),
            21 => Some(Self::IslandHoverOpen),
            22 => Some(Self::DockScrubGestures),
            23 => Some(Self::WidgetsLocked),
            24 => Some(Self::AutoSyncThemeWallpaper),
            25 => Some(Self::SyncThemeToWidgets),
            _ => None,
        }
    }

    pub const fn key_name(self) -> &'static str {
        match self {
            Self::ReserveWorkArea => "reserve_work_area",
            Self::PerMonitorFilter => "per_monitor_filter",
            Self::HideNativeTaskbar => "hide_native_taskbar",
            Self::TeamsPresence => "teams_presence",
            Self::PerAppAudio => "per_app_audio",
            Self::ShowClockSeconds => "show_clock_seconds",
            Self::CrownPinned => "crown_pinned",
            Self::IslandBtPopin => "island_bt_popin",
            Self::IslandPrivacyGuard => "island_privacy_guard",
            Self::HardwareOsd => "hardware_osd",
            Self::WinKeyOmni => "win_key_omni",
            Self::ClipboardAutoPaste => "clipboard_auto_paste",
            Self::NotificationBridge => "notification_bridge",
            Self::SnapZones => "snap_zones",
            Self::AltDrag => "alt_drag",
            Self::EcoLowBattery => "eco_low_battery",
            Self::AutoCheckUpdates => "auto_check_updates",
            Self::AutoDayNight => "auto_day_night",
            Self::WidgetsEnabled => "widgets_enabled",
            Self::WidgetsSnapGrid => "widgets_snap_grid",
            Self::IslandHoverOpen => "island_hover_open",
            Self::DockScrubGestures => "dock_scrub_gestures",
            Self::WidgetsLocked => "widgets_locked",
            Self::AutoSyncThemeWallpaper => "auto_sync_theme_wallpaper",
            Self::SyncThemeToWidgets => "sync_theme_to_widgets",
        }
    }
}

const TAG_WINDOW: u32 = 1;
const TAG_NAV: u32 = 2;
const TAG_SEARCH: u32 = 3;
const TAG_THEME: u32 = 4;
const TAG_OPTICS: u32 = 5;
const TAG_SHELL: u32 = 6;
const TAG_PREF: u32 = 7;
const TAG_WIDGET: u32 = 8;
const TAG_SYSTEM: u32 = 9;

impl StudioHitTarget {
    /// Deterministic `NodeId` derived directly from this target for stable hover/focus tracking.
    pub fn node_id(self) -> NodeId {
        let (tag, id) = self.encode_pair();
        NodeId(((u64::from(tag)) << 32) | (id & 0xFFFF_FFFF))
    }

    pub fn to_hit_action(self) -> HitAction {
        let (tag, id) = self.encode_pair();
        match self {
            Self::SearchBox => HitAction::TextInput(id),
            Self::BlurSlider
            | Self::OpacitySlider
            | Self::ContrastSlider
            | Self::DockScaleSlider
            | Self::DockIconSizeSlider
            | Self::DockMagSlider => HitAction::Slider(((u64::from(tag)) << 32) | id),
            Self::TitlebarDrag => HitAction::DragHandle(id),
            _ => HitAction::Custom { tag, id },
        }
    }

    pub fn from_hit_action(action: HitAction) -> Option<Self> {
        match action {
            HitAction::TextInput(1) => Some(Self::SearchBox),
            HitAction::DragHandle(4) => Some(Self::TitlebarDrag),
            HitAction::Slider(packed) => {
                let tag = (packed >> 32) as u32;
                let id = packed & 0xFFFF_FFFF;
                Self::decode_pair(tag, id)
            }
            HitAction::Custom { tag, id } => Self::decode_pair(tag, id),
            _ => None,
        }
    }

    fn encode_pair(self) -> (u32, u64) {
        match self {
            Self::WindowMinimize => (TAG_WINDOW, 1),
            Self::WindowMaximize => (TAG_WINDOW, 2),
            Self::WindowClose => (TAG_WINDOW, 3),
            Self::TitlebarDrag => (TAG_WINDOW, 4),
            Self::ToggleDarkLight => (TAG_WINDOW, 5),
            Self::ResetSectionDefaults => (TAG_WINDOW, 6),
            Self::SelectSection(s) => (TAG_NAV, s.index() as u64),
            Self::JumpConfigStep(step) => (TAG_NAV, 100 + u64::from(step.min(3))),
            Self::SearchBox => (TAG_SEARCH, 1),
            Self::SearchClear => (TAG_SEARCH, 2),
            Self::SearchResult(i) => (TAG_SEARCH, 100 + u64::from(i)),
            Self::SelectTheme(i) => (TAG_THEME, u64::from(i)),
            Self::SetThemeFilter(f) => (TAG_THEME, 1000 + f.index() as u64),
            Self::SetThemesSubTab(t) => (TAG_THEME, 2000 + t.index() as u64),
            Self::ApplyThemeWallpaper => (TAG_THEME, 3000),
            Self::RestoreOriginalWallpaper => (TAG_THEME, 3001),
            Self::SelectColorSlot(s) => (TAG_OPTICS, 1 + s.index() as u64),
            Self::PickQuickSwatch(i) => (TAG_OPTICS, 60 + u64::from(i.min(11))),
            Self::HsvSvPad => (TAG_OPTICS, 10),
            Self::HsvHueBar => (TAG_OPTICS, 11),
            Self::ExtractWallpaperAccent => (TAG_OPTICS, 12),
            Self::ResetCustomColors => (TAG_OPTICS, 13),
            Self::SelectMaterial(m) => (TAG_OPTICS, 20 + material_to_u64(m)),
            Self::BlurSlider => (TAG_OPTICS, 30),
            Self::OpacitySlider => (TAG_OPTICS, 31),
            Self::ContrastSlider => (TAG_OPTICS, 32),
            Self::SetContrastPreset(p) => (TAG_OPTICS, 35 + u64::from(p.min(2))),
            Self::SelectIconLook(l) => (TAG_OPTICS, 40 + icon_look_to_u64(l)),
            Self::SelectDockArch(i) => (TAG_SHELL, u64::from(i)),
            Self::SetArchFilter(f) => (TAG_SHELL, 100 + u64::from(f)),
            Self::SetDockSubTab(t) => (TAG_SHELL, 150 + t.index() as u64),
            Self::SelectIslandStyle(i) => (TAG_SHELL, 200 + u64::from(i)),
            Self::SetDockEdge(v) => (TAG_SHELL, 300 + u64::from(v)),
            Self::SetDockDensity(v) => (TAG_SHELL, 310 + u64::from(v)),
            Self::SetDockVisibility(v) => (TAG_SHELL, 320 + u64::from(v)),
            Self::DockScaleSlider => (TAG_SHELL, 330),
            Self::DockMagSlider => (TAG_SHELL, 331),
            Self::DockIconSizeSlider => (TAG_SHELL, 332),
            Self::SetDockIconSizePreset(v) => (TAG_SHELL, 333 + u64::from(v.min(4))),
            Self::SetHubStyle(v) => (TAG_SHELL, 340 + u64::from(v)),
            Self::SetControlCenterStyle(v) => (TAG_SHELL, 580 + u64::from(v)),
            Self::SetDockStatusStyle(v) => (TAG_SHELL, 590 + u64::from(v)),
            Self::SetNotificationToastStyle(v) => (TAG_SHELL, 600 + u64::from(v)),
            Self::SetIslandVisibility(v) => (TAG_SHELL, 350 + u64::from(v)),
            Self::SetIslandIdleMode(v) => (TAG_SHELL, 360 + u64::from(v)),
            Self::SetDockBarLayout(v) => (TAG_SHELL, 370 + u64::from(v)),
            Self::SetDockIndicatorStyle(v) => (TAG_SHELL, 380 + u64::from(v)),
            Self::SetDockHoverStyle(v) => (TAG_SHELL, 390 + u64::from(v)),
            Self::SetEmptyDockDoubleClick(v) => (TAG_SHELL, 400 + u64::from(v)),
            Self::SetEmptyDockMiddleClick(v) => (TAG_SHELL, 420 + u64::from(v)),
            Self::SetEmptyDockWheel(v) => (TAG_SHELL, 440 + u64::from(v)),
            Self::SetAppMiddleClick(v) => (TAG_SHELL, 460 + u64::from(v)),
            Self::AddDockFolder => (TAG_SHELL, 500),
            Self::RemoveDockFolder(i) => (TAG_SHELL, 510 + u64::from(i)),
            Self::TogglePref(p) => (TAG_PREF, p as u64),
            Self::SetWidgetFilter(f) => (TAG_WIDGET, f.index() as u64),
            Self::ToggleDockWidget(i) => (TAG_WIDGET, 100 + u64::from(i)),
            Self::ToggleDesktopWidget(i) => (TAG_WIDGET, 300 + u64::from(i)),
            Self::ToggleCyclingGroups => (TAG_WIDGET, 500),
            Self::ToggleConditionalVisibility => (TAG_WIDGET, 501),
            Self::ToggleDesktopWidgetsEdit => (TAG_WIDGET, 502),
            Self::SelectDesktopPreset(i) => (TAG_WIDGET, 600 + u64::from(i)),
            Self::ImportCustomWidget => (TAG_WIDGET, 700),
            Self::SetDesktopWidgetSkin(i) => (TAG_WIDGET, 800 + u64::from(i)),
            Self::SetDockWidgetZone {
                widget_idx,
                zone_idx,
            } => (
                TAG_WIDGET,
                1000 + u64::from(widget_idx) * 4 + u64::from(zone_idx.min(3)),
            ),
            Self::SetDockWidgetVariant {
                widget_idx,
                variant_idx,
            } => (
                TAG_WIDGET,
                10_000 + u64::from(widget_idx) * 32 + u64::from(variant_idx.min(31)),
            ),
            Self::SetDesktopWidgetVariant {
                widget_idx,
                variant_idx,
            } => (
                TAG_WIDGET,
                20_000 + u64::from(widget_idx) * 32 + u64::from(variant_idx.min(31)),
            ),
            Self::MoveDockWidgetOrder { widget_idx, delta } => (
                TAG_WIDGET,
                4000 + u64::from(widget_idx) * 2 + u64::from(delta >= 0),
            ),
            Self::SelectProfile(i) => (TAG_SYSTEM, u64::from(i)),
            Self::RunSelfHeal => (TAG_SYSTEM, 100),
            Self::ExportBackup => (TAG_SYSTEM, 101),
            Self::ImportBackup => (TAG_SYSTEM, 102),
            Self::RestoreTaskbar => (TAG_SYSTEM, 103),
            Self::LaunchSafeMode => (TAG_SYSTEM, 104),
            Self::ResetGlassGuard => (TAG_SYSTEM, 105),
            Self::CheckUpdates => (TAG_SYSTEM, 106),
            Self::InstallUpdate => (TAG_SYSTEM, 107),
            Self::OpenReleasePage => (TAG_SYSTEM, 108),
            Self::OnboardingPrev => (TAG_SYSTEM, 200),
            Self::OnboardingNext => (TAG_SYSTEM, 201),
            Self::OnboardingFinish => (TAG_SYSTEM, 202),
        }
    }

    fn decode_pair(tag: u32, id: u64) -> Option<Self> {
        match tag {
            TAG_WINDOW => match id {
                1 => Some(Self::WindowMinimize),
                2 => Some(Self::WindowMaximize),
                3 => Some(Self::WindowClose),
                4 => Some(Self::TitlebarDrag),
                5 => Some(Self::ToggleDarkLight),
                6 => Some(Self::ResetSectionDefaults),
                _ => None,
            },
            TAG_NAV => match id {
                100..=103 => Some(Self::JumpConfigStep((id - 100) as u8)),
                _ => StudioSection::from_index(id as usize).map(Self::SelectSection),
            },
            TAG_SEARCH => match id {
                1 => Some(Self::SearchBox),
                2 => Some(Self::SearchClear),
                100..=250 => Some(Self::SearchResult((id - 100) as u16)),
                _ => None,
            },
            TAG_THEME => match id {
                0..=999 => Some(Self::SelectTheme(id as u16)),
                1000..=1999 => {
                    ThemeGalleryFilter::from_index((id - 1000) as usize).map(Self::SetThemeFilter)
                }
                2000..=2999 => {
                    ThemesSubTab::from_index((id - 2000) as usize).map(Self::SetThemesSubTab)
                }
                3000 => Some(Self::ApplyThemeWallpaper),
                3001 => Some(Self::RestoreOriginalWallpaper),
                _ => None,
            },
            TAG_OPTICS => match id {
                1..=4 => ColorSlot::from_index((id - 1) as usize).map(Self::SelectColorSlot),
                10 => Some(Self::HsvSvPad),
                11 => Some(Self::HsvHueBar),
                12 => Some(Self::ExtractWallpaperAccent),
                13 => Some(Self::ResetCustomColors),
                20..=25 => material_from_u64(id - 20).map(Self::SelectMaterial),
                30 => Some(Self::BlurSlider),
                31 => Some(Self::OpacitySlider),
                32 => Some(Self::ContrastSlider),
                35..=37 => Some(Self::SetContrastPreset((id - 35) as u8)),
                40..=45 => icon_look_from_u64(id - 40).map(Self::SelectIconLook),
                60..=71 => Some(Self::PickQuickSwatch((id - 60) as u8)),
                _ => None,
            },
            TAG_SHELL => match id {
                0..=99 => Some(Self::SelectDockArch(id as u16)),
                100..=110 => Some(Self::SetArchFilter((id - 100) as u8)),
                150..=160 => DockSubTab::from_index((id - 150) as usize).map(Self::SetDockSubTab),
                200..=215 => Some(Self::SelectIslandStyle((id - 200) as u16)),
                300..=302 => Some(Self::SetDockEdge((id - 300) as u8)),
                310..=312 => Some(Self::SetDockDensity((id - 310) as u8)),
                320..=322 => Some(Self::SetDockVisibility((id - 320) as u8)),
                330 => Some(Self::DockScaleSlider),
                331 => Some(Self::DockMagSlider),
                332 => Some(Self::DockIconSizeSlider),
                333..=337 => Some(Self::SetDockIconSizePreset((id - 333) as u8)),
                340..=343 => Some(Self::SetHubStyle((id - 340) as u8)),
                350..=352 => Some(Self::SetIslandVisibility((id - 350) as u8)),
                360..=364 => Some(Self::SetIslandIdleMode((id - 360) as u8)),
                370..=372 => Some(Self::SetDockBarLayout((id - 370) as u8)),
                380..=383 => Some(Self::SetDockIndicatorStyle((id - 380) as u8)),
                390..=393 => Some(Self::SetDockHoverStyle((id - 390) as u8)),
                400..=410 => Some(Self::SetEmptyDockDoubleClick((id - 400) as u8)),
                420..=430 => Some(Self::SetEmptyDockMiddleClick((id - 420) as u8)),
                440..=450 => Some(Self::SetEmptyDockWheel((id - 440) as u8)),
                460..=470 => Some(Self::SetAppMiddleClick((id - 460) as u8)),
                500 => Some(Self::AddDockFolder),
                510..=573 => Some(Self::RemoveDockFolder((id - 510) as u16)),
                580..=584 => Some(Self::SetControlCenterStyle((id - 580) as u8)),
                590..=594 => Some(Self::SetDockStatusStyle((id - 590) as u8)),
                600..=604 => Some(Self::SetNotificationToastStyle((id - 600) as u8)),
                _ => None,
            },
            TAG_PREF => PrefToggleId::from_u16(id as u16).map(Self::TogglePref),
            TAG_WIDGET => match id {
                0..=10 => WidgetGalleryFilter::from_index(id as usize).map(Self::SetWidgetFilter),
                100..=250 => Some(Self::ToggleDockWidget((id - 100) as u16)),
                300..=450 => Some(Self::ToggleDesktopWidget((id - 300) as u16)),
                500 => Some(Self::ToggleCyclingGroups),
                501 => Some(Self::ToggleConditionalVisibility),
                502 => Some(Self::ToggleDesktopWidgetsEdit),
                600..=610 => Some(Self::SelectDesktopPreset((id - 600) as u8)),
                700 => Some(Self::ImportCustomWidget),
                800..=810 => Some(Self::SetDesktopWidgetSkin((id - 800) as u8)),
                1000..=1999 => {
                    let off = id - 1000;
                    Some(Self::SetDockWidgetZone {
                        widget_idx: (off / 4) as u16,
                        zone_idx: (off % 4) as u8,
                    })
                }
                4000..=4999 => {
                    let off = id - 4000;
                    Some(Self::MoveDockWidgetOrder {
                        widget_idx: (off / 2) as u16,
                        delta: if off.is_multiple_of(2) { -1 } else { 1 },
                    })
                }
                10_000..=19_999 => {
                    let off = id - 10_000;
                    Some(Self::SetDockWidgetVariant {
                        widget_idx: (off / 32) as u16,
                        variant_idx: (off % 32) as u8,
                    })
                }
                20_000..=29_999 => {
                    let off = id - 20_000;
                    Some(Self::SetDesktopWidgetVariant {
                        widget_idx: (off / 32) as u16,
                        variant_idx: (off % 32) as u8,
                    })
                }
                _ => None,
            },
            TAG_SYSTEM => match id {
                0..=10 => Some(Self::SelectProfile(id as u8)),
                100 => Some(Self::RunSelfHeal),
                101 => Some(Self::ExportBackup),
                102 => Some(Self::ImportBackup),
                103 => Some(Self::RestoreTaskbar),
                104 => Some(Self::LaunchSafeMode),
                105 => Some(Self::ResetGlassGuard),
                106 => Some(Self::CheckUpdates),
                107 => Some(Self::InstallUpdate),
                108 => Some(Self::OpenReleasePage),
                200 => Some(Self::OnboardingPrev),
                201 => Some(Self::OnboardingNext),
                202 => Some(Self::OnboardingFinish),
                _ => None,
            },
            _ => None,
        }
    }
}

fn material_to_u64(m: MaterialKind) -> u64 {
    MaterialKind::ALL.iter().position(|&k| k == m).unwrap_or(0) as u64
}

fn material_from_u64(v: u64) -> Option<MaterialKind> {
    MaterialKind::ALL.get(v as usize).copied()
}

fn icon_look_to_u64(l: IconLook) -> u64 {
    IconLook::ALL.iter().position(|&k| k == l).unwrap_or(0) as u64
}

fn icon_look_from_u64(v: u64) -> Option<IconLook> {
    IconLook::ALL.get(v as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_and_desktop_variant_targets_roundtrip_ten_plus_variants() {
        for widget_idx in [0u16, 1, 15, 22, 65] {
            for variant_idx in 0u8..16 {
                let dock_t = StudioHitTarget::SetDockWidgetVariant {
                    widget_idx,
                    variant_idx,
                };
                assert_eq!(
                    StudioHitTarget::from_hit_action(dock_t.to_hit_action()),
                    Some(dock_t)
                );

                let desk_t = StudioHitTarget::SetDesktopWidgetVariant {
                    widget_idx,
                    variant_idx,
                };
                assert_eq!(
                    StudioHitTarget::from_hit_action(desk_t.to_hit_action()),
                    Some(desk_t)
                );
            }
        }
    }

    #[test]
    fn signature_wallpaper_contrast_step_and_filter_targets_roundtrip() {
        let targets = [
            StudioHitTarget::ApplyThemeWallpaper,
            StudioHitTarget::RestoreOriginalWallpaper,
            StudioHitTarget::ContrastSlider,
            StudioHitTarget::SetContrastPreset(0),
            StudioHitTarget::SetContrastPreset(1),
            StudioHitTarget::SetContrastPreset(2),
            StudioHitTarget::JumpConfigStep(0),
            StudioHitTarget::JumpConfigStep(1),
            StudioHitTarget::JumpConfigStep(2),
            StudioHitTarget::JumpConfigStep(3),
            StudioHitTarget::TogglePref(PrefToggleId::AutoSyncThemeWallpaper),
            StudioHitTarget::TogglePref(PrefToggleId::SyncThemeToWidgets),
            StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::All),
            StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::Signature),
            StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::DarkFlagships),
            StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::LightFlagships),
            StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::TactileHardware),
            StudioHitTarget::SetThemeFilter(ThemeGalleryFilter::Accessibility),
            StudioHitTarget::PickQuickSwatch(0),
            StudioHitTarget::PickQuickSwatch(5),
            StudioHitTarget::PickQuickSwatch(11),
            StudioHitTarget::CheckUpdates,
            StudioHitTarget::InstallUpdate,
            StudioHitTarget::OpenReleasePage,
        ];
        assert_eq!(
            PrefToggleId::from_u16(24),
            Some(PrefToggleId::AutoSyncThemeWallpaper)
        );
        assert_eq!(
            PrefToggleId::AutoSyncThemeWallpaper.key_name(),
            "auto_sync_theme_wallpaper"
        );
        assert_eq!(
            PrefToggleId::from_u16(25),
            Some(PrefToggleId::SyncThemeToWidgets)
        );
        assert_eq!(
            PrefToggleId::SyncThemeToWidgets.key_name(),
            "sync_theme_to_widgets"
        );
        for t in targets {
            assert_eq!(StudioHitTarget::from_hit_action(t.to_hit_action()), Some(t));
        }
    }
}
