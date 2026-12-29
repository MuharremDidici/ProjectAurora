//! GPU surface host, RAII HWND teardown guard, immediate resize synchronization, and
//! device-loss recovery for the on-demand Settings Studio window.

use std::time::Instant;

use aurora_core::{PhysicalRect, ShellRuntimePreferences};
use aurora_render::{
    CompositionSurface, GpuContext, IconAtlas, LayoutFrame, OpticalGlassHost, Painter,
    PresentOutcome, RectF, TextLayoutCache,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, IsZoomed, RegisterWindowMessageW, SendMessageW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWLP_USERDATA, SC_MOVE, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_SYSCOMMAND,
};

use crate::action_ids::StudioHitTarget;
use crate::model::{StudioCommand, StudioState, StudioUpdatePhase};
use crate::render_studio_frame;
use crate::studio_updater::{
    apply_update_event, launch_verified_installer, open_official_release_page, StudioUpdateEvent,
    StudioUpdaterWorker,
};
use crate::studio_window::{CommandCallback, ExternalSyncCallback, StorageGlassPolicy};

/// OS-wide registered Win32 message broadcast by `aurora.exe` whenever Desktop/Dock widgets
/// change on disk (deletion, move, resize, variant/skin switch) so open Studio windows refresh
/// immediately without waiting for manual interaction.
pub const WIDGETS_CHANGED_MESSAGE_NAME: &str = "AuroraV9WidgetsChanged";

/// Returns the OS-registered Win32 message ID for [`WIDGETS_CHANGED_MESSAGE_NAME`].
pub fn widgets_changed_message_id() -> u32 {
    // SAFETY: `RegisterWindowMessageW` is thread-safe and returns a stable OS-wide message ID
    // (or 0 on error, which callers guard against matching `WM_NULL`).
    unsafe { RegisterWindowMessageW(w!("AuroraV9WidgetsChanged")) }
}

/// Returns `true` when `(msg, wparam)` should invoke [`StudioWindowOptions::on_external_sync`]:
/// - Registered OS message `"AuroraV9WidgetsChanged"` (when non-zero), OR
/// - `WM_ACTIVATE` when `LOWORD(wparam) != WA_INACTIVE` (`WA_ACTIVE` or `WA_CLICKACTIVE`).
pub fn should_trigger_external_sync(msg: u32, wparam: usize, widgets_changed_msg: u32) -> bool {
    if widgets_changed_msg != 0 && msg == widgets_changed_msg {
        return true;
    }
    msg == WM_ACTIVATE && (wparam & 0xFFFF) as u32 != WA_INACTIVE
}

/// Invokes the optional external-sync callback against `state`, bumping `state.revision` when the
/// callback reports changes (`true`). Shared by [`StudioHost`] and headless unit tests.
pub fn apply_external_sync(
    state: &mut StudioState,
    on_external_sync: &mut Option<ExternalSyncCallback>,
) -> bool {
    let Some(cb) = on_external_sync.as_mut() else {
        return false;
    };
    if cb(state) {
        state.bump_revision();
        return true;
    }
    false
}

/// Classifies whether completed `cmds` require reloading persisted wallpaper preferences from
/// disk (`(needs_wp_reload, applied_wallpaper)`).
pub(crate) fn wallpaper_reload_flags(
    cmds: &[StudioCommand],
    auto_sync_enabled: bool,
) -> (bool, bool) {
    let applied = cmds
        .iter()
        .any(|c| matches!(c, StudioCommand::ApplyThemeWallpaper(_)));
    let restored = cmds
        .iter()
        .any(|c| matches!(c, StudioCommand::RestoreOriginalWallpaper));
    let synced_select = auto_sync_enabled
        && cmds
            .iter()
            .any(|c| matches!(c, StudioCommand::SelectTheme(_)));
    (applied || restored || synced_select, applied)
}

/// Reconciles live `StudioState` wallpaper fields against reloaded `ShellRuntimePreferences`
/// after a synchronous wallpaper command finishes. Returns `true` when `state` changed.
pub(crate) fn sync_wallpaper_prefs_after_command(
    state: &mut StudioState,
    reloaded: &ShellRuntimePreferences,
    applied_wallpaper: bool,
) -> bool {
    let mut changed = false;
    if state.prefs.saved_original_wallpaper_path != reloaded.saved_original_wallpaper_path {
        state.prefs.saved_original_wallpaper_path = reloaded.saved_original_wallpaper_path.clone();
        changed = true;
    }
    if state.prefs.auto_sync_theme_wallpaper != reloaded.auto_sync_theme_wallpaper {
        state.prefs.auto_sync_theme_wallpaper = reloaded.auto_sync_theme_wallpaper;
        changed = true;
    }
    if applied_wallpaper
        && state.wallpaper_status_msg.as_deref() == Some("Duvar kağıdı uygulanıyor…")
    {
        state.wallpaper_status_msg = Some("Duvar kağıdı uygulandı".into());
        changed = true;
    }
    if changed {
        state.bump_revision();
    }
    changed
}

/// Win32 actions that can synchronously re-enter `studio_wnd_proc` (`WM_SIZE`, modal move/resize
/// loop, `WM_CLOSE`) and therefore MUST execute ONLY after the `RefCell<StudioHost>` borrow drops.
pub(crate) enum DeferredWinAction {
    Minimize,
    ToggleMaximize,
    Close,
    StartCaptionDrag,
    SetWindowRect(RECT),
}

/// RAII guard guaranteeing `DestroyWindow` and `GWLP_USERDATA` detachment on every exit path.
pub(crate) struct StudioHwndGuard {
    pub hwnd: HWND,
}

impl Drop for StudioHwndGuard {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            // SAFETY: Detaches user-data pointer before destroying our owned top-level HWND so
            // `WM_DESTROY` cannot dereference a freed `StudioHost`.
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

pub(crate) struct StudioHost<'a> {
    pub hwnd: HWND,
    pub gpu: GpuContext,
    pub surface: CompositionSurface,
    pub glass: Option<OpticalGlassHost>,
    pub policy: StorageGlassPolicy,
    pub text_cache: TextLayoutCache,
    pub atlas: IconAtlas,
    pub state: &'a mut StudioState,
    pub on_command: Option<CommandCallback>,
    pub on_external_sync: Option<ExternalSyncCallback>,
    pub widgets_changed_msg: u32,
    pub updater: StudioUpdaterWorker,
    pub in_command_callback: bool,
    pub pending_external_sync: bool,
    pub last_frame: Option<LayoutFrame>,
    pub active_drag: Option<(StudioHitTarget, RectF)>,
    pub dpi_scale: f32,
    pub width_px: u32,
    pub height_px: u32,
    pub tracking_leave: bool,
    pub emitted_commands: Vec<StudioCommand>,
    pub closed: bool,
}

impl StudioHost<'_> {
    fn corner_radius_px(&self) -> f32 {
        if self.state.is_maximized {
            0.0
        } else {
            8.0 * self.dpi_scale
        }
    }

    /// Immediately resizes `CompositionSurface` + `OpticalGlassHost` to exact `(w_px, h_px)`,
    /// updates live `StudioState` DIP viewport, forces a full-surface invalidation & revision bump,
    /// and executes a synchronous repaint so dragging edges or clicking Maximize has zero void.
    pub(crate) fn sync_surface_size(&mut self, w_px: u32, h_px: u32, maximized: bool) {
        if self.closed || w_px < 4 || h_px < 4 {
            return;
        }
        self.width_px = w_px;
        self.height_px = h_px;
        self.state.is_maximized = maximized;
        self.state.viewport_w_dip = w_px as f32 / self.dpi_scale;
        self.state.viewport_h_dip = h_px as f32 / self.dpi_scale;

        let _ = self.surface.resize(&self.gpu, w_px, h_px);
        self.surface.invalidate_full();

        let corner_px = self.corner_radius_px();
        if let Some(ref mut glass) = self.glass {
            let _ = glass.resize_bounds(w_px as f32, h_px as f32, corner_px);
        }
        self.state.bump_revision();
        self.repaint();
    }

    pub(crate) fn repaint(&mut self) {
        if self.closed || self.width_px < 4 || self.height_px < 4 {
            return;
        }
        let w_dip = self.width_px as f32 / self.dpi_scale;
        let h_dip = self.height_px as f32 / self.dpi_scale;
        self.state.viewport_w_dip = w_dip;
        self.state.viewport_h_dip = h_dip;
        let theme = self.state.resolved_theme();
        let studio_mat = self.state.resolved_studio_material(&theme);
        let corner_px = self.corner_radius_px();

        if let Some(ref mut glass) = self.glass {
            let _ = glass.update_surface(
                &studio_mat,
                theme.color_mode,
                self.width_px as f32,
                self.height_px as f32,
                corner_px,
                &mut self.policy,
                Instant::now(),
            );
        }

        let dev_gen = self.gpu.device_generation();
        let dpi_scale = self.dpi_scale;
        let prev_scroll = self.state.scroll_y;
        let mut built_frame: Option<LayoutFrame> = None;

        let present_res = self.surface.present_if_changed(
            &self.gpu,
            self.state.revision,
            |dc, paint_cache, _| {
                let painter = Painter::with_cache(dc, &self.gpu, paint_cache);
                built_frame = Some(render_studio_frame(
                    &painter,
                    w_dip,
                    h_dip,
                    dpi_scale,
                    dev_gen,
                    false,
                    self.state,
                    &mut self.text_cache,
                    &mut self.atlas,
                ));
            },
        );

        // If `render_studio_frame` clamped `scroll_y` to a newly reduced `max_scroll_y`,
        // immediately re-present once so rendered pixels and `last_frame` hit rects stay synced.
        if (prev_scroll - self.state.scroll_y).abs() > 0.5 && built_frame.is_some() {
            self.state.bump_revision();
            let _ = self.surface.present_if_changed(
                &self.gpu,
                self.state.revision,
                |dc, paint_cache, _| {
                    let painter = Painter::with_cache(dc, &self.gpu, paint_cache);
                    built_frame = Some(render_studio_frame(
                        &painter,
                        w_dip,
                        h_dip,
                        dpi_scale,
                        dev_gen,
                        false,
                        self.state,
                        &mut self.text_cache,
                        &mut self.atlas,
                    ));
                },
            );
        }

        if let Some(f) = built_frame {
            self.last_frame = Some(f);
        }

        if let Ok(PresentOutcome::DeviceLost) = present_res {
            let _ = self.policy.guard().record_device_loss();
            if let Ok(next_gen) = self.gpu.recover_device() {
                self.text_cache.clear();
                self.atlas.invalidate_gpu(next_gen);
                let _ = self.surface.recreate_after_device_loss(&self.gpu);
                self.glass = OpticalGlassHost::attach(self.hwnd, &mut self.policy).ok();
                self.state.bump_revision();
            }
        }
    }

    /// Runs [`StudioWindowOptions::on_external_sync`] when registered; if `StudioState` changed,
    /// immediately bumps revision, invalidates the full swapchain surface, and repaints.
    /// Defers cleanly if a modal `on_command` callback is currently on the call stack.
    pub(crate) fn run_external_sync(&mut self) -> bool {
        if self.closed {
            return false;
        }
        if self.in_command_callback {
            self.pending_external_sync = true;
            return false;
        }
        if apply_external_sync(self.state, &mut self.on_external_sync) {
            self.surface.invalidate_full();
            self.repaint();
            return true;
        }
        false
    }

    pub(crate) fn begin_command_callback(&mut self) -> Option<CommandCallback> {
        let cb = self.on_command.take()?;
        self.in_command_callback = true;
        Some(cb)
    }

    pub(crate) fn finish_command_callback(
        &mut self,
        cb: Option<CommandCallback>,
        cmds: &[StudioCommand],
    ) {
        if let Some(cb) = cb {
            self.on_command = Some(cb);
        }
        self.in_command_callback = false;
        if self.pending_external_sync {
            self.pending_external_sync = false;
            let _ = self.run_external_sync();
        }
        let needs_folder_reload = cmds.iter().any(|c| {
            matches!(
                c,
                StudioCommand::AddDockFolder | StudioCommand::ImportBackup
            )
        });
        let (needs_wp_reload, applied_wp) =
            wallpaper_reload_flags(cmds, self.state.prefs.auto_sync_theme_wallpaper);
        if needs_folder_reload || needs_wp_reload {
            let reloaded = aurora_storage::ShellPreferencesStore::new(None).load();
            let mut dirty = false;
            if needs_folder_reload {
                self.state
                    .hydrate_dock_folders(reloaded.dock_folder_paths.as_deref().unwrap_or(&[]));
                self.state.status_banner = None;
                dirty = true;
            }
            if (needs_wp_reload || needs_folder_reload)
                && sync_wallpaper_prefs_after_command(self.state, &reloaded, applied_wp)
            {
                dirty = true;
            }
            if dirty {
                self.surface.invalidate_full();
                self.repaint();
            }
        }
    }

    pub(crate) fn collect_commands(
        &mut self,
        deferred: &mut Vec<DeferredWinAction>,
        callback_cmds: &mut Vec<StudioCommand>,
    ) {
        let cmds = self.state.drain_commands();
        for cmd in cmds {
            callback_cmds.push(cmd.clone());
            match cmd {
                StudioCommand::WindowMinimize => deferred.push(DeferredWinAction::Minimize),
                StudioCommand::WindowToggleMaximize => {
                    deferred.push(DeferredWinAction::ToggleMaximize);
                }
                StudioCommand::WindowClose => {
                    self.closed = true;
                    deferred.push(DeferredWinAction::Close);
                }
                StudioCommand::CheckForUpdates => {
                    let manifest_url = self.state.prefs.update_manifest_url.clone();
                    self.updater.start_check(self.hwnd, manifest_url);
                    self.emitted_commands.push(cmd);
                }
                StudioCommand::DownloadAndInstallUpdate(ref manifest) => {
                    self.updater
                        .start_download_and_verify(self.hwnd, manifest.clone());
                    self.emitted_commands.push(cmd);
                }
                StudioCommand::OpenReleasePage => {
                    let manifest = match &self.state.update_phase {
                        StudioUpdatePhase::UpdateAvailable { manifest, .. }
                        | StudioUpdatePhase::Downloading { manifest, .. } => Some(manifest),
                        StudioUpdatePhase::Error { last_manifest, .. } => last_manifest.as_ref(),
                        _ => None,
                    };
                    let _ = open_official_release_page(manifest);
                    self.emitted_commands.push(cmd);
                }
                other => self.emitted_commands.push(other),
            }
        }
    }

    pub(crate) fn drain_update_events(&mut self, deferred: &mut Vec<DeferredWinAction>) {
        if self.closed {
            return;
        }
        let mut any = false;
        while let Some(ev) = self.updater.try_recv() {
            any = true;
            if matches!(
                ev,
                StudioUpdateEvent::CheckFinished(_) | StudioUpdateEvent::DownloadFinished { .. }
            ) {
                self.updater.clear_busy();
            }
            let hhmm = chrono::Local::now().format("%H:%M").to_string();
            if let Some(installer_path) = apply_update_event(self.state, ev, &hhmm) {
                match launch_verified_installer(&installer_path) {
                    Ok(true) => {
                        self.closed = true;
                        deferred.push(DeferredWinAction::Close);
                        break;
                    }
                    Ok(false) => {
                        self.state.preview.update_status_label =
                            "Doğrulanan kurulum sihirbazı başlatıldı.".into();
                        self.state.bump_revision();
                    }
                    Err(err) => {
                        self.state.update_phase = StudioUpdatePhase::Error {
                            message: err.clone(),
                            last_manifest: None,
                        };
                        self.state.preview.update_status_label = err;
                        self.state.bump_revision();
                    }
                }
            }
        }
        if any && !self.closed {
            self.surface.invalidate_full();
            self.repaint();
        }
    }
}

pub(crate) fn query_primary_work_area() -> PhysicalRect {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `MonitorFromPoint` and `GetMonitorInfoW` perform read-only monitor queries with
    // `cbSize == size_of::<MONITORINFO>()`.
    let ok = unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        !hmon.is_invalid() && GetMonitorInfoW(hmon, &mut info).as_bool()
    };
    if ok {
        let r = info.rcWork;
        PhysicalRect::new(
            r.left,
            r.top,
            (r.right - r.left).max(640),
            (r.bottom - r.top).max(480),
        )
    } else {
        PhysicalRect::new(0, 0, 1920, 1040)
    }
}

pub(crate) fn execute_deferred_win_action(hwnd: HWND, action: DeferredWinAction) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    match action {
        DeferredWinAction::Minimize => {
            // SAFETY: `hwnd` is our owned top-level window; no `RefCell` borrow is active.
            unsafe {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
        DeferredWinAction::ToggleMaximize => {
            // SAFETY: `hwnd` is our owned top-level window; synchronous `WM_SIZE` can safely borrow.
            unsafe {
                if IsZoomed(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
            }
        }
        DeferredWinAction::Close => {
            // SAFETY: Posts `WM_CLOSE` cleanly to end our modal message loop.
            unsafe {
                let _ = SendMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        DeferredWinAction::StartCaptionDrag => {
            // SAFETY: Releases capture and enters native Win32 caption drag loop with no borrow held.
            unsafe {
                let _ = ReleaseCapture();
                let _ = SendMessageW(
                    hwnd,
                    WM_SYSCOMMAND,
                    WPARAM((SC_MOVE | 2) as usize),
                    LPARAM(0),
                );
            }
        }
        DeferredWinAction::SetWindowRect(rc) => {
            // SAFETY: Resizes our owned window to the Windows-suggested DPI rectangle cleanly.
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rc.left,
                    rc.top,
                    (rc.right - rc.left).max(400),
                    (rc.bottom - rc.top).max(300),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio_window::StudioWindowOptions;
    use windows::Win32::UI::WindowsAndMessaging::{
        WA_ACTIVE, WA_CLICKACTIVE, WM_MOUSEMOVE, WM_NULL, WM_PAINT,
    };

    #[test]
    fn widgets_changed_message_id_is_non_zero_and_stable() {
        let id1 = widgets_changed_message_id();
        let id2 = widgets_changed_message_id();
        assert_ne!(id1, 0);
        assert_eq!(id1, id2);
        assert_eq!(WIDGETS_CHANGED_MESSAGE_NAME, "AuroraV9WidgetsChanged");
    }

    #[test]
    fn external_sync_triggers_on_widgets_changed_and_wm_activate_active_only() {
        let reg_msg = widgets_changed_message_id();
        assert!(should_trigger_external_sync(reg_msg, 0, reg_msg));
        // Guard against unregistered message ID `0` accidentally matching `WM_NULL`.
        assert!(!should_trigger_external_sync(WM_NULL, 0, 0));

        // `WM_ACTIVATE`: LOWORD != WA_INACTIVE triggers sync; WA_INACTIVE does not.
        assert!(should_trigger_external_sync(
            WM_ACTIVATE,
            WA_ACTIVE as usize,
            reg_msg
        ));
        assert!(should_trigger_external_sync(
            WM_ACTIVATE,
            WA_CLICKACTIVE as usize,
            reg_msg
        ));
        assert!(should_trigger_external_sync(
            WM_ACTIVATE,
            (1usize << 16) | (WA_ACTIVE as usize),
            reg_msg
        ));
        assert!(!should_trigger_external_sync(
            WM_ACTIVATE,
            WA_INACTIVE as usize,
            reg_msg
        ));
        assert!(!should_trigger_external_sync(
            WM_ACTIVATE,
            (1usize << 16) | (WA_INACTIVE as usize),
            reg_msg
        ));

        // Ordinary input/paint messages must not trigger disk sync.
        assert!(!should_trigger_external_sync(WM_PAINT, 0, reg_msg));
        assert!(!should_trigger_external_sync(WM_MOUSEMOVE, 0, reg_msg));
    }

    #[test]
    fn apply_external_sync_bumps_revision_only_when_state_changes() {
        let mut state = StudioState::default();
        assert!(state.enabled_desktop_widgets.contains("weather"));
        let rev0 = state.revision;

        // No callback -> no-op
        let mut opts = StudioWindowOptions::default();
        assert!(opts.on_external_sync.is_none());
        assert!(!apply_external_sync(&mut state, &mut opts.on_external_sync));
        assert_eq!(state.revision, rev0);

        // Callback removes externally deleted widget -> returns true & bumps revision
        opts.on_external_sync = Some(Box::new(|st| st.enabled_desktop_widgets.remove("weather")));
        assert!(apply_external_sync(&mut state, &mut opts.on_external_sync));
        assert!(!state.enabled_desktop_widgets.contains("weather"));
        let rev1 = state.revision;
        assert!(rev1 > rev0);

        // Second sync with nothing left to remove -> returns false & leaves revision untouched
        assert!(!apply_external_sync(&mut state, &mut opts.on_external_sync));
        assert_eq!(state.revision, rev1);
    }

    #[test]
    fn post_wallpaper_command_sync_updates_status_and_original_backup_path() {
        // 1. Flag classification for Apply, Restore, auto-sync SelectTheme, and unrelated cmds
        assert_eq!(
            wallpaper_reload_flags(
                &[StudioCommand::ApplyThemeWallpaper("bosphorus-dusk".into())],
                false
            ),
            (true, true)
        );
        assert_eq!(
            wallpaper_reload_flags(&[StudioCommand::RestoreOriginalWallpaper], false),
            (true, false)
        );
        assert_eq!(
            wallpaper_reload_flags(&[StudioCommand::SelectTheme("alpine-fjord".into())], true),
            (true, false)
        );
        assert_eq!(
            wallpaper_reload_flags(&[StudioCommand::SelectTheme("alpine-fjord".into())], false),
            (false, false)
        );
        assert_eq!(
            wallpaper_reload_flags(&[StudioCommand::SetBlurSigma(12.0)], true),
            (false, false)
        );

        // 2. ApplyThemeWallpaper transitions status pill & hydrates saved_original_wallpaper_path
        let mut state = StudioState {
            wallpaper_status_msg: Some("Duvar kağıdı uygulanıyor…".into()),
            ..StudioState::default()
        };
        let rev0 = state.revision;
        let reloaded_applied = ShellRuntimePreferences {
            saved_original_wallpaper_path: Some(r"C:\Users\Demo\wall.jpg".into()),
            auto_sync_theme_wallpaper: false,
            ..Default::default()
        };
        assert!(sync_wallpaper_prefs_after_command(
            &mut state,
            &reloaded_applied,
            true
        ));
        assert_eq!(
            state.prefs.saved_original_wallpaper_path.as_deref(),
            Some(r"C:\Users\Demo\wall.jpg")
        );
        assert_eq!(
            state.wallpaper_status_msg.as_deref(),
            Some("Duvar kağıdı uygulandı")
        );
        assert!(state.revision > rev0);

        // Idempotent second call leaves revision untouched
        let rev1 = state.revision;
        assert!(!sync_wallpaper_prefs_after_command(
            &mut state,
            &reloaded_applied,
            true
        ));
        assert_eq!(state.revision, rev1);

        // 3. RestoreOriginalWallpaper clears saved_original_wallpaper_path & updates auto_sync
        let reloaded_restored = ShellRuntimePreferences {
            saved_original_wallpaper_path: None,
            auto_sync_theme_wallpaper: true,
            ..Default::default()
        };
        assert!(sync_wallpaper_prefs_after_command(
            &mut state,
            &reloaded_restored,
            false
        ));
        assert!(state.prefs.saved_original_wallpaper_path.is_none());
        assert!(state.prefs.auto_sync_theme_wallpaper);
        assert!(state.revision > rev1);
    }
}
