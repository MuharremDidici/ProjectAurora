//! Interactive Desktop Widgets pointer/wheel dispatch (`WIDGETS_WIN_ID`), Edit Mode
//! Z-order & persistence lifecycle, and `DesktopWidgetAction` host execution (Bug #4).

use aurora_render::RectF;
use aurora_ui::{A11yCommand, UiAction, WindowEvent};
use aurora_widgets::{estimate_card_size_dip, DesktopCanvasEvent};
use aurora_win32::{CoreAudioController, LiveMonitorHandle};
use crossbeam_channel::Receiver;

use crate::commands::CommandStores;
use crate::state::AppState;
use crate::watchdog::spawn_settings_studio_process;
use crate::workers::WorkerRuntime;

use super::hit_dispatch::{handle_a11y_command, handle_window_event};
use super::surfaces::{ShellSurfaces, WIDGETS_WIN_ID};
use super::topology::select_widgets_monitor;
pub use super::widgets_actions::{execute_desktop_widget_action, persist_widgets_doc};

/// Coalesced display/power/UI flags returned by draining `win_rx` and `a11y_rx`.
#[derive(Debug, Default)]
pub struct OverlayDrainFlags {
    pub display_change: bool,
    pub dpi_changed: bool,
    pub taskbar_recreated: bool,
    pub power_resume: bool,
    pub return_flyout_to_parent: bool,
    pub resize_app_context: bool,
    pub needs_widgets_sync: bool,
    pub needs_demand_sync: bool,
    pub widgets_committed: bool,
    pub handled_escape: bool,
}

/// Drains all pending `WindowEvent`s (routing `WIDGETS_WIN_ID` into `DesktopCanvas` and
/// other surfaces into `handle_window_event`) plus UIA `A11yCommand`s in one pass.
#[allow(clippy::too_many_arguments)]
pub fn drain_overlay_and_a11y_events(
    win_rx: &Receiver<WindowEvent>,
    a11y_rx: &Receiver<A11yCommand>,
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    monitors: &[LiveMonitorHandle],
    stores: &CommandStores<'_>,
    audio: &mut CoreAudioController,
    workers: &WorkerRuntime,
    display_awake: &mut bool,
    now_ms: u64,
    ui_actions: &mut Vec<UiAction>,
) -> OverlayDrainFlags {
    let mut flags = OverlayDrainFlags::default();
    while let Ok(wev) = win_rx.try_recv() {
        match wev {
            WindowEvent::DisplayChanged => flags.display_change = true,
            WindowEvent::TaskbarRecreated => flags.taskbar_recreated = true,
            WindowEvent::PowerResumed | WindowEvent::SessionUnlocked => {
                flags.power_resume = true;
                *display_awake = true;
                flags.needs_demand_sync = true;
            }
            WindowEvent::DisplayPowerChanged {
                is_display_off,
                is_wake,
                ..
            } => {
                *display_awake = !is_display_off;
                workers.demand.set_display_awake(*display_awake);
                if is_display_off {
                    surfaces.trim_gpu_driver_memory();
                }
                if is_wake {
                    flags.power_resume = true;
                    workers.wake_telemetry();
                    workers.refresh_media();
                }
            }
            WindowEvent::PowerChanged => {
                let prev = (
                    state.telemetry.metrics.battery_present,
                    state.telemetry.metrics.is_charging,
                );
                let next = aurora_win32::query_system_power_status();
                super::replies::apply_live_power_status(
                    surfaces, state, monitors, prev, next, true,
                );
                workers.wake_telemetry();
            }
            other => {
                let w_out =
                    handle_widgets_window_event(surfaces, state, monitors, stores, audio, &other);
                if w_out.handled {
                    flags.widgets_committed |= w_out.widgets_committed || w_out.needs_widgets_sync;
                    flags.needs_widgets_sync |= w_out.needs_widgets_sync;
                    flags.needs_demand_sync |= w_out.needs_demand_sync;
                } else {
                    let res = handle_window_event(surfaces, state, other, now_ms);
                    ui_actions.extend(res.actions);
                    flags.return_flyout_to_parent |= res.return_flyout_to_parent;
                    flags.resize_app_context |= res.resize_app_context;
                    flags.needs_demand_sync |= res.needs_demand_sync;
                    flags.handled_escape |= res.handled_escape;
                    flags.dpi_changed |= res.dpi_changed;
                }
            }
        }
    }
    while let Ok(acmd) = a11y_rx.try_recv() {
        if let Some(act) = handle_a11y_command(surfaces, state, acmd) {
            ui_actions.push(act);
        }
    }
    flags
}

/// Side-effect flags emitted when routing a `WIDGETS_WIN_ID` pointer/wheel/keyboard event.
#[derive(Debug, Default, Clone, Copy)]
pub struct WidgetsInputOutcome {
    pub handled: bool,
    pub widgets_committed: bool,
    pub needs_widgets_sync: bool,
    pub needs_demand_sync: bool,
}

/// Toggles Desktop Widgets Edit Mode cleanly: when entering Edit Mode, ensures desktop
/// widgets are enabled and unlocked so drag/resize handles respond immediately.
pub fn toggle_desktop_widgets_edit_mode(state: &mut AppState, stores: &CommandStores<'_>) {
    let next = !state.widgets.canvas.edit_mode;
    state.widgets.canvas.set_edit_mode(next);
    if next {
        state.shell.prefs.widgets_enabled = true;
        state.shell.prefs.widgets_locked = false;
        state.widgets.canvas.set_locked(false);
        stores.prefs.save(&state.shell.prefs);
    } else {
        persist_widgets_doc(state, stores);
        crate::commands::system_cmds::broadcast_widgets_changed();
    }
    state.bump_widgets();
}

/// Returns `true` when physical point `(px, py)` lands inside the currently text-focused
/// Desktop Widget card (so outside clicks clear text focus and commit edits on click #1).
pub fn is_point_inside_focused_desktop_widget(
    surfaces: &ShellSurfaces,
    state: &AppState,
    px: i32,
    py: i32,
) -> bool {
    let Some(focus) = state.widgets.canvas.text_focus() else {
        return false;
    };
    let Some(entry) = surfaces.widgets_win.as_ref() else {
        return false;
    };
    if !entry.window.visible {
        return false;
    }
    let sr = entry.window.screen_rect_px();
    if px < sr.x || px >= sr.right() || py < sr.y || py >= sr.bottom() {
        return false;
    }
    let s = entry.window.dpi_scale.max(1.0);
    let cx = (px - sr.x) as f32 / s + entry.origin_x_dip;
    let cy = (py - sr.y) as f32 / s + entry.origin_y_dip;
    state
        .widgets
        .canvas
        .widgets
        .iter()
        .find(|w| w.id == focus.widget_id)
        .is_some_and(|w| {
            let (cw, ch) = estimate_card_size_dip(w);
            let wx = if w.x < 0 {
                state.widgets.canvas.viewport_w_dip + w.x as f32
            } else {
                w.x as f32
            };
            RectF::new(wx, w.y as f32, cw, ch).contains(cx, cy)
        })
}

/// Clears active Desktop Widget text focus, commits pending Notes/Countdown edits atomically,
/// and immediately restores `allow_activate(false)` on normal-mode `widgets_win`.
pub fn clear_widgets_text_focus_and_commit(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    stores: &CommandStores<'_>,
    audio: &mut CoreAudioController,
) -> bool {
    if !state.widgets.canvas.has_text_focus() {
        return false;
    }
    let ev = state.widgets.canvas.clear_text_focus();
    let mut out = WidgetsInputOutcome::default();
    apply_canvas_event(state, stores, audio, ev, &mut out);
    if !state.widgets.canvas.edit_mode {
        if let Some(ref entry) = surfaces.widgets_win {
            entry.window.set_allow_activate(false);
        }
    }
    surfaces.sync_external_click_watch(state);
    state.bump_widgets();
    out.widgets_committed
}

/// Routes pointer, wheel, keyboard, IME, and deactivation events on `WIDGETS_WIN_ID` into
/// `state.widgets.canvas`, managing transient activation ONLY while inline text focus is active.
pub fn handle_widgets_window_event(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    monitors: &[LiveMonitorHandle],
    stores: &CommandStores<'_>,
    audio: &mut CoreAudioController,
    ev: &WindowEvent,
) -> WidgetsInputOutcome {
    let win_id = match *ev {
        WindowEvent::MouseMove { win_id, .. }
        | WindowEvent::MouseLeave { win_id }
        | WindowEvent::LeftDown { win_id, .. }
        | WindowEvent::DoubleClick { win_id, .. }
        | WindowEvent::LeftUp { win_id, .. }
        | WindowEvent::RightClick { win_id, .. }
        | WindowEvent::Wheel { win_id, .. }
        | WindowEvent::KeyDown { win_id, .. }
        | WindowEvent::CharInput { win_id, .. }
        | WindowEvent::ImeComposition { win_id, .. }
        | WindowEvent::ImeEnd { win_id }
        | WindowEvent::Deactivated { win_id } => win_id,
        _ => return WidgetsInputOutcome::default(),
    };
    if win_id != WIDGETS_WIN_ID {
        return WidgetsInputOutcome::default();
    }

    let mut out = WidgetsInputOutcome {
        handled: true,
        ..Default::default()
    };

    let Some(entry) = surfaces.widgets_win.as_ref() else {
        return out;
    };
    let origin_x = entry.origin_x_dip;
    let origin_y = entry.origin_y_dip;
    let mon = select_widgets_monitor(monitors, &state.shell.prefs.widgets_monitor_id);
    let vp = if let Some(m) = mon {
        let s = m.descriptor.scale_factor().max(1.0) as f32;
        RectF::new(
            0.0,
            0.0,
            (m.descriptor.work_area.width as f32 / s).max(640.0),
            (m.descriptor.work_area.height as f32 / s).max(480.0),
        )
    } else {
        RectF::new(
            0.0,
            0.0,
            state.widgets.canvas.viewport_w_dip,
            state.widgets.canvas.viewport_h_dip,
        )
    };
    state.widgets.canvas.set_viewport(vp.w, vp.h);

    let had_text_focus = state.widgets.canvas.has_text_focus();
    match ev {
        WindowEvent::LeftDown { x_dip, y_dip, .. }
        | WindowEvent::DoubleClick { x_dip, y_dip, .. } => {
            let cev = state.widgets.canvas.handle_mouse_down(
                *x_dip + origin_x,
                *y_dip + origin_y,
                vp,
                false,
            );
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::RightClick { x_dip, y_dip, .. } => {
            let cev = state.widgets.canvas.handle_mouse_down(
                *x_dip + origin_x,
                *y_dip + origin_y,
                vp,
                true,
            );
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::MouseMove { x_dip, y_dip, .. } => {
            let cev =
                state
                    .widgets
                    .canvas
                    .handle_mouse_move(*x_dip + origin_x, *y_dip + origin_y, vp);
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::LeftUp { x_dip, y_dip, .. } => {
            let cev =
                state
                    .widgets
                    .canvas
                    .handle_mouse_up(*x_dip + origin_x, *y_dip + origin_y, vp);
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::Wheel {
            x_dip,
            y_dip,
            delta,
            ..
        } => {
            let cev =
                state
                    .widgets
                    .canvas
                    .handle_wheel(*x_dip + origin_x, *y_dip + origin_y, *delta);
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::KeyDown { vk, ctrl, .. } => {
            let cev = state.widgets.canvas.handle_key_down(u32::from(*vk), *ctrl);
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::CharInput { ch, .. } => {
            let cev = state.widgets.canvas.handle_char(*ch);
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        WindowEvent::ImeComposition {
            committed: Some(text),
            ..
        } => {
            for ch in text.chars() {
                let cev = state.widgets.canvas.handle_char(ch);
                apply_canvas_event(state, stores, audio, cev, &mut out);
            }
        }
        WindowEvent::ImeEnd { .. } => {
            if state.widgets.canvas.has_text_focus() {
                state.bump_widgets();
            }
        }
        WindowEvent::Deactivated { .. } if state.widgets.canvas.has_text_focus() => {
            let cev = state.widgets.canvas.clear_text_focus();
            apply_canvas_event(state, stores, audio, cev, &mut out);
        }
        _ => {}
    }

    let has_text_focus = state.widgets.canvas.has_text_focus();
    if let Some(ref entry) = surfaces.widgets_win {
        if !had_text_focus && has_text_focus {
            entry.window.set_allow_activate(true);
            aurora_win32::force_foreground_window(entry.window.hwnd);
            aurora_win32::set_watch_external_clicks(true);
        } else if had_text_focus && !has_text_focus && !state.widgets.canvas.edit_mode {
            entry.window.set_allow_activate(false);
            surfaces.sync_external_click_watch(state);
        }
    }
    out
}

fn apply_canvas_event(
    state: &mut AppState,
    stores: &CommandStores<'_>,
    audio: &mut CoreAudioController,
    ev: DesktopCanvasEvent,
    out: &mut WidgetsInputOutcome,
) {
    match ev {
        DesktopCanvasEvent::None => {}
        DesktopCanvasEvent::Redraw => {
            state.bump_widgets();
        }
        DesktopCanvasEvent::LayoutCommitted => {
            state.shell.prefs.widgets_snap_grid = state.widgets.canvas.snap_enabled;
            state.shell.prefs.widgets_locked = state.widgets.canvas.is_locked();
            stores.prefs.save(&state.shell.prefs);
            persist_widgets_doc(state, stores);
            crate::commands::system_cmds::broadcast_widgets_changed();
            state.bump_widgets();
            out.widgets_committed = true;
            out.needs_widgets_sync = true;
            out.needs_demand_sync = true;
        }
        DesktopCanvasEvent::ToggleEditMode => {
            // `DesktopCanvas::handle_mouse_down` (right-click) and `Esc` already mutated
            // `canvas.edit_mode`; sync prefs/persistence from the updated flag without double-toggling.
            if state.widgets.canvas.edit_mode {
                state.shell.prefs.widgets_enabled = true;
                state.shell.prefs.widgets_locked = false;
                state.widgets.canvas.set_locked(false);
                stores.prefs.save(&state.shell.prefs);
            } else {
                persist_widgets_doc(state, stores);
                crate::commands::system_cmds::broadcast_widgets_changed();
            }
            state.bump_widgets();
            out.widgets_committed = true;
            out.needs_widgets_sync = true;
            out.needs_demand_sync = true;
        }
        DesktopCanvasEvent::ToggleLocked => {
            // `DesktopCanvas` banner LockToggle already flipped `canvas.locked`; mirror directly.
            state.shell.prefs.widgets_locked = state.widgets.canvas.is_locked();
            stores.prefs.save(&state.shell.prefs);
            crate::commands::system_cmds::broadcast_widgets_changed();
            state.bump_widgets();
            out.widgets_committed = true;
        }
        DesktopCanvasEvent::RequestAddWidget => {
            let _ = spawn_settings_studio_process(Some("widgets"));
        }
        DesktopCanvasEvent::Action(act) => {
            if execute_desktop_widget_action(state, stores, audio, act) {
                crate::commands::system_cmds::broadcast_widgets_changed();
                out.widgets_committed = true;
                out.needs_widgets_sync = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::ShellRuntimePreferences;
    use aurora_storage::{
        AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger, ShellPreferencesStore,
        WidgetsLayoutStore,
    };

    #[test]
    fn toggle_edit_mode_enables_unlocks_and_commits_widgets_atomically() {
        let dir =
            std::env::temp_dir().join(format!("aurora_widgets_input_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.join("clip.db")));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));
        let stores = CommandStores {
            prefs: &prefs_store,
            widgets: &widgets_store,
            aurora_db: &aurora_db,
            clip_db: &clip_db,
            aux: &aux_store,
            logger: &logger,
        };

        let mut state = AppState::in_memory_default(ShellRuntimePreferences {
            widgets_enabled: false,
            widgets_locked: true,
            ..Default::default()
        });
        state.widgets.canvas.set_locked(true);
        state.widgets.canvas.widgets = aurora_core::default_starter_widgets();

        toggle_desktop_widgets_edit_mode(&mut state, &stores);
        assert!(state.widgets.canvas.edit_mode);
        assert!(state.shell.prefs.widgets_enabled);
        assert!(!state.widgets.canvas.is_locked());
        assert!(!state.shell.prefs.widgets_locked);

        // Exiting edit mode persists widgets_layout.json atomically
        state.widgets.canvas.widgets[0].x = 240;
        toggle_desktop_widgets_edit_mode(&mut state, &stores);
        assert!(!state.widgets.canvas.edit_mode);
        let loaded = widgets_store.load();
        assert_eq!(loaded.widgets.first().map(|w| w.x), Some(240));

        // Right-click widget enters Edit Mode once (NO double-toggle back to false!)
        let vp = RectF::new(0.0, 0.0, 1440.0, 900.0);
        state.widgets.canvas.set_viewport(vp.w, vp.h);
        let mut audio = CoreAudioController::new();
        let wx = state.widgets.canvas.widgets[0].x as f32 + 24.0;
        let wy = state.widgets.canvas.widgets[0].y as f32 + 24.0;
        let ev_enter = state.widgets.canvas.handle_mouse_down(wx, wy, vp, true);
        assert_eq!(ev_enter, DesktopCanvasEvent::ToggleEditMode);
        let mut out = WidgetsInputOutcome::default();
        apply_canvas_event(&mut state, &stores, &mut audio, ev_enter, &mut out);
        assert!(state.widgets.canvas.edit_mode);
        assert!(out.needs_widgets_sync);

        // ToggleLocked reflects canvas's already-flipped lock state (NO double-toggle!)
        state.widgets.canvas.set_locked(true);
        apply_canvas_event(
            &mut state,
            &stores,
            &mut audio,
            DesktopCanvasEvent::ToggleLocked,
            &mut out,
        );
        assert!(state.widgets.canvas.is_locked());
        assert!(state.shell.prefs.widgets_locked);

        // Right-click widget while in Edit Mode exits cleanly (NO double-toggle back to true!)
        state.widgets.canvas.set_locked(false);
        let ev_exit = state.widgets.canvas.handle_mouse_down(wx, wy, vp, true);
        assert_eq!(ev_exit, DesktopCanvasEvent::ToggleEditMode);
        apply_canvas_event(&mut state, &stores, &mut audio, ev_exit, &mut out);
        assert!(!state.widgets.canvas.edit_mode);

        // Wave 8 Bug #5: SaveScratchpad (Turkish UTF-8), TodoAdd/Toggle/Delete, Countdown, 6 Skins
        let turkish_note = "İstanbul güneşli ğüşiöç!";
        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::SaveScratchpad(turkish_note.into()),
        ));
        assert_eq!(state.widgets.scratchpad_text, turkish_note);
        assert_eq!(aux_store.load().scratchpad_text, turkish_note);

        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::TodoAdd("Şifreleri yenile".into()),
        ));
        assert_eq!(state.widgets.todos.len(), 1);
        let tid = state.widgets.todos[0].id.clone();
        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::TodoToggle(tid.clone()),
        ));
        assert!(state.widgets.todos[0].done);
        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::TodoDelete(tid),
        ));
        assert!(state.widgets.todos.is_empty());

        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::SetCountdownTitle("Çıkış Günü".into()),
        ));
        assert_eq!(state.widgets.countdown.title, "Çıkış Günü");
        let before_date = state.widgets.countdown.target_date.clone();
        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::AdjustCountdownDays(1),
        ));
        assert_ne!(state.widgets.countdown.target_date, before_date);

        assert!(execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::SetAllWidgetsSkin("neon-hud".into()),
        ));
        assert!(state
            .widgets
            .canvas
            .widgets
            .iter()
            .all(|w| w.skin == "neon-hud"));
        let reloaded = widgets_store.load();
        assert!(reloaded.widgets.iter().all(|w| w.skin == "neon-hud"));

        // Wave 10 DesktopWidgetAction: PomodoroSetMinutes, CopyLanIp, HabitIncrement
        assert!(!execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::PomodoroSetMinutes(45),
        ));
        assert_eq!(state.widgets.pomodoro.total_secs, 45 * 60);
        assert_eq!(state.widgets.pomodoro.remaining_secs, 45 * 60);
        assert!(!state.widgets.pomodoro.running);

        assert!(!execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::CopyLanIp,
        ));
        assert!(!state.telemetry.local_ip.is_empty());

        let before_water = state
            .widgets
            .habits
            .iter()
            .find(|h| h.id == "water")
            .map(|h| h.count)
            .unwrap_or(0);
        assert!(!execute_desktop_widget_action(
            &mut state,
            &stores,
            &mut audio,
            aurora_widgets::DesktopWidgetAction::HabitIncrement("water".into()),
        ));
        let after_water = state
            .widgets
            .habits
            .iter()
            .find(|h| h.id == "water")
            .map(|h| h.count)
            .unwrap_or(0);
        assert_eq!(after_water, before_water + 1);

        // Wave 12 Fix B: Deleting a widget in Edit Mode persists IMMEDIATELY (not deferred!)
        state.widgets.canvas.set_edit_mode(true);
        state.widgets.canvas.set_locked(false);
        let initial_len = state.widgets.canvas.widgets.len();
        assert!(initial_len >= 2);
        state.widgets.canvas.widgets[0].x = 120;
        state.widgets.canvas.widgets[0].y = 140;
        let target_id = state.widgets.canvas.widgets[0].id.clone();
        let target_rect = state
            .widgets
            .canvas
            .resolve_widget_rect(&state.widgets.canvas.widgets[0]);
        // Delete `×` button sits at `RectF(card.right() - 28, card.y + 6, 22, 22)`.
        let del_x = target_rect.right() - 17.0;
        let del_y = target_rect.y + 17.0;
        let del_ev = state
            .widgets
            .canvas
            .handle_mouse_down(del_x, del_y, vp, false);
        assert_eq!(del_ev, DesktopCanvasEvent::LayoutCommitted);
        let mut del_out = WidgetsInputOutcome::default();
        apply_canvas_event(&mut state, &stores, &mut audio, del_ev, &mut del_out);
        assert!(state.widgets.canvas.edit_mode, "still in Edit Mode");
        assert!(del_out.widgets_committed);
        assert!(del_out.needs_widgets_sync);
        let disk_after_delete = widgets_store.load();
        assert_eq!(disk_after_delete.widgets.len(), initial_len - 1);
        assert!(
            !disk_after_delete.widgets.iter().any(|w| w.id == target_id),
            "widget deletion must persist to disk immediately before Edit Mode closes"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
