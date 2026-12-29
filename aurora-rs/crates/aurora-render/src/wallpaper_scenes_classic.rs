use std::f32::consts::PI;

use aurora_core::Color;

use crate::wallpaper_scenes::{hex, hexa, SceneCtx};
use crate::RectF;

const HILL_A: &[f32] = &[-0.02, 0.66, 0.32, 0.56, 0.68, 0.70, 1.02, 0.60];
const HILL_B: &[f32] = &[-0.02, 0.78, 0.34, 0.84, 0.66, 0.70, 1.02, 0.78];

pub(crate) fn draw_tahoe_crystal(c: &SceneCtx<'_, '_>, accent: Color) {
    c.sky3(["#070E21", "#102140", "#081226"], 0.48);
    c.stars(0x7A40_E001, 26, 0.50, hexa("#E0F2FE", 0.72), 7);
    c.glow(0.30, 0.28, 0.44, 0.36, accent.with_alpha(0.28));
    c.glow(0.76, 0.42, 0.36, 0.30, hexa("#818CF8", 0.24));
    const ARC: &[f32] = &[-0.02, 0.36, 0.32, 0.16, 0.66, 0.44, 1.02, 0.22];
    const MTN: &[f32] = &[
        -0.02, 0.68, 0.18, 0.56, 0.38, 0.67, 0.60, 0.53, 0.82, 0.64, 1.02, 0.58,
    ];
    c.cubic_stroke(ARC, accent.with_alpha(0.26), 0.052);
    c.ridge(MTN, 0.53, hex("#112342"), hex("#060D1C"));
    c.cubic_area(HILL_B, hex("#0A1730"), hex("#050B18"));
}

pub(crate) fn draw_oled_carbon(c: &SceneCtx<'_, '_>, accent: Color) {
    c.p.fill_rect(c.r, Color::BLACK);
    c.glow(0.64, 0.36, 0.42, 0.44, accent.with_alpha(0.14));
    const P1: &[f32] = &[0.0, 1.0, 0.42, 0.58, 1.0, 0.82, 1.0, 1.0];
    const P2: &[f32] = &[0.0, 0.76, 0.62, 0.40, 1.0, 0.60, 1.0, 1.0, 0.0, 1.0];
    c.poly(P1, hex("#0A0A0E"));
    c.poly(P2, hex("#060608"));
    let w24 = Color::WHITE.with_alpha(0.24);
    c.line((0.12, 0.68), (0.62, 0.40), accent.with_alpha(0.65), 0.008);
    c.line((0.62, 0.40), (0.94, 0.57), w24, 0.005);
}

pub(crate) fn draw_emerald_canopy(c: &SceneCtx<'_, '_>, accent: Color) {
    c.sky3(["#040E0C", "#0B241E", "#051310"], 0.55);
    c.glow(0.62, 0.34, 0.38, 0.38, accent.with_alpha(0.26));
    c.stars(0x33E9_1A02, 22, 0.54, hexa("#A7F3D0", 0.74), 5);
    c.cubic_area(HILL_A, hex("#0F3128"), hex("#071B16"));
    c.cubic_area(HILL_B, hex("#08201A"), hex("#030D0A"));
}

pub(crate) fn draw_velvet_twilight(c: &SceneCtx<'_, '_>, accent: Color) {
    let sky = ["#110715", "#2C1030", "#4B1836", "#18081B"];
    c.sky4(sky, [0.45, 0.78, 1.0]);
    c.glow(0.52, 0.54, 0.45, 0.34, accent.with_alpha(0.32));
    c.stars(0xBE1E_7711, 20, 0.44, hexa("#FFE4E6", 0.64), 6);
    c.cubic_area(HILL_A, hex("#2A102D"), hex("#130616"));
    c.cubic_area(HILL_B, hex("#17081B"), hex("#0A030D"));
}

pub(crate) fn draw_cyber_grid(c: &SceneCtx<'_, '_>, accent: Color) {
    let hy = c.r.y + c.r.h * 0.60;
    c.sky3(["#040710", "#0C1832", "#040814"], 0.58);
    c.glow(0.50, 0.60, 0.42, 0.24, accent.with_alpha(0.28));
    let (vx, w, a50) = (
        c.r.x + c.r.w * 0.50,
        (c.r.h * 0.005).max(0.8),
        accent.with_alpha(0.50),
    );
    c.p.stroke_arc(vx, hy, c.r.h * 0.26, PI, PI * 2.0, a50, w * 1.5);
    c.p.stroke_arc(vx, hy, c.r.h * 0.18, PI, PI * 2.0, hexa("#F43F5E", 0.40), w);
    c.p.push_clip(RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy));
    for k in -6..=6 {
        let bx = vx + k as f32 * c.r.w * 0.17;
        c.ln((vx, hy), (bx, c.r.bottom()), accent.with_alpha(0.45), w);
    }
    for i in 1..=7 {
        let y = hy + (c.r.bottom() - hy) * (i as f32 / 7.0).powf(2.0);
        c.ln((c.r.x, y), (c.r.right(), y), accent.with_alpha(0.42), w);
    }
    c.p.pop_clip();
    let (hl, hr) = ((c.r.x, hy), (c.r.right(), hy));
    c.ln(hl, hr, accent.with_alpha(0.85), w * 1.3);
}

pub(crate) fn draw_porcelain_horizon(c: &SceneCtx<'_, '_>, accent: Color, is_light: bool) {
    let (sky, h1, h2) = if is_light {
        (
            ["#D8E5F4", "#ECE9E2", "#F4F0E8"],
            hex("#C9D6E5"),
            hex("#B5C5D8"),
        )
    } else {
        (
            ["#121A2A", "#1D2A3F", "#0E1522"],
            hex("#1B2940"),
            hex("#121C2E"),
        )
    };
    c.sky3(sky, 0.55);
    c.glow(0.68, 0.34, 0.34, 0.34, accent.with_alpha(0.24));
    let (sx, sy) = c.pt(0.68, 0.34);
    c.p.fill_circle(sx, sy, c.r.h * 0.105, hexa("#FFFDF8", 0.88));
    c.cubic_area(HILL_A, h1, h2);
    c.cubic_area(HILL_B, h2, h2.lerp(accent, 0.14));
}

pub(crate) fn draw_kyoto_silk(c: &SceneCtx<'_, '_>, accent: Color) {
    c.sky3(["#F2ECE2", "#E8D9C5", "#F7F2EA"], 0.58);
    let (sx, sy) = c.pt(0.66, 0.36);
    c.glow_abs(sx, sy, c.r.h * 0.34, c.r.h * 0.34, accent.with_alpha(0.20));
    c.p.fill_circle(sx, sy, c.r.h * 0.135, hexa("#C85A32", 0.86));
    c.cubic_area(HILL_A, hex("#C9B7A2"), hex("#B39C84"));
    c.cubic_area(HILL_B, hex("#8D7661"), hex("#695544"));
}

pub(crate) fn draw_hardware_atelier(c: &SceneCtx<'_, '_>, accent: Color) {
    c.sky3(["#0B0C0E", "#16181C", "#090A0C"], 0.50);
    let (cx, cy) = c.pt(0.58, 0.48);
    let (rad, sw) = (c.r.h * 0.30, (c.r.h * 0.006).max(0.8));
    c.glow_abs(cx, cy, rad * 1.9, rad * 1.9, accent.with_alpha(0.16));
    for &(sc, al) in &[(1.0, 0.16), (0.72, 0.10), (0.42, 0.20)] {
        let col = Color::WHITE.with_alpha(al);
        c.p.stroke_circle(cx, cy, rad * sc, col, sw, false);
    }
    let (a, b) = ((cx, cy - rad * 0.42), (cx, cy - rad * 1.04));
    c.ln(a, b, accent.with_alpha(0.92), sw * 2.2);
    c.p.fill_circle(cx, cy, rad * 0.09, accent);
}
