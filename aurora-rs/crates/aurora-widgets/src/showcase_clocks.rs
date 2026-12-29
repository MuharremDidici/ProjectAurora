//! Headless high-DPI GPU golden PNG showcase for ALL 10 Horological Masterpiece Desktop
//! Clock Styles (`desktop-clocks-horology-150dpi.png`): rendered side-by-side in Dark
//! (Tahoe Liquid Glass) and Porcelain Light (Porcelain Silk) at 150% DPI (`2520 x 1710 px`).

use std::path::Path;

use anyhow::Result;
use aurora_core::{Color, DesktopWidgetInstance};
use aurora_design::{resolve_theme_by_id, TypeRole, WindowsSystemPalette};
use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::widgets_variants::desktop_widget_variants;
use crate::desktop::DesktopCanvas;
use crate::registry::WidgetRegistry;
use crate::showcase_atelier::draw_studio_wallpaper;

fn skin_for_clock_variant(var_id: &str, light: bool) -> &'static str {
    if light {
        match var_id {
            "word-clock" | "solar-horizon" => "clear-crystal",
            _ => "porcelain-matte",
        }
    } else {
        match var_id {
            "analog" | "chronograph" | "nixie-tube" | "dot-matrix" => "hardware-dial",
            "word-clock" | "solar-horizon" => "liquid-glass",
            _ => "clear-crystal",
        }
    }
}

fn build_horology_clock_canvas(light: bool) -> (DesktopCanvas, Vec<(f32, f32, String)>) {
    let mut canvas = DesktopCanvas::new(780.0, 1020.0);
    canvas.set_sync_theme_to_widgets(false);
    let mut captions = Vec::new();
    let variants = desktop_widget_variants("clock");

    let card_w = 374.0_f32;
    let card_h = 174.0_f32;
    let col_gap = 16.0_f32;
    let row_pitch = 200.0_f32;

    for (idx, &(var_id, label_tr)) in variants.iter().take(10).enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let x = 8.0 + col as f32 * (card_w + col_gap);
        let cap_y = 6.0 + row as f32 * row_pitch;
        let card_y = cap_y + 18.0;
        let id = format!("hc-{idx}-{var_id}");
        let skin = skin_for_clock_variant(var_id, light);

        canvas.widgets.push(DesktopWidgetInstance {
            id: id.clone(),
            kind: "clock".into(),
            variant: var_id.into(),
            skin: skin.into(),
            size: "M".into(),
            x: x.round() as i32,
            y: card_y.round() as i32,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        });
        canvas.custom_sizes.insert(id, (card_w, card_h));
        captions.push((
            x + 2.0,
            cap_y,
            format!("{}. {}  (`{}`)", idx + 1, label_tr, var_id),
        ));
    }
    (canvas, captions)
}

/// Renders ALL 10 Horological Masterpiece Desktop Clock styles side-by-side in Dark &
/// Porcelain Light (`desktop-clocks-horology-150dpi.png`, `2520 x 1710 px` at `144 DPI`).
pub fn render_desktop_clocks_horology_showcase(
    gpu: &GpuContext,
    registry: &WidgetRegistry,
    data: &WidgetDataSnapshot,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1680.0_f32;
    let h_dip = 1140.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let dark_theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light_theme = resolve_theme_by_id("aurora-glass-light", &win, None);

    let (dark_canvas, dark_caps) = build_horology_clock_canvas(false);
    let (light_canvas, light_caps) = build_horology_clock_canvas(true);
    let mut tc = TextLayoutCache::new();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#090C12"));
        p.draw_text_role(
            "Aurora Crystal v9 · 10 Horological Masterpiece Desktop Clock Styles — Dark & Porcelain Light (150% DPI · Pure Native Direct2D)",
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
        let panel_h = 1068.0_f32;
        let left_stage = RectF::new(28.0, 50.0, panel_w, panel_h);
        let right_stage = RectF::new(w - 28.0 - panel_w, 50.0, panel_w, panel_h);

        for (stage, light, hdr, canvas, caps, theme) in [
            (
                left_stage,
                false,
                "Tahoe Liquid Glass (Dark) · Editoryal · Braun AW10 · Kelime · Flip · Yörünge · SBB · Kronograf · Nixie · LED · Güneş Ufku",
                &dark_canvas,
                &dark_caps,
                &dark_theme,
            ),
            (
                right_stage,
                true,
                "Porcelain Silk (Light) · All 10 Watchmaking & Industrial-Design Clocks · WCAG AAA Contrast · 150% DPI",
                &light_canvas,
                &light_caps,
                &light_theme,
            ),
        ] {
            let clipped = p.push_rounded_clip(stage, 18.0);
            draw_studio_wallpaper(p, stage, light);
            p.draw_text_role(
                hdr,
                RectF::new(stage.x + 18.0, stage.y + 10.0, stage.w - 36.0, 16.0),
                TypeRole::MicroBadge,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );

            let ox = stage.x + 12.0;
            let oy = stage.y + 30.0;
            for (cx, cy, label) in caps {
                p.draw_text_role(
                    label,
                    RectF::new(ox + *cx, oy + *cy, 370.0, 16.0),
                    TypeRole::ChipPrimary,
                    theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    scale,
                    &mut tc,
                );
            }
            let _frame = canvas.paint_at_origin(
                ox, oy, p, &mut tc, registry, theme, scale, data, 1, 1, true,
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
