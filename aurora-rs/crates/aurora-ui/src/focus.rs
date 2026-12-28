//! Keyboard-only focus modality tracking, spatial/linear focus traversal, and strict
//! one-layer-at-a-time `Esc` overlay dismissal (`DESIGN_SYSTEM.md` §9.1–§9.2).

use aurora_design::InteractionState;
use aurora_render::{LayoutFrame, LayoutNode, NodeId, RectF};

/// Current input modality determining whether `FocusVisible` rings paint on non-text controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusModality {
    #[default]
    Pointer,
    Keyboard,
}

/// Tracks whether the user last interacted via keyboard or pointer so `FocusVisible` rings
/// appear ONLY on keyboard navigation (and always on active text inputs).
#[derive(Debug, Clone, Copy, Default)]
pub struct FocusModalityTracker {
    modality: FocusModality,
}

impl FocusModalityTracker {
    pub const fn new() -> Self {
        Self {
            modality: FocusModality::Pointer,
        }
    }

    pub const fn modality(self) -> FocusModality {
        self.modality
    }

    pub fn on_pointer_input(&mut self) {
        self.modality = FocusModality::Pointer;
    }

    pub fn on_keyboard_navigation(&mut self) {
        self.modality = FocusModality::Keyboard;
    }

    pub const fn shows_focus_ring(self, is_focused: bool, is_text_input: bool) -> bool {
        is_focused && (is_text_input || matches!(self.modality, FocusModality::Keyboard))
    }
}

/// Canonical overlay layers ordered from topmost to base for `Esc` single-layer popping
/// (`DESIGN_SYSTEM.md` §9.2: `ContextMenu` -> `Dropdown` -> `Flyout` -> `Modal` -> `OmniSearch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OverlayLayer {
    OmniSearch,
    Modal,
    Flyout,
    Dropdown,
    ContextMenu,
}

/// Arrow direction for keyboard focus traversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDirection {
    Left,
    Right,
    Up,
    Down,
}

/// High-level focus command produced from keyboard events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusKeyOutcome {
    Ignored,
    MovedFocus(NodeId),
    Activated(NodeId),
    PoppedOverlay(OverlayLayer),
    ClearedFocus,
}

/// Manages active focus, keyboard-only `FocusVisible` modality, RTL-aware arrow traversal,
/// and the strict one-layer-at-a-time `Esc` dismissal stack.
#[derive(Debug, Clone, Default)]
pub struct FocusManager {
    focused: Option<NodeId>,
    modality: FocusModalityTracker,
    overlay_stack: Vec<(OverlayLayer, Option<NodeId>)>,
    rtl: bool,
}

impl FocusManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    pub fn is_rtl(&self) -> bool {
        self.rtl
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn modality(&self) -> FocusModality {
        self.modality.modality()
    }

    pub fn active_overlay(&self) -> Option<OverlayLayer> {
        self.overlay_stack.last().map(|(layer, _)| *layer)
    }

    pub fn overlay_depth(&self) -> usize {
        self.overlay_stack.len()
    }

    /// Pushes an overlay layer while remembering the previously focused node for clean restoration.
    pub fn push_overlay(&mut self, layer: OverlayLayer) {
        if self.overlay_stack.last().map(|(l, _)| *l) == Some(layer) {
            return;
        }
        self.overlay_stack.push((layer, self.focused));
    }

    /// Pops strictly one overlay layer and restores the prior focus node.
    pub fn pop_overlay(&mut self) -> Option<OverlayLayer> {
        let (layer, prev_focus) = self.overlay_stack.pop()?;
        self.focused = prev_focus;
        Some(layer)
    }

    /// Pops overlays matching `layer` and anything stacked above it.
    pub fn close_overlay(&mut self, layer: OverlayLayer) -> bool {
        let Some(pos) = self.overlay_stack.iter().rposition(|(l, _)| *l == layer) else {
            return false;
        };
        let (_, restore_focus) = self.overlay_stack[pos];
        self.overlay_stack.truncate(pos);
        self.focused = restore_focus;
        true
    }

    pub fn on_pointer_down(&mut self, hit_node: Option<NodeId>) {
        self.modality.on_pointer_input();
        self.focused = hit_node;
    }

    pub fn on_pointer_move(&mut self) {
        self.modality.on_pointer_input();
    }

    pub fn set_focus_keyboard(&mut self, node: Option<NodeId>) {
        self.modality.on_keyboard_navigation();
        self.focused = node;
    }

    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// Reconciles stored focus against a refreshed `LayoutFrame` so removed/disabled nodes
    /// never hold dangling focus.
    pub fn sync_with_frame(&mut self, frame: &LayoutFrame) {
        if let Some(cur) = self.focused {
            let still_valid = frame
                .node_by_id(cur)
                .is_some_and(|n| n.focusable && !n.a11y.state.disabled && !n.bounds.is_empty());
            if !still_valid {
                self.focused = None;
            }
        }
    }

    /// Resolves the canonical [`InteractionState`] for a control given pointer and focus flags.
    pub fn resolve_state(
        &self,
        id: NodeId,
        hovered: Option<NodeId>,
        pressed: Option<NodeId>,
        selected: bool,
        disabled: bool,
        is_text_input: bool,
    ) -> InteractionState {
        if disabled {
            return InteractionState::Disabled;
        }
        if pressed == Some(id) {
            return InteractionState::Pressed;
        }
        if self
            .modality
            .shows_focus_ring(self.focused == Some(id), is_text_input)
        {
            return InteractionState::FocusVisible;
        }
        if selected {
            return InteractionState::Selected;
        }
        if hovered == Some(id) {
            return InteractionState::Hover;
        }
        InteractionState::Default
    }

    /// Processes a standard Win32 virtual key (`Tab`, `Shift+Tab`, `Arrows`, `Home`, `End`,
    /// `Enter`, `Space`, `Esc`) against `frame`.
    pub fn handle_key(
        &mut self,
        frame: &LayoutFrame,
        vk: u16,
        shift: bool,
        in_text_input: bool,
    ) -> FocusKeyOutcome {
        const VK_TAB: u16 = 0x09;
        const VK_RETURN: u16 = 0x0D;
        const VK_ESCAPE: u16 = 0x1B;
        const VK_SPACE: u16 = 0x20;
        const VK_END: u16 = 0x23;
        const VK_HOME: u16 = 0x24;
        const VK_LEFT: u16 = 0x25;
        const VK_UP: u16 = 0x26;
        const VK_RIGHT: u16 = 0x27;
        const VK_DOWN: u16 = 0x28;

        match vk {
            VK_ESCAPE => {
                if let Some(layer) = self.pop_overlay() {
                    FocusKeyOutcome::PoppedOverlay(layer)
                } else if self.focused.take().is_some() {
                    FocusKeyOutcome::ClearedFocus
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            VK_TAB => {
                self.modality.on_keyboard_navigation();
                if let Some(next) = frame.next_focus(self.focused, shift) {
                    self.focused = Some(next);
                    FocusKeyOutcome::MovedFocus(next)
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            VK_HOME if !in_text_input => {
                self.modality.on_keyboard_navigation();
                if let Some(first) = frame.focus_order().first().map(|n| n.id) {
                    self.focused = Some(first);
                    FocusKeyOutcome::MovedFocus(first)
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            VK_END if !in_text_input => {
                self.modality.on_keyboard_navigation();
                if let Some(last) = frame.focus_order().last().map(|n| n.id) {
                    self.focused = Some(last);
                    FocusKeyOutcome::MovedFocus(last)
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !in_text_input => {
                self.modality.on_keyboard_navigation();
                let dir = match vk {
                    VK_LEFT => {
                        if self.rtl {
                            NavDirection::Right
                        } else {
                            NavDirection::Left
                        }
                    }
                    VK_RIGHT => {
                        if self.rtl {
                            NavDirection::Left
                        } else {
                            NavDirection::Right
                        }
                    }
                    VK_UP => NavDirection::Up,
                    _ => NavDirection::Down,
                };
                if let Some(next) = self.spatial_next(frame, dir) {
                    self.focused = Some(next);
                    FocusKeyOutcome::MovedFocus(next)
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            VK_RETURN => {
                if let Some(cur) = self.focused {
                    FocusKeyOutcome::Activated(cur)
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            VK_SPACE if !in_text_input => {
                if let Some(cur) = self.focused {
                    FocusKeyOutcome::Activated(cur)
                } else {
                    FocusKeyOutcome::Ignored
                }
            }
            _ => FocusKeyOutcome::Ignored,
        }
    }

    fn spatial_next(&self, frame: &LayoutFrame, dir: NavDirection) -> Option<NodeId> {
        let nodes = frame.focus_order();
        if nodes.is_empty() {
            return None;
        }
        let Some(cur_id) = self.focused else {
            return nodes.first().map(|n| n.id);
        };
        let Some(cur_node) = nodes.iter().copied().find(|n| n.id == cur_id) else {
            return nodes.first().map(|n| n.id);
        };

        let mut best: Option<(f32, NodeId)> = None;
        for &cand in &nodes {
            if cand.id == cur_id {
                continue;
            }
            if let Some(score) = directional_distance(cur_node.bounds, cand.bounds, dir) {
                if best.is_none_or(|(b, _)| score < b) {
                    best = Some((score, cand.id));
                }
            }
        }
        if let Some((_, id)) = best {
            return Some(id);
        }
        // Fallback linear cycle when navigating a single-axis strip/menu
        let reverse = matches!(dir, NavDirection::Left | NavDirection::Up);
        linear_neighbor(&nodes, cur_id, reverse)
    }
}

fn directional_distance(from: RectF, to: RectF, dir: NavDirection) -> Option<f32> {
    let dx = to.center_x() - from.center_x();
    let dy = to.center_y() - from.center_y();
    let (primary, secondary) = match dir {
        NavDirection::Right if dx > 2.0 => (dx, dy.abs()),
        NavDirection::Left if dx < -2.0 => (-dx, dy.abs()),
        NavDirection::Down if dy > 2.0 => (dy, dx.abs()),
        NavDirection::Up if dy < -2.0 => (-dy, dx.abs()),
        _ => return None,
    };
    Some(primary + secondary * 2.5)
}

fn linear_neighbor(nodes: &[&LayoutNode], cur_id: NodeId, reverse: bool) -> Option<NodeId> {
    let idx = nodes.iter().position(|n| n.id == cur_id)?;
    let next = if reverse {
        if idx == 0 {
            nodes.len() - 1
        } else {
            idx - 1
        }
    } else {
        (idx + 1) % nodes.len()
    };
    nodes.get(next).map(|n| n.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_render::{A11yNode, A11yRole, A11yState, HitAction};

    fn sample_frame() -> LayoutFrame {
        let mut b = LayoutFrame::builder(1, 10, RectF::new(0.0, 0.0, 400.0, 120.0), 1.0);
        for (idx, (x, y)) in [(10.0, 10.0), (110.0, 10.0), (210.0, 10.0), (10.0, 60.0)]
            .iter()
            .enumerate()
        {
            let id = (idx + 1) as u64;
            b.push_node(LayoutNode {
                id: NodeId(id),
                bounds: RectF::new(*x, *y, 80.0, 32.0),
                clip: None,
                z_index: 0,
                interactive: true,
                focusable: true,
                focus_order: Some(id as u32),
                action: HitAction::Invoke(id),
                a11y: A11yNode::new(A11yRole::Button, format!("btn-{id}"), 10)
                    .with_state(A11yState::default()),
                tooltip: None,
            });
        }
        b.build()
    }

    #[test]
    fn focus_modality_and_layer_pop_stack_obey_design_contract() {
        let frame = sample_frame();
        let mut fm = FocusManager::new();

        // Pointer focus hides FocusVisible ring on buttons, keeps it on text inputs
        fm.on_pointer_down(Some(NodeId(1)));
        assert_eq!(
            fm.resolve_state(NodeId(1), None, None, false, false, false),
            InteractionState::Default
        );
        assert_eq!(
            fm.resolve_state(NodeId(1), None, None, false, false, true),
            InteractionState::FocusVisible
        );

        // Tab switches to Keyboard modality and shows FocusVisible ring
        assert_eq!(
            fm.handle_key(&frame, 0x09, false, false),
            FocusKeyOutcome::MovedFocus(NodeId(2))
        );
        assert_eq!(
            fm.resolve_state(NodeId(2), None, None, false, false, false),
            InteractionState::FocusVisible
        );

        // Shift+Tab moves backward
        assert_eq!(
            fm.handle_key(&frame, 0x09, true, false),
            FocusKeyOutcome::MovedFocus(NodeId(1))
        );

        // Down arrow moves spatially from (10, 10) to (10, 60) = NodeId(4)
        assert_eq!(
            fm.handle_key(&frame, 0x28, false, false),
            FocusKeyOutcome::MovedFocus(NodeId(4))
        );

        // Enter activates focused node
        assert_eq!(
            fm.handle_key(&frame, 0x0D, false, false),
            FocusKeyOutcome::Activated(NodeId(4))
        );

        // Esc pops strictly one overlay layer at a time and restores prior focus
        fm.push_overlay(OverlayLayer::OmniSearch);
        fm.set_focus_keyboard(Some(NodeId(2)));
        fm.push_overlay(OverlayLayer::ContextMenu);
        assert_eq!(
            fm.handle_key(&frame, 0x1B, false, false),
            FocusKeyOutcome::PoppedOverlay(OverlayLayer::ContextMenu)
        );
        assert_eq!(fm.focused(), Some(NodeId(2)));
        assert_eq!(
            fm.handle_key(&frame, 0x1B, false, false),
            FocusKeyOutcome::PoppedOverlay(OverlayLayer::OmniSearch)
        );
        assert_eq!(fm.focused(), Some(NodeId(4)));
    }
}
