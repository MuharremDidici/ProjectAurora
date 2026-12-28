//! Sub-tab 2 (**Cam ve Materyal**) and Sub-tab 4 (**İkon Görünümü**) of **Temalar ve Optik**.

use aurora_core::ColorMode;
use aurora_design::{
    pick_readable_ink_color, IconBakeContext, IconLook, InteractionState, MaterialKind,
    MaterialSpec, TypeRole,
};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::preview_icons::ensure_preview_icons;
use crate::pages::preview_stage::render_live_preview_stage;
use crate::pages::rows::PageCtx;
use crate::pages::turkish_copy::{
    icon_look_desc_tr, icon_look_name_tr, material_desc_tr, material_name_tr,
};

const STUDIO_MATERIALS: [MaterialKind; 5] = [
    MaterialKind::ClearCrystal,
    MaterialKind::LiquidGlass,
    MaterialKind::FrostedMica,
    MaterialKind::PorcelainMatte,
    MaterialKind::OledInk,
];

/// Sub-tab 2: **Cam ve Materyal**
pub(crate) fn render_glass_material_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_kicker(
        start_y,
        "Değişiklik ne yapar? · Canlı Dock ve Dynamic Island Önizlemesi",
    );
    y = render_live_preview_stage(ctx, y, 148.0);
    y = ctx.draw_kicker(y + 2.0, "Yüzey Materyali Seçin (5 Donanım Camı)");

    let x = ctx.content_x();
    let w = ctx.content_w();
    let cols = if w >= 920.0 {
        3
    } else if w >= 540.0 {
        2
    } else {
        1
    };
    let gap = 12.0_f32;
    let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 84.0_f32;
    let is_light = ctx.theme.color_mode == ColorMode::Light;

    for (idx, &kind) in STUDIO_MATERIALS.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let card = RectF::new(
            x + col as f32 * (card_w + gap),
            y + row as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        draw_material_card(ctx, card, kind, is_light);
    }

    let rows = STUDIO_MATERIALS.len().div_ceil(cols);
    y += rows as f32 * (card_h + gap) + 10.0;
    ctx.painter
        .draw_hairline_divider(x, y, x + w, y, ctx.theme, ctx.dpi_scale);
    y += 10.0;

    y = ctx.draw_kicker(y, "Cam Yoğunluğu Ayarları");
    let blur_pct = ((ctx.state.blur_sigma / 32.0) * 100.0).round() as u32;
    y = ctx.draw_slider_row(
        y,
        "blur-sigma",
        "Bulanıklık",
        "Duvar kağıdının cam arkasında ne kadar yumuşatılacağı (%0 net, %100 yoğun buzlu).",
        (ctx.state.blur_sigma / 32.0).clamp(0.0, 1.0),
        &format!("%{blur_pct}"),
        StudioHitTarget::BlurSlider,
        true,
    );
    let op_pct = (ctx.state.surface_opacity * 100.0).round() as u32;
    y = ctx.draw_slider_row(
        y,
        "surface-opacity",
        "Opaklık",
        "Dock ve ada yüzeyinin şeffaflık (%55) ile tam dolgunluk (%100) arasındaki dengesi.",
        ((ctx.state.surface_opacity - 0.55) / 0.45).clamp(0.0, 1.0),
        &format!("%{op_pct}"),
        StudioHitTarget::OpacitySlider,
        false,
    );
    y
}

fn draw_material_card(ctx: &mut PageCtx<'_, '_>, card: RectF, kind: MaterialKind, is_light: bool) {
    let selected = ctx.state.active_material == kind;
    let target = StudioHitTarget::SelectMaterial(kind);
    let st = ctx.interaction(target, selected);
    let bg = if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 11.0, bg);

    let swatch = RectF::new(card.x + 12.0, card.y + 14.0, 40.0, 56.0);
    let sample_mat = MaterialSpec::resolve(
        kind,
        ctx.theme.color_mode,
        ctx.theme.surface1,
        ctx.theme.border_strong,
        ctx.theme.is_high_contrast,
        true,
    );
    let clipped = ctx.painter.push_rounded_clip(swatch, 8.0);
    ctx.painter.fill_linear_gradient_rounded(
        swatch,
        0.0,
        ctx.theme.accent_primary.with_alpha(0.42),
        ctx.theme.accent_secondary.with_alpha(0.32),
        true,
    );
    ctx.painter
        .draw_crystal_surface(swatch.inset(3.0, 6.0), 6.0, ctx.theme, &sample_mat, true);
    if clipped {
        ctx.painter.pop_rounded_clip();
    }

    let text_x = swatch.right() + 12.0;
    let text_w = (card.right() - text_x - 36.0).max(100.0);
    ctx.painter.draw_text_role(
        material_name_tr(kind),
        RectF::new(text_x, card.y + 13.0, text_w, 20.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        material_desc_tr(kind),
        RectF::new(text_x, card.y + 34.0, card.right() - text_x - 12.0, 38.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        false,
        true,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    if selected {
        let chk = RectF::new(card.right() - 28.0, card.y + 12.0, 18.0, 18.0);
        ctx.painter.fill_circle(
            chk.center_x(),
            chk.center_y(),
            9.0,
            ctx.theme.accent_primary,
        );
        ctx.painter.draw_icon(
            IconKind::Check,
            chk.center_x(),
            chk.center_y(),
            10.5,
            pick_readable_ink_color(ctx.theme.accent_primary),
        );
    }

    let (b_col, b_w) = if selected {
        (ctx.theme.accent_primary, 2.0)
    } else if st == InteractionState::Hover {
        (ctx.theme.border_strong, 1.2)
    } else {
        (ctx.theme.border_subtle, 1.0)
    };
    ctx.painter
        .stroke_rounded_rect(card, 11.0, b_col, b_w, false);
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(card, 11.0, ctx.theme);
    }
    ctx.push_node(
        target,
        card,
        A11yRole::ListItem,
        material_name_tr(kind),
        Some(material_desc_tr(kind).to_string()),
        selected,
    );
}

/// Sub-tab 4: **İkon Görünümü** (6 spacious visual cards with real GPU-baked icon previews)
pub(crate) fn render_icon_appearance_tab(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = render_live_preview_stage(ctx, start_y, 134.0);
    y = ctx.draw_kicker(y + 2.0, "Dock Uygulama Simgeleri Nasıl Görünsün?");

    let x = ctx.content_x();
    let w = ctx.content_w();
    let cols = ctx.layout.gallery_columns.clamp(1, 3);
    let gap = 14.0_f32;
    let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 122.0_f32;
    let is_light = ctx.theme.color_mode == ColorMode::Light;
    let bake_ctx = IconBakeContext::from_theme(ctx.theme);

    for (idx, &look) in IconLook::ALL.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let card = RectF::new(
            x + col as f32 * (card_w + gap),
            y + row as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        draw_icon_look_card(ctx, card, look, is_light, &bake_ctx);
    }

    let rows = IconLook::ALL.len().div_ceil(cols);
    y + rows as f32 * (card_h + gap)
}

fn draw_icon_look_card(
    ctx: &mut PageCtx<'_, '_>,
    card: RectF,
    look: IconLook,
    is_light: bool,
    bake_ctx: &IconBakeContext,
) {
    let selected = ctx.state.icon_look == look;
    let target = StudioHitTarget::SelectIconLook(look);
    let st = ctx.interaction(target, selected);
    let bg = if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 12.0, bg);

    let tray = RectF::new(card.x + 10.0, card.y + 10.0, card.w - 20.0, 52.0);
    ctx.painter.fill_rounded_rect(
        tray,
        8.0,
        if is_light {
            ctx.theme.surface2
        } else {
            ctx.theme.surface_recessed
        },
    );
    let keys = ensure_preview_icons(ctx.atlas, look, bake_ctx);
    let icon_sz = 34.0_f32;
    let icon_gap = 12.0_f32;
    let total_w = 3.0 * icon_sz + 2.0 * icon_gap;
    let mut ix = tray.center_x() - total_w * 0.5;
    for key in keys.iter().skip(1).take(3) {
        let ir = RectF::new(ix, tray.center_y() - icon_sz * 0.5, icon_sz, icon_sz);
        let _ = ctx
            .painter
            .draw_atlas_icon(ctx.atlas, ctx.dev_gen, key, ir, 0.0);
        ix += icon_sz + icon_gap;
    }

    if selected {
        let chk = RectF::new(tray.right() - 22.0, tray.y + 5.0, 17.0, 17.0);
        ctx.painter.fill_circle(
            chk.center_x(),
            chk.center_y(),
            8.5,
            ctx.theme.accent_primary,
        );
        ctx.painter.draw_icon(
            IconKind::Check,
            chk.center_x(),
            chk.center_y(),
            10.0,
            pick_readable_ink_color(ctx.theme.accent_primary),
        );
    }

    ctx.painter.draw_text_role(
        icon_look_name_tr(look),
        RectF::new(card.x + 12.0, tray.bottom() + 8.0, card.w - 24.0, 19.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        icon_look_desc_tr(look),
        RectF::new(card.x + 12.0, tray.bottom() + 27.0, card.w - 24.0, 30.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        false,
        true,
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
        icon_look_name_tr(look),
        Some(icon_look_desc_tr(look).to_string()),
        selected,
    );
}
