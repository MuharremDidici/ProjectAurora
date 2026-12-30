//! Reusable Material 3 Atelier UI primitives on [`PageCtx`]:
//! - **Page Header** with outlined `"Varsayılana Sıfırla"` button & refresh icon
//! - **Elevated Card Frame & Header** helpers for grouped setting cards
//! - **Top Active Status Ribbon** with Material 3 `success_container` `"✓ Canlı Uygulandı"` pill
//! - **Sub-Tab Switcher Bar** with single solid `primary` active pill
//! - **Wrapping Choice Pills Row** using full-pill tactile chips

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::{row_height_for_copy, PageCtx};
use crate::studio_palette::{draw_elevated_card, draw_pill_chip, draw_status_pill, StudioRadii};

impl PageCtx<'_, '_> {
    /// Draws an elevated Material 3 card container using the current [`StudioPalette`].
    pub fn draw_card_surface(&self, r: RectF, radius: f32, is_stage: bool) {
        let pal = self.palette();
        draw_elevated_card(self.painter, r, radius, &pal, is_stage);
    }

    /// Draws a standard grouped settings card surface (`StudioRadii::CARD_OUTER`).
    pub fn draw_grouped_card_bg(&self, card: RectF) {
        self.draw_card_surface(card, StudioRadii::CARD_OUTER, false);
    }

    /// Returns the deterministic vertical height consumed by [`Self::draw_card_header`].
    pub fn card_header_height(w: f32, subtitle: &str) -> f32 {
        if subtitle.is_empty() {
            26.0
        } else {
            let wraps =
                subtitle.contains('\n') || (subtitle.chars().count() as f32 * 6.0 > w * 0.94);
            let sub_h = if wraps { 32.0 } else { 16.0 };
            21.0 + sub_h + 10.0
        }
    }

    /// Renders a clean card title and optional wrapped subtitle, returning the next `y`.
    pub fn draw_card_header(&mut self, x: f32, y: f32, w: f32, title: &str, subtitle: &str) -> f32 {
        let pal = self.palette();
        self.painter.draw_text_role(
            title,
            RectF::new(x, y, w, 20.0),
            TypeRole::SectionTitle,
            pal.text_primary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        if !subtitle.is_empty() {
            let h = Self::card_header_height(w, subtitle);
            let sub_h = (h - 31.0).max(16.0);
            self.painter.draw_text_role(
                subtitle,
                RectF::new(x, y + 21.0, w, sub_h),
                TypeRole::Caption,
                pal.text_secondary,
                TextAlign::Left,
                false,
                true,
                self.dpi_scale,
                self.text_cache,
            );
            y + h
        } else {
            y + 26.0
        }
    }

    /// Renders a crisp page heading (`PageTitle` + `Caption`) with optional outlined Reset button.
    pub fn draw_page_header(
        &mut self,
        y: f32,
        title: &str,
        subtitle: &str,
        show_reset: bool,
    ) -> f32 {
        let pal = self.palette();
        let x = self.content_x();
        let w = self.content_w();
        let title_w = if show_reset {
            (w - 166.0).max(180.0)
        } else {
            w
        };

        self.painter.draw_text_role(
            title,
            RectF::new(x, y, title_w, 26.0),
            TypeRole::PageTitle,
            pal.text_primary,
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
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );

        if show_reset {
            let btn = RectF::new(x + w - 156.0, y + 5.0, 156.0, 30.0);
            let btn_rad = btn.h * 0.5;
            let st = self.interaction(StudioHitTarget::ResetSectionDefaults, false);
            let fill = match st {
                InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.06),
                InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.11),
                _ => {
                    pal.surface_card_inset
                        .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.58 })
                }
            };
            let border = if st == InteractionState::Hover {
                pal.outline_strong
            } else {
                pal.outline_variant
            };
            self.painter.fill_rounded_rect(btn, btn_rad, fill);
            self.painter.stroke_rounded_rect(
                btn,
                btn_rad,
                border,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
                false,
            );
            if st == InteractionState::FocusVisible {
                self.painter.draw_focus_ring(btn, btn_rad, self.theme);
            }
            self.painter.draw_icon(
                IconKind::Refresh,
                btn.x + 17.0,
                btn.center_y(),
                12.5,
                if pal.is_high_contrast {
                    pal.text_primary
                } else {
                    pal.primary
                },
            );
            self.painter.draw_text_role(
                "Varsayılana Sıfırla",
                RectF::new(btn.x + 28.0, btn.y, btn.w - 38.0, btn.h),
                TypeRole::Control,
                pal.text_primary,
                TextAlign::Left,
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
        y + 46.0
    }

    /// Renders a whisper-calm editorial active status ribbon with a compact success pill.
    pub fn draw_status_ribbon(&mut self, y: f32, summary_text: &str) -> f32 {
        let pal = self.palette();
        let x = self.content_x();
        let w = self.content_w();
        let ribbon = RectF::new(x, y, w, 30.0);
        let rib_rad = ribbon.h * 0.5;
        self.painter.fill_rounded_rect(
            ribbon,
            rib_rad,
            pal.surface_card_inset
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.34 }),
        );
        self.painter.stroke_rounded_rect(
            ribbon,
            rib_rad,
            pal.outline_variant
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.60 }),
            if pal.is_high_contrast { 1.25 } else { 0.85 },
            false,
        );

        let toast_label = self
            .state
            .live_toast
            .as_deref()
            .unwrap_or("✓ Canlı Uygulandı");
        let badge_text = toast_label.trim_start_matches('✓').trim();
        let badge_w = (badge_text.chars().count() as f32 * 6.5 + 32.0).clamp(112.0, 174.0);
        let badge = RectF::new(
            ribbon.right() - badge_w - 5.0,
            ribbon.y + 4.0,
            badge_w,
            22.0,
        );

        self.painter
            .fill_circle(ribbon.x + 13.0, ribbon.center_y(), 2.6, pal.primary);
        self.painter.draw_text_role(
            summary_text,
            RectF::new(
                ribbon.x + 23.0,
                ribbon.y,
                (badge.x - ribbon.x - 32.0).max(120.0),
                ribbon.h,
            ),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );

        draw_status_pill(
            self.painter,
            badge,
            badge_text,
            Some(IconKind::Check),
            true,
            &pal,
            self.dpi_scale,
            self.text_cache,
        );

        ribbon.bottom() + 10.0
    }

    /// Renders an airy horizontal sub-tab bar with a single solid `primary` active pill.
    pub fn draw_sub_tabs(&mut self, y: f32, tabs: &[(&str, StudioHitTarget, bool)]) -> f32 {
        let pal = self.palette();
        let x = self.content_x();
        let w = self.content_w();
        let bar = RectF::new(x, y, w, 36.0);
        let bar_rad = bar.h * 0.5;

        self.painter
            .fill_rounded_rect(bar, bar_rad, pal.surface_track);
        self.painter.stroke_rounded_rect(
            bar,
            bar_rad,
            pal.outline_variant,
            if pal.is_high_contrast { 1.5 } else { 1.0 },
            false,
        );

        let count = tabs.len().max(1) as f32;
        let inner = bar.inset(3.0, 3.0);
        let cap_rad = inner.h * 0.5;
        let gap = 4.0_f32;
        let tab_w = (inner.w - gap * (count - 1.0)) / count;

        for (i, &(label, target, active)) in tabs.iter().enumerate() {
            let tr = RectF::new(inner.x + i as f32 * (tab_w + gap), inner.y, tab_w, inner.h);
            let st = self.interaction(target, active);
            if active {
                self.painter
                    .fill_rounded_rect(tr, cap_rad, pal.chip_selected_fill);
                self.painter.stroke_rounded_rect(
                    tr,
                    cap_rad,
                    pal.chip_selected_border,
                    if pal.is_high_contrast { 1.5 } else { 1.0 },
                    false,
                );
            } else if st == InteractionState::Hover {
                self.painter
                    .fill_rounded_rect(tr, cap_rad, pal.surface_card_inset.with_alpha(0.7));
            } else if st == InteractionState::Pressed {
                self.painter
                    .fill_rounded_rect(tr, cap_rad, pal.surface_card);
            }
            if st == InteractionState::FocusVisible {
                self.painter.draw_focus_ring(tr, cap_rad, self.theme);
            }
            let ink = if active {
                pal.chip_selected_ink
            } else {
                pal.text_secondary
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

    /// Computes exact wrapped height for [`Self::draw_choice_pills_row`] at row width `w`.
    pub fn choice_pills_row_height(w: f32, description: &str, labels: &[&str]) -> f32 {
        let desc_h = if row_height_for_copy(w.min(580.0), description, 50.0) > 50.0 {
            32.0
        } else {
            17.0
        };
        let mut px = 0.0_f32;
        let mut py = 8.0 + 21.0 + desc_h + 6.0;
        let pill_h = 28.0_f32;
        let gap_x = 8.0_f32;
        let gap_y = 7.0_f32;
        for &label in labels {
            let pw = (label.chars().count() as f32 * 7.1 + 26.0).clamp(76.0, 210.0);
            if px + pw > w && px > 0.0 {
                px = 0.0;
                py += pill_h + gap_y;
            }
            px += pw + gap_x;
        }
        py + pill_h + 12.0
    }

    /// Renders a setting row whose options wrap cleanly underneath as full-pill chips.
    // Row layout helper keeps all row metadata explicit so callers stay declarative.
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
        let pal = self.palette();
        let x = self.row_x();
        let w = self.row_w();
        let max_x = x + w;
        let top_y = y + 8.0;
        let desc_h = if row_height_for_copy(w.min(580.0), description, 50.0) > 50.0 {
            32.0
        } else {
            17.0
        };

        let mut pill_rects: Vec<RectF> = Vec::with_capacity(options.len());
        let mut px = x;
        let mut py = top_y + 21.0 + desc_h + 6.0;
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
        self.draw_row_highlight(full_row, setting_id, &pal);

        self.painter.draw_text_role(
            title,
            RectF::new(x, top_y, w, 18.0),
            TypeRole::RowTitle,
            pal.text_primary,
            TextAlign::Left,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
        self.painter.draw_text_role(
            description,
            RectF::new(x, top_y + 19.0, w.min(580.0), desc_h),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            false,
            desc_h > 20.0,
            self.dpi_scale,
            self.text_cache,
        );

        for (i, (&(label, target), &pr)) in options.iter().zip(pill_rects.iter()).enumerate() {
            let selected = i == active_idx;
            let st = self.interaction(target, selected);
            draw_pill_chip(
                self.painter,
                pr,
                label,
                selected,
                st,
                &pal,
                self.dpi_scale,
                self.text_cache,
            );
            self.push_node(target, pr, A11yRole::TabItem, label, None, selected);
        }

        if draw_bottom_divider {
            self.draw_row_divider(full_row, &pal);
        }
        bottom_y
    }
}
