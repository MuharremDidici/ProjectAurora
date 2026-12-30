//! Flagship Desktop Media Player Widget (`media`) — Default ON + 5 Pro Styles:
//! - `default` (*Stüdyo Cam*): Dynamic cover-art glow halo, live `IconAtlas` artwork, live EQ,
//!   tactile `⏮` · solid-accent `⏯` · `⏭` buttons, interactive scrubber (`tnum`), volume micro-bar.
//! - `vinyl` (*Vinil Pikap*): Anodized dark turntable deck, concentric vinyl grooves, center
//!   album label, metallic tonearm with stylus & compact transport strip.
//! - `artwork-hero` (*Albüm Vitrin*): Full-bleed poster artwork, smooth bottom dark optical scrim,
//!   crisp white typography, floating circular play button & hairline bottom scrubber.
//! - `minimal-wave` (*Minimal Dalga*): Editorial typography + 16-bar symmetric acoustic waveform.
//! - `cassette` (*Braun Kaset*): Teenage Engineering / Dieter Rams matte aluminum cassette deck
//!   with dual spoked tape reels, orange VU meter bar & tactile mechanical transport keys.

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{
    IconAtlas, IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::{album_dominant_color, draw_album_artwork};
use crate::desktop::skin_frame::{paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_media_styles::{
    paint_artwork_hero, paint_braun_cassette, paint_minimal_wave, paint_vinyl_turntable,
};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![Box::new(MediaDesktopWidget)]
}

pub(crate) struct MediaDesktopWidget;

impl DesktopWidget for MediaDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "media",
            title_tr: "Medya Stüdyosu",
            title_en: "Media Studio",
            variants: &[
                "default",
                "vinyl",
                "artwork-hero",
                "minimal-wave",
                "cassette",
            ],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::LiquidGlass,
            demand: WidgetDemand::MEDIA | WidgetDemand::AUDIO,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        fb: &mut LayoutFrameBuilder,
    ) {
        self.paint_with_atlas(p, tc, ctx, d, fb, None, 0);
    }

    fn paint_with_atlas(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
        atlas: Option<&mut IconAtlas>,
        dev_gen: u64,
    ) {
        let variant = normalize_desktop_widget_variant("media", &ctx.instance.variant);
        match variant {
            "vinyl" => paint_vinyl_turntable(p, tc, ctx, d, atlas, dev_gen),
            "artwork-hero" => paint_artwork_hero(p, tc, ctx, d, atlas, dev_gen),
            "minimal-wave" => paint_minimal_wave(p, tc, ctx, d),
            "cassette" => paint_braun_cassette(p, tc, ctx, d),
            _ => paint_studio_glass(p, tc, ctx, d, atlas, dev_gen),
        }
    }
}

/// Style 1: `default` (*Stüdyo Cam*) — dynamic cover-art glow halo, live album artwork,
/// bold title + artist, live equalizer bars, tactile `⏮ ⏯ ⏭` controls, draggable scrubber
/// with tabular timestamps, and subtle live volume micro-bar.
fn paint_studio_glass(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
) {
    let inner = paint_desktop_skin_frame(p, ctx);
    let accent = widget_accent_color(ctx);
    let art_tint = album_dominant_color(d, accent);
    let is_light = ctx.theme.color_mode == ColorMode::Light;

    // 1. Dynamic album-tint atmospheric glow halo behind the cover art (whisper-subtle in Light)
    let art_sz = 58.0_f32.min(inner.h - 42.0).max(44.0);
    let art_r = RectF::new(inner.x, inner.y + 2.0, art_sz, art_sz);
    if !ctx.theme.is_high_contrast {
        let clipped = p.push_rounded_clip(ctx.bounds.inset(1.0, 1.0), 19.0);
        p.fill_radial_glow(
            art_r.center_x() + 6.0,
            art_r.center_y() + 4.0,
            art_sz * 1.40,
            art_sz * 1.12,
            art_tint.with_alpha(if is_light { 0.12 } else { 0.28 }),
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }

    // 2. Crisp rounded album cover (live GSMTC bitmap or editorial procedural cover)
    p.draw_soft_shadow(art_r, 11.0, if is_light { 0.22 } else { 0.42 }, 4.0, 7.0);
    let _ = draw_album_artwork(p, atlas, dev_gen, art_r, 11.0, d, art_tint, ctx.theme);

    // 3. Transport buttons aligned to exact hit-test rects (`inner.y + 12.0`)
    let btn_y = inner.y + 12.0;
    let next_r = RectF::new(inner.right() - 26.0, btn_y, 26.0, 26.0);
    let play_r = RectF::new(next_r.x - 32.0, btn_y, 28.0, 26.0);
    let prev_r = RectF::new(play_r.x - 30.0, btn_y, 26.0, 26.0);

    let ghost_fill = if ctx.theme.is_high_contrast {
        ctx.theme.control_rest
    } else if is_light {
        Color::rgba(15, 23, 42, 0.05)
    } else {
        Color::WHITE.with_alpha(0.08)
    };
    let ghost_stroke = if ctx.theme.is_high_contrast {
        ctx.theme.border_strong
    } else if is_light {
        Color::rgba(15, 23, 42, 0.07)
    } else {
        Color::WHITE.with_alpha(0.10)
    };

    // Subtle circular ghost Prev button
    p.fill_circle(prev_r.center_x(), prev_r.center_y(), 12.5, ghost_fill);
    p.stroke_circle(
        prev_r.center_x(),
        prev_r.center_y(),
        12.5,
        ghost_stroke,
        0.85,
        false,
    );
    p.draw_icon(
        IconKind::Prev,
        prev_r.center_x(),
        prev_r.center_y(),
        10.5,
        ctx.theme.text_primary,
    );

    // Sleek circular Play/Pause focal pill centered on `play_r`
    let play_rad = 14.0;
    let play_circle = RectF::new(
        play_r.center_x() - play_rad,
        play_r.center_y() - play_rad,
        play_rad * 2.0,
        play_rad * 2.0,
    );
    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            play_r.center_x(),
            play_r.center_y() + 1.5,
            20.0,
            18.0,
            accent.with_alpha(if is_light { 0.20 } else { 0.28 }),
        );
        p.draw_soft_shadow(
            play_circle,
            play_rad,
            if is_light { 0.22 } else { 0.36 },
            2.0,
            4.0,
        );
    }
    p.fill_circle(play_r.center_x(), play_r.center_y(), play_rad, accent);
    if !ctx.theme.is_high_contrast {
        p.stroke_circle(
            play_r.center_x(),
            play_r.center_y(),
            play_rad - 0.5,
            Color::WHITE.with_alpha(if is_light { 0.32 } else { 0.22 }),
            0.85,
            false,
        );
    }
    p.draw_icon(
        if d.media.is_playing {
            IconKind::Pause
        } else {
            IconKind::Play
        },
        play_r.center_x(),
        play_r.center_y(),
        11.5,
        ctx.theme.accent_ink,
    );

    // Subtle circular ghost Next button
    p.fill_circle(next_r.center_x(), next_r.center_y(), 12.5, ghost_fill);
    p.stroke_circle(
        next_r.center_x(),
        next_r.center_y(),
        12.5,
        ghost_stroke,
        0.85,
        false,
    );
    p.draw_icon(
        IconKind::Next,
        next_r.center_x(),
        next_r.center_y(),
        10.5,
        ctx.theme.text_primary,
    );

    // 4. Bold track title + artist · source + live 6-bar equalizer
    let tx = art_r.right() + 12.0;
    let tw = (prev_r.x - tx - 8.0).max(48.0);
    let title = if d.media.has_session && !d.media.title.is_empty() {
        d.media.title.as_str()
    } else if ctx.locale_tr {
        "Medya Hazır"
    } else {
        "Media Ready"
    };
    let sub = if d.media.has_session {
        format!("{} · {}", d.media.artist, d.media.app_name)
    } else if ctx.locale_tr {
        "Bir parça çalın".to_string()
    } else {
        "Play a track".to_string()
    };

    p.draw_text_role(
        title,
        RectF::new(tx, art_r.y + 3.0, tw, 21.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &sub,
        RectF::new(tx, art_r.y + 24.0, tw, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Live equalizer bars + subtle playing status tag under artist
    let eq_y = art_r.bottom() - 12.0;
    for i in 0..6usize {
        let amp = d
            .spectrum_bars
            .get(i)
            .copied()
            .unwrap_or(0.45)
            .clamp(0.20, 1.0);
        let h = if d.media.is_playing {
            (10.5 * amp).max(3.2)
        } else {
            2.8
        };
        let bx = tx + i as f32 * 4.2;
        p.fill_rounded_rect(
            RectF::new(bx, eq_y + (10.5 - h), 2.3, h),
            1.15,
            if d.media.is_playing {
                art_tint
            } else {
                ctx.theme.text_muted
            },
        );
    }
    let live_lbl = if d.media.is_playing {
        if ctx.locale_tr {
            "Çalıyor"
        } else {
            "Playing"
        }
    } else if ctx.locale_tr {
        "Duraklatıldı"
    } else {
        "Paused"
    };
    p.draw_text_role(
        live_lbl,
        RectF::new(tx + 30.0, eq_y - 1.5, (tw - 30.0).max(24.0), 14.0),
        TypeRole::MicroBadge,
        if d.media.is_playing {
            ctx.theme.text_secondary
        } else {
            ctx.theme.text_muted
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // 5. Sleek slim precision scrubber + tabular timestamps + clean volume bar (zero chunky gray box)
    let track_bg = if ctx.theme.is_high_contrast {
        ctx.theme.surface3
    } else if is_light {
        Color::rgba(15, 23, 42, 0.10)
    } else {
        Color::WHITE.with_alpha(0.14)
    };
    let seek_y = inner.bottom() - 25.0;
    let prog = if d.media.duration_secs > 0 {
        (d.media.position_secs as f32 / d.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let seek_track = RectF::new(inner.x, seek_y + 2.5, inner.w, 3.0);
    p.fill_rounded_rect(seek_track, 1.5, track_bg);
    if prog > 0.005 {
        let fw = (seek_track.w * prog).max(4.0);
        p.fill_rounded_rect(
            RectF::new(seek_track.x, seek_track.y, fw, seek_track.h),
            1.5,
            accent,
        );
        let thumb_x = (seek_track.x + fw).clamp(seek_track.x + 4.0, seek_track.right() - 4.0);
        p.fill_circle(
            thumb_x,
            seek_track.center_y(),
            4.2,
            if is_light {
                Color::WHITE
            } else {
                ctx.theme.text_primary
            },
        );
        p.stroke_circle(thumb_x, seek_track.center_y(), 4.2, accent, 1.3, false);
    }

    let footer_y = inner.bottom() - 13.0;
    p.draw_text_role(
        &format_mmss(d.media.position_secs),
        RectF::new(inner.x, footer_y, 44.0, 14.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Center sleek slim volume bar (`🔊 ━━━ 92%`) with zero gray slab
    let vol_pct = d.audio.master_volume_percent;
    let vol_w = 88.0_f32.min(inner.w * 0.34);
    let vol_x = inner.center_x() - vol_w * 0.5;
    let vol_ico = if d.audio.is_master_muted || vol_pct == 0 {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    p.draw_icon(
        vol_ico,
        vol_x + 6.0,
        footer_y + 7.0,
        10.5,
        ctx.theme.text_secondary,
    );
    let vbar = RectF::new(vol_x + 15.5, footer_y + 5.5, (vol_w - 46.0).max(20.0), 3.0);
    p.fill_rounded_rect(vbar, 1.5, track_bg);
    let vfill_w = (vbar.w * f32::from(vol_pct) / 100.0).clamp(0.0, vbar.w);
    if vfill_w > 0.5 {
        let vfill_col = if d.audio.is_master_muted {
            ctx.theme.text_muted
        } else {
            ctx.theme
                .text_primary
                .with_alpha(if is_light { 0.68 } else { 0.80 })
        };
        p.fill_rounded_rect(
            RectF::new(vbar.x, vbar.y, vfill_w.max(2.0), vbar.h),
            1.5,
            vfill_col,
        );
        p.fill_circle(
            (vbar.x + vfill_w).clamp(vbar.x + 2.0, vbar.right() - 1.5),
            vbar.center_y(),
            2.6,
            if is_light {
                Color::WHITE
            } else {
                ctx.theme.text_primary
            },
        );
        p.stroke_circle(
            (vbar.x + vfill_w).clamp(vbar.x + 2.0, vbar.right() - 1.5),
            vbar.center_y(),
            2.6,
            vfill_col,
            1.0,
            false,
        );
    }
    p.draw_text_role(
        &format!("{vol_pct}%"),
        RectF::new(vbar.right() + 5.0, footer_y, 28.0, 14.0),
        TypeRole::MicroBadge,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    p.draw_text_role(
        &format_mmss(d.media.duration_secs),
        RectF::new(inner.right() - 44.0, footer_y, 44.0, 14.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

pub(crate) fn format_mmss(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
