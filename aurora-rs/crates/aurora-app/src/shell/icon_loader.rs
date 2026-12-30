//! Fast premultiplied BGRA icon loader for Dock apps, pinned shortcuts, and System Tray items.
//!
//! Supports direct `IShellItemImageFactory` / `HWND` / AUMID extraction via `aurora-win32`,
//! live PID image-path fallback, pure-Rust RFC-4648 base64 decoding for live `WM_COPYDATA`
//! tray PNG snapshots, and bounded startup priming so visible Dock icons render crisply on
//! Frame 1 without permanent monogram placeholders.

use std::time::{Duration, Instant};

use aurora_core::{BackgroundTrayApp, DockAppGroup};
use aurora_design::BgraSurface;
use aurora_win32::{
    extract_icon_bgra, extract_icon_bgra_premultiplied, extract_icon_bgra_premultiplied_for_hwnd,
    query_process_image,
};

use crate::state::AppState;
use crate::workers::{BgCommand, BgSender};

/// Default extracted icon pixel dimension for crisp Dock icons across 100%–200% DPI.
pub const DOCK_ICON_EXTRACT_PX: u32 = 96;
/// Default extracted icon pixel dimension for crisp System Tray icons across 100%–200% DPI.
pub const TRAY_ICON_EXTRACT_PX: u32 = 32;
/// Maximum synchronous startup prime budget so cold launch stays well under `< 250 ms`.
const STARTUP_PRIME_BUDGET: Duration = Duration::from_millis(85);
/// Maximum visible Dock icons primed synchronously before Frame 1.
const STARTUP_PRIME_MAX_ICONS: usize = 10;

/// Extracts the highest-quality premultiplied BGRA icon for a Dock app group (running or pinned).
pub fn extract_best_dock_icon_bgra(
    hwnd: Option<isize>,
    exe_path: &str,
    aumid: Option<&str>,
    fallback_path: Option<&str>,
    size_px: u32,
) -> Option<BgraSurface> {
    let target = size_px.clamp(16, 128);

    if let Some(icon) = extract_icon_bgra_premultiplied_for_hwnd(hwnd, exe_path, aumid, target) {
        let surface = BgraSurface {
            width: icon.width,
            height: icon.height,
            pixels: icon.pixels,
        };
        if surface.is_valid() {
            return Some(surface);
        }
    }

    if let Some(fb) = fallback_path.map(str::trim).filter(|s| !s.is_empty()) {
        if !fb.eq_ignore_ascii_case(exe_path.trim()) {
            if let Some(icon) = extract_icon_bgra_premultiplied(fb, target) {
                let surface = BgraSurface {
                    width: icon.width,
                    height: icon.height,
                    pixels: icon.pixels,
                };
                if surface.is_valid() {
                    return Some(surface);
                }
            }
        }
    }

    if let Some(h) = hwnd.filter(|&raw| raw != 0) {
        if let Some((w, h_px, premul)) = extract_icon_bgra(Some(h), exe_path) {
            if let Some(surface) = BgraSurface::from_premultiplied_bgra(w, h_px, premul) {
                return Some(surface);
            }
        }
    }

    None
}

/// Extracts the highest-quality premultiplied BGRA icon for a System Tray application.
///
/// Order:
/// 1. High-DPI shell icon from `exe_path` (`IShellItemImageFactory` / `SHGetFileInfoW`).
/// 2. Live process image path queried from `pid` when `exe_path` is empty or unresolvable.
/// 3. Resolved installed-app fallback path (`appsfolder:<AUMID>`) for sandboxed Store tray apps.
/// 4. Captured live `WM_COPYDATA` tray PNG snapshot (`tray_icon_b64`) decoded directly to
///    premultiplied BGRA (handles ACL-protected / sandboxed tray apps cleanly!).
pub fn extract_best_tray_icon_bgra(
    exe_path: &str,
    pid: u32,
    fallback_path: Option<&str>,
    tray_icon_b64: Option<&str>,
    size_px: u32,
) -> Option<BgraSurface> {
    let target = size_px.clamp(16, 128);
    let trimmed = exe_path.trim();

    if !trimmed.is_empty() {
        if let Some(icon) = extract_icon_bgra_premultiplied(trimmed, target) {
            let surface = BgraSurface {
                width: icon.width,
                height: icon.height,
                pixels: icon.pixels,
            };
            if surface.is_valid() {
                return Some(surface);
            }
        }
    }

    if pid != 0 {
        let (_, proc_path) = query_process_image(pid);
        let p = proc_path.trim();
        if !p.is_empty() && !p.eq_ignore_ascii_case(trimmed) {
            if let Some(icon) = extract_icon_bgra_premultiplied(p, target) {
                let surface = BgraSurface {
                    width: icon.width,
                    height: icon.height,
                    pixels: icon.pixels,
                };
                if surface.is_valid() {
                    return Some(surface);
                }
            }
        }
    }

    if let Some(fb) = fallback_path.map(str::trim).filter(|s| !s.is_empty()) {
        if !fb.eq_ignore_ascii_case(trimmed) {
            if let Some(icon) = extract_icon_bgra_premultiplied(fb, target) {
                let surface = BgraSurface {
                    width: icon.width,
                    height: icon.height,
                    pixels: icon.pixels,
                };
                if surface.is_valid() {
                    return Some(surface);
                }
            }
        }
    }

    if let Some(b64) = tray_icon_b64.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(surface) = decode_tray_icon_b64_to_bgra(b64, target) {
            return Some(surface);
        }
    }

    None
}

/// Canonical atlas key for a System Tray app so `aurora-app` and `aurora-ui` stay 100% aligned.
pub fn tray_icon_atlas_key(app: &BackgroundTrayApp) -> String {
    aurora_ui::canonical_tray_icon_key(app)
}

/// Computes a compact request signature for a Dock group so icons retry automatically whenever
/// an app launches (`hwnd` appears), gains an `aumid`, or has its pinned path healed.
pub fn dock_icon_request_sig(g: &DockAppGroup, fallback_path: Option<&str>) -> String {
    let hwnd = g.windows.first().map(|w| w.hwnd).unwrap_or(0);
    let aumid = g.aumid.as_deref().unwrap_or("");
    let fb = fallback_path.unwrap_or("");
    format!("{}|{}|{}|{}", hwnd, g.executable_path, aumid, fb)
}

/// Synchronously primes up to `STARTUP_PRIME_MAX_ICONS` visible Dock icons within a strict
/// `85 ms` budget before Frame 1 so startup Dock icons appear immediately without monogram flash.
pub fn prime_visible_dock_icons(
    groups: &[DockAppGroup],
    resolve_fallback: impl Fn(&DockAppGroup) -> Option<String>,
) -> Vec<(String, BgraSurface)> {
    let started = Instant::now();
    let mut ready = Vec::new();
    for g in groups.iter().take(STARTUP_PRIME_MAX_ICONS) {
        if started.elapsed() >= STARTUP_PRIME_BUDGET {
            break;
        }
        let hwnd = g.windows.first().map(|w| w.hwnd);
        let fb = resolve_fallback(g);
        if let Some(surface) = extract_best_dock_icon_bgra(
            hwnd,
            &g.executable_path,
            g.aumid.as_deref(),
            fb.as_deref(),
            DOCK_ICON_EXTRACT_PX,
        ) {
            ready.push((g.group_key.clone(), surface));
        }
    }
    ready
}

struct DockIconReq {
    key: String,
    hwnd: Option<isize>,
    exe_path: String,
    aumid: Option<String>,
    fallback_path: Option<String>,
    sig: String,
}

/// Queues premultiplied BGRA icon extraction for any Dock group without a loaded icon yet.
pub fn request_missing_dock_icons(state: &mut AppState, bg_tx: &BgSender) {
    let requests: Vec<DockIconReq> = state
        .shell
        .dock_groups
        .iter()
        .filter(|g| !state.shell.icon_loaded.contains(&g.group_key))
        .filter_map(|g| {
            let fb = state.shell.resolve_launch_fallback(
                &g.executable_path,
                &g.display_name,
                g.aumid.as_deref(),
            );
            let sig = dock_icon_request_sig(g, fb.as_deref());
            if state
                .shell
                .icon_request_sigs
                .get(&g.group_key)
                .is_some_and(|prev| prev == &sig)
            {
                return None;
            }
            Some(DockIconReq {
                key: g.group_key.clone(),
                hwnd: g.windows.first().map(|w| w.hwnd),
                exe_path: g.executable_path.clone(),
                aumid: g.aumid.clone(),
                fallback_path: fb,
                sig,
            })
        })
        .collect();
    for req in requests {
        state
            .shell
            .icon_request_sigs
            .insert(req.key.clone(), req.sig);
        let _ = bg_tx.try_send(BgCommand::ExtractIconBgra {
            key: req.key,
            hwnd: req.hwnd,
            exe_path: req.exe_path,
            aumid: req.aumid,
            fallback_path: req.fallback_path,
            size_px: DOCK_ICON_EXTRACT_PX,
        });
    }
}

struct TrayIconReq {
    key: String,
    exe_path: String,
    pid: u32,
    fallback_path: Option<String>,
    tray_icon_b64: Option<String>,
    sig: String,
}

/// Queues premultiplied BGRA icon extraction for every discovered System Tray app.
pub fn request_missing_tray_icons(state: &mut AppState, bg_tx: &BgSender) {
    let requests: Vec<TrayIconReq> = state
        .notifications
        .tray_apps
        .iter()
        .filter_map(|app| {
            let key = tray_icon_atlas_key(app);
            if state.shell.tray_icon_loaded.contains(&key) {
                return None;
            }
            let fb = state
                .shell
                .resolve_launch_fallback(&app.executable_path, &app.name, None);
            let sig = format!(
                "{}|{}|{}|{}",
                app.executable_path,
                app.process_id,
                fb.as_deref().unwrap_or(""),
                app.tray_icon_b64.as_ref().map_or(0, String::len)
            );
            if state
                .shell
                .tray_icon_request_sigs
                .get(&key)
                .is_some_and(|prev| prev == &sig)
            {
                return None;
            }
            Some(TrayIconReq {
                key,
                exe_path: app.executable_path.clone(),
                pid: app.process_id,
                fallback_path: fb,
                tray_icon_b64: app.tray_icon_b64.clone(),
                sig,
            })
        })
        .collect();
    for req in requests {
        state
            .shell
            .tray_icon_request_sigs
            .insert(req.key.clone(), req.sig);
        let _ = bg_tx.try_send(BgCommand::ExtractTrayIconBgra {
            key: req.key,
            exe_path: req.exe_path,
            pid: req.pid,
            fallback_path: req.fallback_path,
            tray_icon_b64: req.tray_icon_b64,
            size_px: TRAY_ICON_EXTRACT_PX,
        });
    }
}

/// Lazily queues premultiplied BGRA icon extraction for up to 14 visible OmniSearch installed
/// apps so OmniSearch rows display crisp native Windows icons instead of generic glyphs.
pub fn request_missing_omni_icons(
    omni: &aurora_ui::OmniSearchState,
    state: &mut AppState,
    bg_tx: &BgSender,
) {
    if !omni.open {
        return;
    }
    let to_req: Vec<(String, String, Option<String>)> = omni
        .last_eval
        .items
        .iter()
        .take(14)
        .filter_map(|item| {
            let key = item.icon_key.as_deref()?;
            if state.shell.icon_loaded.contains(key)
                || state.shell.icon_request_sigs.contains_key(key)
            {
                return None;
            }
            let app = state
                .shell
                .installed_apps
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(key))?;
            let lp = app.launch_path.trim();
            let is_appsfolder = lp.len() >= 11 && lp[..11].eq_ignore_ascii_case("appsfolder:");
            let aumid = if is_appsfolder {
                Some(lp[11..].trim().to_string())
            } else if app.kind.eq_ignore_ascii_case("uwp") {
                Some(lp.to_string())
            } else {
                None
            };
            Some((key.to_string(), app.launch_path.clone(), aumid))
        })
        .collect();
    for (key, exe_path, aumid) in to_req {
        state
            .shell
            .icon_request_sigs
            .insert(key.clone(), exe_path.clone());
        let _ = bg_tx.try_send(BgCommand::ExtractIconBgra {
            key,
            hwnd: None,
            exe_path,
            aumid,
            fallback_path: None,
            size_px: TRAY_ICON_EXTRACT_PX,
        });
    }
}

/// Decodes a base64-encoded PNG/ICO image (optionally prefixed with `data:image/...;base64,`)
/// into a premultiplied BGRA [`BgraSurface`] scaled cleanly to `size_px`.
pub fn decode_tray_icon_b64_to_bgra(raw_b64: &str, size_px: u32) -> Option<BgraSurface> {
    let payload = raw_b64
        .trim()
        .split_once("base64,")
        .map(|(_, rest)| rest)
        .unwrap_or(raw_b64.trim());
    let bytes = decode_base64_bytes(payload)?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let img = image::load_from_memory(&bytes).ok()?;
    let target = size_px.clamp(16, 128);
    let resized = if img.width() != target || img.height() != target {
        img.resize_exact(target, target, image::imageops::FilterType::Lanczos3)
            .to_rgba8()
    } else {
        img.to_rgba8()
    };
    let (w, h) = (resized.width(), resized.height());
    let mut pixels = Vec::with_capacity((w as usize).saturating_mul(h as usize).saturating_mul(4));
    let mut visible = 0usize;
    for px in resized.pixels() {
        let a = px[3];
        if a >= 16 {
            visible += 1;
        }
        let a16 = u16::from(a);
        let b = ((u16::from(px[2]) * a16 + 127) / 255) as u8;
        let g = ((u16::from(px[1]) * a16 + 127) / 255) as u8;
        let r = ((u16::from(px[0]) * a16 + 127) / 255) as u8;
        pixels.extend_from_slice(&[b, g, r, a]);
    }
    if visible < 8 {
        return None;
    }
    BgraSurface::from_premultiplied_bgra(w, h, pixels)
}

/// Zero-dependency RFC-4648 base64 decoder ignoring ASCII whitespace.
pub fn decode_base64_bytes(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() / 4).saturating_mul(3));
    let mut buf = [0u8; 4];
    let mut count = 0usize;
    let mut pad = 0usize;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            pad += 1;
            buf[count] = 0;
            count += 1;
        } else {
            if pad > 0 {
                return None;
            }
            let val = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' | b'-' => 62,
                b'/' | b'_' => 63,
                _ => return None,
            };
            buf[count] = val;
            count += 1;
        }
        if count == 4 {
            out.push((buf[0] << 2) | (buf[1] >> 4));
            if pad < 2 {
                out.push((buf[1] << 4) | (buf[2] >> 2));
            }
            if pad == 0 {
                out.push((buf[2] << 6) | buf[3]);
            }
            count = 0;
            pad = 0;
        }
    }
    if count != 0 {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decoder_roundtrips_rfc4648_and_rejects_corrupt_input() {
        assert_eq!(
            decode_base64_bytes("SGVsbG8=").as_deref(),
            Some(b"Hello".as_slice())
        );
        assert_eq!(
            decode_base64_bytes("QXVyb3Jh").as_deref(),
            Some(b"Aurora".as_slice())
        );
        assert_eq!(
            decode_base64_bytes("TQ==").as_deref(),
            Some(b"M".as_slice())
        );
        assert!(decode_base64_bytes("not@base64!").is_none());
        assert!(decode_base64_bytes("ABC").is_none());
    }

    #[test]
    fn extract_dock_and_tray_icons_return_valid_premultiplied_bgra_for_notepad() {
        let dock_icon =
            extract_best_dock_icon_bgra(None, r"C:\Windows\System32\notepad.exe", None, None, 48)
                .expect("notepad.exe icon must extract cleanly on Windows");
        assert!(dock_icon.is_valid());
        assert_eq!(dock_icon.width, 48);
        assert_eq!(dock_icon.height, 48);

        let tray_icon =
            extract_best_tray_icon_bgra(r"C:\Windows\System32\notepad.exe", 0, None, None, 32)
                .expect("tray icon extraction must succeed for local exe");
        assert!(tray_icon.is_valid());
        assert_eq!(tray_icon.width, 32);
    }
}
