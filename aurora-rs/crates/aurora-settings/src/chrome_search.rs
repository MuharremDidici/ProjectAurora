//! Titlebar search input pill and live fuzzy search dropdown popover (`z_index = 40`).

use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yRole, IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::action_ids::StudioHitTarget;
use crate::chrome::{node_interaction, push_chrome_node};
use crate::layout::StudioLayout;
use crate::model::StudioState;
use crate::search::search_settings;
use crate::studio_palette::{draw_elevated_card, StudioPalette, StudioRadii};

/// Renders the titlebar fuzzy search input box with inset card fill and `Ctrl+F` keycap badge.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_search_pill(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    pal: &StudioPalette,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let sb = layout.search_box;
    let sb_rad = sb.h * 0.5;
    let sb_st = if state.search_focused {
        InteractionState::FocusVisible
    } else {
        node_interaction(state, StudioHitTarget::SearchBox.node_id(), false)
    };
    let pill_bg = if pal.is_high_contrast {
        pal.surface_card_inset
    } else if pal.is_light {
        pal.surface_card
    } else {
        pal.surface_card_inset.with_alpha(0.62)
    };
    if !pal.is_high_contrast {
        p.fill_rounded_rect(
            RectF::new(sb.x, sb.y + 0.9, sb.w, sb.h),
            sb_rad,
            pal.card_shadow,
        );
    }
    p.fill_rounded_rect(sb, sb_rad, pill_bg);
    let sb_border = if state.search_focused {
        if pal.is_high_contrast {
            theme.focus_indicator
        } else {
            pal.primary.with_alpha(0.60)
        }
    } else if sb_st == InteractionState::Hover {
        pal.outline_strong
    } else {
        pal.outline_variant
    };
    p.stroke_rounded_rect(
        sb,
        sb_rad,
        sb_border,
        if state.search_focused { 1.25 } else { 0.9 },
        false,
    );
    p.draw_icon(
        IconKind::Search,
        sb.x + 14.0,
        sb.center_y(),
        13.0,
        pal.text_secondary,
    );

    let has_q = !state.search_query.is_empty();
    let txt = if has_q {
        state.search_query.as_str()
    } else {
        "Ayarlarda ara..."
    };
    p.draw_text_role(
        txt,
        RectF::new(sb.x + 28.0, sb.y, sb.w - 86.0, sb.h),
        TypeRole::Caption,
        if has_q {
            pal.text_primary
        } else {
            pal.text_secondary
        },
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    if has_q {
        let clr = RectF::new(sb.right() - 24.0, sb.center_y() - 9.0, 18.0, 18.0);
        p.draw_icon(
            IconKind::Close,
            clr.center_x(),
            clr.center_y(),
            10.0,
            pal.text_secondary,
        );
        push_chrome_node(
            frame,
            focus_seq,
            StudioHitTarget::SearchClear,
            clr,
            15,
            A11yRole::Button,
            "Aramayı temizle",
            None,
            false,
        );
    } else {
        let kbd = RectF::new(sb.right() - 51.0, sb.center_y() - 9.0, 44.0, 18.0);
        let kbd_bg = if pal.is_light {
            pal.surface_track.with_alpha(0.55)
        } else {
            pal.surface_card.with_alpha(0.55)
        };
        p.fill_rounded_rect(kbd, kbd.h * 0.5, kbd_bg);
        p.stroke_rounded_rect(kbd, kbd.h * 0.5, pal.outline_variant, 0.8, false);
        p.draw_text_role(
            "Ctrl+F",
            kbd,
            TypeRole::ControlNumeric,
            pal.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }
    push_chrome_node(
        frame,
        focus_seq,
        StudioHitTarget::SearchBox,
        sb,
        10,
        A11yRole::TextEdit,
        "Ayarlarda ara",
        Some(state.search_query.as_str()),
        state.search_focused,
    );
}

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
    let pal = StudioPalette::from_theme(theme);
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
    draw_elevated_card(p, pop, StudioRadii::NESTED_CARD, &pal, true);

    if shown == 0 {
        p.draw_text_role(
            "Eşleşen ayar bulunamadı · Türkçe veya İngilizce arayın",
            pop.inset(14.0, 8.0),
            TypeRole::Caption,
            pal.text_secondary,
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
            p.fill_rounded_rect(r, StudioRadii::CONTROL, pal.surface_card_inset);
            if st == InteractionState::FocusVisible {
                p.draw_focus_ring(r, StudioRadii::CONTROL, theme);
            }
        }
        p.draw_icon(
            m.entry.section.icon(),
            r.x + 16.0,
            r.center_y(),
            15.0,
            if pal.is_high_contrast {
                pal.text_primary
            } else {
                pal.primary
            },
        );
        p.draw_text_role(
            m.entry.title_tr,
            RectF::new(r.x + 34.0, r.y + 4.0, r.w - 134.0, 18.0),
            TypeRole::RowTitle,
            pal.text_primary,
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
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        let pill = RectF::new(r.right() - 94.0, r.center_y() - 10.0, 86.0, 20.0);
        p.fill_rounded_rect(pill, pill.h * 0.5, pal.primary_soft);
        if pal.is_high_contrast {
            p.stroke_rounded_rect(pill, pill.h * 0.5, pal.outline_strong, 1.0, false);
        }
        p.draw_text_role(
            m.entry.section.title_tr(),
            pill,
            TypeRole::ChipSecondary,
            pal.text_primary,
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
