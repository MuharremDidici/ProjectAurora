//! Headless high-DPI GPU golden PNG showcase for the expanded Wave 11 Desktop Widget styles
//! (`desktop-styles-gallery-150dpi.png`): showcases 14 brand-new museum-grade styles side-by-side
//! in Dark (Tahoe Liquid Glass) and Porcelain Light (Porcelain Silk) at 150% DPI (`2520 x 2160 px`).

use std::path::Path;

use anyhow::Result;
use aurora_core::{Color, DesktopWidgetInstance};
use aurora_design::{resolve_theme_by_id, TypeRole, WindowsSystemPalette};
use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextAlign, TextLayoutCache};

use crate::data::WidgetDataSnapshot;
use crate::desktop::DesktopCanvas;
use crate::registry::WidgetRegistry;
use crate::showcase_atelier::draw_studio_wallpaper;

fn mk_gallery_card(
    id: &str,
    kind: &str,
    variant: &str,
    skin: &str,
    x: i32,
    y: i32,
) -> DesktopWidgetInstance {
    DesktopWidgetInstance {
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
        note_text: (kind == "notes").then(|| {
            if variant == "terminal-mono" {
                "cargo test -p aurora-widgets\n// 0 unwrap · 0 WebView2\nfn render() -> Ok(())"
                    .into()
            } else {
                "Wave 11: 6 Dock Media stili + 23 Masaüstü Widget profesyonel stil galerisi.".into()
            }
        }),
        photo_path: None,
        countdown_title: (kind == "countdown").then(|| "Aurora v9.0 Lansman".into()),
        countdown_date: (kind == "countdown").then(|| "2027-01-15".into()),
    }
}

fn build_styles_gallery_canvas(light: bool) -> DesktopCanvas {
    let mut canvas = DesktopCanvas::new(776.0, 1344.0);
    canvas.set_sync_theme_to_widgets(false);
    let glass = if light {
        "clear-crystal"
    } else {
        "liquid-glass"
    };
    let card = if light {
        "porcelain-matte"
    } else {
        "clear-crystal"
    };
    let dial = if light {
        "porcelain-matte"
    } else {
        "hardware-dial"
    };

    // 7 cards left column, 7 cards right column (strictly zero overlap, fixed 368x174 DIP rhythm)
    let left_specs = [
        ("g-clk-orb", "clock", "orbital", card),
        ("g-wth-grid", "weather", "forecast-grid", glass),
        ("g-sys-braun", "system", "braun-meter", dial),
        ("g-sys-spark", "system", "sparkline-pro", card),
        ("g-bat-card", "battery", "power-card", card),
        ("g-pomo-flip", "pomodoro", "flip-timer", card),
        ("g-note-stk", "notes", "sticky-amber", card),
    ];
    let right_specs = [
        ("g-note-term", "notes", "terminal-mono", dial),
        ("g-cd-flip", "countdown", "flip-days", card),
        ("g-wc-band", "world-clock-desk", "day-night-band", card),
        ("g-st-donut", "storage-desk", "donut-drives", dial),
        ("g-net-spd", "network-desk", "speedometer", card),
        ("g-hab-ring", "habits-desk", "streak-rings", card),
        ("g-pho-film", "photo-frame", "film-strip", card),
    ];

    for (idx, (id, kind, var, skin)) in left_specs.iter().enumerate() {
        let y = 12 + (idx as i32) * 190;
        canvas
            .widgets
            .push(mk_gallery_card(id, kind, var, skin, 12, y));
        canvas.custom_sizes.insert((*id).into(), (368.0, 176.0));
    }
    for (idx, (id, kind, var, skin)) in right_specs.iter().enumerate() {
        let y = 12 + (idx as i32) * 190;
        canvas
            .widgets
            .push(mk_gallery_card(id, kind, var, skin, 396, y));
        canvas.custom_sizes.insert((*id).into(), (368.0, 176.0));
    }
    canvas
}

/// Renders the Wave 11 Desktop Widget Styles Gallery across Dark & Porcelain Light
/// (`desktop-styles-gallery-150dpi.png`, `2520 x 2160 px` at `144 DPI`).
pub fn render_desktop_styles_gallery_showcase(
    gpu: &GpuContext,
    registry: &WidgetRegistry,
    data: &WidgetDataSnapshot,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1680.0_f32;
    let h_dip = 1440.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let dark_theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light_theme = resolve_theme_by_id("aurora-glass-light", &win, None);

    let dark_canvas = build_styles_gallery_canvas(false);
    let light_canvas = build_styles_gallery_canvas(true);
    let mut tc = TextLayoutCache::new();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#090C12"));
        p.draw_text_role(
            "Aurora Crystal v9 · Expanded Desktop Widget Styles Gallery (14 New Pro Styles · Dark & Porcelain Light · 150% DPI)",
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
        let panel_h = 1372.0_f32;
        let left_stage = RectF::new(28.0, 50.0, panel_w, panel_h);
        let right_stage = RectF::new(w - 28.0 - panel_w, 50.0, panel_w, panel_h);

        for (stage, light, label, canvas, theme) in [
            (
                left_stage,
                false,
                "Tahoe Dark · Orbital · Forecast · Braun LED · Sparkline Pro · Power Card · Flip Timer · Sticky · Terminal · Flip Days · Day/Night · Donut · Speedometer · Rings · 35mm",
                &dark_canvas,
                &dark_theme,
            ),
            (
                right_stage,
                true,
                "Porcelain Light · All 14 New Museum-Grade Desktop Widget Styles · WCAG AAA Ink · Zero Overlap · 150% DPI",
                &light_canvas,
                &light_theme,
            ),
        ] {
            let clipped = p.push_rounded_clip(stage, 18.0);
            draw_studio_wallpaper(p, stage, light);
            p.draw_text_role(
                label,
                RectF::new(stage.x + 18.0, stage.y + 8.0, stage.w - 36.0, 16.0),
                TypeRole::MicroBadge,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            let _frame = canvas.paint_at_origin(
                stage.x + 14.0,
                stage.y + 26.0,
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
