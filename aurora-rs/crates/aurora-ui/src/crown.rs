//! Pure Native **Dynamic Island / Aurora Crown** unified `IslandViewMode` state machine,
//! 4-tab Control Deck (`Canlı Sahne` · `Süper Raf` · `Araçlar` · `Telemetri`), true textless
//! `stealth-horizon` top-edge hairline, 5 idle modes, 3 visibility modes, and `Spring2D` morpher.

use aurora_core::{Spring2D, SpringConfig, SystemMetricsSnapshot};
use aurora_design::{IslandSilhouetteShape, IslandStyleSpec, ThemeSnapshot};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, LayoutFrame, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextLayoutCache,
};

use crate::actions::DropActionZone;
use crate::crown_control_center::render_expanded_control_center;
use crate::crown_drop_paint::draw_drop_3zone_hover_bar;
pub use crate::crown_hit::{
    drop_zone_at_x, is_convertible_image_path, CrownTab, DROP_IMAGE_FORMATS,
    DROP_IMAGE_FORMAT_LABELS, NODE_CROWN_DROP_DISMISS, NODE_CROWN_DROP_FMT_BASE,
    NODE_CROWN_DROP_ZONE_CONVERT, NODE_CROWN_DROP_ZONE_QR, NODE_CROWN_DROP_ZONE_SHELF,
};
use crate::crown_hover::push_top_hover_bridge_node;
pub use crate::crown_hover::{
    is_point_inside_crown_hover_area, CROWN_BOUNDS_SETTLE_GUARD_MS, CROWN_HOVER_OPEN_DELAY_MS,
    CROWN_LEAVE_COLLAPSE_GRACE_MS, NODE_CROWN_TOP_HOVER_BRIDGE,
};
pub use crate::crown_paint::draw_collapsed_silhouette;
use crate::crown_paint::{
    draw_bt_popin_content, draw_collapsed_ambient_content, draw_collapsed_silhouette_with_mode,
    draw_stealth_hairline,
};
pub use crate::crown_shelf::{
    NODE_CROWN_SHELF_CLEAR, NODE_CROWN_SHELF_ROW_BASE, NODE_CROWN_SHELF_ROW_STRIDE,
};
pub use crate::crown_tabs_b::{crown_node_action, NODE_CROWN_TAB_BASE};
use crate::focus::FocusManager;
use crate::snapshot::ShellViewModel;

pub const CROWN_EXPANDED_CONTENT_MIN_HEIGHT_DIP: f32 = 130.0;
const CROWN_EXPANDED_HWND_KEEP_HEIGHT_DIP: f32 = 70.0;
const CROWN_MORPH_SPRING: SpringConfig = SpringConfig::from_frequency_damping(32.0, 1.0, 0.4);
pub const STEALTH_HAIRLINE_WIDTH_DIP: f32 = 148.0;
pub const STEALTH_HAIRLINE_HEIGHT_DIP: f32 = 4.5;
pub const STEALTH_HAIRLINE_SHELL_HEIGHT_DIP: f32 = 5.0;
pub const STEALTH_HAIRLINE_Y_DIP: f32 = 2.0;
pub const STEALTH_HOVER_WIDTH_DIP: f32 = 188.0;
pub const STEALTH_HOVER_HEIGHT_DIP: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IslandViewMode {
    Hidden,
    IdleAmbient,
    CompactAlert,
    BluetoothPopIn,
    ToastMorph,
    DropAirDrop,
    ExpandedControl,
    MaximizedDetail,
}

impl IslandViewMode {
    pub const fn is_expanded(self) -> bool {
        matches!(self, Self::ExpandedControl | Self::MaximizedDetail)
    }
    pub const fn is_alert(self) -> bool {
        matches!(
            self,
            Self::CompactAlert | Self::BluetoothPopIn | Self::ToastMorph | Self::DropAirDrop
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IslandIdleMode {
    MediaAmbient,
    AutoStealth,
    GlanceWeather,
    SystemPulse,
    MinimalBrand,
}

impl IslandIdleMode {
    pub fn from_pref(s: &str) -> Self {
        match s {
            "auto-stealth" => Self::AutoStealth,
            "glance-weather" => Self::GlanceWeather,
            "system-pulse" => Self::SystemPulse,
            "minimal-brand" => Self::MinimalBrand,
            _ => Self::MediaAmbient,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CrownVisibilityMode {
    Dynamic,
    AlertsOnly,
    Hidden,
}

impl CrownVisibilityMode {
    pub fn from_pref(s: &str) -> Self {
        match s {
            "AlertsOnly" => Self::AlertsOnly,
            "Hidden" => Self::Hidden,
            _ => Self::Dynamic,
        }
    }
}

pub type CrownController = CrownState;

pub struct CrownState {
    pub mode: IslandViewMode,
    pub active_tab: CrownTab,
    /// Now Playing visual stage mode inside `Canlı Sahne`: `0 = Vinyl`, `1 = Halo`, `2 = Horizon`.
    pub media_stage_mode: u8,
    pub user_expanded: bool,
    pub user_maximized: bool,
    pub hover_open_enabled: bool,
    pub pointer_inside: bool,
    pub dragging_slider: bool,
    /// True while external files or folders are being dragged over the Dynamic Island.
    pub drag_hover_active: bool,
    /// Highlighted 3-option drop zone while dragging over the Dynamic Island.
    pub drag_hover_zone: Option<DropActionZone>,
    /// Dropped paths staged for the interactive 3-option Drop Chooser (`State B`).
    pub pending_drop_paths: Vec<String>,
    /// True while the interactive 3-option Drop Chooser is open inside the Expanded Island.
    pub drop_chooser_open: bool,
    pub hovered_node: Option<NodeId>,
    pub pressed_node: Option<NodeId>,
    pub size_spring: Spring2D,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub net_history: Vec<f32>,
    pub(crate) hover_enter_since_ms: Option<u64>,
    pub(crate) leave_collapse_at_ms: Option<u64>,
    pub(crate) bounds_settle_until_ms: u64,
    pub(crate) suppress_hover_reopen_until_leave: bool,
}

impl Default for CrownState {
    fn default() -> Self {
        Self::new()
    }
}

impl CrownState {
    pub fn new() -> Self {
        let def = IslandStyleSpec::by_id("liquid-pill");
        Self {
            mode: IslandViewMode::IdleAmbient,
            active_tab: CrownTab::LiveStage,
            media_stage_mode: 0,
            user_expanded: false,
            user_maximized: false,
            hover_open_enabled: true,
            pointer_inside: false,
            dragging_slider: false,
            drag_hover_active: false,
            drag_hover_zone: None,
            pending_drop_paths: Vec::new(),
            drop_chooser_open: false,
            hovered_node: None,
            pressed_node: None,
            size_spring: Spring2D::new(
                def.collapsed_width_dip,
                def.collapsed_height_dip,
                CROWN_MORPH_SPRING,
            ),
            cpu_history: Vec::with_capacity(16),
            ram_history: Vec::with_capacity(16),
            net_history: Vec::with_capacity(16),
            hover_enter_since_ms: None,
            leave_collapse_at_ms: None,
            bounds_settle_until_ms: 0,
            suppress_hover_reopen_until_leave: false,
        }
    }

    pub fn set_active_tab(&mut self, tab: CrownTab) {
        self.active_tab = tab;
    }
    pub fn set_media_stage_mode(&mut self, mode: u8) {
        self.media_stage_mode = mode % 3;
    }
    /// Handles Crown-local UI toggles that do not require shell-side side effects.
    pub fn handle_local_click(&mut self, nid: NodeId) -> bool {
        let base = crate::crown_media_stage::NODE_CROWN_MEDIA_MODE_BASE;
        if (base..base + 3).contains(&nid.0) {
            self.set_media_stage_mode((nid.0 - base) as u8);
            return true;
        }
        false
    }
    pub fn record_metrics(&mut self, m: &SystemMetricsSnapshot) {
        push_ring(&mut self.cpu_history, m.cpu_percent.clamp(0.0, 100.0));
        push_ring(&mut self.ram_history, m.ram_percent.clamp(0.0, 100.0));
        push_ring(
            &mut self.net_history,
            (m.net_down_mbps + m.net_up_mbps).max(0.0),
        );
    }
    pub fn set_expanded(&mut self, expanded: bool) {
        self.user_expanded = expanded;
        self.leave_collapse_at_ms = None;
        if !expanded {
            self.user_maximized = false;
        } else {
            self.hover_enter_since_ms = None;
        }
    }
    pub fn toggle_expanded(&mut self) -> bool {
        let next = !self.user_expanded;
        self.set_expanded(next);
        next
    }
    pub fn resolve_view_mode(&mut self, vm: &ShellViewModel) -> IslandViewMode {
        let vis = CrownVisibilityMode::from_pref(vm.preferences.effective_crown_visibility_mode());
        let idle = IslandIdleMode::from_pref(vm.preferences.effective_island_idle_mode());
        let priv_on = vm.preferences.island_privacy_guard
            && (vm.privacy.camera_active || vm.privacy.mic_active);
        self.mode = if vis == CrownVisibilityMode::Hidden {
            IslandViewMode::Hidden
        } else if self.user_maximized {
            IslandViewMode::MaximizedDetail
        } else if self.user_expanded || self.drop_chooser_open || vm.preferences.crown_pinned {
            IslandViewMode::ExpandedControl
        } else if self.drag_hover_active {
            IslandViewMode::DropAirDrop
        } else if vm.preferences.island_bt_popin && vm.active_bt_popin.is_some() {
            IslandViewMode::BluetoothPopIn
        } else if vm.active_island_toast.is_some() {
            IslandViewMode::ToastMorph
        } else if priv_on {
            IslandViewMode::CompactAlert
        } else if vis == CrownVisibilityMode::AlertsOnly
            || (idle == IslandIdleMode::AutoStealth && !vm.media.has_session)
        {
            IslandViewMode::Hidden
        } else {
            IslandViewMode::IdleAmbient
        };
        self.mode
    }

    pub fn target_size_dip(spec: &IslandStyleSpec, mode: IslandViewMode) -> (f32, f32) {
        Self::target_size_dip_with_prefs(
            spec,
            mode,
            &aurora_core::ShellRuntimePreferences::default(),
        )
    }

    pub fn target_size_dip_with_prefs(
        spec: &IslandStyleSpec,
        mode: IslandViewMode,
        prefs: &aurora_core::ShellRuntimePreferences,
    ) -> (f32, f32) {
        match mode {
            IslandViewMode::Hidden => (0.0, 0.0),
            IslandViewMode::IdleAmbient if spec.shape == IslandSilhouetteShape::EdgeHairline => (
                STEALTH_HAIRLINE_WIDTH_DIP,
                STEALTH_HAIRLINE_SHELL_HEIGHT_DIP,
            ),
            IslandViewMode::IdleAmbient => (spec.collapsed_width_dip, spec.collapsed_height_dip),
            IslandViewMode::CompactAlert => (
                (spec.collapsed_width_dip + 36.0).max(360.0),
                spec.collapsed_height_dip.max(40.0),
            ),
            IslandViewMode::BluetoothPopIn => (392.0, 56.0),
            IslandViewMode::ToastMorph => {
                crate::crown_toast_styles::NotificationToastStyle::from_pref(
                    prefs.effective_notification_toast_style(),
                )
                .size_dip()
            }
            IslandViewMode::DropAirDrop => (436.0, 62.0),
            IslandViewMode::ExpandedControl => (spec.expanded_width_dip, spec.expanded_height_dip),
            IslandViewMode::MaximizedDetail => (
                spec.expanded_width_dip + 64.0,
                spec.expanded_height_dip + 68.0,
            ),
        }
    }

    pub fn needs_expanded_hwnd(&self, vm: &ShellViewModel) -> bool {
        if CrownVisibilityMode::from_pref(vm.preferences.effective_crown_visibility_mode())
            == CrownVisibilityMode::Hidden
        {
            return false;
        }
        self.user_expanded
            || self.user_maximized
            || self.drop_chooser_open
            || vm.preferences.crown_pinned
            || (!self.size_spring.is_settled()
                && self.size_spring.y.value > CROWN_EXPANDED_HWND_KEEP_HEIGHT_DIP)
    }

    pub fn step_springs(&mut self, dt_sec: f32, vm: &ShellViewModel, reduced_motion: bool) -> bool {
        let spec = IslandStyleSpec::by_id(vm.preferences.effective_island_style());
        let mode = self.resolve_view_mode(vm);
        let (tw, th) = Self::target_size_dip_with_prefs(spec, mode, &vm.preferences);
        self.size_spring.set_target(tw, th);
        self.size_spring.step_with_motion(dt_sec, reduced_motion)
    }
}

fn push_ring(buf: &mut Vec<f32>, v: f32) {
    if buf.len() >= 16 {
        buf.remove(0);
    }
    buf.push(v);
}

#[inline]
pub(crate) fn is_stealth_hairline_collapsed(spec: &IslandStyleSpec, mode: IslandViewMode) -> bool {
    spec.shape == IslandSilhouetteShape::EdgeHairline && !mode.is_expanded() && !mode.is_alert()
}

pub(crate) fn effective_top_margin_dip(spec: &IslandStyleSpec) -> f32 {
    if spec.shape == IslandSilhouetteShape::TopNotch {
        0.0
    } else {
        spec.top_margin_dip.max(8.0)
    }
}

/// Returns the seamless invisible top-edge hover corridor bridging `y = 0.0` down into the top
/// `4.0 DIP` of a floating Crown shell (`shell_r.y > 0.5`) so parking the pointer on the top
/// hairline never triggers `WM_MOUSELEAVE` oscillation.
pub fn crown_top_hover_bridge(shell_r: RectF) -> Option<RectF> {
    if shell_r.is_empty() || shell_r.y <= 0.5 {
        return None;
    }
    Some(RectF::new(shell_r.x, 0.0, shell_r.w, shell_r.y + 4.0))
}

#[allow(clippy::too_many_arguments)]
pub fn render_crown(
    painter: &Painter<'_>,
    viewport_dip: RectF,
    dpi_scale: f32,
    revision: u64,
    generation_token: u64,
    vm: &ShellViewModel,
    state: &mut CrownState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    text_cache: &mut TextLayoutCache,
) -> LayoutFrame {
    render_crown_with_atlas(
        painter,
        viewport_dip,
        dpi_scale,
        revision,
        generation_token,
        vm,
        state,
        theme,
        focus,
        text_cache,
        None,
    )
}

// Frame render entrypoint wires viewport, DPI, revision, state, theme, focus, text cache, and optional media atlas.
#[allow(clippy::too_many_arguments)]
pub fn render_crown_with_atlas(
    painter: &Painter<'_>,
    viewport_dip: RectF,
    dpi_scale: f32,
    revision: u64,
    generation_token: u64,
    vm: &ShellViewModel,
    state: &mut CrownState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    text_cache: &mut TextLayoutCache,
    media_atlas: Option<(&mut aurora_render::IconAtlas, u64)>,
) -> LayoutFrame {
    let spec = IslandStyleSpec::by_id(vm.preferences.effective_island_style());
    let mode = state.resolve_view_mode(vm);
    let mut builder = LayoutFrame::builder(revision, generation_token, viewport_dip, dpi_scale);
    if mode == IslandViewMode::Hidden {
        return builder.build();
    }

    let (tw, th) = CrownState::target_size_dip_with_prefs(spec, mode, &vm.preferences);
    let (sw, sh) = if state.size_spring.is_settled() {
        (tw, th)
    } else {
        let (x, y) = state.size_spring.snap_if_rest_dpi(dpi_scale);
        let min_h = if is_stealth_hairline_collapsed(spec, mode) {
            STEALTH_HAIRLINE_SHELL_HEIGHT_DIP
        } else {
            20.0
        };
        (x.max(120.0), y.max(min_h))
    };

    if is_stealth_hairline_collapsed(spec, mode) && sh < CROWN_EXPANDED_CONTENT_MIN_HEIGHT_DIP {
        return render_stealth_hairline_frame(
            painter,
            viewport_dip,
            spec,
            state,
            theme,
            focus,
            builder,
        );
    }

    let top_margin = effective_top_margin_dip(spec);
    let max_w = (viewport_dip.w - 16.0).max(120.0);
    let max_h = (viewport_dip.h - top_margin - 4.0).max(20.0);
    let (w, h) = (sw.min(max_w), sh.min(max_h));
    let shell_r = RectF::new(
        viewport_dip.center_x() - w * 0.5,
        viewport_dip.y + top_margin,
        w,
        h,
    );

    let exp_mode = if state.user_maximized {
        IslandViewMode::MaximizedDetail
    } else {
        IslandViewMode::ExpandedControl
    };
    let (exp_w, exp_h) = CrownState::target_size_dip(spec, exp_mode);
    if h >= CROWN_EXPANDED_CONTENT_MIN_HEIGHT_DIP {
        let cw = exp_w.min(max_w);
        let target_r = RectF::new(
            shell_r.center_x() - cw * 0.5,
            shell_r.y,
            cw,
            exp_h.min(max_h),
        );
        if top_margin > 0.5 {
            push_top_hover_bridge_node(&mut builder, shell_r, viewport_dip);
        }
        render_expanded_control_center(
            painter,
            shell_r,
            target_r,
            spec,
            dpi_scale,
            vm,
            state,
            theme,
            focus,
            text_cache,
            &mut builder,
            media_atlas,
        );
        return builder.build();
    }

    draw_collapsed_silhouette_with_mode(
        painter,
        shell_r,
        spec,
        mode,
        &vm.preferences,
        theme,
        &mut builder,
    );
    let clip_rad =
        crate::crown_paint::collapsed_shell_radius_with_prefs(shell_r, spec, mode, &vm.preferences);
    let clipped = painter.push_rounded_clip(shell_r, clip_rad);
    match mode {
        IslandViewMode::BluetoothPopIn => {
            if let Some(ref bt) = vm.active_bt_popin {
                draw_bt_popin_content(painter, shell_r, bt, theme, dpi_scale, text_cache);
            }
        }
        IslandViewMode::ToastMorph => {
            if let Some(ref toast) = vm.active_island_toast {
                crate::crown_toast_styles::draw_toast_content_styled(
                    painter,
                    shell_r,
                    toast,
                    &vm.preferences,
                    theme,
                    dpi_scale,
                    text_cache,
                );
            }
        }
        IslandViewMode::DropAirDrop => {
            draw_drop_3zone_hover_bar(
                painter,
                shell_r,
                state.drag_hover_zone,
                theme,
                dpi_scale,
                text_cache,
            );
        }
        _ => draw_collapsed_ambient_content(
            painter,
            shell_r,
            spec,
            mode,
            vm,
            theme,
            dpi_scale,
            text_cache,
            media_atlas,
        ),
    }
    if clipped {
        painter.pop_rounded_clip();
    }
    if top_margin > 0.5 && mode.is_expanded() {
        push_top_hover_bridge_node(&mut builder, shell_r, viewport_dip);
    }
    push_collapsed_pill_node(&mut builder, shell_r, spec, focus);
    builder.build()
}

fn render_stealth_hairline_frame(
    painter: &Painter<'_>,
    vp: RectF,
    spec: &IslandStyleSpec,
    state: &CrownState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    mut builder: LayoutFrameBuilder,
) -> LayoutFrame {
    let hw = STEALTH_HAIRLINE_WIDTH_DIP.min((vp.w - 8.0).max(80.0));
    let hx = vp.center_x() - hw * 0.5;
    let hy = vp.y + STEALTH_HAIRLINE_Y_DIP;
    let hairline_r = RectF::new(hx, hy, hw, STEALTH_HAIRLINE_HEIGHT_DIP);
    builder.push_opaque_shell(RectF::new(hx, hy, hw, STEALTH_HAIRLINE_SHELL_HEIGHT_DIP));
    draw_stealth_hairline(painter, hairline_r, state.hovered_node.is_some(), theme);

    let hover_w = STEALTH_HOVER_WIDTH_DIP.min(vp.w.max(hw));
    let hover_h = STEALTH_HOVER_HEIGHT_DIP.min(vp.h.max(STEALTH_HOVER_HEIGHT_DIP));
    let hover_r = RectF::new(vp.center_x() - hover_w * 0.5, vp.y, hover_w, hover_h);
    push_collapsed_pill_node(&mut builder, hover_r, spec, focus);
    builder.build()
}

fn push_collapsed_pill_node(
    builder: &mut LayoutFrameBuilder,
    bounds: RectF,
    spec: &IslandStyleSpec,
    focus: &FocusManager,
) {
    let pill_id = NodeId(5_000);
    builder.push_node(LayoutNode {
        id: pill_id,
        bounds,
        clip: Some(bounds),
        z_index: 4,
        interactive: true,
        focusable: true,
        focus_order: Some(1),
        action: HitAction::Toggle(pill_id.0),
        a11y: A11yNode::new(
            A11yRole::Button,
            format!("Aurora Crown ({})", spec.display_name),
            0,
        )
        .with_state(A11yState {
            expanded: false,
            focused: focus.focused() == Some(pill_id),
            ..Default::default()
        }),
        tooltip: Some("Kontrol Merkezini Aç".to_string()),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{BluetoothPopInView, IslandToastView};

    #[test]
    fn island_view_mode_transitions_cover_all_8_silhouettes_5_idle_and_3_visibility_modes() {
        let mut vm = ShellViewModel::default();
        let mut crown = CrownState::new();
        for spec in IslandStyleSpec::all() {
            vm.preferences.island_style = spec.id.to_string();
            let (cw, ch) = CrownState::target_size_dip(spec, IslandViewMode::IdleAmbient);
            let (ew, eh) = CrownState::target_size_dip(spec, IslandViewMode::ExpandedControl);
            assert!(ew > cw && eh > ch);
        }
        vm.preferences.crown_visibility_mode = "Hidden".into();
        assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::Hidden);
        vm.preferences.crown_visibility_mode = "AlertsOnly".into();
        assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::Hidden);
        vm.privacy.mic_active = true;
        assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::CompactAlert);
        vm.active_island_toast = Some(IslandToastView {
            notification_id: 1,
            app_name: "Teams".into(),
            title: "Toplantı".into(),
            body: "Başlamak üzere".into(),
        });
        assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::ToastMorph);
        vm.active_bt_popin = Some(BluetoothPopInView {
            device_name: "WH-1000XM5".into(),
            category: "headset".into(),
            battery_percent: Some(82),
            connected: true,
            is_low_battery: false,
        });
        assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::BluetoothPopIn);
        vm.preferences.crown_visibility_mode = "Dynamic".into();
        crown.set_drag_hover(true);
        assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::DropAirDrop);
        assert_eq!(
            CrownState::target_size_dip(
                IslandStyleSpec::by_id("stealth-horizon"),
                IslandViewMode::DropAirDrop
            ),
            (436.0, 62.0)
        );
        crown.set_drag_hover(false);
        crown.set_expanded(true);
        assert_eq!(
            crown.resolve_view_mode(&vm),
            IslandViewMode::ExpandedControl
        );
        assert!(crown.step_springs(1.0 / 120.0, &vm, false));
        assert!(!crown.step_springs(1.0 / 120.0, &vm, true));
    }

    #[test]
    fn critically_damped_morph_has_zero_overshoot_and_keeps_expanded_hwnd_until_settled() {
        let vm = ShellViewModel::default();
        let mut crown = CrownState::new();
        assert!(!crown.needs_expanded_hwnd(&vm));
        crown.set_expanded(true);
        assert!(crown.needs_expanded_hwnd(&vm));
        let mut prev_h = crown.size_spring.y.value;
        for _ in 0..120 {
            crown.step_springs(1.0 / 120.0, &vm, false);
            assert!(
                crown.size_spring.y.value >= prev_h - 1e-3 && crown.size_spring.y.value <= 320.01
            );
            prev_h = crown.size_spring.y.value;
        }
        assert!(crown.size_spring.is_settled());
        crown.set_expanded(false);
        assert!(crown.step_springs(1.0 / 120.0, &vm, false));
        assert!(crown.size_spring.y.value > 200.0 && crown.needs_expanded_hwnd(&vm));
        for _ in 0..120 {
            crown.step_springs(1.0 / 120.0, &vm, false);
        }
        assert!(crown.size_spring.is_settled() && !crown.needs_expanded_hwnd(&vm));
        for spec in IslandStyleSpec::all() {
            let m = effective_top_margin_dip(spec);
            assert!(if spec.id == "mac-notch" {
                m == 0.0
            } else {
                m >= 8.0
            });
        }
    }

    #[test]
    fn crown_top_hover_bridge_and_set_expanded_clear_stale_timers() {
        assert_eq!(
            crown_top_hover_bridge(RectF::new(16.0, 8.0, 620.0, 312.0)),
            Some(RectF::new(16.0, 0.0, 620.0, 12.0))
        );
        assert_eq!(
            crown_top_hover_bridge(RectF::new(16.0, 0.0, 620.0, 312.0)),
            None
        );
        assert_eq!(
            crown_top_hover_bridge(RectF::new(16.0, 0.5, 620.0, 312.0)),
            None
        );
        assert_eq!(
            crown_top_hover_bridge(RectF::new(16.0, 8.0, 0.0, 312.0)),
            None
        );

        let mut crown = CrownState::new();
        crown.leave_collapse_at_ms = Some(999);
        crown.hover_enter_since_ms = Some(500);
        crown.set_expanded(true);
        assert!(crown.user_expanded);
        assert_eq!(crown.leave_collapse_at_ms, None);
        assert_eq!(crown.hover_enter_since_ms, None);

        assert_eq!(crown.media_stage_mode, 0);
        let base = crate::crown_media_stage::NODE_CROWN_MEDIA_MODE_BASE;
        assert!(crown.handle_local_click(NodeId(base + 1)));
        assert_eq!(crown.media_stage_mode, 1);
        assert!(crown.handle_local_click(NodeId(base + 2)));
        assert_eq!(crown.media_stage_mode, 2);
        assert!(crown.handle_local_click(NodeId(base)));
        assert_eq!(crown.media_stage_mode, 0);
        assert!(!crown.handle_local_click(NodeId(5_101)));
    }
}
