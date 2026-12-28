use std::cell::RefCell;

use aurora_core::Color;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Geometry, ID2D1GeometrySink, ID2D1LinearGradientBrush,
    ID2D1PathGeometry, ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_METRICS};

pub use crate::layout_frame::RectF;
use crate::{FontFamily, GpuContext, PaintCache, TextAlign};

enum PaintCacheSlot<'a> {
    Borrowed(&'a mut PaintCache),
    Owned(PaintCache),
}

impl PaintCacheSlot<'_> {
    fn as_mut(&mut self) -> &mut PaintCache {
        match self {
            Self::Borrowed(c) => c,
            Self::Owned(c) => c,
        }
    }
}

/// High-craft Direct2D 1.3 + DirectWrite hardware painter for Aurora v9.0 Pure Native surfaces.
/// Reuses a single mutable `ID2D1SolidColorBrush` (`SetColor`, zero per-draw COM allocations)
/// and bounded LRU gradient (64) / path-geometry (128) caches via `PaintCache`.
pub struct Painter<'a> {
    pub dc: &'a ID2D1DeviceContext,
    pub gpu: &'a GpuContext,
    cache: RefCell<PaintCacheSlot<'a>>,
    clip_masks: RefCell<Vec<Option<ID2D1Geometry>>>,
}

impl<'a> Painter<'a> {
    /// Creates a painter with a frame-local `PaintCache` (backward-compatible with `aurora-setup`
    /// and `aurora-app`, still giving zero-alloc solid brush reuse within the frame).
    pub fn new(dc: &'a ID2D1DeviceContext, gpu: &'a GpuContext) -> Self {
        // SAFETY: `dc` is a valid Direct2D device context with active draw state.
        unsafe {
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        Self {
            dc,
            gpu,
            cache: RefCell::new(PaintCacheSlot::Owned(PaintCache::new())),
            clip_masks: RefCell::new(Vec::new()),
        }
    }

    /// Creates a painter borrowing a persistent surface-level `PaintCache` across frames.
    pub fn with_cache(
        dc: &'a ID2D1DeviceContext,
        gpu: &'a GpuContext,
        cache: &'a mut PaintCache,
    ) -> Self {
        // SAFETY: `dc` is a valid Direct2D device context.
        unsafe {
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        Self {
            dc,
            gpu,
            cache: RefCell::new(PaintCacheSlot::Borrowed(cache)),
            clip_masks: RefCell::new(Vec::new()),
        }
    }

    pub(crate) fn solid_brush(&self, color: Color) -> Option<ID2D1SolidColorBrush> {
        let mut slot = self.cache.try_borrow_mut().ok()?;
        slot.as_mut().solid_brush(self.dc, color)
    }

    pub(crate) fn linear_gradient(
        &self,
        start: (f32, f32),
        end: (f32, f32),
        stops: &[(f32, Color)],
    ) -> Option<ID2D1LinearGradientBrush> {
        let mut slot = self.cache.try_borrow_mut().ok()?;
        slot.as_mut()
            .linear_gradient_brush(self.dc, start, end, stops)
    }

    pub(crate) fn radial_gradient(
        &self,
        center: (f32, f32),
        rx: f32,
        ry: f32,
        stops: &[(f32, Color)],
    ) -> Option<ID2D1RadialGradientBrush> {
        let mut slot = self.cache.try_borrow_mut().ok()?;
        slot.as_mut()
            .radial_gradient_brush(self.dc, center, rx, ry, stops)
    }

    pub fn cached_path_geometry<F>(&self, key: u64, build: F) -> Option<ID2D1PathGeometry>
    where
        F: FnOnce(&ID2D1GeometrySink),
    {
        let mut slot = self.cache.try_borrow_mut().ok()?;
        slot.as_mut()
            .path_geometry(&self.gpu.d2d_factory, key, build)
    }

    pub fn fill_rect(&self, r: RectF, color: Color) {
        if color.a <= 0.001 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        if let Some(b) = self.solid_brush(color) {
            // SAFETY: `dc` and `b` are valid Direct2D COM interfaces on the same device context.
            unsafe {
                self.dc.FillRectangle(&r.to_d2d(), &b);
            }
        }
    }

    pub fn fill_rounded_rect(&self, r: RectF, radius: f32, color: Color) {
        if color.a <= 0.001 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        if let Some(b) = self.solid_brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: r.to_d2d(),
                radiusX: rad,
                radiusY: rad,
            };
            // SAFETY: `dc` and `b` are valid COM interfaces.
            unsafe {
                self.dc.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    pub fn stroke_rounded_rect(
        &self,
        r: RectF,
        radius: f32,
        color: Color,
        width: f32,
        dashed: bool,
    ) {
        if color.a <= 0.001 || r.w <= 0.0 || r.h <= 0.0 || width <= 0.0 {
            return;
        }
        let half = width * 0.5;
        let inset = r.inset(half, half);
        let rad = (radius - half)
            .min(inset.w * 0.5)
            .min(inset.h * 0.5)
            .max(0.0);
        if let Some(b) = self.solid_brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: inset.to_d2d(),
                radiusX: rad,
                radiusY: rad,
            };
            // SAFETY: `dc`, `b`, and optional `dashed_stroke` are valid Direct2D COM interfaces.
            unsafe {
                let style = if dashed {
                    Some(&self.gpu.dashed_stroke)
                } else {
                    None
                };
                self.dc.DrawRoundedRectangle(&rr, &b, width, style);
            }
        }
    }

    pub fn fill_linear_gradient_rounded(
        &self,
        r: RectF,
        radius: f32,
        c1: Color,
        c2: Color,
        vertical: bool,
    ) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let end = if vertical {
            (r.x, r.bottom())
        } else {
            (r.right(), r.y)
        };
        if let Some(brush) = self.linear_gradient((r.x, r.y), end, &[(0.0, c1), (1.0, c2)]) {
            let rr = D2D1_ROUNDED_RECT {
                rect: r.to_d2d(),
                radiusX: rad,
                radiusY: rad,
            };
            // SAFETY: `dc` and cached `brush` belong to the same device context.
            unsafe {
                self.dc.FillRoundedRectangle(&rr, &brush);
            }
        }
    }

    pub fn fill_radial_glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, center_color: Color) {
        if center_color.a <= 0.001 || rx <= 0.5 || ry <= 0.5 {
            return;
        }
        if let Some(brush) = self.radial_gradient(
            (cx, cy),
            rx,
            ry,
            &[(0.0, center_color), (1.0, center_color.with_alpha(0.0))],
        ) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: rx,
                radiusY: ry,
            };
            // SAFETY: `dc` and cached `brush` are valid Direct2D COM interfaces.
            unsafe {
                self.dc.FillEllipse(&ell, &brush);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Color) {
        if color.a <= 0.001 || r <= 0.0 {
            return;
        }
        if let Some(b) = self.solid_brush(color) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            // SAFETY: `dc` and `b` are valid Direct2D COM interfaces.
            unsafe {
                self.dc.FillEllipse(&ell, &b);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, color: Color, width: f32, dashed: bool) {
        if color.a <= 0.001 || r <= 0.0 || width <= 0.0 {
            return;
        }
        if let Some(b) = self.solid_brush(color) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            // SAFETY: `dc`, `b`, and optional stroke style are valid Direct2D COM interfaces.
            unsafe {
                let style = if dashed {
                    Some(&self.gpu.dashed_stroke)
                } else {
                    None
                };
                self.dc.DrawEllipse(&ell, &b, width, style);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Color,
        width: f32,
        dashed: bool,
    ) {
        if color.a <= 0.001 || width <= 0.0 {
            return;
        }
        if let Some(b) = self.solid_brush(color) {
            // SAFETY: `dc`, `b`, and factory stroke styles are valid Direct2D COM interfaces.
            unsafe {
                let style = if dashed {
                    Some(&self.gpu.dashed_stroke)
                } else {
                    Some(&self.gpu.round_stroke)
                };
                self.dc.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &b,
                    width,
                    style,
                );
            }
        }
    }

    pub fn push_clip(&self, r: RectF) {
        // SAFETY: Caller pairs `push_clip` with `pop_clip` inside an active `BeginDraw` scope.
        unsafe {
            self.dc
                .PushAxisAlignedClip(&r.to_d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        // SAFETY: Balances a prior `push_clip` call.
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }

    pub fn push_rounded_clip(&self, r: RectF, radius: f32) -> bool {
        let rad = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let rr = D2D1_ROUNDED_RECT {
            rect: r.to_d2d(),
            radiusX: rad,
            radiusY: rad,
        };
        // SAFETY: `d2d_factory` creates a valid rounded-rect geometry mask kept alive inside
        // `self.clip_masks` until `pop_rounded_clip()` releases it cleanly after `PopLayer()`.
        let mask: ID2D1Geometry = unsafe {
            let Ok(geo) = self.gpu.d2d_factory.CreateRoundedRectangleGeometry(&rr) else {
                return false;
            };
            geo.into()
        };
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: r.to_d2d(),
            geometricMask: std::mem::ManuallyDrop::new(Some(mask)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        // SAFETY: `dc` is in an active draw scope and `params` holds a live `geometricMask`.
        unsafe {
            self.dc.PushLayer(&params, None);
        }
        let retained = std::mem::ManuallyDrop::into_inner(params.geometricMask);
        if let Ok(mut stack) = self.clip_masks.try_borrow_mut() {
            stack.push(retained);
        }
        true
    }

    pub fn pop_rounded_clip(&self) {
        // SAFETY: Balances a prior `push_rounded_clip` returning `true`.
        unsafe {
            self.dc.PopLayer();
        }
        if let Ok(mut stack) = self.clip_masks.try_borrow_mut() {
            let _ = stack.pop();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &self,
        text: &str,
        r: RectF,
        size: f32,
        weight: u16,
        color: Color,
        family: FontFamily,
        align: TextAlign,
        v_center: bool,
        wrap: bool,
    ) {
        if text.is_empty() || color.a <= 0.001 || r.w <= 1.0 || r.h <= 1.0 {
            return;
        }
        let Ok(fmt) = self
            .gpu
            .text_format(family, size, weight, align, v_center, wrap)
        else {
            return;
        };
        let Some(brush) = self.solid_brush(color) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: `wide`, `fmt`, and `brush` are valid for the duration of `DrawText`.
        unsafe {
            self.dc.DrawText(
                &wide,
                &fmt,
                &r.to_d2d(),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn measure_text_width(
        &self,
        text: &str,
        size: f32,
        weight: u16,
        family: FontFamily,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let Ok(fmt) = self
            .gpu
            .text_format(family, size, weight, TextAlign::Left, false, false)
        else {
            return text.chars().count() as f32 * size * 0.56;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: `dwrite_factory`, `wide`, and `fmt` are valid; `metrics` is stack-allocated.
        unsafe {
            let Ok(layout) = self
                .gpu
                .dwrite_factory
                .CreateTextLayout(&wide, &fmt, 2000.0, 200.0)
            else {
                return text.chars().count() as f32 * size * 0.56;
            };
            let mut metrics = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.widthIncludingTrailingWhitespace.ceil()
            } else {
                text.chars().count() as f32 * size * 0.56
            }
        }
    }

    /// Draws an already-resident GPU `ID2D1Bitmap1` (e.g. from `IconAtlas`) with optional rounding.
    pub fn draw_bitmap(&self, bmp: &ID2D1Bitmap1, r: RectF, radius: f32, opacity: f32) {
        if opacity <= 0.001 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let clipped = if radius > 0.5 {
            self.push_rounded_clip(r, radius)
        } else {
            false
        };
        // SAFETY: `dc` and `bmp` belong to the same Direct2D device.
        unsafe {
            ID2D1RenderTarget::DrawBitmap(
                self.dc,
                bmp,
                Some(&r.to_d2d()),
                opacity.clamp(0.0, 1.0),
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        if clipped {
            self.pop_rounded_clip();
        }
    }

    /// Legacy icon-draw helper preserved for compatibility; v9 surfaces should use `IconAtlas`.
    pub fn draw_cached_icon(&self, icon_key: &str, r: RectF, radius: f32) -> bool {
        let Some(bmp) = self.gpu.create_bitmap_for_key(self.dc, icon_key) else {
            return false;
        };
        self.draw_bitmap(&bmp, r, radius, 1.0);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_f_geometry_and_inset_helpers_work_accurately() {
        let r = RectF::new(10.0, 20.0, 100.0, 50.0);
        assert_eq!(r.right(), 110.0);
        assert_eq!(r.bottom(), 70.0);
        assert_eq!(r.center_x(), 60.0);
        assert_eq!(r.center_y(), 45.0);
        assert!(r.contains(10.0, 20.0));
        assert!(r.contains(110.0, 70.0));
        assert!(!r.contains(9.9, 20.0));

        let inset = r.inset(5.0, 10.0);
        assert_eq!(inset.x, 15.0);
        assert_eq!(inset.y, 30.0);
        assert_eq!(inset.w, 90.0);
        assert_eq!(inset.h, 30.0);

        let clamped = r.inset(80.0, 40.0);
        assert_eq!(clamped.w, 0.0);
        assert_eq!(clamped.h, 0.0);
    }
}
