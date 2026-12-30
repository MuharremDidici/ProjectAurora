use aurora_core::Color;

use crate::wallpaper_scenes::{hex, hexa, SceneCtx};
use crate::RectF;

const HILL_A: &[f32] = &[-0.02, 0.68, 0.30, 0.56, 0.68, 0.72, 1.02, 0.60];
const HILL_B: &[f32] = &[-0.02, 0.80, 0.34, 0.86, 0.66, 0.71, 1.02, 0.79];
const FAR_A: &[f32] = &[-0.02, 0.60, 0.28, 0.48, 0.64, 0.62, 1.02, 0.50];

#[inline]
fn sky4_blend(c: &SceneCtx<'_, '_>, cols: [&str; 4], mid: [f32; 3], tint: Color, amt: f32) {
    let weights = [0.45, 0.80, 1.0, 0.50];
    let pos = [0.0, mid[0], mid[1], mid[2]];
    let st: [(f32, Color); 4] =
        std::array::from_fn(|i| (pos[i], hex(cols[i]).lerp(tint, amt * weights[i])));
    c.grad_rect(c.r, true, &st);
}

#[inline]
fn mix4(a: [&str; 4], b: [&str; 4], t: f32) -> [(f32, Color); 4] {
    let stops = [0.0, 0.34, 0.68, 1.0];
    std::array::from_fn(|i| (stops[i], hex(a[i]).lerp(hex(b[i]), t)))
}

#[inline]
fn rim_fade(
    c: &SceneCtx<'_, '_>,
    coords: &[f32],
    a: (f32, f32),
    b: (f32, f32),
    peak: Color,
    wf: f32,
) {
    let st = [
        (0.0, Color::TRANSPARENT),
        (0.48, peak),
        (1.0, Color::TRANSPARENT),
    ];
    c.cubic_stroke_grad(coords, a, b, &st, wf);
}

#[inline]
fn band4(
    c: &SceneCtx<'_, '_>,
    top: &[f32],
    bot: &[f32],
    span: ((f32, f32), (f32, f32)),
    c1: Color,
    c2: Color,
) {
    let st = [
        (0.0, Color::TRANSPARENT),
        (0.38, c1),
        (0.72, c2),
        (1.0, Color::TRANSPARENT),
    ];
    c.ribbon_grad(top, bot, span.0, span.1, &st);
}

#[inline]
fn arc_fade(
    c: &SceneCtx<'_, '_>,
    center: (f32, f32),
    rad: f32,
    ang: (f32, f32),
    peak: Color,
    wf: f32,
    steps: usize,
) {
    let st = [
        (0.0, Color::TRANSPARENT),
        (0.50, peak),
        (1.0, Color::TRANSPARENT),
    ];
    c.arc_grad(center, rad, ang, &st, wf, steps);
}

#[inline]
fn ln_fade(c: &SceneCtx<'_, '_>, a: (f32, f32), b: (f32, f32), peak: Color, wf: f32) {
    let st = [
        (0.0, Color::TRANSPARENT),
        (0.50, peak),
        (1.0, Color::TRANSPARENT),
    ];
    c.line_grad(a, b, &st, wf);
}

pub(crate) fn draw_tahoe_crystal(c: &SceneCtx<'_, '_>, accent: Color) {
    let cols = ["#030816", "#091833", "#10284A", "#060E20"];
    sky4_blend(c, cols, [0.34, 0.68, 1.0], accent, 0.10);
    c.stars(0x7A40_E001, 24, 0.46, hexa("#E0F2FE", 0.62), 8);
    c.twinkle_star(0.22, 0.14, 0.0032, hex("#E0F2FE"), 0.70);
    c.twinkle_star(0.78, 0.12, 0.0028, accent.lerp(Color::WHITE, 0.5), 0.64);
    c.glow(0.28, 0.30, 0.52, 0.40, accent.with_alpha(0.26));
    c.glow(0.78, 0.40, 0.44, 0.34, hexa("#818CF8", 0.22));

    const R1_T: &[f32] = &[-0.06, 0.48, 0.26, 0.18, 0.62, 0.46, 1.06, 0.18];
    const R1_B: &[f32] = &[1.06, 0.34, 0.64, 0.62, 0.28, 0.34, -0.06, 0.66];
    let (a, b) = (accent.with_alpha(0.22), hexa("#818CF8", 0.18));
    band4(c, R1_T, R1_B, ((0.0, 0.46), (1.0, 0.24)), a, b);
    rim_fade(
        c,
        R1_T,
        (0.0, 0.46),
        (1.0, 0.18),
        hexa("#E0F2FE", 0.56),
        0.0028,
    );

    const R2_T: &[f32] = &[-0.04, 0.32, 0.30, 0.50, 0.68, 0.16, 1.06, 0.28];
    const R2_B: &[f32] = &[1.06, 0.42, 0.68, 0.32, 0.30, 0.62, -0.04, 0.46];
    let (d, e) = (hexa("#BAE6FD", 0.18), accent.with_alpha(0.14));
    band4(c, R2_T, R2_B, ((0.0, 0.34), (1.0, 0.30)), d, e);
    rim_fade(
        c,
        R2_T,
        (0.0, 0.32),
        (1.0, 0.28),
        hexa("#F0F9FF", 0.42),
        0.0020,
    );

    let mist = accent.lerp(Color::WHITE, 0.45).with_alpha(0.18);
    c.glow(0.50, 0.60, 0.64, 0.10, mist);
    const MTN: &[f32] = &[
        -0.02, 0.68, 0.18, 0.55, 0.38, 0.65, 0.60, 0.52, 0.82, 0.63, 1.02, 0.57,
    ];
    let ridge_top = hex("#102442").lerp(accent, 0.10);
    c.ridge(MTN, 0.52, ridge_top, hex("#060D1C"));
    let st = [
        (0.0, Color::TRANSPARENT),
        (0.48, hexa("#BAE6FD", 0.28)),
        (1.0, Color::TRANSPARENT),
    ];
    c.poly_stroke_grad(MTN, (0.0, 0.56), (1.0, 0.56), &st, 0.0018);
    c.cubic_area(HILL_B, hex("#081326"), hex("#040914"));
}

pub(crate) fn draw_oled_carbon(c: &SceneCtx<'_, '_>, accent: Color) {
    c.p.fill_rect(c.r, Color::BLACK);
    c.glow(0.64, 0.34, 0.48, 0.46, accent.with_alpha(0.13));
    const P1: &[f32] = &[-0.02, 0.86, 0.58, 0.36, 1.02, 0.58, 1.02, 1.02, -0.02, 1.02];
    const P2: &[f32] = &[0.10, 1.02, 0.44, 0.58, 1.02, 0.86, 1.02, 1.02];
    let s1 = [
        (0.0, hex("#10131A")),
        (0.48, hex("#07080B")),
        (1.0, Color::BLACK),
    ];
    c.poly_grad(P1, (0.58, 0.36), (0.58, 1.0), &s1);
    c.poly_grad(
        P2,
        (0.44, 0.58),
        (0.86, 1.0),
        &[(0.0, hex("#0C0E13")), (1.0, Color::BLACK)],
    );

    const R_T: &[f32] = &[0.06, 0.64, 0.38, 0.24, 0.70, 0.46, 1.06, 0.16];
    const R_B: &[f32] = &[1.06, 0.26, 0.70, 0.56, 0.38, 0.34, 0.06, 0.72];
    band4(
        c,
        R_T,
        R_B,
        ((0.06, 0.64), (1.06, 0.16)),
        hexa("#334155", 0.22),
        accent.with_alpha(0.10),
    );
    let l1 = [
        (0.0, Color::TRANSPARENT),
        (0.56, accent.with_alpha(0.62)),
        (1.0, hexa("#F8FAFC", 0.58)),
    ];
    c.line_grad((0.06, 0.79), (0.58, 0.36), &l1, 0.0024);
    let l2 = [
        (0.0, hexa("#E2E8F0", 0.40)),
        (0.55, hexa("#94A3B8", 0.16)),
        (1.0, Color::TRANSPARENT),
    ];
    c.line_grad((0.58, 0.36), (0.98, 0.56), &l2, 0.0020);
}

pub(crate) fn draw_emerald_canopy(c: &SceneCtx<'_, '_>, accent: Color) {
    let cols = ["#020907", "#071D17", "#0E2F26", "#05130F"];
    sky4_blend(c, cols, [0.36, 0.70, 1.0], accent, 0.08);
    c.stars(0x33E9_1A02, 20, 0.44, hexa("#D1FAE5", 0.58), 7);
    c.glow(0.62, 0.34, 0.48, 0.38, accent.with_alpha(0.24));
    c.glow(0.24, 0.48, 0.38, 0.22, hexa("#FDE68A", 0.10));

    const E1_T: &[f32] = &[-0.06, 0.34, 0.28, 0.14, 0.62, 0.42, 1.06, 0.18];
    const E1_B: &[f32] = &[1.06, 0.34, 0.62, 0.58, 0.28, 0.30, -0.06, 0.52];
    band4(
        c,
        E1_T,
        E1_B,
        ((0.0, 0.34), (1.0, 0.24)),
        hexa("#10B981", 0.24),
        hexa("#FDE68A", 0.10),
    );
    rim_fade(
        c,
        E1_T,
        (0.0, 0.34),
        (1.0, 0.18),
        hexa("#A7F3D0", 0.42),
        0.0022,
    );

    c.glow(0.50, 0.62, 0.66, 0.10, hexa("#6EE7B7", 0.16));
    c.cubic_area(FAR_A, hex("#12382D"), hex("#091E18"));
    rim_fade(
        c,
        FAR_A,
        (0.0, 0.56),
        (1.0, 0.52),
        hexa("#A7F3D0", 0.30),
        0.0018,
    );
    c.cubic_area(HILL_A, hex("#0D2B22"), hex("#061712"));
    c.cubic_area(HILL_B, hex("#071C16"), hex("#030B08"));
}

pub(crate) fn draw_velvet_twilight(c: &SceneCtx<'_, '_>, accent: Color) {
    let cols = ["#0A0512", "#1D0E26", "#381736", "#120718"];
    sky4_blend(c, cols, [0.36, 0.72, 1.0], accent, 0.14);
    c.stars(0xBE1E_7711, 20, 0.42, hexa("#F5F3FF", 0.56), 7);
    c.glow(0.52, 0.48, 0.56, 0.34, accent.with_alpha(0.28));
    c.glow(0.22, 0.26, 0.42, 0.28, hexa("#6366F1", 0.14));

    const V1_T: &[f32] = &[-0.06, 0.46, 0.28, 0.18, 0.64, 0.50, 1.06, 0.24];
    const V1_B: &[f32] = &[1.06, 0.42, 0.64, 0.68, 0.28, 0.36, -0.06, 0.62];
    band4(
        c,
        V1_T,
        V1_B,
        ((0.0, 0.44), (1.0, 0.28)),
        accent.with_alpha(0.26),
        hexa("#C084FC", 0.14),
    );
    let crest = accent.lerp(Color::WHITE, 0.68).with_alpha(0.52);
    rim_fade(c, V1_T, (0.0, 0.46), (1.0, 0.24), crest, 0.0024);

    c.cubic_area(FAR_A, hex("#2B1334").lerp(accent, 0.12), hex("#16081D"));
    c.cubic_area(HILL_A, hex("#210E2A").lerp(accent, 0.08), hex("#0F0615"));
    let rim = accent.lerp(Color::WHITE, 0.50).with_alpha(0.26);
    rim_fade(c, HILL_A, (0.0, 0.62), (1.0, 0.62), rim, 0.0018);
    c.cubic_area(HILL_B, hex("#130719"), hex("#08030C"));
}

pub(crate) fn draw_cyber_grid(c: &SceneCtx<'_, '_>, accent: Color) {
    let hy = c.r.y + c.r.h * 0.60;
    c.sky4(
        ["#02050C", "#071022", "#0E1F3E", "#040814"],
        [0.36, 0.62, 1.0],
    );
    c.glow(0.50, 0.60, 0.54, 0.24, accent.with_alpha(0.28));
    c.glow(0.74, 0.44, 0.34, 0.24, hexa("#F43F5E", 0.10));

    const BEAM: &[f32] = &[0.14, 0.0, 0.42, 0.0, 0.66, 0.60, 0.36, 0.60];
    c.poly_grad(
        BEAM,
        (0.28, 0.0),
        (0.52, 0.60),
        &[(0.0, Color::TRANSPARENT), (1.0, accent.with_alpha(0.09))],
    );
    arc_fade(
        c,
        (0.50, 0.60),
        0.19,
        (-2.55, -0.59),
        accent.with_alpha(0.40),
        0.0020,
        36,
    );
    arc_fade(
        c,
        (0.50, 0.60),
        0.13,
        (-2.30, -0.84),
        hexa("#F43F5E", 0.30),
        0.0016,
        28,
    );

    let floor = RectF::new(c.r.x, hy, c.r.w, c.r.bottom() - hy);
    let fst = [
        (0.0, hex("#09162B")),
        (0.45, hex("#050B16")),
        (1.0, hex("#02040A")),
    ];
    c.grad_rect(floor, true, &fst);
    c.p.push_clip(floor);
    let ray_st = [
        (0.0, accent.with_alpha(0.08)),
        (0.32, accent.with_alpha(0.36)),
        (1.0, accent.with_alpha(0.06)),
    ];
    for k in -6..=6 {
        c.line_grad((0.50, 0.60), (0.50 + k as f32 * 0.17, 1.0), &ray_st, 0.0018);
    }
    for i in 1..=7 {
        let t = (i as f32 / 7.0).powf(2.0);
        let fy = 0.60 + 0.40 * t;
        let peak = (0.14 + (1.0 - t) * 0.24).min(0.36);
        ln_fade(c, (0.0, fy), (1.0, fy), accent.with_alpha(peak), 0.0018);
    }
    c.p.pop_clip();
    ln_fade(
        c,
        (0.0, 0.60),
        (1.0, 0.60),
        accent.lerp(Color::WHITE, 0.35).with_alpha(0.76),
        0.0028,
    );
}

pub(crate) fn draw_porcelain_horizon(c: &SceneCtx<'_, '_>, accent: Color, is_light: bool) {
    if is_light {
        let cols = ["#EEF3F9", "#F3F5F8", "#F7F6F2", "#E7EDF4"];
        sky4_blend(c, cols, [0.36, 0.68, 1.0], accent, 0.06);
        let halo = accent.lerp(Color::WHITE, 0.80).with_alpha(0.46);
        c.ell_grad(
            0.74,
            0.22,
            0.56,
            0.46,
            &[
                (0.0, hexa("#FFFFFF", 0.94)),
                (0.42, halo),
                (1.0, Color::TRANSPARENT),
            ],
        );
        c.glow(0.24, 0.52, 0.48, 0.34, accent.with_alpha(0.09));
        draw_silk_waves(
            c,
            accent,
            Color::WHITE,
            hex("#DCE4EE"),
            hex("#CBD5E1"),
            0.10,
        );
    } else {
        let cols = ["#0D1524", "#18253A", "#1E2E48", "#0A111D"];
        sky4_blend(c, cols, [0.36, 0.68, 1.0], accent, 0.10);
        c.glow(0.70, 0.26, 0.50, 0.42, accent.with_alpha(0.24));
        draw_silk_waves(
            c,
            accent,
            hexa("#E2E8F0", 0.55),
            hex("#1E2F49"),
            hex("#131F32"),
            0.16,
        );
    }
}

pub(crate) fn draw_kyoto_silk(c: &SceneCtx<'_, '_>, accent: Color) {
    // Adapts smoothly from warm cream washi-silk (Kyoto Paper) to airy cool-pearl
    // alabaster glass-silk (Frosted Quartz) with ZERO flat orange circle.
    let coolness = ((accent.b - accent.r) + 0.35).clamp(0.0, 1.0);
    let sky = mix4(
        ["#FAF7F2", "#F3ECE2", "#EAE0D3", "#E2D5C5"],
        ["#F9FAFE", "#F2F4FA", "#E9ECF6", "#E0E4F1"],
        coolness,
    );
    c.grad_rect(c.r, true, &sky);
    let halo = hex("#FDE68A").lerp(accent.lerp(Color::WHITE, 0.68), coolness);
    let sky_glow = [
        (0.0, hexa("#FFFFFF", 0.96)),
        (0.38, halo.with_alpha(0.42)),
        (1.0, Color::TRANSPARENT),
    ];
    c.ell_grad(0.78, 0.20, 0.58, 0.50, &sky_glow);
    c.glow(
        0.26,
        0.54,
        0.52,
        0.38,
        accent.with_alpha(0.10 + coolness * 0.03),
    );

    let wave_a = hex("#EAE0D3")
        .lerp(hex("#E8ECF6"), coolness)
        .lerp(accent, 0.06);
    let wave_b = hex("#DDD0BF")
        .lerp(hex("#DDE2F0"), coolness)
        .lerp(accent, 0.09);
    draw_silk_waves(c, accent, Color::WHITE, wave_a, wave_b, 0.10);
}

fn draw_silk_waves(
    c: &SceneCtx<'_, '_>,
    accent: Color,
    crest_hi: Color,
    mid: Color,
    deep: Color,
    tint_mix: f32,
) {
    let top = mid.lerp(crest_hi, 0.68);
    let sh = deep.lerp(hex("#1E293B"), 0.18).with_alpha(0.16);

    const W1_T: &[f32] = &[-0.04, 0.42, 0.24, 0.18, 0.56, 0.12, 0.84, -0.04];
    const W1_B: &[f32] = &[0.96, -0.04, 0.64, 0.24, 0.30, 0.36, -0.04, 0.60];
    c.cubic_stroke(W1_B, sh, 0.018);
    c.ribbon_grad(
        W1_T,
        W1_B,
        (0.0, 0.44),
        (0.84, 0.02),
        &[(0.0, top), (0.58, mid), (1.0, deep)],
    );
    rim_fade(
        c,
        W1_T,
        (0.0, 0.42),
        (0.84, 0.0),
        crest_hi.with_alpha(0.90),
        0.0036,
    );

    const W2_T: &[f32] = &[-0.04, 0.78, 0.28, 0.40, 0.64, 0.28, 1.04, 0.24];
    const W2_B: &[f32] = &[1.04, 0.52, 0.68, 0.56, 0.34, 0.70, -0.04, 0.98];
    c.cubic_stroke(W2_B, sh, 0.022);
    let w2s = [
        (0.0, top.lerp(crest_hi, 0.25)),
        (0.48, mid),
        (0.85, deep.lerp(accent, tint_mix)),
        (1.0, deep),
    ];
    c.ribbon_grad(W2_T, W2_B, (0.08, 0.76), (0.96, 0.28), &w2s);
    rim_fade(
        c,
        W2_T,
        (0.0, 0.78),
        (1.0, 0.24),
        crest_hi.with_alpha(0.94),
        0.0044,
    );

    for &(dy, alpha) in &[(0.055_f32, 0.22), (0.115, 0.14), (0.175, 0.09)] {
        let th = [
            -0.04,
            0.78 + dy,
            0.28,
            0.40 + dy * 0.9,
            0.64,
            0.28 + dy * 0.85,
            1.04,
            0.24 + dy * 0.8,
        ];
        rim_fade(
            c,
            &th,
            (0.0, 0.78),
            (1.0, 0.28),
            accent.with_alpha(alpha),
            0.0018,
        );
    }

    const W3_T: &[f32] = &[0.08, 1.02, 0.42, 0.68, 0.74, 0.56, 1.04, 0.54];
    c.cubic_stroke(W3_T, sh, 0.016);
    c.cubic_area(W3_T, top, deep.lerp(accent, tint_mix * 0.85));
    rim_fade(
        c,
        W3_T,
        (0.08, 1.0),
        (1.0, 0.54),
        crest_hi.with_alpha(0.86),
        0.0034,
    );
}

pub(crate) fn draw_hardware_atelier(c: &SceneCtx<'_, '_>, accent: Color) {
    c.sky4(
        ["#07080A", "#101215", "#15171B", "#08090B"],
        [0.34, 0.68, 1.0],
    );
    let (flute_count, flute_end) = (12usize, 0.42_f32);
    let fw = flute_end / flute_count as f32;
    for i in 0..flute_count {
        let (fx, t) = (i as f32 * fw, i as f32 / flute_count as f32);
        let dark = hex("#090A0C").lerp(hex("#14161B"), t * 0.5);
        let mid = hex("#131519").lerp(hex("#23272F"), t * 0.7);
        let rim = hex("#1E2127").lerp(hex("#3B404B"), t * 0.7);
        let r = RectF::new(c.r.x + c.r.w * fx, c.r.y, c.r.w * fw, c.r.h * 0.80);
        c.grad_rect(
            r,
            false,
            &[(0.0, dark), (0.45, mid), (0.80, rim), (1.0, dark)],
        );
        c.line(
            (fx + fw * 0.78, 0.0),
            (fx + fw * 0.78, 0.78),
            Color::WHITE.with_alpha(0.03 + t * 0.06),
            0.0012,
        );
    }
    c.line(
        (flute_end, 0.0),
        (flute_end, 0.78),
        hexa("#020203", 0.90),
        0.005,
    );
    let seam = [
        (0.0, Color::TRANSPARENT),
        (0.46, accent.lerp(Color::WHITE, 0.35).with_alpha(0.76)),
        (0.78, accent.with_alpha(0.42)),
        (1.0, Color::TRANSPARENT),
    ];
    c.line_grad(
        (flute_end + 0.004, 0.0),
        (flute_end + 0.004, 0.78),
        &seam,
        0.0024,
    );

    const SWEEP: &[f32] = &[0.64, -0.04, 1.04, -0.04, 0.52, 0.92, 0.22, 0.86];
    let sw_st = [
        (0.0, hexa("#F8FAFC", 0.16)),
        (0.46, accent.with_alpha(0.11)),
        (1.0, Color::TRANSPARENT),
    ];
    c.poly_grad(SWEEP, (0.86, 0.0), (0.36, 0.88), &sw_st);
    c.glow(0.74, 0.26, 0.44, 0.38, accent.with_alpha(0.15));

    // Whisper-fine tapered calibration arcs (zero bullseye rings, zero center dots).
    arc_fade(
        c,
        (0.68, 0.50),
        0.26,
        (-2.15, -0.70),
        Color::WHITE.with_alpha(0.20),
        0.0018,
        36,
    );
    arc_fade(
        c,
        (0.68, 0.50),
        0.21,
        (-1.82, -1.24),
        accent.with_alpha(0.56),
        0.0022,
        24,
    );

    const PLINTH: &[f32] = &[-0.02, 0.80, 0.42, 0.76, 1.02, 0.79, 1.02, 1.02, -0.02, 1.02];
    c.poly_grad(
        PLINTH,
        (0.50, 0.76),
        (0.50, 1.0),
        &[(0.0, hex("#16181D")), (1.0, hex("#060709"))],
    );
    let edge = [
        (0.0, Color::TRANSPARENT),
        (0.42, hexa("#E2E8F0", 0.28)),
        (0.70, accent.with_alpha(0.32)),
        (1.0, Color::TRANSPARENT),
    ];
    c.line_grad((0.0, 0.80), (1.0, 0.79), &edge, 0.0018);
}
