//! Pure Native System Tray Popover renderer with real GPU [`IconAtlas`] bitmaps and
//! explicit per-row [`TrayRowHit`] bounds & `HitAction` registration (Bug #3A & Bug #7).

use aurora_core::ShellRuntimePreferences;
use aurora_design::{
    IconLook, InteractionState, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutFrameBuilder, LayoutNode,
    NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::anchor::AnchorRectPx;
use crate::focus::FocusManager;
use crate::snapshot::TrayItemView;
use crate::surface_material::resolve_surface_material;
use crate::tray_popover_views::{draw_tray_grid_tile, draw_tray_list_row};

/// Explicit `HitAction::Custom` tag attached to every System Tray row node (`"TRAY"`).
pub const TRAY_ROW_HIT_TAG: u32 = 0x5452_4159;
/// Segmented view switcher node IDs in the System Tray header (collision-free with `6_000..=6_305`).
pub const NODE_TRAY_VIEW_GRID: NodeId = NodeId(6_310);
pub const NODE_TRAY_VIEW_LIST: NodeId = NodeId(6_311);

pub const TRAY_HEADER_H_DIP: f32 = 44.0;
pub const TRAY_FOOTER_H_DIP: f32 = 26.0;
pub const TRAY_BODY_PAD_Y_DIP: f32 = 8.0;
pub const TRAY_GRID_COLS: usize = 4;
pub const TRAY_GRID_TILE_H_DIP: f32 = 64.0;
pub const TRAY_GRID_GAP_DIP: f32 = 6.0;
pub const TRAY_POPOVER_WIDTH_DIP: f32 = 364.0;
const TRAY_MAX_ITEMS: usize = 100;

/// Retained output of rendering the System Tray popover (hit records + scroll extent).
pub struct TrayPopoverRender {
    pub hits: Vec<TrayRowHit>,
    pub max_scroll_dip: f32,
}

/// Retained System Tray row geometry and canonical key used for exact right-click & click routing.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayRowHit {
    pub node_id: NodeId,
    pub app_key: String,
    pub icon_key: String,
    pub bounds_dip: RectF,
}

/// Computes the exact physical screen-pixel click point anchor for a pointer right-click inside
/// the System Tray popover so `FlyoutKind::TrayContextMenu` opens right next to the user's cursor.
pub fn cursor_click_anchor_px(
    window_origin_px: (i32, i32),
    x_dip: f32,
    y_dip: f32,
    dpi_scale: f32,
) -> AnchorRectPx {
    let s = dpi_scale.max(1.0);
    let click_x = window_origin_px.0 + (x_dip * s).round() as i32;
    let click_y = window_origin_px.1 + (y_dip * s).round() as i32;
    AnchorRectPx::from_point_px(click_x, click_y)
}

/// Renders the System Tray Popover displaying background Windows 11 tray apps with real GPU
/// [`IconAtlas`] bitmaps (monogram fallback ONLY when missing), promote/pin buttons, and explicit
/// [`TrayRowHit`] records carrying each row's exact `app_key` and local `RectF` bounds.
#[allow(clippy::too_many_arguments)]
pub fn render_system_tray_popover(
    painter: &Painter<'_>,
    rect: RectF,
    tray_items: &[TrayItemView],
    global_look: IconLook,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> Vec<TrayRowHit> {
    render_system_tray_popover_with_prefs(
        painter,
        rect,
        tray_items,
        global_look,
        &ShellRuntimePreferences::default(),
        hovered,
        pressed,
        theme,
        focus,
        atlas,
        device_generation,
        dpi_scale,
        text_cache,
        builder,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_system_tray_popover_with_prefs(
    painter: &Painter<'_>,
    rect: RectF,
    tray_items: &[TrayItemView],
    global_look: IconLook,
    prefs: &ShellRuntimePreferences,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> Vec<TrayRowHit> {
    render_system_tray_popover_stateful(
        painter,
        rect,
        tray_items,
        global_look,
        prefs,
        true,
        0.0,
        hovered,
        pressed,
        theme,
        focus,
        atlas,
        device_generation,
        dpi_scale,
        text_cache,
        builder,
    )
    .hits
}

/// Renders ALL background Windows 11 tray apps (up to 100) in either a 4-column Icon Grid
/// (default) or a scrollable detailed List with crisp GPU icons and scrollbar feedback.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_system_tray_popover_stateful(
    painter: &Painter<'_>,
    rect: RectF,
    tray_items: &[TrayItemView],
    global_look: IconLook,
    prefs: &ShellRuntimePreferences,
    view_grid: bool,
    scroll_y: f32,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    device_generation: u64,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) -> TrayPopoverRender {
    let radii = SurfaceRadii::for_flyout();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radii.outer, theme, &mat, true);

    draw_tray_header(
        painter,
        rect,
        tray_items.len(),
        view_grid,
        hovered,
        pressed,
        theme,
        focus,
        dpi_scale,
        text_cache,
        builder,
    );

    let body_vp = rf(
        rect.x + 8.0,
        rect.y + TRAY_HEADER_H_DIP + TRAY_BODY_PAD_Y_DIP,
        (rect.w - 16.0).max(120.0),
        (rect.h - TRAY_HEADER_H_DIP - TRAY_FOOTER_H_DIP - TRAY_BODY_PAD_Y_DIP * 2.0).max(40.0),
    );
    let shown = &tray_items[..tray_items.len().min(TRAY_MAX_ITEMS)];
    let content_h = if shown.is_empty() {
        0.0
    } else if view_grid {
        let rows = shown.len().div_ceil(TRAY_GRID_COLS);
        rows as f32 * TRAY_GRID_TILE_H_DIP + rows.saturating_sub(1) as f32 * TRAY_GRID_GAP_DIP
    } else {
        shown.len() as f32 * 40.0 + shown.len().saturating_sub(1) as f32 * 4.0
    };
    let max_scroll = (content_h - body_vp.h).max(0.0);
    let clamped_scroll = scroll_y.clamp(0.0, max_scroll);
    let needs_sb = max_scroll > 0.5;
    let list_vp = if needs_sb {
        rf(
            body_vp.x,
            body_vp.y,
            (body_vp.w - 8.0).max(100.0),
            body_vp.h,
        )
    } else {
        body_vp
    };

    let mut row_hits = Vec::with_capacity(shown.len());
    painter.push_clip(body_vp);
    if shown.is_empty() {
        painter.draw_icon(
            IconKind::Inbox,
            body_vp.center_x(),
            body_vp.center_y() - 10.0,
            20.0,
            theme.text_muted,
        );
        painter.draw_text_role(
            "Aktif tepsi uygulaması yok",
            rf(body_vp.x, body_vp.center_y() + 8.0, body_vp.w, 18.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    } else if view_grid {
        let pad_x = 4.0;
        let tile_w = ((list_vp.w - pad_x * 2.0 - TRAY_GRID_GAP_DIP * (TRAY_GRID_COLS - 1) as f32)
            / TRAY_GRID_COLS as f32)
            .max(54.0);
        for (idx, item) in shown.iter().enumerate() {
            let col = idx % TRAY_GRID_COLS;
            let row = idx / TRAY_GRID_COLS;
            let tx = list_vp.x + pad_x + col as f32 * (tile_w + TRAY_GRID_GAP_DIP);
            let ty = list_vp.y + row as f32 * (TRAY_GRID_TILE_H_DIP + TRAY_GRID_GAP_DIP)
                - clamped_scroll;
            let tile_r = rf(tx, ty, tile_w, TRAY_GRID_TILE_H_DIP);
            if tile_r.bottom() <= body_vp.y || tile_r.y >= body_vp.bottom() {
                continue;
            }
            let hit = draw_tray_grid_tile(
                painter,
                body_vp,
                tile_r,
                idx,
                item,
                global_look,
                hovered,
                pressed,
                theme,
                focus,
                atlas,
                device_generation,
                dpi_scale,
                text_cache,
                builder,
            );
            row_hits.push(hit);
        }
    } else {
        for (idx, item) in shown.iter().enumerate() {
            let ry = list_vp.y + idx as f32 * 44.0 - clamped_scroll;
            let row_r = rf(list_vp.x + 2.0, ry, (list_vp.w - 4.0).max(100.0), 40.0);
            if row_r.bottom() <= body_vp.y || row_r.y >= body_vp.bottom() {
                continue;
            }
            let hit = draw_tray_list_row(
                painter,
                body_vp,
                row_r,
                idx,
                item,
                global_look,
                hovered,
                pressed,
                theme,
                focus,
                atlas,
                device_generation,
                dpi_scale,
                text_cache,
                builder,
            );
            row_hits.push(hit);
        }
    }
    if needs_sb {
        let track_r = rf(
            body_vp.right() - 4.5,
            body_vp.y + 2.0,
            3.5,
            (body_vp.h - 4.0).max(12.0),
        );
        painter.fill_rounded_rect(track_r, 1.75, theme.border_subtle.with_alpha(0.35));
        let frac = (body_vp.h / content_h.max(1.0)).clamp(0.14, 0.9);
        let thumb_h = (track_r.h * frac).max(18.0);
        let scroll_t = (clamped_scroll / max_scroll.max(1.0)).clamp(0.0, 1.0);
        let thumb_y = track_r.y + (track_r.h - thumb_h) * scroll_t;
        painter.fill_rounded_rect(
            rf(track_r.x, thumb_y, track_r.w, thumb_h),
            1.75,
            theme.border_strong.with_alpha(0.75),
        );
    }
    painter.pop_clip();

    draw_tray_footer(painter, rect, needs_sb, theme, dpi_scale, text_cache);
    TrayPopoverRender {
        hits: row_hits,
        max_scroll_dip: max_scroll,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tray_header(
    painter: &Painter<'_>,
    rect: RectF,
    count: usize,
    view_grid: bool,
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let title_r = rf(rect.x + 14.0, rect.y + 12.0, 128.0, 20.0);
    painter.draw_text_role(
        "Sistem Tepsisi",
        title_r,
        TypeRole::SectionTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    let toggle_r = rf(rect.right() - 12.0 - 56.0, rect.y + 10.0, 56.0, 24.0);
    painter.fill_rounded_rect(toggle_r, 8.0, theme.surface2.with_alpha(0.72));
    painter.stroke_rounded_rect(toggle_r, 8.0, theme.border_subtle, 1.0, false);

    let grid_r = rf(toggle_r.x + 2.0, toggle_r.y + 2.0, 25.0, 20.0);
    let list_r = rf(grid_r.right() + 2.0, toggle_r.y + 2.0, 25.0, 20.0);
    for (id, br, active, is_grid, tip) in [
        (
            NODE_TRAY_VIEW_GRID,
            grid_r,
            view_grid,
            true,
            "Izgara Görünümü",
        ),
        (
            NODE_TRAY_VIEW_LIST,
            list_r,
            !view_grid,
            false,
            "Liste Görünümü",
        ),
    ] {
        let st = focus.resolve_state(id, hovered, pressed, active, false, false);
        let ico_col = if active {
            painter.fill_rounded_rect(br, 6.0, theme.accent_primary);
            theme.accent_ink
        } else {
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                painter.fill_rounded_rect(br, 6.0, theme.control_hover);
            }
            theme.text_secondary
        };
        if is_grid {
            painter.draw_icon(IconKind::Grid, br.center_x(), br.center_y(), 12.0, ico_col);
        } else {
            for dy in [-3.5_f32, 0.0, 3.5] {
                painter.fill_rounded_rect(
                    rf(br.center_x() - 5.5, br.center_y() + dy - 0.75, 11.0, 1.5),
                    0.75,
                    ico_col,
                );
            }
        }
        builder.push_node(LayoutNode {
            id,
            bounds: br,
            clip: Some(rect),
            z_index: 9,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Invoke(id.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, tip, 0).with_state(A11yState {
                checked: active,
                ..Default::default()
            }),
            tooltip: Some(tip.into()),
        });
    }

    let count_lbl = format!("{count} uygulama");
    let pill_w = (count_lbl.chars().count() as f32 * 6.5 + 18.0).clamp(62.0, 118.0);
    let pill_r = rf(toggle_r.x - 8.0 - pill_w, rect.y + 11.0, pill_w, 22.0);
    painter.fill_rounded_rect(pill_r, 11.0, theme.surface2.with_alpha(0.76));
    painter.stroke_rounded_rect(pill_r, 11.0, theme.border_subtle, 1.0, false);
    painter.draw_text_role(
        &count_lbl,
        pill_r,
        TypeRole::ControlNumeric,
        theme.text_secondary,
        TextAlign::Center,
        true,
        false,
        dpi_scale,
        text_cache,
    );

    painter.draw_hairline_divider(
        rect.x + 12.0,
        rect.y + TRAY_HEADER_H_DIP,
        rect.right() - 12.0,
        rect.y + TRAY_HEADER_H_DIP,
        theme,
        dpi_scale,
    );
}

fn draw_tray_footer(
    painter: &Painter<'_>,
    rect: RectF,
    scrollable: bool,
    theme: &ThemeSnapshot,
    dpi_scale: f32,
    text_cache: &mut TextLayoutCache,
) {
    let fy = rect.bottom() - TRAY_FOOTER_H_DIP;
    painter.draw_hairline_divider(rect.x + 12.0, fy, rect.right() - 12.0, fy, theme, dpi_scale);
    painter.draw_text_role(
        "Sol tık: Aç  ·  Sağ tık: Menü",
        rf(rect.x + 14.0, fy + 4.0, rect.w - 86.0, 18.0),
        TypeRole::Caption,
        theme.text_muted,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    if scrollable {
        painter.draw_text_role(
            "Kaydır",
            rf(rect.right() - 68.0, fy + 4.0, 54.0, 18.0),
            TypeRole::Caption,
            theme.accent_primary,
            TextAlign::Right,
            true,
            false,
            dpi_scale,
            text_cache,
        );
    }
}

/// Shared concise panel drawing helper eliminating repetitive `draw_text_role` / `LayoutNode`
/// boilerplate across Pure Native flyout panels (`clipboard_panel`, `calendar_panel`, `flyout_panels`).
pub(crate) struct PanelUi<'a, 'b, 'c>(pub &'a mut crate::controls::ControlCtx<'b, 'c>);

#[inline]
pub(crate) fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF::new(x, y, w, h)
}

#[inline]
pub(crate) fn pick<T>(c: bool, a: T, b: T) -> T {
    if c {
        a
    } else {
        b
    }
}

impl PanelUi<'_, '_, '_> {
    pub(crate) fn put(
        &mut self,
        r: RectF,
        s: &str,
        role: TypeRole,
        col: aurora_core::Color,
        align: TextAlign,
        wrap: bool,
    ) {
        let c = &mut *self.0;
        c.painter.draw_text_role(
            s,
            r,
            role,
            col,
            align,
            true,
            wrap,
            c.dpi_scale,
            c.text_cache,
        );
    }

    pub(crate) fn tl(&mut self, r: RectF, s: &str, role: TypeRole, col: aurora_core::Color) {
        self.put(r, s, role, col, TextAlign::Left, false);
    }

    pub(crate) fn tc(&mut self, r: RectF, s: &str, role: TypeRole, col: aurora_core::Color) {
        self.put(r, s, role, col, TextAlign::Center, false);
    }

    pub(crate) fn tr(&mut self, r: RectF, s: &str, role: TypeRole, col: aurora_core::Color) {
        self.put(r, s, role, col, TextAlign::Right, false);
    }

    pub(crate) fn tw(&mut self, r: RectF, s: &str, col: aurora_core::Color) {
        self.put(r, s, TypeRole::Caption, col, TextAlign::Center, true);
    }

    pub(crate) fn ico(&mut self, k: IconKind, x: f32, y: f32, sz: f32, col: aurora_core::Color) {
        self.0.painter.draw_icon(k, x, y, sz, col);
    }

    pub(crate) fn hline(&mut self, x0: f32, y: f32, x1: f32) {
        let (t, dpi) = (self.0.theme, self.0.dpi_scale);
        self.0.painter.draw_hairline_divider(x0, y, x1, y, t, dpi);
    }

    pub(crate) fn push(
        &mut self,
        id: NodeId,
        bounds: RectF,
        z: i32,
        action: HitAction,
        a11y: A11yNode,
        tip: Option<&str>,
    ) {
        let clip = self.0.clip;
        self.0.frame.push_node(LayoutNode {
            id,
            bounds,
            clip,
            z_index: z,
            interactive: true,
            focusable: true,
            focus_order: None,
            action,
            a11y,
            tooltip: tip.map(Into::into),
        });
    }

    pub(crate) fn btn_node(
        &mut self,
        id: NodeId,
        b: RectF,
        name: String,
        sel: bool,
        tip: Option<&str>,
    ) {
        let st = A11yState {
            selected: sel,
            ..Default::default()
        };
        let z = self.0.z_index;
        self.push(
            id,
            b,
            z,
            HitAction::Invoke(id.0),
            A11yNode::new(A11yRole::Button, name, 0).with_state(st),
            tip,
        );
    }

    pub(crate) fn pill(
        &mut self,
        id: NodeId,
        r: RectF,
        lbl: &str,
        ico: Option<IconKind>,
        pri: bool,
        role: TypeRole,
    ) {
        let st = self.0.state_for(id, false, false, false);
        let sty = self
            .0
            .painter
            .draw_interaction_frame(r, 7.0, st, pri, self.0.theme);
        let ink = sty.ink.with_alpha(sty.ink.a * sty.opacity);
        match (ico, lbl.is_empty()) {
            (Some(ic), true) => self.ico(ic, r.center_x(), r.center_y(), 13.0, ink),
            (Some(ic), false) => {
                self.ico(ic, r.x + 12.0, r.center_y(), 11.5, ink);
                self.tc(
                    rf(r.x + 22.0, r.y, (r.w - 26.0).max(4.0), r.h),
                    lbl,
                    role,
                    ink,
                );
            }
            (None, false) => self.tc(r.inset(4.0, 0.0), lbl, role, ink),
            (None, true) => {}
        }
        let hit = crate::controls::accessible_hit_rect(r);
        self.btn_node(id, hit, lbl.into(), false, None);
    }

    pub(crate) fn input(
        &mut self,
        id: NodeId,
        r: RectF,
        rad: f32,
        inp: &crate::ime_input::ImeTextInput,
        foc: bool,
        a11y: &str,
    ) {
        let hov = self.0.hovered == Some(id);
        let st = pick(
            foc,
            InteractionState::FocusVisible,
            pick(hov, InteractionState::Hover, InteractionState::Default),
        );
        let c = &mut *self.0;
        let _ = inp.render(
            c.painter,
            r,
            rad,
            id,
            a11y,
            TypeRole::Control,
            st,
            c.theme,
            c.dpi_scale,
            c.text_cache,
            c.frame,
        );
    }

    pub(crate) fn del_x(&mut self, id: NodeId, r: RectF, lbl: &str) {
        let hov = self.0.hovered == Some(id);
        let t = self.0.theme;
        if hov {
            self.0
                .painter
                .fill_rounded_rect(r, 5.0, t.state_danger.with_alpha(0.18));
        }
        self.ico(
            IconKind::Close,
            r.center_x(),
            r.center_y(),
            9.5,
            pick(hov, t.state_danger, t.text_muted),
        );
        let hit = crate::controls::accessible_hit_rect(r);
        let z = self.0.z_index + 1;
        self.push(
            id,
            hit,
            z,
            HitAction::Invoke(id.0),
            A11yNode::new(A11yRole::Button, lbl, 0),
            Some(lbl),
        );
    }

    pub(crate) fn btn(&mut self, id: NodeId, r: RectF, lbl: &str, ico: IconKind, pri: bool) {
        let mut b = crate::controls::Button::new(id, lbl, HitAction::Invoke(id.0));
        b.icon = Some(ico);
        b.is_primary = pri;
        b.draw(self.0, r);
    }
}
