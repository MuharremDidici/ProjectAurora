//! Desktop Widget skin frame helpers (delegating both theme-synced rendering and all 6 explicit
//! Aurora Crystal v9 skins to [`super::skins`]), quiet card header typography, and [`DesktopCanvas`]
//! skin/theme-sync/variant mutation methods.

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::{Color, ColorMode};
use aurora_design::{MaterialKind, RadiusProfile, TypeRole};
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::desktop::canvas::DesktopCanvas;
use crate::desktop::canvas_hit::{next_skin, next_variant_for_kind};
use crate::desktop::skins::paint_skin_surface;
use crate::traits::{DesktopRenderContext, DesktopWidgetSkin};

/// Resolves the active accent color for a desktop widget.
/// When `sync_theme_to_widgets` is enabled or High Contrast is active, the active theme's
/// `accent_primary` leads directly; otherwise optional valid per-widget `accent_hex` applies.
pub fn widget_accent_color(ctx: &DesktopRenderContext<'_>) -> Color {
    if ctx.theme.is_high_contrast || ctx.sync_theme_to_widgets {
        return ctx.theme.accent_primary;
    }
    ctx.instance
        .accent_hex
        .as_deref()
        .filter(|h| is_valid_hex_color(h))
        .map(Color::from_hex)
        .unwrap_or(ctx.theme.accent_primary)
}

/// Paints a Desktop Widget container seamlessly inheriting the active [`aurora_design::ThemeSnapshot`]
/// material (`theme.material`), surface opacity, radius profile, contrast-boosted borders, and accent.
pub(crate) fn paint_theme_synced_surface(
    p: &Painter<'_>,
    ctx: &DesktopRenderContext<'_>,
    r: RectF,
    base_radius: f32,
) -> f32 {
    let theme = ctx.theme;
    let is_light = theme.color_mode == ColorMode::Light;
    let radius = match theme.radius_profile {
        RadiusProfile::Sharp => (base_radius * 0.55).max(8.0),
        RadiusProfile::Squircle => base_radius,
        RadiusProfile::Capsule => (base_radius * 1.15).min(24.0),
    };

    let mut mat = theme.material;
    let has_user_opacity = ctx.instance.opacity.is_some();
    if let Some(op) = ctx.instance.opacity {
        mat = mat.with_user_opacity(op);
    }
    let high_contrast_border = !theme.is_high_contrast && theme.material.border_width_dip > 1.12;
    if !theme.is_high_contrast && !high_contrast_border {
        if is_light {
            // Lift Light Mode surfaces toward macOS Sonoma/Sequoia luminous frosted glass
            // while preserving subtle theme warmth without flat lavender/beige plastic fills.
            let lifted_rgb = Color::WHITE.lerp(theme.surface1, 0.18);
            let alpha = if has_user_opacity {
                mat.tint_color.a
            } else {
                match mat.kind {
                    MaterialKind::PorcelainMatte => 0.90,
                    MaterialKind::LiquidGlass => 0.72,
                    MaterialKind::FrostedMica => 0.80,
                    _ => 0.76,
                }
            };
            mat.tint_color = lifted_rgb.with_alpha(alpha);
            mat.atmospheric_hue_alpha = mat.atmospheric_hue_alpha.min(0.025);
            mat.rim.key_light_color = Color::rgba(255, 255, 255, 0.88);
            mat.rim.exit_light_color = Color::rgba(15, 23, 42, 0.06);
            mat.rim.stroke_dip = 1.0;
            mat.border_width_dip = 1.0;
            mat.lift_shadow.color = Color::rgba(15, 23, 42, 0.13);
            mat.contact_shadow.color = Color::rgba(15, 23, 42, 0.07);
        } else {
            mat.atmospheric_hue_alpha = mat.atmospheric_hue_alpha.min(0.055);
            mat.rim.key_light_color = Color::WHITE.with_alpha(0.20);
            mat.rim.exit_light_color = Color::WHITE.with_alpha(0.05);
            mat.rim.stroke_dip = 1.0;
            mat.border_width_dip = 1.0;
        }
    }
    p.draw_crystal_surface(r, radius, theme, &mat, true);

    if theme.is_high_contrast {
        return radius;
    }

    match mat.kind {
        MaterialKind::LiquidGlass => {
            let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
            let gloss_h = (r.h * 0.38).clamp(22.0, 76.0);
            let gloss_top = Color::rgba(255, 255, 255, if is_light { 0.48 } else { 0.14 });
            p.fill_linear_gradient_rounded(
                RectF::new(r.x, r.y, r.w, gloss_h),
                0.0,
                gloss_top,
                gloss_top.with_alpha(0.0),
                true,
            );
            p.fill_radial_glow(
                r.center_x(),
                r.bottom() - 4.0,
                r.w * 0.50,
                r.h * 0.24,
                theme
                    .accent_primary
                    .with_alpha(if is_light { 0.04 } else { 0.10 }),
            );
            if clipped {
                p.pop_rounded_clip();
            }
        }
        MaterialKind::PorcelainMatte => {
            if is_light {
                let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
                let sheen_h = (r.h * 0.28).clamp(18.0, 56.0);
                p.fill_linear_gradient_rounded(
                    RectF::new(r.x, r.y, r.w, sheen_h),
                    0.0,
                    Color::rgba(255, 255, 255, 0.55),
                    Color::rgba(255, 255, 255, 0.0),
                    true,
                );
                if clipped {
                    p.pop_rounded_clip();
                }
            }
            let top_bevel = Color::rgba(255, 255, 255, if is_light { 0.94 } else { 0.14 });
            p.draw_line(
                r.x + radius,
                r.y + 1.0,
                r.right() - radius,
                r.y + 1.0,
                top_bevel,
                1.0,
                false,
            );
        }
        MaterialKind::ClearCrystal | MaterialKind::FrostedMica => {
            let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
            let sheen_h = (r.h * 0.34).clamp(20.0, 64.0);
            let sheen_top = Color::rgba(255, 255, 255, if is_light { 0.38 } else { 0.08 });
            p.fill_linear_gradient_rounded(
                RectF::new(r.x, r.y, r.w, sheen_h),
                0.0,
                sheen_top,
                sheen_top.with_alpha(0.0),
                true,
            );
            if clipped {
                p.pop_rounded_clip();
            }
            let top_col = if is_light {
                Color::rgba(255, 255, 255, 0.86)
            } else {
                Color::WHITE.with_alpha(0.20)
            };
            p.draw_line(
                r.x + radius * 0.72,
                r.y + 1.0,
                r.right() - radius * 0.72,
                r.y + 1.0,
                top_col,
                1.0,
                false,
            );
        }
        MaterialKind::OledInk | MaterialKind::ForcedHighContrast => {}
    }

    // Whisper-delicate specular hairline by default; reserve `border_strong` for high `contrast_boost`.
    if high_contrast_border {
        p.stroke_rounded_rect(
            r,
            radius,
            theme
                .border_strong
                .with_alpha(if is_light { 0.72 } else { 0.80 }),
            theme.material.border_width_dip.max(1.0),
            false,
        );
    } else {
        let hairline = if is_light {
            Color::rgba(15, 23, 42, 0.08)
        } else {
            Color::WHITE.with_alpha(0.11)
        };
        p.stroke_rounded_rect(r, radius, hairline, 1.0, false);
        if is_light {
            p.stroke_rounded_rect(
                r.inset(1.0, 1.0),
                (radius - 1.0).max(2.0),
                Color::rgba(255, 255, 255, 0.56),
                0.75,
                false,
            );
        }
    }
    radius
}

/// Paints the outer skin container for a Desktop Widget and returns the padded inner content rect.
pub fn paint_desktop_skin_frame(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>) -> RectF {
    paint_skin_surface(p, ctx)
}

/// Draws a quiet, sentence-case widget header kicker + optional muted status pill badge.
pub fn draw_card_header(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    inner: RectF,
    kicker: &str,
    right_tag: Option<&str>,
) -> RectF {
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let kicker_w = if let Some(tag) = right_tag {
        let est_w =
            (tag.chars().count() as f32 * 6.4 + 14.0).clamp(32.0, (inner.w * 0.46).max(40.0));
        let pill_h = 17.0;
        let pill_r = RectF::new(inner.right() - est_w, inner.y - 0.5, est_w, pill_h);
        let (pill_bg, pill_border, pill_ink) = if ctx.theme.is_high_contrast {
            (
                ctx.theme.control_rest,
                ctx.theme.border_strong,
                ctx.theme.text_primary,
            )
        } else if is_light {
            (
                Color::rgba(15, 23, 42, 0.055),
                Color::rgba(15, 23, 42, 0.06),
                ctx.theme.text_secondary,
            )
        } else {
            (
                Color::WHITE.with_alpha(0.08),
                Color::WHITE.with_alpha(0.08),
                ctx.theme.text_secondary,
            )
        };
        p.fill_rounded_rect(pill_r, pill_h * 0.5, pill_bg);
        p.stroke_rounded_rect(pill_r, pill_h * 0.5, pill_border, 0.85, false);
        p.draw_text_role(
            tag,
            pill_r.inset(4.0, 0.0),
            TypeRole::MicroBadge,
            pill_ink,
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
        (pill_r.x - inner.x - 8.0).max(40.0)
    } else {
        inner.w
    };

    p.draw_text_role(
        kicker,
        RectF::new(inner.x, inner.y, kicker_w, 16.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    RectF::new(inner.x, inner.y + 22.0, inner.w, (inner.h - 22.0).max(8.0))
}

impl DesktopCanvas {
    /// Enables or disables automatic theme-to-widget material & palette inheritance.
    pub fn set_sync_theme_to_widgets(&mut self, enabled: bool) {
        self.sync_theme_to_widgets = enabled;
    }

    /// Returns `true` when Desktop Widgets automatically adopt the active theme's material & ink.
    pub fn is_sync_theme_to_widgets(&self) -> bool {
        self.sync_theme_to_widgets
    }

    /// Updates a widget's skin archetype and records an undo snapshot.
    pub fn set_widget_skin(&mut self, id: &str, skin: DesktopWidgetSkin) -> bool {
        let Some(pos) = self.widgets.iter().position(|w| w.id == id) else {
            return false;
        };
        self.push_undo_snapshot();
        if let Some(w) = self.widgets.get_mut(pos) {
            w.skin = skin.as_str().into();
        }
        true
    }

    /// Applies one of the 6 Aurora Crystal v9 skins to EVERY desktop widget and records Undo.
    pub fn set_all_skins(&mut self, skin_id: &str) -> bool {
        if self.widgets.is_empty() {
            return false;
        }
        let skin = DesktopWidgetSkin::from_str_lossy(skin_id);
        self.push_undo_snapshot();
        for w in &mut self.widgets {
            w.skin = skin.as_str().into();
        }
        true
    }

    /// Returns the active desktop skin (from the first widget, defaulting to `ClearCrystal`).
    pub fn active_global_skin(&self) -> DesktopWidgetSkin {
        self.widgets
            .first()
            .map(|w| DesktopWidgetSkin::from_str_lossy(&w.skin))
            .unwrap_or_default()
    }

    /// Cycles ALL desktop widgets simultaneously through all 6 unmistakable Aurora v9 skins.
    pub fn cycle_all_skins(&mut self) -> DesktopWidgetSkin {
        let next = next_skin(self.active_global_skin().as_str());
        let _ = self.set_all_skins(next.as_str());
        next
    }

    /// Cycles a widget through all 6 Aurora Crystal v9 skins and records an undo snapshot.
    pub fn cycle_widget_skin(&mut self, widget_id: &str) -> bool {
        let Some(cur_skin) = self
            .widgets
            .iter()
            .find(|w| w.id == widget_id)
            .map(|w| w.skin.clone())
        else {
            return false;
        };
        self.set_widget_skin(widget_id, next_skin(&cur_skin))
    }

    /// Cycles a widget through its supported visual variants and records an undo snapshot.
    pub fn cycle_widget_variant(&mut self, id: &str) -> bool {
        let Some(pos) = self.widgets.iter().position(|w| w.id == id) else {
            return false;
        };
        let next_var = next_variant_for_kind(&self.widgets[pos].kind, &self.widgets[pos].variant);
        if next_var == self.widgets[pos].variant {
            return false;
        }
        self.push_undo_snapshot();
        self.widgets[pos].variant = next_var;
        true
    }
}
