//! Responsive `1040 x 740 DIP` Settings Studio geometry solver (`DESIGN_SYSTEM.md` §10.1).
//!
//! Breakpoints:
//! - `width >= 900 DIP`: `232 DIP` full navigation sidebar (`NavMode::FullSidebar`)
//! - `720..900 DIP`: `56 DIP` collapsed icon rail (`NavMode::IconRail`)
//! - `< 720 DIP`: `42 DIP` compact horizontal top strip (`NavMode::CompactTopStrip`)

use aurora_core::PhysicalRect;
use aurora_design::{CAPTION_MAX_MEASURE_DIP, MIN_HIT_TARGET_DIP, SPACE_2XL, SPACE_LG};
use aurora_render::RectF;

/// Canonical default Settings Studio width in logical DIPs (`DESIGN_SYSTEM.md` §10.1).
pub const STUDIO_DEFAULT_WIDTH_DIP: f32 = 1040.0;
/// Canonical default Settings Studio height in logical DIPs (`DESIGN_SYSTEM.md` §10.1).
pub const STUDIO_DEFAULT_HEIGHT_DIP: f32 = 740.0;
/// Minimum resizable Settings Studio width in logical DIPs.
pub const STUDIO_MIN_WIDTH_DIP: f32 = 720.0;
/// Minimum resizable Settings Studio height in logical DIPs.
pub const STUDIO_MIN_HEIGHT_DIP: f32 = 540.0;
/// Frameless Settings Studio titlebar height in logical DIPs.
pub const TITLEBAR_HEIGHT_DIP: f32 = 38.0;
/// Full sidebar navigation width when `width >= 900 DIP`.
pub const SIDEBAR_FULL_WIDTH_DIP: f32 = 232.0;
/// Collapsed icon rail width when `720 <= width < 900 DIP`.
pub const SIDEBAR_RAIL_WIDTH_DIP: f32 = 56.0;
/// Compact horizontal nav height when `width < 720 DIP`.
pub const COMPACT_NAV_HEIGHT_DIP: f32 = 42.0;
/// Width breakpoint switching from full sidebar to icon rail.
pub const BREAKPOINT_FULL_SIDEBAR_DIP: f32 = 900.0;
/// Width breakpoint switching from icon rail to compact top nav strip.
pub const BREAKPOINT_ICON_RAIL_DIP: f32 = 720.0;
/// Right-aligned settings control rail width (`DESIGN_SYSTEM.md` §10.1).
pub const CONTROL_RAIL_WIDTH_DIP: f32 = 180.0;
/// Maximum horizontal wrapping width for settings row captions (`420 DIP`).
pub const ROW_DESCRIPTION_MAX_WIDTH_DIP: f32 = CAPTION_MAX_MEASURE_DIP;

/// Responsive navigation layout mode for the Settings Studio shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavMode {
    FullSidebar,
    IconRail,
    CompactTopStrip,
}

impl NavMode {
    pub fn for_width_dip(width_dip: f32) -> Self {
        if width_dip >= BREAKPOINT_FULL_SIDEBAR_DIP {
            Self::FullSidebar
        } else if width_dip >= BREAKPOINT_ICON_RAIL_DIP {
            Self::IconRail
        } else {
            Self::CompactTopStrip
        }
    }
}

/// Complete computed geometry for one Settings Studio frame in logical DIPs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioLayout {
    pub viewport: RectF,
    pub nav_mode: NavMode,
    pub titlebar: RectF,
    pub brand_rect: RectF,
    pub search_box: RectF,
    pub theme_toggle_btn: RectF,
    pub minimize_btn: RectF,
    pub maximize_btn: RectF,
    pub close_btn: RectF,
    pub nav_rect: RectF,
    pub content_viewport: RectF,
    pub content_inner: RectF,
    pub gallery_columns: usize,
}

impl StudioLayout {
    /// Computes deterministic responsive shell geometry for `width_dip x height_dip`.
    pub fn compute(width_dip: f32, height_dip: f32) -> Self {
        let w = width_dip.max(480.0);
        let h = height_dip.max(360.0);
        let viewport = RectF::new(0.0, 0.0, w, h);
        let nav_mode = NavMode::for_width_dip(w);

        let titlebar = RectF::new(0.0, 0.0, w, TITLEBAR_HEIGHT_DIP);
        let btn_sz = MIN_HIT_TARGET_DIP.max(28.0);
        let btn_y = (TITLEBAR_HEIGHT_DIP - btn_sz) * 0.5;
        let close_btn = RectF::new(w - 10.0 - btn_sz, btn_y, btn_sz, btn_sz);
        let maximize_btn = RectF::new(close_btn.x - 4.0 - btn_sz, btn_y, btn_sz, btn_sz);
        let minimize_btn = RectF::new(maximize_btn.x - 4.0 - btn_sz, btn_y, btn_sz, btn_sz);

        let toggle_w = if w >= 780.0 { 90.0 } else { 34.0 };
        let theme_toggle_btn =
            RectF::new(minimize_btn.x - 10.0 - toggle_w, btn_y, toggle_w, btn_sz);

        let brand_w = match nav_mode {
            NavMode::FullSidebar => SIDEBAR_FULL_WIDTH_DIP - 16.0,
            NavMode::IconRail => 168.0,
            NavMode::CompactTopStrip => 148.0,
        };
        let brand_rect = RectF::new(14.0, 0.0, brand_w, TITLEBAR_HEIGHT_DIP);

        let avail_search_l = brand_rect.right() + 12.0;
        let avail_search_r = theme_toggle_btn.x - 12.0;
        let max_search_w = (avail_search_r - avail_search_l).max(120.0);
        let search_w = max_search_w.min(368.0);
        let search_x = ((w - search_w) * 0.5)
            .max(avail_search_l)
            .min((avail_search_r - search_w).max(avail_search_l));
        let search_box = RectF::new(search_x, 5.0, search_w, 28.0);

        let (nav_rect, content_viewport) = match nav_mode {
            NavMode::FullSidebar => (
                RectF::new(
                    0.0,
                    TITLEBAR_HEIGHT_DIP,
                    SIDEBAR_FULL_WIDTH_DIP,
                    h - TITLEBAR_HEIGHT_DIP,
                ),
                RectF::new(
                    SIDEBAR_FULL_WIDTH_DIP,
                    TITLEBAR_HEIGHT_DIP,
                    w - SIDEBAR_FULL_WIDTH_DIP,
                    h - TITLEBAR_HEIGHT_DIP,
                ),
            ),
            NavMode::IconRail => (
                RectF::new(
                    0.0,
                    TITLEBAR_HEIGHT_DIP,
                    SIDEBAR_RAIL_WIDTH_DIP,
                    h - TITLEBAR_HEIGHT_DIP,
                ),
                RectF::new(
                    SIDEBAR_RAIL_WIDTH_DIP,
                    TITLEBAR_HEIGHT_DIP,
                    w - SIDEBAR_RAIL_WIDTH_DIP,
                    h - TITLEBAR_HEIGHT_DIP,
                ),
            ),
            NavMode::CompactTopStrip => (
                RectF::new(0.0, TITLEBAR_HEIGHT_DIP, w, COMPACT_NAV_HEIGHT_DIP),
                RectF::new(
                    0.0,
                    TITLEBAR_HEIGHT_DIP + COMPACT_NAV_HEIGHT_DIP,
                    w,
                    h - TITLEBAR_HEIGHT_DIP - COMPACT_NAV_HEIGHT_DIP,
                ),
            ),
        };

        let pad_x = if content_viewport.w >= 680.0 {
            SPACE_2XL
        } else {
            SPACE_LG + 4.0
        };
        let inner_w = (content_viewport.w - pad_x * 2.0).max(280.0);
        let content_inner = RectF::new(
            content_viewport.x + pad_x,
            content_viewport.y,
            inner_w,
            content_viewport.h,
        );

        let gallery_columns = if inner_w >= 1760.0 {
            5
        } else if inner_w >= 1120.0 {
            4
        } else if inner_w >= 660.0 {
            3
        } else if inner_w >= 430.0 {
            2
        } else {
            1
        };

        Self {
            viewport,
            nav_mode,
            titlebar,
            brand_rect,
            search_box,
            theme_toggle_btn,
            minimize_btn,
            maximize_btn,
            close_btn,
            nav_rect,
            content_viewport,
            content_inner,
            gallery_columns,
        }
    }

    /// Computes left text column (`max-width: 420 DIP`) and fixed `180 DIP` right control rail
    /// for a zero-clutter hairline setting row (`DESIGN_SYSTEM.md` §10.1).
    pub fn split_setting_row(row_bounds: RectF) -> (RectF, RectF) {
        let rail_w = CONTROL_RAIL_WIDTH_DIP.min((row_bounds.w * 0.42).max(120.0));
        let gap = 16.0;
        let text_w = (row_bounds.w - rail_w - gap).clamp(120.0, ROW_DESCRIPTION_MAX_WIDTH_DIP);
        let text_col = RectF::new(row_bounds.x, row_bounds.y, text_w, row_bounds.h);
        let control_col = RectF::new(
            row_bounds.right() - rail_w,
            row_bounds.y,
            rail_w,
            row_bounds.h,
        );
        (text_col, control_col)
    }

    /// Computes a responsive centered physical window rectangle clamped to `76% x 82%` of the
    /// active monitor work area (`DESIGN_SYSTEM.md` §10.1).
    pub fn initial_window_rect_px(work_area: PhysicalRect, dpi_scale: f32) -> PhysicalRect {
        let scale = dpi_scale.clamp(1.0, 3.0);
        let max_w = ((work_area.width as f32) * 0.76).round() as i32;
        let max_h = ((work_area.height as f32) * 0.82).round() as i32;
        let desired_w = (STUDIO_DEFAULT_WIDTH_DIP * scale).round() as i32;
        let desired_h = (STUDIO_DEFAULT_HEIGHT_DIP * scale).round() as i32;
        let min_w = (STUDIO_MIN_WIDTH_DIP * scale).round() as i32;
        let min_h = (STUDIO_MIN_HEIGHT_DIP * scale).round() as i32;

        let w = desired_w
            .min(max_w.max(min_w))
            .min(work_area.width.max(320));
        let h = desired_h
            .min(max_h.max(min_h))
            .min(work_area.height.max(240));
        let x = work_area.x + (work_area.width - w) / 2;
        let y = work_area.y + (work_area.height - h) / 2;
        PhysicalRect::new(x, y, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_breakpoints_switch_sidebar_rail_and_compact_strip() {
        let wide = StudioLayout::compute(1040.0, 740.0);
        assert_eq!(wide.nav_mode, NavMode::FullSidebar);
        assert_eq!(wide.nav_rect.w, SIDEBAR_FULL_WIDTH_DIP);
        assert_eq!(wide.titlebar.h, TITLEBAR_HEIGHT_DIP);
        assert_eq!(wide.gallery_columns, 3);

        let rail = StudioLayout::compute(820.0, 680.0);
        assert_eq!(rail.nav_mode, NavMode::IconRail);
        assert_eq!(rail.nav_rect.w, SIDEBAR_RAIL_WIDTH_DIP);
        assert_eq!(rail.gallery_columns, 3);

        let compact = StudioLayout::compute(680.0, 620.0);
        assert_eq!(compact.nav_mode, NavMode::CompactTopStrip);
        assert_eq!(compact.nav_rect.h, COMPACT_NAV_HEIGHT_DIP);
        assert_eq!(compact.gallery_columns, 2);

        // Exact boundary checks
        assert_eq!(NavMode::for_width_dip(900.0), NavMode::FullSidebar);
        assert_eq!(NavMode::for_width_dip(899.9), NavMode::IconRail);
        assert_eq!(NavMode::for_width_dip(720.0), NavMode::IconRail);
        assert_eq!(NavMode::for_width_dip(719.9), NavMode::CompactTopStrip);
    }

    #[test]
    fn setting_row_split_enforces_420_dip_caption_and_180_dip_rail() {
        let row = RectF::new(256.0, 500.0, 760.0, 48.0);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        assert_eq!(text_col.w, 420.0);
        assert_eq!(ctrl_col.w, 180.0);
        assert_eq!(ctrl_col.right(), row.right());
    }

    #[test]
    fn initial_window_rect_clamps_to_work_area_ratio() {
        let wa = PhysicalRect::new(0, 0, 1920, 1032);
        let rect = StudioLayout::initial_window_rect_px(wa, 1.5);
        assert!(rect.width <= (1920.0_f32 * 0.76).round() as i32 + 1);
        assert!(rect.height <= (1032.0_f32 * 0.82).round() as i32 + 1);
        assert!(rect.x >= wa.x && rect.right() <= wa.right());
        assert!(rect.y >= wa.y && rect.bottom() <= wa.bottom());
    }

    #[test]
    fn wide_and_maximized_viewports_fill_100_percent_without_clamping() {
        for &(w, h, min_cols) in &[(1600.0_f32, 1040.0_f32, 4usize), (2560.0, 1440.0, 5)] {
            let l = StudioLayout::compute(w, h);
            assert_eq!(l.viewport, RectF::new(0.0, 0.0, w, h));
            assert_eq!(l.titlebar.w, w);
            assert_eq!(l.nav_mode, NavMode::FullSidebar);
            assert_eq!(l.nav_rect.bottom(), h);
            assert_eq!(l.content_viewport.right(), w);
            assert_eq!(l.content_viewport.bottom(), h);
            assert!(l.gallery_columns >= min_cols);
        }
    }
}
