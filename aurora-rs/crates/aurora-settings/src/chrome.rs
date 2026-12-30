//! Settings Studio window chrome: Material 3 Atelier shell, continuous full-height sidebar rail,
//! crisp `38 DIP` top utility bar with fuzzy search, elevated theme toggle, and caption buttons.

use aurora_core::Color;
use aurora_design::{
    crisp_hairline_dip, InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, IconKind, LayoutFrameBuilder, LayoutNode, NodeId, Painter,
    RectF, TextAlign, TextLayoutCache,
};

use crate::action_ids::StudioHitTarget;
use crate::chrome_nav::{draw_simulated_desktop_backdrop, render_nav_surface};
pub use crate::chrome_search::render_search_overlay;
use crate::chrome_search::render_search_pill;
use crate::layout::{NavMode, StudioLayout};
use crate::model::StudioState;
use crate::studio_palette::StudioPalette;

/// Paints the Settings Studio outer shell, continuous rail navigation, and crisp top utility bar.
#[allow(clippy::too_many_arguments)]
pub fn render_studio_chrome(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    simulate_backdrop: bool,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let pal = StudioPalette::from_theme(theme);
    let studio_mat = state.resolved_studio_material(theme);
    let radii = SurfaceRadii::for_settings_window();
    let outer_radius = if state.is_maximized { 0.0 } else { radii.outer };
    let vp = layout.viewport;
    frame.push_opaque_shell(vp);

    if simulate_backdrop {
        draw_simulated_desktop_backdrop(p, vp, pal.is_light);
    }

    let outer_clipped = if outer_radius > 0.5 {
        p.push_rounded_clip(vp, outer_radius)
    } else {
        false
    };

    // Keep shell opacity >= 0.95 so headless resize checks stay solidly opaque at corners.
    let main_fill = if pal.is_high_contrast {
        pal.surface_canvas
    } else if studio_mat.kind == MaterialKind::PorcelainMatte || pal.is_light {
        pal.surface_canvas.with_alpha(0.99)
    } else {
        pal.surface_canvas.with_alpha(0.96)
    };
    p.fill_rounded_rect(vp, outer_radius, main_fill);

    render_nav_surface(
        p, layout, state, theme, &pal, dpi_scale, text_cache, frame, focus_seq,
    );
    render_titlebar(
        p, layout, state, theme, &pal, dpi_scale, text_cache, frame, focus_seq,
    );

    if outer_clipped {
        p.pop_rounded_clip();
    }

    if outer_radius > 0.5 {
        let border_col = if pal.is_high_contrast {
            pal.outline_strong
        } else {
            pal.outline_variant
        };
        p.stroke_rounded_rect(
            vp,
            outer_radius,
            border_col,
            studio_mat.border_width_dip.max(1.0),
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_titlebar(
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
    let tb = layout.titlebar;
    let is_full = layout.nav_mode == NavMode::FullSidebar;
    let header_x = if is_full {
        layout.nav_rect.right()
    } else {
        tb.x
    };
    let header_rect = RectF::new(header_x, tb.y, (tb.right() - header_x).max(0.0), tb.h);
    p.fill_rect(header_rect, pal.surface_header);

    frame.push_node(LayoutNode {
        id: StudioHitTarget::TitlebarDrag.node_id(),
        bounds: tb,
        clip: None,
        z_index: 1,
        interactive: true,
        focusable: false,
        focus_order: None,
        action: StudioHitTarget::TitlebarDrag.to_hit_action(),
        a11y: A11yNode::new(A11yRole::Toolbar, "Aurora Studio Başlık Çubuğu", 0),
        tooltip: None,
    });

    if is_full {
        // Active section title in top bar when space avoids overlapping the centered search box.
        let title_x = layout.nav_rect.right() + 18.0;
        let title_avail = (layout.search_box.x - 12.0) - title_x;
        if title_avail >= 80.0 {
            p.draw_text_role(
                state.active_section.title_tr(),
                RectF::new(title_x, tb.y, title_avail, tb.h),
                TypeRole::RowTitle,
                pal.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        }
    } else {
        // Compact sculpted gradient brand badge inside the shared titlebar.
        let mark = RectF::new(layout.brand_rect.x, tb.center_y() - 10.0, 20.0, 20.0);
        crate::chrome_nav::draw_brand_badge(p, mark, 6.0, pal, 11.5);
        p.draw_text_role(
            "Aurora Studio",
            RectF::new(mark.right() + 8.0, tb.y, 112.0, tb.h),
            TypeRole::RowTitle,
            pal.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }

    render_search_pill(
        p, layout, state, theme, pal, dpi_scale, text_cache, frame, focus_seq,
    );
    render_theme_toggle(
        p, layout, state, theme, pal, dpi_scale, text_cache, frame, focus_seq,
    );
    render_caption_buttons(p, layout, state, theme, pal, frame, focus_seq);

    p.draw_line(
        header_x,
        tb.bottom(),
        tb.right(),
        tb.bottom(),
        pal.outline_variant,
        crisp_hairline_dip(dpi_scale),
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_theme_toggle(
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
    let tg = layout.theme_toggle_btn;
    let tg_rad = tg.h * 0.5;
    let tg_st = node_interaction(state, StudioHitTarget::ToggleDarkLight.node_id(), false);
    let fill = match tg_st {
        InteractionState::Hover => {
            if pal.is_light {
                pal.surface_card_inset.lerp(pal.surface_card, 0.35)
            } else {
                pal.surface_card_inset.lerp(pal.text_primary, 0.08)
            }
        }
        InteractionState::Pressed => pal.surface_track,
        _ => {
            if pal.is_high_contrast {
                pal.surface_card_inset
            } else if pal.is_light {
                pal.surface_card
            } else {
                pal.surface_card_inset.with_alpha(0.68)
            }
        }
    };
    let border = if tg_st == InteractionState::Hover {
        pal.outline_strong
    } else {
        pal.outline_variant
    };
    if !pal.is_high_contrast {
        p.fill_rounded_rect(
            RectF::new(tg.x, tg.y + 1.0, tg.w, tg.h),
            tg_rad,
            pal.card_shadow,
        );
    }
    p.fill_rounded_rect(tg, tg_rad, fill);
    if !pal.is_high_contrast && !pal.is_light {
        p.draw_line(
            tg.x + tg_rad * 0.72,
            tg.y + 0.75,
            tg.right() - tg_rad * 0.72,
            tg.y + 0.75,
            Color::WHITE.with_alpha(0.08),
            1.0,
            false,
        );
    }
    p.stroke_rounded_rect(
        tg,
        tg_rad,
        border,
        if pal.is_high_contrast { 1.5 } else { 0.9 },
        false,
    );
    if tg_st == InteractionState::FocusVisible {
        p.draw_focus_ring(tg, tg_rad, theme);
    }

    let ico = if pal.is_light {
        IconKind::Moon
    } else {
        IconKind::Sun
    };
    let ico_col = if pal.is_high_contrast {
        pal.text_primary
    } else {
        pal.primary
    };
    if tg.w >= 72.0 {
        p.draw_icon(ico, tg.x + 15.0, tg.center_y(), 13.0, ico_col);
        p.draw_text_role(
            if pal.is_light { "Koyu" } else { "Açık" },
            RectF::new(tg.x + 28.0, tg.y, tg.w - 34.0, tg.h),
            TypeRole::Control,
            pal.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else {
        p.draw_icon(ico, tg.center_x(), tg.center_y(), 14.0, ico_col);
    }
    push_chrome_node(
        frame,
        focus_seq,
        StudioHitTarget::ToggleDarkLight,
        tg,
        10,
        A11yRole::ToggleButton,
        "Koyu ve Açık tema geçişi",
        None,
        pal.is_light,
    );
}

fn render_caption_buttons(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    pal: &StudioPalette,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let captions = [
        (
            StudioHitTarget::WindowMinimize,
            layout.minimize_btn,
            IconKind::Minimize,
            "Küçült",
            false,
        ),
        (
            StudioHitTarget::WindowMaximize,
            layout.maximize_btn,
            IconKind::Maximize,
            if state.is_maximized {
                "Geri Yükle"
            } else {
                "Büyüt"
            },
            false,
        ),
        (
            StudioHitTarget::WindowClose,
            layout.close_btn,
            IconKind::Close,
            "Kapat",
            true,
        ),
    ];
    for (target, rect, icon, label, is_close) in captions {
        let st = node_interaction(state, target.node_id(), false);
        let fill = if is_close && st == InteractionState::Hover {
            theme.state_danger
        } else if st == InteractionState::Hover {
            pal.surface_track
        } else if st == InteractionState::Pressed {
            pal.surface_track.lerp(pal.outline_strong, 0.25)
        } else {
            Color::TRANSPARENT
        };
        let ink = if is_close && st == InteractionState::Hover {
            aurora_design::pick_readable_ink_color(theme.state_danger)
        } else {
            pal.text_secondary
        };
        p.fill_rounded_rect(rect, 6.0, fill);
        if st == InteractionState::FocusVisible {
            p.draw_focus_ring(rect, 6.0, theme);
        }
        p.draw_icon(icon, rect.center_x(), rect.center_y(), 12.0, ink);
        push_chrome_node(
            frame,
            focus_seq,
            target,
            rect,
            10,
            A11yRole::Button,
            label,
            None,
            false,
        );
    }
}

pub(crate) fn node_interaction(
    state: &StudioState,
    id: NodeId,
    selected: bool,
) -> InteractionState {
    if state.pressed_node == Some(id) {
        InteractionState::Pressed
    } else if state.keyboard_focus_visible && state.focused_node == Some(id) {
        InteractionState::FocusVisible
    } else if selected {
        InteractionState::Selected
    } else if state.hovered_node == Some(id) {
        InteractionState::Hover
    } else {
        InteractionState::Default
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_chrome_node(
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
    target: StudioHitTarget,
    bounds: RectF,
    z_index: i32,
    role: A11yRole,
    name: &str,
    value: Option<&str>,
    selected: bool,
) {
    *focus_seq = focus_seq.saturating_add(1);
    let mut a11y = A11yNode::new(role, name, 0).with_state(A11yState {
        selected,
        checked: selected,
        ..Default::default()
    });
    if let Some(v) = value {
        a11y = a11y.with_value(v);
    }
    frame.push_node(LayoutNode {
        id: target.node_id(),
        bounds,
        clip: None,
        z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(*focus_seq),
        action: target.to_hit_action(),
        a11y,
        tooltip: Some(name.to_string()),
    });
}
