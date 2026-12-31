//! Event-driven zero-polling main shell loop (`run_event_loop`):
//! coordinates Win32 message pumping, instant `< 16 ms` `--studio` live hot-reload
//! (`AuroraV9SettingsReload` + `mtime` fallback), Crown hover/outside-click timers,
//! hook/worker draining, typed `UiAction` dispatch, display topology & AppBar settle
//! hardening, analytical spring ticks, revision-gated GPU rendering, and kernel sleep.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aurora_storage::{aurora_data_dir, StartupCrashSentinel};
use aurora_ui::{A11yCommand, UiAction, WindowEvent};
use aurora_win32::{
    is_tray_probe_active, set_watch_external_clicks, AudioNotifyEvent, CoreAudioController,
    DwmLivePreviewWindow, LanQrShareServer, LiveMonitorHandle, LowLevelKeyEvent,
    LowLevelKeyboardHook, NativeAppBarManager, ShellHookEvent,
};
use crossbeam_channel::Receiver;
use windows::Win32::UI::WindowsAndMessaging::{
    MsgWaitForMultipleObjectsEx, MWMO_INPUTAVAILABLE, QS_ALLINPUT,
};

use crate::commands::{system_cmds, CommandStores};
use crate::state::AppState;
use crate::workers::{BgCommand, WorkerRuntime};

use super::appbar_sync::{
    handle_display_topology_change, handle_taskbar_recreated, refit_maximized_windows_if_safe,
    run_periodic_taskbar_guard, run_post_topology_appbar_settle, run_startup_appbar_settle,
    sync_taskbar_and_appbar,
};
use super::dwm_hub::HoverHubController;
use super::hook_handlers::{
    drain_audio_media_privacy, drain_low_level_keys, drain_shell_hooks, drive_transient_overlay,
    SnapState,
};
use super::icon_loader::request_missing_omni_icons;
use super::replies::handle_bg_reply;
use super::surfaces::ShellSurfaces;
use super::sync_timers::{
    apply_deferred_taskbar_and_bounds_sync, dispatch_actions_and_apply_effects,
    refresh_window_catalog_and_fullscreen, tick_one_hz_maintenance,
};
use super::theme_sync::{
    apply_live_settings_reload, compute_idle_wait_ms, poll_global_escape_dismiss,
    poll_omni_file_search_if_changed, pump_win32_messages_for_reload, resync_hotkeys,
    sync_crown_hover_guards, ConfigMtimeTracker,
};
use super::topology::{DISPLAY_WAKE_SETTLE, WORK_AREA_GRACE};
use super::transient_overlay::TransientToolOverlay;
use super::widgets_input::{drain_overlay_and_a11y_events, toggle_desktop_widgets_edit_mode};

pub struct LoopChannels {
    pub win_rx: Receiver<WindowEvent>,
    pub a11y_rx: Receiver<A11yCommand>,
    pub hook_rx: Receiver<ShellHookEvent>,
    pub key_rx: Receiver<LowLevelKeyEvent>,
    pub audio_ev_rx: Receiver<AudioNotifyEvent>,
}

pub struct LoopContext<'a> {
    pub state: &'a mut AppState,
    pub surfaces: &'a mut ShellSurfaces,
    pub monitors: &'a mut Vec<LiveMonitorHandle>,
    pub appbar: &'a mut NativeAppBarManager,
    pub audio: &'a mut CoreAudioController,
    pub qr_server: &'a mut LanQrShareServer,
    pub dwm_preview: &'a mut Option<DwmLivePreviewWindow>,
    pub key_hook: &'a mut LowLevelKeyboardHook,
    pub workers: &'a mut WorkerRuntime,
    pub stores: CommandStores<'a>,
    pub sentinel: &'a StartupCrashSentinel,
    pub smoke_exit_secs: Option<u64>,
}

/// Runs the Pure Native zero-polling desktop shell loop until clean exit.
pub fn run_event_loop(ctx: &mut LoopContext<'_>, ch: LoopChannels) {
    let start_instant = Instant::now();
    let reload_msg = system_cmds::reload_prefs_message_id();
    let legacy_reload_msg = system_cmds::legacy_reload_prefs_message_id();
    let toggle_widgets_edit_msg = system_cmds::toggle_widgets_edit_message_id();
    let self_heal_msg = system_cmds::self_heal_message_id();
    let graceful_exit_msg = system_cmds::graceful_exit_message_id();
    let prefs_path = ctx.stores.prefs.file_path().clone();
    let widgets_path = aurora_data_dir().join("widgets_layout.json");
    let mut config_mtime = ConfigMtimeTracker::snapshot(&prefs_path, &widgets_path);
    let mut hover_hub = HoverHubController::default();

    let mut last_clock_sec = chrono::Local::now().timestamp();
    let mut last_mtime_check = Instant::now();
    let mut last_frame_tick = Instant::now();
    let mut last_window_scan = Instant::now() - Duration::from_secs(10);
    let mut last_tb_guard = Instant::now();
    let mut last_appbar_fs_seq = NativeAppBarManager::fullscreen_event_seq();
    let mut last_appbar_pos_seq = NativeAppBarManager::poschanged_event_seq();
    let mut deferred_appbar_resync_after_fs = false;
    let mut display_wake_settle_until: Option<Instant> = None;
    let mut work_area_grace_until: Option<Instant> = None;
    let mut startup_refit_due: Option<Instant> = Some(Instant::now() + Duration::from_millis(450));
    let mut post_topology_resync_at: Option<Instant> = None;
    let mut post_topology_refit_at: Option<Instant> = None;
    let mut pending_poschanged_check_at: Option<Instant> = None;
    let mut pending_reapply_autohide = false;
    let mut pending_dock_recreate_at: Option<Instant> = None;
    let mut pending_audio_device_sync_at: Option<Instant> = None;
    let mut pending_glass_flush_at: Option<Instant> = None;
    let mut pending_fs_recheck_at: Option<Instant> = None;
    let mut peek_tray_until_ms: u64 = 0;
    let mut tray_probe_guard_until_ms: u64 = 0;
    let mut was_tray_probe_active = false;
    let mut watching_external_clicks = false;
    let mut esc_was_down = false;
    let mut display_awake = true;
    let mut sentinel_marked_healthy = false;
    let mut gif_stop_flag: Option<Arc<AtomicBool>> = None;
    let mut transient_overlay: Option<TransientToolOverlay> = None;
    let mut last_omni_open = false;
    let mut last_omni_query = String::new();
    let mut last_slow_poll = Instant::now() - Duration::from_secs(300);
    let mut update_checked_once = false;
    let mut should_exit = false;

    let mut snap = SnapState::from_monitors(ctx.monitors);

    while !should_exit {
        let now = Instant::now();
        let now_ms = start_instant.elapsed().as_millis() as u64;
        if let Some(secs) = ctx.smoke_exit_secs {
            if now_ms >= secs * 1000 {
                break;
            }
        }
        if !sentinel_marked_healthy && now_ms >= 10_000 {
            ctx.sentinel.mark_healthy();
            sentinel_marked_healthy = true;
        }

        let pump = pump_win32_messages_for_reload(
            reload_msg,
            legacy_reload_msg,
            toggle_widgets_edit_msg,
            self_heal_msg,
            graceful_exit_msg,
        );
        if pump.graceful_exit {
            break;
        }
        let prefs_reloaded = pump.prefs_reloaded;
        let cur_sec = chrono::Local::now().timestamp();
        let ticked_new_sec = cur_sec != last_clock_sec;
        let mtime_reloaded =
            if !prefs_reloaded && last_mtime_check.elapsed() >= Duration::from_millis(500) {
                last_mtime_check = now;
                config_mtime.check_changed(&prefs_path, &widgets_path)
            } else {
                false
            };

        let (
            mut needs_taskbar_sync,
            mut force_appbar_reapply,
            mut needs_bounds_sync,
            mut needs_hotkey_sync,
            mut needs_widgets_sync,
            mut needs_theme_sync,
            mut immediate_theme_sync,
            mut needs_demand_sync,
            mut catalog_changed,
        ) = Default::default();

        if prefs_reloaded || mtime_reloaded {
            if prefs_reloaded {
                config_mtime.mark_synced(&prefs_path, &widgets_path);
                last_mtime_check = now;
            }
            apply_live_settings_reload(
                ctx,
                now,
                &mut needs_taskbar_sync,
                &mut force_appbar_reapply,
                &mut needs_bounds_sync,
                &mut needs_widgets_sync,
                &mut needs_hotkey_sync,
                &mut needs_demand_sync,
                &mut pending_glass_flush_at,
            );
        }
        if pump.toggle_widgets_edit {
            toggle_desktop_widgets_edit_mode(ctx.state, &ctx.stores);
            config_mtime.mark_synced(&prefs_path, &widgets_path);
            needs_widgets_sync = true;
            needs_demand_sync = true;
        }

        let tray_probe_active = is_tray_probe_active();
        if was_tray_probe_active && !tray_probe_active {
            let no_more = ctx.workers.pending_tray_probes.load(Ordering::Acquire) == 0;
            tray_probe_guard_until_ms = tray_probe_guard_until_ms.max(now_ms + 250);
            if no_more
                && ctx.state.shell.effective_native_taskbar_hidden()
                && peek_tray_until_ms <= now_ms
            {
                needs_taskbar_sync = true;
            }
        }
        was_tray_probe_active = tray_probe_active;
        let tray_guard_active = tray_probe_active || now_ms < tray_probe_guard_until_ms;

        // 2-4. Drain CoreAudio/Media/Privacy, LL Keyboard, and WinEvent/Mouse Shell Hooks
        let mut ui_actions: Vec<UiAction> = Vec::new();
        if pump.self_heal {
            ui_actions.push(UiAction::SelfHealShell);
        }
        let mut return_flyout_to_parent = false;
        drain_audio_media_privacy(ctx, &ch.audio_ev_rx, &mut pending_audio_device_sync_at);
        drain_low_level_keys(ctx, &ch.key_rx, &mut ui_actions);
        drain_shell_hooks(
            ctx,
            &ch.hook_rx,
            peek_tray_until_ms,
            now_ms,
            tray_guard_active,
            &mut snap,
            &mut catalog_changed,
            &mut needs_demand_sync,
        );

        // 5. Drain Pure Native `OverlayEvent`s (including `WIDGETS_WIN_ID`) & UIA `A11yCommand`s
        let ov_flags = drain_overlay_and_a11y_events(
            &ch.win_rx,
            &ch.a11y_rx,
            ctx.surfaces,
            ctx.state,
            ctx.monitors,
            &ctx.stores,
            ctx.audio,
            ctx.workers,
            &mut display_awake,
            now_ms,
            &mut ui_actions,
        );
        let coalesced_display_change = ov_flags.display_change || ov_flags.dpi_changed;
        let coalesced_taskbar_recreated = ov_flags.taskbar_recreated;
        let coalesced_power_resume = ov_flags.power_resume;
        return_flyout_to_parent |= ov_flags.return_flyout_to_parent;
        needs_widgets_sync |= ov_flags.needs_widgets_sync;
        needs_demand_sync |= ov_flags.needs_demand_sync;
        if ov_flags.widgets_committed {
            config_mtime.mark_synced(&prefs_path, &widgets_path);
        }
        if sync_crown_hover_guards(&mut ctx.surfaces.crown, now_ms) {
            ctx.state.bump_crown();
        }
        if ctx.surfaces.crown.state.tick_hover(now_ms) {
            ctx.state.crown_expanded = ctx.surfaces.crown.state.user_expanded;
            ctx.state.bump_crown();
            needs_demand_sync = true;
        }
        hover_hub.tick(
            ctx.surfaces,
            ctx.state,
            ctx.dwm_preview,
            now_ms,
            &mut ui_actions,
        );

        if ov_flags.handled_escape {
            esc_was_down = true;
        }
        if poll_global_escape_dismiss(ctx, &mut esc_was_down) {
            config_mtime.mark_synced(&prefs_path, &widgets_path);
        }
        if ov_flags.resize_app_context {
            ctx.surfaces
                .resize_active_app_context_menu(ctx.monitors, ctx.state);
        }
        // 6. Dispatch typed `UiAction`s + coalesced OmniSearch local file query
        let had_actions = !ui_actions.is_empty();
        let eff =
            dispatch_actions_and_apply_effects(ctx, ui_actions, return_flyout_to_parent, now_ms);
        if had_actions {
            config_mtime.mark_synced(&prefs_path, &widgets_path);
        }
        needs_taskbar_sync |= eff.needs_taskbar_sync;
        force_appbar_reapply |= eff.force_appbar_reapply;
        needs_bounds_sync |= eff.needs_bounds_sync;
        needs_hotkey_sync |= eff.needs_hotkey_sync;
        needs_widgets_sync |= eff.needs_widgets_sync;
        needs_theme_sync |= eff.needs_theme_sync;
        immediate_theme_sync |= eff.needs_theme_sync;
        needs_demand_sync |= eff.needs_demand_sync;
        should_exit |= eff.should_exit;

        poll_omni_file_search_if_changed(ctx, &mut last_omni_open, &mut last_omni_query);

        // 7-8. Drain `BgReply` and drive on-demand transient tool overlay
        while let Ok(reply) = ctx.workers.reply_rx.try_recv() {
            if handle_bg_reply(
                reply,
                ctx.state,
                ctx.surfaces,
                ctx.monitors,
                &ctx.workers.bg_tx,
                &ctx.stores,
                ctx.qr_server,
                now_ms,
            ) {
                config_mtime.mark_synced(&prefs_path, &widgets_path);
            }
        }
        drive_transient_overlay(ctx, &mut transient_overlay, &mut gif_stop_flag, &snap);

        // 9. Power Resume, TaskbarCreated, Display Topology Diff, and Startup AppBar Settle
        if startup_refit_due.is_some_and(|due| now >= due) {
            startup_refit_due = None;
            run_startup_appbar_settle(
                ctx.appbar,
                ctx.state,
                ctx.monitors,
                now,
                &mut work_area_grace_until,
                &mut deferred_appbar_resync_after_fs,
                ctx.stores.logger,
            );
        }
        if coalesced_power_resume {
            ctx.appbar.reset_reconciler();
            pending_reapply_autohide = true;
            force_appbar_reapply = true;
            display_wake_settle_until = Some(now + DISPLAY_WAKE_SETTLE);
            post_topology_resync_at = Some(now + DISPLAY_WAKE_SETTLE + Duration::from_millis(150));
            post_topology_refit_at = Some(now + DISPLAY_WAKE_SETTLE + Duration::from_millis(1500));
            needs_taskbar_sync = true;
            needs_bounds_sync = true;
        }
        if coalesced_taskbar_recreated {
            let w_win = ctx.surfaces.widgets_win.as_ref().map(|w| &w.window);
            if handle_taskbar_recreated(
                ctx.appbar,
                ctx.state,
                w_win,
                peek_tray_until_ms > now_ms,
                ctx.stores.logger,
            ) {
                work_area_grace_until = Some(now + WORK_AREA_GRACE);
            }
            post_topology_resync_at = Some(now + DISPLAY_WAKE_SETTLE + Duration::from_millis(150));
            post_topology_refit_at = Some(now + DISPLAY_WAKE_SETTLE + Duration::from_millis(1500));
            needs_bounds_sync = true;
        }
        if coalesced_display_change {
            handle_display_topology_change(
                ctx.appbar,
                ctx.state,
                ctx.monitors,
                now,
                &mut pending_reapply_autohide,
                &mut force_appbar_reapply,
                &mut display_wake_settle_until,
                &mut needs_taskbar_sync,
                &mut needs_bounds_sync,
            );
            post_topology_resync_at = Some(now + DISPLAY_WAKE_SETTLE + Duration::from_millis(150));
            post_topology_refit_at = Some(now + DISPLAY_WAKE_SETTLE + Duration::from_millis(1500));
            let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshSlowHardware);
        }
        let appbar_pos_seq = NativeAppBarManager::poschanged_event_seq();
        if appbar_pos_seq != last_appbar_pos_seq {
            last_appbar_pos_seq = appbar_pos_seq;
            if !is_tray_probe_active() && ctx.state.shell.fullscreen_monitors.is_empty() {
                pending_poschanged_check_at = Some(now + Duration::from_millis(350));
            }
        }
        if pending_poschanged_check_at.is_some_and(|due| now >= due) {
            pending_poschanged_check_at = None;
            if !is_tray_probe_active()
                && ctx.state.shell.effective_native_taskbar_hidden()
                && ctx.state.shell.fullscreen_monitors.is_empty()
                && sync_taskbar_and_appbar(
                    ctx.appbar,
                    ctx.state,
                    false,
                    false,
                    false,
                    ctx.stores.logger,
                )
            {
                work_area_grace_until = Some(now + WORK_AREA_GRACE);
                *ctx.monitors = aurora_win32::enumerate_monitors();
                ctx.state.shell.monitors =
                    ctx.monitors.iter().map(|m| m.descriptor.clone()).collect();
                needs_bounds_sync = true;
            }
        }
        if post_topology_resync_at.is_some_and(|due| now >= due) {
            post_topology_resync_at = None;
            run_post_topology_appbar_settle(
                ctx.appbar,
                ctx.state,
                ctx.monitors,
                now,
                &mut work_area_grace_until,
                ctx.stores.logger,
            );
            needs_bounds_sync = true;
            needs_widgets_sync = true;
        }
        if post_topology_refit_at.is_some_and(|due| now >= due) {
            post_topology_refit_at = None;
            refit_maximized_windows_if_safe(ctx.appbar, ctx.state);
        }

        // 10-11. Window catalog + Fullscreen/Dodge + 2.5s Native Taskbar Lockdown Guard
        let appbar_fs_seq = NativeAppBarManager::fullscreen_event_seq();
        if appbar_fs_seq != last_appbar_fs_seq {
            last_appbar_fs_seq = appbar_fs_seq;
            catalog_changed = true;
            deferred_appbar_resync_after_fs = true;
        }
        let fs_recheck_due = pending_fs_recheck_at.is_some_and(|due| now >= due);
        if fs_recheck_due {
            pending_fs_recheck_at = None;
        }
        if catalog_changed
            || fs_recheck_due
            || last_window_scan.elapsed() >= Duration::from_millis(1200)
        {
            last_window_scan = now;
            if catalog_changed {
                pending_fs_recheck_at = Some(now + Duration::from_millis(180));
            }
            refresh_window_catalog_and_fullscreen(
                ctx,
                now,
                &mut work_area_grace_until,
                display_wake_settle_until,
                &mut deferred_appbar_resync_after_fs,
            );
        }
        if peek_tray_until_ms > 0 && now_ms >= peek_tray_until_ms {
            peek_tray_until_ms = 0;
            needs_taskbar_sync = true;
        }
        if last_tb_guard.elapsed() >= Duration::from_millis(2500) {
            last_tb_guard = now;
            run_periodic_taskbar_guard(
                ctx.appbar,
                ctx.state,
                ctx.monitors,
                now,
                display_wake_settle_until,
                peek_tray_until_ms,
                &mut work_area_grace_until,
                &mut deferred_appbar_resync_after_fs,
                ctx.stores.logger,
            );
        }

        // 12. Deferred Syncs (audio hot-swap, taskbar/bounds, widgets, theme, hotkeys, demand)
        if pending_audio_device_sync_at.is_some_and(|due| now >= due) {
            pending_audio_device_sync_at = None;
            let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
                include_sessions: ctx.state.crown_expanded,
                allow_bt_hfp_mic: ctx.state.media_audio.privacy.mic_active,
            });
        }
        if needs_taskbar_sync && force_appbar_reapply {
            startup_refit_due = Some(now + Duration::from_millis(400));
        }
        apply_deferred_taskbar_and_bounds_sync(
            ctx,
            now,
            now_ms,
            peek_tray_until_ms,
            needs_taskbar_sync,
            force_appbar_reapply,
            needs_bounds_sync,
            &mut needs_widgets_sync,
            &mut pending_reapply_autohide,
            &mut pending_dock_recreate_at,
            &mut work_area_grace_until,
        );
        if needs_widgets_sync {
            ctx.surfaces
                .sync_desktop_canvas_window(ctx.monitors, ctx.state);
        }
        if needs_theme_sync {
            ctx.surfaces.sync_theme(ctx.state, immediate_theme_sync);
            pending_glass_flush_at = Some(now + Duration::from_millis(165));
        }
        if pending_glass_flush_at.is_some_and(|due| now >= due) {
            pending_glass_flush_at = None;
            if ctx.surfaces.flush_pending_optical_glass(now) {
                ctx.surfaces.mark_all_dirty();
                ctx.state.bump_all();
            }
        }
        if needs_hotkey_sync {
            resync_hotkeys(ctx);
        }
        if needs_demand_sync {
            let prev_d = ctx.workers.demand.effective();
            let next_demand = ctx.state.compute_active_demand(display_awake);
            ctx.workers.demand.set_all(next_demand);
            ctx.workers.wake_telemetry();
            let added = next_demand.effective().difference(prev_d);
            if added.contains(aurora_win32::DataDemand::AI_QUOTA) {
                let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshAiQuota(
                    ctx.state.widgets.ai_configs.clone(),
                ));
            }
            if added.contains(aurora_win32::DataDemand::MARKET) {
                let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshMarket);
            }
            if added.contains(aurora_win32::DataDemand::SYSTEM_METRICS)
                || added.contains(aurora_win32::DataDemand::AI_QUOTA)
            {
                let _ = ctx
                    .workers
                    .bg_tx
                    .try_send(BgCommand::RefreshLocalAiAndDisks);
            }
        }

        let want_watch_clicks = ctx.surfaces.crown.state.user_expanded
            || ctx.surfaces.crown.state.drop_chooser_open
            || ctx.surfaces.flyout.is_open()
            || ctx.surfaces.omni.open
            || ctx.state.widgets.canvas.has_text_focus();
        if want_watch_clicks != watching_external_clicks {
            watching_external_clicks = want_watch_clicks;
            set_watch_external_clicks(want_watch_clicks);
        }

        // 13. 1Hz Maintenance + Spring Step + Revision-Gated Render
        if ticked_new_sec {
            last_clock_sec = cur_sec;
            tick_one_hz_maintenance(
                ctx,
                cur_sec,
                now,
                now_ms,
                display_awake,
                &mut last_slow_poll,
                &mut update_checked_once,
            );
        }
        let dt = last_frame_tick.elapsed().as_secs_f32().clamp(0.001, 0.05);
        last_frame_tick = now;
        let _ = ctx.surfaces.step_springs(dt, ctx.state, now);
        ctx.surfaces
            .render_all(ctx.monitors, ctx.state, now, now_ms, false);
        hover_hub.sync_live_thumbnail(ctx.surfaces, ctx.state, ctx.dwm_preview);
        if ctx.surfaces.omni.open {
            request_missing_omni_icons(&ctx.surfaces.omni, ctx.state, &ctx.workers.bg_tx);
        }

        let wait_ms = compute_idle_wait_ms(
            ctx,
            start_instant,
            hover_hub.next_wait_ms(ctx.surfaces, now_ms),
            &[
                startup_refit_due,
                post_topology_resync_at,
                post_topology_refit_at,
                pending_poschanged_check_at,
                pending_dock_recreate_at,
                pending_audio_device_sync_at,
                pending_glass_flush_at,
                pending_fs_recheck_at,
            ],
        );
        // SAFETY: Standard kernel wait sleeping cleanly until Win32 input/message or `wait_ms`.
        unsafe {
            let _ = MsgWaitForMultipleObjectsEx(None, wait_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
    if watching_external_clicks {
        set_watch_external_clicks(false);
    }
}
