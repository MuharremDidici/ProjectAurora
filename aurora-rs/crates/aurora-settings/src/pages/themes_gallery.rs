//! Sub-tab 1 of **Temalar ve Optik** — **Hazır Temalar**:
//! Clean live preview stage, plain-Turkish filter chips (`Tümü`, `Koyu`, `Porselen Açık`,
//! `Donanım`, `Yüksek Kontrast`), and airy responsive 3–5 column cards with plain-Turkish vibe
//! descriptions and an unmistakable active checkmark badge.

use aurora_core::ColorMode;
use aurora_design::{
    pick_readable_ink_color, InteractionState, ThemePack, ThemeSnapshot, TypeRole,
    WindowsSystemPalette,
};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::hsv::WcagBadgeSummary;
use crate::model::ThemeGalleryFilter;
use crate::pages::preview_stage::{draw_stage_wallpaper, render_live_preview_stage};
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::theme_vibe_tr;

pub(crate) fn render_preset_themes_tab(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let mut y = render_live_preview_stage(ctx, y, 142.0);
    let x = ctx.content_x();
    let w = ctx.content_w();

    // Clean filter chips row (plain Turkish)
    let mut fx = x;
    let mut fy = y;
    let max_x = x + w;
    for &filter in &ThemeGalleryFilter::ALL {
        let label = filter.label_tr();
        let fw = (label.chars().count() as f32 * 7.2 + 24.0).clamp(64.0, 146.0);
        if fx + fw > max_x && fx > x {
            fx = x;
            fy += 30.0;
        }
        let fr = RectF::new(fx, fy, fw, 26.0);
        let active = ctx.state.theme_filter == filter;
        let target = StudioHitTarget::SetThemeFilter(filter);
        let st = ctx.interaction(target, active);
        if active {
            ctx.painter
                .fill_rounded_rect(fr, 7.5, ctx.theme.accent_primary);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(fr, 7.5, st, false, ctx.theme);
        }
        let ink = if active {
            ctx.theme.accent_ink
        } else {
            ctx.theme.text_primary
        };
        ctx.painter.draw_text_role(
            label,
            fr,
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
        ctx.push_node(target, fr, A11yRole::TabItem, label, None, active);
        fx += fw + 8.0;
    }

    let packs = ctx.state.visible_theme_packs();
    let cols = ctx.layout.gallery_columns.max(1);
    let gap = 14.0_f32;
    let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 114.0_f32;
    y = fy + 38.0;
    let win = WindowsSystemPalette::default();

    for (idx, pack) in packs.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let card = RectF::new(
            x + col as f32 * (card_w + gap),
            y + row as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        draw_theme_preview_card(ctx, card, idx as u16, pack, &win);
    }

    let total_rows = packs.len().div_ceil(cols);
    y + total_rows as f32 * (card_h + gap)
}

fn draw_theme_preview_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    idx: u16,
    pack: &ThemePack,
    win: &WindowsSystemPalette,
) {
    let selected = ctx.state.active_theme_id.eq_ignore_ascii_case(&pack.id);
    let target = StudioHitTarget::SelectTheme(idx);
    let st = ctx.interaction(target, selected);
    let snap = ThemeSnapshot::resolve(pack, win, None);
    let wcag = WcagBadgeSummary::from_theme(&snap);

    let card_bg = if ctx.theme.color_mode == ColorMode::Light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 12.0, card_bg);

    let mini_stage = RectF::new(card.x + 8.0, card.y + 8.0, card.w - 16.0, 52.0);
    let clipped = ctx.painter.push_rounded_clip(mini_stage, 8.0);
    draw_stage_wallpaper(
        ctx.painter,
        mini_stage,
        snap.color_mode == ColorMode::Light,
        snap.accent_primary,
    );
    let mini_isl = RectF::new(mini_stage.center_x() - 28.0, mini_stage.y + 6.0, 56.0, 9.0);
    ctx.painter
        .fill_rounded_rect(mini_isl, 4.5, snap.surface1.with_alpha(0.92));
    ctx.painter.fill_circle(
        mini_isl.x + 7.0,
        mini_isl.center_y(),
        2.2,
        snap.accent_primary,
    );

    let mini_dock = RectF::new(
        mini_stage.x + 14.0,
        mini_stage.bottom() - 21.0,
        mini_stage.w - 28.0,
        16.0,
    );
    ctx.painter
        .draw_crystal_surface(mini_dock, 6.0, &snap, &snap.material, true);
    for dot_i in 0..5 {
        let dx = mini_dock.x + 12.0 + dot_i as f32 * 13.0;
        let col = if dot_i == 1 {
            snap.accent_primary
        } else if dot_i == 3 {
            snap.accent_secondary
        } else {
            snap.text_secondary
        };
        ctx.painter
            .fill_rounded_rect(RectF::new(dx, mini_dock.y + 4.0, 7.5, 7.5), 2.2, col);
    }
    if clipped {
        ctx.painter.pop_rounded_clip();
    }

    // Big unmistakable active checkmark pill when selected
    if selected {
        let pill = RectF::new(mini_stage.right() - 62.0, mini_stage.y + 5.0, 57.0, 20.0);
        ctx.painter
            .fill_rounded_rect(pill, 10.0, ctx.theme.accent_primary);
        let chk_ink = pick_readable_ink_color(ctx.theme.accent_primary);
        ctx.painter.draw_icon(
            IconKind::Check,
            pill.x + 11.0,
            pill.center_y(),
            10.5,
            chk_ink,
        );
        ctx.painter.draw_text_role(
            "Aktif",
            RectF::new(pill.x + 20.0, pill.y, pill.w - 24.0, pill.h),
            TypeRole::MicroBadge,
            chk_ink,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    // Theme title + 2 accent dots
    ctx.painter.draw_text_role(
        &pack.display_name,
        RectF::new(
            card.x + 12.0,
            mini_stage.bottom() + 7.0,
            card.w - 50.0,
            18.0,
        ),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    let dot_y = mini_stage.bottom() + 16.0;
    ctx.painter
        .fill_circle(card.right() - 26.0, dot_y, 4.5, snap.accent_primary);
    ctx.painter
        .fill_circle(card.right() - 14.0, dot_y, 4.5, snap.accent_secondary);

    // Plain-Turkish 1-line vibe description
    ctx.painter.draw_text_role(
        theme_vibe_tr(&pack.id),
        RectF::new(
            card.x + 12.0,
            mini_stage.bottom() + 27.0,
            card.w - 24.0,
            18.0,
        ),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let (b_col, b_w) = if selected {
        (ctx.theme.accent_primary, 2.0)
    } else if st == InteractionState::Hover {
        (ctx.theme.border_strong, 1.2)
    } else {
        (ctx.theme.border_subtle, 1.0)
    };
    ctx.painter
        .stroke_rounded_rect(card, 12.0, b_col, b_w, false);
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(card, 12.0, ctx.theme);
    }

    ctx.push_node(
        target,
        card,
        A11yRole::ListItem,
        &pack.display_name,
        Some(wcag.compact_badge_text()),
        selected,
    );
}
