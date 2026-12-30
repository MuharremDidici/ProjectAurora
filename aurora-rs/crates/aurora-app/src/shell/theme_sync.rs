//! Live theme & optical-material resolution (`UserOverrides` + `MaterialSpec` blur/opacity),
//! file `mtime` fallback watcher (`shell_settings.json` / `widgets_layout.json`), and
//! instant `< 16 ms` reload diffing between `aurora.exe --studio` and the running shell.

use std::time::{Duration, Instant};

use aurora_core::ShellRuntimePreferences;
use aurora_design::{
    canonical_theme_id, resolve_theme_by_id, IconLook, MaterialKind, MaterialSpec, ThemeSnapshot,
    UserOverrides, WindowsSystemPalette,
};
use aurora_ui::{is_point_inside_crown_hover_area, CrownState};
use aurora_win32::{
    register_aurora_hotkeys, set_alt_drag_enabled, set_snap_zones_enabled,
    unregister_aurora_hotkeys,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetCursorPos, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
};

use crate::commands::system_cmds;
use crate::workers::BgCommand;

use super::event_loop::LoopContext;
use super::fullscreen_sync::apply_fullscreen_sync_outcome;
use super::surfaces::CrownSurfaceEntry;

/// Captures exactly which live shell subsystems must react to a hot-reloaded config change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReloadDiff {
    pub theme_or_material_changed: bool,
    pub icon_look_changed: bool,
    pub appbar_or_dock_changed: bool,
    pub widgets_changed: bool,
    pub hotkeys_changed: bool,
}

impl ReloadDiff {
    pub fn from_transitions(
        prev_prefs: &ShellRuntimePreferences,
        next_prefs: &ShellRuntimePreferences,
        prev_theme_id: &str,
        next_theme_id: &str,
        prev_icon_look: IconLook,
        next_icon_look: IconLook,
    ) -> Self {
        let theme_or_material_changed = prev_theme_id != next_theme_id
            || prev_prefs.theme_customizations != next_prefs.theme_customizations
            || prev_prefs.material_override != next_prefs.material_override
            || prev_prefs.blur_sigma_override != next_prefs.blur_sigma_override
            || prev_prefs.surface_opacity_override != next_prefs.surface_opacity_override
            || prev_prefs.corner_radius_preset != next_prefs.corner_radius_preset
            || (prev_prefs.effective_theme_contrast_boost()
                - next_prefs.effective_theme_contrast_boost())
            .abs()
                > 0.005;
        let icon_look_changed = prev_icon_look != next_icon_look;
        let appbar_or_dock_changed = prev_prefs.effective_dock_edge()
            != next_prefs.effective_dock_edge()
            || prev_prefs.effective_dock_density() != next_prefs.effective_dock_density()
            || prev_prefs.dock_scale_percent != next_prefs.dock_scale_percent
            || prev_prefs.effective_dock_mode() != next_prefs.effective_dock_mode()
            || prev_prefs.effective_reserve_dock_work_area()
                != next_prefs.effective_reserve_dock_work_area()
            || prev_prefs.hide_native_taskbar_while_active
                != next_prefs.hide_native_taskbar_while_active
            || prev_prefs.effective_shell_architecture()
                != next_prefs.effective_shell_architecture()
            || prev_prefs.dock_bar_layout != next_prefs.dock_bar_layout
            || prev_prefs.dock_hub_style != next_prefs.dock_hub_style
            || prev_prefs.control_center_style != next_prefs.control_center_style
            || prev_prefs.dock_status_style != next_prefs.dock_status_style
            || prev_prefs.notification_toast_style != next_prefs.notification_toast_style
            || prev_prefs.dock_indicator_style != next_prefs.dock_indicator_style
            || prev_prefs.dock_hover_style != next_prefs.dock_hover_style
            || prev_prefs.dock_folder_paths != next_prefs.dock_folder_paths
            || prev_prefs.per_monitor_window_filter != next_prefs.per_monitor_window_filter;
        let widgets_changed = prev_prefs.widgets_enabled != next_prefs.widgets_enabled
            || prev_prefs.widgets_locked != next_prefs.widgets_locked
            || prev_prefs.widgets_snap_grid != next_prefs.widgets_snap_grid
            || prev_prefs.widgets_monitor_id != next_prefs.widgets_monitor_id
            || prev_prefs.sync_theme_to_widgets != next_prefs.sync_theme_to_widgets
            || prev_prefs.enabled_dock_widget_ids != next_prefs.enabled_dock_widget_ids;
        let hotkeys_changed = prev_prefs.omni_hotkey_preset != next_prefs.omni_hotkey_preset
            || prev_prefs.hardware_osd_enabled != next_prefs.hardware_osd_enabled
            || prev_prefs.win_key_opens_omni_search != next_prefs.win_key_opens_omni_search;

        Self {
            theme_or_material_changed,
            icon_look_changed,
            appbar_or_dock_changed,
            widgets_changed,
            hotkeys_changed,
        }
    }
}

/// Resolves the canonical active theme ID honoring `ShellRuntimePreferences::active_theme_id`
/// first (persisted by `--studio`) and falling back to `aurora.db`'s `active_theme_id`.
pub fn resolve_effective_theme_id(prefs: &ShellRuntimePreferences, db_theme_id: &str) -> String {
    if let Some(pref_id) = prefs.effective_active_theme_id() {
        canonical_theme_id(pref_id).to_string()
    } else {
        canonical_theme_id(db_theme_id).to_string()
    }
}

/// Resolves the canonical global [`IconLook`] from [`ShellRuntimePreferences::icon_look`].
pub fn resolve_effective_icon_look(prefs: &ShellRuntimePreferences) -> IconLook {
    IconLook::from_str_lossy(prefs.effective_icon_look())
}

/// Builds Layer-4 [`UserOverrides`] from persisted `ShellRuntimePreferences` for `theme_id`.
pub fn build_user_overrides(
    theme_id: &str,
    prefs: &ShellRuntimePreferences,
) -> Option<UserOverrides> {
    let custom = prefs.theme_customization(theme_id).cloned();
    let material = prefs
        .effective_material_override()
        .map(MaterialKind::from_str_lossy);
    let blur_sigma = prefs.effective_blur_sigma_override();
    let opacity = prefs.effective_surface_opacity_override();
    let contrast_boost = prefs.effective_theme_contrast_boost();

    if custom.is_none()
        && material.is_none()
        && blur_sigma.is_none()
        && opacity.is_none()
        && contrast_boost <= 0.005
    {
        return None;
    }

    let mut colors = custom.unwrap_or_default();
    if let Some(op) = opacity {
        colors.surface_opacity = Some(f64::from(op));
    }

    Some(UserOverrides {
        colors,
        material,
        blur_sigma,
        radius_profile: None,
        contrast_boost,
    })
}

/// Resolves a complete [`ThemeSnapshot`] incorporating user color customizations, material,
/// and blur overrides.
pub fn resolve_live_theme_snapshot(
    theme_id: &str,
    prefs: &ShellRuntimePreferences,
    windows_palette: &WindowsSystemPalette,
) -> ThemeSnapshot {
    let overrides = build_user_overrides(theme_id, prefs);
    resolve_theme_by_id(theme_id, windows_palette, overrides.as_ref())
}

/// Resolves a surface's [`MaterialSpec`] applying persisted `material_override`,
/// `blur_sigma_override`, and `surface_opacity_override` cleanly.
pub fn resolve_effective_material(
    default_kind: MaterialKind,
    theme: &ThemeSnapshot,
    prefs: &ShellRuntimePreferences,
    transparency_enabled: bool,
) -> MaterialSpec {
    let kind = prefs
        .effective_material_override()
        .map(MaterialKind::from_str_lossy)
        .unwrap_or(default_kind);
    let mut spec = MaterialSpec::resolve(
        kind,
        theme.color_mode,
        theme.surface1,
        theme.border_strong,
        theme.is_high_contrast,
        transparency_enabled,
    );
    if !theme.is_high_contrast {
        if let Some(sigma) = prefs.effective_blur_sigma_override() {
            spec.blur_sigma = if spec.kind.is_opaque() {
                0.0
            } else {
                sigma.clamp(0.0, 32.0)
            };
        }
        if let Some(opacity) = prefs.effective_surface_opacity_override() {
            let clamped = opacity.clamp(0.25, 1.0);
            spec.tint_opacity = clamped;
            spec.tint_color = spec.tint_color.with_alpha(clamped);
        }
    }
    spec
}

pub use super::topology::ConfigMtimeTracker;

/// Applies a live `--studio` reload immediately (`< 16 ms` zero-lag theme, optical glass,
/// icon re-bake, AppBar/Dock sync, widgets, and hotkey flags).
#[allow(clippy::too_many_arguments)]
pub fn apply_live_settings_reload(
    ctx: &mut LoopContext<'_>,
    now: Instant,
    needs_taskbar_sync: &mut bool,
    force_appbar_reapply: &mut bool,
    needs_bounds_sync: &mut bool,
    needs_widgets_sync: &mut bool,
    needs_hotkey_sync: &mut bool,
    needs_demand_sync: &mut bool,
    pending_glass_flush_at: &mut Option<Instant>,
) {
    let diff = system_cmds::hot_reload_from_disk(
        ctx.state,
        ctx.stores.prefs,
        ctx.stores.aurora_db,
        ctx.stores.widgets,
    );
    ctx.state.telemetry.wallpaper_name = aurora_win32::query_wallpaper_name();
    *ctx.workers.weather_loc.write() = (
        ctx.state.shell.prefs.weather_city.clone(),
        ctx.state.shell.prefs.weather_lat,
        ctx.state.shell.prefs.weather_lon,
    );
    set_alt_drag_enabled(ctx.state.shell.prefs.alt_drag_enabled);
    set_snap_zones_enabled(ctx.state.shell.prefs.snap_zones_enabled);
    ctx.state
        .widgets
        .canvas
        .set_sync_theme_to_widgets(ctx.state.shell.prefs.sync_theme_to_widgets);
    ctx.surfaces.sync_theme(ctx.state, true);
    if diff.icon_look_changed {
        ctx.surfaces.rebake_all_icons(ctx.state);
    }
    if diff.appbar_or_dock_changed {
        *needs_taskbar_sync = true;
        *force_appbar_reapply = true;
        *needs_bounds_sync = true;
        if matches!(
            ctx.surfaces.flyout.kind,
            aurora_ui::FlyoutKind::ControlCenter
        ) {
            let prev_tab = ctx.surfaces.flyout.control_center.active_tab;
            let edge = aurora_ui::DockEdge::from_pref(ctx.state.shell.prefs.effective_dock_edge());
            let (anc, ed) = ctx
                .surfaces
                .last_flyout_anchor
                .unwrap_or_else(|| (ctx.surfaces.default_dock_anchor_px(ctx.monitors), edge));
            ctx.surfaces.open_flyout_anchored(
                aurora_ui::FlyoutKind::ControlCenter,
                anc,
                ed,
                ctx.monitors,
                ctx.state,
            );
            ctx.surfaces.flyout.control_center.active_tab = prev_tab;
        }
    }
    if diff.widgets_changed {
        *needs_widgets_sync = true;
    }
    if diff.hotkeys_changed {
        *needs_hotkey_sync = true;
    }
    ctx.surfaces.sync_all_optical_glass(ctx.state, now);
    let fs_out = ctx.surfaces.sync_fullscreen_visibility(ctx.state, false);
    apply_fullscreen_sync_outcome(ctx.state, fs_out);
    *pending_glass_flush_at = Some(now + Duration::from_millis(165));
    ctx.surfaces.mark_all_dirty();
    ctx.state.bump_all();
    *needs_demand_sync = true;
}

/// Win32 broadcast signals observed during a single UI message pump pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct PumpSignals {
    pub prefs_reloaded: bool,
    pub toggle_widgets_edit: bool,
    pub self_heal: bool,
    pub graceful_exit: bool,
}

/// Drains all pending Win32 messages on the UI thread, detecting live settings reload
/// (`AuroraV9SettingsReload`), Desktop Widgets Edit Mode toggle, self-heal, and graceful exit.
pub fn pump_win32_messages_for_reload(
    reload_msg: u32,
    legacy_reload_msg: u32,
    toggle_widgets_edit_msg: u32,
    self_heal_msg: u32,
    graceful_exit_msg: u32,
) -> PumpSignals {
    let mut sig = PumpSignals::default();
    // SAFETY: Standard STA Win32 non-blocking message pump on the UI thread.
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if (reload_msg != 0 && msg.message == reload_msg)
                || (legacy_reload_msg != 0 && msg.message == legacy_reload_msg)
            {
                sig.prefs_reloaded = true;
            }
            if toggle_widgets_edit_msg != 0 && msg.message == toggle_widgets_edit_msg {
                sig.toggle_widgets_edit = true;
            }
            if self_heal_msg != 0 && msg.message == self_heal_msg {
                sig.self_heal = true;
            }
            if graceful_exit_msg != 0 && msg.message == graceful_exit_msg {
                sig.graceful_exit = true;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    sig
}

/// Reconciles `CrownState::pointer_inside` once a `SetWindowPos` resize settle window expires:
/// if the cursor swept off the Island within `< 120 ms` (so Win32's `WM_MOUSELEAVE` was ignored
/// and will not re-fire), synthesizes `on_mouse_leave(now_ms)` so the Island never sticks open.
pub fn reconcile_crown_pointer_after_settle(
    crown: &mut CrownState,
    now_ms: u64,
    cursor_physically_inside: bool,
) -> bool {
    if crown.pointer_inside
        && !crown.dragging_slider
        && !crown.is_in_bounds_settle_guard(now_ms)
        && !cursor_physically_inside
    {
        crown.on_mouse_leave(now_ms);
        true
    } else {
        false
    }
}

/// Checks physical cursor against the Crown interactive area + top-edge hover bridge.
fn is_cursor_inside_crown_hover_window(crown: &CrownSurfaceEntry) -> bool {
    let mut pt = POINT::default();
    // SAFETY: `GetCursorPos` writes screen-space pointer coordinates into stack-owned `pt`.
    if !crown.window.visible || unsafe { GetCursorPos(&mut pt) }.is_err() {
        return false;
    }
    let sr = crown.window.screen_rect_px();
    if pt.x < sr.x || pt.x >= sr.right() || pt.y < sr.y || pt.y >= sr.bottom() {
        return false;
    }
    let s = crown.window.dpi_scale.max(1.0);
    let (x_dip, y_dip) = ((pt.x - sr.x) as f32 / s, (pt.y - sr.y) as f32 / s);
    let (frame, (wd, hd)) = (crown.window.current_frame(), crown.window.dip_size());
    (frame.viewport_dip.w - wd).abs() > 2.0
        || (frame.viewport_dip.h - hd).abs() > 2.0
        || is_point_inside_crown_hover_area(&frame, x_dip, y_dip)
}

/// Runs Dynamic Island hover safety guards (released slider drag + post-settle cursor reconcile).
pub fn sync_crown_hover_guards(crown: &mut CrownSurfaceEntry, now_ms: u64) -> bool {
    sync_released_crown_slider_drag(&mut crown.state, now_ms);
    if crown.window.visible
        && crown.state.pointer_inside
        && !crown.state.dragging_slider
        && !crown.state.is_in_bounds_settle_guard(now_ms)
    {
        let inside = is_cursor_inside_crown_hover_window(crown);
        return reconcile_crown_pointer_after_settle(&mut crown.state, now_ms, inside);
    }
    false
}

/// Ends an active Crown slider drag cleanly if the user released the left mouse button outside
/// the Crown HWND so the `350 ms` mouse-leave auto-collapse timer never stalls.
pub fn sync_released_crown_slider_drag(crown: &mut CrownState, now_ms: u64) {
    if !crown.dragging_slider {
        return;
    }
    // SAFETY: `GetAsyncKeyState` takes a plain virtual-key integer constant.
    let lbtn_down = (unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16 & 0x8000) != 0;
    if !lbtn_down {
        crown.on_slider_drag_end(now_ms);
    }
}

/// Re-registers global Aurora hotkeys and syncs `LowLevelKeyboardHook` flags.
pub fn resync_hotkeys(ctx: &mut LoopContext<'_>) {
    unregister_aurora_hotkeys(ctx.surfaces.crown.window.hwnd);
    let res = register_aurora_hotkeys(
        ctx.surfaces.crown.window.hwnd,
        &ctx.state.shell.prefs.omni_hotkey_preset,
    );
    let omni_ok = res.iter().any(|&(n, ok)| n == "OmniSearch" && ok);
    ctx.key_hook.update_flags(
        ctx.state.shell.prefs.hardware_osd_enabled,
        ctx.state.shell.prefs.win_key_opens_omni_search,
        !omni_ok,
    );
}

/// Queues a coalesced background file search on OmniSearch open (loading recent files immediately)
/// and whenever the input query changes (supporting 1+ char Turkish queries and `""` recent mode).
pub fn poll_omni_file_search_if_changed(
    ctx: &mut LoopContext<'_>,
    last_omni_open: &mut bool,
    last_omni_query: &mut String,
) {
    let open = ctx.surfaces.omni.open;
    let just_opened = open && !*last_omni_open;
    *last_omni_open = open;
    if !open {
        return;
    }
    let q = ctx.surfaces.omni.input.text.trim().to_string();
    if just_opened || q != *last_omni_query {
        *last_omni_query = q.clone();
        if !q.starts_with('>') {
            ctx.state.shell.omni_search_seq = ctx.state.shell.omni_search_seq.wrapping_add(1);
            let _ = ctx.workers.bg_tx.try_send(BgCommand::SearchFiles {
                query: q,
                seq: ctx.state.shell.omni_search_seq,
            });
        }
    }
}

/// Edge-triggered global `VK_ESCAPE` fallback active ONLY while OmniSearch, a Flyout, or a
/// Desktop Widget inline text field is open — guarantees `Esc` ALWAYS dismisses OmniSearch even
/// if Windows foreground-lock denied keyboard focus to `omni_win` (`0` syscalls when idle).
pub fn poll_global_escape_dismiss(ctx: &mut LoopContext<'_>, esc_was_down: &mut bool) -> bool {
    let omni_active =
        ctx.surfaces.omni.open || ctx.surfaces.omni_win.as_ref().is_some_and(|w| w.visible);
    let any_dismissible =
        omni_active || ctx.surfaces.flyout.is_open() || ctx.state.widgets.canvas.has_text_focus();
    if !any_dismissible {
        *esc_was_down = false;
        return false;
    }
    // SAFETY: `GetAsyncKeyState` takes a plain virtual-key constant with zero pointer aliasing.
    let esc_now = (unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) } as u16 & 0x8000) != 0;
    let pressed = esc_now && !*esc_was_down;
    *esc_was_down = esc_now;
    if !pressed {
        return false;
    }
    if omni_active {
        if ctx.surfaces.omni.open && ctx.surfaces.omni.clear_pending_confirm() {
            ctx.state.bump_flyout();
        } else {
            ctx.surfaces.close_omni(ctx.state);
        }
        return false;
    }
    if ctx.surfaces.flyout.is_open() {
        if ctx.surfaces.flyout.has_text_focus() {
            ctx.surfaces.flyout.clear_text_focus();
            ctx.surfaces.sync_flyout_text_activation(true);
            ctx.state.bump_flyout();
        } else {
            ctx.surfaces.close_flyout(ctx.state);
        }
        return false;
    }
    super::widgets_input::clear_widgets_text_focus_and_commit(
        ctx.surfaces,
        ctx.state,
        &ctx.stores,
        ctx.audio,
    )
}

/// Computes the exact kernel `MsgWaitForMultipleObjectsEx` sleep budget across springs,
/// Dynamic Island hover/leave timers, Dock hover-hub timers, and deferred settle deadlines.
pub fn compute_idle_wait_ms(
    ctx: &LoopContext<'_>,
    start_instant: Instant,
    extra_wait_ms: Option<u32>,
    deadlines: &[Option<Instant>],
) -> u32 {
    let now = Instant::now();
    let media_ticking = ctx.state.media_audio.is_media_playing_with_duration();
    let mut wait_ms: u32 = if ctx.state.shell.prefs.show_clock_seconds || media_ticking {
        1000
    } else {
        2500
    };
    if ctx.surfaces.omni.open
        || ctx.surfaces.flyout.is_open()
        || ctx.state.widgets.canvas.has_text_focus()
    {
        wait_ms = wait_ms.min(35);
    }
    if let Some(frame_ms) = ctx.surfaces.next_frame_wait_ms(now) {
        wait_ms = wait_ms.min(frame_ms);
    }
    if let Some(ms) = extra_wait_ms {
        wait_ms = wait_ms.min(ms.max(8));
    }
    let now_ms = start_instant.elapsed().as_millis() as u64;
    if let Some(hover_ms) = ctx.surfaces.crown.state.next_hover_timer_ms(now_ms) {
        wait_ms = wait_ms.min(hover_ms.max(8));
    }
    if ctx.surfaces.crown.window.visible
        && ctx.surfaces.crown.state.pointer_inside
        && ctx.surfaces.crown.state.is_in_bounds_settle_guard(now_ms)
    {
        wait_ms = wait_ms.min(125);
    }
    for due in deadlines.iter().copied().flatten() {
        let rem = due.saturating_duration_since(now).as_millis() as u32;
        wait_ms = wait_ms.min(rem.clamp(10, 500));
    }
    wait_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_and_theme_overrides_apply_deterministically() {
        let mut prefs = ShellRuntimePreferences {
            active_theme_id: Some("oled-obsidian-dark".into()),
            material_override: Some("frosted-mica".into()),
            blur_sigma_override: Some(18.0),
            surface_opacity_override: Some(0.68),
            icon_look: "liquid-glass".into(),
            ..Default::default()
        };
        prefs.normalize();

        let tid = resolve_effective_theme_id(&prefs, "aurora-glass-dark");
        assert_eq!(tid, "oled-obsidian-dark");
        assert_eq!(resolve_effective_icon_look(&prefs), IconLook::LiquidGlass);

        let pal = WindowsSystemPalette::default();
        let snap = resolve_live_theme_snapshot(&tid, &prefs, &pal);
        assert_eq!(snap.material.kind, MaterialKind::FrostedMica);
        assert!((snap.surface_opacity - 0.68).abs() < 0.01);
        assert!((snap.material.tint_color.a - 0.68).abs() < 0.01);
        let mat = resolve_effective_material(MaterialKind::ClearCrystal, &snap, &prefs, true);
        assert_eq!(mat.kind, MaterialKind::FrostedMica);
        assert!((mat.blur_sigma - 18.0).abs() < 0.01);
        assert!((mat.tint_opacity - 0.68).abs() < 0.01);

        // Opacity-only override (without material/blur/custom colors) still builds UserOverrides
        let mut op_only = ShellRuntimePreferences {
            surface_opacity_override: Some(0.55),
            ..Default::default()
        };
        op_only.normalize();
        let snap2 = resolve_live_theme_snapshot("aurora-glass-dark", &op_only, &pal);
        assert!((snap2.surface_opacity - 0.55).abs() < 0.01);
        assert!((snap2.material.tint_color.a - 0.55).abs() < 0.01);

        // Contrast boost flows cleanly through UserOverrides into live ThemeSnapshot!
        let base_snap = resolve_live_theme_snapshot(
            "aurora-glass-dark",
            &ShellRuntimePreferences::default(),
            &pal,
        );
        let mut boosted_prefs = ShellRuntimePreferences {
            theme_contrast_boost: 0.75,
            ..Default::default()
        };
        boosted_prefs.normalize();
        let boosted_snap = resolve_live_theme_snapshot("aurora-glass-dark", &boosted_prefs, &pal);
        assert_ne!(boosted_snap.border_strong, base_snap.border_strong);
        assert!(boosted_snap.surface_opacity >= base_snap.surface_opacity);
    }

    #[test]
    fn reload_diff_detects_icon_look_and_appbar_changes_accurately() {
        let a = ShellRuntimePreferences::default();
        let mut b = a.clone();
        b.dock_edge = "Left".into();
        b.icon_look = "frosted".into();

        let diff = ReloadDiff::from_transitions(
            &a,
            &b,
            "aurora-glass-dark",
            "aurora-glass-dark",
            IconLook::Original,
            IconLook::Frosted,
        );
        assert!(diff.icon_look_changed);
        assert!(diff.appbar_or_dock_changed);
        assert!(!diff.theme_or_material_changed);
    }

    #[test]
    fn reconcile_crown_pointer_after_settle_unsticks_fast_cursor_exit() {
        let mut crown = CrownState::new();
        crown.on_mouse_move(true, false, 100);
        assert!(crown.tick_hover(260));
        assert!(crown.user_expanded);
        assert!(crown.pointer_inside);

        // SetWindowPos arms 120 ms guard; fast cursor exit at t=290 drops WM_MOUSELEAVE
        crown.on_bounds_changed(260);
        crown.on_mouse_leave(290);
        assert!(crown.pointer_inside);

        // Still inside 120 ms guard -> must NOT prematurely leave
        assert!(!reconcile_crown_pointer_after_settle(
            &mut crown, 340, false
        ));
        assert!(crown.pointer_inside);

        // Cursor stayed physically inside after guard expires -> stays open
        assert!(!reconcile_crown_pointer_after_settle(&mut crown, 385, true));
        assert!(crown.pointer_inside);

        // Cursor physically outside after guard expires -> synthesizes leave & collapses on grace
        assert!(reconcile_crown_pointer_after_settle(&mut crown, 385, false));
        assert!(!crown.pointer_inside);
        assert!(crown.tick_hover(740));
        assert!(!crown.user_expanded);
    }

    #[test]
    fn stationary_pointer_at_top_edge_stealth_horizon_never_triggers_reconcile_leave() {
        use aurora_render::{render_offscreen_to_png, GpuContext, RectF, TextLayoutCache};
        use aurora_ui::{render_crown, FocusManager, ShellViewModel};

        let gpu = GpuContext::new()
            .or_else(|_| GpuContext::new_warp())
            .expect("gpu context");
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp = std::env::temp_dir().join(format!(
            "aurora_app_stealth_bridge_{}.png",
            std::process::id()
        ));

        let mut vm = ShellViewModel::default();
        vm.preferences.island_style = "stealth-horizon".into();

        // Hover on top hairline -> expands after 150 ms -> bounds change arms 120 ms settle guard.
        let mut crown = CrownState::new();
        crown.on_mouse_move(true, false, 100);
        assert!(crown.tick_hover(260));
        assert!(crown.user_expanded);
        crown.on_bounds_changed(260);
        let _ = crown.step_springs(1.0, &vm, true);

        let mut expanded_frame = None;
        render_offscreen_to_png(&gpu, 652, 452, 96.0, &tmp, |p, w, h| {
            expanded_frame = Some(render_crown(
                p,
                RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &vm,
                &mut crown,
                &theme,
                &focus,
                &mut cache,
            ));
        })
        .expect("render expanded stealth-horizon");
        let frame = expanded_frame.expect("expanded layout frame");
        let shell = frame.opaque_shells()[0];
        assert!(shell.y >= 8.0, "floating shell stays below top gap");
        let center_x = frame.viewport_dip.w * 0.5;

        // Stationary pointer at (center_x, 3.0 DIP) after 120 ms settle guard expires:
        // must remain inside hover bridge and NEVER trigger reconcile_crown_pointer_after_settle!
        let inside_top_bridge = is_point_inside_crown_hover_area(&frame, center_x, 3.0);
        assert!(inside_top_bridge);
        assert!(!reconcile_crown_pointer_after_settle(
            &mut crown,
            400,
            inside_top_bridge
        ));
        assert!(crown.pointer_inside);
        assert!(!crown.tick_hover(900));
        assert!(crown.user_expanded);

        // Moving pointer cleanly left of the shell outside the bridge triggers leave & collapse.
        let outside_left = is_point_inside_crown_hover_area(&frame, 4.0, 3.0);
        assert!(!outside_left);
        assert!(reconcile_crown_pointer_after_settle(
            &mut crown,
            920,
            outside_left
        ));
        assert!(!crown.pointer_inside);
        assert!(crown.tick_hover(1300));
        assert!(!crown.user_expanded);

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn reload_diff_skips_appbar_churn_for_dock_icon_size_change() {
        let base = ShellRuntimePreferences::default();
        let next = ShellRuntimePreferences {
            dock_icon_size_percent: 78,
            ..base.clone()
        };
        let diff = ReloadDiff::from_transitions(
            &base,
            &next,
            "tahoe-dark",
            "tahoe-dark",
            IconLook::Original,
            IconLook::Original,
        );
        assert!(!diff.appbar_or_dock_changed);
    }
}
