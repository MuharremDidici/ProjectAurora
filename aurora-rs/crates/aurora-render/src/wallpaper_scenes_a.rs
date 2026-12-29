use aurora_core::Color;

use crate::wallpaper_scenes::{eval_cubic, hex, hexa, stops, SceneCtx};
use crate::RectF;

/// **Boğaz Şafağı (`BosphorusDusk`)**: Deep Bosphorus twilight cobalt sky warming to amber
/// dawn over the strait, minimalist twin suspension bridge silhouette with catenary curves and
/// vertical suspender cables, subtle waterfront twilight lights, and shimmering amber reflections.
pub(crate) fn draw_bosphorus_dusk(c: &SceneCtx<'_, '_>) {
    let hy = c.r.y + c.r.h * 0.63;
    let sky_r = RectF::new(c.r.x, c.r.y, c.r.w, c.r.h * 0.645);
    let sky_st = stops(
        ["#050C1B", "#0E2144", "#243F6E", "#C25E12"],
        [0.0, 0.40, 0.76, 1.0],
    );
    c.grad_rect(sky_r, true, &sky_st);
    c.stars(0xB05F_0805, 22, 0.34, hexa("#BAE6FD", 0.68), 6);

    c.ell_grad(
        0.56,
        0.61,
        0.54,
        0.32,
        &[
            (0.0, hexa("#FEF3C7", 0.62)),
            (0.32, hexa("#F59E0B", 0.40)),
            (0.68, hexa("#B45309", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.22,
        0.20,
        0.44,
        0.28,
        &[(0.0, hexa("#38BDF8", 0.15)), (1.0, Color::TRANSPARENT)],
    );

    const SHORE_L: &[f32] = &[
        -0.02, 0.64, -0.02, 0.56, 0.08, 0.545, 0.19, 0.575, 0.31, 0.612, 0.40, 0.64,
    ];
    const SHORE_R: &[f32] = &[
        0.66, 0.64, 0.75, 0.605, 0.85, 0.565, 0.94, 0.545, 1.02, 0.555, 1.02, 0.64,
    ];
    c.poly(SHORE_L, hex("#091428"));
    c.poly(SHORE_R, hex("#091428"));

    // Tiny warm waterfront city lights along the European and Anatolian shores
    let dot_r = (c.r.h * 0.0042).max(0.75);
    for &(lx, ly) in &[
        (0.05_f32, 0.618),
        (0.11, 0.614),
        (0.16, 0.618),
        (0.22, 0.621),
        (0.79, 0.619),
        (0.85, 0.614),
        (0.91, 0.616),
        (0.96, 0.612),
    ] {
        let (px, py) = c.pt(lx, ly);
        c.p.fill_circle(px, py, dot_r, hexa("#FDE68A", 0.62));
    }

    let left_span = [(0.0, 0.525), (0.11, 0.502), (0.21, 0.415), (0.30, 0.270)];
    let mid_span = [(0.30, 0.270), (0.41, 0.565), (0.59, 0.565), (0.70, 0.270)];
    let right_span = [(0.70, 0.270), (0.79, 0.415), (0.89, 0.502), (1.0, 0.525)];

    let deck_y = 0.528;
    let susp_col = hexa("#13233E", 0.84);
    let susp_hi = hexa("#FBBF24", 0.28);
    for &(span, steps) in &[(&left_span, 8usize), (&mid_span, 15), (&right_span, 8)] {
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            let pt = eval_cubic(span, t);
            c.line(pt, (pt.0, deck_y), susp_col, 0.0028);
            c.line(
                (pt.0 + 0.001, pt.1),
                (pt.0 + 0.001, deck_y),
                susp_hi,
                0.0014,
            );
        }
    }

    const CATENARY: &[f32] = &[
        0.0, 0.525, 0.11, 0.502, 0.21, 0.415, 0.30, 0.270, 0.41, 0.565, 0.59, 0.565, 0.70, 0.270,
        0.79, 0.415, 0.89, 0.502, 1.0, 0.525,
    ];
    c.cubic_stroke(CATENARY, hex("#081122"), 0.0085);
    c.cubic_stroke_grad(
        CATENARY,
        (0.0, 0.42),
        (1.0, 0.42),
        &[
            (0.0, hexa("#38BDF8", 0.24)),
            (0.55, hexa("#FDE68A", 0.78)),
            (1.0, hexa("#F59E0B", 0.44)),
        ],
        0.0034,
    );

    c.line((0.0, deck_y), (1.0, deck_y), hex("#070F1F"), 0.014);
    c.line_grad(
        (0.0, deck_y - 0.004),
        (1.0, deck_y - 0.004),
        &[
            (0.0, hexa("#F59E0B", 0.22)),
            (0.50, hexa("#FDE68A", 0.90)),
            (1.0, hexa("#F59E0B", 0.30)),
        ],
        0.0038,
    );

    for &tx in &[0.30_f32, 0.70] {
        let (leg_off, top_off) = (0.012, 0.007);
        for side in [-1.0_f32, 1.0] {
            let (to, lo) = (side * top_off, side * leg_off);
            let leg = [
                tx + to - 0.004,
                0.265,
                tx + to + 0.004,
                0.265,
                tx + lo + 0.005,
                0.638,
                tx + lo - 0.005,
                0.638,
            ];
            c.poly(&leg, hex("#071020"));
        }
        for &by in &[0.295_f32, 0.388, 0.478] {
            c.line(
                (tx - leg_off, by),
                (tx + leg_off, by),
                hex("#071020"),
                0.009,
            );
            c.line(
                (tx - top_off, by - 0.002),
                (tx + top_off, by - 0.002),
                hexa("#FBBF24", 0.40),
                0.0022,
            );
        }
        let rim_x = if tx < 0.5 {
            tx + top_off + 0.004
        } else {
            tx - top_off - 0.004
        };
        c.line(
            (rim_x, 0.270),
            (rim_x, 0.625),
            hexa("#FCD34D", 0.36),
            0.0022,
        );
        let (bx, by) = c.pt(tx, 0.258);
        c.glow_abs(bx, by, c.r.h * 0.026, c.r.h * 0.026, hexa("#F59E0B", 0.52));
        c.p.fill_circle(bx, by, (c.r.h * 0.005).max(0.9), hex("#FEF3C7"));
    }

    let water_r = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    let wst = stops(["#0D2242", "#08162E", "#040B18"], [0.0, 0.42, 1.0]);
    c.grad_rect(water_r, true, &wst);
    c.line_grad(
        (0.0, 0.63),
        (1.0, 0.63),
        &[
            (0.0, hexa("#38BDF8", 0.26)),
            (0.56, hexa("#FDE68A", 0.88)),
            (1.0, hexa("#F59E0B", 0.32)),
        ],
        0.0045,
    );
    for &tx in &[0.30_f32, 0.70] {
        let (rx, ry) = c.pt(tx - 0.015, 0.632);
        let rr = RectF::new(rx, ry, c.r.w * 0.030, c.r.h * 0.24);
        c.grad_rect(
            rr,
            true,
            &[(0.0, hexa("#040914", 0.68)), (1.0, Color::TRANSPARENT)],
        );
    }
    c.ell_grad(
        0.56,
        0.72,
        0.36,
        0.17,
        &[
            (0.0, hexa("#F59E0B", 0.30)),
            (0.55, hexa("#D97706", 0.13)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    let bh = (c.r.h * 0.0072).max(0.95);
    for i in 0..13 {
        let t = i as f32 / 12.0;
        let fy = 0.646 + t * 0.25;
        let (cx, y) = c.pt(0.56 + (i as f32 * 1.9).sin() * 0.028, fy);
        let w = c.r.w * (0.14 + t * 0.16) * (0.72 + 0.28 * (i as f32 * 2.7).cos().abs());
        let col = hex("#FEF3C7").lerp(hex("#F59E0B"), t * 0.82);
        let a = (0.76 - t * 0.48).max(0.14);
        c.rrect(cx - w * 0.5, y, w, bh, bh * 0.5, col.with_alpha(a));
        if i % 2 == 1 {
            let (lx, _) = c.pt(0.22 + (i as f32 * 1.3).sin() * 0.06, fy);
            c.rrect(
                lx,
                y,
                w * 0.34,
                bh * 0.75,
                bh * 0.4,
                hexa("#38BDF8", a * 0.36),
            );
        }
    }
}

/// **Obsidyen İpek (`ObsidianSilk`)**: Ultra-modern Apple Pro / Linear monochrome anthracite
/// canvas crossed by 4 sweeping, overlapping translucent brushed-titanium & liquid-silver ribbon
/// curves with crisp specular rim catchlights.
pub(crate) fn draw_obsidian_silk(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#050609", "#0B0D14", "#12151F", "#07080C"],
        [0.34, 0.70, 1.0],
    );
    c.ell_grad(
        0.26,
        0.24,
        0.48,
        0.42,
        &[(0.0, hexa("#CBD5E1", 0.09)), (1.0, Color::TRANSPARENT)],
    );
    c.ell_grad(
        0.78,
        0.72,
        0.50,
        0.40,
        &[(0.0, hexa("#64748B", 0.10)), (1.0, Color::TRANSPARENT)],
    );

    const R1_T: &[f32] = &[-0.06, 0.68, 0.24, 0.32, 0.62, 0.54, 1.06, 0.16];
    const R1_B: &[f32] = &[1.06, 0.44, 0.64, 0.78, 0.28, 0.58, -0.06, 0.96];
    c.ribbon_grad(
        R1_T,
        R1_B,
        (0.08, 0.72),
        (0.94, 0.22),
        &[
            (0.0, hexa("#0D1017", 0.66)),
            (0.45, hexa("#252C3B", 0.56)),
            (0.78, hexa("#475569", 0.36)),
            (1.0, hexa("#0B0D14", 0.52)),
        ],
    );

    const R2_T: &[f32] = &[-0.06, 0.86, 0.28, 0.62, 0.60, 0.22, 1.06, 0.30];
    const R2_B: &[f32] = &[1.06, 0.52, 0.64, 0.46, 0.32, 0.84, -0.06, 1.06];
    c.ribbon_grad(
        R2_T,
        R2_B,
        (0.04, 0.82),
        (0.96, 0.34),
        &[
            (0.0, hexa("#10141D", 0.64)),
            (0.38, hexa("#475569", 0.46)),
            (0.68, hexa("#94A3B8", 0.42)),
            (1.0, hexa("#1E2433", 0.44)),
        ],
    );
    c.cubic_stroke_grad(
        R2_T,
        (0.0, 0.82),
        (1.0, 0.28),
        &[
            (0.0, hexa("#64748B", 0.06)),
            (0.48, hexa("#E2E8F0", 0.74)),
            (0.78, hexa("#CBD5E1", 0.40)),
            (1.0, hexa("#475569", 0.05)),
        ],
        0.0052,
    );

    // Hero sculpted liquid-silver silk fold (4-stop metallic sheen)
    const R3_T: &[f32] = &[-0.05, 0.54, 0.26, 0.14, 0.58, 0.62, 1.05, 0.18];
    const R3_B: &[f32] = &[1.05, 0.31, 0.60, 0.76, 0.28, 0.30, -0.05, 0.70];
    c.ribbon_grad(
        R3_T,
        R3_B,
        (0.0, 0.54),
        (1.0, 0.20),
        &[
            (0.0, hexa("#181C26", 0.54)),
            (0.38, hexa("#64748B", 0.52)),
            (0.58, hexa("#E2E8F0", 0.48)),
            (1.0, hexa("#141923", 0.48)),
        ],
    );
    c.cubic_stroke_grad(
        R3_T,
        (0.0, 0.52),
        (1.0, 0.18),
        &[
            (0.0, hexa("#94A3B8", 0.10)),
            (0.38, hexa("#FFFFFF", 0.94)),
            (0.68, hexa("#CBD5E1", 0.56)),
            (1.0, hexa("#64748B", 0.08)),
        ],
        0.0064,
    );
    c.cubic_stroke_grad(
        R3_B,
        (1.0, 0.30),
        (0.0, 0.68),
        &[
            (0.0, hexa("#64748B", 0.06)),
            (0.50, hexa("#CBD5E1", 0.44)),
            (1.0, hexa("#334155", 0.05)),
        ],
        0.0034,
    );

    const R4_T: &[f32] = &[0.14, -0.04, 0.42, 0.22, 0.72, 0.04, 1.06, 0.12];
    const R4_B: &[f32] = &[1.06, 0.19, 0.74, 0.13, 0.44, 0.31, 0.12, 0.04];
    c.ribbon_grad(
        R4_T,
        R4_B,
        (0.16, 0.0),
        (1.02, 0.16),
        &[
            (0.0, hexa("#334155", 0.14)),
            (0.52, hexa("#CBD5E1", 0.34)),
            (1.0, hexa("#1E293B", 0.14)),
        ],
    );
    c.cubic_stroke_grad(
        R4_B,
        (1.04, 0.18),
        (0.14, 0.04),
        &[
            (0.0, hexa("#94A3B8", 0.06)),
            (0.48, hexa("#F1F5F9", 0.60)),
            (1.0, hexa("#475569", 0.06)),
        ],
        0.0036,
    );
}
