//! Native Aurora Crystal v9 interactive widgets (`Button`, `ToggleSwitch`, `Slider`,
//! `SegmentedControl`, `ScrollView`).
//!
//! Every widget enforces `DESIGN_SYSTEM.md` §1.1 (5 Zero-Clutter Laws), §5.2 concentric radii,
//! §9.1 explicit 7-state visuals, `MIN_HIT_TARGET_DIP = 28.0`, and emits retained `LayoutNode`s
//! into `LayoutFrameBuilder` so painting, hit-testing, focus traversal, and UIA never drift.

use aurora_design::{InteractionState, ThemeSnapshot, TypeRole, MIN_HIT_TARGET_DIP};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::focus::FocusManager;

/// Shared rendering context passed to Aurora Crystal v9 interactive widgets.
pub struct ControlCtx<'a, 'b> {
    pub painter: &'a Painter<'b>,
    pub theme: &'a ThemeSnapshot,
    pub dpi_scale: f32,
    pub text_cache: &'a mut TextLayoutCache,
    pub frame: &'a mut LayoutFrameBuilder,
    pub focus: &'a FocusManager,
    pub hovered: Option<NodeId>,
    pub pressed: Option<NodeId>,
    pub clip: Option<RectF>,
    pub z_index: i32,
}

impl ControlCtx<'_, '_> {
    pub fn state_for(
        &self,
        id: NodeId,
        selected: bool,
        disabled: bool,
        is_text_input: bool,
    ) -> InteractionState {
        self.focus.resolve_state(
            id,
            self.hovered,
            self.pressed,
            selected,
            disabled,
            is_text_input,
        )
    }
}

/// Ensures every interactive control exposes at least a `28 x 28 DIP` accessible hit target.
pub fn accessible_hit_rect(visual: RectF) -> RectF {
    let w = visual.w.max(MIN_HIT_TARGET_DIP);
    let h = visual.h.max(MIN_HIT_TARGET_DIP);
    RectF::new(
        visual.center_x() - w * 0.5,
        visual.center_y() - h * 0.5,
        w,
        h,
    )
}

/// Native Aurora Crystal v9 button (Law 3: solid semantic fill, Law 4: optional single focal accent).
pub struct Button<'a> {
    pub id: NodeId,
    pub label: &'a str,
    pub icon: Option<IconKind>,
    pub is_primary: bool,
    pub selected: bool,
    pub disabled: bool,
    pub radius: f32,
    pub focus_order: Option<u32>,
    pub action: HitAction,
    pub tooltip: Option<&'a str>,
}

impl<'a> Button<'a> {
    pub fn new(id: NodeId, label: &'a str, action: HitAction) -> Self {
        Self {
            id,
            label,
            icon: None,
            is_primary: false,
            selected: false,
            disabled: false,
            radius: 8.0,
            focus_order: None,
            action,
            tooltip: None,
        }
    }

    pub fn draw(&self, ctx: &mut ControlCtx<'_, '_>, rect: RectF) -> InteractionState {
        let state = ctx.state_for(self.id, self.selected, self.disabled, false);
        let style = ctx.painter.draw_interaction_frame(
            rect,
            self.radius,
            state,
            self.is_primary,
            ctx.theme,
        );

        let content_ink = style.ink.with_alpha(style.ink.a * style.opacity);
        match (self.icon, self.label.is_empty()) {
            (Some(icon), true) => {
                ctx.painter
                    .draw_icon(icon, rect.center_x(), rect.center_y(), 15.0, content_ink);
            }
            (Some(icon), false) => {
                ctx.painter
                    .draw_icon(icon, rect.x + 16.0, rect.center_y(), 14.0, content_ink);
                ctx.painter.draw_text_role(
                    self.label,
                    RectF::new(rect.x + 28.0, rect.y, (rect.w - 36.0).max(4.0), rect.h),
                    TypeRole::Control,
                    content_ink,
                    TextAlign::Left,
                    true,
                    false,
                    ctx.dpi_scale,
                    ctx.text_cache,
                );
            }
            (None, false) => {
                ctx.painter.draw_text_role(
                    self.label,
                    rect.inset(8.0, 0.0),
                    TypeRole::Control,
                    content_ink,
                    TextAlign::Center,
                    true,
                    false,
                    ctx.dpi_scale,
                    ctx.text_cache,
                );
            }
            (None, true) => {}
        }

        ctx.frame.push_node(LayoutNode {
            id: self.id,
            bounds: accessible_hit_rect(rect),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: !self.disabled,
            focusable: !self.disabled,
            focus_order: self.focus_order,
            action: self.action,
            a11y: A11yNode::new(A11yRole::Button, self.label, 0).with_state(A11yState {
                disabled: self.disabled,
                selected: self.selected,
                focused: ctx.focus.focused() == Some(self.id),
                pressed: state == InteractionState::Pressed,
                ..Default::default()
            }),
            tooltip: self.tooltip.map(ToOwned::to_owned),
        });
        state
    }
}

/// Native Aurora Crystal v9 tactile toggle switch with UIA `ToggleButton` projection.
pub struct ToggleSwitch<'a> {
    pub id: NodeId,
    pub label: &'a str,
    pub checked: bool,
    pub disabled: bool,
    pub focus_order: Option<u32>,
    pub action: HitAction,
}

impl<'a> ToggleSwitch<'a> {
    pub fn draw(&self, ctx: &mut ControlCtx<'_, '_>, rect: RectF) -> InteractionState {
        let state = ctx.state_for(self.id, false, self.disabled, false);
        ctx.painter
            .draw_toggle_switch(rect, self.checked, state, ctx.theme);
        ctx.frame.push_node(LayoutNode {
            id: self.id,
            bounds: accessible_hit_rect(rect),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: !self.disabled,
            focusable: !self.disabled,
            focus_order: self.focus_order,
            action: self.action,
            a11y: A11yNode::new(A11yRole::ToggleButton, self.label, 0).with_state(A11yState {
                disabled: self.disabled,
                checked: self.checked,
                focused: ctx.focus.focused() == Some(self.id),
                pressed: state == InteractionState::Pressed,
                ..Default::default()
            }),
            tooltip: None,
        });
        state
    }
}

/// Native Aurora Crystal v9 precision horizontal slider with pointer-to-ratio & keyboard step math.
pub struct Slider<'a> {
    pub id: NodeId,
    pub label: &'a str,
    pub value_0_1: f32,
    pub disabled: bool,
    pub focus_order: Option<u32>,
    pub action: HitAction,
}

impl<'a> Slider<'a> {
    /// Converts a pointer X coordinate inside `rect` to a clamped `[0.0, 1.0]` ratio.
    pub fn ratio_from_pointer_x(rect: RectF, pointer_x_dip: f32) -> f32 {
        let thumb_r = 6.0;
        let usable = (rect.w - thumb_r * 2.0).max(1.0);
        ((pointer_x_dip - (rect.x + thumb_r)) / usable).clamp(0.0, 1.0)
    }

    /// Computes a keyboard-nudged slider ratio for Left/Right/Home/End keys.
    pub fn step_key(current: f32, vk: u16, step: f32) -> Option<f32> {
        match vk {
            0x25 | 0x28 => Some((current - step).clamp(0.0, 1.0)), // Left / Down
            0x27 | 0x26 => Some((current + step).clamp(0.0, 1.0)), // Right / Up
            0x24 => Some(0.0),                                     // Home
            0x23 => Some(1.0),                                     // End
            _ => None,
        }
    }

    pub fn draw(&self, ctx: &mut ControlCtx<'_, '_>, rect: RectF) -> InteractionState {
        let state = ctx.state_for(self.id, false, self.disabled, false);
        let pct = (self.value_0_1.clamp(0.0, 1.0) * 100.0).round() as u8;
        ctx.painter
            .draw_slider(rect, self.value_0_1, state, ctx.theme);
        ctx.frame.push_node(LayoutNode {
            id: self.id,
            bounds: accessible_hit_rect(rect),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: !self.disabled,
            focusable: !self.disabled,
            focus_order: self.focus_order,
            action: self.action,
            a11y: A11yNode::new(A11yRole::Slider, self.label, 0)
                .with_value(format!("{pct}%"))
                .with_state(A11yState {
                    disabled: self.disabled,
                    focused: ctx.focus.focused() == Some(self.id),
                    pressed: state == InteractionState::Pressed,
                    ..Default::default()
                }),
            tooltip: None,
        });
        state
    }
}

/// Segment descriptor for [`SegmentedControl`].
#[derive(Debug, Clone, Copy)]
pub struct SegmentOption<'a> {
    pub id: NodeId,
    pub label: &'a str,
    pub action: HitAction,
}

/// Native pill-style segmented tab bar obeying Law 3 (solid focal accent on active tab only).
pub struct SegmentedControl<'a> {
    pub segments: &'a [SegmentOption<'a>],
    pub active_index: usize,
    pub radius: f32,
    pub base_focus_order: u32,
}

impl<'a> SegmentedControl<'a> {
    pub fn draw(&self, ctx: &mut ControlCtx<'_, '_>, rect: RectF) {
        if self.segments.is_empty() || rect.is_empty() {
            return;
        }
        ctx.painter
            .fill_rounded_rect(rect, self.radius, ctx.theme.surface_recessed);
        ctx.painter.stroke_rounded_rect(
            rect,
            self.radius,
            ctx.theme.border_subtle,
            ctx.theme.material.border_width_dip,
            false,
        );

        let inset = 3.0;
        let inner = rect.inset(inset, inset);
        let seg_w = inner.w / self.segments.len() as f32;
        let seg_rad = aurora_design::concentric_radius(self.radius, inset);

        for (idx, seg) in self.segments.iter().enumerate() {
            let sr = RectF::new(inner.x + idx as f32 * seg_w, inner.y, seg_w, inner.h);
            let is_active = idx == self.active_index;
            let state = ctx.state_for(seg.id, is_active, false, false);
            let style = if is_active {
                ctx.painter
                    .draw_interaction_frame(sr, seg_rad, state, true, ctx.theme)
            } else {
                if matches!(state, InteractionState::Hover | InteractionState::Pressed) {
                    let fill = if state == InteractionState::Pressed {
                        ctx.theme.control_pressed
                    } else {
                        ctx.theme.control_hover
                    };
                    ctx.painter.fill_rounded_rect(sr, seg_rad, fill);
                }
                if state.shows_focus_ring() {
                    ctx.painter.draw_focus_ring(sr, seg_rad, ctx.theme);
                }
                aurora_design::InteractionStyle::resolve(state, false, ctx.theme)
            };

            let ink = if is_active {
                ctx.theme.accent_ink
            } else if matches!(
                state,
                InteractionState::Hover | InteractionState::FocusVisible
            ) {
                ctx.theme.text_primary
            } else {
                style.ink.lerp(ctx.theme.text_secondary, 0.45)
            };
            ctx.painter.draw_text_role(
                seg.label,
                sr,
                TypeRole::Control,
                ink,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );

            ctx.frame.push_node(LayoutNode {
                id: seg.id,
                bounds: accessible_hit_rect(sr),
                clip: ctx.clip,
                z_index: ctx.z_index,
                interactive: true,
                focusable: true,
                focus_order: Some(self.base_focus_order + idx as u32),
                action: seg.action,
                a11y: A11yNode::new(A11yRole::TabItem, seg.label, 0).with_state(A11yState {
                    selected: is_active,
                    focused: ctx.focus.focused() == Some(seg.id),
                    ..Default::default()
                }),
                tooltip: None,
            });
        }
    }
}

/// Clamped vertical scroll container with slim overlay scrollbar painting.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScrollView {
    pub offset_dip: f32,
    pub content_height_dip: f32,
    pub viewport_height_dip: f32,
}

impl ScrollView {
    pub fn max_offset(&self) -> f32 {
        (self.content_height_dip - self.viewport_height_dip).max(0.0)
    }

    pub fn set_metrics(&mut self, content_height_dip: f32, viewport_height_dip: f32) {
        self.content_height_dip = content_height_dip.max(0.0);
        self.viewport_height_dip = viewport_height_dip.max(0.0);
        self.offset_dip = self.offset_dip.clamp(0.0, self.max_offset());
    }

    /// Applies a Win32 `WM_MOUSEWHEEL` delta (`120` per detent) scrolling `42 DIP` per notch.
    pub fn on_wheel(&mut self, wheel_delta: i16) -> bool {
        let max_off = self.max_offset();
        if max_off <= 0.5 {
            self.offset_dip = 0.0;
            return false;
        }
        let step = -(wheel_delta as f32 / 120.0) * 42.0;
        let next = (self.offset_dip + step).clamp(0.0, max_off);
        if (next - self.offset_dip).abs() > 0.1 {
            self.offset_dip = next;
            true
        } else {
            false
        }
    }

    pub fn ensure_visible(&mut self, item_top: f32, item_height: f32) {
        if item_top < self.offset_dip {
            self.offset_dip = item_top.max(0.0);
        } else if item_top + item_height > self.offset_dip + self.viewport_height_dip {
            self.offset_dip =
                (item_top + item_height - self.viewport_height_dip).clamp(0.0, self.max_offset());
        }
    }

    /// Paints a subtle 4 DIP overlay scrollbar thumb when content exceeds the viewport.
    pub fn draw_scrollbar(&self, painter: &Painter<'_>, viewport: RectF, theme: &ThemeSnapshot) {
        let max_off = self.max_offset();
        if max_off <= 1.0 || viewport.h <= 12.0 {
            return;
        }
        let ratio = (self.viewport_height_dip / self.content_height_dip).clamp(0.12, 1.0);
        let track_h = (viewport.h - 8.0).max(8.0);
        let thumb_h = (track_h * ratio).max(20.0).min(track_h);
        let frac = (self.offset_dip / max_off).clamp(0.0, 1.0);
        let thumb_y = viewport.y + 4.0 + (track_h - thumb_h) * frac;
        let thumb = RectF::new(viewport.right() - 6.0, thumb_y, 4.0, thumb_h);
        painter.fill_rounded_rect(thumb, 2.0, theme.border_strong.with_alpha(0.65));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_pointer_math_and_scrollview_clamping_are_exact() {
        let r = RectF::new(20.0, 10.0, 112.0, 20.0); // usable = 100.0 starting at x=26
        assert!((Slider::ratio_from_pointer_x(r, 26.0) - 0.0).abs() < 1e-5);
        assert!((Slider::ratio_from_pointer_x(r, 76.0) - 0.5).abs() < 1e-5);
        assert!((Slider::ratio_from_pointer_x(r, 126.0) - 1.0).abs() < 1e-5);
        assert_eq!(Slider::step_key(0.5, 0x27, 0.05), Some(0.55));
        assert_eq!(Slider::step_key(0.5, 0x24, 0.05), Some(0.0));
        assert_eq!(Slider::step_key(0.5, 0x23, 0.05), Some(1.0));

        let mut sv = ScrollView::default();
        sv.set_metrics(500.0, 200.0);
        assert_eq!(sv.max_offset(), 300.0);
        assert!(sv.on_wheel(-120));
        assert_eq!(sv.offset_dip, 42.0);
        sv.ensure_visible(450.0, 40.0);
        assert_eq!(sv.offset_dip, 290.0);
    }

    #[test]
    fn accessible_hit_rect_guarantees_28_dip_minimum() {
        let small = RectF::new(10.0, 10.0, 16.0, 16.0);
        let hit = accessible_hit_rect(small);
        assert!(hit.w >= MIN_HIT_TARGET_DIP && hit.h >= MIN_HIT_TARGET_DIP);
        assert!((hit.center_x() - small.center_x()).abs() < 1e-4);
    }
}
