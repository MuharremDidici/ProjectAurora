//! Pure Native System Tray Popover & Live Captured Tray Context Menus (submenus, check/radio
//! marks, right-aligned shortcut keycaps, keyboard navigation, and Pin/Mute/Reveal/Admin/Quit footer).

use aurora_core::{ShellRuntimePreferences, TrayAppMenuSnapshot, TrayMenuItem};
use aurora_design::{InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::{TrayAppOperation, UiAction};
use crate::controls::accessible_hit_rect;
use crate::focus::FocusManager;
pub use crate::jump_list_menu::render_app_context_jumplist_menu;
use crate::surface_material::{
    draw_menu_row_bg, draw_popover_divider, paint_popover_shell, popover_card_fill,
    popover_danger_fill, popover_danger_ink, popover_hairline, popover_hover_fill,
};
pub use crate::tray_popover::{render_system_tray_popover, TrayRowHit, TRAY_ROW_HIT_TAG};

/// NodeId for the optional "← Sistem Tepsisi" back button in `render_tray_context_menu`.
pub const NODE_TRAY_MENU_BACK: NodeId = NodeId(6_300);

/// Keyboard & submenu traversal state for live native context menus.
#[derive(Debug, Clone, Default)]
pub struct MenuNavigationState {
    pub selected_index: usize,
    pub open_submenu_path: Vec<usize>,
    pub hovered_node: Option<NodeId>,
    pub pressed_node: Option<NodeId>,
}

impl MenuNavigationState {
    pub fn move_selection(&mut self, item_count: usize, down: bool) {
        if item_count == 0 {
            self.selected_index = 0;
            return;
        }
        self.selected_index = if down {
            (self.selected_index + 1) % item_count
        } else if self.selected_index == 0 {
            item_count - 1
        } else {
            self.selected_index - 1
        };
    }

    pub fn open_submenu(&mut self, index: usize) {
        self.open_submenu_path.push(index);
    }

    pub fn close_submenu(&mut self) -> bool {
        self.open_submenu_path.pop().is_some()
    }
}

/// Renders a captured live Windows 11 tray context menu (`TrayAppMenuSnapshot`).
// Entrypoint wires painter, menu snapshot, navigation, theme, focus, and layout builder directly.
#[allow(clippy::too_many_arguments)]
pub fn render_tray_context_menu(
    painter: &Painter<'_>,
    rect: RectF,
    menu: &TrayAppMenuSnapshot,
    nav: &MenuNavigationState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    render_tray_context_menu_with_prefs(
        painter,
        rect,
        menu,
        nav,
        &ShellRuntimePreferences::default(),
        theme,
        focus,
        dpi_scale,
        text_cache,
        builder,
    );
}

// Shared internal entrypoint carries runtime preferences for material resolution.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_tray_context_menu_with_prefs(
    painter: &Painter<'_>,
    rect: RectF,
    menu: &TrayAppMenuSnapshot,
    nav: &MenuNavigationState,
    prefs: &ShellRuntimePreferences,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = SurfaceRadii::for_context_menu();
    paint_popover_shell(painter, rect, radii.outer, theme, prefs, builder);

    let back_r = RectF::new(rect.x + 8.0, rect.y + 6.0, 22.0, 22.0);
    let back_st = focus.resolve_state(
        NODE_TRAY_MENU_BACK,
        nav.hovered_node,
        nav.pressed_node,
        false,
        false,
        false,
    );
    let back_hot = matches!(back_st, InteractionState::Hover | InteractionState::Pressed);
    painter.fill_rounded_rect(
        back_r,
        7.0,
        if back_hot {
            popover_hover_fill(theme, back_st == InteractionState::Pressed)
        } else {
            popover_card_fill(theme, false)
        },
    );
    painter.stroke_rounded_rect(back_r, 7.0, popover_hairline(theme), 0.75, false);
    if back_st.shows_focus_ring() {
        painter.draw_focus_ring(back_r, 7.0, theme);
    }
    painter.draw_icon(
        IconKind::ChevronLeft,
        back_r.center_x(),
        back_r.center_y(),
        11.5,
        if back_hot {
            theme.text_primary
        } else {
            theme.text_secondary
        },
    );
    builder.push_node(LayoutNode {
        id: NODE_TRAY_MENU_BACK,
        bounds: accessible_hit_rect(back_r),
        clip: Some(rect),
        z_index: 8,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Invoke(NODE_TRAY_MENU_BACK.0),
        a11y: A11yNode::new(A11yRole::Button, "Sistem Tepsisine Dön", 0),
        tooltip: Some("Sistem Tepsisine Dön".into()),
    });

    painter.draw_text_role(
        &menu.app_name,
        RectF::new(rect.x + 36.0, rect.y + 8.0, rect.w - 48.0, 18.0),
        TypeRole::RowTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    draw_popover_divider(
        painter,
        rect.x + 12.0,
        rect.y + 33.0,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );

    let mut y = rect.y + 39.0;
    let footer_h = 40.0;
    let max_y = rect.bottom() - footer_h - 6.0;
    let mut visible_idx = 0usize;

    for (idx, item) in menu.items.iter().enumerate() {
        if item.kind == "separator" {
            if y + 9.0 < max_y {
                draw_popover_divider(
                    painter,
                    rect.x + 12.0,
                    y + 4.0,
                    rect.right() - 12.0,
                    theme,
                    dpi_scale,
                );
                y += 9.0;
            }
            continue;
        }
        if y + 28.0 > max_y {
            break;
        }
        let row_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, 28.0);
        let nid = NodeId(6_200 + idx as u64);
        let is_selected = visible_idx == nav.selected_index;
        draw_tray_menu_row(
            painter,
            row_r,
            7.5,
            item,
            nid,
            is_selected,
            nav,
            theme,
            focus,
            dpi_scale,
            text_cache,
            builder,
        );
        visible_idx += 1;
        y += 30.0;
    }

    let fy = rect.bottom() - footer_h;
    draw_popover_divider(
        painter,
        rect.x + 12.0,
        fy,
        rect.right() - 12.0,
        theme,
        dpi_scale,
    );
    let ops = [
        (NodeId(6_301), IconKind::Pin, "Sabitle", false),
        (NodeId(6_302), IconKind::Mute, "Sustur", false),
        (NodeId(6_303), IconKind::Folder, "Konumu Aç", false),
        (NodeId(6_304), IconKind::Bolt, "Yönetici", false),
        (NodeId(6_305), IconKind::Power, "Çıkış", true),
    ];
    let bw = (rect.w - 36.0) / ops.len() as f32;
    let danger_ink = popover_danger_ink(theme);
    for (i, (nid, ico, tip, danger)) in ops.iter().enumerate() {
        let br = RectF::new(rect.x + 10.0 + i as f32 * (bw + 4.0), fy + 7.0, bw, 26.0);
        let st = focus.resolve_state(
            *nid,
            nav.hovered_node,
            nav.pressed_node,
            false,
            false,
            false,
        );
        let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let prs = st == InteractionState::Pressed;
        let (fill, bd, ink) = if *danger {
            let f = if hot {
                popover_danger_fill(theme, prs)
            } else {
                popover_card_fill(theme, false)
            };
            (f, popover_hairline(theme), danger_ink)
        } else {
            let f = if hot {
                popover_hover_fill(theme, prs)
            } else {
                popover_card_fill(theme, false)
            };
            (
                f,
                popover_hairline(theme),
                if hot {
                    theme.text_primary
                } else {
                    theme.text_secondary
                },
            )
        };
        painter.fill_rounded_rect(br, 7.5, fill);
        painter.stroke_rounded_rect(br, 7.5, bd, 0.75, false);
        if st.shows_focus_ring() {
            painter.draw_focus_ring(br, 7.5, theme);
        }
        painter.draw_icon(*ico, br.center_x(), br.center_y(), 13.0, ink);
        builder.push_node(LayoutNode {
            id: *nid,
            bounds: accessible_hit_rect(br),
            clip: Some(rect),
            z_index: 8,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Invoke(nid.0),
            a11y: A11yNode::new(A11yRole::Button, *tip, 0),
            tooltip: Some((*tip).to_string()),
        });
    }
}

/// Maps a tray footer button NodeId back into a typed [`UiAction::TrayAppAction`].
pub fn tray_footer_action(app_id: &str, node_id: NodeId) -> Option<UiAction> {
    let op = match node_id.0 {
        6_301 => TrayAppOperation::TogglePromote,
        6_302 => TrayAppOperation::ToggleMute,
        6_303 => TrayAppOperation::RevealInExplorer,
        6_304 => TrayAppOperation::RunAsAdmin,
        6_305 => TrayAppOperation::QuitApp,
        _ => return None,
    };
    Some(UiAction::TrayAppAction {
        app_id: app_id.to_string(),
        op,
    })
}

// Row painter accepts item metadata, navigation, theme, focus, and retained layout builder.
#[allow(clippy::too_many_arguments)]
fn draw_tray_menu_row(
    painter: &Painter<'_>,
    row_r: RectF,
    radius: f32,
    item: &TrayMenuItem,
    nid: NodeId,
    is_selected: bool,
    nav: &MenuNavigationState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let st = focus.resolve_state(
        nid,
        nav.hovered_node,
        nav.pressed_node,
        is_selected,
        item.disabled,
        false,
    );
    draw_menu_row_bg(painter, row_r, radius, st, false, theme);
    let is_active = matches!(
        st,
        InteractionState::Hover | InteractionState::Pressed | InteractionState::Selected
    );

    let ink = if item.disabled {
        theme.text_disabled
    } else if is_active {
        theme.text_primary
    } else {
        theme.text_primary.with_alpha(0.92)
    };

    if item.checked {
        painter.draw_icon(
            IconKind::Check,
            row_r.x + 13.0,
            row_r.center_y(),
            11.0,
            theme.accent_primary,
        );
    } else if item.radio {
        painter.fill_circle(row_r.x + 13.0, row_r.center_y(), 2.8, theme.accent_primary);
    }

    let role = if item.is_default {
        TypeRole::RowTitle
    } else {
        TypeRole::Control
    };
    painter.draw_text_role(
        &item.label,
        RectF::new(row_r.x + 26.0, row_r.y, (row_r.w - 92.0).max(40.0), row_r.h),
        role,
        ink,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    if !item.shortcut.is_empty() {
        painter.draw_text_role(
            &item.shortcut,
            RectF::new(row_r.right() - 76.0, row_r.y, 64.0, row_r.h),
            TypeRole::ControlNumeric,
            if is_active {
                theme.text_secondary
            } else {
                theme.text_muted
            },
            TextAlign::Right,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }
    if item.kind == "submenu" || !item.children.is_empty() {
        painter.draw_icon(
            IconKind::ChevronRight,
            row_r.right() - 12.0,
            row_r.center_y(),
            10.0,
            theme.text_secondary,
        );
    }

    builder.push_node(LayoutNode {
        id: nid,
        bounds: row_r,
        clip: None,
        z_index: 7,
        interactive: !item.disabled,
        focusable: !item.disabled,
        focus_order: None,
        action: HitAction::Invoke(nid.0),
        a11y: A11yNode::new(A11yRole::MenuItem, item.label.clone(), 0).with_state(A11yState {
            disabled: item.disabled,
            checked: item.checked,
            selected: is_selected,
            ..Default::default()
        }),
        tooltip: None,
    });
}
