//! Expanded Dynamic Island Tab 4 (`Telemetri` — live sparklines, Top Processes, and
//! Notification History with Clear All & per-app Mute) plus canonical [`crown_node_action`].

use aurora_core::{Color, ColorMode, SnipMode};
use aurora_design::{InteractionState, SurfaceRadii, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::actions::{FlyoutTarget, QuickControlKind, UiAction};
use crate::control_center_widgets::app_monogram_color;
use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::crown::{CrownState, CrownTab};
use crate::crown_hit::crown_drop_node_action;
use crate::crown_tabs::{
    NODE_CROWN_CLIP_CLEAR, NODE_CROWN_CLIP_COPY_BASE, NODE_CROWN_CLIP_DEL_BASE,
    NODE_CROWN_CLIP_PIN_BASE, NODE_CROWN_OPEN_CLIPBOARD, NODE_CROWN_QR_COPY, NODE_CROWN_QR_PICK,
    NODE_CROWN_QR_STOP, NODE_CROWN_TOOL_ADD_FOLDER, NODE_CROWN_TOOL_GIF, NODE_CROWN_TOOL_OCR,
    NODE_CROWN_TOOL_OMNI, NODE_CROWN_TOOL_PIPETTE, NODE_CROWN_TOOL_POMODORO_RESET,
    NODE_CROWN_TOOL_POMODORO_TOGGLE, NODE_CROWN_TOOL_STUDIO, NODE_CROWN_TOOL_WIDGETS,
};
use crate::snapshot::ShellViewModel;

/// Base [`NodeId`] for the 4-tab bar (`5_010..=5_013`).
pub const NODE_CROWN_TAB_BASE: u64 = 5_010;
/// Telemetry Notification History controls (`5_601..5_640`).
pub const NODE_CROWN_NOTIF_CLEAR: NodeId = NodeId(5_601);
pub const NODE_CROWN_NOTIF_OPEN_BASE: u64 = 5_610;
pub const NODE_CROWN_NOTIF_MUTE_BASE: u64 = 5_620;
pub const NODE_CROWN_NOTIF_DISMISS_BASE: u64 = 5_630;

/// Renders Tab 4 (`Telemetri`): Swiss-instrument sparkline tiles with radial corner glows,
/// micro grid dots, glowing live endpoint dots, proportional Top Processes bars, and elevated
/// Notification History cards on right.
pub(crate) fn render_crown_telemetry_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body_r: RectF,
    _radii: SurfaceRadii,
    vm: &ShellViewModel,
    state: &CrownState,
) {
    let theme = ctx.theme;
    let light = theme.color_mode == ColorMode::Light;
    let dpi = ctx.dpi_scale;
    let mid_x = body_r.center_x();
    ctx.painter.draw_hairline_divider(
        mid_x,
        body_r.y + 4.0,
        mid_x,
        body_r.bottom() - 4.0,
        theme,
        dpi,
    );

    // ── Left Column: Swiss-Instrument Sparklines + Proportional Top Processes ──────────────
    let lx = body_r.x + 2.0;
    let lw = (mid_x - lx - 14.0).max(160.0);
    ctx.painter.draw_text_role(
        "Canlı Sistem Telemetrisi",
        RectF::new(lx, body_r.y + 2.0, lw, 15.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        ctx.text_cache,
    );

    let m = &vm.metrics;
    let cpu_s = spark_series(&state.cpu_history, m.cpu_percent, 0.72);
    let ram_s = spark_series(&state.ram_history, m.ram_percent, 0.88);
    let net_total = m.net_down_mbps + m.net_up_mbps;
    let net_s = spark_series(&state.net_history, net_total.max(1.0), 0.64);
    let gpu_est = (m.cpu_percent * 0.65).clamp(4.0, 100.0);
    let gpu_s = spark_series(&[], gpu_est, 0.78);

    let c_sky = Color::from_hex(if light { "#0284C7" } else { "#38BDF8" });
    let c_emerald = Color::from_hex(if light { "#059669" } else { "#34D399" });
    let c_violet = Color::from_hex(if light { "#7C3AED" } else { "#A78BFA" });
    let c_amber = Color::from_hex(if light { "#D97706" } else { "#FBBF24" });

    let cards = [
        ("CPU", format!("{:.0}%", m.cpu_percent), &cpu_s, c_sky),
        (
            "RAM",
            format!("{:.0}% · {:.1}G", m.ram_percent, m.ram_used_gb),
            &ram_s,
            c_emerald,
        ),
        (
            if m.battery_present { "PİL" } else { "GPU" },
            if m.battery_present {
                format!("{}%", m.battery_percent)
            } else {
                format!("{gpu_est:.0}%")
            },
            &gpu_s,
            c_violet,
        ),
        (
            "AĞ",
            format!("↓{:.1} ↑{:.1}", m.net_down_mbps, m.net_up_mbps),
            &net_s,
            c_amber,
        ),
    ];

    let cw = (lw - 8.0) * 0.5;
    let ch = 64.0;
    for (idx, (kicker, val, series, col)) in cards.iter().enumerate() {
        let col_i = idx % 2;
        let row_i = idx / 2;
        let cr = RectF::new(
            lx + col_i as f32 * (cw + 8.0),
            body_r.y + 22.0 + row_i as f32 * (ch + 8.0),
            cw,
            ch,
        );
        let card_bg = if light {
            Color::WHITE.with_alpha(0.72)
        } else {
            Color::from_hex("#0D1525").with_alpha(0.72)
        };
        ctx.painter.fill_rounded_rect(cr, 12.0, card_bg);
        let clipped = ctx.painter.push_rounded_clip(cr, 12.0);
        if !theme.is_high_contrast {
            // Subtle semantic radial corner glow + micro instrument grid dots
            ctx.painter.fill_radial_glow(
                cr.x + 18.0,
                cr.y + 12.0,
                cr.w * 0.65,
                cr.h * 0.78,
                col.with_alpha(if light { 0.14 } else { 0.16 }),
            );
            ctx.painter.fill_radial_glow(
                cr.right() - 10.0,
                cr.bottom() - 12.0,
                38.0,
                28.0,
                col.with_alpha(if light { 0.08 } else { 0.10 }),
            );
        }
        let sp_r = RectF::new(cr.x + 6.0, cr.y + 24.0, cr.w - 14.0, cr.h - 29.0);
        let dot_col = if light {
            Color::BLACK.with_alpha(0.08)
        } else {
            Color::WHITE.with_alpha(0.09)
        };
        for gy in 0..3 {
            for gx in 0..7 {
                let dx = sp_r.x + (gx as f32 / 6.0) * sp_r.w;
                let dy = sp_r.y + (gy as f32 / 2.0) * (sp_r.h - 4.0) + 2.0;
                ctx.painter.fill_circle(dx, dy, 0.85, dot_col);
            }
        }
        ctx.painter.draw_sparkline(series, sp_r, *col, 0.30);
        // Luminous live endpoint dot at the rightmost data sample
        if let Some(&last_v) = series.last() {
            let max_v = series.iter().copied().fold(10.0f32, f32::max).max(1.0);
            let norm = (last_v / max_v).clamp(0.0, 1.0);
            let ex = sp_r.right();
            let ey = sp_r.bottom() - norm * (sp_r.h - 4.0) - 2.0;
            ctx.painter
                .fill_radial_glow(ex, ey, 6.5, 6.5, col.with_alpha(0.45));
            ctx.painter
                .fill_circle(ex, ey, 2.5, col.lerp(Color::WHITE, 0.45));
            ctx.painter.fill_circle(ex, ey, 1.1, Color::WHITE);
        }
        if clipped {
            ctx.painter.pop_rounded_clip();
        }
        ctx.painter.stroke_rounded_rect(
            cr,
            12.0,
            if light {
                Color::BLACK.with_alpha(0.07)
            } else {
                col.with_alpha(0.18)
            },
            0.8,
            false,
        );
        if !theme.is_high_contrast {
            ctx.painter.draw_line(
                cr.x + 12.0,
                cr.y + 0.75,
                cr.right() - 12.0,
                cr.y + 0.75,
                Color::WHITE.with_alpha(if light { 0.78 } else { 0.14 }),
                0.75,
                false,
            );
        }

        ctx.painter.fill_circle(cr.x + 11.0, cr.y + 12.0, 2.3, *col);
        ctx.painter.draw_text_role(
            kicker,
            RectF::new(cr.x + 18.0, cr.y + 5.0, 34.0, 15.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            val,
            RectF::new(cr.x + 42.0, cr.y + 4.0, (cr.w - 50.0).max(40.0), 16.0),
            TypeRole::ControlNumeric,
            theme.text_primary,
            TextAlign::Right,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
    }

    let proc_div_y = body_r.y + 168.0;
    ctx.painter
        .draw_hairline_divider(lx, proc_div_y, lx + lw, proc_div_y, theme, dpi);
    ctx.painter.draw_text_role(
        "En Çok Bellek Kullananlar",
        RectF::new(lx, proc_div_y + 7.0, lw, 15.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        ctx.text_cache,
    );

    if m.top_processes.is_empty() {
        ctx.painter.draw_text_role(
            "Süreç verisi bekleniyor...",
            RectF::new(lx, proc_div_y + 28.0, lw, 16.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
    } else {
        let max_mb = m
            .top_processes
            .iter()
            .take(3)
            .map(|p| p.memory_mb)
            .max()
            .unwrap_or(1024);
        let scale_mb = (max_mb as f32 * 1.38).max(1024.0);
        for (i, proc_info) in m.top_processes.iter().take(3).enumerate() {
            let py = proc_div_y + 26.0 + i as f32 * 27.0;
            let row = RectF::new(lx, py, lw, 23.0);
            ctx.painter.fill_rounded_rect(
                row,
                7.0,
                if light {
                    Color::BLACK.with_alpha(0.035)
                } else {
                    Color::WHITE.with_alpha(0.04)
                },
            );
            let frac = (proc_info.memory_mb as f32 / scale_mb).clamp(0.10, 1.0);
            let bar_w = (row.w - 4.0) * frac;
            let bar_r = RectF::new(row.x + 2.0, row.y + 2.0, bar_w, row.h - 4.0);
            ctx.painter.fill_linear_gradient_rounded(
                bar_r,
                5.5,
                c_emerald.with_alpha(if light { 0.16 } else { 0.18 }),
                c_sky.with_alpha(if light { 0.22 } else { 0.26 }),
                false,
            );
            ctx.painter.fill_rounded_rect(
                RectF::new(row.x + 3.0, row.bottom() - 2.4, bar_w.max(8.0), 1.8),
                0.9,
                c_emerald.lerp(c_sky, 0.5).with_alpha(0.75),
            );
            ctx.painter
                .fill_circle(row.x + 11.0, row.center_y(), 2.5, c_emerald);
            ctx.painter.draw_text_role(
                &proc_info.name,
                RectF::new(row.x + 20.0, row.y + 3.0, lw - 96.0, 17.0),
                TypeRole::Control,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                dpi,
                ctx.text_cache,
            );
            ctx.painter.draw_text_role(
                &format!("{} MB", proc_info.memory_mb),
                RectF::new(row.right() - 74.0, row.y + 3.0, 66.0, 17.0),
                TypeRole::ControlNumeric,
                theme.text_primary,
                TextAlign::Right,
                true,
                false,
                dpi,
                ctx.text_cache,
            );
        }
    }

    // ── Right Column: Elevated Notification Cards + Quiet Ghost Micro-Pills ────────────────
    let rx = mid_x + 14.0;
    let rw = (body_r.right() - 2.0 - rx).max(160.0);
    let hdr = format!("Bildirimler ({})", vm.notifications.len());
    ctx.painter.draw_text_role(
        &hdr,
        RectF::new(rx, body_r.y + 4.0, rw - 82.0, 16.0),
        TypeRole::SectionKicker,
        theme.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        ctx.text_cache,
    );
    draw_quiet_ghost_pill(
        ctx,
        NODE_CROWN_NOTIF_CLEAR,
        "Temizle",
        None,
        false,
        false,
        RectF::new(rx + rw - 68.0, body_r.y, 68.0, 22.0),
        30,
        "Tüm bildirimleri temizle",
    );

    let list_y = body_r.y + 28.0;
    if vm.notifications.is_empty() {
        ctx.painter.draw_icon(
            IconKind::Bell,
            rx + rw * 0.5,
            list_y + 62.0,
            22.0,
            theme.text_secondary,
        );
        ctx.painter.draw_text_role(
            "Yeni bildirim yok",
            RectF::new(rx, list_y + 82.0, rw, 18.0),
            TypeRole::Control,
            theme.text_primary,
            TextAlign::Center,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
        ctx.painter.draw_text_role(
            "Gelen Windows bildirimleri burada saklanır",
            RectF::new(rx, list_y + 100.0, rw, 16.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
        return;
    }

    for (i, n) in vm.notifications.iter().take(4).enumerate() {
        let y = list_y + i as f32 * 58.0;
        let card = RectF::new(rx, y, rw, 52.0);
        let open_id = NodeId(NODE_CROWN_NOTIF_OPEN_BASE + i as u64);
        let st = ctx
            .focus
            .resolve_state(open_id, ctx.hovered, ctx.pressed, false, false, false);
        let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let app_col = app_monogram_color(&n.app_name, theme);
        let cbg = if hov {
            theme.control_hover
        } else if light {
            Color::WHITE.with_alpha(0.72)
        } else {
            Color::from_hex("#11192A").with_alpha(0.66)
        };
        ctx.painter.fill_rounded_rect(card, 12.0, cbg);
        ctx.painter.stroke_rounded_rect(
            card,
            12.0,
            if light {
                Color::BLACK.with_alpha(0.07)
            } else {
                Color::WHITE.with_alpha(0.08)
            },
            0.8,
            false,
        );
        if !theme.is_high_contrast {
            ctx.painter.draw_line(
                card.x + 12.0,
                card.y + 0.75,
                card.right() - 12.0,
                card.y + 0.75,
                Color::WHITE.with_alpha(if light { 0.76 } else { 0.12 }),
                0.75,
                false,
            );
        }
        ctx.painter.fill_rounded_rect(
            RectF::new(card.x + 6.0, card.y + 10.0, 2.6, card.h - 20.0),
            1.3,
            app_col.with_alpha(0.85),
        );
        if st.shows_focus_ring() {
            ctx.painter.draw_focus_ring(card, 12.0, theme);
        }

        let app_hdr = if n.title.trim().is_empty() {
            n.app_name.clone()
        } else {
            format!("{} · {}", n.app_name.trim(), n.title.trim())
        };
        let tw = (card.w - 76.0).max(60.0);
        ctx.painter.draw_text_role(
            &app_hdr,
            RectF::new(card.x + 15.0, card.y + 7.0, tw, 17.0),
            TypeRole::RowTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
        let body_txt = if n.body.trim().is_empty() {
            "Bildirimi açmak için tıkla"
        } else {
            n.body.trim()
        };
        ctx.painter.draw_text_role(
            body_txt,
            RectF::new(card.x + 15.0, card.y + 26.0, tw, 19.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
        ctx.frame.push_node(LayoutNode {
            id: open_id,
            bounds: RectF::new(card.x, card.y, (card.w - 56.0).max(40.0), card.h),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: Some(32 + i as u32 * 3),
            action: HitAction::Invoke(open_id.0),
            a11y: A11yNode::new(A11yRole::Button, app_hdr, 0).with_state(A11yState {
                focused: ctx.focus.focused() == Some(open_id),
                ..Default::default()
            }),
            tooltip: Some("Bildirimi aç".into()),
        });

        let muted = vm.is_notification_app_muted(&n.app_name);
        let mute_id = NodeId(NODE_CROWN_NOTIF_MUTE_BASE + i as u64);
        draw_quiet_ghost_pill(
            ctx,
            mute_id,
            "",
            Some(if muted {
                IconKind::Mute
            } else {
                IconKind::Bell
            }),
            muted,
            false,
            RectF::new(card.right() - 51.0, card.center_y() - 11.0, 22.0, 22.0),
            33 + i as u32 * 3,
            "Uygulama bildirimlerini sessize al",
        );

        let dis_id = NodeId(NODE_CROWN_NOTIF_DISMISS_BASE + i as u64);
        draw_quiet_ghost_pill(
            ctx,
            dis_id,
            "",
            Some(IconKind::Close),
            false,
            true,
            RectF::new(card.right() - 26.0, card.center_y() - 11.0, 22.0, 22.0),
            34 + i as u32 * 3,
            "Bildirimi kapat",
        );
    }
}

// Draws compact ghost pill actions inside Telemetry notification rows with hover/focus states.
#[allow(clippy::too_many_arguments)]
fn draw_quiet_ghost_pill(
    ctx: &mut ControlCtx<'_, '_>,
    id: NodeId,
    lbl: &str,
    ico: Option<IconKind>,
    selected: bool,
    danger_hover: bool,
    r: RectF,
    ord: u32,
    tip: &str,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let st = ctx
        .focus
        .resolve_state(id, ctx.hovered, ctx.pressed, selected, false, false);
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    let rad = r.h * 0.5;
    let fill = if selected {
        t.accent_primary.with_alpha(if light { 0.16 } else { 0.24 })
    } else if hov && danger_hover {
        Color::from_hex("#F43F5E").with_alpha(0.18)
    } else if hov {
        if light {
            Color::BLACK.with_alpha(0.08)
        } else {
            Color::WHITE.with_alpha(0.11)
        }
    } else if light {
        Color::BLACK.with_alpha(0.035)
    } else {
        Color::WHITE.with_alpha(0.05)
    };
    ctx.painter.fill_rounded_rect(r, rad, fill);
    ctx.painter.stroke_rounded_rect(
        r,
        rad,
        if selected {
            t.accent_primary.with_alpha(0.36)
        } else if light {
            Color::BLACK.with_alpha(0.08)
        } else {
            Color::WHITE.with_alpha(0.09)
        },
        0.7,
        false,
    );
    let ink = if selected {
        t.accent_primary
    } else if hov && danger_hover {
        Color::from_hex("#FDA4AF")
    } else if hov {
        t.text_primary
    } else {
        t.text_secondary
    };
    if let Some(icon) = ico {
        ctx.painter
            .draw_icon(icon, r.center_x(), r.center_y(), 12.0, ink);
    } else {
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            lbl,
            r.inset(4.0, 0.0),
            TypeRole::ChipSecondary,
            ink,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
    }
    let act = if selected {
        HitAction::Toggle(id.0)
    } else {
        HitAction::Invoke(id.0)
    };
    ctx.frame.push_node(LayoutNode {
        id,
        bounds: accessible_hit_rect(r),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(ord),
        action: act,
        a11y: A11yNode::new(A11yRole::Button, if lbl.is_empty() { tip } else { lbl }, 0)
            .with_state(A11yState {
                selected,
                focused: ctx.focus.focused() == Some(id),
                ..Default::default()
            }),
        tooltip: Some(tip.into()),
    });
}

fn spark_series(hist: &[f32], current: f32, floor_ratio: f32) -> Vec<f32> {
    if hist.len() >= 4 {
        return hist.to_vec();
    }
    let cur = current.max(1.0);
    let base = (cur * floor_ratio).max(1.0);
    [0.72, 0.85, 0.78, 0.92, 0.88, 0.96, 0.91, 1.0]
        .iter()
        .map(|k| base + (cur - base) * *k)
        .collect()
}

/// Maps any clicked [`NodeId`] inside the 4-Tab Dynamic Island to its strongly-typed [`UiAction`].
pub fn crown_node_action(nid: NodeId, vm: &ShellViewModel) -> Option<UiAction> {
    match nid.0 {
        5_000 => Some(UiAction::ToggleIslandExpanded),
        id if (NODE_CROWN_TAB_BASE..NODE_CROWN_TAB_BASE + 4).contains(&id) => {
            let tab = CrownTab::from_index((id - NODE_CROWN_TAB_BASE) as usize)?;
            Some(UiAction::SwitchCrownTab(tab))
        }
        5_101 => Some(UiAction::MediaPrevious),
        5_102 => Some(UiAction::MediaPlayPause),
        5_103 => Some(UiAction::MediaNext),
        5_110 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::Wifi,
        }),
        5_111 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::Bluetooth,
        }),
        5_112 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::FocusMode,
        }),
        5_113 => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::KeepAwake,
        }),
        id if (5_300..5_306).contains(&id) && (id - 5_300) % 2 == 0 => {
            let idx = ((id - 5_300) / 2) as usize;
            let sess = vm.audio.app_sessions.get(idx)?;
            Some(UiAction::ToggleAppAudioMute {
                pid: sess.process_id,
            })
        }
        id if id == NODE_CROWN_CLIP_CLEAR.0 => Some(UiAction::ClipboardClearUnpinned),
        id if id == NODE_CROWN_OPEN_CLIPBOARD.0 => Some(UiAction::OpenFlyout {
            target: FlyoutTarget::ClipboardVault,
            anchor: None,
        }),
        id if (NODE_CROWN_CLIP_COPY_BASE..NODE_CROWN_CLIP_COPY_BASE + 5).contains(&id) => {
            let e = vm
                .clipboard_entries
                .get((id - NODE_CROWN_CLIP_COPY_BASE) as usize)?;
            Some(UiAction::ClipboardCopyEntry { id: e.id })
        }
        id if (NODE_CROWN_CLIP_PIN_BASE..NODE_CROWN_CLIP_PIN_BASE + 5).contains(&id) => {
            let e = vm
                .clipboard_entries
                .get((id - NODE_CROWN_CLIP_PIN_BASE) as usize)?;
            Some(UiAction::ClipboardTogglePin { id: e.id })
        }
        id if (NODE_CROWN_CLIP_DEL_BASE..NODE_CROWN_CLIP_DEL_BASE + 5).contains(&id) => {
            let e = vm
                .clipboard_entries
                .get((id - NODE_CROWN_CLIP_DEL_BASE) as usize)?;
            Some(UiAction::ClipboardDeleteEntry { id: e.id })
        }
        id if id == NODE_CROWN_QR_PICK.0 => Some(UiAction::StartQrSharePickFile),
        id if id == NODE_CROWN_QR_COPY.0 => Some(UiAction::CopyQrShareUrl),
        id if id == NODE_CROWN_QR_STOP.0 => Some(UiAction::StopQrShare),
        id if id == NODE_CROWN_TOOL_OCR.0 => Some(UiAction::StartSnipTool(SnipMode::Ocr)),
        id if id == NODE_CROWN_TOOL_PIPETTE.0 => {
            Some(UiAction::StartSnipTool(SnipMode::Eyedropper))
        }
        id if id == NODE_CROWN_TOOL_GIF.0 => Some(UiAction::StartSnipTool(SnipMode::GifRegion)),
        id if id == NODE_CROWN_TOOL_OMNI.0 => Some(UiAction::ToggleStartLauncher),
        id if id == NODE_CROWN_TOOL_WIDGETS.0 => Some(UiAction::ToggleDesktopWidgetsEdit),
        id if id == NODE_CROWN_TOOL_ADD_FOLDER.0 => Some(UiAction::AddDockFolder),
        id if id == NODE_CROWN_TOOL_STUDIO.0 => Some(UiAction::OpenSettingsStudio {
            initial_section: None,
        }),
        id if id == NODE_CROWN_TOOL_POMODORO_TOGGLE.0 => Some(UiAction::PomodoroToggle),
        id if id == NODE_CROWN_TOOL_POMODORO_RESET.0 => Some(UiAction::PomodoroReset),
        id if id == NODE_CROWN_NOTIF_CLEAR.0 => Some(UiAction::ClearAllNotifications),
        id if (NODE_CROWN_NOTIF_OPEN_BASE..NODE_CROWN_NOTIF_OPEN_BASE + 4).contains(&id) => {
            let n = vm
                .notifications
                .get((id - NODE_CROWN_NOTIF_OPEN_BASE) as usize)?;
            Some(UiAction::ActivateNotification {
                notification_id: n.notification_id,
            })
        }
        id if (NODE_CROWN_NOTIF_MUTE_BASE..NODE_CROWN_NOTIF_MUTE_BASE + 4).contains(&id) => {
            let n = vm
                .notifications
                .get((id - NODE_CROWN_NOTIF_MUTE_BASE) as usize)?;
            Some(UiAction::ToggleNotificationAppMute {
                app_name: n.app_name.clone(),
            })
        }
        id if (NODE_CROWN_NOTIF_DISMISS_BASE..NODE_CROWN_NOTIF_DISMISS_BASE + 4).contains(&id) => {
            let n = vm
                .notifications
                .get((id - NODE_CROWN_NOTIF_DISMISS_BASE) as usize)?;
            Some(UiAction::DismissNotification {
                notification_id: n.notification_id,
            })
        }
        _ => crown_drop_node_action(nid, vm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crown::render_crown;
    use crate::focus::FocusManager;
    use aurora_core::{
        ClipboardVaultEntry, ExternalMonitorBrightness, PerAppAudioSession,
        SystemToastNotification, TopProcessInfo,
    };
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{render_offscreen_to_png, GpuContext, TextLayoutCache};

    #[test]
    fn crown_4_tabs_action_map_covers_tabs_clipboard_qr_tools_and_telemetry() {
        let mut vm = ShellViewModel::default();
        vm.clipboard_entries.push(ClipboardVaultEntry {
            id: 42,
            kind: "text".into(),
            text_content: "Merhaba Türkiye".into(),
            preview_text: "Merhaba Türkiye".into(),
            image_path: None,
            thumb_base64: None,
            image_width: 0,
            image_height: 0,
            source_app: "Notepad".into(),
            is_pinned: false,
            last_copied_utc: "2026-12-28T17:00:00Z".into(),
        });
        vm.notifications.push(SystemToastNotification {
            notification_id: 99,
            app_name: "Teams".into(),
            title: "Standup".into(),
            body: "5 dk kaldı".into(),
            arrived_at_utc: "2026-12-28T17:00:00Z".into(),
            primary_id: String::new(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        });

        assert_eq!(
            crown_node_action(NodeId(NODE_CROWN_TAB_BASE + 1), &vm),
            Some(UiAction::SwitchCrownTab(CrownTab::SuperShelf))
        );
        assert_eq!(
            crown_node_action(NodeId(NODE_CROWN_CLIP_COPY_BASE), &vm),
            Some(UiAction::ClipboardCopyEntry { id: 42 })
        );
        assert_eq!(
            crown_node_action(NodeId(NODE_CROWN_CLIP_PIN_BASE), &vm),
            Some(UiAction::ClipboardTogglePin { id: 42 })
        );
        assert_eq!(
            crown_node_action(NodeId(NODE_CROWN_CLIP_DEL_BASE), &vm),
            Some(UiAction::ClipboardDeleteEntry { id: 42 })
        );
        assert_eq!(
            crown_node_action(NODE_CROWN_QR_PICK, &vm),
            Some(UiAction::StartQrSharePickFile)
        );
        assert_eq!(
            crown_node_action(NODE_CROWN_TOOL_ADD_FOLDER, &vm),
            Some(UiAction::AddDockFolder)
        );
        assert_eq!(
            crown_node_action(NODE_CROWN_TOOL_POMODORO_TOGGLE, &vm),
            Some(UiAction::PomodoroToggle)
        );
        assert_eq!(
            crown_node_action(NodeId(NODE_CROWN_NOTIF_MUTE_BASE), &vm),
            Some(UiAction::ToggleNotificationAppMute {
                app_name: "Teams".into()
            })
        );
        assert_eq!(
            crown_node_action(NODE_CROWN_NOTIF_CLEAR, &vm),
            Some(UiAction::ClearAllNotifications)
        );
    }

    #[test]
    fn gpu_render_all_4_crown_tabs_and_stealth_hairline_invariants() -> anyhow::Result<()> {
        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_crown_4tabs_{}.png", std::process::id()));

        let mut vm = ShellViewModel::default();
        vm.media.has_session = true;
        vm.media.is_playing = true;
        vm.media.title = "Aurora Nocturne".into();
        vm.media.artist = "Hans Zimmer".into();
        vm.media.position_secs = 94;
        vm.media.duration_secs = 248;
        vm.media.can_seek = true;
        vm.audio.master_volume_percent = 72;
        vm.audio.mic_volume_percent = 80;
        vm.audio.mic_supported = true;
        vm.audio.app_sessions.push(PerAppAudioSession {
            process_id: 4040,
            process_name: "Spotify.exe".into(),
            display_name: "Spotify".into(),
            volume_percent: 68,
            is_muted: false,
            routed_device_id: None,
        });
        vm.monitors_brightness.push(ExternalMonitorBrightness {
            id: "mon-1".into(),
            name: "Dell U2723QE (DDC/CI)".into(),
            brightness_percent: 82,
            is_internal: false,
        });
        vm.clipboard_entries.push(ClipboardVaultEntry {
            id: 7,
            kind: "text".into(),
            text_content: "cargo test --workspace".into(),
            preview_text: "cargo test --workspace".into(),
            image_path: None,
            thumb_base64: None,
            image_width: 0,
            image_height: 0,
            source_app: "Windows Terminal".into(),
            is_pinned: true,
            last_copied_utc: "2026-12-28T17:00:00Z".into(),
        });
        vm.qr_share_active = true;
        vm.qr_share_file_name = "Sunum_v9.pdf".into();
        vm.qr_share_url = "http://192.168.1.42:8421/dl".into();
        vm.qr_share_size = 21;
        vm.qr_share_matrix = crate::crown_tabs::build_v1_qr_matrix(&vm.qr_share_url);
        vm.scratchpad_text = "Toplantı notu: v9.0 saf yerel kabuk testi".into();
        vm.pomodoro_label = "Odak 24:15".into();
        vm.pomodoro_running = true;
        vm.metrics.cpu_percent = 24.0;
        vm.metrics.ram_percent = 54.0;
        vm.metrics.ram_used_gb = 17.2;
        vm.metrics.net_down_mbps = 48.5;
        vm.metrics.net_up_mbps = 12.2;
        vm.metrics.top_processes.push(TopProcessInfo {
            pid: 1200,
            name: "Code.exe".into(),
            memory_mb: 840,
        });
        vm.notifications.push(SystemToastNotification {
            notification_id: 11,
            app_name: "Teams".into(),
            title: "Tasarım İncelemesi".into(),
            body: "Çağrı 5 dakika içinde başlıyor".into(),
            arrived_at_utc: "2026-12-28T17:00:00Z".into(),
            primary_id: String::new(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        });

        let mut crown = CrownState::new();
        crown.set_expanded(true);
        let _ = crown.step_springs(1.0, &vm, true);
        for tab in CrownTab::ALL {
            crown.set_active_tab(tab);
            let mut frame = None;
            render_offscreen_to_png(&gpu, 660, 360, 96.0, &tmp, |p, w, h| {
                frame = Some(render_crown(
                    p,
                    RectF::new(0.0, 0.0, w, h),
                    1.0,
                    1 + tab.index() as u64,
                    1,
                    &vm,
                    &mut crown,
                    &theme,
                    &focus,
                    &mut cache,
                ));
            })?;
            let f = frame.ok_or_else(|| anyhow::anyhow!("missing tab frame"))?;
            assert_eq!(f.opaque_shells().len(), 1);
            // Every tab must expose all 4 tab bar buttons cleanly
            for ti in 0..4u64 {
                assert!(f
                    .nodes()
                    .iter()
                    .any(|n| n.id == NodeId(NODE_CROWN_TAB_BASE + ti)));
            }
        }

        crown.set_active_tab(CrownTab::LiveStage);
        for mode in 0u8..3 {
            crown.media_stage_mode = mode;
            let mut mode_frame = None;
            render_offscreen_to_png(&gpu, 660, 360, 96.0, &tmp, |p, w, h| {
                mode_frame = Some(render_crown(
                    p,
                    RectF::new(0.0, 0.0, w, h),
                    1.0,
                    50 + u64::from(mode),
                    50,
                    &vm,
                    &mut crown,
                    &theme,
                    &focus,
                    &mut cache,
                ));
            })?;
            let mf = mode_frame.ok_or_else(|| anyhow::anyhow!("missing media mode frame"))?;
            assert!(mf.nodes().iter().any(|n| n.id == NodeId(5_102)));
        }
        crown.media_stage_mode = 0;

        // Verify true textless stealth-horizon hairline invariants
        vm.preferences.island_style = "stealth-horizon".into();
        crown.set_expanded(false);
        let _ = crown.step_springs(1.0, &vm, true);
        let mut stealth_frame = None;
        render_offscreen_to_png(&gpu, 448, 78, 96.0, &tmp, |p, w, h| {
            stealth_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                99,
                99,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })?;
        let sf = stealth_frame.ok_or_else(|| anyhow::anyhow!("missing stealth frame"))?;
        assert_eq!(sf.opaque_shells().len(), 1);
        let sh = sf.opaque_shells()[0];
        assert!((sh.w - 148.0).abs() < 0.5 && (sh.h - 5.0).abs() < 0.5 && (sh.y - 2.0).abs() < 0.5);
        assert_eq!(sf.nodes().len(), 1);
        let hn = &sf.nodes()[0];
        assert_eq!(hn.id, NodeId(5_000));
        assert!((hn.bounds.w - 188.0).abs() < 0.5 && (hn.bounds.h - 14.0).abs() < 0.5);
        assert_eq!(hn.bounds.y, 0.0);

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn golden_render_dynamic_island_4tabs_showcase_150dpi() -> anyhow::Result<()> {
        use aurora_core::Color;
        use std::path::PathBuf;

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();

        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let out_dir = manifest
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .unwrap_or(&manifest)
            .join(".reports")
            .join("golden");
        std::fs::create_dir_all(&out_dir)?;
        let out_path = out_dir.join("ui-dynamic-island-4tabs-150dpi.png");

        let mut vm = ShellViewModel {
            clock_hhmm: "14:28".into(),
            ..Default::default()
        };
        vm.media.has_session = true;
        vm.media.is_playing = true;
        vm.media.title = "Aurora Nocturne".into();
        vm.media.artist = "Hans Zimmer · Çalıyor".into();
        vm.media.position_secs = 94;
        vm.media.duration_secs = 248;
        vm.media.can_seek = true;
        vm.quick_controls.wifi_enabled = true;
        vm.quick_controls.bluetooth_enabled = true;
        vm.quick_controls.keep_awake_enabled = true;
        vm.audio.master_volume_percent = 72;
        vm.audio.mic_volume_percent = 80;
        vm.audio.mic_supported = true;
        vm.audio.app_sessions = vec![
            PerAppAudioSession {
                process_id: 4040,
                process_name: "Spotify.exe".into(),
                display_name: "Spotify".into(),
                volume_percent: 78,
                is_muted: false,
                routed_device_id: None,
            },
            PerAppAudioSession {
                process_id: 4041,
                process_name: "Teams.exe".into(),
                display_name: "Microsoft Teams".into(),
                volume_percent: 64,
                is_muted: false,
                routed_device_id: None,
            },
        ];
        vm.monitors_brightness.push(ExternalMonitorBrightness {
            id: "mon-1".into(),
            name: "Dell U2723QE (DDC/CI)".into(),
            brightness_percent: 84,
            is_internal: false,
        });
        vm.bluetooth_devices
            .push(aurora_core::BluetoothBatteryDevice {
                id: "bt-1".into(),
                name: "WH-1000XM5".into(),
                battery_percent: 82,
                has_battery: true,
                category: "headset".into(),
                is_connected: true,
                is_low: false,
            });
        vm.clipboard_entries.push(ClipboardVaultEntry {
            id: 1,
            kind: "text".into(),
            text_content: "cargo run -p aurora-xtask -- check".into(),
            preview_text: "cargo run -p aurora-xtask -- check".into(),
            image_path: None,
            thumb_base64: None,
            image_width: 0,
            image_height: 0,
            source_app: "Windows Terminal".into(),
            is_pinned: true,
            last_copied_utc: "2026-12-28T17:00:00Z".into(),
        });

        let mut pill_crown = CrownState::new();
        let _ = pill_crown.step_springs(1.0, &vm, true);
        let mut exp_crown = CrownState::new();
        exp_crown.set_expanded(true);
        exp_crown.set_active_tab(CrownTab::LiveStage);
        let _ = exp_crown.step_springs(1.0, &vm, true);

        render_offscreen_to_png(&gpu, 1230, 702, 144.0, &out_path, |p, w, h| {
            p.fill_linear_gradient_rounded(
                RectF::new(0.0, 0.0, w, h),
                0.0,
                Color::from_hex("#091124"),
                Color::from_hex("#13233F"),
                true,
            );
            p.fill_radial_glow(
                w * 0.22,
                h * 0.24,
                w * 0.36,
                h * 0.56,
                Color::from_hex("#0EA5E9").with_alpha(0.30),
            );
            p.fill_radial_glow(
                w * 0.78,
                h * 0.36,
                w * 0.34,
                h * 0.54,
                Color::from_hex("#6366F1").with_alpha(0.24),
            );
            p.draw_text_role(
                "Aurora Crystal v9 · 4-Sekmeli Dinamik Ada (Canlı Sahne · Süper Raf · Araçlar · Telemetri)",
                RectF::new(36.0, 12.0, w - 72.0, 18.0),
                TypeRole::SectionKicker,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                1.5,
                &mut cache,
            );
            let _ = render_crown(
                p,
                RectF::new(0.0, 32.0, w, 64.0),
                1.5,
                1,
                1,
                &vm,
                &mut pill_crown,
                &theme,
                &focus,
                &mut cache,
            );
            let _ = render_crown(
                p,
                RectF::new(0.0, 102.0, w, 356.0),
                1.5,
                2,
                2,
                &vm,
                &mut exp_crown,
                &theme,
                &focus,
                &mut cache,
            );
        })?;
        let img = image::open(&out_path)?.to_rgba8();
        assert_eq!(img.dimensions(), (1230, 702));

        // Also render & verify SuperShelf, Tools, Telemetry, and collapsed stealth-horizon
        vm.qr_share_active = true;
        vm.qr_share_file_name = "Sunum_v9.pdf".into();
        vm.qr_share_url = "http://192.168.1.42:8421/dl".into();
        vm.qr_share_size = 21;
        vm.qr_share_matrix = crate::crown_tabs::build_v1_qr_matrix(&vm.qr_share_url);
        vm.scratchpad_text = "Toplantı notu: Türkçe UTF-8 (ÇĞİÖŞÜ) kontrolü tamamlandı.".into();
        vm.pomodoro_label = "Odak 24:15".into();
        vm.pomodoro_running = true;
        vm.metrics.cpu_percent = 28.0;
        vm.metrics.ram_percent = 54.0;
        vm.metrics.ram_used_gb = 17.2;
        vm.metrics.net_down_mbps = 48.5;
        vm.metrics.net_up_mbps = 12.2;
        vm.metrics.top_processes.push(TopProcessInfo {
            pid: 1200,
            name: "Code.exe".into(),
            memory_mb: 840,
        });
        vm.notifications.push(SystemToastNotification {
            notification_id: 11,
            app_name: "Teams".into(),
            title: "Tasarım İncelemesi".into(),
            body: "Çağrı 5 dakika içinde başlıyor".into(),
            arrived_at_utc: "2026-12-28T17:00:00Z".into(),
            primary_id: String::new(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        });

        let tabs_out = out_dir.join("ui-dynamic-island-tabs-deck-150dpi.png");
        let mut stealth_vm = vm.clone();
        stealth_vm.preferences.island_style = "stealth-horizon".into();
        let mut stealth_crown = CrownState::new();
        let _ = stealth_crown.step_springs(1.0, &stealth_vm, true);
        render_offscreen_to_png(&gpu, 1980, 1080, 144.0, &tabs_out, |p, w, h| {
            p.fill_linear_gradient_rounded(
                RectF::new(0.0, 0.0, w, h),
                0.0,
                Color::from_hex("#091124"),
                Color::from_hex("#13233F"),
                true,
            );
            let _ = render_crown(
                p,
                RectF::new(0.0, 4.0, w, 24.0),
                1.5,
                10,
                10,
                &stealth_vm,
                &mut stealth_crown,
                &theme,
                &focus,
                &mut cache,
            );
            let slots = [
                (CrownTab::LiveStage, 20.0, 32.0),
                (CrownTab::SuperShelf, 670.0, 32.0),
                (CrownTab::Tools, 20.0, 376.0),
                (CrownTab::Telemetry, 670.0, 376.0),
            ];
            for (idx, (tab, ox, oy)) in slots.iter().enumerate() {
                exp_crown.set_active_tab(*tab);
                let _ = render_crown(
                    p,
                    RectF::new(*ox, *oy, 640.0, 340.0),
                    1.5,
                    20 + idx as u64,
                    20,
                    &vm,
                    &mut exp_crown,
                    &theme,
                    &focus,
                    &mut cache,
                );
            }
        })?;
        assert!(tabs_out.exists());
        Ok(())
    }
}
