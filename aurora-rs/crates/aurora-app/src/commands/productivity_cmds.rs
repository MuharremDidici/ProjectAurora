//! Wave 9 productivity, Clipboard Vault CRUD, live Dock Widget Picker toggle,
//! Calendar Agenda Notes & Quick Todos, Pomodoro timer, Dock Folder Stack Add/Remove,
//! and Live LAN QR AirDrop command handlers.

use std::path::Path;

use aurora_core::{DockWidgetConfig, ShellRuntimePreferences, TodoItem};
use aurora_ui::{AnchorRectPx, FlyoutTarget, FolderStackEntry, FolderStackView};
use aurora_win32::{format_size, friendly_folder_name, set_clipboard_text};

use crate::commands::system_cmds;
use crate::shell::widgets_input::persist_widgets_doc;
use crate::workers::BgCommand;

use super::CommandContext;

const MAX_PINNED_DOCK_FOLDERS: usize = 8;

/// Appends a deduplicated existing directory path to `prefs.dock_folder_paths`.
/// Returns `true` when `prefs` was modified.
pub fn append_dock_folder_path(prefs: &mut ShellRuntimePreferences, raw_path: &str) -> bool {
    let trimmed = raw_path.trim().trim_end_matches(['\\', '/']);
    let normalized = if trimmed.len() == 2 && trimmed.ends_with(':') {
        format!("{trimmed}\\")
    } else {
        trimmed.to_string()
    };
    if normalized.is_empty() || !Path::new(&normalized).is_dir() {
        return false;
    }
    let list = prefs.dock_folder_paths.get_or_insert_with(Vec::new);
    if list.iter().any(|p| p.eq_ignore_ascii_case(&normalized)) {
        return false;
    }
    if list.len() >= MAX_PINNED_DOCK_FOLDERS {
        return false;
    }
    list.push(normalized);
    true
}

/// Removes a pinned folder path from `prefs.dock_folder_paths` (case-insensitive).
/// Returns `true` when `prefs` was modified.
pub fn remove_dock_folder_path(prefs: &mut ShellRuntimePreferences, folder_path: &str) -> bool {
    let target = folder_path.trim();
    if target.is_empty() {
        return false;
    }
    let Some(list) = prefs.dock_folder_paths.as_mut() else {
        return false;
    };
    let before = list.len();
    list.retain(|p| !p.trim().eq_ignore_ascii_case(target));
    let changed = list.len() != before;
    if list.is_empty() {
        prefs.dock_folder_paths = None;
    }
    changed
}

/// Toggles a Dock widget on/off live from `DockWidgetPicker` with atomic persistence.
pub fn toggle_dock_widget_live(ctx: &mut CommandContext<'_>, widget_id: &str) {
    let target = widget_id.trim();
    if target.is_empty() {
        return;
    }
    if let Some(existing) = ctx
        .state
        .widgets
        .dock_widgets
        .iter_mut()
        .find(|w| w.kind.eq_ignore_ascii_case(target) || w.id.eq_ignore_ascii_case(target))
    {
        existing.enabled = !existing.enabled;
    } else {
        let default_variant = ctx
            .state
            .widgets
            .registry
            .dock_widget(target)
            .map(|w| w.meta().default_variant.to_string())
            .unwrap_or_else(|| "default".into());
        ctx.state.widgets.dock_widgets.push(DockWidgetConfig {
            id: format!("dw-{target}"),
            kind: target.to_string(),
            enabled: true,
            slot: "right".into(),
            zone: "far-right".into(),
            order: ctx.state.widgets.dock_widgets.len() as i32,
            variant: default_variant,
            size: "normal".into(),
            style_mode: "clean".into(),
            wheel_action: "default".into(),
        });
    }
    let enabled_ids: Vec<String> = ctx
        .state
        .widgets
        .dock_widgets
        .iter()
        .filter(|w| w.enabled)
        .map(|w| w.kind.clone())
        .collect();
    ctx.state.shell.prefs.enabled_dock_widget_ids = Some(enabled_ids);
    ctx.save_prefs();
    persist_widgets_doc(ctx.state, &ctx.stores);
    system_cmds::broadcast_widgets_changed();
    ctx.state.bump_dock();
    ctx.state.bump_flyout();
    ctx.effects.needs_demand_sync = true;
}

/// Refreshes `state.widgets.clipboard_entries` directly from SQLite `ClipboardVaultDb`.
pub fn refresh_clipboard_cache(ctx: &mut CommandContext<'_>) {
    ctx.state.widgets.clipboard_entries = ctx.stores.clip_db.list("all", "", 24);
    ctx.state.bump_flyout();
    ctx.state.bump_crown();
    ctx.state.bump_widgets();
}

pub fn clipboard_copy_entry(ctx: &mut CommandContext<'_>, id: i64) {
    let found = ctx
        .state
        .widgets
        .clipboard_entries
        .iter()
        .find(|e| e.id == id)
        .cloned()
        .or_else(|| {
            ctx.stores
                .clip_db
                .list("all", "", 60)
                .into_iter()
                .find(|e| e.id == id)
        });
    if let Some(entry) = found {
        let text = if !entry.text_content.is_empty() {
            entry.text_content
        } else {
            entry.preview_text
        };
        if !text.is_empty() && set_clipboard_text(&text) {
            let preview: String = text.chars().take(60).collect();
            ctx.toast("Panoya Kopyalandı", &preview);
        }
    }
    refresh_clipboard_cache(ctx);
}

pub fn clipboard_toggle_pin(ctx: &mut CommandContext<'_>, id: i64) {
    let _ = ctx.stores.clip_db.toggle_pin(id);
    refresh_clipboard_cache(ctx);
}

pub fn clipboard_delete_entry(ctx: &mut CommandContext<'_>, id: i64) {
    let _ = ctx.stores.clip_db.delete(id);
    refresh_clipboard_cache(ctx);
}

pub fn clipboard_clear_unpinned(ctx: &mut CommandContext<'_>) {
    let _ = ctx.stores.clip_db.clear_unpinned();
    refresh_clipboard_cache(ctx);
}

pub fn add_agenda_note(ctx: &mut CommandContext<'_>, date_key: &str, text: &str) {
    if ctx.state.widgets.add_agenda_note(date_key, text) {
        ctx.stores.aux.save_agenda(&ctx.state.widgets.agenda_notes);
        ctx.state.bump_flyout();
        ctx.state.bump_widgets();
    }
}

pub fn delete_agenda_note(ctx: &mut CommandContext<'_>, date_key: &str, index: usize) {
    if ctx.state.widgets.delete_agenda_note(date_key, index) {
        ctx.stores.aux.save_agenda(&ctx.state.widgets.agenda_notes);
        ctx.state.bump_flyout();
        ctx.state.bump_widgets();
    }
}

pub fn add_quick_todo(ctx: &mut CommandContext<'_>, text: &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    let id = format!(
        "todo-{}-{}",
        chrono::Utc::now().timestamp_millis(),
        ctx.state.widgets.todos.len()
    );
    ctx.state.widgets.todos.push(TodoItem {
        id,
        text: trimmed.to_string(),
        done: false,
    });
    persist_widgets_doc(ctx.state, &ctx.stores);
    ctx.state.bump_flyout();
    ctx.state.bump_widgets();
}

pub fn toggle_quick_todo(ctx: &mut CommandContext<'_>, id: &str) {
    if let Some(item) = ctx
        .state
        .widgets
        .todos
        .iter_mut()
        .find(|t| t.id.eq_ignore_ascii_case(id))
    {
        item.done = !item.done;
        persist_widgets_doc(ctx.state, &ctx.stores);
        ctx.state.bump_flyout();
        ctx.state.bump_widgets();
    }
}

pub fn delete_quick_todo(ctx: &mut CommandContext<'_>, id: &str) {
    let before = ctx.state.widgets.todos.len();
    ctx.state
        .widgets
        .todos
        .retain(|t| !t.id.eq_ignore_ascii_case(id));
    if ctx.state.widgets.todos.len() != before {
        persist_widgets_doc(ctx.state, &ctx.stores);
        ctx.state.bump_flyout();
        ctx.state.bump_widgets();
    }
}

pub fn pomodoro_toggle(ctx: &mut CommandContext<'_>) {
    let p = &mut ctx.state.widgets.pomodoro;
    if p.remaining_secs == 0 {
        p.remaining_secs = p.total_secs.max(25 * 60);
    }
    p.running = !p.running;
    ctx.state.bump_all();
}

pub fn pomodoro_reset(ctx: &mut CommandContext<'_>) {
    let p = &mut ctx.state.widgets.pomodoro;
    p.running = false;
    p.remaining_secs = p.total_secs.max(25 * 60);
    ctx.state.bump_all();
}

pub fn pomodoro_cycle_duration(ctx: &mut CommandContext<'_>) {
    let p = &mut ctx.state.widgets.pomodoro;
    let cur_mins = (p.total_secs / 60).max(1);
    let next_mins = match cur_mins {
        0..=15 => 25,
        16..=25 => 45,
        26..=45 => 60,
        _ => 15,
    };
    p.total_secs = next_mins * 60;
    p.remaining_secs = next_mins * 60;
    p.running = false;
    ctx.state.bump_all();
}

/// Launches the non-blocking OS folder picker off the UI thread so the shell never stalls.
pub fn request_add_dock_folder(ctx: &mut CommandContext<'_>) {
    ctx.effects.close_overlay = true;
    let _ = ctx.bg_tx.try_send(BgCommand::PickDockFolder);
}

/// Removes a pinned Dock folder stack live, persists `shell_settings.json`, and closes its flyout.
pub fn remove_dock_folder_live(ctx: &mut CommandContext<'_>, folder_path: &str) {
    if remove_dock_folder_path(&mut ctx.state.shell.prefs, folder_path) {
        ctx.save_prefs();
        ctx.state
            .shell
            .folder_stacks
            .retain(|s| !s.folder_path.eq_ignore_ascii_case(folder_path));
        system_cmds::broadcast_prefs_reloaded();
        ctx.state.bump_dock();
        ctx.state.bump_flyout();
    }
    ctx.effects.close_overlay = true;
}

/// Launches the non-blocking OS file picker for Live LAN QR AirDrop off the UI thread.
pub fn request_pick_qr_share_file(ctx: &mut CommandContext<'_>) {
    let _ = ctx.bg_tx.try_send(BgCommand::PickQrShareFile);
}

/// Copies the currently active LAN QR AirDrop URL to the Windows clipboard.
pub fn copy_qr_share_url(ctx: &mut CommandContext<'_>) {
    if let Some(url) = ctx.state.shell.qr_share.as_ref().map(|q| q.url.clone()) {
        if set_clipboard_text(&url) {
            ctx.toast("QR Linki Kopyalandı", &url);
        }
    }
}

/// Enumerates live directory entries (bounded, sorted folders-first) and opens
/// `FlyoutKind::FolderStack` anchored right above the clicked Dock folder icon.
pub fn open_folder_stack(ctx: &mut CommandContext<'_>, folder_path: &str, anchor: AnchorRectPx) {
    let trimmed = folder_path.trim();
    if trimmed.is_empty() {
        return;
    }
    let view = read_folder_stack_bounded(trimmed, 28);
    ctx.state
        .shell
        .folder_stacks
        .retain(|s| !s.folder_path.eq_ignore_ascii_case(trimmed));
    ctx.state.shell.folder_stacks.push(view);
    let _ = ctx.bg_tx.try_send(BgCommand::ReadFolderStack {
        path: trimmed.to_string(),
    });
    ctx.effects.open_flyout = Some((
        FlyoutTarget::FolderStack {
            folder_path: trimmed.to_string(),
        },
        Some(anchor),
    ));
}

/// Fast bounded directory enumeration (`<= max_items`, sorted folders-first, case-insensitive).
pub fn read_folder_stack_bounded(folder_path: &str, max_items: usize) -> FolderStackView {
    let mut entries = Vec::new();
    let root = Path::new(folder_path);
    if let Ok(rd) = std::fs::read_dir(root) {
        for item in rd.flatten().take(max_items.saturating_mul(4)) {
            let name = item.file_name().to_string_lossy().to_string();
            if name.is_empty() || name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let meta = item.metadata().ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            let size_label = if is_dir {
                "Klasör".into()
            } else {
                meta.map(|m| format_size(m.len()))
                    .unwrap_or_else(|| "Dosya".into())
            };
            entries.push(FolderStackEntry {
                name,
                path: path.to_string_lossy().to_string(),
                is_dir,
                size_label,
            });
        }
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries.truncate(max_items);

    FolderStackView {
        display_name: friendly_folder_name(folder_path),
        folder_path: folder_path.to_string(),
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{dispatch_ui_action, CommandStores};
    use crate::shell::widgets_actions::execute_desktop_widget_action;
    use crate::state::AppState;
    use crate::workers::BgSender;
    use aurora_storage::{
        AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger, ShellPreferencesStore,
        WidgetsLayoutStore,
    };
    use aurora_ui::{CrownTab, QuickWheelOperation, UiAction};
    use aurora_widgets::DesktopWidgetAction;
    use aurora_win32::{CoreAudioController, LanQrShareServer};
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn wave9_end_to_end_clipboard_picker_agenda_todos_pomodoro_folders_qr_and_tabs() {
        let dir = std::env::temp_dir().join(format!("aurora_wave9_wire_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let drop_folder = dir.join("ProjeKlasoru");
        std::fs::create_dir_all(&drop_folder).unwrap();
        let share_file = dir.join("Sunum.txt");
        std::fs::write(&share_file, b"Aurora v9 QR AirDrop payload").unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let c1 = clip_db
            .record_text("İlk kayıt — Türkçe ğüşiöç", Some("Test"))
            .unwrap();
        let c2 = clip_db.record_text("İkinci kayıt", Some("Test")).unwrap();

        let mut state = AppState::in_memory_default(ShellRuntimePreferences::default());
        let (tx, _rx) = crossbeam_channel::unbounded();
        let bg_tx = BgSender {
            fast: tx.clone(),
            slow: tx.clone(),
            search: tx,
        };
        let mut audio = CoreAudioController::new();
        let mut qr_server = LanQrShareServer::new();
        let mut dwm_preview = None;
        let pending = Arc::new(AtomicUsize::new(0));

        macro_rules! run_act {
            ($act:expr) => {{
                let mut ctx = CommandContext {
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
                    now_ms: 1000,
                    effects: Default::default(),
                };
                dispatch_ui_action(&mut ctx, $act);
                ctx.effects
            }};
        }

        // Item #1: Clipboard Dock widget & QuickWheel open ClipboardVault (NEVER Notifications!)
        let anc = AnchorRectPx::from_point_px(1200, 1020);
        let e1 = run_act!(UiAction::InvokeDockWidget {
            widget_id: "dw-clipboard".into(),
            kind: "clipboard".into(),
            anchor: anc,
        });
        assert_eq!(
            e1.open_flyout,
            Some((FlyoutTarget::ClipboardVault, Some(anc)))
        );
        assert!(!e1.toggle_omni);
        assert_eq!(state.widgets.clipboard_entries.len(), 2);

        let e_qw = run_act!(UiAction::InvokeQuickWheel {
            op: QuickWheelOperation::ClipboardVault,
        });
        assert_eq!(e_qw.open_flyout, Some((FlyoutTarget::ClipboardVault, None)));

        // Pin c1, clear unpinned -> only c1 survives; then delete c1 -> empty
        run_act!(UiAction::ClipboardTogglePin { id: c1.id });
        assert!(state
            .widgets
            .clipboard_entries
            .iter()
            .any(|e| e.id == c1.id && e.is_pinned));
        run_act!(UiAction::ClipboardClearUnpinned);
        assert_eq!(state.widgets.clipboard_entries.len(), 1);
        assert_eq!(state.widgets.clipboard_entries[0].id, c1.id);
        let _ = c2;
        run_act!(UiAction::ClipboardDeleteEntry { id: c1.id });
        assert!(state.widgets.clipboard_entries.is_empty());

        // Item #2: OpenDockWidgetPicker & ToggleDockWidgetLive atomic persistence
        let e_pick = run_act!(UiAction::OpenDockWidgetPicker { anchor: anc });
        assert_eq!(
            e_pick.open_flyout,
            Some((FlyoutTarget::DockWidgetPicker, Some(anc)))
        );
        let d_rev0 = state.dock_revision;
        run_act!(UiAction::ToggleDockWidgetLive {
            widget_id: "gpu-stats".into(),
        });
        assert!(state.dock_revision > d_rev0);
        assert!(state
            .widgets
            .dock_widgets
            .iter()
            .any(|w| w.kind == "gpu-stats" && w.enabled));
        let loaded_wdoc = widgets_store.load();
        assert!(loaded_wdoc
            .dock_widgets
            .iter()
            .any(|w| w.kind == "gpu-stats" && w.enabled));

        // Item #4: Clock Dock widget ALWAYS opens CalendarAgenda
        let e_clk = run_act!(UiAction::InvokeDockWidget {
            widget_id: "dw-clock".into(),
            kind: "clock".into(),
            anchor: anc,
        });
        assert_eq!(
            e_clk.open_flyout,
            Some((FlyoutTarget::CalendarAgenda, Some(anc)))
        );

        // Item #6: Agenda notes (UiAction + DesktopWidgetAction), Quick Todos & Pomodoro
        run_act!(UiAction::AddAgendaNote {
            date_key: "2026-12-28".into(),
            text: "Şubat toplantısı — ğüşiöç".into(),
        });
        let stores_ref = CommandStores {
            prefs: &prefs_store,
            widgets: &widgets_store,
            aurora_db: &aurora_db,
            clip_db: &clip_db,
            aux: &aux_store,
            logger: &logger,
        };
        execute_desktop_widget_action(
            &mut state,
            &stores_ref,
            &mut audio,
            DesktopWidgetAction::AddAgendaNote {
                date_key: "2026-12-28".into(),
                text: "Akşam yayını".into(),
            },
        );
        let vm = state.project_shell_view_model("MON1");
        let wd = state.project_widget_data_snapshot();
        assert_eq!(
            vm.agenda_notes.get("2026-12-28").map(Vec::as_slice),
            Some(
                [
                    "Şubat toplantısı — ğüşiöç".to_string(),
                    "Akşam yayını".to_string()
                ]
                .as_slice()
            )
        );
        assert_eq!(wd.agenda_notes, vm.agenda_notes);
        assert!(aux_store.load().agenda_notes.contains_key("2026-12-28"));

        run_act!(UiAction::DeleteAgendaNote {
            date_key: "2026-12-28".into(),
            index: 0,
        });
        assert_eq!(
            state
                .widgets
                .agenda_notes_btree()
                .get("2026-12-28")
                .map(Vec::len),
            Some(1)
        );

        run_act!(UiAction::AddQuickTodo {
            text: "Sürüm notlarını gözden geçir".into(),
        });
        assert_eq!(state.widgets.todos.len(), 1);
        let tid = state.widgets.todos[0].id.clone();
        run_act!(UiAction::ToggleQuickTodo { id: tid.clone() });
        assert!(state.widgets.todos[0].done);
        assert_eq!(widgets_store.load().todos.len(), 1);
        run_act!(UiAction::DeleteQuickTodo { id: tid });
        assert!(state.widgets.todos.is_empty());

        assert_eq!(state.widgets.pomodoro_minutes(), 25);
        run_act!(UiAction::PomodoroCycleDuration);
        assert_eq!(state.widgets.pomodoro_minutes(), 45);
        run_act!(UiAction::PomodoroToggle);
        assert!(state.widgets.pomodoro.running);
        run_act!(UiAction::PomodoroReset);
        assert!(!state.widgets.pomodoro.running);

        // Item #7: WM_DROPFILES folder drop -> dock_folder_paths, RemoveDockFolder, & LAN QR Share
        let folder_str = drop_folder.to_string_lossy().to_string();
        run_act!(UiAction::DropPinPaths {
            insert_index: 0,
            paths: vec![folder_str.clone()],
        });
        assert!(state
            .shell
            .prefs
            .dock_folder_paths
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&folder_str)));
        run_act!(UiAction::RemoveDockFolder {
            folder_path: folder_str,
        });
        assert!(state.shell.prefs.dock_folder_paths.is_none());

        run_act!(UiAction::StartLanQrShare {
            path: share_file.to_string_lossy().to_string(),
        });
        let vm_qr = state.project_shell_view_model("MON1");
        assert!(vm_qr.qr_share_active);
        assert!(vm_qr.qr_share_url.starts_with("http://"));
        assert_eq!(vm_qr.qr_share_file_name, "Sunum.txt");
        assert!(vm_qr.qr_share_size >= 21);
        assert_eq!(
            vm_qr.qr_share_matrix.len(),
            vm_qr.qr_share_size * vm_qr.qr_share_size
        );
        run_act!(UiAction::StopQrShare);
        assert!(!state.project_shell_view_model("MON1").qr_share_active);

        // Item #8: 4-Tab Dynamic Island switching + Telemetry demand gating
        let e_tel = run_act!(UiAction::SwitchCrownTab(CrownTab::Telemetry));
        assert_eq!(e_tel.switch_crown_tab, Some(CrownTab::Telemetry));
        assert!(state.telemetry.metrics_tab_active);
        let e_sh = run_act!(UiAction::SwitchCrownTab(CrownTab::SuperShelf));
        assert_eq!(e_sh.switch_crown_tab, Some(CrownTab::SuperShelf));
        assert!(!state.telemetry.metrics_tab_active);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
