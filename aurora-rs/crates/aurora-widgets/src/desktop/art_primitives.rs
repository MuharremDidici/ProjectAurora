//! Reusable museum-grade Direct2D vector art primitives for Aurora Pure Native Desktop Widgets:
//! iStat segmented radial gauges, Swiss/Braun analog clock dials, live `IconAtlas` album art +
//! editorial procedural cover art, atmospheric weather skies & vector clouds/sun/rain/moon,
//! smooth temperature sparkline curves, and precision segmented capacity/VU bars.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode, WeatherHourEntry};
use aurora_design::{ThemeSnapshot, TypeRole};
use aurora_render::{IconKind, Painter, RectF, TextAlign, TextLayoutCache};

pub use crate::desktop::art_album::{album_dominant_color, draw_album_artwork};

/// Draws a smooth multi-segment round-capped circular arc from `start_deg` to `end_deg`
/// (standard math angles where `-90°` is 12 o'clock and positive goes clockwise).
#[allow(clippy::too_many_arguments)]
pub fn draw_open_arc(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    r: f32,
    start_deg: f32,
    end_deg: f32,
    thickness: f32,
    color: Color,
) {
    let sweep = end_deg - start_deg;
    if r <= 1.0 || thickness <= 0.2 || sweep.abs() < 0.5 || color.a <= 0.002 {
        return;
    }
    let steps = ((sweep.abs() / 6.0).ceil() as usize).clamp(4, 72);
    let mut prev = (
        cx + start_deg.to_radians().cos() * r,
        cy + start_deg.to_radians().sin() * r,
    );
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let a = (start_deg + sweep * t).to_radians();
        let next = (cx + a.cos() * r, cy + a.sin() * r);
        p.draw_line(prev.0, prev.1, next.0, next.1, color, thickness, false);
        prev = next;
    }
}

/// Draws an iStat-Menus-grade 240° segmented radial arc gauge with perimeter micro-ticks,
/// luminous active arc glow, center tabular percentage readout, and quiet bottom caption.
#[allow(clippy::too_many_arguments)]
pub fn draw_radial_gauge_istat(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    cx: f32,
    cy: f32,
    r: f32,
    frac: f32,
    fill_col: Color,
    value_str: &str,
    label_str: &str,
    theme: &ThemeSnapshot,
    dpi: f32,
) {
    let f = frac.clamp(0.0, 1.0);
    let start_deg = 148.0_f32;
    let total_sweep = 244.0_f32;
    let end_deg = start_deg + total_sweep;

    // Subtle outer tick ring (13 precision calibration ticks along the 244° sweep)
    let tick_r_in = r + 3.0;
    let tick_r_out = r + 5.6;
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let ang = (start_deg + total_sweep * t).to_radians();
        let active = t <= f + 0.01;
        let tc_col = if active {
            fill_col.with_alpha(0.75)
        } else {
            theme.text_muted.with_alpha(0.32)
        };
        let major = i % 3 == 0;
        let out_r = if major { tick_r_out + 1.2 } else { tick_r_out };
        p.draw_line(
            cx + ang.cos() * tick_r_in,
            cy + ang.sin() * tick_r_in,
            cx + ang.cos() * out_r,
            cy + ang.sin() * out_r,
            tc_col,
            if major { 1.3 } else { 0.9 },
            false,
        );
    }

    // Track arc + subtle glow + bright foreground arc
    let thick = (r * 0.19).clamp(4.2, 7.2);
    let track = if theme.color_mode == ColorMode::Light {
        theme.surface3.with_alpha(0.85)
    } else {
        theme.surface3.with_alpha(0.62)
    };
    draw_open_arc(p, cx, cy, r, start_deg, end_deg, thick, track);
    if f > 0.01 {
        let active_end = start_deg + total_sweep * f;
        if !theme.is_high_contrast {
            draw_open_arc(
                p,
                cx,
                cy,
                r,
                start_deg,
                active_end,
                thick + 4.0,
                fill_col.with_alpha(0.18),
            );
        }
        draw_open_arc(p, cx, cy, r, start_deg, active_end, thick, fill_col);
    }

    p.draw_text_role(
        value_str,
        RectF::new(cx - r, cy - 10.0, r * 2.0, 20.0),
        TypeRole::ChipNumeric,
        theme.text_primary,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
    p.draw_text_role(
        label_str,
        RectF::new(cx - r, cy + r * 0.44, r * 2.0, 14.0),
        TypeRole::MicroBadge,
        theme.text_secondary,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
}

/// Draws a razor-sharp flat-ended rotated watchmaker baton or tapered hand polygon.
#[allow(clippy::too_many_arguments)]
pub fn fill_rotated_bar(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    ang_rad: f32,
    r_start: f32,
    r_end: f32,
    half_w_start: f32,
    half_w_end: f32,
    color: Color,
) {
    let ca = ang_rad.cos();
    let sa = ang_rad.sin();
    let px = -sa;
    let py = ca;
    let pts = [
        (
            cx + ca * r_start + px * half_w_start,
            cy + sa * r_start + py * half_w_start,
        ),
        (
            cx + ca * r_end + px * half_w_end,
            cy + sa * r_end + py * half_w_end,
        ),
        (
            cx + ca * r_end - px * half_w_end,
            cy + sa * r_end - py * half_w_end,
        ),
        (
            cx + ca * r_start - px * half_w_start,
            cy + sa * r_start - py * half_w_start,
        ),
    ];
    p.draw_chamfered_shell(
        &pts,
        color,
        color,
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        0.0,
    );
}

/// Precision Swiss / Dieter Rams Braun AW10 analog clock dial (full 60-tick or miniature
/// Swiss-baton world clock dial with crisp dual-ring contrast bezels).
#[allow(clippy::too_many_arguments)]
pub fn draw_braun_analog_dial(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    r: f32,
    hour: u8,
    minute: u8,
    second: u8,
    is_light: bool,
    show_seconds: bool,
    mini: bool,
) {
    let face = if is_light {
        Color::from_hex("#FAF8F4")
    } else {
        Color::from_hex("#13161D")
    };
    let bezel = if is_light {
        Color::rgba(71, 85, 105, if mini { 0.52 } else { 0.44 })
    } else {
        Color::rgba(226, 232, 240, if mini { 0.30 } else { 0.22 })
    };
    let ink = if is_light {
        Color::from_hex("#111827")
    } else {
        Color::from_hex("#F8FAFC")
    };
    let sub_tick = if is_light {
        Color::rgba(71, 85, 105, 0.44)
    } else {
        Color::rgba(203, 213, 225, 0.36)
    };
    // Iconic Dieter Rams AW10 warm signal-yellow second hand on full dial, crimson-orange on mini
    let second_accent = if mini {
        Color::from_hex("#F97316")
    } else if is_light {
        Color::from_hex("#D97706")
    } else {
        Color::from_hex("#FACC15")
    };

    // Dual-ring watch case bezel + high-contrast recessed dial face
    p.fill_circle(cx, cy + 1.2, r + 1.3, Color::BLACK.with_alpha(0.20));
    p.fill_circle(cx, cy, r, face);
    p.stroke_circle(cx, cy, r, bezel, if mini { 1.35 } else { 1.75 }, false);
    p.stroke_circle(
        cx,
        cy,
        (r - 1.7).max(2.0),
        if is_light {
            Color::rgba(255, 255, 255, 0.90)
        } else {
            Color::rgba(255, 255, 255, 0.12)
        },
        0.85,
        false,
    );
    if mini {
        p.stroke_circle(
            cx,
            cy,
            (r - 3.0).max(2.0),
            if is_light {
                Color::rgba(15, 23, 42, 0.10)
            } else {
                Color::rgba(255, 255, 255, 0.08)
            },
            0.65,
            false,
        );
    }

    // 60 precision radial ticks (full AW10) or crisp Swiss baton indices (mini world clock)
    let tick_count = if mini { 12 } else { 60 };
    for i in 0..tick_count {
        let ang = (i as f32 / tick_count as f32) * PI * 2.0 - PI * 0.5;
        let is_quarter = i % (tick_count / 4) == 0;
        let is_hour = mini || i % 5 == 0;
        let outer = r - if mini { 2.4 } else { 3.5 };
        if mini && is_quarter {
            fill_rotated_bar(p, cx, cy, ang, outer - r * 0.27, outer, 1.05, 1.05, ink);
            continue;
        }
        let len = if is_quarter {
            r * 0.19
        } else if is_hour {
            r * if mini { 0.17 } else { 0.135 }
        } else {
            r * 0.068
        };
        let inner = outer - len;
        let w = if is_quarter {
            2.1
        } else if is_hour {
            if mini {
                1.15
            } else {
                1.45
            }
        } else {
            0.85
        };
        let col = if is_quarter {
            ink
        } else if is_hour {
            ink.with_alpha(0.84)
        } else {
            sub_tick
        };
        p.draw_line(
            cx + ang.cos() * inner,
            cy + ang.sin() * inner,
            cx + ang.cos() * outer,
            cy + ang.sin() * outer,
            col,
            w,
            false,
        );
    }

    // Precision hour, minute, and Braun AW10 signal-yellow second hands
    let hr_f = (f32::from(hour % 12) + f32::from(minute) / 60.0) / 12.0;
    let mn_f = (f32::from(minute) + f32::from(second) / 60.0) / 60.0;
    let sc_f = f32::from(second) / 60.0;

    let hr_a = hr_f * PI * 2.0 - PI * 0.5;
    let mn_a = mn_f * PI * 2.0 - PI * 0.5;
    let sc_a = sc_f * PI * 2.0 - PI * 0.5;

    if mini {
        fill_rotated_bar(p, cx, cy, hr_a, -r * 0.10, r * 0.50, 1.2, 0.85, ink);
        fill_rotated_bar(p, cx, cy, mn_a, -r * 0.12, r * 0.72, 0.9, 0.60, ink);
    } else {
        fill_rotated_bar(p, cx, cy, hr_a, -r * 0.11, r * 0.52, 1.8, 1.3, ink);
        fill_rotated_bar(p, cx, cy, mn_a, -r * 0.13, r * 0.75, 1.3, 0.85, ink);
    }
    if show_seconds {
        p.draw_line(
            cx - sc_a.cos() * r * 0.22,
            cy - sc_a.sin() * r * 0.22,
            cx + sc_a.cos() * r * 0.80,
            cy + sc_a.sin() * r * 0.80,
            second_accent,
            if mini { 0.9 } else { 1.45 },
            false,
        );
    }
    // Machined dual-ring center cap
    p.fill_circle(cx, cy, if mini { 2.3 } else { 3.5 }, second_accent);
    p.fill_circle(cx, cy, if mini { 0.95 } else { 1.4 }, face);
}

/// Paints a precision segmented horizontal capacity / quota / VU meter bar.
#[allow(clippy::too_many_arguments)]
pub fn draw_segmented_bar(
    p: &Painter<'_>,
    r: RectF,
    fill_0_1: f32,
    segments: usize,
    fill_col: Color,
    track_col: Color,
) {
    let n = segments.clamp(4, 24);
    let gap = 2.5_f32;
    let sw = ((r.w - gap * (n as f32 - 1.0)) / n as f32).max(2.0);
    let lit = (fill_0_1.clamp(0.0, 1.0) * n as f32).round() as usize;
    let rad = (r.h * 0.36).clamp(1.2, 3.0);
    for i in 0..n {
        let sx = r.x + i as f32 * (sw + gap);
        let seg_r = RectF::new(sx, r.y, sw, r.h);
        let col = if i < lit { fill_col } else { track_col };
        p.fill_rounded_rect(seg_r, rad, col);
    }
}

/// Draws a smooth 4-hour temperature sparkline curve with glowing nodes and tabular labels.
#[allow(clippy::too_many_arguments)]
pub fn draw_temp_sparkline_curve(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    r: RectF,
    hours: &[WeatherHourEntry],
    accent: Color,
    theme: &ThemeSnapshot,
    dpi: f32,
) {
    let count = hours.len().min(4);
    if count == 0 {
        return;
    }
    let temps: Vec<f32> = hours.iter().take(count).map(|h| h.temp_c as f32).collect();
    let min_t = temps.iter().copied().fold(f32::MAX, f32::min);
    let max_t = temps.iter().copied().fold(f32::MIN, f32::max);
    let span = (max_t - min_t).max(3.0);

    let col_w = r.w / count as f32;
    let chart_top = r.y + 18.0;
    let chart_h = (r.h - 38.0).clamp(16.0, 40.0);

    let mut nodes: Vec<(f32, f32)> = Vec::with_capacity(count);
    for (i, &t) in temps.iter().enumerate() {
        let nx = r.x + col_w * (i as f32 + 0.5);
        let norm = ((t - min_t) / span).clamp(0.0, 1.0);
        let ny = chart_top + chart_h - norm * (chart_h - 4.0) - 2.0;
        nodes.push((nx, ny));
    }

    // Smooth Catmull-Rom-like cosine-interpolated curve between hourly points
    if nodes.len() >= 2 {
        let mut prev = nodes[0];
        for seg in 0..(nodes.len() - 1) {
            let (x0, y0) = nodes[seg];
            let (x1, y1) = nodes[seg + 1];
            for s in 1..=8 {
                let u = s as f32 / 8.0;
                let mu = (1.0 - (u * PI).cos()) * 0.5;
                let px = x0 + (x1 - x0) * u;
                let py = y0 + (y1 - y0) * mu;
                p.draw_line(prev.0, prev.1, px, py, accent.with_alpha(0.32), 4.0, false);
                p.draw_line(prev.0, prev.1, px, py, accent, 2.0, false);
                prev = (px, py);
            }
        }
    }

    for (i, h) in hours.iter().take(count).enumerate() {
        let (nx, ny) = nodes[i];
        let cx_left = r.x + i as f32 * col_w;
        p.draw_text_role(
            &format!("{}°", h.temp_c),
            RectF::new(cx_left, r.y, col_w, 16.0),
            TypeRole::ChipNumeric,
            theme.text_primary,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
        p.fill_circle(nx, ny, 4.6, accent.with_alpha(0.28));
        p.fill_circle(nx, ny, 2.8, accent);
        p.fill_circle(nx, ny, 1.2, theme.accent_ink);
        p.draw_text_role(
            &h.hour,
            RectF::new(cx_left, r.bottom() - 16.0, col_w, 15.0),
            TypeRole::ControlNumeric,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
    }
}

/// Maps device category strings to crisp Direct2D vector icons for Battery rings.
pub fn device_category_icon(category: &str) -> IconKind {
    match category.trim().to_ascii_lowercase().as_str() {
        "pc" | "laptop" | "desktop" => IconKind::Monitor,
        "headset" | "headphones" | "audio" => IconKind::Headphones,
        "mouse" => IconKind::Mouse,
        "keyboard" => IconKind::Keyboard,
        _ => IconKind::Bluetooth,
    }
}
