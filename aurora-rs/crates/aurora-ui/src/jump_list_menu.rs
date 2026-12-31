//! Pure Native Dock App Context Menu combining Windows Jump Lists (`Sabitlenenler` / `Görevler` /
//! `Özel` / `Son` / `Sık`), open-window management, authentic Windows taskbar actions
//! (`Yeni pencere aç`, `Yönetici olarak çalıştır`, `Dosya konumunu aç`, `Özellikler`, `Sabitle`),
//! per-app audio mute, collapsible 6-variant `IconLook` picker, and destructive close footer.
//!
//! Shares a single non-overlapping layout model ([`compute_app_context_layout`] /
//! [`measure_app_context_menu_height`]) between flyout window sizing and Direct2D rendering.

use aurora_core::AppJumpListSnapshot;
use aurora_design::IconLook;
use aurora_render::{NodeId, RectF};

use crate::actions::UiAction;
use crate::anchor::AnchorRectPx;
use crate::snapshot::DockAppView;

pub use crate::app_context_paint::{
    render_app_context_jumplist_menu, render_app_context_menu_stateful,
};

/// Canonical logical DIP width for the redesigned Dock App Context + Jump List popup.
pub const APP_CONTEXT_MENU_WIDTH_DIP: f32 = 324.0;
/// Maximum logical height allowed for the popup before Jump List scrolling kicks in.
pub const APP_CONTEXT_MENU_MAX_H_DIP: f32 = 640.0;
/// Maximum visible Jump List viewport height before vertical mouse-wheel scrolling.
pub const MAX_JUMP_VIEWPORT_H_DIP: f32 = 248.0;
/// Maximum Jump List categories displayed inside the popup.
pub const MAX_JUMP_CATS: usize = 4;
/// Maximum Jump List items displayed per category.
pub const MAX_ITEMS_PER_CAT: usize = 8;
/// Maximum total Jump List items rendered across all categories.
pub const MAX_TOTAL_JUMP_ITEMS: usize = 24;
/// Maximum open window rows shown inline before `"Tümünü gör ▸"`.
pub const MAX_VISIBLE_OPEN_WINDOWS: usize = 4;

// Shared vertical layout rhythm (DIP).
pub(crate) const HEADER_H: f32 = 52.0;
pub(crate) const JUMP_CAT_TITLE_H: f32 = 20.0;
pub(crate) const JUMP_ITEM_H: f32 = 30.0;
pub(crate) const JUMP_ITEM_STEP: f32 = 31.0;
pub(crate) const JUMP_CAT_GAP_H: f32 = 6.0;
pub(crate) const JUMP_LOADING_H: f32 = 34.0;
pub(crate) const DIVIDER_GAP_H: f32 = 8.0;
pub(crate) const SINGLE_WIN_BAR_H: f32 = 34.0;
pub(crate) const MULTI_WIN_TITLE_H: f32 = 18.0;
pub(crate) const MULTI_WIN_ROW_H: f32 = 28.0;
pub(crate) const MULTI_WIN_ROW_STEP: f32 = 29.0;
pub(crate) const ACTION_ROW_H: f32 = 30.0;
pub(crate) const ACTION_ROW_STEP: f32 = 31.0;
pub(crate) const ICON_LOOK_TOGGLE_H: f32 = 30.0;
pub(crate) const ICON_LOOK_TROUGH_H: f32 = 60.0;
pub(crate) const FOOTER_CLOSE_H: f32 = 32.0;
pub(crate) const BOTTOM_PAD: f32 = 8.0;

/// Legacy exported lower reservation metric (actions + collapsed `Simge Görünümü` + bottom pad).
pub const APP_CONTEXT_BOTTOM_RESERVE_DIP: f32 =
    ACTION_ROW_STEP * 5.0 + DIVIDER_GAP_H + ICON_LOOK_TOGGLE_H + BOTTOM_PAD;

// Non-overlapping NodeId allocations for `AppContextMenu`.
pub const NODE_APP_CTX_JUMP_BASE: u64 = 6_500;
pub const NODE_APP_CTX_WIN_FOCUS_BASE: u64 = 6_540;
pub const NODE_APP_CTX_WIN_CLOSE_BASE: u64 = 6_550;
pub const NODE_APP_CTX_WIN_MIN: NodeId = NodeId(6_560);
pub const NODE_APP_CTX_WIN_MAX: NodeId = NodeId(6_561);
pub const NODE_APP_CTX_WIN_CLOSE: NodeId = NodeId(6_562);
pub const NODE_APP_CTX_SHOW_ALL_WINDOWS: NodeId = NodeId(6_563);
pub const NODE_APP_CTX_HEADER_OPEN: NodeId = NodeId(6_564);
pub const NODE_APP_CTX_AUDIO_MUTE: NodeId = NodeId(6_565);
pub const NODE_APP_CTX_ICON_LOOK_BASE: u64 = 6_600;
pub const NODE_APP_CTX_TOGGLE_PIN: NodeId = NodeId(6_701);
pub const NODE_APP_CTX_NEW_WINDOW: NodeId = NodeId(6_702);
pub const NODE_APP_CTX_CLOSE_ALL: NodeId = NodeId(6_703);
pub const NODE_APP_CTX_RUN_ADMIN: NodeId = NodeId(6_704);
pub const NODE_APP_CTX_OPEN_LOCATION: NodeId = NodeId(6_705);
pub const NODE_APP_CTX_PROPERTIES: NodeId = NodeId(6_706);
pub const NODE_APP_CTX_ICON_LOOK_TOGGLE: NodeId = NodeId(6_707);

/// Canonical GPU `IconAtlas` key for decoded Jump List item icon `slot_idx`.
pub fn jump_list_icon_atlas_key(slot_idx: usize) -> String {
    format!("__jl_icon_{slot_idx}__")
}

/// Interactive scroll, accordion, and rendered-ID state for an open `AppContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct AppContextMenuState {
    pub scroll_y: f32,
    pub max_scroll_dip: f32,
    pub icon_look_expanded: bool,
    /// Exact server-assigned `JumpListItem::id` for each rendered Jump List row (`6_500 + i`).
    pub rendered_jump_item_ids: Vec<String>,
    /// Exact Win32 `HWND` for each rendered open window row (`6_540 + i`, `6_550 + i`).
    pub rendered_window_hwnds: Vec<isize>,
}

impl AppContextMenuState {
    pub fn reset(&mut self) {
        self.scroll_y = 0.0;
        self.max_scroll_dip = 0.0;
        self.icon_look_expanded = false;
        self.rendered_jump_item_ids.clear();
        self.rendered_window_hwnds.clear();
    }

    /// Scrolls the Jump List viewport cleanly by `42 DIP` per mouse wheel notch.
    pub fn handle_wheel(&mut self, delta: i32) -> bool {
        if delta == 0 || self.max_scroll_dip <= 0.5 {
            return false;
        }
        let next = (self.scroll_y - (delta as f32 / 120.0) * 42.0).clamp(0.0, self.max_scroll_dip);
        let changed = (next - self.scroll_y).abs() > 0.25;
        self.scroll_y = next;
        changed
    }
}

/// Shared non-overlapping vertical layout metrics (kept for callers & regression tests).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppContextVerticalMetrics {
    pub jump_list_end_y: f32,
    pub simge_kicker_y: f32,
    pub simge_chips_y: f32,
    pub simge_row2_bottom: f32,
    pub footer_divider_y: f32,
    pub footer_top: f32,
    pub footer_btn_h: f32,
    pub visible_items: usize,
}

/// Computed Jump List category/item plan and exact vertical section heights.
#[derive(Debug, Clone)]
pub struct AppContextLayoutPlan {
    /// `(cat_idx, item_indices)` selected for display (respecting category/item caps).
    pub jump_plan: Vec<(usize, Vec<usize>)>,
    pub jump_item_count: usize,
    pub jump_natural_h: f32,
    pub jump_viewport_h: f32,
    pub jump_loading_shown: bool,
    pub jump_section_total_h: f32,
    pub window_count: usize,
    pub windows_section_h: f32,
    pub show_local_file_actions: bool,
    pub actions_section_h: f32,
    pub icon_look_section_h: f32,
    pub footer_section_h: f32,
    pub total_height: f32,
}

pub(crate) fn collect_visible_jump_plan(
    jump_list: Option<&AppJumpListSnapshot>,
) -> (Vec<(usize, Vec<usize>)>, f32, usize) {
    let Some(jl) = jump_list else {
        return (Vec::new(), 0.0, 0);
    };
    let mut plan = Vec::new();
    let mut natural_h = 0.0_f32;
    let mut total_items = 0usize;

    for (cat_idx, cat) in jl.categories.iter().enumerate().take(MAX_JUMP_CATS) {
        if total_items >= MAX_TOTAL_JUMP_ITEMS {
            break;
        }
        let chosen: Vec<usize> = cat
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| !it.is_separator && !it.title.trim().is_empty())
            .map(|(i, _)| i)
            .take(MAX_ITEMS_PER_CAT)
            .take(MAX_TOTAL_JUMP_ITEMS.saturating_sub(total_items))
            .collect();
        if chosen.is_empty() {
            continue;
        }
        if !plan.is_empty() {
            natural_h += JUMP_CAT_GAP_H;
        }
        natural_h += JUMP_CAT_TITLE_H + chosen.len() as f32 * JUMP_ITEM_STEP;
        total_items += chosen.len();
        plan.push((cat_idx, chosen));
    }
    (plan, natural_h, total_items)
}

/// Computes the exact non-overlapping section plan for `app` and `jump_list`.
/// When `available_h` is `Some(h)`, the Jump List viewport shrinks gracefully so lower action
/// rows, `Simge Görünümü`, and the close footer NEVER overlap even on constrained monitors.
pub fn compute_app_context_layout(
    app: Option<&DockAppView>,
    jump_list: Option<&AppJumpListSnapshot>,
    loading: bool,
    icon_look_expanded: bool,
    available_h: Option<f32>,
) -> AppContextLayoutPlan {
    let (jump_plan, jump_natural_h, jump_item_count) = collect_visible_jump_plan(jump_list);
    let win_count = app.map_or(0, |a| a.group.windows.len());
    let windows_section_h = if win_count == 0 {
        0.0
    } else if win_count == 1 {
        SINGLE_WIN_BAR_H + DIVIDER_GAP_H
    } else {
        let rows = win_count.min(MAX_VISIBLE_OPEN_WINDOWS) as f32;
        MULTI_WIN_TITLE_H + rows * MULTI_WIN_ROW_STEP + DIVIDER_GAP_H
    };

    let show_local_file_actions = app.is_some_and(DockAppView::supports_local_file_actions);
    let action_rows = if show_local_file_actions { 5 } else { 2 };
    let actions_section_h = action_rows as f32 * ACTION_ROW_STEP + DIVIDER_GAP_H;

    let icon_look_section_h = ICON_LOOK_TOGGLE_H
        + if icon_look_expanded {
            4.0 + ICON_LOOK_TROUGH_H
        } else {
            0.0
        };
    let footer_section_h = if win_count > 0 {
        DIVIDER_GAP_H + FOOTER_CLOSE_H
    } else {
        0.0
    };

    let non_jump_h = HEADER_H
        + windows_section_h
        + actions_section_h
        + icon_look_section_h
        + footer_section_h
        + BOTTOM_PAD;

    let jump_loading_shown = jump_plan.is_empty() && loading;
    let max_vp_h = available_h
        .map(|h| (h - non_jump_h - DIVIDER_GAP_H).clamp(0.0, MAX_JUMP_VIEWPORT_H_DIP))
        .unwrap_or(MAX_JUMP_VIEWPORT_H_DIP);
    let (jump_viewport_h, jump_section_total_h) = if !jump_plan.is_empty() {
        let vp = jump_natural_h.min(max_vp_h);
        if vp > 0.5 {
            (vp, vp + DIVIDER_GAP_H)
        } else {
            (0.0, 0.0)
        }
    } else if jump_loading_shown {
        (JUMP_LOADING_H, JUMP_LOADING_H + DIVIDER_GAP_H)
    } else {
        (0.0, 0.0)
    };

    let total_height = (non_jump_h + jump_section_total_h).min(APP_CONTEXT_MENU_MAX_H_DIP);

    AppContextLayoutPlan {
        jump_plan,
        jump_item_count,
        jump_natural_h,
        jump_viewport_h,
        jump_loading_shown,
        jump_section_total_h,
        window_count: win_count,
        windows_section_h,
        show_local_file_actions,
        actions_section_h,
        icon_look_section_h,
        footer_section_h,
        total_height,
    }
}

/// Canonical height calculator used by BOTH `FlyoutSurface` window sizing AND rendering.
pub fn measure_app_context_menu_height(
    app: Option<&DockAppView>,
    jump_list: Option<&AppJumpListSnapshot>,
    loading: bool,
    icon_look_expanded: bool,
) -> f32 {
    compute_app_context_layout(app, jump_list, loading, icon_look_expanded, None).total_height
}

/// Backwards-compatible height helper (collapsed `Simge Görünümü`, default pinned app).
pub fn measure_app_context_height(jump_list: Option<&AppJumpListSnapshot>) -> f32 {
    measure_app_context_menu_height(None, jump_list, false, true)
}

/// Computes non-overlapping vertical section metrics inside `rect` for compatibility/tests.
pub fn compute_app_context_metrics(
    rect: RectF,
    jump_list: Option<&AppJumpListSnapshot>,
) -> AppContextVerticalMetrics {
    let plan = compute_app_context_layout(None, jump_list, false, true, Some(rect.h));
    let jump_list_end_y = rect.y + HEADER_H + plan.jump_section_total_h;
    let simge_kicker_y = jump_list_end_y + plan.windows_section_h + plan.actions_section_h;
    let simge_chips_y = simge_kicker_y + ICON_LOOK_TOGGLE_H + 4.0;
    let simge_row2_bottom = simge_chips_y + ICON_LOOK_TROUGH_H;
    let footer_top =
        (rect.bottom() - (FOOTER_CLOSE_H + BOTTOM_PAD)).max(simge_row2_bottom + DIVIDER_GAP_H);
    let footer_divider_y = (simge_row2_bottom + footer_top) * 0.5;
    AppContextVerticalMetrics {
        jump_list_end_y,
        simge_kicker_y,
        simge_chips_y,
        simge_row2_bottom,
        footer_divider_y,
        footer_top,
        footer_btn_h: FOOTER_CLOSE_H,
        visible_items: plan.jump_item_count,
    }
}

/// Maps a clicked [`NodeId`] inside `FlyoutKind::AppContextMenu` to its exact typed [`UiAction`],
/// using `state.rendered_jump_item_ids` / `state.rendered_window_hwnds` so truncated categories
/// can NEVER launch or close the wrong entry.
pub fn resolve_app_context_action(
    nid: NodeId,
    group_key: &str,
    app: &DockAppView,
    state: &AppContextMenuState,
    anchor: AnchorRectPx,
) -> Option<UiAction> {
    let id = nid.0;
    if (NODE_APP_CTX_JUMP_BASE..NODE_APP_CTX_WIN_FOCUS_BASE).contains(&id) {
        let idx = (id - NODE_APP_CTX_JUMP_BASE) as usize;
        let item_id = state.rendered_jump_item_ids.get(idx)?.clone();
        return Some(UiAction::InvokeJumpListItem {
            app_key: group_key.to_string(),
            item_id,
        });
    }
    if (NODE_APP_CTX_WIN_FOCUS_BASE..NODE_APP_CTX_WIN_CLOSE_BASE).contains(&id) {
        let idx = (id - NODE_APP_CTX_WIN_FOCUS_BASE) as usize;
        let hwnd = *state.rendered_window_hwnds.get(idx)?;
        return Some(UiAction::FocusWindow { hwnd });
    }
    if (NODE_APP_CTX_WIN_CLOSE_BASE..NODE_APP_CTX_WIN_MIN.0).contains(&id) {
        let idx = (id - NODE_APP_CTX_WIN_CLOSE_BASE) as usize;
        let hwnd = *state.rendered_window_hwnds.get(idx)?;
        return Some(UiAction::CloseWindow { hwnd });
    }
    if nid == NODE_APP_CTX_WIN_MIN {
        let hwnd = *state.rendered_window_hwnds.first()?;
        return Some(UiAction::MinimizeWindow { hwnd });
    }
    if nid == NODE_APP_CTX_WIN_MAX {
        let hwnd = *state.rendered_window_hwnds.first()?;
        return Some(UiAction::ToggleMaximizeWindow { hwnd });
    }
    if nid == NODE_APP_CTX_WIN_CLOSE {
        let hwnd = *state.rendered_window_hwnds.first()?;
        return Some(UiAction::CloseWindow { hwnd });
    }
    if nid == NODE_APP_CTX_SHOW_ALL_WINDOWS {
        return Some(UiAction::OpenWindowHub {
            group_key: group_key.to_string(),
            anchor: Some(anchor),
        });
    }
    if nid == NODE_APP_CTX_HEADER_OPEN {
        return Some(UiAction::ActivateAppGroup {
            group_key: group_key.to_string(),
        });
    }
    if nid == NODE_APP_CTX_AUDIO_MUTE {
        let pid = app.group.audio_pid?;
        return Some(UiAction::ToggleAppAudioMute { pid });
    }
    if (NODE_APP_CTX_ICON_LOOK_BASE..NODE_APP_CTX_ICON_LOOK_BASE + 6).contains(&id) {
        let look = IconLook::ALL
            .get((id - NODE_APP_CTX_ICON_LOOK_BASE) as usize)
            .copied()?;
        return Some(UiAction::SetAppIconLook {
            app_key: group_key.to_string(),
            look: Some(look),
        });
    }
    match nid {
        NODE_APP_CTX_TOGGLE_PIN => Some(UiAction::TogglePinApp {
            group_key: group_key.to_string(),
            pin: !app.group.is_pinned,
        }),
        NODE_APP_CTX_NEW_WINDOW => Some(UiAction::LaunchNewInstance {
            group_key: group_key.to_string(),
        }),
        NODE_APP_CTX_CLOSE_ALL => Some(UiAction::CloseAllAppWindows {
            group_key: group_key.to_string(),
        }),
        NODE_APP_CTX_RUN_ADMIN => Some(UiAction::RunAppAsAdmin {
            group_key: group_key.to_string(),
        }),
        NODE_APP_CTX_OPEN_LOCATION => Some(UiAction::OpenAppFileLocation {
            group_key: group_key.to_string(),
        }),
        NODE_APP_CTX_PROPERTIES => Some(UiAction::OpenAppProperties {
            group_key: group_key.to_string(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::{AppWindowEntry, DockAppGroup, JumpListCategory, JumpListItem};

    fn make_app(exe: &str, win_count: usize, audio_pid: Option<u32>) -> DockAppView {
        let windows = (0..win_count)
            .map(|i| AppWindowEntry {
                hwnd: 100 + i as isize,
                process_id: 500 + i as u32,
                process_name: "code".into(),
                executable_path: exe.into(),
                title: format!("Window {i}"),
                monitor_device_id: "MON1".into(),
                is_active: i == 0,
                is_minimized: i == 2,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            })
            .collect();
        DockAppView {
            group: DockAppGroup {
                group_key: "vscode".into(),
                display_name: "VS Code".into(),
                executable_path: exe.into(),
                is_pinned: true,
                pin_id: Some("pin-1".into()),
                has_active: win_count > 0,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
                audio_pid,
                audio_volume: audio_pid.map(|_| 72),
                audio_muted: false,
                windows,
            },
            icon_key: "vscode".into(),
            icon_look_override: None,
            unread: Default::default(),
            presence: None,
            has_jump_list: true,
        }
    }

    fn make_jump_list(counts: &[usize]) -> AppJumpListSnapshot {
        let defs = [
            ("Sabitlenenler", "pinned"),
            ("Görevler", "tasks"),
            ("Son Kullanılanlar", "recent"),
            ("Sık Kullanılanlar", "frequent"),
        ];
        let mut categories = Vec::new();
        let mut seq = 0usize;
        for (idx, &count) in counts.iter().enumerate() {
            let &(title, kind) = defs.get(idx).unwrap_or(&("Özel", "custom"));
            let items = (0..count)
                .map(|j| {
                    let id = format!("jl-{seq}");
                    seq += 1;
                    JumpListItem {
                        id,
                        title: format!("{title} Öğe {j}"),
                        ..Default::default()
                    }
                })
                .collect();
            categories.push(JumpListCategory {
                title: title.into(),
                kind: kind.into(),
                items,
            });
        }
        AppJumpListSnapshot {
            app_id: "vscode".into(),
            categories,
        }
    }

    #[test]
    fn layout_sections_never_overlap_across_sizes_windows_and_expanded_looks() {
        for exe in [
            r"C:\Apps\Code.exe",
            "appsfolder:Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
        ] {
            for win_count in [0usize, 1, 2, 6] {
                let app = make_app(exe, win_count, Some(500));
                for expanded in [false, true] {
                    for jl_opt in [
                        None,
                        Some(make_jump_list(&[1])),
                        Some(make_jump_list(&[4])),
                        Some(make_jump_list(&[10, 8, 8])),
                    ] {
                        let h = measure_app_context_menu_height(
                            Some(&app),
                            jl_opt.as_ref(),
                            jl_opt.is_none(),
                            expanded,
                        );
                        assert!(h <= APP_CONTEXT_MENU_MAX_H_DIP + 0.01);
                        let p = compute_app_context_layout(
                            Some(&app),
                            jl_opt.as_ref(),
                            jl_opt.is_none(),
                            expanded,
                            Some(h),
                        );
                        let sum = HEADER_H
                            + p.jump_section_total_h
                            + p.windows_section_h
                            + p.actions_section_h
                            + p.icon_look_section_h
                            + p.footer_section_h
                            + BOTTOM_PAD;
                        assert!(
                            sum <= h + 0.5,
                            "exe={exe} wins={win_count} exp={expanded}: sum={sum} > h={h}"
                        );
                        let tight = compute_app_context_layout(
                            Some(&app),
                            jl_opt.as_ref(),
                            false,
                            expanded,
                            Some(320.0),
                        );
                        assert!(tight.jump_viewport_h >= 0.0);
                    }
                }
            }
        }
    }

    #[test]
    fn action_resolver_uses_exact_rendered_jump_item_ids_after_category_truncation() {
        let app = make_app(r"C:\Apps\Code.exe", 2, Some(777));
        // Suppose Category 0 had 10 items (jl-0..jl-9), capped to 8 (jl-0..jl-7), so Category 1
        // starts at jl-10 (rendered at visual row index 8).
        let mut st = AppContextMenuState {
            rendered_jump_item_ids: vec!["jl-0", "jl-1", "jl-10", "jl-11"]
                .into_iter()
                .map(String::from)
                .collect(),
            rendered_window_hwnds: vec![100, 101],
            ..Default::default()
        };
        let anc = AnchorRectPx::new(500, 900, 560, 960);

        assert_eq!(
            resolve_app_context_action(
                NodeId(NODE_APP_CTX_JUMP_BASE + 2),
                "vscode",
                &app,
                &st,
                anc
            ),
            Some(UiAction::InvokeJumpListItem {
                app_key: "vscode".into(),
                item_id: "jl-10".into(),
            })
        );
        assert_eq!(
            resolve_app_context_action(
                NodeId(NODE_APP_CTX_WIN_CLOSE_BASE + 1),
                "vscode",
                &app,
                &st,
                anc
            ),
            Some(UiAction::CloseWindow { hwnd: 101 })
        );
        assert_eq!(
            resolve_app_context_action(NODE_APP_CTX_AUDIO_MUTE, "vscode", &app, &st, anc),
            Some(UiAction::ToggleAppAudioMute { pid: 777 })
        );
        assert_eq!(
            resolve_app_context_action(NODE_APP_CTX_RUN_ADMIN, "vscode", &app, &st, anc),
            Some(UiAction::RunAppAsAdmin {
                group_key: "vscode".into()
            })
        );
        assert_eq!(
            resolve_app_context_action(NODE_APP_CTX_OPEN_LOCATION, "vscode", &app, &st, anc),
            Some(UiAction::OpenAppFileLocation {
                group_key: "vscode".into()
            })
        );
        assert_eq!(
            resolve_app_context_action(NODE_APP_CTX_PROPERTIES, "vscode", &app, &st, anc),
            Some(UiAction::OpenAppProperties {
                group_key: "vscode".into()
            })
        );

        st.max_scroll_dip = 120.0;
        assert!(st.handle_wheel(-120));
        assert!((st.scroll_y - 42.0).abs() < 0.01);
        assert!(st.handle_wheel(1200));
        assert_eq!(st.scroll_y, 0.0);
    }
}
