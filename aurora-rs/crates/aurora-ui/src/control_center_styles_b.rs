//! Avant-garde Control Center style renderers 4–5:
//! - Style 4 (`AtelierMatte`): **Braun Atölye** — dot-matrix ceramic chassis, glowing corner
//!   LED keycaps, graduated stepped precision faders, and Swiss monogram notification cards.
//! - Style 5 (`CompactCommand`): **Kokpit HUD** — cyber blueprint chassis, triple circular arc
//!   telemetry gauges, glowing 6-key command strip, liquid faders, and tactical notification feed.

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, InteractionState, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::control_center::{
    ControlCenterState, ControlCenterStyle, NODE_CC_MASTER_MUTE, NODE_CC_MIC_MUTE,
    NODE_CC_OPEN_BT_SETTINGS, NODE_CC_OPEN_WIFI_SETTINGS, NODE_CC_QC_BASE,
    NODE_CC_SLIDER_BRIGHTNESS, NODE_CC_SLIDER_MASTER_VOL, NODE_CC_SLIDER_MIC_VOL,
    NODE_CC_STYLE_BASE,
};
use crate::control_center_paint::draw_notif_preview_strip;
use crate::control_center_styles::{bt_subtitle, primary_brightness, wifi_subtitle};
use crate::control_center_widgets::{
    draw_cockpit_arc_gauge, draw_hardware_led_tile, draw_liquid_capsule_slider,
    draw_stepped_fader_row,
};
use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::crown_control_center::{draw_active_tab_capsule, draw_recessed_trough_shell};
use crate::snapshot::ShellViewModel;
use crate::tray_popover::rf;

/// Style 4: **Braun Atölye** — tactile LED keycaps + graduated stepped faders + dot-matrix matte.
pub(crate) fn render_style_atelier_matte(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    _state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let active_style =
        ControlCenterStyle::from_pref(vm.preferences.effective_control_center_style());
    let sw_bar = rf(body.x, body.y, body.w, 26.0);
    draw_recessed_trough_shell(ctx.painter, sw_bar, 10.0, t);
    let inner_s = sw_bar.inset(2.5, 2.5);
    let sw = (inner_s.w - 12.0) / 5.0;
    for (idx, st) in ControlCenterStyle::ALL.iter().enumerate() {
        let nid = NodeId(NODE_CC_STYLE_BASE + idx as u64);
        let sel = *st == active_style;
        let sr = rf(
            inner_s.x + idx as f32 * (sw + 3.0),
            inner_s.y,
            sw,
            inner_s.h,
        );
        let state = ctx.state_for(nid, sel, false, false);
        let ink = if sel {
            draw_active_tab_capsule(ctx.painter, sr, 7.5, t)
        } else {
            if matches!(state, InteractionState::Hover | InteractionState::Pressed) {
                ctx.painter.fill_rounded_rect(sr, 7.5, t.control_hover);
            }
            if state == InteractionState::Hover {
                t.text_primary
            } else {
                t.text_secondary
            }
        };
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            st.short_label_tr(),
            sr.inset(4.0, 0.0),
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
            a11y: A11yNode::new(A11yRole::TabItem, st.short_label_tr(), 0).with_state(A11yState {
                selected: sel,
                ..Default::default()
            }),
            tooltip: None,
        });
    }

    let light = t.color_mode == ColorMode::Light;
    let section_bg = if light && !t.is_high_contrast {
        Color::WHITE.with_alpha(0.72)
    } else {
        t.surface_recessed.lerp(t.surface_elevated, 0.45)
    };
    let section_rim = if light && !t.is_high_contrast {
        Color::rgba(15, 23, 42, 0.08)
    } else {
        t.border_subtle
    };
    let c1 = rf(body.x, body.y + 32.0, body.w, 198.0);
    ctx.painter.fill_rounded_rect(c1, 14.0, section_bg);
    ctx.painter
        .stroke_rounded_rect(c1, 14.0, section_rim, 1.0, false);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        "BAĞLANTI VE KONTROL",
        rf(c1.x + 12.0, c1.y + 8.0, c1.w - 24.0, 15.0),
        R::SectionKicker,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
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
        ),
        (
            NodeId(NODE_CC_QC_BASE + 1),
            IconKind::Bluetooth,
            "Bluetooth",
            bt_sub.as_str(),
            qc.bluetooth_enabled,
            Some(NODE_CC_OPEN_BT_SETTINGS),
        ),
        (
            NodeId(NODE_CC_QC_BASE + 2),
            IconKind::Moon,
            "Odak Modu",
            if qc.focus_mode_enabled {
                "ON · Rahatsız Etme"
            } else {
                "OFF"
            },
            qc.focus_mode_enabled,
            None,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 3),
            IconKind::Coffee,
            "Uyanık Tut",
            if qc.keep_awake_enabled {
                "ON · Aktif"
            } else {
                "OFF"
            },
            qc.keep_awake_enabled,
            None,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 4),
            IconKind::Sun,
            "Gece Işığı",
            if qc.night_light_enabled {
                "ON · Sıcak"
            } else {
                "OFF"
            },
            qc.night_light_enabled,
            None,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 5),
            IconKind::Activity,
            "Eko Modu",
            if qc.eco_mode_active {
                "ON · Tasarruf"
            } else {
                "STANDBY"
            },
            qc.eco_mode_active,
            None,
        ),
    ];
    let gap = 6.0;
    let tw = (c1.w - 20.0 - gap) * 0.5;
    let th = 51.0;
    for (idx, (id, ico, title, sub, on, ext)) in tiles.iter().enumerate() {
        let tr = rf(
            c1.x + 10.0 + (idx % 2) as f32 * (tw + gap),
            c1.y + 26.0 + (idx / 2) as f32 * (th + gap),
            tw,
            th,
        );
        draw_hardware_led_tile(ctx, tr, *id, *ico, title, sub, *on, *ext);
    }

    let c2 = rf(body.x, c1.bottom() + 8.0, body.w, 94.0);
    ctx.painter.fill_rounded_rect(c2, 14.0, section_bg);
    ctx.painter
        .stroke_rounded_rect(c2, 14.0, section_rim, 1.0, false);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        "HASSAS SES VE EKRAN SÜRGÜLERİ",
        rf(c2.x + 12.0, c2.y + 7.0, c2.w - 24.0, 15.0),
        R::SectionKicker,
        t.text_secondary,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
    let vol_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    draw_stepped_fader_row(
        ctx,
        rf(c2.x + 10.0, c2.y + 24.0, c2.w - 20.0, 30.0),
        Some(NODE_CC_MASTER_MUTE),
        NODE_CC_SLIDER_MASTER_VOL,
        vol_ico,
        "Ana Ses",
        vm.audio.master_volume_percent,
        vm.audio.is_master_muted,
    );
    draw_stepped_fader_row(
        ctx,
        rf(c2.x + 10.0, c2.y + 58.0, c2.w - 20.0, 30.0),
        None,
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        primary_brightness(vm),
        false,
    );

    let c3_y = c2.bottom() + 8.0;
    let c3 = rf(body.x, c3_y, body.w, (body.bottom() - c3_y).max(142.0));
    ctx.painter.fill_rounded_rect(c3, 14.0, section_bg);
    ctx.painter
        .stroke_rounded_rect(c3, 14.0, section_rim, 1.0, false);
    draw_notif_preview_strip(ctx, c3.inset(10.0, 8.0), vm, 2, 48.0, false);
}

/// Style 5: **Kokpit HUD** — triple arc telemetry gauges + illuminated strip + tactical feed.
pub(crate) fn render_style_compact_command(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    _state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let qc = &vm.quick_controls;
    let gw = (body.w - 14.0) / 3.0;
    let gh = 92.0;
    let vol_pct = vm.audio.master_volume_percent;
    let br_pct = primary_brightness(vm);
    let batt_pct = if vm.metrics.battery_present {
        vm.metrics.battery_percent.min(100)
    } else {
        100
    };

    draw_cockpit_arc_gauge(
        ctx,
        rf(body.x, body.y, gw, gh),
        Some(NODE_CC_MASTER_MUTE),
        if vm.audio.is_master_muted {
            IconKind::Mute
        } else {
            IconKind::Volume
        },
        "Ana Ses",
        &format!("%{vol_pct}"),
        f32::from(vol_pct) / 100.0,
        if vm.audio.is_master_muted {
            t.state_warning
        } else {
            t.accent_primary
        },
    );
    draw_cockpit_arc_gauge(
        ctx,
        rf(body.x + gw + 7.0, body.y, gw, gh),
        None,
        IconKind::Sun,
        "Parlaklık",
        &format!("%{br_pct}"),
        f32::from(br_pct) / 100.0,
        t.accent_secondary,
    );
    draw_cockpit_arc_gauge(
        ctx,
        rf(body.x + (gw + 7.0) * 2.0, body.y, gw, gh),
        None,
        IconKind::Battery,
        if vm.metrics.is_charging {
            "Şarj"
        } else {
            "Batarya"
        },
        &format!("%{batt_pct}"),
        f32::from(batt_pct) / 100.0,
        if batt_pct <= 20 {
            t.state_danger
        } else {
            t.state_success
        },
    );

    let sy = body.y + gh + 10.0;
    let strip = [
        (
            NodeId(NODE_CC_QC_BASE),
            IconKind::Wifi,
            "Wi-Fi",
            qc.wifi_connected || qc.wifi_enabled,
        ),
        (
            NodeId(NODE_CC_QC_BASE + 1),
            IconKind::Bluetooth,
            "Bluetooth",
            qc.bluetooth_enabled,
        ),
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
    ];
    let gap = 5.0;
    let bw = (body.w - gap * 5.0) / 6.0;
    for (i, (nid, ico, tip, on)) in strip.iter().enumerate() {
        let br = rf(body.x + i as f32 * (bw + gap), sy, bw, 38.0);
        let bg = if *on {
            t.surface_elevated.lerp(t.accent_primary, 0.25)
        } else {
            t.surface_elevated.with_alpha(0.70)
        };
        let ink = if *on {
            pick_readable_ink_color(bg)
        } else {
            t.text_secondary
        };
        ctx.painter.fill_rounded_rect(br, 8.0, bg);
        ctx.painter.stroke_rounded_rect(
            br,
            8.0,
            if *on {
                t.accent_primary
            } else {
                t.border_subtle
            },
            1.0,
            false,
        );
        if *on {
            ctx.painter.fill_rounded_rect(
                rf(br.x + 10.0, br.bottom() - 3.5, br.w - 20.0, 2.5),
                1.25,
                t.accent_primary,
            );
        }
        ctx.painter
            .draw_icon(*ico, br.center_x(), br.center_y() - 1.5, 14.5, ink);
        ctx.frame.push_node(LayoutNode {
            id: *nid,
            bounds: br,
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, *tip, 0),
            tooltip: Some((*tip).into()),
        });
    }

    let mut y = sy + 48.0;
    let vol_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 26.0),
        Some(NODE_CC_MASTER_MUTE),
        NODE_CC_SLIDER_MASTER_VOL,
        vol_ico,
        "Ana Ses",
        vol_pct,
        vm.audio.is_master_muted,
        true,
    );
    y += 31.0;
    let mic_ico = if vm.audio.is_mic_muted {
        IconKind::MicOff
    } else {
        IconKind::Mic
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 26.0),
        Some(NODE_CC_MIC_MUTE),
        NODE_CC_SLIDER_MIC_VOL,
        mic_ico,
        "Mikrofon",
        vm.audio.mic_volume_percent,
        vm.audio.is_mic_muted,
        false,
    );
    y += 31.0;
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 26.0),
        None,
        NODE_CC_SLIDER_BRIGHTNESS,
        IconKind::Sun,
        "Parlaklık",
        br_pct,
        false,
        false,
    );
    y += 36.0;
    ctx.painter
        .draw_hairline_divider(body.x, y - 5.0, body.right(), y - 5.0, t, ctx.dpi_scale);
    draw_notif_preview_strip(
        ctx,
        rf(body.x, y, body.w, (body.bottom() - y).max(110.0)),
        vm,
        4,
        36.0,
        true,
    );
}
