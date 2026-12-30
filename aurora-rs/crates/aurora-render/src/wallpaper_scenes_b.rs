use aurora_core::Color;

use crate::wallpaper_scenes::{hex, hexa, stops, SceneCtx};
use crate::RectF;

type RidgeSpec = ((f32, f32), (f32, f32), &'static str, &'static str, f32);

/// **Bakır Atölye (`AmberAtelier`)**: Dieter Rams / Leica architectural studio — fluted
/// basalt glass ribs catching grazing amber-copper light, cantilevered stone planes with warm
/// falloff shadows, angled volumetric god-rays, floating dust motes, and brass hairline edges.
pub(crate) fn draw_amber_atelier(c: &SceneCtx<'_, '_>) {
    c.sky3(["#060403", "#110C09", "#090705"], 0.56);

    // Subtle warm studio radial falloff centering drama on the fluted glass wall
    c.ell_grad(
        0.54,
        0.48,
        0.58,
        0.54,
        &[
            (0.0, hexa("#7C2D12", 0.20)),
            (0.55, hexa("#29170D", 0.14)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Left architectural gallery wall with cylindrical fluted basalt glass ribs
    let flute_count = 14usize;
    let flute_start = 0.0_f32;
    let flute_end = 0.445_f32;
    let flute_w = (flute_end - flute_start) / flute_count as f32;
    for i in 0..flute_count {
        let fx = flute_start + i as f32 * flute_w;
        let t = i as f32 / flute_count as f32;
        let x0 = c.r.x + c.r.w * fx;
        let w = c.r.w * flute_w;
        let h = c.r.h * 0.785;
        let lit = (0.35 + t * 0.65).clamp(0.0, 1.0);
        let dark = hex("#0C0907").lerp(hex("#1B140E"), lit * 0.5);
        let mid = hex("#18120D").lerp(hex("#3B2516"), lit * 0.65);
        let rim = hex("#2E231B").lerp(hex("#B45309"), lit * 0.52);
        c.grad_rect(
            RectF::new(x0, c.r.y, w, h),
            false,
            &[(0.0, dark), (0.38, mid), (0.76, rim), (1.0, dark)],
        );
        // Whisper vertical brass catchlight inside each flute rib
        c.line(
            (fx + flute_w * 0.74, 0.0),
            (fx + flute_w * 0.74, 0.75),
            hexa("#FDE68A", 0.04 + t * 0.10),
            0.0014,
        );
    }

    // Soft warm amber refraction gradient cast diagonally across the fluted glass
    c.poly_grad(
        &[0.14, 0.0, 0.445, 0.0, 0.445, 0.75, 0.0, 0.80],
        (0.44, 0.22),
        (0.04, 0.72),
        &[
            (0.0, hexa("#F59E0B", 0.20)),
            (0.48, hexa("#B45309", 0.10)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Architectural dividing vertical seam + brushed-brass Leica reveal line
    c.line((0.445, 0.0), (0.445, 0.74), hexa("#030201", 0.90), 0.006);
    c.line_grad(
        (0.449, 0.0),
        (0.449, 0.74),
        &[
            (0.0, hexa("#FDE68A", 0.16)),
            (0.42, hexa("#FFFBEB", 0.94)),
            (0.76, hexa("#F59E0B", 0.68)),
            (1.0, hexa("#92400E", 0.10)),
        ],
        0.0036,
    );

    // Upper-right cantilevered basalt slab & deep studio cast shadow
    c.poly_grad(
        &[0.445, 0.0, 1.02, 0.0, 1.02, 0.30, 0.445, 0.44],
        (0.45, 0.0),
        (1.0, 0.32),
        &[(0.0, hex("#2A2019")), (1.0, hex("#120D0A"))],
    );
    c.poly_grad(
        &[0.445, 0.44, 1.02, 0.30, 1.02, 0.48, 0.445, 0.60],
        (0.72, 0.32),
        (0.72, 0.56),
        &[(0.0, hexa("#030201", 0.80)), (1.0, Color::TRANSPARENT)],
    );
    c.line_grad(
        (0.445, 0.44),
        (1.0, 0.30),
        &[
            (0.0, hexa("#FDE68A", 0.52)),
            (0.55, hexa("#D97706", 0.22)),
            (1.0, hexa("#78350F", 0.05)),
        ],
        0.0022,
    );

    // Studio floor slab + soft specular bounce from the god-ray
    c.poly_grad(
        &[
            -0.02, 0.78, 0.445, 0.72, 1.02, 0.76, 1.02, 1.02, -0.02, 1.02,
        ],
        (0.50, 0.72),
        (0.50, 1.0),
        &[
            (0.0, hex("#211812")),
            (0.55, hex("#120D0A")),
            (1.0, hex("#080605")),
        ],
    );
    c.line_grad(
        (0.0, 0.78),
        (0.445, 0.72),
        &[(0.0, hexa("#F59E0B", 0.05)), (1.0, hexa("#FEF3C7", 0.36))],
        0.0020,
    );
    c.line_grad(
        (0.445, 0.72),
        (1.0, 0.76),
        &[(0.0, hexa("#FEF3C7", 0.32)), (1.0, hexa("#F59E0B", 0.04))],
        0.0020,
    );

    // Multi-layered angled volumetric amber/copper god-rays streaming from upper-right
    c.poly_grad(
        &[
            0.58, -0.04, 1.06, -0.04, 1.06, 0.30, 0.58, 1.02, -0.02, 1.02,
        ],
        (0.90, 0.02),
        (0.22, 0.94),
        &[
            (0.0, hexa("#F97316", 0.28)),
            (0.44, hexa("#EA580C", 0.14)),
            (0.82, hexa("#9A3412", 0.04)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.poly_grad(
        &[0.72, -0.04, 1.04, -0.04, 0.48, 0.92, 0.16, 0.85],
        (0.90, 0.0),
        (0.30, 0.88),
        &[
            (0.0, hexa("#FFFBEB", 0.54)),
            (0.26, hexa("#FBBF24", 0.38)),
            (0.62, hexa("#F97316", 0.20)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    // Secondary crisp slender shaft inside the main beam
    c.poly_grad(
        &[0.82, -0.04, 0.92, -0.04, 0.42, 0.86, 0.29, 0.82],
        (0.87, 0.0),
        (0.34, 0.84),
        &[
            (0.0, hexa("#FFFFFF", 0.32)),
            (0.45, hexa("#FDE68A", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Crisp hairline brass catchlights along light beam boundaries (soft falloff into floor)
    c.line_grad(
        (0.72, 0.0),
        (0.16, 0.84),
        &[
            (0.0, hexa("#FFFBEB", 0.82)),
            (0.38, hexa("#FBBF24", 0.48)),
            (0.74, hexa("#EA580C", 0.12)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0034,
    );
    c.line_grad(
        (1.0, 0.0),
        (0.48, 0.92),
        &[
            (0.0, hexa("#FDE68A", 0.42)),
            (0.58, hexa("#F97316", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0024,
    );

    // Warm bounce pool on floor + soft radiant aperture source upper-right
    c.ell_grad(
        0.34,
        0.81,
        0.34,
        0.14,
        &[
            (0.0, hexa("#FEF3C7", 0.34)),
            (0.42, hexa("#F97316", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.86,
        0.06,
        0.32,
        0.24,
        &[
            (0.0, hexa("#FFFBEB", 0.48)),
            (0.48, hexa("#F59E0B", 0.20)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Subtle sunlit micro-dust motes drifting inside the volumetric amber beam
    for &(mx, my, r_f, a) in &[
        (0.68_f32, 0.24, 0.0038, 0.62),
        (0.58, 0.36, 0.0028, 0.48),
        (0.52, 0.48, 0.0042, 0.56),
        (0.44, 0.58, 0.0026, 0.42),
        (0.75, 0.16, 0.0030, 0.58),
        (0.38, 0.66, 0.0034, 0.44),
        (0.62, 0.29, 0.0022, 0.40),
    ] {
        let (px, py) = c.pt(mx, my);
        let rad = (c.r.h * r_f).max(0.65);
        c.glow_abs(px, py, rad * 3.0, rad * 3.0, hexa("#FDE68A", a * 0.36));
        c.p.fill_circle(px, py, rad, hexa("#FFFBEB", a));
    }
}

/// **Kobalt Prizma (`CobaltPrism`)**: Multi-faceted refractive sapphire glass dispersion
/// planes with prismatic chromatic caustics (cyan / sapphire / amethyst spectral edges),
/// optical apex glint flares, and soft depth-of-field bokeh orbs.
pub(crate) fn draw_cobalt_prism(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#020612", "#071430", "#0D204C", "#040A19"],
        [0.36, 0.72, 1.0],
    );

    // Deep atmospheric sapphire & amethyst refraction bloom behind crystals
    c.ell_grad(
        0.48,
        0.44,
        0.52,
        0.48,
        &[
            (0.0, hexa("#0284C7", 0.36)),
            (0.44, hexa("#4F46E5", 0.22)),
            (0.78, hexa("#7E22CE", 0.10)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.74,
        0.24,
        0.38,
        0.36,
        &[(0.0, hexa("#818CF8", 0.22)), (1.0, Color::TRANSPARENT)],
    );

    // Soft caustic dispersion fan rays cast downward-right from the central crystal
    c.poly_grad(
        &[0.50, 0.32, 0.94, 0.74, 0.74, 1.02, 0.44, 0.56],
        (0.50, 0.32),
        (0.84, 0.88),
        &[
            (0.0, hexa("#67E8F9", 0.22)),
            (0.45, hexa("#38BDF8", 0.12)),
            (0.78, hexa("#A78BFA", 0.08)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Background angled frosted glass slabs
    c.poly_grad(
        &[-0.04, 0.34, 0.38, -0.04, 0.60, 1.04, 0.08, 1.04],
        (0.18, 0.04),
        (0.40, 0.96),
        &[
            (0.0, hexa("#1E3A8A", 0.50)),
            (0.55, hexa("#1D4ED8", 0.24)),
            (1.0, hexa("#060F24", 0.14)),
        ],
    );
    c.poly_grad(
        &[0.14, -0.04, 0.46, -0.04, 0.84, 1.04, 0.44, 1.04],
        (0.28, 0.0),
        (0.66, 1.0),
        &[
            (0.0, hexa("#38BDF8", 0.36)),
            (0.44, hexa("#2563EB", 0.30)),
            (0.82, hexa("#312E81", 0.18)),
            (1.0, hexa("#050C1C", 0.08)),
        ],
    );
    c.poly_grad(
        &[0.64, -0.04, 1.04, -0.04, 0.54, 1.04, 0.18, 1.04],
        (0.84, 0.0),
        (0.32, 1.0),
        &[
            (0.0, hexa("#A855F7", 0.24)),
            (0.38, hexa("#818CF8", 0.28)),
            (0.72, hexa("#38BDF8", 0.22)),
            (1.0, hexa("#1E1B4B", 0.10)),
        ],
    );

    // Hero asymmetric multi-faceted sapphire prism assembly (left facet, crown, right facet)
    c.poly_grad(
        &[0.49, 0.10, 0.43, 0.52, 0.24, 0.47],
        (0.48, 0.14),
        (0.24, 0.50),
        &[
            (0.0, hexa("#E0F2FE", 0.54)),
            (0.45, hexa("#38BDF8", 0.40)),
            (1.0, hexa("#1E3A8A", 0.24)),
        ],
    );
    c.poly_grad(
        &[0.49, 0.10, 0.72, 0.42, 0.43, 0.52],
        (0.49, 0.12),
        (0.68, 0.46),
        &[
            (0.0, hexa("#F0F9FF", 0.48)),
            (0.44, hexa("#818CF8", 0.34)),
            (1.0, hexa("#312E81", 0.26)),
        ],
    );
    c.poly_grad(
        &[0.24, 0.47, 0.43, 0.52, 0.48, 0.80],
        (0.26, 0.48),
        (0.48, 0.78),
        &[
            (0.0, hexa("#22D3EE", 0.36)),
            (0.55, hexa("#2563EB", 0.26)),
            (1.0, hexa("#0F172A", 0.18)),
        ],
    );
    c.poly_grad(
        &[0.43, 0.52, 0.72, 0.42, 0.48, 0.80],
        (0.68, 0.42),
        (0.48, 0.78),
        &[
            (0.0, hexa("#C084FC", 0.32)),
            (0.52, hexa("#4F46E5", 0.28)),
            (1.0, hexa("#0E1D45", 0.18)),
        ],
    );

    // Secondary slender foreground refraction shard right
    c.poly_grad(
        &[0.82, -0.04, 0.94, -0.04, 0.72, 1.04, 0.60, 1.04],
        (0.88, 0.0),
        (0.66, 1.0),
        &[
            (0.0, hexa("#67E8F9", 0.30)),
            (0.48, hexa("#38BDF8", 0.14)),
            (1.0, hexa("#6366F1", 0.06)),
        ],
    );

    // Prismatic chromatic caustic ridge splits (offset cyan / pure white / amethyst edges)
    const RIDGES: &[RidgeSpec] = &[
        ((0.49, 0.10), (0.24, 0.47), "#67E8F9", "#38BDF8", 0.0044),
        ((0.49, 0.10), (0.72, 0.42), "#F0F9FF", "#C084FC", 0.0040),
        ((0.49, 0.10), (0.43, 0.52), "#FFFFFF", "#7DD3FC", 0.0032),
        ((0.24, 0.47), (0.48, 0.80), "#22D3EE", "#2563EB", 0.0034),
        ((0.72, 0.42), (0.48, 0.80), "#C084FC", "#4F46E5", 0.0034),
        ((0.24, 0.47), (0.43, 0.52), "#BAE6FD", "#67E8F9", 0.0024),
        ((0.43, 0.52), (0.72, 0.42), "#E9D5FF", "#818CF8", 0.0024),
        ((0.64, 0.0), (0.18, 0.98), "#C7D2FE", "#38BDF8", 0.0030),
        ((0.15, 0.0), (0.45, 0.98), "#67E8F9", "#1D4ED8", 0.0028),
        ((0.82, 0.0), (0.60, 0.98), "#E0F2FE", "#38BDF8", 0.0024),
    ];
    for &(a, b, c1, c2, wf) in RIDGES {
        // Chromatic spectral ghost offset (subtle cyan / amethyst fringe)
        c.line_grad(
            (a.0 - 0.002, a.1),
            (b.0 - 0.002, b.1),
            &[
                (0.0, Color::TRANSPARENT),
                (0.5, hexa("#22D3EE", 0.36)),
                (1.0, Color::TRANSPARENT),
            ],
            wf * 0.85,
        );
        c.line_grad(
            (a.0 + 0.002, a.1),
            (b.0 + 0.002, b.1),
            &[
                (0.0, Color::TRANSPARENT),
                (0.5, hexa("#C084FC", 0.34)),
                (1.0, Color::TRANSPARENT),
            ],
            wf * 0.85,
        );
        c.line_grad(
            a,
            b,
            &[
                (0.0, hexa(c1, 0.14)),
                (0.46, hexa(c1, 0.94)),
                (0.80, hexa(c2, 0.46)),
                (1.0, Color::TRANSPARENT),
            ],
            wf,
        );
    }

    // Soft depth-of-field bokeh orbs floating in optical space
    for &(bx, by, r_f, col, a) in &[
        (0.14_f32, 0.28, 0.068, "#38BDF8", 0.12),
        (0.22, 0.66, 0.042, "#818CF8", 0.14),
        (0.82, 0.56, 0.076, "#A855F7", 0.11),
        (0.76, 0.18, 0.036, "#67E8F9", 0.16),
        (0.62, 0.72, 0.048, "#38BDF8", 0.12),
        (0.36, 0.22, 0.028, "#E0E7FF", 0.14),
    ] {
        let (px, py) = c.pt(bx, by);
        let rad = c.r.h * r_f;
        c.glow_abs(px, py, rad, rad, hexa(col, a));
        c.p.stroke_circle(px, py, rad * 0.82, hexa(col, a * 0.90), 0.7, false);
    }

    // Crisp vertex star glints at primary prism apices
    c.twinkle_star(0.49, 0.10, 0.0085, hex("#F0F9FF"), 0.88);
    c.twinkle_star(0.24, 0.47, 0.0068, hex("#67E8F9"), 0.76);
    c.twinkle_star(0.72, 0.42, 0.0068, hex("#E9D5FF"), 0.74);
    c.twinkle_star(0.43, 0.52, 0.0052, hex("#FFFFFF"), 0.68);
}

/// **Adaçayı Pavyon (`SagePavilion`)**: Misty Kyoto sanctuary — luminous jade-ivory moonrise
/// with atmospheric halo behind 3 layered misty mountain silhouettes, graceful upward-curved
/// torii / pavilion silhouette with glowing warm paper lantern dot, and concentric water ripples.
pub(crate) fn draw_sage_pavilion(c: &SceneCtx<'_, '_>) {
    let hy = c.r.y + c.r.h * 0.66;
    let sky_r = RectF::new(c.r.x, c.r.y, c.r.w, c.r.h * 0.675);
    c.grad_rect(
        sky_r,
        true,
        &stops(
            ["#040D0A", "#0C211A", "#17382B", "#265140"],
            [0.0, 0.34, 0.72, 1.0],
        ),
    );
    // Faint serene Kyoto twilight stars overhead
    c.stars(0x5A6E_0904, 18, 0.34, hexa("#D1FAE5", 0.46), 7);

    // Luminous jade-ivory moonrise with soft multi-layer atmospheric halo (zero harsh ring!)
    let (mx, my) = c.pt(0.50, 0.295);
    let mr = c.r.h * 0.126;
    c.glow_abs(mx, my, mr * 4.8, mr * 4.0, hexa("#6EE7B7", 0.17));
    c.glow_abs(mx, my, mr * 2.8, mr * 2.6, hexa("#FEF3C7", 0.22));
    c.glow_abs(mx, my, mr * 1.7, mr * 1.7, hexa("#FFFBEB", 0.30));
    let moon_st = stops(
        ["#FFFDF7", "#FEF9E3", "#E9FBF2", "#CBEFDE"],
        [0.0, 0.48, 0.82, 1.0],
    );
    c.rdisc(
        (mx, my),
        mr,
        (mx - mr * 0.12, my - mr * 0.18),
        mr * 1.18,
        &moon_st,
    );
    // Whisper mist veil drifting across the lower moon horizon for atmospheric depth
    c.ell_grad(
        0.50,
        0.415,
        0.46,
        0.055,
        &[(0.0, hexa("#D1FAE5", 0.18)), (1.0, Color::TRANSPARENT)],
    );

    // 3 layered misty Kyoto mountain silhouettes + soft horizontal mist veils
    const M1: &[f32] = &[
        -0.02, 0.49, 0.12, 0.39, 0.28, 0.47, 0.46, 0.41, 0.66, 0.48, 0.84, 0.37, 1.02, 0.47,
    ];
    c.ridge(M1, 0.37, hex("#214B3B"), hex("#10271E"));
    c.ell_grad(
        0.50,
        0.50,
        0.62,
        0.075,
        &[(0.0, hexa("#D1FAE5", 0.18)), (1.0, Color::TRANSPARENT)],
    );

    const M2: &[f32] = &[
        -0.02, 0.56, 0.16, 0.47, 0.36, 0.55, 0.54, 0.49, 0.72, 0.56, 0.90, 0.46, 1.02, 0.54,
    ];
    c.ridge(M2, 0.46, hex("#132F25"), hex("#0A1B15"));
    c.ell_grad(
        0.50,
        0.585,
        0.58,
        0.068,
        &[
            (0.0, hexa("#FEF3C7", 0.14)),
            (0.45, hexa("#6EE7B7", 0.14)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Delicate moonlight-kissed rim highlight along mid ridges
    c.poly_stroke_grad(
        M2,
        (0.0, 0.50),
        (1.0, 0.50),
        &[
            (0.0, Color::TRANSPARENT),
            (0.48, hexa("#A7F3D0", 0.34)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0020,
    );

    // Foreground tranquil coastal banks framing the sanctuary lagoon
    const BANK_L: &[f32] = &[-0.02, 0.545, 0.15, 0.53, 0.28, 0.615, 0.41, 0.665];
    const BANK_R: &[f32] = &[0.59, 0.665, 0.72, 0.615, 0.85, 0.53, 1.02, 0.545];
    c.cubic_area(BANK_L, hex("#0C2019"), hex("#050D0A"));
    c.cubic_area(BANK_R, hex("#0C2019"), hex("#050D0A"));
    c.cubic_stroke(BANK_L, hexa("#34D399", 0.22), 0.0026);
    c.cubic_stroke(BANK_R, hexa("#34D399", 0.22), 0.0026);

    // Graceful Kyoto torii gate silhouette resting on the misty lagoon bank
    draw_torii_and_lantern(c, 0.50, 0.658);

    // Serene jade-emerald reflection pool with moon path, lantern glint & concentric ripples
    let pool = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    c.grad_rect(
        pool,
        true,
        &stops(["#133025", "#0A1B15", "#040C09"], [0.0, 0.48, 1.0]),
    );
    c.p.push_clip(pool);

    // Soft moonlit & lantern shimmer columns reflected into the water
    c.ell_grad(
        0.50,
        0.74,
        0.22,
        0.22,
        &[
            (0.0, hexa("#ECFDF5", 0.28)),
            (0.45, hexa("#6EE7B7", 0.14)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.50,
        0.72,
        0.048,
        0.13,
        &[
            (0.0, hexa("#FDBA74", 0.42)),
            (0.55, hexa("#F59E0B", 0.14)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Fine concentric elliptical water ripples expanding calmly from the moon reflection
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        c.ell_stroke(
            0.50,
            0.735,
            0.055 + t * 0.24,
            0.012 + t * 0.052,
            hexa("#A7F3D0", 0.22 * (1.0 - t * 0.62)),
            0.0020,
        );
    }
    // Delicate broken shimmer threads directly under moon & lantern
    for i in 0..14 {
        let t = i as f32 / 13.0;
        let y = hy + c.r.h * (0.018 + t * t * 0.26 + t * 0.02);
        let w =
            c.r.w * (0.05 + (1.0 - t * 0.45) * 0.09) * (0.68 + 0.32 * (i as f32 * 2.5).cos().abs());
        let h = (c.r.h * 0.0030).max(0.65);
        let col = hex("#FEF3C7").lerp(hex("#6EE7B7"), t * 0.58);
        c.rrect(
            mx - w * 0.5,
            y,
            w,
            h,
            h * 0.5,
            col.with_alpha(0.46 - t * 0.34),
        );
    }

    // Subtle dark reflection of the torii columns
    for side in [-1.0_f32, 1.0] {
        let (rx, _) = c.pt(0.50 + side * 0.088, 0.66);
        let rw = (c.r.w * 0.011).max(1.5);
        c.grad_rect(
            RectF::new(rx - rw * 0.5, hy, rw, c.r.h * 0.16),
            true,
            &[(0.0, hexa("#040C09", 0.66)), (1.0, Color::TRANSPARENT)],
        );
    }
    c.p.pop_clip();

    c.line_grad(
        (0.0, 0.66),
        (1.0, 0.66),
        &[
            (0.0, hexa("#34D399", 0.12)),
            (0.50, hexa("#ECFDF5", 0.56)),
            (1.0, hexa("#34D399", 0.12)),
        ],
        0.0032,
    );
}

fn draw_torii_and_lantern(c: &SceneCtx<'_, '_>, cx: f32, water_y: f32) {
    let col = hex("#06110D");
    let top_y = water_y - 0.195;
    let nuki_y = top_y + 0.044;

    // Tapered slightly inward-canting main pillars resting in stone shoreline footings
    for side in [-1.0_f32, 1.0] {
        let bx = cx + side * 0.088;
        let tx = cx + side * 0.080;
        c.poly(
            &[
                tx - 0.006,
                top_y + 0.006,
                tx + 0.006,
                top_y + 0.006,
                bx + 0.0075,
                water_y + 0.008,
                bx - 0.0075,
                water_y + 0.008,
            ],
            col,
        );
        // Subtle moonlit rim highlight along inner face
        c.line(
            (tx - side * 0.006, top_y + 0.015),
            (bx - side * 0.007, water_y - 0.004),
            hexa("#A7F3D0", 0.24),
            0.0014,
        );
    }

    // Center strut (gakuzuka) + lower tie beam (nuki)
    c.line((cx, top_y + 0.005), (cx, nuki_y), col, 0.012);
    let (nx, ny) = c.pt(cx - 0.122, nuki_y - 0.007);
    c.rrect(nx, ny, c.r.w * 0.244, (c.r.h * 0.014).max(1.8), 1.0, col);

    // Graceful upward-curved top lintel beam (kasagi)
    const KASAGI_T: &[f32] = &[0.342, 0.440, 0.420, 0.468, 0.580, 0.468, 0.658, 0.440];
    const KASAGI_B: &[f32] = &[0.652, 0.464, 0.576, 0.484, 0.424, 0.484, 0.348, 0.464];
    c.ribbon_grad(
        KASAGI_T,
        KASAGI_B,
        (0.50, 0.44),
        (0.50, 0.49),
        &[(0.0, hex("#081711")), (1.0, hex("#040B08"))],
    );
    c.cubic_stroke_grad(
        KASAGI_T,
        (0.35, 0.44),
        (0.65, 0.44),
        &[
            (0.0, Color::TRANSPARENT),
            (0.50, hexa("#ECFDF5", 0.44)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0022,
    );

    // Warm glowing paper lantern suspended softly beneath the torii lintel
    let lx = cx;
    let ly = nuki_y + 0.044;
    c.line((lx, nuki_y), (lx, ly - 0.010), col, 0.0018);
    let (px, py) = c.pt(lx, ly);
    let lr = (c.r.h * 0.014).max(2.0);
    c.glow_abs(px, py, lr * 5.2, lr * 4.6, hexa("#F59E0B", 0.34));
    c.glow_abs(px, py, lr * 2.4, lr * 2.4, hexa("#FDE68A", 0.62));
    c.p.fill_circle(px, py, lr * 0.85, hex("#FB923C"));
    c.p.fill_circle(px, py, lr * 0.44, hex("#FFFBEB"));
}
