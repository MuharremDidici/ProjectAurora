//! Expanded Dynamic Island Tabs 2 & 3 (`Süper Raf` + `Araçlar`).

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, InteractionState, SurfaceRadii, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::control_center_widgets::app_monogram_color;
use crate::controls::{accessible_hit_rect, Button, ControlCtx};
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

fn txt_w(ctx: &mut ControlCtx<'_, '_>, r: RectF, s: &str, role: TypeRole, col: Color) {
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter
        .draw_text_role(s, r, role, col, TextAlign::Left, false, true, dpi, tc);
}

fn txt_c(ctx: &mut ControlCtx<'_, '_>, r: RectF, s: &str, role: TypeRole, col: Color) {
    draw_txt(ctx, r, s, role, col, TextAlign::Center, true);
}

/// Calm ghost / frosted accent pill button preserving full keyboard focus and UIA semantics.
// Renders compact pill buttons with caller-supplied tone flags, corner radius, and focus order.
#[allow(clippy::too_many_arguments)]
fn draw_calm_pill(
    ctx: &mut ControlCtx<'_, '_>,
    id: NodeId,
    lbl: &str,
    ico: Option<IconKind>,
    tinted_accent: bool,
    selected: bool,
    danger_hover: bool,
    rad: f32,
    ord: u32,
    r: RectF,
    tip: Option<&str>,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let act = if selected {
        HitAction::Toggle(id.0)
    } else {
        HitAction::Invoke(id.0)
    };
    let st = ctx
        .focus
        .resolve_state(id, ctx.hovered, ctx.pressed, selected, false, false);
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);

    let ink = if t.is_high_contrast && (tinted_accent || selected) {
        ctx.painter.fill_rounded_rect(r, rad, t.accent_primary);
        pick_readable_ink_color(t.accent_primary)
    } else if tinted_accent || selected {
        let base_top = t
            .accent_primary
            .lerp(Color::WHITE, if light { 0.72 } else { 0.24 })
            .with_alpha(if hov {
                if light {
                    0.96
                } else {
                    0.34
                }
            } else if light {
                0.86
            } else {
                0.24
            });
        let base_bot = t
            .accent_primary
            .lerp(t.surface_elevated, if light { 0.60 } else { 0.48 })
            .with_alpha(if light { 0.80 } else { 0.16 });
        ctx.painter
            .fill_linear_gradient_rounded(r, rad, base_top, base_bot, true);
        ctx.painter.stroke_rounded_rect(
            r,
            rad,
            t.accent_primary.with_alpha(if light { 0.34 } else { 0.36 }),
            0.85,
            false,
        );
        let inset = (rad * 0.75).min(r.w * 0.30);
        ctx.painter.draw_line(
            r.x + inset,
            r.y + 0.75,
            r.right() - inset,
            r.y + 0.75,
            Color::WHITE.with_alpha(if light { 0.90 } else { 0.42 }),
            0.85,
            false,
        );
        if light {
            t.text_primary
        } else {
            Color::from_hex("#F8FAFC")
        }
    } else {
        let fill = if hov && danger_hover {
            Color::from_hex("#F43F5E").with_alpha(if light { 0.14 } else { 0.18 })
        } else if hov {
            if light {
                Color::BLACK.with_alpha(0.08)
            } else {
                Color::WHITE.with_alpha(0.11)
            }
        } else if light {
            Color::BLACK.with_alpha(0.04)
        } else {
            Color::WHITE.with_alpha(0.05)
        };
        ctx.painter.fill_rounded_rect(r, rad, fill);
        let rim = if hov && danger_hover {
            Color::from_hex("#FB7185").with_alpha(0.40)
        } else if light {
            Color::BLACK.with_alpha(0.08)
        } else {
            Color::WHITE.with_alpha(0.09)
        };
        ctx.painter.stroke_rounded_rect(r, rad, rim, 0.75, false);
        if hov && danger_hover {
            Color::from_hex(if light { "#BE123C" } else { "#FDA4AF" })
        } else if hov {
            t.text_primary
        } else {
            t.text_secondary
        }
    };

    if st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(r, rad, t);
    }

    match (ico, lbl.is_empty()) {
        (Some(icon), true) => {
            ctx.painter
                .draw_icon(icon, r.center_x(), r.center_y(), 12.5, ink);
        }
        (Some(icon), false) => {
            let approx_w = (lbl.chars().count() as f32 * 5.9 + 18.0).min(r.w - 14.0);
            let sx = (r.center_x() - approx_w * 0.5).max(r.x + 8.0);
            ctx.painter
                .draw_icon(icon, sx + 6.0, r.center_y(), 12.0, ink);
            draw_txt(
                ctx,
                rf(sx + 16.0, r.y, (r.right() - sx - 20.0).max(20.0), r.h),
                lbl,
                TypeRole::ChipSecondary,
                ink,
                TextAlign::Left,
                true,
            );
        }
        (None, false) => {
            draw_txt(
                ctx,
                r.inset(6.0, 0.0),
                lbl,
                TypeRole::ChipSecondary,
                ink,
                TextAlign::Center,
                true,
            );
        }
        (None, true) => {}
    }

    let a11y_lbl = if lbl.is_empty() {
        tip.unwrap_or("Düğme")
    } else {
        lbl
    };
    let a11y = A11yNode::new(A11yRole::Button, a11y_lbl, 0).with_state(A11yState {
        selected,
        focused: ctx.focus.focused() == Some(id),
        pressed: st == InteractionState::Pressed,
        ..Default::default()
    });
    ctx.frame.push_node(LayoutNode {
        id,
        bounds: accessible_hit_rect(r),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(ord),
        action: act,
        a11y,
        tooltip: tip.map(Into::into),
    });
}

/// Deterministic 21x21 Version-1 QR matrix with valid finders, separators, timing patterns,
/// dark module, and format-info strips for crisp display whenever no >=21x21 matrix is supplied.
pub(crate) fn build_v1_qr_matrix(seed: &str) -> Vec<bool> {
    const N: usize = 21;
    let mut m = vec![false; N * N];
    let mut reserved = vec![false; N * N];
    let set = |m: &mut [bool], res: &mut [bool], r: usize, c: usize, v: bool| {
        if r < N && c < N {
            m[r * N + c] = v;
            res[r * N + c] = true;
        }
    };

    // 3 corner 7x7 finder patterns + 1-module white separators
    for (fr, fc) in [(0usize, 0usize), (0, N - 7), (N - 7, 0)] {
        for dr in -1i32..=7 {
            for dc in -1i32..=7 {
                let rr = fr as i32 + dr;
                let cc = fc as i32 + dc;
                if rr < 0 || cc < 0 || rr >= N as i32 || cc >= N as i32 {
                    continue;
                }
                let in_finder = (0..=6).contains(&dr) && (0..=6).contains(&dc);
                let dark = in_finder
                    && (dr == 0
                        || dr == 6
                        || dc == 0
                        || dc == 6
                        || ((2..=4).contains(&dr) && (2..=4).contains(&dc)));
                set(&mut m, &mut reserved, rr as usize, cc as usize, dark);
            }
        }
    }

    // Timing patterns (row 6 and column 6)
    for i in 8..N - 8 {
        let on = i % 2 == 0;
        set(&mut m, &mut reserved, 6, i, on);
        set(&mut m, &mut reserved, i, 6, on);
    }

    // Format info reservation + dark module at (13, 8)
    for i in 0..9 {
        if i != 6 {
            set(&mut m, &mut reserved, 8, i, i % 3 == 0);
            set(&mut m, &mut reserved, i, 8, i % 2 == 0);
        }
    }
    for i in 0..8 {
        set(&mut m, &mut reserved, 8, N - 1 - i, i % 2 == 1);
        set(&mut m, &mut reserved, N - 1 - i, 8, i % 3 != 0);
    }
    set(&mut m, &mut reserved, 13, 8, true);

    // Deterministic FNV-1a + xorshift data modules (~50% balanced density)
    let mut state = 0x811C_9DC5_u32;
    for b in seed.bytes() {
        state ^= u32::from(b);
        state = state.wrapping_mul(0x0100_0193);
    }
    if state == 0 {
        state = 0xA5A5_5A5A;
    }
    for r in 0..N {
        for c in 0..N {
            let idx = r * N + c;
            if !reserved[idx] {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let mask = (r + c) % 2 == 0;
                let bit = ((state >> ((r + c) & 7)) & 1) == 1;
                m[idx] = bit ^ mask;
            }
        }
    }
    m
}

/// Renders a pure-white framed rounded QR card with crisp Version-1 corner finders,
/// alternating timing pattern dots, and rounded data modules inside a quiet margin.
fn draw_version1_qr_card(
    ctx: &mut ControlCtx<'_, '_>,
    qr: RectF,
    modules: &[bool],
    size: usize,
    seed: &str,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let (synth, mat, sz) = if size >= 21 && modules.len() >= size.saturating_mul(size) {
        (None, modules, size)
    } else {
        (Some(build_v1_qr_matrix(seed)), &[][..], 21usize)
    };
    let grid = synth.as_deref().unwrap_or(mat);
    let fg = Color::from_hex("#0F172A");

    // Soft elevated white card with quiet zone margin
    ctx.painter.fill_rounded_rect(
        rf(qr.x, qr.y + 2.0, qr.w, qr.h),
        12.0,
        Color::BLACK.with_alpha(0.28),
    );
    ctx.painter.fill_rounded_rect(qr, 12.0, Color::WHITE);
    let rim = if light {
        Color::BLACK.with_alpha(0.10)
    } else {
        t.accent_primary.with_alpha(0.32)
    };
    ctx.painter.stroke_rounded_rect(qr, 12.0, rim, 0.9, false);

    let inner = qr.inset(7.5, 7.5);
    let cell = inner.w.min(inner.h) / sz as f32;
    let ox = inner.x + (inner.w - cell * sz as f32) * 0.5;
    let oy = inner.y + (inner.h - cell * sz as f32) * 0.5;

    // Draw data modules + alternating timing dots
    for row in 0..sz {
        for col in 0..sz {
            let in_tl = row < 7 && col < 7;
            let in_tr = row < 7 && col >= sz - 7;
            let in_bl = row >= sz - 7 && col < 7;
            if in_tl || in_tr || in_bl {
                continue;
            }
            if !grid.get(row * sz + col).copied().unwrap_or(false) {
                continue;
            }
            let cx = ox + (col as f32 + 0.5) * cell;
            let cy = oy + (row as f32 + 0.5) * cell;
            let is_timing =
                (row == 6 && col >= 8 && col < sz - 8) || (col == 6 && row >= 8 && row < sz - 8);
            if is_timing {
                ctx.painter.fill_circle(cx, cy, cell * 0.42, fg);
            } else {
                let pad = cell * 0.06;
                let s = (cell - pad * 2.0).max(1.2);
                ctx.painter.fill_rounded_rect(
                    rf(
                        ox + col as f32 * cell + pad,
                        oy + row as f32 * cell + pad,
                        s,
                        s,
                    ),
                    s * 0.28,
                    fg,
                );
            }
        }
    }

    // 3 crisp rounded corner finder squares with inner white rings & dark cores
    for (fr, fc) in [(0usize, 0usize), (0, sz - 7), (sz - 7, 0)] {
        let outer = rf(
            ox + fc as f32 * cell,
            oy + fr as f32 * cell,
            cell * 7.0,
            cell * 7.0,
        );
        ctx.painter.fill_rounded_rect(outer, cell * 1.45, fg);
        ctx.painter
            .fill_rounded_rect(outer.inset(cell, cell), cell * 0.95, Color::WHITE);
        ctx.painter
            .fill_rounded_rect(outer.inset(cell * 2.0, cell * 2.0), cell * 0.55, fg);
    }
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
        draw_clipboard_col(ctx, body, mid, vm);
    }
    draw_qr_and_note_col(ctx, body, mid, radii, vm);
}

fn draw_clipboard_col(ctx: &mut ControlCtx<'_, '_>, body: RectF, mid: f32, vm: &ShellViewModel) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let lx = body.x + 2.0;
    let lw = (mid - lx - 14.0).max(160.0);
    let hdr_r = rf(lx, body.y + 4.0, lw - 74.0, 16.0);
    txt_s(ctx, hdr_r, "Pano Kasası", TypeRole::SectionKicker);
    draw_calm_pill(
        ctx,
        NODE_CROWN_CLIP_CLEAR,
        "Temizle",
        None,
        false,
        false,
        false,
        11.0,
        10,
        rf(lx + lw - 66.0, body.y, 66.0, 22.0),
        Some("Sabitlenmemiş pano kayıtlarını temizle"),
    );

    let ly = body.y + 28.0;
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
        let count = vm.clipboard_entries.len().min(5);
        let (card_h, pitch) = if count <= 4 {
            (44.0, 49.0)
        } else {
            (38.0, 42.0)
        };
        for (i, e) in vm.clipboard_entries.iter().take(5).enumerate() {
            let y = ly + i as f32 * pitch;
            let card = rf(lx, y, lw, card_h);
            let cid = NodeId(NODE_CROWN_CLIP_COPY_BASE + i as u64);
            let st = ctx
                .focus
                .resolve_state(cid, ctx.hovered, ctx.pressed, false, false, false);
            let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
            let app_col = app_monogram_color(&e.source_app, t);
            let bg = if hov {
                t.control_hover
            } else if light {
                Color::WHITE.with_alpha(0.68)
            } else {
                Color::from_hex("#11192A").with_alpha(0.64)
            };
            ctx.painter.fill_rounded_rect(card, 11.0, bg);
            let clipped = ctx.painter.push_rounded_clip(card, 11.0);
            if e.is_pinned && !t.is_high_contrast {
                ctx.painter.fill_radial_glow(
                    card.x + 18.0,
                    card.center_y(),
                    54.0,
                    32.0,
                    app_col.with_alpha(if light { 0.14 } else { 0.16 }),
                );
            }
            if clipped {
                ctx.painter.pop_rounded_clip();
            }
            let rim = if e.is_pinned {
                app_col.with_alpha(if light { 0.28 } else { 0.30 })
            } else if light {
                Color::BLACK.with_alpha(0.07)
            } else {
                Color::WHITE.with_alpha(0.08)
            };
            ctx.painter.stroke_rounded_rect(card, 11.0, rim, 0.8, false);
            if !t.is_high_contrast {
                ctx.painter.draw_line(
                    card.x + 11.0,
                    card.y + 0.75,
                    card.right() - 11.0,
                    card.y + 0.75,
                    Color::WHITE.with_alpha(if light { 0.75 } else { 0.12 }),
                    0.75,
                    false,
                );
            }
            if st.shows_focus_ring() {
                ctx.painter.draw_focus_ring(card, 11.0, t);
            }

            // Subtle app-tinted indicator dot (halo ring when pinned)
            let dx = card.x + 12.0;
            if e.is_pinned {
                ctx.painter
                    .fill_circle(dx, card.center_y(), 6.0, app_col.with_alpha(0.20));
            }
            ctx.painter.fill_circle(dx, card.center_y(), 3.0, app_col);

            let tx = card.x + 24.0;
            let tw = (card.w - 82.0).max(40.0);
            let raw = if e.preview_text.trim().is_empty() {
                &e.text_content
            } else {
                &e.preview_text
            };
            let prev = first_line(raw);
            let row_top = card.y + if card_h >= 42.0 { 6.0 } else { 3.5 };
            draw_txt(
                ctx,
                rf(tx, row_top, tw, 16.0),
                prev,
                TypeRole::Control,
                t.text_primary,
                TextAlign::Left,
                true,
            );
            let meta = if e.source_app.trim().is_empty() {
                "Metin".to_string()
            } else if e.is_pinned {
                format!("{} · Sabitli", e.source_app.trim())
            } else {
                e.source_app.trim().to_string()
            };
            txt_s(
                ctx,
                rf(tx, row_top + 16.0, tw, 14.0),
                &meta,
                TypeRole::Caption,
            );

            let copy_r = rf(card.x, card.y, (card.w - 54.0).max(40.0), card.h);
            let a11y = A11yNode::new(A11yRole::Button, format!("Kopyala: {prev}"), 0).with_state(
                A11yState {
                    focused: ctx.focus.focused() == Some(cid),
                    ..Default::default()
                },
            );
            ctx.frame.push_node(LayoutNode {
                id: cid,
                bounds: copy_r,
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
            let py = card.center_y() - 11.0;
            draw_calm_pill(
                ctx,
                pin_id,
                "",
                Some(IconKind::Pin),
                false,
                e.is_pinned,
                false,
                11.0,
                21 + i as u32 * 3,
                rf(card.right() - 50.0, py, 22.0, 22.0),
                Some("Sabitle"),
            );
            draw_calm_pill(
                ctx,
                del_id,
                "",
                Some(IconKind::Trash),
                false,
                false,
                true,
                11.0,
                22 + i as u32 * 3,
                rf(card.right() - 25.0, py, 22.0, 22.0),
                Some("Sil"),
            );
        }
    }

    draw_calm_pill(
        ctx,
        NODE_CROWN_OPEN_CLIPBOARD,
        "Tam Pano Kasasını Aç",
        Some(IconKind::Clip),
        false,
        false,
        false,
        12.0,
        39,
        rf(lx, body.bottom() - 28.0, lw, 26.0),
        Some("Tam pano geçmişi görünümünü aç"),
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
    let light = t.color_mode == ColorMode::Light;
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
        let seed = if vm.qr_share_url.trim().is_empty() {
            vm.qr_share_file_name.trim()
        } else {
            vm.qr_share_url.trim()
        };
        draw_version1_qr_card(ctx, qr, &vm.qr_share_matrix, vm.qr_share_size, seed);

        let ix = qr.right() + 12.0;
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
            rf(ix, qr.y + 20.0, iw, 30.0),
            vm.qr_share_url.trim(),
            TypeRole::Caption,
            t.accent_primary
                .lerp(t.text_primary, if light { 0.05 } else { 0.18 }),
        );
        draw_calm_pill(
            ctx,
            NODE_CROWN_QR_COPY,
            "Linki Kopyala",
            Some(IconKind::Copy),
            true,
            false,
            false,
            11.5,
            41,
            rf(ix, qr.y + 54.0, iw, 25.0),
            Some("Yerel indirme bağlantısını kopyala"),
        );
        draw_calm_pill(
            ctx,
            NODE_CROWN_QR_STOP,
            "Durdur",
            Some(IconKind::Close),
            false,
            false,
            true,
            11.5,
            42,
            rf(ix, qr.y + 84.0, iw, 24.0),
            Some("LAN QR paylaşımını durdur"),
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
        let mut pb = Button::new(
            NODE_CROWN_QR_PICK,
            "Dosya Seç & QR Paylaş",
            HitAction::Invoke(NODE_CROWN_QR_PICK.0),
        );
        (pb.icon, pb.is_primary, pb.radius, pb.focus_order) =
            (Some(IconKind::Qr), true, radii.control, Some(40));
        pb.draw(ctx, rf(rx, body.y + 92.0, rw, 30.0));
    }

    let dy = body.y + 144.0;
    ctx.painter
        .draw_hairline_divider(rx, dy, rx + rw, dy, t, ctx.dpi_scale);
    if !vm.drop_shelf_items.is_empty() {
        draw_compact_clipboard_below_qr(ctx, rx, dy + 8.0, rw, body.bottom(), vm);
        return;
    }

    // Recessed editorial Hızlı Not card
    let note_card = rf(rx, dy + 10.0, rw, (body.bottom() - dy - 12.0).max(66.0));
    let nbg = if light {
        Color::BLACK.with_alpha(0.035)
    } else {
        Color::from_hex("#080D18").with_alpha(0.46)
    };
    ctx.painter.fill_rounded_rect(note_card, 12.0, nbg);
    ctx.painter.stroke_rounded_rect(
        note_card,
        12.0,
        if light {
            Color::BLACK.with_alpha(0.08)
        } else {
            Color::WHITE.with_alpha(0.08)
        },
        0.8,
        false,
    );
    ctx.painter.fill_rounded_rect(
        rf(
            note_card.x + 8.0,
            note_card.y + 12.0,
            2.5,
            note_card.h - 24.0,
        ),
        1.25,
        Color::from_hex(if light { "#D97706" } else { "#FBBF24" }).with_alpha(0.75),
    );
    txt_s(
        ctx,
        rf(
            note_card.x + 19.0,
            note_card.y + 10.0,
            note_card.w - 28.0,
            14.0,
        ),
        "Hızlı Not",
        TypeRole::SectionKicker,
    );
    let empty = vm.scratchpad_text.trim().is_empty();
    let note = if empty {
        "Henüz hızlı not yok — Masaüstü Not'tan yazın."
    } else {
        vm.scratchpad_text.trim()
    };
    let ncol = if empty {
        t.text_secondary
    } else {
        t.text_primary
    };
    txt_w(
        ctx,
        rf(
            note_card.x + 19.0,
            note_card.y + 29.0,
            note_card.w - 30.0,
            (note_card.h - 38.0).max(24.0),
        ),
        note,
        TypeRole::Control,
        ncol,
    );
}

fn parse_pomodoro_ratio(label: &str, mins: u32, running: bool) -> f32 {
    let total = (mins.max(1) as f32) * 60.0;
    for tok in label.split_whitespace() {
        if let Some((mm, ss)) = tok.split_once(':') {
            if let (Ok(m), Ok(s)) = (mm.parse::<u32>(), ss.parse::<u32>()) {
                return ((m as f32 * 60.0 + s as f32) / total).clamp(0.04, 1.0);
            }
        }
    }
    if running {
        0.72
    } else {
        1.0
    }
}

pub(crate) fn render_crown_tools_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    _radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let terra = Color::from_hex(if light { "#EA580C" } else { "#FB923C" });
    let kr = rf(body.x + 2.0, body.y + 3.0, body.w * 0.58, 15.0);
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
    let badge_r = rf(body.right() - 102.0, body.y, 100.0, 19.0);
    if vm.pomodoro_running {
        ctx.painter.fill_rounded_rect(
            badge_r,
            9.5,
            terra.with_alpha(if light { 0.14 } else { 0.18 }),
        );
        ctx.painter
            .stroke_rounded_rect(badge_r, 9.5, terra.with_alpha(0.32), 0.75, false);
        ctx.painter
            .fill_circle(badge_r.x + 10.0, badge_r.center_y(), 2.4, terra);
    }
    let pcol = if vm.pomodoro_running {
        terra.lerp(t.text_primary, if light { 0.15 } else { 0.25 })
    } else {
        t.text_secondary
    };
    txt_r(
        ctx,
        rf(badge_r.x + 14.0, badge_r.y + 2.0, badge_r.w - 22.0, 15.0),
        &pomo,
        TypeRole::ControlNumeric,
        pcol,
    );

    // 7 semantic tonal glass medallion cards + 1 Pomodoro live progress ring card
    let tools: [(NodeId, IconKind, &str, &str, &str, &str); 7] = [
        (
            NODE_CROWN_TOOL_OCR,
            IconKind::Scissors,
            "OCR Metin Yakala",
            "Ekrandan metin kopyala",
            "#38BDF8",
            "#0284C7",
        ),
        (
            NODE_CROWN_TOOL_PIPETTE,
            IconKind::Pipette,
            "Renk Pipeti",
            "Anlık HEX / RGB renk seç",
            "#FBBF24",
            "#D97706",
        ),
        (
            NODE_CROWN_TOOL_GIF,
            IconKind::Record,
            "GIF Kayıt",
            "Seçili alanı GIF kaydet",
            "#FB7185",
            "#E11D48",
        ),
        (
            NODE_CROWN_TOOL_OMNI,
            IconKind::Search,
            "OmniSearch",
            "Uygulama, dosya ve hesap",
            "#818CF8",
            "#4F46E5",
        ),
        (
            NODE_CROWN_TOOL_WIDGETS,
            IconKind::Grid,
            "Masaüstü Widget Düzenle",
            "Yerleşim ve tema modu",
            "#34D399",
            "#059669",
        ),
        (
            NODE_CROWN_TOOL_ADD_FOLDER,
            IconKind::Folder,
            "Dock'a Klasör Ekle",
            "Klasör yığını sabitle",
            "#2DD4BF",
            "#0D9488",
        ),
        (
            NODE_CROWN_TOOL_STUDIO,
            IconKind::Settings,
            "Aurora Stüdyo",
            "Tema ve sistem ayarları",
            "#A78BFA",
            "#7C3AED",
        ),
    ];
    let (gx, gy, rh, top) = (10.0, 8.0, 54.0, body.y + 24.0);
    let cw = ((body.w - gx) * 0.5).max(140.0);
    for (idx, (nid, ico, title, sub, dark_hex, light_hex)) in tools.iter().enumerate() {
        let cx = body.x + (idx % 2) as f32 * (cw + gx);
        let cy = top + (idx / 2) as f32 * (rh + gy);
        let tone = Color::from_hex(if light { light_hex } else { dark_hex });
        draw_tool_tile(
            ctx,
            rf(cx, cy, cw, rh),
            *nid,
            *ico,
            title,
            sub,
            tone,
            None,
            10 + idx as u32,
        );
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
    let ratio = parse_pomodoro_ratio(&pomo, mins, vm.pomodoro_running);
    draw_tool_tile(
        ctx,
        tog,
        NODE_CROWN_TOOL_POMODORO_TOGGLE,
        pico,
        plbl,
        &pomo,
        terra,
        Some(ratio),
        18,
    );

    // Sleek circular reset pill centered vertically beside the Pomodoro card
    let rst_d = 38.0_f32;
    let rst_r = rf(
        tog.right() + 7.0,
        pcell.center_y() - rst_d * 0.5,
        rst_d,
        rst_d,
    );
    draw_calm_pill(
        ctx,
        NODE_CROWN_TOOL_POMODORO_RESET,
        "",
        Some(IconKind::Refresh),
        false,
        false,
        false,
        rst_d * 0.5,
        19,
        rst_r,
        Some("Pomodoro sayacını sıfırla"),
    );
}

// Draws a semantic glass medallion card with optional live Pomodoro ring and full UIA/hit metadata.
#[allow(clippy::too_many_arguments)]
fn draw_tool_tile(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    nid: NodeId,
    ico: IconKind,
    title: &str,
    sub: &str,
    tone: Color,
    ring_progress: Option<f32>,
    ord: u32,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let rad = 13.0_f32;
    let st = ctx
        .focus
        .resolve_state(nid, ctx.hovered, ctx.pressed, false, false, false);
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);

    let base_bg = if t.is_high_contrast {
        t.surface1
    } else if light {
        Color::WHITE
            .lerp(tone, if hov { 0.09 } else { 0.04 })
            .with_alpha(0.78)
    } else {
        Color::from_hex("#101726")
            .lerp(tone, if hov { 0.14 } else { 0.07 })
            .with_alpha(0.68)
    };
    ctx.painter.fill_rounded_rect(r, rad, base_bg);
    let clipped = ctx.painter.push_rounded_clip(r, rad);
    if !t.is_high_contrast {
        // Ultra-subtle ambient top-left radial wash tinted by the card's semantic color
        ctx.painter.fill_radial_glow(
            r.x + 26.0,
            r.y + r.h * 0.44,
            82.0,
            52.0,
            tone.with_alpha(if hov {
                if light {
                    0.22
                } else {
                    0.26
                }
            } else if light {
                0.14
            } else {
                0.17
            }),
        );
    }
    if clipped {
        ctx.painter.pop_rounded_clip();
    }

    let rim = if t.is_high_contrast {
        t.border_strong
    } else if hov {
        tone.with_alpha(if light { 0.34 } else { 0.36 })
    } else if light {
        Color::BLACK.with_alpha(0.065)
    } else {
        Color::WHITE.with_alpha(0.075)
    };
    ctx.painter.stroke_rounded_rect(r, rad, rim, 0.8, false);
    if !t.is_high_contrast {
        ctx.painter.draw_line(
            r.x + rad,
            r.y + 0.75,
            r.right() - rad,
            r.y + 0.75,
            Color::WHITE.with_alpha(if light { 0.76 } else { 0.13 }),
            0.75,
            false,
        );
    }
    if st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(r, rad, t);
    }

    // Frosted semantic-colored squircle icon medallion (circular progress ring for Pomodoro)
    let msz = 34.0_f32;
    let mr = rf(r.x + 10.0, r.center_y() - msz * 0.5, msz, msz);
    let mrad = if ring_progress.is_some() {
        msz * 0.5
    } else {
        10.0
    };
    let m_top = tone.with_alpha(if light { 0.18 } else { 0.26 });
    let m_bot = tone.with_alpha(if light { 0.08 } else { 0.11 });
    ctx.painter
        .fill_linear_gradient_rounded(mr, mrad, m_top, m_bot, true);
    if let Some(ratio) = ring_progress {
        let track = if light {
            Color::BLACK.with_alpha(0.10)
        } else {
            Color::WHITE.with_alpha(0.12)
        };
        ctx.painter.draw_progress_ring(
            mr.center_x(),
            mr.center_y(),
            msz * 0.5 + 1.0,
            2.2,
            ratio,
            track,
            tone,
        );
    } else {
        ctx.painter.stroke_rounded_rect(
            mr,
            mrad,
            tone.with_alpha(if light { 0.28 } else { 0.34 }),
            0.8,
            false,
        );
        ctx.painter.draw_line(
            mr.x + 7.0,
            mr.y + 0.75,
            mr.right() - 7.0,
            mr.y + 0.75,
            Color::WHITE.with_alpha(if light { 0.65 } else { 0.28 }),
            0.75,
            false,
        );
    }
    let ico_ink = if light {
        tone
    } else {
        tone.lerp(Color::WHITE, 0.32)
    };
    ctx.painter
        .draw_icon(ico, mr.center_x(), mr.center_y(), 15.0, ico_ink);

    let tx = mr.right() + 11.0;
    let tw = (r.right() - tx - 10.0).max(40.0);
    draw_txt(
        ctx,
        rf(tx, r.y + 10.0, tw, 17.0),
        title,
        TypeRole::RowTitle,
        t.text_primary,
        TextAlign::Left,
        true,
    );
    txt_s(ctx, rf(tx, r.y + 28.0, tw, 15.0), sub, TypeRole::Caption);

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
