//! Shared page rendering context and zero-clutter `1 DIP` hairline control row builders
//! (`DESIGN_SYSTEM.md` §10.1: `420 DIP` wrapped caption left, `180 DIP` right control rail).

use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, IconAtlas, LayoutFrameBuilder, LayoutNode, Painter, RectF,
    TextAlign, TextLayoutCache,
};

use crate::action_ids::StudioHitTarget;
use crate::chrome::node_interaction;
use crate::layout::StudioLayout;
use crate::model::StudioState;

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

    pub fn interaction(&self, target: StudioHitTarget, selected: bool) -> InteractionState {
        node_interaction(self.state, target.node_id(), selected)
    }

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

    /// Renders a clean page heading (`PageTitle` + `Caption`) with optional contextual Reset button.
    pub fn draw_page_header(
        &mut self,
        y: f32,
        title: &str,
        subtitle: &str,
        show_reset: bool,
    ) -> f32 {
        let x = self.content_x();
        let w = self.content_w();
        let title_w = if show_reset {
            (w - 150.0).max(180.0)
        } else {
            w
        };

        self.painter.draw_text_role(
            title,
            RectF::new(x, y, title_w, 26.0),
            TypeRole::PageTitle,
            self.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        self.painter.draw_text_role(
            subtitle,
            RectF::new(x, y + 26.0, title_w, 16.0),
            TypeRole::Caption,
            self.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );

        if show_reset {
            let btn = RectF::new(x + w - 134.0, y + 6.0, 134.0, 29.0);
            let st = self.interaction(StudioHitTarget::ResetSectionDefaults, false);
            let style = self
                .painter
                .draw_interaction_frame(btn, 7.0, st, false, self.theme);
            self.painter.draw_text_role(
                "Varsayılana Sıfırla",
                btn,
                TypeRole::Control,
                style.ink,
                TextAlign::Center,
                true,
                false,
                self.dpi_scale,
                self.text_cache,
            );
            self.push_node(
                StudioHitTarget::ResetSectionDefaults,
                btn,
                A11yRole::Button,
                "Varsayılana Sıfırla",
                None,
                false,
            );
        }
        y + 48.0
    }

    /// Draws a quiet sentence/title-case section kicker (`SectionKicker`).
    pub fn draw_kicker(&mut self, y: f32, label: &str) -> f32 {
        self.painter.draw_text_role(
            label,
            RectF::new(self.content_x(), y, self.content_w(), 16.0),
            TypeRole::SectionKicker,
            self.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        y + 20.0
    }

    /// Renders a zero-clutter toggle row separated by a single `1 DIP` bottom hairline.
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
        let row_h = self.row_height_for(description, 54.0);
        let row = RectF::new(self.content_x(), y, self.content_w(), row_h);
        self.draw_row_highlight(row, setting_id);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description);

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
            self.painter.draw_hairline_divider(
                row.x,
                row.bottom(),
                row.right(),
                row.bottom(),
                self.theme,
                self.dpi_scale,
            );
        }
        row.bottom()
    }

    /// Renders a zero-clutter segmented choice row inside the fixed `180 DIP` control rail.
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
        let row_h = self.row_height_for(description, 54.0);
        let row = RectF::new(self.content_x(), y, self.content_w(), row_h);
        self.draw_row_highlight(row, setting_id);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description);

        let seg_box = RectF::new(ctrl_col.x, ctrl_col.center_y() - 14.0, ctrl_col.w, 28.0);
        self.painter
            .fill_rounded_rect(seg_box, 8.0, self.theme.control_rest);
        self.painter
            .stroke_rounded_rect(seg_box, 8.0, self.theme.border_subtle, 1.0, false);

        let count = options.len().max(1) as f32;
        let inner = seg_box.inset(2.0, 2.0);
        let seg_w = inner.w / count;
        for (i, &(label, target)) in options.iter().enumerate() {
            let sr = RectF::new(inner.x + i as f32 * seg_w, inner.y, seg_w, inner.h);
            let selected = i == active_idx;
            let st = self.interaction(target, selected);
            if selected {
                self.painter
                    .fill_rounded_rect(sr, 6.0, self.theme.accent_primary);
            } else if st == InteractionState::Hover {
                self.painter
                    .fill_rounded_rect(sr, 6.0, self.theme.control_hover);
            }
            if st == InteractionState::FocusVisible {
                self.painter.draw_focus_ring(sr, 6.0, self.theme);
            }
            let ink = if selected {
                self.theme.accent_ink
            } else {
                self.theme.text_secondary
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
            self.push_node(
                target,
                sr,
                A11yRole::RadioButtonFallback(),
                label,
                None,
                selected,
            );
        }

        if draw_bottom_divider {
            self.painter.draw_hairline_divider(
                row.x,
                row.bottom(),
                row.right(),
                row.bottom(),
                self.theme,
                self.dpi_scale,
            );
        }
        row.bottom()
    }

    /// Renders a zero-clutter slider row with right-aligned tabular `ControlNumeric` readout.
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
        let row_h = self.row_height_for(description, 54.0);
        let row = RectF::new(self.content_x(), y, self.content_w(), row_h);
        self.draw_row_highlight(row, setting_id);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description);

        let slider_r = RectF::new(
            ctrl_col.x,
            ctrl_col.center_y() - 9.0,
            ctrl_col.w - 46.0,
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
                42.0,
                18.0,
            ),
            TypeRole::ControlNumeric,
            self.theme.text_primary,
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
            self.painter.draw_hairline_divider(
                row.x,
                row.bottom(),
                row.right(),
                row.bottom(),
                self.theme,
                self.dpi_scale,
            );
        }
        row.bottom()
    }

    /// Renders a zero-clutter action button row inside the fixed `180 DIP` control rail.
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
        let row_h = self.row_height_for(description, 50.0);
        let row = RectF::new(self.content_x(), y, self.content_w(), row_h);
        self.draw_row_highlight(row, setting_id);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        self.draw_row_copy(text_col, title, description);

        let btn = RectF::new(
            ctrl_col.right() - 146.0,
            ctrl_col.center_y() - 14.0,
            146.0,
            28.0,
        );
        let st = self.interaction(target, false);
        let style = self
            .painter
            .draw_interaction_frame(btn, 7.0, st, is_primary, self.theme);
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
            self.painter.draw_hairline_divider(
                row.x,
                row.bottom(),
                row.right(),
                row.bottom(),
                self.theme,
                self.dpi_scale,
            );
        }
        row.bottom()
    }

    fn draw_row_highlight(&self, row: RectF, setting_id: &str) {
        if self.state.highlighted_setting_id.as_deref() == Some(setting_id) {
            self.painter
                .fill_rounded_rect(row.inset(-6.0, 2.0), 8.0, self.theme.accent_soft);
            self.painter.stroke_rounded_rect(
                row.inset(-6.0, 2.0),
                8.0,
                self.theme.accent_primary,
                1.2,
                false,
            );
        }
    }

    fn row_height_for(&self, description: &str, base_h: f32) -> f32 {
        let probe = RectF::new(self.content_x(), 0.0, self.content_w(), base_h);
        let (text_col, _) = StudioLayout::split_setting_row(probe);
        row_height_for_copy(text_col.w, description, base_h)
    }

    fn draw_row_copy(&mut self, col: RectF, title: &str, description: &str) {
        self.painter.draw_text_role(
            title,
            RectF::new(col.x, col.y + 6.0, col.w, 18.0),
            TypeRole::RowTitle,
            self.theme.text_primary,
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
            self.theme.text_secondary,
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

trait A11yRoleExt {
    #[allow(non_snake_case)]
    fn RadioButtonFallback() -> A11yRole;
}

impl A11yRoleExt for A11yRole {
    fn RadioButtonFallback() -> A11yRole {
        A11yRole::TabItem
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
