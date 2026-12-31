//! Monitor-anchored physical screen-pixel geometry (`AnchorRectPx`) and deterministic
//! flyout/context-menu window placement (`compute_flyout_window_rect`).
//!
//! Guarantees flyouts and context menus ALWAYS anchor directly above/below/beside the
//! triggering Dock button, Crown pill, or System Tray row and NEVER open at `(0, 0)`.

use aurora_core::PhysicalRect;
use aurora_render::RectF;

use crate::calendar_panel::CALENDAR_AGENDA_SIZE_DIP;
use crate::clipboard_panel::CLIPBOARD_VAULT_SIZE_DIP;
use crate::dock_layout::DockEdge;
use crate::dock_quick_menu::DOCK_QUICK_MENU_SIZE_DIP;
use crate::dock_widget_menu::measure_dock_widget_menu_size;
use crate::dock_widget_picker::DOCK_WIDGET_PICKER_SIZE_DIP;
use crate::flyouts::FlyoutKind;
use crate::jump_list_menu::{measure_app_context_menu_height, APP_CONTEXT_MENU_WIDTH_DIP};
use crate::snapshot::{FolderStackView, ShellViewModel};

/// Minimum physical pixel margin kept between a flyout window and monitor edges.
pub const FLYOUT_MONITOR_MARGIN_PX: i32 = 8;
/// Physical pixel separation between the triggering anchor rect and the flyout window.
pub const FLYOUT_ANCHOR_GAP_PX: i32 = 10;

/// Physical screen-pixel bounding box of a triggering UI control (Dock button, app icon,
/// Crown pill, or System Tray row).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnchorRectPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl AnchorRectPx {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn from_physical_rect(rect: PhysicalRect) -> Self {
        Self {
            left: rect.x,
            top: rect.y,
            right: rect.right(),
            bottom: rect.bottom(),
        }
    }

    /// Converts a local logical DIP rectangle inside a window whose top-left screen origin is
    /// `window_origin_px` into a physical screen-space [`AnchorRectPx`].
    pub fn from_local_dip(window_origin_px: (i32, i32), local_dip: RectF, dpi_scale: f32) -> Self {
        let s = dpi_scale.max(1.0);
        let left = window_origin_px.0 + (local_dip.x * s).round() as i32;
        let top = window_origin_px.1 + (local_dip.y * s).round() as i32;
        let right = window_origin_px.0 + (local_dip.right() * s).round() as i32;
        let bottom = window_origin_px.1 + (local_dip.bottom() * s).round() as i32;
        Self {
            left,
            top,
            right: right.max(left + 1),
            bottom: bottom.max(top + 1),
        }
    }

    /// Creates a `1x1` screen-pixel point anchor at `(x_px, y_px)`.
    pub const fn from_point_px(x_px: i32, y_px: i32) -> Self {
        Self {
            left: x_px,
            top: y_px,
            right: x_px + 1,
            bottom: y_px + 1,
        }
    }

    pub const fn width(self) -> i32 {
        let w = self.right - self.left;
        if w > 0 {
            w
        } else {
            0
        }
    }

    pub const fn height(self) -> i32 {
        let h = self.bottom - self.top;
        if h > 0 {
            h
        } else {
            0
        }
    }

    pub const fn center_x(self) -> i32 {
        self.left + self.width() / 2
    }

    pub const fn center_y(self) -> i32 {
        self.top + self.height() / 2
    }
}

/// Deterministically positions a popup window of `(popup_w_px, popup_h_px)` relative to
/// `anchor_px` on `edge`, clamped strictly inside `monitor_bounds_px` with `8 px` margin.
///
/// - [`DockEdge::Bottom`]: sits **directly above** `anchor_px.top - gap_px`, horizontally centered
///   on `anchor_px` and clamped inside `monitor_bounds_px` — never `(0, 0)`.
/// - [`DockEdge::Top`]: sits **directly below** `anchor_px.bottom + gap_px`, horizontally centered
///   on `anchor_px` and clamped inside `monitor_bounds_px`.
/// - [`DockEdge::Left`]: sits to the right of `anchor_px.right + gap_px` (flipping left if clipped
///   and space permits), vertically centered on `anchor_px` and clamped.
/// - [`DockEdge::Right`]: sits to the left of `anchor_px.left - gap_px` (flipping right if clipped
///   and space permits), vertically centered on `anchor_px` and clamped.
pub fn compute_flyout_window_rect(
    anchor_px: AnchorRectPx,
    popup_w_px: i32,
    popup_h_px: i32,
    monitor_bounds_px: PhysicalRect,
    edge: DockEdge,
) -> PhysicalRect {
    let margin = FLYOUT_MONITOR_MARGIN_PX;
    let gap = FLYOUT_ANCHOR_GAP_PX;

    let max_w = (monitor_bounds_px.width - margin * 2).max(1);
    let max_h = (monitor_bounds_px.height - margin * 2).max(1);
    let w = popup_w_px.max(1).min(max_w);
    let h = popup_h_px.max(1).min(max_h);

    let min_x = monitor_bounds_px.x + margin;
    let max_x = (monitor_bounds_px.right() - margin - w).max(min_x);
    let min_y = monitor_bounds_px.y + margin;
    let max_y = (monitor_bounds_px.bottom() - margin - h).max(min_y);

    let (raw_x, raw_y) = match edge {
        DockEdge::Bottom => {
            let x = anchor_px.center_x() - w / 2;
            let y = anchor_px.top - gap - h;
            (x, y)
        }
        DockEdge::Top => {
            let x = anchor_px.center_x() - w / 2;
            let y = anchor_px.bottom + gap;
            (x, y)
        }
        DockEdge::Left => {
            let right_candidate = anchor_px.right + gap;
            let left_candidate = anchor_px.left - gap - w;
            let x = if right_candidate + w <= monitor_bounds_px.right() - margin {
                right_candidate
            } else if left_candidate >= min_x {
                left_candidate
            } else {
                right_candidate
            };
            let y = anchor_px.center_y() - h / 2;
            (x, y)
        }
        DockEdge::Right => {
            let left_candidate = anchor_px.left - gap - w;
            let right_candidate = anchor_px.right + gap;
            let x = if left_candidate >= min_x {
                left_candidate
            } else if right_candidate + w <= monitor_bounds_px.right() - margin {
                right_candidate
            } else {
                left_candidate
            };
            let y = anchor_px.center_y() - h / 2;
            (x, y)
        }
    };

    PhysicalRect::new(raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y), w, h)
}

/// Anchors a cursor-driven context menu (such as `FlyoutKind::TrayContextMenu`) directly at
/// `(cursor_px.0 + 4, cursor_px.1)`, flipping left ONLY if `left + w > monitor.right - 8` and
/// flipping up ONLY if `top + h > monitor.bottom - 8`, clamped strictly inside `monitor_bounds_px`.
pub fn compute_cursor_context_menu_rect(
    cursor_px: (i32, i32),
    popup_w_px: i32,
    popup_h_px: i32,
    monitor_bounds_px: PhysicalRect,
) -> PhysicalRect {
    let margin = FLYOUT_MONITOR_MARGIN_PX;
    let max_w = (monitor_bounds_px.width - margin * 2).max(1);
    let max_h = (monitor_bounds_px.height - margin * 2).max(1);
    let w = popup_w_px.max(1).min(max_w);
    let h = popup_h_px.max(1).min(max_h);

    let min_x = monitor_bounds_px.x + margin;
    let max_x = (monitor_bounds_px.right() - margin - w).max(min_x);
    let min_y = monitor_bounds_px.y + margin;
    let max_y = (monitor_bounds_px.bottom() - margin - h).max(min_y);

    let left = cursor_px.0 + 4;
    let raw_x = if left + w > monitor_bounds_px.right() - margin {
        cursor_px.0 - 4 - w
    } else {
        left
    };
    let top = cursor_px.1;
    let raw_y = if top + h > monitor_bounds_px.bottom() - margin {
        cursor_px.1 - h
    } else {
        top
    };

    PhysicalRect::new(raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y), w, h)
}

/// Returns the canonical preferred `(width_dip, height_dip)` for a [`FlyoutKind`], respecting
/// collapsible `AppContextMenu` UI state (`app_ctx_icon_expanded`).
pub fn preferred_size_for_kind_with_state(
    kind: &FlyoutKind,
    vm: &ShellViewModel,
    app_ctx_icon_expanded: bool,
) -> (f32, f32) {
    match kind {
        FlyoutKind::AppContextMenu { group_key } => (
            APP_CONTEXT_MENU_WIDTH_DIP,
            measure_app_context_menu_height(
                vm.app_by_key(group_key),
                vm.jump_list_for_group(group_key),
                vm.is_jump_list_loading_for_group(group_key),
                app_ctx_icon_expanded,
            ),
        ),
        other => preferred_size_for_kind(other, vm),
    }
}

/// Returns the canonical preferred `(width_dip, height_dip)` for a [`FlyoutKind`].
pub fn preferred_size_for_kind(kind: &FlyoutKind, vm: &ShellViewModel) -> (f32, f32) {
    match kind {
        FlyoutKind::Closed => (0.0, 0.0),
        FlyoutKind::SystemTray => {
            let count = if !vm.tray_items.is_empty() {
                vm.tray_items.len()
            } else {
                vm.tray_apps.len()
            };
            let grid_rows = count
                .max(1)
                .div_ceil(crate::tray_popover::TRAY_GRID_COLS)
                .clamp(1, 5) as f32;
            let grid_h = grid_rows * crate::tray_popover::TRAY_GRID_TILE_H_DIP
                + (grid_rows - 1.0).max(0.0) * crate::tray_popover::TRAY_GRID_GAP_DIP;
            (
                crate::tray_popover::TRAY_POPOVER_WIDTH_DIP,
                crate::tray_popover::TRAY_HEADER_H_DIP
                    + crate::tray_popover::TRAY_BODY_PAD_Y_DIP * 2.0
                    + grid_h
                    + crate::tray_popover::TRAY_FOOTER_H_DIP,
            )
        }
        FlyoutKind::TrayContextMenu { .. } => {
            let rows = vm
                .active_tray_menu
                .as_ref()
                .map(|m| m.items.len().clamp(2, 12))
                .unwrap_or(4) as f32;
            (256.0, 82.0 + rows * 28.0)
        }
        FlyoutKind::AppContextMenu { group_key } => (
            APP_CONTEXT_MENU_WIDTH_DIP,
            measure_app_context_menu_height(
                vm.app_by_key(group_key),
                vm.jump_list_for_group(group_key),
                vm.is_jump_list_loading_for_group(group_key),
                false,
            ),
        ),
        FlyoutKind::DockWidgetMenu { kind, .. } => measure_dock_widget_menu_size(kind),
        FlyoutKind::DockWidgetPicker => DOCK_WIDGET_PICKER_SIZE_DIP,
        FlyoutKind::DockQuickMenu => DOCK_QUICK_MENU_SIZE_DIP,
        FlyoutKind::CalendarAgenda { .. } => CALENDAR_AGENDA_SIZE_DIP,
        FlyoutKind::ControlCenter => crate::control_center::ControlCenterStyle::from_pref(
            vm.preferences.effective_control_center_style(),
        )
        .size_dip(),
        FlyoutKind::Notifications => (368.0, 392.0),
        FlyoutKind::ClipboardVault => CLIPBOARD_VAULT_SIZE_DIP,
        FlyoutKind::FolderStack { .. } => (300.0, 286.0),
        FlyoutKind::DropShelf => (316.0, 278.0),
        FlyoutKind::QuickWheel => (256.0, 256.0),
        FlyoutKind::WindowHub { .. } => (680.0, 210.0),
        FlyoutKind::WidgetDetail { kind } => {
            crate::widget_detail_panel::widget_detail_size_dip(kind)
        }
    }
}

/// Alias for [`preferred_size_for_kind`] using shared layout measurers (`measure_app_context_height`,
/// `measure_dock_widget_menu_size`).
pub fn popup_size(kind: &FlyoutKind, vm: &ShellViewModel) -> (f32, f32) {
    preferred_size_for_kind(kind, vm)
}

pub(crate) fn find_folder<'a>(
    vm: &'a ShellViewModel,
    path: &str,
    fb: &'a FolderStackView,
) -> &'a FolderStackView {
    vm.folder_stacks
        .iter()
        .find(|s| s.folder_path.eq_ignore_ascii_case(path))
        .unwrap_or(fb)
}

pub(crate) fn fallback_folder(path: &str) -> FolderStackView {
    let display_name = path
        .rsplit(['\\', '/'])
        .find(|s| !s.is_empty())
        .unwrap_or(path)
        .into();
    FolderStackView {
        folder_path: path.into(),
        display_name,
        entries: Vec::new(),
    }
}

pub(crate) fn split_status_cluster_rects(
    s: RectF,
    tray_only: bool,
    has_battery: bool,
    vert: bool,
) -> (RectF, RectF, RectF) {
    if s.is_empty() {
        return (RectF::default(), RectF::default(), RectF::default());
    }
    if vert {
        let tray = RectF::new(s.x, s.y, s.w, 26.0);
        if tray_only {
            let cc = RectF::new(s.x, tray.bottom() + 4.0, s.w, (s.h - 30.0).max(32.0));
            return (tray, cc, RectF::default());
        }
        let cc_h = if has_battery { 44.0 } else { 32.0 };
        let cc = RectF::new(s.x, tray.bottom() + 4.0, s.w, cc_h);
        let clk = RectF::new(
            s.x,
            cc.bottom() + 4.0,
            s.w,
            (s.bottom() - (cc.bottom() + 4.0)).max(28.0),
        );
        return (tray, cc, clk);
    }
    let tray = RectF::new(s.x, s.y, 32.0, s.h);
    let cc_w = (if has_battery { 156.0_f32 } else { 96.0_f32 }).min((s.w - 38.0).max(56.0));
    let cc = RectF::new(tray.right() + 6.0, s.y, cc_w, s.h);
    if tray_only {
        return (tray, cc, RectF::default());
    }
    let clk_x = cc.right() + 6.0;
    (
        tray,
        cc,
        RectF::new(clk_x, s.y, (s.right() - clk_x).max(68.0), s.h),
    )
}

pub(crate) fn dock_item_visual_rect(
    base: RectF,
    sz: f32,
    scale: f32,
    edge: DockEdge,
    hs: &str,
    idx: usize,
) -> RectF {
    let s = sz
        * if hs == "glow" {
            1.0 + (scale - 1.0) * 0.45
        } else {
            scale
        };
    let d = s - sz;
    let lift = match hs {
        "scale" => 0.0,
        "glow" => d * 0.25,
        "wave" => d * 0.90 + (idx as f32 * 0.9).sin().abs() * d * 0.25,
        _ => d * 0.85,
    };
    let (dx, dy) = match edge {
        DockEdge::Bottom => (0.0, -lift),
        DockEdge::Top => (0.0, lift),
        DockEdge::Left => (lift, 0.0),
        DockEdge::Right => (-lift, 0.0),
    };
    RectF::new(
        base.center_x() - s * 0.5 + dx,
        base.center_y() - s * 0.5 + dy,
        s,
        s,
    )
}

pub(crate) fn clamp_popup_rect(anchor: (f32, f32), w: f32, h: f32, work_area: RectF) -> RectF {
    if w <= 0.0 || h <= 0.0 {
        return RectF::default();
    }
    let eff_w = w.min((work_area.w - 16.0).max(120.0));
    let eff_h = h.min((work_area.h - 16.0).max(120.0));
    let x = (anchor.0 - eff_w * 0.5).clamp(
        work_area.x + 8.0,
        (work_area.right() - eff_w - 8.0).max(work_area.x + 8.0),
    );
    let y = (anchor.1 - eff_h - 10.0).clamp(
        work_area.y + 8.0,
        (work_area.bottom() - eff_h - 8.0).max(work_area.y + 8.0),
    );
    RectF::new(x, y, eff_w, eff_h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottom_dock_flyout_sits_directly_above_anchor_and_never_at_origin() {
        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        // Bottom-right System Tray button on a bottom Dock
        let tray_anchor = AnchorRectPx::new(1720, 1016, 1860, 1070);
        let rect = compute_flyout_window_rect(tray_anchor, 320, 340, mon, DockEdge::Bottom);

        assert_eq!(rect.width, 320);
        assert_eq!(rect.height, 340);
        // Must sit directly above the anchor (bottom = anchor.top - 10)
        assert_eq!(rect.bottom(), tray_anchor.top - FLYOUT_ANCHOR_GAP_PX);
        // Horizontally clamped inside 8px right margin, never top-left (0, 0)
        assert_eq!(rect.right(), mon.right() - FLYOUT_MONITOR_MARGIN_PX);
        assert!(rect.x > 1000 && rect.y > 600);

        // Centered dock icon stays horizontally centered above the anchor
        let mid_anchor = AnchorRectPx::new(920, 1016, 976, 1072);
        let mid_rect = compute_flyout_window_rect(mid_anchor, 300, 360, mon, DockEdge::Bottom);
        assert_eq!(mid_rect.x, mid_anchor.center_x() - 150);
        assert_eq!(mid_rect.bottom(), mid_anchor.top - FLYOUT_ANCHOR_GAP_PX);
    }

    #[test]
    fn top_left_right_edges_and_negative_secondary_monitor_clamp_cleanly() {
        let primary = PhysicalRect::new(0, 0, 1920, 1080);

        // Top (Crown): sits directly below anchor.bottom + gap
        let crown_anchor = AnchorRectPx::new(800, 8, 1120, 44);
        let top_rect = compute_flyout_window_rect(crown_anchor, 360, 280, primary, DockEdge::Top);
        assert_eq!(top_rect.y, crown_anchor.bottom + FLYOUT_ANCHOR_GAP_PX);
        assert_eq!(top_rect.x, crown_anchor.center_x() - 180);

        // Left dock: sits cleanly to the right of the dock, vertically centered
        let left_anchor = AnchorRectPx::new(6, 480, 62, 536);
        let left_rect = compute_flyout_window_rect(left_anchor, 300, 320, primary, DockEdge::Left);
        assert_eq!(left_rect.x, left_anchor.right + FLYOUT_ANCHOR_GAP_PX);
        assert_eq!(left_rect.y, left_anchor.center_y() - 160);

        // Right dock / right-side tray row: sits cleanly to the left of the anchor
        let right_anchor = AnchorRectPx::new(1858, 700, 1914, 740);
        let right_rect =
            compute_flyout_window_rect(right_anchor, 260, 280, primary, DockEdge::Right);
        assert_eq!(right_rect.right(), right_anchor.left - FLYOUT_ANCHOR_GAP_PX);
        assert!(right_rect.y >= FLYOUT_MONITOR_MARGIN_PX);
        assert!(right_rect.bottom() <= primary.bottom() - FLYOUT_MONITOR_MARGIN_PX);

        // Secondary monitor at negative X coordinates
        let left_mon = PhysicalRect::new(-1920, 0, 1920, 1080);
        let neg_anchor = AnchorRectPx::new(-1910, 1016, -1860, 1072);
        let neg_rect = compute_flyout_window_rect(neg_anchor, 310, 300, left_mon, DockEdge::Bottom);
        assert_eq!(neg_rect.x, left_mon.x + FLYOUT_MONITOR_MARGIN_PX);
        assert_eq!(neg_rect.bottom(), neg_anchor.top - FLYOUT_ANCHOR_GAP_PX);
    }

    #[test]
    fn local_dip_conversion_scales_accurately_at_150_dpi() {
        let a = AnchorRectPx::from_local_dip((100, 900), RectF::new(20.0, 10.0, 48.0, 48.0), 1.5);
        assert_eq!(a, AnchorRectPx::new(130, 915, 202, 987));
    }

    #[test]
    fn cursor_context_menu_rect_exact_center_bottom_right_flip_and_negative_monitor() {
        let primary = PhysicalRect::new(0, 0, 1920, 1080);

        // Center-screen: exact placement at (cursor.x + 4, cursor.y) with zero flip.
        let center = compute_cursor_context_menu_rect((960, 540), 256, 200, primary);
        assert_eq!(center, PhysicalRect::new(964, 540, 256, 200));

        // Bottom-right corner: flips left and up cleanly right next to the cursor, clamped inside.
        let br = compute_cursor_context_menu_rect((1820, 990), 256, 200, primary);
        assert_eq!(br, PhysicalRect::new(1820 - 4 - 256, 990 - 200, 256, 200));
        assert!(br.right() <= primary.right() - FLYOUT_MONITOR_MARGIN_PX);
        assert!(br.bottom() <= primary.bottom() - FLYOUT_MONITOR_MARGIN_PX);

        // Secondary negative-X monitor: center exact placement + right-bottom edge flip.
        let left_mon = PhysicalRect::new(-1920, 0, 1920, 1080);
        let neg_mid = compute_cursor_context_menu_rect((-960, 480), 256, 200, left_mon);
        assert_eq!(neg_mid, PhysicalRect::new(-956, 480, 256, 200));

        let neg_br = compute_cursor_context_menu_rect((-80, 960), 256, 200, left_mon);
        assert_eq!(
            neg_br,
            PhysicalRect::new(-80 - 4 - 256, 960 - 200, 256, 200)
        );
        assert!(neg_br.x >= left_mon.x + FLYOUT_MONITOR_MARGIN_PX);
        assert!(neg_br.right() <= left_mon.right() - FLYOUT_MONITOR_MARGIN_PX);
    }
}
