//! Processes typed `BgReply` replies from worker threads directly into `AppState` and `ShellSurfaces`
//! (zero JSON IPC decoding, direct premultiplied BGRA upload to `IconAtlas`).

use std::path::Path;

use aurora_storage::AuroraDb;
use aurora_ui::{ClipboardTab, CrownTab, DockEdge, FlyoutKind};
use aurora_win32::{
    friendly_folder_name, set_clipboard_text, LanQrShareServer, LiveMonitorHandle, WpnPollUpdate,
};

use crate::commands::productivity_cmds::append_dock_folder_path;
use crate::commands::{system_cmds, CommandStores};
use crate::state::AppState;
use crate::workers::{BgReply, BgSender};

use super::surfaces::ShellSurfaces;
use super::sync_timers::{request_missing_dock_icons, request_missing_tray_icons};

/// Applies live AC/battery state transitions, updates eco policy, and flashes a
/// crisp Power OSD HUD whenever a laptop is plugged in or unplugged.
pub(crate) fn apply_live_power_status(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    monitors: &[LiveMonitorHandle],
    prev: (bool, bool),
    next: (bool, u8, bool),
    trigger_osd_on_change: bool,
) {
    let (prev_present, prev_charging) = prev;
    let (present, pct, charging) = next;
    let prev_pct = state.telemetry.metrics.battery_percent;
    state.telemetry.metrics.battery_present = present;
    state.telemetry.metrics.battery_percent = pct;
    state.telemetry.metrics.is_charging = charging;
    surfaces.glass_policy.set_eco_mode(state.eco_mode_active());

    if trigger_osd_on_change
        && present
        && prev_present
        && prev_charging != charging
        && state.shell.prefs.hardware_osd_enabled
    {
        if let Some(primary) = monitors.first() {
            let ev = if charging {
                aurora_core::HardwareOsdEvent {
                    kind: "powerCharging".into(),
                    label: "Şarj Oluyor".into(),
                    value_text: format!("{pct}%"),
                    percent: Some(pct),
                    active: true,
                    duration_ms: 2600,
                }
            } else {
                aurora_core::HardwareOsdEvent {
                    kind: "powerBattery".into(),
                    label: "Pil Modu".into(),
                    value_text: format!("{pct}%"),
                    percent: Some(pct),
                    active: pct > 20,
                    duration_ms: 2200,
                }
            };
            surfaces.trigger_osd(&ev, primary);
        }
    }
    if (present, pct, charging) != (prev_present, prev_pct, prev_charging) {
        state.bump_all();
    }
}

/// Applies a single typed [`BgReply`] cleanly into `state` and GPU `surfaces`.
/// Returns `true` when `shell_settings.json` was written so `ConfigMtimeTracker` stays synced.
#[allow(clippy::too_many_arguments)]
pub fn handle_bg_reply(
    reply: BgReply,
    state: &mut AppState,
    surfaces: &mut ShellSurfaces,
    monitors: &[LiveMonitorHandle],
    bg_tx: &BgSender,
    stores: &CommandStores<'_>,
    qr_server: &mut LanQrShareServer,
    now_ms: u64,
) -> bool {
    let mut prefs_saved = false;
    match reply {
        BgReply::InstalledApps(apps) => {
            state.shell.installed_apps = apps;
            let healed = state.shell.heal_pinned_shortcuts();
            if !healed.is_empty() {
                stores
                    .aurora_db
                    .save_pinned_shortcuts(&state.shell.pinned_shortcuts);
                state.rebuild_dock_groups();
            }
            request_missing_dock_icons(state, bg_tx);
            request_missing_tray_icons(state, bg_tx);
            state.bump_flyout();
        }
        BgReply::IconBgraReady {
            key,
            surface,
            is_tray,
        } => {
            let look = state
                .shell
                .icon_look_overrides
                .get(&key)
                .copied()
                .unwrap_or(state.shell.global_icon_look);
            if is_tray {
                surfaces.insert_tray_icon_bgra(&key, &surface, look);
                state.shell.tray_icon_loaded.insert(key);
                state.bump_flyout();
                state.bump_dock();
            } else {
                surfaces.insert_dock_icon_bgra(&key, &surface, look);
                state.shell.icon_loaded.insert(key);
                state.bump_dock();
                if surfaces.omni.open || surfaces.flyout.is_open() {
                    state.bump_flyout();
                }
            }
        }
        BgReply::AudioSnapshot(snap) => {
            state.media_audio.audio = snap;
            state.rebuild_dock_groups();
            state.bump_crown();
        }
        BgReply::Weather(w) => {
            state.telemetry.weather = w;
            state.bump_all();
        }
        BgReply::AiQuota(snaps) => {
            state.widgets.ai_snapshots = snaps;
            state.bump_all();
        }
        BgReply::Market(snap) => {
            state.telemetry.market = snap;
            state.bump_all();
        }
        BgReply::LocalAiAndDisks { local_ai, disks } => {
            state.telemetry.local_ai = local_ai;
            state.telemetry.disks = disks;
            state.bump_widgets();
        }
        BgReply::LiveHardware { gpu, disk_io } => {
            state.telemetry.record_live_hardware(gpu, disk_io);
            state.bump_widgets();
            state.bump_dock();
        }
        BgReply::LiveNetwork {
            net,
            ping_ms,
            dns_ms,
        } => {
            state.telemetry.record_live_network(net, ping_ms, dns_ms);
            state.bump_widgets();
            state.bump_dock();
        }
        BgReply::ListeningPorts(ports) => {
            state.telemetry.ports = ports;
            state.bump_dock();
        }
        BgReply::Bluetooth(devs) => {
            let popin = state.shell.prefs.island_bt_popin;
            state.media_audio.update_bluetooth(devs, now_ms, popin);
            state.bump_all();
        }
        BgReply::Brightness(mons) => {
            if let Some(first) = mons.first() {
                state.media_audio.fallback_brightness_percent = first.brightness_percent.min(100);
            }
            state.media_audio.monitors_brightness = mons;
            state.bump_all();
        }
        BgReply::Metrics(mut m) => {
            let (prev_bp, prev_chg) = (
                state.telemetry.metrics.battery_present,
                state.telemetry.metrics.is_charging,
            );
            if !m.battery_present && prev_bp {
                let (bp, pct, chg) = aurora_win32::query_system_power_status();
                m.battery_present = bp;
                m.battery_percent = pct;
                m.is_charging = chg;
            }
            let (next_bp, next_pct, next_chg) =
                (m.battery_present, m.battery_percent, m.is_charging);
            surfaces.crown.state.record_metrics(&m);
            state.telemetry.record_metrics(m);
            apply_live_power_status(
                surfaces,
                state,
                monitors,
                (prev_bp, prev_chg),
                (next_bp, next_pct, next_chg),
                true,
            );
            state.bump_all();
        }
        BgReply::TrayApps(mut apps) => {
            for t in &mut apps {
                t.is_promoted = state
                    .notifications
                    .promoted_tray_apps
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&t.id));
            }
            state.notifications.tray_apps = apps;
            request_missing_tray_icons(state, bg_tx);
            state.bump_flyout();
        }
        BgReply::WpnUpdate(upd) => {
            apply_wpn_update(state, stores.aurora_db, upd, now_ms);
        }
        BgReply::ClipboardText { text } => {
            if stores.clip_db.record_text(&text, None).is_some() {
                state.widgets.clipboard_entries = stores.clip_db.list("all", "", 24);
                state.bump_widgets();
                state.bump_flyout();
                state.bump_crown();
            }
        }
        BgReply::ClipboardImage {
            width,
            height,
            png_bytes,
            thumb_b64,
        } => {
            if stores
                .clip_db
                .record_image(&png_bytes, Some(&thumb_b64), width, height, None)
                .is_some()
            {
                state.widgets.clipboard_entries = stores.clip_db.list("all", "", 24);
                state.bump_widgets();
                state.bump_flyout();
                state.bump_crown();
            }
        }
        BgReply::FileSearch { seq, files } => {
            if seq >= state.shell.omni_search_seq {
                state.shell.omni_search_seq = seq;
                state.shell.omni_files = files;
                state.bump_flyout();
            }
        }
        BgReply::FolderStackReady(view) => {
            state
                .shell
                .folder_stacks
                .retain(|s| !s.folder_path.eq_ignore_ascii_case(&view.folder_path));
            state.shell.folder_stacks.push(view);
            state.bump_flyout();
        }
        BgReply::WidgetPhotoReady {
            widget_id,
            path,
            surface,
        } => {
            for w in &mut state.widgets.canvas.widgets {
                if w.id == widget_id {
                    w.photo_path = Some(path.clone());
                }
            }
            state.widgets.widget_photos.insert(widget_id, surface);
            state.bump_widgets();
        }
        BgReply::OcrDone(opt) => {
            if let Some(txt) = opt.filter(|s| !s.trim().is_empty()) {
                let _ = set_clipboard_text(&txt);
                state.notifications.push_island_toast(
                    0,
                    "OCR",
                    "Metin Panoya Kopyalandı",
                    txt.chars().take(72).collect::<String>(),
                    now_ms,
                );
            } else {
                state.notifications.push_island_toast(
                    0,
                    "OCR",
                    "Metin Bulunamadı",
                    "Seçilen bölgede okunabilir metin algılanamadı.",
                    now_ms,
                );
            }
            state.bump_crown();
        }
        BgReply::GifDone(res) => {
            state.shell.gif_recording = false;
            state.shell.gif_elapsed_secs = 0;
            match res {
                Ok((frames, _bytes, out)) => state.notifications.push_island_toast(
                    0,
                    "GIF",
                    "GIF Kaydedildi",
                    format!("{frames} kare · {out}"),
                    now_ms,
                ),
                Err(e) => {
                    state
                        .notifications
                        .push_island_toast(0, "GIF", "Kayıt Hatası", e, now_ms)
                }
            }
            state.bump_crown();
        }
        BgReply::UpdateChecked(outcome) => {
            let manual = std::mem::take(&mut state.shell.manual_update_check_pending);
            if let Some(man) = outcome.manifest {
                state.shell.update_status = format!("Yeni sürüm hazır: v{}", man.version);
                state.notifications.push_island_toast(
                    0,
                    "Güncelleme",
                    format!("Aurora v{} Hazır", man.version),
                    "Stüdyo → Sistem ve Kurtarma üzerinden tek tıkla güncelleyin.",
                    now_ms,
                );
                state.shell.latest_update = Some(man);
            } else {
                let msg = outcome.message.clone();
                state.shell.update_status = outcome.message;
                if manual {
                    let title = if outcome.success {
                        "Aurora Güncel"
                    } else {
                        "Güncelleme Denetimi"
                    };
                    state
                        .notifications
                        .push_island_toast(0, "Güncelleme", title, msg, now_ms);
                }
            }
            state.bump_crown();
        }
        BgReply::AppJumpListReady {
            group_key,
            snapshot,
            icons,
        } => {
            state
                .notifications
                .store_cached_jump_list(&group_key, &snapshot, &icons);
            let is_still_active = matches!(
                &surfaces.flyout.kind,
                FlyoutKind::AppContextMenu { group_key: cur }
                    if cur.eq_ignore_ascii_case(&group_key)
            );
            if is_still_active {
                state.notifications.populate_jump_list(&group_key, snapshot);
                surfaces.set_jump_list_icons(&icons);
                surfaces.resize_active_app_context_menu(monitors, state);
                state.bump_flyout();
            }
        }
        BgReply::JumpListExecFailed { title, err } => {
            stores.logger.warn("JUMPLIST", "EXEC_FAILED", &err);
            state
                .notifications
                .push_island_toast(0, "Aurora", title, err, now_ms);
            state.bump_crown();
        }
        BgReply::TrayAppMenuReady {
            app,
            snapshot,
            jump_snapshot,
            diag,
            elapsed_ms,
        } => {
            stores.logger.info(
                "TRAY",
                "MENU_PROBED",
                &format!(
                    "app={} source={} elapsed_ms={elapsed_ms} diag={diag}",
                    app.id, snapshot.source
                ),
            );
            let _ = state.notifications.store_cached_tray_menu(
                &app.id,
                &snapshot,
                jump_snapshot.as_ref(),
            );
            let is_still_active = state
                .notifications
                .active_tray_menu_key
                .as_deref()
                .is_none_or(|k| k.eq_ignore_ascii_case(&app.id));
            if snapshot.source.trim() == "native_opened" {
                if is_still_active {
                    surfaces.close_flyout(state);
                }
            } else if is_still_active {
                state
                    .notifications
                    .populate_tray_menu(&app, *snapshot, jump_snapshot.as_ref());
                surfaces.resize_active_tray_context_menu(monitors, state);
                state.bump_flyout();
            }
        }
        BgReply::TrayMenuExecFailed { title, err, diag } => {
            stores
                .logger
                .warn("TRAY", "EXEC_FAILED", &format!("{err} diag={diag}"));
            state
                .notifications
                .push_island_toast(0, "Tepsi", title, err, now_ms);
            state.bump_crown();
        }
        BgReply::DockFolderPicked(path) => {
            if append_dock_folder_path(&mut state.shell.prefs, &path) {
                stores.prefs.save(&state.shell.prefs);
                system_cmds::broadcast_prefs_reloaded();
                let label = friendly_folder_name(&path);
                state.notifications.push_island_toast(
                    0,
                    "Aurora Dock",
                    "Dock'a Klasör Eklendi",
                    label,
                    now_ms,
                );
                state.bump_dock();
                state.bump_flyout();
                state.bump_crown();
                prefs_saved = true;
            }
        }
        BgReply::QrShareFilePicked(path) => match qr_server.start_sharing(Path::new(&path)) {
            Ok(info) => {
                state.shell.cleanup_qr_temp_zip();
                state.shell.qr_download_counter = qr_server.download_counter();
                state.shell.qr_share = Some(info);
                state.widgets.clipboard_entries = stores.clip_db.list("all", "", 24);
                let anchor = surfaces.default_dock_anchor_px(monitors);
                let edge = DockEdge::from_pref(state.shell.prefs.effective_dock_edge());
                surfaces.open_flyout_anchored(
                    FlyoutKind::ClipboardVault,
                    anchor,
                    edge,
                    monitors,
                    state,
                );
                surfaces.flyout.clipboard.active_tab = ClipboardTab::LanQr;
                state.notifications.push_island_toast(
                    0,
                    "QR AirDrop",
                    "QR Paylaşım Hazır",
                    "Telefonunuzla QR okutarak dosyayı indirebilirsiniz.",
                    now_ms,
                );
                state.bump_flyout();
                state.bump_crown();
            }
            Err(e) => {
                stores.logger.warn("QR", "START_FAIL", &e.to_string());
                state.notifications.push_island_toast(
                    0,
                    "QR AirDrop",
                    "Paylaşım Başlatılamadı",
                    "Seçilen dosya paylaşılamadı.",
                    now_ms,
                );
                state.bump_crown();
            }
        },
        BgReply::QrSharePrepared(res) => match res {
            Ok((zip_path, display_name)) => {
                state.shell.cleanup_qr_temp_zip();
                match qr_server.start_sharing(&zip_path) {
                    Ok(mut info) => {
                        info.file_name = display_name;
                        state.shell.qr_temp_zip_path = Some(zip_path);
                        state.shell.qr_download_counter = qr_server.download_counter();
                        state.shell.qr_share = Some(info);
                        surfaces.crown.state.set_active_tab(CrownTab::SuperShelf);
                        surfaces.crown.state.set_expanded(true);
                        state.crown_expanded = true;
                        state.notifications.push_island_toast(
                            0,
                            "QR AirDrop",
                            "QR Paylaşım Hazır",
                            "Telefonunuzla okutarak ZIP arşivini anında indirin.",
                            now_ms,
                        );
                        state.bump_crown();
                        state.bump_flyout();
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&zip_path);
                        stores.logger.warn("QR", "ZIP_SHARE_FAIL", &e.to_string());
                        state.notifications.push_island_toast(
                            0,
                            "QR AirDrop",
                            "Paylaşım Başlatılamadı",
                            "ZIP arşivi sunulamadı.",
                            now_ms,
                        );
                        state.bump_crown();
                    }
                }
            }
            Err(err) => {
                stores.logger.warn("QR", "ZIP_PREP_FAIL", &err);
                state.notifications.push_island_toast(
                    0,
                    "QR AirDrop",
                    "Arşiv Hazırlanamadı",
                    err,
                    now_ms,
                );
                state.bump_crown();
            }
        },
        BgReply::ConvertPathsDone { result, revealed } => match result {
            Ok(out_path) => {
                let out_str = out_path.to_string_lossy().to_string();
                let fname = out_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("dosya")
                    .to_string();
                if !state
                    .shell
                    .drop_shelf_paths
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&out_str))
                {
                    state.shell.drop_shelf_paths.insert(0, out_str);
                    state.shell.drop_shelf_paths.truncate(24);
                    state.shell.refresh_shelf_meta();
                    stores.aux.save_drop_shelf(&state.shell.drop_shelf_paths);
                }
                let body = if revealed {
                    format!("{fname} · Explorer'da gösterildi")
                } else {
                    fname
                };
                state.notifications.push_island_toast(
                    0,
                    "Hızlı Dönüştür",
                    "Dönüştürme Tamamlandı",
                    body,
                    now_ms,
                );
                state.bump_crown();
                state.bump_flyout();
                state.bump_widgets();
            }
            Err(err) => {
                stores.logger.warn("CONVERT", "FAILED", &err);
                state.notifications.push_island_toast(
                    0,
                    "Hızlı Dönüştür",
                    "Dönüştürme Başarısız",
                    err,
                    now_ms,
                );
                state.bump_crown();
            }
        },
        BgReply::MediaArtworkReady { track_key, surface } => {
            if track_key == state.media_audio.media_artwork_track_key {
                surfaces.insert_media_artwork_bgra(&surface);
                state.media_audio.media_artwork_loaded = true;
                state.bump_all();
            }
        }
    }
    prefs_saved
}

fn apply_wpn_update(state: &mut AppState, aurora_db: &AuroraDb, upd: WpnPollUpdate, now_ms: u64) {
    let persisted = state.notifications.apply_wpn_update(
        &state.shell.dock_groups,
        &state.shell.prefs.muted_notification_apps,
        state.media_audio.focus_mode_enabled,
        upd,
        now_ms,
    );
    if !persisted.is_empty() {
        aurora_db.append_notifications(&persisted);
    }
    state.bump_all();
}
