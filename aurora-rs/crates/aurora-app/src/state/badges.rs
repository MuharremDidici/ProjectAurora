//! 4-layer deduplicated unread badge resolution (`WPN badge` + `WPN toast` + `HSHELL_FLASH` +
//! `window title`) and live 10-state Microsoft Teams / communication presence mapping.

use std::collections::HashMap;

use aurora_core::{DockAppGroup, PrivacySnapshot};
use aurora_ui::{UnreadBadgeInfo, UnreadBadgeLayer};
use aurora_win32::{extract_title_unread_badge, AppPresenceStatus, AppWpnBadge, AppWpnPresence};

pub use super::badge_matching::{
    is_notification_app_muted, is_system_noise_primary_id, resolve_best_group_key_for_primary_id,
};

/// Monotonic hold duration (`6000 ms`) keeping unfocused alternating window-title badges
/// (e.g. WhatsApp Web in Microsoft Edge toggling between `"(1) WhatsApp"` and `"Yeni mesaj"`)
/// rock-steady without ON/OFF Dock badge flickering.
pub const TITLE_BADGE_HOLD_MS: u64 = 6_000;

/// Last positive title-derived unread badge cached per Dock group for hysteresis stability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldTitleBadge {
    pub count: u32,
    pub is_dot: bool,
    pub last_seen_ms: u64,
}

fn extract_group_title_badge(g: &DockAppGroup) -> (u32, bool) {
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
    (title_count, title_dot)
}

/// Updates per-group title-badge hysteresis (`TITLE_BADGE_HOLD_MS = 6000 ms`) across
/// alternating browser tab titles (e.g. WhatsApp Web on Edge) while clearing immediately on
/// focus (`has_active`), window close, or hold expiry.
pub fn reconcile_title_badge_hold(
    hold: &mut HashMap<String, HeldTitleBadge>,
    groups: &[DockAppGroup],
    now_ms: u64,
) -> bool {
    let mut changed = false;
    hold.retain(|gk, _| {
        let keep = groups
            .iter()
            .any(|g| g.group_key == *gk && !g.has_active && !g.windows.is_empty());
        if !keep {
            changed = true;
        }
        keep
    });

    for g in groups {
        if g.has_active || g.windows.is_empty() {
            if hold.remove(&g.group_key).is_some() {
                changed = true;
            }
            continue;
        }
        let (tc, td) = extract_group_title_badge(g);
        if tc > 0 || td {
            let next = HeldTitleBadge {
                count: tc,
                is_dot: td,
                last_seen_ms: now_ms,
            };
            let prev = hold.insert(g.group_key.clone(), next);
            if prev.is_none_or(|p| p.count != tc || p.is_dot != td) {
                changed = true;
            }
        } else if let Some(prev) = hold.get(&g.group_key).copied() {
            if now_ms.saturating_sub(prev.last_seen_ms) > TITLE_BADGE_HOLD_MS {
                hold.remove(&g.group_key);
                changed = true;
            }
        }
    }
    changed
}

/// Computes deduplicated 4-layer unread badges (`UnreadBadgeInfo`) per Dock group, suppressing
/// muted applications and preventing stale-badge double-counting.
#[cfg(test)]
pub fn compute_dock_group_badges_with_muted(
    groups: &[DockAppGroup],
    wpn_badges: &[AppWpnBadge],
    live_toast_unread: &HashMap<String, Vec<(i64, i64)>>,
    acknowledged_stale_badges: &HashMap<String, (i64, i64, Option<u32>, bool)>,
    muted_apps: &[String],
) -> HashMap<String, UnreadBadgeInfo> {
    let empty_hold = HashMap::new();
    compute_dock_group_badges_with_hold(
        groups,
        wpn_badges,
        live_toast_unread,
        acknowledged_stale_badges,
        &empty_hold,
        0,
        muted_apps,
    )
}

/// Computes deduplicated 4-layer unread badges with per-group title-badge hysteresis
/// (`TITLE_BADGE_HOLD_MS`) and live-watcher (`row_id < 0`) non-suppression guarantees.
#[allow(clippy::too_many_arguments)]
pub fn compute_dock_group_badges_with_hold(
    groups: &[DockAppGroup],
    wpn_badges: &[AppWpnBadge],
    live_toast_unread: &HashMap<String, Vec<(i64, i64)>>,
    acknowledged_stale_badges: &HashMap<String, (i64, i64, Option<u32>, bool)>,
    title_badge_hold: &HashMap<String, HeldTitleBadge>,
    now_ms: u64,
    muted_apps: &[String],
) -> HashMap<String, UnreadBadgeInfo> {
    const COINCIDENCE_WINDOW_FT: i64 = 5 * 10_000_000;

    let mut wpn_by_group: HashMap<&str, (u32, bool, i64)> = HashMap::new();
    for b in wpn_badges {
        let pid_key = b.primary_id.trim().to_ascii_lowercase();
        if is_notification_app_muted(muted_apps, &pid_key, &pid_key) {
            continue;
        }
        // Live watcher badges (`row_id < 0`, e.g. `TeamsLogWatcher`) reflect real-time unread
        // state and must NEVER be muted as stale pre-boot WPN database rows.
        if b.row_id >= 0
            && acknowledged_stale_badges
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
        let (mut title_count, mut title_dot) = extract_group_title_badge(g);
        if title_count == 0 && !title_dot && !g.has_active && !g.windows.is_empty() {
            if let Some(held) = title_badge_hold.get(&g.group_key) {
                if now_ms.saturating_sub(held.last_seen_ms) <= TITLE_BADGE_HOLD_MS {
                    title_count = held.count;
                    title_dot = held.is_dot;
                }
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
    use super::super::badge_matching::match_primary_id_to_group;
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

    #[test]
    fn pinned_uwp_teams_without_aumid_field_matches_all_teams_primary_ids_and_resists_live_ack() {
        // Pinned Teams shortcut closed / minimized to tray with `aumid: None` and custom label.
        let groups = vec![
            mk_group(
                "ms-teams",
                "İş İletişimi",
                "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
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

        assert_eq!(
            match_primary_id_to_group(&groups[0], "MSTeams_8wekyb3d8bbwe!MSTeams"),
            100
        );
        assert_eq!(
            match_primary_id_to_group(&groups[0], "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams"),
            100
        );
        assert_eq!(
            match_primary_id_to_group(&groups[0], "MSTeams_8wekyb3d8bbwe!MSTeams.Update"),
            90
        );
        for pid in [
            "ms-teams",
            "msteams",
            "com.squirrel.Teams.Teams",
            "Microsoft.Teams",
            "ms-teams.exe",
        ] {
            assert_eq!(
                resolve_best_group_key_for_primary_id(&groups, pid),
                Some("ms-teams"),
                "Teams PrimaryId '{pid}' must resolve to ms-teams"
            );
            assert_eq!(
                match_primary_id_to_group(&groups[1], pid),
                0,
                "TeamViewer must never match Teams PrimaryId '{pid}'"
            );
        }

        // Live TeamsLogWatcher badge (`row_id == -1`) must NEVER be suppressed by stale ack.
        let ft = 5_000_000_000_000i64;
        let wpn_badges = vec![AppWpnBadge {
            row_id: -1,
            primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            count: Some(1),
            is_dot: false,
            arrival_ft: ft,
            boot_id: 200,
        }];
        let mut stale_ack = HashMap::new();
        stale_ack.insert(
            "msteams_8wekyb3d8bbwe!msteams".into(),
            (-1, ft, Some(1), false),
        );
        let res = compute_dock_group_badges_with_hold(
            &groups,
            &wpn_badges,
            &HashMap::new(),
            &stale_ack,
            &HashMap::new(),
            1_000,
            &[],
        );
        assert_eq!(res.get("ms-teams").map(|b| b.count), Some(1));
        assert!(!res.contains_key("teamviewer"));

        // WPN toast alone (when WPN badge is absent) must also surface on closed pinned Teams!
        let mut toasts = HashMap::new();
        toasts.insert("msteams_8wekyb3d8bbwe!msteams".into(), vec![(501, ft)]);
        let res_toast = compute_dock_group_badges_with_hold(
            &groups,
            &[],
            &toasts,
            &HashMap::new(),
            &HashMap::new(),
            1_000,
            &[],
        );
        assert_eq!(res_toast.get("ms-teams").map(|b| b.count), Some(1));
        assert_eq!(
            res_toast.get("ms-teams").map(|b| b.layer),
            Some(UnreadBadgeLayer::WpnToast)
        );
    }

    #[test]
    fn edge_primary_ids_and_crx_pwas_route_cleanly_to_msedge() {
        let groups = vec![
            mk_group(
                "msedge",
                "Microsoft Edge",
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                None,
                vec![],
                false,
            ),
            mk_group(
                "whatsapp",
                "WhatsApp",
                "appsfolder:5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
                None,
                vec![],
                false,
            ),
        ];

        for pid in [
            "MSEdge",
            "Microsoft.MicrosoftEdge.Stable",
            "Microsoft.MicrosoftEdge.Stable_8wekyb3d8bbwe!App",
            "MSEdge._crx_hnpfjngllnobngcgfapefoaidbinmjnm",
            "MSEdge.UserData.Profile1",
        ] {
            let score = match_primary_id_to_group(&groups[0], pid);
            assert!(
                score >= 80,
                "Edge PrimaryId '{pid}' expected score >= 80, got {score}"
            );
            assert_eq!(
                resolve_best_group_key_for_primary_id(&groups, pid),
                Some("msedge")
            );
        }

        // Edge helper packages (GameAssist / DevToolsClient) must not hijack the Edge Dock icon.
        assert_eq!(
            match_primary_id_to_group(&groups[0], "Microsoft.Edge.GameAssist_8wekyb3d8bbwe!App"),
            0
        );
        assert_eq!(
            match_primary_id_to_group(
                &groups[0],
                "Microsoft.MicrosoftEdgeDevToolsClient_8wekyb3d8bbwe!App"
            ),
            0
        );

        // If user pinned a dedicated Edge PWA separately, its exact AUMID wins with score 100.
        let mut with_pwa = groups.clone();
        with_pwa.push(mk_group(
            "wa-web-pwa",
            "WhatsApp Web",
            "appsfolder:MSEdge._crx_hnpfjngllnobngcgfapefoaidbinmjnm",
            None,
            vec![],
            false,
        ));
        assert_eq!(
            resolve_best_group_key_for_primary_id(
                &with_pwa,
                "MSEdge._crx_hnpfjngllnobngcgfapefoaidbinmjnm"
            ),
            Some("wa-web-pwa")
        );
    }

    #[test]
    fn whatsapp_web_edge_alternating_titles_stay_rock_steady_and_clear_on_focus_or_expiry() {
        let mut hold: HashMap<String, HeldTitleBadge> = HashMap::new();
        let edge_with_title = |title: &str, active: bool| {
            vec![mk_group(
                "msedge",
                "Edge",
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                None,
                vec![mk_win(301, "msedge", title, active)],
                active,
            )]
        };

        // t=0ms: "(2) WhatsApp — İş — Microsoft Edge" (unfocused) -> badge = 2
        let g0 = edge_with_title("(2) WhatsApp — İş — Microsoft Edge", false);
        reconcile_title_badge_hold(&mut hold, &g0, 0);
        let b0 = compute_dock_group_badges_with_hold(
            &g0,
            &[],
            &HashMap::new(),
            &HashMap::new(),
            &hold,
            0,
            &[],
        );
        assert_eq!(b0.get("msedge").map(|b| b.count), Some(2));

        // t=1500ms: mid-flash "Ahmet mesaj gönderdi! — İş — Microsoft Edge" -> MUST stay 2 (ZERO flicker!)
        let g1 = edge_with_title("Ahmet mesaj gönderdi! — İş — Microsoft Edge", false);
        reconcile_title_badge_hold(&mut hold, &g1, 1_500);
        let b1 = compute_dock_group_badges_with_hold(
            &g1,
            &[],
            &HashMap::new(),
            &HashMap::new(),
            &hold,
            1_500,
            &[],
        );
        assert_eq!(b1.get("msedge").map(|b| b.count), Some(2));

        // t=3000ms: flashes back to "(2) WhatsApp — İş — Microsoft Edge" -> refreshes timestamp, stays 2
        let g2 = edge_with_title("(2) WhatsApp — İş — Microsoft Edge", false);
        reconcile_title_badge_hold(&mut hold, &g2, 3_000);
        let b2 = compute_dock_group_badges_with_hold(
            &g2,
            &[],
            &HashMap::new(),
            &HashMap::new(),
            &hold,
            3_000,
            &[],
        );
        assert_eq!(b2.get("msedge").map(|b| b.count), Some(2));

        // t=4000ms: user focuses Edge (has_active = true) -> hold clears IMMEDIATELY!
        let g_focus = edge_with_title("WhatsApp — İş — Microsoft Edge", true);
        reconcile_title_badge_hold(&mut hold, &g_focus, 4_000);
        assert!(!hold.contains_key("msedge"));
        let b_focus = compute_dock_group_badges_with_hold(
            &g_focus,
            &[],
            &HashMap::new(),
            &HashMap::new(),
            &hold,
            4_000,
            &[],
        );
        assert!(!b_focus.contains_key("msedge"));

        // Separate scenario: message genuinely read on phone (stays unfocused > 6000 ms) -> clears cleanly!
        let g_start = edge_with_title("(2) WhatsApp — Microsoft Edge", false);
        reconcile_title_badge_hold(&mut hold, &g_start, 10_000);
        let g_clean = edge_with_title("WhatsApp — Microsoft Edge", false);
        reconcile_title_badge_hold(&mut hold, &g_clean, 15_900);
        let b_still = compute_dock_group_badges_with_hold(
            &g_clean,
            &[],
            &HashMap::new(),
            &HashMap::new(),
            &hold,
            15_900,
            &[],
        );
        assert_eq!(b_still.get("msedge").map(|b| b.count), Some(2));

        reconcile_title_badge_hold(&mut hold, &g_clean, 17_000);
        assert!(!hold.contains_key("msedge"));
        let b_expired = compute_dock_group_badges_with_hold(
            &g_clean,
            &[],
            &HashMap::new(),
            &HashMap::new(),
            &hold,
            17_000,
            &[],
        );
        assert!(!b_expired.contains_key("msedge"));
    }
}
