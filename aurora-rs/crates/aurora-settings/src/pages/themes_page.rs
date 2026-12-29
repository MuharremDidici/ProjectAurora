//! Unified single-screen **Tasarım Stüdyosu** (`StudioSection::ThemesAndOptics`) workbench.
//!
//! Eliminates hidden 4-subtab hunting by uniting every visual customization axis on ONE calm,
//! scrollable professional canvas:
//! 0. Clean header + Always-Clear Live Interactive Preview Stage (`preview_stage.rs`)
//! 1. **Bölüm 1 — Dock Şekli & Düzeni** (`themes_dock_strip.rs`) — 100% independent of Theme/Colors
//! 2. **Bölüm 2 — Tema Seçimi & Duvar Kağıdı** (`themes_gallery.rs`) — Base atmosphere & wallpaper
//! 3. **Bölüm 3 — Bağımsız Renk Özelleştirici** (`themes_hsv_tab.rs`) — 4 crystal-clear Turkish
//!    color roles + 12 1-click swatches + 2D HSV + Hue + Live WCAG Readability Meter
//! 4. **Bölüm 4 — Cam, Kontrast, Opaklık, Bulanıklık & İkon Görünümü** (`themes_material_tab.rs`)

use crate::model::ThemesSubTab;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::pages::themes_dock_strip::render_dock_shape_strip;
use crate::pages::themes_gallery::render_themes_section;
use crate::pages::themes_hsv_tab::render_independent_color_workbench;
use crate::pages::themes_material_tab::render_optics_and_icons_section;

/// Renders the unified single-screen **Tasarım Stüdyosu** workbench and returns total end Y (DIP).
pub fn render_themes_and_optics_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Tasarım Stüdyosu",
        "Dock şekli, tema, renkler, cam ve widget uyumunu tek ekrandan canlı özelleştir.",
        true,
    );

    ctx.design_anchors[ThemesSubTab::PresetThemes.index()] = 0.0;

    // Live Interactive Preview Stage (Wallpaper + Dynamic Island + Mini Widget Card + Live Dock + WCAG)
    y = render_live_preview_stage(ctx, y, 152.0);

    // Bölüm 1 — Dock Şekli & Düzeni (Temadan %100 Bağımsız)
    y = render_dock_shape_strip(ctx, y);

    // Bölüm 2 — Tema Seçimi & Duvar Kağıdı
    y = render_themes_section(ctx, y);

    // Bölüm 3 — Bağımsız Renk Özelleştirici ("Temanın Üstüne İstediğin Rengi Giydir")
    ctx.design_anchors[ThemesSubTab::CustomColors.index()] = (y - start_y).max(0.0);
    y = render_independent_color_workbench(ctx, y);

    // Bölüm 4 — Cam, Kontrast, Opaklık, Bulanıklık & İkon Görünümü
    ctx.design_anchors[ThemesSubTab::GlassAndMaterial.index()] = (y - start_y).max(0.0);
    let (end_y, icons_y) = render_optics_and_icons_section(ctx, y);
    ctx.design_anchors[ThemesSubTab::IconAppearance.index()] = (icons_y - start_y).max(0.0);

    end_y + 18.0
}
