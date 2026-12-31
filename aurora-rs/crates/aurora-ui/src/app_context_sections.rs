//! Lower section painters (open windows, Windows shell actions, collapsible `Simge Görünümü`)
//! for the redesigned Aurora Crystal v9 Dock App Context Menu.

use aurora_design::{IconLook, InteractionState, TypeRole};
use aurora_render::{A11yNode, A11yRole, A11yState, HitAction, IconKind, NodeId, RectF, TextAlign};

use crate::app_context_paint::MenuPaintCtx;
use crate::controls::accessible_hit_rect;
use crate::jump_list_menu::{
    AppContextMenuState, ACTION_ROW_H, ACTION_ROW_STEP, ICON_LOOK_TOGGLE_H, ICON_LOOK_TROUGH_H,
    MAX_VISIBLE_OPEN_WINDOWS, MULTI_WIN_ROW_H, MULTI_WIN_ROW_STEP, MULTI_WIN_TITLE_H,
    NODE_APP_CTX_ICON_LOOK_BASE, NODE_APP_CTX_ICON_LOOK_TOGGLE, NODE_APP_CTX_NEW_WINDOW,
    NODE_APP_CTX_OPEN_LOCATION, NODE_APP_CTX_PROPERTIES, NODE_APP_CTX_RUN_ADMIN,
    NODE_APP_CTX_SHOW_ALL_WINDOWS, NODE_APP_CTX_TOGGLE_PIN, NODE_APP_CTX_WIN_CLOSE,
    NODE_APP_CTX_WIN_CLOSE_BASE, NODE_APP_CTX_WIN_FOCUS_BASE, NODE_APP_CTX_WIN_MAX,
    NODE_APP_CTX_WIN_MIN, SINGLE_WIN_BAR_H,
};
use crate::snapshot::DockAppView;
use crate::surface_material::{
    draw_active_segment_pill, draw_icon_medallion, draw_menu_row_bg, draw_recessed_trough,
    popover_card_fill, popover_danger_fill, popover_danger_ink, popover_hairline,
    popover_hover_fill,
};

pub(crate) fn draw_open_windows_section(
    ctx: &mut MenuPaintCtx<'_, '_>,
    mut y: f32,
    app: &DockAppView,
    state: &mut AppContextMenuState,
) -> f32 {
    let rect = ctx.menu_rect;
    let danger = popover_danger_ink(ctx.theme);
    if app.group.windows.len() == 1 {
        let win = &app.group.windows[0];
        state.rendered_window_hwnds.push(win.hwnd);
        let bar_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, SINGLE_WIN_BAR_H);
        let focus_r = RectF::new(bar_r.x, bar_r.y, (bar_r.w - 90.0).max(60.0), bar_r.h);
        let f_nid = NodeId(NODE_APP_CTX_WIN_FOCUS_BASE);
        let f_st = ctx.state(f_nid, false);
        draw_menu_row_bg(ctx.painter, focus_r, 7.5, f_st, false, ctx.theme);
        let dot = if win.is_active {
            ctx.theme.state_success
        } else {
            ctx.theme.text_muted
        };
        // Center dot at `focus_r.x + 16.0` to align optically with every icon medallion centerline.
        ctx.painter
            .fill_circle(focus_r.x + 16.0, focus_r.center_y(), 2.8, dot);
        let title = if win.title.trim().is_empty() {
            app.group.display_name.as_str()
        } else {
            win.title.as_str()
        };
        let ink = if win.is_minimized {
            ctx.theme.text_secondary
        } else {
            ctx.theme.text_primary
        };
        ctx.text(
            title,
            RectF::new(
                focus_r.x + 30.0,
                focus_r.y,
                (focus_r.w - 34.0).max(24.0),
                focus_r.h,
            ),
            TypeRole::Control,
            ink,
            TextAlign::Left,
        );
        ctx.push(
            f_nid,
            (focus_r, rect),
            Some(40),
            HitAction::Invoke(f_nid.0),
            A11yNode::new(A11yRole::MenuItem, title.to_string(), 0),
            None,
        );

        let sx = bar_r.right() - 86.0;
        let buttons = [
            (
                NODE_APP_CTX_WIN_MIN,
                IconKind::Minimize,
                "Simge durumuna küçült",
                false,
            ),
            (
                NODE_APP_CTX_WIN_MAX,
                IconKind::Maximize,
                "Ekranı kapla / geri yükle",
                false,
            ),
            (
                NODE_APP_CTX_WIN_CLOSE,
                IconKind::Close,
                "Pencereyi kapat",
                true,
            ),
        ];
        for (i, (nid, ico, tip, is_close)) in buttons.into_iter().enumerate() {
            let br = RectF::new(sx + i as f32 * 30.0, bar_r.center_y() - 13.0, 26.0, 26.0);
            let st = ctx.state(nid, false);
            let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
            let prs = st == InteractionState::Pressed;
            let fill = if is_close && hot {
                popover_danger_fill(ctx.theme, prs)
            } else if hot {
                popover_hover_fill(ctx.theme, prs)
            } else {
                popover_card_fill(ctx.theme, false)
            };
            let b_ink = if is_close {
                if hot {
                    danger
                } else {
                    danger.with_alpha(0.85)
                }
            } else if hot {
                ctx.theme.text_primary
            } else {
                ctx.theme.text_secondary
            };
            ctx.painter.fill_rounded_rect(br, 7.0, fill);
            ctx.painter
                .stroke_rounded_rect(br, 7.0, popover_hairline(ctx.theme), 0.7, false);
            if st.shows_focus_ring() {
                ctx.painter.draw_focus_ring(br, 7.0, ctx.theme);
            }
            ctx.painter
                .draw_icon(ico, br.center_x(), br.center_y(), 11.5, b_ink);
            ctx.push(
                nid,
                (accessible_hit_rect(br), rect),
                Some(41 + i as u32),
                HitAction::Invoke(nid.0),
                A11yNode::new(A11yRole::Button, tip, 0),
                Some(tip.into()),
            );
        }
        return y + SINGLE_WIN_BAR_H;
    }

    ctx.text(
        "Açık Pencereler",
        RectF::new(rect.x + 14.0, y + 2.0, rect.w - 120.0, 15.0),
        TypeRole::SectionKicker,
        ctx.theme.text_muted,
        TextAlign::Left,
    );
    if app.group.windows.len() > MAX_VISIBLE_OPEN_WINDOWS {
        let all_r = RectF::new(rect.right() - 96.0, y, 84.0, MULTI_WIN_TITLE_H);
        let st = ctx.state(NODE_APP_CTX_SHOW_ALL_WINDOWS, false);
        draw_menu_row_bg(ctx.painter, all_r, 5.5, st, false, ctx.theme);
        ctx.text(
            "Tümünü gör ▸",
            all_r.inset(4.0, 0.0),
            TypeRole::Caption,
            ctx.theme.accent_primary,
            TextAlign::Right,
        );
        ctx.push(
            NODE_APP_CTX_SHOW_ALL_WINDOWS,
            (accessible_hit_rect(all_r), rect),
            Some(39),
            HitAction::Invoke(NODE_APP_CTX_SHOW_ALL_WINDOWS.0),
            A11yNode::new(A11yRole::Button, "Tüm pencereleri gör", 0),
            None,
        );
    }
    y += MULTI_WIN_TITLE_H;

    for (idx, win) in app
        .group
        .windows
        .iter()
        .take(MAX_VISIBLE_OPEN_WINDOWS)
        .enumerate()
    {
        state.rendered_window_hwnds.push(win.hwnd);
        let row_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, MULTI_WIN_ROW_H);
        let focus_r = RectF::new(row_r.x, row_r.y, row_r.w - 28.0, row_r.h);
        let f_nid = NodeId(NODE_APP_CTX_WIN_FOCUS_BASE + idx as u64);
        let f_st = ctx.state(f_nid, false);
        draw_menu_row_bg(ctx.painter, focus_r, 7.0, f_st, false, ctx.theme);
        let dot = if win.is_active {
            ctx.theme.state_success
        } else {
            ctx.theme.text_muted.with_alpha(0.55)
        };
        ctx.painter
            .fill_circle(focus_r.x + 16.0, focus_r.center_y(), 2.6, dot);
        let title = if win.title.trim().is_empty() {
            app.group.display_name.as_str()
        } else {
            win.title.as_str()
        };
        let ink = if win.is_minimized {
            ctx.theme.text_secondary
        } else {
            ctx.theme.text_primary.with_alpha(0.94)
        };
        ctx.text(
            title,
            RectF::new(
                focus_r.x + 30.0,
                focus_r.y,
                (focus_r.w - 34.0).max(32.0),
                focus_r.h,
            ),
            TypeRole::Control,
            ink,
            TextAlign::Left,
        );
        ctx.push(
            f_nid,
            (focus_r, rect),
            Some(40 + idx as u32),
            HitAction::Invoke(f_nid.0),
            A11yNode::new(A11yRole::MenuItem, title.to_string(), 0),
            None,
        );

        let c_nid = NodeId(NODE_APP_CTX_WIN_CLOSE_BASE + idx as u64);
        let c_r = RectF::new(row_r.right() - 24.0, row_r.center_y() - 11.0, 22.0, 22.0);
        let c_st = ctx.state(c_nid, false);
        let c_hot = matches!(c_st, InteractionState::Hover | InteractionState::Pressed);
        if c_hot {
            ctx.painter.fill_rounded_rect(
                c_r,
                6.0,
                popover_danger_fill(ctx.theme, c_st == InteractionState::Pressed),
            );
        }
        ctx.painter.draw_icon(
            IconKind::Close,
            c_r.center_x(),
            c_r.center_y(),
            10.0,
            if c_hot { danger } else { ctx.theme.text_muted },
        );
        ctx.push(
            c_nid,
            (accessible_hit_rect(c_r), rect),
            None,
            HitAction::Invoke(c_nid.0),
            A11yNode::new(A11yRole::Button, "Pencereyi kapat", 0),
            Some("Bu pencereyi kapat".into()),
        );
        y += MULTI_WIN_ROW_STEP;
    }
    y
}

pub(crate) fn draw_app_actions_section(
    ctx: &mut MenuPaintCtx<'_, '_>,
    mut y: f32,
    app: &DockAppView,
    show_local: bool,
) -> f32 {
    let rect = ctx.menu_rect;
    let running = !app.group.windows.is_empty();
    let mut rows: Vec<(NodeId, IconKind, &str, &str, bool)> = Vec::with_capacity(5);
    rows.push((
        NODE_APP_CTX_NEW_WINDOW,
        if running {
            IconKind::Plus
        } else {
            IconKind::ExtLink
        },
        if running {
            "Yeni pencere aç"
        } else {
            "Uygulamayı aç"
        },
        if running { "Shift+Tık" } else { "" },
        true,
    ));
    if show_local {
        rows.push((
            NODE_APP_CTX_RUN_ADMIN,
            IconKind::Shield,
            "Yönetici olarak çalıştır",
            "",
            false,
        ));
        rows.push((
            NODE_APP_CTX_OPEN_LOCATION,
            IconKind::Folder,
            "Dosya konumunu aç",
            "",
            false,
        ));
        rows.push((
            NODE_APP_CTX_PROPERTIES,
            IconKind::Info,
            "Özellikler",
            "",
            false,
        ));
    }
    rows.push((
        NODE_APP_CTX_TOGGLE_PIN,
        IconKind::Pin,
        if app.group.is_pinned {
            "Dock'tan kaldır"
        } else {
            "Dock'a sabitle"
        },
        "",
        false,
    ));

    for (idx, (nid, ico, label, hint, accent)) in rows.into_iter().enumerate() {
        let row_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, ACTION_ROW_H);
        let st = ctx.state(nid, false);
        draw_menu_row_bg(ctx.painter, row_r, 8.0, st, false, ctx.theme);
        let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let ico_col = if accent {
            ctx.theme.accent_primary
        } else if hot {
            ctx.theme.text_primary
        } else {
            ctx.theme.text_secondary
        };
        draw_icon_medallion(
            ctx.painter,
            row_r.x + 16.0,
            row_r.center_y(),
            22.0,
            6.5,
            ico,
            12.0,
            accent,
            false,
            ico_col,
            ctx.theme,
        );
        let txt_col = if hot {
            ctx.theme.text_primary
        } else {
            ctx.theme.text_primary.with_alpha(0.94)
        };
        let h_pad = if hint.is_empty() { 0.0 } else { 58.0 };
        ctx.text(
            label,
            RectF::new(
                row_r.x + 34.0,
                row_r.y,
                (row_r.w - 42.0 - h_pad).max(40.0),
                row_r.h,
            ),
            TypeRole::Control,
            txt_col,
            TextAlign::Left,
        );
        if !hint.is_empty() {
            ctx.text(
                hint,
                RectF::new(row_r.right() - 62.0, row_r.y, 52.0, row_r.h),
                TypeRole::Caption,
                ctx.theme.text_muted,
                TextAlign::Right,
            );
        }
        ctx.push(
            nid,
            (row_r, rect),
            Some(60 + idx as u32),
            HitAction::Invoke(nid.0),
            A11yNode::new(A11yRole::MenuItem, label, 0),
            None,
        );
        y += ACTION_ROW_STEP;
    }
    y
}

pub(crate) fn draw_icon_look_section(
    ctx: &mut MenuPaintCtx<'_, '_>,
    mut y: f32,
    app: &DockAppView,
    global_look: IconLook,
    expanded: bool,
) -> f32 {
    let rect = ctx.menu_rect;
    let active = app.effective_icon_look(global_look);
    let tog_r = RectF::new(rect.x + 7.0, y, rect.w - 14.0, ICON_LOOK_TOGGLE_H);
    let t_st = ctx.state(NODE_APP_CTX_ICON_LOOK_TOGGLE, expanded);
    draw_menu_row_bg(ctx.painter, tog_r, 8.0, t_st, false, ctx.theme);
    let p_col = if expanded {
        ctx.theme.accent_primary
    } else {
        ctx.theme.text_secondary
    };
    draw_icon_medallion(
        ctx.painter,
        tog_r.x + 16.0,
        tog_r.center_y(),
        22.0,
        6.5,
        IconKind::Palette,
        12.0,
        expanded,
        false,
        p_col,
        ctx.theme,
    );
    ctx.text(
        "Simge Görünümü",
        RectF::new(tog_r.x + 34.0, tog_r.y, 130.0, tog_r.h),
        TypeRole::Control,
        ctx.theme.text_primary.with_alpha(0.94),
        TextAlign::Left,
    );
    let pill_r = RectF::new(tog_r.right() - 110.0, tog_r.center_y() - 10.0, 88.0, 20.0);
    ctx.painter
        .fill_rounded_rect(pill_r, 6.0, popover_card_fill(ctx.theme, false));
    ctx.painter
        .stroke_rounded_rect(pill_r, 6.0, popover_hairline(ctx.theme), 0.7, false);
    ctx.text(
        active.display_name(),
        pill_r.inset(4.0, 0.0),
        TypeRole::ChipSecondary,
        ctx.theme.text_secondary,
        TextAlign::Center,
    );
    ctx.painter.draw_icon(
        if expanded {
            IconKind::ChevronDown
        } else {
            IconKind::ChevronRight
        },
        tog_r.right() - 11.0,
        tog_r.center_y(),
        10.5,
        ctx.theme.text_secondary,
    );
    ctx.push(
        NODE_APP_CTX_ICON_LOOK_TOGGLE,
        (tog_r, rect),
        Some(75),
        HitAction::Toggle(NODE_APP_CTX_ICON_LOOK_TOGGLE.0),
        A11yNode::new(A11yRole::Button, "Simge Görünümü", 0).with_state(A11yState {
            checked: expanded,
            ..Default::default()
        }),
        None,
    );
    y += ICON_LOOK_TOGGLE_H;

    if expanded {
        y += 4.0;
        let trough_r = RectF::new(rect.x + 11.0, y, rect.w - 22.0, ICON_LOOK_TROUGH_H);
        draw_recessed_trough(ctx.painter, trough_r, 10.0, ctx.theme);
        let inner = trough_r.inset(3.0, 3.0);
        let (cw, ch) = ((inner.w - 6.0) / 3.0, (inner.h - 3.0) * 0.5);
        for (idx, look) in IconLook::ALL.iter().enumerate() {
            let cr = RectF::new(
                inner.x + (idx % 3) as f32 * (cw + 3.0),
                inner.y + (idx / 3) as f32 * (ch + 3.0),
                cw,
                ch,
            );
            let nid = NodeId(NODE_APP_CTX_ICON_LOOK_BASE + idx as u64);
            let sel = *look == active;
            let st = ctx.state(nid, sel);
            let ink = if sel {
                let a_ink = draw_active_segment_pill(ctx.painter, cr, 7.0, ctx.theme);
                if st.shows_focus_ring() {
                    ctx.painter.draw_focus_ring(cr, 7.0, ctx.theme);
                }
                a_ink
            } else {
                if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                    ctx.painter.fill_rounded_rect(
                        cr,
                        7.0,
                        popover_hover_fill(ctx.theme, st == InteractionState::Pressed),
                    );
                }
                if st.shows_focus_ring() {
                    ctx.painter.draw_focus_ring(cr, 7.0, ctx.theme);
                }
                if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                    ctx.theme.text_primary
                } else {
                    ctx.theme.text_secondary
                }
            };
            ctx.text(
                look.display_name(),
                cr.inset(3.0, 0.0),
                TypeRole::ChipSecondary,
                ink,
                TextAlign::Center,
            );
            let a11y = A11yNode::new(A11yRole::ToggleButton, look.display_name(), 0).with_state(
                A11yState {
                    checked: sel,
                    selected: sel,
                    focused: ctx.focus.focused() == Some(nid),
                    pressed: st == InteractionState::Pressed,
                    ..Default::default()
                },
            );
            ctx.push(
                nid,
                (accessible_hit_rect(cr), rect),
                None,
                HitAction::Toggle(nid.0),
                a11y,
                None,
            );
        }
        y += ICON_LOOK_TROUGH_H;
    }
    y
}
