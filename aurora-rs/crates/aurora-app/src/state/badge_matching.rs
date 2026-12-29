//! Windows WPN `PrimaryId` / AUMID matching, Edge & Teams canonical aliasing,
//! system-noise filtering, and muted-application matching for Dock unread badges.

use std::path::Path;

use aurora_core::DockAppGroup;

use super::grouping::{canonical_app_key, extract_appsfolder_aumid, normalize_group_key};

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
        "msedge" | "microsoftedge" | "edge" | "msedgebeta" | "msedgedev" | "msedgecanary" => {
            out.push("msedge".into());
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

fn strip_appsfolder_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 11 && trimmed[..11].eq_ignore_ascii_case("appsfolder:") {
        trimmed[11..].trim()
    } else {
        trimmed
    }
}

fn is_edge_helper_primary_id(pid_low: &str) -> bool {
    pid_low.contains("devtoolsclient") || pid_low.contains("gameassist")
}

fn is_edge_browser_primary_id(pid_low: &str) -> bool {
    if is_edge_helper_primary_id(pid_low) {
        return false;
    }
    pid_low == "msedge"
        || pid_low.starts_with("msedge.")
        || pid_low == "microsoft.microsoftedge"
        || pid_low.starts_with("microsoft.microsoftedge.")
        || pid_low.starts_with("microsoft.microsoftedge_")
}

fn is_edge_dock_group(g: &DockAppGroup) -> bool {
    let gk = g.group_key.trim().to_ascii_lowercase();
    if matches!(gk.as_str(), "msedge" | "microsoft edge" | "edge") {
        return true;
    }
    if normalize_group_key(&g.executable_path, "") == "msedge" {
        return true;
    }
    if g.windows
        .iter()
        .any(|w| normalize_group_key(&w.process_name, "") == "msedge")
    {
        return true;
    }
    let exe_aumid = extract_appsfolder_aumid(&g.executable_path);
    g.aumid
        .as_deref()
        .into_iter()
        .chain(exe_aumid.as_deref())
        .chain(g.windows.iter().filter_map(|w| w.aumid.as_deref()))
        .any(|au| is_edge_browser_primary_id(&au.trim().to_ascii_lowercase()))
}

fn group_candidate_keys(g: &DockAppGroup) -> Vec<String> {
    let mut keys = Vec::new();
    push_candidate_aliases(&mut keys, &g.group_key);

    let exe_trim = g.executable_path.trim();
    if let Some(aumid) = extract_appsfolder_aumid(exe_trim) {
        for tok in extract_pid_tokens(&aumid.to_ascii_lowercase()) {
            push_candidate_aliases(&mut keys, &tok);
        }
    } else if !exe_trim.is_empty() && !exe_trim.contains("://") && !exe_trim.ends_with(':') {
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
    let pid_trim = strip_appsfolder_prefix(primary_id);
    if is_system_noise_primary_id(pid_trim) {
        return 0;
    }
    let pid_low = pid_trim.to_ascii_lowercase();
    let exe_aumid = extract_appsfolder_aumid(&g.executable_path);

    let aumids = g
        .aumid
        .as_deref()
        .into_iter()
        .chain(exe_aumid.as_deref())
        .chain(g.windows.iter().filter_map(|w| w.aumid.as_deref()));
    for au in aumids {
        if strip_appsfolder_prefix(au).eq_ignore_ascii_case(&pid_low) {
            return 100;
        }
    }

    if let Some((pid_pfn, _)) = pid_low.split_once('!') {
        if pid_pfn.len() >= 4 {
            let group_aumids = g
                .aumid
                .as_deref()
                .into_iter()
                .chain(exe_aumid.as_deref())
                .chain(g.windows.iter().filter_map(|w| w.aumid.as_deref()));
            for au in group_aumids {
                if let Some((g_pfn, _)) = strip_appsfolder_prefix(au)
                    .to_ascii_lowercase()
                    .split_once('!')
                {
                    if g_pfn == pid_pfn {
                        return 90;
                    }
                }
            }
        }
    }

    if is_edge_helper_primary_id(&pid_low) && is_edge_dock_group(g) {
        return 0;
    }
    if is_edge_browser_primary_id(&pid_low) && is_edge_dock_group(g) {
        return 85;
    }
    let pid_canonical = canonical_app_key(&pid_low);
    if !pid_canonical.is_empty()
        && !GENERIC_MATCH_NOISE.contains(&pid_canonical.as_str())
        && g.group_key.eq_ignore_ascii_case(&pid_canonical)
    {
        return 85;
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
