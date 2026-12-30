//! Full-bleed atmospheric Theme Preview Card renderer for **Tema Seçimi & Duvar Kağıdı**.

use aurora_core::{Color, ColorMode};
use aurora_design::{
    ensure_min_contrast, scene_for_theme, InteractionState, ThemePack, ThemeSnapshot, TypeRole,
    WindowsSystemPalette,
};
use aurora_render::{draw_aurora_scene, A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::hsv::WcagBadgeSummary;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::theme_vibe_tr;
use crate::studio_palette::StudioRadii;

pub(crate) fn draw_theme_preview_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    idx: u16,
    pack: &ThemePack,
    win: &WindowsSystemPalette,
) {
    let pal = ctx.palette();
    let selected = ctx.state.active_theme_id.eq_ignore_ascii_case(&pack.id);
    let target = StudioHitTarget::SelectTheme(idx);
    let st = ctx.interaction(target, selected);
    let snap = ThemeSnapshot::resolve(pack, win, None);
    let wcag = WcagBadgeSummary::from_theme(&snap);
    let hovered = st == InteractionState::Hover;
    let is_light = snap.color_mode == ColorMode::Light;
    let (p, rad) = (ctx.painter, StudioRadii::NESTED_CARD);

    if !pal.is_high_contrast && (selected || hovered) {
        let lift = RectF::new(card.x, card.y + 2.5, card.w, card.h);
        p.fill_rounded_rect(
            lift,
            rad,
            pal.card_shadow.with_alpha(pal.card_shadow.a * 0.9),
        );
    }

    let clipped = p.push_rounded_clip(card, rad);
    draw_aurora_scene(
        p,
        card,
        scene_for_theme(&pack.id),
        snap.accent_primary,
        is_light,
    );

    // Smooth atmospheric vignette scrim keeping full-bleed artwork rich and typography razor sharp.
    let (top_scrim, bot_scrim, title_col, vibe_col) = if is_light {
        let base = Color::rgba(255, 255, 255, 0.90);
        let t = ensure_min_contrast(Color::from_hex("#0F172A"), base, 7.0);
        let v = ensure_min_contrast(Color::from_hex("#334155"), base, 4.5);
        (Color::rgba(15, 23, 42, 0.06), base, t, v)
    } else {
        let base = Color::rgba(7, 10, 18, 0.88);
        let t = ensure_min_contrast(Color::from_hex("#F8FAFC"), base, 7.0);
        let v = ensure_min_contrast(Color::from_hex("#CBD5E1"), base, 4.5);
        (Color::rgba(7, 10, 18, 0.22), base, t, v)
    };
    let top_band = RectF::new(card.x, card.y, card.w, card.h * 0.26);
    let bot_band = RectF::new(card.x, card.y + card.h * 0.34, card.w, card.h * 0.66);
    p.fill_linear_gradient_rounded(top_band, 0.0, top_scrim, top_scrim.with_alpha(0.0), true);
    p.fill_linear_gradient_rounded(bot_band, 0.0, bot_scrim.with_alpha(0.0), bot_scrim, true);

    // 3 luminous palette dots anchored top-left with whisper shadow and rim.
    let sw_third = snap.surface2.lerp(snap.accent_primary, 0.32);
    let dot_rim = if is_light {
        Color::rgba(15, 23, 42, 0.20)
    } else {
        Color::rgba(255, 255, 255, 0.28)
    };
    for (i, col) in [snap.accent_primary, snap.accent_secondary, sw_third]
        .into_iter()
        .enumerate()
    {
        let (dx, dy) = (card.x + 12.0 + i as f32 * 11.0, card.y + 12.0);
        p.fill_circle(dx, dy + 0.8, 4.0, Color::rgba(0, 0, 0, 0.16));
        p.fill_circle(dx, dy, 3.8, col);
        p.stroke_circle(dx, dy, 3.8, dot_rim, 0.75, false);
    }

    // Subtle frosted checkmark badge top-right only when selected.
    if selected {
        let (bx, by) = (card.right() - 15.0, card.y + 14.0);
        let badge_bg = if is_light {
            Color::rgba(255, 255, 255, 0.86)
        } else {
            Color::rgba(7, 10, 18, 0.56)
        };
        let badge_ico = if is_light { pal.primary } else { Color::WHITE };
        p.fill_circle(bx, by, 9.0, badge_bg);
        p.stroke_circle(bx, by, 9.0, pal.primary.with_alpha(0.82), 1.15, false);
        p.draw_icon(IconKind::Check, bx, by, 10.0, badge_ico);
    }
    if clipped {
        p.pop_rounded_clip();
    }

    let (rim_col, rim_w) = if selected {
        (
            if pal.is_high_contrast {
                pal.outline_strong
            } else {
                pal.primary.with_alpha(0.88)
            },
            if pal.is_high_contrast { 2.0 } else { 1.5 },
        )
    } else if hovered {
        (pal.outline_strong, 1.1)
    } else {
        (
            pal.outline_variant,
            if pal.is_high_contrast { 1.5 } else { 1.0 },
        )
    };
    p.stroke_rounded_rect(card, rad, rim_col, rim_w, false);
    if st == InteractionState::FocusVisible {
        p.draw_focus_ring(card.outset(2.0, 2.0), rad + 2.0, ctx.theme);
    }

    let (tx, cw) = (card.x + 10.0, (card.w - 20.0).max(48.0));
    p.draw_text_role(
        &pack.display_name,
        RectF::new(tx, card.bottom() - 35.0, cw, 17.0),
        TypeRole::RowTitle,
        title_col,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    p.draw_text_role(
        theme_vibe_tr(&pack.id),
        RectF::new(tx, card.bottom() - 19.0, cw, 15.0),
        TypeRole::Caption,
        vibe_col,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        target,
        card,
        A11yRole::ListItem,
        &pack.display_name,
        Some(wcag.compact_badge_text()),
        selected,
    );
}
