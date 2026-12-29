//! Upgraded Notifications and Liquid-Capsule Audio Mixer tabs for `FlyoutKind::ControlCenter`.

use aurora_design::TypeRole as R;
use aurora_render::{HitAction, IconKind, NodeId, RectF, TextAlign};

use crate::control_center::{
    ControlCenterState, NODE_CC_APP_MUTE_BASE, NODE_CC_AUDIO_IN_BASE, NODE_CC_AUDIO_OUT_BASE,
    NODE_CC_MASTER_MUTE, NODE_CC_MIC_MUTE, NODE_CC_MONITOR_SLIDER_BASE, NODE_CC_NOTIF_CLEAR_ALL,
    NODE_CC_NOTIF_FILTER_ALL, NODE_CC_NOTIF_FILTER_APP_BASE, NODE_CC_NOTIF_SEARCH,
    NODE_CC_OPEN_SOUND_SETTINGS, NODE_CC_POWER_BASE, NODE_CC_SLIDER_BRIGHTNESS,
    NODE_CC_SLIDER_MASTER_VOL, NODE_CC_SLIDER_MIC_VOL,
};
use crate::control_center_paint::draw_notif_card_row;
use crate::control_center_widgets::{draw_app_monogram_badge, draw_liquid_capsule_slider};
use crate::controls::{Button, ControlCtx};
use crate::snapshot::ShellViewModel;
use crate::tray_popover::{rf, PanelUi};

pub(crate) fn render_cc_notifications_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let sr = rf(body.x, body.y, (body.w - 76.0).max(120.0), 31.0);
    PanelUi(ctx).input(
        NODE_CC_NOTIF_SEARCH,
        sr,
        15.0,
        &state.notif_search,
        state.notif_search_focused,
        "Bildirim ara",
    );
    let mut cb = Button::new(
        NODE_CC_NOTIF_CLEAR_ALL,
        "Temizle",
        HitAction::Invoke(NODE_CC_NOTIF_CLEAR_ALL.0),
    );
    cb.radius = 15.0;
    cb.draw(ctx, rf(sr.right() + 6.0, body.y, 70.0, 31.0));

    let apps = ControlCenterState::top_notification_apps(vm);
    let (mut fx, fy, pill_h) = (body.x, sr.bottom() + 9.0, 25.0);
    let all_sel = state.notif_app_filter.is_none();
    let mut all_b = Button::new(
        NODE_CC_NOTIF_FILTER_ALL,
        "Tümü",
        HitAction::Toggle(NODE_CC_NOTIF_FILTER_ALL.0),
    );
    (all_b.selected, all_b.is_primary, all_b.radius) = (all_sel, all_sel, 12.5);
    all_b.draw(ctx, rf(fx, fy, 54.0, pill_h));
    fx += 59.0;
    for (idx, app) in apps.iter().enumerate() {
        let pw = (app.chars().count() as f32 * 7.8 + 26.0).clamp(60.0, 122.0);
        if fx + pw > body.right() {
            break;
        }
        let pid = NodeId(NODE_CC_NOTIF_FILTER_APP_BASE + idx as u64);
        let sel = state
            .notif_app_filter
            .as_deref()
            .is_some_and(|a| a.eq_ignore_ascii_case(app));
        let mut pb = Button::new(pid, app, HitAction::Toggle(pid.0));
        (pb.selected, pb.is_primary, pb.radius) = (sel, sel, 12.5);
        pb.draw(ctx, rf(fx, fy, pw, pill_h));
        fx += pw + 5.0;
    }

    let filtered = state.filtered_notifications(vm);
    let start = state.notif_visible_slice_start(filtered.len());
    let mut y = fy + pill_h + 10.0;
    if filtered.is_empty() {
        let empty = rf(body.x, y + 18.0, body.w, 92.0);
        ctx.painter
            .fill_rounded_rect(empty, 16.0, t.surface_elevated.with_alpha(0.55));
        ctx.painter.draw_icon(
            IconKind::Bell,
            empty.center_x(),
            empty.y + 30.0,
            20.0,
            t.text_muted,
        );
        let msg = if vm.notifications.is_empty() {
            "Bildirim merkeziniz temiz."
        } else {
            "Filtreyle eşleşen bildirim yok."
        };
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            msg,
            rf(empty.x + 12.0, empty.y + 50.0, empty.w - 24.0, 22.0),
            R::Caption,
            t.text_secondary,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
        return;
    }
    for (slot, n) in filtered.iter().skip(start).take(7).enumerate() {
        if y + 54.0 > body.bottom() {
            break;
        }
        draw_notif_card_row(
            ctx,
            rf(body.x, y, body.w, 54.0),
            slot,
            &n.app_name,
            &n.title,
            &n.body,
            vm.is_notification_app_muted(&n.app_name),
            false,
        );
        y += 60.0;
    }
}

pub(crate) fn render_cc_mixer_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    state: &ControlCenterState,
    vm: &ShellViewModel,
) {
    let t = ctx.theme;
    let mut y = body.y;
    let out_title = if vm.audio.default_output_name.is_empty() {
        "Ana Ses Çıkışı".into()
    } else {
        format!("Çıkış · {}", vm.audio.default_output_name)
    };
    kicker(
        ctx,
        rf(body.x + 2.0, y, body.w - 72.0, 18.0),
        &out_title,
        t.text_secondary,
    );
    let mut sb = Button::new(
        NODE_CC_OPEN_SOUND_SETTINGS,
        "Ayarlar",
        HitAction::Invoke(NODE_CC_OPEN_SOUND_SETTINGS.0),
    );
    sb.radius = 10.0;
    sb.draw(ctx, rf(body.right() - 62.0, y - 2.0, 62.0, 21.0));
    y += 22.0;

    let vol_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 34.0),
        Some(NODE_CC_MASTER_MUTE),
        NODE_CC_SLIDER_MASTER_VOL,
        vol_ico,
        "Ana Ses",
        vm.audio.master_volume_percent,
        vm.audio.is_master_muted,
    );
    y = draw_device_chips(
        ctx,
        body.x,
        y + 40.0,
        body.w,
        NODE_CC_AUDIO_OUT_BASE,
        &vm.audio.outputs,
        &vm.audio.default_output_id,
        4,
    );

    let (mic_lbl, mic_col) = if vm.privacy.mic_privacy_blocked {
        ("Mikrofon · Gizlilik Engelli", t.state_warning)
    } else if vm.audio.mic_bt_hfp_guarded {
        ("Mikrofon · BT HFP Korumalı", t.state_warning)
    } else if vm.privacy.mic_active {
        ("Mikrofon · Aktif Kullanımda", t.state_warning)
    } else {
        ("Mikrofon", t.text_secondary)
    };
    kicker(
        ctx,
        rf(body.x + 2.0, y + 2.0, body.w - 4.0, 16.0),
        mic_lbl,
        mic_col,
    );
    y += 20.0;
    let mic_ico = if vm.audio.is_mic_muted {
        IconKind::MicOff
    } else {
        IconKind::Mic
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 32.0),
        Some(NODE_CC_MIC_MUTE),
        NODE_CC_SLIDER_MIC_VOL,
        mic_ico,
        "Mikrofon",
        vm.audio.mic_volume_percent,
        vm.audio.is_mic_muted,
    );
    y = draw_device_chips(
        ctx,
        body.x,
        y + 38.0,
        body.w,
        NODE_CC_AUDIO_IN_BASE,
        &vm.audio.inputs,
        &vm.audio.default_input_id,
        3,
    );

    kicker(
        ctx,
        rf(body.x + 2.0, y + 2.0, body.w - 4.0, 16.0),
        "Ekran Parlaklığı",
        t.text_secondary,
    );
    y += 20.0;
    if vm.monitors_brightness.is_empty() {
        draw_liquid_capsule_slider(
            ctx,
            rf(body.x, y, body.w, 30.0),
            None,
            NODE_CC_SLIDER_BRIGHTNESS,
            IconKind::Sun,
            "Parlaklık",
            80,
            false,
        );
        y += 38.0;
    } else {
        for (mi, mon) in vm.monitors_brightness.iter().take(2).enumerate() {
            let sid = if mi == 0 {
                NODE_CC_SLIDER_BRIGHTNESS
            } else {
                NodeId(NODE_CC_MONITOR_SLIDER_BASE + mi as u64)
            };
            draw_liquid_capsule_slider(
                ctx,
                rf(body.x, y, body.w, 30.0),
                None,
                sid,
                IconKind::Sun,
                &mon.name,
                mon.brightness_percent,
                false,
            );
            y += 36.0;
        }
    }

    kicker(
        ctx,
        rf(body.x + 2.0, y, body.w - 4.0, 16.0),
        "Güç Modu",
        t.text_secondary,
    );
    y += 18.0;
    let pw = (body.w - 10.0) / 3.0;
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
        let mut pb = Button::new(nid, lbl, HitAction::Toggle(nid.0));
        (pb.selected, pb.is_primary, pb.radius) = (sel, sel, 13.0);
        pb.draw(ctx, rf(body.x + pi as f32 * (pw + 5.0), y, pw, 26.0));
    }
    y += 34.0;
    if y + 34.0 > body.bottom() {
        return;
    }
    let m_hdr = format!("Uygulama Ses Mikseri · {}", vm.audio.app_sessions.len());
    kicker(
        ctx,
        rf(body.x + 2.0, y, body.w - 4.0, 16.0),
        &m_hdr,
        t.text_secondary,
    );
    y += 20.0;
    let start = state.mixer_visible_slice_start(vm.audio.app_sessions.len());
    for (slot, sess) in vm.audio.app_sessions.iter().skip(start).take(5).enumerate() {
        if y + 40.0 > body.bottom() {
            break;
        }
        draw_app_monogram_badge(ctx, body.x + 13.0, y + 17.0, 12.0, &sess.display_name);
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            &sess.display_name,
            rf(body.x + 32.0, y - 1.0, body.w - 40.0, 13.0),
            R::ChipSecondary,
            t.text_primary,
            TextAlign::Left,
            true,
            false,
            dpi,
            tc,
        );
        let ico = if sess.is_muted {
            IconKind::Mute
        } else {
            IconKind::Volume
        };
        draw_liquid_capsule_slider(
            ctx,
            rf(body.x + 32.0, y + 12.0, body.w - 32.0, 24.0),
            Some(NodeId(NODE_CC_APP_MUTE_BASE + slot as u64)),
            NodeId(u64::from(sess.process_id)),
            ico,
            &sess.display_name,
            sess.volume_percent,
            sess.is_muted,
        );
        y += 42.0;
    }
}

fn kicker(ctx: &mut ControlCtx<'_, '_>, r: RectF, text: &str, col: aurora_core::Color) {
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        text,
        r,
        R::SectionKicker,
        col,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_device_chips(
    ctx: &mut ControlCtx<'_, '_>,
    x: f32,
    y: f32,
    w: f32,
    base_id: u64,
    devices: &[aurora_core::AudioDeviceInfo],
    default_id: &str,
    max_items: usize,
) -> f32 {
    if devices.is_empty() {
        return y;
    }
    let cols = 2usize.min(devices.len()).max(1);
    let cw = (w - 6.0 * (cols.saturating_sub(1)) as f32) / cols as f32;
    let mut cur_y = y;
    for (idx, dev) in devices.iter().take(max_items).enumerate() {
        let col = idx % cols;
        if idx > 0 && col == 0 {
            cur_y += 28.0;
        }
        let nid = NodeId(base_id + idx as u64);
        let sel = dev.is_default || (!default_id.is_empty() && dev.id == default_id);
        let mut b = Button::new(nid, &dev.name, HitAction::Toggle(nid.0));
        (b.selected, b.is_primary, b.radius) = (sel, sel, 11.0);
        b.draw(ctx, rf(x + col as f32 * (cw + 6.0), cur_y, cw, 24.0));
    }
    cur_y + 32.0
}
