//! Horological Masterpiece Desktop Clock style 7: `chronograph` (*Mekanik Kronograf*) —
//! luxury watchmaker tachymeter bezel with 60 fine ticks, luminous faceted Dauphine hands,
//! **3 functional recessed sub-dials** (60s seconds, weekday, 24h GMT), and day-number date aperture.

use std::f32::consts::PI;

use aurora_core::{Color, ColorMode};
use aurora_design::TypeRole;
use aurora_render::{FontFamily, Painter, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::art_primitives::{draw_open_arc, fill_rotated_bar};
use crate::traits::DesktopRenderContext;

/// Draws a two-facet watchmaker Dauphine hand with a Super-LumiNova luminous center spine.
#[allow(clippy::too_many_arguments)]
fn draw_dauphine_hand(
    p: &Painter<'_>,
    cx: f32,
    cy: f32,
    ang_rad: f32,
    len: f32,
    tail: f32,
    half_base: f32,
    light_facet: Color,
    dark_facet: Color,
    lume_col: Color,
) {
    let (ca, sa) = (ang_rad.cos(), ang_rad.sin());
    let (px, py) = (-sa, ca);
    let tip = (cx + ca * len, cy + sa * len);
    let back = (cx - ca * tail, cy - sa * tail);
    let mid_l = (
        cx + ca * (len * 0.12) + px * half_base,
        cy + sa * (len * 0.12) + py * half_base,
    );
    let mid_r = (
        cx + ca * (len * 0.12) - px * half_base,
        cy + sa * (len * 0.12) - py * half_base,
    );

    p.draw_chamfered_shell(
        &[back, mid_l, tip],
        light_facet,
        light_facet,
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        0.0,
    );
    p.draw_chamfered_shell(
        &[back, tip, mid_r],
        dark_facet,
        dark_facet,
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        0.0,
    );
    p.draw_line(
        cx + ca * (len * 0.16),
        cy + sa * (len * 0.16),
        cx + ca * (len * 0.72),
        cy + sa * (len * 0.72),
        lume_col,
        (half_base * 0.42).clamp(0.7, 1.3),
        false,
    );
}

fn weekday_index_0_6(d: &WidgetDataSnapshot) -> u8 {
    let w = d.weekday_tr.trim().to_ascii_lowercase();
    if w.starts_with("pazartesi") || d.weekday_en.eq_ignore_ascii_case("monday") {
        0
    } else if w.starts_with("sal") || d.weekday_en.eq_ignore_ascii_case("tuesday") {
        1
    } else if w.contains("arş")
        || w.contains("ars")
        || d.weekday_en.eq_ignore_ascii_case("wednesday")
    {
        2
    } else if w.starts_with("per") || d.weekday_en.eq_ignore_ascii_case("thursday") {
        3
    } else if (w.starts_with("cum") && !w.contains("tesi"))
        || d.weekday_en.eq_ignore_ascii_case("friday")
    {
        4
    } else if w.contains("tesi") || d.weekday_en.eq_ignore_ascii_case("saturday") {
        5
    } else {
        6
    }
}

/// Style 7: `chronograph` (*Mekanik Kronograf*).
pub(crate) fn paint_mechanical_chronograph_clock(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    d: &WidgetDataSnapshot,
    inner: RectF,
    accent: Color,
) {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let case_r = (inner.h * 0.48).clamp(44.0, 68.0);
    let (cx, cy) = (inner.x + case_r + 4.0, inner.center_y());
    let bezel_in = case_r * 0.85;

    let (steel, gold, dial_face, dial_ink, sub_bg) = if is_light {
        (
            Color::from_hex("#94A3B8"),
            Color::from_hex("#B45309"),
            Color::from_hex("#F6F3EC"),
            Color::from_hex("#0F172A"),
            Color::from_hex("#E9E4D8"),
        )
    } else {
        (
            Color::from_hex("#CBD5E1"),
            Color::from_hex("#F5C451"),
            Color::from_hex("#0D1321"),
            Color::from_hex("#F1F5F9"),
            Color::from_hex("#161E31"),
        )
    };

    // Chronograph pushers (2 & 4 o'clock) + fluted winding crown (3 o'clock)
    for &(deg, w, h) in &[(-30.0_f32, 4.5, 2.3), (30.0, 4.5, 2.3), (0.0, 5.2, 3.0)] {
        fill_rotated_bar(
            p,
            cx,
            cy,
            deg.to_radians(),
            case_r - 1.0,
            case_r + w,
            h,
            h * 0.9,
            steel,
        );
    }

    p.fill_circle(cx, cy + 1.6, case_r + 1.8, Color::BLACK.with_alpha(0.28));
    p.fill_circle(cx, cy, case_r + 1.2, steel);
    p.fill_circle(cx, cy, case_r - 0.8, Color::from_hex("#161B26"));

    // 60 fine tachymeter bezel ticks
    for i in 0..60 {
        let ang = (i as f32 / 60.0) * PI * 2.0 - PI * 0.5;
        let major = i % 5 == 0;
        let r0 = bezel_in + 1.2;
        let r1 = case_r - if major { 2.0 } else { 3.4 };
        let col = if i % 15 == 0 {
            gold
        } else if major {
            Color::rgba(241, 245, 249, 0.82)
        } else {
            Color::rgba(148, 163, 184, 0.44)
        };
        p.draw_line(
            cx + ang.cos() * r0,
            cy + ang.sin() * r0,
            cx + ang.cos() * r1,
            cy + ang.sin() * r1,
            col,
            if major { 1.1 } else { 0.65 },
            false,
        );
    }

    p.fill_circle(cx, cy, bezel_in, dial_face);
    p.stroke_circle(cx, cy, bezel_in, steel.with_alpha(0.65), 1.0, false);
    if !ctx.theme.is_high_contrast {
        p.fill_radial_glow(
            cx - bezel_in * 0.18,
            cy - bezel_in * 0.22,
            bezel_in * 0.88,
            bezel_in * 0.88,
            if is_light {
                Color::rgba(255, 255, 255, 0.45)
            } else {
                Color::from_hex("#38BDF8").with_alpha(0.14)
            },
        );
    }

    // 12 applied metallic baton indices + Super-LumiNova dots
    for i in 0..12 {
        let ang = (i as f32 / 12.0) * PI * 2.0 - PI * 0.5;
        let out_r = bezel_in - 2.6;
        let len = bezel_in * if i % 3 == 0 { 0.16 } else { 0.12 };
        let hw = if i % 3 == 0 { 1.35 } else { 0.95 };
        fill_rotated_bar(
            p,
            cx,
            cy,
            ang,
            out_r - len,
            out_r,
            hw,
            hw * 0.86,
            if i == 0 { gold } else { dial_ink },
        );
        p.fill_circle(
            cx + ang.cos() * (bezel_in - 1.5),
            cy + ang.sin() * (bezel_in - 1.5),
            0.8,
            Color::from_hex("#6EE7B7"),
        );
    }

    // 3 functional recessed sub-dials: 6:00 seconds, 9:00 weekday, 3:00 24h GMT
    let sub_r = (bezel_in * 0.235).clamp(8.5, 13.5);
    let sub_off = bezel_in * 0.45;
    let sub_dials = [
        (
            cx,
            cy + sub_off,
            f32::from(d.second) / 60.0,
            12usize,
            Color::from_hex("#EF4444"),
            false,
        ),
        (
            cx - sub_off,
            cy,
            f32::from(weekday_index_0_6(d)) / 7.0,
            7usize,
            gold,
            false,
        ),
        (
            cx + sub_off,
            cy,
            (f32::from(d.hour) + f32::from(d.minute) / 60.0) / 24.0,
            8usize,
            accent,
            true,
        ),
    ];
    for (sx, sy, frac, ticks, hand_col, is_24h) in sub_dials {
        p.fill_circle(sx, sy, sub_r, sub_bg);
        p.stroke_circle(sx, sy, sub_r, steel.with_alpha(0.55), 0.8, false);
        p.stroke_circle(sx, sy, sub_r * 0.72, dial_ink.with_alpha(0.10), 0.6, false);
        if is_24h {
            draw_open_arc(
                p,
                sx,
                sy,
                sub_r * 0.56,
                -180.0,
                0.0,
                2.0,
                Color::from_hex("#F59E0B").with_alpha(0.45),
            );
            draw_open_arc(
                p,
                sx,
                sy,
                sub_r * 0.56,
                0.0,
                180.0,
                2.0,
                Color::from_hex("#6366F1").with_alpha(0.45),
            );
        }
        for t in 0..ticks {
            let a = (t as f32 / ticks as f32) * PI * 2.0 - PI * 0.5;
            p.draw_line(
                sx + a.cos() * (sub_r - 2.6),
                sy + a.sin() * (sub_r - 2.6),
                sx + a.cos() * (sub_r - 0.8),
                sy + a.sin() * (sub_r - 0.8),
                dial_ink.with_alpha(0.60),
                0.7,
                false,
            );
        }
        let ha = frac * PI * 2.0 - PI * 0.5;
        p.draw_line(
            sx - ha.cos() * (sub_r * 0.22),
            sy - ha.sin() * (sub_r * 0.22),
            sx + ha.cos() * (sub_r * 0.76),
            sy + ha.sin() * (sub_r * 0.76),
            hand_col,
            1.15,
            false,
        );
        p.fill_circle(sx, sy, 1.4, hand_col);
    }

    // Recessed day-number date aperture nestled cleanly at 4:30 between sub-dials and batons
    let date_r = RectF::new(
        cx + bezel_in * 0.44 - 6.8,
        cy + bezel_in * 0.44 - 5.0,
        13.6,
        10.0,
    );
    p.fill_rounded_rect(
        date_r,
        2.0,
        if is_light {
            Color::from_hex("#111827")
        } else {
            Color::from_hex("#F8FAFC")
        },
    );
    p.stroke_rounded_rect(date_r, 2.0, gold.with_alpha(0.75), 0.75, false);
    p.draw_text(
        &format!("{:02}", d.agenda_day.clamp(1, 31)),
        date_r,
        7.0,
        700,
        if is_light {
            Color::from_hex("#F8FAFC")
        } else {
            Color::from_hex("#0F172A")
        },
        FontFamily::Mono,
        TextAlign::Center,
        true,
        false,
    );

    // Luminous faceted Dauphine hands + central sweep hand
    let hr_a = ((f32::from(d.hour % 12) + f32::from(d.minute) / 60.0) / 12.0) * PI * 2.0 - PI * 0.5;
    let mn_a = ((f32::from(d.minute) + f32::from(d.second) / 60.0) / 60.0) * PI * 2.0 - PI * 0.5;
    let sc_a = (f32::from(d.second) / 60.0) * PI * 2.0 - PI * 0.5;
    let (hi_f, lo_f) = if is_light {
        (Color::from_hex("#334155"), Color::from_hex("#0F172A"))
    } else {
        (Color::from_hex("#F8FAFC"), Color::from_hex("#94A3B8"))
    };
    let lume = Color::from_hex("#6EE7B7");
    draw_dauphine_hand(
        p,
        cx,
        cy,
        hr_a,
        bezel_in * 0.54,
        bezel_in * 0.14,
        (bezel_in * 0.068).clamp(2.2, 3.6),
        hi_f,
        lo_f,
        lume,
    );
    draw_dauphine_hand(
        p,
        cx,
        cy,
        mn_a,
        bezel_in * 0.78,
        bezel_in * 0.16,
        (bezel_in * 0.056).clamp(1.8, 3.0),
        hi_f,
        lo_f,
        lume,
    );
    p.draw_line(
        cx - sc_a.cos() * (bezel_in * 0.24),
        cy - sc_a.sin() * (bezel_in * 0.24),
        cx + sc_a.cos() * (bezel_in * 0.84),
        cy + sc_a.sin() * (bezel_in * 0.84),
        gold,
        1.1,
        false,
    );
    p.fill_circle(cx, cy, 3.2, steel);
    p.fill_circle(cx, cy, 1.5, gold);

    // Right horology specification column + 3 sub-dial telemetry chips
    let tx = cx + case_r + 16.0;
    let tw = (inner.right() - tx).max(74.0);
    p.draw_text_role(
        "CHRONOMÈTRE · 28.800",
        RectF::new(tx, inner.y + 6.0, tw, 14.0),
        TypeRole::MicroBadge,
        gold,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    p.draw_text_role(
        &format!("{:02}:{:02}:{:02}", d.hour, d.minute, d.second),
        RectF::new(tx, inner.y + 24.0, tw, 34.0),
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
        RectF::new(tx, inner.y + 60.0, tw, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );

    let gap = 4.0;
    let cw = ((tw - gap * 2.0) / 3.0).max(24.0);
    let cy_bot = inner.bottom() - 26.0;
    const WD_TR_SHORT: [&str; 7] = ["PZT", "SAL", "ÇAR", "PER", "CUM", "CMT", "PAZ"];
    const WD_EN_SHORT: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
    let wd_idx = usize::from(weekday_index_0_6(d)) % 7;
    let wd_short = if ctx.locale_tr {
        WD_TR_SHORT[wd_idx]
    } else {
        WD_EN_SHORT[wd_idx]
    }
    .to_string();
    for (idx, (lbl, col)) in [
        (format!("{:02}s", d.second), Color::from_hex("#EF4444")),
        (wd_short, gold),
        (format!("{:02}h", d.hour), accent),
    ]
    .iter()
    .enumerate()
    {
        let cr = RectF::new(tx + idx as f32 * (cw + gap), cy_bot, cw, 22.0);
        p.fill_rounded_rect(cr, 7.0, ctx.theme.control_rest);
        p.stroke_rounded_rect(cr, 7.0, col.with_alpha(0.45), 0.85, false);
        p.draw_text_role(
            lbl,
            cr,
            TypeRole::MicroBadge,
            ctx.theme.text_primary,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
}
