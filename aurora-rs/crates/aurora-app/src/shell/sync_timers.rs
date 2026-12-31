//! Topology bounds sync (1500 ms debounce + synthetic fallback guard), monitor-anchored
//! flyout dispatch, missing Dock/Tray BGRA icon queuing, fullscreen/dodge refresh with
//! work-area grace, and 1Hz maintenance timers.

use std::time::{Duration, Instant};

use aurora_core::MonitorDescriptor;
use aurora_ui::{DockEdge, FlyoutKind, FlyoutTarget, UiAction};
use aurora_win32::{
    analyze_fullscreen_and_dodge_with_grace, enumerate_monitors, enumerate_open_windows,
    is_real_valid_monitor, is_tray_probe_active, toggle_show_desktop_preserving_widgets,
    DataDemand,
};
use chrono::Timelike;

use crate::commands::{dispatch_ui_action, CommandContext, CommandEffects, CommandStores};
use crate::workers::BgCommand;

use super::appbar_sync::{
    effective_tb_hidden, refit_maximized_windows_if_safe, sync_taskbar_and_appbar,
};
use super::event_loop::LoopContext;
use super::fullscreen_sync::apply_fullscreen_sync_outcome;
pub use super::icon_loader::{request_missing_dock_icons, request_missing_tray_icons};
use super::node_map::map_flyout_target;
use super::topology::{
    compute_crown_bounds_tight, compute_dock_bounds_tight, update_dock_recreate_deadline,
    DOCK_RECREATE_DEBOUNCE, WORK_AREA_GRACE,
};

#[inline]
fn hide_dwm_preview(preview: &mut Option<aurora_win32::DwmLivePreviewWindow>) {
    if let Some(prev) = preview.as_mut() {
        prev.hide();
    }
}

/// Returns `true` when queued UI actions activate or launch an application window and must
/// dismiss any open `WindowHub` / DWM preview before raising the target window on click #1.
#[inline]
pub(crate) fn should_dismiss_preview_before_actions(ui_actions: &[UiAction]) -> bool {
    ui_actions.iter().any(|a| {
        matches!(
            a,
            UiAction::FocusWindow { .. }
                | UiAction::ActivateAppGroup { .. }
                | UiAction::LaunchNewInstance { .. }
        )
    })
}

/// Returns `true` when `eff` requests closing OmniSearch (`eff.close_omni` without `toggle_omni`),
/// unconditionally — even if `omni.open` already flipped to `false` inside `handle_key_down`!
#[inline]
pub(crate) fn should_close_omni_after_effects(eff: &CommandEffects) -> bool {
    !eff.toggle_omni && eff.close_omni
}

/// Dispatches queued [`UiAction`]s and applies resulting monitor-anchored flyout/island/OSD effects.
pub fn dispatch_actions_and_apply_effects(
    ctx: &mut LoopContext<'_>,
    ui_actions: Vec<UiAction>,
    return_flyout_to_parent: bool,
    now_ms: u64,
) -> CommandEffects {
    if return_flyout_to_parent {
        ctx.surfaces
            .return_flyout_to_parent(ctx.monitors, ctx.state);
    }
    if ui_actions.is_empty() {
        return CommandEffects::default();
    }
    if should_dismiss_preview_before_actions(&ui_actions) {
        hide_dwm_preview(ctx.dwm_preview);
        ctx.surfaces.close_flyout(ctx.state);
    }
    let mut cmd_ctx = CommandContext {
        state: ctx.state,
        stores: CommandStores {
            prefs: ctx.stores.prefs,
            widgets: ctx.stores.widgets,
            aurora_db: ctx.stores.aurora_db,
            clip_db: ctx.stores.clip_db,
            aux: ctx.stores.aux,
            logger: ctx.stores.logger,
        },
        audio: ctx.audio,
        qr_server: ctx.qr_server,
        dwm_preview: ctx.dwm_preview,
        bg_tx: &ctx.workers.bg_tx,
        pending_tray_probes: &ctx.workers.pending_tray_probes,
        now_ms,
        effects: Default::default(),
    };
    for act in ui_actions {
        dispatch_ui_action(&mut cmd_ctx, act);
    }
    let mut eff = cmd_ctx.effects;

    if eff.rebake_icons {
        ctx.surfaces.rebake_all_icons(ctx.state);
        ctx.state.bump_dock();
    }
    if eff.dismiss_drop_chooser {
        ctx.surfaces.crown.state.dismiss_drop_chooser();
        ctx.state.bump_crown();
    }
    if let Some(paths) = eff.open_drop_chooser_paths.take() {
        if crate::commands::drop_shelf_cmds::open_crown_drop_chooser(ctx.surfaces, ctx.state, paths)
        {
            eff.needs_demand_sync = true;
        }
    }
    if eff.toggle_show_desktop {
        let own = ctx.surfaces.collect_own_hwnds();
        let _ = toggle_show_desktop_preserving_widgets(
            &own,
            &mut ctx.state.shell.show_desktop_minimized_hwnds,
        );
    }
    if eff.toggle_island_expanded {
        let next = ctx.surfaces.crown.state.on_pill_click();
        ctx.state.crown_expanded = next;
        ctx.state.bump_crown();
        eff.needs_demand_sync = true;
    }
    if let Some(exp) = eff.set_island_expanded {
        ctx.surfaces.crown.state.set_expanded(exp);
        ctx.state.crown_expanded = exp;
        ctx.state.bump_crown();
        eff.needs_demand_sync = true;
    }
    if let Some(tab) = eff.switch_crown_tab {
        ctx.surfaces.crown.state.set_active_tab(tab);
        ctx.state.bump_crown();
    }
    if eff.return_flyout_to_parent {
        ctx.surfaces
            .return_flyout_to_parent(ctx.monitors, ctx.state);
    }
    if eff.close_overlay {
        hide_dwm_preview(ctx.dwm_preview);
        ctx.surfaces.close_flyout(ctx.state);
    }

    if eff.toggle_omni {
        if matches!(ctx.surfaces.flyout.kind, FlyoutKind::WindowHub { .. }) {
            hide_dwm_preview(ctx.dwm_preview);
            ctx.surfaces.close_flyout(ctx.state);
        }
        if let Some(m0) = ctx.monitors.first().cloned() {
            ctx.surfaces.open_or_toggle_omni(&m0, ctx.state, false);
        }
    } else if should_close_omni_after_effects(&eff) {
        ctx.surfaces.close_omni(ctx.state);
    }

    let dock_edge = DockEdge::from_pref(ctx.state.shell.prefs.effective_dock_edge());
    if let Some(m0) = ctx.monitors.first().cloned() {
        if let Some((target, anchor_opt)) = eff.open_flyout.take() {
            let kind = map_flyout_target(target.clone(), ctx.state);
            let same_toggle = ctx.surfaces.flyout.is_open()
                && matches!(
                    (&ctx.surfaces.flyout.kind, &kind),
                    (FlyoutKind::ControlCenter, FlyoutKind::ControlCenter)
                        | (FlyoutKind::SystemTray, FlyoutKind::SystemTray)
                        | (
                            FlyoutKind::CalendarAgenda { .. },
                            FlyoutKind::CalendarAgenda { .. }
                        )
                        | (FlyoutKind::Notifications, FlyoutKind::Notifications)
                );
            if same_toggle {
                ctx.surfaces.close_flyout(ctx.state);
            } else {
                if !matches!(target, FlyoutTarget::WindowHub { .. }) {
                    hide_dwm_preview(ctx.dwm_preview);
                }
                match &target {
                    FlyoutTarget::ControlCenter => {
                        let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshAudioSnapshot {
                            include_sessions: true,
                            allow_bt_hfp_mic: ctx.state.media_audio.privacy.mic_active,
                        });
                        let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshSlowHardware);
                        eff.needs_demand_sync = true;
                    }
                    FlyoutTarget::FolderStack { folder_path } => {
                        let _ = ctx.workers.bg_tx.try_send(BgCommand::ReadFolderStack {
                            path: folder_path.clone(),
                        });
                    }
                    FlyoutTarget::SystemTray => {
                        request_missing_tray_icons(ctx.state, &ctx.workers.bg_tx)
                    }
                    FlyoutTarget::ClipboardVault => {
                        ctx.state.widgets.clipboard_entries =
                            ctx.stores.clip_db.list("all", "", 24);
                        let _ = ctx.workers.bg_tx.try_send(BgCommand::CheckClipboard);
                    }
                    _ => {}
                }
                let anchor =
                    anchor_opt.unwrap_or_else(|| ctx.surfaces.default_dock_anchor_px(ctx.monitors));
                ctx.surfaces
                    .open_flyout_anchored(kind, anchor, dock_edge, ctx.monitors, ctx.state);
            }
        }
        if eff.resize_active_flyout {
            if matches!(ctx.surfaces.flyout.kind, FlyoutKind::ControlCenter) {
                let prev_tab = ctx.surfaces.flyout.control_center.active_tab;
                let (anchor, edge) = ctx.surfaces.last_flyout_anchor.unwrap_or_else(|| {
                    (ctx.surfaces.default_dock_anchor_px(ctx.monitors), dock_edge)
                });
                ctx.surfaces.open_flyout_anchored(
                    FlyoutKind::ControlCenter,
                    anchor,
                    edge,
                    ctx.monitors,
                    ctx.state,
                );
                ctx.surfaces.flyout.control_center.active_tab = prev_tab;
                ctx.state.bump_flyout();
            } else if matches!(ctx.surfaces.flyout.kind, FlyoutKind::AppContextMenu { .. }) {
                ctx.surfaces
                    .resize_active_app_context_menu(ctx.monitors, ctx.state);
            }
        }
        if let Some(anchor) = eff.open_dock_quick_menu.take() {
            ctx.surfaces.open_flyout_anchored(
                FlyoutKind::DockQuickMenu,
                anchor,
                dock_edge,
                ctx.monitors,
                ctx.state,
            );
        }
        if let Some(r) = eff.open_dock_widget_menu.take() {
            let kind = FlyoutKind::DockWidgetMenu {
                widget_id: r.widget_id,
                kind: r.kind,
                current_variant: r.current_variant,
                current_zone: r.current_zone,
            };
            ctx.surfaces
                .open_flyout_anchored(kind, r.anchor, dock_edge, ctx.monitors, ctx.state);
        }
        if let Some((group_key, anchor)) = eff.open_app_context.take() {
            if let Some(icons) = eff.jump_list_icons.take() {
                ctx.surfaces.set_jump_list_icons(&icons);
            } else {
                ctx.surfaces.clear_jump_list_icons();
            }
            ctx.surfaces.open_flyout_anchored(
                FlyoutKind::AppContextMenu { group_key },
                anchor,
                dock_edge,
                ctx.monitors,
                ctx.state,
            );
        }
        if let Some((app_key, anchor)) = eff.open_tray_context.take() {
            ctx.surfaces.open_flyout_anchored(
                FlyoutKind::TrayContextMenu { app_key },
                anchor,
                DockEdge::Right,
                ctx.monitors,
                ctx.state,
            );
        }
        if let Some(ev) = ctx.state.media_audio.active_osd.take() {
            ctx.surfaces.trigger_osd(&ev, &m0);
        }
    }
    if eff.dismiss_osd {
        ctx.surfaces.osd.dismiss();
    }
    if let Some(power_act) = eff.pending_power_action.take() {
        ctx.surfaces.close_omni(ctx.state);
        if power_act.requires_taskbar_restore() {
            ctx.surfaces.mark_clean_shutdown();
            aurora_win32::stop_tray_proxy();
            ctx.appbar.restore_native_taskbar();
            eff.should_exit = true;
        }
        crate::commands::omni_cmds::execute_windows_power_action(power_act, ctx.stores.logger);
    }
    eff
}

/// Refreshes live open windows, rebuilds stable Dock groups, requests missing BGRA icons,
/// and evaluates fullscreen/dodge suppression respecting work-area and wake-settle grace windows.
#[allow(clippy::too_many_arguments)]
pub fn refresh_window_catalog_and_fullscreen(
    ctx: &mut LoopContext<'_>,
    now: Instant,
    work_area_grace_until: &mut Option<Instant>,
    display_wake_settle_until: Option<Instant>,
    deferred_appbar_resync_after_fs: &mut bool,
) {
    let own = ctx.surfaces.collect_own_hwnds();
    let wins = enumerate_open_windows(&own, &ctx.state.shell.attention_procs);
    ctx.state.shell.open_windows = wins;
    ctx.state.rebuild_dock_groups();
    request_missing_dock_icons(ctx.state, &ctx.workers.bg_tx);

    let mon_descs: Vec<MonitorDescriptor> =
        ctx.monitors.iter().map(|m| m.descriptor.clone()).collect();
    let in_grace = work_area_grace_until.is_some_and(|u| now < u)
        || display_wake_settle_until.is_some_and(|u| now < u);
    let (fs_mons, ov_mons) = analyze_fullscreen_and_dodge_with_grace(
        &mon_descs,
        &own,
        ctx.state.shell.prefs.effective_dock_edge(),
        in_grace,
    );
    ctx.state.widgets.canvas.set_occluded(!fs_mons.is_empty());
    ctx.state.shell.fullscreen_monitors = fs_mons;
    ctx.state.shell.overlapped_monitors = ov_mons;
    let fs_out = ctx.surfaces.sync_fullscreen_visibility(ctx.state, false);
    apply_fullscreen_sync_outcome(ctx.state, fs_out);

    if *deferred_appbar_resync_after_fs
        && ctx.state.shell.fullscreen_monitors.is_empty()
        && ctx.state.shell.effective_native_taskbar_hidden()
    {
        *deferred_appbar_resync_after_fs = false;
        if sync_taskbar_and_appbar(ctx.appbar, ctx.state, false, true, false, ctx.stores.logger) {
            *work_area_grace_until = Some(now + WORK_AREA_GRACE);
            *ctx.monitors = enumerate_monitors();
            ctx.state.shell.monitors = ctx.monitors.iter().map(|m| m.descriptor.clone()).collect();
        }
    }
}

/// Applies deferred Taskbar/AppBar sync and updates Crown/Dock/Desktop bounds while skipping
/// synthetic `PRIMARY_FALLBACK` monitor coordinates and debouncing dock recreation at `1500 ms`.
#[allow(clippy::too_many_arguments)]
pub fn apply_deferred_taskbar_and_bounds_sync(
    ctx: &mut LoopContext<'_>,
    now: Instant,
    now_ms: u64,
    peek_tray_until_ms: u64,
    needs_taskbar_sync: bool,
    force_appbar_reapply: bool,
    mut needs_bounds_sync: bool,
    needs_widgets_sync: &mut bool,
    pending_reapply_autohide: &mut bool,
    pending_dock_recreate_at: &mut Option<Instant>,
    work_area_grace_until: &mut Option<Instant>,
) {
    if needs_taskbar_sync && !is_tray_probe_active() {
        let peek_active = peek_tray_until_ms > now_ms;
        let reapply = std::mem::take(pending_reapply_autohide);
        if sync_taskbar_and_appbar(
            ctx.appbar,
            ctx.state,
            peek_active,
            force_appbar_reapply,
            reapply,
            ctx.stores.logger,
        ) {
            *work_area_grace_until = Some(now + WORK_AREA_GRACE);
        }
        *ctx.monitors = enumerate_monitors();
        ctx.state.shell.monitors = ctx.monitors.iter().map(|m| m.descriptor.clone()).collect();
        needs_bounds_sync = true;
    }
    if pending_dock_recreate_at.is_some_and(|due| now >= due) {
        needs_bounds_sync = true;
    }
    if !needs_bounds_sync || ctx.monitors.is_empty() {
        return;
    }

    let is_synthetic_fallback =
        ctx.monitors.len() == 1 && !is_real_valid_monitor(&ctx.monitors[0].descriptor);
    if is_synthetic_fallback {
        return;
    }

    let p_mon = &ctx.monitors[0];
    ctx.surfaces.crown.monitor_id = p_mon.descriptor.device_id.clone();
    let crown_b = compute_crown_bounds_tight(
        p_mon,
        ctx.surfaces.crown.expanded_bounds_active,
        ctx.surfaces.crown.maximized_bounds_active,
    );
    let _ = ctx.surfaces.crown.window.apply_bounds_and_dpi(
        &ctx.surfaces.gpu,
        crown_b,
        p_mon.descriptor.scale_factor() as f32,
    );
    ctx.surfaces.crown.state.on_bounds_changed(now_ms);

    let edge = ctx.state.shell.prefs.effective_dock_edge();
    let tb_hidden = effective_tb_hidden(ctx.appbar, ctx.state);
    if update_dock_recreate_deadline(
        pending_dock_recreate_at,
        ctx.surfaces.docks.len(),
        ctx.monitors.len(),
        now,
        DOCK_RECREATE_DEBOUNCE,
    ) {
        let peek_active = peek_tray_until_ms > now_ms;
        ctx.surfaces
            .recreate_docks(ctx.monitors, ctx.state, tb_hidden, false);
        if sync_taskbar_and_appbar(
            ctx.appbar,
            ctx.state,
            peek_active,
            true,
            true,
            ctx.stores.logger,
        ) {
            *work_area_grace_until = Some(now + WORK_AREA_GRACE);
        }
        *ctx.monitors = enumerate_monitors();
        ctx.state.shell.monitors = ctx.monitors.iter().map(|m| m.descriptor.clone()).collect();
        refit_maximized_windows_if_safe(ctx.appbar, ctx.state);
    } else if ctx.surfaces.docks.len() == ctx.monitors.len() {
        for (d, mon) in ctx.surfaces.docks.iter_mut().zip(ctx.monitors.iter()) {
            d.monitor_id = mon.descriptor.device_id.clone();
            let db = compute_dock_bounds_tight(
                mon,
                edge,
                tb_hidden,
                ctx.state.shell.prefs.dock_scale_percent,
                false,
            );
            let _ = d.window.apply_bounds_and_dpi(
                &ctx.surfaces.gpu,
                db,
                mon.descriptor.scale_factor() as f32,
            );
        }
    }
    let fs_out = ctx.surfaces.sync_fullscreen_visibility(ctx.state, false);
    apply_fullscreen_sync_outcome(ctx.state, fs_out);
    *needs_widgets_sync = true;
    ctx.state.bump_all();
}

/// Executes 1Hz lightweight maintenance (clock revision, Pomodoro, alert expiry, demand-gated slow polls).
#[allow(clippy::too_many_arguments)]
pub fn tick_one_hz_maintenance(
    ctx: &mut LoopContext<'_>,
    cur_sec: i64,
    now: Instant,
    now_ms: u64,
    display_awake: bool,
    last_slow_poll: &mut Instant,
    update_checked_once: &mut bool,
) {
    if ctx.state.shell.prefs.show_clock_seconds || cur_sec % 60 == 0 {
        ctx.state.bump_dock();
        ctx.state.bump_widgets();
    }
    if display_awake && ctx.state.media_audio.is_media_playing_with_duration() {
        let live_sec = ctx.state.media_audio.live_media_info(now).position_secs;
        if ctx.state.media_audio.last_live_media_sec != Some(live_sec) {
            ctx.state.media_audio.last_live_media_sec = Some(live_sec);
            ctx.state.bump_dock();
            ctx.state.bump_widgets();
            let crown_media = ctx.state.crown_expanded
                || ctx.surfaces.crown.state.user_expanded
                || ctx.state.shell.prefs.effective_island_idle_mode() == "media-ambient";
            if crown_media {
                ctx.state.bump_crown();
            }
            if ctx.state.flyout_open || ctx.surfaces.flyout.is_open() {
                ctx.state.bump_flyout();
            }
        }
    }
    if ctx.state.shell.gif_recording {
        ctx.state.shell.gif_elapsed_secs = ctx.state.shell.gif_elapsed_secs.saturating_add(1);
    }
    if ctx.state.widgets.tick_pomodoro_second() {
        ctx.state.bump_all();
    }
    if display_awake && cur_sec % 2 == 0 {
        let _ = ctx.workers.bg_tx.try_send(BgCommand::CheckClipboard);
    }
    if display_awake && cur_sec % 30 == 0 && ctx.state.telemetry.metrics.battery_present {
        let prev = (
            ctx.state.telemetry.metrics.battery_present,
            ctx.state.telemetry.metrics.is_charging,
        );
        let next = aurora_win32::query_system_power_status();
        super::replies::apply_live_power_status(
            ctx.surfaces,
            ctx.state,
            ctx.monitors,
            prev,
            next,
            true,
        );
    }
    if display_awake {
        let active_app = ctx
            .state
            .shell
            .open_windows
            .iter()
            .find(|w| w.is_active)
            .map(|w| {
                w.process_name
                    .strip_suffix(".exe")
                    .or_else(|| w.process_name.strip_suffix(".EXE"))
                    .unwrap_or(&w.process_name)
                    .to_string()
            });
        ctx.state.telemetry.tick_screen_time(active_app.as_deref());
    }
    if display_awake && last_slow_poll.elapsed() >= Duration::from_secs(120) {
        *last_slow_poll = now;
        let eff_d = ctx.workers.demand.effective();
        if eff_d.contains(DataDemand::AI_QUOTA) {
            let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshAiQuota(
                ctx.state.widgets.ai_configs.clone(),
            ));
        }
        if eff_d.contains(DataDemand::AI_QUOTA) || eff_d.contains(DataDemand::SYSTEM_METRICS) {
            let _ = ctx
                .workers
                .bg_tx
                .try_send(BgCommand::RefreshLocalAiAndDisks);
        }
        if eff_d.contains(DataDemand::MARKET) {
            let _ = ctx.workers.bg_tx.try_send(BgCommand::RefreshMarket);
        }
        if !*update_checked_once && ctx.state.shell.prefs.auto_check_updates_enabled {
            *update_checked_once = true;
            let _ = ctx.workers.bg_tx.try_send(BgCommand::CheckUpdates(
                ctx.state.shell.prefs.update_manifest_url.clone(),
            ));
        }
        if ctx.state.shell.prefs.auto_day_night_theme {
            let target = ctx
                .state
                .shell
                .resolve_day_night_theme_for_hour(chrono::Local::now().hour());
            if target != ctx.state.shell.theme_id {
                ctx.state.shell.theme_id = target;
                ctx.surfaces.sync_theme(ctx.state, false);
                ctx.state.bump_all();
            }
        }
    }
    if ctx.state.notifications.active_island_toast.is_some()
        && now_ms >= ctx.state.notifications.island_toast_until_ms
    {
        ctx.state.notifications.active_island_toast = None;
        ctx.state.bump_crown();
    }
    if ctx.state.media_audio.active_bt_popin.is_some()
        && now_ms >= ctx.state.media_audio.bt_popin_until_ms
    {
        ctx.state.media_audio.active_bt_popin = None;
        ctx.state.bump_crown();
    }
    let _ = ctx.surfaces.glass_policy.poll_trial_now();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use crate::workers::BgSender;
    use aurora_core::ShellRuntimePreferences;
    use aurora_storage::{
        AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger, ShellPreferencesStore,
        WidgetsLayoutStore,
    };
    use aurora_ui::{OmniSearchState, NODE_OMNI_ESC};
    use aurora_win32::{CoreAudioController, LanQrShareServer};
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn omnisearch_escape_and_esc_pill_always_execute_close_omni_even_after_omni_open_flips_false() {
        let dir = std::env::temp_dir().join(format!("aurora_omni_esc_reg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.join("clip.db")));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let mut state = AppState::in_memory_default(ShellRuntimePreferences::default());
        let mut audio = CoreAudioController::new();
        let mut qr_server = LanQrShareServer::new();
        let mut dwm_preview = None;
        let (tx, _rx) = crossbeam_channel::unbounded();
        let bg_tx = BgSender {
            fast: tx.clone(),
            slow: tx.clone(),
            search: tx,
        };
        let pending = Arc::new(AtomicUsize::new(0));

        // 1. VK_ESCAPE inside OmniSearch flips `omni.open = false` AND returns `CloseOmniSearch`.
        let mut omni = OmniSearchState::new();
        omni.open_fresh();
        assert!(omni.open);
        let act = omni.handle_key_down(0x1B, false, false).unwrap();
        assert_eq!(act, UiAction::CloseOmniSearch);
        assert!(
            !omni.open,
            "reproduces exact P0 condition where omni.open is already false before effect dispatch"
        );

        let mut cmd_ctx = CommandContext {
            state: &mut state,
            stores: CommandStores {
                prefs: &prefs_store,
                widgets: &widgets_store,
                aurora_db: &aurora_db,
                clip_db: &clip_db,
                aux: &aux_store,
                logger: &logger,
            },
            audio: &mut audio,
            qr_server: &mut qr_server,
            dwm_preview: &mut dwm_preview,
            bg_tx: &bg_tx,
            pending_tray_probes: &pending,
            now_ms: 1_000,
            effects: Default::default(),
        };
        dispatch_ui_action(&mut cmd_ctx, act);
        assert!(cmd_ctx.effects.close_omni);
        assert!(
            should_close_omni_after_effects(&cmd_ctx.effects),
            "sync_timers must unconditionally invoke close_omni even when omni.open is already false"
        );

        // 2. Clicking the clickable `ESC` pill follows the exact same unconditional close path.
        omni.open_fresh();
        let pill_act = omni.handle_node_click(NODE_OMNI_ESC).unwrap();
        assert_eq!(pill_act, UiAction::CloseOmniSearch);
        assert!(!omni.open);
        cmd_ctx.effects = Default::default();
        dispatch_ui_action(&mut cmd_ctx, pill_act);
        assert!(should_close_omni_after_effects(&cmd_ctx.effects));

        // 3. Dock app activation dismisses Hover Preview before focusing app on Click #1.
        assert!(should_dismiss_preview_before_actions(&[
            UiAction::ActivateAppGroup {
                group_key: "code".into()
            }
        ]));
        assert!(should_dismiss_preview_before_actions(&[
            UiAction::FocusWindow { hwnd: 42 }
        ]));
        assert!(should_dismiss_preview_before_actions(&[
            UiAction::LaunchNewInstance {
                group_key: "code".into()
            }
        ]));
        assert!(!should_dismiss_preview_before_actions(&[
            UiAction::ToggleStartLauncher
        ]));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
