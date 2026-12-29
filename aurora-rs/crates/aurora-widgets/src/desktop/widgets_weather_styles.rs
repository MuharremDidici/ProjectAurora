//! Additional museum-grade Desktop Weather styles:
//! - `forecast-grid` (*4 Günlük Tahmin*): 4 elevated day cards with mini vector weather glyphs,
//!   high/low temperature range bars, and precipitation badges.
//! - `minimal-editorial` (*Tipografik Hava*): Clean Swiss editorial layout with oversized degree
//!   numeral, hairline rules, poetic condition caption, and structured metric strip.

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::traits::DesktopRenderContext;

pub(crate) fn paint_weather_forecast_grid(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let temp_top = if d.weather.valid {
        format!("{:.0}°C", d.weather.temp_c)
    } else {
        "—°C".into()
    };
    // Top compact city + current temp header
    p.draw_text_role(
        &format!("{} · {}", d.weather.city, d.weather.condition_tr),
        RectF::new(inner.x, inner.y, inner.w - 72.0, 18.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &temp_top,
        RectF::new(inner.right() - 68.0, inner.y - 2.0, 68.0, 22.0),
        TypeRole::SectionTitle,
        accent,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_hairline_divider(
        inner.x,
        inner.y + 23.0,
        inner.right(),
        inner.y + 23.0,
        ctx.theme,
        ctx.dpi_scale,
    );

    let grid_y = inner.y + 30.0;
    let grid_h = (inner.bottom() - grid_y).max(76.0);
    if !d.weather.valid || d.weather.hourly_forecast.is_empty() {
        p.draw_text_role(
            if ctx.locale_tr {
                "Saatlik tahmin verisi bekleniyor..."
            } else {
                "Waiting for hourly forecast..."
            },
            RectF::new(inner.x, grid_y, inner.w, grid_h),
            TypeRole::Caption,
            ctx.theme.text_muted,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        return;
    }
    let count = d.weather.hourly_forecast.len().min(4);
    let gap = 7.0;
    let cw = (inner.w - gap * (count as f32 - 1.0)) / count as f32;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let min_t = d
        .weather
        .hourly_forecast
        .iter()
        .take(count)
        .map(|h| h.temp_c)
        .min()
        .unwrap_or(0);
    let max_t = d
        .weather
        .hourly_forecast
        .iter()
        .take(count)
        .map(|h| h.temp_c)
        .max()
        .unwrap_or(min_t + 1);
    let span = (max_t - min_t).max(1) as f32;

    for (i, slot) in d.weather.hourly_forecast.iter().take(count).enumerate() {
        let low_s = slot.summary.to_lowercase();
        let (ico, col) = if low_s.contains("yağmur") || low_s.contains("sağanak") {
            (IconKind::Cloud, Color::from_hex("#60A5FA"))
        } else if low_s.contains("bulut") || low_s.contains("sis") {
            (IconKind::Cloud, Color::from_hex("#38BDF8"))
        } else {
            (IconKind::Sun, Color::from_hex("#F59E0B"))
        };
        let card = RectF::new(inner.x + i as f32 * (cw + gap), grid_y, cw, grid_h);
        p.fill_rounded_rect(
            card,
            10.0,
            if i == 0 {
                accent.with_alpha(if is_light { 0.14 } else { 0.18 })
            } else {
                ctx.theme.control_rest
            },
        );
        p.stroke_rounded_rect(
            card,
            10.0,
            if i == 0 {
                accent.with_alpha(0.55)
            } else {
                ctx.theme.border_subtle
            },
            0.9,
            false,
        );
        p.draw_text_role(
            &slot.hour,
            RectF::new(card.x + 2.0, card.y + 6.0, card.w - 4.0, 15.0),
            TypeRole::ChipPrimary,
            if i == 0 {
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
        p.draw_icon(ico, card.center_x(), card.y + 34.0, 16.5, col);
        p.draw_text_role(
            &format!("{}°", slot.temp_c),
            RectF::new(card.x + 2.0, card.y + 52.0, card.w - 4.0, 19.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        let bar = RectF::new(card.x + 10.0, card.bottom() - 22.0, card.w - 20.0, 3.2);
        p.fill_rounded_rect(bar, 1.6, ctx.theme.surface3);
        let fill_frac = (((slot.temp_c - min_t) as f32 / span) * 0.65 + 0.30).clamp(0.30, 0.96);
        p.fill_rounded_rect(RectF::new(bar.x, bar.y, bar.w * fill_frac, bar.h), 1.6, col);
        p.draw_text_role(
            &slot.summary,
            RectF::new(card.x + 2.0, card.bottom() - 16.0, card.w - 4.0, 13.0),
            TypeRole::MicroBadge,
            ctx.theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}

pub(crate) fn paint_weather_minimal_editorial(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    // Architectural accent masthead rule
    p.fill_rounded_rect(RectF::new(inner.x, inner.y + 2.0, 28.0, 3.0), 1.5, accent);
    let city_lbl = if d.weather.city.trim().is_empty() {
        if ctx.locale_tr {
            "Konum"
        } else {
            "Location"
        }
    } else {
        d.weather.city.as_str()
    };
    let cond_lbl = if d.weather.condition_tr.trim().is_empty() {
        if ctx.locale_tr {
            "Yükleniyor..."
        } else {
            "Loading..."
        }
    } else {
        d.weather.condition_tr.as_str()
    };
    // Oversized editorial degree display + right condition & feels-like block
    p.draw_text_role(
        &city_lbl.to_uppercase(),
        RectF::new(inner.x + 36.0, inner.y - 1.0, inner.w - 96.0, 16.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &d.date_short_tr,
        RectF::new(inner.right() - 64.0, inner.y - 1.0, 64.0, 16.0),
        TypeRole::MicroBadge,
        ctx.theme.text_muted,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let temp_hero = if d.weather.valid {
        format!("{:.0}°", d.weather.temp_c)
    } else {
        "—°".into()
    };
    p.draw_text_role(
        &temp_hero,
        RectF::new(inner.x, inner.y + 22.0, 112.0, 56.0),
        TypeRole::WidgetHero,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let rx = inner.x + 114.0;
    let rw = (inner.right() - rx).max(80.0);
    p.draw_text_role(
        cond_lbl,
        RectF::new(rx, inner.y + 28.0, rw, 22.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let feels_lbl = d
        .weather
        .feels_like_c
        .map(|f| {
            format!(
                "{} {f}°C",
                if ctx.locale_tr {
                    "Hissedilen"
                } else {
                    "Feels like"
                }
            )
        })
        .unwrap_or_else(|| {
            if ctx.locale_tr {
                "Hissedilen —".into()
            } else {
                "Feels like —".into()
            }
        });
    p.draw_text_role(
        &feels_lbl,
        RectF::new(rx, inner.y + 52.0, rw, 16.0),
        TypeRole::Caption,
        accent,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Bottom editorial hairline + 3 clean typographic key/value columns
    let div_y = inner.bottom() - 42.0;
    p.draw_hairline_divider(
        inner.x,
        div_y,
        inner.right(),
        div_y,
        ctx.theme,
        ctx.dpi_scale,
    );

    let cols = [
        (
            if ctx.locale_tr { "NEM" } else { "HUMIDITY" },
            d.weather
                .humidity_pct
                .map(|h| format!("%{h}"))
                .unwrap_or_else(|| "—".into()),
        ),
        (
            if ctx.locale_tr { "RÜZGAR" } else { "WIND" },
            d.weather
                .wind_kmh
                .map(|w| format!("{w} km/s"))
                .unwrap_or_else(|| "—".into()),
        ),
        (
            if ctx.locale_tr {
                "GÜN BATIMI"
            } else {
                "SUNSET"
            },
            if d.sunset_min > 0 {
                format!("{:02}:{:02}", d.sunset_min / 60, d.sunset_min % 60)
            } else {
                "—".into()
            },
        ),
    ];
    let cw = inner.w / 3.0;
    for (i, (k, v)) in cols.iter().enumerate() {
        let cx = inner.x + i as f32 * cw;
        p.draw_text_role(
            k,
            RectF::new(cx, div_y + 6.0, cw, 13.0),
            TypeRole::MicroBadge,
            ctx.theme.text_muted,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            v,
            RectF::new(cx, div_y + 20.0, cw, 18.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}
