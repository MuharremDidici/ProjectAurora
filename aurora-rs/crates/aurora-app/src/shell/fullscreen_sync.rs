//! Immediate fullscreen suppression & SmartDodge visibility synchronization across
//! Multi-Monitor Docks, Dynamic Island / Crown, and pooled Flyout / OmniSearch surfaces.

use std::collections::HashSet;

use aurora_core::{MonitorDescriptor, PhysicalRect};

use crate::state::AppState;

use super::surfaces::ShellSurfaces;

/// Summary of visibility & overlay changes applied by [`ShellSurfaces::sync_fullscreen_visibility`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FullscreenSyncOutcome {
    pub any_dock_hidden: bool,
    pub any_dock_shown: bool,
    pub crown_hidden: bool,
    pub crown_shown: bool,
    pub collapsed_crown: bool,
    pub closed_flyout: bool,
    pub closed_omni: bool,
}

/// Case-insensitive monitor device-ID membership check.
#[inline]
pub fn contains_monitor_id(set: &HashSet<String>, monitor_id: &str) -> bool {
    !monitor_id.is_empty()
        && (set.contains(monitor_id) || set.iter().any(|id| id.eq_ignore_ascii_case(monitor_id)))
}

/// Pure visibility predicate for a Dock on `monitor_id`.
///
/// Fullscreen applications ALWAYS hide the Dock unconditionally. In `SmartDodge` mode, an
/// overlapping non-fullscreen window also dodges the Dock while no pointer/overlay interacts.
pub fn should_hide_dock_on_monitor(
    monitor_id: &str,
    fullscreen_monitors: &HashSet<String>,
    overlapped_monitors: &HashSet<String>,
    dock_mode: &str,
    pointer_over_dock: bool,
    overlay_open: bool,
) -> bool {
    if contains_monitor_id(fullscreen_monitors, monitor_id) {
        return true;
    }
    dock_mode == "SmartDodge"
        && !pointer_over_dock
        && !overlay_open
        && contains_monitor_id(overlapped_monitors, monitor_id)
}

/// Pure visibility predicate for the Dynamic Island / Crown on `monitor_id`.
#[inline]
pub fn should_hide_crown_on_monitor(
    monitor_id: &str,
    fullscreen_monitors: &HashSet<String>,
    crown_visibility_mode: &str,
) -> bool {
    crown_visibility_mode == "Hidden" || contains_monitor_id(fullscreen_monitors, monitor_id)
}

/// Returns `true` when the physical center of `rect` falls inside any monitor in `fullscreen_monitors`.
pub fn rect_center_on_fullscreen_monitor(
    rect: PhysicalRect,
    monitors: &[MonitorDescriptor],
    fullscreen_monitors: &HashSet<String>,
) -> bool {
    if fullscreen_monitors.is_empty() {
        return false;
    }
    let cx = rect.x.saturating_add(rect.width / 2);
    let cy = rect.y.saturating_add(rect.height / 2);
    if let Some(mon) = monitors.iter().find(|m| m.bounds.contains(cx, cy)) {
        return contains_monitor_id(fullscreen_monitors, &mon.device_id);
    }
    monitors.is_empty()
}

/// Synchronizes `AppState` flags and surface revisions after [`ShellSurfaces::sync_fullscreen_visibility`].
pub fn apply_fullscreen_sync_outcome(state: &mut AppState, out: FullscreenSyncOutcome) {
    if out.collapsed_crown {
        state.crown_expanded = false;
        state.bump_crown();
    }
    if out.crown_shown {
        state.bump_crown();
    }
    if out.any_dock_shown {
        state.bump_dock();
    }
    if out.closed_flyout {
        state.flyout_open = false;
        state.bump_flyout();
    }
    if out.closed_omni {
        state.omni_open = false;
        state.bump_flyout();
    }
}

impl ShellSurfaces {
    /// Immediately hides/restores Multi-Monitor Docks, Dynamic Island / Crown, and open
    /// Flyout / OmniSearch overlays on fullscreen monitors (skipped only in `bench_mode`).
    pub fn sync_fullscreen_visibility(
        &mut self,
        state: &AppState,
        bench_mode: bool,
    ) -> FullscreenSyncOutcome {
        let mut out = FullscreenSyncOutcome::default();
        if bench_mode {
            return out;
        }

        let fs_mons = &state.shell.fullscreen_monitors;
        let ov_mons = &state.shell.overlapped_monitors;
        let dock_mode = state.shell.prefs.effective_dock_mode();
        let overlay_open = self.flyout.is_open() || self.omni.open;

        for d in &mut self.docks {
            let is_fs = contains_monitor_id(fs_mons, &d.monitor_id);
            let pointer_over = !is_fs
                && dock_mode == "SmartDodge"
                && d.window.visible
                && d.window.is_cursor_physically_inside();
            let hide_dock = should_hide_dock_on_monitor(
                &d.monitor_id,
                fs_mons,
                ov_mons,
                dock_mode,
                pointer_over,
                overlay_open,
            );
            if hide_dock {
                if d.window.visible {
                    d.window.hide();
                    d.window.scheduler.set_active_springs(0);
                    d.state.set_pointer(None);
                    out.any_dock_hidden = true;
                }
            } else if !d.window.visible {
                d.window.show();
                out.any_dock_shown = true;
            }
        }

        if !fs_mons.is_empty() {
            if self.flyout.is_open() {
                let on_fs = self.flyout_win.as_ref().is_some_and(|fw| {
                    rect_center_on_fullscreen_monitor(
                        fw.screen_rect_px(),
                        &state.shell.monitors,
                        fs_mons,
                    )
                });
                if on_fs {
                    self.flyout.close();
                    if let Some(ref mut fw) = self.flyout_win {
                        fw.hide();
                    }
                    out.closed_flyout = true;
                }
            }
            if self.omni.open {
                let on_fs = contains_monitor_id(fs_mons, &self.crown.monitor_id)
                    || self.omni_win.as_ref().is_some_and(|ow| {
                        rect_center_on_fullscreen_monitor(
                            ow.screen_rect_px(),
                            &state.shell.monitors,
                            fs_mons,
                        )
                    });
                if on_fs {
                    self.omni.close();
                    if let Some(ref mut ow) = self.omni_win {
                        ow.set_allow_activate(false);
                        ow.hide();
                    }
                    out.closed_omni = true;
                }
            }
        }

        let hide_crown = should_hide_crown_on_monitor(
            &self.crown.monitor_id,
            fs_mons,
            state.shell.prefs.effective_crown_visibility_mode(),
        );
        if hide_crown {
            if self.crown.state.on_outside_click() {
                out.collapsed_crown = true;
            }
            if self.crown.window.visible {
                self.crown.window.hide();
                self.crown.window.scheduler.set_active_springs(0);
                out.crown_hidden = true;
            }
            self.sync_external_click_watch(state);
        } else if !self.crown.window.visible {
            self.crown.window.show();
            out.crown_shown = true;
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::ShellRuntimePreferences;

    fn mon(id: &str, x: i32, y: i32, w: i32, h: i32) -> MonitorDescriptor {
        MonitorDescriptor {
            device_id: id.into(),
            friendly_name: id.into(),
            is_primary: x == 0 && y == 0,
            effective_dpi: 96,
            bounds: PhysicalRect::new(x, y, w, h),
            work_area: PhysicalRect::new(x, y, w, h - 48),
        }
    }

    #[test]
    fn dock_and_crown_hide_on_fullscreen_monitor_and_restore_when_empty() {
        let mut fs = HashSet::new();
        let empty = HashSet::new();

        // Non-fullscreen desktop -> both Dock and Dynamic Island stay visible
        assert!(!should_hide_dock_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            &empty,
            "AlwaysVisible",
            false,
            false
        ));
        assert!(!should_hide_crown_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            "Dynamic"
        ));

        // Enter fullscreen on DISPLAY1 -> DISPLAY1 Dock & Crown MUST hide; DISPLAY2 stays visible
        fs.insert(r"\\.\DISPLAY1".into());
        assert!(should_hide_dock_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            &empty,
            "AlwaysVisible",
            true,
            true
        ));
        assert!(should_hide_crown_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            "Dynamic"
        ));
        assert!(!should_hide_dock_on_monitor(
            r"\\.\DISPLAY2",
            &fs,
            &empty,
            "AlwaysVisible",
            false,
            false
        ));

        // Exit fullscreen -> both Dock & Crown restore cleanly
        fs.clear();
        assert!(!should_hide_dock_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            &empty,
            "AlwaysVisible",
            false,
            false
        ));
        assert!(!should_hide_crown_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            "Dynamic"
        ));

        // Crown "Hidden" preference keeps Island hidden even with no fullscreen apps
        assert!(should_hide_crown_on_monitor(r"\\.\DISPLAY1", &fs, "Hidden"));
    }

    #[test]
    fn smart_dodge_and_flyout_fullscreen_monitor_containment_work_cleanly() {
        let mut ov = HashSet::new();
        ov.insert(r"\\.\DISPLAY1".into());
        let mut fs = HashSet::new();

        assert!(should_hide_dock_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            &ov,
            "SmartDodge",
            false,
            false
        ));
        assert!(!should_hide_dock_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            &ov,
            "SmartDodge",
            true,
            false
        ));
        assert!(!should_hide_dock_on_monitor(
            r"\\.\DISPLAY1",
            &fs,
            &ov,
            "SmartDodge",
            false,
            true
        ));

        let mons = [
            mon(r"\\.\DISPLAY1", 0, 0, 2560, 1440),
            mon(r"\\.\DISPLAY2", 2560, 0, 1920, 1080),
        ];
        fs.insert(r"\\.\DISPLAY1".into());
        assert!(rect_center_on_fullscreen_monitor(
            PhysicalRect::new(1000, 900, 320, 420),
            &mons,
            &fs
        ));
        assert!(!rect_center_on_fullscreen_monitor(
            PhysicalRect::new(3000, 500, 320, 420),
            &mons,
            &fs
        ));
    }

    #[test]
    fn apply_fullscreen_sync_outcome_resets_overlay_flags_and_bumps_revisions() {
        let mut st = AppState::in_memory_default(ShellRuntimePreferences::default());
        st.crown_expanded = true;
        st.flyout_open = true;
        st.omni_open = true;
        let (d0, c0, f0) = (st.dock_revision, st.crown_revision, st.flyout_revision);

        apply_fullscreen_sync_outcome(
            &mut st,
            FullscreenSyncOutcome {
                any_dock_hidden: true,
                any_dock_shown: true,
                crown_hidden: true,
                crown_shown: true,
                collapsed_crown: true,
                closed_flyout: true,
                closed_omni: true,
            },
        );
        assert!(!st.crown_expanded);
        assert!(!st.flyout_open);
        assert!(!st.omni_open);
        assert!(st.dock_revision > d0);
        assert!(st.crown_revision > c0);
        assert!(st.flyout_revision > f0);
    }
}
