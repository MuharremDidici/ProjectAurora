use aurora_core::{AppWindowEntry, SystemToastNotification};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppPresenceStatus {
    Available,
    InMeeting,
    InCall,
    Presenting,
    DoNotDisturb,
    Busy,
    BeRightBack,
    Away,
    OutOfOffice,
    Offline,
}

impl AppPresenceStatus {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::InMeeting => "in_meeting",
            Self::InCall => "in_call",
            Self::Presenting => "presenting",
            Self::DoNotDisturb => "dnd",
            Self::Busy => "busy",
            Self::BeRightBack => "brb",
            Self::Away => "away",
            Self::OutOfOffice => "oof",
            Self::Offline => "offline",
        }
    }

    pub fn label_tr(self) -> &'static str {
        match self {
            Self::Available => "Çevrimiçi",
            Self::InMeeting => "Toplantıda",
            Self::InCall => "Çağrıda",
            Self::Presenting => "Sunum Yapıyor",
            Self::DoNotDisturb => "Rahatsız Etmeyin",
            Self::Busy => "Meşgul",
            Self::BeRightBack => "Hemen Dönecek",
            Self::Away => "Dışarıda",
            Self::OutOfOffice => "Ofis Dışında",
            Self::Offline => "Çevrimdışı",
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            Self::Presenting => 100,
            Self::DoNotDisturb => 90,
            Self::InCall => 85,
            Self::InMeeting => 80,
            Self::Busy => 70,
            Self::Available => 50,
            Self::BeRightBack => 40,
            Self::Away => 30,
            Self::OutOfOffice => 25,
            Self::Offline => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppWpnPresence {
    pub primary_id: String,
    pub status: AppPresenceStatus,
    pub boot_id: i64,
    pub from_live_watcher: bool,
}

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
    pub app_presences: Vec<AppWpnPresence>,
    pub current_boot_id: i64,
}

#[derive(Debug, Clone, Default)]
pub struct WpnSqliteSnapshot {
    pub recent_toasts: Vec<(SystemToastNotification, i64, i64)>,
    pub active_toast_ids: HashSet<i64>,
    pub active_toast_primary_ids: HashSet<String>,
    pub all_toast_versions: Vec<(i64, i64, i64)>,
    pub app_badges: Vec<AppWpnBadge>,
    pub app_presences: Vec<AppWpnPresence>,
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
    last_dir_scan: Option<Instant>,
    last_file_sig: Option<(u64, u128)>,
    read_offset: u64,
    live_badge: Option<(Option<u32>, bool)>,
    arrival_ft: i64,
    classic_log_path: Option<PathBuf>,
    classic_file_sig: Option<(u64, u128)>,
    classic_read_offset: u64,
    live_presence: Option<AppPresenceStatus>,
    in_meeting_hint: bool,
    bootstrapped_prev_log: bool,
    cached_new_teams_pid: Option<u32>,
    cached_classic_teams_pid: Option<u32>,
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
            Some(discover_teams_logs_dir(&local))
        } else {
            None
        };
        let classic_log_path = if custom_db_path.is_none() {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|p| p.join(r"Microsoft\Teams\logs.txt"))
        } else {
            None
        };
        let wpn_db_path = custom_db_path
            .unwrap_or_else(|| local.join(r"Microsoft\Windows\Notifications\wpndatabase.db"));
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
                classic_log_path,
                ..Default::default()
            },
            recent: Vec::new(),
        }
    }

    pub fn recent(&self) -> &[SystemToastNotification] {
        &self.recent
    }

    /// Snapshots `wpndatabase.db` (+ `-wal`/`-shm`) ONLY when file metadata or `-shm` WAL header changed
    /// and returns brand-new/updated toasts, active toast IDs/apps, live per-app OS badge counts,
    /// and live presence statuses (supplemented by New/Classic Teams log watchers).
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
            let mut app_presences = Vec::new();
            merge_teams_live_presence(&mut app_presences, self.teams_watcher.live_presence, 0);
            return Some(WpnPollUpdate {
                app_badges,
                app_presences,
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
            let mut app_presences = snap.app_presences;
            merge_teams_live_presence(
                &mut app_presences,
                self.teams_watcher.live_presence,
                snap.current_boot_id,
            );
            return Some(WpnPollUpdate {
                new_toasts: Vec::new(),
                toast_versions: self.seen_toast_versions.clone(),
                active_toast_ids: snap.active_toast_ids,
                active_toast_primary_ids: snap.active_toast_primary_ids,
                app_badges,
                app_presences,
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
            let sig_before = if attempt == 0 {
                initial_sig
            } else {
                read_sig()
            };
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
        self.recent = snap
            .recent_toasts
            .iter()
            .map(|(t, _, _)| t.clone())
            .collect();

        let live_ids: HashSet<i64> = snap
            .all_toast_versions
            .iter()
            .map(|(id, _, _)| *id)
            .collect();
        self.seen_toast_versions
            .retain(|id, _| live_ids.contains(id));

        let mut toast_versions = HashMap::new();
        for (id, arrival_ft, data_ver) in &snap.all_toast_versions {
            toast_versions.insert(*id, (*arrival_ft, *data_ver));
        }

        let mut arrived = Vec::new();
        if !self.initialized {
            self.initialized = true;
            for (id, arrival_ft, data_ver) in &snap.all_toast_versions {
                self.seen_toast_versions
                    .insert(*id, (*arrival_ft, *data_ver));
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
        let mut app_presences = snap.app_presences;
        merge_teams_live_presence(
            &mut app_presences,
            self.teams_watcher.live_presence,
            snap.current_boot_id,
        );
        Some(WpnPollUpdate {
            new_toasts: arrived,
            toast_versions,
            active_toast_ids: snap.active_toast_ids,
            active_toast_primary_ids: snap.active_toast_primary_ids,
            app_badges,
            app_presences,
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
    // SAFETY: Opens `pid` with limited query rights to inspect exit code, then closes `hproc`.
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
pub fn cleanup_stale_wpn_snapshots(
    snap_dir: &Path,
    current_pid: u32,
    remove_current_pid: bool,
) -> usize {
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
            Ok((
                id,
                primary_id,
                handler_type,
                payload_bytes,
                arrival_ft,
                data_ver,
            ))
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
    let mut app_presences = Vec::new();
    let mut seen_badge_apps = HashSet::new();
    let mut b_stmt = conn.prepare(&badge_sql).ok()?;
    let b_rows = b_stmt
        .query_map([], |r| {
            let row_id: i64 = r.get(0)?;
            let primary_id: String = r.get(1)?;
            let payload_bytes: Vec<u8> = r.get(2)?;
            let expiry_ft: i64 = r.get(3)?;
            let arrival_ft: i64 = r.get(4)?;
            let boot_id: i64 = r.get(5)?;
            Ok((
                row_id,
                primary_id,
                payload_bytes,
                expiry_ft,
                arrival_ft,
                boot_id,
            ))
        })
        .ok()?;
    for row in b_rows {
        let Ok((row_id, primary_id, bytes, expiry_ft, arrival_ft, boot_id)) = row else {
            return None;
        };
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
        } else if let Some(status) = parse_badge_presence_xml(&xml) {
            if current_boot_id == 0 || boot_id == current_boot_id {
                app_presences.push(AppWpnPresence {
                    primary_id: pid_trim.to_string(),
                    status,
                    boot_id,
                    from_live_watcher: false,
                });
            }
        }
    }

    Some(WpnSqliteSnapshot {
        recent_toasts,
        active_toast_ids,
        active_toast_primary_ids,
        all_toast_versions,
        app_badges,
        app_presences,
        current_boot_id,
    })
}

/// Discovers the New Teams (`ms-teams.exe`) logs directory under `local_appdata`,
/// supporting canonical `MSTeams_8wekyb3d8bbwe`, alternate `MSTeams_*` MSIX package folders,
/// and unpacked `Microsoft\MSTeams\Logs` layouts.
pub fn discover_teams_logs_dir(local_appdata: &Path) -> PathBuf {
    let canonical =
        local_appdata.join(r"Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\Logs");
    if canonical.is_dir() {
        return canonical;
    }
    let packages_dir = local_appdata.join("Packages");
    if let Ok(rd) = std::fs::read_dir(&packages_dir) {
        let mut alt: Vec<PathBuf> = rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_str()?.to_ascii_lowercase();
                if !name.starts_with("msteams_") {
                    return None;
                }
                let candidate = e.path().join(r"LocalCache\Microsoft\MSTeams\Logs");
                candidate.is_dir().then_some(candidate)
            })
            .collect();
        alt.sort();
        if let Some(found) = alt.into_iter().next() {
            return found;
        }
    }
    let direct = local_appdata.join(r"Microsoft\MSTeams\Logs");
    if direct.is_dir() {
        return direct;
    }
    canonical
}

fn parse_teams_badge_token(token: &str) -> Option<TeamsBadgeLogSignal> {
    let tok = token.trim();
    if let Some(num_body) = tok
        .strip_prefix("NumericBadge{")
        .or_else(|| tok.strip_prefix("CountBadge{"))
        .and_then(|s| s.split('}').next())
    {
        let digits = num_body.trim().trim_end_matches('+');
        if let Ok(n) = digits.parse::<u32>() {
            return Some(if n > 0 {
                TeamsBadgeLogSignal::Count(n.min(999))
            } else {
                TeamsBadgeLogSignal::Cleared
            });
        }
    } else if tok.eq_ignore_ascii_case("NoBadge") {
        return Some(TeamsBadgeLogSignal::Cleared);
    } else if let Some(glyph_body) = tok
        .strip_prefix("GlyphBadge{")
        .and_then(|s| s.split('}').next())
    {
        let g = glyph_body
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_ascii_lowercase();
        return Some(match g.as_str() {
            "newmessage" | "new_message" | "alert" | "attention" | "activity" | "alarm"
            | "error" | "unread" | "message" => TeamsBadgeLogSignal::Dot,
            _ => TeamsBadgeLogSignal::Cleared,
        });
    }
    None
}

fn extract_named_u32_sum(line: &str, key_lower: &str) -> Option<u32> {
    let low = line.to_ascii_lowercase();
    let mut offset = 0usize;
    let mut found = false;
    let mut sum = 0u32;
    while let Some(rel) = low[offset..].find(key_lower) {
        let abs = offset + rel;
        let before_ok = abs == 0
            || !low.as_bytes()[abs - 1].is_ascii_alphanumeric() && low.as_bytes()[abs - 1] != b'_';
        let after_idx = abs + key_lower.len();
        if before_ok && after_idx < line.len() {
            let after = line[after_idx..].trim_start();
            let after_sep = after
                .strip_prefix(':')
                .or_else(|| after.strip_prefix('='))
                .map(str::trim_start);
            if let Some(val_str) = after_sep {
                let digits: String = val_str
                    .trim_start_matches(['"', '\''])
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(n) = digits.parse::<u32>() {
                    found = true;
                    sum = sum.saturating_add(n).min(999);
                }
            }
        }
        offset = after_idx;
    }
    found.then_some(sum)
}

/// Parses the newest badge/unread directive from a New Teams (`ms-teams.exe`) or Classic Teams
/// (`Teams.exe`) log slice (`ShowBadge`, `SetBadge`, `TaskbarBadgeService`, `SetOverlayIcon`,
/// `NotificationBadge`, `UserDataCrossCloudModule` `BroadcastGlobalState` / `UserNotificationAction`,
/// and Classic `StatusIndicatorStateService: Added/Removed NewActivity`).
/// Returns `None` if no badge directive appears in `chunk`.
pub fn parse_teams_log_badge_update(chunk: &str) -> Option<TeamsBadgeLogSignal> {
    let mut latest: Option<TeamsBadgeLogSignal> = None;
    for line in chunk.lines() {
        // 1. TaskbarModule / TaskbarBadgeService / SetOverlayIcon / NotificationBadge directives
        let badge_anchor = line
            .find("ShowBadge New Badge:")
            .map(|i| i + "ShowBadge New Badge:".len())
            .or_else(|| {
                line.find("SetBadge Setting badge:")
                    .map(|i| i + "SetBadge Setting badge:".len())
            })
            .or_else(|| {
                let is_badge_ctx = line.contains("TaskbarBadgeService")
                    || line.contains("TaskbarModule")
                    || line.contains("SetOverlayIcon")
                    || line.contains("NotificationBadge");
                if !is_badge_ctx {
                    return None;
                }
                line.find("NumericBadge{")
                    .or_else(|| line.find("CountBadge{"))
                    .or_else(|| line.find("GlyphBadge{"))
                    .or_else(|| line.find("NoBadge"))
            });
        if let Some(pos) = badge_anchor {
            let rest = line[pos..].trim_start();
            let token = rest
                .split(|c: char| matches!(c, ',' | ';' | ')' | ']') || c.is_whitespace())
                .next()
                .unwrap_or("")
                .trim();
            if let Some(sig) = parse_teams_badge_token(token) {
                latest = Some(sig);
                continue;
            }
        }

        // 2. Explicit badge/unread counter fields on badge/overlay/notification log lines
        let is_explicit_badge_line = line.contains("SetOverlayIcon")
            || line.contains("NotificationBadge")
            || line.contains("TaskbarBadgeService")
            || line.contains("TaskbarModule")
            || line.contains("ShowBadge")
            || line.contains("SetBadge");
        if is_explicit_badge_line {
            let low = line.to_ascii_lowercase();
            if let Some(n) = extract_named_u32_sum(line, "badgecount")
                .or_else(|| extract_named_u32_sum(line, "unreadcount"))
                .or_else(|| extract_named_u32_sum(line, "activitycount"))
                .or_else(|| extract_named_u32_sum(line, "unread_count"))
                .or_else(|| extract_named_u32_sum(line, "badge_count"))
            {
                latest = Some(if n > 0 {
                    TeamsBadgeLogSignal::Count(n.min(999))
                } else {
                    TeamsBadgeLogSignal::Cleared
                });
                continue;
            }
            if low.contains("setoverlayicon")
                && (low.contains("null")
                    || low.contains("none")
                    || low.contains("clear")
                    || low.contains("empty"))
            {
                latest = Some(TeamsBadgeLogSignal::Cleared);
                continue;
            }
        }

        // 3. New Teams <INFO> UserDataCrossCloudModule (survives log rotation & <DBG> off!)
        if line.contains("UserDataCrossCloudModule") {
            if line.contains("UserDataGlobalState total number of users: 0") {
                latest = Some(TeamsBadgeLogSignal::Cleared);
                continue;
            }
            if line.contains("BroadcastGlobalState") {
                if let Some(total) = extract_named_u32_sum(line, "unread notification count") {
                    latest = Some(if total > 0 {
                        TeamsBadgeLogSignal::Count(total.min(999))
                    } else {
                        TeamsBadgeLogSignal::Cleared
                    });
                    continue;
                }
            } else if line.contains("UserNotificationAction") {
                if let Some(n) = extract_named_u32_sum(line, "unread notification count") {
                    if n > 0 {
                        latest = Some(TeamsBadgeLogSignal::Count(n.min(999)));
                        continue;
                    }
                }
            }
        }

        // 4. Classic Teams StatusIndicatorStateService fallback
        if line.contains("StatusIndicatorStateService: Added NewActivity") {
            latest = Some(TeamsBadgeLogSignal::Dot);
        } else if line.contains("StatusIndicatorStateService: Removed NewActivity") {
            latest = Some(TeamsBadgeLogSignal::Cleared);
        }
    }
    latest
}

fn find_recent_teams_logs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<(u128, String, PathBuf)> = Vec::new();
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
        entries.push((mtime_ns, name.to_string(), path));
    }
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    entries.into_iter().map(|(_, _, p)| p).collect()
}

fn is_pid_running_expected(pid: u32, expected_stems: &[&str]) -> bool {
    if pid == 0 {
        return false;
    }
    // SAFETY: Opens `pid` with limited query rights to inspect exit code, then closes `hproc`.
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
    let stem_low = stem.to_ascii_lowercase();
    expected_stems.iter().any(|&s| stem_low == s)
}

fn find_teams_pids() -> (Option<u32>, Option<u32>) {
    // SAFETY: Creates a Toolhelp32 process snapshot, initializes `pe.dwSize` to exact struct size,
    // enumerates processes, and closes `snap` before returning.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return (None, None);
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut new_pid = None;
        let mut classic_pid = None;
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
                if new_pid.is_none() && (stem == "ms-teams" || stem == "msteams") {
                    new_pid = Some(pe.th32ProcessID);
                } else if classic_pid.is_none() && stem == "teams" {
                    classic_pid = Some(pe.th32ProcessID);
                }
                if new_pid.is_some() && classic_pid.is_some() {
                    break;
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        (new_pid, classic_pid)
    }
}

fn read_log_tail(
    path: &Path,
    read_offset: &mut u64,
    last_file_sig: &mut Option<(u64, u128)>,
) -> Option<String> {
    // Open with shared access and query `f.metadata()` (`GetFileInformationByHandle`) rather than
    // `std::fs::metadata(path)` (`GetFileAttributesExW`): NTFS caches directory-entry size/mtime
    // for open write handles like `ms-teams.exe`, which otherwise hides live badge appends!
    let mut f = std::fs::File::open(path).ok()?;
    let meta = f.metadata().ok()?;
    let len = meta.len();
    let ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let cur_sig = (len, ns);
    if len == *read_offset && *last_file_sig == Some(cur_sig) {
        return None;
    }
    *last_file_sig = Some(cur_sig);
    if len < *read_offset {
        *read_offset = 0;
    }
    if len <= *read_offset {
        return None;
    }
    const MAX_TAIL_BYTES: u64 = 4 * 1024 * 1024;
    let start = if len - *read_offset > MAX_TAIL_BYTES {
        len - MAX_TAIL_BYTES
    } else {
        *read_offset
    };
    let skipped_head = start > *read_offset;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.read_to_end(&mut buf).ok()?;
    *read_offset = len;
    let text = String::from_utf8_lossy(&buf);
    if skipped_head {
        Some(
            text.split_once('\n')
                .map(|(_, r)| r)
                .unwrap_or(&text)
                .to_string(),
        )
    } else {
        Some(text.into_owned())
    }
}

impl TeamsLogWatcher {
    fn check_teams_alive(&mut self) -> (bool, bool) {
        if let Some(pid) = self.cached_new_teams_pid {
            if is_pid_running_expected(pid, &["ms-teams", "msteams"]) {
                return (true, false);
            }
            self.cached_new_teams_pid = None;
        }
        if let Some(pid) = self.cached_classic_teams_pid {
            if is_pid_running_expected(pid, &["teams"]) {
                return (false, true);
            }
            self.cached_classic_teams_pid = None;
        }
        let (new_pid, classic_pid) = find_teams_pids();
        self.cached_new_teams_pid = new_pid;
        self.cached_classic_teams_pid = classic_pid;
        (new_pid.is_some(), classic_pid.is_some())
    }

    fn poll(&mut self) -> bool {
        if self.logs_dir.is_none() && self.classic_log_path.is_none() {
            return false;
        }

        let mut next_badge = self.live_badge;
        let mut next_presence = self.live_presence;
        let mut next_meeting_hint = self.in_meeting_hint;
        let mut parsed_new_signal = false;
        let mut parsed_positive_badge = false;

        let mut recent_logs: Vec<PathBuf> = Vec::new();
        if let Some(dir) = self.logs_dir.as_ref().filter(|d| d.exists()) {
            let dir_sig = file_sig(dir);
            let dir_rescan_due = self
                .last_dir_scan
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(10));
            if self.active_log.is_none()
                || self.last_dir_sig != Some(dir_sig)
                || dir_rescan_due
                || !self.active_log.as_ref().is_some_and(|p| p.exists())
            {
                self.last_dir_sig = Some(dir_sig);
                self.last_dir_scan = Some(Instant::now());
                recent_logs = find_recent_teams_logs(dir);
                let newest = recent_logs.first().cloned();
                if newest != self.active_log {
                    self.active_log = newest;
                    self.read_offset = 0;
                    self.last_file_sig = None;
                }
            }
        } else {
            self.active_log = None;
            self.last_dir_sig = None;
            self.last_dir_scan = None;
            self.last_file_sig = None;
            self.read_offset = 0;
        }

        if let Some(ref log_path) = self.active_log {
            if let Some(slice) =
                read_log_tail(log_path, &mut self.read_offset, &mut self.last_file_sig)
            {
                if let Some(sig) = parse_teams_log_badge_update(&slice) {
                    parsed_new_signal = true;
                    next_badge = match sig {
                        TeamsBadgeLogSignal::Count(n) => {
                            parsed_positive_badge = true;
                            Some((Some(n), false))
                        }
                        TeamsBadgeLogSignal::Dot => {
                            parsed_positive_badge = true;
                            Some((None, true))
                        }
                        TeamsBadgeLogSignal::Cleared => None,
                    };
                }
                if apply_teams_log_presence_chunk(
                    &slice,
                    &mut next_presence,
                    &mut next_meeting_hint,
                ) {
                    parsed_new_signal = true;
                }
            }

            if !self.bootstrapped_prev_log {
                self.bootstrapped_prev_log = true;
                if next_presence.is_none() || next_badge.is_none() {
                    if recent_logs.is_empty() {
                        if let Some(dir) = self.logs_dir.as_ref().filter(|d| d.exists()) {
                            recent_logs = find_recent_teams_logs(dir);
                        }
                    }
                    if let Some(prev_log) = recent_logs.get(1) {
                        let recent_enough = std::fs::metadata(prev_log)
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.elapsed().ok())
                            .is_some_and(|e| e <= Duration::from_secs(12 * 3600));
                        if recent_enough {
                            let mut off = 0u64;
                            let mut sig = None;
                            if let Some(prev_slice) = read_log_tail(prev_log, &mut off, &mut sig) {
                                if next_badge.is_none() {
                                    if let Some(bsig) = parse_teams_log_badge_update(&prev_slice) {
                                        parsed_new_signal = true;
                                        next_badge = match bsig {
                                            TeamsBadgeLogSignal::Count(n) => {
                                                parsed_positive_badge = true;
                                                Some((Some(n), false))
                                            }
                                            TeamsBadgeLogSignal::Dot => {
                                                parsed_positive_badge = true;
                                                Some((None, true))
                                            }
                                            TeamsBadgeLogSignal::Cleared => None,
                                        };
                                    }
                                }
                                if next_presence.is_none()
                                    && apply_teams_log_presence_chunk(
                                        &prev_slice,
                                        &mut next_presence,
                                        &mut next_meeting_hint,
                                    )
                                {
                                    parsed_new_signal = true;
                                }
                            }
                        }
                    }
                }
            }
        } else if next_badge.is_some() {
            next_badge = None;
        }

        let mut checked_running: Option<(bool, bool)> = None;
        let check_classic = if self.active_log.is_none() {
            self.classic_log_path.as_ref().is_some_and(|p| p.exists())
        } else if self.cached_new_teams_pid.is_none() {
            if let Some(ref classic_path) = self.classic_log_path {
                if classic_path.exists() {
                    if self.assume_running_for_test {
                        true
                    } else {
                        let running =
                            *checked_running.get_or_insert_with(|| self.check_teams_alive());
                        !running.0 && running.1
                    }
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        if check_classic {
            if let Some(ref classic_path) = self.classic_log_path {
                if classic_path.exists() {
                    if let Some(slice) = read_log_tail(
                        classic_path,
                        &mut self.classic_read_offset,
                        &mut self.classic_file_sig,
                    ) {
                        if self.active_log.is_none() {
                            if let Some(bsig) = parse_teams_log_badge_update(&slice) {
                                parsed_new_signal = true;
                                next_badge = match bsig {
                                    TeamsBadgeLogSignal::Count(n) => {
                                        parsed_positive_badge = true;
                                        Some((Some(n), false))
                                    }
                                    TeamsBadgeLogSignal::Dot => {
                                        parsed_positive_badge = true;
                                        Some((None, true))
                                    }
                                    TeamsBadgeLogSignal::Cleared => None,
                                };
                            }
                        }
                        if apply_teams_log_presence_chunk(
                            &slice,
                            &mut next_presence,
                            &mut next_meeting_hint,
                        ) {
                            parsed_new_signal = true;
                        }
                    }
                }
            }
        }

        if (next_badge.is_some() || next_presence.is_some()) && !self.assume_running_for_test {
            let need_proc_check = parsed_new_signal
                || self
                    .last_proc_check
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(5));
            if need_proc_check {
                self.last_proc_check = Some(Instant::now());
                let (new_running, classic_running) =
                    checked_running.unwrap_or_else(|| self.check_teams_alive());
                if !new_running && !classic_running {
                    next_badge = None;
                    next_presence = None;
                    next_meeting_hint = false;
                    parsed_positive_badge = false;
                    self.cached_new_teams_pid = None;
                    self.cached_classic_teams_pid = None;
                }
            }
        }

        self.in_meeting_hint = next_meeting_hint;
        let badge_changed = next_badge != self.live_badge;
        let badge_refreshed = parsed_positive_badge && next_badge.is_some();
        let presence_changed = next_presence != self.live_presence;
        if badge_changed || badge_refreshed {
            self.live_badge = next_badge;
            if self.live_badge.is_some() {
                let now_ft = unix_to_filetime(Utc::now().timestamp());
                self.arrival_ft = now_ft.max(self.arrival_ft.saturating_add(1));
            }
        }
        if presence_changed {
            self.live_presence = next_presence;
        }
        badge_changed || badge_refreshed || presence_changed
    }
}

fn merge_teams_live_presence(
    app_presences: &mut Vec<AppWpnPresence>,
    teams_presence: Option<AppPresenceStatus>,
    current_boot_id: i64,
) {
    let Some(status) = teams_presence else {
        return;
    };
    app_presences.retain(|p| !p.primary_id.to_ascii_lowercase().contains("msteams"));
    app_presences.push(AppWpnPresence {
        primary_id: MS_TEAMS_AUMID.to_string(),
        status,
        boot_id: current_boot_id,
        from_live_watcher: true,
    });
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
        if t_count.is_some()
            && (existing.count.is_none()
                || arrival_ft >= existing.arrival_ft
                || t_count > existing.count)
        {
            existing.row_id = -1;
            existing.count = t_count;
            existing.is_dot = false;
            existing.arrival_ft = existing.arrival_ft.max(arrival_ft);
            existing.boot_id = current_boot_id;
        } else if t_dot && existing.count.is_none() {
            existing.row_id = -1;
            existing.is_dot = true;
            existing.arrival_ft = existing.arrival_ft.max(arrival_ft);
            existing.boot_id = current_boot_id;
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

fn normalize_presence_text(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | ',' | '.' | ';' | '}' | ']' | ')')
    });
    let mut out = String::with_capacity(trimmed.len());
    let mut last_space = true;
    for ch in trimmed.chars() {
        let mapped = match ch {
            'İ' | 'I' | 'ı' | 'i' => 'i',
            'Ş' | 'ş' => 's',
            'Ğ' | 'ğ' => 'g',
            'Ü' | 'ü' => 'u',
            'Ö' | 'ö' => 'o',
            'Ç' | 'ç' => 'c',
            '_' | '-' => ' ',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            c if c.is_whitespace() => ' ',
            _ => continue,
        };
        if mapped == ' ' {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(mapped);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// Parses a Teams/WPN presence token in English or Turkish into `AppPresenceStatus`.
pub fn parse_presence_token(raw: &str) -> Option<AppPresenceStatus> {
    let norm = normalize_presence_text(raw);
    match norm.as_str() {
        "available" | "availableidle" | "online" | "uygun" | "cevrimici" => {
            Some(AppPresenceStatus::Available)
        }
        "inameeting" | "in a meeting" | "inmeeting" | "meeting" | "toplantida" => {
            Some(AppPresenceStatus::InMeeting)
        }
        "inacall" | "in a call" | "on a call" | "inaconferencecall" | "onthephone"
        | "on the phone" | "incall" | "cagrida" | "aramada" | "gorusmede" => {
            Some(AppPresenceStatus::InCall)
        }
        "presenting" | "focusing" | "sunum yapiyor" | "ekran paylasiyor" => {
            Some(AppPresenceStatus::Presenting)
        }
        "donotdisturb"
        | "do not disturb"
        | "dnd"
        | "urgentinterruptionsonly"
        | "rahatsiz etmeyin"
        | "rahatsiz etme" => Some(AppPresenceStatus::DoNotDisturb),
        "busy" | "busyidle" | "mesgul" => Some(AppPresenceStatus::Busy),
        "berightback" | "be right back" | "brb" | "paused" | "hemen donecek"
        | "hemen donecegim" => Some(AppPresenceStatus::BeRightBack),
        "away" | "disarida" | "uzakta" => Some(AppPresenceStatus::Away),
        "outofoffice" | "out of office" | "oof" | "ofis disinda" => {
            Some(AppPresenceStatus::OutOfOffice)
        }
        "offline" | "unavailable" | "appearoffline" | "cevrimdisi" | "cevrimdisi gorun" => {
            Some(AppPresenceStatus::Offline)
        }
        _ => None,
    }
}

/// Extracts Windows Badge Notification presence glyphs (`<badge value="available"/>`, `"away"`, `"busy"`, `"paused"`, etc.).
pub fn parse_badge_presence_xml(xml: &str) -> Option<AppPresenceStatus> {
    let start = xml.find("<badge")?;
    let after = &xml[start..];
    let end = after.find('>')?;
    let tag = &after[..=end];
    let raw_val = extract_xml_attr(tag, "value")?;
    parse_presence_token(&raw_val)
}

fn update_meeting_hint_from_status(st: AppPresenceStatus, in_meeting_hint: &mut bool) {
    match st {
        AppPresenceStatus::InMeeting
        | AppPresenceStatus::InCall
        | AppPresenceStatus::Presenting => *in_meeting_hint = true,
        AppPresenceStatus::Available
        | AppPresenceStatus::Away
        | AppPresenceStatus::BeRightBack
        | AppPresenceStatus::Offline => *in_meeting_hint = false,
        AppPresenceStatus::DoNotDisturb
        | AppPresenceStatus::Busy
        | AppPresenceStatus::OutOfOffice => {}
    }
}

fn extract_overlay_presence(line: &str) -> Option<AppPresenceStatus> {
    let (_, after_overlay) = line.split_once("overlay:")?;
    let lower = after_overlay.to_ascii_lowercase();
    for kw in ["durum", "status"] {
        let mut offset = 0usize;
        while let Some(rel) = lower[offset..].find(kw) {
            let abs = offset + rel;
            let before_ok = abs == 0 || !after_overlay.as_bytes()[abs - 1].is_ascii_alphanumeric();
            let after_kw = &after_overlay[abs + kw.len()..];
            let sep_ok = after_kw
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || c == ':');
            if before_ok && sep_ok {
                let phrase = after_kw
                    .trim_start_matches(|c: char| c.is_whitespace() || c == ':')
                    .split([',', ';', '}'])
                    .next()
                    .unwrap_or("")
                    .trim();
                if let Some(st) = parse_presence_token(phrase) {
                    return Some(st);
                }
            }
            offset = abs + kw.len();
        }
    }
    None
}

fn extract_crosscloud_field_best(line: &str, key: &str) -> Option<AppPresenceStatus> {
    let mut best: Option<AppPresenceStatus> = None;
    let mut rest = line;
    while let Some(idx) = rest.find(key) {
        let after = rest[idx + key.len()..].trim_start();
        let token = after
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '}' | ']'))
            .next()
            .unwrap_or("");
        if let Some(st) = parse_presence_token(token) {
            if best.is_none_or(|b| st.priority() > b.priority()) {
                best = Some(st);
            }
        }
        rest = after;
    }
    best
}

/// Parses chronological New Teams (`ms-teams.exe`) & Classic Teams (`Teams.exe`) presence signals
/// from `chunk`, updating `current` and `in_meeting_hint`. Returns `true` if any presence directive appeared.
pub fn apply_teams_log_presence_chunk(
    chunk: &str,
    current: &mut Option<AppPresenceStatus>,
    in_meeting_hint: &mut bool,
) -> bool {
    let mut seen_any = false;
    for line in chunk.lines() {
        // A. TaskbarModule / TaskbarBadgeService ShowBadge / SetBadge lines
        if line.contains("ShowBadge New Badge:")
            || line.contains("SetBadge Setting badge:")
            || line.contains("Setting badge ")
        {
            if let Some(glyph_start) = line.find("GlyphBadge{") {
                if let Some(glyph_body) =
                    line[glyph_start + "GlyphBadge{".len()..].split('}').next()
                {
                    if let Some(st) = parse_presence_token(glyph_body) {
                        *current = Some(st);
                        update_meeting_hint_from_status(st, in_meeting_hint);
                        seen_any = true;
                    }
                }
            }
            if let Some(st) = extract_overlay_presence(line) {
                *current = Some(st);
                update_meeting_hint_from_status(st, in_meeting_hint);
                seen_any = true;
            }
            continue;
        }

        // B. UserDataCrossCloudModule (UserPresenceAction / CloudStateChanged / BroadcastGlobalState)
        if line.contains("UserDataCrossCloudModule") {
            if line.contains("UserDataGlobalState total number of users: 0") {
                *current = None;
                *in_meeting_hint = false;
                seen_any = true;
                continue;
            }
            let best_avail = extract_crosscloud_field_best(line, "availability:");
            let best_act = extract_crosscloud_field_best(line, "activity:");
            let resolved = match (best_act, best_avail) {
                (
                    Some(
                        act @ (AppPresenceStatus::InMeeting
                        | AppPresenceStatus::InCall
                        | AppPresenceStatus::Presenting
                        | AppPresenceStatus::OutOfOffice),
                    ),
                    _,
                ) => Some(act),
                (_, Some(avail)) => Some(avail),
                (Some(act), None) => Some(act),
                (None, None) => None,
            };
            if let Some(st) = resolved {
                let is_heartbeat =
                    line.contains("BroadcastGlobalState") || line.contains("CloudStateChanged");
                let keep_meeting = st == AppPresenceStatus::Busy
                    && is_heartbeat
                    && (*in_meeting_hint
                        || matches!(
                            *current,
                            Some(AppPresenceStatus::InMeeting | AppPresenceStatus::InCall)
                        ));
                if !keep_meeting {
                    *current = Some(st);
                    update_meeting_hint_from_status(st, in_meeting_hint);
                }
                seen_any = true;
            }
            continue;
        }

        // C. New Teams meeting store signal
        if let Some(idx) = line.find("cross_cloud::meetingstore: global state meetings size:") {
            let after = line
                [idx + "cross_cloud::meetingstore: global state meetings size:".len()..]
                .trim_start();
            let num_str = after.split_whitespace().next().unwrap_or("");
            if let Ok(n) = num_str.parse::<u32>() {
                if n > 0 {
                    *in_meeting_hint = true;
                    if matches!(
                        *current,
                        None | Some(AppPresenceStatus::Available | AppPresenceStatus::Busy)
                    ) {
                        *current = Some(AppPresenceStatus::InMeeting);
                    }
                } else {
                    *in_meeting_hint = false;
                    if *current == Some(AppPresenceStatus::InMeeting) {
                        *current = Some(AppPresenceStatus::Available);
                    }
                }
                seen_any = true;
            }
            continue;
        }

        // D. Classic Teams fallback (`StatusIndicatorStateService: Added ...`)
        if let Some(idx) = line.find("StatusIndicatorStateService: Added ") {
            let after = line[idx + "StatusIndicatorStateService: Added ".len()..].trim_start();
            let token = after
                .split(|c: char| c.is_whitespace() || matches!(c, '(' | ',' | ';'))
                .next()
                .unwrap_or("");
            if !token.eq_ignore_ascii_case("NewActivity") {
                if let Some(st) = parse_presence_token(token) {
                    *current = Some(st);
                    update_meeting_hint_from_status(st, in_meeting_hint);
                    seen_any = true;
                }
            }
        }
    }
    seen_any
}

/// Extracts leading unread counters/dots from window titles such as `(3) Microsoft Teams`,
/// `(12) Discord`, `(99+) Slack`, `[4] Telegram`, `(2) Inbox - Gmail - Chrome`, or `• Slack`.
/// Rejects 4-digit years like `(2026) Notes`, non-numeric prefixes like `(64-bit)`, and trailing copy numbers.
pub fn extract_title_unread_badge(title: &str) -> (u32, bool) {
    let t = title.trim_start_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{feff}'
            )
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
    // New Teams / Teams Web pipe-delimited titles such as `"Sohbet | Kanal (3) | Microsoft Teams"`
    // or `"Sohbet | (3) | Microsoft Teams"` (strictly scoped to `| Microsoft Teams` suffixes so
    // non-Teams titles like `"New Folder (2)"` are never matched).
    let low = t.to_ascii_lowercase();
    let is_teams_pipe_title = low.ends_with("| microsoft teams")
        || low.ends_with("| microsoft teams (work or school)")
        || low.ends_with("| microsoft teams (free)")
        || low.ends_with("| microsoft teams (classic)");
    if is_teams_pipe_title {
        let mut segs: Vec<&str> = t.split('|').map(str::trim).collect();
        let _ = segs.pop();
        for seg in segs.into_iter().rev() {
            if let Some(inner) = seg
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .or_else(|| {
                    seg.rsplit_once(" (")
                        .and_then(|(_, tail)| tail.strip_suffix(')'))
                })
            {
                let digits = inner.trim().strip_suffix('+').unwrap_or(inner.trim());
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
        let Some(gt) = after_open.find('>') else {
            break;
        };
        if gt > 0 && after_open.as_bytes()[gt - 1] == b'/' {
            rest = &after_open[gt + 1..];
            continue;
        }
        let body_start = &after_open[gt + 1..];
        let Some(end) = body_start.find("</text>") else {
            break;
        };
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
                if t.is_empty()
                    || t.eq_ignore_ascii_case("foreground")
                    || t.eq_ignore_ascii_case("protocol")
                {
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
                            u32::from_str_radix(&ent[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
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
pub fn activate_notification(
    toast: &SystemToastNotification,
    open_windows: &[AppWindowEntry],
) -> bool {
    // Tier 1: Direct protocol URI deep-link (antigravity-ide://, ms-screensketch:, whatsapp://, msteams:)
    if let Some(uri) = try_extract_launch_uri(&toast.launch_arguments, &toast.activation_type) {
        if shell_execute(&uri) {
            return true;
        }
    }

    // Tier 2: COM IApplicationActivationManager (MSIX / Store apps like WhatsApp Desktop!)
    let is_msix = toast.primary_id.contains('!')
        || toast
            .handler_type
            .to_ascii_lowercase()
            .contains("immersive");
    if is_msix && !toast.primary_id.is_empty() {
        // SAFETY: Initializes COM STA on this thread, activates the MSIX AUMID via
        // `IApplicationActivationManager`, and balances `CoUninitialize` if `CoInitializeEx` succeeded.
        unsafe {
            let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let activated = if let Ok(mgr) = CoCreateInstance::<_, IApplicationActivationManager>(
                &ApplicationActivationManager,
                None,
                CLSCTX_LOCAL_SERVER,
            ) {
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
    if !scheme
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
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
            "ms-settings"
                | "ms-screensketch"
                | "ms-screenclip"
                | "ms-windows-store"
                | "mailto"
                | "tel"
                | "whatsapp"
                | "msteams"
        )
    {
        return Some(trimmed.to_string());
    }
    None
}

pub fn shell_execute(target: &str) -> bool {
    let wide: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 path/URI passed to `ShellExecuteW` with `"open"`.
    unsafe {
        let r = ShellExecuteW(
            None,
            windows::core::w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        (r.0 as isize) > 32
    }
}

fn friendly_app_from_primary_id(primary_id: &str) -> String {
    let low = primary_id.to_ascii_lowercase();
    if low.contains("whatsapp") {
        "WhatsApp".into()
    } else if low.contains("antigravity") || low.contains("visualstudiocode") {
        "Antigravity".into()
    } else if low.contains("teams") {
        "Microsoft Teams".into()
    } else if low.contains("screensketch") {
        "Ekran Alıntısı".into()
    } else if low.contains("discord") {
        "Discord".into()
    } else if low.contains("telegram") {
        "Telegram".into()
    } else if low.contains("outlook") {
        "Outlook".into()
    } else {
        primary_id
            .split(['!', '_', '.'])
            .find(|p| {
                p.len() >= 3
                    && !p.eq_ignore_ascii_case("microsoft")
                    && !p.eq_ignore_ascii_case("electron")
                    && !p.eq_ignore_ascii_case("app")
            })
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
    unix_secs
        .saturating_mul(10_000_000)
        .saturating_add(EPOCH_DIFF)
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn toast_xml_and_protocol_extraction_work_for_whatsapp_and_antigravity() {
        let xml = r#"<toast launch="antigravity-ide://open?id=42" activationType="protocol"><visual><binding><text>Antigravity</text><text>Derleme tamamlandı</text></binding></visual></toast>"#;
        let (title, body, launch, act) = parse_toast_xml(xml).unwrap();
        assert_eq!(title, "Antigravity");
        assert_eq!(body, "Derleme tamamlandı");
        assert_eq!(
            try_extract_launch_uri(&launch, &act).unwrap(),
            "antigravity-ide://open?id=42"
        );
        assert!(
            try_extract_launch_uri("chatId=905551112233@s.whatsapp.net", "foreground").is_none()
        );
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
        assert!(
            cur_db.exists(),
            "current live PID snapshot must stay alive until Drop"
        );
        assert!(unrelated.exists(), "unrelated files must never be deleted");

        // Re-create a stale file and current wal before Drop
        let cur_wal = dir.join(format!("wpn_rs_{cur_pid}.db-wal"));
        assert!(std::fs::write(&cur_wal, b"wal").is_ok());
        assert!(std::fs::write(&dead_db, b"dead2").is_ok());

        drop(bridge);
        assert!(!cur_db.exists(), "current PID .db must be cleaned on Drop");
        assert!(
            !cur_wal.exists(),
            "current PID .db-wal must be cleaned on Drop"
        );
        assert!(!dead_db.exists(), "stale PID .db must be cleaned on Drop");
        assert!(
            unrelated.exists(),
            "unrelated files must still exist after Drop"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_badge_xml_handles_counts_glyphs_and_clear() {
        assert_eq!(
            parse_badge_xml(r#"<badge value="2"/>"#),
            Some((Some(2), false))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value='1250'/>"#),
            Some((Some(999), false))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="0"/>"#),
            Some((None, false))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="none"/>"#),
            Some((None, false))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="newMessage"/>"#),
            Some((None, true))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="alert"/>"#),
            Some((None, true))
        );
        assert_eq!(parse_badge_xml(r#"<badge value="available"/>"#), None);
        assert_eq!(parse_badge_xml(r#"<badge value="away"/>"#), None);
    }

    #[test]
    fn extract_title_unread_badge_parses_prefixes_and_rejects_years_and_copies() {
        assert_eq!(
            extract_title_unread_badge("(3) Microsoft Teams"),
            (3, false)
        );
        assert_eq!(extract_title_unread_badge("(99+) Slack"), (99, false));
        assert_eq!(extract_title_unread_badge("[14] Discord"), (14, false));
        assert_eq!(
            extract_title_unread_badge("  (2) Inbox - Gmail - Chrome"),
            (2, false)
        );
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
        let boot_upd = bridge
            .poll_update()
            .expect("boot poll must return initial snapshot");
        assert!(
            boot_upd.new_toasts.is_empty(),
            "historical toast must not fire at boot"
        );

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
        let upd2 = bridge
            .poll_update()
            .expect("updated tagged toast must trigger poll");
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
        assert_eq!(
            unescape_xml("A &amp; B &lt;3&gt; &quot;ok&quot; &apos;y&apos;"),
            "A & B <3> \"ok\" 'y'"
        );

        let xml = r#"<toast launch="https://aurora.local/x" activationType="protocol"><visual><binding><text>Başlık</text><text>İçerik</text></binding></visual><actions><input id="tb" type="text"/><textbox id="tbox"/></actions></toast>"#;
        let (title, body, launch, _act) = parse_toast_xml(xml).unwrap();
        assert_eq!(title, "Başlık");
        assert_eq!(body, "İçerik");
        assert_eq!(
            try_extract_launch_uri(&launch, "protocol").as_deref(),
            Some("https://aurora.local/x")
        );
        assert!(try_extract_launch_uri("ms-msdt:evil", "protocol").is_none());
        assert!(try_extract_launch_uri("javascript:alert(1)", "protocol").is_none());
    }

    #[test]
    fn parse_badge_xml_and_title_unread_cover_teams_variants() {
        assert_eq!(
            parse_badge_xml(r#"<badge value="99+"/>"#),
            Some((Some(99), false))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="activity"/>"#),
            Some((None, true))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="attention"/>"#),
            Some((None, true))
        );
        assert_eq!(
            parse_badge_xml(r#"<badge value="unread"/>"#),
            Some((None, true))
        );

        assert_eq!(
            extract_title_unread_badge("(1) Sohbet | Microsoft Teams"),
            (1, false)
        );
        assert_eq!(
            extract_title_unread_badge("\u{200e}(4) Microsoft Teams"),
            (4, false)
        );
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
        assert_eq!(
            parse_teams_log_badge_update(log_1),
            Some(TeamsBadgeLogSignal::Count(3))
        );

        let log_clear_num = "2026-12-02T06:14:38Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{0}, overlay: 0 öğe, durum Meşgul\n";
        assert_eq!(
            parse_teams_log_badge_update(log_clear_num),
            Some(TeamsBadgeLogSignal::Cleared)
        );

        let log_clear_glyph = "2026-12-02T06:14:38Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{\"available\"}, overlay: Öğe yok\n";
        assert_eq!(
            parse_teams_log_badge_update(log_clear_glyph),
            Some(TeamsBadgeLogSignal::Cleared)
        );

        let log_dot_glyph = "2026-12-02T06:14:38Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{\"activity\"}, overlay: Yeni etkinlik\n";
        assert_eq!(
            parse_teams_log_badge_update(log_dot_glyph),
            Some(TeamsBadgeLogSignal::Dot)
        );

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
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&log_file)
                .unwrap();
            writeln!(
                f,
                "2026-12-02T06:13:55Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{{3}}, overlay: 3 öğe, durum Uygun"
            )
            .unwrap();
        }
        bridge.teams_watcher.last_file_sig = None;
        let u2 = bridge
            .poll_update()
            .expect("Teams log append must emit WpnPollUpdate");
        assert!(u2.new_toasts.is_empty());
        assert_eq!(u2.app_badges.len(), 1);
        assert_eq!(u2.app_badges[0].count, Some(3));

        // 4. User reads all messages -> log appends GlyphBadge{"available"} -> badge clears!
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&log_file)
                .unwrap();
            writeln!(
                f,
                "2026-12-02T06:15:00Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{{\"available\"}}, overlay: Öğe yok"
            )
            .unwrap();
        }
        bridge.teams_watcher.last_file_sig = None;
        let u3 = bridge
            .poll_update()
            .expect("Teams clear must emit WpnPollUpdate");
        assert!(
            u3.app_badges.is_empty(),
            "cleared Teams badge must be removed"
        );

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

    #[test]
    fn parse_presence_token_covers_turkish_english_and_rejects_noise() {
        assert_eq!(
            parse_presence_token("Available"),
            Some(AppPresenceStatus::Available)
        );
        assert_eq!(
            parse_presence_token("Uygun"),
            Some(AppPresenceStatus::Available)
        );
        assert_eq!(
            parse_presence_token("Çevrimiçi"),
            Some(AppPresenceStatus::Available)
        );
        assert_eq!(
            parse_presence_token("InAMeeting"),
            Some(AppPresenceStatus::InMeeting)
        );
        assert_eq!(
            parse_presence_token("In a meeting"),
            Some(AppPresenceStatus::InMeeting)
        );
        assert_eq!(
            parse_presence_token("Toplantıda"),
            Some(AppPresenceStatus::InMeeting)
        );
        assert_eq!(
            parse_presence_token("InACall"),
            Some(AppPresenceStatus::InCall)
        );
        assert_eq!(
            parse_presence_token("onThePhone"),
            Some(AppPresenceStatus::InCall)
        );
        assert_eq!(
            parse_presence_token("Çağrıda"),
            Some(AppPresenceStatus::InCall)
        );
        assert_eq!(
            parse_presence_token("Presenting"),
            Some(AppPresenceStatus::Presenting)
        );
        assert_eq!(
            parse_presence_token("Sunum yapıyor"),
            Some(AppPresenceStatus::Presenting)
        );
        assert_eq!(
            parse_presence_token("DoNotDisturb"),
            Some(AppPresenceStatus::DoNotDisturb)
        );
        assert_eq!(
            parse_presence_token("Rahatsız Etmeyin"),
            Some(AppPresenceStatus::DoNotDisturb)
        );
        assert_eq!(parse_presence_token("Busy"), Some(AppPresenceStatus::Busy));
        assert_eq!(
            parse_presence_token("Meşgul"),
            Some(AppPresenceStatus::Busy)
        );
        assert_eq!(
            parse_presence_token("BeRightBack"),
            Some(AppPresenceStatus::BeRightBack)
        );
        assert_eq!(
            parse_presence_token("Hemen Dönecek"),
            Some(AppPresenceStatus::BeRightBack)
        );
        assert_eq!(parse_presence_token("Away"), Some(AppPresenceStatus::Away));
        assert_eq!(
            parse_presence_token("Dışarıda"),
            Some(AppPresenceStatus::Away)
        );
        assert_eq!(
            parse_presence_token("OutOfOffice"),
            Some(AppPresenceStatus::OutOfOffice)
        );
        assert_eq!(
            parse_presence_token("Ofis Dışında"),
            Some(AppPresenceStatus::OutOfOffice)
        );
        assert_eq!(
            parse_presence_token("Offline"),
            Some(AppPresenceStatus::Offline)
        );
        assert_eq!(
            parse_presence_token("Çevrimdışı"),
            Some(AppPresenceStatus::Offline)
        );

        assert_eq!(parse_presence_token("PresenceUnknown"), None);
        assert_eq!(parse_presence_token("newMessage"), None);
        assert_eq!(parse_presence_token("NewActivity"), None);
        assert_eq!(parse_presence_token("none"), None);
        assert_eq!(parse_presence_token(""), None);
    }

    #[test]
    fn parse_badge_presence_xml_handles_wpn_presence_glyphs() {
        assert_eq!(
            parse_badge_presence_xml(r#"<badge value="available"/>"#),
            Some(AppPresenceStatus::Available)
        );
        assert_eq!(
            parse_badge_presence_xml(r#"<badge value="away"/>"#),
            Some(AppPresenceStatus::Away)
        );
        assert_eq!(
            parse_badge_presence_xml(r#"<badge value="busy"/>"#),
            Some(AppPresenceStatus::Busy)
        );
        assert_eq!(
            parse_badge_presence_xml(r#"<badge value="paused"/>"#),
            Some(AppPresenceStatus::BeRightBack)
        );
        assert_eq!(
            parse_badge_presence_xml(r#"<badge value="newMessage"/>"#),
            None
        );
        assert_eq!(parse_badge_presence_xml(r#"<badge value="5"/>"#), None);
    }

    #[test]
    fn apply_teams_log_presence_tracks_crosscloud_showbadge_meetings_and_classic() {
        let mut st = None;
        let mut meeting_hint = false;

        // 1. UserPresenceAction -> Available
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:11:15Z <INFO> native_modules::UserDataCrossCloudModule: Received Action: UserPresenceAction: {cloud_context: https://teams.live.com, availability: Available}\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::Available));
        assert!(!meeting_hint);

        // 2. NumericBadge{3} coexisting with Turkish overlay durum Dışarıda
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:12:04Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{3}, overlay: 3 öğe, durum Dışarıda\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::Away));

        // 3. English ShowBadge overlay status + GlyphBadge
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:13:00Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:GlyphBadge{\"busy\"}, overlay: 0 items, status In a meeting\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::InMeeting));
        assert!(meeting_hint);

        // 4. Periodic BroadcastGlobalState generic Busy heartbeat preserves InMeeting!
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:14:00Z <INFO> native_modules::UserDataCrossCloudModule: BroadcastGlobalState: New Global State Event: UserDataGlobalState total number of users: 1 { availability: Busy, unread notification count: 0 }\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::InMeeting));
        assert!(meeting_hint);

        // 5. Meeting ends (meetings size: 0) -> returns to Available
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:20:00Z <DBG> cross_cloud::meetingstore: global state meetings size: 0\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::Available));
        assert!(!meeting_hint);

        // 6. Meeting starts (meetings size: 1) -> promotes Available to InMeeting
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:21:00Z <DBG> cross_cloud::meetingstore: global state meetings size: 1\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::InMeeting));
        assert!(meeting_hint);

        // 7. Sign-out clears presence (`total number of users: 0`)
        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:25:00Z <INFO> native_modules::UserDataCrossCloudModule: BroadcastGlobalState: New Global State Event: UserDataGlobalState total number of users: 0\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, None);
        assert!(!meeting_hint);

        // 8. Classic Teams StatusIndicatorStateService ignores NewActivity and tracks DoNotDisturb
        assert!(!apply_teams_log_presence_chunk(
            "2026-12-04T06:30:00Z Inf StatusIndicatorStateService: Added NewActivity (current state: Available -> Available)\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, None);

        assert!(apply_teams_log_presence_chunk(
            "2026-12-04T06:31:00Z Inf StatusIndicatorStateService: Added DoNotDisturb (current state: Available -> DoNotDisturb)\n",
            &mut st,
            &mut meeting_hint,
        ));
        assert_eq!(st, Some(AppPresenceStatus::DoNotDisturb));
    }

    #[test]
    fn poll_update_emits_teams_live_presence_alongside_unread_badges() {
        let cur_pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("aurora_wpn_teams_presence_test_{cur_pid}"));
        let _ = std::fs::remove_dir_all(&dir);
        let snap_dir = dir.join("snap");
        let logs_dir = dir.join("teams_logs");
        std::fs::create_dir_all(&snap_dir).unwrap();
        std::fs::create_dir_all(&logs_dir).unwrap();

        let log_file = logs_dir.join("MSTeams_2026-12-04_09-11-13.00.log");
        std::fs::write(
            &log_file,
            concat!(
                "2026-12-04T09:11:15Z <INFO> native_modules::UserDataCrossCloudModule: BroadcastGlobalState: New Global State Event: UserDataGlobalState total number of users: 1 { availability: Available, unread notification count: 0 }\n",
                "2026-12-04T09:12:00Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{2}, overlay: 2 öğe, durum Uygun\n",
            ),
        )
        .unwrap();

        let mut bridge =
            WpnNotificationBridge::with_snap_dir(Some(dir.join("missing.db")), snap_dir);
        bridge.teams_watcher.logs_dir = Some(logs_dir.clone());
        bridge.teams_watcher.assume_running_for_test = true;

        let u1 = bridge
            .poll_update()
            .expect("initial Teams poll must emit badge + presence");
        assert_eq!(u1.app_badges.len(), 1);
        assert_eq!(u1.app_badges[0].count, Some(2));
        assert_eq!(u1.app_presences.len(), 1);
        assert_eq!(u1.app_presences[0].primary_id, MS_TEAMS_AUMID);
        assert_eq!(u1.app_presences[0].status, AppPresenceStatus::Available);
        assert!(u1.app_presences[0].from_live_watcher);

        // Idle tick -> None
        assert!(bridge.poll_update().is_none());

        // User steps away while unread badge stays 2
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&log_file)
                .unwrap();
            writeln!(
                f,
                "2026-12-04T09:20:00Z <INFO> native_modules::UserDataCrossCloudModule: Received Action: UserPresenceAction: {{cloud_context: https://teams.live.com, availability: Away}}"
            )
            .unwrap();
        }
        bridge.teams_watcher.last_file_sig = None;
        let u2 = bridge
            .poll_update()
            .expect("presence change must emit WpnPollUpdate");
        assert_eq!(u2.app_badges.len(), 1);
        assert_eq!(u2.app_badges[0].count, Some(2));
        assert_eq!(u2.app_presences.len(), 1);
        assert_eq!(u2.app_presences[0].status, AppPresenceStatus::Away);

        drop(bridge);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pid_liveness_guard_rejects_zero_and_matches_current_process() {
        assert!(!is_pid_running_expected(0, &["ms-teams", "msteams"]));
        assert!(!is_pid_running_expected(
            999_999_991,
            &["ms-teams", "msteams"]
        ));

        let cur_pid = std::process::id();
        let (cur_stem, _) = query_process_image(cur_pid);
        let cur_low = cur_stem.to_ascii_lowercase();
        assert!(!cur_low.is_empty());
        assert!(is_pid_running_expected(cur_pid, &[cur_low.as_str()]));
        assert!(!is_pid_running_expected(cur_pid, &["ms-teams", "msteams"]));
    }

    #[test]
    fn parse_teams_log_badge_update_covers_modern_directives_crosscloud_and_classic() {
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:00Z <DBG> TaskbarBadgeService:Work: SetBadge Setting badge: CountBadge{4}, overlay: 4 items\n"
            ),
            Some(TeamsBadgeLogSignal::Count(4))
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:01Z <INFO> TaskbarModule: SetOverlayIcon unreadCount: 2\n"
            ),
            Some(TeamsBadgeLogSignal::Count(2))
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:02Z <INFO> NotificationBadge: badgeCount=5\n"
            ),
            Some(TeamsBadgeLogSignal::Count(5))
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:03Z <INFO> TaskbarBadgeService: ActivityCount: 3\n"
            ),
            Some(TeamsBadgeLogSignal::Count(3))
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:04Z <INFO> TaskbarModule: SetOverlayIcon: null\n"
            ),
            Some(TeamsBadgeLogSignal::Cleared)
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:05Z <DBG> TaskbarModule: ShowBadge New Badge:GlyphBadge{\"newMessage\"}\n"
            ),
            Some(TeamsBadgeLogSignal::Dot)
        );
        // Multi-account UserDataCrossCloudModule BroadcastGlobalState sums unread counts cleanly.
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T11:46:53+03:00 <INFO> native_modules::UserDataCrossCloudModule: BroadcastGlobalState: New Global State Event: UserDataGlobalState total number of users: 2 { availability: Available, unread notification count: 1 } { availability: Available, unread notification count: 2 }\n"
            ),
            Some(TeamsBadgeLogSignal::Count(3))
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T11:57:28+03:00 <INFO> native_modules::UserDataCrossCloudModule: BroadcastGlobalState: New Global State Event: UserDataGlobalState total number of users: 2 { availability: Available, unread notification count: 0 } { availability: PresenceUnknown, unread notification count: 0 }\n"
            ),
            Some(TeamsBadgeLogSignal::Cleared)
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T11:30:52+03:00 <INFO> native_modules::UserDataCrossCloudModule: Received Action: UserNotificationAction: {cloud_context: https://teams.microsoft.com, unread notification count: 2 }\n"
            ),
            Some(TeamsBadgeLogSignal::Count(2))
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:00:00Z Inf StatusIndicatorStateService: Added NewActivity\n"
            ),
            Some(TeamsBadgeLogSignal::Dot)
        );
        assert_eq!(
            parse_teams_log_badge_update(
                "2026-12-29T12:01:00Z Inf StatusIndicatorStateService: Removed NewActivity\n"
            ),
            Some(TeamsBadgeLogSignal::Cleared)
        );
    }

    #[test]
    fn extract_title_unread_badge_handles_teams_pipe_titles_and_edge_whatsapp() {
        assert_eq!(
            extract_title_unread_badge("(3) | Microsoft Teams"),
            (3, false)
        );
        assert_eq!(
            extract_title_unread_badge("Sohbet | Ekip (3) | Microsoft Teams"),
            (3, false)
        );
        assert_eq!(
            extract_title_unread_badge("Sohbet | (2) | Microsoft Teams"),
            (2, false)
        );
        assert_eq!(
            extract_title_unread_badge("• Sohbet | Microsoft Teams"),
            (0, true)
        );
        assert_eq!(
            extract_title_unread_badge("Plan (2026) | Microsoft Teams"),
            (0, false)
        );
        assert_eq!(
            extract_title_unread_badge("(2) WhatsApp — İş — Microsoft Edge"),
            (2, false)
        );
        assert_eq!(
            extract_title_unread_badge("Ahmet bir mesaj gönderdi! — İş — Microsoft Edge"),
            (0, false)
        );
    }

    #[test]
    fn teams_watcher_refreshes_arrival_ft_on_same_count_and_bootstraps_prev_log_badge() {
        let cur_pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("aurora_wpn_teams_refresh_{cur_pid}"));
        let _ = std::fs::remove_dir_all(&dir);
        let snap_dir = dir.join("snap");
        let logs_dir = dir.join("teams_logs");
        std::fs::create_dir_all(&snap_dir).unwrap();
        std::fs::create_dir_all(&logs_dir).unwrap();

        // Older rotated log holds unread count=2; brand-new rotated log has no badge lines yet.
        let prev_log = logs_dir.join("MSTeams_2026-12-29_11-29-03.24.log");
        let cur_log = logs_dir.join("MSTeams_2026-12-29_14-19-28.25.log");
        std::fs::write(
            &prev_log,
            "2026-12-29T11:30:00Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{2}\n",
        )
        .unwrap();
        std::fs::write(
            &cur_log,
            "2026-12-29T14:19:28Z <INFO> Startup: rotated fresh log\n",
        )
        .unwrap();

        let mut bridge =
            WpnNotificationBridge::with_snap_dir(Some(dir.join("missing.db")), snap_dir);
        bridge.teams_watcher.logs_dir = Some(logs_dir.clone());
        bridge.teams_watcher.assume_running_for_test = true;

        // 1. Bootstraps count=2 from previous rotated log cleanly.
        let u1 = bridge
            .poll_update()
            .expect("boot poll must bootstrap badge from prev_log");
        assert_eq!(u1.app_badges.len(), 1);
        assert_eq!(u1.app_badges[0].count, Some(2));
        let ft1 = u1.app_badges[0].arrival_ft;

        // 2. Appending a NEW NumericBadge{2} (same count) MUST still refresh arrival_ft!
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&cur_log)
                .unwrap();
            writeln!(
                f,
                "2026-12-29T14:25:00Z <DBG> native_modules::TaskbarModule: ShowBadge New Badge:NumericBadge{{2}}"
            )
            .unwrap();
        }
        let u2 = bridge
            .poll_update()
            .expect("fresh same-count Teams badge must emit updated arrival_ft");
        assert_eq!(u2.app_badges.len(), 1);
        assert_eq!(u2.app_badges[0].count, Some(2));
        assert!(
            u2.app_badges[0].arrival_ft > ft1,
            "arrival_ft must advance monotonically so new Teams messages are never muted"
        );

        // 3. discover_teams_logs_dir resolves alternate MSTeams_* package directories.
        let fake_local = dir.join("fake_local");
        let alt_logs =
            fake_local.join(r"Packages\MSTeams_custom123\LocalCache\Microsoft\MSTeams\Logs");
        std::fs::create_dir_all(&alt_logs).unwrap();
        assert_eq!(discover_teams_logs_dir(&fake_local), alt_logs);

        drop(bridge);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
