//! Dedicated Pure Native Clipboard Vault & Live LAN QR AirDrop flyout (`FlyoutKind::ClipboardVault`).
//!
//! Styled to macOS Sequoia / visionOS popover craft: alabaster/obsidian crystal shell, recessed
//! segmented tab trough with pure-white elevated active pill in Light Mode, luminous frosted entry
//! cards, borderless hover washes, crisp white QR frame, and soft coral danger cues.

use aurora_core::{ClipboardVaultEntry, Color, ColorMode};
use aurora_design::{SurfaceRadii, ThemeSnapshot, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, FontFamily, HitAction, IconKind as I, LayoutFrameBuilder,
    LayoutNode, NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::UiAction;
use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::focus::FocusManager;
use crate::ime_input::ImeTextInput;
use crate::imm32::char_idx_to_utf16_offset;
use crate::snapshot::ShellViewModel;
use crate::surface_material::{
    draw_active_segment_pill, draw_icon_medallion, draw_popover_divider, draw_recessed_trough,
    paint_popover_shell, popover_card_fill, popover_danger_fill, popover_danger_ink,
    popover_hairline, popover_hover_fill, popover_trough_fill,
};
use crate::tray_popover::{pick, rf, PanelUi};

/// Canonical logical DIP size for `FlyoutKind::ClipboardVault`.
pub const CLIPBOARD_VAULT_SIZE_DIP: (f32, f32) = (384.0, 424.0);

pub const NODE_CLIP_TAB_VAULT: NodeId = NodeId(8_300);
pub const NODE_CLIP_TAB_LAN_QR: NodeId = NodeId(8_301);
pub const NODE_CLIP_SEARCH: NodeId = NodeId(8_302);
pub const NODE_CLIP_CLEAR_UNPINNED: NodeId = NodeId(8_303);
pub const NODE_CLIP_QR_PICK_FILE: NodeId = NodeId(8_310);
pub const NODE_CLIP_QR_COPY_URL: NodeId = NodeId(8_311);
pub const NODE_CLIP_QR_STOP: NodeId = NodeId(8_312);
/// Per-row stride of 4: `+0` copy row, `+1` toggle pin, `+2` delete entry.
pub const NODE_CLIP_ROW_BASE: u64 = 8_320;
const MAX_VISIBLE_ENTRIES: usize = 6;

/// Active tab inside [`FlyoutKind::ClipboardVault`](crate::FlyoutKind::ClipboardVault).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardTab {
    #[default]
    Vault,
    LanQr,
}

/// Interactive state for the dedicated Clipboard Vault & LAN QR flyout.
#[derive(Debug, Clone)]
pub struct ClipboardFlyoutState {
    pub active_tab: ClipboardTab,
    pub search: ImeTextInput,
    pub search_focused: bool,
}

impl Default for ClipboardFlyoutState {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardFlyoutState {
    pub fn new() -> Self {
        Self {
            active_tab: ClipboardTab::Vault,
            search: ImeTextInput::new("Panoda ara..."),
            search_focused: false,
        }
    }
    pub fn reset_for_open(&mut self) {
        self.active_tab = ClipboardTab::Vault;
        self.search.clear();
        self.search_focused = false;
    }
    pub fn has_text_focus(&self) -> bool {
        self.active_tab == ClipboardTab::Vault && self.search_focused
    }
    pub fn clear_text_focus(&mut self) {
        self.search_focused = false;
    }
    pub fn handle_char(&mut self, ch: char) -> bool {
        self.has_text_focus() && self.search.on_char(ch)
    }
    pub fn handle_key_down(&mut self, vk: u32, ctrl: bool) -> Option<UiAction> {
        if !self.has_text_focus() {
            return None;
        }
        if vk == 0x1B {
            self.clear_text_focus();
        } else {
            let _ = self.search.on_key_down(vk as u16, ctrl, false);
        }
        None
    }
    pub fn filtered_entries<'a>(
        &self,
        list: &'a [ClipboardVaultEntry],
    ) -> Vec<&'a ClipboardVaultEntry> {
        let q = aurora_core::normalize_tr(self.search.text.trim());
        list.iter()
            .filter(|e| {
                q.is_empty()
                    || aurora_core::normalize_tr(&e.preview_text).contains(&q)
                    || aurora_core::normalize_tr(&e.text_content).contains(&q)
                    || aurora_core::normalize_tr(&e.source_app).contains(&q)
            })
            .take(MAX_VISIBLE_ENTRIES)
            .collect()
    }
    pub fn handle_node_click(&mut self, nid: NodeId, vm: &ShellViewModel) -> Option<UiAction> {
        if nid == NODE_CLIP_TAB_VAULT {
            self.active_tab = ClipboardTab::Vault;
            return None;
        }
        if nid == NODE_CLIP_TAB_LAN_QR {
            self.active_tab = ClipboardTab::LanQr;
            self.search_focused = false;
            return None;
        }
        if nid == NODE_CLIP_SEARCH {
            self.active_tab = ClipboardTab::Vault;
            self.search_focused = true;
            return None;
        }
        self.search_focused = false;
        let end = NODE_CLIP_ROW_BASE + (MAX_VISIBLE_ENTRIES as u64) * 4;
        match nid {
            NODE_CLIP_CLEAR_UNPINNED => Some(UiAction::ClipboardClearUnpinned),
            NODE_CLIP_QR_PICK_FILE => Some(UiAction::StartQrSharePickFile),
            NODE_CLIP_QR_COPY_URL => Some(UiAction::CopyQrShareUrl),
            NODE_CLIP_QR_STOP => Some(UiAction::StopQrShare),
            NodeId(id) if (NODE_CLIP_ROW_BASE..end).contains(&id) => {
                let rel = id - NODE_CLIP_ROW_BASE;
                let list = self.filtered_entries(&vm.clipboard_entries);
                let e = list.get((rel / 4) as usize).copied()?;
                match rel % 4 {
                    0 => Some(UiAction::ClipboardCopyEntry { id: e.id }),
                    1 => Some(UiAction::ClipboardTogglePin { id: e.id }),
                    2 => Some(UiAction::ClipboardDeleteEntry { id: e.id }),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// Renders the dedicated `Pano Kasası` | `LAN QR Paylaşım` flyout panel.
// Entrypoint wires painter, state, view model, focus manager, and layout builder directly.
#[allow(clippy::too_many_arguments)]
pub fn render_clipboard_vault_panel(
    painter: &Painter<'_>,
    rect: RectF,
    state: &ClipboardFlyoutState,
    vm: &ShellViewModel,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let mut ctx = ControlCtx {
        painter,
        theme,
        dpi_scale,
        text_cache,
        frame: builder,
        focus,
        hovered,
        pressed,
        clip: Some(rect),
        z_index: 7,
    };
    render_clipboard_vault_ctx(&mut ctx, rect, state, vm);
}

pub(crate) fn render_clipboard_vault_ctx(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    state: &ClipboardFlyoutState,
    vm: &ShellViewModel,
) {
    let radii = SurfaceRadii::for_flyout();
    let t = ctx.theme;
    paint_popover_shell(ctx.painter, r, radii.outer, t, &vm.preferences, ctx.frame);
    let mut u = PanelUi(ctx);

    let qr = state.active_tab == ClipboardTab::LanQr;
    let (ico, title) = pick(qr, (I::Qr, "LAN QR Paylaşım"), (I::Clip, "Pano Kasası"));
    let badge = if qr {
        pick(vm.qr_share_active, "Canlı", "Hazır").into()
    } else {
        format!("{} kayıt", vm.clipboard_entries.len())
    };
    draw_icon_medallion(
        u.0.painter,
        r.x + 26.0,
        r.y + 22.0,
        24.0,
        7.0,
        ico,
        13.5,
        true,
        false,
        t.accent_primary,
        t,
    );
    u.tl(
        rf(r.x + 44.0, r.y + 11.0, r.w - 130.0, 22.0),
        title,
        R::SectionTitle,
        t.text_primary,
    );
    let br = rf(r.right() - 80.0, r.y + 11.0, 66.0, 22.0);
    let (b_fill, bcol) = if qr && vm.qr_share_active {
        (t.state_success.with_alpha(0.14), t.state_success)
    } else {
        (popover_trough_fill(t), t.text_secondary)
    };
    u.0.painter.fill_rounded_rect(br, 11.0, b_fill);
    u.0.painter
        .stroke_rounded_rect(br, 11.0, popover_hairline(t), 0.75, false);
    u.tc(br, &badge, R::ControlNumeric, bcol);

    draw_frosted_clip_tabs(&mut u, rf(r.x + 14.0, r.y + 42.0, r.w - 28.0, 30.0), qr);

    if qr {
        draw_lan_qr_tab(&mut u, r, vm);
    } else {
        draw_vault_tab(&mut u, r, state, vm);
    }
}

fn draw_frosted_clip_tabs(u: &mut PanelUi<'_, '_, '_>, r: RectF, qr_active: bool) {
    let t = u.0.theme;
    draw_recessed_trough(u.0.painter, r, r.h * 0.5, t);

    let inner = r.inset(3.0, 3.0);
    let sw = inner.w * 0.5;
    let rad = inner.h * 0.5;
    for (idx, (id, lbl, active)) in [
        (NODE_CLIP_TAB_VAULT, "Pano Kasası", !qr_active),
        (NODE_CLIP_TAB_LAN_QR, "LAN QR Paylaşım", qr_active),
    ]
    .iter()
    .enumerate()
    {
        let sr = rf(inner.x + idx as f32 * sw, inner.y, sw, inner.h);
        let ink = if *active {
            draw_active_segment_pill(u.0.painter, sr, rad, t)
        } else {
            if u.0.hovered == Some(*id) {
                u.0.painter
                    .fill_rounded_rect(sr, rad, popover_hover_fill(t, false));
            }
            t.text_secondary
        };
        u.tc(sr, lbl, pick(*active, R::RowTitle, R::Control), ink);
        let a11y = A11yNode::new(A11yRole::TabItem, *lbl, 0).with_state(A11yState {
            selected: *active,
            ..Default::default()
        });
        u.push(
            *id,
            accessible_hit_rect(sr),
            u.0.z_index,
            HitAction::Invoke(id.0),
            a11y,
            None,
        );
    }
}

fn draw_clip_pill_btn(
    u: &mut PanelUi<'_, '_, '_>,
    id: NodeId,
    r: RectF,
    lbl: &str,
    ico: I,
    focal: bool,
    danger_hover: bool,
) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let hov = u.0.hovered == Some(id);
    let prs = u.0.pressed == Some(id);
    let rad = r.h * 0.5;
    let (bg, bd, ink) = if danger_hover && (hov || prs) {
        (
            popover_danger_fill(t, prs),
            popover_danger_ink(t).with_alpha(0.28),
            popover_danger_ink(t),
        )
    } else if focal {
        (
            t.accent_primary.with_alpha(pick(
                prs,
                0.24,
                pick(hov, 0.19, if is_light { 0.12 } else { 0.16 }),
            )),
            t.accent_primary.with_alpha(0.32),
            t.text_primary,
        )
    } else {
        (
            if hov || prs {
                popover_hover_fill(t, prs)
            } else {
                popover_card_fill(t, false)
            },
            popover_hairline(t),
            pick(hov || prs, t.text_primary, t.text_secondary),
        )
    };
    u.0.painter.fill_rounded_rect(r, rad, bg);
    u.0.painter.stroke_rounded_rect(r, rad, bd, 0.75, false);
    let lw =
        u.0.painter
            .measure_text_width(lbl, 12.0, 500, FontFamily::Ui);
    let x0 = r.center_x() - (18.0 + lw) * 0.5;
    let ic_col = pick(focal, t.accent_primary, ink);
    u.ico(ico, x0 + 6.0, r.center_y(), 12.0, ic_col);
    u.tl(rf(x0 + 18.0, r.y, lw + 6.0, r.h), lbl, R::Control, ink);
    u.btn_node(id, accessible_hit_rect(r), lbl.into(), false, None);
}

fn draw_vault_tab(
    u: &mut PanelUi<'_, '_, '_>,
    r: RectF,
    st: &ClipboardFlyoutState,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let sr = rf(r.x + 14.0, r.y + 80.0, r.w - 28.0, 30.0);
    let rad = sr.h * 0.5;
    let sbg = if st.search_focused {
        popover_card_fill(t, true)
    } else {
        popover_trough_fill(t)
    };
    let sbd = pick(
        st.search_focused,
        t.accent_primary.with_alpha(0.48),
        popover_hairline(t),
    );
    u.0.painter.fill_rounded_rect(sr, rad, sbg);
    u.0.painter
        .stroke_rounded_rect(sr, rad, sbd, pick(st.search_focused, 1.0, 0.75), false);
    u.ico(I::Search, sr.x + 15.0, sr.center_y(), 12.5, t.text_muted);

    let text_r = rf(sr.x + 29.0, sr.y, (sr.w - 42.0).max(20.0), sr.h);
    let shown = st.search.display_text();
    let mut caret_x = text_r.x;
    if shown.is_empty() {
        u.tl(text_r, &st.search.placeholder, R::Control, t.text_muted);
    } else {
        if let Ok(shaped) = u.0.text_cache.get_or_shape(
            &u.0.painter.gpu.dwrite_factory,
            &shown,
            R::Control,
            text_r.w,
            text_r.h,
            u.0.dpi_scale,
            TextAlign::Left,
            true,
            false,
        ) {
            let caret_u16 = char_idx_to_utf16_offset(&st.search.text, st.search.caret)
                + st.search.composition.encode_utf16().count();
            if let Ok(cm) =
                TextLayoutCache::hit_test_text_position(&shaped.layout, caret_u16 as u32, false)
            {
                caret_x = text_r.x + cm.x;
            }
        }
        u.tl(text_r, &shown, R::Control, t.text_primary);
    }
    if st.search_focused {
        u.0.painter.fill_rounded_rect(
            rf(
                caret_x.clamp(text_r.x, text_r.right()),
                sr.center_y() - 7.5,
                1.5,
                15.0,
            ),
            0.75,
            t.accent_primary,
        );
    }
    let clip = u.0.clip;
    u.0.frame.push_node(LayoutNode {
        id: NODE_CLIP_SEARCH,
        bounds: sr,
        clip,
        z_index: u.0.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::TextInput(NODE_CLIP_SEARCH.0),
        a11y: A11yNode::new(A11yRole::TextEdit, "Panoda ara", 0)
            .with_value(st.search.text.clone())
            .with_state(A11yState {
                focused: st.search_focused,
                ..Default::default()
            }),
        tooltip: None,
    });

    let fy = r.bottom() - 44.0;
    let list = st.filtered_entries(&vm.clipboard_entries);
    if list.is_empty() {
        let empty = st.search.text.trim().is_empty();
        let msg = pick(
            empty,
            "Pano geçmişi boş — kopyaladığınız öğeler burada listelenir.",
            "Aramayla eşleşen pano kaydı bulunamadı.",
        );
        draw_icon_medallion(
            u.0.painter,
            r.center_x(),
            r.y + 188.0,
            34.0,
            10.0,
            I::Clip,
            16.0,
            false,
            false,
            t.text_muted,
            t,
        );
        u.tw(
            rf(r.x + 28.0, r.y + 214.0, r.w - 56.0, 40.0),
            msg,
            t.text_secondary,
        );
    } else {
        for (idx, entry) in list.iter().enumerate() {
            let y = r.y + 118.0 + idx as f32 * 46.0;
            if y + 42.0 > fy - 4.0 {
                break;
            }
            draw_vault_row(u, rf(r.x + 14.0, y, r.w - 28.0, 42.0), idx, entry);
        }
    }
    draw_popover_divider(
        u.0.painter,
        r.x + 14.0,
        fy,
        r.right() - 14.0,
        t,
        u.0.dpi_scale,
    );
    let clr = rf(r.x + 14.0, fy + 8.0, r.w - 28.0, 28.0);
    draw_clip_pill_btn(
        u,
        NODE_CLIP_CLEAR_UNPINNED,
        clr,
        "Sabitsizleri Temizle",
        I::Trash,
        false,
        true,
    );
}

fn draw_vault_row(u: &mut PanelUi<'_, '_, '_>, row: RectF, idx: usize, e: &ClipboardVaultEntry) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let b = NODE_CLIP_ROW_BASE + idx as u64 * 4;
    let (cid, pid, did) = (NodeId(b), NodeId(b + 1), NodeId(b + 2));
    let hov = u.0.hovered == Some(cid);
    let card_fill = if hov {
        popover_card_fill(t, true)
    } else if e.is_pinned {
        t.accent_primary
            .with_alpha(if is_light { 0.06 } else { 0.09 })
    } else {
        popover_card_fill(t, false)
    };
    let card_bd = if e.is_pinned {
        t.accent_primary
            .with_alpha(if is_light { 0.22 } else { 0.28 })
    } else {
        popover_hairline(t)
    };
    u.0.painter.fill_rounded_rect(row, 10.0, card_fill);
    u.0.painter
        .stroke_rounded_rect(row, 10.0, card_bd, 0.75, false);
    if e.is_pinned {
        u.0.painter.fill_rounded_rect(
            rf(row.x + 2.5, row.y + 9.0, 2.5, row.h - 18.0),
            1.25,
            t.accent_primary.with_alpha(0.85),
        );
    }

    let (prev, app_lbl, cat_lbl) = (
        single_line_preview(e),
        entry_app_label(e),
        entry_cat_label(e),
    );
    let (ico, col) = pick(
        e.is_pinned,
        (I::Pin, t.accent_primary),
        (I::Copy, t.text_secondary),
    );
    draw_icon_medallion(
        u.0.painter,
        row.x + 19.0,
        row.center_y(),
        22.0,
        6.5,
        ico,
        11.0,
        e.is_pinned,
        false,
        col,
        t,
    );
    u.tl(
        rf(row.x + 36.0, row.y + 4.0, row.w - 142.0, 18.0),
        &prev,
        R::RowTitle,
        t.text_primary,
    );
    u.tl(
        rf(row.x + 36.0, row.y + 22.0, row.w - 142.0, 15.0),
        app_lbl,
        R::Caption,
        t.text_secondary,
    );

    // Frosted category micro-badge (`Sabitli` / `Görsel` / `Metin`).
    let cat_col = if e.is_pinned {
        t.accent_primary
    } else if e.kind.eq_ignore_ascii_case("image") {
        if is_light {
            Color::from_hex("#7C3AED")
        } else {
            Color::from_hex("#A78BFA")
        }
    } else {
        t.text_secondary
    };
    let br = rf(row.right() - 102.0, row.center_y() - 9.0, 44.0, 18.0);
    u.0.painter.fill_rounded_rect(
        br,
        9.0,
        cat_col.with_alpha(if is_light { 0.10 } else { 0.14 }),
    );
    u.0.painter
        .stroke_rounded_rect(br, 9.0, popover_hairline(t), 0.65, false);
    u.tc(br, cat_lbl, R::MicroBadge, cat_col);

    let pr = rf(row.right() - 50.0, row.center_y() - 11.0, 22.0, 22.0);
    let dr = rf(row.right() - 26.0, row.center_y() - 11.0, 22.0, 22.0);
    let (ph, dh) = (u.0.hovered == Some(pid), u.0.hovered == Some(did));
    if ph {
        u.0.painter.fill_circle(
            pr.center_x(),
            pr.center_y(),
            11.0,
            popover_hover_fill(t, false),
        );
    }
    let danger_ink = popover_danger_ink(t);
    if dh {
        u.0.painter.fill_circle(
            dr.center_x(),
            dr.center_y(),
            11.0,
            popover_danger_fill(t, false),
        );
    }
    u.ico(
        I::Pin,
        pr.center_x(),
        pr.center_y(),
        11.0,
        pick(e.is_pinned, t.accent_primary, t.text_secondary),
    );
    u.ico(
        I::Trash,
        dr.center_x(),
        dr.center_y(),
        11.0,
        pick(dh, danger_ink, t.text_secondary),
    );

    let cr = rf(row.x, row.y, (row.w - 56.0).max(28.0), row.h);
    let ptip = pick(e.is_pinned, "Sabitlemeyi Kaldır", "Sabitle");
    let ca = A11yNode::new(A11yRole::Button, format!("Kopyala: {prev}"), 0);
    let pa = A11yNode::new(A11yRole::ToggleButton, "Sabitle", 0).with_state(A11yState {
        checked: e.is_pinned,
        ..Default::default()
    });
    let da = A11yNode::new(A11yRole::Button, "Kaydı sil", 0);
    u.push(
        cid,
        cr,
        6,
        HitAction::Invoke(cid.0),
        ca,
        Some("Tek tıkla panoya kopyala"),
    );
    u.push(
        pid,
        accessible_hit_rect(pr),
        8,
        HitAction::Toggle(pid.0),
        pa,
        Some(ptip),
    );
    u.push(
        did,
        accessible_hit_rect(dr),
        8,
        HitAction::Invoke(did.0),
        da,
        Some("Sil"),
    );
}

fn draw_lan_qr_tab(u: &mut PanelUi<'_, '_, '_>, r: RectF, vm: &ShellViewModel) {
    let t = u.0.theme;
    let need = vm.qr_share_size.saturating_mul(vm.qr_share_size);
    if vm.qr_share_active && vm.qr_share_size > 0 && vm.qr_share_matrix.len() >= need {
        let sz = 162.0_f32.min(r.w - 72.0);
        let qr_card = rf(
            r.center_x() - (sz + 14.0) * 0.5,
            r.y + 84.0,
            sz + 14.0,
            sz + 14.0,
        );
        u.0.painter.fill_rounded_rect(qr_card, 12.0, Color::WHITE);
        u.0.painter
            .stroke_rounded_rect(qr_card, 12.0, popover_hairline(t), 0.75, false);
        let qr = qr_card.inset(7.0, 7.0);
        let fg = Color::from_hex("#0F172A");
        u.0.painter
            .draw_qr_matrix(&vm.qr_share_matrix, vm.qr_share_size, qr, fg, Color::WHITE);
        let empty = vm.qr_share_file_name.trim().is_empty();
        let fnm = pick(empty, "Paylaşılan Dosya", &vm.qr_share_file_name);
        u.tc(
            rf(r.x + 16.0, qr_card.bottom() + 9.0, r.w - 32.0, 20.0),
            fnm,
            R::RowTitle,
            t.text_primary,
        );
        let ur = rf(r.x + 16.0, qr_card.bottom() + 31.0, r.w - 32.0, 26.0);
        u.0.painter
            .fill_rounded_rect(ur, 13.0, popover_trough_fill(t));
        u.0.painter
            .stroke_rounded_rect(ur, 13.0, popover_hairline(t), 0.75, false);
        u.tc(
            ur.inset(8.0, 0.0),
            &vm.qr_share_url,
            R::ControlNumeric,
            t.accent_primary,
        );
        let (by, hw) = (r.bottom() - 44.0, (r.w - 36.0) * 0.5);
        draw_clip_pill_btn(
            u,
            NODE_CLIP_QR_COPY_URL,
            rf(r.x + 14.0, by, hw, 30.0),
            "Linki Kopyala",
            I::Copy,
            true,
            false,
        );
        draw_clip_pill_btn(
            u,
            NODE_CLIP_QR_STOP,
            rf(r.x + 22.0 + hw, by, hw, 30.0),
            "Durdur",
            I::Close,
            false,
            true,
        );
        return;
    }
    let card = rf(r.x + 16.0, r.y + 92.0, r.w - 32.0, 224.0);
    u.0.painter
        .fill_rounded_rect(card, 14.0, popover_card_fill(t, false));
    u.0.painter
        .stroke_rounded_rect(card, 14.0, popover_hairline(t), 0.75, false);
    u.0.painter.fill_radial_glow(
        card.center_x(),
        card.y + 58.0,
        46.0,
        46.0,
        t.accent_primary.with_alpha(0.14),
    );
    u.ico(
        I::Qr,
        card.center_x(),
        card.y + 58.0,
        36.0,
        t.accent_primary,
    );
    let tr = rf(card.x + 16.0, card.y + 96.0, card.w - 32.0, 22.0);
    u.tc(
        tr,
        "Yerel Ağda Anında QR Paylaşım",
        R::RowTitle,
        t.text_primary,
    );
    let dr = rf(card.x + 20.0, card.y + 122.0, card.w - 40.0, 56.0);
    let desc = "Bir dosya seçin; telefon kameranızla QR kodu okutup aynı Wi-Fi üzerinden doğrudan indirin.";
    u.tw(dr, desc, t.text_secondary);
    let pr = rf(r.x + 16.0, r.bottom() - 48.0, r.w - 32.0, 34.0);
    draw_clip_pill_btn(
        u,
        NODE_CLIP_QR_PICK_FILE,
        pr,
        "Dosya Seç & QR Paylaş",
        I::Qr,
        true,
        false,
    );
}

fn single_line_preview(e: &ClipboardVaultEntry) -> String {
    let raw = if !e.preview_text.trim().is_empty() {
        e.preview_text.as_str()
    } else if !e.text_content.trim().is_empty() {
        e.text_content.as_str()
    } else {
        pick(
            e.kind.eq_ignore_ascii_case("image"),
            "[Görsel]",
            "(Boş kayıt)",
        )
    };
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn entry_app_label(e: &ClipboardVaultEntry) -> &str {
    pick(e.source_app.trim().is_empty(), "Pano", e.source_app.trim())
}

fn entry_cat_label(e: &ClipboardVaultEntry) -> &'static str {
    if e.is_pinned {
        "Sabitli"
    } else if e.kind.eq_ignore_ascii_case("image") {
        "Görsel"
    } else {
        "Metin"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vm_with_clipboard() -> ShellViewModel {
        ShellViewModel {
            clipboard_entries: vec![
                ClipboardVaultEntry {
                    id: 101,
                    kind: "text".into(),
                    text_content: "İstanbul geliştirme notu".into(),
                    preview_text: "İstanbul geliştirme notu".into(),
                    image_path: None,
                    thumb_base64: None,
                    image_width: 0,
                    image_height: 0,
                    source_app: "VS Code".into(),
                    is_pinned: true,
                    last_copied_utc: "2026-12-28T10:00:00Z".into(),
                },
                ClipboardVaultEntry {
                    id: 102,
                    kind: "text".into(),
                    text_content: "cargo test --workspace".into(),
                    preview_text: "cargo test --workspace".into(),
                    image_path: None,
                    thumb_base64: None,
                    image_width: 0,
                    image_height: 0,
                    source_app: "Windows Terminal".into(),
                    is_pinned: false,
                    last_copied_utc: "2026-12-28T10:05:00Z".into(),
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn clipboard_state_filters_turkish_and_emits_crud_and_qr_actions() {
        let vm = sample_vm_with_clipboard();
        let mut st = ClipboardFlyoutState::new();
        assert_eq!(st.filtered_entries(&vm.clipboard_entries).len(), 2);

        assert_eq!(st.handle_node_click(NODE_CLIP_SEARCH, &vm), None);
        assert!(st.has_text_focus());
        for ch in "istanbul".chars() {
            assert!(st.handle_char(ch));
        }
        let filtered = st.filtered_entries(&vm.clipboard_entries);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, 101);

        assert_eq!(
            st.handle_node_click(NodeId(NODE_CLIP_ROW_BASE), &vm),
            Some(UiAction::ClipboardCopyEntry { id: 101 })
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CLIP_ROW_BASE + 1), &vm),
            Some(UiAction::ClipboardTogglePin { id: 101 })
        );
        assert_eq!(
            st.handle_node_click(NodeId(NODE_CLIP_ROW_BASE + 2), &vm),
            Some(UiAction::ClipboardDeleteEntry { id: 101 })
        );
        assert_eq!(
            st.handle_node_click(NODE_CLIP_CLEAR_UNPINNED, &vm),
            Some(UiAction::ClipboardClearUnpinned)
        );

        assert_eq!(st.handle_node_click(NODE_CLIP_TAB_LAN_QR, &vm), None);
        assert_eq!(st.active_tab, ClipboardTab::LanQr);
        assert!(!st.has_text_focus());
        assert_eq!(
            st.handle_node_click(NODE_CLIP_QR_PICK_FILE, &vm),
            Some(UiAction::StartQrSharePickFile)
        );
        assert_eq!(
            st.handle_node_click(NODE_CLIP_QR_COPY_URL, &vm),
            Some(UiAction::CopyQrShareUrl)
        );
        assert_eq!(
            st.handle_node_click(NODE_CLIP_QR_STOP, &vm),
            Some(UiAction::StopQrShare)
        );
    }
}
