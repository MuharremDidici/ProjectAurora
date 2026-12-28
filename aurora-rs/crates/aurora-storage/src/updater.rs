use aurora_core::{
    ReleaseManifest, AURORA_VERSION, DEFAULT_GITHUB_API_LATEST_URL, DEFAULT_GITHUB_MANIFEST_URL,
};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::storage_logger;

pub const OFFICIAL_GITHUB_RELEASE_PREFIX: &str = "https://github.com/MuharremDidici/ProjectAurora/";
pub const OFFICIAL_GITHUB_API_PREFIX: &str =
    "https://api.github.com/repos/MuharremDidici/ProjectAurora/";
pub const OFFICIAL_GITHUB_RAW_PREFIX: &str =
    "https://raw.githubusercontent.com/MuharremDidici/ProjectAurora/";
pub const OFFICIAL_GITHUB_OBJECTS_PREFIX: &str = "https://objects.githubusercontent.com/";
pub const OFFICIAL_GITHUB_RELEASE_ASSETS_PREFIX: &str =
    "https://release-assets.githubusercontent.com/";
pub const OFFICIAL_GITHUB_RELEASES_CDN_PREFIX: &str =
    "https://github-releases.githubusercontent.com/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthenticodeStatus {
    Valid,
    Unsigned,
    InvalidSignature(i32),
}

pub fn is_allowed_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        || trimmed.contains("..")
        || trimmed.contains('\\')
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let allowed_prefix = lower.starts_with("https://github.com/muharremdidici/projectaurora/")
        || lower.starts_with("https://api.github.com/repos/muharremdidici/projectaurora/")
        || lower.starts_with("https://raw.githubusercontent.com/muharremdidici/projectaurora/")
        || lower.starts_with("https://objects.githubusercontent.com/")
        || lower.starts_with("https://release-assets.githubusercontent.com/")
        || lower.starts_with("https://github-releases.githubusercontent.com/");
    if !allowed_prefix {
        return false;
    }
    let after_scheme = &trimmed["https://".len()..];
    let authority = after_scheme.split('/').next().unwrap_or("");
    !authority.is_empty() && !authority.contains('@')
}

#[cfg(windows)]
mod wintrust_ffi {
    use core::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    pub const WTD_UI_NONE: u32 = 2;
    pub const WTD_REVOKE_NONE: u32 = 0;
    pub const WTD_CHOICE_FILE: u32 = 1;
    pub const WTD_STATEACTION_VERIFY: u32 = 1;
    pub const WTD_STATEACTION_CLOSE: u32 = 2;
    pub const TRUST_E_NOSIGNATURE: i32 = 0x800B_0100u32 as i32;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Guid {
        pub data1: u32,
        pub data2: u16,
        pub data3: u16,
        pub data4: [u8; 8],
    }

    pub const WINTRUST_ACTION_GENERIC_VERIFY_V2: Guid = Guid {
        data1: 0x00AA_C56B,
        data2: 0xCD44,
        data3: 0x11D0,
        data4: [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE],
    };

    #[repr(C)]
    pub struct WinTrustFileInfo {
        pub cb_struct: u32,
        pub pcwsz_file_path: *const u16,
        pub h_file: *mut c_void,
        pub pg_known_subject: *const Guid,
    }

    #[repr(C)]
    pub struct WinTrustData {
        pub cb_struct: u32,
        pub p_policy_callback_data: *mut c_void,
        pub p_sip_client_data: *mut c_void,
        pub dw_ui_choice: u32,
        pub fdw_revocation_checks: u32,
        pub dw_union_choice: u32,
        pub p_file: *mut WinTrustFileInfo,
        pub dw_state_action: u32,
        pub h_wvt_state_data: *mut c_void,
        pub pwsz_url_reference: *const u16,
        pub dw_prov_flags: u32,
        pub dw_ui_context: u32,
        pub p_signature_settings: *mut c_void,
    }

    #[link(name = "wintrust")]
    extern "system" {
        fn WinVerifyTrust(
            hwnd: *mut c_void,
            pg_action_id: *mut Guid,
            p_wvt_data: *mut c_void,
        ) -> i32;
    }

    pub fn win_verify_trust_file(path: &Path) -> i32 {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);

        let mut file_info = WinTrustFileInfo {
            cb_struct: std::mem::size_of::<WinTrustFileInfo>() as u32,
            pcwsz_file_path: wide.as_ptr(),
            h_file: core::ptr::null_mut(),
            pg_known_subject: core::ptr::null(),
        };
        let mut action_guid = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let mut trust_data = WinTrustData {
            cb_struct: std::mem::size_of::<WinTrustData>() as u32,
            p_policy_callback_data: core::ptr::null_mut(),
            p_sip_client_data: core::ptr::null_mut(),
            dw_ui_choice: WTD_UI_NONE,
            fdw_revocation_checks: WTD_REVOKE_NONE,
            dw_union_choice: WTD_CHOICE_FILE,
            p_file: &mut file_info,
            dw_state_action: WTD_STATEACTION_VERIFY,
            h_wvt_state_data: core::ptr::null_mut(),
            pwsz_url_reference: core::ptr::null(),
            dw_prov_flags: 0,
            dw_ui_context: 0,
            p_signature_settings: core::ptr::null_mut(),
        };

        let invalid_handle = (-1isize) as *mut c_void;
        // SAFETY: `action_guid` and `trust_data` are stack-allocated with exact Win32 ABI sizes,
        // `file_info.pcwsz_file_path` points to NUL-terminated UTF-16 `wide` live through both calls,
        // and `WTD_STATEACTION_VERIFY` is paired with `WTD_STATEACTION_CLOSE` below.
        let status = unsafe {
            WinVerifyTrust(
                invalid_handle,
                &mut action_guid,
                (&mut trust_data as *mut WinTrustData).cast::<c_void>(),
            )
        };
        trust_data.dw_state_action = WTD_STATEACTION_CLOSE;
        // SAFETY: Closes WinVerifyTrust state data allocated by the preceding VERIFY call.
        unsafe {
            let _ = WinVerifyTrust(
                invalid_handle,
                &mut action_guid,
                (&mut trust_data as *mut WinTrustData).cast::<c_void>(),
            );
        }
        status
    }
}

/// Checks a downloaded installer binary using Windows `WinVerifyTrust` Authenticode verification.
pub fn verify_authenticode_signature(path: &Path) -> anyhow::Result<AuthenticodeStatus> {
    if !path.is_file() {
        anyhow::bail!("Doğrulanacak dosya bulunamadı: {}", path.display());
    }
    #[cfg(windows)]
    {
        let status = wintrust_ffi::win_verify_trust_file(path);
        if status == 0 {
            storage_logger().info(
                "updater",
                "AUTHENTICODE_VALID",
                &format!(
                    "Installer Authenticode signature verified: {:?}",
                    path.file_name()
                ),
            );
            Ok(AuthenticodeStatus::Valid)
        } else if status == wintrust_ffi::TRUST_E_NOSIGNATURE {
            storage_logger().warn(
                "updater",
                "AUTHENTICODE_UNSIGNED",
                &format!(
                    "Installer binary is unsigned (TRUST_E_NOSIGNATURE); relying on SHA-256 verification: {:?}",
                    path.file_name()
                ),
            );
            Ok(AuthenticodeStatus::Unsigned)
        } else {
            storage_logger().error(
                "updater",
                "AUTHENTICODE_INVALID",
                &format!(
                    "Installer Authenticode signature is invalid or tampered (0x{:08X}): {:?}",
                    status as u32,
                    path.file_name()
                ),
            );
            Ok(AuthenticodeStatus::InvalidSignature(status))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(AuthenticodeStatus::Unsigned)
    }
}

/// Verifies Authenticode signature, rejecting any invalid/tampered signature while permitting valid or unsigned builds.
pub fn verify_installer_authenticode(path: &Path) -> anyhow::Result<AuthenticodeStatus> {
    match verify_authenticode_signature(path)? {
        AuthenticodeStatus::InvalidSignature(code) => {
            anyhow::bail!(
                "Authenticode imzası geçersiz veya kurcalanmış (0x{:08X})! Güncelleme reddedildi.",
                code as u32
            );
        }
        status => Ok(status),
    }
}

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
        (
            it.next().unwrap_or(0),
            it.next().unwrap_or(0),
            it.next().unwrap_or(0),
        )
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
        if name.eq_ignore_ascii_case("release-manifest.json") && is_allowed_release_url(url) {
            return Some(url.to_string());
        }
    }
    None
}

pub fn extract_github_asset_sha256(asset: &serde_json::Value) -> String {
    let raw = asset
        .get("digest")
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .trim();
    if raw
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("sha256:"))
    {
        if let Some(hex) = raw.get(7..).map(str::trim) {
            if is_valid_sha256_hex(hex) {
                return hex.to_ascii_uppercase();
            }
        }
    }
    String::new()
}

pub fn parse_manifest_or_github_api(body: &str) -> Option<ReleaseManifest> {
    if let Ok(mut man) = serde_json::from_str::<ReleaseManifest>(body) {
        man.version = man.version.trim().to_string();
        man.download_url = man.download_url.trim().to_string();
        man.sha256 = man.sha256.trim().to_string();
        if is_valid_semver_version(&man.version) && is_allowed_release_url(&man.download_url) {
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
    let mut preferred: Option<(String, String)> = None;
    let mut fallback: Option<(String, String)> = None;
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
        if !is_allowed_release_url(url) || !name.ends_with(".exe") {
            continue;
        }
        let sha256 = extract_github_asset_sha256(asset);
        if name.contains("aurora-kurulum") {
            preferred = Some((url.to_string(), sha256));
            break;
        }
        if fallback.is_none() {
            fallback = Some((url.to_string(), sha256));
        }
    }
    let (download_url, sha256) = preferred.or(fallback)?;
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
        sha256,
        release_notes,
    })
}

pub fn check_for_updates(custom_manifest_url: &str) -> UpdateCheckOutcome {
    let trimmed_custom = custom_manifest_url.trim();
    if !trimmed_custom.is_empty() && !is_allowed_release_url(trimmed_custom) {
        return UpdateCheckOutcome {
            success: false,
            update_available: false,
            current_version: AURORA_VERSION.into(),
            latest_version: AURORA_VERSION.into(),
            message: "Yalnızca resmi ProjectAurora GitHub güncelleme kaynakları kabul edilir."
                .into(),
            manifest: None,
        };
    }

    let url = if trimmed_custom.is_empty() {
        DEFAULT_GITHUB_MANIFEST_URL
    } else {
        trimmed_custom
    };

    let fetch_body = |target_url: &str, accept_github: bool| -> Option<String> {
        if !is_allowed_release_url(target_url) {
            return None;
        }
        let mut req = ureq::get(target_url)
            .set("User-Agent", &format!("ProjectAurora/{AURORA_VERSION}"))
            .timeout(std::time::Duration::from_secs(12));
        if accept_github {
            req = req.set("Accept", "application/vnd.github+json");
        }
        let resp = req.call().ok()?;
        if !is_allowed_release_url(resp.get_url()) {
            return None;
        }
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
    if !is_allowed_release_url(manifest.download_url.trim()) {
        anyhow::bail!("Yalnızca resmi ProjectAurora güncelleme kaynakları kabul edilir.");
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
    if !is_allowed_release_url(resp.get_url()) {
        anyhow::bail!(
            "Yönlendirme sonrası güncelleme kaynağı güvenilir değil: {}",
            resp.get_url()
        );
    }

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
    verify_staged_hash_and_authenticode(&tmp_path, &actual_hex, &expected)?;
    finalize_staged_installer(&tmp_path, &out_path)?;
    on_progress(100);
    Ok(out_path)
}

fn verify_staged_hash(tmp_path: &Path, actual_hex: &str, expected_hex: &str) -> anyhow::Result<()> {
    if actual_hex != expected_hex {
        let _ = std::fs::remove_file(tmp_path);
        anyhow::bail!("SHA-256 doğrulama hatası! İndirilen dosya reddedildi.");
    }
    Ok(())
}

fn verify_staged_hash_and_authenticode(
    tmp_path: &Path,
    actual_hex: &str,
    expected_hex: &str,
) -> anyhow::Result<()> {
    verify_staged_hash(tmp_path, actual_hex, expected_hex)?;
    if let Err(err) = verify_installer_authenticode(tmp_path) {
        let _ = std::fs::remove_file(tmp_path);
        return Err(err);
    }
    Ok(())
}

fn finalize_staged_installer(tmp_path: &Path, out_path: &Path) -> anyhow::Result<()> {
    if out_path.exists() {
        let _ = std::fs::remove_file(out_path);
    }
    std::fs::rename(tmp_path, out_path)?;
    Ok(())
}

#[cfg(test)]
fn verify_and_finalize_downloaded_file(
    tmp_path: &Path,
    out_path: &Path,
    actual_hex: &str,
    expected_hex: &str,
) -> anyhow::Result<()> {
    verify_staged_hash(tmp_path, actual_hex, expected_hex)?;
    finalize_staged_installer(tmp_path, out_path)
}

#[cfg(test)]
// Test-only assertions may unwrap setup I/O per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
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
        assert!(m2.sha256.is_empty());
    }

    #[test]
    fn github_release_api_fallback_extracts_sha256_digest_when_present() {
        let digest_hex = "830a33d8fe552db0dde44429775fe4afdcb272d013d453b4024e3548293cf0d8";
        let api_with_digest = format!(
            r#"{{
                "tag_name": "v8.4.2",
                "assets": [
                    {{
                        "name": "Aurora-Kurulum-v8.4.2-x64.exe",
                        "digest": "sha256:{digest_hex}",
                        "browser_download_url": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v8.4.2/Aurora-Kurulum-v8.4.2-x64.exe"
                    }}
                ]
            }}"#
        );
        let parsed = parse_manifest_or_github_api(&api_with_digest).expect("api with digest");
        assert_eq!(parsed.version, "8.4.2");
        assert_eq!(parsed.sha256, digest_hex.to_ascii_uppercase());

        // Malformed or non-sha256 digests are safely ignored (empty sha256)
        let bad_digest_api = r#"{
            "tag_name": "v8.4.2",
            "assets": [
                {
                    "name": "Aurora-Kurulum-v8.4.2-x64.exe",
                    "digest": "md5:1234",
                    "browser_download_url": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v8.4.2/Aurora-Kurulum-v8.4.2-x64.exe"
                }
            ]
        }"#;
        let parsed_bad = parse_manifest_or_github_api(bad_digest_api).expect("api with bad digest");
        assert!(parsed_bad.sha256.is_empty());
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
        let e1 = vault
            .record_text("https://aurora.local", Some("Opera"))
            .unwrap();
        let _e2 = vault
            .record_text("https://aurora.local", Some("Opera"))
            .unwrap();
        assert_eq!(vault.total_count(), 1);
        assert!(vault.toggle_pin(e1.id));
        let _e3 = vault
            .record_text("İkinci pano kaydı", Some("Antigravity"))
            .unwrap();
        assert_eq!(vault.clear_unpinned(), 1);
        assert_eq!(vault.total_count(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_panic_manifest_and_semver_parsing_handles_malformed_inputs() {
        for bad in [
            "",
            "   ",
            "{bad",
            "null",
            "[]",
            r#"{"tag_name":"","assets":"oops"}"#,
        ] {
            assert!(parse_manifest_or_github_api(bad).is_none());
        }
        assert_eq!(
            compare_semver("v7.3.0-beta.1", "7.3.0"),
            std::cmp::Ordering::Equal
        );
        assert_eq!(
            compare_semver("invalid", "0.0.0"),
            std::cmp::Ordering::Equal
        );
        assert!(compare_semver("99999999999999999999.0.0", "1.0.0").is_lt());
    }

    #[test]
    fn updater_enforces_https_semver_path_safety_and_mandatory_sha256() {
        let dir = std::env::temp_dir().join(format!("aurora_upd_sec_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        // 1. Untrusted / HTTP manifest URLs are rejected
        for bad_manifest_url in [
            "http://example.com/release-manifest.json",
            "https://evil.example.com/release-manifest.json",
            "https://github.com/other/repo/releases/download/v9.0.0/release-manifest.json",
            "https://github.com/MuharremDidici/ProjectAurora.evil.com/release-manifest.json",
            "https://github.com/MuharremDidici/ProjectAurora@evil.com/release-manifest.json",
        ] {
            let res = check_for_updates(bad_manifest_url);
            assert!(!res.success, "expected rejection for {bad_manifest_url}");
            assert!(!res.update_available);
        }

        // Official prefixes are accepted
        assert!(is_allowed_release_url(
            "https://github.com/MuharremDidici/ProjectAurora/releases/download/v8.4.0/Aurora-Kurulum-v8.4.0-x64.exe"
        ));
        assert!(is_allowed_release_url(
            "https://api.github.com/repos/MuharremDidici/ProjectAurora/releases/latest"
        ));
        assert!(is_allowed_release_url(
            "https://raw.githubusercontent.com/MuharremDidici/ProjectAurora/main/release-manifest.json"
        ));
        assert!(is_allowed_release_url(
            "https://objects.githubusercontent.com/github-production-release-asset-2e65be/asset.exe"
        ));
        assert!(is_allowed_release_url(
            "https://release-assets.githubusercontent.com/github-production-release-asset/1468393046/asset.exe?sp=r&jwt=a.b.c"
        ));
        assert!(is_allowed_release_url(
            "https://github-releases.githubusercontent.com/1234/asset.exe"
        ));
        assert!(!is_allowed_release_url(
            "https://github.com/other/ProjectAurora/releases/latest"
        ));
        assert!(!is_allowed_release_url(
            "https://api.github.com/repos/other/ProjectAurora/releases/latest"
        ));
        assert!(!is_allowed_release_url(
            "https://raw.githubusercontent.com/other/ProjectAurora/main/release-manifest.json"
        ));
        assert!(!is_allowed_release_url(
            "http://release-assets.githubusercontent.com/github-production-release-asset/1468393046/asset.exe"
        ));
        assert!(!is_allowed_release_url(
            "https://release-assets.githubusercontent.com.evil.com/asset.exe"
        ));
        assert!(!is_allowed_release_url(
            "https://github.com/MuharremDidici/ProjectAurora/releases/../../other/repo/setup.exe"
        ));
        assert!(!is_allowed_release_url(
            "https://github.com/MuharremDidici/ProjectAurora/releases\\evil\\setup.exe"
        ));
        assert!(!is_allowed_release_url(
            "https://objects.githubusercontent.com/bucket/../secret.exe"
        ));
        assert!(!is_allowed_release_url(
            "https://release-assets.githubusercontent.com/bucket/../secret.exe"
        ));

        // 2. HTTP and untrusted HTTPS download URLs are rejected
        let valid_sha = "A".repeat(64);
        for bad_dl in [
            "http://example.com/setup.exe",
            "https://example.com/setup.exe",
            "https://github.com/attacker/ProjectAurora/releases/download/v9.0.0/setup.exe",
        ] {
            let m_bad = ReleaseManifest {
                version: "9.0.0".into(),
                published_at_utc: String::new(),
                download_url: bad_dl.into(),
                sha256: valid_sha.clone(),
                release_notes: String::new(),
            };
            assert!(
                download_and_verify_installer(&m_bad, &dir, |_| {}).is_err(),
                "expected download rejection for {bad_dl}"
            );
        }

        // 3. Path traversal / non-SemVer version strings are rejected
        for bad_ver in [
            "../../evil",
            "9.0.0/evil",
            "9.0.0\\evil",
            "v9.0",
            "9.0.0..1",
            "",
        ] {
            assert!(
                !is_valid_semver_version(bad_ver),
                "expected invalid: {bad_ver}"
            );
            let m_bad_ver = ReleaseManifest {
                version: bad_ver.into(),
                published_at_utc: String::new(),
                download_url: "https://github.com/MuharremDidici/ProjectAurora/releases/download/v9.0.0/setup.exe".into(),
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
                download_url: "https://github.com/MuharremDidici/ProjectAurora/releases/download/v9.0.0/setup.exe".into(),
                sha256: bad_sha.into(),
                release_notes: String::new(),
            };
            assert!(download_and_verify_installer(&m_bad_sha, &dir, |_| {}).is_err());
        }

        // 5. GitHub release API sibling release-manifest.json extraction enforces allowlist
        let api_json = r#"{
            "tag_name": "v8.4.0",
            "assets": [
                {"name": "Aurora-Kurulum-v8.4.0-x64.exe", "browser_download_url": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v8.4.0/Aurora-Kurulum-v8.4.0-x64.exe"},
                {"name": "release-manifest.json", "browser_download_url": "https://github.com/MuharremDidici/ProjectAurora/releases/download/v8.4.0/release-manifest.json"}
            ]
        }"#;
        assert_eq!(
            extract_github_release_manifest_asset_url(api_json).as_deref(),
            Some("https://github.com/MuharremDidici/ProjectAurora/releases/download/v8.4.0/release-manifest.json")
        );

        let evil_api_json = r#"{
            "tag_name": "v8.4.0",
            "assets": [
                {"name": "Aurora-Kurulum-v8.4.0-x64.exe", "browser_download_url": "https://evil.example.com/setup.exe"},
                {"name": "release-manifest.json", "browser_download_url": "https://evil.example.com/release-manifest.json"}
            ]
        }"#;
        assert!(extract_github_release_manifest_asset_url(evil_api_json).is_none());
        assert!(parse_manifest_or_github_api(evil_api_json).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn authenticode_check_distinguishes_valid_unsigned_and_tampered_binaries() {
        // 1. Struct layout sanity check for Win64 WinVerifyTrust
        assert_eq!(std::mem::size_of::<wintrust_ffi::WinTrustFileInfo>(), 32);
        assert_eq!(std::mem::size_of::<wintrust_ffi::WinTrustData>(), 88);

        // 2. Current test executable is an unsigned PE -> Unsigned (allowed)
        let current = std::env::current_exe().unwrap();
        assert_eq!(
            verify_authenticode_signature(&current).unwrap(),
            AuthenticodeStatus::Unsigned
        );
        assert_eq!(
            verify_installer_authenticode(&current).unwrap(),
            AuthenticodeStatus::Unsigned
        );

        // 3. Non-PE / malformed binary is rejected as InvalidSignature
        let dir = std::env::temp_dir().join(format!("aurora_auth_tamper_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let non_pe = dir.join("not_an_exe.exe");
        std::fs::write(&non_pe, b"not a valid PE executable").unwrap();
        assert!(matches!(
            verify_authenticode_signature(&non_pe).unwrap(),
            AuthenticodeStatus::InvalidSignature(_)
        ));
        assert!(verify_installer_authenticode(&non_pe).is_err());

        // 4. Embedded-Authenticode signed binary (if present on host) -> Valid, and tampered copy -> InvalidSignature
        let signed_candidates = [
            Path::new(r"C:\Program Files\Git\cmd\git.exe"),
            Path::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            Path::new(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        ];
        if let Some(signed_bin) = signed_candidates.iter().copied().find(|p| {
            p.exists() && verify_authenticode_signature(p).ok() == Some(AuthenticodeStatus::Valid)
        }) {
            assert_eq!(
                verify_installer_authenticode(signed_bin).unwrap(),
                AuthenticodeStatus::Valid
            );
            let tampered = dir.join("tampered.exe");
            let mut bytes = std::fs::read(signed_bin).unwrap();
            let mid = bytes.len() / 2;
            bytes[mid] ^= 0xFF;
            std::fs::write(&tampered, &bytes).unwrap();
            assert!(matches!(
                verify_authenticode_signature(&tampered).unwrap(),
                AuthenticodeStatus::InvalidSignature(_)
            ));
            assert!(verify_installer_authenticode(&tampered).is_err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_and_finalize_rejects_hash_mismatch_and_renames_atomically() {
        let dir = std::env::temp_dir().join(format!("aurora_upd_fin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let tmp = dir.join("setup.exe.tmp");
        let out = dir.join("setup.exe");
        std::fs::write(&tmp, b"corrupt-bytes").unwrap();
        assert!(
            verify_and_finalize_downloaded_file(&tmp, &out, &"0".repeat(64), &"F".repeat(64))
                .is_err()
        );
        assert!(!tmp.exists(), "failed hash check must remove .tmp file");
        assert!(!out.exists(), "failed hash check must not create final exe");

        std::fs::write(&tmp, b"valid-bytes").unwrap();
        verify_and_finalize_downloaded_file(&tmp, &out, &"A".repeat(64), &"A".repeat(64)).unwrap();
        assert!(!tmp.exists());
        assert_eq!(std::fs::read(&out).unwrap(), b"valid-bytes");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn staged_authenticode_failure_preserves_existing_installer_and_removes_tmp() {
        let dir =
            std::env::temp_dir().join(format!("aurora_upd_stage_auth_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let out = dir.join("Aurora-Kurulum-v8.4.0-x64.exe");
        let tmp = dir.join("Aurora-Kurulum-v8.4.0-x64.exe.tmp");
        std::fs::write(&out, b"existing-valid-installer").unwrap();

        // Invalid/non-PE staged .tmp file fails Authenticode BEFORE out_path is touched
        std::fs::write(&tmp, b"tampered-not-a-pe").unwrap();
        let sha = "A".repeat(64);
        assert!(verify_staged_hash_and_authenticode(&tmp, &sha, &sha).is_err());
        assert!(!tmp.exists(), "failed Authenticode must delete .tmp");
        assert_eq!(
            std::fs::read(&out).unwrap(),
            b"existing-valid-installer",
            "existing installer must not be destroyed by staged Authenticode failure"
        );

        // Unsigned valid PE staged as .exe.tmp succeeds and can then be finalized
        let current = std::env::current_exe().unwrap();
        std::fs::copy(&current, &tmp).unwrap();
        verify_staged_hash_and_authenticode(&tmp, &sha, &sha).unwrap();
        finalize_staged_installer(&tmp, &out).unwrap();
        assert!(!tmp.exists());
        assert!(out.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
