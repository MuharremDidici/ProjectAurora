use aurora_core::Color;

use crate::wallpaper_scenes::{hex, hexa, stops, SceneCtx};
use crate::RectF;

type RidgeSpec = ((f32, f32), (f32, f32), &'static str, &'static str, f32);

/// **Bakır Atölye (`AmberAtelier`)**: Dieter Rams / Tadao Ando matte architectural basalt
/// planes illuminated by a refined diagonal warm amber-copper light beam with crisp stone rim
/// edges and a subtle brushed-brass architectural reveal.
pub(crate) fn draw_amber_atelier(c: &SceneCtx<'_, '_>) {
    c.sky3(["#0A0807", "#14100D", "#0E0B09"], 0.55);

    // Left stepped matte basalt architectural walls (rich tonal depth)
    c.poly_grad(
        &[0.0, 0.0, 0.22, 0.0, 0.22, 0.79, 0.0, 0.81],
        (0.0, 0.0),
        (0.22, 0.78),
        &[(0.0, hex("#211A15")), (1.0, hex("#130F0C"))],
    );
    c.poly_grad(
        &[0.22, 0.0, 0.44, 0.0, 0.44, 0.74, 0.22, 0.79],
        (0.22, 0.0),
        (0.44, 0.76),
        &[(0.0, hex("#19130F")), (1.0, hex("#0F0B09"))],
    );
    c.line((0.22, 0.0), (0.22, 0.79), hexa("#050403", 0.72), 0.004);
    c.line((0.223, 0.0), (0.223, 0.79), hexa("#FDE68A", 0.08), 0.002);

    // Upper-right cantilevered stone slab + crisp cast shadow
    c.poly_grad(
        &[0.44, 0.0, 1.0, 0.0, 1.0, 0.34, 0.44, 0.46],
        (0.44, 0.0),
        (1.0, 0.38),
        &[(0.0, hex("#281F19")), (1.0, hex("#17120E"))],
    );
    c.poly_grad(
        &[0.44, 0.46, 1.0, 0.34, 1.0, 0.48, 0.44, 0.58],
        (0.72, 0.36),
        (0.72, 0.56),
        &[(0.0, hexa("#050403", 0.76)), (1.0, Color::TRANSPARENT)],
    );
    c.poly_grad(
        &[0.0, 0.78, 0.44, 0.72, 1.0, 0.76, 1.0, 1.0, 0.0, 1.0],
        (0.50, 0.72),
        (0.50, 1.0),
        &[(0.0, hex("#231A14")), (1.0, hex("#0C0907"))],
    );
    c.line((0.44, 0.0), (0.44, 0.72), hexa("#050403", 0.85), 0.005);
    c.line((0.444, 0.0), (0.444, 0.72), hexa("#FDE68A", 0.14), 0.002);
    c.line((0.44, 0.46), (1.0, 0.34), hexa("#FDE68A", 0.12), 0.0025);
    c.line((0.0, 0.78), (0.44, 0.72), hexa("#FFFFFF", 0.08), 0.0025);
    c.line((0.44, 0.72), (1.0, 0.76), hexa("#FFFFFF", 0.07), 0.0025);

    // Refined diagonal warm amber-copper sunlight wedge
    c.poly_grad(
        &[0.64, -0.04, 1.06, -0.04, 1.06, 0.24, 0.58, 1.02, 0.04, 1.02],
        (0.88, 0.04),
        (0.24, 0.94),
        &[
            (0.0, hexa("#F97316", 0.24)),
            (0.52, hexa("#EA580C", 0.13)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.poly_grad(
        &[0.74, -0.04, 1.02, -0.04, 0.46, 0.90, 0.18, 0.84],
        (0.88, 0.0),
        (0.30, 0.88),
        &[
            (0.0, hexa("#FEF3C7", 0.50)),
            (0.28, hexa("#FBBF24", 0.35)),
            (0.66, hexa("#F97316", 0.19)),
            (1.0, hexa("#C2410C", 0.02)),
        ],
    );
    c.line_grad(
        (0.74, 0.0),
        (0.18, 0.84),
        &[
            (0.0, hexa("#FFFBEB", 0.88)),
            (0.42, hexa("#FBBF24", 0.60)),
            (0.82, hexa("#F97316", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0055,
    );
    c.line_grad(
        (1.0, 0.0),
        (0.46, 0.90),
        &[
            (0.0, hexa("#FDE68A", 0.45)),
            (0.60, hexa("#F97316", 0.18)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0032,
    );
    c.line_grad(
        (0.442, 0.34),
        (0.442, 0.72),
        &[
            (0.0, Color::TRANSPARENT),
            (0.35, hexa("#FDE68A", 0.92)),
            (0.75, hexa("#F97316", 0.65)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0058,
    );

    c.ell_grad(
        0.34,
        0.82,
        0.30,
        0.13,
        &[
            (0.0, hexa("#FDE68A", 0.32)),
            (0.42, hexa("#F97316", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.84,
        0.08,
        0.28,
        0.22,
        &[
            (0.0, hexa("#FEF3C7", 0.38)),
            (0.55, hexa("#F97316", 0.16)),
            (1.0, Color::TRANSPARENT),
        ],
    );
}

/// **Kobalt Prizma (`CobaltPrism`)**: Modern optical crystal refraction — deep midnight
/// sapphire field crossed by 5 sleek angled translucent frosted-glass prism facets catching
/// luminous cyan-blue & periwinkle Snell caustic highlights along sharp glass ridges.
pub(crate) fn draw_cobalt_prism(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#040814", "#091633", "#10244D", "#060D1E"],
        [0.36, 0.72, 1.0],
    );
    c.ell_grad(
        0.46,
        0.44,
        0.46,
        0.44,
        &[
            (0.0, hexa("#0284C7", 0.32)),
            (0.50, hexa("#4F46E5", 0.17)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    c.poly_grad(
        &[-0.04, 0.30, 0.38, -0.04, 0.62, 1.04, 0.12, 1.04],
        (0.18, 0.04),
        (0.44, 0.96),
        &[
            (0.0, hexa("#1E3A8A", 0.46)),
            (0.55, hexa("#1D4ED8", 0.24)),
            (1.0, hexa("#09142C", 0.14)),
        ],
    );
    c.poly_grad(
        &[0.14, -0.04, 0.48, -0.04, 0.86, 1.04, 0.44, 1.04],
        (0.28, 0.0),
        (0.68, 1.0),
        &[
            (0.0, hexa("#38BDF8", 0.36)),
            (0.42, hexa("#2563EB", 0.32)),
            (0.82, hexa("#1E3A8A", 0.18)),
            (1.0, hexa("#081226", 0.06)),
        ],
    );
    c.poly_grad(
        &[0.64, -0.04, 1.04, -0.04, 0.50, 1.04, 0.16, 1.04],
        (0.84, 0.0),
        (0.32, 1.0),
        &[
            (0.0, hexa("#818CF8", 0.34)),
            (0.48, hexa("#38BDF8", 0.24)),
            (1.0, hexa("#1E1B4B", 0.10)),
        ],
    );
    c.poly_grad(
        &[0.48, 0.11, 0.71, 0.43, 0.46, 0.77, 0.27, 0.45],
        (0.32, 0.18),
        (0.66, 0.72),
        &[
            (0.0, hexa("#BAE6FD", 0.46)),
            (0.36, hexa("#38BDF8", 0.34)),
            (0.72, hexa("#818CF8", 0.28)),
            (1.0, hexa("#1E3A8A", 0.18)),
        ],
    );
    c.poly_grad(
        &[0.82, -0.04, 0.96, -0.04, 0.74, 1.04, 0.62, 1.04],
        (0.90, 0.0),
        (0.68, 1.0),
        &[
            (0.0, hexa("#7DD3FC", 0.30)),
            (0.50, hexa("#38BDF8", 0.15)),
            (1.0, hexa("#0B1630", 0.06)),
        ],
    );

    const RIDGES: &[RidgeSpec] = &[
        ((0.48, 0.11), (0.27, 0.45), "#E0F2FE", "#38BDF8", 0.0062),
        ((0.48, 0.11), (0.71, 0.43), "#F0F9FF", "#818CF8", 0.0052),
        ((0.71, 0.43), (0.46, 0.77), "#7DD3FC", "#6366F1", 0.0040),
        ((0.27, 0.45), (0.46, 0.77), "#38BDF8", "#1D4ED8", 0.0040),
        ((0.64, 0.0), (0.18, 0.96), "#C7D2FE", "#38BDF8", 0.0042),
        ((0.15, 0.0), (0.46, 0.98), "#BAE6FD", "#2563EB", 0.0038),
        ((0.82, 0.0), (0.62, 0.98), "#E0F2FE", "#38BDF8", 0.0034),
    ];
    for &(a, b, c1, c2, wf) in RIDGES {
        c.line_grad(
            a,
            b,
            &[
                (0.0, hexa(c1, 0.12)),
                (0.45, hexa(c1, 0.88)),
                (0.80, hexa(c2, 0.46)),
                (1.0, hexa(c2, 0.05)),
            ],
            wf,
        );
    }

    c.ell_grad(
        0.48,
        0.11,
        0.10,
        0.10,
        &[
            (0.0, hexa("#F0F9FF", 0.56)),
            (0.42, hexa("#7DD3FC", 0.28)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.27,
        0.45,
        0.11,
        0.12,
        &[
            (0.0, hexa("#E0F2FE", 0.46)),
            (0.45, hexa("#38BDF8", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.71,
        0.43,
        0.10,
        0.11,
        &[
            (0.0, hexa("#E0E7FF", 0.44)),
            (0.45, hexa("#818CF8", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
}

/// **Adaçayı Pavyon (`SagePavilion`)**: Serene Japandi minimalist sanctuary — misty sage-jade
/// twilight, a luminous warm lantern-cream architectural circular moon-gate arch framing subtle
/// distant jade hills behind layered botanical-mist banks and a still reflection pool.
pub(crate) fn draw_sage_pavilion(c: &SceneCtx<'_, '_>) {
    let hy = c.r.y + c.r.h * 0.66;
    let sky_r = RectF::new(c.r.x, c.r.y, c.r.w, c.r.h * 0.675);
    c.grad_rect(
        sky_r,
        true,
        &stops(
            ["#07120E", "#122920", "#1E4234", "#2A5645"],
            [0.0, 0.36, 0.72, 1.0],
        ),
    );

    let (gx, gy) = c.pt(0.50, 0.415);
    let gr = c.r.h * 0.215;
    c.glow_abs(gx, gy, gr * 3.4, gr * 2.6, hexa("#FDE68A", 0.24));
    c.glow_abs(gx, gy, gr * 1.9, gr * 1.8, hexa("#FEF3C7", 0.32));

    // Distant serene jade mountain hills spanning across the twilight horizon
    const FAR_RIDGE: &[f32] = &[
        -0.02, 0.50, 0.14, 0.41, 0.30, 0.51, 0.50, 0.46, 0.70, 0.51, 0.86, 0.40, 1.02, 0.49,
    ];
    c.ridge(FAR_RIDGE, 0.40, hex("#19382C"), hex("#0D2119"));

    // Architectural minimalist moon-gate: luminous lantern-cream portal + slim floating ring arch
    let moon_st = stops(
        ["#FFFDF5", "#FEF3C7", "#EAD9AE", "#D4C193"],
        [0.0, 0.50, 0.84, 1.0],
    );
    c.rdisc((gx, gy), gr, (gx, gy - gr * 0.15), gr * 1.15, &moon_st);

    // Subtle soft jade mountain silhouette glimpsed through the lower moon-gate opening
    let clip_r = RectF::new(gx - gr, gy - gr, gr * 2.0, gr * 2.0);
    let clipped = c.p.push_rounded_clip(clip_r, gr);
    const INNER_HILL: &[f32] = &[0.32, 0.56, 0.44, 0.47, 0.56, 0.54, 0.68, 0.49];
    c.cubic_area(INNER_HILL, hexa("#2B5946", 0.52), hexa("#18362A", 0.72));
    if clipped {
        c.p.pop_rounded_clip();
    }

    // Crisp architectural matte-stone circular moon-gate frame & slender cantilevered pavilion eaves
    c.p.stroke_circle(
        gx,
        gy,
        gr + (c.r.h * 0.011).max(1.2),
        hex("#0B1A14"),
        (c.r.h * 0.024).max(2.6),
        false,
    );
    c.p.stroke_circle(
        gx,
        gy,
        gr,
        hexa("#FDE68A", 0.54),
        (c.r.h * 0.0045).max(0.8),
        false,
    );
    c.p.stroke_circle(
        gx,
        gy,
        gr + (c.r.h * 0.022).max(2.4),
        hexa("#6EE7B7", 0.24),
        (c.r.h * 0.0038).max(0.7),
        false,
    );
    // Floating ultra-thin horizontal pavilion roof beam & twin slim architectural side pillars
    let eave_y = gy - gr - c.r.h * 0.042;
    c.rrect(
        gx - gr * 1.75,
        eave_y,
        gr * 3.50,
        (c.r.h * 0.016).max(1.8),
        (c.r.h * 0.007).max(0.9),
        hex("#0A1712"),
    );
    c.ln(
        (gx - gr * 1.70, eave_y),
        (gx + gr * 1.70, eave_y),
        hexa("#A7F3D0", 0.34),
        (c.r.h * 0.0036).max(0.7),
    );
    let pil_w = (c.r.h * 0.013).max(1.5);
    for side in [-1.0_f32, 1.0] {
        let px = gx + side * gr * 1.32 - pil_w * 0.5;
        c.rrect(
            px,
            eave_y + c.r.h * 0.012,
            pil_w,
            hy - eave_y,
            0.5,
            hex("#0A1712"),
        );
    }

    // Calm layered botanical-mist foreground banks framing left & right of threshold
    const BANK_L: &[f32] = &[-0.02, 0.54, 0.14, 0.52, 0.28, 0.61, 0.43, 0.665];
    const BANK_R: &[f32] = &[0.57, 0.665, 0.72, 0.61, 0.86, 0.52, 1.02, 0.54];
    c.cubic_area(BANK_L, hex("#112820"), hex("#07120E"));
    c.cubic_area(BANK_R, hex("#112820"), hex("#07120E"));
    c.cubic_stroke(BANK_L, hexa("#34D399", 0.26), 0.004);
    c.cubic_stroke(BANK_R, hexa("#34D399", 0.26), 0.004);

    c.ell_grad(
        0.50,
        0.65,
        0.54,
        0.056,
        &[
            (0.0, hexa("#FEF3C7", 0.22)),
            (0.50, hexa("#6EE7B7", 0.13)),
            (1.0, Color::TRANSPARENT),
        ],
    );

    // Serene still reflection pool + warm diffused moon-gate shimmer
    let pool = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    c.grad_rect(
        pool,
        true,
        &stops(["#132E24", "#0B1C16", "#050E0B"], [0.0, 0.48, 1.0]),
    );
    c.p.push_clip(pool);
    c.ell_grad(
        0.50,
        0.74,
        0.18,
        0.18,
        &[
            (0.0, hexa("#FEF3C7", 0.36)),
            (0.55, hexa("#FDE68A", 0.14)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    let rh = (c.r.h * 0.0062).max(0.85);
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let y = hy + c.r.h * (0.022 + t * 0.22);
        let w = gr * (1.72 - t * 0.64) * (0.84 + 0.16 * (i as f32 * 2.1).cos().abs());
        let col = hex("#FEF3C7").lerp(hex("#34D399"), t * 0.52);
        c.rrect(
            gx - w * 0.5,
            y,
            w,
            rh,
            rh * 0.5,
            col.with_alpha(0.46 - t * 0.30),
        );
    }
    c.p.pop_clip();
    c.line_grad(
        (0.0, 0.66),
        (1.0, 0.66),
        &[
            (0.0, hexa("#34D399", 0.14)),
            (0.50, hexa("#FEF3C7", 0.60)),
            (1.0, hexa("#34D399", 0.14)),
        ],
        0.004,
    );
}
