//! 4-layer deduplicated unread badge resolution (`WPN badge` + `WPN toast` + `HSHELL_FLASH` +
//! `window title`) and live 10-state Microsoft Teams / communication presence mapping.

use std::collections::HashMap;
use std::path::Path;

use aurora_core::{DockAppGroup, PrivacySnapshot};
use aurora_ui::{UnreadBadgeInfo, UnreadBadgeLayer};
use aurora_win32::{extract_title_unread_badge, AppPresenceStatus, AppWpnBadge, AppWpnPresence};

use super::grouping::{canonical_app_key, normalize_group_key};

/// Returns `true` for Windows internal toast/system handlers that do not represent a user Dock app.
pub fn is_system_noise_primary_id(primary_id: &str) -> bool {
    let low = primary_id.trim().to_ascii_lowercase();
    if low.is_empty() {
        return true;
    }
    const SYSTEM_PREFIXES: &[&str] = &[
        "windows.systemtoast.",
        "windows.actioncenter.",
        "windows.system.",
        "microsoftwindows.client.",
        "microsoft.windows.shellexperiencehost",
        "microsoft.windows.startmenuexperiencehost",
        "microsoft.aad.brokerplugin",
        "microsoft.lockapp",
        "microsoft.connecteddeviceplatform",
        "notifyicongeneratedaumid_",
        "consentcoordinator",
    ];
    SYSTEM_PREFIXES.iter().any(|p| low.starts_with(p))
}

fn compact_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

const GENERIC_MATCH_NOISE: &[&str] = &[
    "com",
    "org",
    "net",
    "app",
    "desktop",
    "electron",
    "squirrel",
    "microsoft",
    "windows",
    "google",
    "software",
    "stable",
    "release",
    "root",
    "exe",
    "client",
    "main",
    "helper",
    "service",
    "host",
    "inc",
    "corp",
    "ltd",
    "llc",
    "browser",
    "web",
    "system",
    "sistem",
    "program",
    "application",
    "uygulama",
];

fn extract_pid_tokens(pid_low: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in pid_low.split(['.', '_', '!', '/', '\\', '-', ':', ' ', '\t']) {
        let tok = compact_alnum(raw);
        if tok.len() >= 3
            && !GENERIC_MATCH_NOISE.contains(&tok.as_str())
            && !tok.bytes().all(|b| b.is_ascii_digit())
        {
            out.push(tok);
        }
    }
    out
}

fn push_candidate_aliases(out: &mut Vec<String>, raw_key: &str) {
    let compact = compact_alnum(raw_key);
    if compact.len() < 3 || GENERIC_MATCH_NOISE.contains(&compact.as_str()) {
        return;
    }
    out.push(compact.clone());
    match compact.as_str() {
        "code" => {
            out.push("visualstudiocode".into());
            out.push("vscode".into());
        }
        "msteams" | "teams" | "microsoftteams" => {
            out.push("teams".into());
            out.push("msteams".into());
            out.push("microsoftteams".into());
        }
        "olk" | "outlook" => out.push("outlook".into()),
        "msedge" => {
            out.push("microsoftedge".into());
            out.push("edge".into());
        }
        "onedrive" => {
            out.push("skydrive".into());
            out.push("onedrivesync".into());
        }
        "yourphone" | "phoneexperiencehost" => out.push("yourphone".into()),
        "windowsterminal" | "wt" => out.push("windowsterminal".into()),
        "whatsapp" => out.push("whatsappdesktop".into()),
        _ => {}
    }
}

fn group_candidate_keys(g: &DockAppGroup) -> Vec<String> {
    let mut keys = Vec::new();
    push_candidate_aliases(&mut keys, &g.group_key);

    let exe_trim = g.executable_path.trim();
    if !exe_trim.is_empty()
        && !exe_trim.to_ascii_lowercase().starts_with("appsfolder:")
        && !exe_trim.contains("://")
        && !exe_trim.ends_with(':')
    {
        let stem = Path::new(exe_trim)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        push_candidate_aliases(&mut keys, stem);
    }
    for w in &g.windows {
        push_candidate_aliases(&mut keys, &w.process_name);
    }
    for word in g.display_name.split_whitespace() {
        push_candidate_aliases(&mut keys, word);
    }
    push_candidate_aliases(&mut keys, &g.display_name);

    keys.retain(|k| !GENERIC_MATCH_NOISE.contains(&k.as_str()));
    keys.sort();
    keys.dedup();
    keys
}

/// Scores how strongly a Windows notification `PrimaryId` / AUMID matches a `DockAppGroup`.
pub fn match_primary_id_to_group(g: &DockAppGroup, primary_id: &str) -> u8 {
    if is_system_noise_primary_id(primary_id) {
        return 0;
    }
    let pid_trim = primary_id.trim();
    let pid_low = pid_trim.to_ascii_lowercase();

    let aumids = g
        .aumid
        .as_deref()
        .into_iter()
        .chain(g.windows.iter().filter_map(|w| w.aumid.as_deref()));
    for au in aumids {
        if au.trim().eq_ignore_ascii_case(&pid_low) {
            return 100;
        }
    }

    if let Some((pid_pfn, _)) = pid_low.split_once('!') {
        if pid_pfn.len() >= 4 {
            let group_aumids = g
                .aumid
                .as_deref()
                .into_iter()
                .chain(g.windows.iter().filter_map(|w| w.aumid.as_deref()));
            for au in group_aumids {
                if let Some((g_pfn, _)) = au.trim().to_ascii_lowercase().split_once('!') {
                    if g_pfn == pid_pfn {
                        return 90;
                    }
                }
            }
        }
    }

    if pid_low.ends_with(".exe") || pid_trim.contains('\\') || pid_trim.contains('/') {
        let leaf = pid_trim.rsplit(['/', '\\']).next().unwrap_or(pid_trim);
        let stem_raw = leaf
            .strip_suffix(".exe")
            .or_else(|| leaf.strip_suffix(".EXE"))
            .unwrap_or(leaf);
        let stem_key = canonical_app_key(&stem_raw.trim().to_ascii_lowercase());
        if !stem_key.is_empty() {
            let exe_key = normalize_group_key(&g.executable_path, "");
            if g.group_key == stem_key
                || exe_key == stem_key
                || g.windows
                    .iter()
                    .any(|w| normalize_group_key(&w.process_name, "") == stem_key)
            {
                return 80;
            }
        }
    }

    let pid_tokens = extract_pid_tokens(&pid_low);
    if pid_tokens.is_empty() {
        return 0;
    }
    let candidates = group_candidate_keys(g);
    for cand in &candidates {
        if cand.len() >= 3 && pid_tokens.iter().any(|tok| tok == cand) {
            return 75;
        }
    }
    for cand in &candidates {
        if cand.len() >= 4
            && pid_tokens
                .iter()
                .any(|tok| tok.starts_with(cand.as_str()) || cand.starts_with(tok.as_str()))
        {
            return 65;
        }
    }
    0
}

/// Resolves a Windows `PrimaryId` to the single highest-scoring `DockAppGroup` (minimum score 60).
pub fn resolve_best_group_key_for_primary_id<'a>(
    groups: &'a [DockAppGroup],
    primary_id: &str,
) -> Option<&'a str> {
    let mut best: Option<(u8, &'a str)> = None;
    for g in groups {
        let score = match_primary_id_to_group(g, primary_id);
        if score >= 60 && best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, g.group_key.as_str()));
        }
    }
    best.map(|(_, k)| k)
}

pub fn is_notification_app_muted(
    muted_apps: &[String],
    app_key_or_name: &str,
    primary_id: &str,
) -> bool {
    if muted_apps.is_empty() {
        return false;
    }
    let norm_name = normalize_group_key(app_key_or_name, app_key_or_name);
    let raw_low = app_key_or_name.trim().to_ascii_lowercase();
    let pid_low = primary_id.trim().to_ascii_lowercase();
    muted_apps.iter().any(|m| {
        let mk = m.trim().to_ascii_lowercase();
        if mk.is_empty() {
            return false;
        }
        let mk_norm = normalize_group_key(&mk, &mk);
        mk == raw_low
            || mk == norm_name
            || (!mk_norm.is_empty() && mk_norm == norm_name)
            || (!pid_low.is_empty() && (pid_low == mk || pid_low.contains(&mk)))
    })
}

/// Computes deduplicated 4-layer unread badges (`UnreadBadgeInfo`) per Dock group, suppressing
/// muted applications and preventing stale-badge double-counting.
pub fn compute_dock_group_badges_with_muted(
    groups: &[DockAppGroup],
    wpn_badges: &[AppWpnBadge],
    live_toast_unread: &HashMap<String, Vec<(i64, i64)>>,
    acknowledged_stale_badges: &HashMap<String, (i64, i64, Option<u32>, bool)>,
    muted_apps: &[String],
) -> HashMap<String, UnreadBadgeInfo> {
    const COINCIDENCE_WINDOW_FT: i64 = 5 * 10_000_000;

    let mut wpn_by_group: HashMap<&str, (u32, bool, i64)> = HashMap::new();
    for b in wpn_badges {
        let pid_key = b.primary_id.trim().to_ascii_lowercase();
        if is_notification_app_muted(muted_apps, &pid_key, &pid_key) {
            continue;
        }
        if acknowledged_stale_badges
            .get(&pid_key)
            .is_some_and(|sig| *sig == (b.row_id, b.arrival_ft, b.count, b.is_dot))
        {
            continue;
        }
        if let Some(gkey) = resolve_best_group_key_for_primary_id(groups, &b.primary_id) {
            let entry = wpn_by_group.entry(gkey).or_insert((0, false, 0));
            if let Some(c) = b.count {
                entry.0 = entry.0.max(c.min(999));
            }
            if b.is_dot {
                entry.1 = true;
            }
            entry.2 = entry.2.max(b.arrival_ft);
        }
    }

    let mut toast_fts_by_group: HashMap<&str, Vec<i64>> = HashMap::new();
    for (pid_key, events) in live_toast_unread {
        if events.is_empty() || is_notification_app_muted(muted_apps, pid_key, pid_key) {
            continue;
        }
        if let Some(gkey) = resolve_best_group_key_for_primary_id(groups, pid_key) {
            let list = toast_fts_by_group.entry(gkey).or_default();
            for &(_, ft) in events {
                list.push(ft);
            }
        }
    }

    let mut out = HashMap::new();
    for g in groups {
        if is_notification_app_muted(muted_apps, &g.group_key, &g.display_name) {
            continue;
        }
        let mut title_count = 0u32;
        let mut title_dot = false;
        for w in &g.windows {
            let (wc, wd) = extract_title_unread_badge(&w.title);
            if wc > 0 {
                title_count = title_count.saturating_add(wc).min(999);
            }
            if wd {
                title_dot = true;
            }
        }

        let (wpn_count, wpn_dot, latest_badge_ft) = wpn_by_group
            .get(g.group_key.as_str())
            .copied()
            .unwrap_or((0, false, 0));

        let toast_total = if g.has_active {
            0
        } else {
            toast_fts_by_group
                .get(g.group_key.as_str())
                .map(|v| v.len() as u32)
                .unwrap_or(0)
        };
        let toast_extra = if g.has_active {
            0
        } else if wpn_count > 0 && latest_badge_ft > 0 {
            toast_fts_by_group
                .get(g.group_key.as_str())
                .map(|v| {
                    v.iter()
                        .filter(|&&ft| ft > latest_badge_ft.saturating_add(COINCIDENCE_WINDOW_FT))
                        .count() as u32
                })
                .unwrap_or(0)
        } else {
            toast_total
        };

        let combined_os = if wpn_count > 0 {
            wpn_count.saturating_add(toast_extra)
        } else {
            toast_total
        };
        let final_count = combined_os.max(title_count).min(999);
        let final_dot = final_count == 0 && (wpn_dot || title_dot || g.needs_attention);
        if final_count > 0 || final_dot {
            let layer = if wpn_count > 0 {
                UnreadBadgeLayer::WpnBadge
            } else if toast_total > 0 {
                UnreadBadgeLayer::WpnToast
            } else if title_count > 0 || title_dot {
                UnreadBadgeLayer::TitleCount
            } else if wpn_dot {
                UnreadBadgeLayer::WpnBadge
            } else {
                UnreadBadgeLayer::ShellFlash
            };
            out.insert(
                g.group_key.clone(),
                UnreadBadgeInfo {
                    count: final_count,
                    is_dot: final_dot,
                    layer,
                },
            );
        }
    }
    out
}

/// Resolves live per-app presence statuses (Teams Available / InMeeting / Away / DND),
/// upgrading active Teams mic/camera usage to `InMeeting`.
pub fn compute_dock_group_presences(
    groups: &[DockAppGroup],
    wpn_presences: &[AppWpnPresence],
    privacy: &PrivacySnapshot,
) -> HashMap<String, AppPresenceStatus> {
    let group_has_windows: HashMap<&str, bool> = groups
        .iter()
        .map(|g| (g.group_key.as_str(), !g.windows.is_empty()))
        .collect();

    let mut best_by_group: HashMap<&str, (bool, AppPresenceStatus)> = HashMap::new();
    for p in wpn_presences {
        let Some(gkey) = resolve_best_group_key_for_primary_id(groups, &p.primary_id) else {
            continue;
        };
        if !p.from_live_watcher && !group_has_windows.get(gkey).copied().unwrap_or(false) {
            continue;
        }
        let candidate = (p.from_live_watcher, p.status);
        let replace = match best_by_group.get(gkey).copied() {
            None => true,
            Some((cur_live, cur_status)) => {
                (candidate.0 && !cur_live)
                    || (candidate.0 == cur_live && candidate.1.priority() > cur_status.priority())
            }
        };
        if replace {
            best_by_group.insert(gkey, candidate);
        }
    }

    let mut out: HashMap<String, AppPresenceStatus> = best_by_group
        .into_iter()
        .map(|(k, (_, st))| (k.to_string(), st))
        .collect();

    let teams_media_active = privacy
        .mic_apps
        .iter()
        .chain(privacy.camera_apps.iter())
        .any(|a| a.to_ascii_lowercase().contains("teams"));
    if teams_media_active && groups.iter().any(|g| g.group_key == "ms-teams") {
        let cur = out.get("ms-teams").copied();
        if !matches!(
            cur,
            Some(AppPresenceStatus::Presenting | AppPresenceStatus::InCall)
        ) {
            out.insert("ms-teams".to_string(), AppPresenceStatus::InMeeting);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::AppWindowEntry;

    fn mk_win(hwnd: isize, proc_name: &str, title: &str, active: bool) -> AppWindowEntry {
        AppWindowEntry {
            hwnd,
            title: title.into(),
            process_name: proc_name.into(),
            executable_path: format!(r"C:\Apps\{proc_name}.exe"),
            process_id: hwnd as u32,
            is_active: active,
            is_minimized: false,
            is_top_most: false,
            needs_attention: false,
            monitor_device_id: "MON1".into(),
            progress_percent: None,
            aumid: None,
        }
    }

    fn mk_group(
        key: &str,
        name: &str,
        exe: &str,
        aumid: Option<&str>,
        windows: Vec<AppWindowEntry>,
        has_active: bool,
    ) -> DockAppGroup {
        DockAppGroup {
            group_key: key.into(),
            display_name: name.into(),
            executable_path: exe.into(),
            is_pinned: true,
            pin_id: Some(format!("pin-{key}")),
            has_active,
            needs_attention: false,
            progress_percent: None,
            aumid: aumid.map(str::to_string),
            audio_pid: None,
            audio_volume: None,
            audio_muted: false,
            windows,
        }
    }

    #[test]
    fn badges_dedup_whatsapp_teams_and_block_system_noise_and_muted_apps() {
        let mut teams_win = mk_win(201, "ms-teams", "(3) Sohbet | Microsoft Teams", false);
        teams_win.aumid = Some("MSTeams_8wekyb3d8bbwe!MSTeams".into());

        let groups = vec![
            mk_group(
                "whatsapp",
                "WhatsApp",
                "appsfolder:5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
                Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
                vec![],
                false,
            ),
            mk_group(
                "ms-teams",
                "Microsoft Teams",
                "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
                Some("MSTeams_8wekyb3d8bbwe!MSTeams"),
                vec![teams_win],
                false,
            ),
            mk_group(
                "settings",
                "Windows Ayarları",
                "ms-settings:",
                None,
                vec![],
                false,
            ),
            mk_group(
                "teamviewer",
                "TeamViewer",
                r"C:\Program Files\TeamViewer\TeamViewer.exe",
                None,
                vec![],
                false,
            ),
        ];

        let ft = 1_000_000_000_000i64;
        let wpn_badges = vec![
            AppWpnBadge {
                row_id: 1,
                primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                count: Some(2),
                is_dot: false,
                arrival_ft: ft,
                boot_id: 100,
            },
            AppWpnBadge {
                row_id: 2,
                primary_id: "Windows.Defender.SecurityCenter".into(),
                count: Some(1),
                is_dot: false,
                arrival_ft: ft,
                boot_id: 100,
            },
        ];
        let mut toasts = HashMap::new();
        toasts.insert("msteams_8wekyb3d8bbwe!msteams".into(), vec![(101, ft)]);
        toasts.insert("windows.systemtoast.windowstip".into(), vec![(102, ft)]);

        let res = compute_dock_group_badges_with_muted(
            &groups,
            &wpn_badges,
            &toasts,
            &HashMap::new(),
            &[],
        );
        assert_eq!(res.get("whatsapp").map(|b| b.count), Some(2));
        assert_eq!(res.get("ms-teams").map(|b| b.count), Some(3));
        assert!(!res.contains_key("settings"));
        assert!(!res.contains_key("teamviewer"));

        let muted = vec!["whatsapp".into()];
        let res_muted = compute_dock_group_badges_with_muted(
            &groups,
            &wpn_badges,
            &toasts,
            &HashMap::new(),
            &muted,
        );
        assert!(!res_muted.contains_key("whatsapp"));
        assert_eq!(res_muted.get("ms-teams").map(|b| b.count), Some(3));
    }

    #[test]
    fn teams_presence_refines_available_to_in_meeting_when_mic_active() {
        let groups = vec![mk_group(
            "ms-teams",
            "Microsoft Teams",
            "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
            Some("MSTeams_8wekyb3d8bbwe!MSTeams"),
            vec![],
            false,
        )];
        let presences = vec![AppWpnPresence {
            primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            status: AppPresenceStatus::Available,
            boot_id: 200,
            from_live_watcher: true,
        }];
        let privacy = PrivacySnapshot {
            camera_active: false,
            mic_active: true,
            camera_apps: Vec::new(),
            mic_apps: vec!["MSTeams".into()],
            mic_privacy_blocked: false,
        };
        let out = compute_dock_group_presences(&groups, &presences, &privacy);
        assert_eq!(out.get("ms-teams"), Some(&AppPresenceStatus::InMeeting));
    }

    #[test]
    fn active_group_clears_toast_unread_and_acknowledged_stale_wpn_badge_is_suppressed() {
        let ft = 2_000_000_000_000i64;
        let groups = vec![
            mk_group(
                "whatsapp",
                "WhatsApp",
                "appsfolder:5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
                Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
                vec![],
                true,
            ),
            mk_group("slack", "Slack", r"C:\Apps\slack.exe", None, vec![], false),
        ];

        let wpn_badges = vec![
            AppWpnBadge {
                row_id: 7,
                primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                count: Some(4),
                is_dot: false,
                arrival_ft: ft,
                boot_id: 1,
            },
            AppWpnBadge {
                row_id: 8,
                primary_id: "com.squirrel.slack.slack".into(),
                count: Some(2),
                is_dot: false,
                arrival_ft: ft,
                boot_id: 1,
            },
        ];
        let mut toasts = HashMap::new();
        toasts.insert(
            "5319275a.whatsappdesktop_cv1g1gvanyjgm!app".into(),
            vec![(1, ft + 90_000_000)],
        );
        // Toast arrived 10 seconds after WPN badge -> adds +1 beyond stale badge
        toasts.insert(
            "com.squirrel.slack.slack".into(),
            vec![(2, ft + 100_000_000)],
        );

        let mut ack = HashMap::new();
        ack.insert(
            "5319275a.whatsappdesktop_cv1g1gvanyjgm!app".into(),
            (7, ft, Some(4), false),
        );

        let res = compute_dock_group_badges_with_muted(&groups, &wpn_badges, &toasts, &ack, &[]);
        assert!(
            !res.contains_key("whatsapp"),
            "active + acknowledged stale badge must produce zero badge"
        );
        assert_eq!(
            res.get("slack").map(|b| b.count),
            Some(3),
            "2 OS badge + 1 newer toast past coincidence window = 3"
        );
    }
}
