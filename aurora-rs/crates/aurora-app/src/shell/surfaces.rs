//! Shared Pure Native GPU surface lifecycle (`ShellSurfaces`):
//! ONE shared `GpuContext`, `IconAtlas` (+ bounded raw BGRA re-bake cache), `TextLayoutCache`,
//! and `StorageGlassPolicy` across Multi-Monitor Docks, Dynamic Island / Crown, and Desktop Canvas.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use aurora_core::{Color, ColorMode};
use aurora_design::{
    BgraSurface, IconBakeContext, IconLook, ThemeSnapshot, ThemeTransition, WindowsSystemPalette,
};
use aurora_render::{GpuContext, IconAtlas, TextLayoutCache};
use aurora_ui::{
    A11yCommand, AnchorRectPx, CrownState, DockComputedLayout, DockEdge, DockState, FlyoutSurface,
    FocusManager, OmniSearchState, OsdHudState, OverlayWindowConfig, OverlayZOrder,
    ShellOverlayWindow, StorageGlassPolicy, WindowEvent,
};
use aurora_win32::LiveMonitorHandle;
use crossbeam_channel::Sender;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dxgi::IDXGIDevice3;
use windows::Win32::UI::Shell::DragAcceptFiles;
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, MSGFLT_ALLOW, WM_DROPFILES,
};
use windows_core::Interface;

use crate::state::AppState;
use crate::workers::qr_zip::MEDIA_ARTWORK_ATLAS_KEY;

use super::theme_sync::resolve_live_theme_snapshot;
use super::topology::{
    compute_crown_bounds_tight, compute_desktop_canvas_bounds, compute_dock_bounds_tight,
    select_widgets_monitor,
};

pub const CROWN_WIN_ID: usize = 0;
pub const DOCK_WIN_ID_BASE: usize = 1;
pub const WIDGETS_WIN_ID: usize = 100;
pub const FLYOUT_WIN_ID: usize = 200;
pub const OMNI_WIN_ID: usize = 201;
pub const OSD_WIN_ID: usize = 202;
const MAX_RAW_ICON_CACHE: usize = 256;

pub struct DockSurfaceEntry {
    pub win_id: usize,
    pub monitor_id: String,
    pub window: ShellOverlayWindow,
    pub state: DockState,
    pub focus: FocusManager,
    pub last_layout: Option<DockComputedLayout>,
}

pub struct CrownSurfaceEntry {
    pub monitor_id: String,
    pub window: ShellOverlayWindow,
    pub state: CrownState,
    pub focus: FocusManager,
    pub expanded_bounds_active: bool,
    pub maximized_bounds_active: bool,
}

pub struct DesktopSurfaceEntry {
    pub monitor_id: String,
    pub window: ShellOverlayWindow,
    pub origin_x_dip: f32,
    pub origin_y_dip: f32,
    pub edit_z_order: bool,
}

/// Owns the SINGLE shared `GpuContext`, `IconAtlas`, `TextLayoutCache`, and all Pure Native surfaces.
pub struct ShellSurfaces {
    pub gpu: GpuContext,
    pub atlas: IconAtlas,
    pub raw_icons: HashMap<String, BgraSurface>,
    pub jump_list_raw_icons: Vec<(usize, BgraSurface)>,
    pub text_cache: TextLayoutCache,
    pub glass_policy: StorageGlassPolicy,
    pub windows_palette: WindowsSystemPalette,
    pub theme_transition: ThemeTransition,
    pub theme_transition_started: Instant,
    pub theme_transition_active: bool,
    pub theme: ThemeSnapshot,
    pub crown: CrownSurfaceEntry,
    pub docks: Vec<DockSurfaceEntry>,
    pub widgets_win: Option<DesktopSurfaceEntry>,
    pub flyout: FlyoutSurface,
    pub flyout_win: Option<ShellOverlayWindow>,
    pub flyout_focus: FocusManager,
    pub last_flyout_anchor: Option<(AnchorRectPx, DockEdge)>,
    pub last_tray_context_anchor: Option<AnchorRectPx>,
    pub omni: OmniSearchState,
    pub omni_win: Option<ShellOverlayWindow>,
    pub omni_focus: FocusManager,
    pub osd: OsdHudState,
    pub osd_win: Option<ShellOverlayWindow>,
    pub(super) event_tx: Sender<WindowEvent>,
    pub(super) a11y_tx: Sender<A11yCommand>,
}

impl ShellSurfaces {
    /// Initializes ONE shared `GpuContext` + Primary Dynamic Island + Per-Monitor Docks
    /// (+ optional Desktop Canvas if widgets are active). Flyout/Omni/OSD stay lazy (`0 MB` idle!).
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
        native_tb_hidden: bool,
        custom_glass_dir: Option<PathBuf>,
        expanded_widget_strip: bool,
        event_tx: Sender<WindowEvent>,
        a11y_tx: Sender<A11yCommand>,
    ) -> Result<Self> {
        let primary = monitors
            .first()
            .context("At least one active display is required")?;
        let gpu = GpuContext::new()
            .or_else(|_| GpuContext::new_warp())
            .context("Failed to initialize shared D3D11/D2D1.3 GpuContext")?;
        let mut glass_policy =
            StorageGlassPolicy::new(custom_glass_dir, gpu.is_warp(), state.eco_mode_active());
        let windows_palette = WindowsSystemPalette::default();
        let theme = resolve_live_theme_snapshot(
            &state.shell.theme_id,
            &state.shell.prefs,
            &windows_palette,
        );
        let theme_transition = ThemeTransition::new(theme.clone(), theme.clone(), true);

        let crown_bounds = compute_crown_bounds_tight(primary, false, false);
        let crown_cfg = OverlayWindowConfig {
            win_id: CROWN_WIN_ID,
            title: "Project Aurora Dynamic Island".into(),
            bounds_px: crown_bounds,
            dpi_scale: primary.descriptor.scale_factor() as f32,
            z_order: OverlayZOrder::Topmost,
            attach_winrt_glass: true,
        };
        let mut crown_win = ShellOverlayWindow::create(
            &crown_cfg,
            &gpu,
            &mut glass_policy,
            event_tx.clone(),
            a11y_tx.clone(),
        )?;
        enable_accept_files_for_hwnd(crown_win.hwnd);
        let _ = crown_win.enable_live_drop_target();

        let docks = create_dock_entries(
            monitors,
            &gpu,
            &mut glass_policy,
            state.shell.prefs.effective_dock_edge(),
            native_tb_hidden,
            state.shell.prefs.dock_scale_percent,
            expanded_widget_strip,
            &event_tx,
            &a11y_tx,
        );

        let mut crown_state = CrownState::new();
        crown_state.sync_preferences(state.shell.prefs.island_hover_open);

        let mut surfaces = Self {
            gpu,
            atlas: IconAtlas::new(),
            raw_icons: HashMap::with_capacity(64),
            jump_list_raw_icons: Vec::new(),
            text_cache: TextLayoutCache::new(),
            glass_policy,
            windows_palette,
            theme_transition,
            theme_transition_started: Instant::now(),
            theme_transition_active: false,
            theme,
            crown: CrownSurfaceEntry {
                monitor_id: primary.descriptor.device_id.clone(),
                window: crown_win,
                state: crown_state,
                focus: FocusManager::new(),
                expanded_bounds_active: false,
                maximized_bounds_active: false,
            },
            docks,
            widgets_win: None,
            flyout: FlyoutSurface::new(),
            flyout_win: None,
            flyout_focus: FocusManager::new(),
            last_flyout_anchor: None,
            last_tray_context_anchor: None,
            omni: OmniSearchState::new(),
            omni_win: None,
            omni_focus: FocusManager::new(),
            osd: OsdHudState::new(),
            osd_win: None,
            event_tx,
            a11y_tx,
        };

        surfaces.sync_all_optical_glass(state, Instant::now());
        if state.shell.prefs.widgets_enabled && !state.widgets.canvas.widgets.is_empty() {
            surfaces.sync_desktop_canvas_window(monitors, state);
        }
        Ok(surfaces)
    }

    /// Rebuilds [`ThemeSnapshot`] incorporating `theme_customizations` + `material_override` +
    /// `blur_sigma_override`. When `immediate` is `true` (live `--studio` reload), applies with
    /// 0-lag, updates `OpticalGlassHost` across every surface, and re-bakes icons on polarity shift.
    pub fn sync_theme(&mut self, state: &AppState, immediate: bool) {
        let prev_mode = self.theme.color_mode;
        let prev_hc = self.theme.is_high_contrast;
        let prev_accent = self.theme.accent_primary;
        let next = resolve_live_theme_snapshot(
            &state.shell.theme_id,
            &state.shell.prefs,
            &self.windows_palette,
        );
        self.crown
            .state
            .sync_preferences(state.shell.prefs.island_hover_open);
        self.glass_policy.set_eco_mode(state.eco_mode_active());

        if immediate || state.reduced_motion {
            self.theme = next.clone();
            self.theme_transition = ThemeTransition::new(next.clone(), next, true);
            self.theme_transition_active = false;
        } else {
            self.theme_transition =
                ThemeTransition::new(self.theme.clone(), next, state.reduced_motion);
            self.theme_transition_started = Instant::now();
            self.theme_transition_active = true;
            self.theme = self.theme_transition.evaluate(0.0);
        }

        let stylized_active = state.shell.global_icon_look != IconLook::Original
            || !state.shell.icon_look_overrides.is_empty();
        if self.theme.color_mode != prev_mode
            || self.theme.is_high_contrast != prev_hc
            || (stylized_active && self.theme.accent_primary != prev_accent)
        {
            self.rebake_all_icons(state);
        }
        self.sync_all_optical_glass(state, Instant::now());
        self.mark_all_dirty();
    }

    pub fn trim_gpu_driver_memory(&self) {
        if let Ok(dxgi3) = self.gpu.dxgi_device.cast::<IDXGIDevice3>() {
            // SAFETY: `dxgi3` is a live `IDXGIDevice3` queried from our owned `GpuContext`.
            unsafe {
                self.gpu.d3d_ctx.ClearState();
                self.gpu.d3d_ctx.Flush();
                dxgi3.Trim();
            }
        }
    }

    pub fn insert_dock_icon_bgra(&mut self, key: &str, surface: &BgraSurface, look: IconLook) {
        self.cache_raw_icon(key, surface);
        let ctx = IconBakeContext::from_theme(&self.theme);
        let _ = self.atlas.insert_with_look(key, surface, look, &ctx);
    }

    pub fn insert_tray_icon_bgra(&mut self, key: &str, surface: &BgraSurface, look: IconLook) {
        self.cache_raw_icon(key, surface);
        let ctx = IconBakeContext::from_theme(&self.theme);
        let _ = self.atlas.insert_with_look(key, surface, look, &ctx);
    }

    /// Uploads decoded live GSMTC album artwork under `"__media_art__"` using `IconLook::Original`
    /// and a theme-independent context, preserving raw pixels so theme transitions never drop art.
    pub fn insert_media_artwork_bgra(&mut self, surface: &BgraSurface) {
        if !surface.is_valid() {
            return;
        }
        self.cache_raw_icon(MEDIA_ARTWORK_ATLAS_KEY, surface);
        let ctx = neutral_media_art_ctx();
        let _ =
            self.atlas
                .insert_with_look(MEDIA_ARTWORK_ATLAS_KEY, surface, IconLook::Original, &ctx);
    }

    fn cache_raw_icon(&mut self, key: &str, surface: &BgraSurface) {
        if !surface.is_valid() {
            return;
        }
        if !self.raw_icons.contains_key(key) && self.raw_icons.len() >= MAX_RAW_ICON_CACHE {
            if let Some(evict) = self.raw_icons.keys().next().cloned() {
                self.raw_icons.remove(&evict);
            }
        }
        self.raw_icons.insert(key.to_string(), surface.clone());
    }

    /// Uploads decoded Jump List 24x24 icons (capped at 24 entries) into `IconAtlas` under
    /// `"__jl_icon_{slot}__"` using `IconLook::Original`, clearing prior app slots first.
    pub fn set_jump_list_icons(&mut self, icons: &[(usize, BgraSurface)]) {
        self.clear_jump_list_icons();
        let media_ctx = neutral_media_art_ctx();
        for (idx, surface) in icons.iter().take(24) {
            if !surface.is_valid() {
                continue;
            }
            let key = aurora_ui::jump_list_icon_atlas_key(*idx);
            let _ =
                self.atlas
                    .insert_with_look(key.as_str(), surface, IconLook::Original, &media_ctx);
            self.jump_list_raw_icons.push((*idx, surface.clone()));
        }
    }

    /// Removes all transient Jump List icon entries from `IconAtlas` and raw cache.
    pub fn clear_jump_list_icons(&mut self) {
        self.jump_list_raw_icons.clear();
        self.atlas.remove_by_prefix("__jl_icon_");
    }

    /// Clears `IconAtlas` and re-bakes every cached raw BGRA icon instantaneously (`< 2 ms`)
    /// whenever `icon_look` or theme polarity changes. Live `"__media_art__"` always re-inserts
    /// with `IconLook::Original` and the theme-independent context so theme switches keep art.
    pub fn rebake_all_icons(&mut self, state: &AppState) {
        self.atlas.clear();
        let ctx = IconBakeContext::from_theme(&self.theme);
        let media_ctx = neutral_media_art_ctx();
        for (key, raw) in &self.raw_icons {
            if key == MEDIA_ARTWORK_ATLAS_KEY {
                let _ =
                    self.atlas
                        .insert_with_look(key.as_str(), raw, IconLook::Original, &media_ctx);
                continue;
            }
            let look = state
                .shell
                .icon_look_overrides
                .get(key)
                .copied()
                .unwrap_or(state.shell.global_icon_look);
            let _ = self.atlas.insert_with_look(key.as_str(), raw, look, &ctx);
        }
        for (idx, raw) in &self.jump_list_raw_icons {
            let key = aurora_ui::jump_list_icon_atlas_key(*idx);
            let _ = self
                .atlas
                .insert_with_look(key.as_str(), raw, IconLook::Original, &media_ctx);
        }
    }

    pub fn recreate_docks(
        &mut self,
        monitors: &[LiveMonitorHandle],
        state: &AppState,
        native_tb_hidden: bool,
        expanded_widget_strip: bool,
    ) {
        self.docks = create_dock_entries(
            monitors,
            &self.gpu,
            &mut self.glass_policy,
            state.shell.prefs.effective_dock_edge(),
            native_tb_hidden,
            state.shell.prefs.dock_scale_percent,
            expanded_widget_strip,
            &self.event_tx,
            &self.a11y_tx,
        );
        self.sync_all_optical_glass(state, Instant::now());
    }

    pub fn sync_desktop_canvas_window(
        &mut self,
        monitors: &[LiveMonitorHandle],
        state: &mut AppState,
    ) {
        let sync_w = state.shell.prefs.sync_theme_to_widgets;
        state.widgets.canvas.set_sync_theme_to_widgets(sync_w);
        let edit_mode = state.widgets.canvas.edit_mode;
        let should_mount = (state.shell.prefs.widgets_enabled
            && !state.widgets.canvas.widgets.is_empty())
            || edit_mode;
        if !should_mount {
            self.widgets_win = None;
            return;
        }
        let Some(mon) = select_widgets_monitor(monitors, &state.shell.prefs.widgets_monitor_id)
        else {
            return;
        };
        let scale = mon.descriptor.scale_factor().max(1.0) as f32;
        let wa_w_dip = (mon.descriptor.work_area.width as f32 / scale).max(640.0);
        let wa_h_dip = (mon.descriptor.work_area.height as f32 / scale).max(480.0);
        state.widgets.canvas.set_viewport(wa_w_dip, wa_h_dip);
        let (bounds, origin_x_dip, origin_y_dip) =
            compute_desktop_canvas_bounds(mon, &state.widgets.canvas.widgets, edit_mode);
        if self
            .widgets_win
            .as_ref()
            .is_some_and(|e| e.edit_z_order != edit_mode)
        {
            self.widgets_win = None;
        }
        if let Some(ref mut entry) = self.widgets_win {
            entry.monitor_id = mon.descriptor.device_id.clone();
            entry.origin_x_dip = origin_x_dip;
            entry.origin_y_dip = origin_y_dip;
            let allow_act = edit_mode || state.widgets.canvas.has_text_focus();
            entry.window.set_allow_activate(allow_act);
            entry.window.set_capture_on_drag(edit_mode);
            let _ = entry.window.apply_bounds_and_dpi(&self.gpu, bounds, scale);
            entry.window.show();
            entry.window.scheduler.mark_dirty();
            entry.window.surface.invalidate_full();
            state.bump_widgets();
            return;
        }
        let cfg = OverlayWindowConfig {
            win_id: WIDGETS_WIN_ID,
            title: "Project Aurora Desktop Widgets".into(),
            bounds_px: bounds,
            dpi_scale: scale,
            z_order: if edit_mode {
                OverlayZOrder::Topmost
            } else {
                OverlayZOrder::DesktopBottom
            },
            attach_winrt_glass: false,
        };
        if let Ok(mut window) = ShellOverlayWindow::create(
            &cfg,
            &self.gpu,
            &mut self.glass_policy,
            self.event_tx.clone(),
            self.a11y_tx.clone(),
        ) {
            let allow_act = edit_mode || state.widgets.canvas.has_text_focus();
            window.set_allow_activate(allow_act);
            window.set_capture_on_drag(edit_mode);
            window.show();
            window.scheduler.mark_dirty();
            window.surface.invalidate_full();
            if edit_mode {
                aurora_win32::force_foreground_window(window.hwnd);
            }
            self.widgets_win = Some(DesktopSurfaceEntry {
                monitor_id: mon.descriptor.device_id.clone(),
                window,
                origin_x_dip,
                origin_y_dip,
                edit_z_order: edit_mode,
            });
            state.bump_widgets();
        }
    }

    pub fn collect_own_hwnds(&self) -> HashSet<isize> {
        let mut set = HashSet::new();
        set.insert(self.crown.window.hwnd.0 as isize);
        for d in &self.docks {
            set.insert(d.window.hwnd.0 as isize);
        }
        if let Some(ref w) = self.widgets_win {
            set.insert(w.window.hwnd.0 as isize);
        }
        if let Some(ref w) = self.flyout_win {
            set.insert(w.hwnd.0 as isize);
        }
        if let Some(ref w) = self.omni_win {
            set.insert(w.hwnd.0 as isize);
        }
        if let Some(ref w) = self.osd_win {
            set.insert(w.hwnd.0 as isize);
        }
        set
    }

    pub fn mark_clean_shutdown(&self) {
        self.glass_policy.mark_clean_shutdown();
    }
}

#[allow(clippy::too_many_arguments)]
fn create_dock_entries(
    monitors: &[LiveMonitorHandle],
    gpu: &GpuContext,
    glass_policy: &mut StorageGlassPolicy,
    edge: &str,
    native_tb_hidden: bool,
    dock_scale_percent: i32,
    expanded_widget_strip: bool,
    event_tx: &Sender<WindowEvent>,
    a11y_tx: &Sender<A11yCommand>,
) -> Vec<DockSurfaceEntry> {
    let mut out = Vec::with_capacity(monitors.len());
    for (idx, mon) in monitors.iter().enumerate() {
        let win_id = DOCK_WIN_ID_BASE + idx;
        let bounds = compute_dock_bounds_tight(
            mon,
            edge,
            native_tb_hidden,
            dock_scale_percent,
            expanded_widget_strip,
        );
        let cfg = OverlayWindowConfig {
            win_id,
            title: format!("Project Aurora Dock ({})", mon.descriptor.friendly_name),
            bounds_px: bounds,
            dpi_scale: mon.descriptor.scale_factor() as f32,
            z_order: OverlayZOrder::Topmost,
            attach_winrt_glass: true,
        };
        if let Ok(mut window) =
            ShellOverlayWindow::create(&cfg, gpu, glass_policy, event_tx.clone(), a11y_tx.clone())
        {
            enable_accept_files_for_hwnd(window.hwnd);
            window.set_allow_activate(false);
            window.set_capture_on_drag(true);
            out.push(DockSurfaceEntry {
                win_id,
                monitor_id: mon.descriptor.device_id.clone(),
                window,
                state: DockState::new(),
                focus: FocusManager::new(),
                last_layout: None,
            });
        }
    }
    out
}

/// Theme-independent bake context used for `IconLook::Original` live media artwork so
/// `"__media_art__"` survives theme polarity and accent switches cleanly.
fn neutral_media_art_ctx() -> IconBakeContext {
    IconBakeContext {
        color_mode: ColorMode::Dark,
        foreground_ink: Color::WHITE,
        surface_tint: Color::BLACK,
        accent_color: Color::WHITE,
        high_contrast: false,
    }
}

/// Explicitly registers `DragAcceptFiles` + UIPI allowlist for Explorer drag-and-drop.
fn enable_accept_files_for_hwnd(hwnd: HWND) {
    const WM_COPYGLOBALDATA: u32 = 0x0049;
    // SAFETY: `hwnd` is a live overlay window owned by this UI thread.
    unsafe {
        DragAcceptFiles(hwnd, true);
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_DROPFILES, MSGFLT_ALLOW, None);
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYGLOBALDATA, MSGFLT_ALLOW, None);
    }
}
