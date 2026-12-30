//! Album artwork GPU rendering & dynamic dominant-color extraction for Flagship Media styles.
//! Renders live GSMTC thumbnails resident in `IconAtlas` (`__media_art__`) or falls back to a
//! bespoke multi-layered editorial/synthwave cover (zero flat placeholder rectangles!).

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::{Color, ColorMode};
use aurora_design::{IconBakeContext, IconLook, ThemeSnapshot};
use aurora_render::{IconAtlas, IconAtlasKey, Painter, RectF};

use crate::data::WidgetDataSnapshot;

/// Resolves a rich dynamic accent color for the currently playing album.
pub fn album_dominant_color(data: &WidgetDataSnapshot, fallback: Color) -> Color {
    if let Some(hex) = data
        .media_accent_hex
        .as_deref()
        .filter(|h| is_valid_hex_color(h))
    {
        return Color::from_hex(hex);
    }
    if !data.media.has_session || data.media.title.is_empty() {
        return fallback;
    }
    let palette = [
        "#8B5CF6", "#EC4899", "#0EA5E9", "#F97316", "#10B981", "#6366F1",
    ];
    let hash: usize = data
        .media
        .title
        .bytes()
        .chain(data.media.artist.bytes())
        .fold(17usize, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(b as usize)
        });
    Color::from_hex(palette[hash % palette.len()])
}

/// Draws REAL live GSMTC album artwork from `IconAtlas` (`media_artwork_key` / `"__media_art__"`)
/// or falls back to a bespoke layered editorial procedural album cover.
#[allow(clippy::too_many_arguments)]
pub fn draw_album_artwork(
    p: &Painter<'_>,
    mut atlas: Option<&mut IconAtlas>,
    dev_gen: u64,
    r: RectF,
    radius: f32,
    data: &WidgetDataSnapshot,
    accent: Color,
    theme: &ThemeSnapshot,
) -> bool {
    if let Some(ref mut atl) = atlas {
        let requested_key = data
            .media_artwork_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("__media_art__");
        let primary_ctx = IconBakeContext::from_theme(theme);
        let opposite_mode = match theme.color_mode {
            ColorMode::Dark => ColorMode::Light,
            ColorMode::Light => ColorMode::Dark,
        };
        // `IconAtlasKey` hashes `(id, look, color_mode, high_contrast)`, so probe all four
        // `(ColorMode, high_contrast)` slots (starting with current/non-HC) plus `"__media_art__"`
        // fallback so real GSMTC cover art stays rock-solid across every theme transition.
        let contexts = [
            IconBakeContext {
                color_mode: theme.color_mode,
                high_contrast: theme.is_high_contrast,
                ..primary_ctx
            },
            IconBakeContext {
                color_mode: theme.color_mode,
                high_contrast: false,
                ..primary_ctx
            },
            IconBakeContext {
                color_mode: opposite_mode,
                high_contrast: false,
                ..primary_ctx
            },
            IconBakeContext {
                color_mode: opposite_mode,
                high_contrast: true,
                ..primary_ctx
            },
            IconBakeContext {
                color_mode: theme.color_mode,
                high_contrast: true,
                ..primary_ctx
            },
        ];
        let keys: [&str; 2] = [requested_key, "__media_art__"];
        let art_rim = if theme.color_mode == ColorMode::Light {
            Color::rgba(15, 23, 42, 0.09)
        } else {
            Color::WHITE.with_alpha(0.18)
        };
        for key_str in keys {
            for bctx in &contexts {
                let key = IconAtlasKey::new(key_str, IconLook::Original, bctx);
                if p.draw_atlas_icon(atl, dev_gen, &key, r, radius) {
                    p.stroke_rounded_rect(r, radius, art_rim, 1.0, false);
                    return true;
                }
            }
            if requested_key == "__media_art__" {
                break;
            }
        }
    }

    // Bespoke procedural editorial synthwave album cover artwork
    let clipped = p.push_rounded_clip(r, radius);
    p.fill_linear_gradient_rounded(
        r,
        0.0,
        Color::from_hex("#16113A"),
        Color::from_hex("#0A0D18"),
        true,
    );
    p.fill_radial_glow(
        r.x + r.w * 0.72,
        r.y + r.h * 0.28,
        r.w * 0.68,
        r.h * 0.68,
        accent.with_alpha(0.76),
    );
    p.fill_radial_glow(
        r.x + r.w * 0.22,
        r.y + r.h * 0.78,
        r.w * 0.56,
        r.h * 0.52,
        Color::from_hex("#EC4899").with_alpha(0.45),
    );
    let orb_x = r.x + r.w * 0.62;
    let orb_y = r.y + r.h * 0.42;
    let orb_r = r.w.min(r.h) * 0.22;
    p.fill_radial_glow(
        orb_x,
        orb_y,
        orb_r * 2.2,
        orb_r * 2.2,
        Color::from_hex("#FDE68A").with_alpha(0.44),
    );
    p.fill_circle(
        orb_x,
        orb_y,
        orb_r,
        Color::from_hex("#FDE68A").with_alpha(0.92),
    );
    p.stroke_circle(
        r.center_x(),
        r.center_y(),
        r.w.min(r.h) * 0.38,
        Color::rgba(255, 255, 255, 0.22),
        1.0,
        false,
    );
    let base_y = r.bottom();
    let pts = [
        (r.x, base_y),
        (r.x + r.w * 0.24, r.y + r.h * 0.64),
        (r.x + r.w * 0.48, r.y + r.h * 0.78),
        (r.x + r.w * 0.74, r.y + r.h * 0.58),
        (r.right(), r.y + r.h * 0.72),
        (r.right(), base_y),
    ];
    p.draw_chamfered_shell(
        &pts,
        Color::rgba(10, 12, 24, 0.72),
        Color::rgba(8, 10, 20, 0.92),
        Color::rgba(255, 255, 255, 0.14),
        Color::TRANSPARENT,
        0.7,
    );
    if clipped {
        p.pop_rounded_clip();
    }
    p.stroke_rounded_rect(r, radius, Color::rgba(255, 255, 255, 0.24), 1.0, false);
    false
}
