use std::time::{Duration, Instant};

use anyhow::Result;
use aurora_core::{Color, ColorMode, PhysicalRect};
use aurora_design::{MaterialKind, MaterialSpec};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
    WS_EX_NOREDIRECTIONBITMAP, WS_POPUP,
};

use crate::glass::{clamp_glass_bounds, GlassUpdateOutcome, OpticalGlassHost};
use crate::glass_guard::{GlassEnvironment, StaticGlassPolicy};
use crate::surface::{CompositionSurface, PresentOutcome};
use crate::GpuContext;

unsafe extern "system" fn test_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Standard Win32 default message handler for hidden test HWND.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

struct TestHwndGuard(HWND);

impl TestHwndGuard {
    fn create(w: i32, h: i32) -> Option<Self> {
        // SAFETY: Registers a minimal hidden test window class on this thread and creates a
        // zero-visibility `WS_EX_NOREDIRECTIONBITMAP` HWND destroyed deterministically on Drop.
        unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let cls = w!("ProjectAuroraRenderResizeTestWnd");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                cls,
                w!("AuroraRenderResizeTest"),
                WS_POPUP,
                -32000,
                -32000,
                w,
                h,
                None,
                None,
                hinst,
                None,
            )
            .ok()?;
            Some(Self(hwnd))
        }
    }
}

impl Drop for TestHwndGuard {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            // SAFETY: Destroys our owned hidden test HWND after GPU surfaces are dropped.
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }
}

#[test]
fn composition_surface_resize_updates_swapchain_resets_revision_and_marks_full_dirty() -> Result<()>
{
    let gpu = GpuContext::new_warp()?;
    let Some(wnd) = TestHwndGuard::create(1040, 740) else {
        return Ok(());
    };

    let mut surface = CompositionSurface::new(&gpu, wnd.0, 1040, 740, 96.0)?;
    assert_eq!(surface.size_px(), (1040, 740));
    assert_eq!(surface.last_revision(), None);
    assert!(surface.dirty_region().is_full());

    // Initial present establishes revision 7 and clears dirty state.
    let mut saw_partial = true;
    let first = surface.present_if_changed(&gpu, 7, |_dc, _cache, partial| {
        saw_partial = partial;
    })?;
    assert_eq!(first, PresentOutcome::Presented);
    assert!(!saw_partial);
    assert_eq!(surface.last_revision(), Some(7));
    assert!(surface.dirty_region().is_empty());
    assert!(surface.should_skip_revision(7));

    // Stretch/maximize resize from 1040x740 -> 1920x1080 must update swapchain, target bitmap,
    // clear last_revision, mark full dirty, and prevent skipping redraw even at same revision.
    let resized = surface.resize(&gpu, 1920, 1080)?;
    assert!(resized);
    assert_eq!(surface.size_px(), (1920, 1080));
    assert_eq!(surface.last_revision(), None);
    assert!(surface.dirty_region().is_full());
    assert!(!surface.should_skip_revision(7));
    assert!(!surface.presented_once);

    // Verify DXGI swapchain buffer and D2D target bitmap both adopted exact 1920x1080 size.
    // SAFETY: `swap_chain` and `target_bitmap` are live COM interfaces owned by `surface`.
    unsafe {
        let desc = surface.swap_chain.GetDesc1()?;
        assert_eq!((desc.Width, desc.Height), (1920, 1080));
        let bmp = surface
            .target_bitmap
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("target_bitmap missing after resize"))?;
        let px = bmp.GetPixelSize();
        assert_eq!((px.width, px.height), (1920, 1080));
    }

    // Presenting again at the SAME revision 7 must perform a full-frame present, not skip.
    let mut post_resize_partial = true;
    let after_resize = surface.present_if_changed(&gpu, 7, |_dc, _cache, partial| {
        post_resize_partial = partial;
    })?;
    assert_eq!(after_resize, PresentOutcome::Presented);
    assert!(!post_resize_partial);
    assert_eq!(surface.last_revision(), Some(7));
    assert!(surface.dirty_region().is_empty());

    // Calling resize with identical dimensions is a clean no-op preserving last_revision.
    assert!(!surface.resize(&gpu, 1920, 1080)?);
    assert_eq!(surface.last_revision(), Some(7));

    // Partial dirty rect + shrink resize via `ensure_size` resets revision and marks full dirty.
    surface.invalidate_rect_px(PhysicalRect::new(10, 10, 40, 40));
    assert!(!surface.dirty_region().is_full());
    let shrunk = surface.ensure_size(&gpu, 820, 620)?;
    assert!(shrunk);
    assert_eq!(surface.size_px(), (820, 620));
    assert_eq!(surface.last_revision(), None);
    assert!(surface.dirty_region().is_full());
    // SAFETY: `swap_chain` and `target_bitmap` are live COM interfaces owned by `surface`.
    unsafe {
        let desc = surface.swap_chain.GetDesc1()?;
        assert_eq!((desc.Width, desc.Height), (820, 620));
        let bmp = surface
            .target_bitmap
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("target_bitmap missing after shrink"))?;
        let px = bmp.GetPixelSize();
        assert_eq!((px.width, px.height), (820, 620));
    }
    Ok(())
}

#[test]
fn optical_glass_host_updates_visual_and_clip_bounds_immediately_even_while_debounced() -> Result<()>
{
    assert_eq!(clamp_glass_bounds(1040.0, 740.0, 8.0), (1040.0, 740.0, 8.0));
    assert_eq!(clamp_glass_bounds(0.0, -5.0, 50.0), (1.0, 1.0, 0.5));
    assert_eq!(
        clamp_glass_bounds(f32::NAN, f32::INFINITY, f32::NAN),
        (1.0, 1.0, 0.0)
    );

    let Some(wnd) = TestHwndGuard::create(1040, 740) else {
        return Ok(());
    };
    let mut policy = StaticGlassPolicy::from_environment(GlassEnvironment {
        is_warp: false,
        is_rdp: false,
        is_high_contrast: false,
        transparency_enabled: true,
    });
    let Ok(mut glass) = OpticalGlassHost::attach(wnd.0, &mut policy) else {
        // Headless sessions without WinRT Composition support skip the live compositor check.
        return Ok(());
    };

    let t0 = Instant::now();
    let mut mat1 = MaterialSpec::resolve(
        MaterialKind::FrostedMica,
        ColorMode::Dark,
        Color::from_hex("#121622"),
        Color::WHITE,
        false,
        true,
    );
    mat1.blur_sigma = 16.0;

    let _ = glass.update_surface(&mat1, ColorMode::Dark, 1040.0, 740.0, 8.0, &mut policy, t0)?;
    assert_eq!(glass.size_px(), (1040.0, 740.0));
    assert_eq!(glass.corner_radius_px(), 8.0);
    let (v_sz, c_sz) = glass.debug_visual_and_clip_sizes()?;
    assert_eq!(v_sz, (1040.0, 740.0));
    assert_eq!(c_sz, (1040.0, 740.0));

    // 10 ms later (well inside the 150 ms structural debounce window), change BOTH blur sigma
    // AND window size to 1920x1080 maximized: effect rebuild debounces, but geometry MUST resize
    // immediately on the exact same call!
    let mut mat2 = mat1;
    mat2.blur_sigma = 24.0;
    let outcome = glass.update_surface(
        &mat2,
        ColorMode::Dark,
        1920.0,
        1080.0,
        0.0,
        &mut policy,
        t0 + Duration::from_millis(10),
    )?;
    assert_eq!(outcome, GlassUpdateOutcome::Debounced);
    assert_eq!(glass.size_px(), (1920.0, 1080.0));
    assert_eq!(glass.corner_radius_px(), 0.0);
    let (v_sz2, c_sz2) = glass.debug_visual_and_clip_sizes()?;
    assert_eq!(v_sz2, (1920.0, 1080.0));
    assert_eq!(c_sz2, (1920.0, 1080.0));

    // Direct `resize_bounds` also updates visual + clip immediately and deduplicates no-ops.
    assert!(glass.resize_bounds(1440.0, 900.0, 10.0)?);
    assert!(!glass.resize_bounds(1440.0, 900.0, 10.0)?);
    let (v_sz3, c_sz3) = glass.debug_visual_and_clip_sizes()?;
    assert_eq!(v_sz3, (1440.0, 900.0));
    assert_eq!(c_sz3, (1440.0, 900.0));
    Ok(())
}
