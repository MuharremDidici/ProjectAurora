//! Flagship Desktop Media Player styles (part B):
//! `minimal-wave` (*Minimal Dalga*) and `cassette` (*Braun Kaset*).

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::{album_dominant_color, draw_segmented_bar};
use crate::desktop::skin_frame::{paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_media::format_mmss;
use crate::traits::DesktopRenderContext;

/// Style 4: `minimal-wave` (*Minimal Dalga*) — ultra-clean editorial typography,
/// 16-bar symmetric acoustic waveform, and hairline progress track.
pub(crate) fn paint_minimal_wave(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
) {
    let inner = paint_desktop_skin_frame(p, ctx);
    let accent = widget_accent_color(ctx);
    let art_tint = album_dominant_color(d, accent);

    let btn_y = inner.y + 4.0;
    let next_r = RectF::new(inner.right() - 24.0, btn_y, 24.0, 24.0);
    let play_r = RectF::new(next_r.x - 30.0, btn_y, 26.0, 24.0);
    let prev_r = RectF::new(play_r.x - 28.0, btn_y, 24.0, 24.0);
    let tw = (prev_r.x - inner.x - 10.0).max(60.0);

    p.draw_text_role(
        &d.media.title,
        RectF::new(inner.x, inner.y, tw, 20.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.media.artist, d.media.app_name),
        RectF::new(inner.x, inner.y + 19.0, tw, 15.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    p.draw_icon(
        IconKind::Prev,
        prev_r.center_x(),
        prev_r.center_y(),
        11.0,
        ctx.theme.text_secondary,
    );
    p.fill_rounded_rect(play_r, 12.0, art_tint);
    p.draw_icon(
        if d.media.is_playing {
            IconKind::Pause
        } else {
            IconKind::Play
        },
        play_r.center_x(),
        play_r.center_y(),
        11.5,
        pick_readable_ink_color(art_tint),
    );
    p.draw_icon(
        IconKind::Next,
        next_r.center_x(),
        next_r.center_y(),
        11.0,
        ctx.theme.text_secondary,
    );

    let prog = if d.media.duration_secs > 0 {
        (d.media.position_secs as f32 / d.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.55
    };
    let wave_r = RectF::new(
        inner.x,
        inner.y + 42.0,
        inner.w,
        (inner.h - 68.0).clamp(24.0, 44.0),
    );
    let bars = 16usize;
    let bar_w = ((wave_r.w - 15.0 * 6.0) / bars as f32).clamp(4.0, 10.0);
    let total_w = bars as f32 * bar_w + (bars - 1) as f32 * 6.0;
    let start_x = wave_r.center_x() - total_w * 0.5;
    let pattern: [f32; 16] = [
        0.26, 0.48, 0.72, 0.56, 0.92, 0.80, 0.64, 1.00, 0.86, 0.70, 0.94, 0.60, 0.76, 0.50, 0.38,
        0.24,
    ];
    for (i, &amp) in pattern.iter().enumerate() {
        let bx = start_x + i as f32 * (bar_w + 6.0);
        let bh = (wave_r.h * amp).max(6.0);
        let by = wave_r.center_y() - bh * 0.5;
        let frac = (i as f32 + 0.5) / bars as f32;
        let col = if frac <= prog {
            art_tint
        } else {
            ctx.theme.surface3.with_alpha(0.85)
        };
        p.fill_rounded_rect(RectF::new(bx, by, bar_w, bh), bar_w * 0.5, col);
    }

    let line_y = inner.bottom() - 16.0;
    p.fill_rounded_rect(
        RectF::new(inner.x, line_y, inner.w, 2.2),
        1.1,
        ctx.theme.surface3,
    );
    p.fill_rounded_rect(
        RectF::new(inner.x, line_y, (inner.w * prog).max(3.0), 2.2),
        1.1,
        art_tint,
    );
    p.fill_circle(inner.x + inner.w * prog, line_y + 1.1, 3.6, art_tint);
    p.draw_text_role(
        &format_mmss(d.media.position_secs),
        RectF::new(inner.x, inner.bottom() - 11.0, 48.0, 13.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format_mmss(d.media.duration_secs),
        RectF::new(inner.right() - 48.0, inner.bottom() - 11.0, 48.0, 13.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

/// Style 5: `cassette` (*Braun Kaset*) — Teenage Engineering / Dieter Rams matte aluminum
/// cassette instrument with dual spoked tape reels, orange VU meter bar & mechanical keys.
pub(crate) fn paint_braun_cassette(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
) {
    let r = ctx.bounds;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let braun_orange = Color::from_hex("#F97316");

    let chassis_top = if is_light {
        Color::from_hex("#EBECEF")
    } else {
        Color::from_hex("#23262D")
    };
    let chassis_bot = if is_light {
        Color::from_hex("#D7DAE0")
    } else {
        Color::from_hex("#17191F")
    };
    let ink = if is_light {
        Color::from_hex("#111827")
    } else {
        Color::from_hex("#F3F4F6")
    };
    let sub_ink = if is_light {
        Color::from_hex("#4B5563")
    } else {
        Color::from_hex("#9CA3AF")
    };

    p.draw_soft_shadow(r, 12.0, 0.42, 7.0, 11.0);
    p.fill_linear_gradient_rounded(r, 12.0, chassis_top, chassis_bot, true);
    p.stroke_rounded_rect(
        r,
        12.0,
        if is_light {
            Color::rgba(15, 23, 42, 0.22)
        } else {
            Color::rgba(255, 255, 255, 0.16)
        },
        1.2,
        false,
    );
    for &(sx, sy) in &[
        (r.x + 8.0, r.y + 8.0),
        (r.right() - 8.0, r.y + 8.0),
        (r.x + 8.0, r.bottom() - 8.0),
        (r.right() - 8.0, r.bottom() - 8.0),
    ] {
        p.fill_circle(sx, sy, 2.1, sub_ink.with_alpha(0.45));
    }

    let inner = r.inset(14.0, 11.0);
    p.draw_text_role(
        "TP-7 · AURORA DECK",
        RectF::new(inner.x, inner.y, 130.0, 14.0),
        TypeRole::MicroBadge,
        sub_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let vu_r = RectF::new(inner.right() - 108.0, inner.y + 3.0, 108.0, 7.0);
    let vu_level = if d.media.is_playing { 0.76 } else { 0.14 };
    draw_segmented_bar(
        p,
        vu_r,
        vu_level,
        12,
        braun_orange,
        sub_ink.with_alpha(0.22),
    );

    let win = RectF::new(inner.x, inner.y + 18.0, inner.w, 56.0);
    p.fill_rounded_rect(win, 8.0, Color::from_hex("#0E1015"));
    p.stroke_rounded_rect(win, 8.0, Color::rgba(255, 255, 255, 0.12), 1.0, false);

    let reel_r = 18.5_f32;
    let left_cx = win.x + 42.0;
    let right_cx = win.right() - 42.0;
    let rcy = win.center_y();
    p.fill_rect(
        RectF::new(left_cx, rcy - 5.5, right_cx - left_cx, 11.0),
        Color::from_hex("#451A03").with_alpha(0.62),
    );
    for (rcx, tape_pack) in [(left_cx, 23.0_f32), (right_cx, 20.5_f32)] {
        p.fill_circle(rcx, rcy, tape_pack, Color::from_hex("#29170D"));
        p.fill_circle(rcx, rcy, reel_r, Color::from_hex("#1F232B"));
        p.stroke_circle(
            rcx,
            rcy,
            reel_r,
            Color::rgba(255, 255, 255, 0.25),
            1.0,
            false,
        );
        for sp in 0..6 {
            let a = (sp as f32 / 6.0) * PI * 2.0 + 0.3;
            p.draw_line(
                rcx + a.cos() * 6.5,
                rcy + a.sin() * 6.5,
                rcx + a.cos() * (reel_r - 2.5),
                rcy + a.sin() * (reel_r - 2.5),
                Color::from_hex("#E5E7EB"),
                1.6,
                false,
            );
        }
        p.fill_circle(rcx, rcy, 5.5, Color::from_hex("#0B0D12"));
        p.stroke_circle(rcx, rcy, 5.5, braun_orange, 1.1, false);
    }

    let mid_r = RectF::new(
        left_cx + 26.0,
        win.y + 10.0,
        (right_cx - left_cx - 52.0).max(60.0),
        36.0,
    );
    p.draw_text_role(
        &d.media.title,
        RectF::new(mid_r.x, mid_r.y, mid_r.w, 19.0),
        TypeRole::ChipPrimary,
        Color::from_hex("#F8FAFC"),
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &d.media.artist,
        RectF::new(mid_r.x, mid_r.y + 18.0, mid_r.w, 15.0),
        TypeRole::MicroBadge,
        Color::from_hex("#9CA3AF"),
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let ky = inner.bottom() - 26.0;
    let keys = [
        (RectF::new(inner.x, ky, 34.0, 24.0), IconKind::Prev, false),
        (
            RectF::new(inner.x + 40.0, ky, 46.0, 24.0),
            if d.media.is_playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            true,
        ),
        (
            RectF::new(inner.x + 92.0, ky, 34.0, 24.0),
            IconKind::Next,
            false,
        ),
    ];
    for (kr, ico, primary) in keys {
        let key_fill = if primary {
            braun_orange
        } else if is_light {
            Color::from_hex("#F8FAFC")
        } else {
            Color::from_hex("#2E323C")
        };
        p.fill_rounded_rect(kr, 5.0, key_fill);
        p.stroke_rounded_rect(kr, 5.0, ink.with_alpha(0.18), 1.0, false);
        p.draw_icon(
            ico,
            kr.center_x(),
            kr.center_y(),
            11.0,
            if primary {
                Color::from_hex("#FFFFFF")
            } else {
                ink
            },
        );
    }

    let cnt_r = RectF::new(inner.right() - 104.0, ky, 104.0, 24.0);
    p.fill_rounded_rect(cnt_r, 5.0, Color::from_hex("#0E1015"));
    p.draw_text_role(
        &format!(
            "{} / {}",
            format_mmss(d.media.position_secs),
            format_mmss(d.media.duration_secs)
        ),
        cnt_r,
        TypeRole::ControlNumeric,
        braun_orange,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
