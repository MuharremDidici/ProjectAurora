//! Pure Native GPU spring stepping, VBlank wait calculation, and revision-gated rendering
//! across Dynamic Island, Multi-Monitor Docks (+ 66-widget strip), Desktop Canvas, Flyout,
//! OmniSearch, and Hardware OSD.

use std::time::Instant;

use aurora_design::{DockStyleSpec, InteractionState, MaterialKind};
use aurora_render::RectF;
use aurora_ui::crown::render_crown_with_atlas;
use aurora_ui::dock::render_dock_with_widgets_and_atlas;
use aurora_ui::{render_omnisearch, render_osd_hud, DockComputedLayout};
use aurora_widgets::render_dock_widget_in_slot_with_atlas;
use aurora_win32::LiveMonitorHandle;

use crate::state::AppState;

use super::bench_mode::paint_bench_66_widget_strip;
use super::surfaces::ShellSurfaces;
use super::theme_sync::resolve_effective_material;
use super::topology::compute_crown_bounds_tight;

/// Pure render-gate predicate ensuring visible surfaces present every active spring/VBlank frame
/// (`scheduler_needs_frame == true`), every bounds transition, and every data revision advance,
/// while skipping hidden surfaces and settled idle frames completely (`0%` idle CPU).
#[inline]
pub fn surface_needs_render(
    visible: bool,
    bounds_changed: bool,
    scheduler_needs_frame: bool,
    skip_revision: bool,
) -> bool {
    visible && (bounds_changed || scheduler_needs_frame || !skip_revision)
}

impl ShellSurfaces {
    /// Steps all analytical closed-form springs and updates each surface's `FrameScheduler`.
    pub fn step_springs(&mut self, dt_sec: f32, state: &AppState, now: Instant) -> bool {
        let mut any = false;
        if self.theme_transition_active {
            let elapsed_ms = now
                .saturating_duration_since(self.theme_transition_started)
                .as_secs_f32()
                * 1000.0;
            if self.theme_transition.is_active(elapsed_ms) {
                self.theme = self.theme_transition.evaluate(elapsed_ms);
                self.mark_all_dirty();
                any = true;
            } else {
                self.theme = self.theme_transition.to.clone();
                self.theme_transition_active = false;
                self.mark_all_dirty();
                any = true;
            }
        }

        if !self.crown.window.visible {
            self.crown.window.scheduler.set_active_springs(0);
        } else {
            let was_unsettled = self.crown.window.scheduler.is_animating()
                || !self.crown.state.size_spring.is_settled();
            let crown_needs_step = self.crown.window.scheduler.needs_frame()
                || !self
                    .crown
                    .window
                    .surface
                    .should_skip_revision(state.crown_revision);
            if crown_needs_step {
                let vm = state.project_shell_view_model(&self.crown.monitor_id);
                let crown_anim = self
                    .crown
                    .state
                    .step_springs(dt_sec, &vm, state.reduced_motion);
                self.crown
                    .window
                    .scheduler
                    .set_active_springs(u32::from(crown_anim));
                if crown_anim || was_unsettled {
                    self.crown.window.scheduler.mark_dirty();
                    self.crown.window.surface.invalidate_full();
                    if crown_anim {
                        any = true;
                    }
                }
            }
        }

        let mag = state.shell.prefs.dock_magnification_percent;
        for d in &mut self.docks {
            if !d.window.visible {
                d.window.scheduler.set_active_springs(0);
                continue;
            }
            let was_anim = d.window.scheduler.is_animating();
            let dock_needs_step = d.window.scheduler.needs_frame()
                || !d.window.surface.should_skip_revision(state.dock_revision);
            if dock_needs_step {
                if let Some(ref lay) = d.last_layout {
                    let d_anim = d.state.step_springs(dt_sec, state.reduced_motion, lay, mag);
                    let vels = d.state.spring_velocities();
                    d.window.scheduler.update_from_spring_velocities(&vels);
                    if d_anim || was_anim {
                        d.window.scheduler.mark_dirty();
                        d.window.surface.invalidate_full();
                        if d_anim {
                            any = true;
                        }
                    }
                }
            }
        }

        if self.osd.visible || self.osd_win.as_ref().is_some_and(|w| w.visible) {
            if self.osd.step(dt_sec, state.reduced_motion) {
                if let Some(ref mut w) = self.osd_win {
                    w.scheduler.set_active_springs(1);
                    w.scheduler.mark_dirty();
                }
                any = true;
            } else if let Some(ref mut w) = self.osd_win {
                w.scheduler.set_active_springs(0);
                if !self.osd.visible {
                    w.hide();
                }
            }
        }
        any
    }

    /// Renders all surfaces whose revision changed or scheduler requested a frame.
    /// Completely skips `ShellViewModel` / `WidgetDataSnapshot` projections when revisions match!
    pub fn render_all(
        &mut self,
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
        now: Instant,
        now_ms: u64,
        bench_66_widgets: bool,
    ) {
        let dev_gen = self.gpu.device_generation();
        let crown_rev = state.crown_revision;
        let dock_rev = state.dock_revision;
        let w_rev = state.widgets_revision;

        let crown_might_resize = (self.crown.state.user_expanded
            || self.crown.state.user_maximized
            || self.crown.state.drop_chooser_open
            || state.shell.prefs.crown_pinned
            || !self.crown.state.size_spring.is_settled())
            != self.crown.expanded_bounds_active
            || self.crown.state.user_maximized != self.crown.maximized_bounds_active;
        let need_crown = !monitors.is_empty()
            && surface_needs_render(
                self.crown.window.visible,
                crown_might_resize,
                self.crown.window.scheduler.needs_frame(),
                self.crown.window.surface.should_skip_revision(crown_rev),
            );
        let need_any_dock = self.docks.iter().any(|d| {
            surface_needs_render(
                d.window.visible,
                false,
                d.window.scheduler.needs_frame(),
                d.window.surface.should_skip_revision(dock_rev),
            )
        });
        let need_widgets = self.widgets_win.as_ref().is_some_and(|dw| {
            dw.window.visible
                && (state.widgets.canvas.edit_mode
                    || !state.widgets.canvas.should_pause_animations())
                && (dw.window.scheduler.needs_frame()
                    || !dw.window.surface.should_skip_revision(w_rev))
        });
        let need_flyout = self.flyout.is_open()
            && self
                .flyout_win
                .as_ref()
                .is_some_and(|fw| !fw.surface.should_skip_revision(state.flyout_revision));
        let need_omni = self.omni.open
            && self
                .omni_win
                .as_ref()
                .is_some_and(|ow| !ow.surface.should_skip_revision(state.flyout_revision));
        let need_osd = self.osd.visible && self.osd_win.is_some();

        if !need_crown && !need_any_dock && !need_widgets && !need_flyout && !need_omni && !need_osd
        {
            return;
        }

        let theme = self.theme.clone();
        let widget_data = if need_widgets || need_any_dock {
            Some(state.project_widget_data_snapshot())
        } else {
            None
        };
        if need_widgets {
            if let Some(ref wd) = widget_data {
                state.widgets.canvas.sync_interactive_data(wd);
            }
        }
        let enabled_dock_ids: Vec<String> = if need_any_dock && bench_66_widgets {
            state
                .widgets
                .enabled_dock_widget_ids()
                .into_iter()
                .map(str::to_string)
                .collect()
        } else {
            Vec::new()
        };

        // 1. Dynamic Island / Crown (keep expanded HWND alive until collapse spring finishes settling)
        if need_crown {
            if let Some(primary) = monitors.first() {
                let crown_vm = state.project_shell_view_model(&self.crown.monitor_id);
                let want_exp = self.crown.state.needs_expanded_hwnd(&crown_vm);
                let want_max = self.crown.state.user_maximized;
                let crown_bounds_changed = want_exp != self.crown.expanded_bounds_active
                    || want_max != self.crown.maximized_bounds_active;
                if crown_bounds_changed {
                    let bounds = compute_crown_bounds_tight(primary, want_exp, want_max);
                    let _ = self.crown.window.apply_bounds_and_dpi(
                        &self.gpu,
                        bounds,
                        primary.descriptor.scale_factor() as f32,
                    );
                    self.crown.state.on_bounds_changed(now_ms);
                    self.crown.expanded_bounds_active = want_exp;
                    self.crown.maximized_bounds_active = want_max;
                }
                if self.crown.window.scheduler.needs_frame() || crown_bounds_changed {
                    self.crown.window.surface.invalidate_full();
                }
                let dpi_scale = self.crown.window.dpi_scale;
                let crown_mat = resolve_effective_material(
                    MaterialKind::LiquidGlass,
                    &theme,
                    &state.shell.prefs,
                    self.windows_palette.transparency_enabled,
                );
                let crown_r = if want_exp {
                    22.0
                } else if state.shell.prefs.effective_island_style() == "stealth-horizon" {
                    2.5
                } else {
                    20.0
                };
                self.crown.window.sync_optical_glass(
                    &crown_mat,
                    theme.color_mode,
                    crown_r,
                    &mut self.glass_policy,
                    now,
                );
                let _ = self.crown.window.render_frame(
                    &mut self.gpu,
                    &mut self.glass_policy,
                    crown_rev,
                    |p, w, h| {
                        render_crown_with_atlas(
                            p,
                            RectF::new(0.0, 0.0, w, h),
                            dpi_scale,
                            crown_rev,
                            crown_rev,
                            &crown_vm,
                            &mut self.crown.state,
                            &theme,
                            &self.crown.focus,
                            &mut self.text_cache,
                            Some((&mut self.atlas, dev_gen)),
                        )
                    },
                );
            }
        }

        // 2. Per-Monitor Pure Native Docks (+ all 66 widget chips in `--bench-66-widgets`!)
        if need_any_dock {
            let dock_style = DockStyleSpec::by_id(state.shell.prefs.effective_shell_architecture());
            let (dock_h, _) = aurora_core::dock_resolved_dimensions_dip(
                dock_style.id,
                state.shell.prefs.effective_dock_density(),
                state.shell.prefs.dock_scale_percent,
                0,
            );
            let dock_r = dock_style.radii_for_height(dock_h).outer;
            let dock_mat = resolve_effective_material(
                dock_style.default_material,
                &theme,
                &state.shell.prefs,
                self.windows_palette.transparency_enabled,
            );
            for d in &mut self.docks {
                let d_sched = d.window.scheduler.needs_frame();
                if !surface_needs_render(
                    d.window.visible,
                    false,
                    d_sched,
                    d.window.surface.should_skip_revision(dock_rev),
                ) {
                    continue;
                }
                if d_sched {
                    d.window.surface.invalidate_full();
                }
                d.window.sync_optical_glass(
                    &dock_mat,
                    theme.color_mode,
                    dock_r,
                    &mut self.glass_policy,
                    now,
                );
                let vm = state.project_shell_view_model(&d.monitor_id);
                let dpi_scale = d.window.dpi_scale;
                let mut next_layout: Option<DockComputedLayout> = None;
                let _ = d.window.render_frame(
                    &mut self.gpu,
                    &mut self.glass_policy,
                    dock_rev,
                    |p, w, h| {
                        let vp = RectF::new(0.0, 0.0, w, h);
                        let (frame, lay) = render_dock_with_widgets_and_atlas(
                            p,
                            vp,
                            dpi_scale,
                            dock_rev,
                            dock_rev,
                            &vm,
                            &d.state,
                            &theme,
                            &d.focus,
                            &mut self.atlas,
                            dev_gen,
                            &mut self.text_cache,
                            |painter, slot_rect, slot, atlas, gen, tc| {
                                if let Some(ref wd) = widget_data {
                                    render_dock_widget_in_slot_with_atlas(
                                        painter,
                                        slot_rect,
                                        &slot.kind,
                                        Some(&slot.variant),
                                        InteractionState::Default,
                                        wd,
                                        &theme,
                                        dpi_scale,
                                        true,
                                        tc,
                                        Some(atlas),
                                        gen,
                                    );
                                }
                            },
                        );
                        if bench_66_widgets {
                            if let Some(ref wd) = widget_data {
                                let id_refs: Vec<&str> =
                                    enabled_dock_ids.iter().map(String::as_str).collect();
                                paint_bench_66_widget_strip(
                                    p,
                                    vp,
                                    dpi_scale,
                                    &state.widgets.registry,
                                    &id_refs,
                                    wd,
                                    &theme,
                                    &mut self.text_cache,
                                );
                            }
                        }
                        next_layout = Some(lay);
                        frame
                    },
                );
                if next_layout.is_some() {
                    d.last_layout = next_layout;
                }
            }
        }

        // 3. HWND_BOTTOM Desktop Widgets Canvas (paused when occluded or unmounted)
        if need_widgets {
            if let (Some(ref mut dw), Some(ref wd)) = (&mut self.widgets_win, &widget_data) {
                if dw.window.scheduler.needs_frame() {
                    dw.window.surface.invalidate_full();
                }
                let dpi_scale = dw.window.dpi_scale;
                let ox = -dw.origin_x_dip;
                let oy = -dw.origin_y_dip;
                let _ = dw.window.render_frame(
                    &mut self.gpu,
                    &mut self.glass_policy,
                    w_rev,
                    |p, _w, _h| {
                        state.widgets.canvas.paint_at_origin_with_atlas(
                            ox,
                            oy,
                            p,
                            &mut self.text_cache,
                            Some(&mut self.atlas),
                            dev_gen,
                            &state.widgets.registry,
                            &theme,
                            dpi_scale,
                            wd,
                            w_rev,
                            w_rev,
                            true,
                        )
                    },
                );
            }
        }

        // 4. Pooled Flyout / OmniSearch / Hardware OSD (ONLY when open!)
        if need_flyout {
            if let Some(ref mut fw) = self.flyout_win {
                let f_rev = state.flyout_revision;
                let dpi_scale = fw.dpi_scale;
                let vm = state.project_shell_view_model(&self.crown.monitor_id);
                let _ = fw.render_frame(&mut self.gpu, &mut self.glass_policy, f_rev, |p, w, h| {
                    self.flyout.render(
                        p,
                        RectF::new(0.0, 0.0, w, h),
                        dpi_scale,
                        f_rev,
                        f_rev,
                        &vm,
                        &theme,
                        &self.flyout_focus,
                        &mut self.atlas,
                        dev_gen,
                        &mut self.text_cache,
                    )
                });
            }
        }

        if need_omni {
            if let Some(ref mut ow) = self.omni_win {
                let o_rev = state.flyout_revision;
                let dpi_scale = ow.dpi_scale;
                let vm = state.project_shell_view_model(&self.crown.monitor_id);
                let unix_secs = chrono::Utc::now().timestamp().max(0) as u64;
                let _ = self.omni.evaluate(&vm, unix_secs);
                let _ = ow.render_frame(&mut self.gpu, &mut self.glass_policy, o_rev, |p, w, h| {
                    render_omnisearch(
                        p,
                        RectF::new(0.0, 0.0, w, h),
                        dpi_scale,
                        o_rev,
                        o_rev,
                        &mut self.omni,
                        &theme,
                        &self.omni_focus,
                        &mut self.atlas,
                        dev_gen,
                        &mut self.text_cache,
                    )
                });
            }
        }

        if need_osd {
            if let Some(ref mut osdw) = self.osd_win {
                let osd_rev = state
                    .crown_revision
                    .wrapping_add(u64::from(self.osd.remaining_ms));
                let dpi_scale = osdw.dpi_scale;
                let _ =
                    osdw.render_frame(&mut self.gpu, &mut self.glass_policy, osd_rev, |p, w, h| {
                        render_osd_hud(
                            p,
                            RectF::new(0.0, 0.0, w, h),
                            dpi_scale,
                            osd_rev,
                            osd_rev,
                            &self.osd,
                            &theme,
                            &mut self.text_cache,
                        )
                    });
            }
        }
    }

    /// Returns the shortest VBlank wait timeout across all active surfaces, or `None` when parked!
    pub fn next_frame_wait_ms(&self, now: Instant) -> Option<u32> {
        let mut best: Option<u32> = self.crown.window.scheduler.next_wait_timeout_ms(now);
        for d in &self.docks {
            if let Some(ms) = d.window.scheduler.next_wait_timeout_ms(now) {
                best = Some(best.map_or(ms, |cur| cur.min(ms)));
            }
        }
        if let Some(ref w) = self.osd_win {
            if let Some(ms) = w.scheduler.next_wait_timeout_ms(now) {
                best = Some(best.map_or(ms, |cur| cur.min(ms)));
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::surface_needs_render;

    #[test]
    fn active_spring_scheduler_renders_frames_even_when_revision_is_unchanged() {
        // Active animation with unchanged data revision -> MUST render every VBlank frame!
        assert!(surface_needs_render(true, false, true, true));
        // Settled spring + unchanged data revision -> MUST skip (0% idle CPU!)
        assert!(!surface_needs_render(true, false, false, true));
        // Hidden fullscreen surface -> NEVER renders even if revision or spring changed!
        assert!(!surface_needs_render(false, true, true, false));
        // Visible bounds transition or revision advance -> MUST render!
        assert!(surface_needs_render(true, true, false, true));
        assert!(surface_needs_render(true, false, false, false));
    }
}
