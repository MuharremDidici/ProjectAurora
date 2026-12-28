//! Shared crisp GPU [`IconAtlas`] resolution and fallback drawing helpers across the Dock,
//! System Tray popover, App Context Menu, and OmniSearch.
//!
//! Draws real premultiplied GPU `ID2D1Bitmap1` textures crisply (full native alpha crispness for
//! [`IconLook::Original`] and rounded corners for stylized looks), falling back across polarity
//! or to `Original` during live theme transitions and rendering a letter monogram ONLY when
//! `IconAtlas` does not yet hold any bitmap for that key.

use aurora_core::{Color, ColorMode};
use aurora_design::{IconBakeContext, IconLook, ThemeSnapshot, TypeRole};
use aurora_render::{IconAtlas, IconAtlasKey, Painter, RectF, TextAlign, TextLayoutCache};

/// Returns the rounded clip radius for an atlas icon:
/// - `0.0` for [`IconLook::Original`] (preserves full native alpha silhouette with zero cage)
/// - Proportional squircle radius for stylized looks (`LiquidGlass`, `Frosted`, `Squircle`, etc.)
pub fn icon_corner_radius(look: IconLook, rect: RectF) -> f32 {
    match look {
        IconLook::Original => 0.0,
        IconLook::LiquidGlass
        | IconLook::Frosted
        | IconLook::Monochrome
        | IconLook::Squircle
        | IconLook::MinimalLine => (rect.w.min(rect.h) * 0.22).clamp(4.0, 10.0),
    }
}

/// Attempts to resolve and draw a real premultiplied GPU `ID2D1Bitmap1` from `atlas` for the
/// first matching non-empty candidate key in `icon_keys`.
///
/// Lookup priority per candidate key:
/// 1. Exact `(key, look, theme.color_mode, theme.is_high_contrast)`
/// 2. Same polarity with [`IconLook::Original`] (if `look != Original` and re-bake is in flight)
/// 3. Opposite polarity `ColorMode` with `look`, then [`IconLook::Original`] (zero flash during
///    live Dark <-> Light theme switching before background re-bake completes)
pub fn draw_atlas_icon_with_fallback(
    painter: &Painter<'_>,
    atlas: &mut IconAtlas,
    device_generation: u64,
    icon_keys: &[&str],
    look: IconLook,
    theme: &ThemeSnapshot,
    rect: RectF,
) -> bool {
    let primary_ctx = IconBakeContext::from_theme(theme);
    let opposite_mode = match theme.color_mode {
        ColorMode::Dark => ColorMode::Light,
        ColorMode::Light => ColorMode::Dark,
    };
    let opposite_ctx = IconBakeContext {
        color_mode: opposite_mode,
        high_contrast: theme.is_high_contrast,
        ..primary_ctx
    };

    for raw_key in icon_keys {
        let key_str = raw_key.trim();
        if key_str.is_empty() {
            continue;
        }
        let exact = IconAtlasKey::new(key_str, look, &primary_ctx);
        if painter.draw_atlas_icon(
            atlas,
            device_generation,
            &exact,
            rect,
            icon_corner_radius(look, rect),
        ) {
            return true;
        }
        if look != IconLook::Original {
            let orig = IconAtlasKey::new(key_str, IconLook::Original, &primary_ctx);
            if painter.draw_atlas_icon(atlas, device_generation, &orig, rect, 0.0) {
                return true;
            }
        }
        let alt_look = IconAtlasKey::new(key_str, look, &opposite_ctx);
        if painter.draw_atlas_icon(
            atlas,
            device_generation,
            &alt_look,
            rect,
            icon_corner_radius(look, rect),
        ) {
            return true;
        }
        if look != IconLook::Original {
            let alt_orig = IconAtlasKey::new(key_str, IconLook::Original, &opposite_ctx);
            if painter.draw_atlas_icon(atlas, device_generation, &alt_orig, rect, 0.0) {
                return true;
            }
        }
    }
    false
}

/// Draws a clean letter-monogram placeholder strictly when `IconAtlas` does not yet hold
/// a premultiplied bitmap for the application or tray item.
#[allow(clippy::too_many_arguments)]
pub fn draw_icon_monogram_fallback(
    painter: &Painter<'_>,
    rect: RectF,
    radius: f32,
    label: &str,
    default_initial: &str,
    role: TypeRole,
    ink: Color,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    painter.fill_rounded_rect(rect, radius, theme.surface_elevated);
    painter.stroke_rounded_rect(rect, radius, theme.border_subtle, 1.0, false);
    let initial: String = label
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| default_initial.to_string());
    painter.draw_text_role(
        &initial,
        rect,
        role,
        ink,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );
}
