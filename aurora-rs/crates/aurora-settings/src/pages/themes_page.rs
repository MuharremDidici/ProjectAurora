//! Calm, crystal-clear **Temalar ve Optik** Studio page (Bug #4 redesign):
//! - Top Active Status Ribbon (`Aktif: ... · Materyal: ... · İkon: ...` + green `✓ Canlı Uygulandı`)
//! - 4 spacious plain-Turkish sub-tabs:
//!   1. `Hazır Temalar` (`themes_gallery.rs`)
//!   2. `Cam ve Materyal` (`themes_optics_tabs.rs`)
//!   3. `Özel Renk (2B HSV)` (`themes_optics_tabs.rs`)
//!   4. `İkon Görünümü` (`themes_optics_tabs.rs`)

use crate::action_ids::StudioHitTarget;
use crate::model::ThemesSubTab;
use crate::pages::rows::PageCtx;
use crate::pages::themes_gallery::render_preset_themes_tab;
use crate::pages::themes_hsv_tab::render_custom_colors_tab;
use crate::pages::themes_material_tab::{render_glass_material_tab, render_icon_appearance_tab};
use crate::pages::turkish_copy::{icon_look_name_tr, material_name_tr};

/// Renders the redesigned **Temalar ve Optik** page and returns total content height in DIPs.
pub fn render_themes_and_optics_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_page_header(
        start_y,
        "Temalar ve Optik",
        "Görünümü tek tıkla seçin — her değişiklik Dock ve Dynamic Island'a anında uygulanır.",
        true,
    );

    let summary = format!(
        "Aktif: {}  ·  Materyal: {}  ·  İkon: {}",
        ctx.theme.display_name,
        material_name_tr(ctx.state.active_material),
        icon_look_name_tr(ctx.state.icon_look),
    );
    y = ctx.draw_status_ribbon(y, &summary);

    let tabs: Vec<(&str, StudioHitTarget, bool)> = ThemesSubTab::ALL
        .iter()
        .map(|&t| {
            (
                t.label_tr(),
                StudioHitTarget::SetThemesSubTab(t),
                ctx.state.themes_sub_tab == t,
            )
        })
        .collect();
    y = ctx.draw_sub_tabs(y, &tabs);

    let end_y = match ctx.state.themes_sub_tab {
        ThemesSubTab::PresetThemes => render_preset_themes_tab(ctx, y),
        ThemesSubTab::GlassAndMaterial => render_glass_material_tab(ctx, y),
        ThemesSubTab::CustomColors => render_custom_colors_tab(ctx, y),
        ThemesSubTab::IconAppearance => render_icon_appearance_tab(ctx, y),
    };
    end_y + 18.0
}
