//! Single pooled on-demand [`FlyoutSurface`] coordinator (`ARCHITECTURE.md` §5.2 item 10).
//!
//! Resizes dynamically to the exact active flyout bounds when opened, and shrinks/releases
//! logical bounds to `0x0` when closed.

use aurora_core::PhysicalRect;
use aurora_design::ThemeSnapshot;
use aurora_render::{IconAtlas, LayoutFrame, NodeId, Painter, RectF, TextLayoutCache};

pub use crate::anchor::{popup_size, preferred_size_for_kind, preferred_size_for_kind_with_state};
use crate::{
    actions::UiAction,
    anchor::{
        clamp_popup_rect, compute_cursor_context_menu_rect, compute_flyout_window_rect,
        fallback_folder, find_folder, AnchorRectPx,
    },
    calendar_panel::{render_calendar_agenda_ctx, CalendarFlyoutState},
    clipboard_panel::{render_clipboard_vault_ctx, ClipboardFlyoutState},
    control_center::ControlCenterState,
    control_center_paint::render_control_center_ctx,
    controls::ControlCtx,
    dock_hubs::{
        render_window_hub_with_icons, window_hub_action, window_hub_hovered_hwnd, WindowHubLayout,
        WindowHubStyle,
    },
    dock_layout::DockEdge,
    dock_quick_menu::{dock_quick_menu_action_anchored, render_dock_quick_menu_with_prefs},
    dock_widget_menu::{dock_widget_menu_action, render_dock_widget_menu_with_prefs},
    dock_widget_picker::{
        dock_widget_picker_action, dock_widget_picker_handle_local, render_dock_widget_picker,
        DockWidgetPickerState,
    },
    flyout_extras::{folder_stack_action, quick_wheel_action, render_extra_flyout},
    flyout_panels::{render_notifications_ctx, NODE_NOTIF_CLEAR_ALL, NODE_NOTIF_SEARCH},
    focus::FocusManager,
    ime_input::ImeTextInput,
    jump_list_menu::{
        render_app_context_menu_stateful, resolve_app_context_action, AppContextMenuState,
    },
    menus::{render_tray_context_menu_with_prefs, MenuNavigationState, TrayRowHit},
    snapshot::ShellViewModel,
    tray_popover::{
        cursor_click_anchor_px, pick, render_system_tray_popover_stateful, NODE_TRAY_VIEW_GRID,
        NODE_TRAY_VIEW_LIST,
    },
    widget_detail_panel::{render_widget_detail_ctx, widget_detail_action},
};

/// Active panel currently mounted in the single pooled [`FlyoutSurface`].
#[derive(Debug, Clone, PartialEq, Default)]
pub enum FlyoutKind {
    #[default]
    Closed,
    SystemTray,
    TrayContextMenu {
        app_key: String,
    },
    AppContextMenu {
        group_key: String,
    },
    DockQuickMenu,
    DockWidgetPicker,
    DockWidgetMenu {
        widget_id: String,
        kind: String,
        current_variant: String,
        current_zone: String,
    },
    CalendarAgenda {
        year: i32,
        month: u32,
        today: u32,
        selected: u32,
    },
    ControlCenter,
    ClipboardVault,
    Notifications,
    FolderStack {
        folder_path: String,
    },
    DropShelf,
    QuickWheel,
    WindowHub {
        group_key: String,
        style: WindowHubStyle,
    },
    /// Dedicated native detail flyout anchored directly above a clicked Dock widget (Item #3).
    WidgetDetail {
        kind: String,
    },
}

/// Pooled on-demand flyout state & surface sizing coordinator.
#[derive(Default)]
pub struct FlyoutSurface {
    pub kind: FlyoutKind,
    pub parent_kind: Option<FlyoutKind>,
    pub anchor_dip: (f32, f32),
    pub last_open_anchor_px: AnchorRectPx,
    pub active_bounds_dip: RectF,
    pub menu_nav: MenuNavigationState,
    pub notif_search: ImeTextInput,
    pub notif_search_focused: bool,
    pub control_center: ControlCenterState,
    pub calendar: CalendarFlyoutState,
    pub clipboard: ClipboardFlyoutState,
    pub widget_picker: DockWidgetPickerState,
    pub app_context: AppContextMenuState,
    pub hovered_node: Option<NodeId>,
    pub pressed_node: Option<NodeId>,
    pub last_window_hub: Option<WindowHubLayout>,
    pub tray_row_hits: Vec<TrayRowHit>,
    pub tray_list_mode: bool,
    pub tray_scroll_y: f32,
    pub tray_max_scroll_dip: f32,
}

impl FlyoutSurface {
    pub fn new() -> Self {
        Self {
            notif_search: ImeTextInput::new("Bildirimlerde ara..."),
            control_center: ControlCenterState::new(),
            ..Self::default()
        }
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.kind, FlyoutKind::Closed)
    }

    fn prepare_open(&mut self, next: &FlyoutKind) {
        let from_tray = matches!(self.kind, FlyoutKind::SystemTray)
            && matches!(next, FlyoutKind::TrayContextMenu { .. });
        self.parent_kind = from_tray.then_some(FlyoutKind::SystemTray);
        self.clear_text_focus();
        self.menu_nav = MenuNavigationState::default();
        (self.hovered_node, self.pressed_node, self.last_window_hub) = (None, None, None);
        self.tray_row_hits.clear();
        self.tray_scroll_y = 0.0;
        self.tray_max_scroll_dip = 0.0;
        self.app_context.reset();
        if self.notif_search.placeholder.is_empty() {
            self.notif_search.placeholder = "Bildirimlerde ara...".into();
        }
        match next {
            FlyoutKind::CalendarAgenda {
                year: y,
                month: m,
                today: d,
                selected: s,
            } => {
                self.calendar.sync_from_open(*y, *m, *d, *s);
            }
            FlyoutKind::ControlCenter => self.control_center.reset_for_open(),
            FlyoutKind::ClipboardVault => self.clipboard.reset_for_open(),
            FlyoutKind::DockWidgetPicker => self.widget_picker = DockWidgetPickerState::default(),
            _ => {}
        }
    }

    /// Opens `kind` anchored to physical screen rect `anc`.
    /// `FlyoutKind::TrayContextMenu` ALWAYS anchors right next to the clicked cursor point via
    /// [`compute_cursor_context_menu_rect`] (Item #5).
    pub fn open_anchored(
        &mut self,
        kind: FlyoutKind,
        anc: AnchorRectPx,
        mon: PhysicalRect,
        edge: DockEdge,
        dpi: f32,
        vm: &ShellViewModel,
    ) -> PhysicalRect {
        let s = dpi.max(1.0);
        self.prepare_open(&kind);
        self.last_open_anchor_px = anc;
        let (wd, hd) =
            preferred_size_for_kind_with_state(&kind, vm, self.app_context.icon_look_expanded);
        let (wp, hp) = ((wd * s).ceil() as i32, (hd * s).ceil() as i32);
        let sr = if matches!(kind, FlyoutKind::TrayContextMenu { .. }) {
            compute_cursor_context_menu_rect((anc.left, anc.top), wp, hp, mon)
        } else {
            compute_flyout_window_rect(anc, wp, hp, mon, edge)
        };
        self.anchor_dip = (
            (anc.center_x() - sr.x) as f32 / s,
            (anc.center_y() - sr.y) as f32 / s,
        );
        self.active_bounds_dip = RectF::new(0.0, 0.0, sr.width as f32 / s, sr.height as f32 / s);
        self.kind = kind;
        sr
    }

    /// Re-computes and re-clamps the bounds of the already-open flyout WITHOUT calling
    /// `prepare_open`, preserving scroll offset and collapsible accordion state (`app_context`).
    pub fn resize_open_anchored(
        &mut self,
        anc: AnchorRectPx,
        mon: PhysicalRect,
        edge: DockEdge,
        dpi: f32,
        vm: &ShellViewModel,
    ) -> PhysicalRect {
        let s = dpi.max(1.0);
        self.last_open_anchor_px = anc;
        let (wd, hd) =
            preferred_size_for_kind_with_state(&self.kind, vm, self.app_context.icon_look_expanded);
        let (wp, hp) = ((wd * s).ceil() as i32, (hd * s).ceil() as i32);
        let sr = if matches!(self.kind, FlyoutKind::TrayContextMenu { .. }) {
            compute_cursor_context_menu_rect((anc.left, anc.top), wp, hp, mon)
        } else {
            compute_flyout_window_rect(anc, wp, hp, mon, edge)
        };
        self.anchor_dip = (
            (anc.center_x() - sr.x) as f32 / s,
            (anc.center_y() - sr.y) as f32 / s,
        );
        self.active_bounds_dip = RectF::new(0.0, 0.0, sr.width as f32 / s, sr.height as f32 / s);
        sr
    }

    pub fn open(
        &mut self,
        kind: FlyoutKind,
        anc: (f32, f32),
        work: RectF,
        vm: &ShellViewModel,
    ) -> RectF {
        self.prepare_open(&kind);
        self.anchor_dip = anc;
        let (w, h) = preferred_size_for_kind(&kind, vm);
        self.active_bounds_dip = clamp_popup_rect(anc, w, h, work);
        self.kind = kind;
        self.active_bounds_dip
    }

    pub fn close(&mut self) {
        self.prepare_open(&FlyoutKind::Closed);
        (self.kind, self.parent_kind, self.active_bounds_dip) =
            (FlyoutKind::Closed, None, RectF::default());
    }
    pub fn on_outside_click(&mut self) -> bool {
        let open = self.is_open();
        if open {
            self.close();
        }
        open
    }
    pub fn handle_escape(&mut self) -> bool {
        let is_tm = matches!(self.kind, FlyoutKind::TrayContextMenu { .. });
        (is_tm && self.menu_nav.close_submenu()) || self.on_outside_click()
    }
    pub fn return_to_parent(
        &mut self,
        anc: AnchorRectPx,
        mon: PhysicalRect,
        edge: DockEdge,
        dpi: f32,
        vm: &ShellViewModel,
    ) -> Option<PhysicalRect> {
        let Some(p) = self.parent_kind.take() else {
            self.close();
            return None;
        };
        Some(self.open_anchored(p, anc, mon, edge, dpi, vm))
    }
    pub fn has_text_focus(&self) -> bool {
        match self.kind {
            FlyoutKind::CalendarAgenda { .. } => self.calendar.has_text_focus(),
            FlyoutKind::ControlCenter => self.control_center.has_text_focus(),
            FlyoutKind::ClipboardVault => self.clipboard.has_text_focus(),
            FlyoutKind::Notifications => self.notif_search_focused,
            _ => false,
        }
    }
    pub fn clear_text_focus(&mut self) {
        self.calendar.clear_text_focus();
        self.control_center.clear_text_focus();
        self.clipboard.clear_text_focus();
        self.notif_search_focused = false;
    }
    fn focused_input_mut(&mut self) -> Option<&mut ImeTextInput> {
        match self.kind {
            FlyoutKind::CalendarAgenda { .. } => self.calendar.active_input_mut(),
            FlyoutKind::ControlCenter if self.control_center.has_text_focus() => {
                Some(&mut self.control_center.notif_search)
            }
            FlyoutKind::ClipboardVault if self.clipboard.has_text_focus() => {
                Some(&mut self.clipboard.search)
            }
            FlyoutKind::Notifications if self.notif_search_focused => Some(&mut self.notif_search),
            _ => None,
        }
    }
    pub fn handle_wheel(&mut self, delta: i32) -> bool {
        match self.kind {
            FlyoutKind::ControlCenter => self.control_center.handle_wheel(delta),
            FlyoutKind::AppContextMenu { .. } => self.app_context.handle_wheel(delta),
            FlyoutKind::SystemTray if self.tray_max_scroll_dip > 0.5 => {
                let next = (self.tray_scroll_y - (delta as f32 / 120.0) * 48.0)
                    .clamp(0.0, self.tray_max_scroll_dip);
                let changed = (next - self.tray_scroll_y).abs() > 0.25;
                self.tray_scroll_y = next;
                changed
            }
            _ => false,
        }
    }
    pub fn handle_char(&mut self, ch: char) -> bool {
        self.focused_input_mut().is_some_and(|i| i.on_char(ch))
    }
    pub fn handle_key_down(&mut self, vk: u32, ctrl: bool) -> Option<UiAction> {
        match self.kind {
            FlyoutKind::CalendarAgenda { .. } => self.calendar.handle_key_down(vk, ctrl),
            FlyoutKind::ControlCenter => self.control_center.handle_key_down(vk, ctrl),
            FlyoutKind::ClipboardVault => self.clipboard.handle_key_down(vk, ctrl),
            FlyoutKind::Notifications if self.notif_search_focused => {
                if vk == 0x1B {
                    self.notif_search_focused = false;
                } else {
                    let _ = self.notif_search.on_key_down(vk as u16, ctrl, false);
                }
                None
            }
            _ => None,
        }
    }
    pub fn handle_ime_composition(&mut self, comp: Option<String>, comm: Option<String>) -> bool {
        self.focused_input_mut()
            .is_some_and(|i| i.on_ime_composition(comp, comm))
    }
    pub fn handle_ime_end(&mut self) {
        if let Some(i) = self.focused_input_mut() {
            i.on_ime_end();
        }
    }

    pub fn dwm_thumbnail_slots(&self, orig: (i32, i32), dpi: f32) -> Vec<(isize, PhysicalRect)> {
        let ok = matches!(self.kind, FlyoutKind::WindowHub { .. });
        let Some(hub) = self.last_window_hub.as_ref().filter(|_| ok) else {
            return Vec::new();
        };
        let s = dpi.max(1.0);
        hub.slots
            .iter()
            .map(|sl| {
                let r = sl.preview_rect_dip;
                let pr = PhysicalRect::new(
                    orig.0 + (r.x * s).round() as i32,
                    orig.1 + (r.y * s).round() as i32,
                    (r.w * s).round().max(1.0) as i32,
                    (r.h * s).round().max(1.0) as i32,
                );
                (sl.hwnd, pr)
            })
            .collect()
    }

    pub fn hovered_window_hub_hwnd(&self) -> Option<isize> {
        let ok = matches!(self.kind, FlyoutKind::WindowHub { .. });
        let hub = self.last_window_hub.as_ref().filter(|_| ok)?;
        window_hub_hovered_hwnd(self.hovered_node, hub)
    }

    pub fn resolve_panel_action(
        &mut self,
        nid: NodeId,
        vm: &ShellViewModel,
        orig: (i32, i32),
        dpi: f32,
    ) -> Option<UiAction> {
        match &self.kind {
            FlyoutKind::WindowHub { group_key, .. } => {
                window_hub_action(nid, group_key, self.last_window_hub.as_ref()?, orig, dpi)
            }
            FlyoutKind::FolderStack { folder_path } => {
                let fb = fallback_folder(folder_path);
                folder_stack_action(nid, find_folder(vm, folder_path, &fb))
            }
            FlyoutKind::QuickWheel => quick_wheel_action(nid),
            FlyoutKind::DockQuickMenu => {
                let a = self.last_open_anchor_px;
                let pt = AnchorRectPx::from_point_px(orig.0, orig.1);
                dock_quick_menu_action_anchored(nid, pick(a.width() > 0, a, pt))
            }
            FlyoutKind::DockWidgetPicker => {
                if dock_widget_picker_handle_local(nid, &mut self.widget_picker) {
                    None
                } else {
                    dock_widget_picker_action(nid, &self.widget_picker)
                }
            }
            FlyoutKind::DockWidgetMenu {
                widget_id, kind, ..
            } => dock_widget_menu_action(nid, widget_id, kind),
            FlyoutKind::CalendarAgenda { .. } => {
                let act = self.calendar.handle_node_click(nid, vm);
                let c = &self.calendar;
                self.kind = FlyoutKind::CalendarAgenda {
                    year: c.view_year,
                    month: c.view_month,
                    today: c.today_day,
                    selected: c.selected_day,
                };
                act
            }
            FlyoutKind::ControlCenter => self.control_center.handle_node_click(nid, vm),
            FlyoutKind::ClipboardVault => self.clipboard.handle_node_click(nid, vm),
            FlyoutKind::Notifications => {
                self.notif_search_focused = nid == NODE_NOTIF_SEARCH;
                if nid == NODE_NOTIF_CLEAR_ALL {
                    return Some(UiAction::ClearAllNotifications);
                }
                if let Some(rel) = nid.0.checked_sub(7_120).filter(|&i| i < 16) {
                    let q = aurora_core::normalize_tr(&self.notif_search.text);
                    let idx = (rel / 2) as usize;
                    let n = vm
                        .notifications
                        .iter()
                        .filter(|n| {
                            q.is_empty()
                                || [&n.app_name, &n.title, &n.body]
                                    .iter()
                                    .any(|s| aurora_core::normalize_tr(s).contains(&q))
                        })
                        .nth(idx)?;
                    return Some(if rel % 2 == 0 {
                        UiAction::ActivateNotification {
                            notification_id: n.notification_id,
                        }
                    } else {
                        UiAction::ToggleNotificationAppMute {
                            app_name: n.app_name.clone(),
                        }
                    });
                }
                None
            }
            FlyoutKind::SystemTray => {
                if nid == NODE_TRAY_VIEW_GRID {
                    self.tray_list_mode = false;
                    self.tray_scroll_y = 0.0;
                } else if nid == NODE_TRAY_VIEW_LIST {
                    self.tray_list_mode = true;
                    self.tray_scroll_y = 0.0;
                }
                None
            }
            FlyoutKind::WidgetDetail { kind } => widget_detail_action(nid, kind, vm),
            FlyoutKind::AppContextMenu { group_key } => {
                let app = vm.app_by_key(group_key)?;
                resolve_app_context_action(
                    nid,
                    group_key,
                    app,
                    &self.app_context,
                    self.last_open_anchor_px,
                )
            }
            _ => None,
        }
    }

    pub fn hit_test_tray_row(&self, x: f32, y: f32) -> Option<&TrayRowHit> {
        matches!(self.kind, FlyoutKind::SystemTray)
            .then(|| {
                self.tray_row_hits
                    .iter()
                    .find(|r| r.bounds_dip.contains(x, y))
            })
            .flatten()
    }
    pub fn handle_right_click(
        &self,
        x: f32,
        y: f32,
        orig: (i32, i32),
        dpi: f32,
    ) -> Option<UiAction> {
        let row = self.hit_test_tray_row(x, y)?;
        let anchor = cursor_click_anchor_px(orig, x, y, dpi);
        Some(UiAction::OpenTrayContextMenu {
            app_key: row.app_key.clone(),
            anchor,
        })
    }

    /// Renders whichever panel is mounted inside the pooled [`FlyoutSurface`].
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        p: &Painter<'_>,
        vp: RectF,
        dpi: f32,
        rev: u64,
        tok: u64,
        vm: &ShellViewModel,
        t: &ThemeSnapshot,
        f: &FocusManager,
        a: &mut IconAtlas,
        g: u64,
        tc: &mut TextLayoutCache,
    ) -> LayoutFrame {
        if !self.is_open() {
            return LayoutFrame::builder(rev, tok, vp, dpi).build();
        }
        let r = pick(
            self.active_bounds_dip.is_empty(),
            vp,
            self.active_bounds_dip,
        );
        let (pr, lk) = (&vm.preferences, vm.global_icon_look);
        let (h, s) = (self.hovered_node, self.pressed_node);
        if let FlyoutKind::WindowHub {
            ref group_key,
            style,
        } = self.kind
        {
            if let Some(app) = vm.app_by_key(group_key) {
                let ad = self.anchor_dip;
                let (frame, hub) = render_window_hub_with_icons(
                    p, style, app, lk, pr, ad, vp, dpi, rev, tok, h, t, a, g, tc,
                );
                self.last_window_hub = Some(hub);
                return frame;
            }
        }
        let mut frame_b = LayoutFrame::builder(rev, tok, vp, dpi);
        let b = &mut frame_b;
        self.tray_row_hits.clear();
        let (mn, wp) = (&self.menu_nav, &self.widget_picker);
        let (ns, nf) = (&self.notif_search, self.notif_search_focused);
        let (hp, tf, ag) = ((h, s), (t, f), (a, g));
        match &self.kind {
            FlyoutKind::Closed | FlyoutKind::WindowHub { .. } => {}
            FlyoutKind::SystemTray => {
                let it = vm.effective_tray_items();
                let res = render_system_tray_popover_stateful(
                    p,
                    r,
                    &it,
                    lk,
                    pr,
                    !self.tray_list_mode,
                    self.tray_scroll_y,
                    h,
                    s,
                    t,
                    f,
                    ag.0,
                    ag.1,
                    dpi,
                    tc,
                    b,
                );
                self.tray_row_hits = res.hits;
                self.tray_max_scroll_dip = res.max_scroll_dip;
            }
            FlyoutKind::TrayContextMenu { .. } => {
                if let Some(ref m) = vm.active_tray_menu {
                    render_tray_context_menu_with_prefs(p, r, m, mn, pr, t, f, dpi, tc, b);
                }
            }
            FlyoutKind::AppContextMenu { group_key } => {
                if let Some(app) = vm.app_by_key(group_key) {
                    let jl = vm.jump_list_for_group(group_key);
                    let loading = vm.is_jump_list_loading_for_group(group_key);
                    render_app_context_menu_stateful(
                        p,
                        r,
                        app,
                        lk,
                        pr,
                        jl,
                        loading,
                        &mut self.app_context,
                        hp,
                        tf,
                        ag,
                        dpi,
                        tc,
                        b,
                    );
                }
            }
            FlyoutKind::DockQuickMenu => {
                let ah = pr.dock_auto_hide;
                render_dock_quick_menu_with_prefs(p, r, ah, pr, h, s, t, f, dpi, tc, b);
            }
            FlyoutKind::DockWidgetPicker => {
                render_dock_widget_picker(p, r, wp, vm, h, s, t, f, dpi, tc, b);
            }
            FlyoutKind::DockWidgetMenu {
                kind: k,
                current_variant: v,
                current_zone: z,
                ..
            } => {
                render_dock_widget_menu_with_prefs(p, r, (k, v, z), pr, hp, tf, dpi, tc, b);
            }
            FlyoutKind::CalendarAgenda { .. }
            | FlyoutKind::ControlCenter
            | FlyoutKind::ClipboardVault
            | FlyoutKind::Notifications
            | FlyoutKind::WidgetDetail { .. } => {
                let mut ctx = ControlCtx {
                    painter: p,
                    theme: t,
                    dpi_scale: dpi,
                    text_cache: tc,
                    frame: b,
                    focus: f,
                    hovered: h,
                    pressed: s,
                    clip: Some(r),
                    z_index: 7,
                };
                match &self.kind {
                    FlyoutKind::CalendarAgenda { .. } => {
                        render_calendar_agenda_ctx(&mut ctx, r, &self.calendar, vm)
                    }
                    FlyoutKind::ControlCenter => {
                        render_control_center_ctx(&mut ctx, r, &self.control_center, vm)
                    }
                    FlyoutKind::ClipboardVault => {
                        render_clipboard_vault_ctx(&mut ctx, r, &self.clipboard, vm)
                    }
                    FlyoutKind::Notifications => render_notifications_ctx(
                        &mut ctx,
                        r,
                        ns,
                        nf,
                        &vm.notifications,
                        &vm.muted_notification_apps,
                        pr,
                    ),
                    FlyoutKind::WidgetDetail { kind } => {
                        render_widget_detail_ctx(&mut ctx, r, kind, vm, ag.0, ag.1)
                    }
                    _ => {}
                }
            }
            FlyoutKind::FolderStack { .. } | FlyoutKind::DropShelf | FlyoutKind::QuickWheel => {
                render_extra_flyout(p, r, &self.kind, vm, h, t, dpi, tc, b);
            }
        }
        frame_b.build()
    }
}

#[cfg(test)]
mod tests {
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{render_offscreen_to_png, GpuContext};

    use super::*;
    use crate::calendar_panel::{NODE_CAL_AGENDA_INPUT, NODE_CAL_TODO_INPUT};
    use crate::clipboard_panel::{
        NODE_CLIP_CLEAR_UNPINNED, NODE_CLIP_TAB_LAN_QR, NODE_CLIP_TAB_VAULT,
    };

    #[test]
    fn tray_context_menu_anchors_right_at_clicked_cursor_and_flips_at_edge() {
        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        let vm = ShellViewModel::default();
        let mut f = FlyoutSurface::new();
        f.kind = FlyoutKind::SystemTray;
        f.tray_row_hits.push(TrayRowHit {
            node_id: NodeId(6_000),
            app_key: "tray-steam".into(),
            icon_key: "tray:tray-steam".into(),
            bounds_dip: RectF::new(8.0, 44.0, 294.0, 38.0),
        });

        let act = f
            .handle_right_click(120.0, 62.0, (1400, 700), 1.5)
            .expect("tray right click");
        let UiAction::OpenTrayContextMenu { app_key, anchor } = act else {
            panic!("expected OpenTrayContextMenu");
        };
        assert_eq!(app_key, "tray-steam");
        assert_eq!(anchor, AnchorRectPx::from_point_px(1580, 793));

        let center = f.open_anchored(
            FlyoutKind::TrayContextMenu {
                app_key: "tray-steam".into(),
            },
            AnchorRectPx::from_point_px(900, 400),
            mon,
            DockEdge::Bottom,
            1.0,
            &vm,
        );
        assert_eq!((center.x, center.y), (904, 400));

        let edge = f.open_anchored(
            FlyoutKind::TrayContextMenu {
                app_key: "tray-steam".into(),
            },
            AnchorRectPx::from_point_px(1880, 1040),
            mon,
            DockEdge::Right,
            1.0,
            &vm,
        );
        assert_eq!((edge.right(), edge.bottom()), (1876, 1040));
        assert!(edge.x >= 8 && edge.y >= 8);
    }

    #[test]
    fn clipboard_vault_never_routes_to_notifications() {
        let gpu = GpuContext::new()
            .or_else(|_| GpuContext::new_warp())
            .expect("gpu");
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut atlas = IconAtlas::new();
        let mut tc = TextLayoutCache::new();
        let vm = ShellViewModel::default();
        let mut f = FlyoutSurface::new();
        let mon = PhysicalRect::new(0, 0, 1920, 1080);
        let rect_px = f.open_anchored(
            FlyoutKind::ClipboardVault,
            AnchorRectPx::new(1500, 1016, 1580, 1070),
            mon,
            DockEdge::Bottom,
            1.0,
            &vm,
        );
        assert_eq!(f.kind, FlyoutKind::ClipboardVault);

        let tmp =
            std::env::temp_dir().join(format!("aurora_clip_flyout_{}.png", std::process::id()));
        let mut frame = None;
        render_offscreen_to_png(
            &gpu,
            rect_px.width as u32,
            rect_px.height as u32,
            96.0,
            &tmp,
            |p, w, h| {
                frame = Some(f.render(
                    p,
                    RectF::new(0.0, 0.0, w, h),
                    1.0,
                    1,
                    1,
                    &vm,
                    &theme,
                    &focus,
                    &mut atlas,
                    gpu.device_generation(),
                    &mut tc,
                ));
            },
        )
        .expect("render clipboard vault");
        let _ = std::fs::remove_file(&tmp);
        let frame = frame.expect("frame built");
        assert!(frame.node_by_id(NODE_CLIP_TAB_VAULT).is_some());
        assert!(frame.node_by_id(NODE_CLIP_TAB_LAN_QR).is_some());
        assert!(frame.node_by_id(NODE_CLIP_CLEAR_UNPINNED).is_some());
        assert!(frame.node_by_id(NODE_NOTIF_CLEAR_ALL).is_none());
        assert!(frame.node_by_id(NODE_NOTIF_SEARCH).is_none());
    }

    #[test]
    fn flyout_text_input_hooks_route_turkish_and_drop_focus_cleanly() {
        let vm = ShellViewModel::default();
        let mut f = FlyoutSurface::new();
        let _ = f.open(
            FlyoutKind::CalendarAgenda {
                year: 2026,
                month: 12,
                today: 28,
                selected: 28,
            },
            (600.0, 600.0),
            RectF::new(0.0, 0.0, 1920.0, 1080.0),
            &vm,
        );
        assert!(!f.has_text_focus());
        assert_eq!(
            f.resolve_panel_action(NODE_CAL_AGENDA_INPUT, &vm, (0, 0), 1.0),
            None
        );
        assert!(f.has_text_focus());
        for ch in "Şubat toplantısı".chars() {
            assert!(f.handle_char(ch));
        }
        assert_eq!(
            f.handle_key_down(0x0D, false),
            Some(UiAction::AddAgendaNote {
                date_key: "2026-12-28".into(),
                text: "Şubat toplantısı".into()
            })
        );
        assert!(!f.has_text_focus());

        assert_eq!(
            f.resolve_panel_action(NODE_CAL_TODO_INPUT, &vm, (0, 0), 1.0),
            None
        );
        assert!(f.has_text_focus());
        assert_eq!(f.handle_key_down(0x1B, false), None);
        assert!(!f.has_text_focus());
    }
}
