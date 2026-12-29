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
    if let Some(op) = ctx.instance.opacity {
        mat = mat.with_user_opacity(op);
    }
    p.draw_crystal_surface(r, radius, theme, &mat, true);

    if theme.is_high_contrast {
        return radius;
    }

    match mat.kind {
        MaterialKind::LiquidGlass => {
            let clipped = p.push_rounded_clip(r.inset(1.0, 1.0), (radius - 1.0).max(4.0));
            let gloss_h = (r.h * 0.36).clamp(20.0, 72.0);
            let gloss_top = Color::rgba(255, 255, 255, if is_light { 0.38 } else { 0.14 });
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
                    .with_alpha(if is_light { 0.08 } else { 0.13 }),
            );
            if clipped {
                p.pop_rounded_clip();
            }
        }
        MaterialKind::PorcelainMatte => {
            let top_bevel = Color::rgba(255, 255, 255, if is_light { 0.92 } else { 0.14 });
            p.draw_line(
                r.x + radius,
                r.y + 1.1,
                r.right() - radius,
                r.y + 1.1,
                top_bevel,
                1.1,
                false,
            );
        }
        MaterialKind::ClearCrystal | MaterialKind::FrostedMica => {
            let top_col = if is_light {
                Color::rgba(255, 255, 255, 0.72)
            } else {
                theme.rim_key_light.with_alpha(0.24)
            };
            p.draw_line(
                r.x + radius * 0.75,
                r.y + 1.0,
                r.right() - radius * 0.75,
                r.y + 1.0,
                top_col,
                1.0,
                false,
            );
        }
        MaterialKind::OledInk | MaterialKind::ForcedHighContrast => {}
    }

    // Crisp outer border directly bound to `theme.border_strong` so contrast_boost scales cleanly
    p.stroke_rounded_rect(
        r,
        radius,
        theme
            .border_strong
            .with_alpha(if is_light { 0.78 } else { 0.84 }),
        1.0,
        false,
    );
    radius
}

/// Paints the outer skin container for a Desktop Widget and returns the padded inner content rect.
pub fn paint_desktop_skin_frame(p: &Painter<'_>, ctx: &DesktopRenderContext<'_>) -> RectF {
    paint_skin_surface(p, ctx)
}

/// Draws a quiet, sentence-case widget header kicker + optional right-aligned status tag.
pub fn draw_card_header(
    p: &Painter<'_>,
    tc: &mut TextLayoutCache,
    ctx: &DesktopRenderContext<'_>,
    inner: RectF,
    kicker: &str,
    right_tag: Option<&str>,
) -> RectF {
    let accent = widget_accent_color(ctx);
    p.draw_text_role(
        kicker,
        RectF::new(inner.x, inner.y, inner.w * 0.65, 16.0),
        TypeRole::SectionKicker,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        tc,
    );
    if let Some(tag) = right_tag {
        p.draw_text_role(
            tag,
            RectF::new(inner.x + inner.w * 0.55, inner.y, inner.w * 0.45, 16.0),
            TypeRole::ControlNumeric,
            accent,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            tc,
        );
    }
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
