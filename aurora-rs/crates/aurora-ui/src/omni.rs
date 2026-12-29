//! Pure Native **OmniSearch** state machine, 5 category tabs, live `aurora_core::calc`
//! smart-card evaluation, Turkish fuzzy frecency ranking, and strict `RunOmniCommand` vs
//! `LaunchApp` isolation.

use aurora_core::OmniParsedResult;
use aurora_render::{IconKind, NodeId};

use crate::actions::UiAction;
use crate::controls::ScrollView;
use crate::ime_input::ImeTextInput;
pub use crate::omni_commands::requires_power_confirmation;
pub use crate::omni_eval::action_for_smart_card;
use crate::omni_eval::evaluate_omni_query;
pub use crate::omni_paint::{
    render_omnisearch, NODE_OMNI_CONFIRM_CANCEL, NODE_OMNI_CONFIRM_OK, NODE_OMNI_ESC,
    NODE_OMNI_PIN_BASE,
};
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
    /// Optional `(is_currently_pinned, toggle_action)` for 1-click Dock pinning.
    pub pin_action: Option<(bool, UiAction)>,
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
    /// Armed destructive Power/Session command `(command_id, display_title)` awaiting 2nd step.
    pub pending_confirm: Option<(String, String)>,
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
            pending_confirm: None,
            last_eval: OmniQueryEvaluation::default(),
        }
    }

    pub fn open_fresh(&mut self) {
        self.open = true;
        self.input.clear();
        self.active_tab = OmniTab::All;
        self.selected_index = 0;
        self.scroll.offset_dip = 0.0;
        self.pending_confirm = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.pending_confirm = None;
        self.input.on_ime_end();
    }

    pub fn clear_pending_confirm(&mut self) -> bool {
        self.pending_confirm.take().is_some()
    }

    pub fn on_char(&mut self, ch: char) -> bool {
        let changed = self.input.on_char(ch);
        if changed {
            self.pending_confirm = None;
        }
        changed
    }

    pub fn on_ime_composition(
        &mut self,
        composition: Option<String>,
        committed: Option<String>,
    ) -> bool {
        let changed = self.input.on_ime_composition(composition, committed);
        if changed {
            self.pending_confirm = None;
        }
        changed
    }

    pub fn set_tab(&mut self, tab: OmniTab) {
        self.active_tab = tab;
        self.selected_index = 0;
        self.scroll.offset_dip = 0.0;
        self.pending_confirm = None;
    }

    /// Evaluates the current input text + active tab deterministically against `vm`.
    pub fn evaluate(&mut self, vm: &ShellViewModel, unix_secs: u64) -> &OmniQueryEvaluation {
        let eval = evaluate_omni_query(&self.input.text, self.active_tab, vm, unix_secs);
        let total = eval.items.len() + usize::from(eval.smart_card.is_some());
        if total == 0 {
            self.selected_index = 0;
        } else {
            self.selected_index = self.selected_index.min(total - 1);
        }
        self.last_eval = eval;
        &self.last_eval
    }

    /// Handles keyboard navigation inside OmniSearch (`Up`/`Down`, `Tab`, `Enter`, `Esc`).
    pub fn handle_key_down(&mut self, vk: u16, ctrl: bool, shift: bool) -> Option<UiAction> {
        self.handle_key(vk, ctrl, shift)
    }

    fn dispatch_or_arm_action(&mut self, action: UiAction, title: String) -> Option<UiAction> {
        if let UiAction::RunOmniCommand { ref command } = action {
            if requires_power_confirmation(command) {
                let confirmed = self
                    .pending_confirm
                    .as_ref()
                    .is_some_and(|(cid, _)| cid.eq_ignore_ascii_case(command));
                if confirmed {
                    self.pending_confirm = None;
                    return Some(action);
                }
                self.pending_confirm = Some((command.clone(), title));
                return None;
            }
        }
        self.pending_confirm = None;
        Some(action)
    }

    /// Handles clicking any interactive [`NodeId`] inside OmniSearch (`NODE_OMNI_ESC`,
    /// inline confirmation buttons, tabs, smart card, or ranked result rows).
    pub fn handle_node_click(&mut self, nid: NodeId) -> Option<UiAction> {
        if nid == NODE_OMNI_ESC {
            self.close();
            return Some(UiAction::CloseOmniSearch);
        }
        if nid == NODE_OMNI_CONFIRM_OK {
            return self
                .pending_confirm
                .take()
                .map(|(command, _)| UiAction::RunOmniCommand { command });
        }
        if nid == NODE_OMNI_CONFIRM_CANCEL {
            self.pending_confirm = None;
            return None;
        }
        if (4_010..=4_014).contains(&nid.0) {
            if let Some(&tab) = OmniTab::ALL.get((nid.0 - 4_010) as usize) {
                self.set_tab(tab);
            }
            return None;
        }
        if nid.0 == 4_100 {
            let act = self.last_eval.smart_action.clone()?;
            let title = self
                .last_eval
                .smart_card
                .as_ref()
                .map(|s| s.display_title.clone())
                .unwrap_or_default();
            self.selected_index = 0;
            return self.dispatch_or_arm_action(act, title);
        }
        if (NODE_OMNI_PIN_BASE..NODE_OMNI_PIN_BASE + 64).contains(&nid.0) {
            return self
                .last_eval
                .items
                .get((nid.0 - NODE_OMNI_PIN_BASE) as usize)
                .and_then(|i| i.pin_action.as_ref().map(|(_, act)| act.clone()));
        }
        if nid.0 >= 4_200 {
            let idx = (nid.0 - 4_200) as usize;
            let (act, title) = self
                .last_eval
                .items
                .get(idx)
                .map(|i| (i.action.clone(), i.title.clone()))?;
            self.selected_index = idx + usize::from(self.last_eval.smart_card.is_some());
            return self.dispatch_or_arm_action(act, title);
        }
        None
    }

    /// Handles keyboard navigation inside OmniSearch (`Up`/`Down`, `Tab`, `Enter`, `Esc`).
    pub fn handle_key(&mut self, vk: u16, ctrl: bool, shift: bool) -> Option<UiAction> {
        const VK_TAB: u16 = 0x09;
        const VK_RETURN: u16 = 0x0D;
        const VK_ESCAPE: u16 = 0x1B;
        const VK_PRIOR: u16 = 0x21;
        const VK_NEXT: u16 = 0x22;
        const VK_UP: u16 = 0x26;
        const VK_DOWN: u16 = 0x28;

        match vk {
            VK_ESCAPE => {
                if self.pending_confirm.is_some() {
                    self.pending_confirm = None;
                    return None;
                }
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
                self.scroll.offset_dip = 0.0;
                self.pending_confirm = None;
                return None;
            }
            VK_DOWN => {
                self.pending_confirm = None;
                let total = self.total_selectable();
                if total > 0 {
                    self.selected_index = (self.selected_index + 1) % total;
                    self.ensure_selected_visible();
                }
                return None;
            }
            VK_UP => {
                self.pending_confirm = None;
                let total = self.total_selectable();
                if total > 0 {
                    self.selected_index = if self.selected_index == 0 {
                        total - 1
                    } else {
                        self.selected_index - 1
                    };
                    self.ensure_selected_visible();
                }
                return None;
            }
            VK_NEXT => {
                self.pending_confirm = None;
                let total = self.total_selectable();
                if total > 0 {
                    self.selected_index = (self.selected_index + 6).min(total - 1);
                    self.ensure_selected_visible();
                }
                return None;
            }
            VK_PRIOR => {
                self.pending_confirm = None;
                let total = self.total_selectable();
                if total > 0 {
                    self.selected_index = self.selected_index.saturating_sub(6);
                    self.ensure_selected_visible();
                }
                return None;
            }
            VK_RETURN => {
                if let Some((command, _)) = self.pending_confirm.take() {
                    return Some(UiAction::RunOmniCommand { command });
                }
                return self.activate_selected_or_arm();
            }
            k if ctrl && k == u16::from(b'P') => return self.selected_pin_action(),
            _ => {}
        }
        if self.input.on_key_down(vk, ctrl, shift) {
            self.pending_confirm = None;
        }
        None
    }

    /// Activates the currently selected item, arming inline 2-step confirmation for destructive
    /// Power/Session commands instead of executing them on the first Enter press.
    pub fn activate_selected_or_arm(&mut self) -> Option<UiAction> {
        let has_smart = self.last_eval.smart_card.is_some();
        if has_smart && self.selected_index == 0 {
            let act = self.last_eval.smart_action.clone()?;
            let title = self
                .last_eval
                .smart_card
                .as_ref()
                .map(|s| s.display_title.clone())
                .unwrap_or_default();
            return self.dispatch_or_arm_action(act, title);
        }
        let item_idx = if has_smart {
            self.selected_index.saturating_sub(1)
        } else {
            self.selected_index
        };
        let (act, title) = self
            .last_eval
            .items
            .get(item_idx)
            .map(|i| (i.action.clone(), i.title.clone()))?;
        self.dispatch_or_arm_action(act, title)
    }

    /// Scrolls the OmniSearch list container so the currently selected row stays inside view.
    pub fn ensure_selected_visible(&mut self) {
        let has_smart = self.last_eval.smart_card.is_some();
        if has_smart && self.selected_index == 0 {
            self.scroll.offset_dip = 0.0;
            return;
        }
        let row_idx = if has_smart {
            self.selected_index.saturating_sub(1)
        } else {
            self.selected_index
        };
        let row_step = 46.0;
        self.scroll
            .ensure_visible(row_idx as f32 * row_step, row_step);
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

    /// Returns the Dock pin/unpin toggle action for the currently selected row (if pinnable).
    pub fn selected_pin_action(&self) -> Option<UiAction> {
        let has_smart = self.last_eval.smart_card.is_some();
        if has_smart && self.selected_index == 0 {
            return None;
        }
        let item_idx = if has_smart {
            self.selected_index.saturating_sub(1)
        } else {
            self.selected_index
        };
        self.last_eval
            .items
            .get(item_idx)
            .and_then(|i| i.pin_action.as_ref().map(|(_, act)| act.clone()))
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

    #[test]
    fn omnisearch_pin_button_and_ctrl_p_toggle_installed_and_open_window_pins_without_closing() {
        use crate::snapshot::{DockAppView, UnreadBadgeInfo};
        use aurora_core::{AppWindowEntry, DockAppGroup};
        let mut vm = demo_vm();
        vm.dock_apps.push(DockAppView {
            group: DockAppGroup {
                group_key: "code".into(),
                display_name: "Visual Studio Code".into(),
                executable_path: r"C:\Apps\Code.exe".into(),
                is_pinned: true,
                pin_id: Some("pin-code".into()),
                has_active: true,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
                audio_pid: None,
                audio_volume: None,
                audio_muted: false,
                windows: vec![AppWindowEntry {
                    hwnd: 42,
                    process_id: 100,
                    process_name: "Code.exe".into(),
                    executable_path: r"C:\Apps\Code.exe".into(),
                    title: "main.rs — Visual Studio Code".into(),
                    monitor_device_id: "primary".into(),
                    is_active: true,
                    is_minimized: false,
                    is_top_most: false,
                    needs_attention: false,
                    progress_percent: None,
                    aumid: None,
                }],
            },
            icon_key: "code".into(),
            icon_look_override: None,
            unread: UnreadBadgeInfo::default(),
            presence: None,
            has_jump_list: false,
        });
        let mut omni = OmniSearchState::new();
        omni.open_fresh();
        omni.input.set_text("code");
        let eval = omni.evaluate(&vm, 0);
        let app_idx = eval
            .items
            .iter()
            .position(|i| i.badge == "UYGULAMA")
            .unwrap();
        let win_idx = eval
            .items
            .iter()
            .position(|i| i.badge == "PENCERE")
            .unwrap();
        assert_eq!(
            eval.items[app_idx].pin_action.as_ref().map(|p| p.0),
            Some(true)
        );
        assert_eq!(
            omni.handle_node_click(NodeId(NODE_OMNI_PIN_BASE + app_idx as u64)),
            Some(UiAction::TogglePinInstalledApp {
                display_name: "Visual Studio Code".into(),
                launch_path: r"C:\Apps\Code.exe".into(),
                aumid: None,
                pin: false,
            })
        );
        assert!(omni.open);
        assert_eq!(
            omni.handle_node_click(NodeId(NODE_OMNI_PIN_BASE + win_idx as u64)),
            Some(UiAction::TogglePinApp {
                group_key: "code".into(),
                pin: false,
            })
        );
        omni.selected_index = app_idx;
        assert!(matches!(
            omni.handle_key(u16::from(b'P'), true, false),
            Some(UiAction::TogglePinInstalledApp { pin: false, .. })
        ));
        assert!(omni.open);

        // GPU hit-test confirms pin button (`z_index: 9`) outranks row body (`z_index: 7`).
        let gpu = aurora_render::GpuContext::new()
            .or_else(|_| aurora_render::GpuContext::new_warp())
            .unwrap();
        let mut atlas = aurora_render::IconAtlas::new();
        let mut tc = aurora_render::TextLayoutCache::new();
        let theme = aurora_design::resolve_theme_by_id(
            "aurora-glass-dark",
            &aurora_design::WindowsSystemPalette::default(),
            None,
        );
        let focus = crate::focus::FocusManager::new();
        let tmp = std::env::temp_dir().join(format!("aurora_omni_pin_{}.png", std::process::id()));
        let mut rendered = None;
        aurora_render::render_offscreen_to_png(&gpu, 680, 520, 96.0, &tmp, |p, w, h| {
            rendered = Some(render_omnisearch(
                p,
                aurora_render::RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &mut omni,
                &theme,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            ));
        })
        .unwrap();
        let _ = std::fs::remove_file(&tmp);
        let frame = rendered.unwrap();
        let pin_node = frame
            .nodes()
            .iter()
            .find(|n| n.id == NodeId(NODE_OMNI_PIN_BASE + app_idx as u64))
            .unwrap();
        assert_eq!(pin_node.z_index, 9);
        assert_eq!(
            frame
                .hit_test(pin_node.bounds.center_x(), pin_node.bounds.center_y())
                .map(|n| n.id),
            Some(pin_node.id)
        );
        let row_node = frame
            .nodes()
            .iter()
            .find(|n| n.id == NodeId(4_200 + app_idx as u64))
            .unwrap();
        assert_eq!(
            frame
                .hit_test(row_node.bounds.x + 24.0, row_node.bounds.center_y())
                .map(|n| n.id),
            Some(row_node.id)
        );
    }

    #[test]
    fn omnisearch_commands_and_files_scroll_beyond_six_rows_without_clipping_leaks() {
        let mut vm = demo_vm();
        for i in 0..18 {
            vm.omni_files.push(crate::snapshot::OmniFileEntry {
                name: format!("Proje_Dosya_{i:02}.pdf"),
                path: format!(r"C:\Users\Demo\Documents\Proje_Dosya_{i:02}.pdf"),
                parent_label: "Documents".into(),
                ext_badge: "PDF".into(),
            });
        }
        assert!(vm.omni_commands.len() >= 25);

        let mut omni = OmniSearchState::new();
        omni.open_fresh();
        omni.set_tab(OmniTab::Commands);
        let cmd_eval = omni.evaluate(&vm, 0);
        assert!(cmd_eval.items.len() >= 25);

        omni.set_tab(OmniTab::Files);
        let file_eval = omni.evaluate(&vm, 0);
        assert_eq!(file_eval.items.len(), 18);

        let gpu = aurora_render::GpuContext::new()
            .or_else(|_| aurora_render::GpuContext::new_warp())
            .unwrap();
        let mut atlas = aurora_render::IconAtlas::new();
        let mut tc = aurora_render::TextLayoutCache::new();
        let theme = aurora_design::resolve_theme_by_id(
            "aurora-glass-dark",
            &aurora_design::WindowsSystemPalette::default(),
            None,
        );
        let focus = crate::focus::FocusManager::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_omni_scroll_{}.png", std::process::id()));
        let mut frame1 = None;
        aurora_render::render_offscreen_to_png(&gpu, 680, 580, 96.0, &tmp, |p, w, h| {
            frame1 = Some(render_omnisearch(
                p,
                aurora_render::RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &mut omni,
                &theme,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            ));
        })
        .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert!(omni.scroll.max_offset() > 0.0);
        assert!(
            frame1
                .unwrap()
                .nodes()
                .iter()
                .filter(|n| n.id.0 >= 4_200 && n.id.0 < 4_300)
                .count()
                > 6
        );

        assert!(omni.scroll.on_wheel(-240));
        assert!(omni.scroll.offset_dip > 0.0);
        omni.selected_index = 17;
        omni.ensure_selected_visible();
        assert!(omni.scroll.offset_dip >= omni.scroll.max_offset() - 1.0);
    }

    #[test]
    fn omnisearch_power_commands_surface_and_enforce_inline_two_step_confirmation() {
        let vm = demo_vm();
        let mut omni = OmniSearchState::new();
        omni.open_fresh();

        assert!(requires_power_confirmation("aurora:power:shutdown"));
        assert!(requires_power_confirmation("aurora:power:restart"));
        assert!(requires_power_confirmation("aurora:power:hibernate"));
        assert!(requires_power_confirmation("aurora:power:signout"));
        assert!(!requires_power_confirmation("aurora:lock"));
        assert!(!requires_power_confirmation("aurora:sleep"));

        // Turkish & English power queries surface all 6 power/session commands
        for (query, expected_cmd) in [
            ("kapat", "aurora:power:shutdown"),
            ("shutdown", "aurora:power:shutdown"),
            ("yeniden", "aurora:power:restart"),
            ("restart", "aurora:power:restart"),
            ("hazırda", "aurora:power:hibernate"),
            ("oturum", "aurora:power:signout"),
            ("uyku", "aurora:sleep"),
            ("kilit", "aurora:lock"),
        ] {
            omni.set_tab(OmniTab::Commands);
            omni.input.set_text(query);
            let eval = omni.evaluate(&vm, 0);
            assert!(
                eval.items.iter().any(|i| {
                    matches!(
                        &i.action,
                        UiAction::RunOmniCommand { command } if command == expected_cmd
                    )
                }),
                "query '{query}' must surface '{expected_cmd}'"
            );
        }

        // 1. Arm -> Cancel with Esc (stays open!) -> 2nd Esc closes
        omni.set_tab(OmniTab::Commands);
        omni.input.set_text("bilgisayarı kapat");
        let eval = omni.evaluate(&vm, 0);
        let idx = eval
            .items
            .iter()
            .position(|i| i.id == "cmd:aurora:power:shutdown")
            .unwrap();
        omni.selected_index = idx;
        assert_eq!(omni.handle_key_down(0x0D, false, false), None);
        assert!(omni.open);
        assert_eq!(
            omni.pending_confirm.as_ref().map(|(c, _)| c.as_str()),
            Some("aurora:power:shutdown")
        );
        // First Esc cancels confirmation without closing OmniSearch
        assert_eq!(omni.handle_key_down(0x1B, false, false), None);
        assert!(omni.open);
        assert!(omni.pending_confirm.is_none());
        // Second Esc closes OmniSearch
        assert_eq!(
            omni.handle_key_down(0x1B, false, false),
            Some(UiAction::CloseOmniSearch)
        );
        assert!(!omni.open);

        // 2. Arm via click -> typing clears confirmation -> re-arm -> confirm via 2nd Enter
        omni.open_fresh();
        omni.set_tab(OmniTab::Commands);
        omni.input.set_text("yeniden başlat");
        let eval2 = omni.evaluate(&vm, 0);
        let idx2 = eval2
            .items
            .iter()
            .position(|i| i.id == "cmd:aurora:power:restart")
            .unwrap();
        assert_eq!(omni.handle_node_click(NodeId(4_200 + idx2 as u64)), None);
        assert_eq!(
            omni.pending_confirm.as_ref().map(|(c, _)| c.as_str()),
            Some("aurora:power:restart")
        );
        assert!(omni.on_char('a'));
        assert!(omni.pending_confirm.is_none());

        omni.input.set_text("yeniden başlat");
        let eval3 = omni.evaluate(&vm, 0);
        let idx3 = eval3
            .items
            .iter()
            .position(|i| i.id == "cmd:aurora:power:restart")
            .unwrap();
        omni.selected_index = idx3;
        let gpu = aurora_render::GpuContext::new()
            .or_else(|_| aurora_render::GpuContext::new_warp())
            .unwrap();
        let mut atlas = aurora_render::IconAtlas::new();
        let mut tc = aurora_render::TextLayoutCache::new();
        let theme = aurora_design::resolve_theme_by_id(
            "aurora-glass-dark",
            &aurora_design::WindowsSystemPalette::default(),
            None,
        );
        let focus = crate::focus::FocusManager::new();
        let tmp =
            std::env::temp_dir().join(format!("aurora_omni_confirm_{}.png", std::process::id()));
        // Render unarmed baseline first to prove in-row confirmation adds ZERO top banner shift.
        omni.pending_confirm = None;
        let mut unarmed_frame = None;
        aurora_render::render_offscreen_to_png(&gpu, 680, 580, 96.0, &tmp, |p, w, h| {
            unarmed_frame = Some(render_omnisearch(
                p,
                aurora_render::RectF::new(0.0, 0.0, w, h),
                1.0,
                1,
                1,
                &mut omni,
                &theme,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            ));
        })
        .unwrap();
        let unarmed_row = unarmed_frame
            .unwrap()
            .node_by_id(NodeId(4_200 + idx3 as u64))
            .unwrap()
            .bounds;

        // Arm via Enter -> verify OK & Cancel pills sit strictly inside THAT SAME ROW at z_index: 9!
        assert_eq!(omni.handle_key_down(0x0D, false, false), None);
        assert!(omni.pending_confirm.is_some());
        let mut frame = None;
        aurora_render::render_offscreen_to_png(&gpu, 680, 580, 96.0, &tmp, |p, w, h| {
            frame = Some(render_omnisearch(
                p,
                aurora_render::RectF::new(0.0, 0.0, w, h),
                1.0,
                2,
                2,
                &mut omni,
                &theme,
                &focus,
                &mut atlas,
                gpu.device_generation(),
                &mut tc,
            ));
        })
        .unwrap();
        let _ = std::fs::remove_file(&tmp);
        let lf = frame.unwrap();
        let armed_row = lf.node_by_id(NodeId(4_200 + idx3 as u64)).unwrap();
        assert!(
            (armed_row.bounds.y - unarmed_row.y).abs() < 0.1,
            "in-row confirmation must not shift result rows down"
        );
        let ok_node = lf.node_by_id(NODE_OMNI_CONFIRM_OK).unwrap();
        let cancel_node = lf.node_by_id(NODE_OMNI_CONFIRM_CANCEL).unwrap();
        assert_eq!(ok_node.z_index, 9);
        assert_eq!(cancel_node.z_index, 9);
        assert!(ok_node.bounds.y >= armed_row.bounds.y);
        assert!(ok_node.bounds.bottom() <= armed_row.bounds.bottom());
        assert!(cancel_node.bounds.y >= armed_row.bounds.y);
        assert!(cancel_node.bounds.bottom() <= armed_row.bounds.bottom());
        assert!(ok_node.bounds.right() < cancel_node.bounds.x);
        assert!(
            ok_node.bounds.x > armed_row.bounds.x + 120.0,
            "title text region must never overlap Onayla button"
        );
        assert_eq!(
            lf.hit_test(ok_node.bounds.center_x(), ok_node.bounds.center_y())
                .map(|n| n.id),
            Some(NODE_OMNI_CONFIRM_OK)
        );
        assert_eq!(
            lf.hit_test(cancel_node.bounds.center_x(), cancel_node.bounds.center_y())
                .map(|n| n.id),
            Some(NODE_OMNI_CONFIRM_CANCEL)
        );

        // Cancel button click clears pending_confirm cleanly
        assert_eq!(omni.handle_node_click(NODE_OMNI_CONFIRM_CANCEL), None);
        assert!(omni.pending_confirm.is_none());

        // Arm again and confirm via OK button click
        assert_eq!(omni.handle_key_down(0x0D, false, false), None);
        assert_eq!(
            omni.handle_node_click(NODE_OMNI_CONFIRM_OK),
            Some(UiAction::RunOmniCommand {
                command: "aurora:power:restart".into()
            })
        );
        assert!(omni.pending_confirm.is_none());

        // Arm again and confirm via 2nd Enter
        assert_eq!(omni.handle_key_down(0x0D, false, false), None);
        assert_eq!(
            omni.handle_key_down(0x0D, false, false),
            Some(UiAction::RunOmniCommand {
                command: "aurora:power:restart".into()
            })
        );
    }
}
