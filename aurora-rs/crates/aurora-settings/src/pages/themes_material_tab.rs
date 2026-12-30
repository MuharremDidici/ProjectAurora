//! **Cam, Kontrast & İkon Görünümü** unified elevated Material 3 card inside **Tasarım Stüdyosu**.
//!
//! Combines all four optical sub-sections inside one clean elevated card separated by hairline
//! `pal.outline_variant` dividers (zero nested card-border clutter):
//! - Cam Materyali (5 `rounded-8` selectable tiles + live description below)
//! - Kontrast Güçlendirme (`themes_contrast_section.rs`)
//! - Yüzey Opaklığı & Cam Bulanıklığı (`themes_contrast_section.rs`)
//! - İkon Görünümü (6 `rounded-8` selectable tiles with live GPU-baked mini icons).

use aurora_core::Color;
use aurora_design::{IconBakeContext, IconLook, InteractionState, MaterialKind, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::preview_icons::ensure_preview_icons;
use crate::pages::rows::PageCtx;
use crate::pages::themes_contrast_section::{
    contrast_boost_height, draw_contrast_boost_section_in, opacity_and_blur_height,
    render_opacity_and_blur_in,
};
use crate::pages::turkish_copy::{
    icon_look_desc_tr, icon_look_name_tr, material_desc_tr, material_name_tr,
};
use crate::studio_palette::{draw_elevated_card, StudioRadii};

const STUDIO_MATERIALS: [MaterialKind; 5] = [
    MaterialKind::ClearCrystal,
    MaterialKind::LiquidGlass,
    MaterialKind::FrostedMica,
    MaterialKind::PorcelainMatte,
    MaterialKind::OledInk,
];

/// Renders the unified **Cam, Kontrast & İkon Görünümü** card and returns `(end_y, icons_y)`.
pub(crate) fn render_optics_and_icons_section_in(
    ctx: &mut PageCtx<'_, '_>,
    x: f32,
    start_y: f32,
    w: f32,
) -> (f32, f32) {
    let pal = ctx.palette();
    let pad = 14.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);
    let sec_gap = 10.0_f32;

    let mat_h = tile_grid_height(STUDIO_MATERIALS.len(), mat_cols(inner_w), 28.0, 6.0) + 42.0;
    let con_h = contrast_boost_height(inner_w);
    let op_h = opacity_and_blur_height(inner_w);
    let ico_h = tile_grid_height(IconLook::ALL.len(), icon_cols(inner_w), 30.0, 6.0) + 40.0;
    let header_h = 42.0_f32;
    let total_h = pad + header_h + mat_h + sec_gap * 3.0 + 3.0 + con_h + op_h + ico_h + pad;

    let card = RectF::new(x, start_y, w, total_h);
    draw_elevated_card(ctx.painter, card, StudioRadii::CARD_OUTER, &pal, false);

    ctx.painter.draw_text_role(
        "Cam, Kontrast & İkon Görünümü",
        RectF::new(inner_x, start_y + 12.0, inner_w, 20.0),
        TypeRole::SectionTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Cam materyali, okunabilirlik, şeffaflık, bulanıklık ve ikon stilini tek bakışta ayarla.",
        RectF::new(inner_x, start_y + 31.0, inner_w, 16.0),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let mut y = start_y + pad + header_h;
    y = render_material_tiles(ctx, inner_x, y, inner_w, mat_h);
    y = draw_section_divider(ctx, inner_x, y + sec_gap * 0.5, inner_w) + sec_gap * 0.5;

    y = draw_contrast_boost_section_in(ctx, inner_x, y, inner_w);
    y = draw_section_divider(ctx, inner_x, y + sec_gap * 0.5, inner_w) + sec_gap * 0.5;

    y = render_opacity_and_blur_in(ctx, inner_x, y, inner_w);
    y = draw_section_divider(ctx, inner_x, y + sec_gap * 0.5, inner_w) + sec_gap * 0.5;

    let icons_y = y;
    let _ = render_icon_look_tiles(ctx, inner_x, y, inner_w, ico_h);

    (card.bottom() + 16.0, icons_y)
}

fn mat_cols(inner_w: f32) -> usize {
    if inner_w >= 620.0 {
        5
    } else if inner_w >= 340.0 {
        3
    } else {
        2
    }
}

fn icon_cols(inner_w: f32) -> usize {
    if inner_w >= 680.0 {
        6
    } else if inner_w >= 360.0 {
        3
    } else {
        2
    }
}

fn tile_grid_height(count: usize, cols: usize, tile_h: f32, gap: f32) -> f32 {
    let rows = count.div_ceil(cols.max(1));
    if rows == 0 {
        0.0
    } else {
        rows as f32 * tile_h + (rows - 1) as f32 * gap
    }
}

fn draw_section_divider(ctx: &PageCtx<'_, '_>, x: f32, y: f32, w: f32) -> f32 {
    let pal = ctx.palette();
    ctx.painter
        .draw_line(x, y, x + w, y, pal.outline_variant, 1.0, false);
    y + 1.0
}

fn render_material_tiles(ctx: &mut PageCtx<'_, '_>, x: f32, y: f32, w: f32, section_h: f32) -> f32 {
    let pal = ctx.palette();
    if ctx.state.highlighted_setting_id.as_deref() == Some("material-selector") {
        let hl = RectF::new(x - 6.0, y - 4.0, w + 12.0, section_h + 6.0);
        ctx.painter
            .fill_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary, 1.2, false);
    }

    ctx.painter.draw_text_role(
        "Cam Materyali",
        RectF::new(x, y, w, 18.0),
        TypeRole::RowTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let cols = mat_cols(w);
    let gap = 6.0_f32;
    let tile_h = 28.0_f32;
    let tile_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let grid_y = y + 21.0;

    for (i, &kind) in STUDIO_MATERIALS.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let pr = RectF::new(
            x + col as f32 * (tile_w + gap),
            grid_y + row as f32 * (tile_h + gap),
            tile_w,
            tile_h,
        );
        let selected = ctx.state.active_material == kind;
        let target = StudioHitTarget::SelectMaterial(kind);
        let st = ctx.interaction(target, selected);
        draw_selectable_tile(ctx, pr, selected, st);

        let dot_col = material_dot_color(
            kind,
            pal.primary,
            pal.on_primary,
            selected && pal.is_high_contrast,
        );
        ctx.painter
            .fill_circle(pr.x + 11.0, pr.center_y(), 3.2, dot_col);
        ctx.painter.draw_text_role(
            material_name_tr(kind),
            RectF::new(pr.x + 19.0, pr.y, (pr.w - 24.0).max(8.0), pr.h),
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::ChipSecondary
            },
            if selected {
                pal.chip_selected_ink
            } else {
                pal.text_primary
            },
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(
            target,
            pr,
            A11yRole::TabItem,
            material_name_tr(kind),
            Some(material_desc_tr(kind).to_string()),
            selected,
        );
    }

    let grid_bottom = grid_y + tile_grid_height(STUDIO_MATERIALS.len(), cols, tile_h, gap);
    ctx.painter.draw_text_role(
        material_desc_tr(ctx.state.active_material),
        RectF::new(x, grid_bottom + 6.0, w, 17.0),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    y + section_h
}

fn render_icon_look_tiles(
    ctx: &mut PageCtx<'_, '_>,
    x: f32,
    y: f32,
    w: f32,
    section_h: f32,
) -> f32 {
    let pal = ctx.palette();
    if ctx.state.highlighted_setting_id.as_deref() == Some("icon-look") {
        let hl = RectF::new(x - 6.0, y - 4.0, w + 12.0, section_h + 6.0);
        ctx.painter
            .fill_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary_soft);
        ctx.painter
            .stroke_rounded_rect(hl, StudioRadii::CONTROL + 2.0, pal.primary, 1.2, false);
    }

    ctx.painter.draw_text_role(
        "İkon Görünümü",
        RectF::new(x, y, w, 18.0),
        TypeRole::RowTitle,
        pal.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let cols = icon_cols(w);
    let gap = 6.0_f32;
    let tile_h = 30.0_f32;
    let tile_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let grid_y = y + 21.0;
    let bake_ctx = IconBakeContext::from_theme(ctx.theme);

    for (i, &look) in IconLook::ALL.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let pr = RectF::new(
            x + col as f32 * (tile_w + gap),
            grid_y + row as f32 * (tile_h + gap),
            tile_w,
            tile_h,
        );
        let selected = ctx.state.icon_look == look;
        let target = StudioHitTarget::SelectIconLook(look);
        let st = ctx.interaction(target, selected);
        draw_selectable_tile(ctx, pr, selected, st);

        let keys = ensure_preview_icons(ctx.atlas, look, &bake_ctx);
        if let Some(key) = keys.get(1) {
            let ir = RectF::new(pr.x + 7.0, pr.center_y() - 8.5, 17.0, 17.0);
            let _ = ctx
                .painter
                .draw_atlas_icon(ctx.atlas, ctx.dev_gen, key, ir, 0.0);
        }
        ctx.painter.draw_text_role(
            icon_look_name_tr(look),
            RectF::new(pr.x + 28.0, pr.y, (pr.w - 32.0).max(8.0), pr.h),
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::ChipSecondary
            },
            if selected {
                pal.chip_selected_ink
            } else {
                pal.text_primary
            },
            TextAlign::Left,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
        ctx.push_node(
            target,
            pr,
            A11yRole::TabItem,
            icon_look_name_tr(look),
            Some(icon_look_desc_tr(look).to_string()),
            selected,
        );
    }

    let grid_bottom = grid_y + tile_grid_height(IconLook::ALL.len(), cols, tile_h, gap);
    ctx.painter.draw_text_role(
        icon_look_desc_tr(ctx.state.icon_look),
        RectF::new(x, grid_bottom + 6.0, w, 15.0),
        TypeRole::Caption,
        pal.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    y + section_h
}

fn draw_selectable_tile(
    ctx: &PageCtx<'_, '_>,
    rect: RectF,
    selected: bool,
    state: InteractionState,
) {
    let pal = ctx.palette();
    let rad = StudioRadii::CONTROL + 1.0;
    if selected {
        ctx.painter
            .fill_rounded_rect(rect, rad, pal.chip_selected_fill);
        ctx.painter.stroke_rounded_rect(
            rect,
            rad,
            pal.chip_selected_border,
            if pal.is_high_contrast { 1.5 } else { 1.0 },
            false,
        );
    } else {
        let fill = if state == InteractionState::Hover {
            pal.surface_card_inset.lerp(pal.text_primary, 0.05)
        } else {
            pal.surface_card_inset
                .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.65 })
        };
        ctx.painter.fill_rounded_rect(rect, rad, fill);
        ctx.painter.stroke_rounded_rect(
            rect,
            rad,
            if state == InteractionState::Hover {
                pal.outline_strong
            } else {
                pal.outline_variant
            },
            if pal.is_high_contrast { 1.5 } else { 0.85 },
            false,
        );
    }
    if state == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(rect, rad, ctx.theme);
    }
}

fn material_dot_color(
    kind: MaterialKind,
    accent: Color,
    accent_ink: Color,
    selected: bool,
) -> Color {
    if selected {
        return accent_ink.with_alpha(0.92);
    }
    match kind {
        MaterialKind::ClearCrystal => accent,
        MaterialKind::LiquidGlass => Color::from_hex("#38BDF8"),
        MaterialKind::FrostedMica => Color::from_hex("#94A3B8"),
        MaterialKind::PorcelainMatte => Color::from_hex("#F1F5F9"),
        MaterialKind::OledInk => Color::from_hex("#0F172A"),
        MaterialKind::ForcedHighContrast => Color::from_hex("#FACC15"),
    }
}
