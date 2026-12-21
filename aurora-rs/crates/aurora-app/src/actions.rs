use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use aurora_core::{AppWindowEntry, DockAppGroup, PinnedShortcut, PrivacySnapshot};
use aurora_win32::{
    extract_title_unread_badge, AppPresenceStatus, AppWpnBadge, AppWpnPresence,
};

pub fn update_stable_orders(
    open_windows: &[AppWindowEntry],
    pinned: &[PinnedShortcut],
    running_group_order: &mut Vec<String>,
    window_seen_order: &mut Vec<isize>,
) {
    let mut pinned_keys: HashSet<String> = HashSet::new();
    let mut pinned_aumids: HashSet<String> = HashSet::new();
    for pin in pinned {
        pinned_keys.insert(normalize_group_key(&pin.executable_path, &pin.display_name));
        if let Some(au) = extract_appsfolder_aumid(&pin.executable_path) {
            pinned_aumids.insert(au.to_ascii_lowercase());
        }
    }

    let live_hwnds: HashSet<isize> = open_windows.iter().map(|w| w.hwnd).collect();
    window_seen_order.retain(|h| live_hwnds.contains(h));
    for win in open_windows {
        if !window_seen_order.contains(&win.hwnd) {
            window_seen_order.push(win.hwnd);
        }
    }

    let mut live_unpinned: HashSet<String> = HashSet::new();
    for win in open_windows {
        let key = normalize_group_key(&win.process_name, &win.title);
        let is_pin = win
            .aumid
            .as_deref()
            .is_some_and(|au| pinned_aumids.contains(&au.to_ascii_lowercase()))
            || pinned_keys.contains(&key);
        if !is_pin {
            live_unpinned.insert(key);
        }
    }

    // Prune closed or newly pinned apps while preserving exact manual/first-seen order!
    running_group_order.retain(|k| live_unpinned.contains(k));

    // Append newly launched unpinned apps to the RIGHT end (never jump clicked apps to index 0!)
    for win in open_windows {
        let key = normalize_group_key(&win.process_name, &win.title);
        if live_unpinned.contains(&key) && !running_group_order.contains(&key) {
            running_group_order.push(key);
        }
    }
}

pub fn reorder_running_group(
    running_order: &mut Vec<String>,
    key: &str,
    target_index: usize,
) -> bool {
    let needle = key.trim().to_ascii_lowercase();
    if let Some(cur) = running_order.iter().position(|k| k == &needle) {
        let item = running_order.remove(cur);
        let dst = target_index.min(running_order.len());
        running_order.insert(dst, item);
        true
    } else {
        false
    }
}

pub fn build_dock_groups_ordered(
    pinned: &[PinnedShortcut],
    open_windows: &[AppWindowEntry],
    monitor_filter_device_id: Option<&str>,
    running_group_order: &[String],
    window_seen_order: &[isize],
) -> Vec<DockAppGroup> {
    let mut pinned_groups: Vec<DockAppGroup> = Vec::new();
    let mut pinned_idx_by_key: HashMap<String, usize> = HashMap::new();
    let mut pinned_idx_by_aumid: HashMap<String, usize> = HashMap::new();

    for pin in pinned {
        let key = normalize_group_key(&pin.executable_path, &pin.display_name);
        if pinned_idx_by_key.contains_key(&key) {
            continue;
        }
        let pin_aumid = extract_appsfolder_aumid(&pin.executable_path);
        let idx = pinned_groups.len();
        pinned_idx_by_key.insert(key.clone(), idx);
        if let Some(ref au) = pin_aumid {
            pinned_idx_by_aumid.insert(au.to_ascii_lowercase(), idx);
        }
        pinned_groups.push(DockAppGroup {
            group_key: key,
            display_name: pin.display_name.clone(),
            executable_path: pin.executable_path.clone(),
            is_pinned: true,
            pin_id: Some(pin.id.clone()),
            has_active: false,
            needs_attention: false,
            progress_percent: None,
            aumid: pin_aumid,
            audio_pid: None,
            audio_volume: None,
            audio_muted: false,
            windows: Vec::new(),
        });
    }

    let mut unpinned_map: HashMap<String, DockAppGroup> = HashMap::new();
    let mut unpinned_fallback_keys: Vec<String> = Vec::new();

    for win in open_windows {
        if let Some(mon_id) = monitor_filter_device_id {
            if !win.monitor_device_id.is_empty()
                && !win.monitor_device_id.eq_ignore_ascii_case(mon_id)
            {
                continue;
            }
        }
        let key = normalize_group_key(&win.process_name, &win.title);
        let matched_pinned = win
            .aumid
            .as_deref()
            .and_then(|au| pinned_idx_by_aumid.get(&au.to_ascii_lowercase()).copied())
            .or_else(|| pinned_idx_by_key.get(&key).copied());

        if let Some(idx) = matched_pinned {
            let g = &mut pinned_groups[idx];
            g.has_active |= win.is_active;
            g.needs_attention |= win.needs_attention;
            if g.progress_percent.is_none() && win.progress_percent.is_some() {
                g.progress_percent = win.progress_percent;
            }
            if g.executable_path.is_empty() {
                g.executable_path = win.executable_path.clone();
            }
            if g.aumid.is_none() && win.aumid.is_some() {
                g.aumid = win.aumid.clone();
            }
            g.windows.push(win.clone());
        } else if let Some(g) = unpinned_map.get_mut(&key) {
            g.has_active |= win.is_active;
            g.needs_attention |= win.needs_attention;
            if g.progress_percent.is_none() && win.progress_percent.is_some() {
                g.progress_percent = win.progress_percent;
            }
            if g.executable_path.is_empty() {
                g.executable_path = win.executable_path.clone();
            }
            if g.aumid.is_none() && win.aumid.is_some() {
                g.aumid = win.aumid.clone();
            }
            g.windows.push(win.clone());
        } else {
            let nice = pretty_process_name(&win.process_name, &win.title);
            unpinned_fallback_keys.push(key.clone());
            unpinned_map.insert(
                key.clone(),
                DockAppGroup {
                    group_key: key,
                    display_name: nice,
                    executable_path: win.executable_path.clone(),
                    is_pinned: false,
                    pin_id: None,
                    has_active: win.is_active,
                    needs_attention: win.needs_attention,
                    progress_percent: win.progress_percent,
                    aumid: win.aumid.clone(),
                    audio_pid: None,
                    audio_volume: None,
                    audio_muted: false,
                    windows: vec![win.clone()],
                },
            );
        }
    }

    let mut groups = pinned_groups;
    for ordered_key in running_group_order {
        if let Some(g) = unpinned_map.remove(ordered_key) {
            groups.push(g);
        }
    }
    for fallback_key in unpinned_fallback_keys {
        if let Some(g) = unpinned_map.remove(&fallback_key) {
            groups.push(g);
        }
    }

    if !window_seen_order.is_empty() {
        let win_pos: HashMap<isize, usize> = window_seen_order
            .iter()
            .enumerate()
            .map(|(i, &h)| (h, i))
            .collect();
        for g in &mut groups {
            if g.windows.len() > 1 {
                g.windows
                    .sort_by_key(|w| win_pos.get(&w.hwnd).copied().unwrap_or(usize::MAX));
            }
        }
    }

    // De-duplicate same keys defensively
    let mut seen = HashSet::new();
    groups.retain(|g| seen.insert(g.group_key.clone()));
    groups
}

fn extract_appsfolder_aumid(path: &str) -> Option<String> {
    let trimmed = path.trim();
    trimmed
        .strip_prefix("appsfolder:")
        .or_else(|| trimmed.strip_prefix("APPSFOLDER:"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn normalize_group_key(path_or_proc: &str, fallback: &str) -> String {
    let trimmed = path_or_proc.trim();
    if trimmed.to_ascii_lowercase().starts_with("appsfolder:") {
        let fb = fallback.trim().to_ascii_lowercase();
        if !fb.is_empty() {
            return canonical_app_key(&fb);
        }
        return trimmed.to_ascii_lowercase();
    }
    let raw = std::path::Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed)
        .trim()
        .to_ascii_lowercase();
    let stripped = raw.strip_suffix(".exe").unwrap_or(&raw);
    if stripped.is_empty() {
        canonical_app_key(&fallback.trim().to_ascii_lowercase())
    } else {
        canonical_app_key(stripped)
    }
}

fn canonical_app_key(raw: &str) -> String {
    match raw {
        "whatsapp.root" | "whatsapp" => "whatsapp".into(),
        "ms-teams"
        | "msteams"
        | "teams"
        | "microsoft teams"
        | "microsoft teams (work or school)"
        | "microsoft teams (work)"
        | "microsoft teams (free)"
        | "microsoft teams classic" => "ms-teams".into(),
        "windowsterminal" | "wt" | "windows terminal" => "windowsterminal".into(),
        "calculatorapp" | "calculator" | "hesap makinesi" => "calculator".into(),
        "winstore.app" | "microsoft store" => "store".into(),
        "ms-settings:"
        | "ms-settings"
        | "windows ayarları"
        | "windows ayarlari"
        | "windows settings"
        | "systemsettings"
        | "ayarlar"
        | "settings" => "settings".into(),
        "photosapp" | "microsoft.photos" | "photos" => "photos".into(),
        other => other.to_string(),
    }
}

fn pretty_process_name(proc_name: &str, title: &str) -> String {
    let low = proc_name.trim().to_ascii_lowercase();
    match low.as_str() {
        "windowsterminal" | "wt" => "Terminal".into(),
        "code" => "VS Code".into(),
        "msedge" => "Edge".into(),
        "chrome" => "Chrome".into(),
        "explorer" => "Dosya Gezgini".into(),
        "whatsapp" | "whatsapp.root" => "WhatsApp".into(),
        "ms-teams" | "msteams" | "teams" => "Microsoft Teams".into(),
        "calculatorapp" => "Hesap Makinesi".into(),
        "winstore.app" => "Microsoft Store".into(),
        "systemsettings" => "Ayarlar".into(),
        "photosapp" | "microsoft.photos" => "Fotoğraflar".into(),
        "notepad" => "Not Defteri".into(),
        "spotify" => "Spotify".into(),
        "discord" => "Discord".into(),
        _ => {
            if !proc_name.is_empty() {
                let base = proc_name.split('.').next().unwrap_or(proc_name);
                let mut c = base.chars();
                match c.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
                    None => title.chars().take(18).collect(),
                }
            } else {
                title.chars().take(18).collect()
            }
        }
    }
}

pub fn user_known_folder(name: &str) -> PathBuf {
    let profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    profile.join(name)
}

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
        "olk" | "outlook" => {
            out.push("outlook".into());
        }
        "msedge" => {
            out.push("microsoftedge".into());
            out.push("edge".into());
        }
        "onedrive" => {
            out.push("skydrive".into());
            out.push("onedrivesync".into());
        }
        "yourphone" | "phoneexperiencehost" => {
            out.push("yourphone".into());
        }
        "windowsterminal" | "wt" => {
            out.push("windowsterminal".into());
        }
        "whatsapp" => {
            out.push("whatsappdesktop".into());
        }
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
        let stem = std::path::Path::new(exe_trim)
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

/// Scores how strongly a Windows notification `PrimaryId` / AUMID matches a `DockAppGroup` (0 = no match, 100 = exact AUMID).
pub fn match_primary_id_to_group(g: &DockAppGroup, primary_id: &str) -> u8 {
    if is_system_noise_primary_id(primary_id) {
        return 0;
    }
    let pid_trim = primary_id.trim();
    let pid_low = pid_trim.to_ascii_lowercase();

    // Tier 1 (100): Exact AUMID match on group or any open window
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

    // Tier 2 (90): Package Family Name match before '!'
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

    // Tier 3 (80): Executable path / stem in PrimaryId (e.g. `{GUID}/Vendor/App/App.exe`)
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

    // Tier 4 (75 / 65): General token, compact-prefix & alias match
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

/// Combines Layer 1 (`wpndatabase.db` badges), Layer 2 (window title unread prefixes), and Layer 3
/// (live session toast counts) per Dock group. When an app leaves an older `wpndatabase.db` badge
/// and later sends newer toasts (>5s after the badge timestamp) without updating the badge row,
/// those newer toasts increment the badge cleanly without double-counting co-occurring updates.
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

#[cfg_attr(not(test), allow(dead_code))]
pub fn compute_dock_group_badges(
    groups: &[DockAppGroup],
    wpn_badges: &[AppWpnBadge],
    live_toast_unread: &HashMap<String, Vec<(i64, i64)>>,
    acknowledged_stale_badges: &HashMap<String, (i64, i64, Option<u32>, bool)>,
) -> HashMap<String, (u32, bool)> {
    compute_dock_group_badges_with_muted(
        groups,
        wpn_badges,
        live_toast_unread,
        acknowledged_stale_badges,
        &[],
    )
}

pub fn compute_dock_group_badges_with_muted(
    groups: &[DockAppGroup],
    wpn_badges: &[AppWpnBadge],
    live_toast_unread: &HashMap<String, Vec<(i64, i64)>>,
    acknowledged_stale_badges: &HashMap<String, (i64, i64, Option<u32>, bool)>,
    muted_apps: &[String],
) -> HashMap<String, (u32, bool)> {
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
        let final_dot = final_count == 0 && (wpn_dot || title_dot);
        if final_count > 0 || final_dot {
            out.insert(g.group_key.clone(), (final_count, final_dot));
        }
    }
    out
}

/// Resolves live per-app presence statuses (such as Microsoft Teams Available / InMeeting /
/// Away / DoNotDisturb) for Dock groups, refining active Teams camera/mic usage to `InMeeting`.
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

    fn mk_win(hwnd: isize, proc_name: &str, title: &str, active: bool) -> AppWindowEntry {
        AppWindowEntry {
            hwnd,
            title: title.into(),
            process_name: proc_name.into(),
            executable_path: format!("C:\\Apps\\{proc_name}.exe"),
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

    #[test]
    fn clicking_active_window_never_changes_dock_group_order() {
        let pinned: Vec<PinnedShortcut> = Vec::new();
        let mut running_order = Vec::new();
        let mut win_order = Vec::new();

        // Initial launch order: Chrome (2 windows), Notepad, Spotify
        let scan1 = vec![
            mk_win(101, "chrome", "Chrome Tab 1", true),
            mk_win(102, "chrome", "Chrome Tab 2", false),
            mk_win(201, "notepad", "Notlar.txt", false),
            mk_win(301, "spotify", "Spotify", false),
        ];
        update_stable_orders(&scan1, &pinned, &mut running_order, &mut win_order);
        let g1 = build_dock_groups_ordered(&pinned, &scan1, None, &running_order, &win_order);
        let keys1: Vec<&str> = g1.iter().map(|g| g.group_key.as_str()).collect();
        assert_eq!(keys1, vec!["chrome", "notepad", "spotify"]);
        assert_eq!(g1[0].windows.iter().map(|w| w.hwnd).collect::<Vec<_>>(), vec![101, 102]);

        // User clicks Spotify -> Win32 EnumWindows puts Spotify FIRST in Z-order!
        let scan2 = vec![
            mk_win(301, "spotify", "Spotify", true),
            mk_win(102, "chrome", "Chrome Tab 2", false),
            mk_win(101, "chrome", "Chrome Tab 1", false),
            mk_win(201, "notepad", "Notlar.txt", false),
        ];
        update_stable_orders(&scan2, &pinned, &mut running_order, &mut win_order);
        let g2 = build_dock_groups_ordered(&pinned, &scan2, None, &running_order, &win_order);
        let keys2: Vec<&str> = g2.iter().map(|g| g.group_key.as_str()).collect();
        // Order MUST NOT jump!
        assert_eq!(keys2, vec!["chrome", "notepad", "spotify"]);
        assert!(g2[2].has_active);
        // Even Chrome's internal window cards keep their original stable order!
        assert_eq!(g2[0].windows.iter().map(|w| w.hwnd).collect::<Vec<_>>(), vec![101, 102]);
    }

    #[test]
    fn manual_reorder_running_group_preserves_exact_position() {
        let pinned: Vec<PinnedShortcut> = Vec::new();
        let mut running_order = Vec::new();
        let mut win_order = Vec::new();

        let scan1 = vec![
            mk_win(101, "chrome", "Chrome", true),
            mk_win(201, "notepad", "Notlar", false),
            mk_win(301, "spotify", "Spotify", false),
        ];
        update_stable_orders(&scan1, &pinned, &mut running_order, &mut win_order);
        assert!(reorder_running_group(&mut running_order, "spotify", 0));

        // Now user clicks Notepad (Z-order puts Notepad first) -> manual order must hold!
        let scan2 = vec![
            mk_win(201, "notepad", "Notlar", true),
            mk_win(101, "chrome", "Chrome", false),
            mk_win(301, "spotify", "Spotify", false),
        ];
        update_stable_orders(&scan2, &pinned, &mut running_order, &mut win_order);
        let g = build_dock_groups_ordered(&pinned, &scan2, None, &running_order, &win_order);
        let keys: Vec<&str> = g.iter().map(|x| x.group_key.as_str()).collect();
        assert_eq!(keys, vec!["spotify", "chrome", "notepad"]);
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
    fn dock_badges_resolve_whatsapp_teams_and_general_apps_without_double_counting() {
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
                "discord",
                "Discord",
                r"C:\Users\Test\AppData\Local\Discord\Discord.exe",
                None,
                vec![mk_win(301, "discord", "#general - Discord", false)],
                false,
            ),
            mk_group(
                "antigravity",
                "Antigravity",
                r"C:\Apps\Antigravity.exe",
                None,
                vec![mk_win(401, "antigravity", "ProjectAurora - Antigravity", false)],
                false,
            ),
            mk_group(
                "opera",
                "Opera GX",
                r"C:\Apps\opera.exe",
                None,
                vec![mk_win(501, "opera", "Opera GX", false)],
                false,
            ),
            mk_group(
                "code",
                "VS Code",
                r"C:\Apps\Code.exe",
                None,
                vec![mk_win(601, "code", "Visual Studio Code", false)],
                false,
            ),
            mk_group(
                "slack",
                "Slack",
                r"C:\Apps\slack.exe",
                None,
                vec![mk_win(701, "slack", "• Engineering - Slack", false)],
                false,
            ),
            mk_group(
                "telegram",
                "Telegram",
                r"C:\Apps\Telegram.exe",
                None,
                vec![],
                false,
            ),
            mk_group(
                "mymail",
                "MyMail",
                r"C:\Program Files\Vendor\MyMail\MyMail.exe",
                None,
                vec![],
                false,
            ),
        ];

        let badge_ft = 1_000_000_000_000i64;
        let wpn_badges = vec![AppWpnBadge {
            row_id: 16524,
            primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
            count: Some(2),
            is_dot: false,
            arrival_ft: badge_ft,
            boot_id: 100,
        }];

        let mut live_toast_unread: HashMap<String, Vec<(i64, i64)>> = HashMap::new();
        live_toast_unread.insert("msteams_8wekyb3d8bbwe!msteams".into(), vec![(101, badge_ft)]);
        live_toast_unread.insert(
            "com.squirrel.discord.discord".into(),
            vec![(201, badge_ft), (202, badge_ft + 10_000_000)],
        );
        live_toast_unread.insert("electron.app.antigravity".into(), vec![(301, badge_ft)]);
        live_toast_unread.insert(
            "operasoftware.operagxwebbrowser.1772755530".into(),
            vec![(401, badge_ft)],
        );
        live_toast_unread.insert("microsoft.visualstudiocode".into(), vec![(501, badge_ft)]);
        live_toast_unread.insert(
            "telegram.telegramdesktop".into(),
            vec![(601, badge_ft), (602, badge_ft + 1), (603, badge_ft + 2)],
        );
        live_toast_unread.insert(
            "{6d809377-6af0-444b-8957-a377f02200e}/vendor/mymail/mymail.exe".into(),
            vec![(701, badge_ft)],
        );
        // System noise must never match any Dock group
        live_toast_unread.insert("windows.systemtoast.windowstip".into(), vec![(801, badge_ft)]);
        live_toast_unread.insert("notifyicongeneratedaumid_12345".into(), vec![(802, badge_ft)]);

        let ack_empty = HashMap::new();
        let badges = compute_dock_group_badges(&groups, &wpn_badges, &live_toast_unread, &ack_empty);
        assert_eq!(badges.get("whatsapp"), Some(&(2, false)));
        // Teams has title=3 AND toast=1 -> max(3, 1) == 3 (no double-counting!)
        assert_eq!(badges.get("ms-teams"), Some(&(3, false)));
        assert_eq!(badges.get("discord"), Some(&(2, false)));
        assert_eq!(badges.get("antigravity"), Some(&(1, false)));
        assert_eq!(badges.get("opera"), Some(&(1, false)));
        assert_eq!(badges.get("code"), Some(&(1, false)));
        assert_eq!(badges.get("slack"), Some(&(0, true)));
        assert_eq!(badges.get("telegram"), Some(&(3, false)));
        assert_eq!(badges.get("mymail"), Some(&(1, false)));
        assert_eq!(badges.len(), 9);
    }

    #[test]
    fn active_foreground_group_clears_toast_badge_while_preserving_os_badge() {
        let mut wa_win = mk_win(101, "whatsapp", "WhatsApp", true);
        wa_win.aumid = Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into());
        let groups = vec![
            mk_group(
                "whatsapp",
                "WhatsApp",
                "appsfolder:5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
                Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
                vec![wa_win],
                true,
            ),
            mk_group(
                "discord",
                "Discord",
                r"C:\Apps\Discord.exe",
                None,
                vec![mk_win(201, "discord", "Discord", true)],
                true,
            ),
        ];

        let wpn_badges = vec![AppWpnBadge {
            row_id: 16524,
            primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
            count: Some(2),
            is_dot: false,
            arrival_ft: 1_000_000_000_000,
            boot_id: 200,
        }];
        let mut live_toast_unread: HashMap<String, Vec<(i64, i64)>> = HashMap::new();
        live_toast_unread.insert(
            "com.squirrel.discord.discord".into(),
            vec![(1, 1_000_000_000_000), (2, 1_000_010_000_000)],
        );

        let ack_empty = HashMap::new();
        let badges = compute_dock_group_badges(&groups, &wpn_badges, &live_toast_unread, &ack_empty);
        // Active Discord clears Layer 3 toast count
        assert!(!badges.contains_key("discord"));
        // Active WhatsApp preserves OS-managed Layer 1 wpn_badge until WhatsApp itself clears it
        assert_eq!(badges.get("whatsapp"), Some(&(2, false)));
    }

    #[test]
    fn stale_whatsapp_badge_increments_on_newer_toasts_and_dedups_coincident_badge_updates() {
        let groups = vec![mk_group(
            "whatsapp",
            "WhatsApp",
            "appsfolder:5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
            Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
            vec![],
            false,
        )];

        let yesterday_ft = 134_405_502_073_506_282i64;
        let today_ft_1 = 134_406_187_046_955_492i64;
        let today_ft_2 = today_ft_1 + 120 * 10_000_000;

        let stale_badge = vec![AppWpnBadge {
            row_id: 16524,
            primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
            count: Some(2),
            is_dot: false,
            arrival_ft: yesterday_ft,
            boot_id: 100,
        }];
        let ack_empty = HashMap::new();

        // 1. Stale badge=2 (yesterday) + 1 new toast today -> badge becomes 3!
        let mut toasts = HashMap::new();
        toasts.insert(
            "5319275a.whatsappdesktop_cv1g1gvanyjgm!app".into(),
            vec![(16547, today_ft_1)],
        );
        let b1 = compute_dock_group_badges(&groups, &stale_badge, &toasts, &ack_empty);
        assert_eq!(b1.get("whatsapp"), Some(&(3, false)));

        // 2. Second new toast arrives while badge row is still stale=2 -> badge becomes 4!
        toasts
            .get_mut("5319275a.whatsappdesktop_cv1g1gvanyjgm!app")
            .unwrap()
            .push((16547, today_ft_2));
        let b2 = compute_dock_group_badges(&groups, &stale_badge, &toasts, &ack_empty);
        assert_eq!(b2.get("whatsapp"), Some(&(4, false)));

        // 3. WhatsApp finally updates its own badge row to 4 at today_ft_2 -> stays 4 (NO double-counting!)
        let updated_badge = vec![AppWpnBadge {
            row_id: 16550,
            primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
            count: Some(4),
            is_dot: false,
            arrival_ft: today_ft_2,
            boot_id: 200,
        }];
        let b3 = compute_dock_group_badges(&groups, &updated_badge, &toasts, &ack_empty);
        assert_eq!(b3.get("whatsapp"), Some(&(4, false)));

        // 4. Acknowledged pre-reboot stale badge is hidden; newer badge row immediately reappears
        let mut ack = HashMap::new();
        ack.insert(
            "5319275a.whatsappdesktop_cv1g1gvanyjgm!app".into(),
            (16524, yesterday_ft, Some(2), false),
        );
        let empty_toasts = HashMap::new();
        let b4 = compute_dock_group_badges(&groups, &stale_badge, &empty_toasts, &ack);
        assert!(!b4.contains_key("whatsapp"));
        let b5 = compute_dock_group_badges(&groups, &updated_badge, &empty_toasts, &ack);
        assert_eq!(b5.get("whatsapp"), Some(&(4, false)));
    }

    #[test]
    fn compute_dock_group_badges_with_muted_suppresses_muted_apps_only() {
        let groups = vec![
            mk_group(
                "whatsapp",
                "WhatsApp",
                r"C:\Apps\WhatsApp.exe",
                Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
                vec![],
                false,
            ),
            mk_group(
                "discord",
                "Discord",
                r"C:\Apps\Discord.exe",
                None,
                vec![mk_win(101, "discord", "General - Discord", false)],
                false,
            ),
        ];
        let badges = vec![
            AppWpnBadge {
                row_id: 1,
                primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                count: Some(3),
                is_dot: false,
                arrival_ft: 1000,
                boot_id: 1,
            },
            AppWpnBadge {
                row_id: 2,
                primary_id: "com.squirrel.discord.discord".into(),
                count: Some(5),
                is_dot: false,
                arrival_ft: 1000,
                boot_id: 1,
            },
        ];
        let mut toasts = HashMap::new();
        toasts.insert("5319275a.whatsappdesktop_cv1g1gvanyjgm!app".into(), vec![(10, 2000)]);
        let ack = HashMap::new();
        let muted = vec!["whatsapp".to_string()];

        let res = compute_dock_group_badges_with_muted(&groups, &badges, &toasts, &ack, &muted);
        assert!(!res.contains_key("whatsapp"), "muted app badge must be suppressed");
        assert_eq!(res.get("discord"), Some(&(5, false)));
    }

    #[test]
    fn teams_badges_match_new_classic_hidden_tray_and_avoid_teamviewer_collision() {
        // 1. Canonical key unifies New Teams, Classic Teams, and localized/work-or-school pins
        assert_eq!(
            normalize_group_key("appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams", "Microsoft Teams"),
            "ms-teams"
        );
        assert_eq!(
            normalize_group_key(
                "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
                "Microsoft Teams (work or school)"
            ),
            "ms-teams"
        );
        assert_eq!(
            normalize_group_key(r"C:\Users\Test\AppData\Local\Microsoft\Teams\current\Teams.exe", ""),
            "ms-teams"
        );

        // 2. Pinned Teams hidden in tray (0 open windows) alongside TeamViewer must route all Teams IDs only to ms-teams
        let groups = vec![
            mk_group(
                "ms-teams",
                "Microsoft Teams",
                "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
                Some("MSTeams_8wekyb3d8bbwe!MSTeams"),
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

        for pid in [
            "MSTeams_8wekyb3d8bbwe!MSTeams",
            "MSTeams_8wekyb3d8bbwe!MSTeamsRemoteModuleContainer",
            "com.squirrel.Teams.Teams",
        ] {
            assert_eq!(
                resolve_best_group_key_for_primary_id(&groups, pid),
                Some("ms-teams"),
                "PrimaryId {pid} must resolve to ms-teams"
            );
            assert_eq!(
                match_primary_id_to_group(&groups[1], pid),
                0,
                "TeamViewer must not match Teams PrimaryId {pid}"
            );
        }

        // 3. Live Teams badge updates (count=2) while hidden in tray (windows=[])
        let badges = vec![AppWpnBadge {
            row_id: -1,
            primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            count: Some(2),
            is_dot: false,
            arrival_ft: 1_000_000_000_000,
            boot_id: 200,
        }];
        let res = compute_dock_group_badges(&groups, &badges, &HashMap::new(), &HashMap::new());
        assert_eq!(res.get("ms-teams"), Some(&(2, false)));
        assert!(!res.contains_key("teamviewer"));

        // 4. Activity dot badge + 2 newer live toasts upgrades dot cleanly to count=2
        let dot_badges = vec![AppWpnBadge {
            row_id: 42,
            primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            count: None,
            is_dot: true,
            arrival_ft: 1_000_000_000_000,
            boot_id: 200,
        }];
        let mut toasts = HashMap::new();
        toasts.insert(
            "msteams_8wekyb3d8bbwe!msteams".into(),
            vec![(1, 1_000_100_000_000), (2, 1_000_200_000_000)],
        );
        let res_dot = compute_dock_group_badges(&groups, &dot_badges, &toasts, &HashMap::new());
        assert_eq!(res_dot.get("ms-teams"), Some(&(2, false)));
    }

    #[test]
    fn windows_settings_pin_never_inherits_unrelated_windows_mail_or_defender_badges() {
        assert_eq!(
            normalize_group_key("ms-settings:", "Windows Ayarları"),
            "settings"
        );
        assert_eq!(
            normalize_group_key("SystemSettings.exe", "Ayarlar"),
            "settings"
        );

        let groups = vec![
            mk_group(
                "settings",
                "Windows Ayarları",
                "ms-settings:",
                None,
                vec![],
                false,
            ),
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
                vec![],
                false,
            ),
        ];

        assert_eq!(
            match_primary_id_to_group(
                &groups[0],
                "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.mail"
            ),
            0
        );
        assert_eq!(
            match_primary_id_to_group(&groups[0], "Windows.Defender.SecurityCenter"),
            0
        );

        let badges = vec![
            AppWpnBadge {
                row_id: 71589,
                primary_id: "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.mail".into(),
                count: Some(1),
                is_dot: false,
                arrival_ft: 1_000_000,
                boot_id: 100,
            },
            AppWpnBadge {
                row_id: 71590,
                primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                count: Some(3),
                is_dot: false,
                arrival_ft: 2_000_000,
                boot_id: 200,
            },
            AppWpnBadge {
                row_id: -1,
                primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
                count: Some(2),
                is_dot: false,
                arrival_ft: 2_000_000,
                boot_id: 200,
            },
        ];

        let mut live_toasts = HashMap::new();
        live_toasts.insert(
            "windows.defender.securitycenter".into(),
            vec![(699960, 2_000_000)],
        );

        let res = compute_dock_group_badges(&groups, &badges, &live_toasts, &HashMap::new());
        assert!(!res.contains_key("settings"), "settings must not inherit unrelated Windows badges");
        assert_eq!(res.get("whatsapp"), Some(&(3, false)));
        assert_eq!(res.get("ms-teams"), Some(&(2, false)));
    }

    #[test]
    fn compute_dock_group_presences_maps_teams_refines_meeting_via_privacy_and_ignores_closed_wpn() {
        let groups = vec![
            mk_group(
                "ms-teams",
                "Microsoft Teams",
                "appsfolder:MSTeams_8wekyb3d8bbwe!MSTeams",
                Some("MSTeams_8wekyb3d8bbwe!MSTeams"),
                vec![],
                false,
            ),
            mk_group(
                "whatsapp",
                "WhatsApp",
                "appsfolder:5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
                Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"),
                vec![],
                false,
            ),
            mk_group(
                "discord",
                "Discord",
                r"C:\Apps\Discord.exe",
                None,
                vec![mk_win(101, "discord", "Discord", false)],
                false,
            ),
        ];

        let presences = vec![
            AppWpnPresence {
                primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
                status: AppPresenceStatus::Available,
                boot_id: 200,
                from_live_watcher: true,
            },
            // Closed app with non-live WPN badge -> must be ignored
            AppWpnPresence {
                primary_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                status: AppPresenceStatus::Away,
                boot_id: 200,
                from_live_watcher: false,
            },
            // Open app with non-live WPN badge -> allowed
            AppWpnPresence {
                primary_id: "com.squirrel.Discord.Discord".into(),
                status: AppPresenceStatus::Busy,
                boot_id: 200,
                from_live_watcher: false,
            },
        ];

        // 1. Live Teams presence stays Available when mic/cam idle; closed WhatsApp ignored
        let idle_priv = PrivacySnapshot::default();
        let res_idle = compute_dock_group_presences(&groups, &presences, &idle_priv);
        assert_eq!(res_idle.get("ms-teams"), Some(&AppPresenceStatus::Available));
        assert!(!res_idle.contains_key("whatsapp"));
        assert_eq!(res_idle.get("discord"), Some(&AppPresenceStatus::Busy));

        // 2. When Teams uses mic/camera, Available refines to InMeeting
        let meeting_priv = PrivacySnapshot {
            camera_active: false,
            mic_active: true,
            camera_apps: Vec::new(),
            mic_apps: vec!["MSTeams".into()],
            mic_privacy_blocked: false,
        };
        let res_meet = compute_dock_group_presences(&groups, &presences, &meeting_priv);
        assert_eq!(res_meet.get("ms-teams"), Some(&AppPresenceStatus::InMeeting));

        // 3. Presenting is preserved even when mic is active
        let presenting = vec![AppWpnPresence {
            primary_id: "MSTeams_8wekyb3d8bbwe!MSTeams".into(),
            status: AppPresenceStatus::Presenting,
            boot_id: 200,
            from_live_watcher: true,
        }];
        let res_pres = compute_dock_group_presences(&groups, &presenting, &meeting_priv);
        assert_eq!(res_pres.get("ms-teams"), Some(&AppPresenceStatus::Presenting));
    }
}
