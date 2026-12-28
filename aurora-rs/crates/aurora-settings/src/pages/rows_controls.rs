//! Reusable high-clarity UI primitives on [`PageCtx`]:
//! - **Top Active Status Ribbon** with bright green `"✓ Canlı Uygulandı"` badge
//! - **Spacious Sub-Tab Switcher Bar** (one focal `accent_primary` active tab — Law 4)
//! - **Full-Width Wrapping Choice Pills Row** for 4–6 plain-Turkish options (zero text clipping!)

use aurora_core::ColorMode;
use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;

impl PageCtx<'_, '_> {
    /// Renders the calm **Top Active Status Ribbon** showing current active choices on the left
    /// and a crisp bright-green `"✓ Canlı Uygulandı"` confirmation badge on the right.
    pub fn draw_status_ribbon(&mut self, y: f32, summary_text: &str) -> f32 {
        let x = self.content_x();
        let w = self.content_w();
        let ribbon = RectF::new(x, y, w, 36.0);
        let is_light = self.theme.color_mode == ColorMode::Light;

        let bg = if is_light {
            self.theme.surface_elevated
        } else {
            self.theme.surface2.with_alpha(0.76)
        };
        self.painter.fill_rounded_rect(ribbon, 10.0, bg);
        self.painter
            .stroke_rounded_rect(ribbon, 10.0, self.theme.border_subtle, 1.0, false);

        let toast_label = self
            .state
            .live_toast
            .as_deref()
            .unwrap_or("✓ Canlı Uygulandı");
        let badge_w = (toast_label.chars().count() as f32 * 6.8 + 26.0).clamp(118.0, 176.0);
        let badge = RectF::new(
            ribbon.right() - badge_w - 8.0,
            ribbon.y + 6.0,
            badge_w,
            24.0,
        );

        // Left active summary with subtle accent indicator dot
        self.painter.fill_circle(
            ribbon.x + 14.0,
            ribbon.center_y(),
            3.5,
            self.theme.accent_primary,
        );
        self.painter.draw_text_role(
            summary_text,
            RectF::new(
                ribbon.x + 26.0,
                ribbon.y,
                (badge.x - ribbon.x - 36.0).max(120.0),
                ribbon.h,
            ),
            TypeRole::Control,
            self.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );

        // Right bright green live-applied badge
        let ok_col = self.theme.state_success;
        self.painter.fill_rounded_rect(
            badge,
            7.0,
            ok_col.with_alpha(if is_light { 0.16 } else { 0.20 }),
        );
        self.painter
            .stroke_rounded_rect(badge, 7.0, ok_col.with_alpha(0.75), 1.0, false);
        self.painter.draw_icon(
            IconKind::Check,
            badge.x + 12.0,
            badge.center_y(),
            11.0,
            ok_col,
        );
        let badge_text = toast_label.trim_start_matches('✓').trim();
        self.painter.draw_text_role(
            badge_text,
            RectF::new(badge.x + 22.0, badge.y, badge.w - 28.0, badge.h),
            TypeRole::MicroBadge,
            if is_light {
                self.theme.text_primary
            } else {
                ok_col
            },
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );

        ribbon.bottom() + 12.0
    }

    /// Renders a clean, airy horizontal sub-tab bar with a single solid `accent_primary` active
    /// pill (`Law 4 — One Focal Accent Per Surface`).
    pub fn draw_sub_tabs(&mut self, y: f32, tabs: &[(&str, StudioHitTarget, bool)]) -> f32 {
        let x = self.content_x();
        let w = self.content_w();
        let bar = RectF::new(x, y, w, 36.0);
        let is_light = self.theme.color_mode == ColorMode::Light;

        self.painter.fill_rounded_rect(
            bar,
            10.0,
            if is_light {
                self.theme.surface2
            } else {
                self.theme.surface_recessed
            },
        );
        self.painter
            .stroke_rounded_rect(bar, 10.0, self.theme.border_subtle, 1.0, false);

        let count = tabs.len().max(1) as f32;
        let inner = bar.inset(3.0, 3.0);
        let gap = 4.0_f32;
        let tab_w = (inner.w - gap * (count - 1.0)) / count;

        for (i, &(label, target, active)) in tabs.iter().enumerate() {
            let tr = RectF::new(inner.x + i as f32 * (tab_w + gap), inner.y, tab_w, inner.h);
            let st = self.interaction(target, active);
            if active {
                self.painter
                    .fill_rounded_rect(tr, 7.5, self.theme.accent_primary);
            } else if st == InteractionState::Hover {
                self.painter
                    .fill_rounded_rect(tr, 7.5, self.theme.control_hover);
            } else if st == InteractionState::Pressed {
                self.painter
                    .fill_rounded_rect(tr, 7.5, self.theme.control_pressed);
            }
            if st == InteractionState::FocusVisible {
                self.painter.draw_focus_ring(tr, 7.5, self.theme);
            }
            let ink = if active {
                self.theme.accent_ink
            } else {
                self.theme.text_primary
            };
            self.painter.draw_text_role(
                label,
                tr,
                if active {
                    TypeRole::RowTitle
                } else {
                    TypeRole::Control
                },
                ink,
                TextAlign::Center,
                true,
                false,
                self.dpi_scale,
                self.text_cache,
            );
            self.push_node(target, tr, A11yRole::TabItem, label, None, active);
        }

        bar.bottom() + 16.0
    }

    /// Renders a calm hairline-delimited setting row whose options sit below the title/description
    /// as full-width wrapping tactile choice pills — so 4–6 Turkish labels NEVER truncate!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_choice_pills_row(
        &mut self,
        y: f32,
        setting_id: &str,
        title: &str,
        description: &str,
        options: &[(&str, StudioHitTarget)],
        active_idx: usize,
        draw_bottom_divider: bool,
    ) -> f32 {
        let x = self.content_x();
        let w = self.content_w();
        let max_x = x + w;
        let top_y = y + 8.0;

        // Pre-compute wrapping pill rectangles so row highlight & divider fit exact height.
        let mut pill_rects: Vec<RectF> = Vec::with_capacity(options.len());
        let mut px = x;
        let mut py = top_y + 42.0;
        let pill_h = 28.0_f32;
        let gap_x = 8.0_f32;
        let gap_y = 7.0_f32;
        for &(label, _) in options {
            let pw = (label.chars().count() as f32 * 7.1 + 26.0).clamp(76.0, 210.0);
            if px + pw > max_x && px > x {
                px = x;
                py += pill_h + gap_y;
            }
            pill_rects.push(RectF::new(px, py, pw, pill_h));
            px += pw + gap_x;
        }
        let bottom_y = py + pill_h + 12.0;
        let full_row = RectF::new(x, y, w, bottom_y - y);

        if self.state.highlighted_setting_id.as_deref() == Some(setting_id) {
            self.painter
                .fill_rounded_rect(full_row.inset(-6.0, 2.0), 8.0, self.theme.accent_soft);
            self.painter.stroke_rounded_rect(
                full_row.inset(-6.0, 2.0),
                8.0,
                self.theme.accent_primary,
                1.2,
                false,
            );
        }

        self.painter.draw_text_role(
            title,
            RectF::new(x, top_y, w, 18.0),
            TypeRole::RowTitle,
            self.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        self.painter.draw_text_role(
            description,
            RectF::new(x, top_y + 19.0, w.min(580.0), 17.0),
            TypeRole::Caption,
            self.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );

        for (i, (&(label, target), &pr)) in options.iter().zip(pill_rects.iter()).enumerate() {
            let selected = i == active_idx;
            let st = self.interaction(target, selected);
            let style = self
                .painter
                .draw_interaction_frame(pr, 7.5, st, selected, self.theme);
            if selected {
                self.painter
                    .fill_rounded_rect(pr, 7.5, self.theme.accent_primary);
            }
            let ink = if selected {
                self.theme.accent_ink
            } else {
                style.ink
            };
            self.painter.draw_text_role(
                label,
                pr,
                if selected {
                    TypeRole::RowTitle
                } else {
                    TypeRole::Control
                },
                ink,
                TextAlign::Center,
                true,
                false,
                self.dpi_scale,
                self.text_cache,
            );
            self.push_node(target, pr, A11yRole::TabItem, label, None, selected);
        }

        if draw_bottom_divider {
            self.painter.draw_hairline_divider(
                x,
                bottom_y,
                x + w,
                bottom_y,
                self.theme,
                self.dpi_scale,
            );
        }
        bottom_y
    }
}
