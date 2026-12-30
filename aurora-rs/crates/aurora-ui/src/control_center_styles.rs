//! Distinct avant-garde Control Center style renderers 1–3:
//! - Style 1 (`AuroraGlass`): **Tahoe Sıvı Cam** — floating connectivity card + 2×2 glowing
//!   spatial orbs + full liquid-capsule sliders + monogram notifications.
//! - Style 2 (`WindowsFluent`): **Mica Vitrini** — upper recessed notification deck + lower
//!   split-action Fluent 2 tiles + sculpted capsule sliders.
//! - Style 3 (`MacosBento`): **Bento Vitrin** — 3-column bento showcase with side-by-side
//!   vertical liquid-fill glass pill sliders + equalizer media studio capsule.

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::control_center::{
    ControlCenterState, NODE_CC_AUDIO_DRAWER, NODE_CC_AUDIO_OUT_BASE, NODE_CC_MASTER_MUTE,
    NODE_CC_MEDIA_NEXT, NODE_CC_MEDIA_PLAY, NODE_CC_MEDIA_PREV, NODE_CC_OPEN_BT_SETTINGS,
    NODE_CC_OPEN_WIFI_SETTINGS, NODE_CC_POWER_BASE, NODE_CC_QC_BASE, NODE_CC_SLIDER_BRIGHTNESS,
    NODE_CC_SLIDER_MASTER_VOL,
};
use crate::control_center_paint::draw_notif_preview_strip;
use crate::control_center_widgets::{
    draw_liquid_capsule_slider, draw_media_equalizer_bars, draw_vertical_pill_slider,
    draw_wifi_signal_bars,
};
use crate::controls::{accessible_hit_rect, Button, ControlCtx};
use crate::crown_control_center::{
    draw_active_tab_capsule, draw_recessed_trough_shell, draw_semantic_tonal_card, SemanticTone,
};
use crate::snapshot::ShellViewModel;
use crate::tray_popover::rf;

pub(crate) fn primary_brightness(vm: &ShellViewModel) -> u8 {
    vm.monitors_brightness
        .first()
        .map(|m| m.brightness_percent.min(100))
        .unwrap_or(80)
}

pub(crate) fn wifi_subtitle(vm: &ShellViewModel) -> String {
    let qc = &vm.quick_controls;
    if qc.wifi_connected && !qc.wifi_ssid.trim().is_empty() {
        format!("{} · %{}", qc.wifi_ssid, qc.wifi_signal_percent)
    } else if qc.wifi_enabled {
        "Açık".into()
    } else {
        "Bağlı Değil".into()
    }
}

pub(crate) fn bt_subtitle(vm: &ShellViewModel) -> String {
    let connected = vm
        .bluetooth_devices
        .iter()
        .filter(|d| d.is_connected)
        .count();
    if connected > 0 {
        format!("{connected} cihaz bağlı")
    } else if vm.quick_controls.bluetooth_enabled {
        "Açık".into()
    } else {
        "Kapalı".into()
    }
}

// Calm secondary slider primitive with right-side tabular `%` readout outside the capsule
// so percentages align vertically with `draw_liquid_capsule_slider` across all Control Center styles.
#[allow(clippy::too_many_arguments)]
fn draw_calm_capsule_slider(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    slider_id: NodeId,
    icon: IconKind,
    label: &str,
    pct: u8,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let track_r = rf(rect.x, rect.y, (rect.w - 44.0).max(60.0), rect.h);
    let readout_r = rf(track_r.right() + 4.0, rect.y, 40.0, rect.h);
    let rad = track_r.h * 0.5;
    let ratio = f32::from(pct.min(100)) / 100.0;
    let trough = if t.is_high_contrast {
        t.surface_recessed
    } else if light {
        Color::rgba(15, 23, 42, 0.065)
    } else {
        Color::from_hex("#0D1322").with_alpha(0.72)
    };
    ctx.painter.fill_rounded_rect(track_r, rad, trough);
    let fill_w = (track_r.w * ratio).max(if ratio > 0.01 { track_r.h } else { 0.0 });
    let fill_col = if t.is_high_contrast {
        t.accent_primary
    } else {
        t.text_primary.with_alpha(if light { 0.62 } else { 0.76 })
    };
    let fill_end = if t.is_high_contrast {
        t.accent_primary
    } else {
        fill_col.with_alpha(fill_col.a * 0.84)
    };
    if fill_w > 2.0 {
        let clipped = ctx.painter.push_rounded_clip(track_r, rad);
        ctx.painter.fill_linear_gradient_rounded(
            rf(track_r.x, track_r.y, fill_w, track_r.h),
            rad,
            fill_end,
            fill_col,
            false,
        );
        if clipped {
            ctx.painter.pop_rounded_clip();
        }
    }
    ctx.painter.stroke_rounded_rect(
        track_r,
        rad,
        if t.is_high_contrast {
            t.border_strong
        } else if light {
            Color::rgba(15, 23, 42, 0.09)
        } else {
            Color::WHITE.with_alpha(0.09)
        },
        0.85,
        false,
    );
    let icon_ink = if fill_w >= 28.0 {
        pick_readable_ink_color(fill_col)
    } else {
        t.text_primary
    };
    ctx.painter
        .draw_icon(icon, track_r.x + rad, track_r.center_y(), 13.0, icon_ink);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &format!("{pct}%"),
        readout_r,
        R::ControlNumeric,
        t.text_primary,
        TextAlign::Right,
        true,
        false,
        dpi,
        tc,
    );
    ctx.frame.push_node(LayoutNode {
        id: slider_id,
        bounds: track_r,
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Slider(slider_id.0),
        a11y: A11yNode::new(A11yRole::Slider, label, 0).with_value(format!("{pct}%")),
        tooltip: Some(label.into()),
    });
}

// Calm vertical pill slider primitive passes bounds, slider id, icon, label, and percentage directly.
#[allow(clippy::too_many_arguments)]
fn draw_calm_vertical_pill(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    slider_id: NodeId,
    icon: IconKind,
    label: &str,
    pct: u8,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let rad = (rect.w * 0.44).min(20.0);
    let ratio = f32::from(pct.min(100)) / 100.0;
    let trough = if light {
        Color::BLACK.with_alpha(0.055)
    } else {
        Color::from_hex("#0D1322").with_alpha(0.72)
    };
    ctx.painter.fill_rounded_rect(rect, rad, trough);
    let fill_h = (rect.h * ratio).max(if ratio > 0.01 { 26.0 } else { 0.0 });
    let top_c = if t.is_high_contrast {
        t.accent_primary
    } else {
        t.text_primary.with_alpha(if light { 0.62 } else { 0.76 })
    };
    let bot_c = if t.is_high_contrast {
        t.accent_primary
    } else {
        top_c.with_alpha(top_c.a * 0.84)
    };
    let clipped = ctx.painter.push_rounded_clip(rect, rad);
    if fill_h > 2.0 {
        let fr = rf(rect.x, rect.bottom() - fill_h, rect.w, fill_h);
        ctx.painter
            .fill_linear_gradient_rounded(fr, 0.0, top_c, bot_c, true);
        ctx.painter.fill_rounded_rect(
            rf(rect.x + 7.0, fr.y + 3.0, rect.w - 14.0, 2.2),
            1.1,
            Color::WHITE.with_alpha(0.32),
        );
    }
    if clipped {
        ctx.painter.pop_rounded_clip();
    }
    ctx.painter.stroke_rounded_rect(
        rect,
        rad,
        if t.is_high_contrast {
            t.border_strong
        } else if light {
            Color::BLACK.with_alpha(0.09)
        } else {
            Color::WHITE.with_alpha(0.09)
        },
        0.85,
        false,
    );
    let top_ink = if fill_h >= rect.h - 28.0 {
        pick_readable_ink_color(top_c)
    } else {
        t.text_primary
    };
    let bot_ink = if fill_h >= 28.0 {
        pick_readable_ink_color(bot_c)
    } else {
        t.text_primary
    };
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &format!("{pct}%"),
        rf(rect.x, rect.y + 8.0, rect.w, 18.0),
        R::ControlNumeric,
        top_ink,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
    ctx.painter
        .draw_icon(icon, rect.center_x(), rect.bottom() - 19.0, 14.5, bot_ink);
    ctx.frame.push_node(LayoutNode {
        id: slider_id,
        bounds: rect,
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Slider(slider_id.0),
        a11y: A11yNode::new(A11yRole::Slider, label, 0).with_value(format!("{pct}%")),
        tooltip: Some(format!("{label}: %{pct}")),
    });
}

// Medallion connectivity row helper takes geometry, ids, copy, state, tone, and live signal meters.
#[allow(clippy::too_many_arguments)]
fn draw_medallion_conn_row(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    id: NodeId,
    ext_id: Option<NodeId>,
    icon: IconKind,
    title: &str,
    sub: &str,
    active: bool,
    tone: SemanticTone,
    wifi_sig: Option<u8>,
    bt_batt: Option<u8>,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let (_, tone_col, wave_col) = tone.palette(light);
    let st = ctx.state_for(id, active, false, false);
    if st == InteractionState::Hover {
        ctx.painter.fill_rounded_rect(rect, 11.0, t.control_hover);
    }
    let mr = 14.5;
    let mcx = rect.x + 18.0;
    let mcy = rect.center_y();
    let m_bg = if t.is_high_contrast && active {
        t.accent_primary
    } else if active {
        tone_col.with_alpha(if light { 0.18 } else { 0.24 })
    } else if light {
        Color::BLACK.with_alpha(0.06)
    } else {
        Color::WHITE.with_alpha(0.08)
    };
    let m_ink = if t.is_high_contrast && active {
        pick_readable_ink_color(t.accent_primary)
    } else if active {
        if light {
            wave_col
        } else {
            tone_col
        }
    } else {
        t.text_secondary
    };
    if active && !t.is_high_contrast {
        ctx.painter
            .fill_radial_glow(mcx, mcy, mr + 4.0, mr + 4.0, tone_col.with_alpha(0.18));
    }
    ctx.painter.fill_circle(mcx, mcy, mr, m_bg);
    if active && !t.is_high_contrast {
        ctx.painter
            .stroke_circle(mcx, mcy, mr, tone_col.with_alpha(0.32), 0.85, false);
    }
    ctx.painter.draw_icon(icon, mcx, mcy, 13.0, m_ink);

    let reserve_r = if ext_id.is_some() { 26.0 } else { 8.0 };
    let meter_w = if wifi_sig.is_some() || bt_batt.is_some() {
        22.0
    } else {
        0.0
    };
    let tx = mcx + mr + 9.0;
    let tw = (rect.right() - reserve_r - meter_w - tx).max(40.0);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        title,
        rf(tx, rect.center_y() - 14.0, tw, 15.0),
        R::ChipPrimary,
        t.text_primary,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
    ctx.painter.draw_text_role(
        sub,
        rf(tx, rect.center_y() + 1.0, tw, 13.0),
        R::ChipSecondary,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
    if let Some(sig) = wifi_sig {
        draw_wifi_signal_bars(
            ctx.painter,
            rect.right() - reserve_r - 19.0,
            rect.center_y() + 6.5,
            sig,
            tone_col,
            t.border_strong.with_alpha(0.40),
        );
    } else if let Some(batt) = bt_batt {
        ctx.painter.draw_progress_ring(
            rect.right() - reserve_r - 10.0,
            rect.center_y(),
            8.0,
            2.2,
            f32::from(batt.min(100)) / 100.0,
            t.border_subtle,
            if batt <= 20 {
                t.state_danger
            } else {
                t.state_success
            },
        );
    }
    let main_w = if ext_id.is_some() {
        (rect.w - 24.0).max(28.0)
    } else {
        rect.w
    };
    ctx.frame.push_node(LayoutNode {
        id,
        bounds: rf(rect.x, rect.y, main_w, rect.h),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Toggle(id.0),
        a11y: A11yNode::new(A11yRole::ToggleButton, title, 0).with_state(A11yState {
            checked: active,
            selected: active,
            ..Default::default()
        }),
        tooltip: Some(sub.into()),
    });
    if let Some(eid) = ext_id {
        let er = rf(rect.right() - 22.0, rect.y + 4.0, 20.0, rect.h - 8.0);
        if ctx.hovered == Some(eid) {
            ctx.painter.fill_rounded_rect(er, 6.0, t.control_hover);
        }
        ctx.painter.draw_icon(
            IconKind::ChevronRight,
            er.center_x(),
            er.center_y(),
            11.5,
            t.text_secondary,
        );
        ctx.frame.push_node(LayoutNode {
            id: eid,
            bounds: accessible_hit_rect(er),
            clip: ctx.clip,
            z_index: ctx.z_index + 1,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Invoke(eid.0),
            a11y: A11yNode::new(A11yRole::Button, format!("{title} ayarları"), 0),
            tooltip: Some("Windows Ayarları".into()),
        });
    }
}

/// Style 1: **Tahoe Sıvı Cam** — spatial floating orbs + hero connectivity card + liquid sliders.
pub(crate) fn render_style_aurora_glass(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let gap = 10.0;
    let top_h = 140.0;
    let left_w = (body.w * 0.56).floor();
    let conn = rf(body.x, body.y, left_w, top_h);
    let light = t.color_mode == ColorMode::Light;
    ctx.painter.fill_rounded_rect(
        conn,
        20.0,
        if light && !t.is_high_contrast {
            Color::WHITE.with_alpha(0.84)
        } else {
            t.surface_elevated.with_alpha(0.68)
        },
    );
    ctx.painter.stroke_rounded_rect(
        conn,
        20.0,
        if light && !t.is_high_contrast {
            Color::rgba(15, 23, 42, 0.075)
        } else {
            t.border_subtle
        },
        1.0,
        false,
    );

    let qc = &vm.quick_controls;
    let wifi_sub = wifi_subtitle(vm);
    let bt_sub = bt_subtitle(vm);
    let bt_batt = vm
        .bluetooth_devices
        .iter()
        .find(|d| d.is_connected && d.has_battery)
        .map(|d| d.battery_percent);
    draw_medallion_conn_row(
        ctx,
        rf(conn.x + 6.0, conn.y + 8.0, conn.w - 12.0, 56.0),
        NodeId(NODE_CC_QC_BASE),
        Some(NODE_CC_OPEN_WIFI_SETTINGS),
        IconKind::Wifi,
        "Wi-Fi",
        &wifi_sub,
        qc.wifi_connected || qc.wifi_enabled,
        SemanticTone::Teal,
        Some(if qc.wifi_connected {
            qc.wifi_signal_percent
        } else {
            0
        }),
        None,
    );
    ctx.painter.draw_hairline_divider(
        conn.x + 14.0,
        conn.center_y(),
        conn.right() - 14.0,
        conn.center_y(),
        t,
        ctx.dpi_scale,
    );
    draw_medallion_conn_row(
        ctx,
        rf(conn.x + 6.0, conn.center_y() + 6.0, conn.w - 12.0, 56.0),
        NodeId(NODE_CC_QC_BASE + 1),
        Some(NODE_CC_OPEN_BT_SETTINGS),
        IconKind::Bluetooth,
        "Bluetooth",
        &bt_sub,
        qc.bluetooth_enabled,
        SemanticTone::Sapphire,
        None,
        bt_batt,
    );

    let orbs_x = conn.right() + gap;
    let orbs_w = body.right() - orbs_x;
    let ow = (orbs_w - 6.0) * 0.5;
    let oh = (top_h - 6.0) * 0.5;
    for (i, (nid, ico, lbl, on, tone)) in [
        (
            NodeId(NODE_CC_QC_BASE + 2),
            IconKind::Moon,
            "Odak",
            qc.focus_mode_enabled,
            SemanticTone::Amethyst,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 3),
            IconKind::Coffee,
            "Uyanık",
            qc.keep_awake_enabled,
            SemanticTone::Amber,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 4),
            IconKind::Sun,
            "Gece",
            qc.night_light_enabled,
            SemanticTone::Rose,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 5),
            IconKind::Activity,
            "Eko",
            qc.eco_mode_active,
            SemanticTone::Sage,
        ),
    ]
    .iter()
    .enumerate()
    {
        let ox = orbs_x + (i % 2) as f32 * (ow + 6.0);
        let oy = body.y + (i / 2) as f32 * (oh + 6.0);
        draw_semantic_tonal_card(
            ctx,
            rf(ox, oy, ow, oh),
            *nid,
            *ico,
            lbl,
            None,
            *tone,
            *on,
            None,
        );
    }

    let mut y = conn.bottom() + 14.0;
    let vol_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w - 38.0, 36.0),
        Some(NODE_CC_MASTER_MUTE),
        NODE_CC_SLIDER_MASTER_VOL,
        vol_ico,
        "Ana Ses",
        vm.audio.master_volume_percent,
        vm.audio.is_master_muted,
        true,
    );
    let mut db = Button::new(
        NODE_CC_AUDIO_DRAWER,
        "",
        HitAction::Toggle(NODE_CC_AUDIO_DRAWER.0),
    );
    db.icon = Some(if state.audio_devices_expanded {
        IconKind::ChevronUp
    } else {
        IconKind::ChevronDown
    });
    db.radius = 16.0;
    db.tooltip = Some("Ses çıkış cihazları");
    db.draw(ctx, rf(body.right() - 32.0, y, 32.0, 36.0));
    y += 42.0;

    if state.audio_devices_expanded && !vm.audio.outputs.is_empty() {
        let trough = rf(body.x, y, body.w, 28.0);
        draw_recessed_trough_shell(ctx.painter, trough, 14.0, t);
        let inner = trough.inset(3.0, 3.0);
        let cw = (inner.w - 3.0) * 0.5;
        for (oi, dev) in vm.audio.outputs.iter().take(2).enumerate() {
            let nid = NodeId(NODE_CC_AUDIO_OUT_BASE + oi as u64);
            let sr = rf(inner.x + oi as f32 * (cw + 3.0), inner.y, cw, inner.h);
            let ink = if dev.is_default {
                draw_active_tab_capsule(ctx.painter, sr, sr.h * 0.5, t)
            } else {
                t.text_secondary
            };
            let short_dev = crate::control_center_tabs::shorten_audio_device_name(&dev.name);
            let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
            ctx.painter.draw_text_role(
                &short_dev,
                sr.inset(6.0, 0.0),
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
                bounds: accessible_hit_rect(sr),
                clip: ctx.clip,
                z_index: ctx.z_index,
                interactive: true,
                focusable: true,
                focus_order: None,
                action: HitAction::Toggle(nid.0),
                a11y: A11yNode::new(A11yRole::ToggleButton, &dev.name, 0),
                tooltip: None,
            });
        }
        y += 35.0;
    }

    draw_calm_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 36.0),
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        primary_brightness(vm),
    );
    y += 50.0;
    draw_notif_preview_strip(
        ctx,
        rf(body.x, y, body.w, (body.bottom() - y).max(90.0)),
        vm,
        if state.audio_devices_expanded { 2 } else { 3 },
        54.0,
        false,
    );
}

/// Style 2: **Mica Vitrini** — upper recessed notification deck + Fluent 2 split-action deck.
pub(crate) fn render_style_windows_fluent(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    _state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let deck_h = 152.0;
    let deck = rf(body.x, body.y, body.w, deck_h);
    let light = t.color_mode == ColorMode::Light;
    ctx.painter.fill_rounded_rect(
        deck,
        16.0,
        if light && !t.is_high_contrast {
            Color::WHITE.with_alpha(0.76)
        } else {
            t.surface_recessed.lerp(t.surface_elevated, 0.35)
        },
    );
    ctx.painter.stroke_rounded_rect(
        deck,
        16.0,
        if light && !t.is_high_contrast {
            Color::rgba(15, 23, 42, 0.075)
        } else {
            t.border_subtle
        },
        1.0,
        false,
    );
    draw_notif_preview_strip(ctx, deck.inset(10.0, 9.0), vm, 2, 50.0, false);

    let qc_top = deck.bottom() + 12.0;
    let qc = &vm.quick_controls;
    let wifi_sub = wifi_subtitle(vm);
    let bt_sub = bt_subtitle(vm);
    let tiles = [
        (
            NodeId(NODE_CC_QC_BASE),
            IconKind::Wifi,
            "Wi-Fi",
            wifi_sub.as_str(),
            qc.wifi_connected || qc.wifi_enabled,
            SemanticTone::Teal,
            Some(NODE_CC_OPEN_WIFI_SETTINGS),
        ),
        (
            NodeId(NODE_CC_QC_BASE + 1),
            IconKind::Bluetooth,
            "Bluetooth",
            bt_sub.as_str(),
            qc.bluetooth_enabled,
            SemanticTone::Sapphire,
            Some(NODE_CC_OPEN_BT_SETTINGS),
        ),
        (
            NodeId(NODE_CC_QC_BASE + 2),
            IconKind::Moon,
            "Odak Modu",
            if qc.focus_mode_enabled {
                "Aktif"
            } else {
                "Kapalı"
            },
            qc.focus_mode_enabled,
            SemanticTone::Amethyst,
            None,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 3),
            IconKind::Coffee,
            "Uyanık Tut",
            if qc.keep_awake_enabled {
                "Açık"
            } else {
                "Kapalı"
            },
            qc.keep_awake_enabled,
            SemanticTone::Amber,
            None,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 4),
            IconKind::Sun,
            "Gece Işığı",
            if qc.night_light_enabled {
                "Sıcak"
            } else {
                "Normal"
            },
            qc.night_light_enabled,
            SemanticTone::Rose,
            None,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 5),
            IconKind::Activity,
            "Eko Modu",
            if qc.eco_mode_active {
                "Aktif"
            } else {
                "Hazır"
            },
            qc.eco_mode_active,
            SemanticTone::Sage,
            None,
        ),
    ];
    let gap = 8.0;
    let tw = (body.w - gap) * 0.5;
    let th = 62.0;
    for (idx, (id, ico, title, sub, active, tone, ext)) in tiles.iter().enumerate() {
        let tr = rf(
            body.x + (idx % 2) as f32 * (tw + gap),
            qc_top + (idx / 2) as f32 * (th + gap),
            tw,
            th,
        );
        draw_semantic_tonal_card(ctx, tr, *id, *ico, title, Some(sub), *tone, *active, None);
        if let Some(eid) = *ext {
            let er = rf(tr.right() - 26.0, tr.y + 8.0, 20.0, 22.0);
            if ctx.hovered == Some(eid) {
                ctx.painter.fill_rounded_rect(er, 6.0, t.control_hover);
            }
            ctx.painter.draw_icon(
                IconKind::ChevronRight,
                er.center_x(),
                er.center_y(),
                11.0,
                t.text_secondary,
            );
            ctx.frame.push_node(LayoutNode {
                id: eid,
                bounds: accessible_hit_rect(er),
                clip: ctx.clip,
                z_index: ctx.z_index + 1,
                interactive: true,
                focusable: true,
                focus_order: None,
                action: HitAction::Invoke(eid.0),
                a11y: A11yNode::new(A11yRole::Button, format!("{title} ayarları"), 0),
                tooltip: Some("Windows Ayarları".into()),
            });
        }
    }

    let sy = qc_top + 3.0 * th + 2.0 * gap + 18.0;
    draw_calm_capsule_slider(
        ctx,
        rf(body.x, sy, body.w, 34.0),
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        primary_brightness(vm),
    );
    let vol_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, sy + 42.0, body.w, 34.0),
        Some(NODE_CC_MASTER_MUTE),
        NODE_CC_SLIDER_MASTER_VOL,
        vol_ico,
        "Ana Ses",
        vm.audio.master_volume_percent,
        vm.audio.is_master_muted,
        true,
    );
}

/// Style 3: **Bento Vitrin** — 3-col asymmetric bento w/ vertical glass pill sliders & equalizer media.
pub(crate) fn render_style_macos_bento(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    _state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let gap = 8.0;
    let top_h = 160.0;
    let left_w = 194.0;
    let right_w = 92.0;
    let mid_w = (body.w - left_w - right_w - gap * 2.0).max(96.0);

    let conn = rf(body.x, body.y, left_w, top_h);
    let light = t.color_mode == ColorMode::Light;
    ctx.painter.fill_rounded_rect(
        conn,
        18.0,
        if light && !t.is_high_contrast {
            Color::WHITE.with_alpha(0.84)
        } else {
            t.surface_elevated.with_alpha(0.76)
        },
    );
    ctx.painter.stroke_rounded_rect(
        conn,
        18.0,
        if light && !t.is_high_contrast {
            Color::rgba(15, 23, 42, 0.075)
        } else {
            t.border_subtle
        },
        1.0,
        false,
    );
    let qc = &vm.quick_controls;
    let wifi_sub = wifi_subtitle(vm);
    let bt_sub = bt_subtitle(vm);
    let net_sub = if vm.local_ip.is_empty() {
        "Yerel ağ"
    } else {
        &vm.local_ip
    };
    draw_medallion_conn_row(
        ctx,
        rf(conn.x + 4.0, conn.y + 6.0, conn.w - 8.0, 46.0),
        NodeId(NODE_CC_QC_BASE),
        Some(NODE_CC_OPEN_WIFI_SETTINGS),
        IconKind::Wifi,
        "Wi-Fi",
        &wifi_sub,
        qc.wifi_connected || qc.wifi_enabled,
        SemanticTone::Teal,
        Some(if qc.wifi_connected {
            qc.wifi_signal_percent
        } else {
            0
        }),
        None,
    );
    draw_medallion_conn_row(
        ctx,
        rf(conn.x + 4.0, conn.y + 56.0, conn.w - 8.0, 46.0),
        NodeId(NODE_CC_QC_BASE + 1),
        Some(NODE_CC_OPEN_BT_SETTINGS),
        IconKind::Bluetooth,
        "Bluetooth",
        &bt_sub,
        qc.bluetooth_enabled,
        SemanticTone::Sapphire,
        None,
        None,
    );
    draw_medallion_conn_row(
        ctx,
        rf(conn.x + 4.0, conn.y + 106.0, conn.w - 8.0, 46.0),
        NodeId(NODE_CC_QC_BASE + 6),
        None,
        IconKind::Bell,
        "Köprü",
        net_sub,
        qc.notification_bridge_enabled,
        SemanticTone::Amethyst,
        None,
        None,
    );

    let mx = conn.right() + gap;
    draw_semantic_tonal_card(
        ctx,
        rf(mx, body.y, mid_w, 76.0),
        NodeId(NODE_CC_QC_BASE + 2),
        IconKind::Moon,
        "Odak",
        Some(if qc.focus_mode_enabled {
            "Aktif"
        } else {
            "Kapalı"
        }),
        SemanticTone::Amethyst,
        qc.focus_mode_enabled,
        None,
    );

    let mw = (mid_w - 6.0) * 0.5;
    for (i, (nid, ico, lbl, on, tone)) in [
        (
            NodeId(NODE_CC_QC_BASE + 3),
            IconKind::Coffee,
            "Uyanık",
            qc.keep_awake_enabled,
            SemanticTone::Amber,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 4),
            IconKind::Sun,
            "Gece",
            qc.night_light_enabled,
            SemanticTone::Rose,
        ),
    ]
    .iter()
    .enumerate()
    {
        draw_semantic_tonal_card(
            ctx,
            rf(mx + i as f32 * (mw + 6.0), body.y + 76.0 + gap, mw, 76.0),
            *nid,
            *ico,
            lbl,
            None,
            *tone,
            *on,
            None,
        );
    }

    let rx = mx + mid_w + gap;
    draw_calm_vertical_pill(
        ctx,
        rf(rx, body.y, 42.0, top_h),
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        primary_brightness(vm),
    );
    draw_vertical_pill_slider(
        ctx,
        rf(rx + 48.0, body.y, 42.0, top_h),
        NODE_CC_SLIDER_MASTER_VOL,
        if vm.audio.is_master_muted {
            IconKind::Mute
        } else {
            IconKind::Volume
        },
        "Ana Ses",
        vm.audio.master_volume_percent,
    );

    // Live Media Studio Capsule with gradient artwork & micro equalizer bars
    let med = rf(body.x, conn.bottom() + 10.0, body.w, 72.0);
    ctx.painter.fill_linear_gradient_rounded(
        med,
        18.0,
        t.surface_elevated.lerp(t.accent_primary, 0.14),
        t.surface_elevated.lerp(t.accent_secondary, 0.10),
        false,
    );
    ctx.painter
        .stroke_rounded_rect(med, 18.0, t.border_subtle, 1.0, false);
    if vm.media.has_session {
        let art = rf(med.x + 12.0, med.y + 12.0, 48.0, 48.0);
        ctx.painter.fill_linear_gradient_rounded(
            art,
            12.0,
            t.accent_primary,
            t.accent_secondary,
            true,
        );
        ctx.painter.draw_icon(
            IconKind::Headphones,
            art.center_x(),
            art.center_y(),
            20.0,
            Color::WHITE,
        );
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            &vm.media.title,
            rf(art.right() + 12.0, med.y + 16.0, med.w - 196.0, 19.0),
            R::RowTitle,
            t.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
        ctx.painter.draw_text_role(
            &vm.media.artist,
            rf(art.right() + 12.0, med.y + 36.0, med.w - 196.0, 16.0),
            R::Caption,
            t.text_secondary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
        draw_media_equalizer_bars(
            ctx.painter,
            med.right() - 128.0,
            med.y + 44.0,
            vm.media.is_playing,
            t.accent_primary,
        );
        let play_ico = if vm.media.is_playing {
            IconKind::Pause
        } else {
            IconKind::Play
        };
        for (nid, ico, dx, pri) in [
            (NODE_CC_MEDIA_PREV, IconKind::Prev, -100.0, false),
            (NODE_CC_MEDIA_PLAY, play_ico, -68.0, true),
            (NODE_CC_MEDIA_NEXT, IconKind::Next, -36.0, false),
        ] {
            let mut b = Button::new(nid, "", HitAction::Invoke(nid.0));
            (b.icon, b.is_primary, b.radius) = (Some(ico), pri, 14.0);
            b.draw(ctx, rf(med.right() + dx - 4.0, med.y + 22.0, 28.0, 28.0));
        }
    } else {
        let trough = rf(med.x + 10.0, med.y + 20.0, med.w - 20.0, 32.0);
        draw_recessed_trough_shell(ctx.painter, trough, 16.0, t);
        let inner = trough.inset(3.0, 3.0);
        let pw = (inner.w - 6.0) / 3.0;
        for (pi, (id, lbl)) in [
            ("efficiency", "Verimlilik"),
            ("balanced", "Dengeli"),
            ("performance", "Performans"),
        ]
        .iter()
        .enumerate()
        {
            let nid = NodeId(NODE_CC_POWER_BASE + pi as u64);
            let sel = vm.power_mode.eq_ignore_ascii_case(id);
            let sr = rf(inner.x + pi as f32 * (pw + 3.0), inner.y, pw, inner.h);
            let ink = if sel {
                draw_active_tab_capsule(ctx.painter, sr, sr.h * 0.5, t)
            } else {
                t.text_secondary
            };
            let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
            ctx.painter.draw_text_role(
                lbl,
                sr.inset(6.0, 0.0),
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
                bounds: accessible_hit_rect(sr),
                clip: ctx.clip,
                z_index: ctx.z_index,
                interactive: true,
                focusable: true,
                focus_order: None,
                action: HitAction::Toggle(nid.0),
                a11y: A11yNode::new(A11yRole::ToggleButton, *lbl, 0),
                tooltip: None,
            });
        }
    }

    let ny = med.bottom() + 12.0;
    draw_notif_preview_strip(
        ctx,
        rf(body.x, ny, body.w, (body.bottom() - ny).max(96.0)),
        vm,
        3,
        52.0,
        false,
    );
}
