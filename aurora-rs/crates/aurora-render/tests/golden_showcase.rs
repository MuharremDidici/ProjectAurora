use std::path::PathBuf;

use anyhow::Result;
use aurora_core::Color;
use aurora_design::{AuroraSceneId, TypeRole, SIGNATURE_THEME_IDS};
use aurora_render::{
    draw_aurora_scene, generate_golden_showcases, render_aurora_wallpaper_png,
    render_offscreen_rgba, render_signature_showcase_poster, GpuContext, PaintCache, Painter,
    RectF, TextAlign, TextLayoutCache, MAX_TEXT_LAYOUT_CACHE_ENTRIES,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

fn golden_output_dir() -> PathBuf {
    if let Some(env_dir) = std::env::var_os("AURORA_GOLDEN_DIR") {
        let p = PathBuf::from(env_dir);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    // CARGO_MANIFEST_DIR = .../aurora-rs/crates/aurora-render -> go up 3 levels to repo root.
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .unwrap_or(&manifest)
        .join(".reports")
        .join("golden")
}

#[test]
fn headless_golden_showcases_render_high_dpi_crystal_surfaces() -> Result<()> {
    let out_dir = golden_output_dir();
    let files = generate_golden_showcases(&out_dir)?;
    assert_eq!(files.len(), 4);

    let expected_dims = [
        ("floating-dock-tahoe-dark-150dpi.png", (1770u32, 420u32)),
        ("dynamic-island-expanded-150dpi.png", (1230u32, 702u32)),
        ("theme-comparison-strip-100dpi.png", (1200u32, 620u32)),
        ("theme-comparison-strip-150dpi.png", (1800u32, 930u32)),
    ];

    for (path, (name, (ew, eh))) in files.iter().zip(expected_dims.iter()) {
        assert!(path.exists(), "missing golden PNG: {}", path.display());
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some(*name),
            "unexpected golden file name"
        );
        let img = image::open(path)?.to_rgba8();
        assert_eq!(img.dimensions(), (*ew, *eh));
        let bright_pixels = img
            .pixels()
            .filter(|px| px[3] > 200 && (px[0] > 40 || px[1] > 40 || px[2] > 40))
            .count();
        assert!(
            bright_pixels > ((ew * eh) as usize / 10),
            "golden PNG {} appears unexpectedly empty ({bright_pixels} bright px)",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn paint_cache_reuses_single_solid_brush_with_zero_per_draw_allocations() -> Result<()> {
    let gpu = GpuContext::new()?;
    let target_props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    // SAFETY: `gpu.d2d_device` is valid; target bitmap is bound and `BeginDraw`/`EndDraw` wrap
    // all Direct2D draw calls properly.
    let (dc, _bmp) = unsafe {
        let dc = gpu
            .d2d_device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let bmp = dc.CreateBitmap(
            D2D_SIZE_U {
                width: 256,
                height: 32,
            },
            None,
            0,
            &target_props,
        )?;
        dc.SetTarget(&bmp);
        dc.BeginDraw();
        (dc, bmp)
    };
    let mut cache = PaintCache::new();
    {
        let p = Painter::with_cache(&dc, &gpu, &mut cache);
        for i in 0..50u8 {
            let col = Color::rgba(i.saturating_mul(5), 120, 220, 1.0);
            p.fill_rect(RectF::new(f32::from(i) * 4.0, 0.0, 4.0, 4.0), col);
        }
    }
    // SAFETY: Balances `BeginDraw` above cleanly and unbinds the target bitmap before drop.
    unsafe {
        dc.EndDraw(None, None)?;
        dc.SetTarget(None);
    }
    assert_eq!(cache.solid_alloc_count(), 1);
    assert_eq!(cache.solid_reuse_count(), 49);
    Ok(())
}

#[test]
fn text_cache_enforces_512_cap_tnum_unicode_and_ime_hit_testing() -> Result<()> {
    let gpu = GpuContext::new()?;
    let mut cache = TextLayoutCache::new();
    assert_eq!(cache.capacity(), MAX_TEXT_LAYOUT_CACHE_ENTRIES);
    let f = &gpu.dwrite_factory;

    let a = cache.get_or_shape(
        f,
        "11:11:11",
        TypeRole::ChipNumeric,
        200.0,
        32.0,
        1.5,
        TextAlign::Right,
        true,
        false,
    )?;
    let b = cache.get_or_shape(
        f,
        "88:88:88",
        TypeRole::ChipNumeric,
        200.0,
        32.0,
        1.5,
        TextAlign::Right,
        true,
        false,
    )?;
    assert!(a.tabular_numerals && b.tabular_numerals);
    assert!((a.metrics.width - b.metrics.width).abs() < 1.5);

    let ctrl = cache.get_or_shape(
        f,
        "72%",
        TypeRole::ControlNumeric,
        120.0,
        24.0,
        1.0,
        TextAlign::Right,
        true,
        false,
    )?;
    assert!(ctrl.tabular_numerals);
    let hits = cache.cache_hits();
    let _ = cache.get_or_shape(
        f,
        "72%",
        TypeRole::ControlNumeric,
        120.0,
        24.0,
        1.0,
        TextAlign::Right,
        true,
        false,
    )?;
    assert_eq!(cache.cache_hits(), hits + 1);

    for s in [
        "İstanbul Çağlayan Şişli Özgür Ülke ığ",
        "東京 横浜",
        "مرحبا",
        "Aurora ✨🚀 24°C",
    ] {
        let sh = cache.get_or_shape(
            f,
            s,
            TypeRole::RowTitle,
            400.0,
            40.0,
            1.25,
            TextAlign::Left,
            false,
            false,
        )?;
        assert!(sh.metrics.width > 10.0 && sh.metrics.height > 8.0);
    }

    let ed = cache.get_or_shape(
        f,
        "Aurora Şehir",
        TypeRole::Body,
        300.0,
        32.0,
        1.0,
        TextAlign::Left,
        false,
        false,
    )?;
    let caret = TextLayoutCache::hit_test_text_position(&ed.layout, 6, false)?;
    let hit = TextLayoutCache::hit_test_point(&ed.layout, caret.x + 1.0, caret.y + 4.0)?;
    assert!(caret.x > 0.0 && hit.is_inside && (5..=7).contains(&hit.text_position));

    for i in 0..540u32 {
        let lbl = format!("item-{i:04}");
        let _ = cache.get_or_shape(
            f,
            &lbl,
            TypeRole::Body,
            200.0,
            32.0,
            1.0,
            TextAlign::Left,
            false,
            false,
        )?;
    }
    assert_eq!(cache.len(), MAX_TEXT_LAYOUT_CACHE_ENTRIES);
    Ok(())
}

#[test]
fn golden_aurora_signature_themes_showcase() -> Result<()> {
    let gpu = GpuContext::new()?;
    let out_path = golden_output_dir().join("v9-aurora-signature-themes-showcase.png");
    render_signature_showcase_poster(&gpu, &out_path)?;
    assert!(
        out_path.exists(),
        "missing poster PNG: {}",
        out_path.display()
    );

    let img = image::open(&out_path)?.to_rgba8();
    assert_eq!(img.dimensions(), (2400, 1040));
    let non_bg_pixels = img
        .pixels()
        .filter(|px| px[3] > 200 && (px[0] > 28 || px[1] > 28 || px[2] > 28))
        .count();
    assert!(
        non_bg_pixels > (2400 * 1040) / 5,
        "signature showcase poster looks unexpectedly blank ({non_bg_pixels} lit px)"
    );
    Ok(())
}

#[test]
fn aurora_wallpaper_png_and_all_16_scenes_render_cleanly() -> Result<()> {
    let gpu = GpuContext::new()?;
    let tmp =
        std::env::temp_dir().join(format!("aurora-render-wp-test-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&tmp);

    for &suite_id in &SIGNATURE_THEME_IDS[..2] {
        render_aurora_wallpaper_png(&gpu, suite_id, 640, 360, &tmp)?;
        let img = image::open(&tmp)?.to_rgba8();
        assert_eq!(img.dimensions(), (640, 360));
        let lit = img
            .pixels()
            .filter(|px| px[3] == 255 && (px[0] > 14 || px[1] > 14 || px[2] > 14))
            .count();
        assert!(lit > 10_000, "wallpaper for {suite_id} appears empty");
    }
    let _ = std::fs::remove_file(&tmp);

    let all_scenes = [
        AuroraSceneId::BosphorusDusk,
        AuroraSceneId::ObsidianSilk,
        AuroraSceneId::AlpineFjord,
        AuroraSceneId::AmberAtelier,
        AuroraSceneId::CobaltPrism,
        AuroraSceneId::SagePavilion,
        AuroraSceneId::SolarCeramic,
        AuroraSceneId::VelvetNebula,
        AuroraSceneId::TahoeCrystal,
        AuroraSceneId::OledCarbon,
        AuroraSceneId::EmeraldCanopy,
        AuroraSceneId::VelvetTwilight,
        AuroraSceneId::CyberGrid,
        AuroraSceneId::PorcelainHorizon,
        AuroraSceneId::KyotoSilk,
        AuroraSceneId::HardwareAtelier,
    ];
    for scene in all_scenes {
        let img = render_offscreen_rgba(&gpu, 220, 124, 96.0, |p, w, h| {
            draw_aurora_scene(
                p,
                RectF::new(0.0, 0.0, w, h),
                scene,
                Color::from_hex("#38BDF8"),
                matches!(
                    scene,
                    AuroraSceneId::SolarCeramic
                        | AuroraSceneId::PorcelainHorizon
                        | AuroraSceneId::KyotoSilk
                ),
            );
        })?;
        assert_eq!(img.dimensions(), (220, 124));
        let opaque = img.pixels().filter(|px| px[3] == 255).count();
        assert_eq!(opaque, 220 * 124, "scene {scene:?} left transparent pixels");
    }
    Ok(())
}
