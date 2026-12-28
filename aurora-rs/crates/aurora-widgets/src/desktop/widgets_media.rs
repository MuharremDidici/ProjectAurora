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

use aurora_core::ColorMode;
use aurora_design::{InteractionState, TypeRole};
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

    // 1. Dynamic album-tint atmospheric glow halo behind the cover art
    let art_sz = 58.0_f32.min(inner.h - 42.0).max(44.0);
    let art_r = RectF::new(inner.x, inner.y + 2.0, art_sz, art_sz);
    if !ctx.theme.is_high_contrast {
        let clipped = p.push_rounded_clip(ctx.bounds.inset(1.0, 1.0), 19.0);
        p.fill_radial_glow(
            art_r.center_x() + 8.0,
            art_r.center_y() + 4.0,
            art_sz * 1.45,
            art_sz * 1.15,
            art_tint.with_alpha(if is_light { 0.24 } else { 0.34 }),
        );
        if clipped {
            p.pop_rounded_clip();
        }
    }

    // 2. Crisp rounded album cover (live GSMTC bitmap or editorial procedural cover)
    p.draw_soft_shadow(art_r, 12.0, 0.35, 3.0, 4.0);
    let _ = draw_album_artwork(p, atlas, dev_gen, art_r, 12.0, d, art_tint, ctx.theme);

    // 3. Transport buttons aligned to exact hit-test rects (`inner.y + 12.0`)
    let btn_y = inner.y + 12.0;
    let next_r = RectF::new(inner.right() - 26.0, btn_y, 26.0, 26.0);
    let play_r = RectF::new(next_r.x - 32.0, btn_y, 28.0, 26.0);
    let prev_r = RectF::new(play_r.x - 30.0, btn_y, 26.0, 26.0);

    // Subtle accent halo behind solid play button
    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            play_r.center_x(),
            play_r.center_y(),
            22.0,
            18.0,
            accent.with_alpha(0.26),
        );
    }
    p.draw_interaction_frame(prev_r, 9.0, InteractionState::Default, false, ctx.theme);
    p.draw_icon(
        IconKind::Prev,
        prev_r.center_x(),
        prev_r.center_y(),
        11.5,
        ctx.theme.text_primary,
    );
    p.draw_interaction_frame(play_r, 9.0, InteractionState::Default, true, ctx.theme);
    p.draw_icon(
        if d.media.is_playing {
            IconKind::Pause
        } else {
            IconKind::Play
        },
        play_r.center_x(),
        play_r.center_y(),
        12.5,
        ctx.theme.accent_ink,
    );
    p.draw_interaction_frame(next_r, 9.0, InteractionState::Default, false, ctx.theme);
    p.draw_icon(
        IconKind::Next,
        next_r.center_x(),
        next_r.center_y(),
        11.5,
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
            (11.0 * amp).max(3.5)
        } else {
            3.0
        };
        let bx = tx + i as f32 * 4.5;
        p.fill_rounded_rect(
            RectF::new(bx, eq_y + (11.0 - h), 2.6, h),
            1.3,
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
        RectF::new(tx + 32.0, eq_y - 1.0, (tw - 32.0).max(24.0), 14.0),
        TypeRole::MicroBadge,
        if d.media.is_playing {
            art_tint
        } else {
            ctx.theme.text_muted
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // 5. Interactive precision scrubber + tabular timestamps + live volume micro-bar
    let seek_y = inner.bottom() - 26.0;
    let prog = if d.media.duration_secs > 0 {
        (d.media.position_secs as f32 / d.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.draw_slider(
        RectF::new(inner.x, seek_y - 3.0, inner.w, 14.0),
        prog,
        InteractionState::Default,
        ctx.theme,
    );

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

    // Center live volume micro-bar (`🔊 72%`)
    let vol_pct = d.audio.master_volume_percent;
    let vol_w = 78.0_f32.min(inner.w * 0.30);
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
    let vbar = RectF::new(vol_x + 15.0, footer_y + 5.2, vol_w - 42.0, 3.4);
    p.fill_rounded_rect(vbar, 1.7, ctx.theme.surface3);
    p.fill_rounded_rect(
        RectF::new(
            vbar.x,
            vbar.y,
            (vbar.w * f32::from(vol_pct) / 100.0).max(2.0),
            vbar.h,
        ),
        1.7,
        accent.with_alpha(0.85),
    );
    p.draw_text_role(
        &format!("{vol_pct}%"),
        RectF::new(vbar.right() + 4.0, footer_y, 26.0, 14.0),
        TypeRole::MicroBadge,
        ctx.theme.text_muted,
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
