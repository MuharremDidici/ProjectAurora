//! Pure-Rust WinRT/COM `D2D1GaussianBlur` effect wrapper for `Windows.UI.Composition`.
//!
//! Exposes `IGraphicsEffect` + `IGraphicsEffectSource` + `IGraphicsEffectD2D1Interop` backed by
//! `CLSID_D2D1GaussianBlur` so `OpticalGlassHost` drives genuine hardware-accelerated Gaussian
//! blur (`0.0..=32.0 DIP`) over `HostBackdropBrush` with zero Win2D / C++ runtime dependencies.

use std::sync::OnceLock;

use aurora_core::Color;
use parking_lot::Mutex;
use windows::core::{h, implement, IUnknown, Interface, GUID, HSTRING, PCWSTR};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::Win32::Foundation::{E_INVALIDARG, HMODULE};
use windows::Win32::Graphics::Direct2D::Common::D2D1_BORDER_MODE_HARD;
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
    GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
};
use windows::UI::Composition::{
    CompositionBackdropBrush, CompositionBrush, CompositionEffectSourceParameter, Compositor,
};

/// Minimum standard deviation in DIPs above which a live GPU Gaussian blur effect graph is built.
/// Values `<= 0.25 DIP` bind an unblurred `HostBackdropBrush` for crystal-clear `0 DIP` glass.
pub const BLUR_EFFECT_THRESHOLD_DIP: f32 = 0.25;

/// Canonical source parameter name referenced by `CompositionEffectBrush::SetSourceParameter`.
const BLUR_SOURCE_PARAM_NAME: &windows::core::HSTRING = h!("Source");

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    name: Mutex<HSTRING>,
    blur_sigma: f32,
    optimization: u32,
    border_mode: u32,
    source: IGraphicsEffectSource,
}

impl GaussianBlurEffect {
    fn new(blur_sigma: f32, source: IGraphicsEffectSource) -> Self {
        let clamped = if blur_sigma.is_finite() {
            blur_sigma.clamp(0.0, 32.0)
        } else {
            0.0
        };
        Self {
            name: Mutex::new(HSTRING::from("AuroraBackdropBlur")),
            blur_sigma: clamped,
            optimization: D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32,
            border_mode: D2D1_BORDER_MODE_HARD.0 as u32,
            source,
        }
    }
}

impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> windows_core::Result<HSTRING> {
        Ok(self.name.lock().clone())
    }

    fn SetName(&self, name: &HSTRING) -> windows_core::Result<()> {
        *self.name.lock() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> windows_core::Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows_core::Result<()> {
        if name.is_null() || index.is_null() || mapping.is_null() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: `name` was verified non-null and points to a NUL-terminated UTF-16 string
        // supplied by the Windows.UI.Composition COM caller for the duration of this call.
        let prop_name = unsafe { name.to_string() }.unwrap_or_default();
        let prop_index = match prop_name.as_str() {
            "BlurAmount" | "StandardDeviation" => {
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32
            }
            "Optimization" => D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
            "BorderMode" => D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
            _ => return Err(E_INVALIDARG.into()),
        };
        // SAFETY: `index` and `mapping` were verified non-null writable COM out-pointers.
        unsafe {
            *index = prop_index;
            *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> windows_core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows_core::Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.blur_sigma)?.cast(),
            1 => PropertyValue::CreateUInt32(self.optimization)?.cast(),
            2 => PropertyValue::CreateUInt32(self.border_mode)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSource(&self, index: u32) -> windows_core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(E_INVALIDARG.into())
        }
    }

    fn GetSourceCount(&self) -> windows_core::Result<u32> {
        Ok(1)
    }
}

/// Constructs a WinRT `IGraphicsEffect` wrapping Direct2D `CLSID_D2D1GaussianBlur`
/// (`BorderMode::Hard`, `Optimization::Balanced`, source parameter `"Source"`).
pub fn create_gaussian_blur_effect(blur_sigma: f32) -> windows_core::Result<IGraphicsEffect> {
    let source_param = CompositionEffectSourceParameter::Create(BLUR_SOURCE_PARAM_NAME)?;
    let source: IGraphicsEffectSource = source_param.cast()?;
    Ok(GaussianBlurEffect::new(blur_sigma, source).into())
}

/// Builds a `CompositionBrush` for live desktop backdrop rendering:
/// - When `blur_sigma > 0.25 DIP`, builds a GPU `CompositionEffectBrush` executing
///   `CLSID_D2D1GaussianBlur(blur_sigma, BorderMode::Hard)` over `HostBackdropBrush`.
/// - When `blur_sigma <= 0.25 DIP` (or if the OS effect compiler declines the graph),
///   falls back cleanly to an unblurred `HostBackdropBrush`.
///
/// Returns `(brush, blur_effect_active)`.
pub(crate) fn build_live_backdrop_brush(
    compositor: &Compositor,
    blur_sigma: f32,
) -> windows_core::Result<(CompositionBrush, bool)> {
    let host_backdrop = compositor.CreateHostBackdropBrush()?;
    let sigma = if blur_sigma.is_finite() {
        blur_sigma.clamp(0.0, 32.0)
    } else {
        0.0
    };
    if sigma > BLUR_EFFECT_THRESHOLD_DIP {
        if let Ok(blurred) = build_blurred_effect_brush(compositor, &host_backdrop, sigma) {
            return Ok((blurred, true));
        }
    }
    Ok((host_backdrop.cast()?, false))
}

fn build_blurred_effect_brush(
    compositor: &Compositor,
    host_backdrop: &CompositionBackdropBrush,
    blur_sigma: f32,
) -> windows_core::Result<CompositionBrush> {
    let effect = create_gaussian_blur_effect(blur_sigma)?;
    let factory = compositor.CreateEffectFactory(&effect)?;
    let effect_brush = factory.CreateBrush()?;
    effect_brush.SetSourceParameter(BLUR_SOURCE_PARAM_NAME, host_backdrop)?;
    effect_brush.cast()
}

pub(crate) fn to_winrt_color(c: Color) -> windows::UI::Color {
    windows::UI::Color {
        A: (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        R: (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        G: (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        B: (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    }
}

#[repr(C)]
struct DispatcherQueueOptionsRaw {
    dw_size: u32,
    thread_type: i32,
    apartment_type: i32,
}

type CreateDispatcherQueueControllerFn = unsafe extern "system" fn(
    DispatcherQueueOptionsRaw,
    *mut *mut std::ffi::c_void,
) -> windows::core::HRESULT;

static CREATE_DISPATCHER_QUEUE_FN: OnceLock<Option<CreateDispatcherQueueControllerFn>> =
    OnceLock::new();

fn resolve_dispatcher_queue_fn() -> Option<CreateDispatcherQueueControllerFn> {
    *CREATE_DISPATCHER_QUEUE_FN.get_or_init(|| {
        // SAFETY: `LoadLibraryW` loads standard system DLL `CoreMessaging.dll` at most once per
        // process via `OnceLock` (zero repeated refcount leaks), and `GetProcAddress` resolves the
        // documented `CreateDispatcherQueueController` entry point matching `DispatcherQueueOptionsRaw`.
        unsafe {
            let module: HMODULE = LoadLibraryW(windows::core::w!("CoreMessaging.dll")).ok()?;
            let proc =
                GetProcAddress(module, windows::core::s!("CreateDispatcherQueueController"))?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                CreateDispatcherQueueControllerFn,
            >(proc))
        }
    })
}

pub(crate) fn ensure_thread_dispatcher_queue() -> Option<IUnknown> {
    let func = resolve_dispatcher_queue_fn()?;
    let opts = DispatcherQueueOptionsRaw {
        dw_size: std::mem::size_of::<DispatcherQueueOptionsRaw>() as u32,
        thread_type: 2,
        apartment_type: 0,
    };
    let mut raw_ctrl: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: `func` is the cached `CoreMessaging!CreateDispatcherQueueController` entry point;
    // `opts.dw_size` equals `size_of::<DispatcherQueueOptionsRaw>()` and `raw_ctrl` receives an
    // owned COM interface wrapped immediately into `IUnknown::from_raw`.
    let hr = unsafe { func(opts, &mut raw_ctrl) };
    if hr.is_ok() && !raw_ctrl.is_null() {
        // SAFETY: `CreateDispatcherQueueController` returned S_OK with a non-null owned COM ptr.
        Some(unsafe { IUnknown::from_raw(raw_ctrl) })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;

    #[test]
    fn gaussian_blur_effect_exposes_exact_d2d1_interop_contract() -> windows_core::Result<()> {
        let effect = create_gaussian_blur_effect(18.5)?;
        assert_eq!(effect.Name()?.to_string_lossy(), "AuroraBackdropBlur");
        effect.SetName(h!("CustomBlur"))?;
        assert_eq!(effect.Name()?.to_string_lossy(), "CustomBlur");

        let interop: IGraphicsEffectD2D1Interop = effect.cast()?;
        // SAFETY: `interop` is our live COM `GaussianBlurEffect` instance; all pointer args valid.
        unsafe {
            assert_eq!(interop.GetEffectId()?, CLSID_D2D1GaussianBlur);
            assert_eq!(interop.GetSourceCount()?, 1);
            assert!(interop.GetSource(0).is_ok());
            assert!(interop.GetSource(1).is_err());

            assert_eq!(interop.GetPropertyCount()?, 3);
            let p0 = interop.GetProperty(0)?;
            assert!((p0.GetSingle()? - 18.5).abs() < 1e-4);
            let p1 = interop.GetProperty(1)?;
            assert_eq!(
                p1.GetUInt32()?,
                D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32
            );
            let p2 = interop.GetProperty(2)?;
            assert_eq!(p2.GetUInt32()?, D2D1_BORDER_MODE_HARD.0 as u32);
            assert!(interop.GetProperty(3).is_err());

            let mut idx = 99u32;
            let mut mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING(0);
            interop.GetNamedPropertyMapping(w!("BlurAmount"), &mut idx, &mut mapping)?;
            assert_eq!(idx, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32);
            assert_eq!(mapping, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT);
            assert!(interop
                .GetNamedPropertyMapping(w!("UnknownProp"), &mut idx, &mut mapping)
                .is_err());
        }

        // Clamping out-of-range and non-finite blur sigmas safely
        let clamped_hi = create_gaussian_blur_effect(99.0)?;
        let interop_hi: IGraphicsEffectD2D1Interop = clamped_hi.cast()?;
        // SAFETY: Valid COM interop query on freshly built effect.
        let hi_val = unsafe { interop_hi.GetProperty(0)?.GetSingle()? };
        assert!((hi_val - 32.0).abs() < 1e-4);

        let clamped_nan = create_gaussian_blur_effect(f32::NAN)?;
        let interop_nan: IGraphicsEffectD2D1Interop = clamped_nan.cast()?;
        // SAFETY: Valid COM interop query on freshly built effect.
        let nan_val = unsafe { interop_nan.GetProperty(0)?.GetSingle()? };
        assert_eq!(nan_val, 0.0);
        Ok(())
    }
}
