//! Interactive `HWND_BOTTOM` Desktop Widget Canvas (`DesktopCanvas`):
//! drag/resize gestures, snap-to-grid, DIP viewport clamp, multi-step Undo/Redo stack,
//! lock guard, Floating Top Edit Banner, occlusion pause flag, and 100% transparent
//! empty-desktop `LayoutFrame` click-through export.

use std::collections::HashMap;

use aurora_core::DesktopWidgetInstance;
use aurora_design::ThemeSnapshot;
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, LayoutFrame, LayoutNode, NodeId, Painter,
    RectF, TextLayoutCache,
};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_edit_paint::{paint_edit_banner, paint_widget_edit_overlay};
use crate::desktop::canvas_hit::{
    compute_edit_banner_layout, size_tier_for_dims, CanvasSnapshot, MAX_WIDGET_H_DIP,
    MAX_WIDGET_W_DIP, MIN_WIDGET_H_DIP, MIN_WIDGET_W_DIP,
};
use crate::desktop::canvas_input::CanvasInteractionState;
use crate::desktop::presets::{build_desktop_preset, estimate_card_size_dip};
use crate::registry::WidgetRegistry;
use crate::traits::{DesktopRenderContext, DesktopWidgetSkin};

const MAX_UNDO_HISTORY: usize = 50;

/// Interactive Pure Native Desktop Widget Canvas rendered onto the `HWND_BOTTOM` layer.
#[derive(Debug, Clone)]
pub struct DesktopCanvas {
    pub widgets: Vec<DesktopWidgetInstance>,
    pub viewport_w_dip: f32,
    pub viewport_h_dip: f32,
    pub snap_grid_dip: i32,
    pub snap_enabled: bool,
    pub edit_mode: bool,
    pub locked: bool,
    pub selected_id: Option<String>,
    pub hovered_id: Option<String>,
    /// True when a fullscreen/maximized application occludes the desktop (pauses animations).
    pub occluded: bool,
    /// When `true` (default), desktop widgets adopt the active `ThemeSnapshot` material & palette.
    pub sync_theme_to_widgets: bool,
    /// Optional per-widget custom DIP `(width, height)` overrides from interactive resizing.
    pub custom_sizes: HashMap<String, (f32, f32)>,
    pub(crate) interaction: CanvasInteractionState,
    undo_stack: Vec<CanvasSnapshot>,
    redo_stack: Vec<CanvasSnapshot>,
}

impl DesktopCanvas {
    pub fn new(viewport_w_dip: f32, viewport_h_dip: f32) -> Self {
        Self {
            widgets: Vec::new(),
            viewport_w_dip: viewport_w_dip.max(640.0),
            viewport_h_dip: viewport_h_dip.max(480.0),
            snap_grid_dip: 16,
            snap_enabled: true,
            edit_mode: false,
            locked: false,
            selected_id: None,
            hovered_id: None,
            occluded: false,
            sync_theme_to_widgets: true,
            custom_sizes: HashMap::new(),
            interaction: CanvasInteractionState::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Creates a canvas pre-populated with one of the 6 zero-overlap presets.
    pub fn with_preset(preset_id: &str, viewport_w_dip: f32, viewport_h_dip: f32) -> Self {
        let mut canvas = Self::new(viewport_w_dip, viewport_h_dip);
        canvas.widgets = build_desktop_preset(
            preset_id,
            canvas.viewport_w_dip.round() as i32,
            canvas.viewport_h_dip.round() as i32,
        );
        canvas
    }

    pub fn set_viewport(&mut self, width_dip: f32, height_dip: f32) {
        self.viewport_w_dip = width_dip.max(640.0);
        self.viewport_h_dip = height_dip.max(480.0);
        self.clamp_all();
    }

    pub fn set_occluded(&mut self, occluded: bool) {
        self.occluded = occluded;
    }

    /// Returns `true` when animations and live redraws should pause due to occlusion.
    pub fn should_pause_animations(&self) -> bool {
        self.occluded || (self.widgets.is_empty() && !self.edit_mode)
    }

    pub fn set_edit_mode(&mut self, enabled: bool) {
        self.edit_mode = enabled;
        self.interaction.gesture = None;
        self.interaction.hovered_banner_btn = None;
        self.interaction.hovered_card_ctrl = None;
        if enabled {
            self.interaction.text_focus = None;
        } else {
            self.selected_id = None;
        }
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
        if locked {
            self.interaction.gesture = None;
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub(crate) fn capture_snapshot(&self) -> CanvasSnapshot {
        CanvasSnapshot {
            widgets: self.widgets.clone(),
            custom_sizes: self.custom_sizes.clone(),
        }
    }

    pub(crate) fn push_undo_raw(&mut self, snap: CanvasSnapshot) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    pub(crate) fn push_undo_snapshot(&mut self) {
        let snap = self.capture_snapshot();
        self.push_undo_raw(snap);
    }

    /// Reverts the last layout mutation, returning `true` when state changed.
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(self.capture_snapshot());
        self.widgets = prev.widgets;
        self.custom_sizes = prev.custom_sizes;
        self.clamp_all();
        true
    }

    /// Re-applies the last undone mutation, returning `true` when state changed.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(self.capture_snapshot());
        self.widgets = next.widgets;
        self.custom_sizes = next.custom_sizes;
        self.clamp_all();
        true
    }

    /// Applies one of the 6 zero-overlap presets while saving an undo step.
    pub fn apply_preset(&mut self, preset_id: &str) {
        self.push_undo_snapshot();
        self.custom_sizes.clear();
        self.widgets = build_desktop_preset(
            preset_id,
            self.viewport_w_dip.round() as i32,
            self.viewport_h_dip.round() as i32,
        );
    }

    /// Adds a desktop widget with snap-to-grid + viewport clamp and records an undo snapshot.
    pub fn add_widget(&mut self, mut widget: DesktopWidgetInstance) {
        self.push_undo_snapshot();
        let canonical_skin = DesktopWidgetSkin::from_str_lossy(&widget.skin)
            .as_str()
            .to_string();
        widget.normalize();
        widget.skin = canonical_skin;
        if self.snap_enabled {
            widget.x = self.snap_coord(widget.x);
            widget.y = self.snap_coord(widget.y);
        }
        self.widgets.push(widget);
        self.clamp_all();
    }

    /// Removes a widget by ID and records an undo snapshot.
    pub fn remove_widget(&mut self, id: &str) -> bool {
        let Some(pos) = self.widgets.iter().position(|w| w.id == id) else {
            return false;
        };
        self.push_undo_snapshot();
        self.widgets.remove(pos);
        self.custom_sizes.remove(id);
        if self.selected_id.as_deref() == Some(id) {
            self.selected_id = None;
        }
        if self
            .interaction
            .text_focus
            .as_ref()
            .is_some_and(|f| f.widget_id == id)
        {
            self.interaction.text_focus = None;
        }
        true
    }

    /// Moves a widget to `(x_dip, y_dip)` applying snap-to-grid and DIP screen bounds clamp.
    pub fn move_widget(&mut self, id: &str, x_dip: i32, y_dip: i32) -> bool {
        let Some(pos) = self.widgets.iter().position(|w| w.id == id) else {
            return false;
        };
        self.push_undo_snapshot();
        let snapped_x = if self.snap_enabled {
            self.snap_coord(x_dip)
        } else {
            x_dip
        };
        let snapped_y = if self.snap_enabled {
            self.snap_coord(y_dip)
        } else {
            y_dip
        };
        if let Some(w) = self.widgets.get_mut(pos) {
            w.x = snapped_x;
            w.y = snapped_y;
        }
        self.clamp_all();
        true
    }

    /// Resizes a widget within safe DIP bounds (`160..640 x 100..520`) and records an undo step.
    pub fn resize_widget(&mut self, id: &str, width_dip: f32, height_dip: f32) -> bool {
        let Some(pos) = self.widgets.iter().position(|w| w.id == id) else {
            return false;
        };
        self.push_undo_snapshot();
        let nw = width_dip.clamp(MIN_WIDGET_W_DIP, MAX_WIDGET_W_DIP);
        let nh = height_dip.clamp(MIN_WIDGET_H_DIP, MAX_WIDGET_H_DIP);
        self.custom_sizes.insert(id.to_string(), (nw, nh));
        if let Some(w) = self.widgets.get_mut(pos) {
            w.size = size_tier_for_dims(nw, nh).into();
        }
        self.clamp_all();
        true
    }

    /// Returns the active DIP `(width, height)` for a widget (honoring interactive resize overrides).
    pub fn widget_size_dip(&self, w: &DesktopWidgetInstance) -> (f32, f32) {
        if let Some(&(cw, ch)) = self.custom_sizes.get(&w.id) {
            return (
                cw.clamp(MIN_WIDGET_W_DIP, MAX_WIDGET_W_DIP),
                ch.clamp(MIN_WIDGET_H_DIP, MAX_WIDGET_H_DIP),
            );
        }
        estimate_card_size_dip(w)
    }

    pub fn clamp_all(&mut self) {
        let max_w = self.viewport_w_dip.round().max(640.0) as i32;
        let max_h = self.viewport_h_dip.round().max(480.0) as i32;
        for w in &mut self.widgets {
            let canonical_skin = DesktopWidgetSkin::from_str_lossy(&w.skin)
                .as_str()
                .to_string();
            w.normalize();
            w.skin = canonical_skin;
            let (cw_f, ch_f) = self
                .custom_sizes
                .get(&w.id)
                .copied()
                .map(|(cw, ch)| {
                    (
                        cw.clamp(MIN_WIDGET_W_DIP, MAX_WIDGET_W_DIP),
                        ch.clamp(MIN_WIDGET_H_DIP, MAX_WIDGET_H_DIP),
                    )
                })
                .unwrap_or_else(|| estimate_card_size_dip(w));
            let cw = cw_f.round() as i32;
            let ch = ch_f.round() as i32;
            if w.x >= 0 {
                w.x = w.x.clamp(12, (max_w - cw - 12).max(12));
            } else {
                w.x = w.x.clamp(-(max_w - 12), -(cw + 12).min(max_w - 12));
            }
            w.y = w.y.clamp(12, (max_h - ch - 12).max(12));
        }
    }

    pub(crate) fn snap_coord(&self, v: i32) -> i32 {
        let step = self.snap_grid_dip.max(4);
        let half = step / 2;
        if v >= 0 {
            ((v + half) / step) * step
        } else {
            ((v - half) / step) * step
        }
    }

    /// Resolves the exact DIP [`RectF`] on the viewport for a given widget instance.
    /// Negative `x` values anchor cleanly from the right monitor edge.
    pub fn resolve_widget_rect(&self, w: &DesktopWidgetInstance) -> RectF {
        let (cw, ch) = self.widget_size_dip(w);
        let raw_x = if w.x < 0 {
            self.viewport_w_dip + w.x as f32
        } else {
            w.x as f32
        };
        let x = raw_x.clamp(12.0, (self.viewport_w_dip - cw - 12.0).max(12.0));
        let y = (w.y as f32).clamp(12.0, (self.viewport_h_dip - ch - 12.0).max(12.0));
        RectF::new(x, y, cw, ch)
    }

    /// Returns the floating top Edit Mode banner bounds when `edit_mode == true`.
    pub fn edit_banner_rect(&self) -> RectF {
        compute_edit_banner_layout(self.viewport_w_dip).banner
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        reg: &WidgetRegistry,
        theme: &ThemeSnapshot,
        dpi: f32,
        data: &WidgetDataSnapshot,
        rev: u64,
        gen: u64,
        locale_tr: bool,
    ) -> LayoutFrame {
        self.paint_at_origin_with_atlas(
            0.0, 0.0, p, tc, None, 0, reg, theme, dpi, data, rev, gen, locale_tr,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_at_origin(
        &self,
        ox: f32,
        oy: f32,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        reg: &WidgetRegistry,
        theme: &ThemeSnapshot,
        dpi: f32,
        data: &WidgetDataSnapshot,
        rev: u64,
        gen: u64,
        locale_tr: bool,
    ) -> LayoutFrame {
        self.paint_at_origin_with_atlas(
            ox, oy, p, tc, None, 0, reg, theme, dpi, data, rev, gen, locale_tr,
        )
    }

    /// GPU-atlas-aware paint entrypoint forwarding optional [`IconAtlas`] (e.g. live GSMTC album
    /// artwork `"__media_art__"`) directly into desktop widget renderers with zero copies.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_at_origin_with_atlas(
        &self,
        origin_x: f32,
        origin_y: f32,
        p: &Painter<'_>,
        text_cache: &mut TextLayoutCache,
        mut atlas: Option<&mut IconAtlas>,
        device_generation: u64,
        registry: &WidgetRegistry,
        theme: &ThemeSnapshot,
        dpi_scale: f32,
        data: &WidgetDataSnapshot,
        revision: u64,
        generation: u64,
        locale_tr: bool,
    ) -> LayoutFrame {
        let viewport = RectF::new(origin_x, origin_y, self.viewport_w_dip, self.viewport_h_dip);
        let mut builder = LayoutFrame::builder(revision, generation, viewport, dpi_scale);

        for (idx, inst) in self.widgets.iter().enumerate() {
            let local = self.resolve_widget_rect(inst);
            let bounds = RectF::new(local.x + origin_x, local.y + origin_y, local.w, local.h);
            let skin = DesktopWidgetSkin::from_str_lossy(&inst.skin);
            let selected = self.selected_id.as_deref() == Some(inst.id.as_str());
            let hovered = self.hovered_id.as_deref() == Some(inst.id.as_str());

            builder.push_opaque_shell(bounds);
            let action = if self.edit_mode {
                HitAction::DragHandle(idx as u64 + 1)
            } else {
                HitAction::Invoke(idx as u64 + 1)
            };
            builder.push_node(LayoutNode {
                id: NodeId(10_000 + idx as u64),
                bounds,
                clip: None,
                z_index: 10 + idx as i32,
                interactive: true,
                focusable: true,
                focus_order: Some(idx as u32 + 1),
                action,
                a11y: A11yNode::new(A11yRole::Pane, format!("widget:{}", inst.kind), generation)
                    .with_state(A11yState {
                        selected,
                        ..Default::default()
                    }),
                tooltip: Some(inst.kind.clone()),
            });

            if let Some(renderer) = registry.desktop_widget(&inst.kind) {
                let focused_field = self
                    .interaction
                    .text_focus
                    .as_ref()
                    .filter(|f| f.widget_id == inst.id)
                    .map(|f| f.field);
                let (calendar_display_year, calendar_display_month) =
                    self.interaction.calendar.effective_display_ym(data);
                let ctx = DesktopRenderContext {
                    instance: inst,
                    bounds,
                    skin,
                    sync_theme_to_widgets: self.sync_theme_to_widgets,
                    theme,
                    dpi_scale,
                    edit_mode: self.edit_mode,
                    selected,
                    hovered,
                    occluded: self.occluded,
                    locale_tr,
                    focused_field,
                    todo_draft: &self.interaction.todo_draft,
                    selected_calendar_day: self.interaction.calendar.selected_day,
                    calendar_view_mode: self.interaction.calendar.view_mode,
                    calendar_display_year,
                    calendar_display_month,
                    calendar_year_grid_start: self.interaction.calendar.year_grid_start,
                    calendar_agenda_draft: &self.interaction.calendar.agenda_draft,
                    countdown_days_delta: self.interaction.countdown_days_delta,
                };
                renderer.paint_with_atlas(
                    p,
                    text_cache,
                    &ctx,
                    data,
                    &mut builder,
                    atlas.as_deref_mut(),
                    device_generation,
                );
            }

            if self.edit_mode {
                paint_widget_edit_overlay(
                    self,
                    &inst.id,
                    idx,
                    inst.size.eq_ignore_ascii_case("S"),
                    bounds,
                    p,
                    text_cache,
                    theme,
                    dpi_scale,
                    locale_tr,
                    &mut builder,
                );
            }
        }

        if self.edit_mode {
            paint_edit_banner(
                self,
                origin_x,
                origin_y,
                p,
                text_cache,
                theme,
                dpi_scale,
                locale_tr,
                &mut builder,
            );
        }

        builder.build()
    }
}
