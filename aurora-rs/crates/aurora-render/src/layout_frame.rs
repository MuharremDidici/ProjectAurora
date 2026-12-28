use aurora_core::PhysicalRect;

pub use crate::rect::RectF;

/// Unique stable identifier for a node inside a `LayoutFrame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u64);

/// Semantic accessibility control role exposed to Windows UI Automation / MSAA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum A11yRole {
    Window,
    Pane,
    Toolbar,
    Button,
    ToggleButton,
    Slider,
    TextEdit,
    List,
    ListItem,
    Menu,
    MenuItem,
    Tab,
    TabItem,
    Status,
    Text,
    Group,
    Image,
}

/// Accessibility interaction state flags synchronized with `aurora-ui` and UIA providers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct A11yState {
    pub disabled: bool,
    pub selected: bool,
    pub checked: bool,
    pub expanded: bool,
    pub focused: bool,
    pub pressed: bool,
    pub read_only: bool,
    pub busy: bool,
}

/// UIA / MSAA metadata stored on every retained `LayoutNode`.
/// `token` carries the owning frame's monotonic generation token so stale invocations retire safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yNode {
    pub role: A11yRole,
    pub name: String,
    pub value: Option<String>,
    pub state: A11yState,
    pub token: u64,
}

impl A11yNode {
    pub fn new(role: A11yRole, name: impl Into<String>, token: u64) -> Self {
        Self {
            role,
            name: name.into(),
            value: None,
            state: A11yState::default(),
            token,
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn with_state(mut self, state: A11yState) -> Self {
        self.state = state;
        self
    }
}

/// Semantic pointer/keyboard hit action attached to a `LayoutNode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitAction {
    None,
    HoverOnly,
    Invoke(u64),
    Toggle(u64),
    Slider(u64),
    TextInput(u64),
    DragHandle(u64),
    ContextMenu(u64),
    Custom { tag: u32, id: u64 },
}

/// Single retained element inside an immutable `LayoutFrame`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutNode {
    pub id: NodeId,
    pub bounds: RectF,
    pub clip: Option<RectF>,
    pub z_index: i32,
    pub interactive: bool,
    pub focusable: bool,
    pub focus_order: Option<u32>,
    pub action: HitAction,
    pub a11y: A11yNode,
    pub tooltip: Option<String>,
}

impl LayoutNode {
    pub fn hit_contains(&self, x_dip: f32, y_dip: f32) -> bool {
        if !self.interactive || self.a11y.state.disabled || self.bounds.is_empty() {
            return false;
        }
        if let Some(clip) = self.clip {
            if !clip.contains(x_dip, y_dip) {
                return false;
            }
        }
        self.bounds.contains(x_dip, y_dip)
    }
}

/// Immutable per-surface retained layout snapshot (`DESIGN_SYSTEM.md` §9.2 & `ARCHITECTURE.md` §5.1).
/// Serves as the single source of truth for GPU painting, reverse-Z hit-testing, kernel
/// `SetWindowRgn` click-through extraction, keyboard focus traversal, and UIA fragment providers.
#[derive(Debug, Clone)]
pub struct LayoutFrame {
    pub revision: u64,
    pub generation_token: u64,
    pub viewport_dip: RectF,
    pub dpi_scale: f32,
    nodes: Vec<LayoutNode>,
    opaque_shells: Vec<RectF>,
}

impl LayoutFrame {
    pub fn builder(
        revision: u64,
        generation_token: u64,
        viewport_dip: RectF,
        dpi_scale: f32,
    ) -> LayoutFrameBuilder {
        LayoutFrameBuilder {
            revision,
            generation_token,
            viewport_dip,
            dpi_scale: dpi_scale.max(0.5),
            nodes: Vec::new(),
            opaque_shells: Vec::new(),
        }
    }

    pub fn nodes(&self) -> &[LayoutNode] {
        &self.nodes
    }

    pub fn opaque_shells(&self) -> &[RectF] {
        &self.opaque_shells
    }

    pub fn node_by_id(&self, id: NodeId) -> Option<&LayoutNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Validates whether an incoming UIA or deferred action token belongs to this active frame.
    pub fn is_token_valid(&self, token: u64) -> bool {
        token != 0 && token == self.generation_token
    }

    /// Reverse-Z hit test: selects the topmost (`z_index` descending, then later insertion order)
    /// interactive, non-disabled node whose clipped bounds contain `(x_dip, y_dip)`.
    pub fn hit_test(&self, x_dip: f32, y_dip: f32) -> Option<&LayoutNode> {
        let mut best: Option<(i32, usize, &LayoutNode)> = None;
        for (idx, node) in self.nodes.iter().enumerate() {
            if !node.hit_contains(x_dip, y_dip) {
                continue;
            }
            let replace = match best {
                None => true,
                Some((best_z, best_idx, _)) => {
                    node.z_index > best_z || (node.z_index == best_z && idx > best_idx)
                }
            };
            if replace {
                best = Some((node.z_index, idx, node));
            }
        }
        best.map(|(_, _, n)| n)
    }

    /// Returns all interactive nodes under `(x_dip, y_dip)` ordered topmost-first.
    pub fn hit_test_all(&self, x_dip: f32, y_dip: f32) -> Vec<&LayoutNode> {
        let mut hits: Vec<(i32, usize, &LayoutNode)> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.hit_contains(x_dip, y_dip))
            .map(|(idx, n)| (n.z_index, idx, n))
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        hits.into_iter().map(|(_, _, n)| n).collect()
    }

    /// Extracts physical-pixel interactive region rectangles for kernel `SetWindowRgn` click-through.
    /// Includes all opaque surface shells plus clipped interactive nodes, clamped to the viewport.
    pub fn interactive_region_rects_px(&self) -> Vec<PhysicalRect> {
        let mut rects = Vec::with_capacity(self.opaque_shells.len() + 8);
        for &shell in &self.opaque_shells {
            if let Some(clamped) = shell.intersect(self.viewport_dip) {
                let pr = clamped.to_physical_rect(self.dpi_scale);
                if pr.width > 0 && pr.height > 0 {
                    rects.push(pr);
                }
            }
        }
        for node in &self.nodes {
            if !node.interactive || node.a11y.state.disabled {
                continue;
            }
            let eff = match node.clip {
                Some(c) => match node.bounds.intersect(c) {
                    Some(r) => r,
                    None => continue,
                },
                None => node.bounds,
            };
            if let Some(clamped) = eff.intersect(self.viewport_dip) {
                let pr = clamped.to_physical_rect(self.dpi_scale);
                if pr.width > 0 && pr.height > 0 && !rects.contains(&pr) {
                    rects.push(pr);
                }
            }
        }
        rects
    }

    /// Returns focusable, enabled nodes ordered by explicit `focus_order` then insertion order.
    pub fn focus_order(&self) -> Vec<&LayoutNode> {
        let mut focusable: Vec<(u32, usize, &LayoutNode)> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.focusable && !n.a11y.state.disabled && !n.bounds.is_empty())
            .map(|(idx, n)| (n.focus_order.unwrap_or(u32::MAX), idx, n))
            .collect();
        focusable.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        focusable.into_iter().map(|(_, _, n)| n).collect()
    }

    /// Computes the next or previous focusable `NodeId` for keyboard Tab / Shift+Tab navigation.
    pub fn next_focus(&self, current: Option<NodeId>, reverse: bool) -> Option<NodeId> {
        let order = self.focus_order();
        if order.is_empty() {
            return None;
        }
        let Some(cur) = current else {
            return if reverse {
                order.last().map(|n| n.id)
            } else {
                order.first().map(|n| n.id)
            };
        };
        let pos = order.iter().position(|n| n.id == cur);
        match pos {
            None => order.first().map(|n| n.id),
            Some(i) => {
                let next_idx = if reverse {
                    if i == 0 {
                        order.len() - 1
                    } else {
                        i - 1
                    }
                } else {
                    (i + 1) % order.len()
                };
                order.get(next_idx).map(|n| n.id)
            }
        }
    }

    /// Returns all nodes whose bounds intersect `dirty_dip` for partial dirty-rect repaint.
    pub fn intersecting_nodes(&self, dirty_dip: RectF) -> Vec<&LayoutNode> {
        self.nodes
            .iter()
            .filter(|n| n.bounds.intersects(dirty_dip))
            .collect()
    }
}

/// Builder that constructs an immutable `LayoutFrame` and stamps generation tokens consistently.
pub struct LayoutFrameBuilder {
    revision: u64,
    generation_token: u64,
    viewport_dip: RectF,
    dpi_scale: f32,
    nodes: Vec<LayoutNode>,
    opaque_shells: Vec<RectF>,
}

impl LayoutFrameBuilder {
    pub fn generation_token(&self) -> u64 {
        self.generation_token
    }

    pub fn push_opaque_shell(&mut self, rect: RectF) -> &mut Self {
        if !rect.is_empty() {
            self.opaque_shells.push(rect);
        }
        self
    }

    pub fn push_node(&mut self, mut node: LayoutNode) -> &mut Self {
        node.a11y.token = self.generation_token;
        self.nodes.push(node);
        self
    }

    pub fn build(self) -> LayoutFrame {
        LayoutFrame {
            revision: self.revision,
            generation_token: self.generation_token,
            viewport_dip: self.viewport_dip,
            dpi_scale: self.dpi_scale,
            nodes: self.nodes,
            opaque_shells: self.opaque_shells,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node(
        id: u64,
        bounds: RectF,
        z: i32,
        focusable: bool,
        focus_order: Option<u32>,
        disabled: bool,
    ) -> LayoutNode {
        LayoutNode {
            id: NodeId(id),
            bounds,
            clip: None,
            z_index: z,
            interactive: true,
            focusable,
            focus_order,
            action: HitAction::Invoke(id),
            a11y: A11yNode::new(A11yRole::Button, format!("btn-{id}"), 0).with_state(A11yState {
                disabled,
                ..Default::default()
            }),
            tooltip: None,
        }
    }

    #[test]
    fn reverse_z_hit_testing_and_clip_masking_work() {
        let mut b = LayoutFrame::builder(4, 99, RectF::new(0.0, 0.0, 400.0, 80.0), 1.5);
        b.push_opaque_shell(RectF::new(10.0, 10.0, 380.0, 60.0));
        b.push_node(make_node(
            1,
            RectF::new(20.0, 20.0, 100.0, 40.0),
            0,
            true,
            Some(2),
            false,
        ));
        b.push_node(make_node(
            2,
            RectF::new(50.0, 20.0, 100.0, 40.0),
            5,
            true,
            Some(1),
            false,
        ));
        let mut clipped = make_node(
            3,
            RectF::new(50.0, 20.0, 100.0, 40.0),
            10,
            true,
            None,
            false,
        );
        clipped.clip = Some(RectF::new(50.0, 20.0, 20.0, 40.0));
        b.push_node(clipped);
        b.push_node(make_node(
            4,
            RectF::new(50.0, 20.0, 100.0, 40.0),
            20,
            true,
            None,
            true,
        ));

        let frame = b.build();
        assert!(frame.is_token_valid(99));
        assert!(!frame.is_token_valid(98));
        // Inside clip of node 3 (z=10); disabled node 4 (z=20) is ignored.
        assert_eq!(frame.hit_test(60.0, 30.0).map(|n| n.id), Some(NodeId(3)));
        // Outside clip of node 3 -> falls through to node 2 (z=5).
        assert_eq!(frame.hit_test(80.0, 30.0).map(|n| n.id), Some(NodeId(2)));
        // Only node 1 covers x=25.
        assert_eq!(frame.hit_test(25.0, 30.0).map(|n| n.id), Some(NodeId(1)));
        assert_eq!(frame.hit_test(395.0, 75.0), None);
    }

    #[test]
    fn focus_order_traversal_and_region_extraction_at_150_dpi() {
        let mut b = LayoutFrame::builder(1, 7, RectF::new(0.0, 0.0, 200.0, 60.0), 1.5);
        b.push_opaque_shell(RectF::new(10.0, 10.0, 180.0, 40.0));
        b.push_node(make_node(
            10,
            RectF::new(20.0, 15.0, 40.0, 30.0),
            0,
            true,
            Some(2),
            false,
        ));
        b.push_node(make_node(
            20,
            RectF::new(70.0, 15.0, 40.0, 30.0),
            0,
            true,
            Some(1),
            false,
        ));
        b.push_node(make_node(
            30,
            RectF::new(120.0, 15.0, 40.0, 30.0),
            0,
            true,
            Some(3),
            true,
        ));
        let frame = b.build();

        let order: Vec<NodeId> = frame.focus_order().into_iter().map(|n| n.id).collect();
        assert_eq!(order, vec![NodeId(20), NodeId(10)]);
        assert_eq!(frame.next_focus(None, false), Some(NodeId(20)));
        assert_eq!(frame.next_focus(Some(NodeId(20)), false), Some(NodeId(10)));
        assert_eq!(frame.next_focus(Some(NodeId(10)), false), Some(NodeId(20)));
        assert_eq!(frame.next_focus(Some(NodeId(20)), true), Some(NodeId(10)));

        let regions = frame.interactive_region_rects_px();
        assert!(!regions.is_empty());
        assert_eq!(
            regions[0],
            PhysicalRect {
                x: 15,
                y: 15,
                width: 270,
                height: 60
            }
        );
    }
}
