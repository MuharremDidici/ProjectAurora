use std::collections::HashMap;

use aurora_core::ColorMode;
use aurora_design::{bake_icon_look, BgraSurface, IconBakeContext, IconLook};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

/// Hard maximum cached entries in `IconAtlas` (`ARCHITECTURE.md` §5.2 & `DESIGN_SYSTEM.md` §7).
pub const MAX_ICON_ATLAS_ENTRIES: usize = 256;
/// Hard VRAM budget for resident GPU `ID2D1Bitmap1` textures in `IconAtlas` (`12 MiB`).
pub const MAX_ICON_ATLAS_VRAM_BYTES: usize = 12 * 1024 * 1024;

/// Cache key identifying an icon + baked `IconLook` variant for a specific polarity/accessibility mode.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconAtlasKey {
    pub id: String,
    pub look: IconLook,
    pub color_mode: ColorMode,
    pub high_contrast: bool,
}

impl IconAtlasKey {
    pub fn new(id: impl Into<String>, look: IconLook, ctx: &IconBakeContext) -> Self {
        Self {
            id: id.into(),
            look,
            color_mode: ctx.color_mode,
            high_contrast: ctx.high_contrast,
        }
    }
}

struct AtlasEntry {
    last_used: u64,
    byte_size: usize,
    cpu_surface: BgraSurface,
    gpu_bitmap: Option<ID2D1Bitmap1>,
}

/// Bounded GPU `ID2D1Bitmap1` LRU atlas (`<= 256` entries, `<= 12 MiB` VRAM).
///
/// Accepts premultiplied BGRA pixel buffers and `aurora_design::IconLook` baked variants,
/// uploading each icon to GPU memory strictly once (replacing per-frame `CreateBitmap` calls)
/// and invalidating all GPU handles cleanly on Direct3D/Direct2D device reset.
pub struct IconAtlas {
    device_generation: u64,
    tick: u64,
    vram_bytes: usize,
    total_cpu_bytes: usize,
    gpu_uploads: u64,
    gpu_hits: u64,
    entries: HashMap<IconAtlasKey, AtlasEntry>,
}

impl Default for IconAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl IconAtlas {
    pub fn new() -> Self {
        Self {
            device_generation: 0,
            tick: 0,
            vram_bytes: 0,
            total_cpu_bytes: 0,
            gpu_uploads: 0,
            gpu_hits: 0,
            entries: HashMap::with_capacity(64),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn vram_bytes(&self) -> usize {
        self.vram_bytes
    }

    pub fn gpu_uploads(&self) -> u64 {
        self.gpu_uploads
    }

    pub fn gpu_hits(&self) -> u64 {
        self.gpu_hits
    }

    pub fn resident_gpu_count(&self) -> usize {
        self.entries
            .values()
            .filter(|e| e.gpu_bitmap.is_some())
            .count()
    }

    pub fn contains(&self, key: &IconAtlasKey) -> bool {
        self.entries.contains_key(key)
    }

    /// Inserts an already-baked premultiplied BGRA surface into the bounded LRU atlas.
    /// Evicts least-recently-used entries whenever `len > 256` or total bytes exceed `12 MiB`.
    pub fn insert_baked(&mut self, key: IconAtlasKey, surface: BgraSurface) -> bool {
        if !surface.is_valid() {
            return false;
        }
        let byte_size = surface.pixels.len();
        if byte_size == 0 || byte_size > MAX_ICON_ATLAS_VRAM_BYTES {
            return false;
        }

        if let Some(prev) = self.entries.remove(&key) {
            if prev.gpu_bitmap.is_some() {
                self.vram_bytes = self.vram_bytes.saturating_sub(prev.byte_size);
            }
            self.total_cpu_bytes = self.total_cpu_bytes.saturating_sub(prev.byte_size);
        }

        while self.entries.len() >= MAX_ICON_ATLAS_ENTRIES
            || self.total_cpu_bytes.saturating_add(byte_size) > MAX_ICON_ATLAS_VRAM_BYTES
        {
            if !self.evict_lru_entry() {
                break;
            }
        }

        let used = self.next_tick();
        self.total_cpu_bytes = self.total_cpu_bytes.saturating_add(byte_size);
        self.entries.insert(
            key,
            AtlasEntry {
                last_used: used,
                byte_size,
                cpu_surface: surface,
                gpu_bitmap: None,
            },
        );
        true
    }

    /// Bakes `src` with `aurora_design::bake_icon_look` and inserts the result into the atlas.
    /// Callers can also run `bake_icon_look` on a background worker thread and call `insert_baked`.
    pub fn insert_with_look(
        &mut self,
        id: impl Into<String>,
        src: &BgraSurface,
        look: IconLook,
        ctx: &IconBakeContext,
    ) -> Option<IconAtlasKey> {
        if !src.is_valid() {
            return None;
        }
        let key = IconAtlasKey::new(id, look, ctx);
        let baked = bake_icon_look(src, look, ctx);
        if self.insert_baked(key.clone(), baked) {
            Some(key)
        } else {
            None
        }
    }

    /// Returns the resident GPU `ID2D1Bitmap1`, uploading lazily on first draw and automatically
    /// invalidating stale GPU textures if `device_generation` changed after device recovery.
    pub fn get_or_upload(
        &mut self,
        dc: &ID2D1DeviceContext,
        device_generation: u64,
        key: &IconAtlasKey,
    ) -> Option<ID2D1Bitmap1> {
        if self.device_generation != device_generation {
            self.invalidate_gpu(device_generation);
        }

        let used = self.next_tick();
        {
            let entry = self.entries.get_mut(key)?;
            entry.last_used = used;
            if let Some(ref bmp) = entry.gpu_bitmap {
                self.gpu_hits = self.gpu_hits.saturating_add(1);
                return Some(bmp.clone());
            }
        }

        let (width, height, byte_size) = {
            let entry = self.entries.get(key)?;
            (
                entry.cpu_surface.width,
                entry.cpu_surface.height,
                entry.byte_size,
            )
        };

        // Ensure VRAM stays strictly within 12 MiB before uploading a new GPU texture.
        while self.vram_bytes.saturating_add(byte_size) > MAX_ICON_ATLAS_VRAM_BYTES {
            if !self.evict_lru_gpu_only(Some(key)) {
                break;
            }
        }

        let pitch = width.checked_mul(4)?;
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

        let entry = self.entries.get_mut(key)?;
        if entry.cpu_surface.pixels.len() < (pitch as usize).saturating_mul(height as usize) {
            return None;
        }
        // SAFETY: `entry.cpu_surface.pixels` holds `pitch * height` bytes of premultiplied BGRA8
        // data for the synchronous `CreateBitmap` GPU upload.
        let bmp = unsafe {
            dc.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(entry.cpu_surface.pixels.as_ptr().cast()),
                pitch,
                &props,
            )
            .ok()?
        };
        entry.gpu_bitmap = Some(bmp.clone());
        self.vram_bytes = self.vram_bytes.saturating_add(byte_size);
        self.gpu_uploads = self.gpu_uploads.saturating_add(1);
        Some(bmp)
    }

    /// Drops every resident `ID2D1Bitmap1` cleanly on Direct3D/Direct2D device reset while
    /// retaining baked CPU buffers for zero-glitch lazy re-upload on the recovered device.
    pub fn invalidate_gpu(&mut self, new_device_generation: u64) {
        for entry in self.entries.values_mut() {
            entry.gpu_bitmap = None;
        }
        self.vram_bytes = 0;
        self.device_generation = new_device_generation;
    }

    /// Clears all CPU and GPU atlas entries completely.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.vram_bytes = 0;
        self.total_cpu_bytes = 0;
        self.tick = 0;
    }

    /// Removes all CPU and GPU atlas entries whose string key starts with `prefix`.
    pub fn remove_by_prefix(&mut self, prefix: &str) {
        let mut removed_vram = 0usize;
        let mut removed_cpu = 0usize;
        self.entries.retain(|k, entry| {
            if k.id.starts_with(prefix) {
                if entry.gpu_bitmap.is_some() {
                    removed_vram = removed_vram.saturating_add(entry.byte_size);
                }
                removed_cpu = removed_cpu.saturating_add(entry.byte_size);
                false
            } else {
                true
            }
        });
        self.vram_bytes = self.vram_bytes.saturating_sub(removed_vram);
        self.total_cpu_bytes = self.total_cpu_bytes.saturating_sub(removed_cpu);
    }

    fn evict_lru_entry(&mut self) -> bool {
        let oldest = self
            .entries
            .iter()
            .min_by_key(|(_, e)| e.last_used)
            .map(|(k, _)| k.clone());
        if let Some(key) = oldest {
            if let Some(removed) = self.entries.remove(&key) {
                if removed.gpu_bitmap.is_some() {
                    self.vram_bytes = self.vram_bytes.saturating_sub(removed.byte_size);
                }
                self.total_cpu_bytes = self.total_cpu_bytes.saturating_sub(removed.byte_size);
                return true;
            }
        }
        false
    }

    fn evict_lru_gpu_only(&mut self, protect: Option<&IconAtlasKey>) -> bool {
        let oldest = self
            .entries
            .iter()
            .filter(|(k, e)| e.gpu_bitmap.is_some() && protect != Some(*k))
            .min_by_key(|(_, e)| e.last_used)
            .map(|(k, _)| k.clone());
        if let Some(key) = oldest {
            if let Some(entry) = self.entries.get_mut(&key) {
                if entry.gpu_bitmap.take().is_some() {
                    self.vram_bytes = self.vram_bytes.saturating_sub(entry.byte_size);
                    return true;
                }
            }
        }
        false
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GpuContext;
    use anyhow::Result;
    use aurora_design::resolve_default_theme;
    use windows::Win32::Graphics::Direct2D::D2D1_DEVICE_CONTEXT_OPTIONS_NONE;

    fn solid_icon(dim: u32, r: u8, g: u8, b: u8) -> BgraSurface {
        let mut pixels = vec![0u8; (dim * dim * 4) as usize];
        for px in pixels.as_chunks_mut::<4>().0 {
            px[0] = b;
            px[1] = g;
            px[2] = r;
            px[3] = 255;
        }
        BgraSurface {
            width: dim,
            height: dim,
            pixels,
        }
    }

    #[test]
    fn atlas_enforces_256_entry_and_12mb_vram_bounds() {
        let mut atlas = IconAtlas::new();
        let theme = resolve_default_theme();
        let ctx = IconBakeContext::from_theme(&theme);
        let small = solid_icon(32, 56, 189, 248);

        for i in 0..300u32 {
            let _ = atlas.insert_with_look(format!("app-{i}"), &small, IconLook::Original, &ctx);
        }
        assert_eq!(atlas.len(), MAX_ICON_ATLAS_ENTRIES);

        // Large 256x256x4 = 256 KiB icons -> 12 MiB allows at most 48 entries
        let mut vram_atlas = IconAtlas::new();
        let big = solid_icon(256, 52, 211, 153);
        for i in 0..64u32 {
            let _ = vram_atlas.insert_with_look(format!("big-{i}"), &big, IconLook::Original, &ctx);
        }
        assert!(vram_atlas.len() <= 48);
        assert!(vram_atlas.total_cpu_bytes <= MAX_ICON_ATLAS_VRAM_BYTES);
    }

    #[test]
    fn atlas_bakes_all_icon_looks_uploads_once_and_invalidates_on_device_reset() -> Result<()> {
        let gpu = GpuContext::new()?;
        // SAFETY: `gpu.d2d_device` is valid for creating a test device context.
        let dc = unsafe {
            gpu.d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?
        };

        let theme = resolve_default_theme();
        let ctx = IconBakeContext::from_theme(&theme);
        let src = solid_icon(48, 56, 189, 248);
        let mut atlas = IconAtlas::new();

        let mut keys = Vec::new();
        for look in IconLook::ALL {
            if let Some(k) = atlas.insert_with_look("code.exe", &src, look, &ctx) {
                keys.push(k);
            }
        }
        assert_eq!(keys.len(), 6);

        let gen = gpu.device_generation();
        for k in &keys {
            assert!(atlas.get_or_upload(&dc, gen, k).is_some());
        }
        assert_eq!(atlas.gpu_uploads(), 6);
        assert_eq!(atlas.resident_gpu_count(), 6);
        assert!(atlas.vram_bytes() > 0 && atlas.vram_bytes() <= MAX_ICON_ATLAS_VRAM_BYTES);

        // Second draw hits GPU cache without re-uploading
        for k in &keys {
            assert!(atlas.get_or_upload(&dc, gen, k).is_some());
        }
        assert_eq!(atlas.gpu_uploads(), 6);
        assert_eq!(atlas.gpu_hits(), 6);

        // Simulate device recovery generation increment -> drops old GPU bitmaps & re-uploads
        let next_gen = gen + 1;
        assert!(atlas.get_or_upload(&dc, next_gen, &keys[0]).is_some());
        assert_eq!(atlas.resident_gpu_count(), 1);
        assert_eq!(atlas.gpu_uploads(), 7);
        Ok(())
    }
}
