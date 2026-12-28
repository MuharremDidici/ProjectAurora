//! Additional museum-grade Desktop Focus & Countdown styles:
//! - `pomodoro`: `minimal` (*Minimal*), `flip-timer` (*Flip Sayaç*), `progress-bar` (*Odak Şeridi*).
//! - `countdown`: `flip-days` (*Flip Gün Kartları*), `ring-milestone` (*Halka Hedef*).

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::canvas_hit::{
    countdown_minus_rect, countdown_plus_rect, pomodoro_preset_rects, pomodoro_reset_rect,
    pomodoro_toggle_rect,
};
use crate::traits::DesktopRenderContext;

fn paint_pomodoro_action_buttons(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    ring_col: Color,
    full_width_toggle: bool,
) {
    let reset_r = pomodoro_reset_rect(inner);
    let toggle_r = if full_width_toggle {
        RectF::new(
            inner.x,
            reset_r.y,
            (reset_r.x - inner.x - 8.0).max(80.0),
            reset_r.h,
        )
    } else {
        pomodoro_toggle_rect(inner)
    };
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

// Direct2D painter helper taking explicit geometry and progress without wrapper struct churn.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_pomodoro_minimal(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    body: RectF,
    prog: f32,
    ring_col: Color,
) {
    let (m, s) = (
        d.pomodoro.remaining_secs / 60,
        d.pomodoro.remaining_secs % 60,
    );
    p.draw_text_role(
        &format!("{m:02}:{s:02}"),
        RectF::new(body.x, body.y + 4.0, body.w, 48.0),
        TypeRole::WidgetHero,
        ctx.theme.text_primary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let bar = RectF::new(body.x + 16.0, body.y + 58.0, (body.w - 32.0).max(40.0), 5.0);
    p.fill_rounded_rect(bar, 2.5, ctx.theme.surface3);
    p.fill_rounded_rect(
        RectF::new(bar.x, bar.y, (bar.w * prog).max(6.0), bar.h),
        2.5,
        ring_col,
    );
    paint_pomodoro_action_buttons(p, tc, ctx, d, inner, ring_col, true);
}

pub(crate) fn paint_pomodoro_flip_timer(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    body: RectF,
    ring_col: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let tile_top = if is_light {
        Color::from_hex("#F1F4F9")
    } else {
        Color::from_hex("#1B202B")
    };
    let tile_bot = if is_light {
        Color::from_hex("#E2E8F0")
    } else {
        Color::from_hex("#12151D")
    };
    let crease = if is_light {
        Color::rgba(15, 23, 42, 0.25)
    } else {
        Color::rgba(0, 0, 0, 0.72)
    };
    let (m, s) = (
        d.pomodoro.remaining_secs / 60,
        d.pomodoro.remaining_secs % 60,
    );
    let tile_w = 45.0_f32;
    let tile_h = 62.0_f32;
    let y0 = body.y + 6.0;
    let min_r = RectF::new(body.x, y0, tile_w, tile_h);
    let sec_r = RectF::new(min_r.right() + 8.0, y0, tile_w, tile_h);

    for (tr, text, col) in [
        (min_r, format!("{m:02}"), ctx.theme.text_primary),
        (sec_r, format!("{s:02}"), ring_col),
    ] {
        p.fill_linear_gradient_rounded(tr, 9.0, tile_top, tile_bot, true);
        p.stroke_rounded_rect(tr, 9.0, ctx.theme.border_subtle, 1.0, false);
        p.draw_text_role(
            &text,
            tr,
            TypeRole::WidgetMetric,
            col,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_line(
            tr.x + 1.0,
            tr.center_y(),
            tr.right() - 1.0,
            tr.center_y(),
            crease,
            1.4,
            false,
        );
    }
    // Colon dots between flip tiles
    p.fill_circle(min_r.right() + 4.0, y0 + 23.0, 1.8, ring_col);
    p.fill_circle(min_r.right() + 4.0, y0 + 39.0, 1.8, ring_col);

    // Right column duration pills aligned with standard hit-test rects
    let total = d.pomodoro.total_secs.max(1);
    let active_mins = total / 60;
    let preset_rects = pomodoro_preset_rects(inner);
    for (mins, pr) in preset_rects {
        let active = active_mins == mins;
        p.fill_rounded_rect(
            pr,
            7.0,
            if active {
                ring_col.with_alpha(0.24)
            } else {
                ctx.theme.control_rest
            },
        );
        p.stroke_rounded_rect(
            pr,
            7.0,
            if active {
                ring_col
            } else {
                ctx.theme.border_subtle
            },
            1.0,
            false,
        );
        p.draw_text_role(
            &format!("{mins}d"),
            pr,
            TypeRole::MicroBadge,
            if active {
                ring_col
            } else {
                ctx.theme.text_secondary
            },
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }

    let st_x = preset_rects[0].1.x;
    let st_w = (body.right() - st_x).max(48.0);
    p.draw_text_role(
        if d.pomodoro.running {
            if ctx.locale_tr {
                "ODAK AKTİF"
            } else {
                "FOCUSING"
            }
        } else if ctx.locale_tr {
            "HAZIR"
        } else {
            "READY"
        },
        RectF::new(st_x, y0 + 8.0, st_w, 16.0),
        TypeRole::MicroBadge,
        ring_col,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    paint_pomodoro_action_buttons(p, tc, ctx, d, inner, ring_col, false);
}

// Direct2D painter helper taking explicit geometry and progress without wrapper struct churn.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_pomodoro_progress_bar(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    body: RectF,
    prog: f32,
    ring_col: Color,
) {
    let (m, s) = (
        d.pomodoro.remaining_secs / 60,
        d.pomodoro.remaining_secs % 60,
    );
    p.draw_text_role(
        &format!("{m:02}:{s:02}"),
        RectF::new(body.x, body.y, 120.0, 34.0),
        TypeRole::WidgetMetric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    // 4 session milestone dots on top-right
    let done_sess = usize::from(d.pomodoro.sessions_completed % 5);
    for i in 0..4usize {
        let dx = body.right() - 62.0 + i as f32 * 16.0;
        let dy = body.y + 16.0;
        let lit = i < done_sess;
        p.fill_circle(
            dx,
            dy,
            4.5,
            if lit {
                ring_col
            } else {
                ctx.theme.surface3.with_alpha(0.80)
            },
        );
    }

    // Thick calibrated focus strip bar
    let strip = RectF::new(body.x, body.y + 42.0, body.w, 16.0);
    p.fill_rounded_rect(strip, 8.0, ctx.theme.surface_recessed.with_alpha(0.55));
    let fw = (strip.w * prog).max(12.0);
    p.fill_rounded_rect(RectF::new(strip.x, strip.y, fw, strip.h), 8.0, ring_col);
    for tick in 1..6 {
        let tx = strip.x + strip.w * (tick as f32 / 6.0);
        p.draw_line(
            tx,
            strip.y + 3.0,
            tx,
            strip.bottom() - 3.0,
            Color::rgba(255, 255, 255, 0.25),
            0.9,
            false,
        );
    }
    paint_pomodoro_action_buttons(p, tc, ctx, d, inner, ring_col, true);
}

/// Countdown Style 2: `flip-days` (*Flip Gün Kartları*) — mechanical split flip digit tiles.
pub(crate) fn paint_countdown_flip_days(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    inner: RectF,
    body: RectF,
    days_left: i32,
    accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let tile_top = if is_light {
        Color::from_hex("#F1F4F9")
    } else {
        Color::from_hex("#1B202B")
    };
    let tile_bot = if is_light {
        Color::from_hex("#E2E8F0")
    } else {
        Color::from_hex("#11141C")
    };
    let crease = if is_light {
        Color::rgba(15, 23, 42, 0.25)
    } else {
        Color::rgba(0, 0, 0, 0.72)
    };
    let digits_str = format!("{:03}", days_left.clamp(0, 999));
    let tile_w = 42.0_f32;
    let tile_h = 56.0_f32;
    let y0 = body.y + 8.0;
    for (i, ch) in digits_str.chars().take(3).enumerate() {
        let tr = RectF::new(body.x + i as f32 * (tile_w + 6.0), y0, tile_w, tile_h);
        p.fill_linear_gradient_rounded(tr, 8.0, tile_top, tile_bot, true);
        p.stroke_rounded_rect(tr, 8.0, ctx.theme.border_subtle, 1.0, false);
        p.draw_text_role(
            &ch.to_string(),
            tr,
            TypeRole::WidgetMetric,
            if i == 2 {
                accent
            } else {
                ctx.theme.text_primary
            },
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_line(
            tr.x + 1.0,
            tr.center_y(),
            tr.right() - 1.0,
            tr.center_y(),
            crease,
            1.3,
            false,
        );
    }
    p.draw_text_role(
        if ctx.locale_tr {
            "GÜN KALDI"
        } else {
            "DAYS LEFT"
        },
        RectF::new(body.x + 150.0, y0 + 18.0, 96.0, 18.0),
        TypeRole::SectionKicker,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    paint_countdown_steppers(p, tc, ctx, inner);
}

/// Countdown Style 3: `ring-milestone` (*Halka Hedef*) — luminous circular milestone ring.
// Direct2D painter helper taking explicit geometry and milestone label without extra allocation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_countdown_ring_milestone(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    inner: RectF,
    body: RectF,
    days_left: i32,
    date: &str,
    accent: Color,
) {
    let r = 36.0_f32.min(body.h * 0.42);
    let cx = body.x + r + 8.0;
    let cy = body.center_y();
    let progress = (1.0 - (days_left as f32 / 90.0)).clamp(0.10, 0.96);
    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(cx, cy, r + 10.0, r + 10.0, accent.with_alpha(0.20));
    }
    p.draw_progress_ring(cx, cy, r, 6.0, progress, ctx.theme.surface3, accent);
    p.draw_text_role(
        &days_left.to_string(),
        RectF::new(cx - r + 6.0, cy - 13.0, (r - 6.0) * 2.0, 22.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        if ctx.locale_tr { "GÜN" } else { "DAYS" },
        RectF::new(cx - r + 6.0, cy + 7.0, (r - 6.0) * 2.0, 13.0),
        TypeRole::MicroBadge,
        accent,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let tx = cx + r + 16.0;
    let tw = (body.right() - tx).max(60.0);
    p.draw_text_role(
        if ctx.locale_tr {
            "Hedef Tarih"
        } else {
            "Target Date"
        },
        RectF::new(tx, body.y + 10.0, tw, 15.0),
        TypeRole::MicroBadge,
        ctx.theme.text_muted,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        date,
        RectF::new(tx, body.y + 26.0, tw, 20.0),
        TypeRole::ChipNumeric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    paint_countdown_steppers(p, tc, ctx, inner);
}

fn paint_countdown_steppers(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    inner: RectF,
) {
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
}
