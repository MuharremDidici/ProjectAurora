//! Headless high-DPI GPU golden PNG showcase for the Desktop Widget Atelier Canvas
//! (`desktop-widgets-atelier-150dpi.png`: Dark Tahoe Liquid Glass vs Light Porcelain Silk).

use std::path::Path;

use anyhow::Result;
use aurora_core::{Color, DesktopWidgetInstance};
use aurora_design::{resolve_theme_by_id, TypeRole, WindowsSystemPalette};
use aurora_render::{
    render_offscreen_to_png, GpuContext, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::data::WidgetDataSnapshot;
use crate::desktop::DesktopCanvas;
use crate::registry::WidgetRegistry;

pub(crate) fn draw_studio_wallpaper(p: &Painter<'_>, r: RectF, light: bool) {
    if light {
        p.fill_linear_gradient_rounded(
            r,
            0.0,
            Color::from_hex("#DCE6F2"),
            Color::from_hex("#EDE8DF"),
            true,
        );
        p.fill_radial_glow(
            r.x + r.w * 0.22,
            r.y + r.h * 0.22,
            r.w * 0.42,
            r.h * 0.45,
            Color::from_hex("#93C5FD").with_alpha(0.30),
        );
        p.fill_radial_glow(
            r.x + r.w * 0.78,
            r.y + r.h * 0.74,
            r.w * 0.42,
            r.h * 0.48,
            Color::from_hex("#FDBA74").with_alpha(0.24),
        );
    } else {
        p.fill_linear_gradient_rounded(
            r,
            0.0,
            Color::from_hex("#071022"),
            Color::from_hex("#11223E"),
            true,
        );
        p.fill_radial_glow(
            r.x + r.w * 0.20,
            r.y + r.h * 0.20,
            r.w * 0.40,
            r.h * 0.50,
            Color::from_hex("#0EA5E9").with_alpha(0.28),
        );
        p.fill_radial_glow(
            r.x + r.w * 0.78,
            r.y + r.h * 0.30,
            r.w * 0.38,
            r.h * 0.52,
            Color::from_hex("#6366F1").with_alpha(0.25),
        );
        p.fill_radial_glow(
            r.x + r.w * 0.50,
            r.y + r.h * 0.85,
            r.w * 0.48,
            r.h * 0.38,
            Color::from_hex("#14B8A6").with_alpha(0.20),
        );
    }
}

fn build_atelier_panel_canvas(light: bool) -> DesktopCanvas {
    let mut canvas = DesktopCanvas::new(776.0, 980.0);
    canvas.set_sync_theme_to_widgets(false);
    let card_skin = if light {
        "porcelain-matte"
    } else {
        "clear-crystal"
    };
    let glass_skin = if light {
        "clear-crystal"
    } else {
        "liquid-glass"
    };
    let dial_skin = if light {
        "porcelain-matte"
    } else {
        "hardware-dial"
    };
    let mk =
        |id: &str, kind: &str, variant: &str, skin: &str, x: i32, y: i32| DesktopWidgetInstance {
            id: id.into(),
            kind: kind.into(),
            variant: variant.into(),
            skin: skin.into(),
            size: "M".into(),
            x,
            y,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        };
    canvas.widgets = vec![
        mk("at-brief", "daily-brief", "brief", card_skin, 12, 12),
        mk("at-weather", "weather", "default", glass_skin, 12, 200),
        mk("at-system", "system", "default", dial_skin, 12, 404),
        mk("at-cal", "calendar", "today", card_skin, 12, 608),
        mk("at-media", "media", "default", glass_skin, 12, 822),
        mk("at-clock", "clock", "default", "frameless", 396, 12),
        mk("at-bat", "battery", "default", card_skin, 396, 182),
        mk("at-focus", "focus-rings", "default", card_skin, 396, 370),
        mk("at-ai", "ai-quota", "default", dial_skin, 396, 574),
        mk("at-pomo", "pomodoro", "default", card_skin, 396, 790),
    ];
    canvas
}

/// Renders the full `atelier-showcase` Desktop Widget Canvas in both **Dark (Tahoe Liquid Glass)**
/// and **Porcelain Light (Porcelain Silk)** at `dpi` (`144.0` = 150% DPI -> `2520 x 1638 px`).
pub fn render_desktop_widgets_atelier_showcase(
    gpu: &GpuContext,
    registry: &WidgetRegistry,
    data: &WidgetDataSnapshot,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1680.0_f32;
    let h_dip = 1092.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let dark_theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light_theme = resolve_theme_by_id("aurora-glass-light", &win, None);

    let dark_canvas = build_atelier_panel_canvas(false);
    let light_canvas = build_atelier_panel_canvas(true);
    let mut tc = TextLayoutCache::new();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#090C12"));

        p.draw_text_role(
            "Aurora Crystal v9 · Native HWND_BOTTOM Desktop Widgets — Atelier Showcase (Dark & Porcelain Light · 150% DPI)",
            RectF::new(28.0, 14.0, w - 56.0, 26.0),
            TypeRole::SectionTitle,
            Color::from_hex("#F8FAFC"),
            TextAlign::Left,
            true,
            false,
            scale,
            &mut tc,
        );

        let panel_w = 804.0_f32;
        let panel_h = 1022.0_f32;
        let left_stage = RectF::new(28.0, 50.0, panel_w, panel_h);
        let right_stage = RectF::new(w - 28.0 - panel_w, 50.0, panel_w, panel_h);

        for (stage, light, label, canvas, theme) in [
            (
                left_stage,
                false,
                "Tahoe Liquid Glass (Dark) · ClearCrystal · LiquidGlass · Frameless · HardwareDial",
                &dark_canvas,
                &dark_theme,
            ),
            (
                right_stage,
                true,
                "Porcelain Silk (Light) · PorcelainMatte · ClearCrystal · Frameless · WCAG AAA Ink",
                &light_canvas,
                &light_theme,
            ),
        ] {
            let clipped = p.push_rounded_clip(stage, 18.0);
            draw_studio_wallpaper(p, stage, light);
            p.draw_text_role(
                label,
                RectF::new(stage.x + 18.0, stage.y + 10.0, stage.w - 36.0, 18.0),
                TypeRole::SectionKicker,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            let _frame = canvas.paint_at_origin(
                stage.x + 14.0,
                stage.y + 32.0,
                p,
                &mut tc,
                registry,
                theme,
                scale,
                data,
                1,
                1,
                true,
            );
            if clipped {
                p.pop_rounded_clip();
            }
            p.stroke_rounded_rect(
                stage,
                18.0,
                theme.border_strong.with_alpha(0.55),
                1.0,
                false,
            );
        }
    })
}
