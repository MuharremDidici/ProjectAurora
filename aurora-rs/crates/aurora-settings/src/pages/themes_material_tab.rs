//! **Bölüm 4 — Cam, Kontrast, Opaklık, Bulanıklık & İkon Görünümü** inside the unified
//! **Tasarım Stüdyosu** workbench ("Tek Bakışta İnce Ayar").
//!
//! Renders:
//! - **Cam Materyali**: 5 sleek compact pills (`Saydam Kristal · Sıvı Cam · Buzlu Mica · Porselen Mat · OLED Mürekkep`)
//! - **Kontrast, Opaklık ve Bulanıklık**: `Kontrast Güçlendirme` (`Standart · Yüksek · Maksimum` + slider + live WCAG badge),
//!   `Yüzey Opaklığı (%50–%100)` slider, and `Cam Bulanıklığı (0–32 DIP)` slider
//! - **İkon Görünümü**: 6 sleek compact pills (`Orijinal · Sıvı Cam · Buzlu · Monokrom · Yuvarlatılmış · Minimal Çizgi`)
//!   with crisp live GPU-baked mini icon previews.

use aurora_core::{Color, ColorMode};
use aurora_design::{IconBakeContext, IconLook, InteractionState, MaterialKind, TypeRole};
use aurora_render::{A11yRole, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::preview_icons::ensure_preview_icons;
use crate::pages::rows::PageCtx;
use crate::pages::themes_contrast_section::{
    draw_contrast_boost_section, render_opacity_and_blur_card,
};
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

/// Renders **Bölüm 4 — Cam, Kontrast, Opaklık, Bulanıklık & İkon Görünümü** and returns `(end_y, icons_y)`.
pub(crate) fn render_optics_and_icons_section(
    ctx: &mut PageCtx<'_, '_>,
    start_y: f32,
) -> (f32, f32) {
    let x = ctx.content_x();
    let w = ctx.content_w();
    let is_light = ctx.theme.color_mode == ColorMode::Light;

    ctx.painter.draw_text_role(
        "Cam, Kontrast & İkon Görünümü",
        RectF::new(x, start_y, w, 20.0),
        TypeRole::SectionTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    ctx.painter.draw_text_role(
        "Cam materyali, okunabilirlik, şeffaflık, bulanıklık ve ikon stilini tek bakışta ince ayarla.",
        RectF::new(x, start_y + 21.0, w, 16.0),
        TypeRole::Caption,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );

    let mut y = start_y + 36.0;
    y = render_material_pills_card(ctx, y, is_light);
    y = draw_contrast_boost_section(ctx, y, is_light);
    y = render_opacity_and_blur_card(ctx, y, is_light);
    let icons_y = y;
    y = render_icon_look_pills_card(ctx, y, is_light);
    (y, icons_y)
}

fn render_material_pills_card(ctx: &mut PageCtx<'_, '_>, y: f32, is_light: bool) -> f32 {
    let (x, w) = (ctx.content_x(), ctx.content_w());
    let pad = 10.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);
    let pill_h = 27.0_f32;
    let gap = 7.0_f32;

    // Pre-compute wrapping pill rectangles (single crisp row at >= 660 DIP!)
    let mut rects: Vec<(MaterialKind, RectF)> = Vec::with_capacity(STUDIO_MATERIALS.len());
    let single_row = inner_w >= 620.0;
    let pills_y = y + 29.0;
    let mut cur_y = pills_y;
    if single_row {
        let pw = (inner_w - gap * 4.0) / 5.0;
        for (i, &kind) in STUDIO_MATERIALS.iter().enumerate() {
            rects.push((
                kind,
                RectF::new(inner_x + i as f32 * (pw + gap), pills_y, pw, pill_h),
            ));
        }
    } else {
        let mut cur_x = inner_x;
        let max_x = inner_x + inner_w;
        for &kind in &STUDIO_MATERIALS {
            let label = material_name_tr(kind);
            let pw = (label.chars().count() as f32 * 6.8 + 30.0).clamp(92.0, 148.0);
            if cur_x + pw > max_x + 0.5 && cur_x > inner_x {
                cur_x = inner_x;
                cur_y += pill_h + gap;
            }
            rects.push((kind, RectF::new(cur_x, cur_y, pw, pill_h)));
            cur_x += pw + gap;
        }
    }

    let card_h = (cur_y + pill_h + pad) - y;
    let card = RectF::new(x, y, w, card_h);
    let hl = ctx.state.highlighted_setting_id.as_deref() == Some("material-selector");
    let bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 11.0, bg);
    ctx.painter.stroke_rounded_rect(
        card,
        11.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_subtle
        },
        if hl { 1.4 } else { 1.0 },
        false,
    );

    ctx.painter.draw_text_role(
        "Cam Materyali",
        RectF::new(inner_x, y + 9.0, 120.0, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if inner_w >= 440.0 {
        ctx.painter.draw_text_role(
            material_desc_tr(ctx.state.active_material),
            RectF::new(inner_x + 118.0, y + 10.0, inner_w - 118.0, 16.0),
            TypeRole::Caption,
            ctx.theme.text_secondary,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    for (kind, pr) in rects {
        let selected = ctx.state.active_material == kind;
        let target = StudioHitTarget::SelectMaterial(kind);
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter
                .fill_rounded_rect(pr, 7.5, ctx.theme.accent_primary);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(pr, 7.5, st, false, ctx.theme);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(pr, 7.5, ctx.theme);
        }
        let dot_col = material_dot_color(
            kind,
            ctx.theme.accent_primary,
            ctx.theme.accent_ink,
            selected,
        );
        ctx.painter
            .fill_circle(pr.x + 11.0, pr.center_y(), 3.2, dot_col);
        ctx.painter.draw_text_role(
            material_name_tr(kind),
            RectF::new(pr.x + 18.0, pr.y, pr.w - 22.0, pr.h),
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::ChipSecondary
            },
            if selected {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_primary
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

    card.bottom() + 6.0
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

fn render_icon_look_pills_card(ctx: &mut PageCtx<'_, '_>, y: f32, is_light: bool) -> f32 {
    let (x, w) = (ctx.content_x(), ctx.content_w());
    let pad = 10.0_f32;
    let inner_x = x + pad;
    let inner_w = (w - pad * 2.0).max(200.0);
    let pill_h = 28.0_f32;
    let gap = 7.0_f32;
    let pills_y = y + 29.0;

    let mut rects: Vec<(IconLook, RectF)> = Vec::with_capacity(IconLook::ALL.len());
    let mut cur_x = inner_x;
    let mut cur_y = pills_y;
    let max_x = inner_x + inner_w;
    if inner_w >= 650.0 {
        let pw = (inner_w - gap * 5.0) / 6.0;
        for (i, &look) in IconLook::ALL.iter().enumerate() {
            rects.push((
                look,
                RectF::new(inner_x + i as f32 * (pw + gap), pills_y, pw, pill_h),
            ));
        }
    } else {
        for &look in &IconLook::ALL {
            let label = icon_look_name_tr(look);
            let pw = (label.chars().count() as f32 * 6.5 + 34.0).clamp(84.0, 134.0);
            if cur_x + pw > max_x + 0.5 && cur_x > inner_x {
                cur_x = inner_x;
                cur_y += pill_h + gap;
            }
            rects.push((look, RectF::new(cur_x, cur_y, pw, pill_h)));
            cur_x += pw + gap;
        }
    }

    let card_h = (cur_y + pill_h + pad) - y;
    let card = RectF::new(x, y, w, card_h);
    let hl = ctx.state.highlighted_setting_id.as_deref() == Some("icon-look");
    let bg = if hl {
        ctx.theme.accent_soft
    } else if is_light {
        ctx.theme.surface_elevated
    } else {
        ctx.theme.surface2.with_alpha(0.76)
    };
    ctx.painter.fill_rounded_rect(card, 11.0, bg);
    ctx.painter.stroke_rounded_rect(
        card,
        11.0,
        if hl {
            ctx.theme.accent_primary
        } else {
            ctx.theme.border_subtle
        },
        if hl { 1.4 } else { 1.0 },
        false,
    );

    ctx.painter.draw_text_role(
        "İkon Görünümü",
        RectF::new(inner_x, y + 9.0, 126.0, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
    if inner_w >= 440.0 {
        ctx.painter.draw_text_role(
            icon_look_desc_tr(ctx.state.icon_look),
            RectF::new(inner_x + 124.0, y + 10.0, inner_w - 124.0, 16.0),
            TypeRole::Caption,
            ctx.theme.text_secondary,
            TextAlign::Right,
            true,
            false,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    let bake_ctx = IconBakeContext::from_theme(ctx.theme);
    for (look, pr) in rects {
        let selected = ctx.state.icon_look == look;
        let target = StudioHitTarget::SelectIconLook(look);
        let st = ctx.interaction(target, selected);
        if selected {
            ctx.painter
                .fill_rounded_rect(pr, 7.5, ctx.theme.accent_primary);
        } else {
            let _ = ctx
                .painter
                .draw_interaction_frame(pr, 7.5, st, false, ctx.theme);
        }
        if st == InteractionState::FocusVisible {
            ctx.painter.draw_focus_ring(pr, 7.5, ctx.theme);
        }

        let keys = ensure_preview_icons(ctx.atlas, look, &bake_ctx);
        if let Some(key) = keys.get(1) {
            let ir = RectF::new(pr.x + 6.0, pr.center_y() - 8.5, 17.0, 17.0);
            let _ = ctx
                .painter
                .draw_atlas_icon(ctx.atlas, ctx.dev_gen, key, ir, 0.0);
        }
        ctx.painter.draw_text_role(
            icon_look_name_tr(look),
            RectF::new(pr.x + 26.0, pr.y, pr.w - 30.0, pr.h),
            if selected {
                TypeRole::RowTitle
            } else {
                TypeRole::ChipSecondary
            },
            if selected {
                ctx.theme.accent_ink
            } else {
                ctx.theme.text_primary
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

    card.bottom() + 6.0
}
