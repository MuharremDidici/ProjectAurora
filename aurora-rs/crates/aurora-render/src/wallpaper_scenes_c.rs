use aurora_core::Color;

use crate::wallpaper_scenes::{hex, hexa, stops, SceneCtx};
use crate::RectF;

/// **Kuzey Fiyort (`AlpineFjord`)**: Dramatic Arctic night fjord — 3 atmospheric parallax
/// jagged mountain planes, multi-curtain iridescent Aurora Borealis ribbons (emerald -> teal ->
/// soft violet), crisp twinkling polar starfield, and mirror-reflected glowing water shimmer.
pub(crate) fn draw_alpine_fjord(c: &SceneCtx<'_, '_>) {
    let hy = c.r.y + c.r.h * 0.60;
    let sky_r = RectF::new(c.r.x, c.r.y, c.r.w, c.r.h * 0.615);
    c.grad_rect(
        sky_r,
        true,
        &stops(
            ["#020710", "#061624", "#0C2938", "#133C4B"],
            [0.0, 0.34, 0.72, 1.0],
        ),
    );

    // Polar twilight starfield + crisp hero sparkles
    c.stars(0xA1F1_0F10, 42, 0.48, hexa("#E0F2FE", 0.76), 7);
    for &(sx, sy, sz, a) in &[
        (0.18_f32, 0.12, 0.0036, 0.80),
        (0.76, 0.10, 0.0040, 0.84),
        (0.42, 0.09, 0.0032, 0.72),
    ] {
        c.twinkle_star(sx, sy, sz, hex("#CCFBF1"), a);
    }

    // Soft atmospheric aurora glow canopy behind curtains
    c.ell_grad(
        0.52,
        0.25,
        0.58,
        0.28,
        &[
            (0.0, hexa("#10B981", 0.24)),
            (0.46, hexa("#2DD4BF", 0.14)),
            (0.78, hexa("#7C3AED", 0.10)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Multi-curtain iridescent Aurora Borealis ribbons (emerald -> teal -> soft violet)
    const A1_T: &[f32] = &[-0.08, 0.20, 0.18, 0.04, 0.56, 0.30, 1.06, 0.08];
    const A1_B: &[f32] = &[1.06, 0.30, 0.56, 0.46, 0.20, 0.22, -0.08, 0.40];
    c.ribbon_grad(
        A1_T,
        A1_B,
        (0.08, 0.14),
        (0.96, 0.24),
        &[
            (0.0, Color::TRANSPARENT),
            (0.28, hexa("#8B5CF6", 0.32)),
            (0.56, hexa("#2DD4BF", 0.44)),
            (0.84, hexa("#10B981", 0.32)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    const A2_T: &[f32] = &[-0.04, 0.30, 0.30, 0.08, 0.64, 0.04, 1.04, 0.24];
    const A2_B: &[f32] = &[1.04, 0.40, 0.62, 0.26, 0.28, 0.34, -0.04, 0.48];
    c.ribbon_grad(
        A2_T,
        A2_B,
        (0.48, 0.04),
        (0.48, 0.44),
        &[
            (0.0, hexa("#A78BFA", 0.08)),
            (0.32, hexa("#8B5CF6", 0.26)),
            (0.68, hexa("#34D399", 0.54)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    // Bright emerald lower ionization curtain rim
    c.cubic_stroke_grad(
        A2_B,
        (1.02, 0.38),
        (-0.02, 0.44),
        &[
            (0.0, Color::TRANSPARENT),
            (0.32, hexa("#6EE7B7", 0.72)),
            (0.68, hexa("#CCFBF1", 0.84)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0046,
    );
    // Subtle vertical aurora shimmer rays rising through the curtain
    for i in 0..18 {
        let u = 0.08 + i as f32 * 0.048;
        let top_y = 0.07 + (i as f32 * 1.4).sin().abs() * 0.09;
        let bot_y = 0.26 + (i as f32 * 0.9).cos() * 0.06;
        let col_top = if i % 2 == 0 { "#A78BFA" } else { "#6EE7B7" };
        c.line_grad(
            (u, top_y),
            (u - 0.012, bot_y),
            &[
                (0.0, Color::TRANSPARENT),
                (0.55, hexa(col_top, 0.18)),
                (1.0, Color::TRANSPARENT),
            ],
            0.0022,
        );
    }

    // Plane 1 (FAR): Atmospheric jagged glacial alpine massif bathed in aurora haze
    const FAR_PEAKS: &[f32] = &[
        -0.02, 0.54, 0.08, 0.43, 0.16, 0.48, 0.26, 0.38, 0.35, 0.47, 0.44, 0.34, 0.53, 0.42, 0.62,
        0.31, 0.72, 0.43, 0.83, 0.36, 0.92, 0.46, 1.02, 0.41,
    ];
    c.ridge(FAR_PEAKS, 0.31, hex("#235061"), hex("#102935"));
    c.poly_stroke_grad(
        FAR_PEAKS,
        (0.0, 0.36),
        (1.0, 0.36),
        &[
            (0.0, hexa("#5EEAD4", 0.10)),
            (0.55, hexa("#CCFBF1", 0.42)),
            (1.0, hexa("#A78BFA", 0.22)),
        ],
        0.0020,
    );
    // Mist veil separating far massif from mid fjord walls
    c.ell_grad(
        0.50,
        0.51,
        0.66,
        0.068,
        &[(0.0, hexa("#99F6E4", 0.20)), (1.0, Color::TRANSPARENT)],
    );

    // Plane 2 (MID): Dramatic asymmetric sculpted fjord headlands + snow facets
    const MID_L: &[f32] = &[
        -0.02, 0.605, -0.02, 0.28, 0.06, 0.23, 0.15, 0.35, 0.24, 0.31, 0.33, 0.46, 0.41, 0.52,
        0.48, 0.605,
    ];
    c.poly_grad(
        MID_L,
        (0.14, 0.23),
        (0.32, 0.605),
        &[(0.0, hex("#123040")), (1.0, hex("#081B25"))],
    );
    c.poly_grad(
        &[
            0.06, 0.23, 0.15, 0.35, 0.24, 0.31, 0.33, 0.46, 0.22, 0.48, 0.12, 0.37,
        ],
        (0.08, 0.24),
        (0.30, 0.48),
        &[(0.0, hexa("#5EEAD4", 0.30)), (1.0, Color::TRANSPARENT)],
    );

    const MID_R: &[f32] = &[
        1.02, 0.605, 1.02, 0.24, 0.91, 0.19, 0.80, 0.33, 0.72, 0.39, 0.64, 0.48, 0.54, 0.605,
    ];
    c.poly_grad(
        MID_R,
        (0.88, 0.19),
        (0.68, 0.605),
        &[(0.0, hex("#102D3C")), (1.0, hex("#071822"))],
    );
    c.poly_grad(
        &[
            0.91, 0.19, 0.80, 0.33, 0.72, 0.39, 0.64, 0.48, 0.77, 0.49, 0.86, 0.34,
        ],
        (0.90, 0.20),
        (0.68, 0.49),
        &[(0.0, hexa("#5EEAD4", 0.28)), (1.0, Color::TRANSPARENT)],
    );

    // Wispy valley mist ribbon floating just above water
    c.ell_grad(
        0.50,
        0.585,
        0.56,
        0.044,
        &[
            (0.0, hexa("#CCFBF1", 0.22)),
            (0.55, hexa("#5EEAD4", 0.10)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Plane 3 (NEAR): Dark framing coastal ridges adding monumental fjord scale
    const NEAR_L: &[f32] = &[
        -0.02, 0.61, -0.02, 0.43, 0.09, 0.49, 0.18, 0.47, 0.28, 0.56, 0.37, 0.61,
    ];
    const NEAR_R: &[f32] = &[
        1.02, 0.61, 1.02, 0.41, 0.90, 0.46, 0.81, 0.51, 0.70, 0.56, 0.62, 0.61,
    ];
    c.poly(NEAR_L, hex("#040F17"));
    c.poly(NEAR_R, hex("#040F17"));

    // Mirror-reflected glowing fjord water
    let water = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    c.grad_rect(
        water,
        true,
        &stops(
            ["#133D4A", "#0A2532", "#04121B", "#020A10"],
            [0.0, 0.34, 0.74, 1.0],
        ),
    );
    c.p.push_clip(water);

    // Reflected iridescent aurora pools across the fjord channel
    c.ell_grad(
        0.50,
        0.74,
        0.48,
        0.24,
        &[
            (0.0, hexa("#34D399", 0.30)),
            (0.42, hexa("#2DD4BF", 0.20)),
            (0.74, hexa("#8B5CF6", 0.12)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Inverted jagged headland reflections
    c.poly_grad(
        &[-0.02, 0.60, 0.48, 0.60, 0.34, 0.74, 0.20, 0.86, -0.02, 0.96],
        (0.18, 0.60),
        (0.18, 0.96),
        &[(0.0, hexa("#05121B", 0.76)), (1.0, hexa("#030B11", 0.22))],
    );
    c.poly_grad(
        &[1.02, 0.60, 0.54, 0.60, 0.68, 0.74, 0.84, 0.87, 1.02, 0.95],
        (0.82, 0.60),
        (0.82, 0.95),
        &[(0.0, hexa("#05121B", 0.76)), (1.0, hexa("#030B11", 0.22))],
    );

    // Whisper-fine emerald/teal/violet shimmer threads across the calm water
    for i in 0..24 {
        let t = i as f32 / 23.0;
        let fy = 0.614 + t * t * 0.30 + t * 0.02;
        let sway = (i as f32 * 2.4).sin() * (0.045 + t * 0.025);
        let (cx, y) = c.pt(0.50 + sway, fy);
        let w = c.r.w * (0.08 + t * 0.12) * (0.58 + 0.42 * (i as f32 * 1.9).cos().abs());
        let h = (c.r.h * 0.0028).max(0.65);
        let col = if i % 4 == 0 {
            hex("#C4B5FD")
        } else {
            hex("#CCFBF1").lerp(hex("#34D399"), t * 0.68)
        };
        c.rrect(
            cx - w * 0.5,
            y,
            w,
            h,
            h * 0.5,
            col.with_alpha((0.46 - t * 0.32).max(0.08)),
        );
    }
    c.p.pop_clip();

    c.line_grad(
        (0.0, 0.60),
        (1.0, 0.60),
        &[
            (0.0, hexa("#2DD4BF", 0.12)),
            (0.50, hexa("#CCFBF1", 0.62)),
            (1.0, hexa("#2DD4BF", 0.12)),
        ],
        0.0032,
    );
}

/// **Porselen Gün (`SolarCeramic` — LIGHT!)**: Sunlit sculpted travertine & porcelain
/// architectural curves with delicate warm ivory/peach caustic shadows, fine silk contour
/// hairlines, and airy luminous daylight depth.
pub(crate) fn draw_solar_ceramic(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#FDFBF6", "#F4EFE4", "#EAE1D1", "#E0D6C4"],
        [0.34, 0.68, 1.0],
    );

    // Airy sunlit champagne-peach zenith radiance (upper-right)
    c.ell_grad(
        0.80,
        0.18,
        0.54,
        0.48,
        &[
            (0.0, hexa("#FFFFFF", 0.98)),
            (0.30, hexa("#FEF3C7", 0.56)),
            (0.62, hexa("#FDE68A", 0.24)),
            (1.0, hexa("#FDFBF6", 0.0)),
        ],
    );
    // Delicate warm peach caustic bounce lower-left
    c.ell_grad(
        0.24,
        0.56,
        0.46,
        0.34,
        &[
            (0.0, hexa("#F5D0B5", 0.26)),
            (0.55, hexa("#EED6C4", 0.12)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Sculpted travertine curve 1 (upper sweeping porcelain arch)
    const A1_T: &[f32] = &[-0.04, 0.36, 0.22, 0.16, 0.48, 0.10, 0.72, -0.04];
    const A1_B: &[f32] = &[0.86, -0.04, 0.56, 0.22, 0.26, 0.32, -0.04, 0.56];
    c.cubic_stroke(A1_B, hexa("#C9A98E", 0.22), 0.022);
    c.cubic_stroke(A1_B, hexa("#9C8971", 0.14), 0.008);
    c.ribbon_grad(
        A1_T,
        A1_B,
        (0.0, 0.42),
        (0.78, 0.02),
        &[
            (0.0, hex("#FDFBF7")),
            (0.52, hex("#F2ECE0")),
            (1.0, hex("#E2D8C7")),
        ],
    );
    c.cubic_stroke(A1_T, hexa("#FFFFFF", 0.96), 0.0052);

    // Sculpted travertine curve 2 (hero sunlit alabaster ribbon with warm peach shadow band)
    const A2_T: &[f32] = &[-0.04, 0.78, 0.28, 0.42, 0.64, 0.28, 1.04, 0.24];
    const A2_B: &[f32] = &[1.04, 0.50, 0.68, 0.54, 0.34, 0.68, -0.04, 0.98];
    c.cubic_stroke(A2_B, hexa("#D4A98B", 0.24), 0.028);
    c.cubic_stroke(A2_B, hexa("#8F7E66", 0.16), 0.010);
    c.ribbon_grad(
        A2_T,
        A2_B,
        (0.10, 0.76),
        (0.94, 0.28),
        &[
            (0.0, hex("#FFFEFB")),
            (0.42, hex("#F6F0E6")),
            (0.76, hex("#E8DED0")),
            (1.0, hex("#DDD2BE")),
        ],
    );
    c.cubic_stroke(A2_T, hexa("#FFFFFF", 0.98), 0.0068);

    // Delicate parallel silk contour hairlines inside the travertine planes
    for (dy, a) in [(0.055_f32, 0.22), (0.11, 0.16), (0.165, 0.11)] {
        let curve = [
            -0.04,
            0.78 + dy,
            0.28,
            0.42 + dy * 0.9,
            0.64,
            0.28 + dy * 0.85,
            1.04,
            0.24 + dy * 0.8,
        ];
        c.cubic_stroke_grad(
            &curve,
            (0.0, 0.78),
            (1.0, 0.30),
            &[
                (0.0, Color::TRANSPARENT),
                (0.38, hexa("#B39B7E", a)),
                (0.72, hexa("#D1A98B", a * 0.85)),
                (1.0, Color::TRANSPARENT),
            ],
            0.0018,
        );
    }

    // Sculpted travertine curve 3 (foreground serene ceramic plinth)
    const A3_T: &[f32] = &[0.14, 1.02, 0.44, 0.70, 0.74, 0.58, 1.04, 0.56];
    c.cubic_stroke(A3_T, hexa("#C9A589", 0.22), 0.020);
    c.cubic_area(A3_T, hex("#F9F5EC"), hex("#E2D9C8"));
    c.cubic_stroke(A3_T, hexa("#FFFFFF", 0.95), 0.0056);

    // Single refined architectural cobalt accent hairline + tiny focal node
    const COBALT_ARC: &[f32] = &[0.08, 0.66, 0.35, 0.38, 0.66, 0.27, 0.93, 0.24];
    c.cubic_stroke_grad(
        COBALT_ARC,
        (0.08, 0.66),
        (0.93, 0.24),
        &[
            (0.0, Color::TRANSPARENT),
            (0.34, hexa("#1D4ED8", 0.52)),
            (0.68, hexa("#2563EB", 0.36)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0032,
    );
    let (dx, dy) = c.pt(0.295, 0.482);
    c.glow_abs(dx, dy, c.r.h * 0.030, c.r.h * 0.030, hexa("#2563EB", 0.16));
    c.p.fill_circle(dx, dy, (c.r.h * 0.0072).max(1.4), hex("#1D4ED8"));
    c.p.stroke_circle(
        dx,
        dy,
        (c.r.h * 0.017).max(3.0),
        hexa("#1D4ED8", 0.24),
        (c.r.h * 0.0026).max(0.65),
        false,
    );
}

/// **İndigo Ufuk (`VelvetNebula`)**: Layered alpine observatory ridge under sweeping orbital
/// star-trails, translucent violet / magenta nebula aurora ribbons, and crisp twinkling stars.
pub(crate) fn draw_velvet_nebula(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#04030D", "#0A0722", "#16103D", "#1E1647"],
        [0.36, 0.72, 1.0],
    );

    // Rich deep-space violet, magenta & aqua nebula ambient clouds
    c.ell_grad(
        0.28,
        0.38,
        0.54,
        0.44,
        &[
            (0.0, hexa("#7C3AED", 0.44)),
            (0.45, hexa("#6366F1", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.72,
        0.28,
        0.46,
        0.36,
        &[
            (0.0, hexa("#C026D3", 0.28)),
            (0.48, hexa("#A855F7", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.56,
        0.56,
        0.54,
        0.26,
        &[
            (0.0, hexa("#2DD4BF", 0.22)),
            (0.55, hexa("#4F46E5", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Sweeping long-exposure orbital star-trails rotating around a high northern pole
    let pole = (0.82_f32, -0.34_f32);
    for i in 0..16 {
        let fi = i as f32;
        let rad = 0.22 + fi * 0.044;
        let a0 = 1.62 + (fi * 0.41).sin() * 0.34;
        let sweep = 0.28 + (fi * 0.73).cos().abs() * 0.36;
        let col = if i % 3 == 0 {
            "#E9D5FF"
        } else if i % 3 == 1 {
            "#BAE6FD"
        } else {
            "#F5D0FE"
        };
        let a = 0.16 + (i % 4) as f32 * 0.08;
        c.arc_grad(
            pole,
            rad,
            (a0, a0 + sweep),
            &[
                (0.0, Color::TRANSPARENT),
                (0.65, hexa(col, a * 0.55)),
                (1.0, hexa("#FFFFFF", a)),
            ],
            0.0020,
            24,
        );
    }

    // Crisp twinkling high-altitude starfield
    c.stars(0x4E8E_1A26, 38, 0.62, hexa("#F5F3FF", 0.72), 6);
    for &(sx, sy, sz, a) in &[
        (0.18_f32, 0.16, 0.0046, 0.86),
        (0.52, 0.14, 0.0042, 0.80),
        (0.84, 0.22, 0.0038, 0.76),
    ] {
        c.twinkle_star(sx, sy, sz, hex("#E9D5FF"), a);
    }

    // Translucent violet -> magenta -> aqua nebula aurora silk curtains
    const M1_T: &[f32] = &[-0.06, 0.56, 0.26, 0.20, 0.62, 0.50, 1.06, 0.28];
    const M1_B: &[f32] = &[1.06, 0.58, 0.64, 0.74, 0.28, 0.44, -0.06, 0.76];
    c.ribbon_grad(
        M1_T,
        M1_B,
        (0.0, 0.52),
        (1.0, 0.34),
        &[
            (0.0, Color::TRANSPARENT),
            (0.32, hexa("#7C3AED", 0.34)),
            (0.68, hexa("#D946EF", 0.26)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    const M2_T: &[f32] = &[-0.06, 0.34, 0.30, 0.54, 0.66, 0.18, 1.06, 0.28];
    const M2_B: &[f32] = &[1.06, 0.46, 0.66, 0.38, 0.30, 0.70, -0.06, 0.56];
    c.ribbon_grad(
        M2_T,
        M2_B,
        (0.0, 0.38),
        (1.0, 0.28),
        &[
            (0.0, Color::TRANSPARENT),
            (0.38, hexa("#A78BFA", 0.34)),
            (0.72, hexa("#E879F9", 0.28)),
            (0.90, hexa("#2DD4BF", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.cubic_stroke_grad(
        M2_T,
        (0.0, 0.34),
        (1.0, 0.24),
        &[
            (0.0, Color::TRANSPARENT),
            (0.42, hexa("#F5D0FE", 0.64)),
            (0.76, hexa("#99F6E4", 0.50)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0038,
    );

    // Subtle horizon indigo mist separating sky from alpine ridges
    c.ell_grad(
        0.50,
        0.66,
        0.64,
        0.095,
        &[
            (0.0, hexa("#A78BFA", 0.24)),
            (0.55, hexa("#6366F1", 0.12)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Layered alpine observatory ridges
    const FAR_ALPINE: &[f32] = &[
        -0.02, 0.74, 0.10, 0.61, 0.22, 0.67, 0.34, 0.56, 0.46, 0.64, 0.58, 0.59, 0.71, 0.64, 0.84,
        0.55, 0.94, 0.62, 1.02, 0.59,
    ];
    c.ridge(FAR_ALPINE, 0.55, hex("#1D1742"), hex("#0B081F"));
    c.poly_stroke_grad(
        FAR_ALPINE,
        (0.0, 0.58),
        (1.0, 0.58),
        &[
            (0.0, hexa("#818CF8", 0.14)),
            (0.46, hexa("#E879F9", 0.42)),
            (0.84, hexa("#99F6E4", 0.36)),
            (1.0, hexa("#818CF8", 0.12)),
        ],
        0.0018,
    );

    // Iconic miniature alpine astronomical observatory dome perched on the right crest
    draw_observatory_dome(c, 0.84, 0.552);

    const NEAR_ALPINE: &[f32] = &[
        -0.02, 0.76, 0.14, 0.68, 0.32, 0.73, 0.52, 0.67, 0.68, 0.73, 0.86, 0.66, 1.02, 0.71,
    ];
    c.ridge(NEAR_ALPINE, 0.66, hex("#0A081A"), hex("#04030A"));
}

fn draw_observatory_dome(c: &SceneCtx<'_, '_>, cx: f32, base_y: f32) {
    let col = hex("#09071A");
    let (px, py) = c.pt(cx, base_y);
    let r = (c.r.h * 0.036).max(3.6);
    c.glow_abs(px, py - r * 0.5, r * 3.0, r * 2.4, hexa("#C4B5FD", 0.20));
    c.rrect(px - r * 0.92, py - r * 0.42, r * 1.84, r * 0.85, 1.0, col);
    c.p.fill_circle(px, py - r * 0.42, r * 0.88, col);
    // Crisp moonlight rim arc across top of observatory dome
    c.arc_grad(
        (cx, base_y - 0.015),
        0.020,
        (-2.2, -0.6),
        &[(0.0, hexa("#E9D5FF", 0.58)), (1.0, Color::TRANSPARENT)],
        0.0016,
        12,
    );
    // Subtle warm amber/ruby beacon dot inside telescope aperture
    let (bx, by) = c.pt(cx + 0.008, base_y - 0.026);
    c.glow_abs(bx, by, r * 0.85, r * 0.85, hexa("#FB7185", 0.48));
    c.p.fill_circle(bx, by, (r * 0.14).max(0.7), hex("#FFE4E6"));
}
