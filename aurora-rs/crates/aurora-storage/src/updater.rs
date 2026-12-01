use std::io::Read;
use std::path::{Path, PathBuf};
use aurora_core::{
    ReleaseManifest, AURORA_VERSION, DEFAULT_GITHUB_API_LATEST_URL, DEFAULT_GITHUB_MANIFEST_URL,
};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub struct UpdateCheckOutcome {
    pub success: bool,
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub message: String,
    pub manifest: Option<ReleaseManifest>,
}

pub fn compare_semver(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> (u32, u32, u32) {
        let clean = s.trim().trim_start_matches(['v', 'V']);
        let main = clean.split(['-', '+']).next().unwrap_or("0.0.0");
        let mut it = main.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
    };
    parse(a).cmp(&parse(b))
}

pub fn is_valid_semver_version(version: &str) -> bool {
    let v = version.trim();
    if v.is_empty() || v.len() > 64 || v.contains("..") {
        return false;
    }
    if !v
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    {
        return false;
    }
    let core = v.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    if core.len() < v.len() {
        let rest = &v[core.len()..];
        if rest.len() <= 1 || rest.ends_with('.') || rest.ends_with('-') || rest.ends_with('+') {
            return false;
        }
    }
    true
}

pub fn is_valid_sha256_hex(sha: &str) -> bool {
    let trimmed = sha.trim();
    trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn extract_github_release_manifest_asset_url(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let assets = v.get("assets").and_then(|x| x.as_array())?;
    for asset in assets {
        let name = asset
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or_default();
        let url = asset
            .get("browser_download_url")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .trim();
        if name.eq_ignore_ascii_case("release-manifest.json") && url.starts_with("https://") {
            return Some(url.to_string());
        }
    }
    None
}

pub fn parse_manifest_or_github_api(body: &str) -> Option<ReleaseManifest> {
    if let Ok(mut man) = serde_json::from_str::<ReleaseManifest>(body) {
        man.version = man.version.trim().to_string();
        man.download_url = man.download_url.trim().to_string();
        man.sha256 = man.sha256.trim().to_string();
        if is_valid_semver_version(&man.version) && man.download_url.starts_with("https://") {
            return Some(man);
        }
    }

    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let tag_raw = v.get("tag_name").and_then(|x| x.as_str())?;
    let version = tag_raw.trim().trim_start_matches(['v', 'V']).to_string();
    if !is_valid_semver_version(&version) {
        return None;
    }

    let assets = v.get("assets").and_then(|x| x.as_array())?;
    let mut preferred: Option<String> = None;
    let mut fallback: Option<String> = None;
    for asset in assets {
        let name = asset
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let url = asset
            .get("browser_download_url")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .trim();
        if !url.starts_with("https://") || !name.ends_with(".exe") {
            continue;
        }
        if name.contains("aurora-kurulum") {
            preferred = Some(url.to_string());
            break;
        }
        if fallback.is_none() {
            fallback = Some(url.to_string());
        }
    }
    let download_url = preferred.or(fallback)?;
    let published_at_utc = v
        .get("published_at")
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .to_string();
    let release_notes = v
        .get("body")
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();

    Some(ReleaseManifest {
        version,
        published_at_utc,
        download_url,
        sha256: String::new(),
        release_notes,
    })
}

pub fn check_for_updates(custom_manifest_url: &str) -> UpdateCheckOutcome {
    let trimmed_custom = custom_manifest_url.trim();
    if !trimmed_custom.is_empty() && !trimmed_custom.starts_with("https://") {
        return UpdateCheckOutcome {
            success: false,
            update_available: false,
            current_version: AURORA_VERSION.into(),
            latest_version: AURORA_VERSION.into(),
            message: "Yalnızca HTTPS güncelleme manifesti kaynakları kabul edilir.".into(),
            manifest: None,
        };
    }

    let url = if trimmed_custom.is_empty() {
        DEFAULT_GITHUB_MANIFEST_URL
    } else {
        trimmed_custom
    };

    let fetch_body = |target_url: &str, accept_github: bool| -> Option<String> {
        if !target_url.starts_with("https://") {
            return None;
        }
        let mut req = ureq::get(target_url)
            .set("User-Agent", &format!("ProjectAurora/{AURORA_VERSION}"))
            .timeout(std::time::Duration::from_secs(12));
        if accept_github {
            req = req.set("Accept", "application/vnd.github+json");
        }
        let resp = req.call().ok()?;
        resp.into_string().ok()
    };

    let mut manifest = fetch_body(url, false).and_then(|b| parse_manifest_or_github_api(&b));
    if manifest.is_none() && url.eq_ignore_ascii_case(DEFAULT_GITHUB_MANIFEST_URL) {
        if let Some(api_body) = fetch_body(DEFAULT_GITHUB_API_LATEST_URL, true) {
            if let Some(sibling_url) = extract_github_release_manifest_asset_url(&api_body) {
                manifest =
                    fetch_body(&sibling_url, false).and_then(|b| parse_manifest_or_github_api(&b));
            }
            if manifest.is_none() {
                manifest = parse_manifest_or_github_api(&api_body);
            }
        }
    }

    let Some(manifest) = manifest else {
        return UpdateCheckOutcome {
            success: false,
            update_available: false,
            current_version: AURORA_VERSION.into(),
            latest_version: AURORA_VERSION.into(),
            message: "Güncelleme sunucusuna ulaşılamadı veya sürüm manifesti okunamadı.".into(),
            manifest: None,
        };
    };

    let newer = compare_semver(&manifest.version, AURORA_VERSION).is_gt();
    if newer && !is_valid_sha256_hex(&manifest.sha256) {
        return UpdateCheckOutcome {
            success: false,
            update_available: false,
            current_version: AURORA_VERSION.into(),
            latest_version: manifest.version,
            message: "Yeni sürüm bulundu ancak SHA-256 doğrulama imzası eksik veya geçersiz."
                .into(),
            manifest: None,
        };
    }

    UpdateCheckOutcome {
        success: true,
        update_available: newer,
        current_version: AURORA_VERSION.into(),
        latest_version: manifest.version.clone(),
        message: if newer {
            format!("Yeni sürüm hazır: v{}", manifest.version)
        } else {
            format!("Aurora v{AURORA_VERSION} en güncel sürüm.")
        },
        manifest: if newer { Some(manifest) } else { None },
    }
}

pub fn download_and_verify_installer<F>(
    manifest: &ReleaseManifest,
    dest_dir: &Path,
    mut on_progress: F,
) -> anyhow::Result<PathBuf>
where
    F: FnMut(u8),
{
    if !manifest.download_url.trim().starts_with("https://") {
        anyhow::bail!("Yalnızca HTTPS güncelleme kaynakları kabul edilir.");
    }
    let clean_ver = manifest.version.trim();
    if !is_valid_semver_version(clean_ver) {
        anyhow::bail!("Geçersiz sürüm biçimi: güvenlik nedeniyle reddedildi.");
    }
    let expected = manifest.sha256.trim().to_ascii_uppercase();
    if !is_valid_sha256_hex(&expected) {
        anyhow::bail!("Eksik veya geçersiz SHA-256 doğrulama imzası! Güncelleme reddedildi.");
    }

    std::fs::create_dir_all(dest_dir)?;
    let out_path = dest_dir.join(format!("Aurora-Kurulum-v{clean_ver}-x64.exe"));
    let tmp_path = dest_dir.join(format!("Aurora-Kurulum-v{clean_ver}-x64.exe.tmp"));
    let _ = std::fs::remove_file(&tmp_path);

    let resp = ureq::get(manifest.download_url.trim())
        .set("User-Agent", &format!("ProjectAurora/{AURORA_VERSION}"))
        .timeout(std::time::Duration::from_secs(90))
        .call()?;

    let total_len: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    let mut reader = resp.into_reader();
    let mut hasher = Sha256::new();
    let write_res: anyhow::Result<()> = (|| {
        let mut file = std::fs::File::create(&tmp_path)?;
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded = 0u64;

        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            std::io::Write::write_all(&mut file, &buf[..n])?;
            hasher.update(&buf[..n]);
            downloaded += n as u64;
            if let Some(pct) = downloaded.saturating_mul(100).checked_div(total_len) {
                on_progress(pct.min(99) as u8);
            }
        }
        std::io::Write::flush(&mut file)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    let actual_hex = hex::encode_upper(hasher.finalize());
    verify_and_finalize_downloaded_file(&tmp_path, &out_path, &actual_hex, &expected)?;
    on_progress(100);
    Ok(out_path)
}

fn verify_and_finalize_downloaded_file(
    tmp_path: &Path,
    out_path: &Path,
    actual_hex: &str,
    expected_hex: &str,
) -> anyhow::Result<()> {
    if actual_hex != expected_hex {
        let _ = std::fs::remove_file(tmp_path);
        anyhow::bail!("SHA-256 doğrulama hatası! İndirilen dosya reddedildi.");
    }
    if out_path.exists() {
        let _ = std::fs::remove_file(out_path);
    }
    std::fs::rename(tmp_path, out_path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AuroraDb, ClipboardVaultDb, ShellPreferencesStore};

    #[test]
    fn semver_comparison_handles_v_prefix() {
        assert!(compare_semver("v3.0.0", "2.5.1").is_gt());
        assert!(compare_semver("7.2.0", "3.0.0").is_gt());
        assert!(compare_semver("7.2.0", "2.5.1").is_gt());
        assert!(compare_semver("3.0.0", "3.0.0").is_eq());
        assert!(compare_semver("2.4.1", "3.0.0").is_lt());
    }

    #[test]
    fn parses_manifest_and_github_release_api_fallback() {
        let direct_json = r#"{
            "version": "7.2.0",
            "publishedAtUtc": "2026-11-26T09:00:00Z",
            "downloadUrl": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v7.2.0/Aurora-Kurulum-v7.2.0-x64.exe",
            "sha256": "ABCDEF",
            "releaseNotes": "v7.2.0 notes"
        }"#;
        let m1 = parse_manifest_or_github_api(direct_json).expect("direct manifest");
        assert_eq!(m1.version, "7.2.0");
        assert_eq!(m1.sha256, "ABCDEF");
        assert!(m1.download_url.ends_with("Aurora-Kurulum-v7.2.0-x64.exe"));

        let github_api_json = r#"{
            "tag_name": "v7.2.0",
            "published_at": "2026-11-26T09:05:00Z",
            "body": "Aurora v7.2.0 release",
            "assets": [
                {
                    "name": "Project-Aurora-TekTik-Kurulum-v7.2.0.zip",
                    "browser_download_url": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v7.2.0/Project-Aurora-TekTik-Kurulum-v7.2.0.zip"
                },
                {
                    "name": "Aurora-Kurulum-v7.2.0-x64.exe",
                    "browser_download_url": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v7.2.0/Aurora-Kurulum-v7.2.0-x64.exe"
                }
            ]
        }"#;
        let m2 = parse_manifest_or_github_api(github_api_json).expect("github api fallback");
        assert_eq!(m2.version, "7.2.0");
        assert_eq!(m2.published_at_utc, "2026-11-26T09:05:00Z");
        assert_eq!(m2.release_notes, "Aurora v7.2.0 release");
        assert!(m2.download_url.ends_with("Aurora-Kurulum-v7.2.0-x64.exe"));
    }

    #[test]
    fn v2_compatible_sqlite_and_prefs_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aurora_rs_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let prefs_store = ShellPreferencesStore::new(Some(dir.join("shell_settings.json")));
        let mut p = prefs_store.load();
        p.dock_density = "Compact".into();
        p.show_clock_seconds = true;
        prefs_store.save(&p);
        let p2 = prefs_store.load();
        assert_eq!(p2.effective_dock_density(), "Compact");
        assert!(p2.show_clock_seconds);
        assert!(p2.effective_reserve_dock_work_area());

        let db = AuroraDb::open(Some(dir.join("aurora.db")));
        assert!(!db.entered_recovery);
        let shortcuts = db.load_pinned_shortcuts();
        assert!(shortcuts.len() >= 5);

        let vault = ClipboardVaultDb::open(Some(dir.clone()));
        let e1 = vault.record_text("https://aurora.local", Some("Opera")).unwrap();
        let _e2 = vault.record_text("https://aurora.local", Some("Opera")).unwrap();
        assert_eq!(vault.total_count(), 1);
        assert!(vault.toggle_pin(e1.id));
        let _e3 = vault.record_text("İkinci pano kaydı", Some("Antigravity")).unwrap();
        assert_eq!(vault.clear_unpinned(), 1);
        assert_eq!(vault.total_count(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_panic_manifest_and_semver_parsing_handles_malformed_inputs() {
        for bad in ["", "   ", "{bad", "null", "[]", r#"{"tag_name":"","assets":"oops"}"#] {
            assert!(parse_manifest_or_github_api(bad).is_none());
        }
        assert_eq!(compare_semver("v7.3.0-beta.1", "7.3.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare_semver("invalid", "0.0.0"), std::cmp::Ordering::Equal);
        assert!(compare_semver("99999999999999999999.0.0", "1.0.0").is_lt());
    }

    #[test]
    fn updater_enforces_https_semver_path_safety_and_mandatory_sha256() {
        let dir = std::env::temp_dir().join(format!("aurora_upd_sec_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        // 1. Custom manifest URL over http:// is rejected
        let http_res = check_for_updates("http://example.com/release-manifest.json");
        assert!(!http_res.success);
        assert!(!http_res.update_available);

        // 2. HTTP download URL is rejected
        let valid_sha = "A".repeat(64);
        let m_http = ReleaseManifest {
            version: "9.0.0".into(),
            published_at_utc: String::new(),
            download_url: "http://example.com/setup.exe".into(),
            sha256: valid_sha.clone(),
            release_notes: String::new(),
        };
        assert!(download_and_verify_installer(&m_http, &dir, |_| {}).is_err());

        // 3. Path traversal / non-SemVer version strings are rejected
        for bad_ver in ["../../evil", "9.0.0/evil", "9.0.0\\evil", "v9.0", "9.0.0..1", ""] {
            assert!(!is_valid_semver_version(bad_ver), "expected invalid: {bad_ver}");
            let m_bad_ver = ReleaseManifest {
                version: bad_ver.into(),
                published_at_utc: String::new(),
                download_url: "https://example.com/setup.exe".into(),
                sha256: valid_sha.clone(),
                release_notes: String::new(),
            };
            assert!(download_and_verify_installer(&m_bad_ver, &dir, |_| {}).is_err());
        }

        // 4. Empty or malformed sha256 is NEVER silently skipped
        for bad_sha in ["", "   ", "ABCDEF", &"G".repeat(64)] {
            let m_bad_sha = ReleaseManifest {
                version: "9.0.0".into(),
                published_at_utc: String::new(),
                download_url: "https://example.com/setup.exe".into(),
                sha256: bad_sha.into(),
                release_notes: String::new(),
            };
            assert!(download_and_verify_installer(&m_bad_sha, &dir, |_| {}).is_err());
        }

        // 5. GitHub release API sibling release-manifest.json extraction
        let api_json = r#"{
            "tag_name": "v8.4.0",
            "assets": [
                {"name": "Aurora-Kurulum-v8.4.0-x64.exe", "browser_download_url": "https://github.com/a/b/releases/download/v8.4.0/Aurora-Kurulum-v8.4.0-x64.exe"},
                {"name": "release-manifest.json", "browser_download_url": "https://github.com/a/b/releases/download/v8.4.0/release-manifest.json"}
            ]
        }"#;
        assert_eq!(
            extract_github_release_manifest_asset_url(api_json).as_deref(),
            Some("https://github.com/a/b/releases/download/v8.4.0/release-manifest.json")
        );
    }

    #[test]
    fn verify_and_finalize_rejects_hash_mismatch_and_renames_atomically() {
        let dir = std::env::temp_dir().join(format!("aurora_upd_fin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let tmp = dir.join("setup.exe.tmp");
        let out = dir.join("setup.exe");
        std::fs::write(&tmp, b"corrupt-bytes").unwrap();
        assert!(verify_and_finalize_downloaded_file(&tmp, &out, &"0".repeat(64), &"F".repeat(64)).is_err());
        assert!(!tmp.exists(), "failed hash check must remove .tmp file");
        assert!(!out.exists(), "failed hash check must not create final exe");

        std::fs::write(&tmp, b"valid-bytes").unwrap();
        verify_and_finalize_downloaded_file(&tmp, &out, &"A".repeat(64), &"A".repeat(64)).unwrap();
        assert!(!tmp.exists());
        assert_eq!(std::fs::read(&out).unwrap(), b"valid-bytes");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
