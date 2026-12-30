//! 4-Tab Expanded Dynamic Island Control Deck (`Canlı Sahne` · `Süper Raf` · `Araçlar` · `Telemetri`).

use aurora_core::{Color, ColorMode};
use aurora_design::{
    pick_readable_ink_color, InteractionState, IslandSilhouetteShape, IslandStyleSpec,
    MaterialKind, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutFrameBuilder, LayoutNode, NodeId,
    Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::crown::{CrownState, CrownTab};
use crate::crown_drop_paint::render_crown_drop_chooser;
use crate::crown_media_stage::{draw_media_stage, draw_refined_slider};
use crate::crown_paint::draw_top_notch_crystal_surface;
use crate::crown_tabs::{render_crown_super_shelf_tab, render_crown_tools_tab};
use crate::crown_tabs_b::{render_crown_telemetry_tab, NODE_CROWN_TAB_BASE};
use crate::focus::FocusManager;
use crate::snapshot::ShellViewModel;
use crate::surface_material::resolve_surface_material;

#[inline]
pub(crate) fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF::new(x, y, w, h)
}

/// Semantic tonal accent family shared across Dynamic Island & Control Center quick tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SemanticTone {
    Teal,
    Sapphire,
    Amethyst,
    Amber,
    Rose,
    Sage,
}

impl SemanticTone {
    pub(crate) fn palette(self, light: bool) -> (Color, Color, Color) {
        // (surface_wash, bar_and_icon_accent, subtle_wave_stroke)
        let (d, l) = match self {
            Self::Teal => (
                ("#0F766E", "#2DD4BF", "#5EEAD4"),
                ("#CCFBF1", "#0D9488", "#0F766E"),
            ),
            Self::Sapphire => (
                ("#1D4ED8", "#60A5FA", "#93C5FD"),
                ("#DBEAFE", "#2563EB", "#1D4ED8"),
            ),
            Self::Amethyst => (
                ("#6D28D9", "#A78BFA", "#C4B5FD"),
                ("#EDE9FE", "#7C3AED", "#6D28D9"),
            ),
            Self::Amber => (
                ("#B45309", "#FBBF24", "#FCD34D"),
                ("#FEF3C7", "#D97706", "#B45309"),
            ),
            Self::Rose => (
                ("#BE123C", "#FB7185", "#FDA4AF"),
                ("#FFE4E6", "#E11D48", "#BE123C"),
            ),
            Self::Sage => (
                ("#047857", "#34D399", "#6EE7B7"),
                ("#D1FAE5", "#059669", "#047857"),
            ),
        };
        let (w, b, s) = if light { l } else { d };
        (Color::from_hex(w), Color::from_hex(b), Color::from_hex(s))
    }
}

/// Paints a RustBar-inspired calm recessed pill capsule for active tabs inside a full-pill trough.
pub(crate) fn draw_recessed_trough_shell(p: &Painter<'_>, bar: RectF, rad: f32, t: &ThemeSnapshot) {
    let light = t.color_mode == ColorMode::Light;
    let bg = if t.is_high_contrast {
        t.surface_recessed
    } else if light {
        Color::BLACK.with_alpha(0.055)
    } else {
        Color::BLACK.with_alpha(0.30)
    };
    p.fill_rounded_rect(bar, rad, bg);
    let rim = if t.is_high_contrast {
        t.border_strong
    } else if light {
        Color::BLACK.with_alpha(0.09)
    } else {
        Color::WHITE.with_alpha(0.09)
    };
    p.stroke_rounded_rect(bar, rad, rim, 0.85, false);
}

/// Paints the active tab's calm soft luminous capsule (subtle accent wash + top catchlight).
pub(crate) fn draw_active_tab_capsule(
    p: &Painter<'_>,
    r: RectF,
    rad: f32,
    t: &ThemeSnapshot,
) -> Color {
    let light = t.color_mode == ColorMode::Light;
    if t.is_high_contrast {
        p.fill_rounded_rect(r, rad, t.accent_primary);
        return pick_readable_ink_color(t.accent_primary);
    }
    let wash_top = t
        .accent_primary
        .lerp(Color::WHITE, if light { 0.70 } else { 0.22 })
        .with_alpha(if light { 0.92 } else { 0.26 });
    let wash_bot = t
        .accent_primary
        .lerp(t.surface_elevated, if light { 0.65 } else { 0.50 })
        .with_alpha(if light { 0.84 } else { 0.18 });
    p.fill_linear_gradient_rounded(r, rad, wash_top, wash_bot, true);
    p.stroke_rounded_rect(
        r,
        rad,
        Color::WHITE.with_alpha(if light { 0.75 } else { 0.18 }),
        0.8,
        false,
    );
    let inset = (rad * 0.75).min(r.w * 0.35);
    p.draw_line(
        r.x + inset,
        r.y + 0.8,
        r.right() - inset,
        r.y + 0.8,
        Color::WHITE.with_alpha(if light { 0.92 } else { 0.38 }),
        0.9,
        false,
    );
    t.text_primary
}

/// Paints a RustBar `island.png`-inspired semantic tonal quick-control card (zero neon outlines).
// Immediate-mode card renderer taking layout, icon, copy, semantic tone, state, and focus order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_semantic_tonal_card(
    ctx: &mut ControlCtx<'_, '_>,
    tr: RectF,
    nid: NodeId,
    icon: IconKind,
    label: &str,
    sub: Option<&str>,
    tone: SemanticTone,
    on: bool,
    focus_order: Option<u32>,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let rad = 13.0_f32;
    let st = ctx.state_for(nid, on, false, false);
    let (wash, bar_col, wave_col) = tone.palette(light);

    let bg_top = if t.is_high_contrast {
        if on {
            t.accent_primary
        } else {
            t.surface1
        }
    } else if on {
        let base = if light {
            wash
        } else {
            Color::from_hex("#0E1422").lerp(wash, 0.56)
        };
        if st == InteractionState::Hover {
            base.lerp(Color::WHITE, 0.08)
        } else {
            base
        }
    } else if st == InteractionState::Hover {
        t.control_hover
    } else if light {
        Color::BLACK.with_alpha(0.045)
    } else {
        Color::from_hex("#111726").with_alpha(0.66)
    };
    let bg_bot = if t.is_high_contrast {
        bg_top
    } else if on {
        if light {
            wash.lerp(Color::WHITE, 0.36)
        } else {
            Color::from_hex("#0B101B").lerp(wash, 0.24)
        }
    } else {
        bg_top.with_alpha(if light { 0.88 } else { 0.58 })
    };

    ctx.painter
        .fill_linear_gradient_rounded(tr, rad, bg_top, bg_bot, true);
    let clipped = ctx.painter.push_rounded_clip(tr, rad);
    if on && !t.is_high_contrast {
        ctx.painter.fill_radial_glow(
            tr.x + 16.0,
            tr.y + 14.0,
            tr.w * 0.62,
            tr.h * 0.72,
            bar_col.with_alpha(if light { 0.22 } else { 0.20 }),
        );
        // Delicate diagonal vector wave lines echoing RustBar `island.png`
        for k in 0..3 {
            let y0 = tr.y + tr.h * (0.48 + k as f32 * 0.14);
            let wc = wave_col.with_alpha(if light { 0.14 } else { 0.10 });
            ctx.painter.draw_line(
                tr.x - 4.0,
                y0 + 10.0,
                tr.center_x(),
                y0 - 4.0,
                wc,
                0.9,
                false,
            );
            ctx.painter.draw_line(
                tr.center_x(),
                y0 - 4.0,
                tr.right() + 4.0,
                y0 + 7.0,
                wc,
                0.9,
                false,
            );
        }
    }
    if clipped {
        ctx.painter.pop_rounded_clip();
    }

    let rim = if t.is_high_contrast {
        if on {
            t.focus_indicator
        } else {
            t.border_strong
        }
    } else if on {
        bar_col.with_alpha(if light { 0.28 } else { 0.24 })
    } else if light {
        Color::BLACK.with_alpha(0.08)
    } else {
        Color::WHITE.with_alpha(0.07)
    };
    ctx.painter.stroke_rounded_rect(tr, rad, rim, 0.85, false);

    // Delicate rounded icon badge + crisp label + optional subtitle
    let bsz = if tr.h >= 56.0 { 22.0 } else { 20.0 };
    let br = rf(tr.x + 8.0, tr.y + 8.0, bsz, bsz);
    let badge_bg = if t.is_high_contrast && on {
        pick_readable_ink_color(t.accent_primary).with_alpha(0.18)
    } else if on {
        bar_col.with_alpha(if light { 0.18 } else { 0.22 })
    } else if light {
        Color::BLACK.with_alpha(0.06)
    } else {
        Color::WHITE.with_alpha(0.07)
    };
    let ico_ink = if t.is_high_contrast && on {
        pick_readable_ink_color(t.accent_primary)
    } else if on {
        if light {
            wave_col
        } else {
            bar_col.lerp(Color::WHITE, 0.28)
        }
    } else {
        t.text_secondary
    };
    ctx.painter.fill_rounded_rect(br, 6.5, badge_bg);
    ctx.painter
        .draw_icon(icon, br.center_x(), br.center_y(), 11.5, ico_ink);

    let txt_ink = if t.is_high_contrast && on {
        pick_readable_ink_color(t.accent_primary)
    } else if on {
        t.text_primary
    } else {
        t.text_secondary
    };
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    let label_y = if sub.is_some() {
        tr.bottom() - 30.0
    } else {
        tr.bottom() - 21.5
    };
    ctx.painter.draw_text_role(
        label,
        rf(tr.x + 8.0, label_y, tr.w - 16.0, 14.0),
        TypeRole::ChipSecondary,
        txt_ink,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
    if let Some(s) = sub {
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            s,
            rf(tr.x + 8.0, tr.bottom() - 17.5, tr.w - 16.0, 11.5),
            TypeRole::MicroBadge,
            if on { t.text_secondary } else { t.text_muted },
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
    }

    // Sleek 2.5 DIP colored bottom status bar (ON only)
    if on {
        let bar_w = (tr.w - 22.0).max(16.0);
        let status_c = if t.is_high_contrast {
            pick_readable_ink_color(t.accent_primary)
        } else {
            bar_col
        };
        ctx.painter.fill_rounded_rect(
            rf(tr.x + 11.0, tr.bottom() - 4.5, bar_w, 2.5),
            1.25,
            status_c,
        );
    } else {
        ctx.painter.fill_rounded_rect(
            rf(tr.x + 11.0, tr.bottom() - 4.0, (tr.w * 0.28).max(12.0), 2.0),
            1.0,
            if light {
                Color::BLACK.with_alpha(0.10)
            } else {
                Color::WHITE.with_alpha(0.12)
            },
        );
    }
    if st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(tr, rad, t);
    }
    ctx.frame.push_node(LayoutNode {
        id: nid,
        bounds: accessible_hit_rect(tr),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order,
        action: HitAction::Toggle(nid.0),
        a11y: A11yNode::new(A11yRole::ToggleButton, label, 0).with_state(A11yState {
            checked: on,
            selected: on,
            focused: ctx.focus.focused() == Some(nid),
            pressed: st == InteractionState::Pressed,
            ..Default::default()
        }),
        tooltip: Some(label.into()),
    });
}

fn draw_soft_toggle_switch(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    id: NodeId,
    label: &str,
    checked: bool,
    focus_order: Option<u32>,
    action: HitAction,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let st = ctx.state_for(id, false, false, false);
    let h = rect.h.clamp(16.0, 20.0);
    let w = rect.w.max(h * 1.85);
    let pill = rf(rect.x, rect.center_y() - h * 0.5, w, h);
    let rad = h * 0.5;
    let bg = if t.is_high_contrast {
        if checked {
            t.accent_primary
        } else {
            t.surface_recessed
        }
    } else if checked {
        t.accent_primary.with_alpha(if light { 0.30 } else { 0.28 })
    } else if st == InteractionState::Hover {
        t.control_hover
    } else if light {
        Color::BLACK.with_alpha(0.08)
    } else {
        Color::WHITE.with_alpha(0.09)
    };
    ctx.painter.fill_rounded_rect(pill, rad, bg);
    let rim = if t.is_high_contrast {
        t.border_strong
    } else if checked {
        t.accent_primary.with_alpha(0.42)
    } else if light {
        Color::BLACK.with_alpha(0.12)
    } else {
        Color::WHITE.with_alpha(0.12)
    };
    ctx.painter.stroke_rounded_rect(pill, rad, rim, 0.8, false);
    let tr = (h - 5.5) * 0.5;
    let tx = if checked {
        pill.right() - rad
    } else {
        pill.x + rad
    };
    let thumb = if checked {
        if t.is_high_contrast {
            pick_readable_ink_color(t.accent_primary)
        } else if light {
            t.accent_primary
        } else {
            Color::from_hex("#F1F5F9")
        }
    } else {
        t.text_secondary
    };
    ctx.painter.fill_circle(tx, pill.center_y(), tr, thumb);
    if st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(pill, rad, t);
    }
    ctx.frame.push_node(LayoutNode {
        id,
        bounds: accessible_hit_rect(pill),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order,
        action,
        a11y: A11yNode::new(A11yRole::ToggleButton, label, 0).with_state(A11yState {
            checked,
            focused: ctx.focus.focused() == Some(id),
            pressed: st == InteractionState::Pressed,
            ..Default::default()
        }),
        tooltip: None,
    });
}

fn draw_elevated_group_card(p: &Painter<'_>, r: RectF, rad: f32, t: &ThemeSnapshot) {
    let light = t.color_mode == ColorMode::Light;
    let fill = if t.is_high_contrast {
        t.surface1
    } else if light {
        Color::WHITE.with_alpha(0.56)
    } else {
        Color::from_hex("#111726").with_alpha(0.52)
    };
    p.fill_rounded_rect(r, rad, fill);
    let rim = if t.is_high_contrast {
        t.border_strong
    } else if light {
        Color::BLACK.with_alpha(0.08)
    } else {
        Color::WHITE.with_alpha(0.08)
    };
    p.stroke_rounded_rect(r, rad, rim, 0.85, false);
    if !t.is_high_contrast {
        p.draw_line(
            r.x + rad,
            r.y + 0.75,
            r.right() - rad,
            r.y + 0.75,
            Color::WHITE.with_alpha(if light { 0.72 } else { 0.14 }),
            0.8,
            false,
        );
    }
}

pub(crate) fn draw_txt(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    text: &str,
    role: TypeRole,
    col: Color,
    align: TextAlign,
    one: bool,
) {
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter
        .draw_text_role(text, r, role, col, align, one, false, dpi, tc);
}

#[inline]
pub(crate) fn txt_p(ctx: &mut ControlCtx<'_, '_>, r: RectF, text: &str, role: TypeRole) {
    draw_txt(
        ctx,
        r,
        text,
        role,
        ctx.theme.text_primary,
        TextAlign::Left,
        true,
    );
}

#[inline]
pub(crate) fn txt_s(ctx: &mut ControlCtx<'_, '_>, r: RectF, text: &str, role: TypeRole) {
    draw_txt(
        ctx,
        r,
        text,
        role,
        ctx.theme.text_secondary,
        TextAlign::Left,
        true,
    );
}

#[inline]
pub(crate) fn txt_r(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    text: &str,
    role: TypeRole,
    col: Color,
) {
    draw_txt(ctx, r, text, role, col, TextAlign::Right, true);
}

// Top-level Dynamic Island composition entrypoint wiring surface chrome, state, and layout builder.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_expanded_control_center(
    painter: &Painter<'_>,
    shell_r: RectF,
    target_r: RectF,
    spec: &IslandStyleSpec,
    dpi_scale: f32,
    vm: &ShellViewModel,
    state: &CrownState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = spec.radii(true);
    let radius = radii
        .outer
        .min(shell_r.w * 0.5)
        .min(shell_r.h * 0.5)
        .max(0.0);
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, &vm.preferences);
    builder.push_opaque_shell(shell_r);
    if spec.shape == IslandSilhouetteShape::TopNotch {
        draw_top_notch_crystal_surface(painter, shell_r, radius, theme, &mat);
    } else {
        painter.draw_crystal_surface(shell_r, radius, theme, &mat, true);
    }

    let clipped = painter.push_rounded_clip(shell_r, radius);
    let mut ctx = ControlCtx {
        painter,
        theme,
        dpi_scale,
        text_cache,
        frame: builder,
        focus,
        hovered: state.hovered_node,
        pressed: state.pressed_node,
        clip: Some(shell_r),
        z_index: 6,
    };

    if state.drop_chooser_open {
        render_crown_drop_chooser(&mut ctx, target_r, radii, state);
        if clipped {
            painter.pop_rounded_clip();
        }
        return;
    }

    let tab_bar = rf(target_r.x + 16.0, target_r.y + 8.0, target_r.w - 32.0, 29.0);
    draw_crown_tab_bar(&mut ctx, tab_bar, state.active_tab);
    let top = target_r.y + 44.0;
    let body = rf(
        target_r.x + 16.0,
        top,
        (target_r.w - 32.0).max(240.0),
        (target_r.bottom() - 11.0 - top).max(120.0),
    );
    match state.active_tab {
        CrownTab::LiveStage => render_live_stage_tab(&mut ctx, body, vm, state.media_stage_mode),
        CrownTab::SuperShelf => render_crown_super_shelf_tab(&mut ctx, body, radii, vm),
        CrownTab::Tools => render_crown_tools_tab(&mut ctx, body, radii, vm),
        CrownTab::Telemetry => render_crown_telemetry_tab(&mut ctx, body, radii, vm, state),
    }
    if clipped {
        painter.pop_rounded_clip();
    }
}

fn draw_crown_tab_bar(ctx: &mut ControlCtx<'_, '_>, bar: RectF, active: CrownTab) {
    let rad = bar.h * 0.5;
    draw_recessed_trough_shell(ctx.painter, bar, rad, ctx.theme);
    let tabs = [
        (CrownTab::LiveStage, IconKind::Headphones),
        (CrownTab::SuperShelf, IconKind::Clip),
        (CrownTab::Tools, IconKind::Bolt),
        (CrownTab::Telemetry, IconKind::Activity),
    ];
    let gap = 3.0;
    let inner = bar.inset(3.0, 3.0);
    let tw = ((inner.w - gap * 3.0) / 4.0).max(60.0);
    let pill_r = inner.h * 0.5;
    for (idx, (tab, ico)) in tabs.iter().enumerate() {
        let tr = rf(inner.x + idx as f32 * (tw + gap), inner.y, tw, inner.h);
        let nid = NodeId(NODE_CROWN_TAB_BASE + idx as u64);
        let sel = *tab == active;
        let st = ctx.state_for(nid, sel, false, false);
        let ink = if sel {
            draw_active_tab_capsule(ctx.painter, tr, pill_r, ctx.theme)
        } else {
            if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
                ctx.painter
                    .fill_rounded_rect(tr, pill_r, ctx.theme.control_hover);
            }
            if st == InteractionState::Hover {
                ctx.theme.text_primary
            } else {
                ctx.theme.text_secondary
            }
        };
        if st.shows_focus_ring() {
            ctx.painter.draw_focus_ring(tr, pill_r, ctx.theme);
        }
        ctx.painter
            .draw_icon(*ico, tr.x + 20.0, tr.center_y(), 12.5, ink);
        draw_txt(
            ctx,
            rf(tr.x + 31.0, tr.y, (tr.w - 37.0).max(16.0), tr.h),
            tab.label(),
            TypeRole::ChipSecondary,
            ink,
            TextAlign::Left,
            true,
        );
        ctx.frame.push_node(LayoutNode {
            id: nid,
            bounds: accessible_hit_rect(tr),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: Some(2 + idx as u32),
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::Button, tab.label(), 0).with_state(A11yState {
                selected: sel,
                focused: ctx.focus.focused() == Some(nid),
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            }),
            tooltip: None,
        });
    }
}

fn render_live_stage_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    vm: &ShellViewModel,
    stage_mode: u8,
) {
    let col_gap = 12.0;
    let lw = (body.w - col_gap) * 0.50;
    let lx = body.x;
    let rx = lx + lw + col_gap;
    let rw = (body.right() - rx).max(160.0);
    draw_live_left(ctx, rf(lx, body.y, lw, body.h), vm, stage_mode);
    draw_live_right(ctx, rf(rx, body.y, rw, body.h), vm);
}

fn draw_live_left(ctx: &mut ControlCtx<'_, '_>, col: RectF, vm: &ShellViewModel, stage_mode: u8) {
    let t = ctx.theme;
    let stage_r = rf(col.x, col.y, col.w, 146.0);
    draw_media_stage(ctx, stage_r, vm, stage_mode);

    let qc = &vm.quick_controls;
    let toggles = [
        (
            NodeId(5_110),
            IconKind::Wifi,
            "Wi-Fi",
            qc.wifi_enabled,
            SemanticTone::Teal,
        ),
        (
            NodeId(5_111),
            IconKind::Bluetooth,
            "Bluetooth",
            qc.bluetooth_enabled,
            SemanticTone::Sapphire,
        ),
        (
            NodeId(5_112),
            IconKind::Moon,
            "Odak",
            qc.focus_mode_enabled,
            SemanticTone::Amethyst,
        ),
        (
            NodeId(5_113),
            IconKind::Coffee,
            "Uyanık",
            qc.keep_awake_enabled,
            SemanticTone::Amber,
        ),
    ];
    let tile_gap = 6.0;
    let tile_w = (col.w - tile_gap * 3.0) / 4.0;
    let tile_y = stage_r.bottom() + 8.0;
    let tile_h = 62.0;
    for (i, (nid, ico, lbl, on, tone)) in toggles.iter().enumerate() {
        let tr = rf(
            col.x + i as f32 * (tile_w + tile_gap),
            tile_y,
            tile_w,
            tile_h,
        );
        draw_semantic_tonal_card(
            ctx,
            tr,
            *nid,
            *ico,
            lbl,
            None,
            *tone,
            *on,
            Some(20 + i as u32),
        );
    }

    let foot_y = tile_y + tile_h + 7.0;
    let priv_on = vm.privacy.camera_active || vm.privacy.mic_active;
    let priv_col = if priv_on {
        t.state_danger
    } else {
        t.state_success
    };
    let priv_lbl = if vm.privacy.camera_active {
        "Kamera Kullanımda"
    } else if vm.privacy.mic_active {
        "Mikrofon Kullanımda"
    } else {
        "Kamera ve Mikrofon Kapalı"
    };
    ctx.painter
        .fill_circle(col.x + 6.0, foot_y + 8.0, 3.2, priv_col);
    txt_p(
        ctx,
        rf(col.x + 14.0, foot_y, col.w - 14.0, 16.0),
        priv_lbl,
        TypeRole::Caption,
    );
    let bt_line = vm
        .bluetooth_devices
        .first()
        .map(|d| format!("{} · %{}", d.name, d.battery_percent))
        .unwrap_or_else(|| "Bağlı Bluetooth aksesuarı yok".into());
    txt_s(
        ctx,
        rf(col.x + 2.0, foot_y + 15.0, col.w - 2.0, 15.0),
        &bt_line,
        TypeRole::Caption,
    );
}

fn draw_live_right(ctx: &mut ControlCtx<'_, '_>, col: RectF, vm: &ShellViewModel) {
    let t = ctx.theme;
    let sys_card = rf(col.x, col.y, col.w, 126.0);
    draw_elevated_group_card(ctx.painter, sys_card, 16.0, t);
    txt_s(
        ctx,
        rf(sys_card.x + 12.0, sys_card.y + 7.0, sys_card.w - 24.0, 14.0),
        "SES VE PARLAKLIK",
        TypeRole::MicroBadge,
    );

    let mon_name = vm
        .monitors_brightness
        .first()
        .map(|m| m.name.as_str())
        .unwrap_or("Ekran Parlaklığı");
    let mon_pct = vm
        .monitors_brightness
        .first()
        .map(|m| m.brightness_percent)
        .unwrap_or(80);
    let m_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    let mic_ico = if vm.audio.is_mic_muted {
        IconKind::MicOff
    } else {
        IconKind::Mic
    };
    let sliders = [
        (
            NodeId(5_201),
            m_ico,
            "Ana Ses",
            vm.audio.master_volume_percent,
            false,
            true,
        ),
        (
            NodeId(5_202),
            mic_ico,
            "Mikrofon",
            vm.audio.mic_volume_percent,
            !vm.audio.mic_supported,
            false,
        ),
        (
            NodeId(5_203),
            IconKind::Sun,
            mon_name,
            mon_pct,
            false,
            false,
        ),
    ];
    for (i, (nid, ico, label, pct, disabled, use_accent)) in sliders.iter().enumerate() {
        let y = sys_card.y + 23.0 + i as f32 * 33.5;
        let rx = sys_card.x + 12.0;
        let rw = sys_card.w - 24.0;
        ctx.painter.draw_icon(
            *ico,
            rx + 7.0,
            y + 7.5,
            12.5,
            if *use_accent {
                t.accent_primary
            } else {
                t.text_secondary
            },
        );
        txt_p(
            ctx,
            rf(rx + 20.0, y, rw - 64.0, 15.0),
            label,
            TypeRole::ChipPrimary,
        );
        txt_r(
            ctx,
            rf(rx + rw - 42.0, y, 42.0, 15.0),
            &format!("{pct}%"),
            TypeRole::ControlNumeric,
            t.text_secondary,
        );
        draw_refined_slider(
            ctx,
            rf(rx, y + 15.0, rw, 14.0),
            *nid,
            label,
            f32::from(*pct) / 100.0,
            *use_accent,
            *disabled,
            Some(30 + i as u32),
            HitAction::Slider(nid.0),
        );
    }

    let mix_y = sys_card.bottom() + 8.0;
    let mix_card = rf(col.x, mix_y, col.w, (col.bottom() - mix_y).max(114.0));
    draw_elevated_group_card(ctx.painter, mix_card, 16.0, t);
    txt_s(
        ctx,
        rf(mix_card.x + 12.0, mix_card.y + 7.0, mix_card.w - 24.0, 14.0),
        "UYGULAMA MİKSERİ",
        TypeRole::MicroBadge,
    );
    for (i, sess) in vm.audio.app_sessions.iter().take(3).enumerate() {
        let y = mix_card.y + 22.0 + i as f32 * 32.5;
        let rx = mix_card.x + 12.0;
        let rw = mix_card.w - 24.0;
        let name = if sess.display_name.is_empty() {
            sess.process_name.as_str()
        } else {
            sess.display_name.as_str()
        };
        txt_p(ctx, rf(rx, y, rw - 88.0, 15.0), name, TypeRole::Control);
        txt_r(
            ctx,
            rf(rx + rw - 86.0, y, 40.0, 15.0),
            &format!("{}%", sess.volume_percent),
            TypeRole::ControlNumeric,
            t.text_secondary,
        );
        draw_soft_toggle_switch(
            ctx,
            rf(rx + rw - 38.0, y - 0.5, 36.0, 16.0),
            NodeId(5_300 + i as u64 * 2),
            name,
            !sess.is_muted,
            Some(40 + i as u32 * 2),
            HitAction::Toggle(u64::from(sess.process_id)),
        );
        draw_refined_slider(
            ctx,
            rf(rx, y + 15.0, rw - 44.0, 13.0),
            NodeId(5_301 + i as u64 * 2),
            name,
            f32::from(sess.volume_percent) / 100.0,
            false,
            sess.is_muted,
            Some(41 + i as u32 * 2),
            HitAction::Slider(u64::from(sess.process_id)),
        );
    }
}
