//! Maps Pure Native `ShellOverlayWindow` `OverlayEvent`s and UIA `A11yCommand`s against
//! retained `LayoutFrame` nodes into typed `aurora_ui::UiAction`s (Bugs #2, #5, and #7).

use aurora_render::HitAction;
use aurora_ui::{
    crown_node_action, dispatch_dock_double_click, dispatch_dock_left_click_with_subhit,
    dispatch_dock_middle_click, dispatch_dock_wheel, UiAction, WindowEvent, NODE_OMNI_ESC,
    NODE_TRAY_MENU_BACK,
};
use aurora_widgets::dock_media_controls_sub_hit;

use crate::commands::drop_shelf_cmds::{
    handle_crown_drag_hover, handle_crown_drag_leave, handle_crown_files_dropped_at,
    open_crown_drop_chooser,
};
use crate::state::AppState;

use super::fullscreen_sync::apply_fullscreen_sync_outcome;
pub use super::node_map::handle_a11y_command;
use super::node_map::{
    handle_key_down_event, handle_right_click_event, map_dock_node, map_hotkey_action,
    map_node_click, push_slider_action,
};
use super::surfaces::{ShellSurfaces, CROWN_WIN_ID, DOCK_WIN_ID_BASE, FLYOUT_WIN_ID, OMNI_WIN_ID};

/// Result of translating a single [`WindowEvent`] into typed actions and overlay flags.
#[derive(Default)]
pub struct DispatchResult {
    pub actions: Vec<UiAction>,
    pub return_flyout_to_parent: bool,
    pub needs_demand_sync: bool,
    pub handled_escape: bool,
    pub dpi_changed: bool,
}

/// Translates a `WindowEvent` (`OverlayEvent`) into typed [`UiAction`]s and updates hover/input state.
pub fn handle_window_event(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    ev: WindowEvent,
    now_ms: u64,
) -> DispatchResult {
    let mut out = DispatchResult::default();
    match ev {
        WindowEvent::Hotkey { id } => {
            if let Some(act) = map_hotkey_action(id) {
                out.actions.push(act);
            }
        }
        WindowEvent::MouseMove {
            win_id,
            x_dip,
            y_dip,
            button_down,
            ..
        } => {
            handle_mouse_move(
                surfaces,
                state,
                win_id,
                x_dip,
                y_dip,
                button_down,
                now_ms,
                &mut out.actions,
            );
        }
        WindowEvent::MouseLeave { win_id } => {
            if win_id == CROWN_WIN_ID {
                if surfaces.crown.window.is_cursor_physically_inside() {
                    return out;
                }
                surfaces.crown.state.on_mouse_leave(now_ms);
                state.bump_crown();
            } else if win_id == FLYOUT_WIN_ID {
                surfaces.flyout.hovered_node = None;
                surfaces.flyout.pressed_node = None;
                surfaces.flyout.menu_nav.hovered_node = None;
                surfaces.flyout.menu_nav.pressed_node = None;
                state.bump_flyout();
            } else if win_id == OMNI_WIN_ID {
                surfaces.omni.hovered_node = None;
                surfaces.omni.pressed_node = None;
                state.bump_flyout();
            } else if let Some(d) = surfaces.docks.iter_mut().find(|d| d.win_id == win_id) {
                d.state.set_pointer(None);
                d.state.clear_hover_hub();
                state.bump_dock();
            }
        }
        WindowEvent::LeftDown {
            win_id,
            x_dip,
            y_dip,
            ..
        } => {
            handle_left_down(surfaces, state, win_id, x_dip, y_dip, &mut out);
        }
        WindowEvent::LeftUp {
            win_id,
            x_dip,
            y_dip,
            shift_down,
            ..
        } => {
            if let Some(d) = surfaces.docks.iter_mut().find(|d| d.win_id == win_id) {
                d.state.pressed_node = None;
                if let Some(act) = d.state.finish_drag() {
                    out.actions.push(act);
                } else {
                    let frame = d.window.current_frame();
                    let act = if let Some(ref lay) = d.last_layout {
                        let sr = d.window.screen_rect_px();
                        dispatch_dock_left_click_with_subhit(
                            &frame,
                            lay,
                            (sr.x, sr.y),
                            d.window.dpi_scale,
                            x_dip,
                            y_dip,
                            shift_down,
                            |slot_rect, kind, variant, x, y| {
                                kind.eq_ignore_ascii_case("media")
                                    .then(|| dock_media_controls_sub_hit(slot_rect, variant, x, y))
                                    .flatten()
                            },
                        )
                    } else {
                        frame
                            .hit_test(x_dip, y_dip)
                            .and_then(|n| map_dock_node(n.id, state))
                    };
                    if let Some(a) = act {
                        out.actions.push(a);
                    }
                }
                state.bump_dock();
            } else if win_id == CROWN_WIN_ID {
                surfaces.crown.state.on_slider_drag_end(now_ms);
                state.bump_crown();
            } else if win_id == FLYOUT_WIN_ID {
                surfaces.flyout.pressed_node = None;
                surfaces.flyout.menu_nav.pressed_node = None;
                state.bump_flyout();
            }
        }
        WindowEvent::DoubleClick {
            win_id,
            x_dip,
            y_dip,
            ..
        } => {
            if let Some(d) = surfaces.docks.iter().find(|d| d.win_id == win_id) {
                if let Some(ref lay) = d.last_layout {
                    let frame = d.window.current_frame();
                    if let Some(act) = dispatch_dock_double_click(&frame, lay, x_dip, y_dip) {
                        out.actions.push(act);
                    }
                }
            }
        }
        WindowEvent::MiddleClick {
            win_id,
            x_dip,
            y_dip,
            ..
        } => {
            if let Some(d) = surfaces.docks.iter().find(|d| d.win_id == win_id) {
                if let Some(ref lay) = d.last_layout {
                    let frame = d.window.current_frame();
                    if let Some(act) = dispatch_dock_middle_click(&frame, lay, x_dip, y_dip) {
                        out.actions.push(act);
                    }
                }
            }
        }
        WindowEvent::RightClick {
            win_id,
            x_dip,
            y_dip,
            ..
        } => handle_right_click_event(surfaces, win_id, x_dip, y_dip, &mut out.actions),
        WindowEvent::Wheel {
            win_id,
            delta,
            x_dip,
            y_dip,
            ..
        } => {
            if win_id == OMNI_WIN_ID && surfaces.omni.open {
                if surfaces.omni.scroll.on_wheel(delta as i16) {
                    state.bump_flyout();
                }
            } else if let Some(d) = surfaces.docks.iter().find(|d| d.win_id == win_id) {
                if let Some(ref lay) = d.last_layout {
                    let frame = d.window.current_frame();
                    if let Some(act) = dispatch_dock_wheel(&frame, lay, x_dip, y_dip, delta) {
                        out.actions.push(act);
                    }
                }
            }
        }
        WindowEvent::KeyDown {
            win_id,
            vk,
            ctrl,
            shift,
        } => {
            let (demand, esc) =
                handle_key_down_event(surfaces, state, win_id, vk, ctrl, shift, &mut out.actions);
            out.needs_demand_sync |= demand;
            out.handled_escape |= esc;
        }
        WindowEvent::CharInput { win_id, ch } => {
            let changed =
                (win_id == OMNI_WIN_ID && surfaces.omni.open && surfaces.omni.input.on_char(ch))
                    || (win_id == FLYOUT_WIN_ID
                        && surfaces.flyout.is_open()
                        && surfaces.flyout.handle_char(ch));
            if changed {
                state.bump_flyout();
            }
        }
        WindowEvent::ImeComposition {
            win_id,
            composition,
            committed,
        } => {
            let changed = (win_id == OMNI_WIN_ID
                && surfaces.omni.open
                && surfaces
                    .omni
                    .input
                    .on_ime_composition(composition.clone(), committed.clone()))
                || (win_id == FLYOUT_WIN_ID
                    && surfaces.flyout.is_open()
                    && surfaces
                        .flyout
                        .handle_ime_composition(composition, committed));
            if changed {
                state.bump_flyout();
            }
        }
        WindowEvent::ImeEnd { win_id } => {
            if win_id == OMNI_WIN_ID && surfaces.omni.open {
                surfaces.omni.input.on_ime_end();
                state.bump_flyout();
            } else if win_id == FLYOUT_WIN_ID && surfaces.flyout.is_open() {
                surfaces.flyout.handle_ime_end();
                state.bump_flyout();
            }
        }
        WindowEvent::DragHover { win_id, x_dip, .. } if win_id == CROWN_WIN_ID => {
            handle_crown_drag_hover(surfaces, state, x_dip);
        }
        WindowEvent::DragLeave { win_id } if win_id == CROWN_WIN_ID => {
            handle_crown_drag_leave(surfaces, state);
        }
        WindowEvent::FilesDroppedAt {
            win_id,
            paths,
            x_dip,
            ..
        } if win_id == CROWN_WIN_ID => {
            if let Some(act) = handle_crown_files_dropped_at(surfaces, state, paths, x_dip) {
                out.actions.push(act);
            }
            out.needs_demand_sync = true;
        }
        WindowEvent::FilesDropped { win_id, paths } => {
            if win_id == CROWN_WIN_ID {
                if open_crown_drop_chooser(surfaces, state, paths) {
                    out.needs_demand_sync = true;
                }
            } else if (DOCK_WIN_ID_BASE..100).contains(&win_id) && !paths.is_empty() {
                out.actions.push(UiAction::DropPinPaths {
                    insert_index: state.shell.pinned_shortcuts.len(),
                    paths,
                });
            }
        }
        WindowEvent::Deactivated { win_id } => {
            if win_id == OMNI_WIN_ID && surfaces.omni.open {
                out.actions.push(UiAction::CloseOmniSearch);
            } else if win_id == FLYOUT_WIN_ID && surfaces.flyout.is_open() {
                out.actions.push(UiAction::CloseActiveOverlay);
            } else if win_id == CROWN_WIN_ID && surfaces.crown.state.on_deactivated() {
                state.crown_expanded = false;
                state.bump_crown();
                out.needs_demand_sync = true;
            }
        }
        WindowEvent::DpiChanged {
            win_id,
            dpi_scale,
            suggested_bounds_px,
        } => {
            if win_id == CROWN_WIN_ID {
                let _ = surfaces.crown.window.apply_bounds_and_dpi(
                    &surfaces.gpu,
                    suggested_bounds_px,
                    dpi_scale,
                );
                surfaces.crown.state.on_bounds_changed(now_ms);
            } else if let Some(d) = surfaces.docks.iter_mut().find(|d| d.win_id == win_id) {
                let _ =
                    d.window
                        .apply_bounds_and_dpi(&surfaces.gpu, suggested_bounds_px, dpi_scale);
            }
            let fs_out = surfaces.sync_fullscreen_visibility(state, false);
            apply_fullscreen_sync_outcome(state, fs_out);
            out.dpi_changed = true;
            state.bump_all();
        }
        _ => {}
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn handle_mouse_move(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    win_id: usize,
    x_dip: f32,
    y_dip: f32,
    button_down: bool,
    now_ms: u64,
    actions: &mut Vec<UiAction>,
) {
    if win_id == CROWN_WIN_ID {
        let frame = surfaces.crown.window.current_frame();
        let hit = frame.hit_test(x_dip, y_dip);
        let next_hov = hit
            .filter(|n| n.id != aurora_ui::NODE_CROWN_TOP_HOVER_BRIDGE)
            .map(|n| n.id);
        let over_island = aurora_ui::is_point_inside_crown_hover_area(&frame, x_dip, y_dip);
        let mut dragging_slider = button_down && surfaces.crown.state.dragging_slider;
        if button_down {
            if let Some(node) = hit {
                if let HitAction::Slider(slider_id) = node.action {
                    dragging_slider = true;
                    let frac = ((x_dip - node.bounds.x) / node.bounds.w.max(1.0)).clamp(0.0, 1.0);
                    push_slider_action(slider_id, frac, state, actions);
                }
            }
        }
        surfaces
            .crown
            .state
            .on_mouse_move(over_island, dragging_slider, now_ms);
        if surfaces.crown.state.hovered_node != next_hov {
            surfaces.crown.state.hovered_node = next_hov;
            state.bump_crown();
        }
    } else if win_id == FLYOUT_WIN_ID {
        let hit = surfaces
            .flyout_win
            .as_ref()
            .and_then(|w| w.current_frame().hit_test(x_dip, y_dip).cloned());
        if button_down {
            if let Some(ref node) = hit {
                if let HitAction::Slider(slider_id) = node.action {
                    let frac = ((x_dip - node.bounds.x) / node.bounds.w.max(1.0)).clamp(0.0, 1.0);
                    push_slider_action(slider_id, frac, state, actions);
                }
            }
        }
        let next_hov = hit.map(|n| n.id);
        if surfaces.flyout.hovered_node != next_hov {
            surfaces.flyout.hovered_node = next_hov;
            surfaces.flyout.menu_nav.hovered_node = next_hov;
            state.bump_flyout();
        }
    } else if win_id == OMNI_WIN_ID {
        let next_hov = surfaces
            .omni_win
            .as_ref()
            .and_then(|w| w.current_frame().hit_test(x_dip, y_dip).map(|n| n.id));
        if surfaces.omni.hovered_node != next_hov {
            surfaces.omni.hovered_node = next_hov;
            state.bump_flyout();
        }
    } else if let Some(d) = surfaces.docks.iter_mut().find(|d| d.win_id == win_id) {
        d.state.set_pointer(Some((x_dip, y_dip)));
        d.state.hovered_node = d
            .window
            .current_frame()
            .hit_test(x_dip, y_dip)
            .map(|n| n.id);
        if let Some(ref lay) = d.last_layout {
            if button_down {
                d.state.update_drag_layout((x_dip, y_dip), lay);
                d.state.clear_hover_hub();
            } else {
                let vm = state.project_shell_view_model(&d.monitor_id);
                d.state.update_hover_hub(lay, &vm, now_ms);
            }
        }
        d.window.scheduler.mark_dirty();
        state.bump_dock();
    }
}

fn handle_left_down(
    surfaces: &mut ShellSurfaces,
    state: &mut AppState,
    win_id: usize,
    x_dip: f32,
    y_dip: f32,
    out: &mut DispatchResult,
) {
    if win_id == CROWN_WIN_ID {
        let frame = surfaces.crown.window.current_frame();
        if let Some(node) = frame.hit_test(x_dip, y_dip) {
            surfaces.crown.state.pressed_node = Some(node.id);
            if let HitAction::Slider(slider_id) = node.action {
                surfaces.crown.state.dragging_slider = true;
                let frac = ((x_dip - node.bounds.x) / node.bounds.w.max(1.0)).clamp(0.0, 1.0);
                push_slider_action(slider_id, frac, state, &mut out.actions);
            } else {
                let vm = state.project_shell_view_model(&surfaces.crown.monitor_id);
                if let Some(act) = crown_node_action(node.id, &vm)
                    .or_else(|| map_node_click(node.id, surfaces, state))
                {
                    out.actions.push(act);
                }
            }
        }
        state.bump_crown();
    } else if win_id == FLYOUT_WIN_ID {
        let had_txt = surfaces.flyout.has_text_focus();
        let hit_info = surfaces.flyout_win.as_ref().and_then(|w| {
            let node = w.current_frame().hit_test(x_dip, y_dip)?.clone();
            Some((node, w.screen_rect_px(), w.dpi_scale))
        });
        if let Some((node, sr, dpi_scale)) = hit_info {
            let nid = node.id;
            surfaces.flyout.pressed_node = Some(nid);
            surfaces.flyout.menu_nav.pressed_node = Some(nid);
            if let HitAction::Slider(slider_id) = node.action {
                let frac = ((x_dip - node.bounds.x) / node.bounds.w.max(1.0)).clamp(0.0, 1.0);
                push_slider_action(slider_id, frac, state, &mut out.actions);
            } else if nid == NODE_TRAY_MENU_BACK {
                out.return_flyout_to_parent = true;
            } else {
                let vm = state.project_shell_view_model(&surfaces.crown.monitor_id);
                if let Some(act) = surfaces
                    .flyout
                    .resolve_panel_action(nid, &vm, (sr.x, sr.y), dpi_scale)
                    .or_else(|| map_node_click(nid, surfaces, state))
                {
                    out.actions.push(act);
                }
            }
        } else if had_txt {
            surfaces.flyout.clear_text_focus();
        }
        surfaces.sync_flyout_text_activation(had_txt);
        state.bump_flyout();
    } else if win_id == OMNI_WIN_ID {
        let hit = surfaces.omni_win.as_ref().map(|w| {
            let frame = w.current_frame();
            let nid = frame.hit_test(x_dip, y_dip).map(|n| n.id);
            let in_card = frame.opaque_shells().is_empty()
                || frame
                    .opaque_shells()
                    .iter()
                    .any(|r| r.contains(x_dip, y_dip));
            (nid, in_card)
        });
        if let Some((Some(nid), _)) = hit {
            if nid == NODE_OMNI_ESC {
                out.actions.push(UiAction::CloseOmniSearch);
            } else if let Some(act) = surfaces.omni.handle_node_click(nid) {
                out.actions.push(act);
            }
        } else if let Some((None, false)) = hit {
            out.actions.push(UiAction::CloseOmniSearch);
        }
        state.bump_flyout();
    } else if let Some(d) = surfaces.docks.iter_mut().find(|d| d.win_id == win_id) {
        d.state.clear_hover_hub();
        let frame = d.window.current_frame();
        if let Some(node) = frame.hit_test(x_dip, y_dip) {
            d.state.pressed_node = Some(node.id);
            if let Some(ref lay) = d.last_layout {
                if let Some(slot) = lay.app_by_node_id(node.id) {
                    d.state.begin_app_drag(slot.app_index, (x_dip, y_dip));
                } else if let Some(wslot) = lay.widget_slots.iter().find(|w| w.node_id == node.id) {
                    d.state
                        .begin_widget_drag(wslot.widget_id.clone(), wslot.zone, (x_dip, y_dip));
                }
            }
        }
        state.bump_dock();
    }
}
