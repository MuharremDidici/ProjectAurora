use aurora_core::Color;

use crate::wallpaper_scenes::{hex, hexa, stops, SceneCtx};
use crate::RectF;

/// **Kuzey Fiyort (`AlpineFjord`)**: Serene misty Nordic fjord — deep glacier-slate sky,
/// stepped twin sculpted fjord rock walls framing a luminous emerald valley, soft translucent
/// horizontal morning mist bands, and mirror-calm teal water with authentic inverted cliff reflections.
pub(crate) fn draw_alpine_fjord(c: &SceneCtx<'_, '_>) {
    let hy = c.r.y + c.r.h * 0.58;
    let sky_r = RectF::new(c.r.x, c.r.y, c.r.w, c.r.h * 0.595);
    c.grad_rect(
        sky_r,
        true,
        &stops(
            ["#06121A", "#0E2635", "#1C4152", "#2C5E6E"],
            [0.0, 0.36, 0.74, 1.0],
        ),
    );
    c.ell_grad(
        0.50,
        0.45,
        0.40,
        0.34,
        &[
            (0.0, hexa("#CCFBF1", 0.32)),
            (0.45, hexa("#2DD4BF", 0.20)),
            (1.0, hexa("#1C4152", 0.0)),
        ],
    );

    c.poly_grad(
        &[
            0.25, 0.59, 0.39, 0.37, 0.48, 0.31, 0.56, 0.39, 0.64, 0.35, 0.76, 0.59,
        ],
        (0.50, 0.31),
        (0.50, 0.59),
        &[(0.0, hex("#265364")), (1.0, hex("#132E3A"))],
    );
    c.poly(
        &[0.48, 0.31, 0.56, 0.39, 0.51, 0.45, 0.46, 0.39],
        hexa("#CCFBF1", 0.30),
    );

    c.poly_grad(
        &[
            -0.02, 0.59, -0.02, 0.08, 0.13, 0.21, 0.24, 0.34, 0.34, 0.46, 0.44, 0.59,
        ],
        (0.0, 0.08),
        (0.44, 0.59),
        &[(0.0, hex("#091B26")), (1.0, hex("#16394A"))],
    );
    c.poly_grad(
        &[
            0.13, 0.21, 0.24, 0.34, 0.34, 0.46, 0.44, 0.59, 0.28, 0.59, 0.17, 0.37,
        ],
        (0.13, 0.21),
        (0.44, 0.59),
        &[(0.0, hexa("#5EEAD4", 0.30)), (1.0, hexa("#102C3A", 0.12))],
    );
    c.poly_grad(
        &[
            1.02, 0.59, 1.02, 0.12, 0.86, 0.22, 0.74, 0.36, 0.65, 0.47, 0.56, 0.59,
        ],
        (1.0, 0.12),
        (0.56, 0.59),
        &[(0.0, hex("#081924")), (1.0, hex("#143546"))],
    );
    c.poly_grad(
        &[
            0.86, 0.22, 0.74, 0.36, 0.65, 0.47, 0.56, 0.59, 0.72, 0.59, 0.82, 0.38,
        ],
        (0.86, 0.22),
        (0.56, 0.59),
        &[(0.0, hexa("#5EEAD4", 0.28)), (1.0, hexa("#0E2836", 0.12))],
    );
    c.poly(
        &[-0.02, 0.59, -0.02, 0.33, 0.14, 0.45, 0.28, 0.59],
        hex("#07151E"),
    );
    c.poly(
        &[1.02, 0.59, 1.02, 0.31, 0.86, 0.44, 0.72, 0.59],
        hex("#07151E"),
    );

    for &(fx, fy, rx, ry, a) in &[
        (0.50_f32, 0.530, 0.48, 0.068, 0.24),
        (0.24, 0.495, 0.34, 0.052, 0.18),
        (0.76, 0.505, 0.34, 0.054, 0.18),
        (0.50, 0.574, 0.58, 0.036, 0.26),
    ] {
        c.ell_grad(
            fx,
            fy,
            rx,
            ry,
            &[(0.0, hexa("#CCFBF1", a)), (1.0, hexa("#CCFBF1", 0.0))],
        );
    }

    let water = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    c.grad_rect(
        water,
        true,
        &stops(["#184552", "#0D2B38", "#05141C"], [0.0, 0.46, 1.0]),
    );
    c.p.push_clip(water);
    c.ell_grad(
        0.50,
        0.68,
        0.30,
        0.24,
        &[
            (0.0, hexa("#5EEAD4", 0.28)),
            (0.52, hexa("#2DD4BF", 0.13)),
            (1.0, hexa("#0D2B38", 0.0)),
        ],
    );
    c.poly_grad(
        &[0.27, 0.58, 0.74, 0.58, 0.56, 0.74, 0.48, 0.78, 0.39, 0.73],
        (0.50, 0.58),
        (0.50, 0.80),
        &[(0.0, hexa("#143644", 0.46)), (1.0, hexa("#0D2B38", 0.0))],
    );
    c.poly_grad(
        &[
            -0.02, 0.58, 0.44, 0.58, 0.34, 0.67, 0.24, 0.76, 0.13, 0.86, -0.02, 0.96,
        ],
        (0.16, 0.58),
        (0.16, 0.96),
        &[(0.0, hexa("#06131C", 0.76)), (1.0, hexa("#040E15", 0.26))],
    );
    c.poly_grad(
        &[
            1.02, 0.58, 0.56, 0.58, 0.65, 0.66, 0.74, 0.75, 0.86, 0.85, 1.02, 0.94,
        ],
        (0.84, 0.58),
        (0.84, 0.94),
        &[(0.0, hexa("#06131C", 0.76)), (1.0, hexa("#040E15", 0.26))],
    );
    let rh = (c.r.h * 0.0046).max(0.75);
    for i in 0..8 {
        let t = i as f32 / 7.0;
        let off = (i as f32 * 2.3).sin() * 0.05;
        let (cx, y) = c.pt(0.50 + off, 0.606 + t * 0.25);
        let w = c.r.w * (0.14 + 0.10 * (i as f32 * 1.7).cos().abs());
        c.rrect(
            cx - w * 0.5,
            y,
            w,
            rh,
            rh * 0.5,
            hexa("#CCFBF1", 0.24 - t * 0.14),
        );
    }
    c.p.pop_clip();
    c.line_grad(
        (0.0, 0.58),
        (1.0, 0.58),
        &[
            (0.0, hexa("#2DD4BF", 0.14)),
            (0.50, hexa("#CCFBF1", 0.58)),
            (1.0, hexa("#2DD4BF", 0.14)),
        ],
        0.004,
    );
}

/// **Porselen Gün (`SolarCeramic` — LIGHT!)**: Airy Scandinavian porcelain & travertine
/// daylight canvas with warm sunlit champagne glow upper-right, 3 sweeping sculptural alabaster
/// light arches with soft warm shadow rims, and a crisp cobalt architectural hairline accent.
pub(crate) fn draw_solar_ceramic(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#FAF8F3", "#F1ECE1", "#E7DFCF", "#DDD4C2"],
        [0.34, 0.68, 1.0],
    );

    // Seamless velvety sunlit champagne daylight radiance upper-right (zero dark-alpha halo!)
    c.ell_grad(
        0.78,
        0.20,
        0.48,
        0.46,
        &[
            (0.0, hexa("#FFFFFF", 0.96)),
            (0.32, hexa("#FEF3C7", 0.58)),
            (0.68, hexa("#FDE68A", 0.22)),
            (1.0, hexa("#FAF8F3", 0.0)),
        ],
    );
    c.ell_grad(
        0.79,
        0.21,
        0.16,
        0.26,
        &[
            (0.0, hexa("#FFFFFF", 0.95)),
            (0.55, hexa("#FFFBEB", 0.52)),
            (1.0, hexa("#FFFBEB", 0.0)),
        ],
    );

    const A1_T: &[f32] = &[-0.04, 0.38, 0.22, 0.18, 0.48, 0.12, 0.72, -0.04];
    const A1_B: &[f32] = &[0.86, -0.04, 0.56, 0.24, 0.26, 0.34, -0.04, 0.58];
    c.cubic_stroke(A1_B, hexa("#A8977E", 0.18), 0.016);
    c.ribbon_grad(
        A1_T,
        A1_B,
        (0.0, 0.44),
        (0.78, 0.02),
        &[
            (0.0, hex("#FBF9F4")),
            (0.55, hex("#EFE9DC")),
            (1.0, hex("#E2D9C8")),
        ],
    );
    c.cubic_stroke(A1_T, hexa("#FFFFFF", 0.94), 0.006);

    const A2_T: &[f32] = &[-0.04, 0.78, 0.28, 0.42, 0.64, 0.30, 1.04, 0.26];
    const A2_B: &[f32] = &[1.04, 0.50, 0.68, 0.54, 0.34, 0.68, -0.04, 0.98];
    c.cubic_stroke(A2_B, hexa("#96866F", 0.22), 0.018);
    c.ribbon_grad(
        A2_T,
        A2_B,
        (0.10, 0.76),
        (0.94, 0.32),
        &[
            (0.0, hex("#FCFBF8")),
            (0.46, hex("#F3EDE2")),
            (0.84, hex("#E5DCCB")),
            (1.0, hex("#DBD0BC")),
        ],
    );
    c.cubic_stroke(A2_T, hexa("#FFFFFF", 0.96), 0.0075);

    const A3_T: &[f32] = &[0.14, 1.02, 0.44, 0.72, 0.74, 0.60, 1.04, 0.58];
    c.cubic_stroke(A3_T, hexa("#9E8E76", 0.20), 0.014);
    c.cubic_area(A3_T, hex("#F6F2EA"), hex("#DFD6C5"));
    c.cubic_stroke(A3_T, hexa("#FFFFFF", 0.92), 0.006);

    const COBALT_ARC: &[f32] = &[0.06, 0.68, 0.34, 0.38, 0.66, 0.28, 0.94, 0.25];
    c.cubic_stroke_grad(
        COBALT_ARC,
        (0.06, 0.68),
        (0.94, 0.25),
        &[
            (0.0, hexa("#1D4ED8", 0.03)),
            (0.32, hexa("#1D4ED8", 0.58)),
            (0.70, hexa("#2563EB", 0.42)),
            (1.0, hexa("#1D4ED8", 0.03)),
        ],
        0.0042,
    );
    let (dx, dy) = c.pt(0.28, 0.495);
    c.p.fill_circle(dx, dy, (c.r.h * 0.0085).max(1.6), hex("#1D4ED8"));
    c.p.stroke_circle(
        dx,
        dy,
        (c.r.h * 0.019).max(3.4),
        hexa("#1D4ED8", 0.24),
        (c.r.h * 0.0032).max(0.75),
        false,
    );
}

/// **İndigo Ufuk (`VelvetNebula`)**: Modern 2026 spatial-computing VisionOS liquid ambient
/// mesh — silky multi-layered overlapping translucent luminous indigo, iris-violet, and misty
/// aqua atmospheric light clouds floating over deep midnight navy.
pub(crate) fn draw_velvet_nebula(c: &SceneCtx<'_, '_>) {
    c.sky4(
        ["#070614", "#0E0C26", "#161238", "#0A091B"],
        [0.36, 0.70, 1.0],
    );

    // Rich silky VisionOS spatial ambient mesh clouds
    c.ell_grad(
        0.26,
        0.42,
        0.54,
        0.48,
        &[
            (0.0, hexa("#7C3AED", 0.44)),
            (0.45, hexa("#6366F1", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.74,
        0.28,
        0.50,
        0.42,
        &[
            (0.0, hexa("#2DD4BF", 0.36)),
            (0.48, hexa("#38BDF8", 0.17)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.58,
        0.64,
        0.52,
        0.38,
        &[
            (0.0, hexa("#A78BFA", 0.32)),
            (0.55, hexa("#4F46E5", 0.15)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.ell_grad(
        0.16,
        0.18,
        0.36,
        0.32,
        &[(0.0, hexa("#4F46E5", 0.24)), (1.0, Color::TRANSPARENT)],
    );

    // Gossamer overlapping translucent spatial silk waves (soft fade-in at both ends!)
    const M1_T: &[f32] = &[-0.06, 0.58, 0.28, 0.22, 0.64, 0.54, 1.06, 0.32];
    const M1_B: &[f32] = &[1.06, 0.66, 0.66, 0.84, 0.28, 0.52, -0.06, 0.88];
    c.ribbon_grad(
        M1_T,
        M1_B,
        (0.0, 0.58),
        (1.0, 0.38),
        &[
            (0.0, hexa("#312E81", 0.08)),
            (0.40, hexa("#6366F1", 0.30)),
            (0.75, hexa("#818CF8", 0.24)),
            (1.0, hexa("#1E1B4B", 0.08)),
        ],
    );

    const M2_T: &[f32] = &[-0.06, 0.34, 0.30, 0.60, 0.66, 0.16, 1.06, 0.26];
    const M2_B: &[f32] = &[1.06, 0.48, 0.68, 0.40, 0.32, 0.80, -0.06, 0.62];
    c.ribbon_grad(
        M2_T,
        M2_B,
        (0.0, 0.38),
        (1.0, 0.28),
        &[
            (0.0, hexa("#7C3AED", 0.08)),
            (0.42, hexa("#A78BFA", 0.34)),
            (0.76, hexa("#2DD4BF", 0.26)),
            (1.0, hexa("#38BDF8", 0.08)),
        ],
    );
    c.cubic_stroke_grad(
        M2_T,
        (0.0, 0.36),
        (1.0, 0.24),
        &[
            (0.0, Color::TRANSPARENT),
            (0.36, hexa("#DDD6FE", 0.62)),
            (0.72, hexa("#99F6E4", 0.56)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0052,
    );

    const M3_T: &[f32] = &[0.06, 0.18, 0.40, 0.36, 0.74, 0.42, 1.06, 0.14];
    const M3_B: &[f32] = &[1.06, 0.32, 0.74, 0.58, 0.40, 0.50, 0.04, 0.34];
    c.ribbon_grad(
        M3_T,
        M3_B,
        (0.06, 0.22),
        (1.04, 0.20),
        &[
            (0.0, Color::TRANSPARENT),
            (0.48, hexa("#2DD4BF", 0.24)),
            (0.82, hexa("#C4B5FD", 0.22)),
            (1.0, Color::TRANSPARENT),
        ],
    );
    c.cubic_stroke_grad(
        M3_T,
        (0.06, 0.18),
        (1.04, 0.14),
        &[
            (0.0, Color::TRANSPARENT),
            (0.52, hexa("#CCFBF1", 0.46)),
            (1.0, Color::TRANSPARENT),
        ],
        0.0036,
    );

    c.stars(0x4E8E_1A26, 12, 0.56, hexa("#E9D5FF", 0.40), 4);
}
