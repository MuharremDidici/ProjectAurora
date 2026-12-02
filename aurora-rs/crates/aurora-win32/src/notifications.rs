use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use aurora_core::{AppWindowEntry, SystemToastNotification};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use windows::core::{PCWSTR, HSTRING};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, IApplicationActivationManager, ShellExecuteW, AO_NONE,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::windows_catalog::{focus_window, query_process_image};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppWpnBadge {
    pub row_id: i64,
    pub primary_id: String,
    pub count: Option<u32>,
    pub is_dot: bool,
    pub arrival_ft: i64,
    pub boot_id: i64,
}

#[derive(Debug, Clone, Default)]
pub struct WpnPollUpdate {
    pub new_toasts: Vec<(SystemToastNotification, i64)>,
    pub toast_versions: HashMap<i64, (i64, i64)>,
    pub active_toast_ids: HashSet<i64>,
    pub active_toast_primary_ids: HashSet<String>,
    pub app_badges: Vec<AppWpnBadge>,
    pub current_boot_id: i64,
}

#[derive(Debug, Clone, Default)]
pub struct WpnSqliteSnapshot {
    pub recent_toasts: Vec<(SystemToastNotification, i64, i64)>,
    pub active_toast_ids: HashSet<i64>,
    pub active_toast_primary_ids: HashSet<String>,
    pub all_toast_versions: Vec<(i64, i64, i64)>,
    pub app_badges: Vec<AppWpnBadge>,
    pub current_boot_id: i64,
}

pub const MS_TEAMS_AUMID: &str = "MSTeams_8wekyb3d8bbwe!MSTeams";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamsBadgeLogSignal {
    Count(u32),
    Dot,
    Cleared,
}

#[derive(Debug, Default)]
struct TeamsLogWatcher {
    logs_dir: Option<PathBuf>,
    active_log: Option<PathBuf>,
    last_dir_sig: Option<(u64, u128)>,
    last_file_sig: Option<(u64, u128)>,
    read_offset: u64,
    live_badge: Option<(Option<u32>, bool)>,
    arrival_ft: i64,
    last_proc_check: Option<Instant>,
    assume_running_for_test: bool,
}

/// Schema-adaptive Windows 11 `wpndatabase.db` reader with shared-read WAL snapshot (never locks WpnUserService!).
/// Tracks `(len, mtime)` of `wpndatabase.db` + `-wal` plus the 48-byte `-shm` `WalIndexHdr` so idle ticks perform ZERO disk copies & ZERO SQLite opens!
pub struct WpnNotificationBridge {
    wpn_db_path: PathBuf,
    snap_dir: PathBuf,
    seen_toast_versions: HashMap<i64, (i64, i64)>,
    high_water_ft: i64,
    initialized: bool,
    last_db_sig: Option<(u64, u128, u64, u128, [u8; 48])>,
    last_wpn_snap: Option<WpnSqliteSnapshot>,
    teams_watcher: TeamsLogWatcher,
    recent: Vec<SystemToastNotification>,
}

fn read_shm_header(path: &Path) -> [u8; 48] {
    let mut buf = [0u8; 48];
    if let Ok(mut f) = std::fs::File::open(path) {
        let mut read_total = 0usize;
        while read_total < buf.len() {
            match f.read(&mut buf[read_total..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => read_total += n,
            }
        }
    }
    buf
}

fn file_sig(path: &Path) -> (u64, u128) {
    match std::fs::metadata(path) {
        Ok(m) => {
            let ns = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            (m.len(), ns)
        }
        Err(_) => (0, 0),
    }
}

impl Default for WpnNotificationBridge {
    fn default() -> Self {
        Self::new(None)
    }
}

impl WpnNotificationBridge {
    pub fn new(custom_db_path: Option<PathBuf>) -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let snap_dir = local.join(r"ProjectAurora\cache\wpn_snap");
        Self::with_snap_dir(custom_db_path, snap_dir)
    }

    pub fn with_snap_dir(custom_db_path: Option<PathBuf>, snap_dir: PathBuf) -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let teams_logs_dir = if custom_db_path.is_none() {
            Some(local.join(r"Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\Logs"))
        } else {
            None
        };
        let wpn_db_path = custom_db_path.unwrap_or_else(|| {
            local.join(r"Microsoft\Windows\Notifications\wpndatabase.db")
        });
        cleanup_stale_wpn_snapshots(&snap_dir, std::process::id(), false);
        Self {
            wpn_db_path,
            snap_dir,
            seen_toast_versions: HashMap::new(),
            high_water_ft: 0,
            initialized: false,
            last_db_sig: None,
            last_wpn_snap: None,
            teams_watcher: TeamsLogWatcher {
                logs_dir: teams_logs_dir,
                ..Default::default()
            },
            recent: Vec::new(),
        }
    }

    pub fn recent(&self) -> &[SystemToastNotification] {
        &self.recent
    }

    /// Snapshots `wpndatabase.db` (+ `-wal`/`-shm`) ONLY when file metadata or `-shm` WAL header changed
    /// and returns brand-new/updated toasts, active toast IDs/apps, and live per-app OS badge counts
    /// (supplemented by live New Teams `TaskbarModule` badge updates when Teams falls back to legacy overlay icons).
    pub fn poll_update(&mut self) -> Option<WpnPollUpdate> {
        let db_exists = self.wpn_db_path.exists();
        let teams_changed = self.teams_watcher.poll();

        if !db_exists {
            if !teams_changed {
                return None;
            }
            let mut app_badges = Vec::new();
            merge_teams_live_badge(
                &mut app_badges,
                self.teams_watcher.live_badge,
                self.teams_watcher.arrival_ft,
                0,
            );
            return Some(WpnPollUpdate {
                app_badges,
                ..Default::default()
            });
        }

        let wal_src = PathBuf::from(format!("{}-wal", self.wpn_db_path.display()));
        let shm_src = PathBuf::from(format!("{}-shm", self.wpn_db_path.display()));
        let read_sig = || {
            let (db_len, db_ns) = file_sig(&self.wpn_db_path);
            let (wal_len, wal_ns) = file_sig(&wal_src);
            let shm_hdr = read_shm_header(&shm_src);
            (db_len, db_ns, wal_len, wal_ns, shm_hdr)
        };

        let initial_sig = read_sig();
        let db_changed = !self.initialized || self.last_db_sig != Some(initial_sig);
        if !db_changed {
            if !teams_changed {
                return None;
            }
            let snap = self.last_wpn_snap.clone().unwrap_or_default();
            let mut app_badges = snap.app_badges;
            merge_teams_live_badge(
                &mut app_badges,
                self.teams_watcher.live_badge,
                self.teams_watcher.arrival_ft,
                snap.current_boot_id,
            );
            return Some(WpnPollUpdate {
                new_toasts: Vec::new(),
                toast_versions: self.seen_toast_versions.clone(),
                active_toast_ids: snap.active_toast_ids,
                active_toast_primary_ids: snap.active_toast_primary_ids,
                app_badges,
                current_boot_id: snap.current_boot_id,
            });
        }

        let _ = std::fs::create_dir_all(&self.snap_dir);
        let prefix = self.snap_dir.join(format!("wpn_rs_{}", std::process::id()));
        let snap_db = prefix.with_extension("db");
        let snap_wal = PathBuf::from(format!("{}-wal", snap_db.display()));
        let snap_shm = PathBuf::from(format!("{}-shm", snap_db.display()));

        type WpnSnapSig = (u64, u128, u64, u128, [u8; 48]);
        let mut committed: Option<(WpnSnapSig, WpnSqliteSnapshot)> = None;
        for attempt in 0..2 {
            let sig_before = if attempt == 0 { initial_sig } else { read_sig() };
            if std::fs::copy(&self.wpn_db_path, &snap_db).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            }
            if wal_src.exists() {
                if std::fs::copy(&wal_src, &snap_wal).is_err() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    continue;
                }
            } else {
                let _ = std::fs::remove_file(&snap_wal);
            }
            if shm_src.exists() {
                if std::fs::copy(&shm_src, &snap_shm).is_err() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    continue;
                }
            } else {
                let _ = std::fs::remove_file(&snap_shm);
            }

            let sig_after = read_sig();
            if sig_before != sig_after {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            }
            if let Some(snap) = read_wpn_snapshot_from_sqlite(&snap_db) {
                committed = Some((sig_after, snap));
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let (sig_ok, snap) = committed?;
        self.last_db_sig = Some(sig_ok);
        self.last_wpn_snap = Some(snap.clone());
        self.recent = snap.recent_toasts.iter().map(|(t, _, _)| t.clone()).collect();

        let live_ids: HashSet<i64> = snap.all_toast_versions.iter().map(|(id, _, _)| *id).collect();
        self.seen_toast_versions.retain(|id, _| live_ids.contains(id));

        let mut toast_versions = HashMap::new();
        for (id, arrival_ft, data_ver) in &snap.all_toast_versions {
            toast_versions.insert(*id, (*arrival_ft, *data_ver));
        }

        let mut arrived = Vec::new();
        if !self.initialized {
            self.initialized = true;
            for (id, arrival_ft, data_ver) in &snap.all_toast_versions {
                self.seen_toast_versions.insert(*id, (*arrival_ft, *data_ver));
            }
            for (t, arrival_ft, data_ver) in &snap.recent_toasts {
                self.seen_toast_versions
                    .insert(t.notification_id, (*arrival_ft, *data_ver));
                toast_versions.insert(t.notification_id, (*arrival_ft, *data_ver));
                if *arrival_ft > self.high_water_ft {
                    self.high_water_ft = *arrival_ft;
                }
            }
        } else {
            for (t, arrival_ft, data_ver) in snap.recent_toasts.into_iter().rev() {
                let ver = (arrival_ft, data_ver);
                toast_versions.insert(t.notification_id, ver);
                if self.seen_toast_versions.get(&t.notification_id) != Some(&ver) {
                    self.seen_toast_versions.insert(t.notification_id, ver);
                    if arrival_ft > self.high_water_ft {
                        self.high_water_ft = arrival_ft;
                    }
                    arrived.push((t, arrival_ft));
                }
            }
        }
        let mut app_badges = snap.app_badges;
        merge_teams_live_badge(
            &mut app_badges,
            self.teams_watcher.live_badge,
            self.teams_watcher.arrival_ft,
            snap.current_boot_id,
        );
        Some(WpnPollUpdate {
            new_toasts: arrived,
            toast_versions,
            active_toast_ids: snap.active_toast_ids,
            active_toast_primary_ids: snap.active_toast_primary_ids,
            app_badges,
            current_boot_id: snap.current_boot_id,
        })
    }

    /// Snapshots `wpndatabase.db` (+ `-wal`/`-shm`) ONLY when file metadata changed and returns brand-new toasts.
    pub fn poll_new_toasts(&mut self) -> Vec<SystemToastNotification> {
        self.poll_update()
            .map(|u| u.new_toasts.into_iter().map(|(t, _)| t).collect())
            .unwrap_or_default()
    }
}

impl Drop for WpnNotificationBridge {
    fn drop(&mut self) {
        cleanup_stale_wpn_snapshots(&self.snap_dir, std::process::id(), true);
    }
}

/// Parses the PID from snapshot filenames matching `wpn_rs_<pid>.db*` (`.db`, `.db-wal`, `.db-shm`, `.db-journal`).
pub fn parse_wpn_snap_pid(file_name: &str) -> Option<u32> {
    let rest = file_name.strip_prefix("wpn_rs_")?;
    let (pid_str, suffix) = rest.split_once(".db")?;
    if !suffix.is_empty() && !suffix.starts_with('-') {
        return None;
    }
    pid_str.parse::<u32>().ok()
}

fn is_live_aurora_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    unsafe {
        let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut exit_code = 0u32;
        let still_running = GetExitCodeProcess(hproc, &mut exit_code).is_ok() && exit_code == 259;
        let _ = CloseHandle(hproc);
        if !still_running {
            return false;
        }
    }
    let (stem, _) = query_process_image(pid);
    stem.to_ascii_lowercase().contains("aurora")
}

/// Removes stale `wpn_rs_*.db*` snapshot files belonging to dead/non-Aurora PIDs (and `current_pid` when `remove_current_pid` is true).
pub fn cleanup_stale_wpn_snapshots(snap_dir: &Path, current_pid: u32, remove_current_pid: bool) -> usize {
    let Ok(rd) = std::fs::read_dir(snap_dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(pid) = parse_wpn_snap_pid(name) else {
            continue;
        };
        let should_remove = if pid == current_pid {
            remove_current_pid
        } else {
            !is_live_aurora_pid(pid)
        };
        if should_remove && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn read_toasts_from_sqlite(db_path: &Path) -> Vec<SystemToastNotification> {
    read_wpn_snapshot_from_sqlite(db_path)
        .map(|s| s.recent_toasts.into_iter().map(|(t, _, _)| t).collect())
        .unwrap_or_default()
}

fn table_has_column(conn: &Connection, table: &str, col: &str) -> bool {
    let pragma = format!("PRAGMA table_info({table});");
    conn.prepare(&pragma)
        .ok()
        .and_then(|mut s| {
            let found = s
                .query_map([], |r| r.get::<_, String>(1))
                .ok()?
                .filter_map(|r| r.ok())
                .any(|c| c.eq_ignore_ascii_case(col));
            Some(found)
        })
        .unwrap_or(false)
}

/// Reads recent toasts, active toast IDs/apps, current boot ID, and live OS app badges from a single read-only SQLite open.
/// Returns `None` if opening or querying the snapshot fails (e.g., torn WAL copy).
pub fn read_wpn_snapshot_from_sqlite(db_path: &Path) -> Option<WpnSqliteSnapshot> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;

    // Schema-adaptive checks for Windows 10/11 variants
    let has_handler_type = table_has_column(&conn, "NotificationHandler", "HandlerType");
    let has_expiry_time = table_has_column(&conn, "Notification", "ExpiryTime");
    let has_data_version = table_has_column(&conn, "Notification", "DataVersion");
    let has_boot_id = table_has_column(&conn, "Notification", "BootId");

    let handler_expr = if has_handler_type {
        "COALESCE(h.HandlerType, '')"
    } else {
        "''"
    };
    let data_ver_expr = if has_data_version {
        "COALESCE(CAST(n.DataVersion AS INTEGER), 0)"
    } else {
        "0"
    };
    let expiry_expr = if has_expiry_time {
        "COALESCE(CAST(n.ExpiryTime AS INTEGER), 0)"
    } else {
        "0"
    };
    let boot_expr = if has_boot_id {
        "COALESCE(CAST(n.BootId AS INTEGER), 0)"
    } else {
        "0"
    };

    let sql = format!(
        "SELECT n.Id, COALESCE(h.PrimaryId, ''), {handler_expr}, n.Payload, n.ArrivalTime, {data_ver_expr}
         FROM Notification n
         LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId
         WHERE n.Type = 'toast' AND n.Payload IS NOT NULL
         ORDER BY n.ArrivalTime DESC LIMIT 32;"
    );

    let mut stmt = conn.prepare(&sql).ok()?;
    let rows = stmt
        .query_map([], |r| {
            let id: i64 = r.get(0)?;
            let primary_id: String = r.get(1)?;
            let handler_type: String = r.get(2)?;
            let payload_bytes: Vec<u8> = r.get(3)?;
            let arrival_ft: i64 = r.get(4)?;
            let data_ver: i64 = r.get(5)?;
            Ok((id, primary_id, handler_type, payload_bytes, arrival_ft, data_ver))
        })
        .ok()?;
    let mut recent_toasts: Vec<(SystemToastNotification, i64, i64)> = Vec::new();
    for row in rows {
        let Ok((id, primary_id, handler_type, bytes, ft, data_ver)) = row else {
            return None;
        };
        let xml = String::from_utf8_lossy(&bytes);
        if let Some((title, body, launch, act_type)) = parse_toast_xml(&xml) {
            let app_name = friendly_app_from_primary_id(&primary_id);
            let dt = filetime_to_utc(ft);
            recent_toasts.push((
                SystemToastNotification {
                    notification_id: id,
                    app_name,
                    title,
                    body,
                    arrived_at_utc: dt.to_rfc3339(),
                    primary_id,
                    handler_type,
                    launch_arguments: launch,
                    activation_type: act_type,
                },
                ft,
                data_ver,
            ));
        }
    }

    let now_ft = unix_to_filetime(Utc::now().timestamp());
    let mut active_toast_ids = HashSet::new();
    let mut active_toast_primary_ids = HashSet::new();
    let mut all_toast_versions = Vec::new();
    let active_sql = format!(
        "SELECT n.Id, COALESCE(h.PrimaryId, ''), n.ArrivalTime, {data_ver_expr}, {expiry_expr}
         FROM Notification n
         LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId
         WHERE n.Type = 'toast' AND n.Payload IS NOT NULL;"
    );
    let mut id_stmt = conn.prepare(&active_sql).ok()?;
    let id_rows = id_stmt
        .query_map([], |r| {
            let id: i64 = r.get(0)?;
            let pid: String = r.get(1)?;
            let ft: i64 = r.get(2)?;
            let dv: i64 = r.get(3)?;
            let exp: i64 = r.get(4)?;
            Ok((id, pid, ft, dv, exp))
        })
        .ok()?;
    for row in id_rows {
        let Ok((id, pid, ft, dv, exp)) = row else {
            return None;
        };
        all_toast_versions.push((id, ft, dv));
        if exp > 0 && exp < now_ft {
            continue;
        }
        active_toast_ids.insert(id);
        let trimmed = pid.trim();
        if !trimmed.is_empty() {
            active_toast_primary_ids.insert(trimmed.to_ascii_lowercase());
        }
    }

    let current_boot_id = if has_boot_id {
        conn.query_row(
            "SELECT COALESCE(MAX(CAST(BootId AS INTEGER)), 0) FROM Notification;",
            [],
            |r| r.get::<_, i64>(0),
        )
        .ok()?
    } else {
        0
    };

    let badge_sql = format!(
        "SELECT n.Id, COALESCE(h.PrimaryId, ''), n.Payload, {expiry_expr}, n.ArrivalTime, {boot_expr}
         FROM Notification n
         LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId
         WHERE n.Type = 'badge' AND n.Payload IS NOT NULL
         ORDER BY n.ArrivalTime DESC, n.Id DESC;"
    );

    const MAX_STALE_PREBOOT_BADGE_AGE_FT: i64 = 30 * 86_400 * 10_000_000;
    let mut app_badges = Vec::new();
    let mut seen_badge_apps = HashSet::new();
    if let Ok(mut b_stmt) = conn.prepare(&badge_sql) {
        if let Ok(rows) = b_stmt.query_map([], |r| {
            let row_id: i64 = r.get(0)?;
            let primary_id: String = r.get(1)?;
            let payload_bytes: Vec<u8> = r.get(2)?;
            let expiry_ft: i64 = r.get(3)?;
            let arrival_ft: i64 = r.get(4)?;
            let boot_id: i64 = r.get(5)?;
            Ok((row_id, primary_id, payload_bytes, expiry_ft, arrival_ft, boot_id))
        }) {
            for (row_id, primary_id, bytes, expiry_ft, arrival_ft, boot_id) in rows.flatten() {
                let pid_trim = primary_id.trim();
                if pid_trim.is_empty() || (expiry_ft > 0 && expiry_ft < now_ft) {
                    continue;
                }
                if boot_id > 0
                    && current_boot_id > 0
                    && boot_id < current_boot_id
                    && arrival_ft > 0
                    && now_ft.saturating_sub(arrival_ft) > MAX_STALE_PREBOOT_BADGE_AGE_FT
                {
                    continue;
                }
                let pid_key = pid_trim.to_ascii_lowercase();
                if !seen_badge_apps.insert(pid_key) {
                    continue;
                }
                let xml = String::from_utf8_lossy(&bytes);
                if let Some((count_opt, is_dot)) = parse_badge_xml(&xml) {
                    if count_opt.is_some() || is_dot {
                        app_badges.push(AppWpnBadge {
                            row_id,
                            primary_id: pid_trim.to_string(),
                            count: count_opt,
                            is_dot,
                            arrival_ft,
                            boot_id,
                        });
                    }
                }
            }
        }
    }

    Some(WpnSqliteSnapshot {
        recent_toasts,
        active_toast_ids,
        active_toast_primary_ids,
        all_toast_versions,
        app_badges,
        current_boot_id,
    })
}

/// Parses the newest `ShowBadge New Badge:...` event from a New Teams (`ms-teams.exe`) log slice.
/// Returns `None` if no badge directive appears in `chunk`.
pub fn parse_teams_log_badge_update(chunk: &str) -> Option<TeamsBadgeLogSignal> {
    let mut latest: Option<TeamsBadgeLogSignal> = None;
    for line in chunk.lines() {
        let Some(idx) = line.find("ShowBadge New Badge:") else {
            continue;
        };
        let rest = line[idx + "ShowBadge New Badge:".len()..].trim_start();
        let token = rest.split(',').next().unwrap_or("").trim();
        if let Some(num_body) = token
            .strip_prefix("NumericBadge{")
            .and_then(|s| s.split('}').next())
        {
            if let Ok(n) = num_body.trim().parse::<u32>() {
                latest = Some(if n > 0 {
                    TeamsBadgeLogSignal::Count(n.min(999))
                } else {
                    TeamsBadgeLogSignal::Cleared
                });
            }
        } else if token.eq_ignore_ascii_case("NoBadge") {
            latest = Some(TeamsBadgeLogSignal::Cleared);
        } else if let Some(glyph_body) = token
            .strip_prefix("GlyphBadge{")
            .and_then(|s| s.split('}').next())
        {
            let g = glyph_body
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_ascii_lowercase();
            latest = Some(match g.as_str() {
                "newmessage" | "new_message" | "alert" | "attention" | "activity" | "alarm"
                | "error" | "unread" | "message" => TeamsBadgeLogSignal::Dot,
                _ => TeamsBadgeLogSignal::Cleared,
            });
        }
    }
    latest
}

fn find_newest_teams_log(dir: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(u128, String, PathBuf)> = None;
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !(name.starts_with("MSTeams_") && name.ends_with(".log")) {
            continue;
        }
        let (_, mtime_ns) = file_sig(&path);
        let key = (mtime_ns, name.to_string());
        if best
            .as_ref()
            .is_none_or(|(bm, bn, _)| key.0 > *bm || (key.0 == *bm && key.1 > *bn))
        {
            best = Some((key.0, key.1, path));
        }
    }
    best.map(|(_, _, p)| p)
}

fn is_ms_teams_running() -> bool {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let n = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                let stem = exe
                    .trim_end_matches(".exe")
                    .trim_end_matches(".EXE")
                    .to_ascii_lowercase();
                if stem == "ms-teams" || stem == "msteams" {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

impl TeamsLogWatcher {
    fn poll(&mut self) -> bool {
        let Some(dir) = self.logs_dir.as_ref() else {
            return false;
        };
        if !dir.exists() {
            if self.live_badge.is_some() {
                self.live_badge = None;
                return true;
            }
            return false;
        }

        let dir_sig = file_sig(dir);
        if self.active_log.is_none()
            || self.last_dir_sig != Some(dir_sig)
            || !self.active_log.as_ref().is_some_and(|p| p.exists())
        {
            self.last_dir_sig = Some(dir_sig);
            let newest = find_newest_teams_log(dir);
            if newest != self.active_log {
                self.active_log = newest;
                self.read_offset = 0;
                self.last_file_sig = None;
            }
        }

        let mut next_badge = self.live_badge;
        let mut parsed_new_signal = false;

        if let Some(ref log_path) = self.active_log {
            let cur_sig = file_sig(log_path);
            if self.last_file_sig != Some(cur_sig) {
                self.last_file_sig = Some(cur_sig);
                let len = cur_sig.0;
                if len < self.read_offset {
                    self.read_offset = 0;
                }
                if len > self.read_offset {
                    if let Ok(mut f) = std::fs::File::open(log_path) {
                        const MAX_TAIL_BYTES: u64 = 4 * 1024 * 1024;
                        let start = if len - self.read_offset > MAX_TAIL_BYTES {
                            len - MAX_TAIL_BYTES
                        } else {
                            self.read_offset
                        };
                        let skipped_head = start > self.read_offset;
                        if f.seek(SeekFrom::Start(start)).is_ok() {
                            let mut buf = Vec::with_capacity((len - start) as usize);
                            if f.read_to_end(&mut buf).is_ok() {
                                self.read_offset = len;
                                let text = String::from_utf8_lossy(&buf);
                                let slice = if skipped_head {
                                    text.split_once('\n').map(|(_, r)| r).unwrap_or(&text)
                                } else {
                                    &text
                                };
                                if let Some(sig) = parse_teams_log_badge_update(slice) {
                                    parsed_new_signal = true;
                                    next_badge = match sig {
                                        TeamsBadgeLogSignal::Count(n) => Some((Some(n), false)),
                                        TeamsBadgeLogSignal::Dot => Some((None, true)),
                                        TeamsBadgeLogSignal::Cleared => None,
                                    };
                                }
                            }
                        }
                    }
                }
            }
        } else if next_badge.is_some() {
            next_badge = None;
        }

        if next_badge.is_some() && !self.assume_running_for_test {
            let need_proc_check = parsed_new_signal
                || self
                    .last_proc_check
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(3));
            if need_proc_check {
                self.last_proc_check = Some(Instant::now());
                if !is_ms_teams_running() {
                    next_badge = None;
                }
            }
        }

        if next_badge != self.live_badge {
            self.live_badge = next_badge;
            if self.live_badge.is_some() {
                self.arrival_ft = unix_to_filetime(Utc::now().timestamp());
            }
            return true;
        }
        false
    }
}

fn merge_teams_live_badge(
    app_badges: &mut Vec<AppWpnBadge>,
    teams_live: Option<(Option<u32>, bool)>,
    arrival_ft: i64,
    current_boot_id: i64,
) {
    let Some((t_count, t_dot)) = teams_live else {
        return;
    };
    if t_count.is_none() && !t_dot {
        return;
    }
    if let Some(existing) = app_badges
        .iter_mut()
        .find(|b| b.primary_id.to_ascii_lowercase().contains("msteams"))
    {
        if existing.count.is_none() && t_count.is_some() {
            existing.count = t_count;
            existing.is_dot = false;
        }
        return;
    }
    app_badges.push(AppWpnBadge {
        row_id: -1,
        primary_id: MS_TEAMS_AUMID.to_string(),
        count: t_count,
        is_dot: t_dot,
        arrival_ft,
        boot_id: current_boot_id,
    });
}

/// Parses Windows Badge Notification XML (`<badge value="2"/>`, `<badge value="newMessage"/>`, etc.).
/// Returns `Some((Some(count), false))` for positive counts, `Some((None, true))` for notification glyphs,
/// `Some((None, false))` when explicitly cleared (`"0"` / `"none"` / empty), and `None` for non-notification status glyphs.
pub fn parse_badge_xml(xml: &str) -> Option<(Option<u32>, bool)> {
    let start = xml.find("<badge")?;
    let after = &xml[start..];
    let end = after.find('>')?;
    let tag = &after[..=end];
    let raw_val = extract_xml_attr(tag, "value")?;
    let val = raw_val.trim().to_ascii_lowercase();
    if val.is_empty() || val == "0" || val == "none" {
        return Some((None, false));
    }
    let num_str = val.strip_suffix('+').unwrap_or(&val);
    if let Ok(n) = num_str.parse::<u32>() {
        return if n > 0 {
            Some((Some(n.min(999)), false))
        } else {
            Some((None, false))
        };
    }
    match val.as_str() {
        "newmessage" | "new_message" | "alert" | "attention" | "activity" | "alarm" | "error"
        | "unread" | "message" => Some((None, true)),
        _ => None,
    }
}

/// Extracts leading unread counters/dots from window titles such as `(3) Microsoft Teams`,
/// `(12) Discord`, `(99+) Slack`, `[4] Telegram`, `(2) Inbox - Gmail - Chrome`, or `• Slack`.
/// Rejects 4-digit years like `(2026) Notes`, non-numeric prefixes like `(64-bit)`, and trailing copy numbers.
pub fn extract_title_unread_badge(title: &str) -> (u32, bool) {
    let t = title.trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{feff}')
    });
    if t.is_empty() {
        return (0, false);
    }
    if let Some((open, close)) = t
        .strip_prefix('(')
        .map(|r| (r, ')'))
        .or_else(|| t.strip_prefix('[').map(|r| (r, ']')))
    {
        if let Some(end_idx) = open.find(close) {
            let after_close = &open[end_idx + 1..];
            if after_close.is_empty() || after_close.starts_with(char::is_whitespace) {
                let inner = open[..end_idx].trim();
                if matches!(inner, "•" | "●" | "*") {
                    return (0, true);
                }
                let digits = inner.strip_suffix('+').unwrap_or(inner);
                if (1..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
                    if let Ok(n) = digits.parse::<u32>() {
                        if (1..=999).contains(&n) {
                            return (n, false);
                        }
                    }
                }
            }
        }
    }
    if t.starts_with("• ")
        || t.starts_with("● ")
        || t.starts_with("🔴 ")
        || t.starts_with("· ")
        || t.starts_with("* ")
    {
        return (0, true);
    }
    (0, false)
}

/// Extracts `<text>` lines, `<toast launch="...">`, and `activationType` cleanly from Windows Toast XML.
pub fn parse_toast_xml(xml: &str) -> Option<(String, String, String, String)> {
    let mut texts = Vec::new();
    let mut rest = xml;
    while let Some(s) = rest.find("<text") {
        let after_tag = &rest[s + 5..];
        let next_ch = after_tag.chars().next();
        if !matches!(next_ch, Some('>' | ' ' | '\t' | '\r' | '\n')) {
            rest = after_tag;
            continue;
        }
        let after_open = &rest[s..];
        let Some(gt) = after_open.find('>') else { break };
        if gt > 0 && after_open.as_bytes()[gt - 1] == b'/' {
            rest = &after_open[gt + 1..];
            continue;
        }
        let body_start = &after_open[gt + 1..];
        let Some(end) = body_start.find("</text>") else { break };
        let t = unescape_xml(body_start[..end].trim());
        if !t.is_empty() {
            texts.push(t);
        }
        rest = &body_start[end + 7..];
    }
    if texts.is_empty() {
        return None;
    }
    let title = texts[0].clone();
    let body = texts.get(1..).map(|s| s.join(" — ")).unwrap_or_default();

    let toast_tag = xml
        .find("<toast")
        .and_then(|s| xml[s..].find('>').map(|e| &xml[s..s + e + 1]))
        .unwrap_or("");
    let mut launch = extract_xml_attr(toast_tag, "launch").unwrap_or_default();
    let mut act_type = extract_xml_attr(toast_tag, "activationType").unwrap_or_default();

    if launch.is_empty() {
        if let Some(a_idx) = xml.find("<action") {
            if let Some(a_end) = xml[a_idx..].find('>') {
                let tag = &xml[a_idx..a_idx + a_end + 1];
                let t = extract_xml_attr(tag, "activationType").unwrap_or_default();
                if t.is_empty() || t.eq_ignore_ascii_case("foreground") || t.eq_ignore_ascii_case("protocol") {
                    launch = extract_xml_attr(tag, "arguments").unwrap_or_default();
                    act_type = t;
                }
            }
        }
    }
    Some((title, body, launch, act_type))
}

fn extract_xml_attr(tag: &str, attr: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{attr}={quote}");
        if let Some(idx) = tag.find(&needle) {
            let start = idx + needle.len();
            if let Some(end) = tag[start..].find(quote) {
                return Some(unescape_xml(&tag[start..start + end]));
            }
        }
    }
    None
}

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = s[i..].find(';') {
                if semi_rel <= 12 {
                    let ent = &s[i + 1..i + semi_rel];
                    let decoded = match ent {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                            u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                        }
                        _ if ent.starts_with('#') => {
                            ent[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        if ch != '\0' {
                            out.push(ch);
                        }
                        i += semi_rel + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 4-Tier Native Zero-UAC Notification Activator (WhatsApp chat, Antigravity conversation, Teams, Snipping Tool!).
pub fn activate_notification(toast: &SystemToastNotification, open_windows: &[AppWindowEntry]) -> bool {
    // Tier 1: Direct protocol URI deep-link (antigravity-ide://, ms-screensketch:, whatsapp://, msteams:)
    if let Some(uri) = try_extract_launch_uri(&toast.launch_arguments, &toast.activation_type) {
        if shell_execute(&uri) {
            return true;
        }
    }

    // Tier 2: COM IApplicationActivationManager (MSIX / Store apps like WhatsApp Desktop!)
    let is_msix = toast.primary_id.contains('!') || toast.handler_type.to_ascii_lowercase().contains("immersive");
    if is_msix && !toast.primary_id.is_empty() {
        unsafe {
            let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let activated = if let Ok(mgr) = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER) {
                let aumid = HSTRING::from(&toast.primary_id);
                let args = HSTRING::from(&toast.launch_arguments);
                mgr.ActivateApplication(&aumid, &args, AO_NONE).is_ok()
            } else {
                false
            };
            if com_hr.is_ok() {
                CoUninitialize();
            }
            if activated {
                return true;
            }
        }
    }

    // Tier 3: Match open desktop window (Electron / Win32 apps like Antigravity, Discord, Slack)
    let needle = toast.app_name.to_ascii_lowercase();
    let pid_low = toast.primary_id.to_ascii_lowercase();
    if let Some(win) = open_windows.iter().find(|w| {
        let pn = w.process_name.to_ascii_lowercase();
        let tl = w.title.to_ascii_lowercase();
        (!needle.is_empty() && (pn.contains(&needle) || tl.contains(&needle)))
            || (!pid_low.is_empty() && pid_low.contains(&pn) && pn.len() >= 3)
    }) {
        focus_window(win.hwnd);
        return true;
    }

    // Tier 4: shell:AppsFolder\<PrimaryId> fallback (only for validated MSIX AUMIDs!)
    if is_msix
        && !toast.primary_id.is_empty()
        && !toast.primary_id.contains('\\')
        && !toast.primary_id.contains('/')
        && !toast.primary_id.contains("..")
    {
        return shell_execute(&format!("shell:AppsFolder\\{}", toast.primary_id));
    }
    false
}

pub fn try_extract_launch_uri(launch_args: &str, activation_type: &str) -> Option<String> {
    let trimmed = launch_args.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.chars().any(|c| c.is_control())
        || trimmed.starts_with(r"\\")
        || trimmed.starts_with("//")
    {
        return None;
    }
    let colon = trimmed.find(':')?;
    if !(2..=24).contains(&colon) {
        return None;
    }
    let scheme = &trimmed[..colon];
    if !scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    let scheme_low = scheme.to_ascii_lowercase();
    let allowed = matches!(
        scheme_low.as_str(),
        "https"
            | "http"
            | "mailto"
            | "tel"
            | "whatsapp"
            | "msteams"
            | "slack"
            | "discord"
            | "tg"
            | "antigravity-ide"
            | "vscode"
            | "cursor"
            | "spotify"
            | "zoommtg"
            | "steam"
            | "ms-settings"
            | "ms-screensketch"
            | "ms-screenclip"
            | "ms-windows-store"
    );
    if !allowed {
        return None;
    }
    if activation_type.eq_ignore_ascii_case("protocol")
        || trimmed.contains("://")
        || matches!(
            scheme_low.as_str(),
            "ms-settings" | "ms-screensketch" | "ms-screenclip" | "ms-windows-store" | "mailto" | "tel" | "whatsapp" | "msteams"
        )
    {
        return Some(trimmed.to_string());
    }
    None
}

pub fn shell_execute(target: &str) -> bool {
    let wide: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let r = ShellExecuteW(None, windows::core::w!("open"), PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
        (r.0 as isize) > 32
    }
}

fn friendly_app_from_primary_id(primary_id: &str) -> String {
    let low = primary_id.to_ascii_lowercase();
    if low.contains("whatsapp") { "WhatsApp".into() }
    else if low.contains("antigravity") || low.contains("visualstudiocode") { "Antigravity".into() }
    else if low.contains("teams") { "Microsoft Teams".into() }
    else if low.contains("screensketch") { "Ekran Alıntısı".into() }
    else if low.contains("discord") { "Discord".into() }
    else if low.contains("telegram") { "Telegram".into() }
    else if low.contains("outlook") { "Outlook".into() }
    else {
        primary_id
            .split(['!', '_', '.'])
            .find(|p| p.len() >= 3 && !p.eq_ignore_ascii_case("microsoft") && !p.eq_ignore_ascii_case("electron") && !p.eq_ignore_ascii_case("app"))
            .unwrap_or("Bildirim")
            .to_string()
    }
}

fn filetime_to_utc(ft: i64) -> DateTime<Utc> {
    const EPOCH_DIFF: i64 = 116_444_736_000_000_000;
    let secs = (ft - EPOCH_DIFF) / 10_000_000;
    DateTime::from_timestamp(secs, 0).unwrap_or_else(Utc::now)
}

fn unix_to_filetime(unix_secs: i64) -> i64 {
    const EPOCH_DIFF: i64 = 116_444_736_000_000_000;
    unix_secs.saturating_mul(10_000_000).saturating_add(EPOCH_DIFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_xml_and_protocol_extraction_work_for_whatsapp_and_antigravity() {
        let xml = r#"<toast launch="antigravity-ide://open?id=42" activationType="protocol"><visual><binding><text>Antigravity</text><text>Derleme tamamlandı</text></binding></visual></toast>"#;
        let (title, body, launch, act) = parse_toast_xml(xml).unwrap();
        assert_eq!(title, "Antigravity");
        assert_eq!(body, "Derleme tamamlandı");
        assert_eq!(try_extract_launch_uri(&launch, &act).unwrap(), "antigravity-ide://open?id=42");
        assert!(try_extract_launch_uri("chatId=905551112233@s.whatsapp.net", "foreground").is_none());
    }

    #[test]
    fn wpn_snap_cleans_stale_pid_files_on_new_and_own_files_on_drop() {
        let cur_pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("aurora_wpn_snap_test_{cur_pid}"));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());

        // Stale dead PID files + non-snapshot file + current PID file
        let dead_pid = 999_999_991u32;
        let dead_db = dir.join(format!("wpn_rs_{dead_pid}.db"));
        let dead_wal = dir.join(format!("wpn_rs_{dead_pid}.db-wal"));
        let dead_shm = dir.join(format!("wpn_rs_{dead_pid}.db-shm"));
        let cur_db = dir.join(format!("wpn_rs_{cur_pid}.db"));
        let unrelated = dir.join("keep_me.txt");

        for p in [&dead_db, &dead_wal, &dead_shm, &cur_db, &unrelated] {
            assert!(std::fs::write(p, b"snap").is_ok());
        }

        let bridge = WpnNotificationBridge::with_snap_dir(None, dir.clone());
        assert!(!dead_db.exists(), "stale .db must be cleaned on new()");
        assert!(!dead_wal.exists(), "stale .db-wal must be cleaned on new()");
        assert!(!dead_shm.exists(), "stale .db-shm must be cleaned on new()");
        assert!(cur_db.exists(), "current live PID snapshot must stay alive until Drop");
        assert!(unrelated.exists(), "unrelated files must never be deleted");

        // Re-create a stale file and current wal before Drop
        let cur_wal = dir.join(format!("wpn_rs_{cur_pid}.db-wal"));
        assert!(std::fs::write(&cur_wal, b"wal").is_ok());
        assert!(std::fs::write(&dead_db, b"dead2").is_ok());

        drop(bridge);
        assert!(!cur_db.exists(), "current PID .db must be cleaned on Drop");
        assert!(!cur_wal.exists(), "current PID .db-wal must be cleaned on Drop");
        assert!(!dead_db.exists(), "stale PID .db must be cleaned on Drop");
        assert!(unrelated.exists(), "unrelated files must still exist after Drop");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_badge_xml_handles_counts_glyphs_and_clear() {
        assert_eq!(parse_badge_xml(r#"<badge value="2"/>"#), Some((Some(2), false)));
        assert_eq!(parse_badge_xml(r#"<badge value='1250'/>"#), Some((Some(999), false)));
        assert_eq!(parse_badge_xml(r#"<badge value="0"/>"#), Some((None, false)));
        assert_eq!(parse_badge_xml(r#"<badge value="none"/>"#), Some((None, false)));
        assert_eq!(parse_badge_xml(r#"<badge value="newMessage"/>"#), Some((None, true)));
        assert_eq!(parse_badge_xml(r#"<badge value="alert"/>"#), Some((None, true)));
        assert_eq!(parse_badge_xml(r#"<badge value="available"/>"#), None);
        assert_eq!(parse_badge_xml(r#"<badge value="away"/>"#), None);
    }

    #[test]
    fn extract_title_unread_badge_parses_prefixes_and_rejects_years_and_copies() {
        assert_eq!(extract_title_unread_badge("(3) Microsoft Teams"), (3, false));
        assert_eq!(extract_title_unread_badge("(99+) Slack"), (99, false));
        assert_eq!(extract_title_unread_badge("[14] Discord"), (14, false));
        assert_eq!(extract_title_unread_badge("  (2) Inbox - Gmail - Chrome"), (2, false));
        assert_eq!(extract_title_unread_badge("• Workspace - Slack"), (0, true));
        assert_eq!(extract_title_unread_badge("● Kanal"), (0, true));
        assert_eq!(extract_title_unread_badge("🔴 Live Chat"), (0, true));

        assert_eq!(extract_title_unread_badge("(2026) Yıllık Plan"), (0, false));
        assert_eq!(extract_title_unread_badge("(64-bit) Program"), (0, false));
        assert_eq!(extract_title_unread_badge("(1/3) Adım"), (0, false));
        assert_eq!(extract_title_unread_badge("New Folder (2)"), (0, false));
        assert_eq!(extract_title_unread_badge("(5)no-space"), (0, false));
    }

    #[test]
    fn read_wpn_snapshot_reads_live_badges_skips_expired_and_cleared() {
        let cur_pid = std::process::id();
        let db_path = std::env::temp_dir().join(format!("aurora_wpn_badge_test_{cur_pid}.db"));
        let _ = std::fs::remove_file(&db_path);

        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE NotificationHandler (RecordId INTEGER PRIMARY KEY, PrimaryId TEXT, HandlerType TEXT);
             CREATE TABLE Notification (Id INTEGER PRIMARY KEY, HandlerId INTEGER, Type TEXT, Payload BLOB, ArrivalTime INTEGER, ExpiryTime INTEGER, DataVersion INTEGER, BootId INTEGER);",
        )
        .unwrap();

        conn.execute(
            "INSERT INTO NotificationHandler (RecordId, PrimaryId, HandlerType) VALUES
             (1, '5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App', 'app:immersive'),
             (2, 'MSTeams_8wekyb3d8bbwe!MSTeams', 'app:immersive'),
             (3, 'com.squirrel.Discord.Discord', 'app:desktop'),
             (4, 'Telegram.TelegramDesktop', 'app:desktop');",
            [],
        )
        .unwrap();

        let now_ft = unix_to_filetime(Utc::now().timestamp());
        let future_ft = now_ft + 3600 * 10_000_000;
        let past_ft = now_ft - 3600 * 10_000_000;

        conn.execute(
            "INSERT INTO Notification (Id, HandlerId, Type, Payload, ArrivalTime, ExpiryTime, DataVersion, BootId) VALUES
             (10, 1, 'badge', ?, ?, 0, 0, 100),
             (11, 2, 'badge', ?, ?, ?, 0, 200),
             (12, 2, 'badge', ?, ?, ?, 0, 200),
             (13, 3, 'badge', ?, ?, ?, 0, 200),
             (14, 4, 'badge', ?, ?, ?, 0, 200),
             (20, 3, 'toast', ?, ?, ?, 1, 200);",
            rusqlite::params![
                b"<badge value=\"2\"/>".to_vec(),
                now_ft - 10,
                // Older Teams badge = 5, newer Teams badge = 0 (cleared) -> must NOT emit Teams badge
                b"<badge value=\"5\"/>".to_vec(),
                now_ft - 20,
                future_ft,
                b"<badge value=\"0\"/>".to_vec(),
                now_ft - 5,
                future_ft,
                // Expired Discord badge -> must be skipped
                b"<badge value=\"9\"/>".to_vec(),
                now_ft - 30,
                past_ft,
                // Valid glyph badge for Telegram
                b"<badge value=\"newMessage\"/>".to_vec(),
                now_ft - 8,
                future_ft,
                // Active toast
                b"<toast><visual><binding><text>Discord</text><text>Ping</text></binding></visual></toast>".to_vec(),
                now_ft - 2,
                future_ft,
            ],
        )
        .unwrap();
        drop(conn);

        let snap = read_wpn_snapshot_from_sqlite(&db_path).expect("snapshot should read cleanly");
        assert_eq!(snap.recent_toasts.len(), 1);
        assert!(snap.active_toast_ids.contains(&20));
        assert!(snap
            .active_toast_primary_ids
            .contains("com.squirrel.discord.discord"));
        assert_eq!(snap.current_boot_id, 200);
        assert_eq!(
            snap.app_badges,
            vec![
                AppWpnBadge {
                    row_id: 14,
                    primary_id: "Telegram.TelegramDesktop".into(),
                    count: None,
                    is_dot: true,
                    arrival_ft: now_ft - 8,
                    boot_id: 200,
                },
                AppWpnBadge {
                    row_id: 10,
                    primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                    count: Some(2),
                    is_dot: false,
                    arrival_ft: now_ft - 10,
                    boot_id: 100,
                },
            ]
        );

        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn poll_update_detects_in_place_tagged_toast_version_bump() {
        let cur_pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("aurora_wpn_ver_bump_{cur_pid}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wpndatabase.db");
        let snap_dir = dir.join("snap");

        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE NotificationHandler (RecordId INTEGER PRIMARY KEY, PrimaryId TEXT, HandlerType TEXT);
             CREATE TABLE Notification (Id INTEGER PRIMARY KEY, HandlerId INTEGER, Type TEXT, Payload BLOB, ArrivalTime INTEGER, ExpiryTime INTEGER, DataVersion INTEGER, BootId INTEGER);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO NotificationHandler (RecordId, PrimaryId, HandlerType) VALUES (1, '5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App', 'app:immersive');",
            [],
        )
        .unwrap();
        let now_ft = unix_to_filetime(Utc::now().timestamp());
        conn.execute(
            "INSERT INTO Notification (Id, HandlerId, Type, Payload, ArrivalTime, ExpiryTime, DataVersion, BootId) VALUES
             (50, 1, 'toast', ?, ?, 0, 1, 300);",
            rusqlite::params![
                b"<toast><visual><binding><text>Ali</text><text>Selam</text></binding></visual></toast>".to_vec(),
                now_ft - 50_000_000,
            ],
        )
        .unwrap();

        let mut bridge = WpnNotificationBridge::with_snap_dir(Some(db_path.clone()), snap_dir);
        let boot_upd = bridge.poll_update().expect("boot poll must return initial snapshot");
        assert!(boot_upd.new_toasts.is_empty(), "historical toast must not fire at boot");

        // Same row Id=50 updated in-place by tagged toast (newer ArrivalTime & DataVersion=2)
        conn.execute(
            "UPDATE Notification SET Payload = ?, ArrivalTime = ?, DataVersion = 2 WHERE Id = 50;",
            rusqlite::params![
                b"<toast><visual><binding><text>Ali</text><text>Yeni mesaj</text></binding></visual></toast>".to_vec(),
                now_ft,
            ],
        )
        .unwrap();
        drop(conn);

        // Force signature change in case filesystem mtime granularity matches within same second
        bridge.last_db_sig = None;
        let upd2 = bridge.poll_update().expect("updated tagged toast must trigger poll");
        assert_eq!(upd2.new_toasts.len(), 1);
        assert_eq!(upd2.new_toasts[0].0.notification_id, 50);
        assert_eq!(upd2.new_toasts[0].0.body, "Yeni mesaj");
        assert_eq!(upd2.new_toasts[0].1, now_ft);

        drop(bridge);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unescape_xml_decodes_single_pass_and_toast_ignores_textbox() {
        assert_eq!(unescape_xml("&amp;lt;script&amp;gt;"), "&lt;script&gt;");
        assert_eq!(unescape_xml("A &amp; B &lt;3&gt; &quot;ok&quot; &apos;y&apos;"), "A & B <3> \"ok\" 'y'");

        let xml = r#"<toast launch="https://aurora.local/x" activationType="protocol"><visual><binding><text>Başlık</text><text>İçerik</text></binding></visual><actions><input id="tb" type="text"/><textbox id="tbox"/></actions></toast>"#;
        let (title, body, launch, _act) = parse_toast_xml(xml).unwrap();
        assert_eq!(title, "Başlık");
        assert_eq!(body, "İçerik");
        assert_eq!(try_extract_launch_uri(&launch, "protocol").as_deref(), Some("https://aurora.local/x"));
        assert!(try_extract_launch_uri("ms-msdt:evil", "protocol").is_none());
        assert!(try_extract_launch_uri("javascript:alert(1)", "protocol").is_none());
    }

    #[test]
    fn parse_badge_xml_and_title_unread_cover_teams_variants() {
        assert_eq!(parse_badge_xml(r#"<badge value="99+"/>"#), Some((Some(99), false)));
        assert_eq!(parse_badge_xml(r#"<badge value="activity"/>"#), Some((None, true)));
        assert_eq!(parse_badge_xml(r#"<badge value="attention"/>"#), Some((None, true)));
        assert_eq!(parse_badge_xml(r#"<badge value="unread"/>"#), Some((None, true)));

        assert_eq!(extract_title_unread_badge("(1) Sohbet | Microsoft Teams"), (1, false));
        assert_eq!(extract_title_unread_badge("\u{200e}(4) Microsoft Teams"), (4, false));
        assert_eq!(extract_title_unread_badge("* Microsoft Teams"), (0, true));
        assert_eq!(extract_title_unread_badge("· Microsoft Teams"), (0, true));
        assert_eq!(extract_title_unread_badge("(•) Microsoft Teams"), (0, true));
        assert_eq!(extract_title_unread_badge("(*) Microsoft Teams"), (0, true));
    }

    #[test]
    fn parse_teams_log_badge_update_handles_numeric_glyph_and_clear() {
        let log_1 = concat!(
            "2026-12-02T06:10:06.098Z 0x1 <DBG> TaskbarBadgeServiceLegacy:Consumer: SetBadge Setting badge: NoBadge\n",
            "2026-12-02T06:10:07.836Z 0x1 <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{1}, overlay: 1 öğe, durum Uygun\n",
            "2026-12-02T06:12:04.402Z 0x1 <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{3}, overlay: 3 öğe, durum Uygun\n",
        );
        assert_eq!(parse_teams_log_badge_update(log_1), Some(TeamsBadgeLogSignal::Count(3)));

        let log_clear_num = "2026-12-02T06:14:38Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{0}, overlay: 0 öğe, durum Meşgul\n";
        assert_eq!(parse_teams_log_badge_update(log_clear_num), Some(TeamsBadgeLogSignal::Cleared));

        let log_clear_glyph = "2026-12-02T06:14:38Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{\"available\"}, overlay: Öğe yok\n";
        assert_eq!(parse_teams_log_badge_update(log_clear_glyph), Some(TeamsBadgeLogSignal::Cleared));

        let log_dot_glyph = "2026-12-02T06:14:38Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{\"activity\"}, overlay: Yeni etkinlik\n";
        assert_eq!(parse_teams_log_badge_update(log_dot_glyph), Some(TeamsBadgeLogSignal::Dot));

        let log_unrelated = "2026-12-02T06:15:00Z <INFO> TitleSubject: Next()\n";
        assert_eq!(parse_teams_log_badge_update(log_unrelated), None);
    }

    #[test]
    fn poll_update_tracks_teams_legacy_badge_even_when_wpndb_has_zero_badge() {
        let cur_pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("aurora_wpn_teams_log_test_{cur_pid}"));
        let _ = std::fs::remove_dir_all(&dir);
        let snap_dir = dir.join("snap");
        let logs_dir = dir.join("teams_logs");
        std::fs::create_dir_all(&snap_dir).unwrap();
        std::fs::create_dir_all(&logs_dir).unwrap();
        let db_path = dir.join("wpndatabase.db");

        // Real-world New Teams wpndatabase.db state: TaskbarBadgeServiceLegacy cleared WPN badge to "0"
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE NotificationHandler (RecordId INTEGER PRIMARY KEY, PrimaryId TEXT, HandlerType TEXT);
             CREATE TABLE Notification (Id INTEGER PRIMARY KEY, HandlerId INTEGER, Type TEXT, Payload BLOB, ArrivalTime INTEGER, ExpiryTime INTEGER, DataVersion INTEGER, BootId INTEGER);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO NotificationHandler (RecordId, PrimaryId, HandlerType) VALUES (1, 'MSTeams_8wekyb3d8bbwe!MSTeams', 'app:immersive');",
            [],
        )
        .unwrap();
        let now_ft = unix_to_filetime(Utc::now().timestamp());
        conn.execute(
            "INSERT INTO Notification (Id, HandlerId, Type, Payload, ArrivalTime, ExpiryTime, DataVersion, BootId) VALUES (10, 1, 'badge', ?, ?, 0, 0, 500);",
            rusqlite::params![b"<badge value=\"0\"/>".to_vec(), now_ft - 10_000_000],
        )
        .unwrap();
        drop(conn);

        let log_file = logs_dir.join("MSTeams_2026-12-02_09-09-47.00.log");
        std::fs::write(
            &log_file,
            "2026-12-02T06:10:07Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{1}, overlay: 1 öğe, durum Uygun\n",
        )
        .unwrap();

        let mut bridge = WpnNotificationBridge::with_snap_dir(Some(db_path.clone()), snap_dir);
        bridge.teams_watcher.logs_dir = Some(logs_dir.clone());
        bridge.teams_watcher.assume_running_for_test = true;

        // 1. Initial boot poll: picks up Teams badge = 1 despite <badge value="0"/> in wpndatabase.db
        let u1 = bridge.poll_update().expect("initial poll must succeed");
        assert_eq!(u1.app_badges.len(), 1);
        assert_eq!(u1.app_badges[0].primary_id, MS_TEAMS_AUMID);
        assert_eq!(u1.app_badges[0].count, Some(1));
        assert_eq!(u1.app_badges[0].boot_id, 500);

        // 2. Idle tick: nothing changed -> None
        assert!(bridge.poll_update().is_none());

        // 3. New Teams message arrives -> log appends NumericBadge{3}, wpndatabase.db untouched!
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().append(true).open(&log_file).unwrap();
            writeln!(
                f,
                "2026-12-02T06:13:55Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{{3}}, overlay: 3 öğe, durum Uygun"
            )
            .unwrap();
        }
        bridge.teams_watcher.last_file_sig = None;
        let u2 = bridge.poll_update().expect("Teams log append must emit WpnPollUpdate");
        assert!(u2.new_toasts.is_empty());
        assert_eq!(u2.app_badges.len(), 1);
        assert_eq!(u2.app_badges[0].count, Some(3));

        // 4. User reads all messages -> log appends GlyphBadge{"available"} -> badge clears!
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().append(true).open(&log_file).unwrap();
            writeln!(
                f,
                "2026-12-02T06:15:00Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{{\"available\"}}, overlay: Öğe yok"
            )
            .unwrap();
        }
        bridge.teams_watcher.last_file_sig = None;
        let u3 = bridge.poll_update().expect("Teams clear must emit WpnPollUpdate");
        assert!(u3.app_badges.is_empty(), "cleared Teams badge must be removed");

        drop(bridge);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_wpn_snapshot_ignores_ancient_preboot_badges_while_keeping_recent_ones() {
        let cur_pid = std::process::id();
        let db_path = std::env::temp_dir().join(format!("aurora_wpn_ancient_badge_{cur_pid}.db"));
        let _ = std::fs::remove_file(&db_path);

        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE NotificationHandler (RecordId INTEGER PRIMARY KEY, PrimaryId TEXT, HandlerType TEXT);
             CREATE TABLE Notification (Id INTEGER PRIMARY KEY, HandlerId INTEGER, Type TEXT, Payload BLOB, ArrivalTime INTEGER, ExpiryTime INTEGER, DataVersion INTEGER, BootId INTEGER);",
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO NotificationHandler (RecordId, PrimaryId, HandlerType) VALUES
             (1, 'microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.mail', 'app:immersive'),
             (2, '5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App', 'app:immersive');",
        )
        .unwrap();

        let now_ft = unix_to_filetime(Utc::now().timestamp());
        let sixty_days_ft: i64 = 60 * 86_400 * 10_000_000;
        let one_day_ft: i64 = 86_400 * 10_000_000;

        conn.execute(
            "INSERT INTO Notification (Id, HandlerId, Type, Payload, ArrivalTime, ExpiryTime, DataVersion, BootId) VALUES
             (1, 1, 'badge', ?, ?, 0, 0, 100),
             (2, 2, 'badge', ?, ?, 0, 0, 150),
             (3, 2, 'toast', ?, ?, 0, 1, 200);",
            rusqlite::params![
                b"<badge value=\"1\"/>".to_vec(),
                now_ft - sixty_days_ft,
                b"<badge value=\"4\"/>".to_vec(),
                now_ft - one_day_ft,
                b"<toast><visual><binding><text>WhatsApp</text><text>Hi</text></binding></visual></toast>".to_vec(),
                now_ft - 1_000_000,
            ],
        )
        .unwrap();
        drop(conn);

        let snap = read_wpn_snapshot_from_sqlite(&db_path).expect("snapshot should read cleanly");
        assert_eq!(snap.current_boot_id, 200);
        assert_eq!(snap.app_badges.len(), 1);
        assert_eq!(snap.app_badges[0].row_id, 2);
        assert_eq!(snap.app_badges[0].count, Some(4));

        let _ = std::fs::remove_file(&db_path);
    }
}
