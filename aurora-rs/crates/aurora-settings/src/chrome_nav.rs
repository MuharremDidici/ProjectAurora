//! Responsive Settings Studio navigation rail (`232 DIP` full sidebar -> `56 DIP` icon rail
//! -> `42 DIP` compact top strip) and headless atmospheric backdrop simulation.

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{A11yRole, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache};

use crate::action_ids::StudioHitTarget;
use crate::chrome::{node_interaction, push_chrome_node};
use crate::layout::{NavMode, StudioLayout};
use crate::model::{StudioSection, StudioState};

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_nav_surface(
    p: &Painter<'_>,
    layout: &StudioLayout,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let nav = layout.nav_rect;
    let is_light = theme.color_mode == ColorMode::Light;
    let nav_bg = if theme.is_high_contrast {
        theme.surface1
    } else if is_light {
        theme.surface_elevated.with_alpha(0.76)
    } else {
        theme.surface2.with_alpha(0.55)
    };
    p.fill_rect(nav, nav_bg);

    match layout.nav_mode {
        NavMode::FullSidebar => {
            p.draw_hairline_divider(
                nav.right(),
                nav.y,
                nav.right(),
                nav.bottom(),
                theme,
                dpi_scale,
            );
            p.draw_text_role(
                "Stüdyo Bölümleri",
                RectF::new(nav.x + 18.0, nav.y + 14.0, nav.w - 36.0, 14.0),
                TypeRole::SectionKicker,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
            let mut y = nav.y + 36.0;
            for sec in StudioSection::PRIMARY {
                let row = RectF::new(nav.x + 10.0, y, nav.w - 20.0, 36.0);
                draw_sidebar_item(
                    p, row, sec, state, theme, dpi_scale, text_cache, frame, focus_seq,
                );
                y += 40.0;
            }

            let footer_y = (nav.bottom() - 148.0).max(y + 12.0);
            p.draw_hairline_divider(
                nav.x + 14.0,
                footer_y,
                nav.right() - 14.0,
                footer_y,
                theme,
                dpi_scale,
            );
            let mut fy = footer_y + 10.0;
            for sec in StudioSection::FOOTER {
                let row = RectF::new(nav.x + 10.0, fy, nav.w - 20.0, 34.0);
                draw_sidebar_item(
                    p, row, sec, state, theme, dpi_scale, text_cache, frame, focus_seq,
                );
                fy += 38.0;
            }

            // On-Demand zero-idle RAM status footer strip
            let badge = RectF::new(nav.x + 12.0, nav.bottom() - 50.0, nav.w - 24.0, 38.0);
            p.fill_rounded_rect(badge, 8.0, theme.control_rest);
            p.stroke_rounded_rect(badge, 8.0, theme.border_subtle, 1.0, false);
            p.fill_circle(badge.x + 13.0, badge.y + 13.0, 3.5, theme.state_success);
            p.draw_text_role(
                "İsteğe Bağlı Stüdyo",
                RectF::new(badge.x + 23.0, badge.y + 4.0, badge.w - 30.0, 15.0),
                TypeRole::ChipSecondary,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
            p.draw_text_role(
                "Kapalıyken 0 MB RAM · 0 WebView2",
                RectF::new(badge.x + 12.0, badge.y + 20.0, badge.w - 20.0, 14.0),
                TypeRole::MicroBadge,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        }
        NavMode::IconRail => {
            p.draw_hairline_divider(
                nav.right(),
                nav.y,
                nav.right(),
                nav.bottom(),
                theme,
                dpi_scale,
            );
            let mut y = nav.y + 12.0;
            for sec in StudioSection::PRIMARY {
                let r = RectF::new(nav.x + 10.0, y, 36.0, 36.0);
                draw_rail_icon_item(p, r, sec, state, theme, frame, focus_seq);
                y += 42.0;
            }
            let mut fy = (nav.bottom() - 92.0).max(y + 12.0);
            for sec in StudioSection::FOOTER {
                let r = RectF::new(nav.x + 10.0, fy, 36.0, 36.0);
                draw_rail_icon_item(p, r, sec, state, theme, frame, focus_seq);
                fy += 42.0;
            }
        }
        NavMode::CompactTopStrip => {
            p.draw_hairline_divider(
                nav.x,
                nav.bottom(),
                nav.right(),
                nav.bottom(),
                theme,
                dpi_scale,
            );
            let count = StudioSection::ALL.len() as f32;
            let item_w = ((nav.w - 20.0) / count).max(36.0);
            for (i, sec) in StudioSection::ALL.iter().enumerate() {
                let r = RectF::new(
                    nav.x + 10.0 + i as f32 * item_w,
                    nav.y + 5.0,
                    item_w - 4.0,
                    32.0,
                );
                let active = state.active_section == *sec;
                let target = StudioHitTarget::SelectSection(*sec);
                let st = node_interaction(state, target.node_id(), active);
                if active {
                    p.fill_rounded_rect(r, 7.0, theme.selection_fill);
                    p.stroke_rounded_rect(r, 7.0, theme.accent_primary, 1.2, false);
                } else if st == InteractionState::Hover {
                    p.fill_rounded_rect(r, 7.0, theme.control_hover);
                }
                p.draw_icon(
                    sec.icon(),
                    r.center_x(),
                    r.center_y(),
                    15.0,
                    if active {
                        theme.accent_primary
                    } else {
                        theme.text_secondary
                    },
                );
                push_chrome_node(
                    frame,
                    focus_seq,
                    target,
                    r,
                    5,
                    A11yRole::TabItem,
                    sec.title_tr(),
                    None,
                    active,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_sidebar_item(
    p: &Painter<'_>,
    r: RectF,
    sec: StudioSection,
    state: &StudioState,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let active = state.active_section == sec;
    let target = StudioHitTarget::SelectSection(sec);
    let st = node_interaction(state, target.node_id(), active);

    if active {
        p.fill_rounded_rect(r, 8.0, theme.selection_fill);
        p.fill_rounded_rect(
            RectF::new(r.x + 2.0, r.y + 7.0, 3.0, r.h - 14.0),
            1.5,
            theme.accent_primary,
        );
    } else if st == InteractionState::Hover {
        p.fill_rounded_rect(r, 8.0, theme.control_hover);
    } else if st == InteractionState::Pressed {
        p.fill_rounded_rect(r, 8.0, theme.control_pressed);
    }
    if st == InteractionState::FocusVisible {
        p.draw_focus_ring(r, 8.0, theme);
    }

    let ico_col = if active {
        theme.accent_primary
    } else {
        theme.text_secondary
    };
    let text_col = if active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let text_w = if matches!(
        sec,
        StudioSection::WidgetsGallery | StudioSection::DockAndShell
    ) {
        r.w - 84.0
    } else {
        r.w - 46.0
    };
    p.draw_icon(sec.icon(), r.x + 20.0, r.center_y(), 15.0, ico_col);
    p.draw_text_role(
        sec.title_tr(),
        RectF::new(r.x + 36.0, r.y, text_w, r.h),
        if active {
            TypeRole::RowTitle
        } else {
            TypeRole::Control
        },
        text_col,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    if sec == StudioSection::WidgetsGallery {
        let pill = RectF::new(r.right() - 44.0, r.center_y() - 8.5, 36.0, 17.0);
        p.fill_rounded_rect(pill, 5.0, theme.control_rest);
        p.draw_text_role(
            "66+23",
            pill,
            TypeRole::MicroBadge,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else if sec == StudioSection::DockAndShell {
        let pill = RectF::new(r.right() - 30.0, r.center_y() - 8.5, 22.0, 17.0);
        p.fill_rounded_rect(pill, 5.0, theme.control_rest);
        p.draw_text_role(
            "21",
            pill,
            TypeRole::MicroBadge,
            theme.text_secondary,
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
        target,
        r,
        5,
        A11yRole::TabItem,
        sec.title_tr(),
        None,
        active,
    );
}

fn draw_rail_icon_item(
    p: &Painter<'_>,
    r: RectF,
    sec: StudioSection,
    state: &StudioState,
    theme: &ThemeSnapshot,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let active = state.active_section == sec;
    let target = StudioHitTarget::SelectSection(sec);
    let st = node_interaction(state, target.node_id(), active);
    if active {
        p.fill_rounded_rect(r, 8.0, theme.selection_fill);
        p.fill_rounded_rect(
            RectF::new(r.x - 6.0, r.y + 8.0, 3.0, r.h - 16.0),
            1.5,
            theme.accent_primary,
        );
    } else if st == InteractionState::Hover {
        p.fill_rounded_rect(r, 8.0, theme.control_hover);
    }
    if st == InteractionState::FocusVisible {
        p.draw_focus_ring(r, 8.0, theme);
    }
    p.draw_icon(
        sec.icon(),
        r.center_x(),
        r.center_y(),
        16.0,
        if active {
            theme.accent_primary
        } else {
            theme.text_secondary
        },
    );
    push_chrome_node(
        frame,
        focus_seq,
        target,
        r,
        5,
        A11yRole::TabItem,
        sec.title_tr(),
        None,
        active,
    );
}

pub(crate) fn draw_simulated_desktop_backdrop(p: &Painter<'_>, vp: RectF, light: bool) {
    if light {
        p.fill_linear_gradient_rounded(
            vp,
            0.0,
            Color::from_hex("#D7E3F0"),
            Color::from_hex("#EAE4DA"),
            true,
        );
        p.fill_radial_glow(
            vp.w * 0.18,
            vp.h * 0.22,
            vp.w * 0.42,
            vp.h * 0.45,
            Color::from_hex("#93C5FD").with_alpha(0.32),
        );
        p.fill_radial_glow(
            vp.w * 0.82,
            vp.h * 0.78,
            vp.w * 0.40,
            vp.h * 0.45,
            Color::from_hex("#FED7AA").with_alpha(0.26),
        );
    } else {
        p.fill_linear_gradient_rounded(
            vp,
            0.0,
            Color::from_hex("#070D1D"),
            Color::from_hex("#101D34"),
            true,
        );
        p.fill_radial_glow(
            vp.w * 0.24,
            vp.h * 0.18,
            vp.w * 0.42,
            vp.h * 0.45,
            Color::from_hex("#0EA5E9").with_alpha(0.28),
        );
        p.fill_radial_glow(
            vp.w * 0.80,
            vp.h * 0.72,
            vp.w * 0.38,
            vp.h * 0.48,
            Color::from_hex("#6366F1").with_alpha(0.24),
        );
    }
}
