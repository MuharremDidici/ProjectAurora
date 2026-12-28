//! Flagship Desktop Media Player styles (part A):
//! `vinyl` (*Vinil Pikap*) and `artwork-hero` (*Albüm Vitrin*).

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, SurfaceRadii, TypeRole};
use aurora_render::{IconAtlas, IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::{album_dominant_color, draw_album_artwork, draw_open_arc};
use crate::desktop::skin_frame::widget_accent_color;
use crate::desktop::widgets_media::format_mmss;
pub(crate) use crate::desktop::widgets_media_styles_b::{paint_braun_cassette, paint_minimal_wave};
use crate::traits::DesktopRenderContext;

/// Style 2: `vinyl` (*Vinil Pikap*) — anodized dark turntable deck, concentric vinyl grooves,
/// circular center album-art label, metallic tonearm with stylus, and compact transport strip.
pub(crate) fn paint_vinyl_turntable(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
) {
    let r = ctx.bounds;
    let rad = SurfaceRadii::for_desktop_widget(ctx.instance.size.eq_ignore_ascii_case("S")).outer;
    let accent = widget_accent_color(ctx);
    let art_tint = album_dominant_color(d, accent);
    let is_light = ctx.theme.color_mode == ColorMode::Light;

    // Anodized turntable plinth chassis
    let deck_top = if is_light {
        Color::from_hex("#222630")
    } else {
        Color::from_hex("#14171E")
    };
    let deck_bot = Color::from_hex("#0C0E13");
    p.draw_soft_shadow(r, rad, 0.48, 8.0, 12.0);
    p.fill_linear_gradient_rounded(r, rad, deck_top, deck_bot, true);
    p.stroke_rounded_rect(r, rad, Color::rgba(255, 255, 255, 0.16), 1.2, false);
    // Machined brushed top catchlight + corner deck bolts
    p.draw_line(
        r.x + rad,
        r.y + 1.2,
        r.right() - rad,
        r.y + 1.2,
        Color::rgba(255, 255, 255, 0.28),
        1.0,
        false,
    );
    for &(sx, sy) in &[
        (r.x + 9.0, r.y + 9.0),
        (r.right() - 9.0, r.y + 9.0),
        (r.x + 9.0, r.bottom() - 9.0),
        (r.right() - 9.0, r.bottom() - 9.0),
    ] {
        p.fill_circle(sx, sy, 1.8, Color::rgba(255, 255, 255, 0.22));
    }

    // Recessed platter bay + spinning LP vinyl disc on the left
    let inner = r.inset(14.0, 12.0);
    let platter_r = ((inner.h * 0.5) - 2.0).clamp(40.0, 62.0);
    let vcx = inner.x + platter_r + 2.0;
    let vcy = inner.center_y();

    p.fill_circle(vcx, vcy, platter_r + 3.0, Color::from_hex("#06070A"));
    p.stroke_circle(
        vcx,
        vcy,
        platter_r + 2.5,
        Color::rgba(255, 255, 255, 0.14),
        1.1,
        false,
    );
    p.fill_circle(vcx, vcy, platter_r, Color::from_hex("#111318"));

    // Concentric vinyl micro-grooves
    for step in 0..7 {
        let gr = platter_r - 4.0 - step as f32 * ((platter_r * 0.56) / 7.0);
        if gr > platter_r * 0.42 {
            let alpha = if step % 2 == 0 { 0.13 } else { 0.06 };
            p.stroke_circle(vcx, vcy, gr, Color::rgba(226, 232, 240, alpha), 0.75, false);
        }
    }
    // Anisotropic diagonal vinyl light sheen arcs
    draw_open_arc(
        p,
        vcx,
        vcy,
        platter_r * 0.76,
        -150.0,
        -108.0,
        5.5,
        Color::rgba(255, 255, 255, 0.09),
    );
    draw_open_arc(
        p,
        vcx,
        vcy,
        platter_r * 0.76,
        30.0,
        72.0,
        5.5,
        art_tint.with_alpha(0.14),
    );

    // Circular center album-art label + spindle
    let label_r = (platter_r * 0.42).max(18.0);
    let label_rect = RectF::new(vcx - label_r, vcy - label_r, label_r * 2.0, label_r * 2.0);
    let _ = draw_album_artwork(
        p, atlas, dev_gen, label_rect, label_r, d, art_tint, ctx.theme,
    );
    p.stroke_circle(
        vcx,
        vcy,
        label_r,
        Color::rgba(255, 255, 255, 0.30),
        1.0,
        false,
    );
    p.fill_circle(vcx, vcy, 3.2, Color::from_hex("#0B0D12"));
    p.stroke_circle(vcx, vcy, 3.2, Color::rgba(255, 255, 255, 0.45), 0.9, false);

    // Metallic tonearm with pivot gimbal, arm tube, headshell, and orange stylus tip
    let pivot_x = vcx + platter_r + 8.0;
    let pivot_y = inner.y + 13.0;
    let elbow_x = vcx + platter_r * 0.92;
    let elbow_y = vcy + platter_r * 0.16;
    let tip_x = vcx + platter_r * 0.64;
    let tip_y = vcy + platter_r * 0.38;
    p.fill_circle(pivot_x, pivot_y, 7.5, Color::from_hex("#2A303C"));
    p.stroke_circle(
        pivot_x,
        pivot_y,
        7.5,
        Color::rgba(255, 255, 255, 0.26),
        1.0,
        false,
    );
    p.fill_circle(pivot_x, pivot_y, 3.2, Color::from_hex("#94A3B8"));
    p.draw_line(
        pivot_x,
        pivot_y,
        elbow_x,
        elbow_y,
        Color::from_hex("#CBD5E1"),
        2.4,
        false,
    );
    p.draw_line(
        elbow_x,
        elbow_y,
        tip_x,
        tip_y,
        Color::from_hex("#E2E8F0"),
        2.0,
        false,
    );
    p.fill_rounded_rect(
        RectF::new(tip_x - 4.0, tip_y - 2.5, 8.0, 5.0),
        1.5,
        Color::from_hex("#0F172A"),
    );
    p.fill_circle(tip_x - 2.0, tip_y + 1.0, 1.6, Color::from_hex("#F97316"));

    // Right info column: 33 RPM LED + track title + artist + compact transport + hairline progress
    let rx = pivot_x + 15.0;
    let rw = (inner.right() - rx).max(80.0);
    let led_col = if d.media.is_playing {
        Color::from_hex("#22C55E")
    } else {
        Color::from_hex("#F59E0B")
    };
    p.fill_circle(rx + 4.0, inner.y + 8.0, 3.0, led_col);
    p.draw_text_role(
        if d.media.is_playing {
            "33 RPM · HI-FI"
        } else {
            "33 RPM · PAUSE"
        },
        RectF::new(rx + 12.0, inner.y, rw - 12.0, 16.0),
        TypeRole::MicroBadge,
        Color::from_hex("#94A3B8"),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &d.media.title,
        RectF::new(rx, inner.y + 20.0, rw, 22.0),
        TypeRole::SectionTitle,
        Color::from_hex("#F8FAFC"),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.media.artist, d.media.app_name),
        RectF::new(rx, inner.y + 42.0, rw, 16.0),
        TypeRole::Caption,
        Color::from_hex("#94A3B8"),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Compact metallic transport strip
    let ty = inner.y + 68.0;
    let bw = 28.0;
    let prev_r = RectF::new(rx, ty, bw, 26.0);
    let play_r = RectF::new(rx + bw + 6.0, ty, 34.0, 26.0);
    let next_r = RectF::new(play_r.right() + 6.0, ty, bw, 26.0);
    for (br, ico, primary) in [
        (prev_r, IconKind::Prev, false),
        (
            play_r,
            if d.media.is_playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            true,
        ),
        (next_r, IconKind::Next, false),
    ] {
        p.fill_rounded_rect(
            br,
            8.0,
            if primary {
                art_tint
            } else {
                Color::rgba(255, 255, 255, 0.09)
            },
        );
        p.stroke_rounded_rect(
            br,
            8.0,
            Color::rgba(255, 255, 255, if primary { 0.35 } else { 0.14 }),
            1.0,
            false,
        );
        p.draw_icon(
            ico,
            br.center_x(),
            br.center_y(),
            11.5,
            if primary {
                pick_readable_ink_color(art_tint)
            } else {
                Color::from_hex("#F8FAFC")
            },
        );
    }

    // Bottom hairline progress track + tabular time
    let prog = if d.media.duration_secs > 0 {
        (d.media.position_secs as f32 / d.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar = RectF::new(rx, inner.bottom() - 18.0, rw, 3.2);
    p.fill_rounded_rect(bar, 1.6, Color::rgba(255, 255, 255, 0.14));
    p.fill_rounded_rect(
        RectF::new(bar.x, bar.y, (bar.w * prog).max(3.0), bar.h),
        1.6,
        art_tint,
    );
    p.draw_text_role(
        &format!(
            "{} / {}",
            format_mmss(d.media.position_secs),
            format_mmss(d.media.duration_secs)
        ),
        RectF::new(rx, inner.bottom() - 12.0, rw, 13.0),
        TypeRole::ControlNumeric,
        Color::from_hex("#94A3B8"),
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

/// Style 3: `artwork-hero` (*Albüm Vitrin*) — full-bleed edge-to-edge poster cover with smooth
/// bottom dark optical scrim, crisp white title, floating circular play button, and hairline scrubber.
pub(crate) fn paint_artwork_hero(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
) {
    let r = ctx.bounds;
    let rad = SurfaceRadii::for_desktop_widget(ctx.instance.size.eq_ignore_ascii_case("S")).outer;
    let accent = widget_accent_color(ctx);
    let art_tint = album_dominant_color(d, accent);

    p.draw_soft_shadow(r, rad, 0.50, 9.0, 13.0);
    let _ = draw_album_artwork(p, atlas, dev_gen, r, rad, d, art_tint, ctx.theme);

    let clipped = p.push_rounded_clip(r, rad);
    // Smooth dark optical scrim over bottom 62% guaranteeing WCAG AAA white ink readability
    let scrim = RectF::new(r.x, r.y + r.h * 0.34, r.w, r.h * 0.66);
    p.fill_linear_gradient_rounded(
        scrim,
        0.0,
        Color::rgba(6, 9, 16, 0.0),
        Color::rgba(6, 9, 16, 0.92),
        true,
    );
    if clipped {
        p.pop_rounded_clip();
    }
    p.stroke_rounded_rect(r, rad, Color::rgba(255, 255, 255, 0.24), 1.1, false);

    let inner = r.inset(14.0, 12.0);
    // Top-left frosted source pill
    let app_pill = RectF::new(inner.x, inner.y, 78.0, 20.0);
    p.fill_rounded_rect(app_pill, 10.0, Color::rgba(8, 12, 22, 0.62));
    p.stroke_rounded_rect(app_pill, 10.0, Color::rgba(255, 255, 255, 0.20), 0.9, false);
    p.draw_text_role(
        &d.media.app_name,
        app_pill,
        TypeRole::MicroBadge,
        Color::from_hex("#F8FAFC"),
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Bottom-right floating circular play button + Prev/Next micro buttons
    let next_r = RectF::new(inner.right() - 24.0, inner.bottom() - 42.0, 24.0, 24.0);
    let play_r = RectF::new(next_r.x - 36.0, inner.bottom() - 46.0, 32.0, 32.0);
    let prev_r = RectF::new(play_r.x - 28.0, inner.bottom() - 42.0, 24.0, 24.0);

    for (br, ico) in [(prev_r, IconKind::Prev), (next_r, IconKind::Next)] {
        p.fill_circle(
            br.center_x(),
            br.center_y(),
            11.5,
            Color::rgba(15, 23, 42, 0.56),
        );
        p.stroke_circle(
            br.center_x(),
            br.center_y(),
            11.5,
            Color::rgba(255, 255, 255, 0.24),
            0.9,
            false,
        );
        p.draw_icon(
            ico,
            br.center_x(),
            br.center_y(),
            10.5,
            Color::from_hex("#F8FAFC"),
        );
    }
    p.fill_radial_glow(
        play_r.center_x(),
        play_r.center_y(),
        22.0,
        22.0,
        art_tint.with_alpha(0.45),
    );
    p.fill_circle(
        play_r.center_x(),
        play_r.center_y(),
        16.0,
        Color::from_hex("#FFFFFF"),
    );
    p.draw_icon(
        if d.media.is_playing {
            IconKind::Pause
        } else {
            IconKind::Play
        },
        play_r.center_x(),
        play_r.center_y(),
        13.5,
        Color::from_hex("#0F172A"),
    );

    // Crisp white editorial title + silver artist at bottom-left (ample height for descenders!)
    let tw = (prev_r.x - inner.x - 10.0).max(60.0);
    p.draw_text_role(
        &d.media.title,
        RectF::new(inner.x, inner.bottom() - 56.0, tw, 26.0),
        TypeRole::PageTitle,
        Color::from_hex("#FFFFFF"),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &d.media.artist,
        RectF::new(inner.x, inner.bottom() - 30.0, tw, 17.0),
        TypeRole::Caption,
        Color::rgba(226, 232, 240, 0.88),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Hairline glowing bottom scrubber
    let prog = if d.media.duration_secs > 0 {
        (d.media.position_secs as f32 / d.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar = RectF::new(r.x + 14.0, r.bottom() - 10.0, r.w - 28.0, 3.0);
    p.fill_rounded_rect(bar, 1.5, Color::rgba(255, 255, 255, 0.22));
    p.fill_rounded_rect(
        RectF::new(bar.x, bar.y, (bar.w * prog).max(4.0), bar.h),
        1.5,
        Color::from_hex("#FFFFFF"),
    );
}
