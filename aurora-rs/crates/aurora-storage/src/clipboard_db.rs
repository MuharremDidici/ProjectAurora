use aurora_core::ClipboardVaultEntry;
use chrono::Utc;
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use crate::aurora_data_dir;
use crate::aurora_db::backup_and_clean_corrupt_sqlite;

const MAX_UNPINNED_ENTRIES: i64 = 200;

/// 100% schema-compatible with v2.x `%LOCALAPPDATA%\ProjectAurora\data\clipboard_vault.db`!
pub struct ClipboardVaultDb {
    db_path: PathBuf,
    images_dir: PathBuf,
    conn: Mutex<Option<Connection>>,
    pub entered_recovery: bool,
}

impl ClipboardVaultDb {
    pub fn open(custom_data_dir: Option<PathBuf>) -> Self {
        let base = custom_data_dir.unwrap_or_else(aurora_data_dir);
        let images_dir = base.join("clip_images");
        let _ = std::fs::create_dir_all(&images_dir);
        let mut db = Self {
            db_path: base.join("clipboard_vault.db"),
            images_dir,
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
            let _ = db.init_pooled_connection();
        }
        db
    }

    fn open_connection(db_path: &Path) -> rusqlite::Result<Connection> {
        let conn = Connection::open(db_path)?;
        conn.busy_timeout(std::time::Duration::from_millis(1200))?;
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
            let conn = Self::open_connection(&self.db_path).ok()?;
            let _ = Self::ensure_schema_on(&conn);
            *guard = Some(conn);
        }
        guard.as_mut().map(f)
    }

    fn ensure_schema_on(conn: &Connection) -> rusqlite::Result<()> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS ClipboardItems (
                 Id INTEGER PRIMARY KEY AUTOINCREMENT,
                 ContentHash TEXT NOT NULL UNIQUE,
                 Kind TEXT NOT NULL,
                 TextContent TEXT NOT NULL DEFAULT '',
                 PreviewText TEXT NOT NULL DEFAULT '',
                 ImagePath TEXT,
                 ThumbBase64 TEXT,
                 ImageWidth INTEGER NOT NULL DEFAULT 0,
                 ImageHeight INTEGER NOT NULL DEFAULT 0,
                 SourceApp TEXT NOT NULL DEFAULT '',
                 IsPinned INTEGER NOT NULL DEFAULT 0,
                 LastCopiedUtc TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS IX_ClipboardItems_Order
                 ON ClipboardItems (IsPinned DESC, LastCopiedUtc DESC);",
        )
    }

    pub fn record_text(&self, raw: &str, source_app: Option<&str>) -> Option<ClipboardVaultEntry> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let normalized: String = raw.chars().take(64_000).collect();
        let preview = build_preview(trimmed);
        let hash = sha256_hex(format!("T:{normalized}").as_bytes());
        let now = Utc::now().to_rfc3339();
        let app = source_app
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Pano");

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO ClipboardItems (ContentHash, Kind, TextContent, PreviewText, SourceApp, IsPinned, LastCopiedUtc)
                 VALUES (?1, 'text', ?2, ?3, ?4, 0, ?5)
                 ON CONFLICT(ContentHash) DO UPDATE SET
                     LastCopiedUtc = excluded.LastCopiedUtc,
                     SourceApp = CASE WHEN excluded.SourceApp != '' THEN excluded.SourceApp ELSE ClipboardItems.SourceApp END;",
                params![hash, normalized, preview, app, now],
            )
            .ok()?;
            Self::prune_overflow_locked(conn);
            Self::get_by_hash_locked(conn, &hash)
        })
        .flatten()
    }

    pub fn record_image(
        &self,
        png_bytes: &[u8],
        thumb_b64: Option<&str>,
        width: i32,
        height: i32,
        source_app: Option<&str>,
    ) -> Option<ClipboardVaultEntry> {
        if png_bytes.is_empty() {
            return None;
        }
        let hash = sha256_hex(png_bytes);
        let prefix = hash.get(..24).unwrap_or(&hash);
        let img_name = format!("{prefix}.png");
        let img_path = self.images_dir.join(img_name);
        if !img_path.exists() {
            std::fs::write(&img_path, png_bytes).ok()?;
        }
        let preview = format!("Görsel ({width}×{height})");
        let now = Utc::now().to_rfc3339();
        let app = source_app
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Ekran");

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO ClipboardItems (ContentHash, Kind, TextContent, PreviewText, ImagePath, ThumbBase64, ImageWidth, ImageHeight, SourceApp, IsPinned, LastCopiedUtc)
                 VALUES (?1, 'image', '', ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)
                 ON CONFLICT(ContentHash) DO UPDATE SET
                     LastCopiedUtc = excluded.LastCopiedUtc,
                     ImagePath = excluded.ImagePath,
                     ThumbBase64 = COALESCE(excluded.ThumbBase64, ClipboardItems.ThumbBase64);",
                params![hash, preview, img_path.to_string_lossy().to_string(), thumb_b64, width, height, app, now],
            )
            .ok()?;
            Self::prune_overflow_locked(conn);
            Self::get_by_hash_locked(conn, &hash)
        })
        .flatten()
    }

    pub fn list(&self, filter: &str, query: &str, limit: usize) -> Vec<ClipboardVaultEntry> {
        let q_like = format!("%{}%", escape_like(query.trim()));
        let sql = match filter {
            "pinned" => "SELECT Id, Kind, TextContent, PreviewText, ImagePath, ThumbBase64, ImageWidth, ImageHeight, SourceApp, IsPinned, LastCopiedUtc
                         FROM ClipboardItems WHERE IsPinned = 1 AND (TextContent LIKE ?1 ESCAPE '\\' OR PreviewText LIKE ?1 ESCAPE '\\' OR SourceApp LIKE ?1 ESCAPE '\\')
                         ORDER BY LastCopiedUtc DESC LIMIT ?2;",
            "image" => "SELECT Id, Kind, TextContent, PreviewText, ImagePath, ThumbBase64, ImageWidth, ImageHeight, SourceApp, IsPinned, LastCopiedUtc
                        FROM ClipboardItems WHERE Kind = 'image' AND (PreviewText LIKE ?1 ESCAPE '\\' OR SourceApp LIKE ?1 ESCAPE '\\')
                        ORDER BY IsPinned DESC, LastCopiedUtc DESC LIMIT ?2;",
            "text" => "SELECT Id, Kind, TextContent, PreviewText, ImagePath, ThumbBase64, ImageWidth, ImageHeight, SourceApp, IsPinned, LastCopiedUtc
                       FROM ClipboardItems WHERE Kind = 'text' AND (TextContent LIKE ?1 ESCAPE '\\' OR PreviewText LIKE ?1 ESCAPE '\\' OR SourceApp LIKE ?1 ESCAPE '\\')
                       ORDER BY IsPinned DESC, LastCopiedUtc DESC LIMIT ?2;",
            _ => "SELECT Id, Kind, TextContent, PreviewText, ImagePath, ThumbBase64, ImageWidth, ImageHeight, SourceApp, IsPinned, LastCopiedUtc
                  FROM ClipboardItems WHERE (TextContent LIKE ?1 ESCAPE '\\' OR PreviewText LIKE ?1 ESCAPE '\\' OR SourceApp LIKE ?1 ESCAPE '\\')
                  ORDER BY IsPinned DESC, LastCopiedUtc DESC LIMIT ?2;",
        };
        self.with_conn(|conn| {
            let Ok(mut stmt) = conn.prepare(sql) else {
                return vec![];
            };
            stmt.query_map(params![q_like, limit as i64], Self::map_row)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|r| r.ok())
                .collect()
        })
        .unwrap_or_default()
    }

    pub fn toggle_pin(&self, id: i64) -> bool {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE ClipboardItems SET IsPinned = CASE WHEN IsPinned = 1 THEN 0 ELSE 1 END WHERE Id = ?1;",
                params![id],
            )
            .is_ok()
        })
        .unwrap_or(false)
    }

    pub fn delete(&self, id: i64) -> bool {
        self.with_conn(|conn| {
            let img: Option<String> = conn
                .query_row(
                    "SELECT ImagePath FROM ClipboardItems WHERE Id = ?1;",
                    params![id],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            let ok = conn
                .execute("DELETE FROM ClipboardItems WHERE Id = ?1;", params![id])
                .is_ok();
            if let Some(p) = img {
                let _ = std::fs::remove_file(p);
            }
            ok
        })
        .unwrap_or(false)
    }

    pub fn clear_unpinned(&self) -> usize {
        self.with_conn(|conn| {
            let paths: Vec<String> = conn
                .prepare("SELECT ImagePath FROM ClipboardItems WHERE IsPinned = 0 AND ImagePath IS NOT NULL;")
                .ok()
                .and_then(|mut s| {
                    s.query_map([], |r| r.get::<_, String>(0))
                        .ok()
                        .map(|rows| rows.filter_map(|r| r.ok()).collect())
                })
                .unwrap_or_default();
            let count = conn.execute("DELETE FROM ClipboardItems WHERE IsPinned = 0;", []).unwrap_or(0);
            for p in paths {
                let _ = std::fs::remove_file(p);
            }
            count
        })
        .unwrap_or(0)
    }

    pub fn total_count(&self) -> usize {
        self.with_conn(|conn| {
            conn.query_row("SELECT COUNT(*) FROM ClipboardItems;", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0)
            .max(0) as usize
        })
        .unwrap_or(0)
    }

    fn prune_overflow_locked(conn: &Connection) {
        let stale: Vec<(i64, Option<String>)> = conn
            .prepare(
                "SELECT Id, ImagePath FROM ClipboardItems WHERE IsPinned = 0
                 ORDER BY LastCopiedUtc DESC LIMIT -1 OFFSET ?1;",
            )
            .ok()
            .and_then(|mut s| {
                s.query_map(params![MAX_UNPINNED_ENTRIES], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .ok()
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();
        for (id, img) in stale {
            let _ = conn.execute("DELETE FROM ClipboardItems WHERE Id = ?1;", params![id]);
            if let Some(p) = img {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    fn get_by_hash_locked(conn: &Connection, hash: &str) -> Option<ClipboardVaultEntry> {
        conn.query_row(
            "SELECT Id, Kind, TextContent, PreviewText, ImagePath, ThumbBase64, ImageWidth, ImageHeight, SourceApp, IsPinned, LastCopiedUtc
             FROM ClipboardItems WHERE ContentHash = ?1;",
            params![hash],
            Self::map_row,
        )
        .ok()
    }

    fn map_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ClipboardVaultEntry> {
        Ok(ClipboardVaultEntry {
            id: r.get(0)?,
            kind: r.get(1)?,
            text_content: r.get(2)?,
            preview_text: r.get(3)?,
            image_path: r.get(4)?,
            thumb_base64: r.get(5)?,
            image_width: r.get(6)?,
            image_height: r.get(7)?,
            source_app: r.get(8)?,
            is_pinned: r.get::<_, i64>(9)? != 0,
            last_copied_utc: r.get(10)?,
        })
    }
}

fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn build_preview(trimmed: &str) -> String {
    let single: String = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = single.chars().take(110).collect();
    if single.chars().count() > 110 {
        out.push('…');
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode_upper(hasher.finalize())
}

#[cfg(test)]
// Test-only assertions may unwrap setup I/O per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::aurora_db::sqlite_sidecar_path;

    #[test]
    fn clipboard_db_like_escaping_images_overflow_and_corrupt_recovery() {
        let dir = std::env::temp_dir().join(format!("aurora_clip_suite_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let corrupt_path = dir.join("clipboard_vault.db");
        std::fs::write(&corrupt_path, b"CORRUPT").unwrap();
        std::fs::write(sqlite_sidecar_path(&corrupt_path, "-wal"), b"WAL").unwrap();
        std::fs::write(sqlite_sidecar_path(&corrupt_path, "-shm"), b"SHM").unwrap();

        {
            let vault = ClipboardVaultDb::open(Some(dir.clone()));
            assert!(vault.entered_recovery);

            // 1. LIKE wildcards `%` and `_` match literally, not all rows
            let _ = vault.record_text("100% safe_mode", Some("Terminal"));
            let _ = vault.record_text("plain text entry", Some("Notepad"));
            let pct_hits = vault.list("all", "%", 20);
            assert_eq!(pct_hits.len(), 1);
            assert_eq!(pct_hits[0].text_content, "100% safe_mode");
            let under_hits = vault.list("all", "_", 20);
            assert_eq!(under_hits.len(), 1);

            // 2. Image record & delete removes backing png file
            let img = vault
                .record_image(&[1, 2, 3, 4], None, 10, 10, Some("Snip"))
                .unwrap();
            let img_path = PathBuf::from(img.image_path.clone().unwrap());
            assert!(img_path.exists());
            assert!(vault.delete(img.id));
            assert!(!img_path.exists());

            // 3. Overflow pruning caps unpinned items at 200 while keeping pinned
            let pinned = vault.record_text("keep-me-pinned", Some("PinApp")).unwrap();
            assert!(vault.toggle_pin(pinned.id));
            for i in 0..210 {
                let _ = vault.record_text(&format!("overflow-item-{i}"), Some("App"));
            }
            assert_eq!(vault.total_count(), 201);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
