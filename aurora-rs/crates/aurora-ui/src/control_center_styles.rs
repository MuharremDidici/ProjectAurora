//! Distinct avant-garde Control Center style renderers 1–3:
//! - Style 1 (`AuroraGlass`): **Tahoe Sıvı Cam** — floating connectivity card + 2×2 glowing
//!   spatial orbs + full liquid-capsule sliders + monogram notifications.
//! - Style 2 (`WindowsFluent`): **Mica Vitrini** — upper recessed notification deck + lower
//!   split-action Fluent 2 tiles + sculpted capsule sliders.
//! - Style 3 (`MacosBento`): **Bento Vitrin** — 3-column bento showcase with side-by-side
//!   vertical liquid-fill glass pill sliders + equalizer media studio capsule.

use aurora_core::Color;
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
    draw_liquid_capsule_slider, draw_media_equalizer_bars, draw_spatial_orb_tile,
    draw_vertical_pill_slider, draw_wifi_signal_bars,
};
use crate::controls::{accessible_hit_rect, Button, ControlCtx};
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
    wifi_sig: Option<u8>,
    bt_batt: Option<u8>,
) {
    let t = ctx.theme;
    let st = ctx.state_for(id, active, false, false);
    if st == InteractionState::Hover {
        ctx.painter.fill_rounded_rect(rect, 11.0, t.control_hover);
    }
    let mr = 14.5;
    let mcx = rect.x + 18.0;
    let mcy = rect.center_y();
    let m_bg = if active {
        t.accent_primary
    } else {
        t.surface_recessed
    };
    let m_ink = if active {
        pick_readable_ink_color(t.accent_primary)
    } else {
        t.text_secondary
    };
    if active {
        ctx.painter.fill_radial_glow(
            mcx,
            mcy,
            mr + 5.0,
            mr + 5.0,
            t.accent_primary.with_alpha(0.24),
        );
    }
    ctx.painter.fill_circle(mcx, mcy, mr, m_bg);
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
            t.accent_primary,
            t.border_strong.with_alpha(0.45),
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
    ctx.painter
        .fill_rounded_rect(conn, 20.0, t.surface_elevated.with_alpha(0.68));
    ctx.painter
        .stroke_rounded_rect(conn, 20.0, t.border_subtle, 1.0, false);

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
        None,
        bt_batt,
    );

    let orbs_x = conn.right() + gap;
    let orbs_w = body.right() - orbs_x;
    let ow = (orbs_w - 6.0) * 0.5;
    let oh = (top_h - 6.0) * 0.5;
    for (i, (nid, ico, lbl, on)) in [
        (
            NodeId(NODE_CC_QC_BASE + 2),
            IconKind::Moon,
            "Odak",
            qc.focus_mode_enabled,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 3),
            IconKind::Coffee,
            "Uyanık",
            qc.keep_awake_enabled,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 4),
            IconKind::Sun,
            "Gece",
            qc.night_light_enabled,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 5),
            IconKind::Activity,
            "Eko",
            qc.eco_mode_active,
        ),
    ]
    .iter()
    .enumerate()
    {
        let ox = orbs_x + (i % 2) as f32 * (ow + 6.0);
        let oy = body.y + (i / 2) as f32 * (oh + 6.0);
        draw_spatial_orb_tile(ctx, rf(ox, oy, ow, oh), *nid, *ico, lbl, *on);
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
        let cw = (body.w - 6.0) * 0.5;
        for (oi, dev) in vm.audio.outputs.iter().take(2).enumerate() {
            let nid = NodeId(NODE_CC_AUDIO_OUT_BASE + oi as u64);
            let mut b = Button::new(nid, &dev.name, HitAction::Toggle(nid.0));
            (b.selected, b.is_primary, b.radius) = (dev.is_default, dev.is_default, 12.0);
            b.draw(ctx, rf(body.x + oi as f32 * (cw + 6.0), y, cw, 25.0));
        }
        y += 32.0;
    }

    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 36.0),
        None,
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        primary_brightness(vm),
        false,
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
    ctx.painter.fill_rounded_rect(
        deck,
        16.0,
        t.surface_recessed.lerp(t.surface_elevated, 0.35),
    );
    ctx.painter
        .stroke_rounded_rect(deck, 16.0, t.border_subtle, 1.0, false);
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
            Some(NODE_CC_OPEN_WIFI_SETTINGS),
            Some(if qc.wifi_connected {
                qc.wifi_signal_percent
            } else {
                0
            }),
        ),
        (
            NodeId(NODE_CC_QC_BASE + 1),
            IconKind::Bluetooth,
            "Bluetooth",
            bt_sub.as_str(),
            qc.bluetooth_enabled,
            Some(NODE_CC_OPEN_BT_SETTINGS),
            None,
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
            None,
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
            None,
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
            None,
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
            None,
            None,
        ),
    ];
    let gap = 8.0;
    let tw = (body.w - gap) * 0.5;
    let th = 62.0;
    for (idx, (id, ico, title, sub, active, ext, sig)) in tiles.iter().enumerate() {
        let tr = rf(
            body.x + (idx % 2) as f32 * (tw + gap),
            qc_top + (idx / 2) as f32 * (th + gap),
            tw,
            th,
        );
        let fill = if *active {
            t.surface_elevated.lerp(t.accent_primary, 0.22)
        } else {
            t.surface_elevated.with_alpha(0.76)
        };
        let border = if *active {
            t.accent_primary.with_alpha(0.52)
        } else {
            t.border_subtle
        };
        ctx.painter.fill_rounded_rect(tr, 12.0, fill);
        ctx.painter
            .stroke_rounded_rect(tr, 12.0, border, 1.0, false);
        if *active {
            ctx.painter.fill_rounded_rect(
                rf(tr.x + 12.0, tr.y + 1.0, tr.w - 24.0, 2.2),
                1.1,
                t.accent_primary,
            );
        }
        draw_medallion_conn_row(
            ctx,
            tr.inset(2.0, 2.0),
            *id,
            *ext,
            *ico,
            title,
            sub,
            *active,
            *sig,
            None,
        );
    }

    let sy = qc_top + 3.0 * th + 2.0 * gap + 18.0;
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, sy, body.w, 34.0),
        None,
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        primary_brightness(vm),
        false,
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
    ctx.painter
        .fill_rounded_rect(conn, 18.0, t.surface_elevated.with_alpha(0.76));
    ctx.painter
        .stroke_rounded_rect(conn, 18.0, t.border_subtle, 1.0, false);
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
        None,
        None,
    );

    let mx = conn.right() + gap;
    let focus_card = rf(mx, body.y, mid_w, 76.0);
    ctx.painter
        .fill_rounded_rect(focus_card, 18.0, t.surface_elevated.with_alpha(0.76));
    ctx.painter
        .stroke_rounded_rect(focus_card, 18.0, t.border_subtle, 1.0, false);
    draw_spatial_orb_tile(
        ctx,
        focus_card.inset(4.0, 5.0),
        NodeId(NODE_CC_QC_BASE + 2),
        IconKind::Moon,
        "Odak",
        qc.focus_mode_enabled,
    );

    let mw = (mid_w - 6.0) * 0.5;
    for (i, (nid, ico, lbl, on)) in [
        (
            NodeId(NODE_CC_QC_BASE + 3),
            IconKind::Coffee,
            "Uyanık",
            qc.keep_awake_enabled,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 4),
            IconKind::Sun,
            "Gece",
            qc.night_light_enabled,
        ),
    ]
    .iter()
    .enumerate()
    {
        let mc = rf(
            mx + i as f32 * (mw + 6.0),
            focus_card.bottom() + gap,
            mw,
            76.0,
        );
        ctx.painter
            .fill_rounded_rect(mc, 16.0, t.surface_elevated.with_alpha(0.76));
        ctx.painter
            .stroke_rounded_rect(mc, 16.0, t.border_subtle, 1.0, false);
        draw_spatial_orb_tile(ctx, mc.inset(2.0, 6.0), *nid, *ico, lbl, *on);
    }

    let rx = mx + mid_w + gap;
    draw_vertical_pill_slider(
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
        let pw = (med.w - 30.0) / 3.0;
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
            let mut b = Button::new(nid, lbl, HitAction::Toggle(nid.0));
            (b.selected, b.is_primary, b.radius) = (sel, sel, 14.0);
            b.draw(
                ctx,
                rf(
                    med.x + 10.0 + pi as f32 * (pw + 5.0),
                    med.y + 20.0,
                    pw,
                    32.0,
                ),
            );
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
