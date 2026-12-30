//! Shared page rendering context and Material 3 Atelier control row builders
//! (`DESIGN_SYSTEM.md` §10.1: `420 DIP` wrapped caption left, `180 DIP` right control rail).

use aurora_design::{crisp_hairline_dip, InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, IconAtlas, LayoutFrameBuilder, LayoutNode, Painter, RectF,
    TextAlign, TextLayoutCache,
};

use crate::action_ids::StudioHitTarget;
use crate::chrome::node_interaction;
use crate::layout::StudioLayout;
use crate::model::StudioState;
use crate::studio_palette::{StudioPalette, StudioRadii};

/// Mutable drawing context threaded cleanly through all Settings Studio page renderers.
pub struct PageCtx<'a, 'p> {
    pub painter: &'a Painter<'p>,
    pub layout: &'a StudioLayout,
    pub state: &'a StudioState,
    pub theme: &'a ThemeSnapshot,
    pub dpi_scale: f32,
    pub dev_gen: u64,
    pub text_cache: &'a mut TextLayoutCache,
    pub atlas: &'a mut IconAtlas,
    pub frame: &'a mut LayoutFrameBuilder,
    pub focus_seq: &'a mut u32,
    pub design_anchors: &'a mut [f32; 4],
    pub row_inset_x: f32,
}

impl PageCtx<'_, '_> {
    pub fn content_x(&self) -> f32 {
        self.layout.content_inner.x
    }

    pub fn content_w(&self) -> f32 {
        self.layout.content_inner.w
    }

    pub fn content_clip(&self) -> RectF {
        self.layout.content_viewport
    }

    /// Returns the active horizontal origin for setting rows (`content_x() + row_inset_x`).
    pub fn row_x(&self) -> f32 {
        self.layout.content_inner.x + self.row_inset_x
    }

    /// Returns the active width for setting rows (`content_w() - 2 * row_inset_x`).
    pub fn row_w(&self) -> f32 {
        (self.layout.content_inner.w - self.row_inset_x * 2.0).max(160.0)
    }

    /// Returns the inset bounding rectangle for a setting row at `(y, h)`.
    pub fn row_bounds(&self, y: f32, h: f32) -> RectF {
        RectF::new(self.row_x(), y, self.row_w(), h)
    }

    /// Resolves the Material 3 Atelier palette for the current frame theme snapshot.
    pub fn palette(&self) -> StudioPalette {
        StudioPalette::from_theme(self.theme)
    }

    /// Runs `f` with `row_inset_x` temporarily set so rows sit neatly inside a grouped card.
    pub fn with_inset<F: FnOnce(&mut PageCtx<'_, '_>) -> f32>(
        &mut self,
        inset_x: f32,
        f: F,
    ) -> f32 {
        let prev = self.row_inset_x;
        self.row_inset_x = inset_x.max(0.0);
        let next_y = f(self);
        self.row_inset_x = prev;
        next_y
    }

    /// Computes exact wrapped row height for the given total row width and description copy.
    pub fn row_height_for_w(w: f32, description: &str, base_h: f32) -> f32 {
        let probe = RectF::new(0.0, 0.0, w.max(160.0), base_h);
        let (text_col, _) = StudioLayout::split_setting_row(probe);
        row_height_for_copy(text_col.w, description, base_h)
    }

    /// Computes exact wrapped row height when rendered inside a card with `inset_x` side padding.
    pub fn setting_row_height(&self, description: &str, base_h: f32, inset_x: f32) -> f32 {
        let w = (self.content_w() - inset_x.max(0.0) * 2.0).max(160.0);
        Self::row_height_for_w(w, description, base_h)
    }

    pub fn interaction(&self, target: StudioHitTarget, selected: bool) -> InteractionState {
        node_interaction(self.state, target.node_id(), selected)
    }

    // Flat layout-node registration takes target, geometry, role, copy, and selection directly.
    #[allow(clippy::too_many_arguments)]
    pub fn push_node(
        &mut self,
        target: StudioHitTarget,
        bounds: RectF,
        role: A11yRole,
        name: &str,
        value: Option<String>,
        selected: bool,
    ) {
        *self.focus_seq = self.focus_seq.saturating_add(1);
        let mut a11y = A11yNode::new(role, name, 0).with_state(A11yState {
            selected,
            checked: selected,
            ..Default::default()
        });
        if let Some(v) = value {
            a11y = a11y.with_value(v);
        }
        self.frame.push_node(LayoutNode {
            id: target.node_id(),
            bounds,
            clip: Some(self.content_clip()),
            z_index: 4,
            interactive: true,
            focusable: true,
            focus_order: Some(*self.focus_seq),
            action: target.to_hit_action(),
            a11y,
            tooltip: Some(name.to_string()),
        });
    }

    /// Draws a quiet sentence/title-case section kicker (`SectionKicker`).
    pub fn draw_kicker(&mut self, y: f32, label: &str) -> f32 {
        let pal = self.palette();
        self.painter.draw_text_role(
            label,
            RectF::new(self.content_x(), y, self.content_w(), 16.0),
            TypeRole::SectionKicker,
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        y + 20.0
    }

    /// Renders a toggle row separated by an optional crisp `1px` `outline_variant` divider.
    // Row builders keep title, description, target, state, and divider explicit at call sites.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_toggle_row(
        &mut self,
        y: f32,
        setting_id: &str,
        title: &str,
        description: &str,
        checked: bool,
        target: StudioHitTarget,
        draw_bottom_divider: bool,
    ) -> f32 {
        let pal = self.palette();
        let row_h = Self::row_height_for_w(self.row_w(), description, 54.0);
        let row = self.row_bounds(y, row_h);
        self.draw_row_highlight(row, setting_id, &pal);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description, &pal);

        let sw_r = RectF::new(
            ctrl_col.right() - 40.0,
            ctrl_col.center_y() - 10.5,
            40.0,
            21.0,
        );
        let st = self.interaction(target, false);
        self.painter
            .draw_toggle_switch(sw_r, checked, st, self.theme);
        self.push_node(
            target,
            sw_r.outset(6.0, 6.0),
            A11yRole::ToggleButton,
            title,
            Some(if checked {
                "Açık".into()
            } else {
                "Kapalı".into()
            }),
            checked,
        );
        if draw_bottom_divider {
            self.draw_row_divider(row, &pal);
        }
        row.bottom()
    }

    /// Renders a segmented choice row inside the fixed `180 DIP` control rail.
    // Row builders keep title, description, options, active index, and divider explicit at call sites.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_segmented_row(
        &mut self,
        y: f32,
        setting_id: &str,
        title: &str,
        description: &str,
        options: &[(&str, StudioHitTarget)],
        active_idx: usize,
        draw_bottom_divider: bool,
    ) -> f32 {
        let pal = self.palette();
        let row_h = Self::row_height_for_w(self.row_w(), description, 54.0);
        let row = self.row_bounds(y, row_h);
        self.draw_row_highlight(row, setting_id, &pal);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description, &pal);

        let seg_box = RectF::new(ctrl_col.x, ctrl_col.center_y() - 14.0, ctrl_col.w, 28.0);
        let seg_rad = seg_box.h * 0.5;
        self.painter
            .fill_rounded_rect(seg_box, seg_rad, pal.surface_track);
        self.painter.stroke_rounded_rect(
            seg_box,
            seg_rad,
            pal.outline_variant,
            if pal.is_high_contrast { 1.5 } else { 1.0 },
            false,
        );

        let count = options.len().max(1) as f32;
        let inner = seg_box.inset(2.5, 2.5);
        let cap_rad = inner.h * 0.5;
        let seg_w = inner.w / count;
        for (i, &(label, target)) in options.iter().enumerate() {
            let sr = RectF::new(inner.x + i as f32 * seg_w, inner.y, seg_w, inner.h);
            let selected = i == active_idx;
            let st = self.interaction(target, selected);
            if selected {
                self.painter
                    .fill_rounded_rect(sr, cap_rad, pal.chip_selected_fill);
                self.painter.stroke_rounded_rect(
                    sr,
                    cap_rad,
                    pal.chip_selected_border,
                    if pal.is_high_contrast { 1.5 } else { 1.0 },
                    false,
                );
            } else if st == InteractionState::Hover {
                self.painter.fill_rounded_rect(
                    sr,
                    cap_rad,
                    pal.surface_card_inset.with_alpha(0.75),
                );
            }
            if st == InteractionState::FocusVisible {
                self.painter.draw_focus_ring(sr, cap_rad, self.theme);
            }
            let ink = if selected {
                pal.chip_selected_ink
            } else {
                pal.text_secondary
            };
            self.painter.draw_text_role(
                label,
                sr,
                TypeRole::ChipSecondary,
                ink,
                TextAlign::Center,
                true,
                false,
                self.dpi_scale,
                self.text_cache,
            );
            self.push_node(target, sr, A11yRole::TabItem, label, None, selected);
        }
        if draw_bottom_divider {
            self.draw_row_divider(row, &pal);
        }
        row.bottom()
    }

    /// Renders a slider row with right-aligned tabular `ControlNumeric` readout.
    // Row builders keep title, description, value, readout, target, and divider explicit at call sites.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_slider_row(
        &mut self,
        y: f32,
        setting_id: &str,
        title: &str,
        description: &str,
        value_0_1: f32,
        readout: &str,
        target: StudioHitTarget,
        draw_bottom_divider: bool,
    ) -> f32 {
        let pal = self.palette();
        let row_h = Self::row_height_for_w(self.row_w(), description, 54.0);
        let row = self.row_bounds(y, row_h);
        self.draw_row_highlight(row, setting_id, &pal);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description, &pal);

        let readout_w = if readout.chars().count() > 6 {
            76.0
        } else {
            42.0
        };
        let slider_r = RectF::new(
            ctrl_col.x,
            ctrl_col.center_y() - 9.0,
            (ctrl_col.w - readout_w - 4.0).max(76.0),
            18.0,
        );
        let st = self.interaction(target, false);
        self.painter
            .draw_slider(slider_r, value_0_1, st, self.theme);
        self.painter.draw_text_role(
            readout,
            RectF::new(
                slider_r.right() + 4.0,
                ctrl_col.center_y() - 9.0,
                readout_w,
                18.0,
            ),
            TypeRole::ControlNumeric,
            pal.text_primary,
            TextAlign::Right,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        self.push_node(
            target,
            slider_r.outset(2.0, 5.0),
            A11yRole::Slider,
            title,
            Some(readout.to_string()),
            false,
        );
        if draw_bottom_divider {
            self.draw_row_divider(row, &pal);
        }
        row.bottom()
    }

    /// Renders an action button row inside the fixed `180 DIP` control rail.
    // Row builders keep title, description, CTA copy, target, and divider explicit at call sites.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_action_row(
        &mut self,
        y: f32,
        setting_id: &str,
        title: &str,
        description: &str,
        button_label: &str,
        is_primary: bool,
        target: StudioHitTarget,
        draw_bottom_divider: bool,
    ) -> f32 {
        let pal = self.palette();
        let row_h = Self::row_height_for_w(self.row_w(), description, 50.0);
        let row = self.row_bounds(y, row_h);
        self.draw_row_highlight(row, setting_id, &pal);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description, &pal);

        let btn = RectF::new(
            ctrl_col.right() - 146.0,
            ctrl_col.center_y() - 14.0,
            146.0,
            28.0,
        );
        let st = self.interaction(target, false);
        let style = self.painter.draw_interaction_frame(
            btn,
            StudioRadii::CONTROL,
            st,
            is_primary,
            self.theme,
        );
        self.painter.draw_text_role(
            button_label,
            btn,
            TypeRole::Control,
            style.ink,
            TextAlign::Center,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        self.push_node(target, btn, A11yRole::Button, button_label, None, false);
        if draw_bottom_divider {
            self.draw_row_divider(row, &pal);
        }
        row.bottom()
    }

    pub(crate) fn draw_row_divider(&self, row: RectF, pal: &StudioPalette) {
        self.painter.draw_line(
            row.x,
            row.bottom(),
            row.right(),
            row.bottom(),
            pal.outline_variant,
            crisp_hairline_dip(self.dpi_scale),
            false,
        );
    }

    pub(crate) fn draw_row_highlight(&self, row: RectF, setting_id: &str, pal: &StudioPalette) {
        if self.state.highlighted_setting_id.as_deref() == Some(setting_id) {
            let hl = row.inset(-6.0, 2.0);
            self.painter
                .fill_rounded_rect(hl, StudioRadii::CONTROL, pal.primary_soft);
            self.painter
                .stroke_rounded_rect(hl, StudioRadii::CONTROL, pal.primary, 1.2, false);
        }
    }

    fn draw_row_copy(&mut self, col: RectF, title: &str, description: &str, pal: &StudioPalette) {
        self.painter.draw_text_role(
            title,
            RectF::new(col.x, col.y + 6.0, col.w, 18.0),
            TypeRole::RowTitle,
            pal.text_primary,
            TextAlign::Left,
            false,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        self.painter.draw_text_role(
            description,
            RectF::new(col.x, col.y + 25.0, col.w, (col.h - 28.0).max(20.0)),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            false,
            true,
            self.dpi_scale,
            self.text_cache,
        );
    }
}

/// Computes row height so wrapped 2-line Turkish descriptions never clip at 100%-200% DPI.
pub(crate) fn row_height_for_copy(text_col_w: f32, description: &str, base_h: f32) -> f32 {
    let wraps = description.contains('\n')
        || (description.chars().count() as f32 * 6.2 > text_col_w * 0.92);
    if wraps {
        base_h.max(62.0)
    } else {
        base_h.max(50.0)
    }
}

#[cfg(test)]
mod tests {
    use super::row_height_for_copy;

    #[test]
    fn row_height_expands_for_wrapped_two_line_turkish_captions() {
        let short = "Sıfır telemetri ile en son sürümü doğrular.";
        let long_tr = "API anahtarları ve DPAPI gizleri hariç tüm tema, kabuk ve widget ayarlarını dışa aktarır.";
        let long_tb =
            "Shell_TrayWnd görünürlüğünü ve ABM_SETSTATE bayraklarını anında eski haline döndürür.";

        assert_eq!(row_height_for_copy(420.0, short, 50.0), 50.0);
        assert_eq!(row_height_for_copy(420.0, short, 54.0), 54.0);
        assert!(row_height_for_copy(420.0, long_tr, 50.0) >= 62.0);
        assert!(row_height_for_copy(420.0, long_tb, 50.0) >= 62.0);
        assert!(row_height_for_copy(420.0, "Satır 1\nSatır 2", 50.0) >= 62.0);
    }
}
