use aurora_core::{
    default_workspace_profiles, normalize_tr, PinnedShortcut, SystemToastNotification,
    WorkspaceProfile,
};
use chrono::Utc;
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::{aurora_data_dir, storage_logger};

fn log_db_err(code: &str, context: &str, err: &dyn std::fmt::Display) {
    storage_logger().error("aurora_db", code, &format!("{context}: {err}"));
}

const MAX_NOTIFICATION_HISTORY_ROWS: i64 = 250;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPreferencesRecord {
    #[serde(default = "default_theme_id")]
    pub active_theme_id: String,
    #[serde(default = "default_profile_id")]
    pub active_profile_id: String,
    #[serde(default)]
    pub focus_mode_enabled: bool,
    #[serde(default)]
    pub reduced_motion: bool,
}

fn default_theme_id() -> String {
    "aurora-glass-dark".into()
}
fn default_profile_id() -> String {
    "profile-personal".into()
}

impl Default for UserPreferencesRecord {
    fn default() -> Self {
        Self {
            active_theme_id: default_theme_id(),
            active_profile_id: default_profile_id(),
            focus_mode_enabled: false,
            reduced_motion: false,
        }
    }
}

/// 100% schema-compatible with v2.x `%LOCALAPPDATA%\ProjectAurora\data\aurora.db`!
pub struct AuroraDb {
    db_path: PathBuf,
    conn: Mutex<Option<Connection>>,
    pub entered_recovery: bool,
}

impl AuroraDb {
    pub fn open(custom_path: Option<PathBuf>) -> Self {
        let db_path = custom_path.unwrap_or_else(|| aurora_data_dir().join("aurora.db"));
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut db = Self {
            db_path,
            conn: Mutex::new(None),
            entered_recovery: false,
        };
        if db.init_pooled_connection().is_err() {
            db.entered_recovery = true;
            {
                let mut guard = db.conn.lock();
                *guard = None;
            }
            backup_and_clean_corrupt_sqlite(&db.db_path);
            if let Err(err) = db.init_pooled_connection() {
                log_db_err(
                    "DB_REOPEN_FAILED",
                    "Failed to re-init aurora.db after recovery",
                    &err,
                );
            }
        }
        db
    }

    fn open_connection(db_path: &Path) -> rusqlite::Result<Connection> {
        let conn = Connection::open(db_path)?;
        conn.busy_timeout(std::time::Duration::from_millis(1500))?;
        Ok(conn)
    }

    fn init_pooled_connection(&self) -> rusqlite::Result<()> {
        let mut guard = self.conn.lock();
        let conn = Self::open_connection(&self.db_path)?;
        Self::ensure_schema_on(&conn)?;
        *guard = Some(conn);
        Ok(())
    }

    fn with_conn<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut Connection) -> R,
    {
        let mut guard = self.conn.lock();
        if guard.is_none() {
            let conn = match Self::open_connection(&self.db_path) {
                Ok(c) => c,
                Err(err) => {
                    log_db_err("DB_OPEN_FAILED", "Failed to open aurora.db", &err);
                    return None;
                }
            };
            if let Err(err) = Self::ensure_schema_on(&conn) {
                log_db_err(
                    "DB_SCHEMA_FAILED",
                    "Failed to ensure aurora.db schema",
                    &err,
                );
            }
            *guard = Some(conn);
        }
        guard.as_mut().map(f)
    }

    fn ensure_schema_on(conn: &Connection) -> rusqlite::Result<()> {
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS SchemaMigrations (
                 Version INTEGER PRIMARY KEY,
                 AppliedAtUtc TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS KeyValueState (
                 StateKey TEXT PRIMARY KEY,
                 JsonPayload TEXT NOT NULL,
                 UpdatedAtUtc TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS PinnedShortcuts (
                 Id TEXT PRIMARY KEY,
                 OrderIndex INTEGER NOT NULL,
                 JsonPayload TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS WorkspaceProfiles (
                 Id TEXT PRIMARY KEY,
                 OrderIndex INTEGER NOT NULL,
                 JsonPayload TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS NotificationHistory (
                 Id TEXT PRIMARY KEY,
                 CreatedAtUtc TEXT NOT NULL,
                 JsonPayload TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS CustomThemes (
                 Id TEXT PRIMARY KEY,
                 UpdatedAtUtc TEXT NOT NULL,
                 JsonPayload TEXT NOT NULL
             );",
        )?;
        let ver: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(Version), 0) FROM SchemaMigrations;",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if ver < 1 {
            conn.execute(
                "INSERT OR IGNORE INTO SchemaMigrations (Version, AppliedAtUtc) VALUES (1, ?1);",
                params![Utc::now().to_rfc3339()],
            )?;
        }
        Ok(())
    }

    pub fn load_user_preferences(&self) -> UserPreferencesRecord {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT JsonPayload FROM KeyValueState WHERE StateKey = 'user_preferences';",
                    [],
                    |r| r.get(0),
                )
                .ok();
            raw.and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        })
        .unwrap_or_default()
    }

    pub fn save_user_preferences(&self, prefs: &UserPreferencesRecord) {
        let Ok(json) = serde_json::to_string_pretty(prefs) else {
            return;
        };
        let _ = self.with_conn(|conn| {
            if let Err(err) = conn.execute(
                "INSERT INTO KeyValueState (StateKey, JsonPayload, UpdatedAtUtc)
                 VALUES ('user_preferences', ?1, ?2)
                 ON CONFLICT(StateKey) DO UPDATE SET JsonPayload = excluded.JsonPayload, UpdatedAtUtc = excluded.UpdatedAtUtc;",
                params![json, Utc::now().to_rfc3339()],
            ) {
                log_db_err("DB_EXEC_FAILED", "save_user_preferences execute failed", &err);
            }
        });
    }

    pub fn load_pinned_shortcuts(&self) -> Vec<PinnedShortcut> {
        self.with_conn(|conn| {
            let Ok(mut stmt) = conn.prepare("SELECT JsonPayload FROM PinnedShortcuts ORDER BY OrderIndex ASC;") else {
                return default_pinned_shortcuts();
            };
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|res| res.ok())
                .filter_map(|json| serde_json::from_str::<PinnedShortcut>(&json).ok())
                .collect::<Vec<_>>();
            if !rows.is_empty() {
                return rows;
            }
            let seeded: bool = conn
                .query_row(
                    "SELECT JsonPayload FROM KeyValueState WHERE StateKey = 'pinned_shortcuts_seeded';",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .is_ok();
            if seeded {
                Vec::new()
            } else {
                default_pinned_shortcuts()
            }
        })
        .unwrap_or_else(default_pinned_shortcuts)
    }

    pub fn save_pinned_shortcuts(&self, shortcuts: &[PinnedShortcut]) {
        let _ = self.with_conn(|conn| {
            let tx = match conn.transaction() {
                Ok(t) => t,
                Err(err) => {
                    log_db_err("DB_TX_FAILED", "save_pinned_shortcuts transaction failed", &err);
                    return;
                }
            };
            if let Err(err) = tx.execute("DELETE FROM PinnedShortcuts;", []) {
                log_db_err("DB_EXEC_FAILED", "save_pinned_shortcuts delete failed", &err);
                return;
            }
            for (idx, item) in shortcuts.iter().enumerate() {
                if let Ok(json) = serde_json::to_string(item) {
                    if let Err(err) = tx.execute(
                        "INSERT INTO PinnedShortcuts (Id, OrderIndex, JsonPayload) VALUES (?1, ?2, ?3);",
                        params![item.id, idx as i64, json],
                    ) {
                        log_db_err("DB_EXEC_FAILED", "save_pinned_shortcuts insert failed", &err);
                        return;
                    }
                }
            }
            if let Err(err) = tx.execute(
                "INSERT INTO KeyValueState (StateKey, JsonPayload, UpdatedAtUtc)
                 VALUES ('pinned_shortcuts_seeded', 'true', ?1)
                 ON CONFLICT(StateKey) DO UPDATE SET JsonPayload = excluded.JsonPayload, UpdatedAtUtc = excluded.UpdatedAtUtc;",
                params![Utc::now().to_rfc3339()],
            ) {
                log_db_err("DB_EXEC_FAILED", "save_pinned_shortcuts seeded marker failed", &err);
                return;
            }
            if let Err(err) = tx.commit() {
                log_db_err("DB_COMMIT_FAILED", "save_pinned_shortcuts commit failed", &err);
            }
        });
    }

    pub fn load_workspace_profiles(&self) -> Vec<WorkspaceProfile> {
        self.with_conn(|conn| {
            let Ok(mut stmt) =
                conn.prepare("SELECT JsonPayload FROM WorkspaceProfiles ORDER BY OrderIndex ASC;")
            else {
                return default_workspace_profiles();
            };
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|res| res.ok())
                .filter_map(|json| serde_json::from_str::<WorkspaceProfile>(&json).ok())
                .collect::<Vec<_>>();
            if rows.is_empty() {
                default_workspace_profiles()
            } else {
                rows
            }
        })
        .unwrap_or_else(default_workspace_profiles)
    }

    pub fn save_workspace_profiles(&self, profiles: &[WorkspaceProfile]) {
        let _ = self.with_conn(|conn| {
            let tx = match conn.transaction() {
                Ok(t) => t,
                Err(err) => {
                    log_db_err("DB_TX_FAILED", "save_workspace_profiles transaction failed", &err);
                    return;
                }
            };
            if let Err(err) = tx.execute("DELETE FROM WorkspaceProfiles;", []) {
                log_db_err("DB_EXEC_FAILED", "save_workspace_profiles delete failed", &err);
                return;
            }
            for (idx, profile) in profiles.iter().enumerate() {
                if let Ok(json) = serde_json::to_string(profile) {
                    if let Err(err) = tx.execute(
                        "INSERT INTO WorkspaceProfiles (Id, OrderIndex, JsonPayload) VALUES (?1, ?2, ?3);",
                        params![profile.id, idx as i64, json],
                    ) {
                        log_db_err("DB_EXEC_FAILED", "save_workspace_profiles insert failed", &err);
                        return;
                    }
                }
            }
            if let Err(err) = tx.commit() {
                log_db_err("DB_COMMIT_FAILED", "save_workspace_profiles commit failed", &err);
            }
        });
    }

    pub fn append_notifications(&self, items: &[SystemToastNotification]) {
        if items.is_empty() {
            return;
        }
        let _ = self.with_conn(|conn| {
            let tx = match conn.transaction() {
                Ok(t) => t,
                Err(err) => {
                    log_db_err("DB_TX_FAILED", "append_notifications transaction failed", &err);
                    return;
                }
            };
            for item in items {
                let id = notification_row_id(item);
                let created_at = if item.arrived_at_utc.trim().is_empty() {
                    Utc::now().to_rfc3339()
                } else {
                    item.arrived_at_utc.clone()
                };
                if let Ok(json) = serde_json::to_string(item) {
                    if let Err(err) = tx.execute(
                        "INSERT INTO NotificationHistory (Id, CreatedAtUtc, JsonPayload)
                         VALUES (?1, ?2, ?3)
                         ON CONFLICT(Id) DO UPDATE SET CreatedAtUtc = excluded.CreatedAtUtc, JsonPayload = excluded.JsonPayload;",
                        params![id, created_at, json],
                    ) {
                        log_db_err("DB_EXEC_FAILED", "append_notifications insert failed", &err);
                        return;
                    }
                }
            }
            if let Err(err) = tx.execute(
                "DELETE FROM NotificationHistory WHERE rowid NOT IN (
                     SELECT rowid FROM NotificationHistory ORDER BY CreatedAtUtc DESC, rowid DESC LIMIT ?1
                 );",
                params![MAX_NOTIFICATION_HISTORY_ROWS],
            ) {
                log_db_err("DB_EXEC_FAILED", "append_notifications prune failed", &err);
                return;
            }
            if let Err(err) = tx.commit() {
                log_db_err("DB_COMMIT_FAILED", "append_notifications commit failed", &err);
            }
        });
    }

    pub fn load_notification_history(
        &self,
        query: &str,
        app_filter: &str,
        limit: usize,
    ) -> Vec<SystemToastNotification> {
        if limit == 0 {
            return Vec::new();
        }
        let q = normalize_tr(query.trim());
        let app_f = normalize_tr(app_filter.trim());
        let filter_by_app = !app_f.is_empty() && app_f != "all";

        self.with_conn(|conn| {
            let Ok(mut stmt) = conn.prepare(
                "SELECT JsonPayload FROM NotificationHistory ORDER BY CreatedAtUtc DESC, rowid DESC;",
            ) else {
                return Vec::new();
            };
            let mut out = Vec::with_capacity(limit.min(64));
            let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) else {
                return Vec::new();
            };
            for row in rows.flatten() {
                let Ok(item) = serde_json::from_str::<SystemToastNotification>(&row) else {
                    continue;
                };
                if filter_by_app && normalize_tr(&item.app_name) != app_f {
                    continue;
                }
                if !q.is_empty()
                    && !normalize_tr(&item.app_name).contains(&q)
                    && !normalize_tr(&item.title).contains(&q)
                    && !normalize_tr(&item.body).contains(&q)
                {
                    continue;
                }
                out.push(item);
                if out.len() >= limit {
                    break;
                }
            }
            out
        })
        .unwrap_or_default()
    }

    pub fn delete_notifications_by_app(&self, app_key: &str) {
        let target = normalize_tr(app_key.trim());
        if target.is_empty() {
            return;
        }
        let _ = self.with_conn(|conn| {
            let ids: Vec<String> = conn
                .prepare("SELECT Id, JsonPayload FROM NotificationHistory;")
                .ok()
                .and_then(|mut stmt| {
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                        .ok()
                        .map(|rows| {
                            rows.filter_map(|r| r.ok())
                                .filter(|(_, json)| {
                                    serde_json::from_str::<SystemToastNotification>(json)
                                        .is_ok_and(|n| normalize_tr(&n.app_name) == target)
                                })
                                .map(|(id, _)| id)
                                .collect()
                        })
                })
                .unwrap_or_default();
            if ids.is_empty() {
                return;
            }
            let tx = match conn.transaction() {
                Ok(t) => t,
                Err(err) => {
                    log_db_err(
                        "DB_TX_FAILED",
                        "delete_notifications_by_app transaction failed",
                        &err,
                    );
                    return;
                }
            };
            for id in ids {
                if let Err(err) = tx.execute(
                    "DELETE FROM NotificationHistory WHERE Id = ?1;",
                    params![id],
                ) {
                    log_db_err(
                        "DB_EXEC_FAILED",
                        "delete_notifications_by_app delete failed",
                        &err,
                    );
                    return;
                }
            }
            if let Err(err) = tx.commit() {
                log_db_err(
                    "DB_COMMIT_FAILED",
                    "delete_notifications_by_app commit failed",
                    &err,
                );
            }
        });
    }

    pub fn clear_notification_history(&self) {
        let _ = self.with_conn(|conn| {
            if let Err(err) = conn.execute("DELETE FROM NotificationHistory;", []) {
                log_db_err(
                    "DB_EXEC_FAILED",
                    "clear_notification_history delete failed",
                    &err,
                );
            }
        });
    }
}

fn notification_row_id(item: &SystemToastNotification) -> String {
    if item.notification_id > 0 {
        format!("id:{}:{}", item.notification_id, item.app_name)
    } else if !item.primary_id.trim().is_empty() {
        format!("pid:{}:{}", item.app_name, item.primary_id)
    } else {
        format!(
            "ts:{}:{}:{}",
            item.arrived_at_utc, item.app_name, item.title
        )
    }
}

pub(crate) fn sqlite_sidecar_path(db_path: &Path, suffix: &str) -> PathBuf {
    let mut os = db_path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

pub(crate) fn backup_and_clean_corrupt_sqlite(db_path: &Path) {
    if db_path.exists() {
        let bak = sqlite_sidecar_path(
            db_path,
            &format!(".recovery.{}.bak", Utc::now().format("%Y%m%d%H%M%S")),
        );
        if let Err(err) = std::fs::rename(db_path, &bak) {
            log_db_err(
                "DB_RECOVERY_RENAME_FAILED",
                "Failed to rotate corrupt SQLite file",
                &err,
            );
        } else {
            storage_logger().warn(
                "aurora_db",
                "DB_CORRUPT_ROTATED",
                &format!("Rotated corrupt SQLite DB to {:?}", bak.file_name()),
            );
        }
    }
    let _ = std::fs::remove_file(sqlite_sidecar_path(db_path, "-wal"));
    let _ = std::fs::remove_file(sqlite_sidecar_path(db_path, "-shm"));
}

pub fn default_pinned_shortcuts() -> Vec<PinnedShortcut> {
    vec![
        PinnedShortcut {
            id: "pin-explorer".into(),
            display_name: "Dosya Gezgini".into(),
            executable_path: "explorer.exe".into(),
            arguments: String::new(),
            icon_key: None,
        },
        PinnedShortcut {
            id: "pin-terminal".into(),
            display_name: "Terminal".into(),
            executable_path: "wt.exe".into(),
            arguments: String::new(),
            icon_key: None,
        },
        PinnedShortcut {
            id: "pin-edge".into(),
            display_name: "Edge".into(),
            executable_path: "msedge.exe".into(),
            arguments: String::new(),
            icon_key: None,
        },
        PinnedShortcut {
            id: "pin-notepad".into(),
            display_name: "Not Defteri".into(),
            executable_path: "notepad.exe".into(),
            arguments: String::new(),
            icon_key: None,
        },
        PinnedShortcut {
            id: "pin-settings".into(),
            display_name: "Ayarlar".into(),
            executable_path: "ms-settings:".into(),
            arguments: String::new(),
            icon_key: None,
        },
    ]
}

#[cfg(test)]
// Test-only assertions may unwrap setup I/O per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn aurora_db_profiles_notification_history_empty_pinned_and_wal_recovery() {
        let dir = std::env::temp_dir().join(format!("aurora_db_suite_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("aurora.db");

        // 1. Corrupt DB + stale -wal/-shm triggers recovery and cleans sidecars
        std::fs::write(&db_path, b"not-sqlite").unwrap();
        std::fs::write(sqlite_sidecar_path(&db_path, "-wal"), b"stale-wal").unwrap();
        std::fs::write(sqlite_sidecar_path(&db_path, "-shm"), b"stale-shm").unwrap();
        {
            let db = AuroraDb::open(Some(db_path.clone()));
            assert!(db.entered_recovery);

            // 2. Unpinning all shortcuts persists empty list across reopen without re-seeding
            assert!(!db.load_pinned_shortcuts().is_empty());
            db.save_pinned_shortcuts(&[]);
            assert!(db.load_pinned_shortcuts().is_empty());

            // 3. Workspace profiles CRUD persistence
            let profiles = vec![WorkspaceProfile {
                id: "prof-custom".into(),
                name: "Derin Odak".into(),
                theme_id: "oled-carbon".into(),
                focus_mode_enabled: true,
                description: "Özel çalışma düzeni".into(),
                dock_mode: Some("AutoHide".into()),
                widgets_enabled: Some(false),
            }];
            db.save_workspace_profiles(&profiles);
            let loaded_profiles = db.load_workspace_profiles();
            assert_eq!(loaded_profiles.len(), 1);
            assert_eq!(loaded_profiles[0].dock_mode.as_deref(), Some("AutoHide"));
            assert_eq!(loaded_profiles[0].widgets_enabled, Some(false));

            // 4. Notification history append + cap 250 + Turkish search + app filter + delete
            let mut batch = Vec::new();
            for i in 1..=260i64 {
                batch.push(SystemToastNotification {
                    notification_id: i,
                    app_name: if i % 2 == 0 {
                        "WhatsApp".into()
                    } else {
                        "Discord".into()
                    },
                    title: format!("Çağrı #{i}"),
                    body: format!("Mesaj gövdesi {i}"),
                    arrived_at_utc: format!("2026-12-01T10:{:02}:{:02}Z", (i / 60) % 60, i % 60),
                    primary_id: String::new(),
                    handler_type: String::new(),
                    launch_arguments: String::new(),
                    activation_type: String::new(),
                });
            }
            db.append_notifications(&batch);
            let all = db.load_notification_history("", "", 300);
            assert_eq!(all.len(), 250);

            let tr_search = db.load_notification_history("cagri", "whatsapp", 50);
            assert!(!tr_search.is_empty());
            assert!(tr_search.iter().all(|n| n.app_name == "WhatsApp"));

            db.delete_notifications_by_app("whatsapp");
            assert!(db.load_notification_history("", "whatsapp", 50).is_empty());
            assert!(!db.load_notification_history("", "discord", 50).is_empty());

            db.clear_notification_history();
            assert!(db.load_notification_history("", "", 50).is_empty());
        }

        // Reopen DB and confirm empty pinned shortcuts stays empty
        let db2 = AuroraDb::open(Some(db_path));
        assert!(!db2.entered_recovery);
        assert!(db2.load_pinned_shortcuts().is_empty());
        assert_eq!(db2.load_workspace_profiles()[0].id, "prof-custom");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
