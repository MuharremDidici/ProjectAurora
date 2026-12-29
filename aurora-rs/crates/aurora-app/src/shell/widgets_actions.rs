//! Execution and atomic persistence of [`DesktopWidgetAction`]s emitted by interactive
//! Desktop Widgets (inline Notes scratchpad, Todo CRUD, Countdown, 6 Desktop Skins, media/audio).

use std::time::Instant;

use aurora_core::TodoItem;
use aurora_storage::{
    is_rejected_launch_path, WidgetsPersistenceDoc, CURRENT_DOCK_WIDGETS_SCHEMA_VER,
};
use aurora_widgets::{DesktopWidgetAction, DesktopWidgetSkin};
use aurora_win32::{
    launch_target_with_args, seek_media_position_secs, send_media_command, set_clipboard_text,
    CoreAudioController,
};
use chrono::{Duration, Local, NaiveDate};

use crate::commands::widget_detail_cmds::{detect_local_ipv4, pomodoro_set_minutes};
use crate::commands::CommandStores;
use crate::state::AppState;
use crate::watchdog::spawn_settings_studio_process;

/// Persists `state.widgets` (`widgets`, `dock_widgets`, `todos`, `countdown`, `ai_configs`)
/// atomically to `widgets_layout.json` via `WidgetsLayoutStore`.
pub fn persist_widgets_doc(state: &AppState, stores: &CommandStores<'_>) {
    let doc = WidgetsPersistenceDoc {
        widgets: state.widgets.canvas.widgets.clone(),
        dock_widgets: state.widgets.dock_widgets.clone(),
        dock_widgets_schema_ver: CURRENT_DOCK_WIDGETS_SCHEMA_VER,
        todos: state.widgets.todos.clone(),
        countdown: state.widgets.countdown.clone(),
        ai_configs: state.widgets.ai_configs.clone(),
    };
    stores.widgets.save(&doc);
}

/// Executes a typed [`DesktopWidgetAction`]. Returns `true` when `widgets_layout.json` was saved.
pub fn execute_desktop_widget_action(
    state: &mut AppState,
    stores: &CommandStores<'_>,
    audio: &mut CoreAudioController,
    action: DesktopWidgetAction,
) -> bool {
    match action {
        DesktopWidgetAction::MediaTogglePlay => {
            send_media_command("play_pause");
            state.bump_all();
            false
        }
        DesktopWidgetAction::MediaNext => {
            send_media_command("next");
            state.bump_all();
            false
        }
        DesktopWidgetAction::MediaPrev => {
            send_media_command("prev");
            state.bump_all();
            false
        }
        DesktopWidgetAction::MediaSeek(ratio) => {
            let dur = state.media_audio.media.duration_secs;
            if dur > 0 {
                let secs = (dur as f32 * ratio.clamp(0.0, 1.0)).round() as u32;
                seek_media_position_secs(secs);
                state.media_audio.apply_media_seek(secs, Instant::now());
                state.bump_all();
            }
            false
        }
        DesktopWidgetAction::PomodoroToggle => {
            let p = &mut state.widgets.pomodoro;
            if p.remaining_secs == 0 {
                p.remaining_secs = p.total_secs.max(25 * 60);
            }
            p.running = !p.running;
            state.bump_all();
            false
        }
        DesktopWidgetAction::PomodoroReset => {
            let p = &mut state.widgets.pomodoro;
            p.running = false;
            p.remaining_secs = p.total_secs.max(25 * 60);
            state.bump_all();
            false
        }
        DesktopWidgetAction::PomodoroSetMinutes(mins) => {
            pomodoro_set_minutes(state, mins);
            false
        }
        DesktopWidgetAction::CopyLanIp => {
            let ip = detect_local_ipv4();
            state.telemetry.local_ip = ip.clone();
            let _ = set_clipboard_text(&ip);
            let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
            state.notifications.push_island_toast(
                0,
                "Yerel IP Kopyalandı",
                &ip,
                "LAN IP adresi panoya kopyalandı.",
                now_ms,
            );
            state.bump_widgets();
            state.bump_crown();
            false
        }
        DesktopWidgetAction::HabitIncrement(habit_id) => {
            if let Some(entry) = state
                .widgets
                .habits
                .iter_mut()
                .find(|h| h.id.eq_ignore_ascii_case(&habit_id))
            {
                entry.count = if entry.count >= entry.goal {
                    0
                } else {
                    entry.count.saturating_add(1)
                };
                state.bump_widgets();
            }
            false
        }
        DesktopWidgetAction::SaveScratchpad(text) => {
            state.widgets.scratchpad_text = text.clone();
            stores.aux.save_scratchpad(&text);
            persist_widgets_doc(state, stores);
            state.bump_widgets();
            state.bump_crown();
            true
        }
        DesktopWidgetAction::TodoAdd(raw_title) => {
            let title = raw_title.trim().to_string();
            if !title.is_empty() {
                let id = format!(
                    "todo-{}-{}",
                    chrono::Utc::now().timestamp_millis(),
                    state.widgets.todos.len()
                );
                state.widgets.todos.push(TodoItem {
                    id,
                    text: title,
                    done: false,
                });
                persist_widgets_doc(state, stores);
                state.bump_widgets();
                state.bump_flyout();
                return true;
            }
            false
        }
        DesktopWidgetAction::TodoToggle(todo_id) => {
            if let Some(item) = state
                .widgets
                .todos
                .iter_mut()
                .find(|t| t.id.eq_ignore_ascii_case(&todo_id))
            {
                item.done = !item.done;
                persist_widgets_doc(state, stores);
                state.bump_widgets();
                state.bump_flyout();
                return true;
            }
            false
        }
        DesktopWidgetAction::TodoDelete(todo_id) => {
            let before = state.widgets.todos.len();
            state
                .widgets
                .todos
                .retain(|t| !t.id.eq_ignore_ascii_case(&todo_id));
            if state.widgets.todos.len() != before {
                persist_widgets_doc(state, stores);
                state.bump_widgets();
                state.bump_flyout();
                return true;
            }
            false
        }
        DesktopWidgetAction::SetCountdownTitle(raw_title) => {
            let title = raw_title.trim().to_string();
            if !title.is_empty() {
                state.widgets.countdown.title = title.clone();
                for w in &mut state.widgets.canvas.widgets {
                    if w.kind.eq_ignore_ascii_case("countdown") {
                        w.countdown_title = Some(title.clone());
                    }
                }
                persist_widgets_doc(state, stores);
                state.bump_widgets();
                return true;
            }
            false
        }
        DesktopWidgetAction::AdjustCountdownDays(delta) => {
            let base =
                NaiveDate::parse_from_str(state.widgets.countdown.target_date.trim(), "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive() + Duration::days(30));
            let next = base + Duration::days(i64::from(delta));
            let iso = next.format("%Y-%m-%d").to_string();
            state.widgets.countdown.target_date = iso.clone();
            for w in &mut state.widgets.canvas.widgets {
                if w.kind.eq_ignore_ascii_case("countdown") {
                    w.countdown_date = Some(iso.clone());
                }
            }
            persist_widgets_doc(state, stores);
            state.bump_widgets();
            true
        }
        DesktopWidgetAction::SetWidgetSkin { widget_id, skin } => {
            let norm = DesktopWidgetSkin::from_str_lossy(&skin)
                .as_str()
                .to_string();
            if let Some(w) = state
                .widgets
                .canvas
                .widgets
                .iter_mut()
                .find(|w| w.id.eq_ignore_ascii_case(&widget_id))
            {
                w.skin = norm;
                w.normalize();
                persist_widgets_doc(state, stores);
                state.bump_widgets();
                return true;
            }
            false
        }
        DesktopWidgetAction::SetAllWidgetsSkin(skin) => {
            let _ = state.widgets.canvas.set_all_skins(&skin);
            persist_widgets_doc(state, stores);
            state.bump_widgets();
            true
        }
        DesktopWidgetAction::SetWidgetVariant { widget_id, variant } => {
            if let Some(w) = state
                .widgets
                .canvas
                .widgets
                .iter_mut()
                .find(|w| w.id.eq_ignore_ascii_case(&widget_id))
            {
                w.variant = variant;
                w.normalize();
                persist_widgets_doc(state, stores);
                state.bump_widgets();
                return true;
            }
            false
        }
        DesktopWidgetAction::AudioSetAppVolume { pid, vol } => {
            let pct = (vol.clamp(0.0, 1.0) * 100.0).round() as u8;
            audio.set_app_volume(pid, pct);
            for sess in &mut state.media_audio.audio.app_sessions {
                if sess.process_id == pid {
                    sess.volume_percent = pct;
                }
            }
            state.rebuild_dock_groups();
            state.bump_all();
            false
        }
        DesktopWidgetAction::CalendarPrevMonth => {
            state.widgets.calendar_month_offset =
                state.widgets.calendar_month_offset.saturating_sub(1);
            state.bump_widgets();
            false
        }
        DesktopWidgetAction::CalendarNextMonth => {
            state.widgets.calendar_month_offset =
                state.widgets.calendar_month_offset.saturating_add(1);
            state.bump_widgets();
            false
        }
        DesktopWidgetAction::AddAgendaNote { date_key, text } => {
            if state.widgets.add_agenda_note(&date_key, &text) {
                stores.aux.save_agenda(&state.widgets.agenda_notes);
                state.bump_widgets();
                state.bump_flyout();
            }
            false
        }
        DesktopWidgetAction::LaunchShortcut(name_or_path) => {
            let target = state
                .shell
                .pinned_shortcuts
                .iter()
                .find(|p| {
                    p.display_name.eq_ignore_ascii_case(&name_or_path)
                        || p.executable_path.eq_ignore_ascii_case(&name_or_path)
                })
                .map(|p| (p.executable_path.clone(), p.arguments.clone()))
                .unwrap_or_else(|| (name_or_path, String::new()));
            if !target.0.trim().is_empty() && !is_rejected_launch_path(&target.0) {
                let _ = launch_target_with_args(&target.0, &target.1);
            }
            false
        }
        DesktopWidgetAction::OpenSettingsWidgets => {
            let _ = spawn_settings_studio_process(Some("widgets"));
            false
        }
    }
}
