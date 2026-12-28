//! Expanded Dynamic Island Tab 4 (`Telemetri` — live sparklines, Top Processes, and
//! Notification History with Clear All & per-app Mute) plus canonical [`crown_node_action`].

use aurora_core::SnipMode;
use aurora_design::{InteractionState, SurfaceRadii, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::actions::{FlyoutTarget, QuickControlKind, UiAction};
use crate::controls::{Button, ControlCtx};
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

/// Renders Tab 4 (`Telemetri`): Live CPU/RAM/GPU/Network sparklines + Top Processes on left,
/// and actionable Notification History (Clear All & per-app Mute) on right.
pub(crate) fn render_crown_telemetry_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body_r: RectF,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
    state: &CrownState,
) {
    let theme = ctx.theme;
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

    // ── Left Column: Live CPU / RAM / Pil-GPU / Ağ Sparklines + Top Processes ──────────────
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

    let cards = [
        (
            "CPU",
            format!("{:.0}%", m.cpu_percent),
            &cpu_s,
            theme.accent_primary,
        ),
        (
            "RAM",
            format!("{:.0}% · {:.1}G", m.ram_percent, m.ram_used_gb),
            &ram_s,
            theme.state_success,
        ),
        (
            if m.battery_present { "PİL" } else { "GPU" },
            if m.battery_present {
                format!("{}%", m.battery_percent)
            } else {
                format!("{gpu_est:.0}%")
            },
            &gpu_s,
            theme.state_warning,
        ),
        (
            "AĞ",
            format!("↓{:.1} ↑{:.1}", m.net_down_mbps, m.net_up_mbps),
            &net_s,
            theme.accent_primary,
        ),
    ];

    let cw = (lw - 8.0) * 0.5;
    let ch = 60.0;
    for (idx, (kicker, val, series, col)) in cards.iter().enumerate() {
        let col_i = idx % 2;
        let row_i = idx / 2;
        let cr = RectF::new(
            lx + col_i as f32 * (cw + 8.0),
            body_r.y + 22.0 + row_i as f32 * (ch + 6.0),
            cw,
            ch,
        );
        ctx.painter
            .fill_rounded_rect(cr, radii.control, theme.surface_elevated.with_alpha(0.55));
        ctx.painter.draw_text_role(
            kicker,
            RectF::new(cr.x + 8.0, cr.y + 4.0, 36.0, 15.0),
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
            RectF::new(cr.x + 36.0, cr.y + 3.0, (cr.w - 44.0).max(40.0), 16.0),
            TypeRole::ControlNumeric,
            theme.text_primary,
            TextAlign::Right,
            true,
            false,
            dpi,
            ctx.text_cache,
        );
        let sp_r = RectF::new(cr.x + 6.0, cr.y + 22.0, cr.w - 12.0, cr.h - 26.0);
        ctx.painter.draw_sparkline(series, sp_r, *col, 0.28);
    }

    let proc_div_y = body_r.y + 154.0;
    ctx.painter
        .draw_hairline_divider(lx, proc_div_y, lx + lw, proc_div_y, theme, dpi);
    ctx.painter.draw_text_role(
        "En Çok Bellek Kullananlar",
        RectF::new(lx, proc_div_y + 6.0, lw, 15.0),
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
        for (i, proc_info) in m.top_processes.iter().take(3).enumerate() {
            let py = proc_div_y + 24.0 + i as f32 * 22.0;
            ctx.painter.draw_text_role(
                &proc_info.name,
                RectF::new(lx, py, lw - 70.0, 18.0),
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
                RectF::new(lx + lw - 68.0, py, 68.0, 18.0),
                TypeRole::ControlNumeric,
                theme.text_secondary,
                TextAlign::Right,
                true,
                false,
                dpi,
                ctx.text_cache,
            );
        }
    }

    // ── Right Column: Bildirim Geçmişi (Clear All & Per-App Mute) ──────────────────────────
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
    let mut clr_btn = Button::new(
        NODE_CROWN_NOTIF_CLEAR,
        "Temizle",
        HitAction::Invoke(NODE_CROWN_NOTIF_CLEAR.0),
    );
    clr_btn.radius = 6.0;
    clr_btn.focus_order = Some(30);
    clr_btn.draw(ctx, RectF::new(rx + rw - 72.0, body_r.y, 72.0, 22.0));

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
        let y = list_y + i as f32 * 56.0;
        let row_r = RectF::new(rx, y, rw - 52.0, 50.0);
        let open_id = NodeId(NODE_CROWN_NOTIF_OPEN_BASE + i as u64);
        let st = ctx
            .focus
            .resolve_state(open_id, ctx.hovered, ctx.pressed, false, false, false);
        let style = if st == InteractionState::Default {
            aurora_design::InteractionStyle::resolve(st, false, theme)
        } else {
            ctx.painter
                .draw_interaction_frame(row_r, radii.control, st, false, theme)
        };
        let app_hdr = if n.title.trim().is_empty() {
            n.app_name.clone()
        } else {
            format!("{} · {}", n.app_name.trim(), n.title.trim())
        };
        ctx.painter.draw_text_role(
            &app_hdr,
            RectF::new(row_r.x + 6.0, row_r.y + 4.0, row_r.w - 10.0, 17.0),
            TypeRole::Control,
            style.ink,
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
            RectF::new(row_r.x + 6.0, row_r.y + 22.0, row_r.w - 10.0, 22.0),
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
            bounds: row_r,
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
        let mut mute_btn = Button::new(mute_id, "", HitAction::Toggle(mute_id.0));
        mute_btn.icon = Some(if muted {
            IconKind::Mute
        } else {
            IconKind::Bell
        });
        mute_btn.selected = muted;
        mute_btn.radius = 6.0;
        mute_btn.focus_order = Some(33 + i as u32 * 3);
        mute_btn.draw(ctx, RectF::new(rx + rw - 48.0, y + 12.0, 22.0, 24.0));

        let dis_id = NodeId(NODE_CROWN_NOTIF_DISMISS_BASE + i as u64);
        let mut dis_btn = Button::new(dis_id, "", HitAction::Invoke(dis_id.0));
        dis_btn.icon = Some(IconKind::Close);
        dis_btn.radius = 6.0;
        dis_btn.focus_order = Some(34 + i as u32 * 3);
        dis_btn.draw(ctx, RectF::new(rx + rw - 23.0, y + 12.0, 22.0, 24.0));
    }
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
        vm.qr_share_size = 5;
        vm.qr_share_matrix = vec![
            true, true, true, false, true, true, false, true, true, false, true, true, true, false,
            true, false, true, false, true, true, true, false, true, true, true,
        ];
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
        vm.qr_share_size = 7;
        vm.qr_share_matrix = (0..49).map(|i| (i % 2 == 0) ^ ((i / 7) % 3 == 0)).collect();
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
