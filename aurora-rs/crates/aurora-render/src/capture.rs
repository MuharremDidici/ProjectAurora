use std::path::Path;

use anyhow::Result;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_MAP_OPTIONS_READ,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::{GpuContext, PaintCache, Painter};

/// RAII guard ensuring `ID2D1Bitmap1::Unmap()` always runs even on early error returns.
struct BitmapMapGuard<'a> {
    bmp: &'a ID2D1Bitmap1,
}

impl Drop for BitmapMapGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.bmp` was mapped successfully via `ID2D1Bitmap1::Map` and stays alive
        // until `BitmapMapGuard` drops.
        unsafe {
            let _ = self.bmp.Unmap();
        }
    }
}

/// Renders an offscreen Direct2D GPU frame into an un-premultiplied `image::RgbaImage`.
pub fn render_offscreen_rgba<F>(
    gpu: &GpuContext,
    width: u32,
    height: u32,
    dpi: f32,
    draw_fn: F,
) -> Result<image::RgbaImage>
where
    F: FnOnce(&Painter<'_>, f32, f32),
{
    let w = width.max(1);
    let h = height.max(1);
    let eff_dpi = dpi.max(96.0);

    // SAFETY: `gpu.d2d_device` is a valid Direct2D 1.3 device; target and staging bitmaps are
    // owned COM smart pointers released deterministically at scope exit.
    let (dc, gpu_bmp, cpu_bmp) = unsafe {
        let dc = gpu
            .d2d_device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        dc.SetDpi(eff_dpi, eff_dpi);

        let target_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: eff_dpi,
            dpiY: eff_dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let gpu_bmp = dc.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            None,
            0,
            &target_props,
        )?;
        dc.SetTarget(&gpu_bmp);

        let cpu_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: eff_dpi,
            dpiY: eff_dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let cpu_bmp = dc.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            None,
            0,
            &cpu_props,
        )?;
        (dc, gpu_bmp, cpu_bmp)
    };

    let scale = eff_dpi / 96.0;
    let dip_w = w as f32 / scale;
    let dip_h = h as f32 / scale;

    let mut cache = PaintCache::new();
    // SAFETY: `dc` has `gpu_bmp` bound as its render target; `BeginDraw` / `EndDraw` wrap the
    // caller's drawing commands cleanly.
    unsafe {
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
    }
    {
        let painter = Painter::with_cache(&dc, gpu, &mut cache);
        draw_fn(&painter, dip_w, dip_h);
    }
    // SAFETY: Matches `BeginDraw` above and flushes the GPU bitmap before CPU staging copy.
    let mapped = unsafe {
        dc.EndDraw(None, None)?;
        dc.SetTarget(None);
        cpu_bmp.CopyFromBitmap(None, &gpu_bmp, None)?;
        cpu_bmp.Map(D2D1_MAP_OPTIONS_READ)?
    };
    let _unmap_guard = BitmapMapGuard { bmp: &cpu_bmp };

    let mut rgba = vec![0u8; (w as usize).saturating_mul(h as usize).saturating_mul(4)];
    let pitch = mapped.pitch as usize;
    let row_bytes = (w as usize).saturating_mul(4);
    let total_src = pitch.saturating_mul(h as usize);

    // SAFETY: `mapped.bits` is valid for `pitch * h` bytes while `_unmap_guard` holds the map.
    let src_slice = unsafe { std::slice::from_raw_parts(mapped.bits, total_src) };
    for y in 0..(h as usize) {
        let row_start = y * pitch;
        if row_start + row_bytes > src_slice.len() {
            break;
        }
        let row = &src_slice[row_start..row_start + row_bytes];
        for x in 0..(w as usize) {
            let b = row[x * 4];
            let g = row[x * 4 + 1];
            let r = row[x * 4 + 2];
            let a = row[x * 4 + 3];
            let (ur, ug, ub) = if a > 0 && a < 255 {
                let af = a as f32 / 255.0;
                (
                    ((r as f32 / af).min(255.0)) as u8,
                    ((g as f32 / af).min(255.0)) as u8,
                    ((b as f32 / af).min(255.0)) as u8,
                )
            } else {
                (r, g, b)
            };
            let dst = (y * (w as usize) + x) * 4;
            rgba[dst] = ur;
            rgba[dst + 1] = ug;
            rgba[dst + 2] = ub;
            rgba[dst + 3] = a;
        }
    }

    image::RgbaImage::from_raw(w, h, rgba)
        .ok_or_else(|| anyhow::anyhow!("Invalid RGBA buffer dimensions"))
}

/// Headless GPU Direct2D offscreen PNG renderer for automated pixel-by-pixel verification!
pub fn render_offscreen_to_png<F>(
    gpu: &GpuContext,
    width: u32,
    height: u32,
    dpi: f32,
    out_path: &Path,
    draw_fn: F,
) -> Result<()>
where
    F: FnOnce(&Painter<'_>, f32, f32),
{
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let img = render_offscreen_rgba(gpu, width, height, dpi, draw_fn)?;
    img.save(out_path)?;
    Ok(())
}
