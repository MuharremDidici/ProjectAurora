//! Live fuzzy search dropdown popover overlay rendered above page content (`z_index = 40`).

use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{A11yRole, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::action_ids::StudioHitTarget;
use crate::chrome::{node_interaction, push_chrome_node};
use crate::layout::StudioLayout;
use crate::model::StudioState;
use crate::search::search_settings;

/// Renders the live fuzzy search dropdown popover above page content when `search_query` is active.
#[allow(clippy::too_many_arguments)]
pub fn render_search_overlay(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    if state.search_query.trim().is_empty() {
        return;
    }
    let matches = search_settings(&state.search_query);
    let shown = matches.len().min(6);
    let row_h = 46.0_f32;
    let body_h = if shown == 0 {
        56.0
    } else {
        shown as f32 * row_h + 16.0
    };
    let pop = RectF::new(
        layout.search_box.x - 16.0,
        layout.search_box.bottom() + 6.0,
        (layout.search_box.w + 32.0).min(layout.viewport.w - 32.0),
        body_h,
    );
    let pop_mat = state.resolved_studio_material(theme);
    p.draw_crystal_surface(pop, 12.0, theme, &pop_mat, true);

    if shown == 0 {
        p.draw_text_role(
            "Eşleşen ayar bulunamadı · Türkçe veya İngilizce arayın",
            pop.inset(14.0, 8.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        return;
    }

    for (idx, m) in matches.iter().take(shown).enumerate() {
        let r = RectF::new(
            pop.x + 8.0,
            pop.y + 8.0 + idx as f32 * row_h,
            pop.w - 16.0,
            row_h - 4.0,
        );
        let target = StudioHitTarget::SearchResult(idx as u16);
        let st = node_interaction(state, target.node_id(), false);
        if st == InteractionState::Hover || st == InteractionState::FocusVisible {
            p.fill_rounded_rect(r, 8.0, theme.control_hover);
            if st == InteractionState::FocusVisible {
                p.draw_focus_ring(r, 8.0, theme);
            }
        }
        p.draw_icon(
            m.entry.section.icon(),
            r.x + 16.0,
            r.center_y(),
            15.0,
            theme.accent_primary,
        );
        p.draw_text_role(
            m.entry.title_tr,
            RectF::new(r.x + 34.0, r.y + 4.0, r.w - 134.0, 18.0),
            TypeRole::RowTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        p.draw_text_role(
            m.entry.description_tr,
            RectF::new(r.x + 34.0, r.y + 22.0, r.w - 134.0, 15.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        let pill = RectF::new(r.right() - 94.0, r.center_y() - 10.0, 86.0, 20.0);
        p.fill_rounded_rect(pill, 6.0, theme.accent_soft);
        p.draw_text_role(
            m.entry.section.title_tr(),
            pill,
            TypeRole::ChipSecondary,
            theme.text_primary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        push_chrome_node(
            frame,
            focus_seq,
            target,
            r,
            40,
            A11yRole::MenuItem,
            m.entry.title_tr,
            None,
            false,
        );
    }
}
