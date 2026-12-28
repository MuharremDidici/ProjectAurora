use chrono::{NaiveDate, Utc};
use parking_lot::Mutex;
use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::aurora_logs_dir;

const LOG_RETENTION_DAYS: i64 = 14;

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct LogEntry<'a> {
    timestamp_utc: String,
    level: &'a str,
    category: &'a str,
    event_code: &'a str,
    sanitized_message: &'a str,
}

pub struct PrivacySafeLogger {
    logs_dir: PathBuf,
    gate: Mutex<()>,
}

impl PrivacySafeLogger {
    pub fn new(custom_dir: Option<PathBuf>) -> Self {
        let logs_dir = custom_dir.unwrap_or_else(aurora_logs_dir);
        let _ = std::fs::create_dir_all(&logs_dir);
        prune_old_logs(&logs_dir, LOG_RETENTION_DAYS);
        Self {
            logs_dir,
            gate: Mutex::new(()),
        }
    }

    pub fn logs_dir(&self) -> &PathBuf {
        &self.logs_dir
    }

    pub fn info(&self, cat: &str, code: &str, msg: &str) {
        self.write("INFO", cat, code, msg);
    }

    pub fn warn(&self, cat: &str, code: &str, msg: &str) {
        self.write("WARN", cat, code, msg);
    }

    pub fn error(&self, cat: &str, code: &str, msg: &str) {
        self.write("ERROR", cat, code, msg);
    }

    fn write(&self, level: &str, category: &str, event_code: &str, message: &str) {
        let now = Utc::now();
        let file_name = format!("aurora-{}.jsonl", now.format("%Y%m%d"));
        let entry = LogEntry {
            timestamp_utc: now.to_rfc3339(),
            level,
            category,
            event_code,
            sanitized_message: message,
        };
        if let Ok(mut line) = serde_json::to_string(&entry) {
            line.push('\n');
            let _lock = self.gate.lock();
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.logs_dir.join(file_name))
            {
                let _ = f.write_all(line.as_bytes());
            }
        }
    }
}

fn prune_old_logs(logs_dir: &Path, retention_days: i64) {
    let today = Utc::now().date_naive();
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(stem) = name
            .strip_prefix("aurora-")
            .and_then(|s| s.strip_suffix(".jsonl"))
        else {
            continue;
        };
        if let Ok(file_date) = NaiveDate::parse_from_str(stem, "%Y%m%d") {
            if (today - file_date).num_days() > retention_days {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
// Test-only assertions may unwrap setup I/O per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn privacy_safe_logger_writes_jsonl_and_prunes_logs_older_than_14_days() {
        let dir = std::env::temp_dir().join(format!("aurora_log_suite_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let old_date = (Utc::now().date_naive() - Duration::days(20)).format("%Y%m%d");
        let recent_date = (Utc::now().date_naive() - Duration::days(3)).format("%Y%m%d");
        let old_log = dir.join(format!("aurora-{old_date}.jsonl"));
        let recent_log = dir.join(format!("aurora-{recent_date}.jsonl"));
        std::fs::write(&old_log, "{}\n").unwrap();
        std::fs::write(&recent_log, "{}\n").unwrap();

        let logger = PrivacySafeLogger::new(Some(dir.clone()));
        logger.info("test", "EVT_1", "Hello Aurora");

        assert!(!old_log.exists(), "logs older than 14 days must be pruned");
        assert!(recent_log.exists(), "recent logs must be retained");
        let today_log = dir.join(format!("aurora-{}.jsonl", Utc::now().format("%Y%m%d")));
        let contents = std::fs::read_to_string(today_log).unwrap();
        assert!(contents.contains("EVT_1"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
