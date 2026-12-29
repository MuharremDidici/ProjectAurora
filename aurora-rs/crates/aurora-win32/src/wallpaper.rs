//! Safe zero-UAC Windows 11 desktop wallpaper query, validated application, and physical
//! primary-monitor resolution sizing (`SPI_GETDESKWALLPAPER` / `SPI_SETDESKWALLPAPER`).

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, Prefix};

use anyhow::{bail, Result};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPIF_SENDCHANGE,
    SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::monitors::{enumerate_monitors, is_real_valid_monitor};

const WALLPAPER_MIN_WIDTH: u32 = 1920;
const WALLPAPER_MAX_WIDTH: u32 = 3840;
const WALLPAPER_MIN_HEIGHT: u32 = 1080;
const WALLPAPER_MAX_HEIGHT: u32 = 2160;
const WALLPAPER_FALLBACK_WIDTH: u32 = 2560;
const WALLPAPER_FALLBACK_HEIGHT: u32 = 1440;

/// Queries the current Windows desktop wallpaper path via `SPI_GETDESKWALLPAPER`.
///
/// Returns `Some(path)` when Windows reports a non-empty wallpaper path, or `None` otherwise.
pub fn get_desktop_wallpaper_path() -> Option<String> {
    let mut buf = [0u16; 1024];
    // SAFETY: `buf` is a stack-allocated writable UTF-16 buffer of `1024` code units matching
    // the `uiParam` length passed to `SystemParametersInfoW(SPI_GETDESKWALLPAPER, ...)`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let nul_pos = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..nul_pos])
        .trim_end_matches('\0')
        .trim()
        .to_string();
    (!path.is_empty()).then_some(path)
}

/// Validates a wallpaper path strictly before passing it to Win32 and returns a NUL-terminated
/// UTF-16 buffer suitable for `SPI_SETDESKWALLPAPER`.
fn validate_wallpaper_path_wide(path: &Path) -> Result<Vec<u16>> {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.is_empty() {
        bail!("Wallpaper path must not be empty");
    }
    if wide.contains(&0) {
        bail!("Wallpaper path must not contain interior NUL characters");
    }

    let raw = path.to_string_lossy();
    if raw.trim().is_empty() {
        bail!("Wallpaper path must not be empty");
    }
    if raw.starts_with(r"\\") || raw.starts_with("//") {
        bail!("UNC and network wallpaper paths are not permitted");
    }
    if !path.is_absolute() {
        bail!("Wallpaper path must be an absolute local path");
    }

    let has_local_drive = matches!(
        path.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    );
    if !has_local_drive {
        bail!("Wallpaper path must reside on a local drive");
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    if !matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg" | "bmp")) {
        bail!("Wallpaper file must have a png, jpg, jpeg, or bmp extension");
    }

    if !path.is_file() {
        bail!("Wallpaper file does not exist or is not a regular file");
    }

    wide.push(0);
    Ok(wide)
}

/// Safely applies a local image file (`png`/`jpg`/`jpeg`/`bmp`) as the Windows desktop wallpaper
/// using `SystemParametersInfoW(SPI_SETDESKWALLPAPER, ...)` without requiring UAC or touching
/// `explorer.exe`.
pub fn set_desktop_wallpaper(path: &Path) -> Result<()> {
    let wide = validate_wallpaper_path_wide(path)?;
    // SAFETY: `wide` is a valid, NUL-terminated UTF-16 string buffer containing no interior NULs
    // that stays alive for the synchronous `SystemParametersInfoW(SPI_SETDESKWALLPAPER)` call,
    // which reads the buffer as a read-only `PCWSTR` passed through Win32's `*mut c_void` slot.
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|err| anyhow::anyhow!("SystemParametersInfoW(SPI_SETDESKWALLPAPER) failed: {err}"))?;
    Ok(())
}

/// Clamps raw monitor dimensions to `1920..=3840` × `1080..=2160` (falling back to `2560×1440`
/// when dimensions are unavailable or non-positive).
fn clamp_wallpaper_size(raw: Option<(i32, i32)>) -> (u32, u32) {
    match raw {
        Some((w, h)) if w > 0 && h > 0 => (
            (w as u32).clamp(WALLPAPER_MIN_WIDTH, WALLPAPER_MAX_WIDTH),
            (h as u32).clamp(WALLPAPER_MIN_HEIGHT, WALLPAPER_MAX_HEIGHT),
        ),
        _ => (WALLPAPER_FALLBACK_WIDTH, WALLPAPER_FALLBACK_HEIGHT),
    }
}

/// Returns the primary monitor's native physical pixel size, clamped cleanly to
/// `1920..=3840` × `1080..=2160` (fallback `(2560, 1440)`).
pub fn primary_monitor_physical_size() -> (u32, u32) {
    let monitors = enumerate_monitors();
    let primary_bounds = monitors
        .iter()
        .find(|m| m.descriptor.is_primary && is_real_valid_monitor(&m.descriptor))
        .or_else(|| {
            monitors
                .iter()
                .find(|m| is_real_valid_monitor(&m.descriptor))
        })
        .map(|m| (m.descriptor.bounds.width, m.descriptor.bounds.height));

    if let Some((w, h)) = primary_bounds {
        if w > 0 && h > 0 {
            return clamp_wallpaper_size(Some((w, h)));
        }
    }

    // SAFETY: `GetSystemMetrics` takes plain integer metric indices (`SM_CXSCREEN` / `SM_CYSCREEN`)
    // with no pointers or borrowed state.
    let (cx, cy) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    clamp_wallpaper_size((cx > 0 && cy > 0).then_some((cx, cy)))
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn set_desktop_wallpaper_rejects_unsafe_and_invalid_paths_without_mutating_desktop() {
        // 1. Empty path
        assert!(set_desktop_wallpaper(Path::new("")).is_err());
        assert!(set_desktop_wallpaper(Path::new("   ")).is_err());

        // 2. Relative paths
        assert!(set_desktop_wallpaper(Path::new("aurora-bosphorus-dusk.png")).is_err());
        assert!(set_desktop_wallpaper(Path::new(r"wallpapers\aurora-bosphorus-dusk.png")).is_err());

        // 3. UNC network paths (backslash and forward-slash forms)
        assert!(set_desktop_wallpaper(Path::new(r"\\server\share\a.png")).is_err());
        assert!(set_desktop_wallpaper(Path::new("//server/share/a.png")).is_err());

        // 4. Embedded NUL path
        assert!(set_desktop_wallpaper(Path::new("C:\\aurora\0bad.png")).is_err());

        // 5. Non-existent absolute .png file
        let base = std::env::temp_dir().join(format!(
            "aurora_wallpaper_validate_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let missing_png = base.join("does_not_exist.png");
        assert!(set_desktop_wallpaper(&missing_png).is_err());

        // 6. Existing .exe file must be rejected by extension allowlist
        let fake_exe = base.join("not_a_wallpaper.exe");
        std::fs::write(&fake_exe, b"MZ").unwrap();
        assert!(set_desktop_wallpaper(&fake_exe).is_err());

        // 7. Directory with .png suffix must be rejected (`!is_file()`)
        let dir_png = base.join("folder.png");
        std::fs::create_dir_all(&dir_png).unwrap();
        assert!(set_desktop_wallpaper(&dir_png).is_err());

        // 8. Valid local .png passes pure validation (NEVER passed to Win32 in unit tests!)
        let valid_png: PathBuf = base.join("valid_sample.png");
        std::fs::write(&valid_png, b"\x89PNG\r\n\x1a\n").unwrap();
        let wide = validate_wallpaper_path_wide(&valid_png).expect("valid local png");
        assert_eq!(wide.last().copied(), Some(0));
        assert!(!wide[..wide.len() - 1].contains(&0));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn primary_monitor_physical_size_and_query_are_clamped_and_panic_free() {
        let (w, h) = primary_monitor_physical_size();
        assert!(
            (WALLPAPER_MIN_WIDTH..=WALLPAPER_MAX_WIDTH).contains(&w),
            "width {w} must be clamped to 1920..=3840"
        );
        assert!(
            (WALLPAPER_MIN_HEIGHT..=WALLPAPER_MAX_HEIGHT).contains(&h),
            "height {h} must be clamped to 1080..=2160"
        );

        assert_eq!(clamp_wallpaper_size(None), (2560, 1440));
        assert_eq!(clamp_wallpaper_size(Some((0, 0))), (2560, 1440));
        assert_eq!(clamp_wallpaper_size(Some((1280, 720))), (1920, 1080));
        assert_eq!(clamp_wallpaper_size(Some((2560, 1440))), (2560, 1440));
        assert_eq!(clamp_wallpaper_size(Some((3840, 2160))), (3840, 2160));
        assert_eq!(clamp_wallpaper_size(Some((5120, 2880))), (3840, 2160));

        if let Some(cur) = get_desktop_wallpaper_path() {
            assert!(!cur.is_empty());
            assert!(!cur.contains('\0'));
        }
    }
}
