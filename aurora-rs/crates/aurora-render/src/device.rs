use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use parking_lot::Mutex;
use windows::core::{HRESULT, HSTRING};
use windows::Win32::Foundation::D2DERR_RECREATE_TARGET;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1, ID2D1StrokeStyle,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1,
};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext};
use windows::Win32::Graphics::DirectComposition::IDCompositionDevice;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED,
    DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DRIVER_INTERNAL_ERROR,
};
use windows::Win32::Graphics::Imaging::IWICImagingFactory;

use crate::device_init::{create_device_stack, DeviceStack};

const MAX_FONT_FORMAT_CACHE: usize = 128;
const MAX_LEGACY_ICON_PIXELS: usize = 256;

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
}

/// Queries the active Windows user default locale (e.g. `"tr-TR"`, `"en-US"`) via
/// `GetUserDefaultLocaleName`, avoiding hardcoded locales. Falls back to `"en-US"`.
pub fn query_system_locale_name() -> String {
    const LOCALE_NAME_MAX_LENGTH: usize = 85;
    let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: `buf` is a stack-allocated UTF-16 buffer of exact length `LOCALE_NAME_MAX_LENGTH`,
    // matching the `GetUserDefaultLocaleName` contract in `winnls.h`.
    let written = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if written > 1 {
        let len = (written as usize).saturating_sub(1).min(buf.len());
        let name = String::from_utf16_lossy(&buf[..len]);
        if !name.trim().is_empty() {
            return name;
        }
    }
    "en-US".to_string()
}

/// Returns `true` if `hr` signals a recoverable Direct2D/DXGI device-loss or target-recreate error.
pub fn is_device_lost_hresult(hr: HRESULT) -> bool {
    hr == D2DERR_RECREATE_TARGET
        || hr == DXGI_ERROR_DEVICE_REMOVED
        || hr == DXGI_ERROR_DEVICE_RESET
        || hr == DXGI_ERROR_DEVICE_HUNG
        || hr == DXGI_ERROR_DRIVER_INTERNAL_ERROR
}

/// Returns `true` if a `windows_core::Error` represents a recoverable GPU device loss.
pub fn is_device_lost_error(err: &windows_core::Error) -> bool {
    is_device_lost_hresult(err.code())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFamily {
    Ui,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FontKey {
    family: FontFamily,
    size_tenths: u16,
    weight: u16,
    align: TextAlign,
    v_center: bool,
    wrap: bool,
}

#[derive(Debug, Clone)]
pub struct CachedPixelImage {
    pub width: u32,
    pub height: u32,
    pub bgra_premultiplied: Vec<u8>,
}

/// Single shared D3D11 + Direct2D 1.3 + DirectWrite + DirectComposition + WIC GPU context
/// across ALL monitors and ALL Aurora surfaces (zero Chromium/WebView2 overhead!).
///
/// Field declaration order enforces deterministic child-before-parent COM release on drop
/// (strokes & cached formats -> D2D/DComp devices -> factories -> DXGI -> D3D11 context/device).
pub struct GpuContext {
    font_cache: Mutex<HashMap<FontKey, IDWriteTextFormat>>,
    /// Legacy premultiplied BGRA pixel cache preserved for backward compatibility.
    icon_pixels: Mutex<HashMap<String, CachedPixelImage>>,
    pub round_stroke: ID2D1StrokeStyle,
    pub dashed_stroke: ID2D1StrokeStyle,
    pub d2d_device: ID2D1Device,
    pub d2d_factory: ID2D1Factory1,
    pub dcomp_device: IDCompositionDevice,
    pub dwrite_factory: IDWriteFactory,
    pub wic_factory: IWICImagingFactory,
    pub dxgi_factory: IDXGIFactory2,
    pub dxgi_device: IDXGIDevice,
    pub d3d_ctx: ID3D11DeviceContext,
    pub d3d_device: ID3D11Device,
    is_warp: bool,
    device_generation: AtomicU64,
    system_locale: String,
}

impl GpuContext {
    pub fn new() -> Result<Self> {
        Self::from_stack(create_device_stack(false)?)
    }

    /// Creates a software WARP GPU context (used for driver-loss fallback and headless testing).
    pub fn new_warp() -> Result<Self> {
        Self::from_stack(create_device_stack(true)?)
    }

    fn from_stack(stack: DeviceStack) -> Result<Self> {
        Ok(Self {
            d3d_device: stack.d3d_device,
            d3d_ctx: stack.d3d_ctx,
            dxgi_device: stack.dxgi_device,
            dxgi_factory: stack.dxgi_factory,
            d2d_factory: stack.d2d_factory,
            d2d_device: stack.d2d_device,
            dwrite_factory: stack.dwrite_factory,
            dcomp_device: stack.dcomp_device,
            wic_factory: stack.wic_factory,
            round_stroke: stack.round_stroke,
            dashed_stroke: stack.dashed_stroke,
            is_warp: stack.is_warp,
            device_generation: AtomicU64::new(1),
            system_locale: query_system_locale_name(),
            font_cache: Mutex::new(HashMap::new()),
            icon_pixels: Mutex::new(HashMap::new()),
        })
    }

    pub fn is_warp(&self) -> bool {
        self.is_warp
    }

    pub fn device_generation(&self) -> u64 {
        self.device_generation.load(Ordering::Acquire)
    }

    pub fn system_locale(&self) -> &str {
        &self.system_locale
    }

    /// Checks whether the underlying D3D11 device currently reports a removed/reset state.
    pub fn is_device_removed(&self) -> bool {
        // SAFETY: `GetDeviceRemovedReason` is a read-only COM query on the live `ID3D11Device`.
        let reason = unsafe { self.d3d_device.GetDeviceRemovedReason() };
        reason.is_err()
    }

    /// Recovers cleanly from `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED`, or
    /// `DXGI_ERROR_DEVICE_RESET` (sleep/resume or TDR driver reset) with automatic WARP fallback.
    /// Flushes cached COM objects and increments `device_generation()` so surfaces and GPU
    /// atlases know to rebind without leaking handles or leaving opaque frames.
    pub fn recover_device(&mut self) -> Result<u64> {
        self.font_cache.lock().clear();
        let next_stack = match create_device_stack(false) {
            Ok(stack) => stack,
            Err(_) => create_device_stack(true)
                .context("GPU device recovery failed on both hardware and WARP adapters")?,
        };
        self.d3d_device = next_stack.d3d_device;
        self.d3d_ctx = next_stack.d3d_ctx;
        self.dxgi_device = next_stack.dxgi_device;
        self.dxgi_factory = next_stack.dxgi_factory;
        self.d2d_factory = next_stack.d2d_factory;
        self.d2d_device = next_stack.d2d_device;
        self.dwrite_factory = next_stack.dwrite_factory;
        self.dcomp_device = next_stack.dcomp_device;
        self.wic_factory = next_stack.wic_factory;
        self.round_stroke = next_stack.round_stroke;
        self.dashed_stroke = next_stack.dashed_stroke;
        self.is_warp = next_stack.is_warp;
        self.system_locale = query_system_locale_name();

        let next_gen = self.device_generation.fetch_add(1, Ordering::AcqRel) + 1;
        Ok(next_gen)
    }

    pub fn text_format(
        &self,
        family: FontFamily,
        size_dip: f32,
        weight: u16,
        align: TextAlign,
        v_center: bool,
        wrap: bool,
    ) -> Result<IDWriteTextFormat> {
        let key = FontKey {
            family,
            size_tenths: (size_dip.clamp(6.0, 96.0) * 10.0).round() as u16,
            weight,
            align,
            v_center,
            wrap,
        };
        let mut cache = self.font_cache.lock();
        if let Some(fmt) = cache.get(&key) {
            return Ok(fmt.clone());
        }
        let family_name = match family {
            FontFamily::Ui => HSTRING::from("Segoe UI Variable Text"),
            FontFamily::Mono => HSTRING::from("Cascadia Mono"),
        };
        let locale = HSTRING::from(self.system_locale.as_str());
        // SAFETY: `dwrite_factory` is valid; `family_name` and `locale` are valid HSTRINGs.
        let fmt = unsafe {
            let fmt = self.dwrite_factory.CreateTextFormat(
                &family_name,
                None,
                DWRITE_FONT_WEIGHT(weight as i32),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size_dip.clamp(6.0, 96.0),
                &locale,
            )?;
            let ta = match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = fmt.SetTextAlignment(ta);
            let _ = fmt.SetParagraphAlignment(if v_center {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            if !wrap {
                let ellipsis = self.dwrite_factory.CreateEllipsisTrimmingSign(&fmt)?;
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trim, &ellipsis);
            }
            fmt
        };
        if cache.len() >= MAX_FONT_FORMAT_CACHE {
            cache.clear();
        }
        cache.insert(key, fmt.clone());
        Ok(fmt)
    }

    pub fn put_icon_pixels(
        &self,
        key: impl Into<String>,
        width: u32,
        height: u32,
        bgra_premultiplied: Vec<u8>,
    ) {
        let required = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if width == 0 || height == 0 || bgra_premultiplied.len() < required {
            return;
        }
        let mut map = self.icon_pixels.lock();
        if map.len() >= MAX_LEGACY_ICON_PIXELS {
            if let Some(evict_key) = map.keys().next().cloned() {
                map.remove(&evict_key);
            }
        }
        map.insert(
            key.into(),
            CachedPixelImage {
                width,
                height,
                bgra_premultiplied,
            },
        );
    }

    pub fn has_icon(&self, key: &str) -> bool {
        self.icon_pixels.lock().contains_key(key)
    }

    pub fn create_bitmap_for_key(
        &self,
        dc: &ID2D1DeviceContext,
        key: &str,
    ) -> Option<ID2D1Bitmap1> {
        let guard = self.icon_pixels.lock();
        let img = guard.get(key)?;
        let pitch = img.width.checked_mul(4)?;
        let required = (pitch as usize).checked_mul(img.height as usize)?;
        if img.bgra_premultiplied.len() < required {
            return None;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        // SAFETY: `img.bgra_premultiplied` has been verified to hold at least `pitch * height`
        // bytes of premultiplied BGRA8 data, valid for the synchronous `CreateBitmap` copy.
        unsafe {
            dc.CreateBitmap(
                D2D_SIZE_U {
                    width: img.width,
                    height: img.height,
                },
                Some(img.bgra_premultiplied.as_ptr().cast()),
                pitch,
                &props,
            )
            .ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_loss_locale_and_recovery_work() -> Result<()> {
        for hr in [
            D2DERR_RECREATE_TARGET,
            DXGI_ERROR_DEVICE_REMOVED,
            DXGI_ERROR_DEVICE_RESET,
            DXGI_ERROR_DEVICE_HUNG,
            DXGI_ERROR_DRIVER_INTERNAL_ERROR,
        ] {
            assert!(is_device_lost_hresult(hr));
        }
        assert!(!is_device_lost_hresult(HRESULT(0)));
        assert!(query_system_locale_name().len() >= 2);

        let mut gpu = GpuContext::new()?;
        assert_eq!(gpu.device_generation(), 1);
        assert!(!gpu.is_device_removed());
        assert_eq!(gpu.recover_device()?, 2);
        assert_eq!(gpu.device_generation(), 2);
        Ok(())
    }
}
