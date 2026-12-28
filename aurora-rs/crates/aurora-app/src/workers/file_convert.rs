//! Safe, non-overwriting local file converter & Explorer reveal worker (`aurora-app`).
//! Supports single-image conversion (`png`, `jpg`/`jpeg`, `webp`, `bmp`, `ico` 256x256 PNG-in-ICO),
//! bounded symlink-safe ZIP packaging (`<= 512 MB`) for folders/multi-files/documents,
//! Windows WIC fallback decoding for `.webp`/`.ico`/`.gif`/`.tiff`, and injection-safe Explorer reveal.

use std::fs::File;
use std::io::{BufWriter, Cursor, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbImage, Rgba, RgbaImage};
use windows::core::HSTRING;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};

use super::qr_zip::{write_bounded_zip, MAX_QR_ZIP_BYTES};

const MAX_COLLISION_SUFFIX: u32 = 10_000;
const ICO_TARGET_PX: u32 = 256;
const MAX_VP8L_DIM: u32 = 16_384;

/// Returns `true` if `path` has a supported source image extension for local format conversion.
pub fn is_convertible_image_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.trim().to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "ico" | "gif" | "tif" | "tiff"
    )
}

/// Converts a single image into the requested image format (`png|jpg|jpeg|webp|bmp|ico`) OR
/// packages files/folders/documents into a bounded (`<= 512 MB`), symlink-safe `.zip` archive
/// directly beside the first source item. Never overwrites existing files.
pub fn convert_or_zip_paths(
    paths: &[String],
    requested_format: Option<&str>,
) -> Result<PathBuf, String> {
    let valid_paths: Vec<PathBuf> = paths
        .iter()
        .map(|p| PathBuf::from(p.trim()))
        .filter(|p| !p.as_os_str().is_empty() && p.exists())
        .collect();
    if valid_paths.is_empty() {
        return Err("Dönüştürülecek geçerli dosya veya klasör bulunamadı.".into());
    }

    let req = requested_format
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    if valid_paths.len() == 1 && valid_paths[0].is_file() {
        if let Some(fmt) = req.as_deref() {
            if matches!(fmt, "png" | "jpg" | "jpeg" | "webp" | "bmp" | "ico")
                && is_convertible_image_path(&valid_paths[0])
            {
                return convert_single_image(&valid_paths[0], fmt);
            }
        }
    }

    zip_paths_beside_source(&valid_paths, MAX_QR_ZIP_BYTES)
}

/// Opens Windows Explorer selecting `path` cleanly (`explorer.exe /select,"<path>"`)
/// without invoking any command shell or permitting UNC / argument injection.
pub fn reveal_path_in_explorer(path: &Path) -> Result<(), String> {
    let clean = sanitize_reveal_path(path)?;
    Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{clean}\""))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Explorer açılamadı: {e}"))?;
    Ok(())
}

/// Validates and normalizes a local filesystem path prior to Explorer `/select,` invocation.
pub(crate) fn sanitize_reveal_path(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Err("Gösterilecek dosya veya klasör bulunamadı.".into());
    }
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let lossy = canonical.to_string_lossy();
    let stripped = lossy.strip_prefix(r"\\?\").unwrap_or(&lossy);
    if stripped.is_empty()
        || stripped.starts_with(r"\\")
        || stripped.starts_with("//")
        || stripped
            .chars()
            .any(|c| c == '"' || c == '\0' || c == '\r' || c == '\n')
    {
        return Err("Güvenlik nedeniyle bu yol Explorer'da açılamıyor.".into());
    }
    Ok(stripped.to_string())
}

fn convert_single_image(src: &Path, fmt: &str) -> Result<PathBuf, String> {
    let img = decode_image_any(src)?;
    let parent = src
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("gorsel");
    let ext = if fmt == "jpeg" { "jpg" } else { fmt };
    let out_path = unique_output_path(&parent, &format!("{stem}_converted"), ext)?;

    let write_res = match ext {
        "png" => img
            .save_with_format(&out_path, ImageFormat::Png)
            .map_err(|e| format!("PNG kodlama hatası: {e}")),
        "bmp" => img
            .save_with_format(&out_path, ImageFormat::Bmp)
            .map_err(|e| format!("BMP kodlama hatası: {e}")),
        "jpg" => encode_jpeg_opaque(&img, &out_path),
        "ico" => encode_png_in_ico_256(&img, &out_path),
        "webp" => encode_lossless_webp(&img, &out_path),
        _ => Err(format!("Desteklenmeyen hedef biçim: {ext}")),
    };
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&out_path);
        return Err(err);
    }
    Ok(out_path)
}

fn zip_paths_beside_source(roots: &[PathBuf], max_bytes: u64) -> Result<PathBuf, String> {
    let first = &roots[0];
    let parent = first
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    let base_stem = if roots.len() == 1 {
        let name = if first.is_dir() {
            first.file_name()
        } else {
            first.file_stem().or_else(|| first.file_name())
        };
        name.and_then(|n| n.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("arsiv")
            .to_string()
    } else {
        let lead = first
            .file_stem()
            .or_else(|| first.file_name())
            .and_then(|n| n.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("arsiv");
        format!("{lead}-{}-oge", roots.len())
    };
    let out_path = unique_output_path(&parent, &base_stem, "zip")?;
    if let Err(err) = write_bounded_zip(roots, &out_path, max_bytes) {
        let _ = std::fs::remove_file(&out_path);
        return Err(format!("{err:#}"));
    }
    Ok(out_path)
}

/// Allocates a collision-free file path `<dir>/<base>.<ext>`, suffixing `_2`, `_3`, ... so
/// existing user files are NEVER overwritten.
pub(crate) fn unique_output_path(dir: &Path, base: &str, ext: &str) -> Result<PathBuf, String> {
    let clean_base = base.trim();
    let stem = if clean_base.is_empty() {
        "aurora_out"
    } else {
        clean_base
    };
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return Ok(first);
    }
    for n in 2..=MAX_COLLISION_SUFFIX {
        let cand = dir.join(format!("{stem}_{n}.{ext}"));
        if !cand.exists() {
            return Ok(cand);
        }
    }
    Err("Benzersiz çıktı dosya adı oluşturulamadı.".into())
}

fn decode_image_any(path: &Path) -> Result<DynamicImage, String> {
    if let Ok(img) = image::open(path) {
        return Ok(img);
    }
    decode_image_via_wic(path)
        .ok_or_else(|| "Görsel çözümlenemedi veya desteklenmeyen biçim.".to_string())
}

/// Decodes `.webp`, `.ico`, `.gif`, `.tiff` and other Windows-supported images via WIC.
fn decode_image_via_wic(path: &Path) -> Option<DynamicImage> {
    struct WicComGuard(bool);
    impl Drop for WicComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: Matches `CoInitializeEx` succeeded on this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    // SAFETY: Initializes COM STA (tolerable if already initialized), decodes frame 0 via WIC
    // into a stack-allocated 32bpp RGBA buffer whose length matches `stride * height`.
    unsafe {
        let hr_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _com = WicComGuard(hr_init.is_ok());

        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let wpath = HSTRING::from(path.as_os_str());
        let decoder = factory
            .CreateDecoderFromFilename(&wpath, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;

        let mut w = 0u32;
        let mut h = 0u32;
        converter.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > MAX_VP8L_DIM || h > MAX_VP8L_DIM {
            return None;
        }
        let stride = w.checked_mul(4)?;
        let byte_len = (stride as usize).checked_mul(h as usize)?;
        let mut pixels = vec![0u8; byte_len];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;
        RgbaImage::from_raw(w, h, pixels).map(DynamicImage::ImageRgba8)
    }
}

fn encode_jpeg_opaque(img: &DynamicImage, out_path: &Path) -> Result<(), String> {
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let mut rgb = RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = u16::from(px[3]);
        let inv = 255u16.saturating_sub(a);
        let r = ((u16::from(px[0]) * a + 255 * inv + 127) / 255) as u8;
        let g = ((u16::from(px[1]) * a + 255 * inv + 127) / 255) as u8;
        let b = ((u16::from(px[2]) * a + 255 * inv + 127) / 255) as u8;
        rgb.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    let file = File::create(out_path).map_err(|e| format!("JPG dosyası oluşturulamadı: {e}"))?;
    let mut writer = BufWriter::new(file);
    let mut enc = JpegEncoder::new_with_quality(&mut writer, 92);
    enc.encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("JPG kodlama hatası: {e}"))?;
    writer.flush().map_err(|e| format!("JPG yazma hatası: {e}"))
}

/// Resizes cleanly to fit inside `256x256` RGBA and writes a standard Windows Vista+ PNG-in-ICO.
fn encode_png_in_ico_256(img: &DynamicImage, out_path: &Path) -> Result<(), String> {
    let fitted = img.resize(ICO_TARGET_PX, ICO_TARGET_PX, FilterType::Lanczos3);
    let src_rgba = fitted.to_rgba8();
    let mut canvas = RgbaImage::from_pixel(ICO_TARGET_PX, ICO_TARGET_PX, Rgba([0, 0, 0, 0]));
    let ox = (ICO_TARGET_PX.saturating_sub(src_rgba.width())) / 2;
    let oy = (ICO_TARGET_PX.saturating_sub(src_rgba.height())) / 2;
    for (x, y, px) in src_rgba.enumerate_pixels() {
        canvas.put_pixel(ox + x, oy + y, *px);
    }

    let mut png_bytes: Vec<u8> = Vec::new();
    DynamicImage::ImageRgba8(canvas)
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .map_err(|e| format!("ICO PNG verisi kodlanamadı: {e}"))?;
    let png_len =
        u32::try_from(png_bytes.len()).map_err(|_| "ICO boyutu sınırı aşıldı.".to_string())?;

    let mut header = [0u8; 22];
    // ICONDIR: reserved(0), type(1=ICO), count(1)
    header[2..4].copy_from_slice(&1u16.to_le_bytes());
    header[4..6].copy_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY: width=0 (256), height=0 (256), colors=0, reserved=0, planes=1, bpp=32
    header[10..12].copy_from_slice(&1u16.to_le_bytes());
    header[12..14].copy_from_slice(&32u16.to_le_bytes());
    header[14..18].copy_from_slice(&png_len.to_le_bytes());
    header[18..22].copy_from_slice(&22u32.to_le_bytes());

    let file = File::create(out_path).map_err(|e| format!("ICO dosyası oluşturulamadı: {e}"))?;
    let mut writer = BufWriter::new(file);
    writer
        .write_all(&header)
        .and_then(|()| writer.write_all(&png_bytes))
        .and_then(|()| writer.flush())
        .map_err(|e| format!("ICO yazma hatası: {e}"))
}

/// Encodes an RFC 9649 compliant lossless WebP (`RIFF` / `WEBP` / `VP8L`) with zero extra crates.
fn encode_lossless_webp(img: &DynamicImage, out_path: &Path) -> Result<(), String> {
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 || w > MAX_VP8L_DIM || h > MAX_VP8L_DIM {
        return Err("WebP boyut sınırı (1..16384 px) aşıldı.".into());
    }
    let first_alpha = rgba.as_raw().get(3).copied().unwrap_or(255);
    let constant_alpha = rgba.pixels().all(|p| p[3] == first_alpha);
    let alpha_is_used = !(constant_alpha && first_alpha == 255);

    let mut bw = LsbBitWriter::with_capacity((w as usize) * (h as usize) * 4 + 64);
    bw.write_bits(0, 1); // transform_present = 0
    bw.write_bits(0, 1); // color_cache_used = 0
    bw.write_bits(0, 1); // meta_prefix_codes = 0

    // 1. Green (280 symbols: 0..255 length 8, 256..279 length 0)
    write_vp8l_uniform_8bit_code(&mut bw, true);
    // 2. Red & 3. Blue (256 symbols: all length 8)
    write_vp8l_uniform_8bit_code(&mut bw, false);
    write_vp8l_uniform_8bit_code(&mut bw, false);
    // 4. Alpha (1-symbol simple code if constant, else uniform 8-bit)
    if constant_alpha {
        write_vp8l_single_symbol_code(&mut bw, first_alpha);
    } else {
        write_vp8l_uniform_8bit_code(&mut bw, false);
    }
    // 5. Distance (unused literal stream -> 1-symbol simple code = 0)
    write_vp8l_single_symbol_code(&mut bw, 0);

    // VP8L pixel channel order is G, R, B, A with bit-reversed canonical 8-bit codes.
    for px in rgba.pixels() {
        bw.write_bits(u32::from(px[1].reverse_bits()), 8);
        bw.write_bits(u32::from(px[0].reverse_bits()), 8);
        bw.write_bits(u32::from(px[2].reverse_bits()), 8);
        if !constant_alpha {
            bw.write_bits(u32::from(px[3].reverse_bits()), 8);
        }
    }
    let stream = bw.finish();

    let payload_len = u32::try_from(5usize.saturating_add(stream.len()))
        .map_err(|_| "WebP boyutu sınırı aşıldı.".to_string())?;
    let pad = usize::from(payload_len % 2 == 1);
    let riff_size = payload_len
        .checked_add(12 + pad as u32)
        .ok_or_else(|| "WebP RIFF boyutu taştı.".to_string())?;

    let packed_hdr =
        ((w - 1) & 0x3FFF) | (((h - 1) & 0x3FFF) << 14) | (u32::from(alpha_is_used) << 28);

    let file = File::create(out_path).map_err(|e| format!("WebP dosyası oluşturulamadı: {e}"))?;
    let mut writer = BufWriter::new(file);
    writer
        .write_all(b"RIFF")
        .and_then(|()| writer.write_all(&riff_size.to_le_bytes()))
        .and_then(|()| writer.write_all(b"WEBP"))
        .and_then(|()| writer.write_all(b"VP8L"))
        .and_then(|()| writer.write_all(&payload_len.to_le_bytes()))
        .and_then(|()| writer.write_all(&[0x2F]))
        .and_then(|()| writer.write_all(&packed_hdr.to_le_bytes()))
        .and_then(|()| writer.write_all(&stream))
        .and_then(|()| {
            if pad == 1 {
                writer.write_all(&[0])
            } else {
                Ok(())
            }
        })
        .and_then(|()| writer.flush())
        .map_err(|e| format!("WebP yazma hatası: {e}"))
}

fn write_vp8l_single_symbol_code(bw: &mut LsbBitWriter, sym: u8) {
    bw.write_bits(1, 1); // simple code
    bw.write_bits(0, 1); // 1 symbol
    if sym <= 1 {
        bw.write_bits(0, 1); // 1-bit symbol
        bw.write_bits(u32::from(sym), 1);
    } else {
        bw.write_bits(1, 1); // 8-bit symbol
        bw.write_bits(u32::from(sym), 8);
    }
}

fn write_vp8l_uniform_8bit_code(bw: &mut LsbBitWriter, with_24_trailing_zeros: bool) {
    bw.write_bits(0, 1); // normal prefix code
    bw.write_bits(15, 4); // num_code_lengths = 4 + 15 = 19
                          // kCodeLengthCodeOrder: [17, 18, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    if with_24_trailing_zeros {
        for idx in 0..19 {
            let len = match idx {
                1 => 2,  // symbol 18 (repeat zero 11..138)
                10 => 2, // symbol 8 (literal length 8)
                18 => 1, // symbol 16 (repeat previous length 3..6)
                _ => 0,
            };
            bw.write_bits(len, 3);
        }
        bw.write_bits(0, 1); // use_max_symbol = 0
                             // Canonical LSB-first codes: sym 16 -> 0 (1b), sym 8 -> 0b01 (2b), sym 18 -> 0b11 (2b)
        bw.write_bits(0b01, 2); // length 8 x1
        for _ in 0..42 {
            bw.write_bits(0, 1); // sym 16
            bw.write_bits(3, 2); // repeat 6 -> 42 * 6 = 252
        }
        bw.write_bits(0, 1); // sym 16
        bw.write_bits(0, 2); // repeat 3 -> total 256
        bw.write_bits(0b11, 2); // sym 18
        bw.write_bits(13, 7); // repeat 11 + 13 = 24 zeros -> total 280
    } else {
        for idx in 0..19 {
            let len = if idx == 10 || idx == 18 { 1 } else { 0 };
            bw.write_bits(len, 3);
        }
        bw.write_bits(0, 1); // use_max_symbol = 0
                             // Canonical LSB-first codes: sym 8 -> 0 (1b), sym 16 -> 1 (1b)
        bw.write_bits(0, 1); // length 8 x1
        for _ in 0..42 {
            bw.write_bits(1, 1); // sym 16
            bw.write_bits(3, 2); // repeat 6 -> 252
        }
        bw.write_bits(1, 1); // sym 16
        bw.write_bits(0, 2); // repeat 3 -> total 256
    }
}

struct LsbBitWriter {
    out: Vec<u8>,
    acc: u64,
    bits: u8,
}

impl LsbBitWriter {
    fn with_capacity(cap: usize) -> Self {
        Self {
            out: Vec::with_capacity(cap),
            acc: 0,
            bits: 0,
        }
    }

    #[inline]
    fn write_bits(&mut self, val: u32, nbits: u8) {
        let mask = if nbits >= 32 {
            u64::from(u32::MAX)
        } else {
            (1u64 << nbits) - 1
        };
        self.acc |= (u64::from(val) & mask) << self.bits;
        self.bits += nbits;
        while self.bits >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.bits -= 8;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("aurora_file_convert_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_sample_png(path: &Path, w: u32, h: u32) {
        let mut img = RgbaImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = Rgba([
                ((x * 13) % 256) as u8,
                ((y * 17) % 256) as u8,
                180,
                if x < w / 2 { 255 } else { 160 },
            ]);
        }
        DynamicImage::ImageRgba8(img)
            .save_with_format(path, ImageFormat::Png)
            .unwrap();
    }

    #[test]
    fn converts_png_to_jpg_bmp_ico_and_webp_without_overwriting_originals() {
        let dir = make_temp_dir("img");
        let src = dir.join("kapak_görsel.png");
        write_sample_png(&src, 64, 48);
        let src_s = src.to_string_lossy().to_string();

        // 1. PNG -> JPG + non-overwriting collision suffixing (_2, _3)
        let jpg1 = convert_or_zip_paths(std::slice::from_ref(&src_s), Some("jpg")).unwrap();
        assert_eq!(jpg1.file_name().unwrap(), "kapak_görsel_converted.jpg");
        let dec_jpg = image::open(&jpg1).unwrap();
        assert_eq!((dec_jpg.width(), dec_jpg.height()), (64, 48));

        let jpg2 = convert_or_zip_paths(std::slice::from_ref(&src_s), Some("jpeg")).unwrap();
        assert_eq!(jpg2.file_name().unwrap(), "kapak_görsel_converted_2.jpg");
        let jpg3 = convert_or_zip_paths(std::slice::from_ref(&src_s), Some("jpg")).unwrap();
        assert_eq!(jpg3.file_name().unwrap(), "kapak_görsel_converted_3.jpg");
        assert!(src.exists());

        // 2. PNG -> BMP
        let bmp = convert_or_zip_paths(std::slice::from_ref(&src_s), Some("bmp")).unwrap();
        assert_eq!(bmp.file_name().unwrap(), "kapak_görsel_converted.bmp");
        let dec_bmp = image::open(&bmp).unwrap();
        assert_eq!((dec_bmp.width(), dec_bmp.height()), (64, 48));

        // 3. PNG -> 256x256 PNG-in-ICO
        let ico = convert_or_zip_paths(std::slice::from_ref(&src_s), Some("ico")).unwrap();
        assert_eq!(ico.file_name().unwrap(), "kapak_görsel_converted.ico");
        let ico_bytes = std::fs::read(&ico).unwrap();
        assert_eq!(&ico_bytes[0..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico_bytes[6], 0); // 256px width
        assert_eq!(ico_bytes[7], 0); // 256px height
        assert_eq!(u16::from_le_bytes([ico_bytes[12], ico_bytes[13]]), 32);
        assert_eq!(
            u32::from_le_bytes([ico_bytes[18], ico_bytes[19], ico_bytes[20], ico_bytes[21]]),
            22
        );
        let embedded = image::load_from_memory(&ico_bytes[22..]).unwrap();
        assert_eq!((embedded.width(), embedded.height()), (256, 256));

        // 4. PNG -> Lossless VP8L WebP (semi-transparent + opaque 1-symbol alpha paths)
        let webp = convert_or_zip_paths(std::slice::from_ref(&src_s), Some("webp")).unwrap();
        assert_eq!(webp.file_name().unwrap(), "kapak_görsel_converted.webp");
        let webp_bytes = std::fs::read(&webp).unwrap();
        assert_eq!(&webp_bytes[0..4], b"RIFF");
        assert_eq!(&webp_bytes[8..12], b"WEBP");
        assert_eq!(&webp_bytes[12..16], b"VP8L");
        assert_eq!(webp_bytes[20], 0x2F);
        // If Windows WebP WIC codec is present on this host, verify pixel-exact round-trip!
        if let Some(dec_webp) = decode_image_via_wic(&webp) {
            assert_eq!((dec_webp.width(), dec_webp.height()), (64, 48));
            let orig_rgba = image::open(&src).unwrap().to_rgba8();
            assert_eq!(orig_rgba.as_raw(), dec_webp.to_rgba8().as_raw());
        }

        // Opaque PNG -> WebP exercises 1-symbol constant alpha encoding
        let opaque_png = dir.join("opak.png");
        let opaque_img = RgbaImage::from_pixel(16, 12, Rgba([40, 120, 220, 255]));
        DynamicImage::ImageRgba8(opaque_img)
            .save_with_format(&opaque_png, ImageFormat::Png)
            .unwrap();
        let opaque_webp =
            convert_or_zip_paths(&[opaque_png.to_string_lossy().to_string()], Some("webp"))
                .unwrap();
        if let Some(dec_op) = decode_image_via_wic(&opaque_webp) {
            assert_eq!((dec_op.width(), dec_op.height()), (16, 12));
            assert_eq!(dec_op.to_rgba8().get_pixel(0, 0).0, [40, 120, 220, 255]);
        }

        // 5. ICO -> PNG exercises Windows WIC decoder fallback cleanly
        let ico_to_png =
            convert_or_zip_paths(&[ico.to_string_lossy().to_string()], Some("png")).unwrap();
        let dec_ico_png = image::open(&ico_to_png).unwrap();
        assert_eq!((dec_ico_png.width(), dec_ico_png.height()), (256, 256));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zips_folders_non_images_and_multiple_files_beside_source_without_overwrite() {
        let dir = make_temp_dir("zip");
        let sub = dir.join("ProjeDosyaları");
        std::fs::create_dir_all(&sub).unwrap();
        let f1 = sub.join("notlar_ğüşiöç.txt");
        let f2 = dir.join("rapor.md");
        std::fs::write(&f1, b"Merhaba Aurora!").unwrap();
        std::fs::write(&f2, b"# Rapor").unwrap();

        // Folder -> <folder>.zip right beside folder, then _2.zip on collision
        let z1 = convert_or_zip_paths(&[sub.to_string_lossy().to_string()], Some("zip")).unwrap();
        assert_eq!(z1.parent().unwrap(), dir);
        assert_eq!(z1.file_name().unwrap(), "ProjeDosyaları.zip");
        let mut arc = zip::ZipArchive::new(File::open(&z1).unwrap()).unwrap();
        assert_eq!(arc.len(), 1);
        assert!(arc
            .by_index(0)
            .unwrap()
            .name()
            .contains("notlar_ğüşiöç.txt"));
        drop(arc);

        let z2 = convert_or_zip_paths(&[sub.to_string_lossy().to_string()], None).unwrap();
        assert_eq!(z2.file_name().unwrap(), "ProjeDosyaları_2.zip");

        // Non-image single file with "png" requested falls back safely to .zip
        let z3 = convert_or_zip_paths(&[f2.to_string_lossy().to_string()], Some("png")).unwrap();
        assert_eq!(z3.file_name().unwrap(), "rapor.zip");

        // Multiple files -> multi-item zip beside first source
        let z4 = convert_or_zip_paths(
            &[
                f2.to_string_lossy().to_string(),
                f1.to_string_lossy().to_string(),
            ],
            Some("zip"),
        )
        .unwrap();
        let arc4 = zip::ZipArchive::new(File::open(&z4).unwrap()).unwrap();
        assert_eq!(arc4.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_reveal_path_blocks_missing_unc_and_quote_injection() {
        assert!(sanitize_reveal_path(Path::new(r"\\server\share\evil.exe")).is_err());
        assert!(sanitize_reveal_path(Path::new(r"C:\nonexistent_aurora_99999.txt")).is_err());
        let dir = make_temp_dir("reveal");
        let ok = dir.join("test dosya.txt");
        std::fs::write(&ok, b"ok").unwrap();
        let cleaned = sanitize_reveal_path(&ok).unwrap();
        assert!(cleaned.ends_with("test dosya.txt"));
        assert!(!cleaned.starts_with(r"\\?\"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
