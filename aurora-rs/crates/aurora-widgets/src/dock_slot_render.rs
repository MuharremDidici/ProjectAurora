//! Unified live Dock Widget slot renderer & width estimator for ALL 66 registered
//! Aurora Pure Native Dock/Island widgets (`far-left`, `apps-left`, `apps-right`, `far-right`).
//!
//! Zero glass-on-glass (Law 1), crisp 2-line tabular `tnum` typography (Law 5),
//! selectable visual variants ([`crate::dock_variants`]), rounded slot clipping at every
//! DPI (`100%–250%`), and zero per-frame allocations.

use std::sync::OnceLock;

use aurora_design::{InteractionState, ThemeSnapshot};
use aurora_render::{IconAtlas, IconKind, Painter, RectF, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::dock_catalog::chip_style::paint_two_line_chip;
use crate::dock_variants::{
    normalize_dock_widget_variant, preferred_dock_widget_width_dip_variant,
};
use crate::dock_variants_paint::paint_dock_widget_variant;
use crate::registry::WidgetRegistry;
use crate::traits::{ChipRenderContext, FlyoutSpec, WidgetAction};

pub(crate) fn shared_registry() -> &'static WidgetRegistry {
    static REGISTRY: OnceLock<WidgetRegistry> = OnceLock::new();
    REGISTRY.get_or_init(WidgetRegistry::new)
}

/// Returns the ordered canonical IDs of all 66 registered Dock & Dynamic Island widgets.
pub fn all_dock_widget_catalog_ids() -> &'static [String] {
    shared_registry().dock_widget_ids()
}

/// Normalizes exact catalog IDs and common legacy `v8.4.9` widget aliases to canonical IDs.
pub fn canonical_dock_widget_kind(kind: &str) -> &str {
    let trimmed = kind.trim();
    if shared_registry().dock_widget(trimmed).is_some() {
        return trimmed;
    }
    match trimmed {
        "volume" | "audio-volume" => "volume-slider",
        "brightness" | "display-brightness" => "brightness-slider",
        "mic" | "privacy" | "privacy-guard" => "mic-privacy",
        "keyboard" | "kbd" | "input-lang" => "keyboard-layout",
        "ai" | "ai-quotas" | "ai-hub" => "ai-quota",
        "quicktools" | "tools" => "quick-tools",
        "cpu" | "cpu-ram" | "telemetry" => "system",
        "net" | "net-speed" => "network",
        "wifi" => "wifi-signal",
        "vpn" => "vpn-status",
        "bt" | "bluetooth" => "bluetooth-battery",
        "gpu" => "gpu-telemetry",
        "clock-date" | "date-time" => "clock",
        "virtual-desktops" => "desktops",
        "clipboard-vault" => "clipboard",
        "markets" | "fx" => "market",
        other => other,
    }
}

/// Computes the crisp preferred DIP width for a Dock widget slot using its `"default"` variant.
pub fn preferred_dock_widget_width_dip(kind: &str, data: &WidgetDataSnapshot) -> f32 {
    preferred_dock_widget_width_dip_variant(kind, "default", data)
}

/// Renders ANY of the 66 registered Dock/Island widgets crisply inside its exact
/// `DockComputedLayout` slot using its `"default"` variant.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_widget_in_slot(
    painter: &Painter<'_>,
    rect: RectF,
    kind: &str,
    data: &WidgetDataSnapshot,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    render_dock_widget_in_slot_variant(
        painter, rect, kind, "default", data, theme, dpi_scale, text_cache,
    );
}

/// Renders ANY of the 66 registered Dock/Island widgets using its selected visual `variant`
/// (e.g. `"default"`, `"compact"`, `"pill"`, `"seconds"`, `"minimal"`, `"large"`, `"controls"`,
/// `"sparkline"`, `"bar"`).
#[allow(clippy::too_many_arguments)]
pub fn render_dock_widget_in_slot_variant(
    painter: &Painter<'_>,
    rect: RectF,
    kind: &str,
    variant: &str,
    data: &WidgetDataSnapshot,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    render_dock_widget_in_slot_styled(
        painter,
        rect,
        kind,
        Some(variant),
        InteractionState::Default,
        data,
        theme,
        dpi_scale,
        true,
        text_cache,
    );
}

/// Styled variant of [`render_dock_widget_in_slot_variant`] supporting hover/pressed states,
/// per-widget variant selection, and Turkish/English localization.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_widget_in_slot_styled(
    painter: &Painter<'_>,
    rect: RectF,
    kind: &str,
    variant: Option<&str>,
    state: InteractionState,
    data: &WidgetDataSnapshot,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    locale_tr: bool,
    text_cache: &mut TextLayoutCache,
) {
    render_dock_widget_in_slot_with_atlas(
        painter, rect, kind, variant, state, data, theme, dpi_scale, locale_tr, text_cache, None, 0,
    );
}

/// GPU-atlas-aware Dock widget slot renderer forwarding an optional live [`IconAtlas`]
/// (e.g. live GSMTC `__media_art__` album covers) into Dock Media and other artwork-capable
/// Dock widgets while keeping all existing `render_dock_widget_in_slot*` helpers 100% compatible.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_widget_in_slot_with_atlas(
    painter: &Painter<'_>,
    rect: RectF,
    kind: &str,
    variant: Option<&str>,
    state: InteractionState,
    data: &WidgetDataSnapshot,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    locale_tr: bool,
    text_cache: &mut TextLayoutCache,
    atlas: Option<&mut IconAtlas>,
    device_generation: u64,
) {
    if rect.w < 16.0 || rect.h < 16.0 {
        return;
    }
    let canonical = canonical_dock_widget_kind(kind);
    let norm_variant = normalize_dock_widget_variant(canonical, variant.unwrap_or("default"));

    // Vertically center the optical chip box inside taller Dock shells (e.g. Relaxed/135%)
    // while preserving full height on slim shells (e.g. linear-studio 40 DIP).
    let chip_h = rect.h.clamp(24.0, 44.0);
    let chip_y = rect.y + (rect.h - chip_h) * 0.5;
    let chip_rect = RectF::new(rect.x, chip_y, rect.w, chip_h);
    let clip_rad = 10.0_f32.min(chip_rect.h * 0.44);
    let clipped = painter.push_rounded_clip(chip_rect, clip_rad);

    if let Some(widget) = shared_registry().dock_widget(canonical) {
        let meta = widget.meta();
        let compact = norm_variant == "compact"
            || chip_rect.h < 34.0
            || chip_rect.w < (meta.preferred_width_dip * 0.65);
        let expanded =
            state == InteractionState::Hover && !compact && chip_rect.w >= meta.preferred_width_dip;
        let ctx = ChipRenderContext {
            bounds: chip_rect,
            variant: norm_variant,
            compact,
            expanded,
            state,
            glass_override: None,
            theme,
            dpi_scale,
            locale_tr,
        };

        if !paint_dock_widget_variant(
            painter,
            text_cache,
            canonical,
            norm_variant,
            &ctx,
            data,
            atlas,
            device_generation,
        ) {
            widget.paint_chip(painter, text_cache, &ctx, data);
        }
    } else {
        // Graceful fallback for custom/unrecognized kinds (zero blank slots, zero panics).
        let ctx = ChipRenderContext {
            bounds: chip_rect,
            variant: norm_variant,
            compact: norm_variant == "compact" || chip_rect.h < 34.0,
            expanded: false,
            state,
            glass_override: None,
            theme,
            dpi_scale,
            locale_tr,
        };
        let label = if kind.trim().is_empty() {
            "Widget"
        } else {
            kind.trim()
        };
        paint_two_line_chip(
            painter,
            text_cache,
            &ctx,
            Some(IconKind::Sparkles),
            theme.accent_primary,
            label,
            None,
            false,
        );
    }

    if clipped {
        painter.pop_rounded_clip();
    }
}

/// Resolves the canonical click [`WidgetAction`] for any of the 66 Dock widgets.
pub fn dock_widget_on_click(kind: &str, data: &WidgetDataSnapshot) -> Option<WidgetAction> {
    let canonical = canonical_dock_widget_kind(kind);
    shared_registry()
        .dock_widget(canonical)
        .and_then(|w| w.on_click(data))
}

/// Resolves the canonical scroll-wheel [`WidgetAction`] for any of the 66 Dock widgets.
pub fn dock_widget_on_scroll(
    kind: &str,
    delta_steps: i32,
    data: &WidgetDataSnapshot,
) -> Option<WidgetAction> {
    if delta_steps == 0 {
        return None;
    }
    let canonical = canonical_dock_widget_kind(kind);
    shared_registry()
        .dock_widget(canonical)
        .and_then(|w| w.on_scroll_scrub(delta_steps, data))
}

/// Resolves the canonical hover/click [`FlyoutSpec`] for any of the 66 Dock widgets.
pub fn dock_widget_flyout_spec(
    kind: &str,
    data: &WidgetDataSnapshot,
    locale_tr: bool,
) -> Option<FlyoutSpec> {
    let canonical = canonical_dock_widget_kind(kind);
    shared_registry()
        .dock_widget(canonical)
        .map(|w| w.flyout_spec(data, locale_tr))
}
