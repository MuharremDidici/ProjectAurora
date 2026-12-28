//! Desktop Widget skin frame helpers (delegating all 6 Aurora Crystal v9 skins to [`super::skins`]),
//! quiet card header typography, and [`DesktopCanvas`] skin/variant mutation methods.

use aurora_core::tokens::is_valid_hex_color;
use aurora_core::Color;
use aurora_design::TypeRole;
use aurora_render::{Painter, RectF, TextAlign, TextLayoutCache};

use crate::desktop::canvas::DesktopCanvas;
use crate::desktop::canvas_hit::{next_skin, next_variant_for_kind};
use crate::desktop::skins::paint_skin_surface;
use crate::traits::{DesktopRenderContext, DesktopWidgetSkin};

/// Resolves the active accent color for a desktop widget (honoring optional valid `accent_hex`).
pub fn widget_accent_color(ctx: &DesktopRenderContext<'_>) -> Color {
    if ctx.theme.is_high_contrast {
        return ctx.theme.accent_primary;
    }
    ctx.instance
        .accent_hex
        .as_deref()
        .filter(|h| is_valid_hex_color(h))
        .map(Color::from_hex)
        .unwrap_or(ctx.theme.accent_primary)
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
