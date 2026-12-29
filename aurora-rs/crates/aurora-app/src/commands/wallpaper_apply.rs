//! Procedural Direct2D Signature wallpaper generation, safe original-wallpaper preservation,
//! and one-click restore for Aurora Settings Studio (`aurora.exe --studio`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use aurora_core::ShellRuntimePreferences;
use aurora_design::canonical_theme_id;
use aurora_render::{render_aurora_wallpaper_png, GpuContext};
use aurora_storage::{aurora_data_dir, PrivacySafeLogger, ShellPreferencesStore};
use aurora_win32::{
    get_desktop_wallpaper_path, primary_monitor_physical_size, set_desktop_wallpaper,
};

use super::studio_apply::StudioPersistCtx;

/// Resolves `%LOCALAPPDATA%\ProjectAurora\wallpapers` as a sibling of `data_dir`
/// (falling back to `data_dir.join("wallpapers")` when `data_dir` has no non-empty parent).
pub fn wallpapers_dir(data_dir: &Path) -> PathBuf {
    match data_dir.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(root) => root.join("wallpapers"),
        None => data_dir.join("wallpapers"),
    }
}

/// Sanitizes a theme ID into a safe `[a-z0-9-]` filename slug (never empty, zero path separators).
pub(crate) fn sanitize_theme_slug(raw: &str) -> String {
    let mut slug = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            slug.push(lower);
            prev_dash = false;
        } else if matches!(ch, '-' | '_' | ' ') && !slug.is_empty() && !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "aurora-glass-dark".to_string()
    } else {
        slug
    }
}

fn normalize_path_for_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    stripped
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Returns `true` when `current_path` points to an Aurora-generated theme wallpaper
/// (`aurora-*.png` inside `wp_dir` or `ProjectAurora\wallpapers`) so we never overwrite
/// `saved_original_wallpaper_path` with a generated theme PNG while still allowing a restored
/// `original-backup.{png,jpg,bmp}` to be re-captured cleanly.
pub(crate) fn is_aurora_managed_wallpaper(current_path: &str, wp_dir: &Path) -> bool {
    let trimmed = current_path.trim();
    if trimmed.is_empty() {
        return false;
    }
    let cur = Path::new(trimmed);
    let file_is_aurora_png = cur
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| {
            let l = name.to_ascii_lowercase();
            l.starts_with("aurora-") && l.ends_with(".png")
        });
    if !file_is_aurora_png {
        return false;
    }
    let norm_cur = normalize_path_for_prefix(cur);
    let norm_dir = normalize_path_for_prefix(wp_dir);
    if !norm_dir.is_empty() && norm_cur.starts_with(&format!("{norm_dir}\\")) {
        return true;
    }
    if let (Ok(canon_cur), Ok(canon_dir)) =
        (std::fs::canonicalize(cur), std::fs::canonicalize(wp_dir))
    {
        let c_cur = normalize_path_for_prefix(&canon_cur);
        let c_dir = normalize_path_for_prefix(&canon_dir);
        if !c_dir.is_empty() && c_cur.starts_with(&format!("{c_dir}\\")) {
            return true;
        }
    }
    let parent_is_wallpapers = cur
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("wallpapers"));
    let gp_is_aurora = cur
        .parent()
        .and_then(Path::parent)
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("ProjectAurora"));
    parent_is_wallpapers && gp_is_aurora
}

fn sniff_image_extension(path: &Path) -> Option<&'static str> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hdr = [0u8; 8];
    let n = file.read(&mut hdr).ok()?;
    let bytes = &hdr[..n];
    if bytes.starts_with(b"\x89PNG") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

fn preserve_original_wallpaper_if_needed(
    prefs: &mut ShellRuntimePreferences,
    current_wallpaper: Option<String>,
    wp_dir: &Path,
) -> bool {
    if prefs.saved_original_wallpaper_path.is_some() {
        return false;
    }
    let Some(cur) = current_wallpaper else {
        return false;
    };
    let trimmed = cur.trim();
    if trimmed.is_empty() || is_aurora_managed_wallpaper(trimmed, wp_dir) {
        return false;
    }
    let cur_path = Path::new(trimmed);
    if !cur_path.is_file() {
        return false;
    }
    let is_transcoded = cur_path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("TranscodedWallpaper"));
    let has_supported_ext = cur_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "bmp"
            )
        });
    if is_transcoded || !has_supported_ext {
        let Some(ext) = sniff_image_extension(cur_path) else {
            return false;
        };
        if std::fs::create_dir_all(wp_dir).is_err() {
            return false;
        }
        let backup_path = wp_dir.join(format!("original-backup.{ext}"));
        if std::fs::copy(cur_path, &backup_path).is_err() {
            return false;
        }
        prefs.saved_original_wallpaper_path = Some(backup_path.to_string_lossy().to_string());
        return true;
    }
    prefs.saved_original_wallpaper_path = Some(trimmed.to_string());
    true
}

/// Renders the procedural Direct2D Signature wallpaper for `theme_id` at the primary monitor's
/// native physical pixel resolution, preserves the user's pre-Aurora desktop wallpaper once, and
/// applies the generated PNG cleanly via `SPI_SETDESKWALLPAPER`.
pub fn apply_theme_wallpaper_for_studio(
    theme_id: &str,
    prefs: &mut ShellRuntimePreferences,
    data_dir: &Path,
    logger: &PrivacySafeLogger,
) -> Result<PathBuf> {
    let canonical = canonical_theme_id(theme_id);
    let slug = sanitize_theme_slug(canonical);
    let wp_dir = wallpapers_dir(data_dir);
    std::fs::create_dir_all(&wp_dir).context("Failed to create Aurora wallpapers directory")?;
    let out_path = wp_dir.join(format!("aurora-{slug}.png"));

    preserve_original_wallpaper_if_needed(prefs, get_desktop_wallpaper_path(), &wp_dir);

    let (w, h) = primary_monitor_physical_size();
    let gpu = GpuContext::new()
        .or_else(|_| GpuContext::new_warp())
        .context("Failed to initialize GPU context")?;
    render_aurora_wallpaper_png(&gpu, canonical, w, h, &out_path)
        .context("Failed to render Aurora Signature wallpaper PNG")?;

    set_desktop_wallpaper(&out_path)?;
    logger.info(
        "WALLPAPER",
        "THEME_WALLPAPER_APPLIED",
        &format!("Applied Signature wallpaper aurora-{slug}.png ({w}x{h})"),
    );
    Ok(out_path)
}

/// Restores the user's preserved pre-Aurora desktop wallpaper if the saved local file exists.
pub fn restore_original_wallpaper_for_studio(
    prefs: &mut ShellRuntimePreferences,
    logger: &PrivacySafeLogger,
) -> Result<bool> {
    let Some(orig) = prefs
        .saved_original_wallpaper_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
    else {
        return Ok(false);
    };
    let orig_path = Path::new(&orig);
    if !orig_path.is_file() {
        return Ok(false);
    }
    set_desktop_wallpaper(orig_path)?;
    prefs.saved_original_wallpaper_path = None;
    logger.info(
        "WALLPAPER",
        "ORIGINAL_WALLPAPER_RESTORED",
        "Restored preserved original Windows desktop wallpaper",
    );
    Ok(true)
}

fn studio_data_dir(prefs_store: &ShellPreferencesStore) -> PathBuf {
    prefs_store
        .file_path()
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(aurora_data_dir)
}

pub(super) fn handle_studio_apply_theme_wallpaper(ctx: &mut StudioPersistCtx, theme_id: &str) {
    let data_dir = studio_data_dir(&ctx.prefs_store);
    if apply_theme_wallpaper_for_studio(theme_id, &mut ctx.prefs, &data_dir, &ctx.logger).is_err() {
        let slug = sanitize_theme_slug(canonical_theme_id(theme_id));
        ctx.logger.warn(
            "WALLPAPER",
            "THEME_WALLPAPER_APPLY_FAILED",
            &format!("Failed to apply Signature wallpaper for slug={slug}"),
        );
    }
    ctx.save_prefs();
}

pub(super) fn handle_studio_restore_original_wallpaper(ctx: &mut StudioPersistCtx) {
    if restore_original_wallpaper_for_studio(&mut ctx.prefs, &ctx.logger).is_err() {
        ctx.logger.warn(
            "WALLPAPER",
            "ORIGINAL_WALLPAPER_RESTORE_FAILED",
            "Failed to restore preserved original Windows desktop wallpaper",
        );
    }
    ctx.save_prefs();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpapers_dir_resolves_sibling_folder_with_safe_fallback() {
        let data = Path::new(r"C:\Users\Demo\AppData\Local\ProjectAurora\data");
        assert_eq!(
            wallpapers_dir(data),
            PathBuf::from(r"C:\Users\Demo\AppData\Local\ProjectAurora\wallpapers")
        );
        assert_eq!(
            wallpapers_dir(Path::new("data")),
            PathBuf::from("data").join("wallpapers")
        );
    }

    #[test]
    fn sanitize_theme_slug_strips_path_traversal_and_special_chars() {
        assert_eq!(sanitize_theme_slug("bosphorus-dusk"), "bosphorus-dusk");
        assert_eq!(sanitize_theme_slug("Cobalt_Prism"), "cobalt-prism");
        assert_eq!(
            sanitize_theme_slug("../../Evil_Theme 99!@#"),
            "evil-theme-99"
        );
        assert_eq!(sanitize_theme_slug("!!!///..."), "aurora-glass-dark");
    }

    #[test]
    fn is_aurora_managed_wallpaper_handles_case_separators_and_avoids_prefix_false_positives() {
        let wp_dir = Path::new(r"C:\Users\Demo\AppData\Local\ProjectAurora\wallpapers");
        assert!(is_aurora_managed_wallpaper(
            r"C:\Users\Demo\AppData\Local\ProjectAurora\wallpapers\aurora-bosphorus-dusk.png",
            wp_dir
        ));
        assert!(is_aurora_managed_wallpaper(
            "c:/users/demo/appdata/local/projectaurora/wallpapers/aurora-alpine-fjord.png",
            wp_dir
        ));
        assert!(!is_aurora_managed_wallpaper(
            r"C:\Users\Demo\AppData\Local\ProjectAurora\wallpapers_backup\photo.png",
            wp_dir
        ));
        assert!(!is_aurora_managed_wallpaper(
            r"C:\Users\Demo\Pictures\mountain.jpg",
            wp_dir
        ));
        assert!(!is_aurora_managed_wallpaper(
            r"C:\Users\Demo\AppData\Local\ProjectAurora\wallpapers\original-backup.jpg",
            wp_dir
        ));
    }

    #[test]
    fn transcoded_and_extensionless_wallpapers_copy_to_typed_local_backup() {
        let root = std::env::temp_dir().join(format!(
            "aurora_wallpaper_transcoded_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let wp_dir = wallpapers_dir(&root.join("data"));
        let themes_dir = root.join("Themes");
        std::fs::create_dir_all(&themes_dir).unwrap();

        // 1. Extensionless `TranscodedWallpaper` with JPEG magic bytes -> `original-backup.jpg`
        let transcoded_jpg = themes_dir.join("TranscodedWallpaper");
        let jpg_bytes = b"\xFF\xD8\xFF\xE0\x00\x10JFIF_TEST_DATA";
        std::fs::write(&transcoded_jpg, jpg_bytes).unwrap();
        let mut prefs = ShellRuntimePreferences::default();
        assert!(preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(transcoded_jpg.to_string_lossy().to_string()),
            &wp_dir
        ));
        let saved_jpg = PathBuf::from(
            prefs
                .saved_original_wallpaper_path
                .as_deref()
                .expect("backup path saved"),
        );
        assert_eq!(saved_jpg, wp_dir.join("original-backup.jpg"));
        assert_eq!(std::fs::read(&saved_jpg).unwrap(), jpg_bytes);

        // 2. Extensionless PNG file -> `original-backup.png`
        let extless_png = themes_dir.join("CachedWallpaperBlob");
        let png_bytes = b"\x89PNG\r\n\x1a\nFAKE_PNG";
        std::fs::write(&extless_png, png_bytes).unwrap();
        prefs.saved_original_wallpaper_path = None;
        assert!(preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(extless_png.to_string_lossy().to_string()),
            &wp_dir
        ));
        let saved_png = PathBuf::from(prefs.saved_original_wallpaper_path.as_deref().unwrap());
        assert_eq!(saved_png, wp_dir.join("original-backup.png"));
        assert_eq!(std::fs::read(&saved_png).unwrap(), png_bytes);

        // 3. Extensionless BMP file -> `original-backup.bmp`
        let extless_bmp = themes_dir.join("CachedBmp");
        let bmp_bytes = b"BM\x00\x00\x00\x00";
        std::fs::write(&extless_bmp, bmp_bytes).unwrap();
        prefs.saved_original_wallpaper_path = None;
        assert!(preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(extless_bmp.to_string_lossy().to_string()),
            &wp_dir
        ));
        assert_eq!(
            prefs.saved_original_wallpaper_path.as_deref(),
            Some(
                wp_dir
                    .join("original-backup.bmp")
                    .to_string_lossy()
                    .as_ref()
            )
        );

        // 4. Unrecognized extensionless binary must be skipped safely
        let unknown_blob = themes_dir.join("TranscodedWallpaperUnknown");
        std::fs::write(&unknown_blob, b"NOT_AN_IMAGE_HEADER").unwrap();
        prefs.saved_original_wallpaper_path = None;
        assert!(!preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(unknown_blob.to_string_lossy().to_string()),
            &wp_dir
        ));
        assert!(prefs.saved_original_wallpaper_path.is_none());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn original_wallpaper_preservation_and_missing_restore_never_touch_host_desktop() {
        let root = std::env::temp_dir().join(format!(
            "aurora_wallpaper_apply_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let data_dir = root.join("data");
        let wp_dir = wallpapers_dir(&data_dir);
        std::fs::create_dir_all(&wp_dir).unwrap();

        let aurora_png = wp_dir.join("aurora-bosphorus-dusk.png");
        let user_jpg = root.join("user_original.jpg");
        let second_jpg = root.join("user_second.jpg");
        std::fs::write(&aurora_png, b"png").unwrap();
        std::fs::write(&user_jpg, b"jpg1").unwrap();
        std::fs::write(&second_jpg, b"jpg2").unwrap();

        let mut prefs = ShellRuntimePreferences::default();

        // Must ignore Aurora-managed wallpaper PNGs.
        assert!(!preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(aurora_png.to_string_lossy().to_string()),
            &wp_dir
        ));
        assert!(prefs.saved_original_wallpaper_path.is_none());

        // Must ignore non-existent paths.
        assert!(!preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(root.join("missing.jpg").to_string_lossy().to_string()),
            &wp_dir
        ));
        assert!(prefs.saved_original_wallpaper_path.is_none());

        // Must capture user's real existing wallpaper once.
        let user_str = user_jpg.to_string_lossy().to_string();
        assert!(preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(user_str.clone()),
            &wp_dir
        ));
        assert_eq!(
            prefs.saved_original_wallpaper_path.as_deref(),
            Some(user_str.as_str())
        );

        // Must NOT overwrite once saved.
        assert!(!preserve_original_wallpaper_if_needed(
            &mut prefs,
            Some(second_jpg.to_string_lossy().to_string()),
            &wp_dir
        ));
        assert_eq!(
            prefs.saved_original_wallpaper_path.as_deref(),
            Some(user_str.as_str())
        );

        // Restore with unset or missing path returns Ok(false) without calling Win32.
        let logger = PrivacySafeLogger::new(Some(root.join("logs")));
        prefs.saved_original_wallpaper_path = None;
        assert!(!restore_original_wallpaper_for_studio(&mut prefs, &logger).unwrap());

        prefs.saved_original_wallpaper_path = Some(
            root.join("deleted_wallpaper.png")
                .to_string_lossy()
                .to_string(),
        );
        assert!(!restore_original_wallpaper_for_studio(&mut prefs, &logger).unwrap());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn studio_apply_persists_auto_sync_toggle_and_handles_noop_restore_safely() {
        use crate::commands::studio_apply::apply_studio_command;
        use aurora_settings::StudioCommand;
        use aurora_storage::{AuroraDb, AuxiliaryStateStore, WidgetsLayoutStore};

        let root = std::env::temp_dir().join(format!(
            "aurora_studio_wallpaper_prefs_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data");
        std::fs::create_dir_all(&data).unwrap();

        let prefs_path = data.join("shell_settings.json");
        let db_path = data.join("aurora.db");
        let prefs_store = ShellPreferencesStore::new(Some(prefs_path.clone()));
        let aurora_db = AuroraDb::open(Some(db_path.clone()));
        let widgets_store = WidgetsLayoutStore::new(Some(data.clone()));
        let aux_store = AuxiliaryStateStore::new(Some(data.clone()));
        let logger = PrivacySafeLogger::new(Some(root.join("logs")));

        let mut pctx = StudioPersistCtx {
            prefs: prefs_store.load(),
            user_prefs: aurora_db.load_user_preferences(),
            wdoc: widgets_store.load(),
            prefs_store: ShellPreferencesStore::new(Some(prefs_path)),
            aurora_db: AuroraDb::open(Some(db_path)),
            widgets_store: WidgetsLayoutStore::new(Some(data)),
            aux_store,
            logger,
        };

        // Enable auto_sync_theme_wallpaper via TogglePreference
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::TogglePreference {
                key: "auto_sync_theme_wallpaper".into(),
                enabled: true,
            }
        ));
        assert!(prefs_store.load().auto_sync_theme_wallpaper);

        // Disable auto_sync_theme_wallpaper before SelectTheme so test never mutates host desktop
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::TogglePreference {
                key: "auto_sync_theme_wallpaper".into(),
                enabled: false,
            }
        ));
        assert!(!prefs_store.load().auto_sync_theme_wallpaper);

        // SelectTheme resolves Signature alias cleanly without touching desktop when auto_sync=false
        // and strictly preserves independent Dock axes & contrast boost!
        pctx.prefs.shell_architecture = "linear-studio".into();
        pctx.prefs.dock_bar_layout = "FullWidth".into();
        pctx.prefs.dock_edge = "Left".into();
        pctx.prefs.theme_contrast_boost = 0.6;
        pctx.prefs_store.save(&pctx.prefs);
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::SelectTheme("bosphorus".into())
        ));
        let reloaded_after_theme = prefs_store.load();
        assert_eq!(
            reloaded_after_theme.active_theme_id.as_deref(),
            Some("bosphorus-dusk")
        );
        assert_eq!(reloaded_after_theme.shell_architecture, "linear-studio");
        assert_eq!(reloaded_after_theme.dock_bar_layout, "FullWidth");
        assert_eq!(reloaded_after_theme.dock_edge, "Left");
        assert!((reloaded_after_theme.theme_contrast_boost - 0.6).abs() < 0.01);

        // Toggle sync_theme_to_widgets persists cleanly
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::TogglePreference {
                key: "sync_theme_to_widgets".into(),
                enabled: false,
            }
        ));
        assert!(!prefs_store.load().sync_theme_to_widgets);

        // RestoreOriginalWallpaper with None saved path succeeds cleanly as no-op
        assert!(apply_studio_command(
            &mut pctx,
            &StudioCommand::RestoreOriginalWallpaper
        ));

        let _ = std::fs::remove_dir_all(&root);
    }
}
