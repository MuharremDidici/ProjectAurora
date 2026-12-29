//! Unified single-screen **Tasarım Stüdyosu** (`StudioSection::ThemesAndOptics`) workbench.
//!
//! Renders a responsive Material 3 Atelier layout:
//! - Framed Hero Live Preview Stage (`preview_stage.rs`)
//! - When `content_w >= 960 DIP`: asymmetric **7:5 2-column grid**
//!   - Left (7/12): Tema Seçimi & Duvar Kağıdı + Dock Şekli & Düzeni
//!   - Right (5/12): Bağımsız Renk Özelleştirici + Cam, Kontrast & İkon Görünümü
//! - When `content_w < 960 DIP`: crisp single-column vertical stack of the same elevated cards.

use crate::model::ThemesSubTab;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::pages::themes_dock_strip::render_dock_shape_strip_in;
use crate::pages::themes_gallery::render_themes_section_in;
use crate::pages::themes_hsv_tab::render_independent_color_workbench_in;
use crate::pages::themes_material_tab::render_optics_and_icons_section_in;

const TWO_COL_BREAKPOINT_DIP: f32 = 960.0;
const GRID_COL_GAP_DIP: f32 = 18.0;
const HERO_STAGE_HEIGHT_DIP: f32 = 158.0;

/// Renders the unified single-screen **Tasarım Stüdyosu** workbench and returns total end Y (DIP).
pub fn render_themes_and_optics_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Tasarım Stüdyosu",
        "Dock şekli, tema, renkler, cam ve widget uyumunu tek ekrandan canlı özelleştir.",
        true,
    );

    ctx.design_anchors[ThemesSubTab::PresetThemes.index()] = 0.0;

    // Framed Hero Live Preview Stage (outer 158 -> inner 142 DIP; Dock sits at y = 192..238 @ 96 DPI)
    y = render_live_preview_stage(ctx, y, HERO_STAGE_HEIGHT_DIP);

    let x = ctx.content_x();
    let w = ctx.content_w();

    if w >= TWO_COL_BREAKPOINT_DIP {
        let left_w = ((w - GRID_COL_GAP_DIP) * 7.0 / 12.0).round();
        let right_x = x + left_w + GRID_COL_GAP_DIP;
        let right_w = w - left_w - GRID_COL_GAP_DIP;

        // Left column (7/12): Tema Seçimi & Duvar Kağıdı + Dock Şekli & Düzeni
        let left_mid = render_themes_section_in(ctx, x, y, left_w);
        let left_end = render_dock_shape_strip_in(ctx, x, left_mid, left_w);

        // Right column (5/12): Bağımsız Renk Özelleştirici + Cam, Kontrast & İkon Görünümü
        ctx.design_anchors[ThemesSubTab::CustomColors.index()] = (y - start_y).max(0.0);
        let right_mid = render_independent_color_workbench_in(ctx, right_x, y, right_w);
        ctx.design_anchors[ThemesSubTab::GlassAndMaterial.index()] = (right_mid - start_y).max(0.0);
        let (right_end, icons_y) =
            render_optics_and_icons_section_in(ctx, right_x, right_mid, right_w);
        ctx.design_anchors[ThemesSubTab::IconAppearance.index()] = (icons_y - start_y).max(0.0);

        left_end.max(right_end) + 18.0
    } else {
        // 1-column stack: Tema -> Dock -> Renk -> Cam/Kontrast/İkon
        y = render_themes_section_in(ctx, x, y, w);
        y = render_dock_shape_strip_in(ctx, x, y, w);

        ctx.design_anchors[ThemesSubTab::CustomColors.index()] = (y - start_y).max(0.0);
        y = render_independent_color_workbench_in(ctx, x, y, w);

        ctx.design_anchors[ThemesSubTab::GlassAndMaterial.index()] = (y - start_y).max(0.0);
        let (end_y, icons_y) = render_optics_and_icons_section_in(ctx, x, y, w);
        ctx.design_anchors[ThemesSubTab::IconAppearance.index()] = (icons_y - start_y).max(0.0);

        end_y + 18.0
    }
}
