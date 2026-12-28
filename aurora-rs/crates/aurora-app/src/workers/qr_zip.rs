//! Background helpers for Dynamic Island LAN QR AirDrop folder/multi-file safe zipping
//! (Bug #6: bounded `<= 512 MB`, zero path traversal, symlink-safe) and live GSMTC album artwork
//! premultiplied BGRA decoding for GPU `IconAtlas` upload (`"__media_art__"`).

use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use aurora_design::BgraSurface;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Hard uncompressed input ceiling (`512 MB`) for LAN QR AirDrop folder/multi-file auto-zipping.
pub const MAX_QR_ZIP_BYTES: u64 = 512 * 1024 * 1024;
/// Maximum files included in a single auto-zipped QR AirDrop archive.
const MAX_QR_ZIP_FILES: usize = 10_000;
/// Maximum directory recursion depth preventing pathological or cyclic trees.
const MAX_QR_ZIP_DEPTH: usize = 24;
/// Maximum accepted GSMTC album artwork compressed payload (`4 MB`).
const MAX_MEDIA_ART_BYTES: usize = 4 * 1024 * 1024;
/// Target album artwork decode dimension (`256 px`, crisp across 100%–200% DPI).
pub const MEDIA_ART_DECODE_PX: u32 = 256;

/// Canonical `IconAtlas` key under which live GSMTC album artwork is uploaded.
pub const MEDIA_ARTWORK_ATLAS_KEY: &str = "__media_art__";

/// Sanitizes a relative archive entry path to eliminate `..`, drive prefixes, absolute roots,
/// backslashes, and control characters (zero path traversal).
pub fn sanitize_zip_entry_name(rel: &Path) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(os) => {
                let s = os.to_string_lossy();
                let cleaned: String = s
                    .chars()
                    .filter(|&c| !c.is_control() && c != '\\' && c != '/' && c != ':')
                    .collect();
                let trimmed = cleaned.trim();
                if !trimmed.is_empty() && trimmed != "." && trimmed != ".." {
                    parts.push(trimmed.to_string());
                }
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

/// Zips one or more dropped files and/or folders safely into `%TEMP%\aurora_qr_share_<ts>.zip`
/// honoring `max_total_bytes` (defaults to [`MAX_QR_ZIP_BYTES`]), returning `(zip_path, display_name)`.
pub fn prepare_qr_share_zip(paths: &[String]) -> Result<(PathBuf, String)> {
    prepare_qr_share_zip_with_limit(paths, MAX_QR_ZIP_BYTES)
}

/// Inner testable implementation of [`prepare_qr_share_zip`] with configurable byte ceiling.
pub fn prepare_qr_share_zip_with_limit(
    paths: &[String],
    max_total_bytes: u64,
) -> Result<(PathBuf, String)> {
    let valid_paths: Vec<PathBuf> = paths
        .iter()
        .map(|p| PathBuf::from(p.trim()))
        .filter(|p| !p.as_os_str().is_empty() && p.exists())
        .collect();
    if valid_paths.is_empty() {
        bail!("Paylaşılacak geçerli dosya veya klasör bulunamadı.");
    }

    let display_name = if valid_paths.len() == 1 {
        let stem = valid_paths[0]
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("arsiv");
        format!("{stem}.zip")
    } else {
        format!("{}-oge.zip", valid_paths.len())
    };

    let ts = chrono::Utc::now().timestamp_millis();
    let out_path =
        std::env::temp_dir().join(format!("aurora_qr_share_{ts}_{}.zip", std::process::id()));

    let write_res = write_bounded_zip(&valid_paths, &out_path, max_total_bytes);
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&out_path);
        return Err(err);
    }
    Ok((out_path, display_name))
}

struct ZipBudget {
    max_bytes: u64,
    total_bytes: u64,
    total_files: usize,
}

pub(crate) fn write_bounded_zip(
    roots: &[PathBuf],
    out_path: &Path,
    max_total_bytes: u64,
) -> Result<()> {
    let file = File::create(out_path).context("Geçici ZIP arşivi oluşturulamadı")?;
    let mut writer = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut budget = ZipBudget {
        max_bytes: max_total_bytes,
        total_bytes: 0,
        total_files: 0,
    };
    let mut buf = vec![0u8; 64 * 1024];

    for root in roots {
        let Ok(meta) = std::fs::symlink_metadata(root) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let base_name = root
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("dosya");
        let base_rel = PathBuf::from(base_name);
        if meta.is_file() {
            append_file_to_zip(&mut writer, opts, root, &base_rel, &mut budget, &mut buf)?;
        } else if meta.is_dir() {
            append_dir_recursive(&mut writer, opts, root, &base_rel, 0, &mut budget, &mut buf)?;
        }
    }

    if budget.total_files == 0 {
        bail!("Klasörde paylaşılacak dosya bulunamadı.");
    }
    writer.finish().context("ZIP arşivi sonlandırılamadı")?;
    Ok(())
}

fn append_dir_recursive(
    writer: &mut ZipWriter<File>,
    opts: SimpleFileOptions,
    dir: &Path,
    rel_prefix: &Path,
    depth: usize,
    budget: &mut ZipBudget,
    buf: &mut [u8],
) -> Result<()> {
    if depth > MAX_QR_ZIP_DEPTH {
        return Ok(());
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let next_rel = rel_prefix.join(entry.file_name());
        if meta.is_dir() {
            append_dir_recursive(writer, opts, &path, &next_rel, depth + 1, budget, buf)?;
        } else if meta.is_file() {
            append_file_to_zip(writer, opts, &path, &next_rel, budget, buf)?;
        }
    }
    Ok(())
}

fn append_file_to_zip(
    writer: &mut ZipWriter<File>,
    opts: SimpleFileOptions,
    src_path: &Path,
    rel_path: &Path,
    budget: &mut ZipBudget,
    buf: &mut [u8],
) -> Result<()> {
    let Some(entry_name) = sanitize_zip_entry_name(rel_path) else {
        return Ok(());
    };
    if budget.total_files >= MAX_QR_ZIP_FILES {
        bail!("Arşiv dosya sınırı aşıldı ({MAX_QR_ZIP_FILES} dosya).");
    }
    let meta = std::fs::metadata(src_path)?;
    let next_bytes = budget.total_bytes.saturating_add(meta.len());
    if next_bytes > budget.max_bytes {
        bail!("QR AirDrop arşiv boyutu 512 MB sınırını aşıyor.");
    }

    let mut src = File::open(src_path)?;
    writer.start_file(&entry_name, opts)?;
    let mut copied = 0u64;
    loop {
        let n = src.read(buf)?;
        if n == 0 {
            break;
        }
        copied = copied.saturating_add(n as u64);
        if budget.total_bytes.saturating_add(copied) > budget.max_bytes {
            bail!("QR AirDrop arşiv boyutu 512 MB sınırını aşıyor.");
        }
        io::Write::write_all(writer, &buf[..n])?;
    }
    budget.total_bytes = budget.total_bytes.saturating_add(copied);
    budget.total_files = budget.total_files.saturating_add(1);
    Ok(())
}

/// Decodes raw GSMTC album cover bytes (PNG/JPEG/BMP) directly to premultiplied BGRA
/// (`<= 256x256`) for `IconAtlas` GPU upload under `"__media_art__"`.
pub fn decode_media_artwork_bgra(bytes: &[u8]) -> Option<BgraSurface> {
    if bytes.is_empty() || bytes.len() > MAX_MEDIA_ART_BYTES {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > MEDIA_ART_DECODE_PX || img.height() > MEDIA_ART_DECODE_PX {
        img.thumbnail(MEDIA_ART_DECODE_PX, MEDIA_ART_DECODE_PX)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let mut pixels = Vec::with_capacity((w as usize).saturating_mul(h as usize).saturating_mul(4));
    for px in rgba.pixels() {
        let a = u16::from(px[3]);
        let b = ((u16::from(px[2]) * a + 127) / 255) as u8;
        let g = ((u16::from(px[1]) * a + 127) / 255) as u8;
        let r = ((u16::from(px[0]) * a + 127) / 255) as u8;
        pixels.extend_from_slice(&[b, g, r, px[3]]);
    }
    BgraSurface::from_premultiplied_bgra(w, h, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn sanitize_zip_entry_name_blocks_path_traversal_and_preserves_turkish() {
        assert!(sanitize_zip_entry_name(Path::new("../secret.txt")).is_none());
        assert!(sanitize_zip_entry_name(Path::new("a/../../evil.exe")).is_none());
        assert!(sanitize_zip_entry_name(Path::new(r"C:\Windows\win.ini")).is_none());
        assert_eq!(
            sanitize_zip_entry_name(Path::new("Klasör/Şubat Raporu.pdf")).as_deref(),
            Some("Klasör/Şubat Raporu.pdf")
        );
    }

    #[test]
    fn prepare_qr_share_zip_archives_nested_folder_and_enforces_size_limit() {
        let root = std::env::temp_dir().join(format!("aurora_qr_zip_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sub = root.join("AltKlasör");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(root.join("not.txt"), b"Merhaba Aurora!").unwrap();
        std::fs::write(sub.join("rapor_ğüşiöç.txt"), b"Turkce icerik 12345").unwrap();

        let (zip_path, display_name) =
            prepare_qr_share_zip(&[root.to_string_lossy().to_string()]).unwrap();
        assert!(display_name.ends_with(".zip"));
        assert!(zip_path.is_file());

        let f = File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        assert_eq!(archive.len(), 2);
        for i in 0..archive.len() {
            let entry = archive.by_index(i).unwrap();
            assert!(!entry.name().contains(".."));
            assert!(!entry.name().starts_with('/'));
        }
        drop(archive);
        let _ = std::fs::remove_file(&zip_path);

        // Exceeding byte limit fails cleanly without leaking temp zip
        let err = prepare_qr_share_zip_with_limit(&[root.to_string_lossy().to_string()], 10);
        assert!(err.is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn decode_media_artwork_bgra_converts_png_to_valid_premultiplied_bgra() {
        let mut img = image::RgbaImage::new(4, 4);
        for px in img.pixels_mut() {
            *px = image::Rgba([200, 100, 50, 128]);
        }
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();

        let surface = decode_media_artwork_bgra(&png_bytes).expect("valid bgra surface");
        assert_eq!((surface.width, surface.height), (4, 4));
        assert!(surface.is_valid());
        // Premultiplied BGRA check: B <= A, G <= A, R <= A
        assert_eq!(surface.pixels[3], 128);
        assert!(surface.pixels[0] <= 128);
        assert!(surface.pixels[1] <= 128);
        assert!(surface.pixels[2] <= 128);
    }
}
