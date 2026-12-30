use std::f32::consts::PI;

use aurora_core::Color;
use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};

use crate::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

impl Painter<'_> {
    /// Draws a smooth anti-aliased Direct2D circular progress ring starting at 12 o'clock.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_progress_ring(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
        progress_0_1: f32,
        track_color: Color,
        fill_color: Color,
    ) {
        if radius <= 1.0 || thickness <= 0.25 {
            return;
        }
        self.stroke_circle(cx, cy, radius, track_color, thickness, false);
        let p = progress_0_1.clamp(0.0, 1.0);
        if p <= 0.002 {
            return;
        }
        if p >= 0.998 {
            self.stroke_circle(cx, cy, radius, fill_color, thickness, false);
            return;
        }

        let start_ang = -PI * 0.5;
        let sweep = p * PI * 2.0;
        let end_ang = start_ang + sweep;
        let start_pt = D2D_POINT_2F {
            x: cx + start_ang.cos() * radius,
            y: cy + start_ang.sin() * radius,
        };
        let end_pt = D2D_POINT_2F {
            x: cx + end_ang.cos() * radius,
            y: cy + end_ang.sin() * radius,
        };
        let Some(brush) = self.solid_brush(fill_color) else {
            return;
        };

        // SAFETY: `d2d_factory` constructs an open arc path geometry drawn with `round_stroke`.
        unsafe {
            let Ok(geo) = self.gpu.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(start_pt, D2D1_FIGURE_BEGIN_HOLLOW);
            let seg = D2D1_ARC_SEGMENT {
                point: end_pt,
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep > PI {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            };
            sink.AddArc(&seg);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.dc
                    .DrawGeometry(&geo, &brush, thickness, Some(&self.gpu.round_stroke));
            }
        }
    }

    /// Draws an Aurora Crystal v9 precision horizontal slider (Law 3: solid semantic accent fill).
    pub fn draw_slider(
        &self,
        r: RectF,
        value_0_1: f32,
        state: InteractionState,
        theme: &ThemeSnapshot,
    ) {
        self.draw_slider_toned(r, value_0_1, state, theme, true);
    }

    /// Draws an Aurora Crystal v9 horizontal slider with Apple/macOS-style pure-white elevated
    /// circular thumb and optional quiet slate/pearl progress bar when `use_accent` is `false`.
    pub fn draw_slider_toned(
        &self,
        r: RectF,
        value_0_1: f32,
        state: InteractionState,
        theme: &ThemeSnapshot,
        use_accent: bool,
    ) {
        let v = value_0_1.clamp(0.0, 1.0);
        let disabled = state == InteractionState::Disabled;
        let alpha_mul = if disabled { 0.42 } else { 1.0 };
        let thumb_r = if state == InteractionState::Pressed {
            6.5
        } else {
            6.0
        };
        let track_h = 5.0;
        let cy = r.center_y();
        let x0 = r.x + thumb_r;
        let usable_w = (r.w - thumb_r * 2.0).max(2.0);
        let track = RectF::new(x0, cy - track_h * 0.5, usable_w, track_h);
        let is_light = theme.color_mode == aurora_core::ColorMode::Light;
        let is_active_state = matches!(
            state,
            InteractionState::Hover | InteractionState::Pressed | InteractionState::FocusVisible
        );

        let track_col = if theme.is_high_contrast {
            theme.border_strong
        } else if is_light {
            Color::rgba(15, 23, 42, 0.12 * alpha_mul)
        } else {
            Color::rgba(255, 255, 255, 0.15 * alpha_mul)
        };
        self.fill_rounded_rect(track, track_h * 0.5, track_col);

        let active_col = if use_accent || theme.is_high_contrast {
            theme.accent_primary.with_alpha(alpha_mul)
        } else if is_light {
            let a = if is_active_state { 0.84 } else { 0.72 };
            Color::rgba(51, 65, 85, a * alpha_mul)
        } else {
            let a = if is_active_state { 0.94 } else { 0.82 };
            Color::rgba(241, 245, 249, a * alpha_mul)
        };
        let fill_w = (usable_w * v).max(0.0);
        if fill_w > 0.5 {
            let active = RectF::new(x0, cy - track_h * 0.5, fill_w, track_h);
            self.fill_rounded_rect(active, track_h * 0.5, active_col);
        }

        let thumb_x = x0 + usable_w * v;
        if !theme.is_high_contrast {
            let outer_a = if is_light { 0.06 } else { 0.14 };
            let mid_a = if is_light { 0.11 } else { 0.22 };
            let base_a = if is_light { 0.08 } else { 0.16 };
            self.fill_circle(
                thumb_x,
                cy + 0.6,
                thumb_r + 1.8,
                Color::BLACK.with_alpha(outer_a * alpha_mul),
            );
            self.fill_circle(
                thumb_x,
                cy + 1.1,
                thumb_r + 0.9,
                Color::BLACK.with_alpha(mid_a * alpha_mul),
            );
            self.fill_circle(
                thumb_x,
                cy + 1.6,
                thumb_r + 0.2,
                Color::BLACK.with_alpha(base_a * alpha_mul),
            );
        }
        self.fill_circle(thumb_x, cy, thumb_r, Color::WHITE.with_alpha(alpha_mul));
        let (thumb_stroke, stroke_w) = if theme.is_high_contrast {
            (theme.border_strong, 1.5)
        } else if is_light {
            (Color::rgba(15, 23, 42, 0.14 * alpha_mul), 0.8)
        } else {
            (Color::rgba(255, 255, 255, 0.18 * alpha_mul), 0.8)
        };
        self.stroke_circle(thumb_x, cy, thumb_r, thumb_stroke, stroke_w, false);

        if state.shows_focus_ring() {
            self.stroke_circle(
                thumb_x,
                cy,
                thumb_r + 3.0,
                theme.focus_indicator,
                2.0,
                false,
            );
        }
    }

    /// Draws an Aurora Crystal v9 tactile toggle switch (Law 3: solid `accent_primary` + `accent_ink`).
    pub fn draw_toggle_switch(
        &self,
        r: RectF,
        checked: bool,
        state: InteractionState,
        theme: &ThemeSnapshot,
    ) {
        self.draw_toggle_switch_toned(r, checked, state, theme, true);
    }

    /// Draws an Aurora Crystal v9 pill toggle switch (`36x20` proportions) with a crisp pure-white
    /// elevated circular thumb in both Light and Dark themes.
    pub fn draw_toggle_switch_toned(
        &self,
        r: RectF,
        checked: bool,
        state: InteractionState,
        theme: &ThemeSnapshot,
        use_accent: bool,
    ) {
        let disabled = state == InteractionState::Disabled;
        let alpha = if disabled { 0.42 } else { 1.0 };
        let is_light = theme.color_mode == aurora_core::ColorMode::Light;
        let h = r.h.clamp(18.0, 26.0);
        let w = r.w.max(h * 1.8);
        let pill = RectF::new(r.x, r.center_y() - h * 0.5, w, h);
        let rad = h * 0.5;

        let track_base = if checked {
            if use_accent || theme.is_high_contrast {
                if state == InteractionState::Hover && !theme.is_high_contrast {
                    theme.accent_primary.lerp(Color::WHITE, 0.08)
                } else {
                    theme.accent_primary
                }
            } else {
                let emerald = theme.state_success.lerp(
                    Color::from_hex("#059669"),
                    if is_light { 0.12 } else { 0.30 },
                );
                if state == InteractionState::Hover {
                    emerald.lerp(Color::WHITE, 0.08)
                } else {
                    emerald.with_alpha(if is_light { 0.90 } else { 0.88 })
                }
            }
        } else if theme.is_high_contrast {
            theme.surface1
        } else if is_light {
            let a = match state {
                InteractionState::Hover => 0.22,
                InteractionState::Pressed => 0.26,
                _ => 0.16,
            };
            Color::rgba(15, 23, 42, a)
        } else {
            let a = match state {
                InteractionState::Hover => 0.22,
                InteractionState::Pressed => 0.26,
                _ => 0.16,
            };
            Color::rgba(255, 255, 255, a)
        };
        let track_col = track_base.with_alpha(track_base.a * alpha);
        self.fill_rounded_rect(pill, rad, track_col);
        if theme.is_high_contrast {
            self.stroke_rounded_rect(
                pill,
                rad,
                theme.border_strong.with_alpha(alpha),
                theme.material.border_width_dip.max(1.5),
                false,
            );
        } else if !checked {
            let rim = if is_light {
                Color::rgba(15, 23, 42, 0.08 * alpha)
            } else {
                Color::rgba(255, 255, 255, 0.10 * alpha)
            };
            self.stroke_rounded_rect(pill, rad, rim, 0.75, false);
        }

        let thumb_r = (h - 4.0) * 0.5;
        let thumb_x = if checked {
            pill.right() - rad
        } else {
            pill.x + rad
        };
        let thumb_y = pill.center_y();
        if !theme.is_high_contrast {
            self.fill_circle(
                thumb_x,
                thumb_y + 1.1,
                thumb_r + 1.0,
                Color::BLACK.with_alpha(0.08 * alpha),
            );
            self.fill_circle(
                thumb_x,
                thumb_y + 0.85,
                thumb_r + 0.35,
                Color::BLACK.with_alpha(0.18 * alpha),
            );
        }
        let thumb_col = if theme.is_high_contrast {
            if checked {
                theme.accent_ink.with_alpha(alpha)
            } else {
                theme.text_primary.with_alpha(alpha)
            }
        } else {
            Color::WHITE.with_alpha(alpha)
        };
        self.fill_circle(thumb_x, thumb_y, thumb_r, thumb_col);
        if !theme.is_high_contrast && is_light {
            self.stroke_circle(
                thumb_x,
                thumb_y,
                thumb_r,
                Color::rgba(15, 23, 42, 0.10 * alpha),
                0.65,
                false,
            );
        }

        if state.shows_focus_ring() {
            self.draw_focus_ring(pill, rad, theme);
        }
    }

    /// Draws a frameless 2-line tabular Dock / Island widget chip obeying Law 1 (zero glass-on-glass)
    /// and Law 5 (strict 2-line optical budget: `ChipNumeric`/`ChipPrimary` + optional `ChipSecondary`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_dock_chip_2line(
        &self,
        r: RectF,
        icon: Option<IconKind>,
        primary: &str,
        secondary: Option<&str>,
        primary_numeric: bool,
        state: InteractionState,
        theme: &ThemeSnapshot,
        dpi_scale: f32,
        text_cache: &mut TextLayoutCache,
    ) {
        let rad = 10.0f32.min(r.h * 0.45);
        match state {
            InteractionState::Hover => self.fill_rounded_rect(r, rad, theme.control_hover),
            InteractionState::Pressed => self.fill_rounded_rect(r, rad, theme.control_pressed),
            InteractionState::Selected => {
                self.fill_rounded_rect(r, rad, theme.selection_fill);
                self.stroke_rounded_rect(r, rad, theme.accent_primary, 1.2, false);
            }
            InteractionState::FocusVisible => self.draw_focus_ring(r, rad, theme),
            _ => {}
        }

        let pad_x = 8.0;
        let mut text_x = r.x + pad_x;
        if let Some(kind) = icon {
            let icon_sz = 15.0;
            self.draw_icon(
                kind,
                text_x + icon_sz * 0.5,
                r.center_y(),
                icon_sz,
                theme.text_primary,
            );
            text_x += icon_sz + 7.0;
        }
        let text_w = (r.right() - pad_x - text_x).max(4.0);
        let primary_role = if primary_numeric {
            TypeRole::ChipNumeric
        } else {
            TypeRole::ChipPrimary
        };

        if let Some(sec) = secondary {
            self.draw_text_role(
                primary,
                RectF::new(text_x, r.y + 5.0, text_w, 16.0),
                primary_role,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
            self.draw_text_role(
                sec,
                RectF::new(text_x, r.y + 21.0, text_w, 14.0),
                TypeRole::ChipSecondary,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        } else {
            self.draw_text_role(
                primary,
                RectF::new(text_x, r.y, text_w, r.h),
                primary_role,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        }
    }

    /// Draws a non-destructive live status dot (e.g. Microsoft Teams presence jewel) above an icon.
    pub fn draw_presence_jewel(&self, cx: f32, cy: f32, status_color: Color, ring_bg: Color) {
        self.fill_circle(cx, cy, 5.0, ring_bg);
        self.fill_circle(cx, cy, 3.6, status_color);
    }

    /// Draws a crisp tabular unread notification badge (`MicroBadge`, `DESIGN_SYSTEM.md` §7).
    pub fn draw_unread_badge(
        &self,
        cx: f32,
        cy: f32,
        count: u32,
        theme: &ThemeSnapshot,
        dpi_scale: f32,
        text_cache: &mut TextLayoutCache,
    ) {
        if count == 0 {
            return;
        }
        let label = if count > 99 {
            "99+".to_string()
        } else {
            count.to_string()
        };
        let w = match label.len() {
            0 | 1 => 15.0,
            2 => 19.0,
            _ => 24.0,
        };
        let h = 15.0;
        let rect = RectF::new(cx - w * 0.5, cy - h * 0.5, w, h);
        self.fill_rounded_rect(rect, h * 0.5, theme.state_danger);
        self.stroke_rounded_rect(rect, h * 0.5, theme.surface1, 1.2, false);
        let ink = aurora_design::pick_readable_ink_color(theme.state_danger);
        self.draw_text_role(
            &label,
            rect,
            TypeRole::MicroBadge,
            ink,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }
}
