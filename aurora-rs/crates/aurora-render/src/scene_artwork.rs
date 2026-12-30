//! Embedded Direct2D artwork cache for the 8 original Project Aurora Signature themes.
//!
//! Each JPEG (`assets/scenes/*.jpg`) stays compressed in `.rdata` and decodes lazily on first draw
//! into a premultiplied BGRA8 `ID2D1Bitmap1`. Entries are bounded and cleared automatically on
//! `device_generation` changes after GPU device recovery.

use std::collections::HashMap;
use std::sync::LazyLock;

use aurora_design::AuroraSceneId;
use image::ImageFormat;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::{Painter, RectF};

const MAX_CACHED_ARTWORKS: usize = 16;
const BOSPHORUS_DUSK_JPG: &[u8] = include_bytes!("../assets/scenes/bosphorus-dusk.jpg");
const OBSIDIAN_SILK_JPG: &[u8] = include_bytes!("../assets/scenes/obsidian-silk.jpg");
const ALPINE_FJORD_JPG: &[u8] = include_bytes!("../assets/scenes/alpine-fjord.jpg");
const AMBER_ATELIER_JPG: &[u8] = include_bytes!("../assets/scenes/amber-atelier.jpg");
const COBALT_PRISM_JPG: &[u8] = include_bytes!("../assets/scenes/cobalt-prism.jpg");
const SAGE_PAVILION_JPG: &[u8] = include_bytes!("../assets/scenes/sage-pavilion.jpg");
const SOLAR_CERAMIC_JPG: &[u8] = include_bytes!("../assets/scenes/solar-ceramic.jpg");
const VELVET_NEBULA_JPG: &[u8] = include_bytes!("../assets/scenes/velvet-nebula.jpg");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CacheKey {
    gen: u64,
    ptr: usize,
    scene: AuroraSceneId,
}
struct CachedArtwork {
    used: u64,
    w: u32,
    h: u32,
    bmp: ID2D1Bitmap1,
}
struct ArtworkCache {
    max_gen: u64,
    tick: u64,
    entries: HashMap<CacheKey, CachedArtwork>,
}

impl ArtworkCache {
    fn sync_gen(&mut self, gen: u64) {
        if gen > self.max_gen {
            self.entries.retain(|k, _| k.gen >= gen);
            self.max_gen = gen;
        }
    }
    fn get(&mut self, key: &CacheKey) -> Option<(ID2D1Bitmap1, u32, u32)> {
        self.tick = self.tick.wrapping_add(1);
        let e = self.entries.get_mut(key)?;
        e.used = self.tick;
        Some((e.bmp.clone(), e.w, e.h))
    }
    fn insert(&mut self, key: CacheKey, w: u32, h: u32, bmp: ID2D1Bitmap1) {
        if self.entries.len() >= MAX_CACHED_ARTWORKS && !self.entries.contains_key(&key) {
            if let Some(old) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.used)
                .map(|(k, _)| *k)
            {
                let _ = self.entries.remove(&old);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        let used = self.tick;
        self.entries.insert(key, CachedArtwork { used, w, h, bmp });
    }
}

static ARTWORK_CACHE: LazyLock<parking_lot::Mutex<ArtworkCache>> = LazyLock::new(|| {
    parking_lot::Mutex::new(ArtworkCache {
        max_gen: 0,
        tick: 0,
        entries: HashMap::with_capacity(8),
    })
});

/// Returns the embedded JPEG bytes for the 8 Signature scenes, or `None` for procedural scenes.
pub fn signature_artwork_bytes(scene: AuroraSceneId) -> Option<&'static [u8]> {
    match scene {
        AuroraSceneId::BosphorusDusk => Some(BOSPHORUS_DUSK_JPG),
        AuroraSceneId::ObsidianSilk => Some(OBSIDIAN_SILK_JPG),
        AuroraSceneId::AlpineFjord => Some(ALPINE_FJORD_JPG),
        AuroraSceneId::AmberAtelier => Some(AMBER_ATELIER_JPG),
        AuroraSceneId::CobaltPrism => Some(COBALT_PRISM_JPG),
        AuroraSceneId::SagePavilion => Some(SAGE_PAVILION_JPG),
        AuroraSceneId::SolarCeramic => Some(SOLAR_CERAMIC_JPG),
        AuroraSceneId::VelvetNebula => Some(VELVET_NEBULA_JPG),
        _ => None,
    }
}

fn rgba_to_premultiplied_bgra(rgba: &[u8]) -> Vec<u8> {
    let mut bgra = vec![0u8; rgba.len()];
    let src_chunks = rgba.as_chunks::<4>().0;
    for (dst, src) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(src_chunks) {
        let a = u32::from(src[3]);
        dst[0] = ((u32::from(src[2]) * a + 127) / 255) as u8;
        dst[1] = ((u32::from(src[1]) * a + 127) / 255) as u8;
        dst[2] = ((u32::from(src[0]) * a + 127) / 255) as u8;
        dst[3] = src[3];
    }
    bgra
}

fn aspect_fill_source_rect(src_w: f32, src_h: f32, dst_w: f32, dst_h: f32) -> RectF {
    let src_aspect = src_w / src_h.max(1.0);
    let dst_aspect = dst_w / dst_h.max(1.0);
    if dst_aspect > src_aspect {
        let crop_h = (src_w / dst_aspect).clamp(1.0, src_h);
        RectF::new(0.0, (src_h - crop_h) * 0.5, src_w, crop_h)
    } else {
        let crop_w = (src_h * dst_aspect).clamp(1.0, src_w);
        RectF::new((src_w - crop_w) * 0.5, 0.0, crop_w, src_h)
    }
}

fn get_or_decode_bitmap(p: &Painter<'_>, scene: AuroraSceneId) -> Option<(ID2D1Bitmap1, u32, u32)> {
    let bytes = signature_artwork_bytes(scene)?;
    let gen = p.gpu.device_generation();
    let key = CacheKey {
        gen,
        ptr: p.gpu.d2d_device.as_raw() as usize,
        scene,
    };
    {
        let mut cache = ARTWORK_CACHE.lock();
        cache.sync_gen(gen);
        if let Some(hit) = cache.get(&key) {
            return Some(hit);
        }
    }
    let img = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    let pitch = width.checked_mul(4)?;
    let required = (pitch as usize).checked_mul(height as usize)?;
    let bgra = rgba_to_premultiplied_bgra(img.as_raw());
    if width == 0 || height == 0 || bgra.len() < required {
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
    // SAFETY: `bgra` holds at least `pitch * height` bytes of premultiplied BGRA8 data valid for
    // the synchronous `CreateBitmap` upload onto `p.dc`, matching `props`.
    let bmp = unsafe {
        p.dc.CreateBitmap(
            D2D_SIZE_U { width, height },
            Some(bgra.as_ptr().cast()),
            pitch,
            &props,
        )
        .ok()?
    };
    let mut cache = ARTWORK_CACHE.lock();
    cache.sync_gen(gen);
    cache.insert(key, width, height, bmp.clone());
    Some((bmp, width, height))
}

/// Draws the embedded original artwork for a Signature `AuroraSceneId` into `r` using smooth
/// aspect-fill center-crop and linear interpolation, clipped to `radius` when `> 0.5`.
/// Returns `false` for non-Signature scenes or if decoding/upload fails so callers can fall back.
pub fn draw_scene_artwork_cropped(
    p: &Painter<'_>,
    r: RectF,
    radius: f32,
    scene: AuroraSceneId,
    opacity: f32,
) -> bool {
    if opacity <= 0.001 || r.w <= 1.0 || r.h <= 1.0 {
        return false;
    }
    let Some((bmp, src_w, src_h)) = get_or_decode_bitmap(p, scene) else {
        return false;
    };
    let src_rect = aspect_fill_source_rect(src_w as f32, src_h as f32, r.w, r.h).to_d2d();
    let dst_rect = r.to_d2d();
    let clipped = radius > 0.5 && p.push_rounded_clip(r, radius);
    // SAFETY: `p.dc` and `bmp` belong to the same Direct2D device (`device_generation` + pointer
    // match), and both `dst_rect` and `src_rect` are valid stack-allocated rectangles.
    unsafe {
        ID2D1RenderTarget::DrawBitmap(
            p.dc,
            &bmp,
            Some(&dst_rect),
            opacity.clamp(0.0, 1.0),
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            Some(&src_rect),
        );
    }
    if clipped {
        p.pop_rounded_clip();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_artworks_embed_and_aspect_fill_crop_accurately() -> anyhow::Result<()> {
        for scene in AuroraSceneId::ALL
            .into_iter()
            .filter(|s| s.is_signature_suite())
        {
            let bytes = signature_artwork_bytes(scene)
                .ok_or_else(|| anyhow::anyhow!("missing embedded artwork for {scene:?}"))?;
            let img = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)?;
            assert_eq!((img.width(), img.height()), (1280, 720));
        }
        assert!(signature_artwork_bytes(AuroraSceneId::TahoeCrystal).is_none());
        let sq = aspect_fill_source_rect(1280.0, 720.0, 100.0, 100.0);
        assert!((sq.x - 280.0).abs() < 0.1 && (sq.w - 720.0).abs() < 0.1 && sq.h == 720.0);
        let wide = aspect_fill_source_rect(1280.0, 720.0, 320.0, 90.0);
        assert!((wide.y - 180.0).abs() < 0.1 && (wide.h - 360.0).abs() < 0.1 && wide.w == 1280.0);
        assert_eq!(
            rgba_to_premultiplied_bgra(&[200, 100, 50, 128]),
            vec![25, 50, 100, 128]
        );
        Ok(())
    }
}
