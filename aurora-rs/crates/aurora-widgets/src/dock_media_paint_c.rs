//! Ten luxury museum-grade Pure Native Direct2D Dock Media styles (Part C: `cd-jewel` and
//! `beo-wheel`), kept strictly `<= 400` prod LOC with zero panics and WCAG AAA contrast.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::pick_readable_ink_color;
use aurora_render::{IconAtlas, IconKind, Painter, RectF, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_album::{album_dominant_color, draw_album_artwork};
use crate::desktop::art_primitives::draw_open_arc;
use crate::dock_catalog::chip_style::paint_chip_backing;
use crate::dock_media_paint::{
    dock_media_beo_button_rects, dock_media_play_badge_rect, draw_dock_album_tile,
    draw_media_hairline_bar, draw_media_two_line_text, draw_play_circle_badge, has_live_track,
    media_progress_0_1, media_title_and_sub,
};
use crate::traits::ChipRenderContext;

// Style 7: `cd-jewel` — Kristal CD Kutusu
pub(crate) fn paint_media_cd_jewel(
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

    let case_h = (r.h - 9.0).clamp(22.0, 31.0);
    let spine_w = 4.6_f32;
    let art_sz = case_h - 3.0;
    let case_r = RectF::new(
        r.x + 5.5,
        r.center_y() - case_h * 0.5,
        spine_w + art_sz + 2.0,
        case_h,
    );

    // Spun silver CD peeking out from behind the acrylic jewel case
    let cd_r = (case_h * 0.44).clamp(10.0, 13.8);
    let (cd_cx, cd_cy) = (case_r.right() - 1.5, case_r.center_y());
    p.fill_circle(
        cd_cx,
        cd_cy + 0.6,
        cd_r + 0.5,
        Color::BLACK.with_alpha(0.18),
    );
    p.fill_circle(
        cd_cx,
        cd_cy,
        cd_r,
        if is_light {
            Color::from_hex("#DCE2EC")
        } else {
            Color::from_hex("#CBD5E1")
        },
    );
    p.stroke_circle(
        cd_cx,
        cd_cy,
        cd_r,
        if is_light {
            Color::rgba(30, 41, 59, 0.32)
        } else {
            Color::rgba(255, 255, 255, 0.55)
        },
        0.85,
        false,
    );

    // Subtle prismatic / iridescent spectral arcs across the exposed silver CD disc
    let pa = if data.media.is_playing { 0.72 } else { 0.40 };
    draw_open_arc(
        p,
        cd_cx,
        cd_cy,
        cd_r * 0.74,
        -68.0,
        -22.0,
        2.3,
        Color::from_hex("#38BDF8").with_alpha(pa),
    );
    draw_open_arc(
        p,
        cd_cx,
        cd_cy,
        cd_r * 0.74,
        -22.0,
        18.0,
        2.3,
        Color::from_hex("#C084FC").with_alpha(pa),
    );
    draw_open_arc(
        p,
        cd_cx,
        cd_cy,
        cd_r * 0.74,
        18.0,
        58.0,
        2.2,
        Color::from_hex("#F472B6").with_alpha(pa * 0.85),
    );
    draw_open_arc(
        p,
        cd_cx,
        cd_cy,
        cd_r * 0.56,
        -50.0,
        42.0,
        1.4,
        Color::from_hex("#34D399").with_alpha(pa * 0.70),
    );
    p.stroke_circle(
        cd_cx,
        cd_cy,
        cd_r * 0.36,
        Color::rgba(255, 255, 255, 0.62),
        0.9,
        false,
    );
    p.fill_circle(
        cd_cx,
        cd_cy,
        cd_r * 0.20,
        if is_light {
            Color::from_hex("#94A3B8")
        } else {
            Color::from_hex("#1E293B")
        },
    );

    // Translucent hinged acrylic jewel case + ridged spine
    let acrylic_fill = if is_light {
        Color::rgba(255, 255, 255, 0.72)
    } else {
        Color::rgba(226, 232, 240, 0.14)
    };
    let acrylic_rim = if is_light {
        Color::rgba(71, 85, 105, 0.34)
    } else {
        Color::rgba(255, 255, 255, 0.36)
    };
    p.fill_rounded_rect(case_r, 3.0, acrylic_fill);
    let spine_r = RectF::new(
        case_r.x + 0.8,
        case_r.y + 0.8,
        spine_w - 0.8,
        case_r.h - 1.6,
    );
    p.fill_rounded_rect(
        spine_r,
        2.0,
        if is_light {
            Color::rgba(148, 163, 184, 0.34)
        } else {
            Color::rgba(255, 255, 255, 0.14)
        },
    );
    let rib_step = (spine_r.h - 4.0) / 6.0;
    for i in 0..6usize {
        let ry = spine_r.y + 2.5 + i as f32 * rib_step;
        p.draw_line(
            spine_r.x + 0.8,
            ry,
            spine_r.right() - 0.8,
            ry,
            acrylic_rim.with_alpha(0.45),
            0.7,
            false,
        );
    }

    let art_r = RectF::new(case_r.x + spine_w + 0.8, case_r.y + 1.5, art_sz, art_sz);
    draw_dock_album_tile(p, atlas, dev_gen, art_r, 2.2, data, tint, ctx);
    p.draw_line(
        art_r.x + 2.0,
        art_r.y + 1.5,
        art_r.right() - 3.0,
        art_r.y + 6.5,
        Color::rgba(255, 255, 255, 0.30),
        1.1,
        false,
    );
    p.stroke_rounded_rect(case_r, 3.0, acrylic_rim, 0.9, false);

    let play_r = dock_media_play_badge_rect(r);
    draw_play_circle_badge(p, play_r, data.media.is_playing, live, tint, ctx);

    let tx = cd_cx + cd_r + 5.5;
    let tw = (play_r.x - 5.0 - tx).max(24.0);
    let (title, sub) = if live {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("CD Hazır", "Kristal Kutu · Oynat".into())
    } else {
        ("CD Ready", "Jewel Case · Play".into())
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
        r.bottom() - 3.4,
        tw,
        1.8,
        media_progress_0_1(data),
        ctx.theme.surface3.with_alpha(0.65),
        tint,
        false,
    );
}

// Style 8: `beo-wheel` — B&O Kadran
pub(crate) fn paint_media_beo_wheel(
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

    let (bg_top, bg_bot) = if is_light {
        (Color::from_hex("#F4F5F7"), Color::from_hex("#E6E9EF"))
    } else {
        (Color::from_hex("#1B1F27"), Color::from_hex("#12151B"))
    };
    p.fill_linear_gradient_rounded(r, rad, bg_top, bg_bot, true);
    p.stroke_rounded_rect(
        r,
        rad,
        if is_light {
            Color::rgba(15, 23, 42, 0.16)
        } else {
            Color::rgba(255, 255, 255, 0.16)
        },
        0.95,
        false,
    );

    // Bang & Olufsen brushed aluminum radial scroll-ring progress dial framing circular artwork
    let wheel_r = ((r.h - 6.0) * 0.5).clamp(12.5, 17.5);
    let (wcx, wcy) = (r.x + 6.0 + wheel_r, r.center_y());
    let ring_col = if is_light {
        Color::from_hex("#D1D6DF")
    } else {
        Color::from_hex("#2C323E")
    };
    let ring_hi = if is_light {
        Color::rgba(255, 255, 255, 0.85)
    } else {
        Color::rgba(255, 255, 255, 0.24)
    };
    p.fill_circle(wcx, wcy, wheel_r, ring_col);
    p.stroke_circle(wcx, wcy, wheel_r, ring_hi, 1.0, false);

    let arc_r = wheel_r - 2.3;
    let knurl_col = if is_light {
        Color::rgba(30, 41, 59, 0.30)
    } else {
        Color::rgba(226, 232, 240, 0.24)
    };
    for i in 0..16 {
        let a = (i as f32 / 16.0) * PI * 2.0;
        p.fill_circle(
            wcx + a.cos() * arc_r,
            wcy + a.sin() * arc_r,
            0.55,
            knurl_col,
        );
    }

    let prog = media_progress_0_1(data);
    draw_open_arc(
        p,
        wcx,
        wcy,
        arc_r,
        -90.0,
        270.0,
        2.0,
        if is_light {
            Color::rgba(15, 23, 42, 0.10)
        } else {
            Color::rgba(255, 255, 255, 0.10)
        },
    );
    if prog > 0.005 {
        let end_deg = -90.0 + prog * 360.0;
        draw_open_arc(p, wcx, wcy, arc_r, -90.0, end_deg, 2.2, tint);
        let ta = end_deg.to_radians();
        p.fill_circle(wcx + ta.cos() * arc_r, wcy + ta.sin() * arc_r, 1.8, tint);
    }

    let art_r_rad = (wheel_r - 4.8).max(7.5);
    let art_rect = RectF::new(
        wcx - art_r_rad,
        wcy - art_r_rad,
        art_r_rad * 2.0,
        art_r_rad * 2.0,
    );
    if live {
        let _ = draw_album_artwork(
            p, atlas, dev_gen, art_rect, art_r_rad, data, tint, ctx.theme,
        );
    } else {
        p.fill_circle(wcx, wcy, art_r_rad, ctx.theme.surface_recessed);
        p.draw_icon(IconKind::Headphones, wcx, wcy, 10.5, tint);
    }
    p.stroke_circle(wcx, wcy, art_r_rad, ring_hi, 0.8, false);

    // Machined right-side play/skip micro controls
    let (play_r, next_r) = dock_media_beo_button_rects(r);
    let play_ico = if data.media.is_playing {
        IconKind::Pause
    } else {
        IconKind::Play
    };
    for (br, ico, primary) in [(play_r, play_ico, true), (next_r, IconKind::Next, false)] {
        let brad = br.h * 0.5;
        let fill = if primary && data.media.is_playing {
            tint
        } else if is_light {
            Color::rgba(255, 255, 255, 0.85)
        } else {
            Color::rgba(255, 255, 255, 0.10)
        };
        let ico_col = if primary && data.media.is_playing {
            pick_readable_ink_color(tint)
        } else if primary {
            tint
        } else {
            ctx.theme.text_primary
        };
        p.fill_rounded_rect(br, brad, fill);
        p.stroke_rounded_rect(
            br,
            brad,
            if primary {
                tint.with_alpha(0.65)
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
            9.5,
            ico_col,
        );
    }

    let tx = wcx + wheel_r + 7.5;
    let tw = (play_r.x - 5.5 - tx).max(24.0);
    let (title, sub) = if live {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("B&O Kadran", "Hazır · Oynat".into())
    } else {
        ("B&O Wheel", "Ready · Play".into())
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
        false,
    );
}
