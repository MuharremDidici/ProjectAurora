//! **Tema Seçimi & Duvar Kağıdı** elevated Material 3 card inside **Tasarım Stüdyosu**.
//!
//! Renders full-pill filter chips (`İmza (8)` first), the recessed Wallpaper & Widget Sync strip,
//! and framed 16:9 procedural Direct2D artwork cards (`NESTED_CARD` outer frame, `8 DIP` pad,
//! concentric `8.0` inner artwork, `4×2` grid when `left_w >= 540 DIP`).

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
use crate::studio_palette::{draw_elevated_card, draw_pill_chip, StudioRadii};

const DISPLAY_THEME_FILTERS: [ThemeGalleryFilter; 6] = [
    ThemeGalleryFilter::Signature,
    ThemeGalleryFilter::DarkFlagships,
    ThemeGalleryFilter::LightFlagships,
    ThemeGalleryFilter::TactileHardware,
    ThemeGalleryFilter::Accessibility,
    ThemeGalleryFilter::All,
];

struct WallpaperBarLayout {
    bar: RectF,
    apply_r: RectF,
    restore_r: Option<RectF>,
    sync_r: RectF,
    widget_sync_r: RectF,
    status_r: Option<RectF>,
}

/// Renders the elevated **Tema Seçimi & Duvar Kağıdı** card within `(x, y, w)` and returns next Y.
pub(crate) fn render_themes_section_in(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32) -> f32 {
    let pal = ctx.palette();
    let pad = 16.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);

    let (chip_items, chips_end_y) = layout_filter_chips(inner_x, y + 58.0, inner_w);
    let show_restore = ctx.state.prefs.saved_original_wallpaper_path.is_some();
    let status_msg = ctx.state.wallpaper_status_msg.clone();
    let wp = layout_wallpaper_bar(
        inner_x,
        chips_end_y + 8.0,
        inner_w,
        show_restore,
        status_msg.as_deref(),
    );

    let packs = ctx.state.visible_theme_packs();
    let cols = if inner_w >= 1120.0 {
        5
    } else if inner_w >= 540.0 {
        4
    } else if inner_w >= 380.0 {
        2
    } else {
        1
    };
    let (gap_x, gap_y, card_pad) = (12.0_f32, 12.0_f32, 8.0_f32);
    let card_w = (inner_w - gap_x * (cols as f32 - 1.0)) / cols as f32;
    let art_h = ((card_w - card_pad * 2.0).max(72.0) * 0.5625).clamp(76.0, 136.0);
    let card_h = card_pad + art_h + 42.0 + card_pad;
    let grid_y = wp.bar.bottom() + 14.0;
    let rows = packs.len().div_ceil(cols);
    let grid_h = if rows == 0 {
        0.0
    } else {
        rows as f32 * card_h + (rows - 1) as f32 * gap_y
    };

    let outer = RectF::new(x, y, w, (grid_y + grid_h + pad) - y);
    draw_elevated_card(ctx.painter, outer, StudioRadii::CARD_OUTER, &pal, false);

    let hdr = RectF::new(inner_x, y + 14.0, inner_w, 20.0);
    let sub = RectF::new(inner_x, y + 34.0, inner_w, 16.0);
    draw_txt(
        ctx,
        "Tema Seçimi & Duvar Kağıdı",
        hdr,
        TypeRole::SectionTitle,
        pal.text_primary,
    );
    let sub_copy =
        "Taban atmosfer ve duvar kağıdını seç — renkleri özelleştiriciyle dilediğin gibi değiştir.";
    draw_txt(ctx, sub_copy, sub, TypeRole::Caption, pal.text_secondary);

    for (filter, fr) in chip_items {
        let label = filter.label_tr();
        let active = ctx.state.theme_filter == filter;
        let target = StudioHitTarget::SetThemeFilter(filter);
        let st = ctx.interaction(target, active);
        draw_pill_chip(
            ctx.painter,
            fr,
            label,
            active,
            st,
            &pal,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(target, fr, A11yRole::TabItem, label, None, active);
    }

    draw_wallpaper_sync_bar(ctx, &wp, status_msg.as_deref());

    let win = WindowsSystemPalette::default();
    for (idx, pack) in packs.iter().enumerate() {
        let card = RectF::new(
            inner_x + (idx % cols) as f32 * (card_w + gap_x),
            grid_y + (idx / cols) as f32 * (card_h + gap_y),
            card_w,
            card_h,
        );
        draw_theme_preview_card(ctx, card, card_pad, art_h, idx as u16, pack, &win);
    }
    outer.bottom() + 16.0
}

fn draw_txt(ctx: &mut PageCtx<'_, '_>, text: &str, rect: RectF, role: TypeRole, color: Color) {
    ctx.painter.draw_text_role(
        text,
        rect,
        role,
        color,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
}

fn layout_filter_chips(x: f32, y: f32, w: f32) -> (Vec<(ThemeGalleryFilter, RectF)>, f32) {
    let mut items = Vec::with_capacity(DISPLAY_THEME_FILTERS.len());
    let (mut fx, mut fy, max_x) = (x, y, x + w);
    for &filter in &DISPLAY_THEME_FILTERS {
        let fw = (filter.label_tr().chars().count() as f32 * 6.8 + 24.0).clamp(60.0, 146.0);
        if fx + fw > max_x + 0.5 && fx > x {
            fx = x;
            fy += 32.0;
        }
        items.push((filter, RectF::new(fx, fy, fw, 26.0)));
        fx += fw + 7.0;
    }
    (items, fy + 26.0)
}

fn layout_wallpaper_bar(
    x: f32,
    y: f32,
    w: f32,
    show_restore: bool,
    status_msg: Option<&str>,
) -> WallpaperBarLayout {
    let (pad_x, pad_y, pill_h, gap_x, gap_y) = (9.0_f32, 6.0_f32, 27.0_f32, 7.0_f32, 6.0_f32);
    let inner_x = x + pad_x;
    let inner_w = (w - pad_x * 2.0).max(160.0);
    let max_x = inner_x + inner_w;
    let (mut cx, mut cy) = (inner_x, y + pad_y);

    let mut place = |item_w: f32| -> RectF {
        let cw = item_w.min(inner_w);
        if cx + cw > max_x + 0.5 && cx > inner_x {
            cx = inner_x;
            cy += pill_h + gap_y;
        }
        let r = RectF::new(cx, cy, cw, pill_h);
        cx += cw + gap_x;
        r
    };

    let apply_r = place(160.0);
    let restore_r = show_restore.then(|| place(124.0));
    let sync_r = place(152.0);
    let widget_sync_r = place(164.0);
    let status_r = status_msg.map(|msg| {
        let sw = (msg.chars().count() as f32 * 6.0 + 26.0)
            .clamp(112.0, 198.0)
            .min(inner_w);
        if cx + sw <= max_x + 0.5 {
            RectF::new((max_x - sw).max(cx), cy, sw, pill_h)
        } else {
            cx = inner_x;
            cy += pill_h + gap_y;
            RectF::new(cx, cy, sw, pill_h)
        }
    });
    WallpaperBarLayout {
        bar: RectF::new(x, y, w, (cy + pill_h + pad_y - y).max(39.0)),
        apply_r,
        restore_r,
        sync_r,
        widget_sync_r,
        status_r,
    }
}

fn draw_wallpaper_sync_bar(
    ctx: &mut PageCtx<'_, '_>,
    wl: &WallpaperBarLayout,
    status_msg: Option<&str>,
) {
    let pal = ctx.palette();
    let bw = if pal.is_high_contrast { 1.5 } else { 1.0 };
    ctx.painter
        .fill_rounded_rect(wl.bar, 10.0, pal.surface_card_inset);
    ctx.painter
        .stroke_rounded_rect(wl.bar, 10.0, pal.outline_variant, bw, false);

    draw_bar_action_button(
        ctx,
        wl.apply_r,
        StudioHitTarget::ApplyThemeWallpaper,
        IconKind::Desktop,
        "Duvar Kağıdı Uygula",
        true,
    );
    if let Some(rr) = wl.restore_r {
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
        wl.sync_r,
        PrefToggleId::AutoSyncThemeWallpaper,
        "Duvar Kağıdını Eşle",
    );
    draw_sync_toggle_chip(
        ctx,
        wl.widget_sync_r,
        PrefToggleId::SyncThemeToWidgets,
        "Widget'lara Tema Yedir",
    );

    if let (Some(msg), Some(sr)) = (status_msg, wl.status_r) {
        let rim = if pal.is_high_contrast {
            pal.outline_strong
        } else {
            pal.success.with_alpha(0.32)
        };
        ctx.painter
            .fill_rounded_rect(sr, sr.h * 0.5, pal.success_container);
        ctx.painter
            .stroke_rounded_rect(sr, sr.h * 0.5, rim, 1.0, false);
        ctx.painter.draw_icon(
            IconKind::Check,
            sr.x + 12.0,
            sr.center_y(),
            10.0,
            pal.on_success_container,
        );
        let tr = RectF::new(sr.x + 22.0, sr.y, (sr.w - 28.0).max(8.0), sr.h);
        draw_txt(ctx, msg, tr, TypeRole::MicroBadge, pal.on_success_container);
    }
}

fn paint_bar_chip_frame(
    ctx: &PageCtx<'_, '_>,
    rect: RectF,
    st: InteractionState,
    fill: Color,
    border: Color,
    bw: f32,
) {
    let pal = ctx.palette();
    ctx.painter
        .fill_rounded_rect(rect, StudioRadii::CONTROL, fill);
    if border.a > 0.002 || pal.is_high_contrast {
        let col = if pal.is_high_contrast {
            pal.outline_strong
        } else {
            border
        };
        let width = if pal.is_high_contrast { 1.5 } else { bw };
        ctx.painter
            .stroke_rounded_rect(rect, StudioRadii::CONTROL, col, width, false);
    }
    if st == InteractionState::FocusVisible {
        ctx.painter
            .draw_focus_ring(rect, StudioRadii::CONTROL, ctx.theme);
    }
}

fn draw_bar_action_button(
    ctx: &mut PageCtx<'_, '_>,
    rect: RectF,
    target: StudioHitTarget,
    icon: IconKind,
    label: &str,
    primary: bool,
) {
    let pal = ctx.palette();
    let st = ctx.interaction(target, false);
    let hover = st == InteractionState::Hover;
    let (fill, border, ink) = if primary {
        let f = if hover {
            pal.primary.lerp(pal.on_primary, 0.08)
        } else {
            pal.primary
        };
        (f, Color::TRANSPARENT, pal.on_primary)
    } else {
        let f = if hover {
            pal.surface_card.lerp(pal.text_primary, 0.05)
        } else {
            pal.surface_card
        };
        (f, pal.outline_variant, pal.text_primary)
    };
    paint_bar_chip_frame(ctx, rect, st, fill, border, 1.0);
    ctx.painter
        .draw_icon(icon, rect.x + 12.5, rect.center_y(), 11.5, ink);
    let tr = RectF::new(rect.x + 22.0, rect.y, (rect.w - 27.0).max(8.0), rect.h);
    draw_txt(ctx, label, tr, TypeRole::Control, ink);
    ctx.push_node(target, rect, A11yRole::Button, label, None, false);
}

fn draw_sync_toggle_chip(ctx: &mut PageCtx<'_, '_>, rect: RectF, pref: PrefToggleId, label: &str) {
    let pal = ctx.palette();
    let target = StudioHitTarget::TogglePref(pref);
    let on = ctx.state.pref_value(pref);
    let st = ctx.interaction(target, on);
    let (p, cx, cy) = (ctx.painter, rect.x + 12.5, rect.center_y());
    if on {
        let rim = pal.primary.with_alpha(0.85);
        paint_bar_chip_frame(ctx, rect, st, pal.primary_soft, rim, 1.2);
        p.fill_circle(cx, cy, 6.0, pal.primary);
        p.draw_icon(IconKind::Check, cx, cy, 8.5, pal.on_primary);
    } else {
        let rim = if st == InteractionState::Hover {
            pal.outline_strong
        } else {
            pal.outline_variant
        };
        paint_bar_chip_frame(ctx, rect, st, pal.surface_card, rim, 1.0);
        p.stroke_circle(cx, cy, 5.2, pal.outline_strong, 1.3, false);
    }
    let ink = if on || st == InteractionState::Hover {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    let tr = RectF::new(rect.x + 23.0, rect.y, (rect.w - 28.0).max(8.0), rect.h);
    draw_txt(ctx, label, tr, TypeRole::Control, ink);
    let val = if on { "Açık" } else { "Kapalı" }.into();
    ctx.push_node(target, rect, A11yRole::ToggleButton, label, Some(val), on);
}

fn draw_theme_preview_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    card_pad: f32,
    art_h: f32,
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
    let outer_bg = if selected {
        pal.surface_card
    } else if hovered {
        pal.surface_card_inset.lerp(pal.text_primary, 0.04)
    } else {
        pal.surface_card_inset
    };
    let (rim_col, rim_w) = if selected {
        (pal.primary, 2.0)
    } else if hovered {
        (pal.outline_strong, 1.2)
    } else {
        (
            pal.outline_variant,
            if pal.is_high_contrast { 1.5 } else { 1.0 },
        )
    };
    let p = ctx.painter;
    let rad = StudioRadii::NESTED_CARD;
    p.fill_rounded_rect(card, rad, outer_bg);
    p.stroke_rounded_rect(card, rad, rim_col, rim_w, false);
    if st == InteractionState::FocusVisible {
        p.draw_focus_ring(card.outset(2.0, 2.0), rad + 2.0, ctx.theme);
    }

    let cw = (card.w - card_pad * 2.0).max(40.0);
    let art_r = RectF::new(card.x + card_pad, card.y + card_pad, cw, art_h);
    let clipped = p.push_rounded_clip(art_r, StudioRadii::CONTROL);
    let is_light = snap.color_mode == ColorMode::Light;
    draw_aurora_scene(
        p,
        art_r,
        scene_for_theme(&pack.id),
        snap.accent_primary,
        is_light,
    );
    draw_aurora_mini_dock(p, art_r, &snap, ctx.dpi_scale, ctx.text_cache);

    if selected {
        let pill = RectF::new(art_r.right() - 56.0, art_r.y + 6.0, 50.0, 18.0);
        p.fill_rounded_rect(pill.outset(1.0, 1.0), 10.0, Color::BLACK.with_alpha(0.24));
        p.fill_rounded_rect(pill, 9.0, pal.primary);
        let ink = pick_readable_ink_color(pal.primary);
        p.draw_icon(IconKind::Check, pill.x + 10.0, pill.center_y(), 9.5, ink);
        let tr = RectF::new(pill.x + 18.0, pill.y, pill.w - 22.0, pill.h);
        draw_txt(ctx, "Aktif", tr, TypeRole::MicroBadge, ink);
    }
    if clipped {
        p.pop_rounded_clip();
    }
    p.stroke_rounded_rect(art_r, StudioRadii::CONTROL, pal.outline_variant, 1.0, false);

    let (title_y, tx) = (art_r.bottom() + 7.0, card.x + card_pad);
    let title_col = if selected {
        pal.primary
    } else {
        pal.text_primary
    };
    let title_r = RectF::new(tx, title_y, (cw - 24.0).max(48.0), 17.0);
    draw_txt(
        ctx,
        &pack.display_name,
        title_r,
        TypeRole::RowTitle,
        title_col,
    );
    for (dx, col) in [(17.0, snap.accent_primary), (6.0, snap.accent_secondary)] {
        let cx = card.right() - card_pad - dx + 4.0;
        p.fill_circle(cx, title_y + 8.5, 3.8, col);
        p.stroke_circle(cx, title_y + 8.5, 3.8, pal.outline_variant, 0.75, false);
    }
    let vibe_r = RectF::new(tx, title_y + 18.0, cw.max(48.0), 16.0);
    draw_txt(
        ctx,
        theme_vibe_tr(&pack.id),
        vibe_r,
        TypeRole::Caption,
        pal.text_secondary,
    );
    let badge = Some(wcag.compact_badge_text());
    ctx.push_node(
        target,
        card,
        A11yRole::ListItem,
        &pack.display_name,
        badge,
        selected,
    );
}
