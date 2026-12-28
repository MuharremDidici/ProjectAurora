use anyhow::{Context, Result};
use aurora_core::{Color, PhysicalRect};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_PRIMITIVE_BLEND_COPY, D2D1_PRIMITIVE_BLEND_SOURCE_OVER,
};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionClip, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_PRESENT_PARAMETERS, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

pub use crate::dirty_region::{apply_dwm_acrylic_backdrop, DirtyRegion, MAX_DIRTY_RECTS};
use crate::{is_device_lost_error, is_device_lost_hresult, GpuContext, PaintCache};

/// Outcome of a revision-gated `Present1` submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentOutcome {
    /// Frame was presented to DXGI/DWM.
    Presented,
    /// Surface revision was unchanged with zero dirty rects; `Present1` was skipped completely.
    SkippedUnchanged,
    /// `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED`, or `DXGI_ERROR_DEVICE_RESET`
    /// occurred; caller should run `gpu.recover_device()` and `surface.recreate_after_device_loss()`.
    DeviceLost,
}

/// Hardware-accelerated DirectComposition + Direct2D 1.3 transparent surface bound to one HWND.
/// Supports tight dynamic swapchain bounds, multi-rect dirty `Present1` (up to 8 dirty rects),
/// revision-gated `Present1` skipping, zero-alloc `PaintCache`, and device-loss recovery.
pub struct CompositionSurface {
    pub hwnd: HWND,
    pub paint_cache: PaintCache,
    target_bitmap: Option<ID2D1Bitmap1>,
    pub d2d_dc: ID2D1DeviceContext,
    dcomp_visual: IDCompositionVisual,
    dcomp_target: IDCompositionTarget,
    swap_chain: IDXGISwapChain1,
    width_px: u32,
    height_px: u32,
    dpi: f32,
    presented_once: bool,
    last_revision: Option<u64>,
    device_generation: u64,
    dirty: DirtyRegion,
}

/// Canonical v9 alias for `CompositionSurface`.
pub type DCompSurface = CompositionSurface;

impl CompositionSurface {
    pub fn new(
        gpu: &GpuContext,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi: f32,
    ) -> Result<Self> {
        let w = width_px.max(2);
        let h = height_px.max(2);
        let (d2d_dc, swap_chain, dcomp_target, dcomp_visual) =
            create_surface_com_objects(gpu, hwnd, w, h)?;

        let mut surface = Self {
            hwnd,
            d2d_dc,
            paint_cache: PaintCache::new(),
            swap_chain,
            dcomp_target,
            dcomp_visual,
            target_bitmap: None,
            width_px: w,
            height_px: h,
            dpi: dpi.max(96.0),
            presented_once: false,
            last_revision: None,
            device_generation: gpu.device_generation(),
            dirty: DirtyRegion::full_dirty(),
        };
        surface.bind_backbuffer()?;
        Ok(surface)
    }

    pub fn size_px(&self) -> (u32, u32) {
        (self.width_px, self.height_px)
    }

    pub fn dpi(&self) -> f32 {
        self.dpi
    }

    pub fn last_revision(&self) -> Option<u64> {
        self.last_revision
    }

    pub fn dirty_region(&self) -> &DirtyRegion {
        &self.dirty
    }

    pub fn invalidate_rect_px(&mut self, rect: PhysicalRect) {
        self.dirty.add_rect(rect, self.width_px, self.height_px);
    }

    pub fn invalidate_full(&mut self) {
        self.dirty.mark_full();
    }

    /// Returns `true` when `revision` is already presented and no dirty rects were queued.
    pub fn should_skip_revision(&self, revision: u64) -> bool {
        self.presented_once && self.last_revision == Some(revision) && self.dirty.is_empty()
    }

    pub fn needs_device_recovery(&self, gpu: &GpuContext) -> bool {
        self.device_generation != gpu.device_generation()
    }

    /// Rebuilds D2D context, DXGI swapchain, and DirectComposition bindings after `gpu.recover_device()`.
    pub fn recreate_after_device_loss(&mut self, gpu: &GpuContext) -> Result<()> {
        self.paint_cache.clear();
        self.target_bitmap = None;
        let (d2d_dc, swap_chain, dcomp_target, dcomp_visual) =
            create_surface_com_objects(gpu, self.hwnd, self.width_px, self.height_px)?;
        self.d2d_dc = d2d_dc;
        self.swap_chain = swap_chain;
        self.dcomp_target = dcomp_target;
        self.dcomp_visual = dcomp_visual;
        self.presented_once = false;
        self.last_revision = None;
        self.device_generation = gpu.device_generation();
        self.dirty.mark_full();
        self.bind_backbuffer()?;
        Ok(())
    }

    pub fn set_dpi(&mut self, dpi: f32) {
        let next = dpi.max(96.0);
        if (next - self.dpi).abs() > 0.5 {
            self.dpi = next;
            self.dirty.mark_full();
            self.last_revision = None;
            // SAFETY: `d2d_dc` is a valid Direct2D device context.
            unsafe {
                self.d2d_dc.SetDpi(self.dpi, self.dpi);
            }
        }
    }

    /// Dynamically resizes the DXGI swapchain to exact visible bounds (`new_w_px x new_h_px`),
    /// rebuilding the composition swapchain cleanly if `ResizeBuffers` cannot resize in place.
    pub fn resize(&mut self, gpu: &GpuContext, new_w_px: u32, new_h_px: u32) -> Result<bool> {
        let w = new_w_px.max(2);
        let h = new_h_px.max(2);
        if w == self.width_px && h == self.height_px && self.target_bitmap.is_some() {
            return Ok(false);
        }
        // Always invalidate presentation state up front so a resize never skips the next frame.
        self.presented_once = false;
        self.last_revision = None;
        self.dirty.mark_full();

        // SAFETY: Detaching the D2D target bitmap (`SetTarget(None)`), dropping our owned
        // `ID2D1Bitmap1` reference, and clearing/flushing the D3D11 immediate context guarantees
        // zero outstanding backbuffer references before `IDXGISwapChain::ResizeBuffers`.
        unsafe {
            self.d2d_dc.SetTarget(None);
            self.target_bitmap = None;
            gpu.d3d_ctx.ClearState();
            gpu.d3d_ctx.Flush();
            let resized = self.swap_chain.ResizeBuffers(
                0,
                w,
                h,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            );
            if resized.is_err() {
                let desc = swapchain_desc(w, h);
                let new_sc = gpu
                    .dxgi_factory
                    .CreateSwapChainForComposition(&gpu.dxgi_device, &desc, None)
                    .context("Fallback CreateSwapChainForComposition failed")?;
                self.dcomp_visual.SetContent(&new_sc)?;
                self.swap_chain = new_sc;
            } else {
                // Re-assert swapchain content binding so DirectComposition refreshes bounds.
                self.dcomp_visual.SetContent(&self.swap_chain)?;
            }
            // Ensure no stale clip rect can ever confine the visual to its initial size.
            let _ = self.dcomp_visual.SetClip(None::<&IDCompositionClip>);
            self.width_px = w;
            self.height_px = h;
            self.bind_backbuffer()?;
            gpu.dcomp_device.Commit()?;
        }
        Ok(true)
    }

    /// Dynamically resizes the DXGI swapchain to exact visible bounds, recreating on failure.
    pub fn ensure_size(&mut self, gpu: &GpuContext, width_px: u32, height_px: u32) -> Result<bool> {
        self.resize(gpu, width_px, height_px)
    }

    fn bind_backbuffer(&mut self) -> Result<()> {
        // SAFETY: `GetBuffer(0)` retrieves the DXGI swapchain backbuffer surface; `CreateBitmapFromDxgiSurface`
        // wraps it as a premultiplied Direct2D render target matching our DPI.
        unsafe {
            let dxgi_surface: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = self
                .d2d_dc
                .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))?;
            self.d2d_dc.SetTarget(&bmp);
            self.d2d_dc.SetDpi(self.dpi, self.dpi);
            self.d2d_dc.SetTransform(&Matrix3x2::identity());
            self.target_bitmap = Some(bmp);
            Ok(())
        }
    }

    /// Starts a full transparent frame (preserved for `aurora-setup` and `aurora-app`).
    pub fn begin_frame(&self) {
        // SAFETY: `d2d_dc` has a valid bound backbuffer target bitmap.
        unsafe {
            self.d2d_dc.BeginDraw();
            self.d2d_dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    /// Starts a frame using multi-rect partial clear when `presented_once` is true and `dirty`
    /// contains 1..=8 sub-rects (clearing ONLY those regions via `D2D1_PRIMITIVE_BLEND_COPY`).
    pub fn begin_frame_dirty(&mut self, dirty: &DirtyRegion) -> bool {
        let partial = self.presented_once && !dirty.is_full() && !dirty.rects().is_empty();
        // SAFETY: `d2d_dc` has a valid bound target bitmap; `BeginDraw` pairs with `EndDraw`.
        unsafe {
            self.d2d_dc.BeginDraw();
        }
        if !partial {
            // SAFETY: Full surface transparent clear inside an active `BeginDraw` scope.
            unsafe {
                self.d2d_dc.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));
            }
            return false;
        }

        let scale = (self.dpi / 96.0).max(0.5);
        let clear_brush = self
            .paint_cache
            .solid_brush(&self.d2d_dc, Color::TRANSPARENT);
        for &r in dirty.rects().iter().take(MAX_DIRTY_RECTS) {
            let dip_rect = D2D_RECT_F {
                left: r.x as f32 / scale,
                top: r.y as f32 / scale,
                right: r.right() as f32 / scale,
                bottom: r.bottom() as f32 / scale,
            };
            // SAFETY: Axis-aligned clip + `D2D1_PRIMITIVE_BLEND_COPY` overwrites exact alpha/RGB
            // inside `dip_rect` with transparent `(0, 0, 0, 0)` without disturbing untouched pixels.
            unsafe {
                self.d2d_dc
                    .PushAxisAlignedClip(&dip_rect, D2D1_ANTIALIAS_MODE_ALIASED);
                self.d2d_dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
                if let Some(ref brush) = clear_brush {
                    self.d2d_dc.FillRectangle(&dip_rect, brush);
                } else {
                    self.d2d_dc.Clear(Some(&D2D1_COLOR_F {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }));
                }
                self.d2d_dc
                    .SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
                self.d2d_dc.PopAxisAlignedClip();
            }
        }
        true
    }

    /// Finishes and presents a frame (legacy single-dirty-rect signature preserved verbatim).
    pub fn end_frame_and_present(
        &mut self,
        gpu: &GpuContext,
        dirty_px: Option<PhysicalRect>,
    ) -> Result<()> {
        let mut region = DirtyRegion::new();
        match dirty_px {
            Some(r) => region.add_rect(r, self.width_px, self.height_px),
            None => region.mark_full(),
        }
        let next_rev = self.last_revision.unwrap_or(0).wrapping_add(1);
        let _ = self.end_frame_and_present_dirty(gpu, next_rev, &region)?;
        Ok(())
    }

    /// Ends the Direct2D draw batch and presents up to 8 dirty rects via `IDXGISwapChain1::Present1`,
    /// detecting `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED`, and `DXGI_ERROR_DEVICE_RESET`.
    pub fn end_frame_and_present_dirty(
        &mut self,
        gpu: &GpuContext,
        revision: u64,
        dirty: &DirtyRegion,
    ) -> Result<PresentOutcome> {
        // SAFETY: Balances `BeginDraw`; checks device-loss HRESULTs cleanly without panicking.
        let end_res = unsafe { self.d2d_dc.EndDraw(None, None) };
        if let Err(err) = end_res {
            if is_device_lost_error(&err) {
                return Ok(PresentOutcome::DeviceLost);
            }
            return Err(err.into());
        }

        if self.presented_once && !dirty.is_full() && !dirty.rects().is_empty() {
            let mut win_rects = [RECT::default(); MAX_DIRTY_RECTS];
            let mut count = 0usize;
            for &d in dirty.rects().iter().take(MAX_DIRTY_RECTS) {
                let rc = RECT {
                    left: d.x.clamp(0, self.width_px as i32),
                    top: d.y.clamp(0, self.height_px as i32),
                    right: d.right().clamp(0, self.width_px as i32),
                    bottom: d.bottom().clamp(0, self.height_px as i32),
                };
                if rc.right > rc.left && rc.bottom > rc.top {
                    win_rects[count] = rc;
                    count += 1;
                }
            }
            if count > 0 {
                let params = DXGI_PRESENT_PARAMETERS {
                    DirtyRectsCount: count as u32,
                    pDirtyRects: win_rects.as_mut_ptr(),
                    pScrollRect: std::ptr::null_mut(),
                    pScrollOffset: std::ptr::null_mut(),
                };
                // SAFETY: `win_rects` stays live on the stack for the duration of `Present1`
                // with `DirtyRectsCount <= MAX_DIRTY_RECTS`.
                let hr = unsafe { self.swap_chain.Present1(1, DXGI_PRESENT(0), &params) };
                if is_device_lost_hresult(hr) {
                    return Ok(PresentOutcome::DeviceLost);
                }
                hr.ok()?;
                self.last_revision = Some(revision);
                self.dirty.clear();
                return Ok(PresentOutcome::Presented);
            }
        }

        // SAFETY: Standard full-frame DXGI flip-sequential present.
        let hr = unsafe { self.swap_chain.Present(1, DXGI_PRESENT(0)) };
        if is_device_lost_hresult(hr) {
            return Ok(PresentOutcome::DeviceLost);
        }
        hr.ok()?;
        if !self.presented_once {
            // SAFETY: Commits the DirectComposition visual tree on first presentation.
            let _ = unsafe { gpu.dcomp_device.Commit() };
            self.presented_once = true;
        }
        self.last_revision = Some(revision);
        self.dirty.clear();
        Ok(PresentOutcome::Presented)
    }

    /// Revision-gated convenience helper: skips `BeginDraw` / `EndDraw` / `Present1` completely
    /// when `revision` is unchanged and no dirty rects were recorded.
    pub fn present_if_changed<F>(
        &mut self,
        gpu: &GpuContext,
        revision: u64,
        draw: F,
    ) -> Result<PresentOutcome>
    where
        F: FnOnce(&ID2D1DeviceContext, &mut PaintCache, bool),
    {
        if self.should_skip_revision(revision) {
            return Ok(PresentOutcome::SkippedUnchanged);
        }
        if self.target_bitmap.is_none() {
            self.bind_backbuffer()?;
        }
        let dirty = if self.dirty.is_empty() {
            DirtyRegion::full_dirty()
        } else {
            self.dirty.clone()
        };
        let is_partial = self.begin_frame_dirty(&dirty);
        draw(&self.d2d_dc, &mut self.paint_cache, is_partial);
        self.end_frame_and_present_dirty(gpu, revision, &dirty)
    }
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;

fn swapchain_desc(w: u32, h: u32) -> DXGI_SWAP_CHAIN_DESC1 {
    DXGI_SWAP_CHAIN_DESC1 {
        Width: w,
        Height: h,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
        Flags: 0,
    }
}

fn create_surface_com_objects(
    gpu: &GpuContext,
    hwnd: HWND,
    w: u32,
    h: u32,
) -> Result<(
    ID2D1DeviceContext,
    IDXGISwapChain1,
    IDCompositionTarget,
    IDCompositionVisual,
)> {
    let desc = swapchain_desc(w, h);
    // SAFETY: `gpu` holds live D2D, DXGI, and DirectComposition devices; `hwnd` is a valid Win32
    // window handle owned by the caller.
    unsafe {
        let d2d_dc = gpu
            .d2d_device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let swap_chain = gpu
            .dxgi_factory
            .CreateSwapChainForComposition(&gpu.dxgi_device, &desc, None)
            .context("CreateSwapChainForComposition failed")?;
        let dcomp_target = gpu.dcomp_device.CreateTargetForHwnd(hwnd, true)?;
        let dcomp_visual = gpu.dcomp_device.CreateVisual()?;
        dcomp_visual.SetContent(&swap_chain)?;
        dcomp_target.SetRoot(&dcomp_visual)?;
        gpu.dcomp_device.Commit()?;
        Ok((d2d_dc, swap_chain, dcomp_target, dcomp_visual))
    }
}
