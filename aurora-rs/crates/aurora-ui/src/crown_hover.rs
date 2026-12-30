//! Dynamic Island (`CrownState` / `CrownController`) hover-intent auto-open (`150 ms`),
//! mouse-leave auto-collapse (`350 ms` grace with slider-drag & post-`SetWindowPos` `120 ms`
//! bounds-settle guards), and immediate collapse on outside click, deactivation, or `Esc`.

use aurora_render::{
    A11yNode, A11yRole, HitAction, LayoutFrame, LayoutFrameBuilder, LayoutNode, NodeId, RectF,
};

use crate::crown::{crown_top_hover_bridge, CrownState};

/// Hover-intent delay before a hovered collapsed Dynamic Island opens Control Center (`150 ms`).
pub const CROWN_HOVER_OPEN_DELAY_MS: u64 = 150;
/// Grace period after pointer leaves an expanded Dynamic Island before auto-collapsing (`350 ms`).
pub const CROWN_LEAVE_COLLAPSE_GRACE_MS: u64 = 350;
/// Post-`SetWindowPos` settle guard suppressing spurious Win32 `WM_MOUSELEAVE` events (`120 ms`).
pub const CROWN_BOUNDS_SETTLE_GUARD_MS: u64 = 120;
/// Non-visual top-edge hover-corridor bridge [`NodeId`] keeping `WM_NCHITTEST` (`HTCLIENT`) and
/// kernel `SetWindowRgn` seamless across `y = 0..top_margin` above a floating expanded Crown.
pub const NODE_CROWN_TOP_HOVER_BRIDGE: NodeId = NodeId(5_001);

/// Returns `true` when `(x_dip, y_dip)` hits any interactive Crown node, lies inside any
/// `opaque_shell`, or falls inside [`crown_top_hover_bridge`] for any `opaque_shell`.
pub fn is_point_inside_crown_hover_area(frame: &LayoutFrame, x_dip: f32, y_dip: f32) -> bool {
    if frame.hit_test(x_dip, y_dip).is_some() {
        return true;
    }
    frame.opaque_shells().iter().any(|&shell| {
        shell.contains(x_dip, y_dip)
            || crown_top_hover_bridge(shell).is_some_and(|bridge| bridge.contains(x_dip, y_dip))
    })
}

pub(crate) fn push_top_hover_bridge_node(
    builder: &mut LayoutFrameBuilder,
    shell_r: RectF,
    viewport_dip: RectF,
) {
    let Some(bridge_r) = crown_top_hover_bridge(shell_r).and_then(|r| r.intersect(viewport_dip))
    else {
        return;
    };
    builder.push_node(LayoutNode {
        id: NODE_CROWN_TOP_HOVER_BRIDGE,
        bounds: bridge_r,
        clip: Some(bridge_r),
        z_index: 1,
        interactive: true,
        focusable: false,
        focus_order: None,
        action: HitAction::None,
        a11y: A11yNode::new(A11yRole::Pane, "", 0),
        tooltip: None,
    });
}

impl CrownState {
    pub fn sync_preferences(&mut self, hover_open_enabled: bool) {
        self.hover_open_enabled = hover_open_enabled;
        if !hover_open_enabled {
            self.hover_enter_since_ms = None;
        }
    }

    /// Arms a brief `120 ms` settle guard right after `SetWindowPos` expands or collapses the
    /// Crown HWND so spurious Win32 `WM_MOUSELEAVE` or stale-coordinate `WM_MOUSEMOVE` events
    /// never trigger hover oscillation.
    pub fn on_bounds_changed(&mut self, now_ms: u64) {
        self.bounds_settle_until_ms = now_ms.saturating_add(CROWN_BOUNDS_SETTLE_GUARD_MS);
    }

    /// Returns `true` while the post-`SetWindowPos` bounds-settle guard window is active.
    pub fn is_in_bounds_settle_guard(&self, now_ms: u64) -> bool {
        now_ms < self.bounds_settle_until_ms
    }

    /// Handles a direct click on the collapsed Island pill (opens immediately without waiting for
    /// hover-intent).
    pub fn on_pill_click(&mut self) -> bool {
        self.hover_enter_since_ms = None;
        self.leave_collapse_at_ms = None;
        let expanded = self.toggle_expanded();
        self.suppress_hover_reopen_until_leave = !expanded && self.pointer_inside;
        expanded
    }

    /// Tracks pointer movement over the Crown overlay window.
    /// - Over the collapsed pill with `hover_open_enabled`: arms the `150 ms` hover-open timer.
    /// - Re-entering the expanded panel: cancels any pending `350 ms` mouse-leave collapse timer.
    /// - Moving into transparent area outside the panel: arms the `350 ms` grace collapse unless
    ///   actively dragging a slider or inside the `120 ms` post-resize bounds-settle guard.
    pub fn on_mouse_move(&mut self, over_island: bool, dragging_slider: bool, now_ms: u64) {
        self.dragging_slider = dragging_slider;
        if over_island {
            self.pointer_inside = true;
            self.leave_collapse_at_ms = None;
            if self.user_expanded {
                self.hover_enter_since_ms = None;
            } else if self.hover_open_enabled
                && !self.suppress_hover_reopen_until_leave
                && self.hover_enter_since_ms.is_none()
            {
                self.hover_enter_since_ms = Some(now_ms);
            }
        } else {
            if self.is_in_bounds_settle_guard(now_ms) {
                return;
            }
            self.hover_enter_since_ms = None;
            self.suppress_hover_reopen_until_leave = false;
            if self.pointer_inside {
                self.pointer_inside = false;
                if self.user_expanded && !self.dragging_slider && !self.drop_chooser_open {
                    self.leave_collapse_at_ms =
                        Some(now_ms.saturating_add(CROWN_LEAVE_COLLAPSE_GRACE_MS));
                }
            }
        }
    }

    /// Handles `WM_MOUSELEAVE`: ignored during the `120 ms` post-`SetWindowPos` settle guard;
    /// otherwise cancels pending hover-open and schedules auto-collapse after `350 ms` grace
    /// (ignored while actively dragging a Control Center slider).
    pub fn on_mouse_leave(&mut self, now_ms: u64) {
        if self.is_in_bounds_settle_guard(now_ms) {
            return;
        }
        self.pointer_inside = false;
        self.hover_enter_since_ms = None;
        self.suppress_hover_reopen_until_leave = false;
        self.hovered_node = None;
        if !self.dragging_slider {
            self.pressed_node = None;
            if self.user_expanded && !self.drop_chooser_open {
                self.leave_collapse_at_ms =
                    Some(now_ms.saturating_add(CROWN_LEAVE_COLLAPSE_GRACE_MS));
            }
        }
    }

    /// Ends an active slider drag; if the cursor already exited during the drag, starts the
    /// `350 ms` leave-collapse grace timer cleanly.
    pub fn on_slider_drag_end(&mut self, now_ms: u64) {
        self.dragging_slider = false;
        self.pressed_node = None;
        if self.user_expanded && !self.pointer_inside {
            self.leave_collapse_at_ms = Some(now_ms.saturating_add(CROWN_LEAVE_COLLAPSE_GRACE_MS));
        }
    }

    /// Immediately collapses the expanded Dynamic Island on the first click outside its bounds.
    /// Returns `true` if the Island was expanded and collapsed.
    pub fn on_outside_click(&mut self) -> bool {
        let was_open = self.user_expanded || self.user_maximized || self.drop_chooser_open;
        self.hover_enter_since_ms = None;
        self.leave_collapse_at_ms = None;
        self.bounds_settle_until_ms = 0;
        self.dragging_slider = false;
        self.pointer_inside = false;
        self.hovered_node = None;
        self.pressed_node = None;
        self.suppress_hover_reopen_until_leave = false;
        self.dismiss_drop_chooser();
        self.set_expanded(false);
        was_open
    }

    /// Immediately collapses the expanded Dynamic Island on `WM_ACTIVATE(WA_INACTIVE)`.
    pub fn on_deactivated(&mut self) -> bool {
        self.on_outside_click()
    }

    /// Immediately collapses the expanded Dynamic Island on `Esc`, suppressing hover re-open
    /// until the pointer exits the pill so it does not unexpectedly pop back open.
    pub fn on_escape(&mut self) -> bool {
        let was_open = self.user_expanded || self.user_maximized || self.drop_chooser_open;
        let still_inside = self.pointer_inside;
        self.hover_enter_since_ms = None;
        self.leave_collapse_at_ms = None;
        self.bounds_settle_until_ms = 0;
        self.dragging_slider = false;
        self.pressed_node = None;
        self.suppress_hover_reopen_until_leave = still_inside;
        self.dismiss_drop_chooser();
        self.set_expanded(false);
        was_open
    }

    /// Evaluates pending hover-open (`150 ms`) and leave-collapse (`350 ms`) timers.
    /// Returns `true` whenever `user_expanded` transitions so the host resizes `LayoutFrame`,
    /// updates `SetWindowRgn`, and repaints immediately.
    pub fn tick_hover(&mut self, now_ms: u64) -> bool {
        if !self.user_expanded
            && self.hover_open_enabled
            && self.pointer_inside
            && !self.suppress_hover_reopen_until_leave
        {
            if let Some(since) = self.hover_enter_since_ms {
                if now_ms.saturating_sub(since) >= CROWN_HOVER_OPEN_DELAY_MS {
                    self.hover_enter_since_ms = None;
                    self.leave_collapse_at_ms = None;
                    self.set_expanded(true);
                    return true;
                }
            }
        }
        if self.user_expanded
            && !self.dragging_slider
            && !self.pointer_inside
            && !self.drop_chooser_open
        {
            if let Some(deadline) = self.leave_collapse_at_ms {
                if now_ms >= deadline {
                    self.leave_collapse_at_ms = None;
                    self.hover_enter_since_ms = None;
                    self.set_expanded(false);
                    return true;
                }
            }
        }
        false
    }

    /// Returns milliseconds until the next hover-open or leave-collapse deadline, or `None` when
    /// no hover timer is armed (zero idle wakeups).
    pub fn next_hover_timer_ms(&self, now_ms: u64) -> Option<u32> {
        if !self.user_expanded
            && self.hover_open_enabled
            && self.pointer_inside
            && !self.suppress_hover_reopen_until_leave
        {
            if let Some(since) = self.hover_enter_since_ms {
                let due = since.saturating_add(CROWN_HOVER_OPEN_DELAY_MS);
                return Some(due.saturating_sub(now_ms).max(1).min(u64::from(u32::MAX)) as u32);
            }
        }
        if self.user_expanded
            && !self.dragging_slider
            && !self.pointer_inside
            && !self.drop_chooser_open
        {
            if let Some(deadline) = self.leave_collapse_at_ms {
                return Some(
                    deadline
                        .saturating_sub(now_ms)
                        .max(1)
                        .min(u64::from(u32::MAX)) as u32,
                );
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_settle_guard_blocks_spurious_resize_mouseleave_without_blocking_real_leave() {
        let mut crown = CrownState::new();
        crown.on_mouse_move(true, false, 1_000);
        assert!(crown.tick_hover(1_000 + CROWN_HOVER_OPEN_DELAY_MS));
        assert!(crown.user_expanded);

        // Simulate SetWindowPos firing a spurious WM_MOUSELEAVE + stale WM_MOUSEMOVE 15 ms later.
        let resize_at = 1_160;
        crown.on_bounds_changed(resize_at);
        assert!(crown.is_in_bounds_settle_guard(resize_at + 15));
        crown.on_mouse_leave(resize_at + 15);
        crown.on_mouse_move(false, false, resize_at + 40);
        assert!(crown.pointer_inside);
        assert_eq!(crown.next_hover_timer_ms(resize_at + 50), None);
        assert!(!crown.tick_hover(resize_at + 500));
        assert!(crown.user_expanded);

        // Once the 120 ms guard expires, a real WM_MOUSELEAVE arms the normal 350 ms grace timer.
        let real_leave = resize_at + CROWN_BOUNDS_SETTLE_GUARD_MS;
        assert!(!crown.is_in_bounds_settle_guard(real_leave));
        crown.on_mouse_leave(real_leave);
        assert!(!crown.pointer_inside);
        assert!(!crown.tick_hover(real_leave + CROWN_LEAVE_COLLAPSE_GRACE_MS - 10));
        assert!(crown.tick_hover(real_leave + CROWN_LEAVE_COLLAPSE_GRACE_MS));
        assert!(!crown.user_expanded);

        // Explicit outside click still closes immediately even during the bounds-settle guard.
        crown.on_pill_click();
        assert!(crown.user_expanded);
        crown.on_bounds_changed(3_000);
        assert!(crown.on_outside_click());
        assert!(!crown.user_expanded);
    }

    #[test]
    fn gpu_render_crown_toast_top_margin_notch_and_mid_morph_clip_invariants() -> anyhow::Result<()>
    {
        use crate::crown::{render_crown, CROWN_EXPANDED_CONTENT_MIN_HEIGHT_DIP};
        use crate::focus::FocusManager;
        use crate::snapshot::{IslandToastView, ShellViewModel};
        use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
        use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextLayoutCache};

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_crown_morph_{}.png", std::process::id()));

        // 1. ToastMorph in floating style keeps >= 8 DIP top breathing room and single opaque shell.
        let mut vm = ShellViewModel {
            active_island_toast: Some(IslandToastView {
                notification_id: 7,
                app_name: "Ekran Alıntısı".into(),
                title: "Ekran Alıntısı".into(),
                body: "Görüntü panoya kopyalandı".into(),
            }),
            ..Default::default()
        };
        let mut crown = CrownState::new();
        let _ = crown.step_springs(1.0, &vm, true);
        let mut toast_frame = None;
        render_offscreen_to_png(&gpu, 456, 80, 96.0, &tmp, |p, w, h| {
            toast_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let tf = toast_frame.ok_or_else(|| anyhow::anyhow!("toast frame"))?;
        assert_eq!(tf.opaque_shells().len(), 1);
        assert!(tf.opaque_shells()[0].y >= 8.0);
        assert!(
            (tf.opaque_shells()[0].h - crate::NotificationToastStyle::AuroraIsland.size_dip().1)
                .abs()
                < 0.5
        );

        // 2. Mid-morph expand (sh < 130 then sh >= 130) renders cleanly with clipped shell bounds.
        vm.active_island_toast = None;
        crown.set_expanded(true);
        let _ = crown.step_springs(0.016, &vm, false);
        assert!(crown.size_spring.y.value < CROWN_EXPANDED_CONTENT_MIN_HEIGHT_DIP);
        let mut early_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            early_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                2,
                2,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let ef = early_frame.ok_or_else(|| anyhow::anyhow!("early morph frame"))?;
        assert_eq!(ef.opaque_shells().len(), 1);

        let _ = crown.step_springs(0.045, &vm, false);
        assert!(crown.size_spring.y.value >= CROWN_EXPANDED_CONTENT_MIN_HEIGHT_DIP);
        let mut mid_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            mid_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                3,
                3,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let mf = mid_frame.ok_or_else(|| anyhow::anyhow!("mid morph frame"))?;
        assert_eq!(mf.opaque_shells().len(), 1);
        assert!(mf
            .nodes()
            .iter()
            .filter(|n| n.id != NODE_CROWN_TOP_HOVER_BRIDGE)
            .all(|n| n.clip == Some(mf.opaque_shells()[0])));
        assert!(mf.node_by_id(NODE_CROWN_TOP_HOVER_BRIDGE).is_some());

        // 3. Mac Notch hugs y = 0.0; Hidden emits zero opaque shells.
        vm.preferences.island_style = "mac-notch".into();
        crown.set_expanded(false);
        let _ = crown.step_springs(1.0, &vm, true);
        let mut notch_frame = None;
        render_offscreen_to_png(&gpu, 456, 80, 96.0, &tmp, |p, w, h| {
            notch_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                4,
                4,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        assert_eq!(
            notch_frame
                .ok_or_else(|| anyhow::anyhow!("notch"))?
                .opaque_shells()[0]
                .y,
            0.0
        );

        vm.preferences.crown_visibility_mode = "Hidden".into();
        let mut hidden_frame = None;
        render_offscreen_to_png(&gpu, 456, 80, 96.0, &tmp, |p, w, h| {
            hidden_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                5,
                5,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        assert!(hidden_frame
            .ok_or_else(|| anyhow::anyhow!("hidden"))?
            .opaque_shells()
            .is_empty());

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn stealth_horizon_top_edge_hover_opens_expanded_deck_after_intent_delay() -> anyhow::Result<()>
    {
        use crate::crown::render_crown;
        use crate::focus::FocusManager;
        use crate::snapshot::ShellViewModel;
        use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
        use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextLayoutCache};

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_stealth_hover_{}.png", std::process::id()));

        let mut vm = ShellViewModel::default();
        vm.preferences.island_style = "stealth-horizon".into();
        let mut crown = CrownState::new();
        let _ = crown.step_springs(1.0, &vm, true);

        let mut frame = None;
        render_offscreen_to_png(&gpu, 448, 78, 96.0, &tmp, |p, w, h| {
            frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let f = frame.ok_or_else(|| anyhow::anyhow!("missing stealth hover frame"))?;
        // Slamming cursor to top-center (y = 0.5 DIP) hits the generous 188x14 hover node
        assert!(f.hit_test(224.0, 0.5).is_some());
        assert!(f.hit_test(224.0, 12.0).is_some());
        assert!(f.hit_test(224.0, 16.0).is_none());

        crown.on_mouse_move(true, false, 5_000);
        assert!(!crown.tick_hover(5_000 + CROWN_HOVER_OPEN_DELAY_MS - 10));
        assert!(crown.tick_hover(5_000 + CROWN_HOVER_OPEN_DELAY_MS));
        assert!(crown.user_expanded);

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn stealth_horizon_top_edge_bridge_keeps_collapsed_and_expanded_hit_and_outside_click_through(
    ) -> anyhow::Result<()> {
        use crate::crown::render_crown;
        use crate::focus::FocusManager;
        use crate::snapshot::ShellViewModel;
        use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
        use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextLayoutCache};

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_stealth_bridge_{}.png", std::process::id()));

        let mut vm = ShellViewModel::default();
        vm.preferences.island_style = "stealth-horizon".into();

        // 1. Collapsed stealth-horizon frame (`448 x 78`, cx = 224.0).
        let mut collapsed_crown = CrownState::new();
        let _ = collapsed_crown.step_springs(1.0, &vm, true);
        let mut collapsed_frame = None;
        render_offscreen_to_png(&gpu, 448, 78, 96.0, &tmp, |p, w, h| {
            collapsed_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &vm,
                &mut collapsed_crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let collapsed = collapsed_frame.ok_or_else(|| anyhow::anyhow!("collapsed frame"))?;
        assert!(is_point_inside_crown_hover_area(&collapsed, 224.0, 3.0));
        assert!(collapsed.hit_test(224.0, 3.0).is_some());

        // 2. Early mid-morph expanding stealth-horizon (`sh < 130.0`, `mode == ExpandedControl`).
        let mut early_crown = CrownState::new();
        let _ = early_crown.step_springs(1.0, &vm, true);
        early_crown.set_expanded(true);
        let _ = early_crown.step_springs(0.016, &vm, false);
        let mut early_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            early_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                2,
                2,
                &vm,
                &mut early_crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let early = early_frame.ok_or_else(|| anyhow::anyhow!("early morph frame"))?;
        assert!(is_point_inside_crown_hover_area(&early, 326.0, 3.0));
        assert!(early.hit_test(326.0, 3.0).is_some());

        // 3. Expanded stealth-horizon frame (`652 x 452`, cx = 326.0, shell_r.x = 16.0, y = 8.0).
        let mut expanded_crown = CrownState::new();
        expanded_crown.set_expanded(true);
        let _ = expanded_crown.step_springs(1.0, &vm, true);
        let mut expanded_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            expanded_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                3,
                3,
                &vm,
                &mut expanded_crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let expanded = expanded_frame.ok_or_else(|| anyhow::anyhow!("expanded frame"))?;
        let shell = expanded.opaque_shells()[0];
        assert_eq!(expanded.opaque_shells().len(), 1);
        assert!(shell.y >= 8.0);
        assert!(is_point_inside_crown_hover_area(&expanded, 326.0, 3.0));
        let bridge_hit = expanded
            .hit_test(326.0, 3.0)
            .ok_or_else(|| anyhow::anyhow!("expected top hover bridge hit"))?;
        assert_eq!(bridge_hit.id, NODE_CROWN_TOP_HOVER_BRIDGE);
        assert_eq!(bridge_hit.action, HitAction::None);
        assert!(!bridge_hit.focusable);
        assert!(expanded
            .focus_order()
            .iter()
            .all(|n| n.id != NODE_CROWN_TOP_HOVER_BRIDGE));

        // Test 3: Outside shell width (left/right) and below shell.bottom() stay 100% click-through.
        assert!(!is_point_inside_crown_hover_area(&expanded, 5.0, 3.0));
        assert!(expanded.hit_test(5.0, 3.0).is_none());
        assert!(!is_point_inside_crown_hover_area(&expanded, 646.0, 3.0));
        assert!(expanded.hit_test(646.0, 3.0).is_none());
        assert!(!is_point_inside_crown_hover_area(
            &expanded,
            326.0,
            shell.bottom() + 2.0
        ));
        assert!(expanded.hit_test(326.0, shell.bottom() + 2.0).is_none());
        assert!(!is_point_inside_crown_hover_area(&expanded, 326.0, 500.0));

        // Expanded `mac-notch` hugs y = 0.0 and needs no top bridge node.
        vm.preferences.island_style = "mac-notch".into();
        let mut notch_crown = CrownState::new();
        notch_crown.set_expanded(true);
        let _ = notch_crown.step_springs(1.0, &vm, true);
        let mut notch_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            notch_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                4,
                4,
                &vm,
                &mut notch_crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let notch = notch_frame.ok_or_else(|| anyhow::anyhow!("notch frame"))?;
        assert!(notch.node_by_id(NODE_CROWN_TOP_HOVER_BRIDGE).is_none());
        assert!(is_point_inside_crown_hover_area(&notch, 326.0, 3.0));

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn stealth_horizon_stationary_cursor_at_y3_opens_once_with_zero_oscillation_then_collapses(
    ) -> anyhow::Result<()> {
        use crate::crown::render_crown;
        use crate::focus::FocusManager;
        use crate::snapshot::ShellViewModel;
        use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
        use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextLayoutCache};

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp = std::env::temp_dir().join(format!(
            "aurora_stealth_no_oscillate_{}.png",
            std::process::id()
        ));

        let mut vm = ShellViewModel::default();
        vm.preferences.island_style = "stealth-horizon".into();
        let cx = 326.0;

        let mut collapsed_state = CrownState::new();
        let _ = collapsed_state.step_springs(1.0, &vm, true);
        let mut collapsed_frame = None;
        render_offscreen_to_png(&gpu, 652, 78, 96.0, &tmp, |p, w, h| {
            collapsed_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &vm,
                &mut collapsed_state,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let collapsed = collapsed_frame.ok_or_else(|| anyhow::anyhow!("collapsed"))?;

        let mut expanded_state = CrownState::new();
        expanded_state.set_expanded(true);
        let _ = expanded_state.step_springs(1.0, &vm, true);
        let mut expanded_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            expanded_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                2,
                2,
                &vm,
                &mut expanded_state,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let expanded = expanded_frame.ok_or_else(|| anyhow::anyhow!("expanded"))?;

        // Simulate cursor parked stationary at `(cx, 3.0 DIP)` from `t = 0` to `t = 5000 ms`.
        let mut crown = CrownState::new();
        let mut open_transitions = 0u32;
        let mut close_transitions = 0u32;
        for t in (0..=5_000u64).step_by(10) {
            let active = if crown.user_expanded {
                &expanded
            } else {
                &collapsed
            };
            let over = is_point_inside_crown_hover_area(active, cx, 3.0);
            assert!(over, "cursor at ({cx}, 3.0) left hover area at t={t}ms");
            assert!(
                active.hit_test(cx, 3.0).is_some(),
                "WM_NCHITTEST must stay HTCLIENT at t={t}ms"
            );
            crown.on_mouse_move(over, false, t);
            if crown.tick_hover(t) {
                if crown.user_expanded {
                    open_transitions += 1;
                    crown.on_bounds_changed(t);
                    assert_eq!(crown.leave_collapse_at_ms, None);
                } else {
                    close_transitions += 1;
                }
            }
        }
        assert_eq!(open_transitions, 1);
        assert_eq!(close_transitions, 0);
        assert!(crown.user_expanded);
        assert_eq!(crown.leave_collapse_at_ms, None);

        // Verify re-entering with `on_mouse_move(true, ...)` always cancels a pending leave timer.
        crown.on_mouse_leave(5_005);
        assert!(crown.leave_collapse_at_ms.is_some());
        crown.on_mouse_move(true, false, 5_008);
        assert_eq!(crown.leave_collapse_at_ms, None);
        assert!(crown.pointer_inside);

        // Move cursor outside to `(cx, 500.0)` and assert clean collapse after 350 ms grace.
        let leave_at = 5_010;
        let over_outside = is_point_inside_crown_hover_area(&expanded, cx, 500.0);
        assert!(!over_outside);
        assert!(expanded.hit_test(cx, 500.0).is_none());
        crown.on_mouse_move(over_outside, false, leave_at);
        assert!(!crown.pointer_inside);
        assert!(!crown.tick_hover(leave_at + CROWN_LEAVE_COLLAPSE_GRACE_MS - 10));
        assert!(crown.user_expanded);
        assert!(crown.tick_hover(leave_at + CROWN_LEAVE_COLLAPSE_GRACE_MS));
        assert!(!crown.user_expanded);

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }
}
