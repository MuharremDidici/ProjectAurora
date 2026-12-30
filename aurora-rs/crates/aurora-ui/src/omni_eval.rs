//! Pure OmniSearch query evaluator (`aurora_core::calc` smart cards, Turkish fuzzy frecency
//! ranking, Dock pin matching, and strict `RunOmniCommand` vs `LaunchApp` isolation).

use aurora_core::{
    fuzzy_match_score, omni_app_frecency_key, parse_omni_query_with_context, score_omni_app_match,
    InstalledAppEntry, OmniParsedResult, OmniQueryKind,
};
use aurora_render::IconKind;

use crate::actions::UiAction;
use crate::omni::{OmniQueryEvaluation, OmniResultItem, OmniTab};
use crate::omni_commands::icon_for_omni_command;
use crate::snapshot::ShellViewModel;

/// Evaluates `raw_query` under `active_tab` deterministically against `vm`.
pub(crate) fn evaluate_omni_query(
    raw_query: &str,
    active_tab: OmniTab,
    vm: &ShellViewModel,
    unix_secs: u64,
) -> OmniQueryEvaluation {
    let query = raw_query.trim();
    let smart_card = parse_omni_query_with_context(query, &vm.currency_rates, unix_secs);
    let smart_action = smart_card.as_ref().map(action_for_smart_card);

    let mut items = Vec::new();
    let include_apps = matches!(active_tab, OmniTab::All | OmniTab::Apps);
    let include_windows = matches!(active_tab, OmniTab::All | OmniTab::Windows);
    let include_files = matches!(active_tab, OmniTab::All | OmniTab::Files);
    let include_cmds = matches!(active_tab, OmniTab::All | OmniTab::Commands);

    if include_apps {
        for (idx, app) in vm.installed_apps.iter().enumerate() {
            let fkey = omni_app_frecency_key(&app.name, &app.launch_path);
            let frec = vm
                .omni_frecency
                .get(&fkey)
                .copied()
                .unwrap_or(0)
                .max(vm.omni_frecency.get(&app.id).copied().unwrap_or(0));
            if let Some(raw_score) =
                score_omni_app_match(query, &app.name, &app.keywords, &app.category, frec)
            {
                let lp_low = app.launch_path.trim().to_ascii_lowercase();
                let is_uwp =
                    app.kind.eq_ignore_ascii_case("uwp") || lp_low.starts_with("appsfolder:");
                let trimmed_path = app.launch_path.trim();
                let is_pinned = is_installed_app_pinned(vm, app);
                let (badge, icon) = if app.kind.eq_ignore_ascii_case("setting") {
                    ("AYAR", IconKind::Settings)
                } else if app.kind.eq_ignore_ascii_case("tool") {
                    ("ARAÇ", IconKind::Bolt)
                } else {
                    ("UYGULAMA", IconKind::Grid)
                };
                let score = if query.is_empty() {
                    (if is_pinned { 120 } else { 0 })
                        + (frec.min(100) as i32) * 6
                        + (200 - idx as i32).max(0)
                } else {
                    let boost = if badge == "UYGULAMA" { 140 } else { 90 };
                    raw_score + boost + if is_pinned { 30 } else { 0 }
                };
                let pin_action = (!trimmed_path.is_empty()).then(|| {
                    let toggle = UiAction::TogglePinInstalledApp {
                        display_name: app.name.clone(),
                        launch_path: if is_uwp {
                            String::new()
                        } else {
                            app.launch_path.clone()
                        },
                        aumid: is_uwp.then(|| app.launch_path.clone()),
                        pin: !is_pinned,
                    };
                    (is_pinned, toggle)
                });
                items.push(OmniResultItem {
                    id: format!("app:{}", app.id),
                    title: app.name.clone(),
                    subtitle: app.category.clone(),
                    badge,
                    icon,
                    icon_key: Some(app.id.clone()),
                    score,
                    action: UiAction::LaunchApp {
                        path: if is_uwp {
                            String::new()
                        } else {
                            app.launch_path.clone()
                        },
                        arguments: String::new(),
                        aumid: is_uwp.then(|| app.launch_path.clone()),
                    },
                    pin_action,
                });
            }
        }
    }

    if include_windows {
        for app in &vm.dock_apps {
            for win in &app.group.windows {
                let hay = format!("{} {}", win.title, app.group.display_name);
                if let Some(score) = fuzzy_match_score(query, &hay, 10) {
                    items.push(OmniResultItem {
                        id: format!("win:{}", win.hwnd),
                        title: if win.title.is_empty() {
                            app.group.display_name.clone()
                        } else {
                            win.title.clone()
                        },
                        subtitle: format!("Açık Pencere · {}", app.group.display_name),
                        badge: "PENCERE",
                        icon: IconKind::Layers,
                        icon_key: Some(app.icon_key.clone()),
                        score: score + 40,
                        action: UiAction::FocusWindow { hwnd: win.hwnd },
                        pin_action: Some((
                            app.group.is_pinned,
                            UiAction::TogglePinApp {
                                group_key: app.group.group_key.clone(),
                                pin: !app.group.is_pinned,
                            },
                        )),
                    });
                }
            }
        }
    }

    if include_files {
        for file in &vm.omni_files {
            let hay = format!("{} {}", file.name, file.parent_label);
            if let Some(score) = fuzzy_match_score(query, &hay, 0) {
                items.push(OmniResultItem {
                    id: format!("file:{}", file.path),
                    title: file.name.clone(),
                    subtitle: file.parent_label.clone(),
                    badge: "DOSYA",
                    icon: IconKind::Folder,
                    icon_key: None,
                    score,
                    action: UiAction::OpenLocalPath {
                        path: file.path.clone(),
                        reveal_parent: false,
                    },
                    pin_action: None,
                });
            }
        }
    }

    if include_cmds {
        let cmd_query = query.strip_prefix('>').map(str::trim).unwrap_or(query);
        let default_cmds;
        let cmds = if vm.omni_commands.is_empty() {
            default_cmds = ShellViewModel::default_omni_commands();
            default_cmds.as_slice()
        } else {
            vm.omni_commands.as_slice()
        };
        for cmd in cmds {
            let hay = format!(
                "{} {} {} {}",
                cmd.title, cmd.subtitle, cmd.command, cmd.shortcut_hint
            );
            if let Some(score) = fuzzy_match_score(cmd_query, &hay, 5) {
                let boost = if query.starts_with('>') { 600 } else { 0 };
                items.push(OmniResultItem {
                    id: format!("cmd:{}", cmd.command),
                    title: cmd.title.clone(),
                    subtitle: cmd.subtitle.clone(),
                    badge: "KOMUT",
                    icon: icon_for_omni_command(&cmd.command),
                    icon_key: None,
                    score: score + boost,
                    action: UiAction::RunOmniCommand {
                        command: cmd.command.clone(),
                    },
                    pin_action: None,
                });
            }
        }
    }

    if active_tab == OmniTab::All && query.is_empty() {
        let take_cat = |badge: &str, lim: usize, src: &[OmniResultItem]| {
            src.iter()
                .filter(|i| i.badge == badge)
                .take(lim)
                .cloned()
                .collect::<Vec<_>>()
        };
        items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
        let mut mixed: Vec<OmniResultItem> = items
            .iter()
            .filter(|i| {
                i.badge == "UYGULAMA"
                    || ((i.badge == "AYAR" || i.badge == "ARAÇ")
                        && i.pin_action.as_ref().is_some_and(|(pinned, _)| *pinned))
            })
            .take(10)
            .cloned()
            .collect();
        mixed.extend(take_cat("PENCERE", 6, &items));
        mixed.extend(take_cat("DOSYA", 6, &items));
        mixed.extend(take_cat("KOMUT", 8, &items));
        items = mixed;
    } else {
        items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    }
    items.truncate(48);

    OmniQueryEvaluation {
        smart_card,
        smart_action,
        items,
    }
}

fn strip_appsfolder_prefix(s: &str) -> &str {
    let trimmed = s.trim();
    if trimmed.len() >= 11 && trimmed[..11].eq_ignore_ascii_case("appsfolder:") {
        trimmed[11..].trim()
    } else {
        trimmed
    }
}

fn exe_file_stem_lower(path: &str) -> Option<String> {
    let p = strip_appsfolder_prefix(path).replace('/', "\\");
    let fname = p.rsplit('\\').next()?;
    fname
        .to_ascii_lowercase()
        .ends_with(".exe")
        .then(|| fname[..fname.len() - 4].to_ascii_lowercase())
        .filter(|s| !s.is_empty())
}

fn is_installed_app_pinned(vm: &ShellViewModel, app: &InstalledAppEntry) -> bool {
    let is_uwp = app.kind.eq_ignore_ascii_case("uwp");
    let app_raw = strip_appsfolder_prefix(&app.launch_path);
    let app_norm = app_raw.replace('/', "\\");
    let app_stem = exe_file_stem_lower(&app.launch_path);
    let app_name = app.name.trim();
    vm.dock_apps.iter().filter(|a| a.group.is_pinned).any(|a| {
        let g = &a.group;
        if is_uwp
            && !app_raw.is_empty()
            && (g
                .aumid
                .as_deref()
                .is_some_and(|au| strip_appsfolder_prefix(au).eq_ignore_ascii_case(app_raw))
                || strip_appsfolder_prefix(&g.executable_path).eq_ignore_ascii_case(app_raw))
        {
            return true;
        }
        let g_norm = g.executable_path.trim().replace('/', "\\");
        if !app_norm.is_empty() && !g_norm.is_empty() && app_norm.eq_ignore_ascii_case(&g_norm) {
            return true;
        }
        if let (Some(ref a_st), Some(ref g_st)) =
            (&app_stem, exe_file_stem_lower(&g.executable_path))
        {
            if a_st == g_st {
                return true;
            }
        }
        !app_name.is_empty() && app_name.eq_ignore_ascii_case(g.display_name.trim())
    })
}

/// Maps a parsed `aurora_core::calc` smart card strictly to its isolated [`UiAction`].
/// QuickCommands ALWAYS map to [`UiAction::RunOmniCommand`] and NEVER [`UiAction::LaunchApp`].
pub fn action_for_smart_card(parsed: &OmniParsedResult) -> UiAction {
    match parsed.kind {
        OmniQueryKind::QuickCommand => UiAction::RunOmniCommand {
            command: parsed.primary_value.clone(),
        },
        OmniQueryKind::WebShortcut => UiAction::OpenSafeWebUrl {
            url: parsed.primary_value.clone(),
        },
        OmniQueryKind::Math
        | OmniQueryKind::Percentage
        | OmniQueryKind::Unit
        | OmniQueryKind::Currency
        | OmniQueryKind::Timezone => UiAction::CopyTextToClipboard {
            text: parsed.primary_value.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::OmniFileEntry;

    fn app(id: &str, name: &str, lp: &str, kw: &str, cat: &str, kind: &str) -> InstalledAppEntry {
        InstalledAppEntry {
            id: id.into(),
            name: name.into(),
            launch_path: lp.into(),
            keywords: kw.into(),
            category: cat.into(),
            kind: kind.into(),
            icon_base64: None,
        }
    }

    #[test]
    fn omni_eval_ranks_apps_like_windows_search_and_respects_frecency() {
        let mut vm = ShellViewModel {
            installed_apps: vec![
                app("a1", "7-Zip", r"C:\7z\7zFM.exe", "7z", "Araçlar", "app"),
                app(
                    "a2",
                    "Google Chrome",
                    "appsfolder:Chrome",
                    "chrome",
                    "İnternet",
                    "uwp",
                ),
                app(
                    "a3",
                    "Discord",
                    "appsfolder:com.squirrel.Discord.Discord",
                    "discord",
                    "İletişim",
                    "uwp",
                ),
                app(
                    "a4",
                    "Android Studio",
                    r"C:\AS\studio64.exe",
                    "studio64",
                    "Geliştirme",
                    "app",
                ),
                app(
                    "a5",
                    "Hesap Makinesi",
                    "calc.exe",
                    "calculator calc matematik",
                    "Araçlar",
                    "app",
                ),
            ],
            omni_files: vec![OmniFileEntry {
                name: "chrome_notes.txt".into(),
                path: r"C:\Users\u\chrome_notes.txt".into(),
                parent_label: "Belgeler".into(),
                ext_badge: "TXT".into(),
            }],
            ..Default::default()
        };

        // "chrome" puts Google Chrome #1 ahead of matching files
        let chrome_res = evaluate_omni_query("chrome", OmniTab::All, &vm, 0);
        assert_eq!(
            chrome_res.items.first().map(|i| i.title.as_str()),
            Some("Google Chrome")
        );

        // "dis" matches Discord and rejects Android Studio
        let dis_res = evaluate_omni_query("dis", OmniTab::Apps, &vm, 0);
        assert_eq!(dis_res.items.len(), 1);
        assert_eq!(dis_res.items[0].title, "Discord");

        // Both English "calc" and Turkish "hesap" find Hesap Makinesi
        assert!(evaluate_omni_query("calc", OmniTab::Apps, &vm, 0)
            .items
            .iter()
            .any(|i| i.title == "Hesap Makinesi"));
        assert!(evaluate_omni_query("hesap", OmniTab::Apps, &vm, 0)
            .items
            .iter()
            .any(|i| i.title == "Hesap Makinesi"));

        // Empty query puts high-frecency app ahead of alphabetical "7-Zip"
        vm.omni_frecency.insert(
            omni_app_frecency_key("Discord", "appsfolder:com.squirrel.Discord.Discord"),
            5,
        );
        let empty_res = evaluate_omni_query("", OmniTab::All, &vm, 0);
        assert_eq!(
            empty_res.items.first().map(|i| i.title.as_str()),
            Some("Discord")
        );
    }
}
