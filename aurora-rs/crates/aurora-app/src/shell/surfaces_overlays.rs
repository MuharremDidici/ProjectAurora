//! Monitor-anchored pooled Flyout, OmniSearch, and Hardware OSD overlay lifecycle
//! (`ShellSurfaces` extension module keeping every shell module strictly `<= 500` LOC).

use std::time::Instant;

use aurora_core::PhysicalRect;
use aurora_design::{DockStyleSpec, MaterialKind};
use aurora_ui::{
    AnchorRectPx, DockEdge, FlyoutKind, OverlayWindowConfig, OverlayZOrder, ShellOverlayWindow,
};
use aurora_win32::LiveMonitorHandle;

use crate::state::AppState;

use super::surfaces::{ShellSurfaces, FLYOUT_WIN_ID, OMNI_WIN_ID, OSD_WIN_ID};
use super::theme_sync::resolve_effective_material;
use super::topology::{compute_omni_bounds, compute_osd_bounds, monitor_at_point};

impl ShellSurfaces {
    /// Synchronizes WinRT `OpticalGlassHost` material/blur/opacity across Crown, Docks, Flyout, Omni.
    pub fn sync_all_optical_glass(&mut self, state: &AppState, now: Instant) {
        let transp = self.windows_palette.transparency_enabled;
        let crown_mat = resolve_effective_material(
            MaterialKind::LiquidGlass,
            &self.theme,
            &state.shell.prefs,
            transp,
        );
        let crown_r = if self.crown.expanded_bounds_active {
            22.0
        } else if state.shell.prefs.effective_island_style() == "stealth-horizon" {
            2.5
        } else {
            20.0
        };
        self.crown.window.sync_optical_glass(
            &crown_mat,
            self.theme.color_mode,
            crown_r,
            &mut self.glass_policy,
            now,
        );

        let style = DockStyleSpec::by_id(state.shell.prefs.effective_shell_architecture());
        let (dock_h, _) = aurora_core::dock_resolved_dimensions_dip(
            style.id,
            state.shell.prefs.effective_dock_density(),
            state.shell.prefs.dock_scale_percent,
            0,
        );
        let dock_r = style.radii_for_height(dock_h).outer;
        let dock_mat = resolve_effective_material(
            style.default_material,
            &self.theme,
            &state.shell.prefs,
            transp,
        );
        for d in &mut self.docks {
            d.window.sync_optical_glass(
                &dock_mat,
                self.theme.color_mode,
                dock_r,
                &mut self.glass_policy,
                now,
            );
        }

        let flyout_mat = resolve_effective_material(
            MaterialKind::FrostedMica,
            &self.theme,
            &state.shell.prefs,
            transp,
        );
        if let Some(ref mut fw) = self.flyout_win {
            if fw.visible {
                fw.sync_optical_glass(
                    &flyout_mat,
                    self.theme.color_mode,
                    14.0,
                    &mut self.glass_policy,
                    now,
                );
            }
        }
        if let Some(ref mut ow) = self.omni_win {
            if ow.visible {
                ow.sync_optical_glass(
                    &flyout_mat,
                    self.theme.color_mode,
                    16.0,
                    &mut self.glass_policy,
                    now,
                );
            }
        }
    }

    /// Commits any debounced `150 ms` WinRT `OpticalGlassHost` structural backdrop rebuilds
    /// queued during rapid live `--studio` blur/material changes so final values never stall.
    pub fn flush_pending_optical_glass(&mut self, now: Instant) -> bool {
        let mut flushed = false;
        if let Some(ref mut g) = self.crown.window.glass {
            if g.flush_debounced_rebuild(&mut self.glass_policy, now)
                .ok()
                .flatten()
                .is_some()
            {
                flushed = true;
            }
        }
        for d in &mut self.docks {
            if let Some(ref mut g) = d.window.glass {
                if g.flush_debounced_rebuild(&mut self.glass_policy, now)
                    .ok()
                    .flatten()
                    .is_some()
                {
                    flushed = true;
                }
            }
        }
        if let Some(ref mut fw) = self.flyout_win {
            if let Some(ref mut g) = fw.glass {
                if g.flush_debounced_rebuild(&mut self.glass_policy, now)
                    .ok()
                    .flatten()
                    .is_some()
                {
                    flushed = true;
                }
            }
        }
        if let Some(ref mut ow) = self.omni_win {
            if let Some(ref mut g) = ow.glass {
                if g.flush_debounced_rebuild(&mut self.glass_policy, now)
                    .ok()
                    .flatten()
                    .is_some()
                {
                    flushed = true;
                }
            }
        }
        flushed
    }

    pub fn mark_all_dirty(&mut self) {
        self.crown.window.scheduler.mark_dirty();
        self.crown.window.surface.invalidate_full();
        for d in &mut self.docks {
            d.window.scheduler.mark_dirty();
            d.window.surface.invalidate_full();
        }
        if let Some(ref mut dw) = self.widgets_win {
            dw.window.scheduler.mark_dirty();
            dw.window.surface.invalidate_full();
        }
        if let Some(ref mut fw) = self.flyout_win {
            if fw.visible {
                fw.scheduler.mark_dirty();
                fw.surface.invalidate_full();
            }
        }
        if let Some(ref mut ow) = self.omni_win {
            if ow.visible {
                ow.scheduler.mark_dirty();
                ow.surface.invalidate_full();
            }
        }
    }

    /// Computes a physical screen anchor from the primary Dock's live screen rect when a flyout
    /// is invoked via keyboard/UIA without a pointer click anchor (NEVER `(0, 0)`!).
    pub fn default_dock_anchor_px(&self, monitors: &[LiveMonitorHandle]) -> AnchorRectPx {
        if let Some(d) = self.docks.first() {
            if let Some(ref lay) = d.last_layout {
                if !lay.status_rect.is_empty() {
                    return d.window.local_rect_to_anchor_px(lay.status_rect);
                }
                return d.window.local_rect_to_anchor_px(lay.shell_rect);
            }
            return AnchorRectPx::from_physical_rect(d.window.screen_rect_px());
        }
        let wa = monitors
            .first()
            .map(|m| m.descriptor.work_area)
            .unwrap_or(PhysicalRect::new(0, 0, 1920, 1080));
        AnchorRectPx::from_point_px(wa.x + wa.width / 2, wa.bottom() - 48)
    }

    /// Opens a monitor-anchored flyout via `aurora_ui::compute_flyout_window_rect` and resizes
    /// `flyout_win` + `CompositionSurface` + `OpticalGlassHost` cleanly to exact popup dimensions.
    pub fn open_flyout_anchored(
        &mut self,
        kind: FlyoutKind,
        anchor_px: AnchorRectPx,
        edge: DockEdge,
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
    ) {
        let Some(mon) = monitor_at_point(monitors, anchor_px.center_x(), anchor_px.center_y())
            .or_else(|| monitors.first())
        else {
            return;
        };
        if matches!(kind, FlyoutKind::TrayContextMenu { .. }) {
            self.last_tray_context_anchor = Some(anchor_px);
        } else {
            self.last_flyout_anchor = Some((anchor_px, edge));
            self.last_tray_context_anchor = None;
        }
        let scale = mon.descriptor.scale_factor().max(1.0) as f32;
        let work_px = if mon.descriptor.work_area.width > 0 && mon.descriptor.work_area.height > 0 {
            mon.descriptor.work_area
        } else {
            mon.descriptor.bounds
        };
        let vm = state.project_shell_view_model(&mon.descriptor.device_id);
        let bounds_px = self
            .flyout
            .open_anchored(kind, anchor_px, work_px, edge, scale, &vm);
        self.apply_flyout_window_bounds(bounds_px, scale, state);
    }

    /// Returns from `TrayContextMenu` back to its parent `SystemTray` popover anchored cleanly.
    pub fn return_flyout_to_parent(
        &mut self,
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
    ) {
        let Some((anchor_px, edge)) = self.last_flyout_anchor else {
            self.close_flyout(state);
            return;
        };
        let Some(mon) = monitor_at_point(monitors, anchor_px.center_x(), anchor_px.center_y())
            .or_else(|| monitors.first())
        else {
            self.close_flyout(state);
            return;
        };
        let scale = mon.descriptor.scale_factor().max(1.0) as f32;
        let work_px = mon.descriptor.work_area;
        let vm = state.project_shell_view_model(&mon.descriptor.device_id);
        if let Some(bounds_px) = self
            .flyout
            .return_to_parent(anchor_px, work_px, edge, scale, &vm)
        {
            self.apply_flyout_window_bounds(bounds_px, scale, state);
        } else {
            self.close_flyout(state);
        }
    }

    /// Re-sizes and re-clamps an open `TrayContextMenu` once live background probing populates
    /// its full item list, preserving the EXACT clicked cursor anchor and `parent_kind` so the
    /// popup never jumps to the Dock edge and the back button still returns cleanly.
    pub fn resize_active_tray_context_menu(
        &mut self,
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
    ) {
        let FlyoutKind::TrayContextMenu { ref app_key } = self.flyout.kind else {
            return;
        };
        let app_key = app_key.clone();
        let fallback_open = self.flyout.last_open_anchor_px;
        let anchor_px = self.last_tray_context_anchor.unwrap_or_else(|| {
            if fallback_open.left != 0 || fallback_open.top != 0 || fallback_open.width() > 0 {
                fallback_open
            } else {
                self.default_dock_anchor_px(monitors)
            }
        });
        let prev_parent = self.flyout.parent_kind.clone();
        self.open_flyout_anchored(
            FlyoutKind::TrayContextMenu { app_key },
            anchor_px,
            DockEdge::Right,
            monitors,
            state,
        );
        self.flyout.parent_kind = prev_parent;
    }

    /// Re-sizes and re-clamps an open `AppContextMenu` once async Jump List loading finishes
    /// or `Simge Görünümü` toggles, preserving scroll offset and accordion state.
    pub fn resize_active_app_context_menu(
        &mut self,
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
    ) {
        if !matches!(self.flyout.kind, FlyoutKind::AppContextMenu { .. }) {
            return;
        }
        let (anchor_px, edge) = self.last_flyout_anchor.unwrap_or_else(|| {
            let fallback_open = self.flyout.last_open_anchor_px;
            let anc =
                if fallback_open.left != 0 || fallback_open.top != 0 || fallback_open.width() > 0 {
                    fallback_open
                } else {
                    self.default_dock_anchor_px(monitors)
                };
            (
                anc,
                DockEdge::from_pref(state.shell.prefs.effective_dock_edge()),
            )
        });
        let Some(mon) = monitor_at_point(monitors, anchor_px.center_x(), anchor_px.center_y())
            .or_else(|| monitors.first())
        else {
            return;
        };
        let scale = mon.descriptor.scale_factor().max(1.0) as f32;
        let work_px = if mon.descriptor.work_area.width > 0 && mon.descriptor.work_area.height > 0 {
            mon.descriptor.work_area
        } else {
            mon.descriptor.bounds
        };
        let vm = state.project_shell_view_model(&mon.descriptor.device_id);
        let bounds_px = self
            .flyout
            .resize_open_anchored(anchor_px, work_px, edge, scale, &vm);
        self.apply_flyout_window_bounds(bounds_px, scale, state);
    }

    /// Synchronizes transient Win32 keyboard activation on `flyout_win` ONLY while an inline
    /// text input inside the open Flyout holds focus (`CalendarAgenda`, `ClipboardVault`,
    /// `Notifications`), dropping `allow_activate(false)` immediately on Esc/commit/blur.
    pub fn sync_flyout_text_activation(&mut self, had_text_focus: bool) {
        let has_text_focus = self.flyout.is_open() && self.flyout.has_text_focus();
        if let Some(ref win) = self.flyout_win {
            if !had_text_focus && has_text_focus {
                win.set_allow_activate(true);
                aurora_win32::force_foreground_window(win.hwnd);
            } else if had_text_focus && !has_text_focus {
                win.set_allow_activate(false);
            }
        }
    }

    fn apply_flyout_window_bounds(
        &mut self,
        bounds_px: PhysicalRect,
        scale: f32,
        state: &mut AppState,
    ) {
        if let Some(ref mut win) = self.flyout_win {
            let _ = win.apply_bounds_and_dpi(&self.gpu, bounds_px, scale);
        } else {
            let cfg = OverlayWindowConfig {
                win_id: FLYOUT_WIN_ID,
                title: "Project Aurora Flyout".into(),
                bounds_px,
                dpi_scale: scale,
                z_order: OverlayZOrder::Topmost,
                attach_winrt_glass: true,
            };
            self.flyout_win = ShellOverlayWindow::create(
                &cfg,
                &self.gpu,
                &mut self.glass_policy,
                self.event_tx.clone(),
                self.a11y_tx.clone(),
            )
            .ok();
        }
        let flyout_mat = resolve_effective_material(
            MaterialKind::FrostedMica,
            &self.theme,
            &state.shell.prefs,
            self.windows_palette.transparency_enabled,
        );
        if let Some(ref mut win) = self.flyout_win {
            win.set_allow_activate(false);
            win.show();
            win.sync_optical_glass(
                &flyout_mat,
                self.theme.color_mode,
                14.0,
                &mut self.glass_policy,
                Instant::now(),
            );
        }
        state.flyout_open = self.flyout.is_open();
        if state.flyout_open {
            aurora_win32::set_watch_external_clicks(true);
        }
        state.bump_flyout();
    }

    pub fn close_flyout(&mut self, state: &mut AppState) {
        self.flyout.close();
        self.clear_jump_list_icons();
        if let Some(ref mut win) = self.flyout_win {
            win.set_allow_activate(false);
            win.hide();
        }
        state.flyout_open = false;
        state.bump_flyout();
        self.sync_external_click_watch(state);
    }

    /// Immediately hides OmniSearch, clears activation/state, and turns off external click watch
    /// if no other interactive overlay remains open (Bug #1).
    pub fn close_omni(&mut self, state: &mut AppState) {
        self.omni.close();
        if let Some(ref mut win) = self.omni_win {
            win.set_allow_activate(false);
            win.hide();
        }
        state.omni_open = false;
        state.bump_flyout();
        self.sync_external_click_watch(state);
    }

    /// Keeps Win32 `WH_MOUSE_LL` outside-click watching active ONLY while an interactive overlay
    /// (expanded Crown, open Flyout, open OmniSearch, or focused Desktop Widget text field) is open.
    pub fn sync_external_click_watch(&self, state: &AppState) {
        let want = self.crown.state.user_expanded
            || self.crown.state.drop_chooser_open
            || self.flyout.is_open()
            || self.omni.open
            || state.widgets.canvas.has_text_focus();
        aurora_win32::set_watch_external_clicks(want);
    }

    pub fn open_or_toggle_omni(
        &mut self,
        primary_mon: &LiveMonitorHandle,
        state: &mut AppState,
        force_close: bool,
    ) {
        if force_close || self.omni.open {
            self.close_omni(state);
            return;
        }
        self.omni.open_fresh();
        let bounds_px = compute_omni_bounds(primary_mon);
        let scale = primary_mon.descriptor.scale_factor().max(1.0) as f32;
        if let Some(ref mut win) = self.omni_win {
            win.set_allow_activate(true);
            let _ = win.apply_bounds_and_dpi(&self.gpu, bounds_px, scale);
            win.show();
            aurora_win32::force_foreground_window(win.hwnd);
        } else {
            let cfg = OverlayWindowConfig {
                win_id: OMNI_WIN_ID,
                title: "Project Aurora OmniSearch".into(),
                bounds_px,
                dpi_scale: scale,
                z_order: OverlayZOrder::Topmost,
                attach_winrt_glass: true,
            };
            if let Ok(mut win) = ShellOverlayWindow::create(
                &cfg,
                &self.gpu,
                &mut self.glass_policy,
                self.event_tx.clone(),
                self.a11y_tx.clone(),
            ) {
                win.set_allow_activate(true);
                win.show();
                aurora_win32::force_foreground_window(win.hwnd);
                self.omni_win = Some(win);
            }
        }
        let omni_mat = resolve_effective_material(
            MaterialKind::FrostedMica,
            &self.theme,
            &state.shell.prefs,
            self.windows_palette.transparency_enabled,
        );
        if let Some(ref mut win) = self.omni_win {
            win.sync_optical_glass(
                &omni_mat,
                self.theme.color_mode,
                16.0,
                &mut self.glass_policy,
                Instant::now(),
            );
        }
        state.omni_open = true;
        aurora_win32::set_watch_external_clicks(true);
        state.bump_flyout();
    }

    pub fn trigger_osd(
        &mut self,
        event: &aurora_core::HardwareOsdEvent,
        primary_mon: &LiveMonitorHandle,
    ) {
        self.osd.trigger(event);
        let bounds_px = compute_osd_bounds(primary_mon);
        let scale = primary_mon.descriptor.scale_factor().max(1.0) as f32;
        if let Some(ref mut win) = self.osd_win {
            win.set_allow_activate(false);
            win.set_click_through(true);
            let _ = win.apply_bounds_and_dpi(&self.gpu, bounds_px, scale);
            win.show();
        } else {
            let cfg = OverlayWindowConfig {
                win_id: OSD_WIN_ID,
                title: "Project Aurora OSD".into(),
                bounds_px,
                dpi_scale: scale,
                z_order: OverlayZOrder::Topmost,
                attach_winrt_glass: false,
            };
            if let Ok(win) = ShellOverlayWindow::create(
                &cfg,
                &self.gpu,
                &mut self.glass_policy,
                self.event_tx.clone(),
                self.a11y_tx.clone(),
            ) {
                win.set_allow_activate(false);
                win.set_click_through(true);
                self.osd_win = Some(win);
            }
        }
    }
}
