//! **Dock Şekli & Düzeni** elevated Material 3 card inside the unified **Tasarım Stüdyosu**.
//!
//! 100% independent from Theme and Custom Colors:
//! - Outlined `"Tüm 21 Stil ›"` pill button deep-jumping into `DockAndShell`
//! - 3 segmented Bar Layout pills inside `pal.surface_track` (`3 Ayrı Ada` · `Tek Gövde` · `Tam Genişlik`)
//! - 6 full-pill Quick Dock Shape chips (`draw_pill_chip`).

use aurora_design::{DockStyleSpec, InteractionState, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{draw_elevated_card, draw_pill_chip, StudioRadii};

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

const ICON_SIZE_PRESETS: [(&str, i32, u8); 5] = [
    ("Oto", 0, 0),
    ("Küçük", 50, 1),
    ("Normal", 66, 2),
    ("Büyük", 78, 3),
    ("Tam", 90, 4),
];

/// Renders the elevated **Dock Şekli & Düzeni** card within `(x, y, w)` and returns next Y.
pub(crate) fn render_dock_shape_strip_in(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32) -> f32 {
    let pal = ctx.palette();
    let pad = 14.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);
    let label_w = if inner_w >= 540.0 { 72.0 } else { 0.0 };
    let ctrl_x = inner_x + label_w;
    let ctrl_w = (inner_w - label_w).max(160.0);

    let all_specs = DockStyleSpec::all();
    let mut shape_items: Vec<(&str, u16, bool, RectF)> =
        Vec::with_capacity(QUICK_DOCK_SHAPES.len());
    let active_arch = DockStyleSpec::canonical_id(&ctx.state.prefs.shell_architecture);
    let row1_y = y + 54.0;
    let row2_y = row1_y + 36.0;
    let pill_h = 26.0_f32;
    let gap_x = 6.0_f32;
    let gap_y = 6.0_f32;
    let max_x = ctrl_x + ctrl_w;
    let mut sx = ctrl_x;
    let mut sy = row2_y;

    for &(arch_id, label) in &QUICK_DOCK_SHAPES {
        let Some(arch_idx) = all_specs.iter().position(|s| s.id == arch_id) else {
            continue;
        };
        let pw = (label.chars().count() as f32 * 6.4 + 26.0).clamp(84.0, 128.0);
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

    let row3_y = sy + pill_h + 10.0;
    let (_, eff_ico) = aurora_core::dock_resolved_dimensions_dip(
        active_arch,
        ctx.state.prefs.effective_dock_density(),
        ctx.state.prefs.dock_scale_percent,
        ctx.state.prefs.dock_icon_size_percent,
    );
    let ico_badge_w = 52.0_f32;
    let ico_max_x = (ctrl_x + ctrl_w - ico_badge_w - 8.0).max(ctrl_x + 120.0);
    let mut ico_items: Vec<(&str, u8, bool, RectF)> = Vec::with_capacity(ICON_SIZE_PRESETS.len());
    let mut ix = ctrl_x;
    let mut iy = row3_y;
    for &(label, target_pct, pidx) in &ICON_SIZE_PRESETS {
        let pw = (label.chars().count() as f32 * 6.5 + 24.0).clamp(48.0, 82.0);
        if ix + pw > ico_max_x + 0.5 && ix > ctrl_x {
            ix = ctrl_x;
            iy += pill_h + gap_y;
        }
        ico_items.push((
            label,
            pidx,
            ctx.state.prefs.dock_icon_size_percent == target_pct,
            RectF::new(ix, iy, pw, pill_h),
        ));
        ix += pw + gap_x;
    }

    let card_h = (iy + pill_h + pad - y).max(168.0);
    let card = RectF::new(x, y, w, card_h);
    draw_elevated_card(ctx.painter, card, StudioRadii::CARD_OUTER, &pal, false);

    // Header row: Title + subtitle + outlined "Tüm 21 Stil ›" pill button
    let all_btn_w = 112.0_f32;
    let all_btn = RectF::new(card.right() - pad - all_btn_w, y + 16.0, all_btn_w, 26.0);
    let title_w = (all_btn.x - inner_x - 10.0).max(120.0);
    ctx.painter.draw_text_role(
        "Dock Şekli & Düzeni",
        RectF::new(inner_x, y + 14.0, title_w, 20.0),
        TypeRole::SectionTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Temadan ve renklerden %100 bağımsız",
        RectF::new(inner_x, y + 34.0, title_w, 16.0),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let all_target = StudioHitTarget::JumpConfigStep(0);
    let all_st = ctx.interaction(all_target, false);
    let all_rad = all_btn.h * 0.5;
    let all_fill = match all_st {
        InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.06),
        InteractionState::Pressed => pal.surface_card_inset.lerp(pal.text_primary, 0.11),
        _ => pal
            .surface_card_inset
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.58 }),
    };
    let all_border = match all_st {
        InteractionState::Hover | InteractionState::Pressed => pal.outline_strong,
        _ => pal.outline_variant,
    };
    ctx.painter.fill_rounded_rect(all_btn, all_rad, all_fill);
    ctx.painter.stroke_rounded_rect(
        all_btn,
        all_rad,
        all_border,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );
    if all_st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(all_btn, all_rad, ctx.theme);
    }
    ctx.painter.draw_text_role(
        "Tüm 21 Stil ›",
        all_btn,
        TypeRole::ChipSecondary,
        pal.text_primary,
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

    // Row 1: Segmented Bar Layout control inside pal.surface_track
    if label_w > 0.0 {
        ctx.painter.draw_text_role(
            "Düzen",
            RectF::new(inner_x, row1_y, label_w - 6.0, 30.0),
            TypeRole::Control,
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
    let seg_track = RectF::new(ctrl_x, row1_y, ctrl_w, 30.0);
    let track_rad = seg_track.h * 0.5;
    ctx.painter
        .fill_rounded_rect(seg_track, track_rad, pal.surface_track);
    ctx.painter.stroke_rounded_rect(
        seg_track,
        track_rad,
        pal.outline_variant,
        if pal.is_high_contrast { 1.5 } else { 1.0 },
        false,
    );

    let seg_inner = seg_track.inset(3.0, 3.0);
    let cap_rad = seg_inner.h * 0.5;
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
                .fill_rounded_rect(sr, cap_rad, pal.chip_selected_fill);
            ctx.painter.stroke_rounded_rect(
                sr,
                cap_rad,
                pal.chip_selected_border,
                if pal.is_high_contrast { 1.5 } else { 1.0 },
                false,
            );
        } else if st == InteractionState::Hover {
            ctx.painter
                .fill_rounded_rect(sr, cap_rad, pal.surface_card_inset.with_alpha(0.75));
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(sr, cap_rad, ctx.theme);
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
                pal.chip_selected_ink
            } else {
                pal.text_secondary
            },
            TextAlign::Center,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, sr, A11yRole::TabItem, label, None, selected);
    }

    // Row 2: 6 Quick Dock Shape full-pill chips
    if label_w > 0.0 {
        ctx.painter.draw_text_role(
            "Hızlı Şekil",
            RectF::new(inner_x, row2_y, label_w - 6.0, pill_h),
            TypeRole::Control,
            pal.text_secondary,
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
        draw_pill_chip(
            ctx.painter,
            pr,
            label,
            selected,
            st,
            &pal,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, pr, A11yRole::TabItem, label, None, selected);
    }

    // Row 3: Quick Dock Icon Size full-pill presets + live px readout badge
    if label_w > 0.0 {
        ctx.painter.draw_text_role(
            "Simge",
            RectF::new(inner_x, row3_y, label_w - 6.0, pill_h),
            TypeRole::Control,
            pal.text_secondary,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
    for (label, pidx, selected, pr) in ico_items {
        let target = StudioHitTarget::SetDockIconSizePreset(pidx);
        let st = ctx.interaction(target, selected);
        draw_pill_chip(
            ctx.painter,
            pr,
            label,
            selected,
            st,
            &pal,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, pr, A11yRole::TabItem, label, None, selected);
    }
    let badge_r = RectF::new(
        ctrl_x + ctrl_w - ico_badge_w,
        row3_y + 2.0,
        ico_badge_w,
        pill_h - 4.0,
    );
    ctx.painter
        .fill_rounded_rect(badge_r, badge_r.h * 0.5, pal.surface_card_inset);
    ctx.painter
        .stroke_rounded_rect(badge_r, badge_r.h * 0.5, pal.outline_variant, 1.0, false);
    let badge_text = format!("{:.0} px", eff_ico);
    ctx.painter.draw_text_role(
        &badge_text,
        badge_r,
        TypeRole::ControlNumeric,
        pal.primary,
        TextAlign::Center,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    card.bottom() + 16.0
}
