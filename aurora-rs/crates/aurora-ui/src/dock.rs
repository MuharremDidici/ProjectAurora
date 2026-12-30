//! Pure Native Multi-Monitor Dock state machine, Fitts magnetic magnification springs,
//! `220 ms` WindowHub hover-dwell timer, drag-to-reorder/drop-pinning, 4-zone live Dock
//! widget rendering, and Pinned Folder Stacks.

use std::collections::HashSet;

use aurora_core::{fitts_hover_scale, Spring, SpringPreset, TidyCategory};
use aurora_design::{InteractionState, ThemeSnapshot};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutFrame, LayoutFrameBuilder,
    LayoutNode, NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::UiAction;
pub use crate::dock_events::{
    dispatch_dock_double_click, dispatch_dock_left_click, dispatch_dock_left_click_with_subhit,
    dispatch_dock_middle_click, dispatch_dock_pressed_node_fallback, dispatch_dock_right_click,
    dispatch_dock_wheel, dock_node_id_to_action, resolve_widget_drop_target,
};
pub use crate::dock_layout::{
    compute_dock_layout, has_clock_dock_widget, DockAppSlot, DockBarLayout, DockComputedLayout,
    DockEdge, DockFolderSlot, DockWidgetHitSlot, DockWidgetZone, TidyHeaderSlot, NODE_DOCK_CLOCK,
    NODE_DOCK_CONTROL_CENTER, NODE_DOCK_TRAY_CHEVRON, NODE_DOCK_WIDGET_BASE,
    NODE_FOLDER_STACK_BASE,
};
use crate::dock_paint::{
    arch_has_bespoke_item_frame, draw_architecture_item_chrome, draw_architecture_shell,
    draw_dock_app_item, draw_dock_folder_item, draw_dock_status_cluster, draw_fallback_dock_widget,
};
pub use crate::dock_paint::{
    resolve_empty_dock_double_click, resolve_empty_dock_middle_click, resolve_empty_dock_wheel,
    teams_presence_visual,
};
use crate::focus::FocusManager;
use crate::snapshot::{DockWidgetSlotView, ShellViewModel};

/// Hover dwell delay before opening the live DWM Window Preview Hub (`220 ms`).
pub const DOCK_HOVER_HUB_DELAY_MS: u64 = 220;
/// Pointer movement distance in DIP required before a Dock app icon press promotes into a drag
/// reorder gesture (prevents quick clicks or slight hand jitter from becoming cancelled drags).
pub const APP_DRAG_THRESHOLD_DIP: f32 = 12.0;
/// Horizontal (or vertical on side docks) drag distance in DIP required before a Dock widget
/// transitions from a click into a live drag-to-reorder gesture.
pub const WIDGET_DRAG_THRESHOLD_DIP: f32 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub enum DockDragState {
    Idle,
    ReorderingApp {
        from_index: usize,
        target_index: usize,
        origin_dip: (f32, f32),
        pointer_dip: (f32, f32),
        activated: bool,
    },
    ReorderingWidget {
        widget_id: String,
        origin_zone: DockWidgetZone,
        origin_dip: (f32, f32),
        pointer_dip: (f32, f32),
        target_zone: DockWidgetZone,
        target_order: i32,
        activated: bool,
    },
    DroppingExternalFiles {
        insert_index: usize,
        paths: Vec<String>,
    },
}

/// Per-monitor Pure Native Dock interactive state with analytical closed-form springs
/// and `220 ms` running-app hover-dwell tracking for live Window Preview Hubs.
pub struct DockState {
    pub hovered_node: Option<NodeId>,
    pub pressed_node: Option<NodeId>,
    pub suppress_next_left_up: bool,
    pub pointer_dip: Option<(f32, f32)>,
    pub drag: DockDragState,
    pub collapsed_tidy: HashSet<TidyCategory>,
    pub auto_hide_spring: Spring,
    item_scales: Vec<Spring>,
    pub pulse_phase: f32,
    pub hovered_app_group: Option<String>,
    pub hover_hub_due_ms: Option<u64>,
    pub(crate) hovered_app_rect: Option<RectF>,
    pub(crate) hover_hub_emitted_group: Option<String>,
}

impl Default for DockState {
    fn default() -> Self {
        Self::new()
    }
}

impl DockState {
    pub fn new() -> Self {
        Self {
            hovered_node: None,
            pressed_node: None,
            suppress_next_left_up: false,
            pointer_dip: None,
            drag: DockDragState::Idle,
            collapsed_tidy: HashSet::new(),
            auto_hide_spring: Spring::from_preset(1.0, SpringPreset::GentleSettle),
            item_scales: Vec::new(),
            pulse_phase: 0.0,
            hovered_app_group: None,
            hover_hub_due_ms: None,
            hovered_app_rect: None,
            hover_hub_emitted_group: None,
        }
    }

    pub fn set_pointer(&mut self, pos: Option<(f32, f32)>) {
        self.pointer_dip = pos;
        if pos.is_none() {
            self.hovered_node = None;
            self.pressed_node = None;
            self.suppress_next_left_up = false;
            self.clear_hover_hub();
        }
    }

    pub fn toggle_tidy_category(&mut self, cat: TidyCategory) -> bool {
        if self.collapsed_tidy.remove(&cat) {
            false
        } else {
            self.collapsed_tidy.insert(cat);
            true
        }
    }

    pub fn is_widget_drag_active(&self) -> bool {
        matches!(
            self.drag,
            DockDragState::ReorderingWidget {
                activated: true,
                ..
            }
        )
    }

    pub fn finish_widget_drag(&mut self) -> Option<UiAction> {
        matches!(self.drag, DockDragState::ReorderingWidget { .. })
            .then(|| self.finish_drag())
            .flatten()
    }

    pub fn step_springs(
        &mut self,
        dt: f32,
        reduced: bool,
        lay: &DockComputedLayout,
        mag: i32,
    ) -> bool {
        if self.item_scales.len() != lay.app_slots.len() {
            self.item_scales.resize(
                lay.app_slots.len(),
                Spring::from_preset(1.0, SpringPreset::MagneticFollow),
            );
        }
        let strength = (mag.clamp(0, 80) as f32) / 80.0;
        let vert = lay.edge.is_vertical();
        let max_o = lay.shell_rect.h.max(lay.shell_rect.w).min(78.0);
        let mut anim = self.auto_hide_spring.step_with_motion(dt, reduced);
        for (i, s) in lay.app_slots.iter().enumerate() {
            let tgt = self.pointer_dip.map_or(1.0, |(px, py)| {
                let (ax, c, o) = if vert {
                    (
                        py,
                        s.base_rect.center_y(),
                        (px - s.base_rect.center_x()).abs(),
                    )
                } else {
                    (
                        px,
                        s.base_rect.center_x(),
                        (py - s.base_rect.center_y()).abs(),
                    )
                };
                if o <= max_o {
                    fitts_hover_scale(ax, c, 92.0, strength, false)
                } else {
                    1.0
                }
            });
            if let Some(sp) = self.item_scales.get_mut(i) {
                sp.set_target(tgt);
                anim |= sp.step_with_motion(dt, reduced);
            }
        }
        if !reduced {
            self.pulse_phase = (self.pulse_phase + dt * 3.0) % std::f32::consts::TAU;
        }
        anim
    }

    pub fn current_item_scale(&self, idx: usize) -> f32 {
        self.item_scales
            .get(idx)
            .map(|s| s.value.clamp(1.0, 1.24))
            .unwrap_or(1.0)
    }

    pub fn spring_velocities(&self) -> Vec<f32> {
        let mut v = Vec::with_capacity(self.item_scales.len() + 1);
        v.push(self.auto_hide_spring.velocity);
        v.extend(self.item_scales.iter().map(|s| s.velocity));
        v
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_dock(
    p: &Painter<'_>,
    vp: RectF,
    dpi: f32,
    rev: u64,
    tok: u64,
    vm: &ShellViewModel,
    state: &DockState,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    dev_gen: u64,
    tc: &mut TextLayoutCache,
) -> (LayoutFrame, DockComputedLayout) {
    render_dock_with_widgets(
        p,
        vp,
        dpi,
        rev,
        tok,
        vm,
        state,
        t,
        focus,
        atlas,
        dev_gen,
        tc,
        |pr, r, sl, c| {
            draw_fallback_dock_widget(pr, r, sl, vm, t, dpi, c);
        },
    )
}

/// Renders the complete Pure Native Dock including 4-zone live Dock widgets and Folder Stacks.
#[allow(clippy::too_many_arguments)]
pub fn render_dock_with_widgets<F>(
    p: &Painter<'_>,
    vp: RectF,
    dpi: f32,
    rev: u64,
    tok: u64,
    vm: &ShellViewModel,
    st: &DockState,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    dev_gen: u64,
    tc: &mut TextLayoutCache,
    mut paint_widget: F,
) -> (LayoutFrame, DockComputedLayout)
where
    F: FnMut(&Painter<'_>, RectF, &DockWidgetSlotView, &mut TextLayoutCache),
{
    render_dock_with_widgets_and_atlas(
        p,
        vp,
        dpi,
        rev,
        tok,
        vm,
        st,
        t,
        focus,
        atlas,
        dev_gen,
        tc,
        |pr, r, sl, _atlas, _gen, c| paint_widget(pr, r, sl, c),
    )
}

/// Renders the complete Pure Native Dock, passing `&mut IconAtlas` and `dev_gen` cleanly into the
/// 4-zone Dock widget painter closure (enabling live GSMTC `__media_art__` album covers!).
#[allow(clippy::too_many_arguments)]
pub fn render_dock_with_widgets_and_atlas<F>(
    p: &Painter<'_>,
    vp: RectF,
    dpi: f32,
    rev: u64,
    tok: u64,
    vm: &ShellViewModel,
    st: &DockState,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    dev_gen: u64,
    tc: &mut TextLayoutCache,
    mut paint_widget: F,
) -> (LayoutFrame, DockComputedLayout)
where
    F: FnMut(&Painter<'_>, RectF, &DockWidgetSlotView, &mut IconAtlas, u64, &mut TextLayoutCache),
{
    let lay = compute_dock_layout(vp, vm, st);
    let mut b = LayoutFrame::builder(rev, tok, vp, dpi);
    for &z in &lay.zone_rects {
        b.push_opaque_shell(z);
    }

    let inside = st.pointer_dip.is_some_and(|(x, y)| lay.is_on_shell(x, y));
    draw_architecture_shell(p, &lay, &vm.preferences, t, dpi, inside);

    let bespoke = arch_has_bespoke_item_frame(lay.style.id);
    let res =
        |nid, sel| focus.resolve_state(nid, st.hovered_node, st.pressed_node, sel, false, false);
    for (nid, r, ico, lbl, ord) in [
        (NodeId(100), lay.start_rect, IconKind::Grid, "Başlat", 1),
        (
            NodeId(101),
            lay.search_rect,
            IconKind::Search,
            "OmniSearch",
            2,
        ),
    ] {
        let ist = res(nid, false);
        let hov = matches!(ist, InteractionState::Hover | InteractionState::Pressed);
        draw_architecture_item_chrome(p, lay.style.id, r, hov, false, t);
        let ink = if bespoke && ist == InteractionState::Default {
            t.text_primary
        } else {
            p.draw_interaction_frame(r, (r.w * 0.28).clamp(8.0, 14.0), ist, false, t)
                .ink
        };
        let col = if nid == NodeId(100) {
            t.accent_primary
        } else {
            ink
        };
        p.draw_icon(
            ico,
            r.center_x(),
            r.center_y(),
            (r.w * 0.46).clamp(13.0, 26.0),
            col,
        );
        push_btn(
            &mut b,
            nid,
            r,
            (2, Some(ord), focus.focused() == Some(nid), tok),
            lbl,
        );
    }

    for (wi, ws) in lay.widget_slots.iter().enumerate() {
        let ist = res(ws.node_id, false);
        if ist != InteractionState::Default {
            let _ = p.draw_interaction_frame(ws.bounds, 10.0, ist, false, t);
        }
        if let Some(sv) = vm.dock_widget_slots.get(ws.slot_index) {
            p.push_clip(ws.bounds);
            paint_widget(p, ws.bounds, sv, atlas, dev_gen, tc);
            p.pop_clip();
        }
        let foc = focus.focused() == Some(ws.node_id);
        push_btn(
            &mut b,
            ws.node_id,
            ws.bounds,
            (3, Some(400 + wi as u32), foc, tok),
            &ws.kind,
        );
    }

    for h in &lay.tidy_headers {
        let ist = res(h.node_id, !h.collapsed);
        let sty = p.draw_interaction_frame(h.rect, 7.0, ist, false, t);
        let txt = format!("{}", h.count);
        let role = aurora_design::TypeRole::MicroBadge;
        p.draw_text_role(
            &txt,
            h.rect,
            role,
            sty.ink,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
        let a11y = A11yNode::new(A11yRole::ToggleButton, h.category.label_tr(), tok).with_state(
            A11yState {
                expanded: !h.collapsed,
                ..Default::default()
            },
        );
        let tip = Some(h.category.label_tr().into());
        b.push_node(LayoutNode {
            id: h.node_id,
            bounds: h.rect,
            clip: None,
            z_index: 2,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(h.node_id.0),
            a11y,
            tooltip: tip,
        });
    }

    for (idx, slot) in lay.app_slots.iter().enumerate() {
        if let Some(app) = vm.dock_apps.get(slot.app_index) {
            let ord = 10 + idx as u32;
            draw_dock_app_item(
                p, &lay, slot, app, vm, st, t, focus, atlas, dev_gen, dpi, tc, &mut b, ord,
            );
        }
    }
    for (fi, fld) in lay.folder_slots.iter().enumerate() {
        draw_dock_folder_item(p, &lay, fld, st, t, focus, tok, &mut b, 300 + fi as u32);
    }
    if vm.preferences.effective_show_dock_status() {
        draw_dock_status_cluster(p, &lay, vm, st, t, focus, dpi, tc, &mut b);
    }
    if let DockDragState::ReorderingWidget {
        ref widget_id,
        pointer_dip,
        activated: true,
        ..
    } = st.drag
    {
        if let Some(ws) = lay.widget_slots.iter().find(|w| &w.widget_id == widget_id) {
            p.stroke_rounded_rect(ws.bounds, 8.0, t.accent_primary, 1.8, true);
        }
        let sr = lay.shell_rect;
        let bar = if lay.edge.is_vertical() {
            RectF::new(
                sr.x + 6.0,
                pointer_dip.1.clamp(sr.y + 6.0, sr.bottom() - 6.0) - 1.5,
                sr.w - 12.0,
                3.0,
            )
        } else {
            RectF::new(
                pointer_dip.0.clamp(sr.x + 6.0, sr.right() - 6.0) - 1.5,
                sr.y + 6.0,
                3.0,
                sr.h - 12.0,
            )
        };
        p.fill_rounded_rect(bar, 1.5, t.accent_primary);
    }
    (b.build(), lay)
}

fn push_btn(
    b: &mut LayoutFrameBuilder,
    id: NodeId,
    bounds: RectF,
    meta: (i32, Option<u32>, bool, u64),
    lbl: &str,
) {
    let (z_index, focus_order, focused, tok) = meta;
    let a11y = A11yNode::new(A11yRole::Button, lbl, tok).with_state(A11yState {
        focused,
        ..Default::default()
    });
    b.push_node(LayoutNode {
        id,
        bounds,
        clip: None,
        z_index,
        interactive: true,
        focusable: true,
        focus_order,
        action: HitAction::Invoke(id.0),
        a11y,
        tooltip: Some(lbl.into()),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{DockAppView, DockFolderView, DockWidgetSlotView};
    use aurora_core::{AppWindowEntry, DockAppGroup};
    use aurora_design::DockStyleSpec;
    use aurora_win32::AppPresenceStatus;

    fn sample_vm() -> ShellViewModel {
        let mut vm = ShellViewModel::default();
        for (i, name) in ["Terminal", "VS Code", "Edge", "Teams", "Spotify"]
            .iter()
            .enumerate()
        {
            vm.dock_apps.push(DockAppView {
                group: DockAppGroup {
                    group_key: format!("app-{i}"),
                    display_name: (*name).into(),
                    executable_path: format!("{name}.exe"),
                    is_pinned: i < 2,
                    pin_id: (i < 2).then(|| format!("pin-{i}")),
                    has_active: i == 1,
                    needs_attention: false,
                    progress_percent: None,
                    aumid: None,
                    audio_pid: (i == 4).then_some(9001),
                    audio_volume: (i == 4).then_some(78),
                    audio_muted: false,
                    windows: if i == 1 {
                        vec![AppWindowEntry {
                            hwnd: 4242,
                            process_id: 2000,
                            process_name: "code.exe".into(),
                            executable_path: "code.exe".into(),
                            title: "Aurora".into(),
                            monitor_device_id: "DISPLAY1".into(),
                            is_active: true,
                            is_minimized: false,
                            is_top_most: false,
                            needs_attention: false,
                            progress_percent: None,
                            aumid: None,
                        }]
                    } else {
                        vec![]
                    },
                },
                icon_key: format!("ico-{i}"),
                icon_look_override: None,
                unread: Default::default(),
                presence: (i == 3).then_some(AppPresenceStatus::InCall),
                has_jump_list: true,
            });
        }
        vm
    }

    #[test]
    fn all_21_dock_styles_3_edges_3_bar_layouts_and_4_zone_widgets_never_overlap() {
        let mut vm = sample_vm();
        vm.dock_widget_slots = vec![
            DockWidgetSlotView {
                id: "w-fl".into(),
                kind: "weather".into(),
                zone: "far-left".into(),
                width_dip: 88.0,
                variant: "default".into(),
            },
            DockWidgetSlotView {
                id: "w-al".into(),
                kind: "media".into(),
                zone: "apps-left".into(),
                width_dip: 112.0,
                variant: "default".into(),
            },
            DockWidgetSlotView {
                id: "w-ar".into(),
                kind: "system".into(),
                zone: "apps-right".into(),
                width_dip: 92.0,
                variant: "default".into(),
            },
            DockWidgetSlotView {
                id: "w-fr".into(),
                kind: "battery".into(),
                zone: "far-right".into(),
                width_dip: 72.0,
                variant: "default".into(),
            },
        ];
        vm.dock_folders = vec![DockFolderView {
            path: r"C:\Users\Demo\Downloads".into(),
            label: "İndirilenler".into(),
        }];
        let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
        for style in DockStyleSpec::all() {
            vm.preferences.shell_architecture = style.id.to_string();
            for layout_mode in ["Split3Zone", "Unified", "FullWidth"] {
                vm.preferences.dock_bar_layout = layout_mode.into();
                let lay = compute_dock_layout(vp, &vm, &DockState::new());
                assert_eq!(lay.style.id, style.id);
                assert_eq!(lay.app_slots.len(), 5);
                assert_eq!(lay.widget_slots.len(), 4);
                assert_eq!(lay.folder_slots.len(), 1);
                if layout_mode == "FullWidth" {
                    assert_eq!(lay.shell_rect.w, vp.w);
                    assert_eq!(lay.zone_rects.len(), 1);
                } else if layout_mode == "Unified" {
                    assert_eq!(lay.zone_rects.len(), 1);
                    assert!(!lay.divider_positions.is_empty());
                } else {
                    assert!(lay.zone_rects.len() >= 2);
                }
                let fl = lay
                    .widget_slots
                    .iter()
                    .find(|w| w.widget_id == "w-fl")
                    .unwrap();
                let al = lay
                    .widget_slots
                    .iter()
                    .find(|w| w.widget_id == "w-al")
                    .unwrap();
                let ar = lay
                    .widget_slots
                    .iter()
                    .find(|w| w.widget_id == "w-ar")
                    .unwrap();
                let fr = lay
                    .widget_slots
                    .iter()
                    .find(|w| w.widget_id == "w-fr")
                    .unwrap();
                assert!(fl.bounds.right() <= lay.start_rect.x + 0.5);
                assert!(lay.search_rect.right() <= al.bounds.x + 0.5);
                assert!(al.bounds.right() <= lay.app_slots[0].base_rect.x + 0.5);
                assert!(lay.app_slots[4].base_rect.right() <= lay.folder_slots[0].rect.x + 0.5);
                assert!(lay.folder_slots[0].rect.right() <= ar.bounds.x + 0.5);
                assert!(ar.bounds.right() <= lay.status_rect.x + 0.5);
                assert!(lay.status_rect.right() <= fr.bounds.x + 0.5);
            }
        }
    }

    #[test]
    fn hover_dwell_220ms_arms_and_emits_window_hub_only_for_running_apps() {
        let vm = sample_vm();
        let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
        let mut state = DockState::new();
        let lay = compute_dock_layout(vp, &vm, &state);
        state.hovered_node = Some(lay.app_slots[0].node_id);
        state.update_hover_hub(&lay, &vm, 1_000);
        assert!(state.hover_hub_due_ms.is_none());

        state.hovered_node = Some(lay.app_slots[1].node_id);
        state.update_hover_hub(&lay, &vm, 2_000);
        assert_eq!(state.hovered_app_group.as_deref(), Some("app-1"));
        assert_eq!(
            state.hover_hub_due_ms,
            Some(2_000 + DOCK_HOVER_HUB_DELAY_MS)
        );
        assert_eq!(state.next_hover_hub_wait_ms(2_100), Some(120));
        assert!(state.poll_hover_hub(2_150, (0, 820), 1.0).is_none());
        let act = state.poll_hover_hub(2_220, (0, 820), 1.0);
        assert!(
            matches!(act, Some(UiAction::OpenWindowHub { ref group_key, anchor: Some(_) }) if group_key == "app-1")
        );
        assert!(state.poll_hover_hub(2_500, (0, 820), 1.0).is_none());
    }

    #[test]
    fn smart_tidy_drag_reorder_and_empty_gestures_work() {
        let mut vm = sample_vm();
        vm.preferences.smart_tidy_enabled = true;
        let mut state = DockState::new();
        let vp = RectF::new(0.0, 0.0, 1280.0, 800.0);
        let lay = compute_dock_layout(vp, &vm, &state);
        assert!(!lay.tidy_headers.is_empty());
        state.toggle_tidy_category(TidyCategory::Web);
        assert!(compute_dock_layout(vp, &vm, &state).app_slots.len() < lay.app_slots.len());
        state.begin_app_drag(0, (100.0, 760.0));
        // Micro-movement < APP_DRAG_THRESHOLD_DIP (12 DIP) MUST NOT promote a click into a drag!
        state.update_drag((108.0, 760.0), &lay.app_slots, false);
        assert_eq!(state.finish_drag(), None);

        state.begin_app_drag(0, (100.0, 760.0));
        state.update_drag(
            (lay.app_slots[3].base_rect.center_x(), 760.0),
            &lay.app_slots,
            false,
        );
        assert_eq!(
            state.finish_drag(),
            Some(UiAction::ReorderDockApp {
                from_index: 0,
                to_index: 3
            })
        );
        assert!(resolve_empty_dock_wheel(&vm.preferences, 120).is_some());
        assert!(resolve_empty_dock_double_click(&vm.preferences).is_some());
        assert!(resolve_empty_dock_middle_click(&vm.preferences).is_some());
    }

    #[test]
    fn clock_dock_widget_deduplicates_builtin_status_clock() {
        let mut vm = sample_vm();
        let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
        let lay_without = compute_dock_layout(vp, &vm, &DockState::new());
        assert!(!lay_without.status_tray_only);
        assert!(lay_without.status_rect.w >= 120.0);

        vm.dock_widget_slots.push(DockWidgetSlotView {
            id: "dw-clock".into(),
            kind: "clock".into(),
            zone: "far-right".into(),
            width_dip: 88.0,
            variant: "seconds".into(),
        });
        let lay_with = compute_dock_layout(vp, &vm, &DockState::new());
        assert!(lay_with.status_tray_only);
        assert!(lay_with.clock_rect.is_empty());
        assert!(!lay_with.tray_chevron_rect.is_empty());
        assert!(!lay_with.control_center_rect.is_empty());
        assert!(lay_with.status_rect.w <= 140.0);
        assert!(lay_with.status_rect.w >= 126.0);
    }

    #[test]
    fn dock_widget_drag_reorder_across_all_4_zones_respects_10_dip_threshold() {
        let mut vm = sample_vm();
        vm.dock_widget_slots = vec![
            DockWidgetSlotView {
                id: "w-fl".into(),
                kind: "weather".into(),
                zone: "far-left".into(),
                width_dip: 84.0,
                variant: "default".into(),
            },
            DockWidgetSlotView {
                id: "w-ar1".into(),
                kind: "volume-slider".into(),
                zone: "apps-right".into(),
                width_dip: 96.0,
                variant: "default".into(),
            },
            DockWidgetSlotView {
                id: "w-ar2".into(),
                kind: "brightness-slider".into(),
                zone: "apps-right".into(),
                width_dip: 96.0,
                variant: "default".into(),
            },
        ];
        let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
        let mut state = DockState::new();
        let lay = compute_dock_layout(vp, &vm, &state);
        let ar1 = lay
            .widget_slots
            .iter()
            .find(|w| w.widget_id == "w-ar1")
            .unwrap();
        let cy = ar1.bounds.center_y();

        // Movement < 10 DIP cancels cleanly -> returns None so click-seek still fires
        state.begin_widget_drag(
            "w-ar1",
            DockWidgetZone::AppsRight,
            (ar1.bounds.center_x(), cy),
        );
        assert!(!state.update_widget_drag((ar1.bounds.center_x() + 6.0, cy), &lay));
        assert!(!state.is_widget_drag_active());
        assert_eq!(state.finish_widget_drag(), None);

        // Dragging >= 10 DIP across every zone emits ReorderDockWidget with exact zone & order
        let fl = lay
            .widget_slots
            .iter()
            .find(|w| w.widget_id == "w-fl")
            .unwrap();
        // Before `w-fl` in `far-left` -> order 0
        state.begin_widget_drag(
            "w-ar1",
            DockWidgetZone::AppsRight,
            (ar1.bounds.center_x(), cy),
        );
        assert!(state.update_widget_drag((fl.bounds.x - 8.0, cy), &lay));
        assert_eq!(
            state.finish_widget_drag(),
            Some(UiAction::ReorderDockWidget {
                widget_id: "w-ar1".into(),
                target_zone: "far-left".into(),
                target_order: 0,
            })
        );
        // After `w-fl` in `far-left` -> order 1
        state.begin_widget_drag(
            "w-ar1",
            DockWidgetZone::AppsRight,
            (ar1.bounds.center_x(), cy),
        );
        assert!(state.update_widget_drag((lay.start_rect.x - 10.0, cy), &lay));
        assert_eq!(
            state.finish_widget_drag(),
            Some(UiAction::ReorderDockWidget {
                widget_id: "w-ar1".into(),
                target_zone: "far-left".into(),
                target_order: 1,
            })
        );

        let apps_left_x = lay.search_rect.right() + 6.0;
        state.begin_widget_drag(
            "w-ar1",
            DockWidgetZone::AppsRight,
            (ar1.bounds.center_x(), cy),
        );
        assert!(state.update_widget_drag((apps_left_x, cy), &lay));
        assert_eq!(
            state.finish_drag(),
            Some(UiAction::ReorderDockWidget {
                widget_id: "w-ar1".into(),
                target_zone: "apps-left".into(),
                target_order: 0,
            })
        );

        // Within-zone reorder in `apps-right` (drag `w-ar1` past `w-ar2` -> order 1)
        let ar2 = lay
            .widget_slots
            .iter()
            .find(|w| w.widget_id == "w-ar2")
            .unwrap();
        state.begin_widget_drag(
            "w-ar1",
            DockWidgetZone::AppsRight,
            (ar1.bounds.center_x(), cy),
        );
        assert!(state.update_widget_drag((ar2.bounds.right() - 2.0, cy), &lay));
        assert_eq!(
            state.finish_drag(),
            Some(UiAction::ReorderDockWidget {
                widget_id: "w-ar1".into(),
                target_zone: "apps-right".into(),
                target_order: 1,
            })
        );

        let far_right_x = lay.status_rect.right() + 20.0;
        state.begin_widget_drag(
            "w-ar1",
            DockWidgetZone::AppsRight,
            (ar1.bounds.center_x(), cy),
        );
        assert!(state.update_widget_drag((far_right_x, cy), &lay));
        assert_eq!(
            state.finish_drag(),
            Some(UiAction::ReorderDockWidget {
                widget_id: "w-ar1".into(),
                target_zone: "far-right".into(),
                target_order: 0,
            })
        );
    }
}
