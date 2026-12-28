//! Ten luxury museum-grade Pure Native Direct2D Dock Media styles (Part D: `vinyl`,
//! `vu-analog`, and `stage-glass`), kept strictly `<= 500` prod LOC with zero panics.

use aurora_core::{Color, ColorMode};
use aurora_design::pick_readable_ink_color;
use aurora_render::{FontFamily, IconAtlas, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_album::{album_dominant_color, draw_album_artwork};
use crate::desktop::art_primitives::draw_open_arc;
use crate::dock_catalog::chip_style::paint_chip_backing;
use crate::dock_media_paint::{
    dock_media_controls_button_rects, dock_media_play_badge_rect, draw_dock_album_tile,
    draw_media_two_line_text, draw_play_circle_badge, has_live_track, media_progress_0_1,
    media_title_and_sub,
};
use crate::traits::ChipRenderContext;

// Style 9: `vu-analog` — Analog VU Metre
pub(crate) fn paint_media_vu_analog(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    data: &WidgetDataSnapshot,
) {
    paint_chip_backing(p, ctx);
    let r = ctx.bounds;
    let live = has_live_track(data);
    let playing = data.media.is_playing && live;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let tint = album_dominant_color(data, ctx.theme.accent_primary);
    let rad = 9.0_f32.min(r.h * 0.42);

    let (frame_top, frame_bot) = if is_light {
        (Color::from_hex("#EDEAE3"), Color::from_hex("#DDD7CB"))
    } else {
        (Color::from_hex("#221E1B"), Color::from_hex("#141210"))
    };
    p.fill_linear_gradient_rounded(r, rad, frame_top, frame_bot, true);
    p.stroke_rounded_rect(
        r,
        rad,
        if is_light {
            Color::rgba(68, 54, 38, 0.28)
        } else {
            Color::rgba(245, 208, 138, 0.24)
        },
        1.0,
        false,
    );

    // Warm backlit analog VU glass instrument window on the left
    let vu_w = 58.0_f32;
    let vu_h = (r.h - 10.0).clamp(22.0, 30.0);
    let vu_r = RectF::new(r.x + 5.5, r.center_y() - vu_h * 0.5, vu_w, vu_h);
    let (glass_top, glass_bot) = if playing {
        (Color::from_hex("#FFF4CC"), Color::from_hex("#F5CA6E"))
    } else if is_light {
        (Color::from_hex("#E6DFCE"), Color::from_hex("#D4C9B1"))
    } else {
        (Color::from_hex("#3A3122"), Color::from_hex("#262016"))
    };
    p.fill_linear_gradient_rounded(vu_r, 4.5, glass_top, glass_bot, true);
    let clipped = p.push_rounded_clip(vu_r, 4.5);
    if playing && !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            vu_r.center_x(),
            vu_r.y + 4.0,
            vu_r.w * 0.60,
            vu_r.h * 0.72,
            Color::rgba(255, 248, 220, 0.55),
        );
    }

    let (piv_x, piv_y) = (vu_r.center_x(), vu_r.bottom() + 4.0);
    let scale_r = vu_r.h * 0.86;
    let scale_ink = if playing || is_light {
        Color::from_hex("#27201A")
    } else {
        Color::from_hex("#D6C7A9")
    };
    let peak_red = Color::from_hex("#DC2626");

    draw_open_arc(p, piv_x, piv_y, scale_r, -142.0, -72.0, 1.0, scale_ink);
    draw_open_arc(p, piv_x, piv_y, scale_r, -72.0, -38.0, 1.9, peak_red);

    // 9 calibration ticks across `-20..0..+3 dB` with red peak zone
    for i in 0..9 {
        let deg = -142.0 + (i as f32 / 8.0) * 104.0;
        let ang = deg.to_radians();
        let major = i % 2 == 0;
        let r0 = scale_r - if major { 3.4 } else { 2.0 };
        p.draw_line(
            piv_x + ang.cos() * r0,
            piv_y + ang.sin() * r0,
            piv_x + ang.cos() * (scale_r + 1.0),
            piv_y + ang.sin() * (scale_r + 1.0),
            if deg >= -72.0 { peak_red } else { scale_ink },
            if major { 1.05 } else { 0.75 },
            false,
        );
    }

    p.draw_text(
        "VU",
        RectF::new(vu_r.x, vu_r.bottom() - 15.0, vu_r.w, 9.0),
        6.8,
        700,
        scale_ink.with_alpha(0.78),
        FontFamily::Ui,
        TextAlign::Center,
        true,
        false,
    );

    // Live needle deflection from spectrum RMS (or resting at -20 dB when idle)
    let vu_level = if playing {
        let avg: f32 =
            data.spectrum_bars.iter().copied().sum::<f32>() / data.spectrum_bars.len() as f32;
        (avg * 1.12).clamp(0.18, 0.94)
    } else {
        0.04
    };
    let na = (-140.0 + vu_level * 98.0).to_radians();
    let (tip_x, tip_y) = (
        piv_x + na.cos() * (scale_r + 1.5),
        piv_y + na.sin() * (scale_r + 1.5),
    );
    p.draw_line(
        piv_x + 0.8,
        piv_y,
        tip_x + 0.8,
        tip_y + 0.8,
        Color::BLACK.with_alpha(0.24),
        1.5,
        false,
    );
    p.draw_line(
        piv_x,
        piv_y,
        tip_x,
        tip_y,
        if playing || is_light {
            Color::from_hex("#18130F")
        } else {
            Color::from_hex("#F97316")
        },
        1.25,
        false,
    );
    p.fill_circle(piv_x, vu_r.bottom() - 0.5, 3.0, Color::from_hex("#1E1915"));
    if clipped {
        p.pop_rounded_clip();
    }
    p.stroke_rounded_rect(vu_r, 4.5, Color::rgba(24, 18, 12, 0.65), 1.0, false);

    let play_r = dock_media_play_badge_rect(r);
    let vu_accent = if playing {
        Color::from_hex("#D97706")
    } else {
        tint
    };
    draw_play_circle_badge(p, play_r, data.media.is_playing, live, vu_accent, ctx);

    let tx = vu_r.right() + 7.0;
    let tw = (play_r.x - 5.5 - tx).max(24.0);
    let (title, sub) = if live {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("VU Stüdyo", "Sinyal Bekleniyor".into())
    } else {
        ("Studio VU", "Awaiting Signal".into())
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

// Style 10: `stage-glass` — Sahne Camı
pub(crate) fn paint_media_stage_glass(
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
    let rad = 11.0_f32.min(r.h * 0.46);

    let (base_l, base_r) = if is_light {
        (
            Color::rgba(255, 255, 255, 0.82),
            Color::rgba(244, 246, 252, 0.72),
        )
    } else {
        (Color::rgba(18, 20, 32, 0.86), Color::rgba(11, 13, 22, 0.82))
    };
    p.fill_linear_gradient_rounded(r, rad, base_l, base_r, false);
    if !ctx.theme.is_high_contrast {
        let clipped = p.push_rounded_clip(r, rad);
        let main_a = match (live, is_light) {
            (true, true) => 0.20,
            (true, false) => 0.34,
            (false, true) => 0.10,
            (false, false) => 0.16,
        };
        p.fill_radial_glow(
            r.x + 34.0,
            r.center_y(),
            r.w * 0.56,
            r.h * 1.15,
            tint.with_alpha(main_a),
        );
        p.fill_radial_glow(
            r.right() - 42.0,
            r.y + 4.0,
            r.w * 0.34,
            r.h * 0.85,
            Color::from_hex("#EC4899").with_alpha(if live {
                if is_light {
                    0.09
                } else {
                    0.15
                }
            } else {
                0.04
            }),
        );
        p.draw_line(
            r.x + rad,
            r.y + 1.0,
            r.right() - rad,
            r.y + 1.0,
            Color::rgba(255, 255, 255, if is_light { 0.85 } else { 0.28 }),
            1.1,
            false,
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }
    p.stroke_rounded_rect(
        r,
        rad,
        tint.with_alpha(if is_light { 0.42 } else { 0.48 }),
        1.0,
        false,
    );

    let art_sz = (r.h - 10.0).clamp(21.0, 30.0);
    let art_r = RectF::new(r.x + 6.5, r.center_y() - art_sz * 0.5, art_sz, art_sz);
    p.draw_soft_shadow(art_r, 7.0, 0.36, 1.5, 3.0);
    draw_dock_album_tile(p, atlas, dev_gen, art_r, 7.0, data, tint, ctx);

    let (prev_r, play_r, next_r) = dock_media_controls_button_rects(r);
    let tx = art_r.right() + 7.5;
    let tw = (prev_r.x - 6.0 - tx).max(24.0);
    let (title, sub) = if live {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("Sahne Camı", "Sinema Çubuğu".into())
    } else {
        ("Stage Glass", "Cinema Bar".into())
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

    // Glossy stage scrubber + specular playhead thumb
    let bar_r = RectF::new(tx, r.bottom() - 4.4, tw, 2.8);
    p.fill_rounded_rect(
        bar_r,
        1.4,
        if is_light {
            Color::rgba(15, 23, 42, 0.14)
        } else {
            Color::rgba(255, 255, 255, 0.16)
        },
    );
    let prog = media_progress_0_1(data);
    if prog > 0.005 {
        let fw = (bar_r.w * prog).max(4.0);
        p.fill_rounded_rect(RectF::new(bar_r.x, bar_r.y, fw, bar_r.h), 1.4, tint);
        p.fill_circle(bar_r.x + fw, bar_r.center_y(), 2.4, Color::WHITE);
        p.stroke_circle(bar_r.x + fw, bar_r.center_y(), 2.4, tint, 0.9, false);
    }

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
        let brad = (br.h * 0.42).clamp(6.0, 9.5);
        let fill = if primary {
            tint
        } else if is_light {
            Color::rgba(255, 255, 255, 0.72)
        } else {
            Color::rgba(255, 255, 255, 0.10)
        };
        p.fill_rounded_rect(br, brad, fill);
        p.stroke_rounded_rect(
            br,
            brad,
            if primary {
                Color::rgba(255, 255, 255, 0.38)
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

// Style 2: `vinyl` — Vinil Disk (metallic spindle, specular sheen arc, dual-tone tonearm needle)
pub(crate) fn paint_media_vinyl(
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
    let tint = album_dominant_color(data, ctx.theme.accent_primary);
    let rad = 10.0_f32.min(r.h * 0.44);
    p.fill_rounded_rect(r, rad, ctx.theme.control_rest);
    p.stroke_rounded_rect(r, rad, ctx.theme.border_subtle, 0.9, false);

    let disc_r = ((r.h - 7.0) * 0.5).clamp(11.5, 16.0);
    let (vcx, vcy) = (r.x + 6.0 + disc_r, r.center_y());
    p.fill_circle(vcx, vcy + 0.8, disc_r + 0.6, Color::BLACK.with_alpha(0.24));
    p.fill_circle(vcx, vcy, disc_r, Color::from_hex("#101218"));
    p.stroke_circle(
        vcx,
        vcy,
        disc_r,
        Color::rgba(255, 255, 255, 0.24),
        0.9,
        false,
    );
    for step in 0..3 {
        let gr = disc_r - 2.4 - step as f32 * 2.1;
        if gr > disc_r * 0.44 {
            p.stroke_circle(vcx, vcy, gr, Color::rgba(226, 232, 240, 0.16), 0.65, false);
        }
    }
    let sa = if data.media.is_playing {
        -148.0
    } else {
        -122.0
    };
    draw_open_arc(
        p,
        vcx,
        vcy,
        disc_r * 0.74,
        sa,
        sa + 44.0,
        2.2,
        Color::rgba(255, 255, 255, 0.20),
    );
    draw_open_arc(
        p,
        vcx,
        vcy,
        disc_r * 0.74,
        sa + 180.0,
        sa + 220.0,
        1.6,
        Color::rgba(255, 255, 255, 0.13),
    );

    let lbl_r = (disc_r * 0.44).max(5.5);
    let lbl_rect = RectF::new(vcx - lbl_r, vcy - lbl_r, lbl_r * 2.0, lbl_r * 2.0);
    if live {
        let _ = draw_album_artwork(p, atlas, dev_gen, lbl_rect, lbl_r, data, tint, ctx.theme);
    } else {
        p.fill_circle(vcx, vcy, lbl_r, tint.with_alpha(0.85));
    }
    p.fill_circle(vcx, vcy, 2.5, Color::from_hex("#E2E8F0"));
    p.fill_circle(vcx, vcy, 1.2, Color::from_hex("#0B0D12"));

    let (piv_x, piv_y) = (vcx + disc_r + 2.0, vcy - disc_r + 3.0);
    let sty_x = if data.media.is_playing {
        vcx + disc_r * 0.64
    } else {
        vcx + disc_r + 0.8
    };
    let sty_y = vcy + disc_r * 0.28;
    p.draw_line(
        piv_x,
        piv_y,
        sty_x,
        sty_y,
        Color::from_hex("#64748B"),
        1.7,
        false,
    );
    p.draw_line(
        piv_x,
        piv_y,
        sty_x,
        sty_y,
        Color::from_hex("#E2E8F0"),
        0.9,
        false,
    );
    p.fill_circle(piv_x, piv_y, 2.5, Color::from_hex("#475569"));
    p.fill_circle(piv_x, piv_y, 1.4, Color::from_hex("#CBD5E1"));
    p.fill_circle(
        sty_x,
        sty_y,
        1.7,
        if data.media.is_playing {
            Color::from_hex("#F97316")
        } else {
            ctx.theme.text_muted
        },
    );

    let play_r = dock_media_play_badge_rect(r);
    draw_play_circle_badge(p, play_r, data.media.is_playing, live, tint, ctx);
    let tx = vcx + disc_r + 8.5;
    let tw = (play_r.x - 5.0 - tx).max(24.0);
    let (title, sub) = if live {
        media_title_and_sub(data, ctx.locale_tr)
    } else if ctx.locale_tr {
        ("Vinil Hazır", "33 RPM · Hazır".into())
    } else {
        ("Vinyl Ready", "33 RPM · Ready".into())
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
