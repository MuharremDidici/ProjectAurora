//! Live DWM Window Hover Preview Hub coordinator (Bug #3):
//! - Polls Dock icon `220 ms` hover dwell (`DockState::poll_hover_hub`) to open `WindowHub`.
//! - Mounts real hardware `DwmLivePreviewWindow` (`DwmRegisterThumbnail`) directly over the
//!   hovered or active preview slot via `FlyoutSurface::dwm_thumbnail_slots(...)`.
//! - Cleanly hides `dwm_preview` and closes `WindowHub` after a `320 ms` grace period once the
//!   cursor leaves both the hovered Dock icon and the preview hub.

use aurora_ui::{FlyoutKind, UiAction};
use aurora_win32::DwmLivePreviewWindow;

use crate::state::AppState;

use super::surfaces::ShellSurfaces;

const WINDOW_HUB_LEAVE_GRACE_MS: u64 = 320;

/// Coordinates Dock hover-dwell WindowHub opening, `320 ms` leave grace, and live DWM thumbnails.
#[derive(Debug, Default)]
pub struct HoverHubController {
    close_grace_until_ms: Option<u64>,
    last_mounted: Option<(isize, aurora_core::PhysicalRect)>,
}

impl HoverHubController {
    /// Polls all Docks for `220 ms` app-icon hover dwell and manages `320 ms` leave-grace close.
    pub fn tick(
        &mut self,
        surfaces: &mut ShellSurfaces,
        state: &mut AppState,
        dwm_preview: &mut Option<DwmLivePreviewWindow>,
        now_ms: u64,
        actions: &mut Vec<UiAction>,
    ) {
        // 1. Poll every Dock for matured 220 ms hover-dwell openings
        for d in &mut surfaces.docks {
            if !d.window.visible {
                d.state.clear_hover_hub();
                continue;
            }
            let sr = d.window.screen_rect_px();
            if let Some(act) = d
                .state
                .poll_hover_hub(now_ms, (sr.x, sr.y), d.window.dpi_scale)
            {
                let already_same = matches!(
                    (&surfaces.flyout.kind, &act),
                    (
                        FlyoutKind::WindowHub { group_key: open_key, .. },
                        UiAction::OpenWindowHub { group_key: next_key, .. }
                    ) if open_key.eq_ignore_ascii_case(next_key)
                );
                if !already_same {
                    self.close_grace_until_ms = None;
                    actions.push(act);
                }
            }
        }

        // 2. Keep WindowHub alive while cursor is over the hub or a hovered Dock running app,
        //    and close + hide DWM preview cleanly after `320 ms` once cursor leaves both.
        if !matches!(surfaces.flyout.kind, FlyoutKind::WindowHub { .. }) {
            self.close_grace_until_ms = None;
            if self.last_mounted.is_some() {
                self.hide_preview(dwm_preview);
            }
            return;
        }

        let over_hub = surfaces
            .flyout_win
            .as_ref()
            .is_some_and(|w| w.visible && w.is_cursor_physically_inside());
        let over_dock_app = surfaces.docks.iter().any(|d| {
            d.window.visible
                && d.state.hovered_app_group.is_some()
                && d.window.is_cursor_physically_inside()
        });

        if over_hub
            || over_dock_app
            || surfaces.flyout.pressed_node.is_some()
            || surfaces
                .docks
                .iter()
                .any(|d| d.state.pressed_node.is_some())
            || actions.iter().any(|a| {
                matches!(
                    a,
                    UiAction::FocusWindow { .. }
                        | UiAction::ActivateAppGroup { .. }
                        | UiAction::LaunchNewInstance { .. }
                )
            })
        {
            self.close_grace_until_ms = None;
            return;
        }

        let due = *self
            .close_grace_until_ms
            .get_or_insert(now_ms.saturating_add(WINDOW_HUB_LEAVE_GRACE_MS));
        if now_ms >= due {
            self.close_grace_until_ms = None;
            self.hide_preview(dwm_preview);
            surfaces.close_flyout(state);
        }
    }

    /// Synchronizes the hardware `DwmLivePreviewWindow` (`DwmRegisterThumbnail`) with the
    /// hovered (or active/first) window slot of the currently open `WindowHub`.
    pub fn sync_live_thumbnail(
        &mut self,
        surfaces: &ShellSurfaces,
        state: &AppState,
        dwm_preview: &mut Option<DwmLivePreviewWindow>,
    ) {
        let FlyoutKind::WindowHub { ref group_key, .. } = surfaces.flyout.kind else {
            if self.last_mounted.is_some() {
                self.hide_preview(dwm_preview);
            }
            return;
        };
        if !state.shell.prefs.dwm_live_preview_enabled {
            self.hide_preview(dwm_preview);
            return;
        }
        let Some(fw) = surfaces.flyout_win.as_ref().filter(|w| w.visible) else {
            self.hide_preview(dwm_preview);
            return;
        };
        let sr = fw.screen_rect_px();
        let slots = surfaces
            .flyout
            .dwm_thumbnail_slots((sr.x, sr.y), fw.dpi_scale);
        if slots.is_empty() {
            self.hide_preview(dwm_preview);
            return;
        }

        // Priority: hovered card -> active window in group -> first slot
        let preferred_hwnd = surfaces.flyout.hovered_window_hub_hwnd().or_else(|| {
            state
                .shell
                .dock_groups
                .iter()
                .find(|g| g.group_key.eq_ignore_ascii_case(group_key))
                .and_then(|g| g.windows.iter().find(|w| w.is_active).map(|w| w.hwnd))
        });

        let target = preferred_hwnd
            .and_then(|h| slots.iter().find(|&&(sh, _)| sh == h).copied())
            .unwrap_or(slots[0]);

        if self.last_mounted != Some(target) {
            if let Some(prev) = dwm_preview.as_mut() {
                prev.show(target.0, target.1);
                self.last_mounted = Some(target);
            }
        }
    }

    pub fn hide_preview(&mut self, dwm_preview: &mut Option<DwmLivePreviewWindow>) {
        if let Some(prev) = dwm_preview.as_mut() {
            prev.hide();
        }
        self.last_mounted = None;
    }

    /// Shortest wake timeout (in ms) across Dock hover-dwell timers and leave-grace expiry.
    pub fn next_wait_ms(&self, surfaces: &ShellSurfaces, now_ms: u64) -> Option<u32> {
        let mut best: Option<u32> = None;
        for d in &surfaces.docks {
            if let Some(ms) = d.state.next_hover_hub_wait_ms(now_ms) {
                best = Some(best.map_or(ms, |cur| cur.min(ms)));
            }
        }
        if let Some(due) = self.close_grace_until_ms {
            let rem = due.saturating_sub(now_ms).min(500) as u32;
            best = Some(best.map_or(rem, |cur| cur.min(rem)));
        }
        best
    }
}
