//! **"Sabitlenmiş Klasörler"** elevated card and shared card-shell helper used by
//! `Dock ve Kabuk -> Yerleşim ve Davranış` and `Fare ve Hareketler`.

use std::path::Path;

use aurora_design::{crisp_hairline_dip, InteractionState, TypeRole};
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::layout::StudioLayout;
use crate::pages::rows::PageCtx;
use crate::studio_palette::{draw_icon_medallion, MedallionHue, StudioPalette, StudioRadii};

pub(crate) const CARD_INSET: f32 = 16.0;
pub(crate) const CARD_TOP: f32 = 14.0;
pub(crate) const CARD_GAP: f32 = 16.0;
const FOLDERS_BOT: f32 = 14.0;
const ACTION_DESC: &str =
    "Sık kullandığınız klasörleri Dock'a sabitleyin; tek tıkla içeriklerine erişin.";
const FOLDER_ROW_H: f32 = 50.0;
const FOLDER_ROW_GAP: f32 = 6.0;

pub(crate) fn draw_single_text(
    ctx: &mut PageCtx<'_, '_>,
    text: &str,
    rect: RectF,
    role: TypeRole,
    color: aurora_core::Color,
    align: TextAlign,
) {
    ctx.painter.draw_text_role(
        text,
        rect,
        role,
        color,
        align,
        true,
        false,
        ctx.dpi_scale,
        ctx.text_cache,
    );
}

/// Draws an elevated `CARD_OUTER` card shell with title header and hairline divider.
pub(crate) fn draw_card_shell(
    ctx: &mut PageCtx<'_, '_>,
    y: f32,
    title: &str,
    body_h: f32,
    bot_pad: f32,
) -> (RectF, f32) {
    let pal = ctx.palette();
    let inner_w = (ctx.content_w() - CARD_INSET * 2.0).max(160.0);
    let hdr_h = PageCtx::card_header_height(inner_w, "");
    let card = RectF::new(
        ctx.content_x(),
        y,
        ctx.content_w(),
        CARD_TOP + hdr_h + 2.0 + body_h + bot_pad,
    );
    ctx.draw_grouped_card_bg(card);
    let div_y = ctx.draw_card_header(card.x + CARD_INSET, card.y + CARD_TOP, inner_w, title, "");
    ctx.painter.draw_line(
        card.x + CARD_INSET,
        div_y,
        card.right() - CARD_INSET,
        div_y,
        pal.outline_variant,
        crisp_hairline_dip(ctx.dpi_scale),
        false,
    );
    (card, div_y + 2.0)
}

struct OutlinedBtn<'a> {
    rect: RectF,
    label: &'a str,
    target: StudioHitTarget,
    a11y_name: &'a str,
    a11y_value: Option<String>,
    accent_ink: bool,
}

fn draw_outlined_button(ctx: &mut PageCtx<'_, '_>, btn: OutlinedBtn<'_>, pal: &StudioPalette) {
    let rad = btn.rect.h * 0.5;
    let st = ctx.interaction(btn.target, false);
    let fill = match st {
        InteractionState::Hover => pal.surface_card_inset.lerp(pal.text_primary, 0.05),
        InteractionState::Pressed => pal.surface_track,
        _ => pal
            .surface_card_inset
            .with_alpha(if pal.is_high_contrast { 1.0 } else { 0.58 }),
    };
    let border = if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
        pal.outline_strong
    } else if btn.accent_ink && !pal.is_high_contrast {
        pal.primary.with_alpha(0.34)
    } else {
        pal.outline_variant
    };
    ctx.painter.fill_rounded_rect(btn.rect, rad, fill);
    ctx.painter.stroke_rounded_rect(
        btn.rect,
        rad,
        border,
        if pal.is_high_contrast { 1.5 } else { 0.9 },
        false,
    );
    if st == InteractionState::FocusVisible {
        ctx.painter.draw_focus_ring(btn.rect, rad, ctx.theme);
    }
    let ink = if btn.accent_ink && !pal.is_high_contrast {
        pal.primary
    } else {
        pal.text_primary
    };
    draw_single_text(
        ctx,
        btn.label,
        btn.rect,
        TypeRole::Control,
        ink,
        TextAlign::Center,
    );
    ctx.push_node(
        btn.target,
        btn.rect,
        A11yRole::Button,
        btn.a11y_name,
        btn.a11y_value,
        false,
    );
}

/// Renders the elevated **`Sabitlenmiş Klasörler`** card with an outlined **`+ Klasör Ekle...`**
/// button and crisp inset folder rows (`StudioCommand::AddDockFolder` / `RemoveDockFolder`).
pub(crate) fn draw_dock_pinned_folders_section(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let pal = ctx.palette();
    let folders: Vec<String> = ctx.state.dock_folders.iter().take(64).cloned().collect();
    let action_h = ctx.setting_row_height(ACTION_DESC, 50.0, CARD_INSET);
    let list_h = if folders.is_empty() {
        8.0 + 38.0
    } else {
        8.0 + folders.len() as f32 * FOLDER_ROW_H
            + folders.len().saturating_sub(1) as f32 * FOLDER_ROW_GAP
    };
    let (card, body_y) = draw_card_shell(
        ctx,
        start_y,
        "Sabitlenmiş Klasörler",
        action_h + list_h,
        FOLDERS_BOT,
    );

    ctx.with_inset(CARD_INSET, |c| {
        let row = c.row_bounds(body_y, action_h);
        c.draw_row_highlight(row, "dock-pinned-folders", &pal);
        let (text_col, ctrl_col) = StudioLayout::split_setting_row(row);
        draw_single_text(
            c,
            "Klasör Yığını Ekle",
            RectF::new(text_col.x, text_col.y + 6.0, text_col.w, 18.0),
            TypeRole::RowTitle,
            pal.text_primary,
            TextAlign::Left,
        );
        c.painter.draw_text_role(
            ACTION_DESC,
            RectF::new(
                text_col.x,
                text_col.y + 25.0,
                text_col.w,
                (text_col.h - 28.0).max(20.0),
            ),
            TypeRole::Caption,
            pal.text_secondary,
            TextAlign::Left,
            false,
            true,
            c.dpi_scale,
            c.text_cache,
        );
        draw_outlined_button(
            c,
            OutlinedBtn {
                rect: RectF::new(
                    ctrl_col.right() - 146.0,
                    ctrl_col.center_y() - 14.0,
                    146.0,
                    28.0,
                ),
                label: "+ Klasör Ekle...",
                target: StudioHitTarget::AddDockFolder,
                a11y_name: "+ Klasör Ekle...",
                a11y_value: None,
                accent_ink: true,
            },
            &pal,
        );

        let mut y = row.bottom() + 8.0;
        let (rx, rw) = (c.row_x(), c.row_w());
        if folders.is_empty() {
            let empty_box = RectF::new(rx, y, rw, 38.0);
            c.painter
                .fill_rounded_rect(empty_box, StudioRadii::CONTROL, pal.surface_card_inset);
            c.painter.stroke_rounded_rect(
                empty_box,
                StudioRadii::CONTROL,
                pal.outline_variant,
                if pal.is_high_contrast { 1.25 } else { 1.0 },
                false,
            );
            draw_single_text(
                c,
                "Henüz Dock'a sabitli klasör yok. '+ Klasör Ekle...' ile ekleyebilirsiniz.",
                empty_box.inset(12.0, 0.0),
                TypeRole::Caption,
                pal.text_secondary,
                TextAlign::Left,
            );
            return empty_box.bottom();
        }

        let last_idx = folders.len().saturating_sub(1);
        for (idx, folder_path) in folders.iter().enumerate() {
            let tile = RectF::new(rx, y, rw, FOLDER_ROW_H);
            c.painter
                .fill_rounded_rect(tile, StudioRadii::CONTROL, pal.surface_card_inset);
            c.painter.stroke_rounded_rect(
                tile,
                StudioRadii::CONTROL,
                pal.outline_variant,
                if pal.is_high_contrast { 1.25 } else { 1.0 },
                false,
            );
            let text_x = tile.x + 50.0;
            let btn_rect = RectF::new(tile.right() - 94.0, tile.center_y() - 13.0, 82.0, 26.0);
            let text_w = (btn_rect.x - text_x - 12.0).max(80.0);
            let display_name = Path::new(folder_path)
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(folder_path.as_str());

            draw_icon_medallion(
                c.painter,
                tile.x + 26.0,
                tile.center_y(),
                28.0,
                IconKind::Folder,
                MedallionHue::Amber,
                true,
                &pal,
            );
            draw_single_text(
                c,
                display_name,
                RectF::new(text_x, tile.y + 7.0, text_w, 17.0),
                TypeRole::RowTitle,
                pal.text_primary,
                TextAlign::Left,
            );
            draw_single_text(
                c,
                folder_path,
                RectF::new(text_x, tile.y + 26.0, text_w, 16.0),
                TypeRole::Caption,
                pal.text_secondary,
                TextAlign::Left,
            );
            let a11y_name = format!("Kaldır: {display_name}");
            draw_outlined_button(
                c,
                OutlinedBtn {
                    rect: btn_rect,
                    label: "Kaldır",
                    target: StudioHitTarget::RemoveDockFolder(idx as u16),
                    a11y_name: &a11y_name,
                    a11y_value: Some(folder_path.clone()),
                    accent_ink: false,
                },
                &pal,
            );
            y = tile.bottom() + if idx < last_idx { FOLDER_ROW_GAP } else { 0.0 };
        }
        y
    });

    card.bottom()
}
