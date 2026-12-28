//! Ten luxury museum-grade Pure Native Direct2D Dock Media styles (Part B: `controls`,
//! `waveform`, `cassette`, and `compact`) keeping every source module cleanly `<= 450` LOC.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, TypeRole};
use aurora_render::{IconAtlas, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_album::album_dominant_color;
use crate::dock_catalog::chip_style::paint_chip_backing;
use crate::dock_media_paint::{
    dock_media_controls_button_rects, draw_dock_album_tile, draw_media_hairline_bar,
    draw_media_two_line_text, has_live_track, media_progress_0_1, media_title_and_sub,
};
use crate::traits::ChipRenderContext;

// Style 3: `controls` — Tam Kontrollü
pub(crate) fn paint_media_controls(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let live = has_live_track(data);
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let tint = album_dominant_color(data, ctx.theme.accent_primary);
    let rad = 10.0_f32.min(r.h * 0.44);
    p.fill_rounded_rect(r, rad, ctx.theme.control_rest);
    p.stroke_rounded_rect(r, rad, ctx.theme.border_subtle, 0.9, false);

    let art_sz = (r.h - 11.0).clamp(19.0, 27.0);
    let art_r = RectF::new(r.x + 6.0, r.center_y() - art_sz * 0.5, art_sz, art_sz);
    draw_dock_album_tile(p, atlas, dev_gen, art_r, 6.0, data, tint, ctx);

    let (prev_r, play_r, next_r) = dock_media_controls_button_rects(r);
    let tray = RectF::new(
        prev_r.x - 2.5,
        prev_r.y - 2.0,
        next_r.right() - prev_r.x + 5.0,
        prev_r.h + 4.0,
    );
    p.fill_rounded_rect(
        tray,
        8.5,
        ctx.theme
            .surface_recessed
            .with_alpha(if is_light { 0.55 } else { 0.48 }),
    );
    p.stroke_rounded_rect(tray, 8.5, ctx.theme.border_subtle, 0.75, false);

    let tx = art_r.right() + 6.5;
    let tw = (tray.x - 6.0 - tx).max(20.0);
    let (title, sub) = if live {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("Medya Hazır", "Kontroller".into())
    } else {
        ("Media Ready", "Controls".into())
    };
    draw_media_two_line_text(
        p,
        tc,
        ctx,
        tx,
        tw,
        title,
        &sub,
        ctx.theme.text_primary,
        ctx.theme.text_secondary,
        true,
    );
    draw_media_hairline_bar(
        p,
        tx,
        r.bottom() - 3.6,
        tw,
        2.2,
        media_progress_0_1(data),
        ctx.theme.surface3.with_alpha(0.75),
        tint,
        false,
    );

    let play_ico = if data.media.is_playing {
        IconKind::Pause
    } else {
        IconKind::Play
    };
    for (br, ico, primary) in [
        (prev_r, IconKind::Prev, false),
        (play_r, play_ico, true),
        (next_r, IconKind::Next, false),
    ] {
        let brad = (br.h * 0.36).clamp(5.0, 8.0);
        p.fill_rounded_rect(
            br,
            brad,
            if primary {
                tint
            } else {
                ctx.theme.control_rest
            },
        );
        p.stroke_rounded_rect(
            br,
            brad,
            if primary {
                tint.with_alpha(0.92)
            } else {
                ctx.theme.border_subtle
            },
            0.85,
            false,
        );
        p.draw_icon(
            ico,
            br.center_x()
                + if primary && !data.media.is_playing {
                    0.5
                } else {
                    0.0
                },
            br.center_y(),
            10.5,
            if primary {
                pick_readable_ink_color(tint)
            } else {
                ctx.theme.text_primary
            },
        );
    }
}

// Style 4: `waveform` — Canlı Dalga
pub(crate) fn paint_media_waveform(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let tint = album_dominant_color(data, ctx.theme.accent_primary);
    let harmony = Color::from_hex("#38BDF8");
    let rad = 10.0_f32.min(r.h * 0.44);
    p.fill_rounded_rect(r, rad, ctx.theme.control_rest);
    p.stroke_rounded_rect(r, rad, ctx.theme.border_subtle, 0.9, false);

    let art_sz = (r.h - 11.0).clamp(19.0, 27.0);
    let art_r = RectF::new(r.x + 6.0, r.center_y() - art_sz * 0.5, art_sz, art_sz);
    draw_dock_album_tile(p, atlas, dev_gen, art_r, 6.0, data, tint, ctx);

    let eq_w = 48.0_f32;
    let eq_r = RectF::new(
        r.right() - 6.0 - eq_w,
        r.y + 5.5,
        eq_w,
        (r.h - 11.0).max(16.0),
    );
    p.fill_rounded_rect(eq_r, 6.5, ctx.theme.surface_recessed.with_alpha(0.55));
    if data.media.is_playing && !ctx.theme.is_high_contrast {
        let clipped = p.push_rounded_clip(eq_r, 6.5);
        p.fill_radial_glow(
            eq_r.center_x(),
            eq_r.center_y(),
            eq_r.w * 0.58,
            eq_r.h * 0.65,
            tint.with_alpha(if is_light { 0.16 } else { 0.24 }),
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }
    p.stroke_rounded_rect(eq_r, 6.5, ctx.theme.border_subtle, 0.7, false);

    let bars = 9usize;
    let bar_w = 2.4_f32;
    let gap = ((eq_r.w - 8.0 - bar_w * bars as f32) / (bars as f32 - 1.0)).max(1.4);
    let half_max = ((eq_r.h - 6.0) * 0.5).max(4.0);
    let idle_pattern = [0.24_f32, 0.40, 0.30, 0.52, 0.64, 0.48, 0.34, 0.42, 0.24];
    for (i, &idle_amp) in idle_pattern.iter().enumerate() {
        let amp = if data.media.is_playing {
            let s0 = data.spectrum_bars.get(i % 8).copied().unwrap_or(0.50);
            let s1 = data.spectrum_bars.get((i + 3) % 8).copied().unwrap_or(0.45);
            ((s0 * 0.72 + s1 * 0.28) * 1.05).clamp(0.24, 1.0)
        } else {
            idle_amp
        };
        let bh = (half_max * amp).max(2.0);
        let bx = eq_r.x + 4.0 + i as f32 * (bar_w + gap);
        let cy = eq_r.center_y();
        let top_col = if data.media.is_playing {
            if i % 2 == 0 {
                tint
            } else {
                harmony
            }
        } else {
            tint.with_alpha(0.48)
        };
        p.fill_rounded_rect(RectF::new(bx, cy - bh, bar_w, bh), 1.2, top_col);
        p.fill_rounded_rect(
            RectF::new(bx, cy + 0.6, bar_w, (bh * 0.78).max(1.5)),
            1.2,
            top_col.with_alpha(if data.media.is_playing { 0.52 } else { 0.28 }),
        );
    }

    let tx = art_r.right() + 7.0;
    let tw = (eq_r.x - 6.0 - tx).max(24.0);
    let (title, sub) = media_title_and_sub(data, ctx.locale_tr);
    draw_media_two_line_text(
        p,
        tc,
        ctx,
        tx,
        tw,
        title,
        &sub,
        ctx.theme.text_primary,
        ctx.theme.text_secondary,
        true,
    );
    draw_media_hairline_bar(
        p,
        tx,
        r.bottom() - 3.6,
        tw,
        2.0,
        media_progress_0_1(data),
        ctx.theme.surface3.with_alpha(0.70),
        tint,
        false,
    );
}

// Style 5: `cassette` — Braun Kaset
pub(crate) fn paint_media_cassette(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let braun_orange = Color::from_hex("#F97316");
    let amber = Color::from_hex("#F59E0B");
    let (c_top, c_bot, ink, sub_ink) = if is_light {
        (
            Color::from_hex("#ECEEF2"),
            Color::from_hex("#D6DBE3"),
            Color::from_hex("#111827"),
            Color::from_hex("#4B5563"),
        )
    } else {
        (
            Color::from_hex("#252A34"),
            Color::from_hex("#151820"),
            Color::from_hex("#F3F4F6"),
            Color::from_hex("#9CA3AF"),
        )
    };
    p.fill_linear_gradient_rounded(r, 8.0, c_top, c_bot, true);
    p.stroke_rounded_rect(
        r,
        8.0,
        if is_light {
            Color::rgba(15, 23, 42, 0.24)
        } else {
            Color::rgba(255, 255, 255, 0.18)
        },
        1.0,
        false,
    );
    for &(sx, sy) in &[
        (r.x + 4.5, r.y + 4.5),
        (r.right() - 4.5, r.y + 4.5),
        (r.x + 4.5, r.bottom() - 4.5),
        (r.right() - 4.5, r.bottom() - 4.5),
    ] {
        p.fill_circle(sx, sy, 1.4, sub_ink.with_alpha(0.55));
        p.draw_line(
            sx - 0.9,
            sy,
            sx + 0.9,
            sy,
            if is_light {
                Color::rgba(255, 255, 255, 0.65)
            } else {
                Color::rgba(0, 0, 0, 0.65)
            },
            0.6,
            false,
        );
    }

    let win_w = 56.0_f32;
    let win_h = (r.h - 11.0).clamp(19.0, 28.0);
    let win = RectF::new(r.x + 7.5, r.center_y() - win_h * 0.5, win_w, win_h);
    p.fill_rounded_rect(win, 5.0, Color::from_hex("#0C0E13"));
    p.stroke_rounded_rect(win, 5.0, braun_orange.with_alpha(0.52), 0.9, false);

    let prog = media_progress_0_1(data);
    let rcy = win.y + win.h * 0.43;
    let (left_cx, right_cx) = (win.x + 15.0, win.right() - 15.0);
    p.fill_rect(
        RectF::new(left_cx, rcy - 2.6, right_cx - left_cx, 5.2),
        Color::from_hex("#92400E").with_alpha(0.75),
    );
    let reel_r = (win_h * 0.31).clamp(5.6, 7.6);
    let phase = if data.media.is_playing { 0.48 } else { 0.0 };
    for (idx, rcx) in [left_cx, right_cx].iter().enumerate() {
        let pack_r = reel_r
            + if idx == 0 {
                (1.0 - prog) * 1.4
            } else {
                prog * 1.4
            };
        p.fill_circle(*rcx, rcy, pack_r, Color::from_hex("#291A12"));
        p.fill_circle(*rcx, rcy, reel_r, Color::from_hex("#1F242D"));
        p.stroke_circle(
            *rcx,
            rcy,
            reel_r,
            Color::rgba(255, 255, 255, 0.30),
            0.8,
            false,
        );
        for sp in 0..3 {
            let a = (sp as f32 / 3.0) * PI * 2.0 + phase;
            p.draw_line(
                *rcx + a.cos() * 1.8,
                rcy + a.sin() * 1.8,
                *rcx + a.cos() * (reel_r - 1.3),
                rcy + a.sin() * (reel_r - 1.3),
                Color::from_hex("#E5E7EB"),
                1.0,
                false,
            );
        }
        p.fill_circle(*rcx, rcy, 2.0, braun_orange);
    }

    let tension = if data.media.is_playing {
        (0.45 + prog * 0.45).clamp(0.25, 0.96)
    } else {
        0.18
    };
    draw_media_hairline_bar(
        p,
        win.x + 6.0,
        win.bottom() - 4.5,
        win.w - 12.0,
        2.4,
        tension,
        Color::rgba(255, 255, 255, 0.14),
        amber,
        false,
    );

    let tx = win.right() + 7.0;
    let tw = (r.right() - 15.0 - tx).max(24.0);
    let (title, sub) = if has_live_track(data) {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("TP-7 Kaset", "Hazır · Beklemede".into())
    } else {
        ("TP-7 Tape", "Ready · Standby".into())
    };
    draw_media_two_line_text(p, tc, ctx, tx, tw, title, &sub, ink, sub_ink, false);

    let led_col = if data.media.is_playing {
        braun_orange
    } else {
        sub_ink.with_alpha(0.65)
    };
    p.fill_circle(r.right() - 8.5, r.center_y(), 4.5, led_col.with_alpha(0.26));
    p.fill_circle(r.right() - 8.5, r.center_y(), 2.5, led_col);
}

// Style 6: `compact` — Minimal Rozet
pub(crate) fn paint_media_compact(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let pill = r.inset(1.0, 4.0);
    let rad = pill.h * 0.5;
    let live = has_live_track(data);
    let tint = album_dominant_color(data, ctx.theme.accent_primary);

    p.fill_rounded_rect(
        pill,
        rad,
        if data.media.is_playing {
            tint.with_alpha(0.18)
        } else {
            ctx.theme.control_rest
        },
    );
    p.stroke_rounded_rect(
        pill,
        rad,
        if data.media.is_playing {
            tint.with_alpha(0.58)
        } else {
            ctx.theme.border_subtle
        },
        0.95,
        false,
    );

    let led_x = pill.x + 11.0;
    let led_col = if data.media.is_playing {
        tint
    } else if live {
        ctx.theme.state_warning
    } else {
        ctx.theme.text_muted
    };
    p.fill_circle(led_x, pill.center_y(), 5.5, led_col.with_alpha(0.28));
    p.fill_circle(led_x, pill.center_y(), 2.8, led_col);

    let eq_x = led_x + 8.5;
    let heights = if data.media.is_playing {
        [6.5_f32, 12.0, 8.5]
    } else {
        [3.5_f32, 5.2, 3.5]
    };
    for (i, bh) in heights.iter().enumerate() {
        p.fill_rounded_rect(
            RectF::new(eq_x + i as f32 * 3.6, pill.center_y() - bh * 0.5, 2.2, *bh),
            1.1,
            if data.media.is_playing {
                tint
            } else {
                ctx.theme.text_muted.with_alpha(0.65)
            },
        );
    }

    let tx = eq_x + 13.5;
    let tw = (pill.right() - 8.0 - tx).max(20.0);
    let title = if live {
        data.media.title.as_str()
    } else if ctx.locale_tr {
        "Medya"
    } else {
        "Media"
    };
    p.draw_text_role(
        title,
        RectF::new(tx, pill.y, tw, pill.h),
        TypeRole::ChipPrimary,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}
