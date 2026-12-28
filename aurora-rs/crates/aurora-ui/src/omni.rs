//! Pure Native **OmniSearch** state machine, 5 category tabs, live `aurora_core::calc`
//! smart-card evaluation, Turkish fuzzy frecency ranking, and strict `RunOmniCommand` vs
//! `LaunchApp` isolation.

use aurora_core::{
    fuzzy_match_score, parse_omni_query_with_context, OmniParsedResult, OmniQueryKind,
};
use aurora_render::{IconKind, NodeId};

use crate::actions::UiAction;
use crate::controls::ScrollView;
use crate::ime_input::ImeTextInput;
pub use crate::omni_paint::{render_omnisearch, NODE_OMNI_ESC};
use crate::snapshot::ShellViewModel;

/// The 5 canonical OmniSearch category tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OmniTab {
    #[default]
    All,
    Apps,
    Windows,
    Files,
    Commands,
}

impl OmniTab {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Apps,
        Self::Windows,
        Self::Files,
        Self::Commands,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Apps => 1,
            Self::Windows => 2,
            Self::Files => 3,
            Self::Commands => 4,
        }
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::All => "Tümü",
            Self::Apps => "Uygulamalar",
            Self::Windows => "Pencereler",
            Self::Files => "Dosyalar",
            Self::Commands => "Komutlar",
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub const fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

/// Ranked OmniSearch result row bound strictly to a typed [`UiAction`].
#[derive(Debug, Clone, PartialEq)]
pub struct OmniResultItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub icon: IconKind,
    pub icon_key: Option<String>,
    pub score: i32,
    pub action: UiAction,
}

/// Evaluated OmniSearch query results (optional live smart card + ranked rows).
#[derive(Debug, Clone, Default)]
pub struct OmniQueryEvaluation {
    pub smart_card: Option<OmniParsedResult>,
    pub smart_action: Option<UiAction>,
    pub items: Vec<OmniResultItem>,
}

/// Interactive state for the Pure Native OmniSearch modal.
pub struct OmniSearchState {
    pub open: bool,
    pub input: ImeTextInput,
    pub active_tab: OmniTab,
    pub selected_index: usize,
    pub scroll: ScrollView,
    pub hovered_node: Option<NodeId>,
    pub pressed_node: Option<NodeId>,
    pub last_eval: OmniQueryEvaluation,
}

impl Default for OmniSearchState {
    fn default() -> Self {
        Self::new()
    }
}

impl OmniSearchState {
    pub fn new() -> Self {
        Self {
            open: false,
            input: ImeTextInput::new(
                "Uygulama, dosya, hesaplama (örn. 18% of 4500) veya > komut ara...",
            ),
            active_tab: OmniTab::All,
            selected_index: 0,
            scroll: ScrollView::default(),
            hovered_node: None,
            pressed_node: None,
            last_eval: OmniQueryEvaluation::default(),
        }
    }

    pub fn open_fresh(&mut self) {
        self.open = true;
        self.input.clear();
        self.active_tab = OmniTab::All;
        self.selected_index = 0;
        self.scroll.offset_dip = 0.0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.input.on_ime_end();
    }

    pub fn set_tab(&mut self, tab: OmniTab) {
        self.active_tab = tab;
        self.selected_index = 0;
        self.scroll.offset_dip = 0.0;
    }

    /// Evaluates the current input text + active tab deterministically against `vm`.
    pub fn evaluate(&mut self, vm: &ShellViewModel, unix_secs: u64) -> &OmniQueryEvaluation {
        let query = self.input.text.trim();
        let smart_card = parse_omni_query_with_context(query, &vm.currency_rates, unix_secs);
        let smart_action = smart_card.as_ref().map(action_for_smart_card);

        let mut items = Vec::new();
        let include_apps = matches!(self.active_tab, OmniTab::All | OmniTab::Apps);
        let include_windows = matches!(self.active_tab, OmniTab::All | OmniTab::Windows);
        let include_files = matches!(self.active_tab, OmniTab::All | OmniTab::Files);
        let include_cmds = matches!(self.active_tab, OmniTab::All | OmniTab::Commands);

        if include_apps {
            for app in &vm.installed_apps {
                let hay = format!("{} {} {}", app.name, app.category, app.keywords);
                let frec = vm.omni_frecency.get(&app.id).copied().unwrap_or(0);
                if let Some(score) = fuzzy_match_score(query, &hay, frec) {
                    let is_uwp = app.kind.eq_ignore_ascii_case("uwp");
                    items.push(OmniResultItem {
                        id: format!("app:{}", app.id),
                        title: app.name.clone(),
                        subtitle: app.category.clone(),
                        badge: "UYGULAMA",
                        icon: IconKind::Grid,
                        icon_key: Some(app.id.clone()),
                        score: score + 40,
                        action: UiAction::LaunchApp {
                            path: if is_uwp {
                                String::new()
                            } else {
                                app.launch_path.clone()
                            },
                            arguments: String::new(),
                            aumid: if is_uwp {
                                Some(app.launch_path.clone())
                            } else {
                                None
                            },
                        },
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
                            score: score + 30,
                            action: UiAction::FocusWindow { hwnd: win.hwnd },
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
                let hay = format!("{} {} {}", cmd.title, cmd.subtitle, cmd.command);
                if let Some(score) = fuzzy_match_score(cmd_query, &hay, 5) {
                    let boost = if query.starts_with('>') { 450 } else { 0 };
                    items.push(OmniResultItem {
                        id: format!("cmd:{}", cmd.command),
                        title: cmd.title.clone(),
                        subtitle: cmd.subtitle.clone(),
                        badge: "KOMUT",
                        icon: IconKind::Bolt,
                        icon_key: None,
                        score: score + boost,
                        action: UiAction::RunOmniCommand {
                            command: cmd.command.clone(),
                        },
                    });
                }
            }
        }

        items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
        items.truncate(24);

        let total = items.len() + usize::from(smart_card.is_some());
        if total == 0 {
            self.selected_index = 0;
        } else {
            self.selected_index = self.selected_index.min(total - 1);
        }

        self.last_eval = OmniQueryEvaluation {
            smart_card,
            smart_action,
            items,
        };
        &self.last_eval
    }

    /// Handles keyboard navigation inside OmniSearch (`Up`/`Down`, `Tab`, `Enter`, `Esc`).
    pub fn handle_key_down(&mut self, vk: u16, ctrl: bool, shift: bool) -> Option<UiAction> {
        self.handle_key(vk, ctrl, shift)
    }

    /// Handles clicking any interactive [`NodeId`] inside OmniSearch (`NODE_OMNI_ESC`, tabs,
    /// smart card, or ranked result rows).
    pub fn handle_node_click(&mut self, nid: NodeId) -> Option<UiAction> {
        if nid == NODE_OMNI_ESC {
            self.close();
            return Some(UiAction::CloseOmniSearch);
        }
        if (4_010..=4_014).contains(&nid.0) {
            if let Some(&tab) = OmniTab::ALL.get((nid.0 - 4_010) as usize) {
                self.set_tab(tab);
            }
            return None;
        }
        if nid.0 == 4_100 {
            return self.last_eval.smart_action.clone();
        }
        if nid.0 >= 4_200 {
            return self
                .last_eval
                .items
                .get((nid.0 - 4_200) as usize)
                .map(|i| i.action.clone());
        }
        None
    }

    /// Handles keyboard navigation inside OmniSearch (`Up`/`Down`, `Tab`, `Enter`, `Esc`).
    pub fn handle_key(&mut self, vk: u16, ctrl: bool, shift: bool) -> Option<UiAction> {
        const VK_TAB: u16 = 0x09;
        const VK_RETURN: u16 = 0x0D;
        const VK_ESCAPE: u16 = 0x1B;
        const VK_UP: u16 = 0x26;
        const VK_DOWN: u16 = 0x28;

        match vk {
            VK_ESCAPE => {
                self.close();
                return Some(UiAction::CloseOmniSearch);
            }
            VK_TAB => {
                self.active_tab = if shift {
                    self.active_tab.prev()
                } else {
                    self.active_tab.next()
                };
                self.selected_index = 0;
                return None;
            }
            VK_DOWN => {
                let total = self.total_selectable();
                if total > 0 {
                    self.selected_index = (self.selected_index + 1) % total;
                }
                return None;
            }
            VK_UP => {
                let total = self.total_selectable();
                if total > 0 {
                    self.selected_index = if self.selected_index == 0 {
                        total - 1
                    } else {
                        self.selected_index - 1
                    };
                }
                return None;
            }
            VK_RETURN => return self.activate_selected(),
            _ => {}
        }
        let _ = self.input.on_key_down(vk, ctrl, shift);
        None
    }

    pub fn total_selectable(&self) -> usize {
        self.last_eval.items.len() + usize::from(self.last_eval.smart_card.is_some())
    }

    /// Returns the strictly typed [`UiAction`] for the currently highlighted result or smart card.
    pub fn activate_selected(&self) -> Option<UiAction> {
        let has_smart = self.last_eval.smart_card.is_some();
        if has_smart && self.selected_index == 0 {
            return self.last_eval.smart_action.clone();
        }
        let item_idx = if has_smart {
            self.selected_index.saturating_sub(1)
        } else {
            self.selected_index
        };
        self.last_eval.items.get(item_idx).map(|i| i.action.clone())
    }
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
    use aurora_core::InstalledAppEntry;

    fn demo_vm() -> ShellViewModel {
        ShellViewModel {
            installed_apps: vec![
                InstalledAppEntry {
                    id: "ayarlar".into(),
                    name: "Güç ve Pil Ayarları".into(),
                    launch_path: "ms-settings:powersleep".into(),
                    category: "Sistem".into(),
                    keywords: "guc pil enerji".into(),
                    kind: "app".into(),
                    icon_base64: None,
                },
                InstalledAppEntry {
                    id: "vscode".into(),
                    name: "Visual Studio Code".into(),
                    launch_path: r"C:\Apps\Code.exe".into(),
                    category: "Geliştirme".into(),
                    keywords: "kod editor".into(),
                    kind: "app".into(),
                    icon_base64: None,
                },
            ],
            omni_commands: ShellViewModel::default_omni_commands(),
            ..Default::default()
        }
    }

    #[test]
    fn omnisearch_evaluates_math_turkish_fuzzy_and_strictly_isolates_commands_from_launch_app() {
        let vm = demo_vm();
        let mut omni = OmniSearchState::new();
        omni.open_fresh();

        omni.input.set_text("18% of 4500");
        let eval = omni.evaluate(&vm, 0);
        assert_eq!(
            eval.smart_card.as_ref().map(|s| s.primary_value.as_str()),
            Some("810")
        );
        assert_eq!(
            omni.activate_selected(),
            Some(UiAction::CopyTextToClipboard { text: "810".into() })
        );

        omni.input.set_text("> lock");
        let _ = omni.evaluate(&vm, 0);
        assert_eq!(
            omni.activate_selected(),
            Some(UiAction::RunOmniCommand {
                command: "aurora:lock".into()
            })
        );

        omni.input.set_text("odak");
        omni.set_tab(OmniTab::Commands);
        let cmd_eval = omni.evaluate(&vm, 0);
        assert!(!cmd_eval.items.is_empty());
        for item in &cmd_eval.items {
            assert!(matches!(item.action, UiAction::RunOmniCommand { .. }));
        }

        omni.input.set_text("guc");
        omni.set_tab(OmniTab::Apps);
        let app_eval = omni.evaluate(&vm, 0);
        assert_eq!(app_eval.items.len(), 1);
        assert!(matches!(
            app_eval.items[0].action,
            UiAction::LaunchApp { .. }
        ));
    }

    #[test]
    fn omnisearch_esc_key_and_esc_pill_click_both_close_cleanly() {
        let mut omni = OmniSearchState::new();
        omni.open_fresh();
        assert!(omni.open);
        assert_eq!(
            omni.handle_key_down(0x1B, false, false),
            Some(UiAction::CloseOmniSearch)
        );
        assert!(!omni.open);

        omni.open_fresh();
        assert!(omni.open);
        assert_eq!(
            omni.handle_node_click(NODE_OMNI_ESC),
            Some(UiAction::CloseOmniSearch)
        );
        assert!(!omni.open);
    }
}
