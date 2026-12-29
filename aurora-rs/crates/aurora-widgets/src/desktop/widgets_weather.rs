//! Flagship Desktop Weather Widget (`weather`) — Atmospheric Sky Canvas with condition-aware
//! sky gradient, layered vector Sun/Moon/Cloud/Rain art, bold hero temperature numeral,
//! smooth 4-hour temperature sparkline curve with glowing dots, and Humidity/Wind/Feels-Like
//! micro-pills (`default` Atmosferik / `compact` Kompakt).

use aurora_core::{Color, ColorMode};
use aurora_design::{SurfaceRadii, TypeRole};
use aurora_render::{LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::draw_temp_sparkline_curve;
use crate::desktop::skin_frame::{paint_desktop_skin_frame, widget_accent_color};
use crate::desktop::widgets_variants::normalize_desktop_widget_variant;
use crate::desktop::widgets_weather_styles::{
    paint_weather_forecast_grid, paint_weather_minimal_editorial,
};
use crate::traits::{
    DesktopRenderContext, DesktopWidget, DesktopWidgetMeta, DesktopWidgetSkin, WidgetDemand,
};

pub fn widgets() -> Vec<Box<dyn DesktopWidget>> {
    vec![Box::new(WeatherDesktopWidget)]
}

struct WeatherDesktopWidget;

impl DesktopWidget for WeatherDesktopWidget {
    fn meta(&self) -> DesktopWidgetMeta {
        DesktopWidgetMeta {
            kind: "weather",
            title_tr: "Hava Durumu",
            title_en: "Weather",
            variants: &["default", "compact", "forecast-grid", "minimal-editorial"],
            default_variant: "default",
            default_skin: DesktopWidgetSkin::LiquidGlass,
            demand: WidgetDemand::WEATHER,
            supports_inline_edit: false,
        }
    }

    fn paint(
        &self,
        p: &Painter<'_>,
        tc: &mut TextLayoutCache,
        ctx: &DesktopRenderContext<'_>,
        d: &WidgetDataSnapshot,
        _fb: &mut LayoutFrameBuilder,
    ) {
        let inner = paint_desktop_skin_frame(p, ctx);
        let accent = widget_accent_color(ctx);
        let variant = normalize_desktop_widget_variant("weather", &ctx.instance.variant);
        if variant == "forecast-grid" {
            paint_weather_forecast_grid(p, tc, ctx, d, inner, accent);
            return;
        }
        if variant == "minimal-editorial" {
            paint_weather_minimal_editorial(p, tc, ctx, d, inner, accent);
            return;
        }
        let is_light = ctx.theme.color_mode == ColorMode::Light;
        let is_night = d.hour < 6 || d.hour >= 20;
        let cond_lower = d.weather.condition_tr.to_lowercase();
        let is_rain = cond_lower.contains("yağmur") || cond_lower.contains("rain");
        let is_cloudy = cond_lower.contains("bulut") || cond_lower.contains("cloud") || is_rain;

        // 1. Condition-aware subtle atmospheric sky gradient clipped to the card shell
        if !ctx.theme.is_high_contrast {
            let rad =
                SurfaceRadii::for_desktop_widget(ctx.instance.size.eq_ignore_ascii_case("S")).outer;
            let clipped = p.push_rounded_clip(ctx.bounds.inset(1.0, 1.0), (rad - 1.0).max(4.0));
            let (sky_top, sky_bot, glow_col) = if is_night {
                (
                    Color::from_hex("#1E1B4B").with_alpha(if is_light { 0.14 } else { 0.42 }),
                    Color::from_hex("#0F172A").with_alpha(0.05),
                    Color::from_hex("#818CF8").with_alpha(0.24),
                )
            } else if is_rain {
                (
                    Color::from_hex("#0369A1").with_alpha(if is_light { 0.14 } else { 0.34 }),
                    Color::from_hex("#1E293B").with_alpha(0.04),
                    Color::from_hex("#38BDF8").with_alpha(0.22),
                )
            } else {
                (
                    Color::from_hex("#0EA5E9").with_alpha(if is_light { 0.16 } else { 0.30 }),
                    Color::from_hex("#F59E0B").with_alpha(if is_light { 0.08 } else { 0.05 }),
                    Color::from_hex("#FBBF24").with_alpha(if is_light { 0.28 } else { 0.24 }),
                )
            };
            p.fill_linear_gradient_rounded(ctx.bounds, 0.0, sky_top, sky_bot, true);
            p.fill_radial_glow(
                ctx.bounds.right() - 48.0,
                ctx.bounds.y + 34.0,
                76.0,
                56.0,
                glow_col,
            );
            if clipped {
                p.pop_rounded_clip();
            }
        }

        // 2. Layered vector Sun / Moon / Cloud / Rain emblem (top-right)
        let art_cx = inner.right() - 34.0;
        let art_cy = inner.y + 30.0;
        paint_weather_emblem(p, art_cx, art_cy, is_night, is_cloudy, is_rain, is_light);

        let temp_txt = if d.weather.valid {
            format!("{:.0}°", d.weather.temp_c)
        } else {
            "—°".into()
        };
        let cond_txt = if d.weather.condition_tr.trim().is_empty() {
            if ctx.locale_tr {
                "Yükleniyor..."
            } else {
                "Loading..."
            }
        } else {
            d.weather.condition_tr.as_str()
        };
        let city_txt = if d.weather.city.trim().is_empty() {
            if ctx.locale_tr {
                "Konum"
            } else {
                "Location"
            }
        } else {
            d.weather.city.as_str()
        };
        // 3. City header + bold hero temperature + condition subtitle
        p.draw_text_role(
            city_txt,
            RectF::new(inner.x, inner.y, inner.w - 86.0, 16.0),
            TypeRole::SectionKicker,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            &temp_txt,
            RectF::new(inner.x, inner.y + 15.0, 84.0, 44.0),
            TypeRole::WidgetHero,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        p.draw_text_role(
            cond_txt,
            RectF::new(
                inner.x + 80.0,
                inner.y + 24.0,
                (inner.w - 156.0).max(60.0),
                19.0,
            ),
            TypeRole::RowTitle,
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );

        // 4. Tactile micro-pills: Humidity, Wind, Feels-Like
        let pills = [
            d.weather
                .humidity_pct
                .map(|h| format!("Nem %{h}"))
                .unwrap_or_else(|| "Nem —".into()),
            d.weather
                .wind_kmh
                .map(|w| format!("{w} km/s"))
                .unwrap_or_else(|| "— km/s".into()),
            d.weather
                .feels_like_c
                .map(|f| format!("His {f}°"))
                .unwrap_or_else(|| "His —".into()),
        ];
        let pill_y = inner.y + 62.0;
        let gap = 6.0;
        let pw = (inner.w - gap * 2.0) / 3.0;
        for (i, label) in pills.iter().enumerate() {
            let pr = RectF::new(inner.x + i as f32 * (pw + gap), pill_y, pw, 20.0);
            p.fill_rounded_rect(pr, 10.0, ctx.theme.control_rest);
            p.stroke_rounded_rect(pr, 10.0, ctx.theme.border_subtle, 0.85, false);
            p.draw_text_role(
                label,
                pr,
                TypeRole::MicroBadge,
                ctx.theme.text_secondary,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                tc,
            );
        }

        if normalize_desktop_widget_variant("weather", &ctx.instance.variant) == "compact" {
            return;
        }

        // 5. Smooth 4-hour temperature sparkline curve with glowing dots
        let curve_r = RectF::new(
            inner.x,
            pill_y + 26.0,
            inner.w,
            (inner.bottom() - (pill_y + 26.0)).max(46.0),
        );
        let curve_col = if is_night {
            Color::from_hex("#818CF8")
        } else if is_rain {
            Color::from_hex("#38BDF8")
        } else {
            accent
        };
        draw_temp_sparkline_curve(
            p,
            tc,
            curve_r,
            &d.weather.hourly_forecast,
            curve_col,
            ctx.theme,
            ctx.dpi_scale,
        );
    }
}

fn paint_weather_emblem(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    is_night: bool,
    is_cloudy: bool,
    is_rain: bool,
    is_light: bool,
) {
    if is_night {
        // Luminous silver-indigo crescent moon
        p.fill_radial_glow(
            cx + 4.0,
            cy - 4.0,
            26.0,
            26.0,
            Color::from_hex("#818CF8").with_alpha(0.30),
        );
        p.fill_circle(cx + 4.0, cy - 4.0, 12.0, Color::from_hex("#E0E7FF"));
        p.fill_circle(
            cx + 9.0,
            cy - 7.0,
            10.5,
            if is_light {
                Color::from_hex("#DDE6F3")
            } else {
                Color::from_hex("#16213B")
            },
        );
    } else {
        // Warm layered glowing Sun with corona & delicate rays
        let sx = if is_cloudy { cx + 8.0 } else { cx };
        let sy = if is_cloudy { cy - 7.0 } else { cy };
        p.fill_radial_glow(
            sx,
            sy,
            28.0,
            28.0,
            Color::from_hex("#FBBF24").with_alpha(0.45),
        );
        p.fill_circle(sx, sy, 12.5, Color::from_hex("#F59E0B"));
        p.fill_circle(sx - 1.5, sy - 1.5, 9.5, Color::from_hex("#FDE047"));
    }

    if is_cloudy {
        // Soft sculpted layered cloud in foreground
        let cloud_base = if is_light {
            Color::from_hex("#FFFFFF")
        } else {
            Color::from_hex("#E2E8F0")
        };
        let cloud_shade = if is_light {
            Color::from_hex("#CBD5E1")
        } else {
            Color::from_hex("#94A3B8")
        };
        let base_r = RectF::new(cx - 21.0, cy + 2.0, 38.0, 13.0);
        p.fill_rounded_rect(base_r, 6.5, cloud_shade);
        p.fill_circle(cx - 9.0, cy + 3.0, 9.5, cloud_base);
        p.fill_circle(cx + 3.0, cy + 1.0, 11.5, cloud_base);
        p.fill_circle(cx + 12.0, cy + 6.0, 7.5, cloud_base);
        p.fill_rounded_rect(RectF::new(cx - 19.0, cy + 4.0, 34.0, 10.0), 5.0, cloud_base);
    }

    if is_rain {
        let drop = Color::from_hex("#38BDF8");
        for &dx in &[-10.0_f32, 0.0, 10.0] {
            p.draw_line(
                cx + dx,
                cy + 17.0,
                cx + dx - 3.0,
                cy + 24.0,
                drop,
                1.8,
                false,
            );
        }
    }
}
