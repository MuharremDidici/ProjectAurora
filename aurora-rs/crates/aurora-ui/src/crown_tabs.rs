//! Expanded Dynamic Island Tabs 2 & 3 (`Süper Raf` + `Araçlar`) — Item #8.

use aurora_core::Color;
use aurora_design::{InteractionState, SurfaceRadii, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::controls::{Button, ControlCtx};
use crate::crown_control_center::{draw_txt, rf, txt_p, txt_r, txt_s};
use crate::crown_shelf::{draw_compact_clipboard_below_qr, draw_super_shelf_files_col, first_line};
use crate::snapshot::ShellViewModel;

pub const NODE_CROWN_CLIP_CLEAR: NodeId = NodeId(5_410);
pub const NODE_CROWN_OPEN_CLIPBOARD: NodeId = NodeId(5_411);
pub const NODE_CROWN_CLIP_COPY_BASE: u64 = 5_420;
pub const NODE_CROWN_CLIP_PIN_BASE: u64 = 5_430;
pub const NODE_CROWN_CLIP_DEL_BASE: u64 = 5_440;
pub const NODE_CROWN_QR_PICK: NodeId = NodeId(5_450);
pub const NODE_CROWN_QR_COPY: NodeId = NodeId(5_451);
pub const NODE_CROWN_QR_STOP: NodeId = NodeId(5_452);

pub const NODE_CROWN_TOOL_OCR: NodeId = NodeId(5_501);
pub const NODE_CROWN_TOOL_PIPETTE: NodeId = NodeId(5_502);
pub const NODE_CROWN_TOOL_GIF: NodeId = NodeId(5_503);
pub const NODE_CROWN_TOOL_OMNI: NodeId = NodeId(5_504);
pub const NODE_CROWN_TOOL_WIDGETS: NodeId = NodeId(5_505);
pub const NODE_CROWN_TOOL_ADD_FOLDER: NodeId = NodeId(5_506);
pub const NODE_CROWN_TOOL_STUDIO: NodeId = NodeId(5_507);
pub const NODE_CROWN_TOOL_POMODORO_TOGGLE: NodeId = NodeId(5_508);
pub const NODE_CROWN_TOOL_POMODORO_RESET: NodeId = NodeId(5_509);

fn qbtn(
    ctx: &mut ControlCtx<'_, '_>,
    id: NodeId,
    lbl: &str,
    ico: Option<IconKind>,
    (pri, sel, rad, ord): (bool, bool, f32, u32),
    r: RectF,
) {
    let act = if sel {
        HitAction::Toggle(id.0)
    } else {
        HitAction::Invoke(id.0)
    };
    let mut b = Button::new(id, lbl, act);
    b.icon = ico;
    b.is_primary = pri;
    b.selected = sel;
    b.radius = rad;
    b.focus_order = Some(ord);
    b.draw(ctx, r);
}

fn txt_w(ctx: &mut ControlCtx<'_, '_>, r: RectF, s: &str, role: TypeRole, col: Color) {
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter
        .draw_text_role(s, r, role, col, TextAlign::Left, false, true, dpi, tc);
}

fn txt_c(ctx: &mut ControlCtx<'_, '_>, r: RectF, s: &str, role: TypeRole, col: Color) {
    draw_txt(ctx, r, s, role, col, TextAlign::Center, true);
}

pub(crate) fn render_crown_super_shelf_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let mid = body.center_x();
    let (t, dpi) = (ctx.theme, ctx.dpi_scale);
    ctx.painter
        .draw_hairline_divider(mid, body.y + 4.0, mid, body.bottom() - 4.0, t, dpi);
    if !vm.drop_shelf_items.is_empty() {
        draw_super_shelf_files_col(ctx, body, mid, radii, vm);
    } else {
        draw_clipboard_col(ctx, body, mid, radii, vm);
    }
    draw_qr_and_note_col(ctx, body, mid, radii, vm);
}

fn draw_clipboard_col(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    mid: f32,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let lx = body.x + 2.0;
    let lw = (mid - lx - 14.0).max(160.0);
    let hdr_r = rf(lx, body.y + 4.0, lw - 76.0, 16.0);
    txt_s(ctx, hdr_r, "Pano Kasası", TypeRole::SectionKicker);
    let clr_r = rf(lx + lw - 68.0, body.y, 68.0, 22.0);
    qbtn(
        ctx,
        NODE_CROWN_CLIP_CLEAR,
        "Temizle",
        None,
        (false, false, 6.0, 10),
        clr_r,
    );

    let ly = body.y + 26.0;
    if vm.clipboard_entries.is_empty() {
        ctx.painter.draw_icon(
            IconKind::Clip,
            lx + lw * 0.5,
            ly + 50.0,
            20.0,
            t.text_secondary,
        );
        txt_c(
            ctx,
            rf(lx, ly + 68.0, lw, 18.0),
            "Pano geçmişi henüz boş",
            TypeRole::Control,
            t.text_primary,
        );
        txt_c(
            ctx,
            rf(lx, ly + 86.0, lw, 15.0),
            "Kopyaladığınız metinler görünür",
            TypeRole::Caption,
            t.text_secondary,
        );
    } else {
        for (i, e) in vm.clipboard_entries.iter().take(5).enumerate() {
            let y = ly + i as f32 * 39.0;
            let row = rf(lx, y, lw - 52.0, 35.0);
            let cid = NodeId(NODE_CROWN_CLIP_COPY_BASE + i as u64);
            let st = ctx
                .focus
                .resolve_state(cid, ctx.hovered, ctx.pressed, false, false, false);
            let sty = if st == InteractionState::Default {
                aurora_design::InteractionStyle::resolve(st, false, t)
            } else {
                ctx.painter
                    .draw_interaction_frame(row, radii.control, st, false, t)
            };
            if e.is_pinned {
                ctx.painter
                    .fill_circle(row.x + 6.0, row.center_y(), 2.8, t.accent_primary);
            }
            let tx = row.x + if e.is_pinned { 14.0 } else { 6.0 };
            let tw = (row.right() - tx - 4.0).max(40.0);
            let raw = if e.preview_text.trim().is_empty() {
                &e.text_content
            } else {
                &e.preview_text
            };
            let prev = first_line(raw);
            let r_pr = rf(tx, row.y + 2.0, tw, 17.0);
            draw_txt(
                ctx,
                r_pr,
                prev,
                TypeRole::Control,
                sty.ink,
                TextAlign::Left,
                true,
            );
            let meta = if e.source_app.trim().is_empty() {
                "Metin"
            } else {
                e.source_app.trim()
            };
            txt_s(ctx, rf(tx, row.y + 18.0, tw, 14.0), meta, TypeRole::Caption);
            let a11y = A11yNode::new(A11yRole::Button, format!("Kopyala: {prev}"), 0).with_state(
                A11yState {
                    focused: ctx.focus.focused() == Some(cid),
                    ..Default::default()
                },
            );
            ctx.frame.push_node(LayoutNode {
                id: cid,
                bounds: row,
                clip: ctx.clip,
                z_index: ctx.z_index,
                interactive: true,
                focusable: true,
                focus_order: Some(20 + i as u32 * 3),
                action: HitAction::Invoke(cid.0),
                a11y,
                tooltip: Some("Panoya kopyalamak için tıkla".into()),
            });
            let pin_id = NodeId(NODE_CROWN_CLIP_PIN_BASE + i as u64);
            let del_id = NodeId(NODE_CROWN_CLIP_DEL_BASE + i as u64);
            let pin_r = rf(lx + lw - 48.0, y + 5.0, 22.0, 24.0);
            let del_r = rf(lx + lw - 23.0, y + 5.0, 22.0, 24.0);
            let ord = 21 + i as u32 * 3;
            qbtn(
                ctx,
                pin_id,
                "",
                Some(IconKind::Pin),
                (false, e.is_pinned, 6.0, ord),
                pin_r,
            );
            qbtn(
                ctx,
                del_id,
                "",
                Some(IconKind::Trash),
                (false, false, 6.0, ord + 1),
                del_r,
            );
        }
    }
    let open_r = rf(lx, body.bottom() - 26.0, lw, 24.0);
    let cfg = (false, false, radii.control, 39);
    qbtn(
        ctx,
        NODE_CROWN_OPEN_CLIPBOARD,
        "Tam Pano Kasasını Aç",
        Some(IconKind::Clip),
        cfg,
        open_r,
    );
}

fn draw_qr_and_note_col(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    mid: f32,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let rx = mid + 14.0;
    let rw = (body.right() - 2.0 - rx).max(160.0);
    txt_s(
        ctx,
        rf(rx, body.y + 4.0, rw, 16.0),
        "LAN QR AirDrop",
        TypeRole::SectionKicker,
    );

    if vm.qr_share_active {
        let qr = rf(rx, body.y + 24.0, 108.0, 108.0);
        let needed = vm.qr_share_size.saturating_mul(vm.qr_share_size);
        if vm.qr_share_size > 0 && vm.qr_share_matrix.len() >= needed {
            let (m, sz) = (&vm.qr_share_matrix, vm.qr_share_size);
            ctx.painter
                .draw_qr_matrix(m, sz, qr, Color::from_hex("#0F172A"), Color::WHITE);
        } else {
            ctx.painter
                .fill_rounded_rect(qr, radii.control, Color::WHITE);
            ctx.painter.draw_icon(
                IconKind::Qr,
                qr.center_x(),
                qr.center_y(),
                48.0,
                Color::from_hex("#0F172A"),
            );
        }
        ctx.painter
            .stroke_rounded_rect(qr, 10.0, t.accent_primary.with_alpha(0.45), 1.0, false);
        let ix = qr.right() + 10.0;
        let iw = (rx + rw - ix).max(84.0);
        let fn_t = vm.qr_share_file_name.trim();
        let fname = if fn_t.is_empty() {
            "Paylaşılan Dosya"
        } else {
            fn_t
        };
        let title_line = vm
            .active_qr_share
            .as_ref()
            .filter(|q| !q.size_label.trim().is_empty())
            .map(|q| format!("{fname} · {}", q.size_label.trim()))
            .unwrap_or_else(|| fname.into());
        txt_p(
            ctx,
            rf(ix, qr.y + 1.0, iw, 18.0),
            &title_line,
            TypeRole::RowTitle,
        );
        txt_w(
            ctx,
            rf(ix, qr.y + 20.0, iw, 32.0),
            vm.qr_share_url.trim(),
            TypeRole::ControlNumeric,
            t.accent_primary,
        );
        qbtn(
            ctx,
            NODE_CROWN_QR_COPY,
            "Linki Kopyala",
            Some(IconKind::Copy),
            (true, false, 7.0, 41),
            rf(ix, qr.y + 56.0, iw, 24.0),
        );
        qbtn(
            ctx,
            NODE_CROWN_QR_STOP,
            "Durdur",
            Some(IconKind::Close),
            (false, false, 7.0, 42),
            rf(ix, qr.y + 84.0, iw, 24.0),
        );
    } else {
        ctx.painter.draw_icon(
            IconKind::Qr,
            rx + 18.0,
            body.y + 52.0,
            26.0,
            t.accent_primary,
        );
        txt_p(
            ctx,
            rf(rx + 42.0, body.y + 32.0, rw - 42.0, 18.0),
            "Yerel Ağdan Anında Paylaş",
            TypeRole::RowTitle,
        );
        let hint = "Dosya veya klasörü adaya bırak — QR anında oluşur";
        txt_w(
            ctx,
            rf(rx + 42.0, body.y + 51.0, rw - 42.0, 32.0),
            hint,
            TypeRole::Caption,
            t.text_secondary,
        );
        let pr = rf(rx, body.y + 92.0, rw, 30.0);
        qbtn(
            ctx,
            NODE_CROWN_QR_PICK,
            "Dosya Seç & QR Paylaş",
            Some(IconKind::Qr),
            (true, false, radii.control, 40),
            pr,
        );
    }

    let dy = body.y + 144.0;
    ctx.painter
        .draw_hairline_divider(rx, dy, rx + rw, dy, t, ctx.dpi_scale);
    if !vm.drop_shelf_items.is_empty() {
        draw_compact_clipboard_below_qr(ctx, rx, dy + 8.0, rw, body.bottom(), vm);
        return;
    }
    txt_s(
        ctx,
        rf(rx, dy + 8.0, rw, 15.0),
        "Hızlı Not",
        TypeRole::SectionKicker,
    );
    let empty = vm.scratchpad_text.trim().is_empty();
    let note = if empty {
        "Henüz hızlı not yok — Masaüstü Not'tan yazın."
    } else {
        vm.scratchpad_text.trim()
    };
    let nr = rf(rx, dy + 26.0, rw, (body.bottom() - dy - 30.0).max(28.0));
    let ncol = if empty {
        t.text_secondary
    } else {
        t.text_primary
    };
    txt_w(ctx, nr, note, TypeRole::Control, ncol);
}

pub(crate) fn render_crown_tools_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let kr = rf(body.x + 2.0, body.y + 2.0, body.w * 0.6, 15.0);
    txt_s(ctx, kr, "Anlık Araçlar ve Odak", TypeRole::SectionKicker);
    let mins = if vm.pomodoro_minutes == 0 {
        25
    } else {
        vm.pomodoro_minutes
    };
    let pomo = if vm.pomodoro_label.trim().is_empty() {
        format!("Odak {mins}:00")
    } else {
        vm.pomodoro_label.clone()
    };
    let pcol = if vm.pomodoro_running {
        t.accent_primary
    } else {
        t.text_secondary
    };
    let pr = rf(body.right() - 160.0, body.y + 2.0, 158.0, 15.0);
    txt_r(ctx, pr, &pomo, TypeRole::ControlNumeric, pcol);

    #[rustfmt::skip]
    let tools = [
        (NODE_CROWN_TOOL_OCR, IconKind::Scissors, "OCR Metin Yakala", "Ekrandan metin kopyala"),
        (NODE_CROWN_TOOL_PIPETTE, IconKind::Pipette, "Renk Pipeti", "Anlık HEX / RGB renk seç"),
        (NODE_CROWN_TOOL_GIF, IconKind::Record, "GIF Kayıt", "Seçili alanı GIF kaydet"),
        (NODE_CROWN_TOOL_OMNI, IconKind::Search, "OmniSearch", "Uygulama, dosya ve hesap"),
        (NODE_CROWN_TOOL_WIDGETS, IconKind::Grid, "Masaüstü Widget Düzenle", "Yerleşim ve tema modu"),
        (NODE_CROWN_TOOL_ADD_FOLDER, IconKind::Folder, "Dock'a Klasör Ekle", "Klasör yığını sabitle"),
        (NODE_CROWN_TOOL_STUDIO, IconKind::Settings, "Aurora Stüdyo", "Tema ve sistem ayarları"),
    ];
    let (gx, gy, rh, top) = (12.0, 8.0, 52.0, body.y + 22.0);
    let cw = ((body.w - gx) * 0.5).max(140.0);
    for (idx, (nid, ico, title, sub)) in tools.iter().enumerate() {
        let cx = body.x + (idx % 2) as f32 * (cw + gx);
        let cy = top + (idx / 2) as f32 * (rh + gy);
        let tr = rf(cx, cy, cw, rh);
        draw_tool_tile(ctx, tr, radii, *nid, *ico, title, sub, 10 + idx as u32);
    }

    let pcell = rf(body.x + cw + gx, top + 3.0 * (rh + gy), cw, rh);
    let tog = rf(pcell.x, pcell.y, (pcell.w - 46.0).max(90.0), pcell.h);
    let pico = if vm.pomodoro_running {
        IconKind::Pause
    } else {
        IconKind::Clock
    };
    let plbl = if vm.pomodoro_running {
        "Pomodoro Duraklat"
    } else {
        "Pomodoro Başlat"
    };
    draw_tool_tile(
        ctx,
        tog,
        radii,
        NODE_CROWN_TOOL_POMODORO_TOGGLE,
        pico,
        plbl,
        &pomo,
        18,
    );
    let rst_r = rf(tog.right() + 6.0, pcell.y, 40.0, pcell.h);
    let cfg = (false, false, radii.control, 19);
    qbtn(
        ctx,
        NODE_CROWN_TOOL_POMODORO_RESET,
        "",
        Some(IconKind::Refresh),
        cfg,
        rst_r,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_tool_tile(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    radii: SurfaceRadii,
    nid: NodeId,
    ico: IconKind,
    title: &str,
    sub: &str,
    ord: u32,
) {
    let t = ctx.theme;
    let st = ctx
        .focus
        .resolve_state(nid, ctx.hovered, ctx.pressed, false, false, false);
    let sty = ctx
        .painter
        .draw_interaction_frame(r, radii.control, st, false, t);
    ctx.painter
        .draw_icon(ico, r.x + 20.0, r.center_y(), 16.0, t.accent_primary);
    let tw = (r.w - 46.0).max(40.0);
    let r1 = rf(r.x + 38.0, r.y + 9.0, tw, 18.0);
    let r2 = rf(r.x + 38.0, r.y + 27.0, tw, 15.0);
    draw_txt(
        ctx,
        r1,
        title,
        TypeRole::RowTitle,
        sty.ink,
        TextAlign::Left,
        true,
    );
    txt_s(ctx, r2, sub, TypeRole::Caption);
    let a11y = A11yNode::new(A11yRole::Button, title, 0).with_state(A11yState {
        focused: ctx.focus.focused() == Some(nid),
        pressed: st == InteractionState::Pressed,
        ..Default::default()
    });
    ctx.frame.push_node(LayoutNode {
        id: nid,
        bounds: r,
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(ord),
        action: HitAction::Invoke(nid.0),
        a11y,
        tooltip: Some(sub.into()),
    });
}
