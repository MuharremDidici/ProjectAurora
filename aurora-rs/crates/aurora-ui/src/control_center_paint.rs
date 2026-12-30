//! Adaptive outer shell chrome, floating tab bar, app-monogram notification cards,
//! and battery progress-ring footer for `FlyoutKind::ControlCenter`.

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, MaterialKind, SurfaceRadii, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::control_center::{
    ControlCenterState, ControlCenterStyle, ControlCenterTab, NODE_CC_JUMP_NOTIFS,
    NODE_CC_NOTIF_CLEAR_ALL, NODE_CC_NOTIF_ROW_BASE, NODE_CC_NOTIF_ROW_STRIDE, NODE_CC_QC_BASE,
    NODE_CC_STYLE_CYCLE, NODE_CC_TAB_BASE,
};
use crate::control_center_styles::{
    render_style_aurora_glass, render_style_macos_bento, render_style_windows_fluent,
};
use crate::control_center_styles_b::{render_style_atelier_matte, render_style_compact_command};
use crate::control_center_tabs::{render_cc_mixer_tab, render_cc_notifications_tab};
use crate::control_center_widgets::{app_monogram_color, draw_app_monogram_badge};
use crate::controls::{accessible_hit_rect, Button, ControlCtx};
use crate::crown_control_center::{draw_active_tab_capsule, draw_recessed_trough_shell};
use crate::snapshot::ShellViewModel;
use crate::surface_material::resolve_surface_material;
use crate::tray_popover::{pick, rf, PanelUi};

/// Renders the Control Center with style-tailored material, atmosphere, rim, and texture.
pub(crate) fn render_control_center_ctx(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let style = ControlCenterStyle::from_pref(vm.preferences.effective_control_center_style());
    let t = ctx.theme;
    let outer_r = match style {
        ControlCenterStyle::AuroraGlass => 26.0,
        ControlCenterStyle::WindowsFluent => 20.0,
        ControlCenterStyle::MacosBento => 24.0,
        ControlCenterStyle::AtelierMatte => 16.0,
        ControlCenterStyle::CompactCommand => 12.0,
    };
    let light = t.color_mode == ColorMode::Light;
    let lift_light_mat = |mut mat: aurora_design::MaterialSpec| {
        if light && !t.is_high_contrast {
            let lifted = mat.tint_color.lerp(Color::WHITE, 0.48);
            let alpha = mat.tint_opacity.max(0.92);
            mat.tint_color = lifted.with_alpha(alpha);
            mat.tint_opacity = alpha;
        }
        mat
    };
    ctx.frame.push_opaque_shell(r);
    match style {
        ControlCenterStyle::AtelierMatte => {
            let shell_bg = if light && !t.is_high_contrast {
                t.surface1.lerp(Color::WHITE, 0.48)
            } else {
                t.surface1
            };
            ctx.painter.fill_rounded_rect(r, outer_r, shell_bg);
            let clipped_bg = ctx.painter.push_rounded_clip(r, outer_r);
            ctx.painter.draw_dot_matrix(
                r,
                10.0,
                if light && !t.is_high_contrast {
                    Color::rgba(15, 23, 42, 0.045)
                } else {
                    t.border_subtle.with_alpha(0.24)
                },
            );
            if clipped_bg {
                ctx.painter.pop_rounded_clip();
            }
            ctx.painter.stroke_rounded_rect(
                r,
                outer_r,
                if light && !t.is_high_contrast {
                    Color::rgba(15, 23, 42, 0.09)
                } else {
                    t.border_subtle
                },
                1.0,
                false,
            );
        }
        ControlCenterStyle::CompactCommand => {
            let mat = lift_light_mat(resolve_surface_material(
                MaterialKind::FrostedMica,
                t,
                &vm.preferences,
            ));
            ctx.painter.draw_crystal_surface(r, outer_r, t, &mat, true);
            let clipped_bg = ctx.painter.push_rounded_clip(r, outer_r);
            ctx.painter.draw_cyber_blueprint(
                r,
                t.border_subtle.with_alpha(0.08),
                t.accent_primary.with_alpha(0.70),
                t.accent_secondary.with_alpha(0.65),
            );
            ctx.painter.fill_linear_gradient_rounded(
                rf(r.x + 12.0, r.y, r.w - 24.0, 2.0),
                1.0,
                t.accent_primary,
                t.accent_secondary,
                false,
            );
            if clipped_bg {
                ctx.painter.pop_rounded_clip();
            }
        }
        ControlCenterStyle::AuroraGlass | ControlCenterStyle::MacosBento => {
            let mat = lift_light_mat(resolve_surface_material(
                MaterialKind::LiquidGlass,
                t,
                &vm.preferences,
            ));
            ctx.painter.draw_crystal_surface(r, outer_r, t, &mat, true);
            let clipped_bg = ctx.painter.push_rounded_clip(r, outer_r);
            let (g1_a, g2_a) = if light && !t.is_high_contrast {
                (0.055, 0.04)
            } else {
                (0.14, 0.12)
            };
            ctx.painter.fill_radial_glow(
                r.x + r.w * 0.16,
                r.y + 42.0,
                r.w * 0.52,
                140.0,
                t.accent_primary.with_alpha(g1_a),
            );
            ctx.painter.fill_radial_glow(
                r.right() - r.w * 0.18,
                r.y + 72.0,
                r.w * 0.45,
                120.0,
                t.accent_secondary.with_alpha(g2_a),
            );
            if light && !t.is_high_contrast {
                ctx.painter.draw_line(
                    r.x + outer_r,
                    r.y + 0.85,
                    r.right() - outer_r,
                    r.y + 0.85,
                    Color::WHITE.with_alpha(0.92),
                    1.0,
                    false,
                );
            }
            if clipped_bg {
                ctx.painter.pop_rounded_clip();
            }
            ctx.painter.draw_snell_prism_rim(r, outer_r, t, &mat);
        }
        ControlCenterStyle::WindowsFluent => {
            let mat = lift_light_mat(resolve_surface_material(
                MaterialKind::FrostedMica,
                t,
                &vm.preferences,
            ));
            ctx.painter.draw_crystal_surface(r, outer_r, t, &mat, true);
            ctx.painter.fill_linear_gradient_rounded(
                rf(r.x + 24.0, r.y + 1.0, r.w - 48.0, 1.5),
                1.0,
                Color::WHITE.with_alpha(if light { 0.88 } else { 0.24 }),
                t.accent_primary.with_alpha(if light { 0.14 } else { 0.22 }),
                false,
            );
        }
    }

    let _ = SurfaceRadii::for_flyout();
    let clipped = ctx.painter.push_rounded_clip(r, outer_r);
    let inner = r.inset(13.0, 13.0);
    let tab_rect = rf(inner.x, inner.y, inner.w, 30.0);
    draw_cc_tab_header(
        ctx,
        tab_rect,
        state.active_tab,
        vm.notifications.len(),
        style,
    );

    let footer_h = 34.0;
    let body_top = tab_rect.bottom() + 9.0;
    let body = rf(
        inner.x,
        body_top,
        inner.w,
        (inner.bottom() - footer_h - 8.0 - body_top).max(120.0),
    );
    let footer = rf(inner.x, inner.bottom() - footer_h, inner.w, footer_h);

    match state.active_tab {
        ControlCenterTab::Overview => match style {
            ControlCenterStyle::AuroraGlass => render_style_aurora_glass(ctx, body, state, vm),
            ControlCenterStyle::WindowsFluent => render_style_windows_fluent(ctx, body, state, vm),
            ControlCenterStyle::MacosBento => render_style_macos_bento(ctx, body, state, vm),
            ControlCenterStyle::AtelierMatte => render_style_atelier_matte(ctx, body, state, vm),
            ControlCenterStyle::CompactCommand => {
                render_style_compact_command(ctx, body, state, vm)
            }
        },
        ControlCenterTab::Notifications => render_cc_notifications_tab(ctx, body, state, vm),
        ControlCenterTab::Mixer => render_cc_mixer_tab(ctx, body, state, vm),
    }
    draw_footer_bar(ctx, footer, style, vm);
    if clipped {
        ctx.painter.pop_rounded_clip();
    }
}

fn draw_cc_tab_header(
    ctx: &mut ControlCtx<'_, '_>,
    bar: RectF,
    active: ControlCenterTab,
    notif_count: usize,
    style: ControlCenterStyle,
) {
    let t = ctx.theme;
    let tab_r = match style {
        ControlCenterStyle::AuroraGlass | ControlCenterStyle::MacosBento => 15.0,
        ControlCenterStyle::WindowsFluent => 10.0,
        ControlCenterStyle::AtelierMatte | ControlCenterStyle::CompactCommand => 8.0,
    };
    let cyc_w = 82.0;
    let seg = rf(bar.x, bar.y, (bar.w - cyc_w - 6.0).max(160.0), bar.h);
    draw_recessed_trough_shell(ctx.painter, seg, tab_r, t);

    let gap = 3.0;
    let tw = (seg.w - gap * 4.0) / 3.0;
    let n_lbl = if notif_count > 0 {
        format!("Bildirim · {}", notif_count.min(99))
    } else {
        "Bildirim".into()
    };
    let labels = ["Kontrol", n_lbl.as_str(), "Mikser"];
    let cap_r = (tab_r - 3.0).max(5.0);
    for (idx, (tab, lbl)) in ControlCenterTab::ALL.iter().zip(labels.iter()).enumerate() {
        let tr = rf(
            seg.x + gap + idx as f32 * (tw + gap),
            seg.y + 3.0,
            tw,
            seg.h - 6.0,
        );
        let nid = NodeId(NODE_CC_TAB_BASE + idx as u64);
        let sel = *tab == active;
        let st = ctx.state_for(nid, sel, false, false);
        let ink = if sel {
            draw_active_tab_capsule(ctx.painter, tr, cap_r, t)
        } else {
            if st == InteractionState::Hover || st == InteractionState::Pressed {
                ctx.painter.fill_rounded_rect(tr, cap_r, t.control_hover);
            }
            if st == InteractionState::Hover {
                t.text_primary
            } else {
                t.text_secondary
            }
        };
        if st.shows_focus_ring() {
            ctx.painter.draw_focus_ring(tr, cap_r, t);
        }
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            lbl,
            tr,
            R::ChipSecondary,
            ink,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
        ctx.frame.push_node(LayoutNode {
            id: nid,
            bounds: accessible_hit_rect(tr),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: Some(1 + idx as u32),
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::TabItem, *lbl, 0).with_state(A11yState {
                selected: sel,
                focused: ctx.focus.focused() == Some(nid),
                ..Default::default()
            }),
            tooltip: None,
        });
    }

    let mut b = Button::new(
        NODE_CC_STYLE_CYCLE,
        style.short_label_tr(),
        HitAction::Invoke(NODE_CC_STYLE_CYCLE.0),
    );
    (b.icon, b.radius, b.tooltip) = (Some(IconKind::Sparkles), tab_r, Some("Stil Değiştir"));
    b.draw(ctx, rf(seg.right() + 6.0, bar.y, cyc_w, bar.h));
}

pub(crate) fn draw_notif_preview_strip(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    vm: &ShellViewModel,
    max_rows: usize,
    row_h: f32,
    tactical_bar: bool,
) {
    let t = ctx.theme;
    let total = vm.notifications.len();
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &format!("Bildirimler · {total}"),
        rf(rect.x + 2.0, rect.y, rect.w - 130.0, 22.0),
        R::SectionKicker,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
    if total > 0 {
        let clr = rf(rect.right() - 62.0, rect.y, 62.0, 21.0);
        let mut cb = Button::new(
            NODE_CC_NOTIF_CLEAR_ALL,
            "Temizle",
            HitAction::Invoke(NODE_CC_NOTIF_CLEAR_ALL.0),
        );
        cb.radius = 10.5;
        cb.draw(ctx, clr);
        let mut ab = Button::new(
            NODE_CC_JUMP_NOTIFS,
            "Tümü",
            HitAction::Invoke(NODE_CC_JUMP_NOTIFS.0),
        );
        ab.radius = 10.5;
        ab.draw(ctx, rf(clr.x - 56.0, rect.y, 52.0, 21.0));
    }

    let list_y = rect.y + 26.0;
    if vm.notifications.is_empty() {
        let er = rf(
            rect.x,
            list_y,
            rect.w,
            (rect.bottom() - list_y).clamp(36.0, 56.0),
        );
        ctx.painter
            .fill_rounded_rect(er, 12.0, t.surface_elevated.with_alpha(0.55));
        ctx.painter.draw_icon(
            IconKind::Bell,
            er.x + 20.0,
            er.center_y(),
            13.5,
            t.text_muted,
        );
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            "Yeni bildirim yok — tüm akış temiz.",
            rf(er.x + 36.0, er.y, er.w - 44.0, er.h),
            R::Caption,
            t.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
        return;
    }
    let mut y = list_y;
    for (idx, n) in vm.notifications.iter().take(max_rows).enumerate() {
        if y + row_h > rect.bottom() + 2.0 {
            break;
        }
        draw_notif_card_row(
            ctx,
            rf(rect.x, y, rect.w, row_h),
            idx,
            &n.app_name,
            &n.title,
            &n.body,
            vm.is_notification_app_muted(&n.app_name),
            tactical_bar,
        );
        y += row_h + 5.0;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_notif_card_row(
    ctx: &mut ControlCtx<'_, '_>,
    row: RectF,
    slot_idx: usize,
    app_name: &str,
    title: &str,
    body: &str,
    muted: bool,
    tactical_bar: bool,
) {
    let t = ctx.theme;
    let base = NODE_CC_NOTIF_ROW_BASE + slot_idx as u64 * NODE_CC_NOTIF_ROW_STRIDE;
    let (nid, mid, did) = (NodeId(base), NodeId(base + 1), NodeId(base + 2));
    let bg = if ctx.hovered == Some(nid) {
        t.control_hover
    } else {
        t.surface_elevated.with_alpha(0.76)
    };
    let rad = if tactical_bar { 8.0 } else { 12.0 };
    ctx.painter.fill_rounded_rect(row, rad, bg);
    ctx.painter
        .stroke_rounded_rect(row, rad, t.border_subtle, 1.0, false);

    let text_x = if tactical_bar {
        let bar_col = app_monogram_color(app_name, t);
        ctx.painter.fill_rounded_rect(
            rf(row.x + 3.5, row.y + 6.0, 3.0, row.h - 12.0),
            1.5,
            bar_col,
        );
        row.x + 12.0
    } else {
        let br = if row.h >= 50.0 { 13.5 } else { 11.5 };
        draw_app_monogram_badge(ctx, row.x + 10.0 + br, row.center_y(), br, app_name);
        row.x + 18.0 + br * 2.0
    };

    let head = if title.trim().is_empty() {
        app_name.to_string()
    } else {
        format!("{app_name} · {title}")
    };
    let tw = (row.right() - 56.0 - text_x).max(60.0);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    if row.h <= 38.0 {
        let line = if body.trim().is_empty() {
            head.clone()
        } else {
            format!("{head} — {body}")
        };
        ctx.painter.draw_text_role(
            &line,
            rf(text_x, row.y, tw, row.h),
            R::ChipSecondary,
            t.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
    } else {
        ctx.painter.draw_text_role(
            &head,
            rf(text_x, row.y + 6.0, tw, 16.0),
            R::RowTitle,
            t.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
        ctx.painter.draw_text_role(
            body,
            rf(text_x, row.y + 23.0, tw, (row.h - 28.0).max(14.0)),
            R::Caption,
            t.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
    }
    ctx.frame.push_node(LayoutNode {
        id: nid,
        bounds: rf(row.x, row.y, (row.w - 56.0).max(32.0), row.h),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Invoke(nid.0),
        a11y: A11yNode::new(A11yRole::ListItem, head, 0),
        tooltip: Some("Bildirimi aç".into()),
    });

    let mut u = PanelUi(ctx);
    let mr = rf(row.right() - 48.0, row.center_y() - 12.0, 22.0, 24.0);
    let (mic_ico, mic_col) = pick(
        muted,
        (IconKind::Mute, t.state_warning),
        (IconKind::Bell, t.text_secondary),
    );
    u.ico(mic_ico, mr.center_x(), mr.center_y(), 12.0, mic_col);
    u.push(
        mid,
        accessible_hit_rect(mr),
        u.0.z_index + 1,
        HitAction::Toggle(mid.0),
        A11yNode::new(A11yRole::ToggleButton, format!("{app_name} sustur"), 0),
        Some(if muted { "Sesi aç" } else { "Sustur" }),
    );
    u.del_x(
        did,
        rf(row.right() - 24.0, row.center_y() - 11.0, 20.0, 22.0),
        "Bildirimi kapat",
    );
}

fn draw_footer_bar(
    ctx: &mut ControlCtx<'_, '_>,
    footer: RectF,
    style: ControlCenterStyle,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    ctx.painter.draw_hairline_divider(
        footer.x,
        footer.y,
        footer.right(),
        footer.y,
        t,
        ctx.dpi_scale,
    );
    let (ry, rh) = (footer.y + 5.0, (footer.h - 5.0).max(24.0));
    let cy = ry + rh * 0.5;
    let batt_pct = if vm.metrics.battery_present {
        vm.metrics.battery_percent.min(100)
    } else {
        100
    };
    let batt_col = if vm.metrics.battery_present && batt_pct <= 20 {
        t.state_danger
    } else if vm.metrics.is_charging {
        t.state_success
    } else {
        t.accent_primary
    };
    ctx.painter.draw_progress_ring(
        footer.x + 10.5,
        cy,
        8.5,
        2.3,
        f32::from(batt_pct) / 100.0,
        t.border_subtle,
        batt_col,
    );
    ctx.painter
        .draw_icon(IconKind::Battery, footer.x + 10.5, cy, 8.5, batt_col);
    let batt_lbl = if vm.metrics.battery_present {
        if vm.metrics.is_charging {
            format!("%{batt_pct} · Şarj")
        } else {
            format!("%{batt_pct}")
        }
    } else {
        "AC Güç".into()
    };
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &batt_lbl,
        rf(footer.x + 25.0, ry, 92.0, rh),
        R::ControlNumeric,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );

    let gear_r = rf(footer.right() - 28.0, ry, 28.0, rh);
    let mut gb = Button::new(
        NodeId(NODE_CC_QC_BASE + 7),
        "",
        HitAction::Invoke(NODE_CC_QC_BASE + 7),
    );
    (gb.icon, gb.radius, gb.tooltip) = (
        Some(IconKind::Settings),
        14.0,
        Some("Aurora Ayarlar Stüdyosu"),
    );
    gb.draw(ctx, gear_r);

    let st_w = 148.0;
    let mut sb = Button::new(
        NODE_CC_STYLE_CYCLE,
        style.label_tr(),
        HitAction::Invoke(NODE_CC_STYLE_CYCLE.0),
    );
    (sb.icon, sb.radius, sb.tooltip) = (
        Some(IconKind::Palette),
        14.0,
        Some("Kontrol Merkezi stilini değiştir"),
    );
    sb.draw(ctx, rf(gear_r.x - st_w - 6.0, ry, st_w, rh));
}
