//! Demand-gated telemetry & startup catalog worker (`aurora-telemetry`).
//!
//! Uses `build_fast_installed_app_catalog` (metadata-only, zero eager 300-icon encoding),
//! `MetricsSampler::sample_with_demand`, mtime-gated `WpnNotificationBridge`, and parks
//! completely with zero Win32 syscalls whenever the display is off/locked (`DISPLAY_AWAKE == 0`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aurora_core::{BackgroundTrayApp, BluetoothBatteryDevice, SystemMetricsSnapshot};
use aurora_widgets::{DiskIoTelemetry, GpuTelemetry, PortListenerEntry};
use aurora_win32::{
    build_fast_installed_app_catalog, build_windows_apps_catalog_metadata, enumerate_open_windows,
    fetch_live_weather, post_wake_ui, probe_tcp_latency_ms, query_background_tray_apps,
    query_bluetooth_batteries, query_disk_usages, query_listening_local_ports,
    query_live_network_info, query_local_ai_status, query_primary_gpu_dxgi, DataDemand,
    DemandTracker, LivePerfSampler, MetricsSampler, WpnNotificationBridge,
};
use crossbeam_channel::{Receiver, Sender};
use parking_lot::RwLock;

use crate::state::telemetry::should_push_metrics;

use super::{BgReply, ComApartmentGuard};

/// Spawns `aurora-telemetry` obeying [`DemandTracker`] and display-sleep parking.
pub fn spawn_telemetry_worker(
    reply_tx: Sender<BgReply>,
    wake_hwnd: isize,
    demand: DemandTracker,
    weather_loc: Arc<RwLock<(String, f64, f64)>>,
    wake_rx: Receiver<()>,
    stop_flag: Arc<AtomicBool>,
    bench_lightweight: bool,
) {
    let _ = std::thread::Builder::new()
        .name("aurora-telemetry".into())
        .spawn(move || {
            let _com = ComApartmentGuard::enter();

            let mut metrics = MetricsSampler::new_lazy();
            let mut perf = if bench_lightweight {
                None
            } else {
                Some(LivePerfSampler::new())
            };
            let mut wpn = if bench_lightweight {
                None
            } else {
                Some(WpnNotificationBridge::new(None))
            };
            let mut last_bt_snapshot: Vec<BluetoothBatteryDevice> = Vec::new();
            let mut last_metrics_snap: Option<SystemMetricsSnapshot> = None;
            let mut last_tray_sig: Vec<(String, String, u32, bool)> = Vec::new();

            if !bench_lightweight {
                // Fast metadata-only app catalog (<15ms, zero eager 300-icon decoding!)
                let apps = build_fast_installed_app_catalog();
                let _ = reply_tx.send(BgReply::InstalledApps(apps));
                if let Some(ref mut w) = wpn {
                    if let Some(upd) = w.poll_update() {
                        let _ = reply_tx.send(BgReply::WpnUpdate(upd));
                    }
                }
                let tray = scan_tray_apps();
                last_tray_sig = tray_signature(&tray);
                let _ = reply_tx.send(BgReply::TrayApps(tray));
                post_wake_ui(wake_hwnd);

                // Seamlessly upgrade OmniSearch to the canonical Windows `shell:AppsFolder` catalog.
                let windows_apps = build_windows_apps_catalog_metadata();
                if !windows_apps.is_empty() {
                    let _ = reply_tx.send(BgReply::InstalledApps(windows_apps));
                    post_wake_ui(wake_hwnd);
                }
            } else {
                // Seed initial metrics once when demanded in bench mode without blocking first frame.
                let eff = demand.effective();
                if eff.intersects(MetricsSampler::RELEVANT_DEMAND) {
                    if let Some(cur) = metrics.sample_with_demand(eff) {
                        last_metrics_snap = Some(cur.clone());
                        let _ = reply_tx.send(BgReply::Metrics(cur));
                        post_wake_ui(wake_hwnd);
                    }
                }
            }

            let mut last_metrics_push = Instant::now();
            let mut last_tray_tick = Instant::now();
            let mut last_bt_tick = Instant::now() - Duration::from_secs(110);
            let mut last_weather_tick = Instant::now() - Duration::from_secs(890);
            let mut last_net_tick = Instant::now() - Duration::from_secs(30);
            let mut last_disks_tick = Instant::now() - Duration::from_secs(30);

            while !stop_flag.load(Ordering::Acquire) {
                let eff = demand.effective();
                if !eff.is_display_awake() {
                    // Display off or workstation locked: ZERO Win32 syscalls!
                    let _ = wake_rx.recv_timeout(Duration::from_secs(2));
                    continue;
                }

                let mut should_wake = false;

                if !bench_lightweight && eff.contains(DataDemand::NOTIFICATIONS) {
                    if let Some(ref mut w) = wpn {
                        if let Some(upd) = w.poll_update() {
                            let _ = reply_tx.send(BgReply::WpnUpdate(upd));
                            should_wake = true;
                        }
                    }
                }

                if eff.intersects(MetricsSampler::RELEVANT_DEMAND) {
                    let on_battery = last_metrics_snap
                        .as_ref()
                        .is_some_and(|m| m.battery_present && !m.is_charging);
                    let interval = if bench_lightweight || on_battery {
                        Duration::from_secs(3)
                    } else {
                        Duration::from_millis(2000)
                    };
                    if last_metrics_push.elapsed() >= interval {
                        if let Some(cur) = metrics.sample_with_demand(eff) {
                            if should_push_metrics(
                                last_metrics_snap.as_ref(),
                                &cur,
                                last_metrics_push.elapsed(),
                            ) {
                                last_metrics_snap = Some(cur.clone());
                                last_metrics_push = Instant::now();
                                let _ = reply_tx.send(BgReply::Metrics(cur));
                                should_wake = true;
                            }
                        }
                        if let Some(ref mut pf) = perf {
                            if eff.contains(DataDemand::SYSTEM_METRICS) {
                                let (dio, gpu_util) = pf.sample();
                                let g = query_primary_gpu_dxgi();
                                let _ = reply_tx.send(BgReply::LiveHardware {
                                    gpu: GpuTelemetry {
                                        name: g.name,
                                        util_percent: gpu_util,
                                        vram_used_gb: g.vram_used_gb,
                                        vram_total_gb: g.vram_total_gb,
                                        temp_c: g.temp_c,
                                    },
                                    disk_io: DiskIoTelemetry {
                                        read_mb_s: dio.read_mb_s,
                                        write_mb_s: dio.write_mb_s,
                                        active_percent: dio.active_percent,
                                    },
                                });
                                should_wake = true;
                            }
                        }
                    }
                }

                if !bench_lightweight
                    && eff.contains(DataDemand::NETWORK_SPEED)
                    && last_net_tick.elapsed() >= Duration::from_secs(30)
                {
                    last_net_tick = Instant::now();
                    let net = query_live_network_info();
                    let ping_ms = probe_tcp_latency_ms("1.1.1.1", 443);
                    let dns_ms = if !net.dns_server.is_empty() {
                        probe_tcp_latency_ms(&net.dns_server, 53).or(ping_ms)
                    } else {
                        ping_ms
                    };
                    let _ = reply_tx.send(BgReply::LiveNetwork {
                        net,
                        ping_ms,
                        dns_ms,
                    });
                    should_wake = true;
                }

                if !bench_lightweight
                    && (eff.contains(DataDemand::SYSTEM_METRICS)
                        || eff.contains(DataDemand::AI_QUOTA))
                    && last_disks_tick.elapsed() >= Duration::from_secs(30)
                {
                    last_disks_tick = Instant::now();
                    let disks = query_disk_usages();
                    let local_ai = query_local_ai_status();
                    let _ = reply_tx.send(BgReply::LocalAiAndDisks { local_ai, disks });
                    let ports = query_listening_local_ports(8)
                        .into_iter()
                        .map(|(port, process)| PortListenerEntry { port, process })
                        .collect();
                    let _ = reply_tx.send(BgReply::ListeningPorts(ports));
                    should_wake = true;
                }

                if !bench_lightweight && last_tray_tick.elapsed() >= Duration::from_secs(20) {
                    last_tray_tick = Instant::now();
                    let fresh_tray = scan_tray_apps();
                    let sig = tray_signature(&fresh_tray);
                    if sig != last_tray_sig {
                        last_tray_sig = sig;
                        let _ = reply_tx.send(BgReply::TrayApps(fresh_tray));
                        should_wake = true;
                    }
                }

                if !bench_lightweight
                    && eff.contains(DataDemand::BATTERY_BT)
                    && last_bt_tick.elapsed() >= Duration::from_secs(120)
                {
                    last_bt_tick = Instant::now();
                    let fresh_bt = query_bluetooth_batteries();
                    if fresh_bt != last_bt_snapshot {
                        last_bt_snapshot = fresh_bt.clone();
                        let _ = reply_tx.send(BgReply::Bluetooth(fresh_bt));
                        should_wake = true;
                    }
                }

                if !bench_lightweight
                    && eff.contains(DataDemand::WEATHER)
                    && last_weather_tick.elapsed() >= Duration::from_secs(900)
                {
                    last_weather_tick = Instant::now();
                    let (city, lat, lon) = weather_loc.read().clone();
                    let w = fetch_live_weather(&city, lat, lon);
                    if w.valid {
                        let _ = reply_tx.send(BgReply::Weather(w));
                        should_wake = true;
                    }
                }

                if should_wake {
                    post_wake_ui(wake_hwnd);
                }

                let sleep_dur = if bench_lightweight {
                    Duration::from_secs(3)
                } else if eff.intersects(MetricsSampler::RELEVANT_DEMAND)
                    || eff.contains(DataDemand::NOTIFICATIONS)
                {
                    Duration::from_millis(1500)
                } else {
                    Duration::from_secs(5)
                };
                let _ = wake_rx.recv_timeout(sleep_dur);
            }
        });
}

fn scan_tray_apps() -> Vec<BackgroundTrayApp> {
    let visible_procs: HashSet<String> = enumerate_open_windows(&HashSet::new(), &HashSet::new())
        .into_iter()
        .map(|w| w.process_name.to_ascii_lowercase())
        .collect();
    query_background_tray_apps(&visible_procs)
}

fn tray_signature(items: &[BackgroundTrayApp]) -> Vec<(String, String, u32, bool)> {
    items
        .iter()
        .map(|t| {
            (
                t.id.clone(),
                t.tooltip.clone(),
                t.process_id,
                t.has_native_tray_icon,
            )
        })
        .collect()
}
