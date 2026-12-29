//! **Bölüm 2 — Tema Seçimi & Duvar Kağıdı** inside the unified **Tasarım Stüdyosu** workbench.
//!
//! Renders:
//! - Clean section heading explaining themes set the base atmosphere without locking custom colors
//! - Leading filter chips (`İmza (8)` · `Koyu` · `Porselen Açık` · `Donanım` · `Yüksek Kontrast` · `Tümü`)
//! - Compact Wallpaper & Widget Sync strip (`Duvar Kağıdı Uygula`, conditional `Orijinale Dön`,
//!   `Duvar Kağıdını Eşle`, `Widget'lara Tema Yedir`)
//! - Editorial 16:9 procedural Direct2D artwork cards (`draw_aurora_scene` + `draw_aurora_mini_dock`).

use aurora_core::{Color, ColorMode};
use aurora_design::{
    pick_readable_ink_color, scene_for_theme, InteractionState, ThemePack, ThemeSnapshot, TypeRole,
    WindowsSystemPalette,
};
use aurora_render::{
    draw_aurora_mini_dock, draw_aurora_scene, A11yRole, IconKind, RectF, TextAlign,
};

use crate::action_ids::{PrefToggleId, StudioHitTarget};
use crate::hsv::WcagBadgeSummary;
use crate::model::ThemeGalleryFilter;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::theme_vibe_tr;

/// Visual order of theme filter chips leading with the 8 Original Project Aurora Signature packs.
const DISPLAY_THEME_FILTERS: [ThemeGalleryFilter; 6] = [
    ThemeGalleryFilter::Signature,
    ThemeGalleryFilter::DarkFlagships,
    ThemeGalleryFilter::LightFlagships,
    ThemeGalleryFilter::TactileHardware,
    ThemeGalleryFilter::Accessibility,
    ThemeGalleryFilter::All,
];

/// Renders **Bölüm 2 — Tema Seçimi & Duvar Kağıdı** and returns the next Y coordinate.
pub(crate) fn render_themes_section(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();

    ctx.painter.draw_text_role(
        "Tema Seçimi & Duvar Kağıdı",
        RectF::new(x, y, w, 20.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Taban atmosfer ve duvar kağıdını seç — renkleri alttaki özelleştiriciyle dilediğin gibi değiştir.",
        RectF::new(x, y + 21.0, w, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let y = render_theme_filter_chips(ctx, y + 43.0);
    let y = render_wallpaper_sync_bar(ctx, y);

    let packs = ctx.state.visible_theme_packs();
    let cols = ctx.layout.gallery_columns.clamp(1, 4);
    let gap_x = 14.0_f32;
    let gap_y = 16.0_f32;
    let card_w = (w - gap_x * (cols as f32 - 1.0)) / cols as f32;
    let art_h = (card_w * 0.5625).clamp(88.0, 144.0);
    let card_h = art_h + 44.0;
    let win = WindowsSystemPalette::default();

    for (idx, pack) in packs.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let card = RectF::new(
            x + col as f32 * (card_w + gap_x),
            y + row as f32 * (card_h + gap_y),
            card_w,
            card_h,
        );
        draw_theme_preview_card(ctx, card, art_h, idx as u16, pack, &win);
    }

    let total_rows = packs.len().div_ceil(cols);
    y + total_rows as f32 * (card_h + gap_y) + 2.0
}

fn render_theme_filter_chips(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let mut fx = x;
    let mut fy = y;
    let max_x = x + w;

    for &filter in &DISPLAY_THEME_FILTERS {
        let label = filter.label_tr();
        let fw = (label.chars().count() as f32 * 7.0 + 24.0).clamp(62.0, 146.0);
        if fx + fw > max_x + 0.5 && fx > x {
            fx = x;
            fy += 31.0;
        }
        let fr = RectF::new(fx, fy, fw, 26.0);
        let active = ctx.state.theme_filter == filter;
        let target = StudioHitTarget::SetThemeFilter(filter);
        let st = ctx.interaction(target, active);
        if active {
            ctx.painter
                .fill_rounded_rect(fr, 8.0, ctx.theme.accent_primary);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(fr, 8.0, st, false, ctx.theme);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(fr, 8.0, ctx.theme);
        }
        ctx.painter.draw_text_role(
            label,
            fr,
            if active {
                TypeRole::RowTitle
            } else {
                TypeRole::Control
            },
            if active {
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
        ctx.push_node(target, fr, A11yRole::TabItem, label, None, active);
        fx += fw + 7.0;
    }

    fy + 34.0
}

/// Renders the compact 1-Click Wallpaper & Widget Sync Strip directly above the artwork cards.
fn render_wallpaper_sync_bar(ctx: &mut PageCtx<'_, '_>, y: f32) -> f32 {
    let (x, w) = (ctx.content_x(), ctx.content_w());
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let (pad_x, pad_y, pill_h, gap_x, gap_y) = (9.0_f32, 6.0_f32, 27.0_f32, 7.0_f32, 6.0_f32);
    let inner_x = x + pad_x;
    let inner_w = (w - pad_x * 2.0).max(160.0);
    let max_x = inner_x + inner_w;
    let show_restore = ctx.state.prefs.saved_original_wallpaper_path.is_some();
    let status_msg = ctx.state.wallpaper_status_msg.clone();
    let (mut cur_x, mut cur_y) = (inner_x, y + pad_y);

    let mut place = |item_w: f32| -> RectF {
        let clamped_w = item_w.min(inner_w);
        if cur_x + clamped_w > max_x + 0.5 && cur_x > inner_x {
            cur_x = inner_x;
            cur_y += pill_h + gap_y;
        }
        let rect = RectF::new(cur_x, cur_y, clamped_w, pill_h);
        cur_x += clamped_w + gap_x;
        rect
    };

    let apply_r = place(162.0);
    let restore_r = show_restore.then(|| place(126.0));
    let sync_r = place(156.0);
    let widget_sync_r = place(168.0);
    let status_r = status_msg.as_ref().map(|msg| {
        let sw = (msg.chars().count() as f32 * 6.0 + 26.0)
            .clamp(112.0, 198.0)
            .min(inner_w);
        if cur_x + sw <= max_x + 0.5 {
            RectF::new((max_x - sw).max(cur_x), cur_y, sw, pill_h)
        } else {
            cur_x = inner_x;
            cur_y += pill_h + gap_y;
            RectF::new(cur_x, cur_y, sw, pill_h)
        }
    });

    let bar_h = (cur_y + pill_h + pad_y - y).max(39.0);
    let bar = RectF::new(x, y, w, bar_h);
    let bar_bg = if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.70)
    };
    ctx.painter.fill_rounded_rect(bar, 10.0, bar_bg);
    ctx.painter
        .stroke_rounded_rect(bar, 10.0, ctx.theme.border_subtle, 1.0, false);

    draw_bar_action_button(
        ctx,
        apply_r,
        StudioHitTarget::ApplyThemeWallpaper,
        IconKind::Desktop,
        "Duvar Kağıdı Uygula",
        true,
    );
    if let Some(rr) = restore_r {
        draw_bar_action_button(
            ctx,
            rr,
            StudioHitTarget::RestoreOriginalWallpaper,
            IconKind::Refresh,
            "Orijinale Dön",
            false,
        );
    }
    draw_sync_toggle_chip(
        ctx,
        sync_r,
        PrefToggleId::AutoSyncThemeWallpaper,
        "Duvar Kağıdını Eşle",
        is_light,
    );
    draw_sync_toggle_chip(
        ctx,
        widget_sync_r,
        PrefToggleId::SyncThemeToWidgets,
        "Widget'lara Tema Yedir",
        is_light,
    );

    if let (Some(msg), Some(sr)) = (status_msg.as_deref(), status_r) {
        let ok = ctx.theme.state_success;
        ctx.painter
            .fill_rounded_rect(sr, 7.5, ok.with_alpha(if is_light { 0.14 } else { 0.18 }));
        ctx.painter
            .stroke_rounded_rect(sr, 7.5, ok.with_alpha(0.70), 1.0, false);
        ctx.painter
            .draw_icon(IconKind::Check, sr.x + 12.0, sr.center_y(), 10.0, ok);
        ctx.painter.draw_text_role(
            msg,
            RectF::new(sr.x + 21.0, sr.y, sr.w - 26.0, sr.h),
            TypeRole::MicroBadge,
            if is_light { ctx.theme.text_primary } else { ok },
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }
    bar.bottom() + 12.0
}

fn draw_bar_action_button(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    target: StudioHitTarget,
    icon: IconKind,
    label: &str,
    primary: bool,
) {
    let st = ctx.interaction(target, false);
    let style = ctx
        .painter
        .draw_interaction_frame(rect, 7.5, st, primary, ctx.theme);
    ctx.painter
        .draw_icon(icon, rect.x + 12.5, rect.center_y(), 11.5, style.ink);
    ctx.painter.draw_text_role(
        label,
        RectF::new(rect.x + 22.0, rect.y, rect.w - 27.0, rect.h),
        TypeRole::Control,
        style.ink,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(target, rect, A11yRole::Button, label, None, false);
}

fn draw_sync_toggle_chip(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    pref: PrefToggleId,
    label: &str,
    is_light: bool,
) {
    let target = StudioHitTarget::TogglePref(pref);
    let enabled = ctx.state.pref_value(pref);
    let st = ctx.interaction(target, enabled);
    if enabled {
        ctx.painter.fill_rounded_rect(
            rect,
            7.5,
            ctx.theme
                .accent_primary
                .with_alpha(if is_light { 0.14 } else { 0.22 }),
        );
        ctx.painter.stroke_rounded_rect(
            rect,
            7.5,
            ctx.theme.accent_primary.with_alpha(0.85),
            1.2,
            false,
        );
        ctx.painter.fill_circle(
            rect.x + 12.5,
            rect.center_y(),
            6.0,
            ctx.theme.accent_primary,
        );
        ctx.painter.draw_icon(
            IconKind::Check,
            rect.x + 12.5,
            rect.center_y(),
            8.5,
            pick_readable_ink_color(ctx.theme.accent_primary),
        );
    } else {
        let _ = ctx
            .painter
            .draw_interaction_frame(rect, 7.5, st, false, ctx.theme);
        ctx.painter.stroke_circle(
            rect.x + 12.5,
            rect.center_y(),
            5.2,
            ctx.theme.border_strong,
            1.3,
            false,
        );
    }
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(rect, 7.5, ctx.theme);
    }
    ctx.painter.draw_text_role(
        label,
        RectF::new(rect.x + 23.0, rect.y, rect.w - 28.0, rect.h),
        TypeRole::Control,
        if enabled || st == InteractionState::Hover {
            ctx.theme.text_primary
        } else {
            ctx.theme.text_secondary
        },
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.push_node(
        target,
        rect,
        A11yRole::ToggleButton,
        label,
        Some(if enabled {
            "Açık".into()
        } else {
            "Kapalı".into()
        }),
        enabled,
    );
}

fn draw_theme_preview_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    art_h: f32,
    idx: u16,
    pack: &ThemePack,
    win: &WindowsSystemPalette,
) {
    let selected = ctx.state.active_theme_id.eq_ignore_ascii_case(&pack.id);
    let target = StudioHitTarget::SelectTheme(idx);
    let st = ctx.interaction(target, selected);
    let snap = ThemeSnapshot::resolve(pack, win, None);
    let wcag = WcagBadgeSummary::from_theme(&snap);
    let is_light_studio = ctx.theme.color_mode == ColorMode::Light;

    let art_r = RectF::new(card.x, card.y, card.w, art_h);
    let art_radius = 10.0_f32;

    if selected {
        ctx.painter.fill_rounded_rect(
            art_r.outset(2.5, 2.5),
            art_radius + 2.5,
            ctx.theme
                .accent_primary
                .with_alpha(if is_light_studio { 0.16 } else { 0.20 }),
        );
    }

    let clipped = ctx.painter.push_rounded_clip(art_r, art_radius);
    let scene = scene_for_theme(&pack.id);
    draw_aurora_scene(
        ctx.painter,
        art_r,
        scene,
        snap.accent_primary,
        snap.color_mode == ColorMode::Light,
    );
    draw_aurora_mini_dock(ctx.painter, art_r, &snap, ctx.dpi_scale, ctx.text_cache);

    if st == InteractionState::Hover && !selected {
        ctx.painter.fill_rect(art_r, Color::WHITE.with_alpha(0.05));
    }

    if selected {
        let pill = RectF::new(art_r.right() - 62.0, art_r.y + 8.0, 54.0, 20.0);
        ctx.painter
            .fill_rounded_rect(pill.outset(1.0, 1.0), 11.0, Color::BLACK.with_alpha(0.28));
        ctx.painter
            .fill_rounded_rect(pill, 10.0, ctx.theme.accent_primary);
        let chk_ink = pick_readable_ink_color(ctx.theme.accent_primary);
        ctx.painter.draw_icon(
            IconKind::Check,
            pill.x + 11.0,
            pill.center_y(),
            10.0,
            chk_ink,
        );
        ctx.painter.draw_text_role(
            "Aktif",
            RectF::new(pill.x + 19.0, pill.y, pill.w - 23.0, pill.h),
            TypeRole::MicroBadge,
            chk_ink,
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    if clipped {
        ctx.painter.pop_rounded_clip();
    }

    let (rim_col, rim_w) = if selected {
        (ctx.theme.accent_primary, 2.0)
    } else if st == InteractionState::Hover {
        (ctx.theme.border_strong, 1.4)
    } else if is_light_studio {
        (ctx.theme.border_subtle, 1.0)
    } else {
        (Color::WHITE.with_alpha(0.16), 1.0)
    };
    ctx.painter
        .stroke_rounded_rect(art_r, art_radius, rim_col, rim_w, false);

    if st == InteractionState::FocusVisible {
        ctx.painter
            .draw_focus_ring(art_r.outset(2.0, 2.0), art_radius + 2.0, ctx.theme);
    }

    let title_y = art_r.bottom() + 7.0;
    ctx.painter.draw_text_role(
        &pack.display_name,
        RectF::new(card.x + 2.0, title_y, card.w - 40.0, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let dot_y = title_y + 9.0;
    let dot_rim = ctx.theme.border_subtle.with_alpha(0.8);
    for (dx, col) in [(20.0, snap.accent_primary), (8.0, snap.accent_secondary)] {
        ctx.painter.fill_circle(card.right() - dx, dot_y, 4.0, col);
        ctx.painter
            .stroke_circle(card.right() - dx, dot_y, 4.0, dot_rim, 0.75, false);
    }

    ctx.painter.draw_text_role(
        theme_vibe_tr(&pack.id),
        RectF::new(card.x + 2.0, title_y + 19.0, card.w - 4.0, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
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
