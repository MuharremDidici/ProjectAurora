//! Pure Native `ShellOverlayWindow` v2 (`WS_EX_NOREDIRECTIONBITMAP` + `CompositionSurface` +
//! `OpticalGlassHost` + `DisplayPowerTracker` + kernel `SetWindowRgn` + `WM_NCHITTEST` +
//! `WM_DPICHANGED` + `DXGI_ERROR_DEVICE_REMOVED` recovery + `FrameScheduler` + UIA `WM_GETOBJECT`).

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use aurora_core::{ColorMode, PhysicalRect};
use aurora_design::MaterialSpec;
use aurora_render::{
    CompositionSurface, FrameScheduler, GlassPolicy, GpuContext, LayoutFrame, OpticalGlassHost,
    Painter, PresentOutcome, RectF,
};
use crossbeam_channel::Sender;
use parking_lot::RwLock;
use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, RegisterWindowMessageW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, HWND_BOTTOM, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

use crate::a11y::{A11yBridge, A11yCommand};
use crate::anchor::AnchorRectPx;
use crate::display_power::{
    DisplayPowerTracker, OverlayHandleGuard, PowerNotifyGuard, DISPLAY_POWER_GUIDS,
};
use crate::window_proc::{create_overlay_hwnd, frame_hit_test_is_client, WndBridge};
pub use crate::window_proc::{OverlayEvent, WindowEvent};

/// Role determining Z-order placement of a [`ShellOverlayWindow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayZOrder {
    Topmost,
    DesktopBottom,
}

/// Configuration for creating a [`ShellOverlayWindow`].
#[derive(Debug, Clone)]
pub struct OverlayWindowConfig {
    pub win_id: usize,
    pub title: String,
    pub bounds_px: PhysicalRect,
    pub dpi_scale: f32,
    pub z_order: OverlayZOrder,
    pub attach_winrt_glass: bool,
}

/// Hardware-composited Pure Native v9 overlay HWND combining `WS_EX_NOREDIRECTIONBITMAP`,
/// `OpticalGlassHost`, `CompositionSurface`, `DisplayPowerTracker`, kernel `SetWindowRgn`,
/// `WM_DPICHANGED`, `DXGI_ERROR_DEVICE_REMOVED` auto-recovery, `FrameScheduler`, and UIA.
pub struct ShellOverlayWindow {
    pub hwnd: HWND,
    pub surface: CompositionSurface,
    pub glass: Option<OpticalGlassHost>,
    pub scheduler: FrameScheduler,
    pub bounds_px: PhysicalRect,
    pub dpi_scale: f32,
    pub visible: bool,
    pin_to_bottom: bool,
    dpi_scale_bits: Arc<AtomicU32>,
    frame: Arc<RwLock<LayoutFrame>>,
    a11y: A11yBridge,
    glass_radius_dip: f32,
    last_rgn_rects: Option<Vec<PhysicalRect>>,
    _power_guards: Vec<PowerNotifyGuard>,
    // Must stay LAST so `surface`, `glass`, `a11y`, and `_power_guards` drop while `hwnd` lives.
    handle_guard: OverlayHandleGuard,
}

impl ShellOverlayWindow {
    pub fn create(
        cfg: &OverlayWindowConfig,
        gpu: &GpuContext,
        glass_policy: &mut dyn GlassPolicy,
        tx: Sender<WindowEvent>,
        a11y_tx: Sender<A11yCommand>,
    ) -> Result<Self> {
        let scale = cfg.dpi_scale.max(1.0);
        let w_px = cfg.bounds_px.width.max(4);
        let h_px = cfg.bounds_px.height.max(4);
        let pin_to_bottom = cfg.z_order == OverlayZOrder::DesktopBottom;

        let hwnd = create_overlay_hwnd(cfg.bounds_px, pin_to_bottom)?;
        let mut handle_guard = OverlayHandleGuard::new(hwnd);
        if pin_to_bottom {
            let _ = handle_guard.attach_desktop_owner();
        }
        let dpi_scale_bits = Arc::new(AtomicU32::new(scale.to_bits()));

        let initial_frame = LayoutFrame::builder(
            0,
            1,
            RectF::new(0.0, 0.0, w_px as f32 / scale, h_px as f32 / scale),
            scale,
        )
        .build();
        let frame = Arc::new(RwLock::new(initial_frame.clone()));
        let a11y = A11yBridge::new(hwnd, cfg.title.as_str(), initial_frame, a11y_tx);

        // SAFETY: `RegisterWindowMessageW` returns the OS-registered `TaskbarCreated` message ID.
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        handle_guard.attach_bridge(Box::new(WndBridge {
            win_id: cfg.win_id,
            dpi_scale: scale,
            dpi_scale_bits: Arc::clone(&dpi_scale_bits),
            allow_activate: false,
            capture_on_drag: false,
            pin_to_bottom,
            mouse_down: false,
            press_origin_px: None,
            tracking_leave: false,
            taskbar_created_msg,
            power_tracker: Cell::new(DisplayPowerTracker::default()),
            frame: Arc::clone(&frame),
            a11y: a11y.clone(),
            tx,
        }));

        let power_guards: Vec<PowerNotifyGuard> = DISPLAY_POWER_GUIDS
            .iter()
            .filter_map(|guid| PowerNotifyGuard::register(hwnd, guid))
            .collect();
        handle_guard.register_wts();

        let glass = cfg
            .attach_winrt_glass
            .then(|| OpticalGlassHost::attach(hwnd, glass_policy).ok())
            .flatten();
        let surface = CompositionSurface::new(gpu, hwnd, w_px as u32, h_px as u32, scale * 96.0)?;

        let z_after = if pin_to_bottom {
            HWND_BOTTOM
        } else {
            HWND_TOPMOST
        };
        // SAFETY: `hwnd` is valid; `SWP_NOACTIVATE` ensures creation never steals focus.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                z_after,
                cfg.bounds_px.x,
                cfg.bounds_px.y,
                w_px,
                h_px,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }

        let mut scheduler = FrameScheduler::new();
        let _ = scheduler.refresh_from_monitor(Some(hwnd));

        Ok(Self {
            hwnd,
            surface,
            glass,
            scheduler,
            bounds_px: cfg.bounds_px,
            dpi_scale: scale,
            visible: true,
            pin_to_bottom,
            dpi_scale_bits,
            frame,
            a11y,
            glass_radius_dip: 20.0,
            last_rgn_rects: None,
            _power_guards: power_guards,
            handle_guard,
        })
    }

    pub fn current_frame(&self) -> LayoutFrame {
        self.frame.read().clone()
    }

    /// Re-attaches `GWLP_HWNDPARENT` to the live `SHELLDLL_DefView` host (for `TaskbarCreated`
    /// Explorer restart recovery) on `OverlayZOrder::DesktopBottom` overlays.
    pub fn rebind_desktop_owner(&self) -> bool {
        self.pin_to_bottom && self.handle_guard.attach_desktop_owner()
    }

    /// Opt-in live COM `IDropTarget` registration emitting `WindowEvent::DragHover`, `DragLeave`,
    /// and `FilesDroppedAt`; gracefully preserves `WM_DROPFILES` fallback if OLE init fails.
    pub fn enable_live_drop_target(&mut self) -> bool {
        let p = self.handle_guard.bridge_ptr();
        if p.is_null() {
            return false;
        }
        // SAFETY: `p` is live for the lifetime of `ShellOverlayWindow` on this UI thread.
        let (win_id, tx) = unsafe { ((*p).win_id, (*p).tx.clone()) };
        self.handle_guard
            .enable_ole_drop_target(win_id, Arc::clone(&self.dpi_scale_bits), tx)
    }

    pub fn dip_size(&self) -> (f32, f32) {
        let s = self.dpi_scale.max(1.0);
        (
            self.bounds_px.width as f32 / s,
            self.bounds_px.height as f32 / s,
        )
    }

    /// Queries live physical screen bounds (`GetWindowRect`), falling back to `self.bounds_px`.
    pub fn screen_rect_px(&self) -> PhysicalRect {
        self.handle_guard.window_rect_px(self.bounds_px)
    }

    /// Converts local logical DIP bounds to physical screen [`AnchorRectPx`].
    pub fn local_rect_to_anchor_px(&self, local_dip: RectF) -> AnchorRectPx {
        let scr = self.screen_rect_px();
        AnchorRectPx::from_local_dip((scr.x, scr.y), local_dip, self.dpi_scale)
    }

    /// Returns `true` if the physical OS cursor lies inside this visible overlay's live screen
    /// rect and opaque shell content, filtering out spurious `WM_MOUSELEAVE` events fired by
    /// `SetWindowPos` during resize transitions.
    pub fn is_cursor_physically_inside(&self) -> bool {
        if !self.visible {
            return false;
        }
        let mut pt = POINT::default();
        // SAFETY: `GetCursorPos` writes current screen-space pointer coordinates into `pt`.
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return false;
        }
        let sr = self.screen_rect_px();
        if pt.x < sr.x || pt.x >= sr.right() || pt.y < sr.y || pt.y >= sr.bottom() {
            return false;
        }
        let s = self.dpi_scale.max(1.0);
        let (x, y) = ((pt.x - sr.x) as f32 / s, (pt.y - sr.y) as f32 / s);
        let (frame, (wd, hd)) = (self.frame.read(), self.dip_size());
        if (frame.viewport_dip.w - wd).abs() > 2.0 || (frame.viewport_dip.h - hd).abs() > 2.0 {
            return true;
        }
        frame_hit_test_is_client(&frame, x, y)
    }

    fn update_ex_style_bit(&self, bit: u32, enabled: bool) {
        // SAFETY: `self.hwnd` is valid and owned on the UI STA thread.
        unsafe {
            let cur = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            let next = if enabled { cur | bit } else { cur & !bit };
            if next != cur {
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next as isize);
                let flags =
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, flags);
            }
        }
    }

    pub fn set_click_through(&self, transparent: bool) {
        self.update_ex_style_bit(WS_EX_TRANSPARENT.0, transparent);
    }

    pub fn set_allow_activate(&self, allow: bool) {
        let p = self.handle_guard.bridge_ptr();
        // SAFETY: `p` stays valid for the lifetime of `ShellOverlayWindow`.
        if p.is_null() || unsafe { (*p).allow_activate == allow } {
            return;
        }
        // SAFETY: `p` is non-null and owned by `self.handle_guard`.
        unsafe { (*p).allow_activate = allow };
        self.update_ex_style_bit(WS_EX_NOACTIVATE.0, !allow);
    }

    /// Enables or disables drag-threshold Win32 mouse capture (`>= 12 px`) for drag-capable
    /// overlays (`Dock`, `Widgets`). Passive clicks on non-activating windows never capture.
    pub fn set_capture_on_drag(&mut self, enabled: bool) {
        let p = self.handle_guard.bridge_ptr();
        if !p.is_null() {
            // SAFETY: `p` and `self.hwnd` stay valid on this UI thread.
            unsafe {
                (*p).capture_on_drag = enabled;
                if !enabled && GetCapture() == self.hwnd {
                    let _ = ReleaseCapture();
                }
            }
        }
    }

    /// Resizes window bounds and rescales `CompositionSurface`, `OpticalGlassHost`, and
    /// `FrameScheduler` cleanly on `WM_DPICHANGED` or dynamic surface sizing.
    pub fn apply_bounds_and_dpi(
        &mut self,
        gpu: &GpuContext,
        new_bounds: PhysicalRect,
        dpi_scale: f32,
    ) -> Result<()> {
        let scale = dpi_scale.max(1.0);
        let w = new_bounds.width.max(4);
        let h = new_bounds.height.max(4);
        if self.bounds_px == new_bounds && (self.dpi_scale - scale).abs() < 0.01 && self.visible {
            return Ok(());
        }
        let was_visible = self.visible;
        self.bounds_px = new_bounds;
        self.dpi_scale = scale;
        self.dpi_scale_bits
            .store(scale.to_bits(), Ordering::Relaxed);
        self.visible = true;
        self.last_rgn_rects = None;
        // SAFETY: `self.hwnd` and `bridge_ptr` are valid on the UI thread. Only invoke
        // `ShowWindow` / `SWP_SHOWWINDOW` when transitioning from hidden to visible so resizing
        // an already-visible overlay (e.g. Dynamic Island hover expand/collapse) never fires
        // spurious `EVENT_OBJECT_SHOW` or Explorer work-area recalculations.
        unsafe {
            let bridge_ptr = self.handle_guard.bridge_ptr();
            if !bridge_ptr.is_null() {
                (*bridge_ptr).dpi_scale = scale;
            }
            if !was_visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    new_bounds.x,
                    new_bounds.y,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    new_bounds.x,
                    new_bounds.y,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        self.surface.set_dpi(scale * 96.0);
        let _ = self.surface.ensure_size(gpu, w as u32, h as u32)?;
        let _ = self.scheduler.refresh_from_monitor(Some(self.hwnd));
        self.scheduler.mark_dirty();
        Ok(())
    }

    pub fn show(&mut self) {
        if !self.visible {
            self.visible = true;
            // SAFETY: `self.hwnd` is valid; `SW_SHOWNOACTIVATE` never steals foreground focus.
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.scheduler.mark_dirty();
            self.surface.invalidate_full();
        }
    }

    pub fn hide(&mut self) {
        // SAFETY: `self.hwnd` and `bridge_ptr` are valid on this UI thread; releasing capture and
        // clearing drag state guarantees hidden overlays NEVER intercept desktop clicks.
        unsafe {
            if GetCapture() == self.hwnd {
                let _ = ReleaseCapture();
            }
            let bridge_ptr = self.handle_guard.bridge_ptr();
            if !bridge_ptr.is_null() {
                (*bridge_ptr).mouse_down = false;
                (*bridge_ptr).press_origin_px = None;
            }
        }
        if let Some(ref mut glass) = self.glass {
            let _ = glass.set_content_rects_px(&[]);
        }
        let (w_dip, h_dip) = self.dip_size();
        let empty =
            LayoutFrame::builder(0, 0, RectF::new(0.0, 0.0, w_dip, h_dip), self.dpi_scale).build();
        *self.frame.write() = empty.clone();
        self.a11y.publish_frame(empty);
        self.last_rgn_rects = None;
        self.visible = false;
        // SAFETY: `self.hwnd` is valid; always invoking `SW_HIDE` guarantees a dismissed overlay
        // can never linger visibly on screen even if `self.visible` was already `false`.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Updates Layer-0 WinRT Composition optical glass material (debounced at `150 ms`) and
    /// preserves exact pill/panel-aligned content clipping with zero boxy HWND halo.
    pub fn sync_optical_glass(
        &mut self,
        material: &MaterialSpec,
        mode: ColorMode,
        radius_dip: f32,
        policy: &mut dyn GlassPolicy,
        now: Instant,
    ) {
        self.glass_radius_dip = radius_dip;
        if let Some(ref mut glass) = self.glass {
            let _ = glass.update_material(material, mode, policy, now);
        }
        let frame = self.frame.read().clone();
        let (w_dip, h_dip) = self.dip_size();
        if frame.revision > 0
            && (frame.viewport_dip.w - w_dip).abs() <= 2.0
            && (frame.viewport_dip.h - h_dip).abs() <= 2.0
        {
            self.sync_glass_to_frame(&frame);
        }
    }

    fn sync_glass_to_frame(&mut self, frame: &LayoutFrame) {
        let Some(ref mut glass) = self.glass else {
            return;
        };
        let s = self.dpi_scale.max(1.0);
        let rad = self.glass_radius_dip.max(0.0) * s;
        let rects: Vec<_> = frame
            .opaque_shells()
            .iter()
            .take(4)
            .filter_map(|sh| sh.intersect(frame.viewport_dip))
            .map(|c| (c.x * s, c.y * s, c.w * s, c.h * s, rad))
            .collect();
        let _ = glass.set_content_rects_px(&rects);
    }

    /// Renders a revision-gated frame, syncs kernel `SetWindowRgn` + UIA from the resulting
    /// `LayoutFrame`, updates `FrameScheduler`, and auto-recovers on `DXGI_ERROR_DEVICE_REMOVED`.
    pub fn render_frame<F>(
        &mut self,
        gpu: &mut GpuContext,
        glass_policy: &mut dyn GlassPolicy,
        revision: u64,
        draw: F,
    ) -> Result<PresentOutcome>
    where
        F: FnMut(&Painter<'_>, f32, f32) -> LayoutFrame,
    {
        if !self.visible {
            return Ok(PresentOutcome::SkippedUnchanged);
        }
        let mut draw = draw;
        let outcome = self.present_once(gpu, revision, &mut draw)?;
        if outcome == PresentOutcome::DeviceLost {
            self.recover_from_device_loss(gpu, glass_policy)?;
            return self.present_once(gpu, revision.wrapping_add(1), &mut draw);
        }
        Ok(outcome)
    }

    fn present_once<F>(
        &mut self,
        gpu: &GpuContext,
        revision: u64,
        draw: &mut F,
    ) -> Result<PresentOutcome>
    where
        F: FnMut(&Painter<'_>, f32, f32) -> LayoutFrame,
    {
        if self.surface.needs_device_recovery(gpu) {
            self.surface.recreate_after_device_loss(gpu)?;
        }
        let (w_dip, h_dip) = self.dip_size();
        let mut produced: Option<LayoutFrame> = None;
        let outcome = self
            .surface
            .present_if_changed(gpu, revision, |dc, cache, _partial| {
                let painter = Painter::with_cache(dc, gpu, cache);
                produced = Some(draw(&painter, w_dip, h_dip));
            })?;
        if let Some(next_frame) = produced {
            self.sync_glass_to_frame(&next_frame);
            let rgn_rects = next_frame.interactive_region_rects_px();
            *self.frame.write() = next_frame.clone();
            self.a11y.publish_frame(next_frame);
            self.sync_window_region(rgn_rects);
        }
        if outcome == PresentOutcome::Presented {
            self.scheduler.record_frame_presented(Instant::now());
        }
        Ok(outcome)
    }

    /// Deterministically recovers from `DXGI_ERROR_DEVICE_REMOVED` / `D2DERR_RECREATE_TARGET`.
    pub fn recover_from_device_loss(
        &mut self,
        gpu: &mut GpuContext,
        glass_policy: &mut dyn GlassPolicy,
    ) -> Result<()> {
        let _ = gpu.recover_device()?;
        self.surface.recreate_after_device_loss(gpu)?;
        if self.glass.is_some() {
            self.glass = OpticalGlassHost::attach(self.hwnd, glass_policy).ok();
        }
        self.scheduler.mark_dirty();
        Ok(())
    }

    fn sync_window_region(&mut self, rects: Vec<PhysicalRect>) {
        if self.last_rgn_rects.as_ref() == Some(&rects) {
            return;
        }
        self.handle_guard.apply_window_region(&rects);
        self.last_rgn_rects = Some(rects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crown::{render_crown, CrownState};
    use crate::display_power::build_combined_hrgn;
    use crate::focus::FocusManager;
    use crate::snapshot::ShellViewModel;
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{render_offscreen_to_png, TextLayoutCache};
    use windows::Win32::Graphics::Gdi::PtInRegion;

    #[test]
    fn expanded_crown_window_region_and_nchittest_include_top_bridge_without_widening_glass_clip(
    ) -> Result<()> {
        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut cache = TextLayoutCache::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_host_rgn_bridge_{}.png", std::process::id()));

        let mut vm = ShellViewModel::default();
        vm.preferences.island_style = "stealth-horizon".into();

        for dpi_scale in [1.0_f32, 1.5_f32] {
            let mut crown = CrownState::new();
            crown.set_expanded(true);
            let _ = crown.step_springs(1.0, &vm, true);
            let mut frame = None;
            let (w_px, h_px) = ((652.0 * dpi_scale) as u32, (452.0 * dpi_scale) as u32);
            render_offscreen_to_png(&gpu, w_px, h_px, 96.0 * dpi_scale, &tmp, |p, w, h| {
                frame = Some(render_crown(
                    p,
                    RectF::new(0.0, 0.0, w, h),
                    dpi_scale,
                    1,
                    1,
                    &vm,
                    &mut crown,
                    &theme,
                    &focus,
                    &mut cache,
                ));
            })?;
            let f = frame.ok_or_else(|| anyhow::anyhow!("missing expanded crown frame"))?;

            // WinRT glass clips strictly to `opaque_shells()` (`shell_r.y >= 8.0`, no y=0..8 glass).
            assert_eq!(f.opaque_shells().len(), 1);
            let shell = f.opaque_shells()[0];
            assert!(shell.y >= 8.0);

            // `WM_NCHITTEST` returns HTCLIENT on the top hairline (cx, 3.0), HTTRANSPARENT outside.
            let cx = shell.center_x();
            assert!(frame_hit_test_is_client(&f, cx, 0.5));
            assert!(frame_hit_test_is_client(&f, cx, 3.0));
            assert!(frame_hit_test_is_client(&f, cx, shell.y + 2.0));
            assert!(!frame_hit_test_is_client(&f, 5.0, 3.0));
            assert!(!frame_hit_test_is_client(&f, f.viewport_dip.w - 5.0, 3.0));
            assert!(!frame_hit_test_is_client(&f, cx, shell.bottom() + 4.0));

            // Kernel `SetWindowRgn` (union of interactive_region_rects_px) covers y=0..shell.bottom()
            // across shell width while leaving left/right/below 100% click-through.
            let rgn_rects = f.interactive_region_rects_px();
            let hrgn = build_combined_hrgn(&rgn_rects)
                .ok_or_else(|| anyhow::anyhow!("failed to build combined HRGN"))?;
            let to_px = |v: f32| (v * dpi_scale).round() as i32;
            // SAFETY: `hrgn.raw()` is a live GDI HRGN owned by `HrgnGuard`.
            unsafe {
                assert!(PtInRegion(hrgn.raw(), to_px(cx), 0).as_bool());
                assert!(PtInRegion(hrgn.raw(), to_px(cx), to_px(3.0)).as_bool());
                assert!(PtInRegion(hrgn.raw(), to_px(cx), to_px(shell.y)).as_bool());
                assert!(!PtInRegion(hrgn.raw(), to_px(5.0), to_px(3.0)).as_bool());
                assert!(
                    !PtInRegion(hrgn.raw(), to_px(f.viewport_dip.w - 5.0), to_px(3.0)).as_bool()
                );
                assert!(!PtInRegion(hrgn.raw(), to_px(cx), to_px(shell.bottom() + 4.0)).as_bool());
            }
        }

        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn hide_unconditionally_hides_hwnd_and_clears_frame_and_region_even_when_visible_is_false(
    ) -> Result<()> {
        use crate::glass_adapter::StorageGlassPolicy;
        use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let tmp_dir =
            std::env::temp_dir().join(format!("aurora_host_hide_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let mut policy = StorageGlassPolicy::new(Some(tmp_dir.clone()), true, false);
        let (tx, _rx) = crossbeam_channel::unbounded();
        let (atx, _arx) = crossbeam_channel::unbounded();
        let cfg = OverlayWindowConfig {
            win_id: 999,
            title: "Aurora Hide Regression".into(),
            bounds_px: PhysicalRect::new(-4000, -4000, 320, 200),
            dpi_scale: 1.0,
            z_order: OverlayZOrder::Topmost,
            attach_winrt_glass: false,
        };
        let mut win = ShellOverlayWindow::create(&cfg, &gpu, &mut policy, tx, atx)?;
        // Populate a non-empty frame and pretend `visible` drifted to `false` while HWND is shown.
        let mut b = LayoutFrame::builder(7, 7, RectF::new(0.0, 0.0, 320.0, 200.0), 1.0);
        b.push_opaque_shell(RectF::new(10.0, 10.0, 300.0, 180.0));
        *win.frame.write() = b.build();
        win.last_rgn_rects = Some(vec![PhysicalRect::new(10, 10, 300, 180)]);
        win.visible = false;

        win.hide();
        assert!(!win.visible);
        assert!(win.last_rgn_rects.is_none());
        assert!(win.current_frame().opaque_shells().is_empty());
        assert!(win.current_frame().nodes().is_empty());
        // SAFETY: `win.hwnd` is a live HWND owned by `win`.
        assert!(!unsafe { IsWindowVisible(win.hwnd).as_bool() });

        drop(win);
        let _ = std::fs::remove_dir_all(&tmp_dir);
        Ok(())
    }
}
