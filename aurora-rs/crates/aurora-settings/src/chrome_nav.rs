//! Responsive Settings Studio navigation rail: full-height `232 DIP` atelier sidebar (with brand
//! lockup, elevated active pill cards, footer links, and RAM status card), `56 DIP` icon rail,
//! `42 DIP` compact top strip, and headless atmospheric backdrop simulation.

use aurora_core::Color;
use aurora_design::{crisp_hairline_dip, InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yRole, IconKind, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::action_ids::StudioHitTarget;
use crate::chrome::{node_interaction, push_chrome_node};
use crate::layout::{NavMode, StudioLayout};
use crate::model::{StudioSection, StudioState};
use crate::studio_palette::{StudioPalette, StudioRadii};

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_nav_surface(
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
    let nav = layout.nav_rect;
    let hairline = crisp_hairline_dip(dpi_scale);

    match layout.nav_mode {
        NavMode::FullSidebar => {
            // Continuous full-height left rail from y=0 to viewport bottom.
            let full_rail = RectF::new(nav.x, 0.0, nav.w, layout.viewport.bottom());
            p.fill_rect(full_rail, pal.surface_rail);
            p.draw_line(
                nav.right(),
                0.0,
                nav.right(),
                layout.viewport.bottom(),
                pal.outline_variant,
                hairline,
                false,
            );

            // Sculpted luminous gradient star badge at top of rail.
            let mark = RectF::new(nav.x + 14.0, 10.0, 32.0, 32.0);
            draw_brand_badge(p, mark, 9.5, pal, 16.5);
            p.draw_text_role(
                "Aurora Studio",
                RectF::new(mark.right() + 10.0, 9.0, nav.w - 68.0, 18.0),
                TypeRole::RowTitle,
                pal.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
            p.draw_text_role(
                &state.preview.aurora_version,
                RectF::new(mark.right() + 10.0, 26.0, nav.w - 68.0, 16.0),
                TypeRole::ControlNumeric,
                pal.text_secondary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );

            p.draw_text_role(
                "STÜDYO BÖLÜMLERİ",
                RectF::new(nav.x + 16.0, 58.0, nav.w - 32.0, 14.0),
                TypeRole::SectionKicker,
                pal.text_secondary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );

            let mut y = 78.0;
            for sec in StudioSection::PRIMARY {
                let row = RectF::new(nav.x + 10.0, y, nav.w - 20.0, 36.0);
                draw_sidebar_item(
                    p, row, sec, state, theme, pal, dpi_scale, text_cache, frame, focus_seq,
                );
                y += 40.0;
            }

            let card = RectF::new(nav.x + 12.0, nav.bottom() - 60.0, nav.w - 24.0, 48.0);
            let footer_y = (card.y - 90.0).max(y + 12.0);
            p.draw_line(
                nav.x + 14.0,
                footer_y,
                nav.right() - 14.0,
                footer_y,
                pal.outline_variant,
                hairline,
                false,
            );
            let mut fy = footer_y + 8.0;
            for sec in StudioSection::FOOTER {
                let row = RectF::new(nav.x + 10.0, fy, nav.w - 20.0, 34.0);
                draw_sidebar_item(
                    p, row, sec, state, theme, pal, dpi_scale, text_cache, frame, focus_seq,
                );
                fy += 36.0;
            }

            // Calm minimal RAM status footer surface (zero drop-shadow box clutter).
            let foot_bg = if pal.is_high_contrast {
                pal.surface_card_inset
            } else if pal.is_light {
                pal.surface_card.with_alpha(0.82)
            } else {
                pal.surface_card_inset.with_alpha(0.62)
            };
            p.fill_rounded_rect(card, StudioRadii::NESTED_CARD, foot_bg);
            p.stroke_rounded_rect(
                card,
                StudioRadii::NESTED_CARD,
                pal.outline_variant,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
                false,
            );
            p.fill_circle(card.x + 14.0, card.y + 16.0, 3.2, pal.success);
            p.draw_text_role(
                "İsteğe Bağlı Stüdyo",
                RectF::new(card.x + 24.0, card.y + 8.0, card.w - 32.0, 16.0),
                TypeRole::ChipSecondary,
                pal.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
            p.draw_text_role(
                "Kapalıyken 0 MB RAM · 0 WebView2",
                RectF::new(card.x + 12.0, card.y + 25.0, card.w - 20.0, 15.0),
                TypeRole::MicroBadge,
                pal.text_secondary,
                TextAlign::Left,
                true,
                false,
                dpi_scale,
                text_cache,
            );
        }
        NavMode::IconRail => {
            p.fill_rect(nav, pal.surface_rail);
            p.draw_line(
                nav.right(),
                nav.y,
                nav.right(),
                nav.bottom(),
                pal.outline_variant,
                hairline,
                false,
            );
            let mut y = nav.y + 12.0;
            for sec in StudioSection::PRIMARY {
                let r = RectF::new(nav.x + 10.0, y, 36.0, 36.0);
                draw_rail_icon_item(p, r, sec, state, theme, pal, frame, focus_seq);
                y += 42.0;
            }
            let mut fy = (nav.bottom() - 92.0).max(y + 12.0);
            for sec in StudioSection::FOOTER {
                let r = RectF::new(nav.x + 10.0, fy, 36.0, 36.0);
                draw_rail_icon_item(p, r, sec, state, theme, pal, frame, focus_seq);
                fy += 42.0;
            }
        }
        NavMode::CompactTopStrip => {
            p.fill_rect(nav, pal.surface_rail);
            p.draw_line(
                nav.x,
                nav.bottom(),
                nav.right(),
                nav.bottom(),
                pal.outline_variant,
                hairline,
                false,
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
                    p.fill_rounded_rect(r, 8.0, pal.nav_active_fill);
                    if pal.is_high_contrast {
                        p.stroke_rounded_rect(r, 8.0, pal.outline_strong, 1.5, false);
                    }
                    p.fill_rounded_rect(
                        RectF::new(r.center_x() - 9.0, r.bottom() - 3.0, 18.0, 2.5),
                        1.25,
                        pal.primary,
                    );
                } else if st == InteractionState::Hover {
                    p.fill_rounded_rect(r, 8.0, pal.surface_track.with_alpha(0.65));
                }
                if st == InteractionState::FocusVisible {
                    p.draw_focus_ring(r, 7.0, theme);
                }
                p.draw_icon(
                    sec.icon(),
                    r.center_x(),
                    r.center_y(),
                    15.0,
                    if active {
                        pal.primary
                    } else {
                        pal.text_secondary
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
    pal: &StudioPalette,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let active = state.active_section == sec;
    let target = StudioHitTarget::SelectSection(sec);
    let st = node_interaction(state, target.node_id(), active);

    let nav_rad = StudioRadii::CONTROL + 1.0;
    if active {
        p.fill_rounded_rect(r, nav_rad, pal.nav_active_fill);
        if pal.is_high_contrast {
            p.stroke_rounded_rect(r, nav_rad, pal.outline_strong, 1.5, false);
        }
        p.fill_rounded_rect(
            RectF::new(r.x + 2.0, r.center_y() - 9.0, 3.0, 18.0),
            1.5,
            if pal.is_high_contrast {
                pal.on_primary
            } else {
                pal.primary
            },
        );
    } else if st == InteractionState::Hover {
        p.fill_rounded_rect(r, nav_rad, pal.text_primary.with_alpha(0.05));
    } else if st == InteractionState::Pressed {
        p.fill_rounded_rect(r, nav_rad, pal.text_primary.with_alpha(0.09));
    }
    if st == InteractionState::FocusVisible {
        p.draw_focus_ring(r, nav_rad, theme);
    }

    let ico_col = if active {
        if pal.is_high_contrast {
            pal.on_primary
        } else {
            pal.primary
        }
    } else {
        pal.text_secondary
    };
    let text_col = if active {
        if pal.is_high_contrast {
            pal.on_primary
        } else {
            pal.text_primary
        }
    } else {
        pal.text_secondary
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

    let count_label = match sec {
        StudioSection::WidgetsGallery => Some(("66+23", 38.0_f32)),
        StudioSection::DockAndShell => Some(("21", 24.0_f32)),
        _ => None,
    };
    if let Some((label, pw)) = count_label {
        let pill = RectF::new(r.right() - pw - 8.0, r.center_y() - 8.5, pw, 17.0);
        p.fill_rounded_rect(pill, 8.5, pal.surface_track);
        if pal.is_high_contrast {
            p.stroke_rounded_rect(pill, 8.5, pal.outline_strong, 1.0, false);
        }
        p.draw_text_role(
            label,
            pill,
            TypeRole::MicroBadge,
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
        target,
        r,
        5,
        A11yRole::TabItem,
        sec.title_tr(),
        None,
        active,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_rail_icon_item(
    p: &Painter<'_>,
    r: RectF,
    sec: StudioSection,
    state: &StudioState,
    theme: &ThemeSnapshot,
    pal: &StudioPalette,
    frame: &mut LayoutFrameBuilder,
    focus_seq: &mut u32,
) {
    let active = state.active_section == sec;
    let target = StudioHitTarget::SelectSection(sec);
    let st = node_interaction(state, target.node_id(), active);
    if active {
        p.fill_rounded_rect(r, StudioRadii::CONTROL + 1.0, pal.nav_active_fill);
        if pal.is_high_contrast {
            p.stroke_rounded_rect(
                r,
                StudioRadii::CONTROL + 1.0,
                pal.outline_strong,
                1.5,
                false,
            );
        }
        p.fill_rounded_rect(
            RectF::new(r.x + 1.5, r.center_y() - 9.0, 3.0, 18.0),
            1.5,
            pal.primary,
        );
    } else if st == InteractionState::Hover {
        p.fill_rounded_rect(
            r,
            StudioRadii::CONTROL + 1.0,
            pal.text_primary.with_alpha(0.05),
        );
    }
    if st == InteractionState::FocusVisible {
        p.draw_focus_ring(r, StudioRadii::CONTROL, theme);
    }
    p.draw_icon(
        sec.icon(),
        r.center_x(),
        r.center_y(),
        16.0,
        if active {
            if pal.is_high_contrast {
                pal.text_primary
            } else {
                pal.primary
            }
        } else {
            pal.text_secondary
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

/// Renders a sculpted luminous gradient star icon badge for the Aurora Studio brand lockup.
pub(crate) fn draw_brand_badge(
    p: &Painter<'_>,
    mark: RectF,
    radius: f32,
    pal: &StudioPalette,
    icon_size: f32,
) {
    if pal.is_high_contrast {
        p.fill_rounded_rect(mark, radius, pal.primary);
        p.stroke_rounded_rect(mark, radius, pal.outline_strong, 1.5, false);
        p.draw_icon(
            IconKind::Sparkles,
            mark.center_x(),
            mark.center_y(),
            icon_size,
            pal.on_primary,
        );
        return;
    }
    let top = pal.primary.lerp(Color::WHITE, 0.22);
    let bot = pal.primary.lerp(pal.secondary, 0.56);
    p.fill_rounded_rect(
        RectF::new(mark.x, mark.y + 1.5, mark.w, mark.h),
        radius,
        pal.primary
            .with_alpha(if pal.is_light { 0.20 } else { 0.34 }),
    );
    p.fill_linear_gradient_rounded(mark, radius, top, bot, true);
    let clipped = p.push_rounded_clip(mark, radius);
    p.fill_radial_glow(
        mark.x + mark.w * 0.32,
        mark.y + mark.h * 0.24,
        mark.w * 0.62,
        mark.h * 0.50,
        Color::WHITE.with_alpha(0.32),
    );
    p.draw_line(
        mark.x + radius * 0.55,
        mark.y + 0.9,
        mark.right() - radius * 0.55,
        mark.y + 0.9,
        Color::WHITE.with_alpha(0.46),
        1.0,
        false,
    );
    if clipped {
        p.pop_rounded_clip();
    }
    p.stroke_rounded_rect(mark, radius, Color::WHITE.with_alpha(0.24), 0.9, false);
    let ink = aurora_design::pick_readable_ink_color(top.lerp(bot, 0.5));
    p.draw_icon(
        IconKind::Sparkles,
        mark.center_x(),
        mark.center_y(),
        icon_size,
        ink,
    );
}

pub(crate) fn draw_simulated_desktop_backdrop(p: &Painter<'_>, vp: RectF, light: bool) {
    if light {
        p.fill_linear_gradient_rounded(
            vp,
            0.0,
            Color::from_hex("#F0F2F5"),
            Color::from_hex("#E5E8EE"),
            true,
        );
        p.fill_radial_glow(
            vp.w * 0.18,
            vp.h * 0.20,
            vp.w * 0.42,
            vp.h * 0.45,
            Color::from_hex("#E0F2FE").with_alpha(0.34),
        );
        p.fill_radial_glow(
            vp.w * 0.82,
            vp.h * 0.78,
            vp.w * 0.40,
            vp.h * 0.45,
            Color::WHITE.with_alpha(0.36),
        );
    } else {
        p.fill_linear_gradient_rounded(
            vp,
            0.0,
            Color::from_hex("#0D0B0A"),
            Color::from_hex("#181412"),
            true,
        );
        p.fill_radial_glow(
            vp.w * 0.24,
            vp.h * 0.18,
            vp.w * 0.42,
            vp.h * 0.45,
            Color::from_hex("#0EA5E9").with_alpha(0.20),
        );
        p.fill_radial_glow(
            vp.w * 0.80,
            vp.h * 0.72,
            vp.w * 0.38,
            vp.h * 0.48,
            Color::from_hex("#F97316").with_alpha(0.16),
        );
    }
}
