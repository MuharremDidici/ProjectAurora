//! **Bölüm 1 — Dock Şekli & Düzeni** inside the unified **Tasarım Stüdyosu** workbench.
//!
//! 100% independent from Theme and Custom Colors:
//! - 3 sleek segmented Bar Layout pills (`3 Ayrı Ada` · `Tek Gövde` · `Tam Genişlik`)
//! - 6 popular Quick Dock Shape pills + `"Tüm 21 Stil →"` deep-jump into `DockAndShell`.

use aurora_core::ColorMode;
use aurora_design::{DockStyleSpec, InteractionState, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;

const BAR_LAYOUT_PILLS: [(&str, StudioHitTarget, &str); 3] = [
    (
        "3 Ayrı Ada",
        StudioHitTarget::SetDockBarLayout(0),
        "Split3Zone",
    ),
    ("Tek Gövde", StudioHitTarget::SetDockBarLayout(1), "Unified"),
    (
        "Tam Genişlik",
        StudioHitTarget::SetDockBarLayout(2),
        "FullWidth",
    ),
];

/// 6 popular, visually distinct canonical Dock architectures for 1-click shaping.
const QUICK_DOCK_SHAPES: [(&str, &str); 6] = [
    ("tahoe-glass", "Tahoe Cam"),
    ("aurora-halo", "Sıvı Kapsül"),
    ("linear-studio", "Doğrusal Stüdyo"),
    ("leica-dial", "Leica Kadran"),
    ("bento-bricks", "Bento Kartlar"),
    ("braun-atelier", "Braun Kadran"),
];

/// Renders the compact **Dock Şekli & Düzeni** workbench card and returns the next Y coordinate.
pub(crate) fn render_dock_shape_strip(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let pad = 12.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);
    let label_w = if inner_w >= 540.0 { 68.0 } else { 0.0 };
    let ctrl_x = inner_x + label_w;
    let ctrl_w = (inner_w - label_w).max(160.0);

    // Pre-compute wrapping layout for the 6 quick Dock shape pills so card height is exact.
    let all_specs = DockStyleSpec::all();
    let mut shape_items: Vec<(&str, u16, bool, RectF)> =
        Vec::with_capacity(QUICK_DOCK_SHAPES.len());
    let active_arch = DockStyleSpec::canonical_id(&ctx.state.prefs.shell_architecture);
    let row2_start_y = y + 72.0;
    let mut sx = ctrl_x;
    let mut sy = row2_start_y;
    let pill_h = 28.0_f32;
    let gap_x = 5.0_f32;
    let gap_y = 6.0_f32;
    let max_x = ctrl_x + ctrl_w;

    for &(arch_id, label) in &QUICK_DOCK_SHAPES {
        let Some(arch_idx) = all_specs.iter().position(|s| s.id == arch_id) else {
            continue;
        };
        let pw = (label.chars().count() as f32 * 6.0 + 30.0).clamp(86.0, 122.0);
        if sx + pw > max_x + 0.5 && sx > ctrl_x {
            sx = ctrl_x;
            sy += pill_h + gap_y;
        }
        shape_items.push((
            label,
            arch_idx as u16,
            active_arch == arch_id,
            RectF::new(sx, sy, pw, pill_h),
        ));
        sx += pw + gap_x;
    }

    let card_h = (sy + pill_h + pad - y).max(108.0);
    let card = RectF::new(x, y, w, card_h);
    let card_bg = if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 12.0, card_bg);
    ctx.painter
        .stroke_rounded_rect(card, 12.0, ctx.theme.border_subtle, 1.0, false);

    // Header row: Title + independent badge + "Tüm 21 Stil →" jump button
    let all_btn_w = 108.0_f32;
    let all_btn = RectF::new(card.right() - pad - all_btn_w, y + 9.0, all_btn_w, 24.0);
    ctx.painter.draw_text_role(
        "Dock Şekli & Düzeni",
        RectF::new(inner_x, y + 10.0, 148.0, 20.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if inner_w >= 460.0 {
        let tag_x = inner_x + 150.0;
        let tag_w = (all_btn.x - tag_x - 8.0).max(0.0);
        if tag_w >= 110.0 {
            ctx.painter.draw_text_role(
                "· Temadan ve renklerden %100 bağımsız",
                RectF::new(tag_x, y + 11.0, tag_w, 18.0),
                TypeRole::Caption,
                ctx.theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                ctx.dpi_scale,
                ctx.text_cache,
            );
        }
    }

    let all_target = StudioHitTarget::JumpConfigStep(0);
    let all_st = ctx.interaction(all_target, false);
    let all_style = ctx
        .painter
        .draw_interaction_frame(all_btn, 7.0, all_st, false, ctx.theme);
    ctx.painter.draw_text_role(
        "Tüm 21 Stil →",
        all_btn,
        TypeRole::ChipSecondary,
        all_style.ink,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        all_target,
        all_btn,
        A11yRole::Button,
        "Tüm 21 Dock Stilini Aç",
        None,
        false,
    );

    // Row 1: Bar Layout segmented pills (`3 Ayrı Ada` · `Tek Gövde` · `Tam Genişlik`)
    let row1_y = y + 38.0;
    if label_w > 0.0 {
        ctx.painter.draw_text_role(
            "Düzen",
            RectF::new(inner_x, row1_y, label_w - 6.0, 28.0),
            TypeRole::Control,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
    let seg_track = RectF::new(ctrl_x, row1_y, ctrl_w, 28.0);
    ctx.painter.fill_rounded_rect(
        seg_track,
        8.0,
        if is_light {
            ctx.theme.surface2
        } else {
            ctx.theme.surface_recessed
        },
    );
    ctx.painter
        .stroke_rounded_rect(seg_track, 8.0, ctx.theme.border_subtle, 1.0, false);

    let seg_inner = seg_track.inset(2.0, 2.0);
    let seg_gap = 3.0_f32;
    let seg_w = (seg_inner.w - seg_gap * 2.0) / 3.0;
    for (idx, &(label, target, mode_id)) in BAR_LAYOUT_PILLS.iter().enumerate() {
        let sr = RectF::new(
            seg_inner.x + idx as f32 * (seg_w + seg_gap),
            seg_inner.y,
            seg_w,
            seg_inner.h,
        );
        let selected = ctx.state.dock_bar_layout == mode_id;
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter
                .fill_rounded_rect(sr, 6.0, ctx.theme.accent_primary);
        } else if st == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(sr, 6.0, ctx.theme.control_hover);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, 6.0, ctx.theme);
        }
        ctx.painter.draw_text_role(
            label,
            sr,
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            if selected {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_primary
            },
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, sr, A11yRole::TabItem, label, None, selected);
    }

    // Row 2: 6 Quick Dock Shape pills
    if label_w > 0.0 {
        ctx.painter.draw_text_role(
            "Hızlı Şekil",
            RectF::new(inner_x, row2_start_y, label_w - 6.0, pill_h),
            TypeRole::Control,
            ctx.theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
    for (label, arch_idx, selected, pr) in shape_items {
        let target = StudioHitTarget::SelectDockArch(arch_idx);
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter.fill_rounded_rect(
                pr,
                7.5,
                ctx.theme
                    .accent_primary
                    .with_alpha(if is_light { 0.14 } else { 0.22 }),
            );
            ctx.painter
                .stroke_rounded_rect(pr, 7.5, ctx.theme.accent_primary, 1.4, false);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(pr, 7.5, st, false, ctx.theme);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(pr, 7.5, ctx.theme);
        }
        ctx.painter.fill_circle(
            pr.x + 10.0,
            pr.center_y(),
            2.8,
            if selected {
                ctx.theme.accent_primary
            } else {
                ctx.theme.text_secondary.with_alpha(0.65)
            },
        );
        ctx.painter.draw_text_role(
            label,
            RectF::new(pr.x + 17.0, pr.y, pr.w - 21.0, pr.h),
            if selected {
                TypeRole::Control
            } else {
                TypeRole::ChipSecondary
            },
            ctx.theme.text_primary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, pr, A11yRole::TabItem, label, None, selected);
    }

    card.bottom() + 14.0
}
