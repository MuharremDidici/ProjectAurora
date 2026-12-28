//! Horological & Astronomical Desktop Clock style 10: `solar-horizon` (*Güneş Ufku*) —
//! living astronomical daylight parabola with glowing sun position along the horizon curve,
//! sunrise/sunset horizon markers, crisp thin tabular clock, and Turkish date.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{FontFamily, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::traits::DesktopRenderContext;

/// Evaluates normalized solar elevation `[-0.58 .. +1.0]` at fractional day `t ∈ [0.0, 1.0]`,
/// crossing `0.0` (horizon) cleanly at `t_rise` and `t_set`.
fn solar_elevation_curve(t: f32, t_rise: f32, t_set: f32) -> f32 {
    let rise = t_rise.clamp(0.10, 0.45);
    let set = t_set.clamp(0.55, 0.90);
    if t >= rise && t <= set {
        (((t - rise) / (set - rise).max(0.05)) * PI).sin()
    } else {
        let night_len = (1.0 - (set - rise)).max(0.10);
        let dist = if t > set { t - set } else { (1.0 - set) + t };
        -(((dist / night_len).clamp(0.0, 1.0)) * PI).sin() * 0.58
    }
}

/// Style 10: `solar-horizon` (*Güneş Ufku*).
pub(crate) fn paint_solar_horizon_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let t_rise = (f32::from(d.sunrise_min) / 1440.0).clamp(0.12, 0.44);
    let t_set = (f32::from(d.sunset_min) / 1440.0).clamp(0.56, 0.88);
    let t_now = (f32::from(d.minute_of_day) / 1440.0).clamp(0.0, 1.0);
    let is_day = t_now >= t_rise && t_now <= t_set;

    let sun_gold = if is_light {
        Color::from_hex("#D97706")
    } else {
        Color::from_hex("#FBBF24")
    };
    let sun_bright = Color::from_hex("#FDE68A");
    let night_col = if is_light {
        Color::from_hex("#4F46E5")
    } else {
        Color::from_hex("#818CF8")
    };

    // Upper-left crisp thin tabular clock + seconds pill
    p.draw_text(
        &format!("{:02}:{:02}", d.hour, d.minute),
        RectF::new(inner.x, inner.y - 2.0, 112.0, 42.0),
        34.0,
        300,
        ctx.theme.text_primary,
        FontFamily::Ui,
        TextAlign::Left,
        true,
        false,
    );
    let sec_pill = RectF::new(inner.x + 96.0, inner.y + 9.0, 34.0, 18.0);
    p.fill_rounded_rect(
        sec_pill,
        9.0,
        sun_gold.with_alpha(if is_light { 0.16 } else { 0.22 }),
    );
    p.draw_text_role(
        &format!(":{:02}", d.second),
        sec_pill,
        TypeRole::MicroBadge,
        sun_gold,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Upper-right astronomical sky phase kicker + Turkish date
    let phase_lbl = match (ctx.locale_tr, is_day) {
        (true, true) => "GÜNDÜZ · GÜNEŞ UFKU",
        (true, false) => "GECE · GÜNEŞ UFKU",
        (false, true) => "DAYLIGHT · HORIZON",
        (false, false) => "NIGHT · HORIZON",
    };
    let right_x = inner.x + 136.0;
    let right_w = (inner.w - 136.0).max(60.0);
    p.draw_text_role(
        phase_lbl,
        RectF::new(right_x, inner.y + 2.0, right_w, 14.0),
        TypeRole::MicroBadge,
        if is_day { sun_gold } else { night_col },
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{} · {}", d.weekday_tr, d.date_short_tr),
        RectF::new(right_x, inner.y + 18.0, right_w, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    // Living astronomical horizon & daylight parabola stage
    let stage = RectF::new(inner.x, inner.y + 44.0, inner.w, (inner.h - 46.0).max(62.0));
    let horizon_y = stage.y + stage.h * 0.62;
    let peak_amp = (horizon_y - stage.y - 10.0).max(16.0);
    let trough_amp = (stage.bottom() - horizon_y - 16.0).max(10.0);

    let pt_at = |t: f32| -> (f32, f32) {
        let elev = solar_elevation_curve(t, t_rise, t_set);
        let x = stage.x + 6.0 + (stage.w - 12.0) * t;
        let y = if elev >= 0.0 {
            horizon_y - elev * peak_amp
        } else {
            horizon_y - elev * trough_amp
        };
        (x, y)
    };

    let (rise_x, _) = pt_at(t_rise);
    let (set_x, _) = pt_at(t_set);
    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            (rise_x + set_x) * 0.5,
            horizon_y - peak_amp * 0.42,
            (set_x - rise_x) * 0.54,
            peak_amp * 0.85,
            sun_gold.with_alpha(if is_light { 0.15 } else { 0.18 }),
        );
    }

    p.draw_line(
        stage.x,
        horizon_y,
        stage.right(),
        horizon_y,
        ctx.theme
            .border_strong
            .with_alpha(if is_light { 0.60 } else { 0.45 }),
        1.0,
        true,
    );

    // 48-segment smooth daylight & night solar parabola
    let steps = 48usize;
    let mut prev = pt_at(0.0);
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let next = pt_at(t);
        let mid_t = (t - 0.5 / steps as f32).clamp(0.0, 1.0);
        let above = mid_t >= t_rise && mid_t <= t_set;
        let elapsed = mid_t <= t_now;
        let col = if above {
            if elapsed {
                sun_gold
            } else {
                sun_gold.with_alpha(0.38)
            }
        } else {
            night_col.with_alpha(if elapsed { 0.62 } else { 0.30 })
        };
        p.draw_line(
            prev.0,
            prev.1,
            next.0,
            next.1,
            col,
            if above && elapsed { 2.4 } else { 1.6 },
            false,
        );
        prev = next;
    }

    // Sunrise & sunset horizon markers
    for (mx, lbl, col) in [
        (
            rise_x,
            format!("↑ {:02}:{:02}", d.sunrise_min / 60, d.sunrise_min % 60),
            sun_gold,
        ),
        (
            set_x,
            format!("↓ {:02}:{:02}", d.sunset_min / 60, d.sunset_min % 60),
            accent,
        ),
    ] {
        p.draw_line(mx, horizon_y - 4.0, mx, horizon_y + 4.0, col, 1.2, false);
        p.fill_circle(mx, horizon_y, 2.8, col);
        let lw = 56.0_f32;
        let lx = (mx - lw * 0.5).clamp(stage.x, stage.right() - lw);
        p.draw_text_role(
            &lbl,
            RectF::new(lx, stage.bottom() - 15.0, lw, 14.0),
            TypeRole::MicroBadge,
            ctx.theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }

    // Live glowing Sun / Moon orb along curve + plumb drop to horizon
    let (orb_x, orb_y) = pt_at(t_now);
    let orb_col = if is_day { sun_gold } else { night_col };
    p.draw_line(
        orb_x,
        orb_y,
        orb_x,
        horizon_y,
        orb_col.with_alpha(0.45),
        1.0,
        true,
    );
    p.fill_circle(orb_x, horizon_y, 2.0, orb_col);
    p.fill_radial_glow(orb_x, orb_y, 16.0, 16.0, orb_col.with_alpha(0.46));
    p.fill_circle(orb_x, orb_y, 6.2, orb_col.with_alpha(0.40));
    p.fill_circle(
        orb_x,
        orb_y,
        4.4,
        if is_day { sun_bright } else { night_col },
    );
    p.fill_circle(orb_x, orb_y, 2.2, Color::WHITE);
}
