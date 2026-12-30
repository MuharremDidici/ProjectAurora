//! Lean Pure Native Shell composition root (`run_shell_host`):
//! 1. Hydrates stores + `StartupCrashSentinel` (3 unclean boots -> automatic Safe Mode).
//! 2. Creates ONE shared `GpuContext` + Dock & Dynamic Island `ShellOverlayWindow`s and renders
//!    **Frame 1 IMMEDIATELY** before spawning slow OS scans for `< 250 ms` warm-ready latency.
//! 3. Wires CoreAudio callbacks, `LowLevelKeyboardHook`, `ShellEventHooks`, global hotkeys,
//!    AppBar + tray proxy, Layer-2 watchdog, and `WorkerRuntime`.
//! 4. Executes deterministic Layer-1 teardown restoring the native Windows taskbar cleanly!

use std::time::Instant;

use anyhow::{bail, Result};
use aurora_core::AURORA_VERSION;
use aurora_storage::{
    aurora_logs_dir, AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger,
    ShellPreferencesStore, StartupCrashSentinel, WidgetsLayoutStore,
};
use aurora_ui::{A11yCommand, WindowEvent};
use aurora_win32::{
    analyze_fullscreen_and_dodge_with_grace, enumerate_monitors, enumerate_open_windows,
    get_active_keyboard_layout, is_startup_enabled, list_keyboard_layouts, register_aurora_hotkeys,
    set_alt_drag_enabled, set_snap_zones_enabled, set_watch_external_clicks, start_tray_proxy,
    stop_tray_proxy, unregister_aurora_hotkeys, AudioNotifyEvent, CoreAudioController,
    DemandTracker, DwmLivePreviewWindow, LanQrShareServer, LowLevelKeyEvent, LowLevelKeyboardHook,
    MetricsSampler, NativeAppBarManager, ShellEventHooks, ShellHookEvent, WM_AURORA_WAKE,
};
use crossbeam_channel::{bounded, unbounded};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, HWND_MESSAGE, WNDCLASSW,
};

use crate::commands::CommandStores;
use crate::state::AppState;
use crate::watchdog::{clear_clean_exit_flag, spawn_watchdog, write_clean_exit_flag};
use crate::workers::{BgCommand, WorkerRuntime};

use super::appbar_sync::{effective_tb_hidden, sync_taskbar_and_appbar};
use super::event_loop::{run_event_loop, LoopChannels, LoopContext};
use super::fullscreen_sync::apply_fullscreen_sync_outcome;
use super::icon_loader::prime_visible_dock_icons;
use super::surfaces::ShellSurfaces;
use super::sync_timers::request_missing_dock_icons;

/// RAII wrapper around the hidden message-only wake bus HWND (`WM_AURORA_WAKE`).
pub struct WakeBusHwnd(pub HWND);

impl WakeBusHwnd {
    pub fn create() -> Result<Self> {
        // SAFETY: Registers a standard message-only window class (`HWND_MESSAGE`) owned by this
        // thread and destroyed deterministically in `Drop`.
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let cls = w!("AuroraV9WakeBus");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wake_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                Default::default(),
                cls,
                w!("AuroraV9WakeBus"),
                Default::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                hinst,
                None,
            )?;
            Ok(Self(hwnd))
        }
    }

    pub fn raw(&self) -> isize {
        self.0 .0 as isize
    }
}

impl Drop for WakeBusHwnd {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: `self.0` was created by `CreateWindowExW` on this thread.
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }
}

unsafe extern "system" fn wake_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_AURORA_WAKE {
        return LRESULT(0);
    }
    // SAFETY: Standard Win32 default window procedure fallback.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Runs the full Pure Native Windows 11 desktop shell host (`aurora.exe`).
pub fn run_shell_host(force_safe_mode: bool, smoke_exit_secs: Option<u64>) -> Result<()> {
    let logger = PrivacySafeLogger::new(None);
    clear_clean_exit_flag();

    let sentinel = StartupCrashSentinel::new(None);
    let sentinel_safe = sentinel.record_boot_and_check_safe_mode();
    let safe_mode = force_safe_mode || sentinel_safe;
    if safe_mode {
        logger.warn(
            "BOOT",
            "SAFE_MODE",
            if force_safe_mode {
                "Launched with --safe-mode flag"
            } else {
                "3 consecutive unclean boots detected; entered automatic Safe Mode"
            },
        );
    }

    let prefs_store = ShellPreferencesStore::new(None);
    let aurora_db = AuroraDb::open(None);
    let clip_db = ClipboardVaultDb::open(None);
    let aux_store = AuxiliaryStateStore::new(None);
    let widgets_store = WidgetsLayoutStore::new(None);

    let mut state = AppState::load_from_stores(
        &prefs_store,
        &aurora_db,
        &clip_db,
        &aux_store,
        &widgets_store,
        safe_mode,
    );
    state.shell.diag_logs_path = aurora_logs_dir().to_string_lossy().to_string();
    state.shell.cached_startup_enabled = is_startup_enabled();
    if safe_mode {
        state.notifications.push_island_toast(
            0,
            "Aurora",
            "Güvenli Mod Aktif",
            "Windows görev çubuğu ve çalışma alanı geçici olarak bırakıldı. Normal moda dönmek için Dock sağ tık → Kabuğu Yenile.",
            0,
        );
        state.notifications.island_toast_until_ms = 9_000;
    }

    if smoke_exit_secs.is_none() {
        spawn_watchdog();
    }

    let wake_bus = WakeBusHwnd::create()?;
    let wake_hwnd = wake_bus.raw();

    let mut monitors = enumerate_monitors();
    if monitors.is_empty() {
        bail!("No active displays detected");
    }
    state.shell.monitors = monitors.iter().map(|m| m.descriptor.clone()).collect();

    let mut appbar = NativeAppBarManager::new();
    appbar.set_wake_hwnd(wake_hwnd);
    set_alt_drag_enabled(state.shell.prefs.alt_drag_enabled);
    set_snap_zones_enabled(state.shell.prefs.snap_zones_enabled);

    // Apply initial AppBar & taskbar suppression before creating Docks so work areas settle cleanly.
    let _ = sync_taskbar_and_appbar(&mut appbar, &state, false, true, true, &logger);
    let tray_proxy_ok = if state.shell.effective_native_taskbar_hidden() {
        start_tray_proxy()
    } else {
        false
    };
    monitors = enumerate_monitors();
    state.shell.monitors = monitors.iter().map(|m| m.descriptor.clone()).collect();
    if let Some((vw, vh)) = crate::commands::studio_desktop_widgets::viewport_dip_from_monitors(
        &state.shell.monitors,
        &state.shell.prefs.widgets_monitor_id,
    ) {
        state.widgets.canvas.set_viewport(vw as f32, vh as f32);
    }

    // Create ONE shared Pure Native GPU stack + Dock(s) + Dynamic Island and render Frame 1 IMMEDIATELY!
    let (win_tx, win_rx) = unbounded::<WindowEvent>();
    let (a11y_tx, a11y_rx) = unbounded::<A11yCommand>();
    let tb_hidden = effective_tb_hidden(&appbar, &state);
    let mut surfaces = ShellSurfaces::create(
        &monitors, &mut state, tb_hidden, None, false, win_tx, a11y_tx,
    )?;

    // Quick initial window list + prime visible Dock BGRA icons + Frame 1 immediate GPU present!
    let own_hwnds = surfaces.collect_own_hwnds();
    state.shell.open_windows = enumerate_open_windows(&own_hwnds, &state.shell.attention_procs);
    state.rebuild_dock_groups();
    let (fs_mons, ov_mons) = analyze_fullscreen_and_dodge_with_grace(
        &state.shell.monitors,
        &own_hwnds,
        state.shell.prefs.effective_dock_edge(),
        true,
    );
    state.widgets.canvas.set_occluded(!fs_mons.is_empty());
    state.shell.fullscreen_monitors = fs_mons;
    state.shell.overlapped_monitors = ov_mons;
    let fs_out = surfaces.sync_fullscreen_visibility(&state, false);
    apply_fullscreen_sync_outcome(&mut state, fs_out);
    let primed_icons = prime_visible_dock_icons(&state.shell.dock_groups, |g| {
        state
            .shell
            .resolve_launch_fallback(&g.executable_path, &g.display_name, g.aumid.as_deref())
    });
    for (key, surface) in primed_icons {
        let look = state
            .shell
            .icon_look_overrides
            .get(&key)
            .copied()
            .unwrap_or(state.shell.global_icon_look);
        surfaces.insert_dock_icon_bgra(&key, &surface, look);
        state.shell.icon_loaded.insert(key);
    }
    surfaces.render_all(&monitors, &mut state, Instant::now(), 0, false);
    surfaces.trim_gpu_driver_memory();

    // Hydrate keyboard layout, fixed disks, GPU, live network/Wi-Fi/VPN, wallpaper & metrics baseline.
    state.telemetry.keyboard_layout = get_active_keyboard_layout(0);
    state.telemetry.keyboard_layouts = list_keyboard_layouts();
    state.telemetry.disks = aurora_win32::query_disk_usages();
    state.telemetry.wallpaper_name = aurora_win32::query_wallpaper_name();
    let gpu0 = aurora_win32::query_primary_gpu_dxgi();
    state.telemetry.record_live_hardware(
        aurora_widgets::GpuTelemetry {
            name: gpu0.name,
            util_percent: gpu0.util_percent,
            vram_used_gb: gpu0.vram_used_gb,
            vram_total_gb: gpu0.vram_total_gb,
            temp_c: gpu0.temp_c,
        },
        aurora_widgets::DiskIoTelemetry::default(),
    );
    let net0 = aurora_win32::query_live_network_info();
    state.telemetry.record_live_network(net0, None, None);
    let initial_demand = state.compute_active_demand(true);
    if let Some(m) = MetricsSampler::new_lazy().sample_with_demand(initial_demand) {
        state.telemetry.record_metrics(m);
    }
    let (bp, bpct, bchg) = aurora_win32::query_system_power_status();
    state.telemetry.metrics.battery_present = bp;
    state.telemetry.metrics.battery_percent = bpct;
    state.telemetry.metrics.is_charging = bchg;

    // Event-driven OS services: CoreAudio, Global Hotkeys, WinEvent/Mouse hooks, Low-Level Keyboard hook
    let (hook_tx, hook_rx) = bounded::<ShellHookEvent>(192);
    let (key_tx, key_rx) = bounded::<LowLevelKeyEvent>(64);
    let (audio_ev_tx, audio_ev_rx) = bounded::<AudioNotifyEvent>(64);

    let mut audio = CoreAudioController::new();
    audio.start_audio_callbacks(audio_ev_tx, wake_hwnd);

    let hk_results = register_aurora_hotkeys(
        surfaces.crown.window.hwnd,
        &state.shell.prefs.omni_hotkey_preset,
    );
    let omni_hk_ok = hk_results
        .iter()
        .any(|&(name, ok)| name == "OmniSearch" && ok);
    let win_hooks = ShellEventHooks::install(hook_tx, wake_hwnd);
    let mut key_hook = LowLevelKeyboardHook::new();
    let kbd_hook_ok = key_hook.start(
        key_tx,
        wake_hwnd,
        state.shell.prefs.hardware_osd_enabled,
        state.shell.prefs.win_key_opens_omni_search,
        !omni_hk_ok,
    );
    state.shell.diag_kbd_hook_ok = kbd_hook_ok;
    state.shell.diag_mouse_hook_ok = win_hooks.mouse_hook_ok;
    state.shell.diag_hotkeys = hk_results
        .iter()
        .map(|&(n, ok)| (n.to_string(), ok))
        .collect();

    // Start demand-gated + event-driven workers (MediaSessionWatcher, PrivacyWatcher, Telemetry, Fast, Slow, Search)
    let demand_tracker = DemandTracker::with_initial(initial_demand);
    let weather_loc = (
        state.shell.prefs.weather_city.clone(),
        state.shell.prefs.weather_lat,
        state.shell.prefs.weather_lon,
    );
    let mut workers = WorkerRuntime::start(wake_hwnd, demand_tracker, weather_loc, false);
    // Queue any remaining Dock icons BEFORE audio probing so CoreAudio init never delays icons.
    request_missing_dock_icons(&mut state, &workers.bg_tx);
    let include_sessions = initial_demand.contains(aurora_win32::DataDemand::AUDIO);
    let _ = workers.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
        include_sessions,
        allow_bt_hfp_mic: state.media_audio.privacy.mic_active,
    });
    let _ = workers.bg_tx.try_send(BgCommand::RefreshSlowHardware);
    if initial_demand.contains(aurora_win32::DataDemand::AI_QUOTA) {
        let _ = workers
            .bg_tx
            .try_send(BgCommand::RefreshAiQuota(state.widgets.ai_configs.clone()));
    }
    if initial_demand.contains(aurora_win32::DataDemand::MARKET) {
        let _ = workers.bg_tx.try_send(BgCommand::RefreshMarket);
    }
    if initial_demand.contains(aurora_win32::DataDemand::SYSTEM_METRICS)
        || initial_demand.contains(aurora_win32::DataDemand::AI_QUOTA)
    {
        let _ = workers.bg_tx.try_send(BgCommand::RefreshLocalAiAndDisks);
    }
    for w in &state.widgets.canvas.widgets {
        if let Some(photo_path) = w.photo_path.as_ref().filter(|p| !p.trim().is_empty()) {
            let _ = workers.bg_tx.try_send(BgCommand::LoadWidgetPhoto {
                widget_id: w.id.clone(),
                path: photo_path.clone(),
            });
        }
    }

    let mut qr_server = LanQrShareServer::new();
    let mut dwm_preview = DwmLivePreviewWindow::create();

    logger.info(
        "BOOT",
        "V9_NATIVE_READY",
        &format!(
            "Project Aurora v{AURORA_VERSION} Pure Native GPU started on {} monitor(s); docks={} tray_proxy={} kbd_hook={} mouse_hook={} warp={}",
            monitors.len(),
            surfaces.docks.len(),
            tray_proxy_ok,
            kbd_hook_ok,
            win_hooks.mouse_hook_ok,
            surfaces.gpu.is_warp(),
        ),
    );

    let mut loop_ctx = LoopContext {
        state: &mut state,
        surfaces: &mut surfaces,
        monitors: &mut monitors,
        appbar: &mut appbar,
        audio: &mut audio,
        qr_server: &mut qr_server,
        dwm_preview: &mut dwm_preview,
        key_hook: &mut key_hook,
        workers: &mut workers,
        stores: CommandStores {
            prefs: &prefs_store,
            widgets: &widgets_store,
            aurora_db: &aurora_db,
            clip_db: &clip_db,
            aux: &aux_store,
            logger: &logger,
        },
        sentinel: &sentinel,
        smoke_exit_secs,
    };

    run_event_loop(
        &mut loop_ctx,
        LoopChannels {
            win_rx,
            a11y_rx,
            hook_rx,
            key_rx,
            audio_ev_rx,
        },
    );

    // Deterministic Layer-1 clean teardown (restores native Windows taskbar & writes clean_exit.flag)
    set_watch_external_clicks(false);
    workers.shutdown();
    key_hook.stop();
    drop(win_hooks);
    unregister_aurora_hotkeys(surfaces.crown.window.hwnd);
    qr_server.stop();
    state.shell.cleanup_qr_temp_zip();
    stop_tray_proxy();
    surfaces.mark_clean_shutdown();
    appbar.restore_native_taskbar();
    sentinel.mark_healthy();
    write_clean_exit_flag();
    Ok(())
}
