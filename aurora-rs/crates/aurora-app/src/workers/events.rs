//! Fast local background worker (`aurora-bg-fast`): lazy premultiplied BGRA icon extraction,
//! CoreAudio snapshots, brightness writes, privacy-respecting clipboard monitoring,
//! folder stack scanning, and local photo-frame BGRA decoding.

use std::path::Path;
use std::sync::Arc;

use aurora_design::BgraSurface;
use aurora_ui::{FolderStackEntry, FolderStackView};
use aurora_win32::{
    clipboard_has_excluded_format, friendly_folder_name, get_clipboard_text, post_wake_ui,
    read_folder_stack_entries_full, try_get_clipboard_image_png, BrightnessController,
    CoreAudioController,
};
use crossbeam_channel::{Receiver, Sender};
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerSetActiveScheme,
    PowerWriteACValueIndex, PowerWriteDCValueIndex,
};

const GUID_VIDEO_SUBGROUP: GUID = GUID::from_u128(0x7516_b95f_f776_4464_8c53_0616_7f40_cc99);
const GUID_VIDEO_BRIGHTNESS: GUID = GUID::from_u128(0xaded_5e82_b909_4619_9949_f5d7_1dac_0bcb);

struct LocalGuidGuard(*mut GUID);

impl Drop for LocalGuidGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Pointer was allocated by `PowerGetActiveScheme` and freed once with `LocalFree`.
            unsafe {
                let _ = LocalFree(HLOCAL(self.0.cast()));
            }
        }
    }
}

/// Reads the current Windows internal display brightness (`0..=100%`) using standard-user Power API.
pub fn read_internal_display_brightness() -> Option<u8> {
    let mut scheme_ptr: *mut GUID = std::ptr::null_mut();
    // SAFETY: `PowerGetActiveScheme` writes an OS-allocated `*mut GUID` wrapped immediately in `LocalGuidGuard`.
    let err = unsafe { PowerGetActiveScheme(None, &mut scheme_ptr) };
    if err.0 != 0 || scheme_ptr.is_null() {
        return None;
    }
    let _guard = LocalGuidGuard(scheme_ptr);
    let mut val = 0u32;
    // SAFETY: `scheme_ptr` is valid for the lifetime of `_guard`; reads current AC/DC brightness index.
    let ok_ac = unsafe {
        PowerReadACValueIndex(
            None,
            Some(scheme_ptr),
            Some(&GUID_VIDEO_SUBGROUP),
            Some(&GUID_VIDEO_BRIGHTNESS),
            &mut val,
        )
    }
    .0 == 0;
    if ok_ac {
        return Some(val.min(100) as u8);
    }
    // SAFETY: `scheme_ptr` is valid for the lifetime of `_guard`.
    let ok_dc = unsafe {
        PowerReadDCValueIndex(
            None,
            Some(scheme_ptr),
            Some(&GUID_VIDEO_SUBGROUP),
            Some(&GUID_VIDEO_BRIGHTNESS),
            &mut val,
        )
    } == 0;
    ok_dc.then_some(val.min(100) as u8)
}

/// Adjusts the Windows internal laptop display brightness (`0..=100%`) with zero UAC via Power API.
pub fn set_internal_display_brightness(pct: u8) -> bool {
    let clamped = u32::from(pct.min(100));
    let mut scheme_ptr: *mut GUID = std::ptr::null_mut();
    // SAFETY: `PowerGetActiveScheme` writes an OS-allocated `*mut GUID` wrapped immediately in `LocalGuidGuard`.
    let err = unsafe { PowerGetActiveScheme(None, &mut scheme_ptr) };
    if err.0 != 0 || scheme_ptr.is_null() {
        return false;
    }
    let _guard = LocalGuidGuard(scheme_ptr);
    // SAFETY: `scheme_ptr` is valid; standard-user Power API updates active AC/DC video brightness.
    unsafe {
        let ac_ok = PowerWriteACValueIndex(
            None,
            scheme_ptr,
            Some(&GUID_VIDEO_SUBGROUP),
            Some(&GUID_VIDEO_BRIGHTNESS),
            clamped,
        )
        .0 == 0;
        let dc_ok = PowerWriteDCValueIndex(
            None,
            scheme_ptr,
            Some(&GUID_VIDEO_SUBGROUP),
            Some(&GUID_VIDEO_BRIGHTNESS),
            clamped,
        ) == 0;
        if ac_ok || dc_ok {
            let _ = PowerSetActiveScheme(None, Some(scheme_ptr));
            return true;
        }
    }
    false
}

use crate::shell::icon_loader::{extract_best_dock_icon_bgra, extract_best_tray_icon_bgra};

use super::{BgCommand, BgReply, ComApartmentGuard};

/// Spawns `aurora-bg-fast` for sub-50ms local hardware/filesystem/icon commands.
pub fn spawn_fast_worker(
    fast_rx: Receiver<BgCommand>,
    reply_tx: Sender<BgReply>,
    wake_hwnd: isize,
    brightness: Arc<BrightnessController>,
) {
    let _ = std::thread::Builder::new()
        .name("aurora-bg-fast".into())
        .spawn(move || {
            let _com = ComApartmentGuard::enter();
            let mut bg_audio: Option<CoreAudioController> = None;
            let mut last_clip_text = String::new();
            let mut last_clip_img_len = 0usize;

            while let Ok(cmd) = fast_rx.recv() {
                match cmd {
                    BgCommand::ExtractIconBgra {
                        key,
                        hwnd,
                        exe_path,
                        aumid,
                        fallback_path,
                        size_px,
                    } => {
                        if let Some(surface) = extract_best_dock_icon_bgra(
                            hwnd,
                            &exe_path,
                            aumid.as_deref(),
                            fallback_path.as_deref(),
                            size_px,
                        ) {
                            let _ = reply_tx.send(BgReply::IconBgraReady {
                                key,
                                surface,
                                is_tray: false,
                            });
                            post_wake_ui(wake_hwnd);
                        }
                    }
                    BgCommand::ExtractTrayIconBgra {
                        key,
                        exe_path,
                        pid,
                        fallback_path,
                        tray_icon_b64,
                        size_px,
                    } => {
                        if let Some(surface) = extract_best_tray_icon_bgra(
                            &exe_path,
                            pid,
                            fallback_path.as_deref(),
                            tray_icon_b64.as_deref(),
                            size_px,
                        ) {
                            let _ = reply_tx.send(BgReply::IconBgraReady {
                                key,
                                surface,
                                is_tray: true,
                            });
                            post_wake_ui(wake_hwnd);
                        }
                    }
                    BgCommand::RefreshAudioSnapshot {
                        include_sessions,
                        allow_bt_hfp_mic,
                    } => {
                        let audio = bg_audio.get_or_insert_with(CoreAudioController::new);
                        let snap = audio.get_snapshot_opts(include_sessions, allow_bt_hfp_mic);
                        let _ = reply_tx.send(BgReply::AudioSnapshot(snap));
                        post_wake_ui(wake_hwnd);
                    }
                    BgCommand::SetMonitorBrightness { id, pct } => {
                        let mut snap = brightness.snapshot();
                        if snap.is_empty() {
                            let disc = brightness.discover();
                            if !disc.is_empty() {
                                snap = disc.clone();
                                let _ = reply_tx.send(BgReply::Brightness(disc));
                                post_wake_ui(wake_hwnd);
                            }
                        }
                        if snap.iter().any(|m| m.id == id) {
                            brightness.set_brightness(&id, pct);
                        } else if !snap.is_empty() {
                            for m in &snap {
                                brightness.set_brightness(&m.id, pct);
                            }
                        }
                        if id == "internal" || snap.is_empty() {
                            let _ = set_internal_display_brightness(pct);
                        }
                    }
                    BgCommand::ReadFolderStack { path } => {
                        let raw = read_folder_stack_entries_full(&path, 28);
                        let entries = raw
                            .into_iter()
                            .map(|e| FolderStackEntry {
                                name: e.name,
                                path: e.path,
                                is_dir: e.is_dir,
                                size_label: e.size_label,
                            })
                            .collect();
                        let view = FolderStackView {
                            display_name: friendly_folder_name(&path),
                            folder_path: path,
                            entries,
                        };
                        let _ = reply_tx.send(BgReply::FolderStackReady(view));
                        post_wake_ui(wake_hwnd);
                    }
                    BgCommand::LoadWidgetPhoto { widget_id, path } => {
                        if let Some(surface) = decode_widget_photo_bgra(&path) {
                            let _ = reply_tx.send(BgReply::WidgetPhotoReady {
                                widget_id,
                                path,
                                surface,
                            });
                            post_wake_ui(wake_hwnd);
                        }
                    }
                    BgCommand::DecodeMediaArtwork { track_key, bytes } => {
                        if let Some(surface) = super::qr_zip::decode_media_artwork_bgra(&bytes) {
                            let _ =
                                reply_tx.send(BgReply::MediaArtworkReady { track_key, surface });
                            post_wake_ui(wake_hwnd);
                        }
                    }
                    BgCommand::CheckClipboard => {
                        if clipboard_has_excluded_format() {
                            continue;
                        }
                        if let Some(txt) = get_clipboard_text() {
                            if !txt.is_empty() && txt != last_clip_text {
                                last_clip_text = txt.clone();
                                let _ = reply_tx.send(BgReply::ClipboardText { text: txt });
                                post_wake_ui(wake_hwnd);
                            }
                        } else if let Some((w, h, png, thumb)) = try_get_clipboard_image_png() {
                            if png.len() != last_clip_img_len {
                                last_clip_img_len = png.len();
                                let _ = reply_tx.send(BgReply::ClipboardImage {
                                    width: w,
                                    height: h,
                                    png_bytes: png,
                                    thumb_b64: thumb,
                                });
                                post_wake_ui(wake_hwnd);
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
}

/// Decodes a local widget photo directly to premultiplied BGRA (max 512px) for GPU upload.
pub fn decode_widget_photo_bgra(path_str: &str) -> Option<BgraSurface> {
    let path = Path::new(path_str);
    if !path.is_file() {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > 24 * 1024 * 1024 {
        return None;
    }
    let img = image::open(path).ok()?;
    let resized = img.thumbnail(512, 512);
    let rgba = resized.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for px in rgba.pixels() {
        let a = u16::from(px[3]);
        let b = ((u16::from(px[2]) * a + 127) / 255) as u8;
        let g = ((u16::from(px[1]) * a + 127) / 255) as u8;
        let r = ((u16::from(px[0]) * a + 127) / 255) as u8;
        pixels.extend_from_slice(&[b, g, r, px[3]]);
    }
    let surface = BgraSurface {
        width: w,
        height: h,
        pixels,
    };
    surface.is_valid().then_some(surface)
}
