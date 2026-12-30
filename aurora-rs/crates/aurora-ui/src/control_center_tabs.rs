//! Upgraded Notifications and Liquid-Capsule Audio Mixer tabs for `FlyoutKind::ControlCenter`.

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::control_center::{
    ControlCenterState, NODE_CC_APP_MUTE_BASE, NODE_CC_AUDIO_IN_BASE, NODE_CC_AUDIO_OUT_BASE,
    NODE_CC_MASTER_MUTE, NODE_CC_MIC_MUTE, NODE_CC_MONITOR_SLIDER_BASE, NODE_CC_NOTIF_CLEAR_ALL,
    NODE_CC_NOTIF_FILTER_ALL, NODE_CC_NOTIF_FILTER_APP_BASE, NODE_CC_NOTIF_SEARCH,
    NODE_CC_OPEN_SOUND_SETTINGS, NODE_CC_POWER_BASE, NODE_CC_SLIDER_BRIGHTNESS,
    NODE_CC_SLIDER_MASTER_VOL, NODE_CC_SLIDER_MIC_VOL,
};
use crate::control_center_paint::draw_notif_card_row;
use crate::control_center_widgets::{draw_app_monogram_badge, draw_liquid_capsule_slider};
use crate::controls::{accessible_hit_rect, Button, ControlCtx};
use crate::crown_control_center::{
    deduplicate_audio_sessions, draw_active_tab_capsule, draw_recessed_trough_shell,
};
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
    draw_frosted_pill_btn(
        ctx,
        NODE_CC_NOTIF_FILTER_ALL,
        "Tümü",
        rf(fx, fy, 54.0, pill_h),
        all_sel,
        false,
    );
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
        draw_frosted_pill_btn(ctx, pid, app, rf(fx, fy, pw, pill_h), sel, false);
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

/// Strips redundant OS driver noise (`"Gaming Headset"`, `"High Definition Audio"`, `"(R)"`,
/// parenthesized driver suffixes) into concise, dignified device labels while preserving UTF-8.
pub(crate) fn shorten_audio_device_name(name: &str) -> String {
    let original = name.trim();
    if original.is_empty() {
        return String::new();
    }
    let mut s = original.to_string();
    for marker in ["(R)", "(r)", "(TM)", "(tm)"] {
        s = s.replace(marker, "");
    }
    // Strip trailing parenthesized driver suffixes like "Speakers (Realtek Audio)"
    while let Some(trimmed) = s.trim_end().strip_suffix(')') {
        let mut depth = 1usize;
        let mut open_byte = None;
        for (idx, ch) in trimmed.char_indices().rev() {
            if ch == ')' {
                depth += 1;
            } else if ch == '(' {
                depth -= 1;
                if depth == 0 {
                    open_byte = Some(idx);
                    break;
                }
            }
        }
        let Some(pos) = open_byte else {
            break;
        };
        let prefix = trimmed[..pos].trim_end();
        if prefix.chars().count() >= 3 {
            s = prefix.to_string();
        } else {
            break;
        }
    }
    for (needle, repl) in [
        ("High Definition Audio Device", "Audio"),
        ("High Definition Audio", "Audio"),
        ("HD Audio", "Audio"),
        ("Gaming Headset", ""),
        ("Stereo Headset", ""),
        ("USB Headset", "USB"),
        ("Wireless Headset", "Wireless"),
        ("Bluetooth Headset", "Bluetooth"),
    ] {
        s = replace_ascii_case_insensitive(&s, needle, repl);
    }
    let cleaned = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| matches!(c, '-' | '·' | '—' | ','))
        .trim()
        .to_string();
    if cleaned.is_empty() {
        original.to_string()
    } else {
        cleaned
    }
}

fn replace_ascii_case_insensitive(input: &str, needle: &str, replacement: &str) -> String {
    let in_low = input.to_ascii_lowercase();
    let n_low = needle.to_ascii_lowercase();
    if in_low.len() != input.len() || n_low.is_empty() {
        return input.replace(needle, replacement);
    }
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(rel) = in_low[cursor..].find(&n_low) {
        let start = cursor + rel;
        let end = start + n_low.len();
        out.push_str(&input[cursor..start]);
        out.push_str(replacement);
        cursor = end;
    }
    out.push_str(&input[cursor..]);
    out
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
        format!(
            "Çıkış · {}",
            shorten_audio_device_name(&vm.audio.default_output_name)
        )
    };
    kicker(
        ctx,
        rf(body.x + 2.0, y, body.w - 72.0, 17.0),
        &out_title,
        t.text_secondary,
    );
    let mut sb = Button::new(
        NODE_CC_OPEN_SOUND_SETTINGS,
        "Ayarlar",
        HitAction::Invoke(NODE_CC_OPEN_SOUND_SETTINGS.0),
    );
    sb.radius = 10.0;
    sb.draw(ctx, rf(body.right() - 62.0, y - 2.0, 62.0, 20.0));
    y += 19.0;

    let vol_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 30.0),
        Some(NODE_CC_MASTER_MUTE),
        NODE_CC_SLIDER_MASTER_VOL,
        vol_ico,
        "Ana Ses",
        vm.audio.master_volume_percent,
        vm.audio.is_master_muted,
        true,
    );
    y = draw_device_chips(
        ctx,
        body.x,
        y + 35.0,
        body.w,
        NODE_CC_AUDIO_OUT_BASE,
        &vm.audio.outputs,
        &vm.audio.default_output_id,
        4,
    );
    ctx.painter.draw_hairline_divider(
        body.x + 2.0,
        y - 3.0,
        body.right() - 2.0,
        y - 3.0,
        t,
        ctx.dpi_scale,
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
        rf(body.x + 2.0, y + 1.0, body.w - 4.0, 16.0),
        mic_lbl,
        mic_col,
    );
    y += 18.0;
    let mic_ico = if vm.audio.is_mic_muted {
        IconKind::MicOff
    } else {
        IconKind::Mic
    };
    draw_liquid_capsule_slider(
        ctx,
        rf(body.x, y, body.w, 28.0),
        Some(NODE_CC_MIC_MUTE),
        NODE_CC_SLIDER_MIC_VOL,
        mic_ico,
        "Mikrofon",
        vm.audio.mic_volume_percent,
        vm.audio.is_mic_muted,
        false,
    );
    y = draw_device_chips(
        ctx,
        body.x,
        y + 33.0,
        body.w,
        NODE_CC_AUDIO_IN_BASE,
        &vm.audio.inputs,
        &vm.audio.default_input_id,
        4,
    );
    ctx.painter.draw_hairline_divider(
        body.x + 2.0,
        y - 3.0,
        body.right() - 2.0,
        y - 3.0,
        t,
        ctx.dpi_scale,
    );

    kicker(
        ctx,
        rf(body.x + 2.0, y + 1.0, body.w - 4.0, 16.0),
        "Ekran Parlaklığı",
        t.text_secondary,
    );
    y += 18.0;
    if vm.monitors_brightness.is_empty() {
        draw_liquid_capsule_slider(
            ctx,
            rf(body.x, y, body.w, 26.0),
            None,
            NODE_CC_SLIDER_BRIGHTNESS,
            IconKind::Sun,
            "Parlaklık",
            80,
            false,
            false,
        );
        y += 33.0;
    } else {
        for (mi, mon) in vm.monitors_brightness.iter().take(2).enumerate() {
            let sid = if mi == 0 {
                NODE_CC_SLIDER_BRIGHTNESS
            } else {
                NodeId(NODE_CC_MONITOR_SLIDER_BASE + mi as u64)
            };
            draw_liquid_capsule_slider(
                ctx,
                rf(body.x, y, body.w, 26.0),
                None,
                sid,
                IconKind::Sun,
                &mon.name,
                mon.brightness_percent,
                false,
                false,
            );
            y += 32.0;
        }
    }
    ctx.painter.draw_hairline_divider(
        body.x + 2.0,
        y - 3.0,
        body.right() - 2.0,
        y - 3.0,
        t,
        ctx.dpi_scale,
    );

    kicker(
        ctx,
        rf(body.x + 2.0, y + 1.0, body.w - 4.0, 16.0),
        "Güç Modu",
        t.text_secondary,
    );
    y += 18.0;
    let power_bar = rf(body.x, y, body.w, 26.0);
    draw_recessed_trough_shell(ctx.painter, power_bar, 13.0, t);
    let inner_p = power_bar.inset(3.0, 3.0);
    let pw = (inner_p.w - 6.0) / 3.0;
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
        draw_frosted_pill_btn(
            ctx,
            nid,
            lbl,
            rf(inner_p.x + pi as f32 * (pw + 3.0), inner_p.y, pw, inner_p.h),
            sel,
            true,
        );
    }
    y += 33.0;
    ctx.painter.draw_hairline_divider(
        body.x + 2.0,
        y - 3.0,
        body.right() - 2.0,
        y - 3.0,
        t,
        ctx.dpi_scale,
    );
    if y + 34.0 > body.bottom() {
        return;
    }
    let dedup_sessions = deduplicate_audio_sessions(&vm.audio.app_sessions);
    let m_hdr = format!("Uygulama Ses Mikseri · {}", dedup_sessions.len());
    kicker(
        ctx,
        rf(body.x + 2.0, y + 1.0, body.w - 4.0, 16.0),
        &m_hdr,
        t.text_secondary,
    );
    y += 19.0;
    let start = state.mixer_visible_slice_start(dedup_sessions.len());
    for (orig_idx, sess, display_name) in dedup_sessions.iter().skip(start).take(5) {
        if y + 35.0 > body.bottom() {
            break;
        }
        draw_app_monogram_badge(ctx, body.x + 12.0, y + 16.0, 11.0, display_name);
        let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
        ctx.painter.draw_text_role(
            display_name,
            rf(body.x + 30.0, y - 1.0, body.w - 36.0, 12.5),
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
            rf(body.x + 30.0, y + 12.0, body.w - 30.0, 22.0),
            Some(NodeId(NODE_CC_APP_MUTE_BASE + *orig_idx as u64)),
            NodeId(u64::from(sess.process_id)),
            ico,
            display_name,
            sess.volume_percent,
            sess.is_muted,
            false,
        );
        y += 37.0;
    }
}

fn draw_frosted_pill_btn(
    ctx: &mut ControlCtx<'_, '_>,
    id: NodeId,
    label: &str,
    r: RectF,
    selected: bool,
    in_trough: bool,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let rad = r.h * 0.5;
    let st = ctx.state_for(id, selected, false, false);
    let ink = if selected {
        draw_active_tab_capsule(ctx.painter, r, rad, t)
    } else {
        let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        if !in_trough {
            let fill = if hov {
                t.control_hover
            } else if light {
                Color::BLACK.with_alpha(0.04)
            } else {
                Color::WHITE.with_alpha(0.05)
            };
            ctx.painter.fill_rounded_rect(r, rad, fill);
            ctx.painter.stroke_rounded_rect(
                r,
                rad,
                if light {
                    Color::BLACK.with_alpha(0.08)
                } else {
                    Color::WHITE.with_alpha(0.09)
                },
                0.75,
                false,
            );
        } else if hov {
            ctx.painter.fill_rounded_rect(r, rad, t.control_hover);
        }
        if hov {
            t.text_primary
        } else {
            t.text_secondary
        }
    };
    if st.shows_focus_ring() {
        ctx.painter.draw_focus_ring(r, rad, t);
    }
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        label,
        r.inset(8.0, 0.0),
        R::ChipSecondary,
        ink,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
    ctx.frame.push_node(LayoutNode {
        id,
        bounds: accessible_hit_rect(r),
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Toggle(id.0),
        a11y: A11yNode::new(A11yRole::ToggleButton, label, 0).with_state(A11yState {
            selected,
            checked: selected,
            focused: ctx.focus.focused() == Some(id),
            ..Default::default()
        }),
        tooltip: None,
    });
}

fn kicker(ctx: &mut ControlCtx<'_, '_>, r: RectF, text: &str, col: Color) {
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

// Audio device selector helper passes layout origin/width, node id base, slice, active id, and cap.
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
    let chip_h = 24.0_f32;
    let row_gap = 2.0_f32;
    let cap = max_items.min(4);
    let shown = devices.len().min(cap);
    if shown == 1 {
        let dev = &devices[0];
        let short = shorten_audio_device_name(&dev.name);
        let nid = NodeId(base_id);
        let sel = dev.is_default || (!default_id.is_empty() && dev.id == default_id);
        let r = rf(x, y, w, chip_h);
        draw_frosted_pill_btn(ctx, nid, &short, r, sel, false);
        if sel {
            ctx.painter
                .fill_circle(r.x + 12.0, r.center_y(), 2.8, ctx.theme.accent_primary);
        }
        return y + chip_h + 7.0;
    }
    let cols = 2usize.min(shown).max(1);
    let rows = shown.div_ceil(cols);
    let trough_h = rows as f32 * chip_h + rows.saturating_sub(1) as f32 * row_gap + 6.0;
    let trough = rf(x, y, w, trough_h);
    draw_recessed_trough_shell(ctx.painter, trough, 11.5, ctx.theme);
    let inner = trough.inset(3.0, 3.0);
    let cw = (inner.w - 3.0 * (cols.saturating_sub(1)) as f32) / cols as f32;
    for (idx, dev) in devices.iter().take(cap).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let nid = NodeId(base_id + idx as u64);
        let sel = dev.is_default || (!default_id.is_empty() && dev.id == default_id);
        let short = shorten_audio_device_name(&dev.name);
        let cr = rf(
            inner.x + col as f32 * (cw + 3.0),
            inner.y + row as f32 * (chip_h + row_gap),
            cw,
            chip_h,
        );
        draw_frosted_pill_btn(ctx, nid, &short, cr, sel, true);
        if sel {
            ctx.painter
                .fill_circle(cr.x + 9.5, cr.center_y(), 2.6, ctx.theme.accent_primary);
        }
    }
    y + trough_h + 7.0
}

#[cfg(test)]
mod tests {
    use super::shorten_audio_device_name;

    #[test]
    fn shorten_audio_device_name_strips_driver_noise_cleanly() {
        assert_eq!(
            shorten_audio_device_name("G435 Bluetooth Gaming Headset"),
            "G435 Bluetooth"
        );
        assert_eq!(
            shorten_audio_device_name("G435 Wireless Gaming Headset"),
            "G435 Wireless"
        );
        assert_eq!(
            shorten_audio_device_name("NVIDIA High Definition Audio"),
            "NVIDIA Audio"
        );
        assert_eq!(
            shorten_audio_device_name("Realtek(R) Audio"),
            "Realtek Audio"
        );
        assert_eq!(shorten_audio_device_name("Iriun Webcam"), "Iriun Webcam");
        assert_eq!(
            shorten_audio_device_name("Speakers (2- Realtek(R) Audio)"),
            "Speakers"
        );
        assert_eq!(
            shorten_audio_device_name("Studio Kulaklık"),
            "Studio Kulaklık"
        );
        assert_eq!(shorten_audio_device_name("Headset"), "Headset");
    }
}
