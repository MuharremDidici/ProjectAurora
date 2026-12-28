use std::collections::HashSet;
use std::path::Path;

use aurora_core::{
    is_supported_dock_widget_kind, migrate_legacy_widget_kind, sanitize_widget_id, PinnedShortcut,
};

use crate::{heal_turkish_mojibake, AuroraBackupBundle};

const MAX_EXTERNAL_WEB_URL_LEN: usize = 2048;
const MAX_IMPORTED_DROP_SHELF_ITEMS: usize = 16;

/// Returns `true` only for well-formed `http://` or `https://` URLs with no whitespace or
/// control characters, rejecting `javascript:`, `file:`, `cmdrun:`, `ms-settings:`, etc.
pub fn is_safe_web_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_EXTERNAL_WEB_URL_LEN {
        return false;
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let low = trimmed.to_ascii_lowercase();
    (low.starts_with("https://") && trimmed.len() > 8)
        || (low.starts_with("http://") && trimmed.len() > 7)
}

/// Rejects Aurora's internal `cmdrun:` OmniSearch command protocol from ever entering
/// application-launch or backup shortcut surfaces (`runOmniCommand` isolation).
pub fn is_rejected_launch_path(raw: &str) -> bool {
    raw.trim().to_ascii_lowercase().starts_with("cmdrun:")
}

/// Returns `true` for UNC network paths (`\\server\share`, `//server/share`) and URI schemes
/// while preserving standard Windows drive paths (`C:\...`).
pub fn looks_like_uri_or_unc(raw: &str) -> bool {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        return true;
    }
    if let Some((prefix, _)) = trimmed.split_once(':') {
        let bytes = prefix.as_bytes();
        let is_drive_letter = bytes.len() == 1 && bytes[0].is_ascii_alphabetic();
        if !is_drive_letter
            && !prefix.is_empty()
            && !prefix.contains('\\')
            && !prefix.contains('/')
            && !prefix.contains(char::is_whitespace)
        {
            return true;
        }
    }
    false
}

/// Validates that a desktop photo-frame widget path is a safe local absolute image file
/// (rejecting UNC shares, NUL bytes, relative paths, and non-image extensions).
pub fn is_safe_widget_photo_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.starts_with(r"\\")
        || trimmed.starts_with("//")
    {
        return false;
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        return false;
    }
    path.is_file()
}

/// Validates that an imported drop-shelf entry points to an existing non-UNC local path.
pub fn is_safe_drop_shelf_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.starts_with(r"\\")
        || trimmed.starts_with("//")
        || is_rejected_launch_path(trimmed)
    {
        return false;
    }
    let path = Path::new(trimmed);
    path.is_absolute() && path.exists()
}

/// Enforces backup-import security filters on pinned shortcuts: rejects UNC paths, `cmdrun:`,
/// dangerous URI schemes (`javascript:`, `vbscript:`, `ms-msdt:`), script interpreters
/// (`powershell`, `pwsh`, `cmd`, `mshta`, `wscript`, `cscript`), script file extensions, and
/// encoded/shell-injection argument patterns.
pub fn is_safe_imported_shortcut(pin: &PinnedShortcut) -> bool {
    let raw = pin.executable_path.trim();
    if raw.is_empty()
        || raw.contains('\0')
        || raw.starts_with(r"\\")
        || raw.starts_with("//")
        || is_rejected_launch_path(raw)
    {
        return false;
    }
    let exe_part = raw.split('|').next().unwrap_or(raw).trim();
    if exe_part.is_empty() || is_rejected_launch_path(exe_part) {
        return false;
    }
    let low_exe = exe_part.to_ascii_lowercase();
    if low_exe.starts_with("javascript:")
        || low_exe.starts_with("vbscript:")
        || low_exe.starts_with("ms-msdt:")
    {
        return false;
    }

    let path = Path::new(exe_part);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(exe_part)
        .trim()
        .to_ascii_lowercase();
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(exe_part)
        .trim()
        .to_ascii_lowercase();
    if matches!(
        stem.as_str(),
        "powershell" | "pwsh" | "cmd" | "mshta" | "wscript" | "cscript"
    ) || matches!(
        fname.as_str(),
        "powershell"
            | "powershell.exe"
            | "pwsh"
            | "pwsh.exe"
            | "cmd"
            | "cmd.exe"
            | "mshta"
            | "mshta.exe"
            | "wscript"
            | "wscript.exe"
            | "cscript"
            | "cscript.exe"
    ) {
        return false;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(
        ext.as_str(),
        "ps1" | "psm1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "hta" | "bat" | "cmd"
    ) {
        return false;
    }

    let args_low = pin.arguments.to_ascii_lowercase();
    !(args_low.contains("-encodedcommand")
        || args_low.contains(" -enc ")
        || args_low.starts_with("-enc ")
        || args_low.contains("powershell")
        || args_low.contains("pwsh")
        || args_low.contains("mshta")
        || args_low.contains("wscript")
        || args_low.contains("cscript")
        || args_low.contains("cmd /c")
        || args_low.contains("cmd.exe")
        || args_low.contains("invoke-expression"))
}

/// Sanitizes an untrusted imported `AuroraBackupBundle` in place before persisting or applying:
/// - Preserves the host's trusted `update_manifest_url` (prevents updater hijacking).
/// - Normalizes preferences and heals Turkish mojibake on user text fields.
/// - Strips unsafe shortcuts (interpreters, scripts, UNC, `cmdrun:`, malicious arguments).
/// - Migrates legacy desktop widgets, drops retired/unknown kinds, sanitizes/deduplicates IDs,
///   and clears unsafe `photo_path` entries.
/// - Drops unsupported dock widget kinds and normalizes remaining entries.
/// - Filters `drop_shelf_paths` to safe existing local paths.
pub fn sanitize_backup_bundle(bundle: &mut AuroraBackupBundle, current_manifest_url: &str) {
    bundle.shell_preferences.update_manifest_url = current_manifest_url.to_string();
    bundle.shell_preferences.weather_city =
        heal_turkish_mojibake(&bundle.shell_preferences.weather_city);
    bundle.shell_preferences.normalize();

    bundle.pinned_shortcuts.retain(is_safe_imported_shortcut);

    if let Some(cd) = &mut bundle.countdown {
        cd.title = heal_turkish_mojibake(&cd.title);
    }
    for todo in &mut bundle.todos {
        todo.text = heal_turkish_mojibake(&todo.text);
    }

    let mut seen_ids = HashSet::new();
    let mut cleaned_widgets = Vec::with_capacity(bundle.widgets.len());
    for (idx, mut widget) in bundle.widgets.drain(..).enumerate() {
        let Some((canonical_kind, migrated_variant)) =
            migrate_legacy_widget_kind(&widget.kind, &widget.variant)
        else {
            continue;
        };
        widget.kind = canonical_kind.to_string();
        if let Some(mv) = migrated_variant {
            if widget.variant.trim().is_empty()
                || widget.variant.trim().eq_ignore_ascii_case("default")
            {
                widget.variant = mv.to_string();
            }
        }
        let mut sid = sanitize_widget_id(&widget.id, idx);
        if !seen_ids.insert(sid.clone()) {
            sid = format!("{sid}-{idx}");
            seen_ids.insert(sid.clone());
        }
        widget.id = sid;
        if let Some(note) = &mut widget.note_text {
            *note = heal_turkish_mojibake(note);
        }
        if let Some(ct) = &mut widget.countdown_title {
            *ct = heal_turkish_mojibake(ct);
        }
        widget.normalize();
        if let Some(ref photo) = widget.photo_path {
            if !is_safe_widget_photo_path(photo) {
                widget.photo_path = None;
            }
        }
        cleaned_widgets.push(widget);
    }
    bundle.widgets = cleaned_widgets;

    bundle
        .dock_widgets
        .retain(|dw| is_supported_dock_widget_kind(&dw.kind));
    for dw in &mut bundle.dock_widgets {
        dw.normalize();
    }

    bundle
        .drop_shelf_paths
        .retain(|p| is_safe_drop_shelf_path(p));
    bundle
        .drop_shelf_paths
        .truncate(MAX_IMPORTED_DROP_SHELF_ITEMS);
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use aurora_core::{
        CountdownConfig, DesktopWidgetInstance, DockWidgetConfig, ShellRuntimePreferences, TodoItem,
    };

    use super::*;

    fn empty_bundle() -> AuroraBackupBundle {
        AuroraBackupBundle {
            exported_at_utc: "2026-12-28T00:00:00Z".into(),
            aurora_version: "9.0.0".into(),
            active_theme_id: "aurora-glass-dark".into(),
            active_profile_id: "default".into(),
            shell_preferences: ShellRuntimePreferences::default(),
            pinned_shortcuts: Vec::new(),
            agenda_notes: HashMap::new(),
            scratchpad_text: String::new(),
            widgets: Vec::new(),
            dock_widgets: Vec::new(),
            profiles: Vec::new(),
            todos: Vec::new(),
            countdown: None,
            ai_configs: Vec::new(),
            drop_shelf_paths: Vec::new(),
            search_frecency: HashMap::new(),
            dock_widgets_schema_ver: Some(2),
        }
    }

    #[test]
    fn web_url_and_launch_path_validators_enforce_security_boundaries() {
        assert!(is_safe_web_url("https://www.google.com/search?q=aurora"));
        assert!(is_safe_web_url("http://localhost:8080/health"));
        assert!(!is_safe_web_url("javascript:alert(1)"));
        assert!(!is_safe_web_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_safe_web_url("cmdrun:calc.exe"));
        assert!(!is_safe_web_url("ms-settings:"));
        assert!(!is_safe_web_url("https://"));
        assert!(!is_safe_web_url("https://evil.com/a b"));
        assert!(!is_safe_web_url(&format!(
            "https://a.co/{}",
            "x".repeat(2050)
        )));

        assert!(is_rejected_launch_path("cmdrun:calc.exe"));
        assert!(is_rejected_launch_path("  CMDRUN:whoami "));
        assert!(!is_rejected_launch_path(r"C:\Windows\notepad.exe"));

        assert!(looks_like_uri_or_unc(r"\\evil-host\share\payload.exe"));
        assert!(looks_like_uri_or_unc("//evil-host/share/payload.exe"));
        assert!(looks_like_uri_or_unc("ms-settings:display"));
        assert!(!looks_like_uri_or_unc(r"C:\Windows\notepad.exe"));
    }

    #[test]
    fn sanitize_backup_bundle_blocks_manifest_hijack_unsafe_shortcuts_and_bad_widgets() {
        let trusted_manifest =
            "https://github.com/MuharremDidici/ProjectAurora/releases/latest/download/release-manifest.json";
        let mut bundle = empty_bundle();
        bundle.shell_preferences.update_manifest_url = "https://evil.example/manifest.json".into();
        bundle.shell_preferences.weather_city = "Ä°stanbul".into();
        bundle.countdown = Some(CountdownConfig {
            title: "Yeni YÄ±l".into(),
            target_date: "2027-01-01".into(),
        });
        bundle.todos.push(TodoItem {
            id: "t1".into(),
            text: "AkÅŸam koÅŸusu".into(),
            done: false,
        });

        let tmp_dir = std::env::temp_dir().join(format!(
            "aurora_backup_sanitize_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = std::fs::create_dir_all(&tmp_dir);
        let real_png = tmp_dir.join("cover.png");
        let _ = std::fs::write(&real_png, b"\x89PNG\r\n\x1a\n");

        bundle.widgets = vec![
            DesktopWidgetInstance {
                id: "bad<script>id!".into(),
                kind: "photo-frame".into(),
                variant: "polaroid".into(),
                skin: "glass".into(),
                size: "M".into(),
                x: 20,
                y: 20,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: Some(r"\\attacker-share\share\evil.png".into()),
                countdown_title: None,
                countdown_date: None,
            },
            DesktopWidgetInstance {
                id: "bad<script>id!".into(),
                kind: "photo-frame".into(),
                variant: "polaroid".into(),
                skin: "glass".into(),
                size: "M".into(),
                x: 40,
                y: 40,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: Some(real_png.to_string_lossy().into_owned()),
                countdown_title: None,
                countdown_date: None,
            },
            DesktopWidgetInstance {
                id: "w-retired".into(),
                kind: "quote".into(),
                variant: "editorial".into(),
                skin: "glass".into(),
                size: "M".into(),
                x: 60,
                y: 60,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            },
            DesktopWidgetInstance {
                id: "w-legacy".into(),
                kind: "world-clock".into(),
                variant: String::new(),
                skin: "frameless".into(),
                size: "M".into(),
                x: 80,
                y: 80,
                opacity: None,
                accent_hex: None,
                pinned_top: false,
                note_text: None,
                photo_path: None,
                countdown_title: None,
                countdown_date: None,
            },
        ];

        bundle.pinned_shortcuts = vec![
            PinnedShortcut {
                id: "safe".into(),
                display_name: "SafeApp".into(),
                executable_path: r"C:\Apps\notepad.exe".into(),
                arguments: String::new(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "evil-ps".into(),
                display_name: "EvilPS".into(),
                executable_path: r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
                    .into(),
                arguments: "-enc AAAA".into(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "evil-cmdrun".into(),
                display_name: "EvilCmdRun".into(),
                executable_path: "cmdrun:calc.exe".into(),
                arguments: String::new(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "evil-args".into(),
                display_name: "EvilArgs".into(),
                executable_path: r"C:\Apps\helper.exe".into(),
                arguments: "cmd /c whoami".into(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "evil-script".into(),
                display_name: "EvilScript".into(),
                executable_path: r"C:\Temp\drop.ps1".into(),
                arguments: String::new(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "evil-unc".into(),
                display_name: "EvilUnc".into(),
                executable_path: r"\\evil\share\run.exe".into(),
                arguments: String::new(),
                icon_key: None,
            },
            PinnedShortcut {
                id: "evil-uri".into(),
                display_name: "EvilUri".into(),
                executable_path: "ms-msdt:/id PCWDiagnostic".into(),
                arguments: String::new(),
                icon_key: None,
            },
        ];

        bundle.dock_widgets = vec![
            DockWidgetConfig {
                id: "dw-bad".into(),
                kind: "malicious-unknown-kind".into(),
                enabled: true,
                slot: "left".into(),
                zone: "far-left".into(),
                order: 0,
                variant: "default".into(),
                size: "normal".into(),
                style_mode: "clean".into(),
                wheel_action: "default".into(),
            },
            DockWidgetConfig {
                id: "dw-clock".into(),
                kind: "clock".into(),
                enabled: true,
                slot: "right".into(),
                zone: "far-right".into(),
                order: 0,
                variant: "editorial-2line".into(),
                size: "normal".into(),
                style_mode: "clean".into(),
                wheel_action: "default".into(),
            },
        ];

        bundle.drop_shelf_paths = vec![
            r"\\attacker\share\doc.txt".into(),
            real_png.to_string_lossy().into_owned(),
            "relative/path.txt".into(),
        ];

        sanitize_backup_bundle(&mut bundle, trusted_manifest);

        assert_eq!(
            bundle.shell_preferences.update_manifest_url,
            trusted_manifest
        );
        assert_eq!(bundle.shell_preferences.weather_city, "İstanbul");
        assert_eq!(
            bundle.countdown.as_ref().map(|c| c.title.as_str()),
            Some("Yeni Yıl")
        );
        assert_eq!(bundle.todos[0].text, "Akşam koşusu");

        assert_eq!(bundle.pinned_shortcuts.len(), 1);
        assert_eq!(bundle.pinned_shortcuts[0].id, "safe");

        assert_eq!(bundle.widgets.len(), 3);
        assert_eq!(bundle.widgets[0].id, "badscriptid");
        assert!(bundle.widgets[0].photo_path.is_none());
        assert_eq!(bundle.widgets[1].id, "badscriptid-1");
        assert!(bundle.widgets[1].photo_path.is_some());
        assert_eq!(bundle.widgets[2].kind, "clock");
        assert_eq!(bundle.widgets[2].variant, "world-clock");

        assert_eq!(bundle.dock_widgets.len(), 1);
        assert_eq!(bundle.dock_widgets[0].kind, "clock");

        assert_eq!(bundle.drop_shelf_paths.len(), 1);
        assert_eq!(bundle.drop_shelf_paths[0], real_png.to_string_lossy());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
