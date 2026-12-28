//! Dynamic Island `CrownTab::SuperShelf` stashed file rows (**State C**) with 5 crisp micro
//! action buttons (**QR**, **Dönüştür/ZIP**, **Yolu Kopyala**, **Klasörde Aç**, **Sil**), header
//! **Temizle** button, and compact clipboard preview helper.

use aurora_core::Color;
use aurora_design::{InteractionState, SurfaceRadii, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::actions::UiAction;
use crate::controls::{Button, ControlCtx};
use crate::crown_control_center::{draw_txt, rf, txt_s};
use crate::crown_drop_paint::is_convertible_image_path;
use crate::crown_tabs::{
    NODE_CROWN_CLIP_COPY_BASE, NODE_CROWN_CLIP_DEL_BASE, NODE_CROWN_CLIP_PIN_BASE,
    NODE_CROWN_OPEN_CLIPBOARD,
};
use crate::snapshot::ShellViewModel;

/// Header `Temizle` button [`NodeId`] clearing all stashed SuperShelf items.
pub const NODE_CROWN_SHELF_CLEAR: NodeId = NodeId(5_800);
/// Base [`NodeId`] for stashed SuperShelf file rows (`5_810..5_890`, stride 8 per row).
pub const NODE_CROWN_SHELF_ROW_BASE: u64 = 5_810;
/// NodeId stride per SuperShelf row (`+0 Open, +1 QR, +2 Convert, +3 CopyPath, +4 Reveal, +5 Remove`).
pub const NODE_CROWN_SHELF_ROW_STRIDE: u64 = 8;
/// Maximum stashed rows rendered cleanly without overflow inside the expanded Island.
pub const MAX_SHELF_VISIBLE_ROWS: usize = 4;

/// Maps any SuperShelf [`NodeId`] (`5_800..5_890`) to its strongly-typed [`UiAction`].
pub fn crown_shelf_node_action(nid: NodeId, vm: &ShellViewModel) -> Option<UiAction> {
    if nid == NODE_CROWN_SHELF_CLEAR {
        return Some(UiAction::ShelfClearAll);
    }
    let end = NODE_CROWN_SHELF_ROW_BASE + NODE_CROWN_SHELF_ROW_STRIDE * 10;
    if !(NODE_CROWN_SHELF_ROW_BASE..end).contains(&nid.0) {
        return None;
    }
    let rel = nid.0 - NODE_CROWN_SHELF_ROW_BASE;
    let index = (rel / NODE_CROWN_SHELF_ROW_STRIDE) as usize;
    if index >= vm.drop_shelf_items.len() {
        return None;
    }
    match rel % NODE_CROWN_SHELF_ROW_STRIDE {
        0 => Some(UiAction::ShelfItemOpen { index }),
        1 => Some(UiAction::ShelfItemQr { index }),
        2 => Some(UiAction::ShelfItemConvert {
            index,
            format: None,
        }),
        3 => Some(UiAction::ShelfItemCopyPath { index }),
        4 => Some(UiAction::ShelfItemReveal { index }),
        5 => Some(UiAction::ShelfItemRemove { index }),
        _ => None,
    }
}

/// Renders the Left Column of `CrownTab::SuperShelf` when stashed files exist (`vm.drop_shelf_items`):
/// header + `Temizle` button + up to 4 stashed file cards with 5 micro action buttons each.
pub(crate) fn draw_super_shelf_files_col(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    mid: f32,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let lx = body.x + 2.0;
    let lw = (mid - lx - 14.0).max(170.0);
    let hdr = format!("Süper Raf ({})", vm.drop_shelf_items.len());
    txt_s(
        ctx,
        rf(lx, body.y + 4.0, lw - 74.0, 16.0),
        &hdr,
        TypeRole::SectionKicker,
    );

    let mut clr_btn = Button::new(
        NODE_CROWN_SHELF_CLEAR,
        "Temizle",
        HitAction::Invoke(NODE_CROWN_SHELF_CLEAR.0),
    );
    clr_btn.radius = 6.0;
    clr_btn.focus_order = Some(10);
    clr_btn.draw(ctx, rf(lx + lw - 68.0, body.y, 68.0, 22.0));

    let ly = body.y + 26.0;
    let footer_h = 24.0;
    let avail_h = (body.bottom() - footer_h - 4.0 - ly).max(52.0);
    let row_h = 49.0;
    let pitch = 52.0;
    let max_rows = ((avail_h + 3.0) / pitch)
        .floor()
        .clamp(1.0, MAX_SHELF_VISIBLE_ROWS as f32) as usize;

    for (i, item) in vm.drop_shelf_items.iter().take(max_rows).enumerate() {
        let ry = ly + i as f32 * pitch;
        let card = rf(lx, ry, lw, row_h);
        ctx.painter
            .fill_rounded_rect(card, radii.control, t.surface_elevated.with_alpha(0.56));
        ctx.painter
            .stroke_rounded_rect(card, radii.control, t.border_subtle, 1.0, false);

        let base = NODE_CROWN_SHELF_ROW_BASE + i as u64 * NODE_CROWN_SHELF_ROW_STRIDE;
        let open_id = NodeId(base);
        let head_r = rf(card.x + 3.0, card.y + 2.0, card.w - 6.0, 22.0);
        let st = ctx
            .focus
            .resolve_state(open_id, ctx.hovered, ctx.pressed, false, false, false);
        let ink = if st == InteractionState::Default {
            t.text_primary
        } else {
            ctx.painter
                .draw_interaction_frame(head_r, 6.0, st, false, t)
                .ink
        };
        let is_img = is_convertible_image_path(&item.path);
        let f_ico = if is_img {
            IconKind::Sparkles
        } else if !item.file_name.contains('.') {
            IconKind::Folder
        } else {
            IconKind::Note
        };
        ctx.painter.draw_icon(
            f_ico,
            head_r.x + 10.0,
            head_r.center_y(),
            12.0,
            t.accent_primary,
        );
        let sz_w = 50.0;
        let name_r = rf(
            head_r.x + 22.0,
            head_r.y + 2.0,
            (head_r.w - 24.0 - sz_w).max(40.0),
            18.0,
        );
        draw_txt(
            ctx,
            name_r,
            item.file_name.trim(),
            TypeRole::Control,
            ink,
            TextAlign::Left,
            true,
        );
        draw_txt(
            ctx,
            rf(head_r.right() - sz_w, head_r.y + 3.0, sz_w - 4.0, 16.0),
            item.size_label.trim(),
            TypeRole::Caption,
            t.text_secondary,
            TextAlign::Right,
            true,
        );
        ctx.frame.push_node(LayoutNode {
            id: open_id,
            bounds: head_r,
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: Some(20 + i as u32 * 6),
            action: HitAction::Invoke(open_id.0),
            a11y: A11yNode::new(A11yRole::Button, format!("Aç: {}", item.file_name), 0).with_state(
                A11yState {
                    focused: ctx.focus.focused() == Some(open_id),
                    ..Default::default()
                },
            ),
            tooltip: Some(item.path.clone()),
        });

        // 5 Crisp Micro Action Buttons: QR | Çevir/ZIP | Yol | Aç | Sil
        let conv_lbl = if is_img { "Çevir" } else { "ZIP" };
        let actions = [
            (
                base + 1,
                IconKind::Qr,
                "QR",
                "QR ile Telefona Gönder",
                t.accent_primary,
            ),
            (
                base + 2,
                IconKind::Zip,
                conv_lbl,
                "Hızlı Dönüştür / ZIP",
                t.state_warning,
            ),
            (
                base + 3,
                IconKind::Copy,
                "Yol",
                "Yolu Kopyala",
                t.text_primary,
            ),
            (
                base + 4,
                IconKind::Folder,
                "Aç",
                "Klasörde Aç",
                t.text_primary,
            ),
            (
                base + 5,
                IconKind::Trash,
                "Sil",
                "Raftan Kaldır",
                t.state_danger,
            ),
        ];
        let btn_y = card.y + 25.0;
        let btn_h = 20.0;
        let gap = 4.0;
        let inner_w = (card.w - 10.0).max(120.0);
        let bw = (inner_w - gap * 4.0) / 5.0;
        for (bi, (raw_id, ico, lbl, tip, tint)) in actions.iter().enumerate() {
            let br = rf(card.x + 5.0 + bi as f32 * (bw + gap), btn_y, bw, btn_h);
            let nid = NodeId(*raw_id);
            draw_shelf_micro_btn(
                ctx,
                br,
                nid,
                *ico,
                lbl,
                tip,
                *tint,
                21 + i as u32 * 6 + bi as u32,
            );
        }
    }

    let mut open_btn = Button::new(
        NODE_CROWN_OPEN_CLIPBOARD,
        "Tam Pano Kasasını Aç",
        HitAction::Invoke(NODE_CROWN_OPEN_CLIPBOARD.0),
    );
    open_btn.icon = Some(IconKind::Clip);
    open_btn.radius = radii.control;
    open_btn.focus_order = Some(48);
    open_btn.draw(ctx, rf(lx, body.bottom() - footer_h, lw, footer_h));
}

#[allow(clippy::too_many_arguments)]
fn draw_shelf_micro_btn(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    nid: NodeId,
    ico: IconKind,
    lbl: &str,
    tip: &str,
    tint: Color,
    ord: u32,
) {
    let t = ctx.theme;
    let st = ctx
        .focus
        .resolve_state(nid, ctx.hovered, ctx.pressed, false, false, false);
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    let fill = if hov {
        tint.with_alpha(0.22)
    } else {
        t.surface_recessed.with_alpha(0.85)
    };
    let border = if hov {
        tint.with_alpha(0.75)
    } else {
        t.border_subtle
    };
    ctx.painter.fill_rounded_rect(r, 5.5, fill);
    ctx.painter.stroke_rounded_rect(r, 5.5, border, 0.85, false);
    if st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(r, 5.5, t);
    }
    let icon_col = if hov || tint == t.accent_primary || tint == t.state_danger {
        tint
    } else {
        t.text_secondary
    };
    ctx.painter
        .draw_icon(ico, r.x + 7.5, r.center_y(), 9.5, icon_col);
    let ink = if hov && tint == t.state_danger {
        tint
    } else {
        t.text_primary
    };
    draw_txt(
        ctx,
        rf(r.x + 15.5, r.y + 1.0, (r.w - 16.5).max(12.0), r.h - 2.0),
        lbl,
        TypeRole::MicroBadge,
        ink,
        TextAlign::Left,
        true,
    );
    ctx.frame.push_node(LayoutNode {
        id: nid,
        bounds: r,
        clip: ctx.clip,
        z_index: ctx.z_index + 1,
        interactive: true,
        focusable: true,
        focus_order: Some(ord),
        action: HitAction::Invoke(nid.0),
        a11y: A11yNode::new(A11yRole::Button, tip, 0).with_state(A11yState {
            focused: ctx.focus.focused() == Some(nid),
            pressed: st == InteractionState::Pressed,
            ..Default::default()
        }),
        tooltip: Some(tip.to_string()),
    });
}

/// Compact 2-row Clipboard preview shown under LAN QR AirDrop in the right column when the
/// left column is dedicated to active `Süper Raf` stashed files.
pub(crate) fn draw_compact_clipboard_below_qr(
    ctx: &mut ControlCtx<'_, '_>,
    rx: f32,
    top_y: f32,
    rw: f32,
    bottom_y: f32,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    txt_s(
        ctx,
        rf(rx, top_y, rw, 15.0),
        "Son Pano Öğeleri",
        TypeRole::SectionKicker,
    );
    if vm.clipboard_entries.is_empty() {
        txt_s(
            ctx,
            rf(rx, top_y + 20.0, rw, 18.0),
            "Kopyaladığınız metinler burada görünür",
            TypeRole::Caption,
        );
        return;
    }
    let y0 = top_y + 18.0;
    for (i, e) in vm.clipboard_entries.iter().take(2).enumerate() {
        let y = y0 + i as f32 * 30.0;
        if y + 26.0 > bottom_y {
            break;
        }
        let row = rf(rx, y, rw - 48.0, 26.0);
        let cid = NodeId(NODE_CROWN_CLIP_COPY_BASE + i as u64);
        let st = ctx
            .focus
            .resolve_state(cid, ctx.hovered, ctx.pressed, false, false, false);
        let ink = if st == InteractionState::Default {
            t.text_primary
        } else {
            ctx.painter
                .draw_interaction_frame(row, 6.0, st, false, t)
                .ink
        };
        let raw = if e.preview_text.trim().is_empty() {
            &e.text_content
        } else {
            &e.preview_text
        };
        let prev = first_line(raw);
        draw_txt(
            ctx,
            rf(row.x + 4.0, row.y + 4.0, row.w - 8.0, 18.0),
            prev,
            TypeRole::Control,
            ink,
            TextAlign::Left,
            true,
        );
        ctx.frame.push_node(LayoutNode {
            id: cid,
            bounds: row,
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: Some(60 + i as u32 * 3),
            action: HitAction::Invoke(cid.0),
            a11y: A11yNode::new(A11yRole::Button, format!("Kopyala: {prev}"), 0),
            tooltip: Some("Panoya kopyala".into()),
        });

        let mut pin_b = Button::new(
            NodeId(NODE_CROWN_CLIP_PIN_BASE + i as u64),
            "",
            HitAction::Toggle(NODE_CROWN_CLIP_PIN_BASE + i as u64),
        );
        pin_b.icon = Some(IconKind::Pin);
        pin_b.selected = e.is_pinned;
        pin_b.radius = 5.0;
        pin_b.draw(ctx, rf(rx + rw - 44.0, y + 2.0, 20.0, 22.0));

        let mut del_b = Button::new(
            NodeId(NODE_CROWN_CLIP_DEL_BASE + i as u64),
            "",
            HitAction::Invoke(NODE_CROWN_CLIP_DEL_BASE + i as u64),
        );
        del_b.icon = Some(IconKind::Trash);
        del_b.radius = 5.0;
        del_b.draw(ctx, rf(rx + rw - 21.0, y + 2.0, 20.0, 22.0));
    }
}

pub(crate) fn first_line(s: &str) -> &str {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .map(str::trim)
        .unwrap_or("(Boş)")
}
