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
use crate::icon_draw::{draw_atlas_icon_with_fallback, draw_icon_monogram_fallback};
use crate::snapshot::TrayItemView;
use crate::surface_material::resolve_surface_material;

/// Explicit `HitAction::Custom` tag attached to every System Tray row node (`"TRAY"`).
pub const TRAY_ROW_HIT_TAG: u32 = 0x5452_4159;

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
    let radii = SurfaceRadii::for_flyout();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, prefs);
    builder.push_opaque_shell(rect);
    painter.draw_crystal_surface(rect, radii.outer, theme, &mat, true);

    painter.draw_text_role(
        "Sistem Tepsisi",
        RectF::new(rect.x + 14.0, rect.y + 12.0, rect.w - 86.0, 20.0),
        TypeRole::SectionTitle,
        theme.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    painter.draw_text_role(
        &format!("{} uygulama", tray_items.len()),
        RectF::new(rect.right() - 88.0, rect.y + 14.0, 74.0, 16.0),
        TypeRole::ControlNumeric,
        theme.text_secondary,
        TextAlign::Right,
        true,
        false,
        dpi_scale,
        text_cache,
    );
    painter.draw_hairline_divider(
        rect.x + 12.0,
        rect.y + 38.0,
        rect.right() - 12.0,
        rect.y + 38.0,
        theme,
        dpi_scale,
    );

    let mut row_hits = Vec::with_capacity(tray_items.len().min(7));
    let mut y = rect.y + 44.0;
    let row_h = 38.0;
    for (idx, item) in tray_items.iter().take(7).enumerate() {
        let app = &item.app;
        let row_r = RectF::new(rect.x + 8.0, y, rect.w - 16.0, row_h);
        let row_id = NodeId(6_000 + idx as u64 * 2);
        let pin_id = NodeId(6_001 + idx as u64 * 2);
        let st = focus.resolve_state(row_id, hovered, pressed, false, false, false);
        if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            let fill = if st == InteractionState::Pressed {
                theme.control_pressed
            } else {
                theme.control_hover
            };
            painter.fill_rounded_rect(row_r, radii.card, fill);
        }
        if st.shows_focus_ring() {
            painter.draw_focus_ring(row_r, radii.card, theme);
        }

        let badge = RectF::new(row_r.x + 8.0, row_r.center_y() - 12.0, 24.0, 24.0);
        let drew_icon = draw_atlas_icon_with_fallback(
            painter,
            atlas,
            device_generation,
            &[
                item.icon_key.as_str(),
                app.id.as_str(),
                app.executable_path.as_str(),
            ],
            global_look,
            theme,
            badge,
        );
        if !drew_icon {
            draw_icon_monogram_fallback(
                painter,
                badge,
                6.0,
                &app.name,
                "T",
                TypeRole::ChipPrimary,
                theme.accent_primary,
                theme,
                dpi_scale,
                text_cache,
            );
        }

        let sub = if !app.subtitle.is_empty() {
            app.subtitle.clone()
        } else if app.memory_mb > 0 {
            format!("{} MB · Çalışıyor", app.memory_mb)
        } else {
            "Arka planda aktif".to_string()
        };
        painter.draw_text_role(
            &app.name,
            RectF::new(badge.right() + 10.0, row_r.y + 4.0, row_r.w - 84.0, 16.0),
            TypeRole::RowTitle,
            theme.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );
        painter.draw_text_role(
            &sub,
            RectF::new(badge.right() + 10.0, row_r.y + 20.0, row_r.w - 84.0, 14.0),
            TypeRole::Caption,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi_scale,
            text_cache,
        );

        let pin_r = RectF::new(row_r.right() - 32.0, row_r.center_y() - 12.0, 24.0, 24.0);
        let pin_col = if app.is_promoted {
            theme.accent_primary
        } else {
            theme.text_secondary
        };
        painter.draw_icon(
            IconKind::Pin,
            pin_r.center_x(),
            pin_r.center_y(),
            12.0,
            pin_col,
        );

        builder.push_node(LayoutNode {
            id: row_id,
            bounds: row_r,
            clip: Some(rect),
            z_index: 6,
            interactive: true,
            focusable: true,
            focus_order: Some(10 + idx as u32),
            action: HitAction::Custom {
                tag: TRAY_ROW_HIT_TAG,
                id: idx as u64,
            },
            a11y: A11yNode::new(A11yRole::MenuItem, app.name.clone(), 0),
            tooltip: Some(app.tooltip.clone()),
        });
        builder.push_node(LayoutNode {
            id: pin_id,
            bounds: pin_r.outset(2.0, 2.0),
            clip: Some(rect),
            z_index: 8,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(pin_id.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, format!("{} sabitle", app.name), 0)
                .with_state(A11yState {
                    checked: app.is_promoted,
                    ..Default::default()
                }),
            tooltip: Some("Dock'ta Göster".to_string()),
        });
        row_hits.push(TrayRowHit {
            node_id: row_id,
            app_key: app.id.clone(),
            icon_key: item.icon_key.clone(),
            bounds_dip: row_r,
        });
        y += row_h + 2.0;
    }
    row_hits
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
