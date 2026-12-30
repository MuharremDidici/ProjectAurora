//! Pure Native System Tray Popover & Live Captured Tray Context Menus (submenus, check/radio
//! marks, right-aligned shortcut keycaps, keyboard navigation, and Pin/Mute/Reveal/Admin/Quit footer).

use aurora_core::{Color, ColorMode, ShellRuntimePreferences, TrayAppMenuSnapshot, TrayMenuItem};
use aurora_design::{InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::actions::{TrayAppOperation, UiAction};
use crate::controls::{accessible_hit_rect, Button, ControlCtx};
use crate::focus::FocusManager;
pub use crate::jump_list_menu::render_app_context_jumplist_menu;
use crate::surface_material::resolve_surface_material;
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
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radii.outer, theme, &mat, true);

    let back_r = RectF::new(rect.x + 8.0, rect.y + 6.0, 22.0, 22.0);
    {
        let mut back_ctx = ControlCtx {
            painter,
            theme,
            dpi_scale,
            text_cache,
            frame: builder,
            focus,
            hovered: nav.hovered_node,
            pressed: nav.pressed_node,
            clip: Some(rect),
            z_index: 8,
        };
        let mut back_btn = Button::new(
            NODE_TRAY_MENU_BACK,
            "",
            HitAction::Invoke(NODE_TRAY_MENU_BACK.0),
        );
        back_btn.icon = Some(IconKind::ChevronLeft);
        back_btn.radius = 6.0;
        back_btn.tooltip = Some("Sistem Tepsisine Dön");
        back_btn.draw(&mut back_ctx, back_r);
    }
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
    painter.draw_hairline_divider(
        rect.x + 10.0,
        rect.y + 33.0,
        rect.right() - 10.0,
        rect.y + 33.0,
        theme,
        dpi_scale,
    );

    let mut y = rect.y + 39.0;
    let footer_h = 38.0;
    let max_y = rect.bottom() - footer_h - 6.0;
    let mut visible_idx = 0usize;

    for (idx, item) in menu.items.iter().enumerate() {
        if item.kind == "separator" {
            if y + 8.0 < max_y {
                painter.draw_hairline_divider(
                    rect.x + 12.0,
                    y + 3.5,
                    rect.right() - 12.0,
                    y + 3.5,
                    theme,
                    dpi_scale,
                );
                y += 8.0;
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
    painter.draw_hairline_divider(rect.x + 10.0, fy, rect.right() - 10.0, fy, theme, dpi_scale);
    let ops = [
        (NodeId(6_301), IconKind::Pin, "Sabitle", false),
        (NodeId(6_302), IconKind::Mute, "Sustur", false),
        (NodeId(6_303), IconKind::Folder, "Konumu Aç", false),
        (NodeId(6_304), IconKind::Bolt, "Yönetici", false),
        (NodeId(6_305), IconKind::Power, "Çıkış", true),
    ];
    let bw = (rect.w - 36.0) / ops.len() as f32;
    let coral = Color::from_hex("#FB7185");
    for (i, (nid, ico, tip, danger)) in ops.iter().enumerate() {
        let br = RectF::new(rect.x + 10.0 + i as f32 * (bw + 4.0), fy + 6.0, bw, 26.0);
        let st = focus.resolve_state(
            *nid,
            nav.hovered_node,
            nav.pressed_node,
            false,
            false,
            false,
        );
        let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let (fill, bd, ink) = if *danger {
            let f = if st == InteractionState::Pressed {
                coral.with_alpha(0.24)
            } else if st == InteractionState::Hover {
                coral.with_alpha(0.16)
            } else {
                coral.with_alpha(0.06)
            };
            let b = if hot {
                coral.with_alpha(0.42)
            } else {
                coral.with_alpha(0.18)
            };
            (f, b, coral)
        } else {
            let f = if st == InteractionState::Pressed {
                theme.control_pressed
            } else if st == InteractionState::Hover {
                theme.control_hover
            } else {
                theme.surface_recessed.with_alpha(0.42)
            };
            let b = if hot {
                theme.border_subtle.with_alpha(0.55)
            } else {
                theme.border_subtle.with_alpha(0.28)
            };
            (
                f,
                b,
                if hot {
                    theme.text_primary
                } else {
                    theme.text_secondary
                },
            )
        };
        painter.fill_rounded_rect(br, 7.0, fill);
        painter.stroke_rounded_rect(br, 7.0, bd, 0.85, false);
        if st.shows_focus_ring() {
            painter.draw_focus_ring(br, 7.0, theme);
        }
        painter.draw_icon(*ico, br.center_x(), br.center_y(), 13.5, ink);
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
    let is_light = theme.color_mode == ColorMode::Light;
    let is_active = matches!(
        st,
        InteractionState::Hover | InteractionState::Pressed | InteractionState::Selected
    );
    // Smooth Apple Sequoia translucent rounded pill highlight (zero harsh neon border).
    if is_active {
        let base_wash = if st == InteractionState::Pressed {
            theme.accent_primary.with_alpha(0.22)
        } else if is_light {
            theme.accent_primary.with_alpha(0.14)
        } else {
            theme.accent_primary.with_alpha(0.16)
        };
        painter.fill_rounded_rect(row_r, radius, base_wash);
        if !theme.is_high_contrast {
            let sheen = Color::WHITE.with_alpha(if is_light { 0.35 } else { 0.055 });
            painter.fill_rect(
                RectF::new(row_r.x + radius, row_r.y + 0.6, row_r.w - radius * 2.0, 0.8),
                sheen,
            );
        }
    }
    if st.shows_focus_ring() {
        painter.draw_focus_ring(row_r, radius, theme);
    }

    let ink = if item.disabled {
        theme.text_disabled
    } else if is_active {
        theme.text_primary
    } else {
        theme.text_primary.with_alpha(0.92)
    };

    if item.checked {
        let check_col = if is_active {
            theme.accent_primary.lerp(theme.text_primary, 0.25)
        } else {
            theme.accent_primary
        };
        painter.draw_icon(
            IconKind::Check,
            row_r.x + 13.0,
            row_r.center_y(),
            11.0,
            check_col,
        );
    } else if item.radio {
        painter.fill_circle(row_r.x + 13.0, row_r.center_y(), 3.0, theme.accent_primary);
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
