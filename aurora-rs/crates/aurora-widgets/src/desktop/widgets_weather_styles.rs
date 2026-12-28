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
        &format!("{:.0}°C", d.weather.temp_c),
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

    let base_t = d.weather.temp_c.round() as i32;
    let days: [(&str, IconKind, Color, i32, i32, u8); 4] = if ctx.locale_tr {
        [
            (
                "Pzt",
                IconKind::Sun,
                Color::from_hex("#F59E0B"),
                base_t + 2,
                base_t - 5,
                10,
            ),
            (
                "Sal",
                IconKind::Cloud,
                Color::from_hex("#38BDF8"),
                base_t,
                base_t - 6,
                35,
            ),
            (
                "Çar",
                IconKind::Cloud,
                Color::from_hex("#60A5FA"),
                base_t - 2,
                base_t - 7,
                65,
            ),
            (
                "Per",
                IconKind::Sun,
                Color::from_hex("#FBBF24"),
                base_t + 3,
                base_t - 4,
                5,
            ),
        ]
    } else {
        [
            (
                "Mon",
                IconKind::Sun,
                Color::from_hex("#F59E0B"),
                base_t + 2,
                base_t - 5,
                10,
            ),
            (
                "Tue",
                IconKind::Cloud,
                Color::from_hex("#38BDF8"),
                base_t,
                base_t - 6,
                35,
            ),
            (
                "Wed",
                IconKind::Cloud,
                Color::from_hex("#60A5FA"),
                base_t - 2,
                base_t - 7,
                65,
            ),
            (
                "Thu",
                IconKind::Sun,
                Color::from_hex("#FBBF24"),
                base_t + 3,
                base_t - 4,
                5,
            ),
        ]
    };

    let grid_y = inner.y + 30.0;
    let grid_h = (inner.bottom() - grid_y).max(76.0);
    let gap = 7.0;
    let cw = (inner.w - gap * 3.0) / 4.0;
    let is_light = ctx.theme.color_mode == ColorMode::Light;

    for (i, &(day, ico, col, hi, lo, rain_pct)) in days.iter().enumerate() {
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
            day,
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

        // High / Low tabular temps
        p.draw_text_role(
            &format!("{hi}°"),
            RectF::new(card.x + 2.0, card.y + 49.0, card.w - 4.0, 17.0),
            TypeRole::ChipNumeric,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            &format!("{lo}°"),
            RectF::new(card.x + 2.0, card.y + 65.0, card.w - 4.0, 14.0),
            TypeRole::ControlNumeric,
            ctx.theme.text_muted,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        // Vertical thermal bar + precipitation pill at bottom
        let bar = RectF::new(card.x + 10.0, card.bottom() - 22.0, card.w - 20.0, 3.2);
        p.fill_rounded_rect(bar, 1.6, ctx.theme.surface3);
        let fill_frac = ((hi - lo) as f32 / 12.0).clamp(0.35, 0.95);
        p.fill_rounded_rect(RectF::new(bar.x, bar.y, bar.w * fill_frac, bar.h), 1.6, col);
        p.draw_text_role(
            &format!("%{rain_pct}"),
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
    p.draw_text_role(
        &d.weather.city.to_uppercase(),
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

    // Oversized editorial degree display + right condition & feels-like block
    p.draw_text_role(
        &format!("{:.0}°", d.weather.temp_c),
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
        &d.weather.condition_tr,
        RectF::new(rx, inner.y + 28.0, rw, 22.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    let feels = d
        .weather
        .feels_like_c
        .unwrap_or(d.weather.temp_c.round() as i32);
    p.draw_text_role(
        &format!(
            "{} {}°C",
            if ctx.locale_tr {
                "Hissedilen"
            } else {
                "Feels like"
            },
            feels
        ),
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
            format!("%{}", d.weather.humidity_pct.unwrap_or(58)),
        ),
        (
            if ctx.locale_tr { "RÜZGAR" } else { "WIND" },
            format!("{} km/s", d.weather.wind_kmh.unwrap_or(14)),
        ),
        (
            if ctx.locale_tr {
                "GÜN BATIMI"
            } else {
                "SUNSET"
            },
            format!("{:02}:{:02}", d.sunset_min / 60, d.sunset_min % 60),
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
