//! Calm 4-Step Modular Configuration Guide Bar rendered at the top of `DockAndShell`,
//! `ThemesAndOptics`, and `WidgetsGallery`.
//!
//! Keeps every visual axis 100% independent and crystal clear:
//! `1 · Dock Şekli` -> `2 · Renk Teması` -> `3 · Cam & Kontrast` -> `4 · Widget & Ada`.

use aurora_design::{InteractionState, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::model::{StudioSection, StudioState, ThemesSubTab};
use crate::pages::rows::PageCtx;
use crate::studio_palette::StudioRadii;

const CONFIG_STEPS: [(&str, &str, u8); 4] = [
    ("1 · Dock Şekli", "Bağımsız Dock formu ve yerleşimi", 0),
    ("2 · Renk Teması", "Renk paleti ve duvar kağıdı", 1),
    ("3 · Cam & Kontrast", "Materyal, kontrast ve bulanıklık", 2),
    ("4 · Widget & Ada", "Widget'lar ve temayı yedir", 3),
];

/// Returns the active 0-based modular configuration step (`0..=3`) for `state`.
pub(crate) fn active_config_step(state: &StudioState) -> u8 {
    match state.active_section {
        StudioSection::DockAndShell => 0,
        StudioSection::ThemesAndOptics => match state.themes_sub_tab {
            ThemesSubTab::PresetThemes => 1,
            _ => 2,
        },
        StudioSection::WidgetsGallery | StudioSection::DynamicIsland => 3,
        _ => 1,
    }
}

/// Renders the compact 4-Step Modular Configuration Guide Bar and returns the next Y coordinate.
pub(crate) fn render_config_flow_bar(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let pal = ctx.palette();
    let x = ctx.content_x();
    let w = ctx.content_w();
    let active_step = active_config_step(ctx.state);
    let single_row = w >= 560.0;
    let (pad, pill_h) = (3.5_f32, 25.0_f32);
    let bar_h = if single_row {
        pill_h + pad * 2.0
    } else {
        pill_h * 2.0 + 4.0 + pad * 2.0
    };
    let bar = RectF::new(x, y, w, bar_h);
    let bar_rad = if single_row {
        bar.h * 0.5
    } else {
        StudioRadii::NESTED_CARD
    };
    ctx.painter.fill_rounded_rect(
        bar,
        bar_rad,
        pal.surface_card_inset
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.44 }),
    );
    ctx.painter.stroke_rounded_rect(
        bar,
        bar_rad,
        pal.outline_variant
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.72 }),
        if pal.is_high_contrast { 1.25 } else { 0.85 },
        false,
    );

    let inner = bar.inset(pad, pad);
    let chev_gap = 12.0_f32;
    let step_w = if single_row {
        (inner.w - chev_gap * 3.0) / 4.0
    } else {
        (inner.w - 4.0) * 0.5
    };
    let chev_ink = if pal.is_high_contrast {
        pal.text_secondary
    } else {
        pal.text_secondary.with_alpha(0.45)
    };
    for (i, &(label, desc, step_idx)) in CONFIG_STEPS.iter().enumerate() {
        let sr = if single_row {
            RectF::new(
                inner.x + i as f32 * (step_w + chev_gap),
                inner.y,
                step_w,
                inner.h,
            )
        } else {
            RectF::new(
                inner.x + (i % 2) as f32 * (step_w + 4.0),
                inner.y + (i / 2) as f32 * (pill_h + 4.0),
                step_w,
                pill_h,
            )
        };
        draw_step_pill(ctx, sr, label, desc, step_idx, active_step == step_idx);
        if single_row && i < 3 {
            ctx.painter.draw_text_role(
                "›",
                RectF::new(sr.right(), inner.y, chev_gap, inner.h),
                TypeRole::ChipSecondary,
                chev_ink,
                TextAlign::Center,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );
        }
    }
    bar.bottom() + 9.0
}

fn draw_step_pill(
    ctx: &mut PageCtx<'_, '_>,
    sr: RectF,
    label: &str,
    desc: &str,
    step_idx: u8,
    active: bool,
) {
    let pal = ctx.palette();
    let target = StudioHitTarget::JumpConfigStep(step_idx);
    let st = ctx.interaction(target, active);
    let r = sr.h * 0.5;

    if active {
        let border = if pal.is_high_contrast {
            pal.outline_strong
        } else {
            pal.chip_selected_border.with_alpha(0.75)
        };
        let bw = if pal.is_high_contrast { 1.5 } else { 0.85 };
        ctx.painter.fill_rounded_rect(sr, r, pal.chip_selected_fill);
        ctx.painter.stroke_rounded_rect(sr, r, border, bw, false);
        ctx.painter
            .fill_circle(sr.x + 12.0, sr.center_y(), 2.5, pal.primary);
    } else if st == InteractionState::Hover {
        ctx.painter
            .fill_rounded_rect(sr, r, pal.surface_card_inset.with_alpha(0.75));
    } else if st == InteractionState::Pressed {
        ctx.painter.fill_rounded_rect(sr, r, pal.surface_track);
    }
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(sr, r, ctx.theme);
    }

    let text_r = if active {
        RectF::new(sr.x + 18.0, sr.y, (sr.w - 24.0).max(40.0), sr.h)
    } else {
        sr.inset(6.0, 0.0)
    };
    let ink = if active {
        pal.chip_selected_ink
    } else if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    ctx.painter.draw_text_role(
        label,
        text_r,
        if active {
            TypeRole::RowTitle
        } else {
            TypeRole::Control
        },
        ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        target,
        sr,
        A11yRole::TabItem,
        label,
        Some(desc.to_string()),
        active,
    );
}
