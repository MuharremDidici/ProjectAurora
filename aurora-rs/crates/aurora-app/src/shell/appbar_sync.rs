//! Native Windows 11 taskbar suppression, `WorkAreaReconciler`-backed AppBar sync,
//! `ABN_FULLSCREENAPP` safe coexistence, `TaskbarCreated` re-attachment, and deterministic
//! maximized-window refit so maximized apps never sit behind the Dock.

use std::time::Instant;

use aurora_core::MonitorDescriptor;
use aurora_storage::PrivacySafeLogger;
use aurora_win32::{
    ensure_tray_proxy_topmost, enumerate_monitors, is_tray_probe_active, start_tray_proxy,
    stop_tray_proxy, LiveMonitorHandle, NativeAppBarManager,
};

use crate::state::AppState;

use super::topology::{display_topology_changed, DISPLAY_WAKE_SETTLE, WORK_AREA_GRACE};

/// Returns `true` when Aurora is actively suppressing the native Windows taskbar.
pub fn effective_tb_hidden(appbar: &NativeAppBarManager, state: &AppState) -> bool {
    appbar.is_native_taskbar_suppressed() && !state.shell.diag_safe_mode
}

/// Returns `true` when AppBar WorkArea reservation should be active right now.
pub fn should_reserve_work_area(state: &AppState) -> bool {
    state.shell.effective_reserve_dock_work_area_runtime()
        && state.shell.prefs.effective_dock_mode() == "AlwaysVisible"
}

/// Synchronizes native taskbar suppression and AppBar WorkArea reservation using
/// `apply_dock_reservation_detailed` (preserving `WorkAreaReconciler` circuit-breaker backoff
/// and `refit_mismatched_maximized_windows_once`).
///
/// Pass `force_reapply = true` on startup, display topology/DPI change, wake resume,
/// Explorer restart, or Dock layout preference changes so AppBar negotiates immediately and
/// already-maximized windows shrink cleanly ABOVE the Dock!
pub fn sync_taskbar_and_appbar(
    appbar: &mut NativeAppBarManager,
    state: &AppState,
    peek_active: bool,
    force_reapply: bool,
    reapply_autohide: bool,
    logger: &PrivacySafeLogger,
) -> bool {
    let hide_tb = state.shell.prefs.hide_native_taskbar_while_active
        && !peek_active
        && !state.shell.diag_safe_mode;

    if hide_tb {
        if !appbar.is_native_taskbar_suppressed() {
            appbar.hide_native_taskbar();
        } else {
            appbar.enforce_native_taskbar_suppressed(None);
        }
        let reserve = should_reserve_work_area(state);
        let edge = state.shell.prefs.effective_dock_edge();
        let density = state.shell.prefs.effective_dock_density();
        let arch = state.shell.prefs.effective_shell_architecture();
        let bar_layout = state.shell.prefs.effective_dock_bar_layout();
        let outcome = appbar.apply_dock_reservation_detailed(
            edge,
            state.shell.prefs.dock_scale_percent,
            reserve,
            density,
            arch,
            bar_layout,
            force_reapply,
            reapply_autohide,
        );
        if let Some(ev) = outcome.log_event.as_deref() {
            if ev.contains("backoff_paused") || ev.contains("fallback_spi") {
                logger.warn("APPBAR", "WORK_AREA_SYNC", ev);
            } else if !ev.starts_with("backoff_wait_ms=") {
                logger.info("APPBAR", "WORK_AREA_SYNC", ev);
            }
        }
        if outcome.converged && reserve && (outcome.work_area_changed || force_reapply) {
            appbar.refit_mismatched_maximized_windows_once(&state.shell.fullscreen_monitors);
        }
        outcome.work_area_changed
    } else if appbar.is_native_taskbar_suppressed() {
        stop_tray_proxy();
        appbar.restore_native_taskbar();
        true
    } else {
        false
    }
}

/// Runs a safe one-shot refit pass for maximized windows once Explorer settles `ABS_AUTOHIDE`
/// (skipped whenever any monitor has an active fullscreen application).
pub fn refit_maximized_windows_if_safe(appbar: &mut NativeAppBarManager, state: &AppState) {
    if effective_tb_hidden(appbar, state)
        && should_reserve_work_area(state)
        && state.shell.fullscreen_monitors.is_empty()
    {
        appbar.refit_mismatched_maximized_windows_once(&state.shell.fullscreen_monitors);
    }
}

/// Handles Windows `TaskbarCreated` broadcast after `explorer.exe` restarts:
/// resets the reconciler, re-attaches AppBar reservations, ensures tray proxy Z-order,
/// and re-suppresses the native taskbar cleanly.
pub fn handle_taskbar_recreated(
    appbar: &mut NativeAppBarManager,
    state: &AppState,
    widgets_win: Option<&aurora_ui::ShellOverlayWindow>,
    peek_active: bool,
    logger: &PrivacySafeLogger,
) -> bool {
    logger.info(
        "APPBAR",
        "TASKBAR_CREATED",
        "Re-attaching AppBar reservation, desktop owner, and tray proxy after Explorer restart",
    );
    appbar.reset_reconciler();
    if let Some(w) = widgets_win {
        let _ = w.rebind_desktop_owner();
    }
    if state.shell.effective_native_taskbar_hidden() {
        let _ = start_tray_proxy();
        ensure_tray_proxy_topmost();
    }
    sync_taskbar_and_appbar(appbar, state, peek_active, true, true, logger)
}

/// Runs the one-shot startup AppBar settle + maximized-window refit + monitor refresh.
pub fn run_startup_appbar_settle(
    appbar: &mut NativeAppBarManager,
    state: &mut AppState,
    monitors: &mut Vec<LiveMonitorHandle>,
    now: Instant,
    work_area_grace_until: &mut Option<Instant>,
    deferred_appbar_resync_after_fs: &mut bool,
    logger: &PrivacySafeLogger,
) {
    if !state.shell.effective_native_taskbar_hidden() {
        return;
    }
    if state.shell.fullscreen_monitors.is_empty() {
        if sync_taskbar_and_appbar(appbar, state, false, true, false, logger) {
            *work_area_grace_until = Some(now + WORK_AREA_GRACE);
            *monitors = enumerate_monitors();
            state.shell.monitors = monitors.iter().map(|m| m.descriptor.clone()).collect();
        }
        refit_maximized_windows_if_safe(appbar, state);
    } else {
        *deferred_appbar_resync_after_fs = true;
    }
}

/// Periodic 2.5s native taskbar suppression & AppBar drift guard (skipped while waking,
/// probing tray menus, peeking native tray, or hosting a fullscreen app).
#[allow(clippy::too_many_arguments)]
pub fn run_periodic_taskbar_guard(
    appbar: &mut NativeAppBarManager,
    state: &mut AppState,
    monitors: &mut Vec<LiveMonitorHandle>,
    now: Instant,
    display_wake_settle_until: Option<Instant>,
    peek_tray_until_ms: u64,
    work_area_grace_until: &mut Option<Instant>,
    deferred_appbar_resync_after_fs: &mut bool,
    logger: &PrivacySafeLogger,
) {
    let in_wake = display_wake_settle_until.is_some_and(|u| now < u);
    if in_wake
        || is_tray_probe_active()
        || !state.shell.effective_native_taskbar_hidden()
        || peek_tray_until_ms != 0
    {
        return;
    }
    appbar.enforce_native_taskbar_suppressed(None);
    if state.shell.fullscreen_monitors.is_empty() {
        if sync_taskbar_and_appbar(appbar, state, false, false, false, logger) {
            *work_area_grace_until = Some(now + WORK_AREA_GRACE);
            *monitors = enumerate_monitors();
            state.shell.monitors = monitors.iter().map(|m| m.descriptor.clone()).collect();
        }
    } else {
        *deferred_appbar_resync_after_fs = true;
    }
}

/// Runs a forced post-topology AppBar settle & maximized-window refit once Windows/Explorer
/// finishes settling after a monitor hot-plug, wake, DPI shift, or `ABN_POSCHANGED`.
pub fn run_post_topology_appbar_settle(
    appbar: &mut NativeAppBarManager,
    state: &mut AppState,
    monitors: &mut Vec<LiveMonitorHandle>,
    now: Instant,
    work_area_grace_until: &mut Option<Instant>,
    logger: &PrivacySafeLogger,
) {
    if is_tray_probe_active() || !state.shell.effective_native_taskbar_hidden() {
        return;
    }
    appbar.reset_reconciler();
    if sync_taskbar_and_appbar(appbar, state, false, true, true, logger) {
        *work_area_grace_until = Some(now + WORK_AREA_GRACE);
    }
    *monitors = enumerate_monitors();
    state.shell.monitors = monitors.iter().map(|m| m.descriptor.clone()).collect();
    refit_maximized_windows_if_safe(appbar, state);
}

/// Re-enumerates live monitors on `WM_DISPLAYCHANGE`, triggering AppBar & bounds resync only
/// when real display topology `(device_id, bounds, dpi)` changed.
#[allow(clippy::too_many_arguments)]
pub fn handle_display_topology_change(
    appbar: &mut NativeAppBarManager,
    state: &mut AppState,
    monitors: &mut Vec<LiveMonitorHandle>,
    now: Instant,
    pending_reapply_autohide: &mut bool,
    force_appbar_reapply: &mut bool,
    display_wake_settle_until: &mut Option<Instant>,
    needs_taskbar_sync: &mut bool,
    needs_bounds_sync: &mut bool,
) {
    let fresh = enumerate_monitors();
    let fresh_descs: Vec<MonitorDescriptor> = fresh.iter().map(|m| m.descriptor.clone()).collect();
    let topo_changed = display_topology_changed(&state.shell.monitors, &fresh_descs);
    *monitors = fresh;
    state.shell.monitors = fresh_descs;
    if topo_changed {
        appbar.reset_reconciler();
        *pending_reapply_autohide = true;
        *force_appbar_reapply = true;
        *display_wake_settle_until = Some(now + DISPLAY_WAKE_SETTLE);
        *needs_taskbar_sync = true;
        *needs_bounds_sync = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::ShellRuntimePreferences;

    #[test]
    fn work_area_reservation_defaults_to_true_and_respects_safe_mode_and_autohide() {
        let prefs = ShellRuntimePreferences {
            reserve_dock_work_area: None, // unset defaults to true!
            ..Default::default()
        };
        let mut st = AppState::in_memory_default(prefs);
        assert!(should_reserve_work_area(&st));

        st.shell.diag_safe_mode = true;
        assert!(!should_reserve_work_area(&st));

        st.shell.diag_safe_mode = false;
        st.shell.prefs.dock_visibility_mode = Some("AutoHide".into());
        assert!(!should_reserve_work_area(&st));

        st.shell.prefs.dock_visibility_mode = Some("AlwaysVisible".into());
        st.shell.prefs.reserve_dock_work_area = Some(false);
        assert!(!should_reserve_work_area(&st));
    }
}
