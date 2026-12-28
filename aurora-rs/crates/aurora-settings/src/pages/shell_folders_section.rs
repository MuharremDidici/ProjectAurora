//! **"Dock'a Sabitli Klasörler"** section rendered inside
//! `Dock ve Kabuk -> Yerleşim ve Davranış` (`shell_behavior_tab.rs`).

use std::path::Path;

use aurora_design::TypeRole;
use aurora_render::{A11yRole, IconKind, RectF, TextAlign};

use crate::action_ids::StudioHitTarget;
use crate::pages::rows::PageCtx;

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

/// Renders the primary **`+ Klasör Ekle...`** action row and the removable list of
/// currently pinned Dock folders (`StudioCommand::AddDockFolder` / `RemoveDockFolder`).
pub(crate) fn draw_dock_pinned_folders_section(ctx: &mut PageCtx<'_, '_>, start_y: f32) -> f32 {
    let mut y = ctx.draw_kicker(start_y + 12.0, "Dock'a Sabitli Klasörler");
    let folders: Vec<String> = ctx.state.dock_folders.iter().take(64).cloned().collect();
    y = ctx.draw_action_row(
        y,
        "dock-pinned-folders",
        "Klasör Yığını Ekle",
        "Sık kullandığınız klasörleri Dock'a sabitleyin; tek tıkla içeriklerine erişin.",
        "+ Klasör Ekle...",
        true,
        StudioHitTarget::AddDockFolder,
        !folders.is_empty(),
    );

    let (x, w) = (ctx.content_x(), ctx.content_w());
    if folders.is_empty() {
        let muted = ctx.theme.text_muted;
        draw_single_text(
            ctx,
            "Henüz Dock'a sabitli klasör yok. '+ Klasör Ekle...' ile ekleyebilirsiniz.",
            RectF::new(x, y + 6.0, w, 20.0),
            TypeRole::Caption,
            muted,
            TextAlign::Left,
        );
        return y + 30.0;
    }

    let last_idx = folders.len().saturating_sub(1);
    for (idx, folder_path) in folders.iter().enumerate() {
        let row = RectF::new(x, y, w, 46.0);
        let btn = RectF::new(row.right() - 84.0, row.center_y() - 13.0, 84.0, 26.0);
        let text_x = row.x + 26.0;
        let text_w = (btn.x - text_x - 12.0).max(80.0);
        let display_name = Path::new(folder_path)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(folder_path.as_str());

        let (accent, primary, secondary) = (
            ctx.theme.accent_primary,
            ctx.theme.text_primary,
            ctx.theme.text_secondary,
        );
        ctx.painter
            .draw_icon(IconKind::Folder, row.x + 10.0, row.center_y(), 14.0, accent);
        draw_single_text(
            ctx,
            display_name,
            RectF::new(text_x, row.y + 6.0, text_w, 17.0),
            TypeRole::RowTitle,
            primary,
            TextAlign::Left,
        );
        draw_single_text(
            ctx,
            folder_path,
            RectF::new(text_x, row.y + 24.0, text_w, 16.0),
            TypeRole::Caption,
            secondary,
            TextAlign::Left,
        );

        let target = StudioHitTarget::RemoveDockFolder(idx as u16);
        let st = ctx.interaction(target, false);
        let style = ctx
            .painter
            .draw_interaction_frame(btn, 7.0, st, false, ctx.theme);
        draw_single_text(
            ctx,
            "Kaldır",
            btn,
            TypeRole::Control,
            style.ink,
            TextAlign::Center,
        );
        ctx.push_node(
            target,
            btn,
            A11yRole::Button,
            &format!("Kaldır: {display_name}"),
            Some(folder_path.clone()),
            false,
        );

        if idx < last_idx {
            ctx.painter.draw_hairline_divider(
                row.x,
                row.bottom(),
                row.right(),
                row.bottom(),
                ctx.theme,
                ctx.dpi_scale,
            );
        }
        y = row.bottom();
    }
    y
}
