//! Project Aurora `v9.0 Pure Native` Core Shell UI (`aurora-ui`).
//!
//! Zero WebView2 / zero JSON IPC strings: every surface (Multi-Monitor Dock across 21
//! architectures + 4 multi-window hubs, Dynamic Island / Aurora Crown across 8 silhouettes +
//! 2-column Control Center, single pooled on-demand Flyouts & Tray/JumpList Menus, centered
//! Frosted Mica OmniSearch, spring-animated Hardware OSD HUD, IMM32 Turkish text input, and
//! token-retired Windows UI Automation providers) renders natively via `aurora-render` +
//! `aurora-design` obeying all 5 Zero-Clutter Laws.

// AGENTS.md §2.1 exempts `#[cfg(test)]` code from unwrap/expect/panic lints;
// production code remains strictly denied via `[workspace.lints]`.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod a11y;
mod a11y_fragment;
mod action_types;
pub mod actions;
pub mod anchor;
mod app_context_paint;
mod app_context_sections;
pub mod calendar_panel;
pub mod clipboard_panel;
pub mod control_center;
mod control_center_paint;
mod control_center_styles;
mod control_center_styles_b;
mod control_center_tabs;
mod control_center_widgets;
pub mod controls;
pub mod crown;
pub mod crown_control_center;
pub mod crown_drop_paint;
pub mod crown_hit;
pub mod crown_hover;
pub mod crown_media_stage;
pub mod crown_paint;
pub mod crown_shelf;
pub mod crown_tabs;
pub mod crown_tabs_b;
pub mod crown_toast_styles;
pub mod display_power;
pub mod dock;
mod dock_drag;
pub mod dock_events;
pub mod dock_hubs;
pub mod dock_layout;
pub mod dock_paint;
pub mod dock_quick_menu;
pub mod dock_status;
pub mod dock_widget_menu;
pub mod dock_widget_picker;
pub mod flyout_extras;
pub mod flyout_panels;
pub mod flyouts;
pub mod focus;
pub mod glass_adapter;
pub mod icon_draw;
pub mod ime_input;
mod imm32;
pub mod jump_list_menu;
pub mod menus;
pub mod omni;
mod omni_chrome;
pub mod omni_commands;
pub mod omni_confirm;
mod omni_eval;
pub mod omni_paint;
pub mod osd;
pub mod snapshot;
pub mod surface_material;
pub mod tray_popover;
mod tray_popover_views;
pub mod widget_detail_panel;
pub mod widget_detail_panels_b;
pub mod widget_detail_panels_c;
pub mod window_host;
mod window_proc;

pub use a11y::{map_role_to_uia_control_type, A11yBridge, A11yCommand, UIA_E_ELEMENTNOTAVAILABLE};
pub use actions::{
    DropActionZone, EmptyDockGesture, FlyoutTarget, QuickControlKind, QuickWheelOperation,
    TrayAppOperation, UiAction,
};
pub use anchor::{
    compute_cursor_context_menu_rect, compute_flyout_window_rect, AnchorRectPx,
    FLYOUT_ANCHOR_GAP_PX, FLYOUT_MONITOR_MARGIN_PX,
};
pub use calendar_panel::{
    CalendarFlyoutState, CalendarFocusField, CalendarViewMode, CALENDAR_AGENDA_SIZE_DIP,
};
pub use clipboard_panel::{ClipboardFlyoutState, ClipboardTab, CLIPBOARD_VAULT_SIZE_DIP};
pub use control_center::{
    ControlCenterState, ControlCenterStyle, ControlCenterTab, NODE_CC_NOTIF_CLEAR_ALL,
    NODE_CC_NOTIF_SEARCH, NODE_CC_QC_BASE, NODE_CC_STYLE_CYCLE, NODE_CC_TAB_BASE,
};
pub use controls::{
    accessible_hit_rect, Button, ControlCtx, ScrollView, SegmentOption, SegmentedControl, Slider,
    ToggleSwitch,
};
pub use crown::{
    crown_node_action, crown_top_hover_bridge, draw_collapsed_silhouette, drop_zone_at_x,
    is_convertible_image_path, is_point_inside_crown_hover_area, render_crown, CrownController,
    CrownState, CrownTab, CrownVisibilityMode, IslandIdleMode, IslandViewMode,
    CROWN_BOUNDS_SETTLE_GUARD_MS, CROWN_HOVER_OPEN_DELAY_MS, CROWN_LEAVE_COLLAPSE_GRACE_MS,
    DROP_IMAGE_FORMATS, DROP_IMAGE_FORMAT_LABELS, NODE_CROWN_DROP_DISMISS,
    NODE_CROWN_DROP_FMT_BASE, NODE_CROWN_DROP_ZONE_CONVERT, NODE_CROWN_DROP_ZONE_QR,
    NODE_CROWN_DROP_ZONE_SHELF, NODE_CROWN_SHELF_CLEAR, NODE_CROWN_SHELF_ROW_BASE,
    NODE_CROWN_SHELF_ROW_STRIDE, NODE_CROWN_TAB_BASE, NODE_CROWN_TOP_HOVER_BRIDGE,
    STEALTH_HAIRLINE_HEIGHT_DIP, STEALTH_HAIRLINE_WIDTH_DIP, STEALTH_HOVER_HEIGHT_DIP,
    STEALTH_HOVER_WIDTH_DIP,
};
pub use crown_toast_styles::NotificationToastStyle;
pub use display_power::{
    is_display_power_wake, is_power_resume_wparam, is_session_resume_event, DisplayPowerTracker,
    DisplayPowerTransition, HrgnGuard, PowerNotifyGuard, DISPLAY_POWER_GUIDS,
    GUID_CONSOLE_DISPLAY_STATE, GUID_MONITOR_POWER_ON, GUID_SESSION_DISPLAY_STATUS,
};
pub use dock::{
    compute_dock_layout, dispatch_dock_double_click, dispatch_dock_left_click,
    dispatch_dock_left_click_with_subhit, dispatch_dock_middle_click,
    dispatch_dock_pressed_node_fallback, dispatch_dock_right_click, dispatch_dock_wheel,
    dock_node_id_to_action, has_clock_dock_widget, render_dock, render_dock_with_widgets,
    render_dock_with_widgets_and_atlas, resolve_empty_dock_double_click,
    resolve_empty_dock_middle_click, resolve_empty_dock_wheel, resolve_widget_drop_target,
    teams_presence_visual, DockAppSlot, DockBarLayout, DockComputedLayout, DockDragState, DockEdge,
    DockState, DockWidgetHitSlot, DockWidgetZone, TidyHeaderSlot, APP_DRAG_THRESHOLD_DIP,
    NODE_DOCK_CLOCK, NODE_DOCK_CONTROL_CENTER, NODE_DOCK_TRAY_CHEVRON, WIDGET_DRAG_THRESHOLD_DIP,
};
pub use dock_hubs::{
    compute_window_hub_layout, render_window_hub, DwmThumbnailSlot, WindowHubLayout, WindowHubStyle,
};
pub use dock_quick_menu::{
    dock_quick_menu_action, dock_quick_menu_action_anchored, render_dock_quick_menu,
    DOCK_QUICK_MENU_SIZE_DIP, NODE_DOCK_QM_ADD_FOLDER, NODE_DOCK_QM_AUTO_HIDE,
    NODE_DOCK_QM_EDIT_WIDGETS, NODE_DOCK_QM_EXIT, NODE_DOCK_QM_ICON_AUTO, NODE_DOCK_QM_ICON_L,
    NODE_DOCK_QM_ICON_M, NODE_DOCK_QM_ICON_S, NODE_DOCK_QM_ICON_XL, NODE_DOCK_QM_RESTORE_TASKBAR,
    NODE_DOCK_QM_SELF_HEAL, NODE_DOCK_QM_SETTINGS, NODE_DOCK_QM_WIDGET_PICKER,
};
pub use dock_status::DockStatusStyle;
pub use dock_widget_menu::{
    dock_widget_display_title, dock_widget_menu_action, dock_widget_variant_options,
    measure_dock_widget_menu_size, render_dock_widget_menu, DOCK_WIDGET_MENU_WIDE_WIDTH_DIP,
    DOCK_WIDGET_MENU_WIDTH_DIP, DOCK_WIDGET_ZONE_OPTIONS, NODE_DW_MENU_REMOVE,
    NODE_DW_MENU_VARIANT_BASE, NODE_DW_MENU_ZONE_BASE,
};
pub use dock_widget_picker::{
    dock_widget_picker_action, dock_widget_picker_handle_local, render_dock_widget_picker,
    DockWidgetPickerCategory, DockWidgetPickerState, DOCK_WIDGET_PICKER_CATALOG,
    DOCK_WIDGET_PICKER_SIZE_DIP,
};
pub use flyout_extras::NODE_FOLDER_REMOVE_FROM_DOCK;
pub use flyouts::{popup_size, preferred_size_for_kind, FlyoutKind, FlyoutSurface};
pub use focus::{
    FocusKeyOutcome, FocusManager, FocusModality, FocusModalityTracker, NavDirection, OverlayLayer,
};
pub use glass_adapter::StorageGlassPolicy;
pub use icon_draw::{draw_atlas_icon_with_fallback, icon_corner_radius};
pub use ime_input::{position_ime_window, query_ime_composition, ImeTextInput};
pub use jump_list_menu::{
    compute_app_context_layout, compute_app_context_metrics, jump_list_icon_atlas_key,
    measure_app_context_height, measure_app_context_menu_height, render_app_context_jumplist_menu,
    render_app_context_menu_stateful, resolve_app_context_action, AppContextLayoutPlan,
    AppContextMenuState, AppContextVerticalMetrics, APP_CONTEXT_BOTTOM_RESERVE_DIP,
    APP_CONTEXT_MENU_WIDTH_DIP, NODE_APP_CTX_ICON_LOOK_TOGGLE,
};
pub use menus::{
    render_system_tray_popover, render_tray_context_menu, tray_footer_action, MenuNavigationState,
    TrayRowHit, NODE_TRAY_MENU_BACK, TRAY_ROW_HIT_TAG,
};
pub use omni::{
    action_for_smart_card, render_omnisearch, requires_power_confirmation, OmniQueryEvaluation,
    OmniResultItem, OmniSearchState, OmniTab, NODE_OMNI_CONFIRM_CANCEL, NODE_OMNI_CONFIRM_OK,
    NODE_OMNI_ESC, NODE_OMNI_PIN_BASE,
};
pub use osd::{draw_osd_pill, render_osd_hud, OsdHudState, OsdKind};
pub use snapshot::{
    canonical_tray_icon_key, AgendaEntryView, BluetoothPopInView, DockAppView, DockWidgetSlotView,
    DropShelfItemView, FolderStackEntry, FolderStackView, IslandToastView, OmniCommandEntry,
    OmniFileEntry, QuickControlsView, ShellViewModel, TrayItemView, UnreadBadgeInfo,
    UnreadBadgeLayer,
};
pub use surface_material::resolve_surface_material;
pub use tray_popover::{NODE_TRAY_VIEW_GRID, NODE_TRAY_VIEW_LIST};
pub use widget_detail_panel::{widget_detail_action, widget_detail_size_dip};
pub use window_host::{
    OverlayEvent, OverlayWindowConfig, OverlayZOrder, ShellOverlayWindow, WindowEvent,
};
