//! Direct2D renderer for the redesigned Aurora Crystal v9 Dock App Context Menu
//! (shell chrome, clickable header with audio mute pill, and scrollable Jump List with live icons).

use aurora_core::{AppJumpListSnapshot, Color, ColorMode, ShellRuntimePreferences};
use aurora_design::{IconLook, InteractionState, SurfaceRadii, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutFrameBuilder, LayoutNode,
    NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::app_context_sections::{
    draw_app_actions_section, draw_icon_look_section, draw_open_windows_section,
};
use crate::controls::accessible_hit_rect;
use crate::focus::FocusManager;
use crate::icon_draw::{draw_atlas_icon_with_fallback, draw_icon_monogram_fallback};
use crate::jump_list_menu::{
    compute_app_context_layout, jump_list_icon_atlas_key, AppContextMenuState, BOTTOM_PAD,
    DIVIDER_GAP_H, FOOTER_CLOSE_H, HEADER_H, JUMP_CAT_GAP_H, JUMP_CAT_TITLE_H, JUMP_ITEM_H,
    JUMP_ITEM_STEP, JUMP_LOADING_H, NODE_APP_CTX_AUDIO_MUTE, NODE_APP_CTX_CLOSE_ALL,
    NODE_APP_CTX_HEADER_OPEN, NODE_APP_CTX_JUMP_BASE,
};
use crate::snapshot::DockAppView;
use crate::surface_material::{
    draw_icon_medallion, draw_menu_row_bg, draw_popover_divider, paint_popover_shell,
    popover_card_fill, popover_danger_fill, popover_danger_ink, popover_hairline,
    popover_hover_fill, popover_icon_pill_fill,
};

/// Shared rendering context eliminating repetitive parameter lists across menu sections.
pub(crate) struct MenuPaintCtx<'a, 'b> {
    pub painter: &'a Painter<'b>,
    pub menu_rect: RectF,
    pub hovered: Option<NodeId>,
    pub pressed: Option<NodeId>,
    pub theme: &'a ThemeSnapshot,
    pub focus: &'a FocusManager,
    pub dpi_scale: f32,
    pub text_cache: &'a mut TextLayoutCache,
    pub builder: &'a mut LayoutFrameBuilder,
}

impl MenuPaintCtx<'_, '_> {
    #[inline]
    pub fn divider(&self, y: f32) {
        draw_popover_divider(
            self.painter,
            self.menu_rect.x + 12.0,
            y,
            self.menu_rect.right() - 12.0,
            self.theme,
            self.dpi_scale,
        );
    }

    #[inline]
    pub fn state(&self, nid: NodeId, selected: bool) -> InteractionState {
        self.focus
            .resolve_state(nid, self.hovered, self.pressed, selected, false, false)
    }

    #[inline]
    pub fn text(&mut self, s: &str, r: RectF, role: TypeRole, col: Color, align: TextAlign) {
        self.painter.draw_text_role(
            s,
            r,
            role,
            col,
            align,
            true,
            false,
            self.dpi_scale,
            self.text_cache,
        );
    }

    #[inline]
    pub fn push(
        &mut self,
        id: NodeId,
        (bounds, clip): (RectF, RectF),
        order: Option<u32>,
        action: HitAction,
        a11y: A11yNode,
        tooltip: Option<String>,
    ) {
        self.builder.push_node(LayoutNode {
            id,
            bounds,
            clip: Some(clip),
            z_index: if order.is_some() { 7 } else { 8 },
            interactive: true,
            focusable: true,
            focus_order: order,
            action,
            a11y,
            tooltip,
        });
    }
}

/// Public compatibility entrypoint rendering the App Context Menu with expanded `IconLook` trough.
#[allow(clippy::too_many_arguments)]
pub fn render_app_context_jumplist_menu(
    painter: &Painter<'_>,
    rect: RectF,
    app: &DockAppView,
    global_look: IconLook,
    jump_list: Option<&AppJumpListSnapshot>,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let mut state = AppContextMenuState {
        icon_look_expanded: true,
        ..Default::default()
    };
    render_app_context_menu_stateful(
        painter,
        rect,
        app,
        global_look,
        &ShellRuntimePreferences::default(),
        jump_list,
        false,
        &mut state,
        (hovered, pressed),
        (theme, focus),
        (atlas, device_generation),
        dpi_scale,
        text_cache,
        builder,
    );
}

/// Renders the full stateful Dock App Context Menu (scrollable Jump List with live Windows icons,
/// open window controls, Windows shell actions, collapsible `Simge Görünümü`, and close footer).
#[allow(clippy::too_many_arguments)]
pub fn render_app_context_menu_stateful(
    painter: &Painter<'_>,
    rect: RectF,
    app: &DockAppView,
    global_look: IconLook,
    prefs: &ShellRuntimePreferences,
    jump_list: Option<&AppJumpListSnapshot>,
    loading: bool,
    state: &mut AppContextMenuState,
    (hovered, pressed): (Option<NodeId>, Option<NodeId>),
    (theme, focus): (&ThemeSnapshot, &FocusManager),
    (atlas, device_generation): (&mut IconAtlas, u64),
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    state.rendered_jump_item_ids.clear();
    state.rendered_window_hwnds.clear();
    paint_popover_shell(
        painter,
        rect,
        SurfaceRadii::for_context_menu().outer,
        theme,
        prefs,
        builder,
    );
    let plan = compute_app_context_layout(
        Some(app),
        jump_list,
        loading,
        state.icon_look_expanded,
        Some(rect.h),
    );
    let mut ctx = MenuPaintCtx {
        painter,
        menu_rect: rect,
        hovered,
        pressed,
        theme,
        focus,
        dpi_scale,
        text_cache,
        builder,
    };
    let mut y = rect.y;

    draw_header(&mut ctx, y, app, global_look, atlas, device_generation);
    y += HEADER_H - 1.0;
    ctx.divider(y);
    y += 1.0;

    if plan.jump_viewport_h > 0.5 {
        if let (false, Some(jl)) = (plan.jump_plan.is_empty(), jump_list) {
            let vp = RectF::new(rect.x, y, rect.w, plan.jump_viewport_h);
            draw_jump_list_section(
                &mut ctx,
                vp,
                jl,
                &plan.jump_plan,
                plan.jump_natural_h,
                state,
                atlas,
                device_generation,
            );
            y += plan.jump_viewport_h;
        } else if plan.jump_loading_shown {
            state.max_scroll_dip = 0.0;
            state.scroll_y = 0.0;
            let row = RectF::new(rect.x + 12.0, y + 2.0, rect.w - 24.0, JUMP_LOADING_H - 4.0);
            draw_icon_medallion(
                ctx.painter,
                row.x + 12.0,
                row.center_y(),
                22.0,
                6.5,
                IconKind::Clock,
                11.5,
                false,
                false,
                ctx.theme.text_muted,
                ctx.theme,
            );
            ctx.text(
                "Son öğeler yükleniyor...",
                RectF::new(row.x + 30.0, row.y, row.w - 34.0, row.h),
                TypeRole::Control,
                ctx.theme.text_muted,
                TextAlign::Left,
            );
            y += JUMP_LOADING_H;
        }
        ctx.divider(y + DIVIDER_GAP_H * 0.5);
        y += DIVIDER_GAP_H;
    } else {
        state.max_scroll_dip = 0.0;
        state.scroll_y = 0.0;
    }

    if !app.group.windows.is_empty() {
        y = draw_open_windows_section(&mut ctx, y, app, state);
        ctx.divider(y + DIVIDER_GAP_H * 0.5);
        y += DIVIDER_GAP_H;
    }
    y = draw_app_actions_section(&mut ctx, y, app, plan.show_local_file_actions);
    ctx.divider(y + DIVIDER_GAP_H * 0.5);
    y += DIVIDER_GAP_H;
    y = draw_icon_look_section(&mut ctx, y, app, global_look, state.icon_look_expanded);

    if !app.group.windows.is_empty() {
        ctx.divider(y + DIVIDER_GAP_H * 0.5);
        y += DIVIDER_GAP_H;
        let close_r = RectF::new(
            rect.x + 7.0,
            y,
            rect.w - 14.0,
            (rect.bottom() - BOTTOM_PAD - y).clamp(26.0, FOOTER_CLOSE_H),
        );
        let lbl = if app.group.windows.len() == 1 {
            "Pencereyi kapat".to_string()
        } else {
            format!("Tüm pencereleri kapat ({})", app.group.windows.len())
        };
        let danger = popover_danger_ink(ctx.theme);
        let st = ctx.state(NODE_APP_CTX_CLOSE_ALL, false);
        draw_menu_row_bg(ctx.painter, close_r, 8.0, st, true, ctx.theme);
        draw_icon_medallion(
            ctx.painter,
            close_r.x + 16.0,
            close_r.center_y(),
            22.0,
            6.5,
            IconKind::Close,
            11.5,
            false,
            true,
            danger,
            ctx.theme,
        );
        ctx.text(
            &lbl,
            RectF::new(
                close_r.x + 34.0,
                close_r.y,
                (close_r.w - 42.0).max(40.0),
                close_r.h,
            ),
            TypeRole::Control,
            danger,
            TextAlign::Left,
        );
        ctx.push(
            NODE_APP_CTX_CLOSE_ALL,
            (close_r, rect),
            Some(90),
            HitAction::Invoke(NODE_APP_CTX_CLOSE_ALL.0),
            A11yNode::new(A11yRole::MenuItem, lbl, 0),
            None,
        );
    }
}

fn draw_header(
    ctx: &mut MenuPaintCtx<'_, '_>,
    y: f32,
    app: &DockAppView,
    global_look: IconLook,
    atlas: &mut IconAtlas,
    device_generation: u64,
) {
    let rect = ctx.menu_rect;
    let has_audio = app.group.audio_pid.is_some();
    let hdr_r = RectF::new(
        rect.x + 6.0,
        y + 5.0,
        rect.w - 12.0 - if has_audio { 36.0 } else { 0.0 },
        HEADER_H - 11.0,
    );
    let h_st = ctx.state(NODE_APP_CTX_HEADER_OPEN, false);
    if matches!(h_st, InteractionState::Hover | InteractionState::Pressed) {
        ctx.painter.fill_rounded_rect(
            hdr_r,
            8.5,
            popover_hover_fill(ctx.theme, h_st == InteractionState::Pressed),
        );
    }
    if h_st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(hdr_r, 8.5, ctx.theme);
    }

    let icon_r = RectF::new(hdr_r.x + 7.0, hdr_r.center_y() - 14.0, 28.0, 28.0);
    let look = app.effective_icon_look(global_look);
    if !draw_atlas_icon_with_fallback(
        ctx.painter,
        atlas,
        device_generation,
        &[
            app.icon_key.as_str(),
            app.group.group_key.as_str(),
            app.group.executable_path.as_str(),
        ],
        look,
        ctx.theme,
        icon_r,
    ) {
        draw_icon_monogram_fallback(
            ctx.painter,
            icon_r,
            7.5,
            &app.group.display_name,
            "A",
            TypeRole::ChipPrimary,
            ctx.theme.accent_primary,
            ctx.theme,
            ctx.dpi_scale,
            ctx.text_cache,
        );
    }

    let tx = icon_r.right() + 10.0;
    let tw = (hdr_r.right() - tx - 6.0).max(40.0);
    ctx.text(
        &app.group.display_name,
        RectF::new(tx, hdr_r.y + 3.0, tw, 18.0),
        TypeRole::RowTitle,
        ctx.theme.text_primary,
        TextAlign::Left,
    );

    let win_len = app.group.windows.len();
    let (status_text, text_x) = if win_len > 0 {
        let dot = if app.group.has_active {
            ctx.theme.state_success
        } else {
            ctx.theme.accent_primary
        };
        ctx.painter.fill_circle(tx + 3.5, hdr_r.y + 29.0, 2.8, dot);
        let label = match (app.group.audio_muted, app.group.audio_volume) {
            (true, Some(_)) => format!("Açık · {win_len} pencere · Sessiz"),
            (false, Some(vol)) => format!("Açık · {win_len} pencere · %{vol}"),
            _ => format!("Açık · {win_len} pencere"),
        };
        (label, tx + 10.0)
    } else if app.group.is_pinned {
        ("Sabitlenmiş · Kapalı".to_string(), tx)
    } else {
        ("Kapalı".to_string(), tx)
    };
    ctx.text(
        &status_text,
        RectF::new(
            text_x,
            hdr_r.y + 21.0,
            (hdr_r.right() - text_x - 4.0).max(20.0),
            15.0,
        ),
        TypeRole::Caption,
        ctx.theme.text_muted,
        TextAlign::Left,
    );
    let tip = if win_len > 0 {
        "Pencereye odaklan"
    } else {
        "Uygulamayı aç"
    };
    ctx.push(
        NODE_APP_CTX_HEADER_OPEN,
        (hdr_r, rect),
        Some(1),
        HitAction::Invoke(NODE_APP_CTX_HEADER_OPEN.0),
        A11yNode::new(A11yRole::Button, app.group.display_name.clone(), 0),
        Some(tip.into()),
    );

    if has_audio {
        let mr = RectF::new(rect.right() - 38.0, y + (HEADER_H - 26.0) * 0.5, 28.0, 26.0);
        let muted = app.group.audio_muted;
        let m_st = ctx.state(NODE_APP_CTX_AUDIO_MUTE, muted);
        let hot = matches!(m_st, InteractionState::Hover | InteractionState::Pressed);
        let fill = if muted {
            popover_danger_fill(ctx.theme, m_st == InteractionState::Pressed)
        } else if hot {
            popover_hover_fill(ctx.theme, m_st == InteractionState::Pressed)
        } else {
            popover_card_fill(ctx.theme, false)
        };
        let ink = if muted {
            popover_danger_ink(ctx.theme)
        } else if hot {
            ctx.theme.text_primary
        } else {
            ctx.theme.text_secondary
        };
        ctx.painter.fill_rounded_rect(mr, 7.5, fill);
        ctx.painter
            .stroke_rounded_rect(mr, 7.5, popover_hairline(ctx.theme), 0.75, false);
        if m_st.shows_focus_ring() {
            ctx.painter.draw_focus_ring(mr, 7.5, ctx.theme);
        }
        ctx.painter.draw_icon(
            if muted {
                IconKind::Mute
            } else {
                IconKind::Volume
            },
            mr.center_x(),
            mr.center_y(),
            13.0,
            ink,
        );
        let m_lbl = if muted { "Sesi aç" } else { "Sesi kapat" };
        ctx.push(
            NODE_APP_CTX_AUDIO_MUTE,
            (accessible_hit_rect(mr), rect),
            Some(2),
            HitAction::Toggle(NODE_APP_CTX_AUDIO_MUTE.0),
            A11yNode::new(A11yRole::ToggleButton, m_lbl, 0).with_state(A11yState {
                checked: muted,
                ..Default::default()
            }),
            Some(if muted {
                "Uygulama sesini aç".into()
            } else {
                "Uygulama sesini kapat".into()
            }),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_jump_list_section(
    ctx: &mut MenuPaintCtx<'_, '_>,
    vp: RectF,
    jl: &AppJumpListSnapshot,
    plan: &[(usize, Vec<usize>)],
    natural_h: f32,
    state: &mut AppContextMenuState,
    atlas: &mut IconAtlas,
    device_generation: u64,
) {
    state.max_scroll_dip = (natural_h - vp.h).max(0.0);
    state.scroll_y = state.scroll_y.clamp(0.0, state.max_scroll_dip);
    let sb_pad = if state.max_scroll_dip > 0.5 { 6.0 } else { 0.0 };

    ctx.painter.push_clip(vp);
    let mut y = vp.y - state.scroll_y;
    let mut seq = 0usize;
    for (pos, (cat_idx, item_indices)) in plan.iter().enumerate() {
        let Some(cat) = jl.categories.get(*cat_idx) else {
            continue;
        };
        if pos > 0 {
            y += JUMP_CAT_GAP_H;
        }
        ctx.text(
            &cat.title,
            RectF::new(vp.x + 14.0, y + 3.0, vp.w - 28.0 - sb_pad, 15.0),
            TypeRole::SectionKicker,
            ctx.theme.text_muted,
            TextAlign::Left,
        );
        y += JUMP_CAT_TITLE_H;
        let is_task = cat.kind.eq_ignore_ascii_case("tasks");
        let fallback_ico = match cat.kind.to_ascii_lowercase().as_str() {
            "tasks" => IconKind::Bolt,
            "pinned" => IconKind::Pin,
            "recent" | "frequent" => IconKind::Clock,
            _ => IconKind::Folder,
        };
        for &item_idx in item_indices {
            let Some(item) = cat.items.get(item_idx) else {
                continue;
            };
            let slot_idx = item
                .id
                .strip_prefix("jl-")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(seq);
            let nid = NodeId(NODE_APP_CTX_JUMP_BASE + seq as u64);
            state.rendered_jump_item_ids.push(item.id.clone());
            let row_r = RectF::new(vp.x + 7.0, y, vp.w - 14.0 - sb_pad, JUMP_ITEM_H);
            if let Some(hit) = row_r.intersect(vp) {
                let st = ctx.state(nid, false);
                draw_menu_row_bg(ctx.painter, row_r, 7.5, st, false, ctx.theme);
                let (cx, cy) = (row_r.x + 16.0, row_r.center_y());
                ctx.painter.fill_rounded_rect(
                    RectF::new(cx - 11.0, cy - 11.0, 22.0, 22.0),
                    6.5,
                    popover_icon_pill_fill(ctx.theme, is_task, false),
                );
                let key = jump_list_icon_atlas_key(slot_idx);
                if !draw_atlas_icon_with_fallback(
                    ctx.painter,
                    atlas,
                    device_generation,
                    &[key.as_str()],
                    IconLook::Original,
                    ctx.theme,
                    RectF::new(cx - 8.0, cy - 8.0, 16.0, 16.0),
                ) {
                    let ico_col = if is_task {
                        ctx.theme.accent_primary
                    } else {
                        ctx.theme.text_secondary
                    };
                    ctx.painter.draw_icon(fallback_ico, cx, cy, 11.5, ico_col);
                }
                ctx.text(
                    &item.title,
                    RectF::new(row_r.x + 34.0, row_r.y, (row_r.w - 42.0).max(32.0), row_r.h),
                    TypeRole::Control,
                    ctx.theme.text_primary.with_alpha(0.94),
                    TextAlign::Left,
                );
                let tip = (!item.target_path.is_empty()).then(|| item.target_path.clone());
                ctx.push(
                    nid,
                    (hit, vp),
                    Some(10 + seq as u32),
                    HitAction::Invoke(nid.0),
                    A11yNode::new(A11yRole::MenuItem, item.title.clone(), 0),
                    tip,
                );
            }
            seq += 1;
            y += JUMP_ITEM_STEP;
        }
    }
    ctx.painter.pop_clip();

    if state.max_scroll_dip > 0.5 && natural_h > vp.h {
        let track_h = (vp.h - 10.0).max(16.0);
        let thumb_h = ((vp.h / natural_h) * track_h).clamp(22.0, track_h);
        let thumb_y = vp.y
            + 5.0
            + (track_h - thumb_h) * (state.scroll_y / state.max_scroll_dip).clamp(0.0, 1.0);
        let col = if ctx.theme.color_mode == ColorMode::Light {
            Color::rgba(15, 23, 42, 0.24)
        } else {
            Color::rgba(255, 255, 255, 0.24)
        };
        ctx.painter.fill_rounded_rect(
            RectF::new(ctx.menu_rect.right() - 5.5, thumb_y, 3.0, thumb_h),
            1.5,
            col,
        );
    }
}
