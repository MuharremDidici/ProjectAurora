//! Slow I/O, HTTP, COM, Jump List, Live Tray Menu, OCR, GIF, and verified update worker (`aurora-bg-slow`).

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Instant;

use aurora_storage::check_for_updates;
use aurora_win32::{
    execute_jump_list_item, execute_tray_menu_item, fetch_market_snapshot, last_tray_probe_diag,
    launch_target_as_admin, open_file_properties, pick_file_dialog, pick_folder_dialog,
    post_wake_ui, query_ai_quota_snapshots, query_app_jump_list, query_app_jump_list_multi,
    query_bluetooth_batteries, query_disk_usages, query_local_ai_status,
    query_tray_app_menu_streaming, recognize_screen_region_ocr, record_gif_region,
    reveal_local_path, BrightnessController,
};
use crossbeam_channel::{Receiver, Sender};

use crate::state::grouping::user_known_folder;

use super::{BgCommand, BgReply, ComApartmentGuard, PendingTrayProbeGuard};

/// Spawns `aurora-bg-slow` handling long-running HTTP/COM/probe work off the UI thread.
pub fn spawn_slow_worker(
    slow_rx: Receiver<BgCommand>,
    reply_tx: Sender<BgReply>,
    wake_hwnd: isize,
    brightness: Arc<BrightnessController>,
    pending_tray_probes: Arc<AtomicUsize>,
) {
    let _ = std::thread::Builder::new()
        .name("aurora-bg-slow".into())
        .spawn(move || {
            let _com = ComApartmentGuard::enter();
            while let Ok(cmd) = slow_rx.recv() {
                dispatch_slow_cmd(cmd, &reply_tx, wake_hwnd, &brightness, &pending_tray_probes);
            }
        });
}

fn spawn_com_task(name: &'static str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _com = ComApartmentGuard::enter();
            f();
        });
}

fn dispatch_slow_cmd(
    cmd: BgCommand,
    reply_tx: &Sender<BgReply>,
    wake_hwnd: isize,
    brightness: &Arc<BrightnessController>,
    pending_tray_probes: &Arc<AtomicUsize>,
) {
    match cmd {
        BgCommand::RefreshSlowHardware => {
            let _ = reply_tx.send(BgReply::Bluetooth(query_bluetooth_batteries()));
            let mut mons = brightness.discover();
            if mons.is_empty() {
                if let Some(pct) = super::events::read_internal_display_brightness() {
                    mons.push(aurora_core::ExternalMonitorBrightness {
                        id: "internal".into(),
                        name: "Dahili Ekran".into(),
                        brightness_percent: pct,
                        is_internal: true,
                    });
                }
            }
            let _ = reply_tx.send(BgReply::Brightness(mons));
            post_wake_ui(wake_hwnd);
        }
        BgCommand::RefreshAiQuota(cfgs) => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-ai-quota", move || {
                let _ = tx.send(BgReply::AiQuota(query_ai_quota_snapshots(&cfgs)));
                post_wake_ui(wake_hwnd);
            });
        }
        BgCommand::RefreshMarket => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-market-http", move || {
                if let Some(snap) = fetch_market_snapshot() {
                    let _ = tx.send(BgReply::Market(snap));
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::RefreshLocalAiAndDisks => {
            let _ = reply_tx.send(BgReply::LocalAiAndDisks {
                local_ai: query_local_ai_status(),
                disks: query_disk_usages(),
            });
            post_wake_ui(wake_hwnd);
        }
        BgCommand::RunOcr(rect) => {
            let _ = reply_tx.send(BgReply::OcrDone(recognize_screen_region_ocr(rect)));
            post_wake_ui(wake_hwnd);
        }
        BgCommand::StartGifRecord { rect, stop_flag } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-gif-rec", move || {
                let out = user_known_folder("Desktop").join(format!(
                    "Aurora-Kayit-{}.gif",
                    chrono::Local::now().format("%Y%m%d-%H%M%S")
                ));
                let res = record_gif_region(rect, 15, &out, stop_flag)
                    .map(|(f, b)| (f, b, out.to_string_lossy().to_string()))
                    .map_err(|e| e.to_string());
                let _ = tx.send(BgReply::GifDone(res));
                post_wake_ui(wake_hwnd);
            });
        }
        BgCommand::CheckUpdates(manifest_url) => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-update-check", move || {
                let _ = tx.send(BgReply::UpdateChecked(check_for_updates(&manifest_url)));
                post_wake_ui(wake_hwnd);
            });
        }
        BgCommand::LoadAppJumpList {
            group_key,
            hwnds,
            exe_path,
            aumid,
            process_name,
            display_name,
        } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-jump-list", move || {
                let snapshot = query_app_jump_list_multi(
                    &hwnds,
                    &exe_path,
                    aumid.as_deref(),
                    &process_name,
                    &display_name,
                );
                let mut icons = Vec::new();
                let mut slot_idx = 0usize;
                for cat in &snapshot.categories {
                    for item in &cat.items {
                        if item.is_separator || item.title.trim().is_empty() {
                            continue;
                        }
                        if slot_idx < 24 {
                            if let Some(ref b64) = item.icon_b64 {
                                if let Some(surf) =
                                    crate::shell::icon_loader::decode_tray_icon_b64_to_bgra(b64, 24)
                                {
                                    icons.push((slot_idx, surf));
                                }
                            }
                        }
                        slot_idx += 1;
                    }
                }
                let _ = tx.send(BgReply::AppJumpListReady {
                    group_key,
                    snapshot,
                    icons,
                });
                post_wake_ui(wake_hwnd);
            });
        }
        BgCommand::ExecuteJumpListItem(item) => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-jump-exec", move || {
                if let Err(err) = execute_jump_list_item(&item) {
                    let _ = tx.send(BgReply::JumpListExecFailed {
                        title: format!("Görev Çalıştırılamadı ({})", item.title),
                        err,
                    });
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::LaunchAppAsAdmin { target, app_name } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-admin-launch", move || {
                if let Err(err) = launch_target_as_admin(&target) {
                    let _ = tx.send(BgReply::JumpListExecFailed {
                        title: format!("Yönetici Başlatma Başarısız ({app_name})"),
                        err,
                    });
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::OpenFileProperties { path, app_name } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-file-props", move || {
                if let Err(err) = open_file_properties(&path) {
                    let _ = tx.send(BgReply::JumpListExecFailed {
                        title: format!("Özellikler Açılamadı ({app_name})"),
                        err,
                    });
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::RevealLocalPath { path, app_name } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-reveal-path", move || {
                if let Err(err) = reveal_local_path(&path) {
                    let _ = tx.send(BgReply::JumpListExecFailed {
                        title: format!("Konum Açılamadı ({app_name})"),
                        err,
                    });
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::LoadTrayAppMenu { app, force_refresh } => {
            let tx = reply_tx.clone();
            let ticket = PendingTrayProbeGuard(Arc::clone(pending_tray_probes));
            spawn_com_task("aurora-tray-menu", move || {
                let _ticket = ticket;
                let started = Instant::now();
                let mut sent_streamed = false;
                let snapshot = query_tray_app_menu_streaming(&app, force_refresh, |snap, diag| {
                    let has_real = snap
                        .items
                        .iter()
                        .any(|it| it.kind != "separator" && !it.label.trim().is_empty());
                    if has_real || snap.source.trim() == "native_opened" {
                        sent_streamed = true;
                        let _ = tx.send(BgReply::TrayAppMenuReady {
                            app: app.clone(),
                            snapshot: Box::new(snap.clone()),
                            jump_snapshot: None,
                            diag: diag.to_string(),
                            elapsed_ms: started.elapsed().as_millis() as u64,
                        });
                        post_wake_ui(wake_hwnd);
                    }
                });
                if !sent_streamed {
                    let diag = last_tray_probe_diag();
                    let has_real = snapshot
                        .items
                        .iter()
                        .any(|it| it.kind != "separator" && !it.label.trim().is_empty());
                    let jump_snapshot = if !has_real && snapshot.source.trim() != "native_opened" {
                        let js = query_app_jump_list(None, &app.executable_path, None, &app.name);
                        (!js.categories.is_empty()).then_some(js)
                    } else {
                        None
                    };
                    let _ = tx.send(BgReply::TrayAppMenuReady {
                        app,
                        snapshot: Box::new(snapshot),
                        jump_snapshot,
                        diag,
                        elapsed_ms: started.elapsed().as_millis() as u64,
                    });
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::ExecuteTrayMenuItem { app, item, source } => {
            let tx = reply_tx.clone();
            let ticket = PendingTrayProbeGuard(Arc::clone(pending_tray_probes));
            spawn_com_task("aurora-tray-exec", move || {
                let _ticket = ticket;
                if let Err(err) = execute_tray_menu_item(&app, &item, &source) {
                    let _ = tx.send(BgReply::TrayMenuExecFailed {
                        title: format!("Tepsi İşlemi Çalıştırılamadı ({})", item.label),
                        err,
                        diag: last_tray_probe_diag(),
                    });
                }
                post_wake_ui(wake_hwnd);
            });
        }
        BgCommand::PickDockFolder => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-pick-folder", move || {
                if let Some(path) = pick_folder_dialog("Dock'a Klasör Ekle") {
                    let _ = tx.send(BgReply::DockFolderPicked(path));
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::PickQrShareFile => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-pick-qr-file", move || {
                if let Some(path) = pick_file_dialog("QR AirDrop için Dosya Seç") {
                    let _ = tx.send(BgReply::QrShareFilePicked(path));
                    post_wake_ui(wake_hwnd);
                }
            });
        }
        BgCommand::ZipAndSharePaths { paths } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-qr-zip", move || {
                let res = super::qr_zip::prepare_qr_share_zip(&paths).map_err(|e| format!("{e:#}"));
                let _ = tx.send(BgReply::QrSharePrepared(res));
                post_wake_ui(wake_hwnd);
            });
        }
        BgCommand::ConvertPaths {
            paths,
            format,
            reveal,
        } => {
            let tx = reply_tx.clone();
            spawn_com_task("aurora-file-convert", move || {
                let res = super::file_convert::convert_or_zip_paths(&paths, format.as_deref());
                let revealed = if reveal {
                    res.as_ref()
                        .is_ok_and(|p| super::file_convert::reveal_path_in_explorer(p).is_ok())
                } else {
                    false
                };
                let _ = tx.send(BgReply::ConvertPathsDone {
                    result: res,
                    revealed,
                });
                post_wake_ui(wake_hwnd);
            });
        }
        _ => {}
    }
}
