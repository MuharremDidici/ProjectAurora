//! Focus & Time Desktop Widgets:
//! - `pomodoro`: Precision 60-tick circular dial, bold tabular `25:00`, interactive
//!   `[15d | 25d | 45d]` duration pills (`PomodoroSetMinutes`), solid primary `Başlat/Duraklat`
//!   button, and crisp `Sıfırla` pill!
//! - `countdown`: Elevated milestone hero card with inline renameable title & `-1g`/`+1g` steppers.
//! - `focus-rings`: Thick luminous triple concentric Activity Rings with rounded endcaps,
//!   radial glow highlight, center score, and right-aligned tabular legend!

use std::f32::consts::PI;

use aurora_core::Color;
use aurora_design::{pick_readable_ink_color, TypeRole};
use aurora_render::{IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_hit::{
    countdown_minus_rect, countdown_plus_rect, countdown_title_rect, pomodoro_preset_rects,
    pomodoro_reset_rect, pomodoro_toggle_rect,
};
use crate::desktop::canvas_text::DesktopTextField;
use crate::desktop::skin_frame::{draw_card_header, paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_focus_rings::FocusRingsDesktopWidget;
use crate::desktop::widgets_focus_styles::{
    paint_countdown_flip_days, paint_countdown_ring_milestone, paint_pomodoro_flip_timer,
    paint_pomodoro_minimal, paint_pomodoro_progress_bar,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![
        Box::new(PomodoroDesktopWidget),
        Box::new(CountdownDesktopWidget),
        Box::new(FocusRingsDesktopWidget),
    ]
}

struct PomodoroDesktopWidget;
impl DesktopWidget for PomodoroDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "pomodoro",
            title_tr: "Pomodoro Zamanlayıcı",
            title_en: "Pomodoro Timer",
            variants: &["default", "minimal", "flip-timer", "progress-bar"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::CLOCK_SECONDS,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let body = draw_card_header(
            p,
            tc,
            ctx,
            inner,
            "Pomodoro",
            Some(&format!("Tur #{}", d.pomodoro.sessions_completed)),
        );
        let total = d.pomodoro.total_secs.max(1);
        let prog = (1.0 - (d.pomodoro.remaining_secs as f32 / total as f32)).clamp(0.0, 1.0);
        let ring_col = if d.pomodoro.is_break {
            ctx.theme.state_success
        } else {
            Color::from_hex("#FB7185")
        };
        match normalize_desktop_widget_variant("pomodoro", &ctx.instance.variant) {
            "minimal" => {
                paint_pomodoro_minimal(p, tc, ctx, d, inner, body, prog, ring_col);
                return;
            }
            "flip-timer" => {
                paint_pomodoro_flip_timer(p, tc, ctx, d, inner, body, ring_col);
                return;
            }
            "progress-bar" => {
                paint_pomodoro_progress_bar(p, tc, ctx, d, inner, body, prog, ring_col);
                return;
            }
            _ => {}
        }

        // 1. Precision circular dial with 60 minute ticks + luminous progress arc
        let dial_r = 40.0_f32.min(body.h * 0.44);
        let cx = body.x + dial_r + 6.0;
        let cy = body.center_y();
        if !ctx.theme.is_high_contrast {
            p.fill_radial_glow(
                cx,
                cy,
                dial_r + 12.0,
                dial_r + 12.0,
                ring_col.with_alpha(0.18),
            );
        }
        // 60 radial minute ticks around inner perimeter
        for i in 0..60 {
            let ang = (i as f32 / 60.0) * PI * 2.0 - PI * 0.5;
            let major = i % 5 == 0;
            let r_out = dial_r - 5.5;
            let r_in = r_out - if major { 4.2 } else { 2.0 };
            let col = if major {
                ctx.theme.text_secondary.with_alpha(0.65)
            } else {
                ctx.theme.text_muted.with_alpha(0.32)
            };
            p.draw_line(
                cx + ang.cos() * r_in,
                cy + ang.sin() * r_in,
                cx + ang.cos() * r_out,
                cy + ang.sin() * r_out,
                col,
                if major { 1.1 } else { 0.7 },
                false,
            );
        }
        p.draw_progress_ring(
            cx,
            cy,
            dial_r,
            5.4,
            prog,
            ctx.theme.surface3.with_alpha(0.75),
            ring_col,
        );
        let pct_done = (prog * 100.0).round() as u8;
        p.draw_text_role(
            &format!("{pct_done}%"),
            RectF::new(cx - dial_r + 8.0, cy - 10.0, (dial_r - 8.0) * 2.0, 20.0),
            TypeRole::ControlNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        // 2. Right column: bold tabular `18:42`, status kicker, `[15d | 25d | 45d]` pills, actions
        let (m, s) = (
            d.pomodoro.remaining_secs / 60,
            d.pomodoro.remaining_secs % 60,
        );
        let tx = cx + dial_r + 18.0;
        let tw = (body.right() - tx).max(96.0);
        p.draw_text_role(
            &format!("{m:02}:{s:02}"),
            RectF::new(tx, body.y + 2.0, tw, 30.0),
            TypeRole::WidgetMetric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        let status = if d.pomodoro.is_break {
            if ctx.locale_tr {
                "Kısa Mola"
            } else {
                "Short Break"
            }
        } else if d.pomodoro.running {
            if ctx.locale_tr {
                "Derin Odak Aktif"
            } else {
                "Deep Focus Active"
            }
        } else if ctx.locale_tr {
            "Hazır · Süre Seç"
        } else {
            "Ready · Pick Length"
        };
        p.draw_text_role(
            status,
            RectF::new(tx, body.y + 30.0, tw, 15.0),
            TypeRole::MicroBadge,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        // Interactive `[15d | 25d | 45d]` duration pills
        let active_mins = total / 60;
        for (mins, pr) in pomodoro_preset_rects(inner) {
            let active = active_mins == mins;
            let fill = if active {
                ring_col.with_alpha(0.24)
            } else {
                ctx.theme.control_rest
            };
            let border = if active {
                ring_col
            } else {
                ctx.theme.border_subtle
            };
            let ink = if active {
                ring_col
            } else {
                ctx.theme.text_secondary
            };
            let lbl = if ctx.locale_tr {
                format!("{mins}d")
            } else {
                format!("{mins}m")
            };
            p.fill_rounded_rect(pr, 7.0, fill);
            p.stroke_rounded_rect(pr, 7.0, border, 1.0, false);
            p.draw_text_role(
                &lbl,
                pr,
                TypeRole::MicroBadge,
                ink,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }

        // Solid primary `Başlat / Duraklat` button + tactile `Sıfırla` pill
        let toggle_r = pomodoro_toggle_rect(inner);
        p.fill_rounded_rect(toggle_r, 8.0, ring_col);
        let toggle_lbl = match (d.pomodoro.running, ctx.locale_tr) {
            (true, true) => "Duraklat",
            (true, false) => "Pause",
            (false, true) => "Başlat",
            (false, false) => "Start",
        };
        p.draw_text_role(
            toggle_lbl,
            toggle_r,
            TypeRole::Control,
            pick_readable_ink_color(ring_col),
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        let reset_r = pomodoro_reset_rect(inner);
        p.fill_rounded_rect(reset_r, 8.0, ctx.theme.control_rest);
        p.stroke_rounded_rect(reset_r, 8.0, ctx.theme.border_subtle, 1.0, false);
        p.draw_icon(
            IconKind::Refresh,
            reset_r.center_x(),
            reset_r.center_y(),
            12.0,
            ctx.theme.text_secondary,
        );
    }
}

struct CountdownDesktopWidget;
impl DesktopWidget for CountdownDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "countdown",
            title_tr: "Geri Sayım",
            title_en: "Countdown",
            variants: &["default", "flip-days", "ring-milestone"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::ClearCrystal,
            demand: WidgetDemand::CALENDAR,
            supports_inline_edit: true,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let accent = widget_accent_color(ctx);
        let title = ctx
            .instance
            .countdown_title
            .as_deref()
            .unwrap_or(&d.countdown.title);
        let date = ctx
            .instance
            .countdown_date
            .as_deref()
            .unwrap_or(&d.countdown.target_date);
        let title_focused = ctx.focused_field == Some(DesktopTextField::CountdownTitle);

        let body = if title_focused {
            let tr = countdown_title_rect(inner);
            p.fill_rounded_rect(tr, 6.0, ctx.theme.surface_recessed.with_alpha(0.55));
            p.stroke_rounded_rect(tr, 6.0, accent, 1.5, false);
            p.draw_text_role(
                &format!("{title}|"),
                tr.inset(6.0, 0.0),
                TypeRole::Control,
                ctx.theme.text_primary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            p.draw_text_role(
                date,
                RectF::new(inner.x + inner.w * 0.62, inner.y, inner.w * 0.38, 16.0),
                TypeRole::ControlNumeric,
                accent,
                TextAlign::Right,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
            RectF::new(inner.x, inner.y + 24.0, inner.w, (inner.h - 24.0).max(8.0))
        } else {
            draw_card_header(p, tc, ctx, inner, title, Some(date))
        };

        let days_left = d
            .countdown_days_left
            .saturating_add(ctx.countdown_days_delta)
            .max(0);
        match normalize_desktop_widget_variant("countdown", &ctx.instance.variant) {
            "flip-days" => {
                paint_countdown_flip_days(p, tc, ctx, inner, body, days_left, accent);
                return;
            }
            "ring-milestone" => {
                paint_countdown_ring_milestone(p, tc, ctx, inner, body, days_left, date, accent);
                return;
            }
            _ => {}
        }
        let days_label = if ctx.locale_tr {
            format!("{days_left} Gün")
        } else {
            format!("{days_left} Days")
        };
        if !ctx.theme.is_high_contrast {
            p.fill_radial_glow(
                body.x + 56.0,
                body.y + 30.0,
                72.0,
                34.0,
                accent.with_alpha(0.18),
            );
        }
        p.draw_text_role(
            &days_label,
            RectF::new(body.x, body.y + 8.0, (body.w - 86.0).max(60.0), 42.0),
            TypeRole::WidgetHero,
            accent,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        let minus_r = countdown_minus_rect(inner);
        let plus_r = countdown_plus_rect(inner);
        let (minus_lbl, plus_lbl) = if ctx.locale_tr {
            ("-1g", "+1g")
        } else {
            ("-1d", "+1d")
        };
        for &(r, lbl) in &[(minus_r, minus_lbl), (plus_r, plus_lbl)] {
            p.fill_rounded_rect(r, 7.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(r, 7.0, ctx.theme.border_subtle, 1.0, false);
            p.draw_text_role(
                lbl,
                r,
                TypeRole::MicroBadge,
                ctx.theme.text_primary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }

        let bar = RectF::new(body.x, body.bottom() - 14.0, body.w, 6.5);
        let progress = (1.0 - (days_left as f32 / 90.0)).clamp(0.10, 0.96);
        p.fill_rounded_rect(bar, 3.2, ctx.theme.surface3);
        let fw = (bar.w * progress).max(6.0);
        p.fill_rounded_rect(RectF::new(bar.x, bar.y, fw, bar.h), 3.2, accent);
        p.fill_circle(bar.x + fw, bar.center_y(), 4.2, accent);
    }
}
