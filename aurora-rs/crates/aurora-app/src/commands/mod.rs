//! Typed in-memory command bus dispatching `aurora_ui::UiAction` and `aurora_settings::StudioCommand`
//! directly to OS & storage subsystems (zero JSON IPC).

pub mod dock_widget_cmds;
pub mod drop_shelf_cmds;
pub mod gestures;
pub mod media_cmds;
pub mod omni_cmds;
pub mod productivity_cmds;
pub mod shell_cmds;
pub mod studio_apply;
mod studio_backup;
pub mod studio_desktop_widgets;
pub mod system_cmds;
pub mod tray_cmds;
pub mod wallpaper_apply;
pub mod widget_cmds;
pub mod widget_detail_cmds;
pub mod window_cmds;

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use aurora_core::HardwareOsdEvent;
use aurora_storage::{
    aurora_data_dir, AuroraDb, AuxiliaryStateStore, ClipboardVaultDb, PrivacySafeLogger,
    ShellPreferencesStore, UserPreferencesRecord, WidgetsLayoutStore,
};
use aurora_ui::{
    resolve_empty_dock_double_click, resolve_empty_dock_middle_click, resolve_empty_dock_wheel,
    AnchorRectPx, CrownTab, FlyoutTarget, UiAction,
};
use aurora_win32::{
    restore_taskbar_standalone, CoreAudioController, DwmLivePreviewWindow, LanQrShareServer,
};

use crate::state::AppState;
use crate::watchdog::spawn_settings_studio_process;
use crate::workers::BgSender;

/// Borrowed persistence stores and privacy-safe logger.
pub struct CommandStores<'a> {
    pub prefs: &'a ShellPreferencesStore,
    pub widgets: &'a WidgetsLayoutStore,
    pub aurora_db: &'a AuroraDb,
    pub clip_db: &'a ClipboardVaultDb,
    pub aux: &'a AuxiliaryStateStore,
    pub logger: &'a PrivacySafeLogger,
}

/// Request to open the live Dock widget right-click variant/zone menu.
#[derive(Debug, Clone)]
pub struct DockWidgetMenuReq {
    pub widget_id: String,
    pub kind: String,
    pub current_variant: String,
    pub current_zone: String,
    pub anchor: AnchorRectPx,
}

/// Side-effect flags returned by command dispatch for the shell event loop to honor.
#[derive(Debug, Default)]
pub struct CommandEffects {
    pub needs_taskbar_sync: bool,
    pub force_appbar_reapply: bool,
    pub needs_bounds_sync: bool,
    pub needs_hotkey_sync: bool,
    pub needs_widgets_sync: bool,
    pub needs_theme_sync: bool,
    pub needs_demand_sync: bool,
    pub rebake_icons: bool,
    pub open_flyout: Option<(FlyoutTarget, Option<AnchorRectPx>)>,
    pub open_app_context: Option<(String, AnchorRectPx)>,
    pub jump_list_icons: Option<Vec<(usize, aurora_design::BgraSurface)>>,
    pub open_tray_context: Option<(String, AnchorRectPx)>,
    pub open_dock_quick_menu: Option<AnchorRectPx>,
    pub open_dock_widget_menu: Option<DockWidgetMenuReq>,
    pub return_flyout_to_parent: bool,
    pub close_overlay: bool,
    pub toggle_omni: bool,
    pub close_omni: bool,
    pub toggle_island_expanded: bool,
    pub set_island_expanded: Option<bool>,
    pub switch_crown_tab: Option<CrownTab>,
    pub dismiss_drop_chooser: bool,
    pub open_drop_chooser_paths: Option<Vec<String>>,
    pub toggle_show_desktop: bool,
    pub dismiss_osd: bool,
    pub resize_active_flyout: bool,
    pub pending_power_action: Option<omni_cmds::PendingPowerAction>,
    pub should_exit: bool,
}

/// Execution context for dispatching typed UI and widget actions cleanly.
pub struct CommandContext<'a> {
    pub state: &'a mut AppState,
    pub stores: CommandStores<'a>,
    pub audio: &'a mut CoreAudioController,
    pub qr_server: &'a mut LanQrShareServer,
    pub dwm_preview: &'a mut Option<DwmLivePreviewWindow>,
    pub bg_tx: &'a BgSender,
    pub pending_tray_probes: &'a Arc<AtomicUsize>,
    pub now_ms: u64,
    pub effects: CommandEffects,
}

impl<'a> CommandContext<'a> {
    pub fn save_prefs(&self) {
        self.stores.prefs.save(&self.state.shell.prefs);
    }

    pub fn save_user_prefs(&self) {
        self.stores
            .aurora_db
            .save_user_preferences(&UserPreferencesRecord {
                active_theme_id: self.state.shell.theme_id.clone(),
                active_profile_id: self.state.shell.active_profile_id.clone(),
                focus_mode_enabled: self.state.media_audio.focus_mode_enabled,
                reduced_motion: self.state.reduced_motion,
            });
    }

    pub fn toast(&mut self, title: &str, body: &str) {
        self.state
            .notifications
            .push_island_toast(0, "Aurora", title, body, self.now_ms);
        self.state.bump_crown();
    }

    pub fn osd(
        &mut self,
        kind: &str,
        label: &str,
        value_text: String,
        percent: Option<u8>,
        active: bool,
        duration_ms: u32,
    ) {
        let enabled = self.state.shell.prefs.hardware_osd_enabled;
        self.state.media_audio.set_osd(
            enabled,
            HardwareOsdEvent {
                kind: kind.into(),
                label: label.into(),
                value_text,
                percent,
                active,
                duration_ms,
            },
        );
        self.state.bump_crown();
    }
}

/// Top-level router dispatching every `aurora_ui::UiAction` to its dedicated domain module.
pub fn dispatch_ui_action(ctx: &mut CommandContext<'_>, action: UiAction) {
    match action {
        // Dock & Application Lifecycle
        UiAction::ActivateAppGroup { group_key } => shell_cmds::activate_app_group(ctx, &group_key),
        UiAction::FocusWindow { hwnd } => window_cmds::focus_window_cmd(ctx, hwnd),
        UiAction::MinimizeWindow { hwnd } => window_cmds::minimize_window_cmd(ctx, hwnd),
        UiAction::ToggleMaximizeWindow { hwnd } => {
            window_cmds::toggle_maximize_window_cmd(ctx, hwnd)
        }
        UiAction::CloseWindow { hwnd } => window_cmds::close_window_cmd(ctx, hwnd),
        UiAction::CloseAllAppWindows { group_key } => {
            window_cmds::close_all_app_windows(ctx, &group_key)
        }
        UiAction::RunAppAsAdmin { group_key } => window_cmds::run_app_as_admin_cmd(ctx, &group_key),
        UiAction::OpenAppFileLocation { group_key } => {
            window_cmds::open_app_file_location_cmd(ctx, &group_key)
        }
        UiAction::OpenAppProperties { group_key } => {
            window_cmds::open_app_properties_cmd(ctx, &group_key)
        }
        UiAction::LaunchApp {
            path,
            arguments,
            aumid,
        } => shell_cmds::launch_app_isolated(ctx, &path, &arguments, aumid.as_deref()),
        UiAction::TogglePinApp { group_key, pin } => {
            shell_cmds::toggle_pin_app(ctx, &group_key, pin)
        }
        UiAction::TogglePinInstalledApp {
            display_name,
            launch_path,
            aumid,
            pin,
        } => shell_cmds::toggle_pin_installed_app(
            ctx,
            &display_name,
            &launch_path,
            aumid.as_deref(),
            pin,
        ),
        UiAction::ReorderDockApp {
            from_index,
            to_index,
        } => shell_cmds::reorder_dock_app(ctx, from_index, to_index),
        UiAction::DropPinPaths {
            insert_index,
            paths,
        } => shell_cmds::drop_pin_paths(ctx, insert_index, paths),
        UiAction::SetAppIconLook { app_key, look } => {
            shell_cmds::set_app_icon_look(ctx, &app_key, look);
            ctx.effects.rebake_icons = true;
        }
        UiAction::ToggleTidyCategory { .. } => ctx.state.bump_dock(),
        UiAction::SetAppAudioVolume {
            pid,
            volume_percent,
        } => media_cmds::set_app_audio_volume(ctx, pid, volume_percent),
        UiAction::ToggleAppAudioMute { pid } => media_cmds::toggle_app_audio_mute(ctx, pid),
        UiAction::OpenWindowHub { group_key, anchor } => {
            ctx.effects.open_flyout = Some((FlyoutTarget::WindowHub { group_key }, anchor));
        }
        UiAction::OpenAppContextMenu { group_key, anchor } => {
            window_cmds::request_app_jump_list(ctx, &group_key);
            ctx.effects.open_app_context = Some((group_key, anchor));
        }
        UiAction::InvokeJumpListItem { app_key, item_id } => {
            window_cmds::invoke_jump_list_item(ctx, &app_key, &item_id);
        }
        UiAction::ToggleStartLauncher => ctx.effects.toggle_omni = true,
        UiAction::EmptyDockDoubleClick => {
            if let Some(act) = resolve_empty_dock_double_click(&ctx.state.shell.prefs) {
                dispatch_ui_action(ctx, act);
            }
        }
        UiAction::EmptyDockMiddleClick => {
            if let Some(act) = resolve_empty_dock_middle_click(&ctx.state.shell.prefs) {
                dispatch_ui_action(ctx, act);
            }
        }
        UiAction::EmptyDockWheel { delta } => {
            if let Some(act) = resolve_empty_dock_wheel(&ctx.state.shell.prefs, delta) {
                dispatch_ui_action(ctx, act);
            }
        }
        UiAction::OpenDockQuickMenu { anchor } => {
            ctx.effects.open_dock_quick_menu = Some(anchor);
        }
        UiAction::OpenDockWidgetPicker { anchor } => {
            let anc = (anchor.width() > 0 || anchor.left != 0 || anchor.top != 0).then_some(anchor);
            ctx.effects.open_flyout = Some((FlyoutTarget::DockWidgetPicker, anc));
        }
        UiAction::ToggleDockWidgetLive { widget_id } => {
            productivity_cmds::toggle_dock_widget_live(ctx, &widget_id);
        }
        UiAction::AddDockFolder => productivity_cmds::request_add_dock_folder(ctx),
        UiAction::RemoveDockFolder { folder_path } => {
            productivity_cmds::remove_dock_folder_live(ctx, &folder_path);
        }
        UiAction::AppMiddleClick { group_key } => {
            gestures::handle_app_middle_click(ctx, &group_key);
        }
        UiAction::LaunchNewInstance { group_key } => {
            shell_cmds::launch_new_instance_for_group(ctx, &group_key);
        }
        UiAction::InvokeDockWidget {
            widget_id,
            kind,
            anchor,
        } => {
            dock_widget_cmds::invoke_dock_widget(ctx, &widget_id, &kind, anchor);
        }
        UiAction::InvokeDockWidgetAt {
            widget_id,
            kind,
            rel_x,
            anchor,
        } => {
            dock_widget_cmds::invoke_dock_widget_at(ctx, &widget_id, &kind, rel_x, anchor);
        }
        UiAction::DockWidgetTransport { widget_id, command } => {
            dock_widget_cmds::handle_dock_widget_transport(ctx, &widget_id, &command);
        }
        UiAction::ReorderDockWidget {
            widget_id,
            target_zone,
            target_order,
        } => {
            dock_widget_cmds::reorder_dock_widget_live(ctx, &widget_id, &target_zone, target_order);
        }
        UiAction::OpenDockWidgetMenu {
            widget_id,
            kind,
            current_variant,
            current_zone,
            anchor,
        } => {
            ctx.effects.open_dock_widget_menu = Some(DockWidgetMenuReq {
                widget_id,
                kind,
                current_variant,
                current_zone,
                anchor,
            });
        }
        UiAction::SetDockWidgetVariantLive { widget_id, variant } => {
            dock_widget_cmds::set_dock_widget_variant_live(ctx, &widget_id, &variant);
        }
        UiAction::SetDockWidgetZoneLive { widget_id, zone } => {
            dock_widget_cmds::set_dock_widget_zone_live(ctx, &widget_id, &zone);
        }
        UiAction::RemoveDockWidgetLive { widget_id } => {
            dock_widget_cmds::remove_dock_widget_live(ctx, &widget_id);
        }
        UiAction::OpenFolderStack {
            folder_path,
            anchor,
        } => {
            dock_widget_cmds::open_folder_stack(ctx, &folder_path, anchor);
        }
        UiAction::WidgetWheel { widget_id, delta } => {
            gestures::handle_widget_wheel(ctx, &widget_id, delta);
        }
        UiAction::InvokeEmptyDockGesture { gesture } => {
            gestures::handle_empty_dock_gesture(ctx, gesture);
        }
        UiAction::ToggleDesktopWidgetsEdit => {
            crate::shell::widgets_input::toggle_desktop_widgets_edit_mode(ctx.state, &ctx.stores);
            ctx.effects.needs_widgets_sync = true;
            ctx.effects.close_overlay = true;
        }
        UiAction::ToggleDockAutoHide => {
            let next_auto = ctx.state.shell.prefs.effective_dock_mode() != "AutoHide";
            ctx.state.shell.prefs.dock_auto_hide = next_auto;
            ctx.state.shell.prefs.dock_visibility_mode = Some(if next_auto {
                "AutoHide".into()
            } else {
                "AlwaysVisible".into()
            });
            ctx.save_prefs();
            ctx.effects.needs_taskbar_sync = true;
            ctx.effects.force_appbar_reapply = true;
            ctx.effects.needs_bounds_sync = true;
            ctx.effects.close_overlay = true;
            ctx.state.bump_dock();
        }
        UiAction::SetDockIconSize(pct) => {
            ctx.state.shell.prefs.dock_icon_size_percent = pct;
            ctx.state.shell.prefs.normalize();
            ctx.save_prefs();
            ctx.state.bump_dock();
            ctx.state.bump_flyout();
        }
        UiAction::SelfHealShell => {
            let was_safe = ctx.state.shell.diag_safe_mode;
            ctx.state.shell.diag_safe_mode = false;
            let _ = std::fs::remove_file(aurora_data_dir().join("boot_sentinel.json"));
            if ctx.state.shell.effective_native_taskbar_hidden() {
                let _ = aurora_win32::start_tray_proxy();
                aurora_win32::ensure_tray_proxy_topmost();
            }
            ctx.effects.needs_taskbar_sync = true;
            ctx.effects.force_appbar_reapply = true;
            ctx.effects.needs_bounds_sync = true;
            ctx.effects.needs_theme_sync = true;
            ctx.effects.rebake_icons = true;
            ctx.effects.close_overlay = true;
            if was_safe {
                ctx.toast(
                    "Normal Moda Dönüldü",
                    "Güvenli mod kapatıldı; görev çubuğu ve AppBar yeniden etkin.",
                );
            } else {
                ctx.toast(
                    "Kabuk Yenilendi",
                    "Görev çubuğu, AppBar ve tema katmanları tazelendi.",
                );
            }
        }
        UiAction::RestoreNativeTaskbar => {
            restore_taskbar_standalone();
            ctx.state.shell.prefs.hide_native_taskbar_while_active = false;
            ctx.save_prefs();
            ctx.effects.needs_taskbar_sync = true;
            ctx.effects.close_overlay = true;
            ctx.toast(
                "Windows Görev Çubuğu",
                "Yerel Windows görev çubuğu geri getirildi.",
            );
        }
        UiAction::ExitAurora => {
            ctx.effects.close_overlay = true;
            ctx.effects.should_exit = true;
        }

        // Dynamic Island / Crown
        UiAction::ToggleIslandExpanded => ctx.effects.toggle_island_expanded = true,
        UiAction::SetIslandExpanded(expanded) => ctx.effects.set_island_expanded = Some(expanded),
        UiAction::SwitchCrownTab(tab) => {
            ctx.effects.switch_crown_tab = Some(tab);
            if tab == CrownTab::SuperShelf {
                productivity_cmds::refresh_clipboard_cache(ctx);
                let _ = ctx
                    .bg_tx
                    .try_send(crate::workers::BgCommand::CheckClipboard);
            }
            ctx.state.telemetry.metrics_tab_active = tab == CrownTab::Telemetry;
            ctx.effects.needs_demand_sync = true;
            ctx.state.bump_crown();
        }
        UiAction::MediaPrevious => media_cmds::media_cmd(ctx, "prev"),
        UiAction::MediaPlayPause => media_cmds::media_cmd(ctx, "play_pause"),
        UiAction::MediaNext => media_cmds::media_cmd(ctx, "next"),
        UiAction::MediaSeekRatio(ratio) => media_cmds::media_seek_ratio(ctx, ratio),
        UiAction::SetMasterVolume(pct) => media_cmds::set_master_volume(ctx, pct),
        UiAction::ToggleMasterMute => media_cmds::toggle_master_mute(ctx),
        UiAction::SetMicVolume(pct) => media_cmds::set_mic_volume(ctx, pct),
        UiAction::ToggleMicMute => media_cmds::toggle_mic_mute(ctx),
        UiAction::SelectAudioOutput { device_id } => {
            media_cmds::select_audio_output(ctx, &device_id)
        }
        UiAction::SelectAudioInput { device_id } => media_cmds::select_audio_input(ctx, &device_id),
        UiAction::SetMonitorBrightness {
            monitor_id,
            percent,
        } => media_cmds::set_monitor_brightness(ctx, &monitor_id, percent),
        UiAction::ToggleQuickControl { kind } => media_cmds::toggle_quick_control(ctx, kind),
        UiAction::SetControlCenterStyle(style) => {
            ctx.state.shell.prefs.control_center_style = style;
            ctx.state.shell.prefs.normalize();
            ctx.save_prefs();
            ctx.effects.resize_active_flyout = true;
            ctx.state.bump_flyout();
        }
        UiAction::OpenWindowsSettingsUri(uri) => {
            let trimmed = uri.trim();
            if trimmed.starts_with("ms-settings:") && !trimmed.contains(char::is_whitespace) {
                let _ = aurora_win32::launch_target(trimmed);
                ctx.effects.close_overlay = true;
            }
        }
        UiAction::DismissIslandAlert => {
            ctx.state.notifications.active_island_toast = None;
            ctx.state.media_audio.active_bt_popin = None;
            ctx.state.bump_crown();
        }

        // System Tray, Flyouts & Productivity
        UiAction::OpenFlyout { target, anchor } => {
            ctx.effects.open_flyout = Some((target, anchor));
        }
        UiAction::CloseActiveOverlay => ctx.effects.close_overlay = true,
        UiAction::ActivateTrayApp { app_id } => tray_cmds::activate_tray_app(ctx, &app_id),
        UiAction::OpenTrayContextMenu { app_key, anchor } => {
            tray_cmds::open_tray_context_menu(ctx, &app_key, anchor);
        }
        UiAction::InvokeTrayMenuItem { app_key, item_id } => {
            tray_cmds::invoke_tray_menu_item(ctx, &app_key, &item_id);
        }
        UiAction::TrayAppAction { app_id, op } => {
            tray_cmds::handle_tray_app_operation(ctx, &app_id, op);
        }
        UiAction::ActivateNotification { notification_id } => {
            tray_cmds::activate_notification_cmd(ctx, notification_id);
        }
        UiAction::DismissNotification { notification_id } => {
            tray_cmds::dismiss_notification_cmd(ctx, notification_id);
        }
        UiAction::ClearAllNotifications => tray_cmds::clear_all_notifications(ctx),
        UiAction::ToggleNotificationAppMute { app_name } => {
            tray_cmds::toggle_notification_app_mute(ctx, &app_name);
        }
        UiAction::OpenLocalPath {
            path,
            reveal_parent,
        } => widget_cmds::open_local_path(ctx, &path, reveal_parent),
        UiAction::RemoveDropShelfItem { id } => widget_cmds::remove_drop_shelf_item(ctx, &id),
        UiAction::DropChooserSelect { zone, format } => {
            drop_shelf_cmds::handle_drop_chooser_select(ctx, zone, format);
        }
        UiAction::DropChooserDismiss => drop_shelf_cmds::handle_drop_chooser_dismiss(ctx),
        UiAction::ShelfItemOpen { index } => drop_shelf_cmds::shelf_item_open(ctx, index),
        UiAction::ShelfItemQr { index } => drop_shelf_cmds::shelf_item_qr(ctx, index),
        UiAction::ShelfItemConvert { index, format } => {
            drop_shelf_cmds::shelf_item_convert(ctx, index, format);
        }
        UiAction::ShelfItemCopyPath { index } => drop_shelf_cmds::shelf_item_copy_path(ctx, index),
        UiAction::ShelfItemReveal { index } => drop_shelf_cmds::shelf_item_reveal(ctx, index),
        UiAction::ShelfItemRemove { index } => drop_shelf_cmds::shelf_item_remove(ctx, index),
        UiAction::ShelfClearAll => drop_shelf_cmds::shelf_clear_all(ctx),
        UiAction::StartLanQrShare { path } => widget_cmds::start_lan_qr_share(ctx, &path),
        UiAction::StopLanQrShare | UiAction::StopQrShare => widget_cmds::stop_lan_qr_share(ctx),
        UiAction::StartQrSharePickFile => productivity_cmds::request_pick_qr_share_file(ctx),
        UiAction::CopyQrShareUrl => productivity_cmds::copy_qr_share_url(ctx),
        UiAction::ClipboardCopyEntry { id } => productivity_cmds::clipboard_copy_entry(ctx, id),
        UiAction::ClipboardTogglePin { id } => productivity_cmds::clipboard_toggle_pin(ctx, id),
        UiAction::ClipboardDeleteEntry { id } => productivity_cmds::clipboard_delete_entry(ctx, id),
        UiAction::ClipboardClearUnpinned => productivity_cmds::clipboard_clear_unpinned(ctx),
        UiAction::SelectCalendarDay { year, month, day } => {
            widget_cmds::select_calendar_day(ctx, year, month, day);
        }
        UiAction::AddAgendaNote { date_key, text } => {
            productivity_cmds::add_agenda_note(ctx, &date_key, &text);
        }
        UiAction::DeleteAgendaNote { date_key, index } => {
            productivity_cmds::delete_agenda_note(ctx, &date_key, index);
        }
        UiAction::AddQuickTodo { text } => productivity_cmds::add_quick_todo(ctx, &text),
        UiAction::ToggleQuickTodo { id } => productivity_cmds::toggle_quick_todo(ctx, &id),
        UiAction::DeleteQuickTodo { id } => productivity_cmds::delete_quick_todo(ctx, &id),
        UiAction::PomodoroToggle => productivity_cmds::pomodoro_toggle(ctx),
        UiAction::PomodoroReset => productivity_cmds::pomodoro_reset(ctx),
        UiAction::PomodoroCycleDuration => productivity_cmds::pomodoro_cycle_duration(ctx),
        UiAction::SetPowerMode(mode) => widget_detail_cmds::set_power_mode_cmd(ctx, &mode),
        UiAction::SwitchKeyboardLayout(hkl) => {
            widget_detail_cmds::switch_keyboard_layout_cmd(ctx, &hkl)
        }
        UiAction::SwitchVirtualDesktop(idx) => {
            widget_detail_cmds::switch_virtual_desktop_cmd(ctx, idx)
        }
        UiAction::AddVirtualDesktop => widget_detail_cmds::add_virtual_desktop_cmd(ctx),
        UiAction::CopyLocalIp => widget_detail_cmds::copy_local_ip_cmd(ctx),
        UiAction::InvokeQuickWheel { op } => widget_cmds::invoke_quick_wheel(ctx, op),

        // OmniSearch (strictly isolated)
        UiAction::CloseOmniSearch => ctx.effects.close_omni = true,
        UiAction::CopyTextToClipboard { text } => widget_cmds::copy_text_to_clipboard(ctx, &text),
        UiAction::OpenSafeWebUrl { url } => shell_cmds::open_safe_web_url_cmd(ctx, &url),
        UiAction::RunOmniCommand { command } => shell_cmds::run_omni_command(ctx, &command),

        // Shell & Focus Utilities
        UiAction::OpenSettingsStudio { initial_section } => {
            ctx.effects.close_overlay = true;
            if !spawn_settings_studio_process(initial_section.as_deref()) {
                ctx.toast("Stüdyo Açılamadı", "Ayarlar Stüdyosu başlatılamadı.");
            }
        }
        UiAction::StartSnipTool(mode) => widget_cmds::start_snip_tool(ctx, mode),
        UiAction::ActivateNode { .. } => {}
        UiAction::DismissOsd => {
            ctx.state.media_audio.active_osd = None;
            ctx.effects.dismiss_osd = true;
            ctx.state.bump_crown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use crate::workers::BgSender;
    use aurora_core::ShellRuntimePreferences;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn self_heal_shell_exits_safe_mode_and_forces_appbar_resync() {
        let dir =
            std::env::temp_dir().join(format!("aurora_self_heal_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let widgets_store = WidgetsLayoutStore::new(Some(dir.clone()));
        let aurora_db = AuroraDb::open(Some(dir.join("aurora.db")));
        let clip_db = ClipboardVaultDb::open(Some(dir.join("clip.db")));
        let aux_store = AuxiliaryStateStore::new(Some(dir.clone()));
        let logger = PrivacySafeLogger::new(Some(dir.join("logs")));

        let prefs = ShellRuntimePreferences {
            hide_native_taskbar_while_active: false,
            ..Default::default()
        };
        let mut state = AppState::in_memory_default(prefs);
        state.shell.diag_safe_mode = true;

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

        dispatch_ui_action(&mut cmd_ctx, UiAction::SelfHealShell);
        assert!(!cmd_ctx.state.shell.diag_safe_mode);
        assert!(cmd_ctx.effects.needs_taskbar_sync);
        assert!(cmd_ctx.effects.force_appbar_reapply);
        assert!(cmd_ctx.effects.needs_bounds_sync);
        assert!(cmd_ctx.effects.needs_theme_sync);
        assert!(cmd_ctx.effects.rebake_icons);
        assert!(cmd_ctx.effects.close_overlay);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
