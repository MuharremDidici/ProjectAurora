// AGENTS.md §2.1 exempts `#[cfg(test)]` code from unwrap/expect/panic lints;
// production code remains strictly denied via `[workspace.lints]`.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
//! **Project Aurora v9.0 — Pure Native On-Demand Settings & Theme Studio (`aurora-settings`)**
//!
//! Renders a responsive `1040 x 740 DIP` (freely resizable & maximizable) `Frosted Mica` /
//! `Porcelain Matte` Studio window directly on `aurora-render` (Direct2D 1.3 + DirectWrite +
//! WinRT Composition), spawning zero WebView2 processes, zero extra telemetry workers, and
//! tearing down completely on close (`0 MB` idle background footprint).

pub mod action_ids;
pub mod chrome;
mod chrome_nav;
mod chrome_search;
pub mod hsv;
pub mod layout;
pub mod model;
mod model_actions;
mod model_actions_optics;
mod model_actions_prefs;
mod model_actions_widgets;
mod model_hydrate;
pub mod model_tabs;
pub mod pages;
pub mod search;
mod studio_host;
pub mod studio_palette;
mod studio_primitives;
pub mod studio_updater;
pub mod studio_window;
mod studio_wndproc;
pub mod widgets_catalog;
mod widgets_catalog_dock;
mod widgets_catalog_variants;

pub use action_ids::{PrefToggleId, StudioHitTarget};
pub use chrome::{render_search_overlay, render_studio_chrome};
pub use hsv::{
    bar_x_from_hue, color_to_hsv, hsv_to_color, hue_from_bar_point, pad_point_from_sv,
    sv_from_pad_point, HsvColor, WcagBadgeSummary,
};
pub use layout::{
    NavMode, StudioLayout, BREAKPOINT_FULL_SIDEBAR_DIP, BREAKPOINT_ICON_RAIL_DIP,
    COMPACT_NAV_HEIGHT_DIP, CONTROL_RAIL_WIDTH_DIP, ROW_DESCRIPTION_MAX_WIDTH_DIP,
    SIDEBAR_FULL_WIDTH_DIP, SIDEBAR_RAIL_WIDTH_DIP, STUDIO_DEFAULT_HEIGHT_DIP,
    STUDIO_DEFAULT_WIDTH_DIP, STUDIO_MIN_HEIGHT_DIP, STUDIO_MIN_WIDTH_DIP, TITLEBAR_HEIGHT_DIP,
};
pub use model::{
    ColorSlot, DesktopWidgetSkinSpec, DockSubTab, PreviewFixture, StudioCommand, StudioSection,
    StudioState, ThemeGalleryFilter, ThemesSubTab, WidgetCatalogEntry, WidgetGalleryFilter,
    DESKTOP_PRESETS, DESKTOP_WIDGET_SKINS,
};
pub use model_tabs::QUICK_COLOR_SWATCHES;
pub use search::{normalize_tr_search, search_settings, SearchMatch, SettingSearchEntry};
pub use studio_host::{
    apply_external_sync, should_trigger_external_sync, widgets_changed_message_id,
    WIDGETS_CHANGED_MESSAGE_NAME,
};
pub use studio_palette::{StudioPalette, StudioRadii};
pub use studio_updater::{
    apply_update_event, official_release_page_url, StudioUpdateEvent, StudioUpdatePhase,
};
pub use studio_window::{
    handle_studio_char_input, handle_studio_key_event, run_settings_studio, CommandCallback,
    ExternalSyncCallback, StorageGlassPolicy, StudioWindowOptions,
};
pub use widgets_catalog::{
    canonical_desktop_widget_skin, canonical_desktop_widget_variant, canonical_dock_widget_variant,
    desktop_widget_variant_options, dock_widget_variant_options, filtered_widget_entries,
    DesktopPresetSpec, DESKTOP_WIDGET_CATALOG, DOCK_WIDGET_CATALOG,
};

use aurora_render::{IconAtlas, LayoutFrame, Painter, RectF, TextLayoutCache};

use crate::pages::rows::PageCtx;

/// Renders one complete Settings Studio frame into `painter` and returns the immutable
/// [`LayoutFrame`] driving hit-testing, focus traversal, and UIA bounds.
///
/// Updates live viewport dimensions (`viewport_w_dip`, `viewport_h_dip`) and `max_scroll_y`
/// dynamically so resizing or maximizing fills 100% of the window cleanly.
#[allow(clippy::too_many_arguments)]
pub fn render_studio_frame(
    painter: &Painter<'_>,
    width_dip: f32,
    height_dip: f32,
    dpi_scale: f32,
    dev_gen: u64,
    simulate_backdrop: bool,
    state: &mut StudioState,
    text_cache: &mut TextLayoutCache,
    atlas: &mut IconAtlas,
) -> LayoutFrame {
    state.viewport_w_dip = width_dip.max(STUDIO_MIN_WIDTH_DIP.min(480.0));
    state.viewport_h_dip = height_dip.max(STUDIO_MIN_HEIGHT_DIP.min(360.0));
    let layout = StudioLayout::compute(width_dip, height_dip);
    let theme = state.resolved_theme();
    let mut builder = LayoutFrame::builder(
        state.revision,
        state.revision.max(1),
        RectF::new(0.0, 0.0, width_dip, height_dip),
        dpi_scale,
    );
    let mut focus_seq = 0u32;

    render_studio_chrome(
        painter,
        &layout,
        state,
        &theme,
        dpi_scale,
        simulate_backdrop,
        text_cache,
        &mut builder,
        &mut focus_seq,
    );

    let clip = layout.content_viewport;
    painter.push_clip(clip);
    let start_y = clip.y + 14.0 - state.scroll_y;
    let mut design_anchors = state.design_section_anchors;
    let end_y = {
        let mut ctx = PageCtx {
            painter,
            layout: &layout,
            state,
            theme: &theme,
            dpi_scale,
            dev_gen,
            text_cache,
            atlas,
            frame: &mut builder,
            focus_seq: &mut focus_seq,
            design_anchors: &mut design_anchors,
            row_inset_x: 0.0,
        };
        pages::render_active_page(&mut ctx, start_y)
    };
    painter.pop_clip();
    state.design_section_anchors = design_anchors;

    let content_total_h = (end_y - start_y + 20.0).max(0.0);
    state.max_scroll_y = (content_total_h - clip.h).max(0.0);
    if state.scroll_y > state.max_scroll_y {
        state.scroll_y = state.max_scroll_y;
    }

    if state.max_scroll_y > 2.0 {
        let pal = StudioPalette::from_theme(&theme);
        let track_r = RectF::new(
            clip.right() - 8.0,
            clip.y + 10.0,
            5.0,
            (clip.h - 20.0).max(24.0),
        );
        painter.fill_rounded_rect(track_r, 2.5, pal.surface_track);
        let thumb_h = ((clip.h / content_total_h.max(1.0)) * track_r.h).clamp(32.0, track_r.h);
        let frac = (state.scroll_y / state.max_scroll_y).clamp(0.0, 1.0);
        let thumb_y = track_r.y + frac * (track_r.h - thumb_h);
        painter.fill_rounded_rect(
            RectF::new(track_r.x, thumb_y, track_r.w, thumb_h),
            2.5,
            pal.outline_strong.with_alpha(0.65),
        );
    }

    render_search_overlay(
        painter,
        &layout,
        state,
        &theme,
        dpi_scale,
        text_cache,
        &mut builder,
        &mut focus_seq,
    );

    builder.build()
}
