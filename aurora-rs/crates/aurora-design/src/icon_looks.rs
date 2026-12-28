//! App Icon Looks (`Original`, `LiquidGlass`, `Frosted`, `Monochrome`, `Squircle`, `MinimalLine`)
//! and pure-Rust off-thread premultiplied BGRA pixel baker (`DESIGN_SYSTEM.md` §7).

use aurora_core::tokens::{Color, ColorMode};
use serde::{Deserialize, Serialize};

use crate::theme::ThemeSnapshot;

/// Maximum persisted per-app icon look overrides (`DESIGN_SYSTEM.md` §7).
pub const MAX_ICON_LOOK_OVERRIDES: usize = 256;
/// Maximum supported square icon dimension accepted by the off-thread baker.
pub const MAX_ICON_DIMENSION: u32 = 512;

/// The six Aurora Crystal v9 App Icon Looks (`DESIGN_SYSTEM.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IconLook {
    #[default]
    Original,
    LiquidGlass,
    Frosted,
    Monochrome,
    Squircle,
    MinimalLine,
}

impl IconLook {
    pub const ALL: [Self; 6] = [
        Self::Original,
        Self::LiquidGlass,
        Self::Frosted,
        Self::Monochrome,
        Self::Squircle,
        Self::MinimalLine,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::LiquidGlass => "liquid-glass",
            Self::Frosted => "frosted",
            Self::Monochrome => "monochrome",
            Self::Squircle => "squircle",
            Self::MinimalLine => "minimal-line",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::LiquidGlass => "Liquid Glass",
            Self::Frosted => "Frosted",
            Self::Monochrome => "Monochrome",
            Self::Squircle => "Squircle",
            Self::MinimalLine => "Minimal Line",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "liquid-glass" | "glass" => Self::LiquidGlass,
            "frosted" | "matte" => Self::Frosted,
            "monochrome" | "mono" => Self::Monochrome,
            "squircle" | "badge" => Self::Squircle,
            "minimal-line" | "outline" | "line" => Self::MinimalLine,
            _ => Self::Original,
        }
    }
}

/// Normalizes an AUMID or executable path key for case-insensitive per-app overrides.
pub fn normalize_app_override_key(app_key: &str) -> String {
    app_key.trim().to_ascii_lowercase()
}

/// Premultiplied BGRA pixel buffer (`B, G, R, A` byte order) for direct Direct2D upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgraSurface {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl BgraSurface {
    /// Allocates a zeroed transparent premultiplied BGRA surface with overflow protection.
    pub fn new_transparent(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || width > MAX_ICON_DIMENSION || height > MAX_ICON_DIMENSION {
            return None;
        }
        let byte_len = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        Some(Self {
            width,
            height,
            pixels: vec![0; byte_len],
        })
    }

    /// Wraps an existing premultiplied BGRA buffer after verifying exact byte length.
    pub fn from_premultiplied_bgra(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if width == 0 || height == 0 || pixels.len() != expected {
            return None;
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn is_valid(&self) -> bool {
        if self.width == 0 || self.height == 0 {
            return false;
        }
        (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|px| px.checked_mul(4))
            == Some(self.pixels.len())
    }
}

/// Theme-derived inputs passed to [`bake_icon_look`] on background worker threads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconBakeContext {
    pub color_mode: ColorMode,
    pub foreground_ink: Color,
    pub surface_tint: Color,
    pub accent_color: Color,
    pub high_contrast: bool,
}

impl IconBakeContext {
    pub fn from_theme(theme: &ThemeSnapshot) -> Self {
        Self {
            color_mode: theme.color_mode,
            foreground_ink: theme.text_primary,
            surface_tint: theme.surface1,
            accent_color: theme.accent_primary,
            high_contrast: theme.is_high_contrast,
        }
    }
}

/// Bakes one of the 6 Aurora Crystal v9 [`IconLook`] styles into premultiplied BGRA pixels.
/// Automatically bypasses styling (returning `Original`) when `ctx.high_contrast` is active.
pub fn bake_icon_look(src: &BgraSurface, look: IconLook, ctx: &IconBakeContext) -> BgraSurface {
    if !src.is_valid()
        || src.width > MAX_ICON_DIMENSION
        || src.height > MAX_ICON_DIMENSION
        || ctx.high_contrast
        || look == IconLook::Original
    {
        return src.clone();
    }
    match look {
        IconLook::Original => src.clone(),
        IconLook::LiquidGlass => bake_tiled_look(src, TileMode::LiquidGlass, ctx),
        IconLook::Frosted => bake_tiled_look(src, TileMode::Frosted, ctx),
        IconLook::Squircle => bake_tiled_look(src, TileMode::Squircle, ctx),
        IconLook::Monochrome => bake_monochrome(src, ctx.foreground_ink),
        IconLook::MinimalLine => bake_minimal_line(src, ctx.foreground_ink),
    }
}

#[derive(Clone, Copy)]
enum TileMode {
    LiquidGlass,
    Frosted,
    Squircle,
}

fn bake_tiled_look(src: &BgraSurface, mode: TileMode, ctx: &IconBakeContext) -> BgraSurface {
    let Some(mut out) = BgraSurface::new_transparent(src.width, src.height) else {
        return src.clone();
    };
    let w = src.width as f32;
    let h = src.height as f32;
    let min_dim = w.min(h).max(1.0);
    let dominant = extract_dominant_rgb(src, ctx.accent_color);
    let is_light = ctx.color_mode == ColorMode::Light;

    let (base_col, tile_alpha, rim_alpha, icon_scale) = match mode {
        TileMode::LiquidGlass => (
            dominant.lerp(ctx.surface_tint, if is_light { 0.48 } else { 0.58 }),
            if is_light { 0.72 } else { 0.62 },
            0.52,
            0.72,
        ),
        TileMode::Frosted => (
            ctx.surface_tint
                .lerp(Color::WHITE, if is_light { 0.45 } else { 0.12 }),
            if is_light { 0.88 } else { 0.80 },
            0.24,
            0.72,
        ),
        TileMode::Squircle => (
            dominant.lerp(if is_light { Color::WHITE } else { Color::BLACK }, 0.18),
            0.94,
            0.28,
            0.74,
        ),
    };

    for py in 0..src.height {
        let ny = ((py as f32 + 0.5) / h) * 2.0 - 1.0;
        for px in 0..src.width {
            let nx = ((px as f32 + 0.5) / w) * 2.0 - 1.0;
            let (mask, edge_band) = squircle_coverage_and_rim(nx, ny, min_dim);
            if mask <= 0.0 {
                continue;
            }
            let dir = (-nx * std::f32::consts::FRAC_1_SQRT_2
                - ny * std::f32::consts::FRAC_1_SQRT_2)
                .clamp(-1.0, 1.0);
            let key = (dir * 0.5 + 0.5).powf(1.8);
            let sheen = ((1.0 - (ny + 1.0) * 0.5).clamp(0.0, 1.0)).powf(2.4) * 0.10;
            let hi = (edge_band * rim_alpha * (0.28 + 0.72 * key) + sheen).clamp(0.0, 0.75);

            let bg_a = (tile_alpha * mask).clamp(0.0, 1.0);
            let bg_r = (base_col.r + (1.0 - base_col.r) * hi) * bg_a;
            let bg_g = (base_col.g + (1.0 - base_col.g) * hi) * bg_a;
            let bg_b = (base_col.b + (1.0 - base_col.b) * hi) * bg_a;

            let sx = ((px as f32 + 0.5 - w * 0.5) / icon_scale) + w * 0.5 - 0.5;
            let sy = ((py as f32 + 0.5 - h * 0.5) / icon_scale) + h * 0.5 - 0.5;
            let (fb, fg, fr, fa) = sample_bilinear_premul(src, sx, sy);
            let fg_a = fa * mask;
            let inv = 1.0 - fg_a;

            write_premul_bgra(
                &mut out.pixels,
                py,
                px,
                src.width,
                [
                    (fr * mask + bg_r * inv).clamp(0.0, 1.0),
                    (fg * mask + bg_g * inv).clamp(0.0, 1.0),
                    (fb * mask + bg_b * inv).clamp(0.0, 1.0),
                    (fg_a + bg_a * inv).clamp(0.0, 1.0),
                ],
            );
        }
    }
    out
}

fn bake_monochrome(src: &BgraSurface, ink: Color) -> BgraSurface {
    let Some(mut out) = BgraSurface::new_transparent(src.width, src.height) else {
        return src.clone();
    };
    for (dst, px) in out
        .pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.pixels.as_chunks::<4>().0)
    {
        let a = f32::from(px[3]) / 255.0;
        if a <= 0.002 {
            continue;
        }
        let inv = 1.0 / a;
        let b = (f32::from(px[0]) / 255.0 * inv).clamp(0.0, 1.0);
        let g = (f32::from(px[1]) / 255.0 * inv).clamp(0.0, 1.0);
        let r = (f32::from(px[2]) / 255.0 * inv).clamp(0.0, 1.0);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let ga = (a * (0.45 + 0.55 * luma)).clamp(0.0, 1.0);
        pack_premul_pixel(dst, ink.b * ga, ink.g * ga, ink.r * ga, ga);
    }
    out
}

fn bake_minimal_line(src: &BgraSurface, ink: Color) -> BgraSurface {
    let Some(mut out) = BgraSurface::new_transparent(src.width, src.height) else {
        return src.clone();
    };
    let w = src.width as usize;
    let h = src.height as usize;
    let mut field = vec![0.0_f32; w * h];
    for (idx, px) in src.pixels.as_chunks::<4>().0.iter().enumerate() {
        let a = f32::from(px[3]) / 255.0;
        let luma =
            (0.2126 * f32::from(px[2]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[0]))
                / 255.0;
        field[idx] = a * 0.65 + luma * 0.35;
    }

    let at = |x: isize, y: isize| -> f32 {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            0.0
        } else {
            field[y as usize * w + x as usize]
        }
    };

    for y in 0..h {
        let yi = y as isize;
        for x in 0..w {
            let xi = x as isize;
            let gx = -at(xi - 1, yi - 1) + at(xi + 1, yi - 1) - 2.0 * at(xi - 1, yi)
                + 2.0 * at(xi + 1, yi)
                - at(xi - 1, yi + 1)
                + at(xi + 1, yi + 1);
            let gy = -at(xi - 1, yi - 1) - 2.0 * at(xi, yi - 1) - at(xi + 1, yi - 1)
                + at(xi - 1, yi + 1)
                + 2.0 * at(xi, yi + 1)
                + at(xi + 1, yi + 1);
            let ea = (((gx * gx + gy * gy).sqrt() - 0.12) * 1.45).clamp(0.0, 1.0);
            if ea > 0.004 {
                write_premul_bgra(
                    &mut out.pixels,
                    y as u32,
                    x as u32,
                    src.width,
                    [ink.r * ea, ink.g * ea, ink.b * ea, ea],
                );
            }
        }
    }
    out
}

fn squircle_coverage_and_rim(nx: f32, ny: f32, min_dim: f32) -> (f32, f32) {
    let scale = 0.94_f32;
    let dist = ((nx.abs() / scale).powf(4.5) + (ny.abs() / scale).powf(4.5)).powf(1.0 / 4.5);
    let aa = (2.2 / min_dim).clamp(0.015, 0.08);
    let mask = ((1.0 - dist) / aa + 0.5).clamp(0.0, 1.0);
    let rw = (3.0 / min_dim).clamp(0.04, 0.14);
    let rim = if mask > 0.0 && dist >= 1.0 - rw {
        ((dist - (1.0 - rw)) / rw).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (mask, rim)
}

fn extract_dominant_rgb(src: &BgraSurface, fallback: Color) -> Color {
    let (mut sr, mut sg, mut sb, mut sw) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for px in src.pixels.as_chunks::<4>().0 {
        let a = f64::from(px[3]) / 255.0;
        if a < 0.15 {
            continue;
        }
        let r = (f64::from(px[2]) / 255.0 / a).clamp(0.0, 1.0);
        let g = (f64::from(px[1]) / 255.0 / a).clamp(0.0, 1.0);
        let b = (f64::from(px[0]) / 255.0 / a).clamp(0.0, 1.0);
        let chroma = r.max(g).max(b) - r.min(g).min(b);
        let w = a * (0.15 + chroma * chroma * 4.0);
        sr += r * w;
        sg += g * w;
        sb += b * w;
        sw += w;
    }
    if sw <= 1e-4 {
        fallback
    } else {
        Color {
            r: (sr / sw) as f32,
            g: (sg / sw) as f32,
            b: (sb / sw) as f32,
            a: 1.0,
        }
    }
}

fn sample_bilinear_premul(src: &BgraSurface, x: f32, y: f32) -> (f32, f32, f32, f32) {
    let (x0, y0) = (x.floor() as isize, y.floor() as isize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let p00 = fetch_premul(src, x0, y0);
    let p10 = fetch_premul(src, x0 + 1, y0);
    let p01 = fetch_premul(src, x0, y0 + 1);
    let p11 = fetch_premul(src, x0 + 1, y0 + 1);
    let mix = |a: f32, b: f32, c: f32, d: f32| {
        let top = a + (b - a) * fx;
        let bot = c + (d - c) * fx;
        top + (bot - top) * fy
    };
    (
        mix(p00.0, p10.0, p01.0, p11.0),
        mix(p00.1, p10.1, p01.1, p11.1),
        mix(p00.2, p10.2, p01.2, p11.2),
        mix(p00.3, p10.3, p01.3, p11.3),
    )
}

fn fetch_premul(src: &BgraSurface, x: isize, y: isize) -> (f32, f32, f32, f32) {
    if x < 0 || y < 0 || x >= src.width as isize || y >= src.height as isize {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let idx = (y as usize * src.width as usize + x as usize) * 4;
    let Some(s) = src.pixels.get(idx..idx + 4) else {
        return (0.0, 0.0, 0.0, 0.0);
    };
    (
        f32::from(s[0]) / 255.0,
        f32::from(s[1]) / 255.0,
        f32::from(s[2]) / 255.0,
        f32::from(s[3]) / 255.0,
    )
}

fn write_premul_bgra(pixels: &mut [u8], y: u32, x: u32, width: u32, rgba: [f32; 4]) {
    let idx = (y as usize * width as usize + x as usize) * 4;
    if let Some(dst) = pixels.get_mut(idx..idx + 4) {
        pack_premul_pixel(dst, rgba[2], rgba[1], rgba[0], rgba[3]);
    }
}

#[inline]
fn pack_premul_pixel(dst: &mut [u8], b: f32, g: f32, r: f32, a: f32) {
    let a_u8 = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    dst[0] = ((b.clamp(0.0, 1.0) * 255.0).round() as u8).min(a_u8);
    dst[1] = ((g.clamp(0.0, 1.0) * 255.0).round() as u8).min(a_u8);
    dst[2] = ((r.clamp(0.0, 1.0) * 255.0).round() as u8).min(a_u8);
    dst[3] = a_u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::resolve_default_theme;

    fn sample_icon(size: u32) -> BgraSurface {
        let mut s = BgraSurface {
            width: size,
            height: size,
            pixels: vec![0; (size * size * 4) as usize],
        };
        let m = size / 6;
        for y in m..(size - m) {
            for x in m..(size - m) {
                write_premul_bgra(
                    &mut s.pixels,
                    y,
                    x,
                    size,
                    [56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 1.0],
                );
            }
        }
        s
    }

    #[test]
    fn all_six_icon_looks_produce_valid_deterministic_premultiplied_bgra() {
        assert_eq!(IconLook::ALL.len(), 6);
        let src = sample_icon(32);
        let ctx = IconBakeContext::from_theme(&resolve_default_theme());
        for look in IconLook::ALL {
            let baked = bake_icon_look(&src, look, &ctx);
            assert_eq!(baked, bake_icon_look(&src, look, &ctx));
            assert!(baked.is_valid());
            assert!(baked
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
            assert!(baked.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            if look == IconLook::Original {
                assert_eq!(baked, src);
            } else {
                assert_ne!(baked, src);
            }
        }
    }

    #[test]
    fn high_contrast_bypasses_looks_and_invalid_sizes_never_panic() {
        let src = sample_icon(24);
        let mut ctx = IconBakeContext::from_theme(&resolve_default_theme());
        ctx.high_contrast = true;
        for look in IconLook::ALL {
            assert_eq!(bake_icon_look(&src, look, &ctx), src);
        }
        assert!(BgraSurface::new_transparent(0, 32).is_none());
        assert!(BgraSurface::new_transparent(1024, 1024).is_none());
        assert_eq!(
            IconLook::from_str_lossy("  LIQUID-GLASS "),
            IconLook::LiquidGlass
        );
        assert_eq!(
            normalize_app_override_key("  Microsoft.WindowsTerminal  "),
            "microsoft.windowsterminal"
        );
    }
}
