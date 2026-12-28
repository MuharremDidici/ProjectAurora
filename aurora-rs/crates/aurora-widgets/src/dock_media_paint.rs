//! Ten luxury museum-grade Pure Native Direct2D Dock Media styles (Part A: shared helpers,
//! single-source-of-truth `dock_media_controls_sub_hit`, and `default`).
//! Part B (`controls`, `waveform`, `cassette`, `compact`) lives in [`crate::dock_media_paint_b`].
//! Part C (`cd-jewel`, `beo-wheel`) lives in [`crate::dock_media_paint_c`].
//! Part D (`vinyl`, `vu-analog`, `stage-glass`) lives in [`crate::dock_media_paint_d`].

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, TypeRole};
use aurora_render::{IconAtlas, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_album::{album_dominant_color, draw_album_artwork};
use crate::dock_catalog::chip_style::paint_chip_backing;
use crate::dock_media_paint_b::{
    paint_media_cassette, paint_media_compact, paint_media_controls, paint_media_waveform,
};
use crate::dock_media_paint_c::{paint_media_beo_wheel, paint_media_cd_jewel};
use crate::dock_media_paint_d::{
    paint_media_stage_glass, paint_media_vinyl, paint_media_vu_analog,
};
use crate::dock_variants::normalize_dock_widget_variant;
use crate::traits::ChipRenderContext;

/// Computes the exact centered optical chip rectangle inside a Dock slot rectangle.
pub(crate) fn dock_media_chip_rect(slot_rect: RectF) -> RectF {
    let chip_h = slot_rect.h.clamp(24.0, 44.0);
    let chip_y = slot_rect.y + (slot_rect.h - chip_h) * 0.5;
    RectF::new(slot_rect.x, chip_y, slot_rect.w, chip_h)
}

/// Computes the 3 tactile transport button rectangles `(prev, play_pause, next)` for
/// `"controls"` (*Tam Kontrollü*) and `"stage-glass"` (*Sahne Camı*).
pub(crate) fn dock_media_controls_button_rects(chip_rect: RectF) -> (RectF, RectF, RectF) {
    let btn_h = (chip_rect.h - 12.0).clamp(18.0, 24.0);
    let btn_w = 22.0_f32.min((chip_rect.w * 0.14).max(18.0));
    let play_w = (btn_w + 2.0).min(25.0);
    let gap = 3.5_f32;
    let by = chip_rect.center_y() - btn_h * 0.5;
    let next_r = RectF::new(chip_rect.right() - 6.0 - btn_w, by, btn_w, btn_h);
    let play_r = RectF::new(next_r.x - gap - play_w, by, play_w, btn_h);
    let prev_r = RectF::new(play_r.x - gap - btn_w, by, btn_w, btn_h);
    (prev_r, play_r, next_r)
}

/// Computes the 2 Bang & Olufsen machined micro control rects `(play_pause, next)` for `"beo-wheel"`.
pub(crate) fn dock_media_beo_button_rects(chip_rect: RectF) -> (RectF, RectF) {
    let sz = (chip_rect.h - 14.0).clamp(18.0, 21.0);
    let gap = 4.0_f32;
    let by = chip_rect.center_y() - sz * 0.5;
    let next_r = RectF::new(chip_rect.right() - 6.5 - sz, by, sz, sz);
    let play_r = RectF::new(next_r.x - gap - sz, by, sz, sz);
    (play_r, next_r)
}

/// Computes the right-side circular Play/Pause badge rectangle for `"default"`, `"vinyl"`,
/// `"cd-jewel"`, and `"vu-analog"`.
pub(crate) fn dock_media_play_badge_rect(chip_rect: RectF) -> RectF {
    let sz = (chip_rect.h - 14.0).clamp(18.0, 22.0);
    RectF::new(
        chip_rect.right() - 7.0 - sz,
        chip_rect.center_y() - sz * 0.5,
        sz,
        sz,
    )
}

/// Single-source-of-truth sub-control hit-tester across all 10 Dock Media styles.
pub fn dock_media_controls_sub_hit(
    slot_rect: RectF,
    variant: &str,
    x_dip: f32,
    y_dip: f32,
) -> Option<&'static str> {
    if !slot_rect.contains(x_dip, y_dip) || slot_rect.w < 32.0 || slot_rect.h < 18.0 {
        return None;
    }
    let chip = dock_media_chip_rect(slot_rect);
    match normalize_dock_widget_variant("media", variant) {
        "controls" | "stage-glass" => {
            let (prev_r, play_r, next_r) = dock_media_controls_button_rects(chip);
            if prev_r.contains(x_dip, y_dip) {
                Some("prev")
            } else if play_r.contains(x_dip, y_dip) {
                Some("play_pause")
            } else if next_r.contains(x_dip, y_dip) {
                Some("next")
            } else {
                None
            }
        }
        "beo-wheel" => {
            let (play_r, next_r) = dock_media_beo_button_rects(chip);
            if play_r.contains(x_dip, y_dip) {
                Some("play_pause")
            } else if next_r.contains(x_dip, y_dip) {
                Some("next")
            } else {
                None
            }
        }
        "default" | "vinyl" | "cd-jewel" | "vu-analog" => {
            if dock_media_play_badge_rect(chip).contains(x_dip, y_dip) {
                Some("play_pause")
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Dispatches rendering for ALL 10 canonical Dock Media styles, accepting an optional live
/// [`IconAtlas`] for GSMTC `__media_art__` album covers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_dock_media_variant(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    norm_variant: &str,
    data: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
) {
    match norm_variant {
        "vinyl" => paint_media_vinyl(p, tc, ctx, data, atlas, dev_gen),
        "controls" => paint_media_controls(p, tc, ctx, data, atlas, dev_gen),
        "waveform" => paint_media_waveform(p, tc, ctx, data, atlas, dev_gen),
        "cassette" => paint_media_cassette(p, tc, ctx, data),
        "compact" => paint_media_compact(p, tc, ctx, data),
        "cd-jewel" => paint_media_cd_jewel(p, tc, ctx, data, atlas, dev_gen),
        "beo-wheel" => paint_media_beo_wheel(p, tc, ctx, data, atlas, dev_gen),
        "vu-analog" => paint_media_vu_analog(p, tc, ctx, data),
        "stage-glass" => paint_media_stage_glass(p, tc, ctx, data, atlas, dev_gen),
        _ => paint_media_studio_capsule(p, tc, ctx, data, atlas, dev_gen),
    }
}

pub(crate) fn has_live_track(data: &WidgetDataSnapshot) -> bool {
    data.media.has_session && !data.media.title.trim().is_empty()
}

pub(crate) fn media_title_and_sub(data: &WidgetDataSnapshot, locale_tr: bool) -> (&str, String) {
    if has_live_track(data) {
        let sub = if !data.media.artist.trim().is_empty() {
            data.media.artist.clone()
        } else if !data.media.app_name.trim().is_empty() {
            data.media.app_name.clone()
        } else if data.media.is_playing {
            if locale_tr { "Çalıyor" } else { "Playing" }.into()
        } else {
            if locale_tr {
                "Duraklatıldı"
            } else {
                "Paused"
            }
            .into()
        };
        (data.media.title.as_str(), sub)
    } else if locale_tr {
        ("Medya Hazır", "Hazır · Oynat".into())
    } else {
        ("Media Ready", "Ready · Play".into())
    }
}

pub(crate) fn media_progress_0_1(data: &WidgetDataSnapshot) -> f32 {
    if has_live_track(data) && data.media.duration_secs > 0 {
        (data.media.position_secs as f32 / data.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Shared 2-line track/artist block for Dock Media chips (zero clipping at 100–250% DPI).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_media_two_line_text(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &ChipRenderContext<'_>,
    tx: f32,
    tw: f32,
    title: &str,
    sub: &str,
    primary_ink: Color,
    secondary_ink: Color,
    has_bottom_bar: bool,
) {
    let r = ctx.bounds;
    let span = if has_bottom_bar { 30.0 } else { 28.0 };
    let top_y = r.y + ((r.h - span) * 0.5).max(2.0);
    p.draw_text_role(
        title,
        RectF::new(tx, top_y, tw, 14.5),
        TypeRole::ChipPrimary,
        primary_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        sub,
        RectF::new(tx, top_y + 13.5, tw, 13.0),
        TypeRole::ChipSecondary,
        secondary_ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_media_hairline_bar(
    p: &Painter<'_>,
    tx: f32,
    y: f32,
    tw: f32,
    h: f32,
    prog: f32,
    track: Color,
    fill: Color,
    with_dot: bool,
) {
    let rad = h * 0.5;
    let bar = RectF::new(tx, y, tw, h);
    p.fill_rounded_rect(bar, rad, track);
    if prog > 0.005 {
        let fw = (tw * prog).max(3.0);
        p.fill_rounded_rect(RectF::new(tx, y, fw, h), rad, fill);
        if with_dot {
            p.fill_circle(tx + fw, bar.center_y(), (h * 0.95).max(2.0), fill);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_dock_album_tile(
    p: &Painter<'_>,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
    r: RectF,
    rad: f32,
    data: &WidgetDataSnapshot,
    tint: Color,
    ctx: &ChipRenderContext<'_>,
) {
    if has_live_track(data) {
        let _ = draw_album_artwork(p, atlas, dev_gen, r, rad, data, tint, ctx.theme);
        if !ctx.theme.is_high_contrast {
            p.draw_line(
                r.x + rad * 0.55,
                r.y + 0.9,
                r.right() - rad * 0.55,
                r.y + 0.9,
                Color::rgba(255, 255, 255, 0.42),
                0.85,
                false,
            );
        }
        return;
    }
    p.fill_rounded_rect(r, rad, ctx.theme.surface_recessed.with_alpha(0.68));
    if !ctx.theme.is_high_contrast {
        let clipped = p.push_rounded_clip(r, rad);
        p.fill_radial_glow(
            r.center_x(),
            r.center_y(),
            r.w * 0.72,
            r.h * 0.72,
            tint.with_alpha(0.32),
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }
    p.stroke_rounded_rect(r, rad, tint.with_alpha(0.48), 1.0, false);
    p.draw_icon(
        IconKind::Headphones,
        r.center_x(),
        r.center_y(),
        (r.h * 0.50).clamp(11.0, 14.0),
        tint,
    );
}

pub(crate) fn draw_play_circle_badge(
    p: &Painter<'_>,
    badge: RectF,
    playing: bool,
    live: bool,
    tint: Color,
    ctx: &ChipRenderContext<'_>,
) {
    let rad = badge.h * 0.5;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let (fill, stroke, ico_col) = if playing {
        (tint, tint.with_alpha(0.88), pick_readable_ink_color(tint))
    } else if live {
        (ctx.theme.accent_soft, tint.with_alpha(0.62), tint)
    } else {
        (
            ctx.theme.accent_soft,
            ctx.theme.accent_primary.with_alpha(0.58),
            ctx.theme.accent_primary,
        )
    };
    p.fill_rounded_rect(badge, rad, fill);
    p.stroke_rounded_rect(badge, rad, stroke, 0.9, false);
    if playing && !ctx.theme.is_high_contrast {
        p.stroke_circle(
            badge.center_x(),
            badge.center_y(),
            (rad - 1.4).max(3.0),
            Color::rgba(255, 255, 255, if is_light { 0.30 } else { 0.24 }),
            0.75,
            false,
        );
    }
    p.draw_icon(
        if playing {
            IconKind::Pause
        } else {
            IconKind::Play
        },
        badge.center_x() + if playing { 0.0 } else { 0.6 },
        badge.center_y(),
        (badge.h * 0.48).clamp(8.5, 11.0),
        ico_col,
    );
}

// Style 1: `default` — Stüdyo Kapsül
fn paint_media_studio_capsule(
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
    if !ctx.theme.is_high_contrast {
        let clipped = p.push_rounded_clip(r, rad);
        let alpha = match (live, is_light) {
            (true, true) => 0.12,
            (true, false) => 0.18,
            (false, true) => 0.06,
            (false, false) => 0.09,
        };
        p.fill_radial_glow(
            r.x + 22.0,
            r.center_y(),
            r.w * 0.48,
            r.h * 0.92,
            tint.with_alpha(alpha),
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }
    let border = if live && data.media.is_playing {
        tint.with_alpha(if is_light { 0.36 } else { 0.32 })
    } else {
        ctx.theme.border_subtle
    };
    p.stroke_rounded_rect(r, rad, border, 0.95, false);

    let art_sz = (r.h - 10.0).clamp(20.0, 29.0);
    let art_r = RectF::new(r.x + 6.0, r.center_y() - art_sz * 0.5, art_sz, art_sz);
    draw_dock_album_tile(p, atlas, dev_gen, art_r, 6.5, data, tint, ctx);

    let play_r = dock_media_play_badge_rect(r);
    draw_play_circle_badge(p, play_r, data.media.is_playing, live, tint, ctx);

    let tx = art_r.right() + 7.0;
    let tw = (play_r.x - 6.0 - tx).max(24.0);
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
        2.2,
        media_progress_0_1(data),
        ctx.theme.surface3.with_alpha(0.75),
        tint,
        true,
    );
}
