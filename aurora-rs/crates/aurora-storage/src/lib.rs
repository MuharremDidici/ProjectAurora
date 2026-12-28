pub mod aurora_db;
pub mod aux_state;
pub mod backup_sanitize;
pub mod clipboard_db;
pub mod glass_guard;
pub mod logger;
pub mod prefs;
pub mod updater;
pub mod widgets_store;

pub use aurora_db::*;
pub use aux_state::*;
pub use backup_sanitize::*;
pub use clipboard_db::*;
pub use glass_guard::*;
pub use logger::*;
pub use prefs::*;
pub use updater::*;
pub use widgets_store::*;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

static ATOMIC_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static STORAGE_LOGGER: OnceLock<PrivacySafeLogger> = OnceLock::new();

pub(crate) fn storage_logger() -> &'static PrivacySafeLogger {
    STORAGE_LOGGER.get_or_init(|| PrivacySafeLogger::new(None))
}

/// Resolves `%LOCALAPPDATA%\ProjectAurora` (100% shared with v2.x for seamless zero-loss upgrades!).
pub fn aurora_root_dir() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let root = local.join("ProjectAurora");
    let _ = std::fs::create_dir_all(root.join("data"));
    let _ = std::fs::create_dir_all(root.join("logs"));
    let _ = std::fs::create_dir_all(root.join("cache"));
    root
}

pub fn aurora_data_dir() -> PathBuf {
    aurora_root_dir().join("data")
}

pub fn aurora_logs_dir() -> PathBuf {
    aurora_root_dir().join("logs")
}

fn unique_temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("aurora");
    let pid = std::process::id();
    let seq = ATOMIC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!("{name}.{pid}.{seq}.tmp");
    match path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => parent.join(tmp_name),
        None => PathBuf::from(tmp_name),
    }
}

fn is_retryable_rename_error(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = unique_temp_path(path);
    let write_res = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        std::io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }

    const MAX_RETRIES: usize = 5;
    let mut attempt = 0usize;
    loop {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(err) if attempt < MAX_RETRIES && is_retryable_rename_error(&err) => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            Err(err) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(err);
            }
        }
    }
}

/// Rotates a corrupt non-empty JSON file to `*.corrupt.<unix_ts>.bak` and logs via `PrivacySafeLogger`.
pub(crate) fn rotate_corrupt_file(path: &Path, category: &str, reason: &str) {
    if !path.exists() {
        return;
    }
    let ts = chrono::Utc::now().timestamp();
    let orig_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("corrupt.json");
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    let mut candidate = match parent {
        Some(p) => p.join(format!("{orig_name}.corrupt.{ts}.bak")),
        None => PathBuf::from(format!("{orig_name}.corrupt.{ts}.bak")),
    };
    if candidate.exists() {
        let seq = ATOMIC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let alt = format!("{orig_name}.corrupt.{ts}.{seq}.bak");
        candidate = match parent {
            Some(p) => p.join(alt),
            None => PathBuf::from(alt),
        };
    }
    match std::fs::rename(path, &candidate) {
        Ok(()) => {
            storage_logger().warn(
                category,
                "CORRUPT_JSON_ROTATED",
                &format!(
                    "Rotated corrupt {orig_name} to {:?}: {reason}",
                    candidate.file_name()
                ),
            );
        }
        Err(err) => {
            storage_logger().error(
                category,
                "CORRUPT_JSON_ROTATE_FAILED",
                &format!("Failed to rotate corrupt {orig_name}: {reason} (rename err: {err})"),
            );
        }
    }
}

pub(crate) fn read_json_or_rotate<T>(path: &Path, category: &str) -> T
where
    T: serde::de::DeserializeOwned + Default,
{
    if !path.exists() {
        return T::default();
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(err) => {
            storage_logger().warn(
                category,
                "JSON_READ_FAILED",
                &format!("Failed to read {:?}: {err}", path.file_name()),
            );
            return T::default();
        }
    };
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return T::default();
    }
    match String::from_utf8(bytes) {
        Ok(raw) => match serde_json::from_str::<T>(&raw) {
            Ok(parsed) => parsed,
            Err(err) => {
                rotate_corrupt_file(path, category, &format!("JSON parse error: {err}"));
                T::default()
            }
        },
        Err(err) => {
            rotate_corrupt_file(path, category, &format!("UTF-8 decode error: {err}"));
            T::default()
        }
    }
}

#[cfg(test)]
// Test-only assertions may unwrap setup I/O per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_bytes_writes_unique_temp_and_cleans_up() {
        let dir = std::env::temp_dir().join(format!("aurora_atomic_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let target = dir.join("config.json");
        atomic_write_bytes(&target, br#"{"v":1}"#).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), br#"{"v":1}"#);

        atomic_write_bytes(&target, br#"{"v":2}"#).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), br#"{"v":2}"#);

        // No stray .tmp files left behind
        let tmp_leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(tmp_leftovers.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
