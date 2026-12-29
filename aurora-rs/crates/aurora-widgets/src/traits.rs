//! Unified pure-safe-Rust `DockWidget` and `DesktopWidget` trait contracts, flyout specs,
//! skin archetypes, and typed host actions.

use aurora_core::DesktopWidgetInstance;
use aurora_design::{InteractionState, ThemeSnapshot};
use aurora_render::{IconAtlas, IconKind, LayoutFrameBuilder, Painter, RectF, TextLayoutCache};
use serde::{Deserialize, Serialize};

use crate::data::WidgetDataSnapshot;
pub use crate::demand::{ShrinkPriority, VisibilityCondition, WidgetCategory, WidgetDemand};

/// Optional per-widget chip visual style override (Law 1: zero nested backdrop blur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetChipStyle {
    #[default]
    Clean,
    Tinted,
    Hardware,
    Pill,
}

/// Per-widget glass tint / opacity override without breaking Law 1 (zero glass-on-glass).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetGlassOverride {
    pub style_mode: WidgetChipStyle,
    pub tint_hex: Option<String>,
    pub opacity: Option<f32>,
}

/// Typed host action emitted by widget clicks, middle-clicks, or scroll-wheel scrubs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetAction {
    AdjustVolume(i32),
    AdjustBrightness(i32),
    SeekMedia(i32),
    SwitchDesktop(i32),
    CycleKeyboardLayout(i32),
    CycleWidgetGroup { group_id: String, delta: i32 },
    ToggleMute,
    ToggleMicMute,
    TogglePlayPause,
    ToggleKeepAwake,
    CyclePowerMode,
    TogglePomodoro,
    ResetStopwatch,
    IncrementHydration,
    CycleAmbientSound,
    CycleWallpaper,
    TriggerScreenshot,
    CopyText(String),
    BumpAiProvider(String),
    OpenFlyout(String),
    OpenPath(String),
}

/// Single key-value row displayed inside a widget's pooled hover/click flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlyoutRow {
    pub label: String,
    pub value: String,
    pub accent: bool,
}

impl FlyoutRow {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            accent: false,
        }
    }

    pub fn accented(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            accent: true,
        }
    }
}

/// Declarative specification for a widget's hover/click flyout card.
#[derive(Debug, Clone, PartialEq)]
pub struct FlyoutSpec {
    pub widget_id: String,
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<FlyoutRow>,
    pub quick_actions: Vec<(String, WidgetAction)>,
    pub preferred_width_dip: f32,
}

/// Static metadata descriptor for any Dock or Dynamic Island widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockWidgetMeta {
    pub id: &'static str,
    pub title_tr: &'static str,
    pub title_en: &'static str,
    pub category: WidgetCategory,
    pub variants: &'static [&'static str],
    pub default_variant: &'static str,
    pub icon: IconKind,
    pub demand: WidgetDemand,
    pub default_visibility: VisibilityCondition,
    pub shrink_priority: ShrinkPriority,
    pub min_width_dip: f32,
    pub preferred_width_dip: f32,
    pub supports_scroll_scrub: bool,
}

/// Per-frame rendering context passed to [`DockWidget::paint_chip`].
pub struct ChipRenderContext<'a> {
    pub bounds: RectF,
    pub variant: &'a str,
    pub compact: bool,
    pub expanded: bool,
    pub state: InteractionState,
    pub glass_override: Option<&'a WidgetGlassOverride>,
    pub theme: &'a ThemeSnapshot,
    pub dpi_scale: f32,
    pub locale_tr: bool,
}

/// Unified Pure Native Dock & Dynamic Island widget contract.
pub trait DockWidget: Send + Sync {
    fn meta(&self) -> DockWidgetMeta;

    fn demand(&self) -> WidgetDemand {
        self.meta().demand
    }

    fn is_visible(&self, condition: &VisibilityCondition, data: &WidgetDataSnapshot) -> bool {
        condition.evaluate(data)
    }

    fn measure_width(&self, ctx: &ChipRenderContext<'_>, _data: &WidgetDataSnapshot) -> f32 {
        let m = self.meta();
        if ctx.compact {
            m.min_width_dip
        } else if ctx.expanded {
            (m.preferred_width_dip * 1.25).min(240.0)
        } else {
            m.preferred_width_dip
        }
    }

    fn paint_chip(
        &self,
        p: &Painter<'_>,
        text_cache: &mut TextLayoutCache,
        ctx: &ChipRenderContext<'_>,
        data: &WidgetDataSnapshot,
    );

    fn flyout_spec(&self, data: &WidgetDataSnapshot, locale_tr: bool) -> FlyoutSpec;

    fn on_scroll_scrub(
        &self,
        _delta_steps: i32,
        _data: &WidgetDataSnapshot,
    ) -> Option<WidgetAction> {
        None
    }

    fn on_click(&self, _data: &WidgetDataSnapshot) -> Option<WidgetAction> {
        Some(WidgetAction::OpenFlyout(self.meta().id.to_string()))
    }
}

/// Six native Aurora Crystal v9 Desktop Widget visual archetypes (`DESIGN_SYSTEM.md` §8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DesktopWidgetSkin {
    #[default]
    ClearCrystal,
    LiquidGlass,
    PorcelainMatte,
    FramelessTypography,
    HardwareDial,
    NeonHud,
}

impl DesktopWidgetSkin {
    pub const ALL: [Self; 6] = [
        Self::ClearCrystal,
        Self::LiquidGlass,
        Self::PorcelainMatte,
        Self::FramelessTypography,
        Self::HardwareDial,
        Self::NeonHud,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClearCrystal => "clear-crystal",
            Self::LiquidGlass => "liquid-glass",
            Self::PorcelainMatte => "porcelain-matte",
            Self::FramelessTypography => "frameless",
            Self::HardwareDial => "hardware-dial",
            Self::NeonHud => "neon-hud",
        }
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::ClearCrystal => "Kristal Cam",
            Self::LiquidGlass => "Sıvı Cam",
            Self::PorcelainMatte => "Porselen Mat",
            Self::FramelessTypography => "Çerçevesiz",
            Self::HardwareDial => "Donanım Kadranı",
            Self::NeonHud => "Neon HUD",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::ClearCrystal => "Clear Crystal",
            Self::LiquidGlass => "Liquid Glass",
            Self::PorcelainMatte => "Porcelain Matte",
            Self::FramelessTypography => "Frameless",
            Self::HardwareDial => "Hardware Dial",
            Self::NeonHud => "Neon HUD",
        }
    }

    /// Backward-compatible lossy parser supporting all 6 canonical v9 skins + legacy `v8.4.9` aliases.
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "frameless" | "frameless-typography" => Self::FramelessTypography,
            "neoglass" | "liquid-glass" | "acrylic" => Self::LiquidGlass,
            "porcelain" | "porcelain-matte" | "editorial" => Self::PorcelainMatte,
            "braun" | "hardware-dial" | "hardware" => Self::HardwareDial,
            "neon-hud" | "neon" | "hud" | "matrix" => Self::NeonHud,
            _ => Self::ClearCrystal,
        }
    }
}

/// Static metadata descriptor for one of the 19 native `HWND_BOTTOM` Desktop Widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopWidgetMeta {
    pub kind: &'static str,
    pub title_tr: &'static str,
    pub title_en: &'static str,
    pub variants: &'static [&'static str],
    pub default_variant: &'static str,
    pub default_skin: DesktopWidgetSkin,
    pub demand: WidgetDemand,
    pub supports_inline_edit: bool,
}

/// Per-frame rendering context passed to [`DesktopWidget::paint`].
pub struct DesktopRenderContext<'a> {
    pub instance: &'a DesktopWidgetInstance,
    pub bounds: RectF,
    pub skin: DesktopWidgetSkin,
    /// When `true`, widget card chrome inherits the active `ThemeSnapshot` material, radius,
    /// opacity, border contrast, and accent palette instead of forcing an explicit skin override.
    pub sync_theme_to_widgets: bool,
    pub theme: &'a ThemeSnapshot,
    pub dpi_scale: f32,
    pub edit_mode: bool,
    pub selected: bool,
    pub hovered: bool,
    pub occluded: bool,
    pub locale_tr: bool,
    pub focused_field: Option<crate::desktop::DesktopTextField>,
    pub todo_draft: &'a str,
    pub selected_calendar_day: Option<u8>,
    pub calendar_view_mode: crate::desktop::DesktopCalendarViewMode,
    pub calendar_display_year: i32,
    pub calendar_display_month: u8,
    pub calendar_year_grid_start: i32,
    pub calendar_agenda_draft: &'a str,
    pub countdown_days_delta: i32,
}

/// Unified Pure Native `HWND_BOTTOM` Desktop Widget contract.
pub trait DesktopWidget: Send + Sync {
    fn meta(&self) -> DesktopWidgetMeta;

    fn demand(&self) -> WidgetDemand {
        self.meta().demand
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        text_cache: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        data: &WidgetDataSnapshot,
        frame_builder: &mut LayoutFrameBuilder,
    );

    /// Optional GPU-atlas-aware paint entrypoint (used by Media Player to draw live GSMTC
    /// album artwork directly from `IconAtlas` without allocating per-frame bitmaps).
    #[allow(clippy::too_many_arguments)]
    fn paint_with_atlas(
        &self,
        p: &Painter<'_>,
        text_cache: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        data: &WidgetDataSnapshot,
        frame_builder: &mut LayoutFrameBuilder,
        _atlas: Option<&mut IconAtlas>,
        _device_generation: u64,
    ) {
        self.paint(p, text_cache, ctx, data, frame_builder);
    }
}
