//! Modular Settings Studio pages (every submodule strictly `<= 500` LOC).

mod config_flow_bar;
mod dock_arch_previews;
mod dock_arch_previews_b;
pub mod island_page;
pub mod onboarding_page;
mod preview_icons;
pub mod preview_stage;
pub mod rows;
mod rows_controls;
mod shell_behavior_tab;
mod shell_folders_section;
pub mod shell_pages;
pub mod system_and_onboarding;
mod themes_contrast_section;
mod themes_dock_strip;
mod themes_gallery;
mod themes_gallery_card;
mod themes_hsv_pad;
mod themes_hsv_tab;
mod themes_material_tab;
pub mod themes_page;
pub mod turkish_copy;
pub mod widgets_and_tools;
mod widgets_gallery_page;
mod widgets_gallery_rows;
mod widgets_skin_bar;

use crate::model::StudioSection;
use crate::pages::rows::PageCtx;

/// Dispatches rendering to the active [`StudioSection`] page and returns total content height (DIP).
pub fn render_active_page(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    match ctx.state.active_section {
        StudioSection::Overview => system_and_onboarding::render_overview_page(ctx, start_y),
        StudioSection::ThemesAndOptics => themes_page::render_themes_and_optics_page(ctx, start_y),
        StudioSection::DockAndShell => shell_pages::render_dock_and_shell_page(ctx, start_y),
        StudioSection::DynamicIsland => island_page::render_dynamic_island_page(ctx, start_y),
        StudioSection::WidgetsGallery => {
            widgets_and_tools::render_widgets_gallery_page(ctx, start_y)
        }
        StudioSection::ToolsAndPrivacy => {
            widgets_and_tools::render_tools_and_privacy_page(ctx, start_y)
        }
        StudioSection::SystemAndRecovery => {
            system_and_onboarding::render_system_and_recovery_page(ctx, start_y)
        }
        StudioSection::Onboarding => onboarding_page::render_onboarding_page(ctx, start_y),
    }
}
