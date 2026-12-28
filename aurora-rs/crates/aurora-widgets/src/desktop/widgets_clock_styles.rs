//! Flagship Desktop Clock additional styles (`word-clock` Turkish matrix & `flip` split tiles).

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_open_arc;
use crate::traits::DesktopRenderContext;

fn format_turkish_full_spoken(hour: u8, minute: u8) -> Vec<&'static str> {
    const HOURS: [&str; 24] = [
        "GECE YARISI",
        "BİR",
        "İKİ",
        "ÜÇ",
        "DÖRT",
        "BEŞ",
        "ALTI",
        "YEDİ",
        "SEKİZ",
        "DOKUZ",
        "ON",
        "ON BİR",
        "ON İKİ",
        "ON ÜÇ",
        "ON DÖRT",
        "ON BEŞ",
        "ON ALTI",
        "ON YEDİ",
        "ON SEKİZ",
        "ON DOKUZ",
        "YİRMİ",
        "YİRMİ BİR",
        "YİRMİ İKİ",
        "YİRMİ ÜÇ",
    ];
    const TENS: [&str; 6] = ["", "ON", "YİRMİ", "OTUZ", "KIRK", "ELLİ"];
    const ONES: [&str; 10] = [
        "", "BİR", "İKİ", "ÜÇ", "DÖRT", "BEŞ", "ALTI", "YEDİ", "SEKİZ", "DOKUZ",
    ];
    let mut words = vec!["SAAT", HOURS[(hour as usize) % 24]];
    if minute == 15 {
        words.push("ÇEYREK");
    } else if minute == 30 {
        words.push("BUÇUK");
    } else if minute > 0 {
        let t = (minute / 10) as usize;
        let o = (minute % 10) as usize;
        if t > 0 && t < TENS.len() {
            words.push(TENS[t]);
        }
        if o > 0 && o < ONES.len() {
            words.push(ONES[o]);
        }
    }
    words
}

pub(crate) fn paint_turkish_word_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    p.draw_text_role(
        "KELİME SAATİ · TR",
        RectF::new(inner.x, inner.y, inner.w * 0.52, 15.0),
        TypeRole::MicroBadge,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!(
            "{} · {:02}:{:02}:{:02}",
            d.date_short_tr, d.hour, d.minute, d.second
        ),
        RectF::new(inner.x + inner.w * 0.44, inner.y, inner.w * 0.56, 15.0),
        TypeRole::ControlNumeric,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let active_sentence = format_turkish_full_spoken(d.hour, d.minute).join(" ");
    let body_top = inner.y + 20.0;
    let body_h = (inner.bottom() - body_top).max(58.0);

    p.draw_text_role(
        "BİR  ·  İKİ  ·  ÜÇ  ·  BEŞ  ·  ÇEYREK  ·  BUÇUK",
        RectF::new(inner.x, body_top, inner.w, 16.0),
        TypeRole::MicroBadge,
        ctx.theme.text_muted.with_alpha(0.32),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let active_y = body_top + (body_h - 36.0) * 0.48;
    let glow_r = RectF::new(inner.x, active_y, inner.w, 34.0);
    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            glow_r.x + glow_r.w * 0.36,
            glow_r.center_y(),
            glow_r.w * 0.50,
            22.0,
            accent.with_alpha(0.24),
        );
    }
    p.draw_text_role(
        &active_sentence,
        glow_r,
        TypeRole::PageTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let bot_y = inner.bottom() - 16.0;
    p.draw_text_role(
        "ON  ·  OTUZ  ·  KIRK  ·  ELLİ  ·  GECE  ·  TAM",
        RectF::new(inner.x, bot_y, inner.w, 15.0),
        TypeRole::MicroBadge,
        ctx.theme.text_muted.with_alpha(0.32),
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.fill_rounded_rect(RectF::new(inner.x, active_y + 32.0, 44.0, 2.2), 1.1, accent);
}

pub(crate) fn paint_split_flip_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let tile_top = if is_light {
        Color::from_hex("#F1F4F9")
    } else {
        Color::from_hex("#1B1F29")
    };
    let tile_bot = if is_light {
        Color::from_hex("#E3E8F0")
    } else {
        Color::from_hex("#12151C")
    };
    let tile_border = if is_light {
        Color::rgba(15, 23, 42, 0.16)
    } else {
        Color::rgba(255, 255, 255, 0.14)
    };
    let crease = if is_light {
        Color::rgba(15, 23, 42, 0.28)
    } else {
        Color::rgba(0, 0, 0, 0.72)
    };

    let tile_h = (inner.h - 32.0).clamp(64.0, 96.0);
    let tile_w = ((inner.w - 64.0) * 0.5).clamp(84.0, 132.0);
    let y0 = inner.y + 4.0;
    let hr_r = RectF::new(inner.x, y0, tile_w, tile_h);
    let mn_r = RectF::new(hr_r.right() + 12.0, y0, tile_w, tile_h);
    let sc_r = RectF::new(
        mn_r.right() + 10.0,
        y0 + tile_h - 42.0,
        (inner.right() - mn_r.right() - 10.0).max(38.0),
        42.0,
    );

    for (tr, text, is_small) in [
        (hr_r, format!("{:02}", d.hour), false),
        (mn_r, format!("{:02}", d.minute), false),
        (sc_r, format!("{:02}", d.second), true),
    ] {
        p.draw_soft_shadow(tr, 10.0, 0.30, 4.0, 6.0);
        p.fill_linear_gradient_rounded(tr, 10.0, tile_top, tile_bot, true);
        p.stroke_rounded_rect(tr, 10.0, tile_border, 1.0, false);
        p.draw_text_role(
            &text,
            tr,
            if is_small {
                TypeRole::SectionTitle
            } else {
                TypeRole::WidgetHero
            },
            if is_small {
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
        let cy = tr.center_y();
        let crease_col = if is_small {
            crease.with_alpha(crease.a * 0.45)
        } else {
            crease
        };
        p.draw_line(
            tr.x + 1.0,
            cy,
            tr.right() - 1.0,
            cy,
            crease_col,
            if is_small { 0.9 } else { 1.5 },
            false,
        );
        if !is_small {
            p.fill_rounded_rect(RectF::new(tr.x + 2.0, cy - 4.0, 3.0, 8.0), 1.5, tile_border);
            p.fill_rounded_rect(
                RectF::new(tr.right() - 5.0, cy - 4.0, 3.0, 8.0),
                1.5,
                tile_border,
            );
        }
    }

    p.draw_text_role(
        &format!("{} · {}", d.weekday_tr, d.date_short_tr),
        RectF::new(inner.x, inner.bottom() - 18.0, inner.w, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
}

/// Style 5: `orbital` (*Yörünge Kronograf*) — concentric solar/hour, minute, and second
/// orbital rings with luminous planetary satellites paired with precision tabular readout.
pub(crate) fn paint_orbital_chronograph(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let outer_r = (inner.h * 0.45).clamp(38.0, 58.0);
    let cx = inner.x + outer_r + 6.0;
    let cy = inner.center_y();

    let hr_frac = ((f32::from(d.hour % 12) + f32::from(d.minute) / 60.0) / 12.0).clamp(0.02, 1.0);
    let mn_frac = ((f32::from(d.minute) + f32::from(d.second) / 60.0) / 60.0).clamp(0.02, 1.0);
    let sc_frac = (f32::from(d.second) / 60.0).clamp(0.02, 1.0);
    let solar_col = Color::from_hex("#F59E0B");
    let min_col = accent;
    let sec_col = Color::from_hex("#38BDF8");

    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            cx,
            cy,
            outer_r + 12.0,
            outer_r + 12.0,
            min_col.with_alpha(0.18),
        );
    }

    // Three concentric orbital tracks + active arcs + glowing satellite spheres
    let orbits = [
        (outer_r, hr_frac, solar_col, 3.2_f32, 4.4_f32),
        (outer_r - 11.5, mn_frac, min_col, 3.0, 4.0),
        (outer_r - 23.0, sc_frac, sec_col, 2.4, 3.4),
    ];
    for (rad, frac, col, thick, orb_r) in orbits {
        if rad <= 8.0 {
            continue;
        }
        p.stroke_circle(cx, cy, rad, ctx.theme.surface3.with_alpha(0.55), 1.4, false);
        let start = -90.0_f32;
        let end = start + frac * 360.0;
        draw_open_arc(p, cx, cy, rad, start, end, thick, col);
        let ang = end.to_radians();
        let ox = cx + ang.cos() * rad;
        let oy = cy + ang.sin() * rad;
        p.fill_circle(ox, oy, orb_r + 2.4, col.with_alpha(0.28));
        p.fill_circle(ox, oy, orb_r, col);
    }
    // Center solar nucleus dot
    p.fill_circle(cx, cy, 5.5, solar_col.with_alpha(0.28));
    p.fill_circle(cx, cy, 3.0, solar_col);

    // Right precision chronograph telemetry column
    let tx = cx + outer_r + 16.0;
    let tw = (inner.right() - tx).max(76.0);
    p.draw_text_role(
        if ctx.locale_tr {
            "YÖRÜNGE KRONOGRAF"
        } else {
            "ORBITAL CHRONO"
        },
        RectF::new(tx, inner.y + 4.0, tw, 14.0),
        TypeRole::MicroBadge,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{:02}:{:02}:{:02}", d.hour, d.minute, d.second),
        RectF::new(tx, inner.y + 22.0, tw, 34.0),
        TypeRole::WidgetMetric,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.weekday_tr, d.date_short_tr),
        RectF::new(tx, inner.y + 58.0, tw, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Daylight progress bar (`sunrise_min..sunset_min`)
    let day_span = d.sunset_min.saturating_sub(d.sunrise_min).max(1) as f32;
    let day_prog =
        ((f32::from(d.minute_of_day) - f32::from(d.sunrise_min)) / day_span).clamp(0.0, 1.0);
    let bar_y = inner.bottom() - 28.0;
    let bar = RectF::new(tx, bar_y, tw, 4.5);
    p.fill_rounded_rect(bar, 2.2, ctx.theme.surface3.with_alpha(0.75));
    let fw = (bar.w * day_prog).max(4.0);
    p.fill_rounded_rect(RectF::new(bar.x, bar.y, fw, bar.h), 2.2, solar_col);
    p.fill_circle(bar.x + fw, bar.center_y(), 3.4, solar_col);
    p.draw_text_role(
        &format!(
            "Gün {:02}:{:02} · Batım {:02}:{:02}",
            d.sunrise_min / 60,
            d.sunrise_min % 60,
            d.sunset_min / 60,
            d.sunset_min % 60
        ),
        RectF::new(tx, inner.bottom() - 17.0, tw, 15.0),
        TypeRole::MicroBadge,
        ctx.theme.text_muted,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let _ = PI;
}
