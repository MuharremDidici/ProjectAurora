//! Atmospheric wallpaper stage gradient and deterministic synthetic GPU `IconAtlas` artwork
//! for the live Settings Studio preview canvas (zero filesystem/telemetry I/O).

use aurora_core::Color;
use aurora_design::{BgraSurface, IconBakeContext, IconLook};
use aurora_render::{IconAtlas, IconAtlasKey, Painter, RectF};

struct MiniIconSpec {
    id: &'static str,
    top: (u8, u8, u8),
    bot: (u8, u8, u8),
    kind: u8,
}

const PREVIEW_ICON_SPECS: &[MiniIconSpec] = &[
    MiniIconSpec {
        id: "studio-term",
        top: (34, 42, 58),
        bot: (15, 23, 42),
        kind: 0,
    },
    MiniIconSpec {
        id: "studio-code",
        top: (14, 165, 233),
        bot: (37, 99, 235),
        kind: 1,
    },
    MiniIconSpec {
        id: "studio-web",
        top: (56, 189, 248),
        bot: (99, 102, 241),
        kind: 2,
    },
    MiniIconSpec {
        id: "studio-files",
        top: (251, 191, 36),
        bot: (217, 119, 6),
        kind: 3,
    },
    MiniIconSpec {
        id: "studio-teams",
        top: (99, 102, 241),
        bot: (79, 70, 229),
        kind: 4,
    },
    MiniIconSpec {
        id: "studio-music",
        top: (16, 185, 129),
        bot: (5, 150, 105),
        kind: 5,
    },
];

pub(crate) fn draw_stage_wallpaper(p: &Painter<'_>, r: RectF, light: bool, accent: Color) {
    if light {
        p.fill_linear_gradient_rounded(
            r,
            0.0,
            Color::from_hex("#CFE0F5"),
            Color::from_hex("#EAE3D7"),
            true,
        );
        p.fill_radial_glow(
            r.x + r.w * 0.20,
            r.y + r.h * 0.25,
            r.w * 0.42,
            r.h * 0.75,
            accent.with_alpha(0.24),
        );
        p.fill_radial_glow(
            r.x + r.w * 0.80,
            r.y + r.h * 0.72,
            r.w * 0.36,
            r.h * 0.70,
            Color::from_hex("#FDBA74").with_alpha(0.26),
        );
    } else {
        p.fill_linear_gradient_rounded(
            r,
            0.0,
            Color::from_hex("#0A1328"),
            Color::from_hex("#142544"),
            true,
        );
        p.fill_radial_glow(
            r.x + r.w * 0.24,
            r.y + r.h * 0.22,
            r.w * 0.40,
            r.h * 0.75,
            accent.with_alpha(0.32),
        );
        p.fill_radial_glow(
            r.x + r.w * 0.78,
            r.y + r.h * 0.36,
            r.w * 0.34,
            r.h * 0.70,
            Color::from_hex("#6366F1").with_alpha(0.26),
        );
    }
}

pub(crate) fn ensure_preview_icons(
    atlas: &mut IconAtlas,
    look: IconLook,
    ctx: &IconBakeContext,
) -> Vec<IconAtlasKey> {
    let mut keys = Vec::with_capacity(PREVIEW_ICON_SPECS.len());
    for spec in PREVIEW_ICON_SPECS {
        let key = IconAtlasKey::new(spec.id, look, ctx);
        if !atlas.contains(&key) {
            let src = synth_mini_icon(48, spec.top, spec.bot, spec.kind);
            let _ = atlas.insert_with_look(spec.id, &src, look, ctx);
        }
        keys.push(key);
    }
    keys
}

fn synth_mini_icon(dim: u32, top: (u8, u8, u8), bot: (u8, u8, u8), kind: u8) -> BgraSurface {
    let mut pixels = vec![0u8; (dim as usize) * (dim as usize) * 4];
    let fdim = dim as f32;
    let half = fdim * 0.5;
    for y in 0..dim {
        let ny = ((y as f32 + 0.5) - half) / (half * 0.88);
        let ty = y as f32 / fdim;
        for x in 0..dim {
            let nx = ((x as f32 + 0.5) - half) / (half * 0.88);
            let d = (nx.abs().powf(4.5) + ny.abs().powf(4.5)).powf(1.0 / 4.5);
            let cov = (1.0 - (d - 0.96) * (fdim * 0.22)).clamp(0.0, 1.0);
            if cov <= 0.001 {
                continue;
            }
            let mut r = (f32::from(top.0) * (1.0 - ty) + f32::from(bot.0) * ty) / 255.0;
            let mut g = (f32::from(top.1) * (1.0 - ty) + f32::from(bot.1) * ty) / 255.0;
            let mut b = (f32::from(top.2) * (1.0 - ty) + f32::from(bot.2) * ty) / 255.0;
            if is_mini_glyph(nx, ny, kind) {
                r = 0.97;
                g = 0.98;
                b = 1.0;
            }
            let idx = ((y as usize) * (dim as usize) + (x as usize)) * 4;
            pixels[idx] = (b * cov * 255.0).round() as u8;
            pixels[idx + 1] = (g * cov * 255.0).round() as u8;
            pixels[idx + 2] = (r * cov * 255.0).round() as u8;
            pixels[idx + 3] = (cov * 255.0).round() as u8;
        }
    }
    BgraSurface {
        width: dim,
        height: dim,
        pixels,
    }
}

fn is_mini_glyph(nx: f32, ny: f32, kind: u8) -> bool {
    match kind {
        0 => {
            let arm = (-0.05 - nx).max(0.0);
            (nx > -0.35
                && nx < 0.0
                && ((ny - arm).abs() < 0.1 || (ny + arm).abs() < 0.1)
                && ny.abs() < 0.34)
                || (nx > 0.08 && nx < 0.42 && (ny - 0.22).abs() < 0.07)
        }
        1 => {
            ((ny.abs() - (nx + 0.4).abs()).abs() < 0.1 && nx > -0.45 && nx < -0.1)
                || ((ny.abs() - (0.4 - nx).abs()).abs() < 0.1 && nx > 0.1 && nx < 0.45)
        }
        2 => {
            let rad = (nx * nx + ny * ny).sqrt();
            (rad - 0.42).abs() < 0.09 || rad < 0.16
        }
        3 => {
            (nx.abs() < 0.44 && ny > -0.18 && ny < 0.34)
                || (nx > -0.44 && nx < 0.0 && ny > -0.34 && ny <= -0.16)
        }
        4 => (nx * nx + ny * ny).sqrt() < 0.36,
        _ => {
            ((nx + 0.26).abs() < 0.08 && ny.abs() < 0.24)
                || (nx.abs() < 0.08 && ny.abs() < 0.40)
                || ((nx - 0.26).abs() < 0.08 && ny.abs() < 0.28)
        }
    }
}
