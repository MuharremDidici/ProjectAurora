use anyhow::{Context, Result};
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Device, ID2D1Factory, ID2D1Factory1, ID2D1StrokeStyle,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM, D2D1_FACTORY_OPTIONS,
    D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_LINE_JOIN_ROUND, D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter, IDXGIDevice, IDXGIFactory2};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};

pub(crate) struct DeviceStack {
    pub d3d_device: ID3D11Device,
    pub d3d_ctx: ID3D11DeviceContext,
    pub dxgi_device: IDXGIDevice,
    pub dxgi_factory: IDXGIFactory2,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub dwrite_factory: IDWriteFactory,
    pub dcomp_device: IDCompositionDevice,
    pub wic_factory: IWICImagingFactory,
    pub round_stroke: ID2D1StrokeStyle,
    pub dashed_stroke: ID2D1StrokeStyle,
    pub is_warp: bool,
}

struct ThreadComMtaGuard(bool);

impl Drop for ThreadComMtaGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balances a successful `CoInitializeEx(COINIT_MULTITHREADED)` executed on
            // this exact thread during TLS initialization, strictly after stack COM objects drop.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

thread_local! {
    static THREAD_COM_MTA: ThreadComMtaGuard = {
        // SAFETY: Ensures this thread holds its own COM apartment reference before instantiating
        // WIC/COM objects. On an existing STA UI thread, `CoInitializeEx` returns
        // `RPC_E_CHANGED_MODE` without altering STA, so `ThreadComMtaGuard(false)` is a no-op.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        ThreadComMtaGuard(hr.is_ok())
    };
}

fn create_wic_factory() -> Result<IWICImagingFactory> {
    THREAD_COM_MTA.with(|_| {});
    // SAFETY: Current thread holds an active COM apartment (STA or TLS-managed MTA) for the
    // lifetime of the thread; `CoCreateInstance` instantiates the standard WIC factory.
    let factory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
    Ok(factory)
}

pub(crate) fn create_device_stack(force_warp: bool) -> Result<DeviceStack> {
    let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
    let mut d3d_device: Option<ID3D11Device> = None;
    let mut d3d_ctx: Option<ID3D11DeviceContext> = None;
    let mut is_warp = force_warp;

    if !force_warp {
        // SAFETY: `D3D11CreateDevice` with `D3D11_CREATE_DEVICE_BGRA_SUPPORT` accepts valid stack
        // pointers for output interfaces and feature level slice; COM references are managed by
        // `windows-core` RAII wrappers.
        let hw = unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_ctx),
            )
        };
        if hw.is_err() {
            d3d_device = None;
            d3d_ctx = None;
            is_warp = true;
        }
    }

    if is_warp {
        // SAFETY: Same D3D11 ABI contract as above, targeting the software WARP rasterizer fallback.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_ctx),
            )
        }
        .context("D3D11CreateDevice (Hardware & WARP fallback) failed")?;
    }

    let d3d_device = d3d_device.context("D3D11 device handle missing")?;
    let d3d_ctx = d3d_ctx.context("D3D11 device context missing")?;
    let dxgi_device: IDXGIDevice = d3d_device.cast()?;

    // SAFETY: `dxgi_device` is a live COM interface; `GetAdapter` and `GetParent` return owned
    // COM smart pointers.
    let dxgi_factory: IDXGIFactory2 = unsafe {
        let dxgi_adapter: IDXGIAdapter = dxgi_device.GetAdapter()?;
        dxgi_adapter.GetParent()?
    };

    let d2d_opts = D2D1_FACTORY_OPTIONS::default();
    // SAFETY: `D2D1CreateFactory` and `CreateDevice` take valid options and `dxgi_device`.
    let (d2d_factory, d2d_device) = unsafe {
        let factory: ID2D1Factory1 =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, Some(&d2d_opts))?;
        let device = factory.CreateDevice(&dxgi_device)?;
        (factory, device)
    };

    // SAFETY: `DWriteCreateFactory` creates a shared DirectWrite factory COM interface.
    let dwrite_factory: IDWriteFactory =
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

    // SAFETY: `DCompositionCreateDevice` binds to our live `dxgi_device`.
    let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device)? };

    let wic_factory = create_wic_factory()?;

    let round_props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        ..Default::default()
    };
    let dash_props = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        dashStyle: D2D1_DASH_STYLE_CUSTOM,
        ..Default::default()
    };
    // SAFETY: `d2d_factory` is valid and `round_props` / `dash_props` / dash pattern slice are
    // stack-allocated values valid for the duration of `CreateStrokeStyle`.
    let (round_stroke, dashed_stroke) = unsafe {
        let round = ID2D1Factory::CreateStrokeStyle(&d2d_factory, &round_props, None)?;
        let dashed = ID2D1Factory::CreateStrokeStyle(&d2d_factory, &dash_props, Some(&[3.5, 3.0]))?;
        (round, dashed)
    };

    Ok(DeviceStack {
        d3d_device,
        d3d_ctx,
        dxgi_device,
        dxgi_factory,
        d2d_factory,
        d2d_device,
        dwrite_factory,
        dcomp_device,
        wic_factory,
        round_stroke,
        dashed_stroke,
        is_warp,
    })
}
