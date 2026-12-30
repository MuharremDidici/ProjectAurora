use aurora_core::Color;

use crate::wallpaper_scenes::{eval_cubic, hex, hexa, stops, SceneCtx};
use crate::RectF;

/// **Boğaz Şafağı (`BosphorusDusk`)**: Atmospheric Istanbul twilight over the Bosphorus —
/// cobalt-to-rose-amber dusk scatter, crisp twinkling starfield, multi-layered Ottoman shoreline
/// domes and slender minarets, glowing suspension bridge tower beacons & illuminated cables,
/// and fine multi-band shimmering golden water reflections.
pub(crate) fn draw_bosphorus_dusk(c: &SceneCtx<'_, '_>) {
    let hy = c.r.y + c.r.h * 0.635;
    let sky_r = RectF::new(c.r.x, c.r.y, c.r.w, c.r.h * 0.65);
    let sky_st = stops(
        ["#030816", "#0A1C3B", "#1C3B67", "#7A4038", "#D47218"],
        [0.0, 0.34, 0.66, 0.88, 1.0],
    );
    c.grad_rect(sky_r, true, &sky_st);

    // Crisp high-altitude twilight starfield + select 4-point hero sparkles
    c.stars(0xB05F_0805, 34, 0.36, hexa("#DCEEFF", 0.72), 6);
    for &(sx, sy, sz, a) in &[
        (0.14_f32, 0.11, 0.0036, 0.78),
        (0.46, 0.08, 0.0040, 0.82),
        (0.84, 0.13, 0.0034, 0.72),
    ] {
        c.twinkle_star(sx, sy, sz, hex("#E0F2FE"), a);
    }

    // Golden dusk atmospheric scatter + subtle twilight sky dome tint
    c.ell_grad(
        0.54,
        0.625,
        0.62,
        0.34,
        &[
            (0.0, hexa("#FEF3C7", 0.66)),
            (0.24, hexa("#FBBF24", 0.44)),
            (0.54, hexa("#EA580C", 0.20)),
            (0.82, hexa("#7C2D12", 0.06)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.20,
        0.22,
        0.46,
        0.28,
        &[(0.0, hexa("#38BDF8", 0.14)), (1.0, Color::TRANSPARENT)],
    );

    // Soft backlit dusk cirrus clouds catching amber-rose scatter
    for &(cx, cy, rx, ry, col, a) in &[
        (0.18_f32, 0.43, 0.20, 0.022, "#FDBA74", 0.14),
        (0.48, 0.46, 0.24, 0.018, "#FDE68A", 0.18),
        (0.80, 0.41, 0.22, 0.020, "#FB923C", 0.13),
        (0.62, 0.36, 0.18, 0.015, "#F9A8D4", 0.09),
    ] {
        c.ell_grad(
            cx,
            cy,
            rx,
            ry,
            &[(0.0, hexa(col, a)), (1.0, Color::TRANSPARENT)],
        );
    }

    // Distant atmospheric Bosphorus headlands behind crisp foreground shores
    const FAR_SHORE_L: &[f32] = &[
        -0.02, 0.64, -0.02, 0.515, 0.09, 0.495, 0.22, 0.538, 0.35, 0.585, 0.46, 0.64,
    ];
    const FAR_SHORE_R: &[f32] = &[
        0.60, 0.64, 0.72, 0.578, 0.84, 0.525, 0.94, 0.505, 1.02, 0.522, 1.02, 0.64,
    ];
    c.poly(FAR_SHORE_L, hexa("#132645", 0.86));
    c.poly(FAR_SHORE_R, hexa("#132645", 0.86));

    // Closer dark shoreline hills
    const SHORE_L: &[f32] = &[
        -0.02, 0.642, -0.02, 0.558, 0.06, 0.542, 0.15, 0.558, 0.26, 0.592, 0.39, 0.642,
    ];
    const SHORE_R: &[f32] = &[
        0.66, 0.642, 0.75, 0.598, 0.85, 0.562, 0.94, 0.548, 1.02, 0.558, 1.02, 0.642,
    ];
    c.poly(SHORE_L, hex("#060E1F"));
    c.poly(SHORE_R, hex("#060E1F"));

    // Delicate Istanbul silhouettes: grand mosque domes & slender minarets on both shores
    draw_mosque_silhouette(c, 0.125, 0.556, 0.028, 0.056, true);
    draw_mosque_silhouette(c, 0.895, 0.555, 0.020, 0.040, false);

    // Subtle terraced waterfront roofline & coastal cypress accents
    for &(rx, ry, rw, rh) in &[
        (0.015_f32, 0.612, 0.022, 0.026),
        (0.042, 0.606, 0.016, 0.032),
        (0.188, 0.614, 0.018, 0.024),
        (0.212, 0.618, 0.024, 0.020),
        (0.790, 0.614, 0.020, 0.024),
        (0.818, 0.609, 0.016, 0.029),
        (0.952, 0.605, 0.024, 0.033),
    ] {
        let (px, py) = c.pt(rx, ry);
        c.rrect(px, py, c.r.w * rw, c.r.h * rh, 1.0, hex("#050B18"));
    }

    // Fine waterfront twilight lights with delicate atmospheric halos
    let dot_r = (c.r.h * 0.0036).max(0.65);
    for &(lx, ly, col, a) in &[
        (0.028_f32, 0.625, "#FDE68A", 0.72),
        (0.055, 0.619, "#FDBA74", 0.64),
        (0.088, 0.621, "#FEF3C7", 0.76),
        (0.125, 0.618, "#FDE68A", 0.80),
        (0.158, 0.623, "#BAE6FD", 0.50),
        (0.195, 0.624, "#FDE68A", 0.68),
        (0.228, 0.626, "#FDBA74", 0.58),
        (0.778, 0.625, "#FDE68A", 0.62),
        (0.808, 0.621, "#FEF3C7", 0.74),
        (0.838, 0.618, "#BAE6FD", 0.48),
        (0.875, 0.619, "#FDE68A", 0.78),
        (0.916, 0.617, "#FDBA74", 0.70),
        (0.956, 0.616, "#FEF3C7", 0.76),
    ] {
        let (px, py) = c.pt(lx, ly);
        c.glow_abs(px, py, dot_r * 3.8, dot_r * 2.8, hexa(col, a * 0.34));
        c.p.fill_circle(px, py, dot_r, hexa(col, a));
    }

    // Refined Bosphorus suspension bridge spans & illuminated vertical suspenders
    let left_span = [(0.0, 0.525), (0.11, 0.502), (0.21, 0.415), (0.30, 0.270)];
    let mid_span = [(0.30, 0.270), (0.41, 0.562), (0.59, 0.562), (0.70, 0.270)];
    let right_span = [(0.70, 0.270), (0.79, 0.415), (0.89, 0.502), (1.0, 0.525)];

    let deck_y = 0.530;
    let susp_col = hexa("#102038", 0.84);
    let susp_hi = hexa("#FDE68A", 0.34);
    for &(span, steps) in &[(&left_span, 9usize), (&mid_span, 17), (&right_span, 9)] {
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            let pt = eval_cubic(span, t);
            c.line(pt, (pt.0, deck_y), susp_col, 0.0024);
            c.line(
                (pt.0 + 0.001, pt.1),
                (pt.0 + 0.001, deck_y),
                susp_hi,
                0.0011,
            );
        }
    }

    // Glowing catenary main suspension cables (soft warm halo + crisp dark cable + golden catchlight)
    const CATENARY: &[f32] = &[
        0.0, 0.525, 0.11, 0.502, 0.21, 0.415, 0.30, 0.270, 0.41, 0.562, 0.59, 0.562, 0.70, 0.270,
        0.79, 0.415, 0.89, 0.502, 1.0, 0.525,
    ];
    c.cubic_stroke_grad(
        CATENARY,
        (0.0, 0.42),
        (1.0, 0.42),
        &[
            (0.0, hexa("#38BDF8", 0.12)),
            (0.50, hexa("#FBBF24", 0.30)),
            (1.0, hexa("#F59E0B", 0.14)),
        ],
        0.011,
    );
    c.cubic_stroke(CATENARY, hex("#071021"), 0.0072);
    c.cubic_stroke_grad(
        CATENARY,
        (0.0, 0.42),
        (1.0, 0.42),
        &[
            (0.0, hexa("#7DD3FC", 0.30)),
            (0.52, hexa("#FEF3C7", 0.92)),
            (1.0, hexa("#FBBF24", 0.52)),
        ],
        0.0028,
    );

    // Bridge road deck + glowing highway necklace dots
    c.line((0.0, deck_y), (1.0, deck_y), hex("#060D1C"), 0.013);
    c.line_grad(
        (0.0, deck_y - 0.004),
        (1.0, deck_y - 0.004),
        &[
            (0.0, hexa("#F59E0B", 0.26)),
            (0.50, hexa("#FEF3C7", 0.94)),
            (1.0, hexa("#F59E0B", 0.34)),
        ],
        0.0032,
    );
    let dl_r = (c.r.h * 0.0028).max(0.55);
    for i in 1..26 {
        let fx = i as f32 / 26.0;
        let (px, py) = c.pt(fx, deck_y - 0.005);
        c.glow_abs(px, py, dl_r * 3.0, dl_r * 2.2, hexa("#FBBF24", 0.28));
        c.p.fill_circle(px, py, dl_r, hexa("#FEF9E7", 0.86));
    }

    // Twin suspension bridge towers with delicate bracing & glowing aviation beacons
    for &tx in &[0.30_f32, 0.70] {
        let (leg_off, top_off) = (0.012, 0.0068);
        for side in [-1.0_f32, 1.0] {
            let (to, lo) = (side * top_off, side * leg_off);
            let leg = [
                tx + to - 0.0038,
                0.262,
                tx + to + 0.0038,
                0.262,
                tx + lo + 0.005,
                0.642,
                tx + lo - 0.005,
                0.642,
            ];
            c.poly(&leg, hex("#060E1E"));
        }
        // Subtle structural cross-beams + diagonal X-brace accents
        for &(by, hi_a) in &[(0.292_f32, 0.44), (0.382, 0.36), (0.470, 0.32)] {
            c.line(
                (tx - leg_off * 0.92, by),
                (tx + leg_off * 0.92, by),
                hex("#060E1E"),
                0.0082,
            );
            c.line(
                (tx - top_off, by - 0.002),
                (tx + top_off, by - 0.002),
                hexa("#FDE68A", hi_a),
                0.0018,
            );
        }
        c.line(
            (tx - top_off * 0.9, 0.296),
            (tx + leg_off * 0.75, 0.378),
            hexa("#13243F", 0.70),
            0.0018,
        );
        c.line(
            (tx + top_off * 0.9, 0.296),
            (tx - leg_off * 0.75, 0.378),
            hexa("#13243F", 0.70),
            0.0018,
        );

        let rim_x = if tx < 0.5 {
            tx + top_off + 0.0036
        } else {
            tx - top_off - 0.0036
        };
        c.line(
            (rim_x, 0.266),
            (rim_x, 0.628),
            hexa("#FCD34D", 0.42),
            0.0020,
        );

        // Twin glowing crown beacons (warm gold + subtle ruby aviation tip)
        let (bx, by) = c.pt(tx, 0.256);
        c.glow_abs(bx, by, c.r.h * 0.044, c.r.h * 0.044, hexa("#F59E0B", 0.42));
        c.glow_abs(bx, by, c.r.h * 0.018, c.r.h * 0.018, hexa("#FDE68A", 0.72));
        c.p.fill_circle(bx, by, (c.r.h * 0.0048).max(0.85), hex("#FFFBEB"));
        let (rx, ry) = c.pt(tx, 0.244);
        c.glow_abs(rx, ry, c.r.h * 0.018, c.r.h * 0.018, hexa("#FB7185", 0.46));
        c.p.fill_circle(rx, ry, (c.r.h * 0.0028).max(0.6), hex("#FFE4E6"));
    }

    // Strait water surface & atmospheric reflections
    let water_r = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    let wst = stops(
        ["#1B314E", "#0C1D36", "#050E1E", "#030711"],
        [0.0, 0.28, 0.68, 1.0],
    );
    c.grad_rect(water_r, true, &wst);
    c.line_grad(
        (0.0, 0.635),
        (1.0, 0.635),
        &[
            (0.0, hexa("#38BDF8", 0.22)),
            (0.54, hexa("#FEF3C7", 0.90)),
            (1.0, hexa("#F59E0B", 0.30)),
        ],
        0.0038,
    );

    // Inverted bridge pier shadow pools
    for &tx in &[0.30_f32, 0.70] {
        let (rx, ry) = c.pt(tx - 0.016, 0.638);
        let rr = RectF::new(rx, ry, c.r.w * 0.032, c.r.h * 0.25);
        c.grad_rect(
            rr,
            true,
            &[(0.0, hexa("#030812", 0.74)), (1.0, Color::TRANSPARENT)],
        );
    }

    // Broad warm reflection column across the strait
    c.ell_grad(
        0.54,
        0.74,
        0.38,
        0.19,
        &[
            (0.0, hexa("#FDE68A", 0.26)),
            (0.38, hexa("#F59E0B", 0.19)),
            (0.74, hexa("#B45309", 0.07)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Multi-band fine shimmering golden ripples + subtle coastal amber/cyan glints
    for i in 0..28 {
        let t = i as f32 / 27.0;
        let fy = 0.646 + t * t * 0.28 + t * 0.025;
        let sway = (i as f32 * 2.13).sin() * (0.020 + t * 0.022);
        let (cx, y) = c.pt(0.54 + sway, fy);
        let w = c.r.w * (0.09 + t * 0.19) * (0.52 + 0.48 * (i as f32 * 3.17).cos().abs());
        let bh = (c.r.h * (0.0026 + t * 0.0028)).max(0.65);
        let col = hex("#FFFBEB").lerp(hex("#F59E0B"), (t * 0.85).clamp(0.0, 1.0));
        let a = (0.72 * (1.0 - t * 0.72)).max(0.09);
        c.rrect(cx - w * 0.5, y, w, bh, bh * 0.5, col.with_alpha(a));

        if i % 3 == 0 {
            let (lx, _) = c.pt(0.11 + (i as f32 * 1.4).sin() * 0.07, fy);
            c.rrect(
                lx,
                y,
                w * 0.28,
                bh * 0.82,
                bh * 0.4,
                hexa("#FDE68A", a * 0.34),
            );
        } else if i % 3 == 1 {
            let (rx, _) = c.pt(0.84 + (i as f32 * 1.7).cos() * 0.07, fy);
            c.rrect(
                rx,
                y,
                w * 0.24,
                bh * 0.80,
                bh * 0.4,
                hexa("#38BDF8", a * 0.26),
            );
        }
    }
}

fn draw_mosque_silhouette(
    c: &SceneCtx<'_, '_>,
    cx: f32,
    base_y: f32,
    dome_rx: f32,
    dome_h: f32,
    twin_minarets: bool,
) {
    let col = hex("#060E1F");
    let (px, py) = c.pt(cx, base_y);
    let rx = c.r.w * dome_rx;
    let ry = c.r.h * dome_h * 0.68;

    // Subtle warm dusk backlight rim halo behind the mosque crest
    c.glow_abs(px, py - ry * 0.6, rx * 2.2, ry * 1.8, hexa("#FDBA74", 0.14));
    // Flanking semi-domes + main Ottoman dome + rectangular base drum
    c.rrect(
        px - rx * 1.25,
        py - ry * 0.30,
        rx * 2.50,
        ry * 0.90,
        1.5,
        col,
    );
    for side in [-0.72_f32, 0.72] {
        c.p.fill_circle(px + side * rx, py - ry * 0.24, rx * 0.56, col);
    }
    c.p.fill_circle(px, py - ry * 0.34, rx * 0.86, col);
    // Tiny spire finial
    c.line(
        (cx, base_y - dome_h * 0.80),
        (cx, base_y - dome_h * 1.02),
        col,
        0.0022,
    );
    // Delicate sunlit warm gold whisper rim on facing side of the dome
    c.arc_grad(
        (cx, base_y - dome_h * 0.23),
        dome_rx * 0.74,
        (-1.2, -0.25),
        &[(0.0, hexa("#FDE68A", 0.42)), (1.0, Color::TRANSPARENT)],
        0.0016,
        12,
    );

    // Ultra-slender pencil minarets with crisp conical caps & şerefe balconies
    let offsets: &[f32] = if twin_minarets {
        &[-1.58, 1.58]
    } else {
        &[-1.36]
    };
    for &side in offsets {
        let mx = cx + side * dome_rx;
        let top_y = base_y - dome_h * 1.68;
        c.line((mx, base_y + 0.015), (mx, top_y + 0.016), col, 0.0056);
        c.line((mx, top_y + 0.016), (mx, top_y - 0.006), col, 0.0024);
        // Tiny şerefe balcony collar
        let by = top_y + dome_h * 0.56;
        c.line((mx - 0.0045, by), (mx + 0.0045, by), col, 0.0032);
        c.line(
            (mx + 0.0024, top_y + 0.010),
            (mx + 0.0024, base_y - 0.006),
            hexa("#FDE68A", 0.24),
            0.0012,
        );
    }
}

/// **Obsidyen İpek (`ObsidianSilk`)**: Sculptural liquid-titanium dark silk ribbons
/// (Apple Pro Display XDR caliber) with razor-thin Fresnel specular edge catchlights,
/// subtle architectural depth glow, and whisper satin sheen.
pub(crate) fn draw_obsidian_silk(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#020306", "#07090F", "#0E121B", "#040508"],
        [0.34, 0.68, 1.0],
    );
    // Subtle architectural studio key-light glow behind the focal silk crest
    c.ell_grad(
        0.58,
        0.34,
        0.54,
        0.44,
        &[
            (0.0, hexa("#CBD5E1", 0.11)),
            (0.45, hexa("#475569", 0.06)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.22,
        0.74,
        0.46,
        0.38,
        &[(0.0, hexa("#334155", 0.10)), (1.0, Color::TRANSPARENT)],
    );

    // 1. Deep back satin veil (atmospheric volume)
    const R0_T: &[f32] = &[-0.08, 0.34, 0.24, 0.06, 0.62, 0.42, 1.08, 0.08];
    const R0_B: &[f32] = &[1.08, 0.32, 0.64, 0.64, 0.26, 0.28, -0.08, 0.58];
    c.ribbon_grad(
        R0_T,
        R0_B,
        (0.0, 0.32),
        (1.0, 0.18),
        &[
            (0.0, hexa("#090B10", 0.62)),
            (0.42, hexa("#1E2433", 0.48)),
            (0.76, hexa("#334155", 0.28)),
            (1.0, hexa("#06080D", 0.46)),
        ],
    );

    // 2. Broad sweeping lower brushed-titanium fold
    const R1_T: &[f32] = &[-0.08, 0.88, 0.26, 0.56, 0.58, 0.72, 1.08, 0.34];
    const R1_B: &[f32] = &[1.08, 0.68, 0.62, 1.02, 0.28, 0.84, -0.08, 1.12];
    c.ribbon_grad(
        R1_T,
        R1_B,
        (0.04, 0.88),
        (0.96, 0.46),
        &[
            (0.0, hexa("#080A0F", 0.78)),
            (0.38, hexa("#252C3B", 0.58)),
            (0.66, hexa("#64748B", 0.38)),
            (1.0, hexa("#0E121A", 0.62)),
        ],
    );
    fresnel_edge(c, R1_T, (0.0, 0.86), (1.0, 0.34), "#E2E8F0", 0.48);

    // 3. Sculpted cross-sweeping dark titanium silk sheet
    const R2_T: &[f32] = &[-0.08, 0.72, 0.24, 0.22, 0.60, 0.64, 1.08, 0.20];
    const R2_B: &[f32] = &[1.08, 0.42, 0.64, 0.86, 0.28, 0.44, -0.08, 0.98];
    c.ribbon_grad(
        R2_T,
        R2_B,
        (0.0, 0.74),
        (1.0, 0.28),
        &[
            (0.0, hexa("#0D1017", 0.76)),
            (0.36, hexa("#334155", 0.56)),
            (0.64, hexa("#94A3B8", 0.42)),
            (0.86, hexa("#1E2433", 0.48)),
            (1.0, hexa("#0A0D13", 0.60)),
        ],
    );
    fresnel_edge(c, R2_T, (0.0, 0.70), (1.0, 0.20), "#F8FAFC", 0.74);

    // 4. Hero liquid-platinum crest sweeping diagonally (Apple Pro Display XDR hero highlight)
    const R3_T: &[f32] = &[-0.06, 0.56, 0.28, 0.14, 0.56, 0.58, 1.06, 0.14];
    const R3_B: &[f32] = &[1.06, 0.29, 0.60, 0.74, 0.28, 0.31, -0.06, 0.72];
    c.ribbon_grad(
        R3_T,
        R3_B,
        (0.0, 0.54),
        (1.0, 0.18),
        &[
            (0.0, hexa("#10141D", 0.56)),
            (0.32, hexa("#475569", 0.54)),
            (0.54, hexa("#E2E8F0", 0.58)),
            (0.74, hexa("#64748B", 0.36)),
            (1.0, hexa("#0E121B", 0.52)),
        ],
    );
    // Razor-thin Fresnel specular highlight + soft satin double sheen inside hero ribbon
    fresnel_edge(c, R3_T, (0.0, 0.52), (1.0, 0.14), "#FFFFFF", 0.96);
    c.cubic_stroke_grad(
        R3_B,
        (1.0, 0.28),
        (0.0, 0.68),
        &[
            (0.0, Color::TRANSPARENT),
            (0.46, hexa("#CBD5E1", 0.50)),
            (0.76, hexa("#64748B", 0.20)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0026,
    );
    // Whisper micro-satin inner sheen hairline tracing the fold peak
    const SHEEN: &[f32] = &[-0.04, 0.63, 0.28, 0.22, 0.58, 0.66, 1.06, 0.21];
    c.cubic_stroke_grad(
        SHEEN,
        (0.0, 0.62),
        (1.0, 0.20),
        &[
            (0.0, Color::TRANSPARENT),
            (0.42, hexa("#FFFFFF", 0.24)),
            (0.70, hexa("#CBD5E1", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0020,
    );

    // 5. Delicate upper-right floating silk lip for architectural balance
    const R4_T: &[f32] = &[0.12, -0.05, 0.44, 0.20, 0.72, 0.02, 1.08, 0.11];
    const R4_B: &[f32] = &[1.08, 0.18, 0.74, 0.11, 0.44, 0.29, 0.10, 0.03];
    c.ribbon_grad(
        R4_T,
        R4_B,
        (0.14, 0.0),
        (1.04, 0.14),
        &[
            (0.0, Color::TRANSPARENT),
            (0.50, hexa("#CBD5E1", 0.30)),
            (1.0, hexa("#1E293B", 0.12)),
        ],
    );
    fresnel_edge(c, R4_B, (1.04, 0.18), (0.12, 0.04), "#F1F5F9", 0.54);
}

fn fresnel_edge(
    c: &SceneCtx<'_, '_>,
    coords: &[f32],
    a: (f32, f32),
    b: (f32, f32),
    peak_hex: &str,
    peak_a: f32,
) {
    // Soft frosted optical bloom pass beneath razor-sharp specular edge wire
    c.cubic_stroke_grad(
        coords,
        a,
        b,
        &[
            (0.0, Color::TRANSPARENT),
            (0.36, hexa("#CBD5E1", peak_a * 0.26)),
            (0.60, hexa(peak_hex, peak_a * 0.34)),
            (1.0, Color::TRANSPARENT),
        ],
        0.010,
    );
    c.cubic_stroke_grad(
        coords,
        a,
        b,
        &[
            (0.0, Color::TRANSPARENT),
            (0.32, hexa("#94A3B8", peak_a * 0.32)),
            (0.52, hexa(peak_hex, peak_a)),
            (0.76, hexa("#CBD5E1", peak_a * 0.42)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0024,
    );
}
