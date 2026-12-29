//! Headless high-DPI GPU golden PNG showcase for ALL 5 Pro Media Player Styles +
//! ALL 4 Brand-New Flagship Desktop Widgets (`world-clock-desk`, `storage-desk`,
//! `network-desk`, `habits-desk`) + Braun Analog / Word / Flip Clocks + Atmospheric Weather
//! + iStat Cockpit side-by-side in Dark & Porcelain Light (`media-styles-showcase-150dpi.png`).

use std::path::Path;

use anyhow::Result;
use aurora_core::{Color, DesktopWidgetInstance};
use aurora_design::{
    resolve_theme_by_id, BgraSurface, IconBakeContext, IconLook, TypeRole, WindowsSystemPalette,
};
use aurora_render::{
    render_offscreen_to_png, GpuContext, IconAtlas, RectF, TextAlign, TextLayoutCache,
};

use crate::data::WidgetDataSnapshot;
use crate::desktop::DesktopCanvas;
use crate::registry::WidgetRegistry;
use crate::showcase_atelier::draw_studio_wallpaper;

fn mk_card(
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
        note_text: None,
        photo_path: None,
        countdown_title: None,
        countdown_date: None,
    }
}

/// Synthesizes a vibrant high-resolution premultiplied BGRA album cover bitmap and uploads it
/// into `IconAtlas` under `"__media_art__"` to verify real live `IconAtlas` artwork rendering!
pub(crate) fn build_demo_album_atlas(theme: &aurora_design::ThemeSnapshot) -> IconAtlas {
    let dim = 128u32;
    let mut pixels = vec![0u8; (dim * dim * 4) as usize];
    for y in 0..dim {
        for x in 0..dim {
            let fx = x as f32 / (dim - 1) as f32;
            let fy = y as f32 / (dim - 1) as f32;
            // Rich twilight dusk + glowing sunset orb + indigo horizon
            let dx = fx - 0.62;
            let dy = fy - 0.36;
            let dist = (dx * dx + dy * dy).sqrt();
            let sun = (1.0 - (dist / 0.24).clamp(0.0, 1.0)).powf(1.8);
            let halo = (1.0 - (dist / 0.56).clamp(0.0, 1.0)).powf(2.0);
            let ridge = 0.68 + 0.08 * (fx * 9.5).sin() + 0.05 * (fx * 21.0).cos();
            let in_mtn = fy > ridge;

            let mut r = 24.0 + (1.0 - fy) * 58.0 + halo * 165.0 + sun * 95.0;
            let mut g = 18.0 + (1.0 - fy) * 32.0 + halo * 62.0 + sun * 155.0;
            let mut b = 78.0 + (1.0 - fy) * 92.0 + halo * 75.0 - sun * 30.0;
            if in_mtn {
                r *= 0.26;
                g *= 0.28;
                b *= 0.42;
            }
            let idx = ((y * dim + x) * 4) as usize;
            pixels[idx] = b.clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = g.clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = r.clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }
    let surf = BgraSurface {
        width: dim,
        height: dim,
        pixels,
    };
    let mut atlas = IconAtlas::new();
    let ctx = IconBakeContext::from_theme(theme);
    let _ = atlas.insert_with_look("__media_art__", &surf, IconLook::Original, &ctx);
    atlas
}

fn build_media_and_flagship_canvas(light: bool) -> DesktopCanvas {
    let mut canvas = DesktopCanvas::new(776.0, 1112.0);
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
    // Left column: ALL 5 Pro Media Player Styles + Braun Analog Clock
    // Right column: 4 Brand-New Flagship Widgets + Atmospheric Weather + iStat Cockpit
    canvas.widgets = vec![
        mk_card("ms-default", "media", "default", glass, 12, 12),
        mk_card("ms-vinyl", "media", "vinyl", dial, 12, 158),
        mk_card("ms-hero", "media", "artwork-hero", glass, 12, 324),
        mk_card("ms-wave", "media", "minimal-wave", card, 12, 506),
        mk_card("ms-cass", "media", "cassette", dial, 12, 652),
        mk_card("ms-clk-an", "clock", "analog", card, 12, 818),
        mk_card("ms-world", "world-clock-desk", "default", card, 396, 12),
        mk_card("ms-store", "storage-desk", "default", dial, 396, 200),
        mk_card("ms-net", "network-desk", "default", card, 396, 394),
        mk_card("ms-habit", "habits-desk", "default", card, 396, 588),
        mk_card("ms-flip", "clock", "flip", card, 396, 782),
        mk_card("ms-word", "clock", "word-clock", glass, 396, 962),
    ];
    // Give Flip & Word Clocks crisp breathing height so all 12 cards fit zero-overlap
    canvas
        .custom_sizes
        .insert("ms-clk-an".into(), (368.0, 168.0));
    canvas.custom_sizes.insert("ms-flip".into(), (364.0, 162.0));
    canvas.custom_sizes.insert("ms-word".into(), (364.0, 134.0));
    canvas
}

/// Renders ALL 5 Media Player styles + ALL 4 new Flagship Desktop Widgets + Braun Analog,
/// Flip & Turkish Word Clocks in Dark & Porcelain Light (`media-styles-showcase-150dpi.png`,
/// `2520 x 1824 px` at `144 DPI`).
pub fn render_media_styles_and_flagship_showcase(
    gpu: &GpuContext,
    registry: &WidgetRegistry,
    data: &WidgetDataSnapshot,
    out_path: &Path,
    dpi: f32,
) -> Result<()> {
    let scale = dpi / 96.0;
    let w_dip = 1680.0_f32;
    let h_dip = 1216.0_f32;
    let w_px = (w_dip * scale).round() as u32;
    let h_px = (h_dip * scale).round() as u32;

    let win = WindowsSystemPalette::default();
    let dark_theme = resolve_theme_by_id("aurora-glass-dark", &win, None);
    let light_theme = resolve_theme_by_id("aurora-glass-light", &win, None);

    let dark_canvas = build_media_and_flagship_canvas(false);
    let light_canvas = build_media_and_flagship_canvas(true);
    let mut dark_atlas = build_demo_album_atlas(&dark_theme);
    let mut light_atlas = build_demo_album_atlas(&light_theme);
    let dev_gen = gpu.device_generation();
    let mut tc = TextLayoutCache::new();

    render_offscreen_to_png(gpu, w_px, h_px, dpi, out_path, |p, w, h| {
        p.fill_rect(RectF::new(0.0, 0.0, w, h), Color::from_hex("#090C12"));
        p.draw_text_role(
            "Aurora Crystal v9 · 5 Pro Media Player Styles & 4 New Flagship Desktop Widgets (23 Total · Dark & Porcelain Light · 150% DPI)",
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
        let panel_h = 1146.0_f32;
        let left_stage = RectF::new(28.0, 50.0, panel_w, panel_h);
        let right_stage = RectF::new(w - 28.0 - panel_w, 50.0, panel_w, panel_h);

        let stages = [
            (
                left_stage,
                false,
                "Tahoe Dark · Stüdyo Cam · Vinil Pikap · Albüm Vitrin · Minimal Dalga · Braun Kaset + 4 New Flagship Widgets",
                &dark_canvas,
                &dark_theme,
                &mut dark_atlas,
            ),
            (
                right_stage,
                true,
                "Porcelain Silk Light · Live IconAtlas Album Art · World Clock · Storage · Network · Habits · Braun/Flip/Word Clocks",
                &light_canvas,
                &light_theme,
                &mut light_atlas,
            ),
        ];

        for (stage, light, label, canvas, theme, atlas) in stages {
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
            let _frame = canvas.paint_at_origin_with_atlas(
                stage.x + 14.0,
                stage.y + 30.0,
                p,
                &mut tc,
                Some(atlas),
                dev_gen,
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
