//! Bespoke avant-garde Direct2D GPU primitives for the 5 Control Center styles:
//! colored app monogram medallions, Wi-Fi signal bars, equalizer bars, liquid-fill capsule
//! sliders, vertical glass pill sliders, spatial glowing orbs, Braun LED keycaps, stepped
//! precision hardware faders, and circular cockpit telemetry gauges.

use aurora_core::{Color, ColorMode};
use aurora_design::{pick_readable_ink_color, InteractionState, ThemeSnapshot, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconKind, LayoutNode, NodeId, Painter, RectF,
    TextAlign,
};

use crate::controls::{accessible_hit_rect, ControlCtx};
use crate::tray_popover::rf;

/// Resolves a harmonious semantic badge color for a notification or audio app name.
pub(crate) fn app_monogram_color(app_name: &str, theme: &ThemeSnapshot) -> Color {
    let low = app_name.trim().to_ascii_lowercase();
    if low.contains("whatsapp") {
        Color::from_hex("#10B981")
    } else if low.contains("outlook") || low.contains("mail") {
        Color::from_hex("#2563EB")
    } else if low.contains("github") {
        Color::from_hex("#7C3AED")
    } else if low.contains("spotify") {
        Color::from_hex("#16A34A")
    } else if low.contains("teams") || low.contains("discord") {
        Color::from_hex("#6366F1")
    } else if low.contains("chrome") || low.contains("brave") {
        Color::from_hex("#D97706")
    } else if low.contains("edge") || low.contains("code") || low.contains("telegram") {
        Color::from_hex("#0EA5E9")
    } else {
        let hash = low.bytes().fold(0u32, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(u32::from(b))
        });
        match hash % 4 {
            0 => theme.accent_primary,
            1 => theme.accent_secondary,
            2 => theme.state_info,
            _ => theme.state_success,
        }
    }
}

/// Renders a crisp circular colored app monogram medallion with guaranteed AAA contrast ink.
pub(crate) fn draw_app_monogram_badge(
    ctx: &mut ControlCtx<'_, '_>,
    cx: f32,
    cy: f32,
    radius: f32,
    app_name: &str,
) {
    let bg = app_monogram_color(app_name, ctx.theme);
    let top = bg.lerp(Color::WHITE, 0.16);
    let bot = bg.lerp(Color::BLACK, 0.12);
    let r = rf(cx - radius, cy - radius, radius * 2.0, radius * 2.0);
    ctx.painter
        .fill_linear_gradient_rounded(r, radius, top, bot, true);
    ctx.painter
        .stroke_circle(cx, cy, radius, Color::WHITE.with_alpha(0.24), 0.9, false);
    let ch = app_name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "A".into());
    let ink = pick_readable_ink_color(bg);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &ch,
        r,
        R::ChipPrimary,
        ink,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
}

/// Renders 4 stepped vertical Wi-Fi signal strength bars (`h = 4, 7, 10, 13` DIP).
pub(crate) fn draw_wifi_signal_bars(
    painter: &Painter<'_>,
    x: f32,
    bottom_y: f32,
    signal_pct: u8,
    active_col: Color,
    dim_col: Color,
) {
    let bars = if signal_pct >= 75 {
        4
    } else if signal_pct >= 50 {
        3
    } else if signal_pct >= 25 {
        2
    } else if signal_pct > 0 {
        1
    } else {
        0
    };
    for (i, bh) in [4.0f32, 7.0, 10.0, 13.0].iter().enumerate() {
        let col = if i < bars { active_col } else { dim_col };
        painter.fill_rounded_rect(rf(x + i as f32 * 4.5, bottom_y - bh, 2.7, *bh), 1.35, col);
    }
}

/// Renders 4 crisp micro-equalizer waveform bars for active media playback capsules.
pub(crate) fn draw_media_equalizer_bars(
    painter: &Painter<'_>,
    x: f32,
    bottom_y: f32,
    playing: bool,
    col: Color,
) {
    let heights = if playing {
        [6.0f32, 13.0, 9.0, 15.0]
    } else {
        [4.0, 4.0, 4.0, 4.0]
    };
    for (i, h) in heights.iter().enumerate() {
        painter.fill_rounded_rect(rf(x + i as f32 * 4.2, bottom_y - h, 2.6, *h), 1.3, col);
    }
}

/// Next-gen full-capsule liquid-fill slider with icon inside the track and crisp tabular `%`
/// readout positioned strictly OUTSIDE the capsule (`track_r` + `4 DIP` gap + `readout_r`),
/// guaranteeing zero knob-on-percentage collisions at any value `0..=100%`.
/// Only the primary slider (`use_accent = true`) uses `accent_primary`; secondary sliders render
/// in calm frosted slate (Light Mode) or translucent pearl silver (Dark Mode).
// Immediate-mode slider primitive takes layout, optional mute id, slider id, copy, value, and tone flag.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_liquid_capsule_slider(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    btn_id: Option<NodeId>,
    slider_id: NodeId,
    icon: IconKind,
    label: &str,
    pct: u8,
    muted: bool,
    use_accent: bool,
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
        Color::WHITE.with_alpha(0.065)
    };
    ctx.painter.fill_rounded_rect(track_r, rad, trough);

    let fill_w = (track_r.w * ratio).max(if ratio > 0.01 { track_r.h } else { 0.0 });
    let (c1, c2, knob_rim) = if muted {
        (
            Color::rgba(100, 116, 139, if light { 0.22 } else { 0.18 }),
            Color::rgba(100, 116, 139, if light { 0.18 } else { 0.14 }),
            Color::rgba(100, 116, 139, 0.28),
        )
    } else if use_accent || t.is_high_contrast {
        let a1 = if t.is_high_contrast {
            t.accent_primary
        } else {
            t.accent_primary
                .lerp(Color::WHITE, if light { 0.12 } else { 0.04 })
                .with_alpha(if light { 0.90 } else { 0.94 })
        };
        let a2 = if t.is_high_contrast {
            t.accent_primary
        } else {
            t.accent_primary
                .lerp(t.accent_secondary, 0.28)
                .with_alpha(if light { 0.86 } else { 0.90 })
        };
        (a1, a2, t.accent_primary.with_alpha(0.34))
    } else if light {
        // Refined frosted slate for secondary Light Mode sliders (zero cobalt overload)
        (
            Color::rgba(51, 65, 85, 0.34),
            Color::rgba(51, 65, 85, 0.58),
            Color::rgba(51, 65, 85, 0.28),
        )
    } else {
        // Translucent pearl silver for secondary Dark Mode sliders
        (
            Color::from_hex("#CBD5E1").with_alpha(0.16),
            Color::from_hex("#E2E8F0").with_alpha(0.30),
            Color::WHITE.with_alpha(0.34),
        )
    };

    let left_cx = track_r.x + rad;
    if fill_w > 2.0 {
        let clipped = ctx.painter.push_rounded_clip(track_r, rad);
        ctx.painter.fill_linear_gradient_rounded(
            rf(track_r.x, track_r.y, fill_w, track_r.h),
            rad,
            c1,
            c2,
            false,
        );
        let sheen = rf(
            track_r.x + 6.0,
            track_r.y + 1.5,
            (fill_w - 12.0).max(0.0),
            track_r.h * 0.28,
        );
        if sheen.w > 8.0 && !muted {
            ctx.painter
                .fill_rounded_rect(sheen, sheen.h * 0.5, Color::WHITE.with_alpha(0.22));
        }
        // Sleek sculpted circular knob nested strictly inside `track_r` and clear of the left icon
        if !muted && fill_w >= track_r.h * 0.85 {
            let hx = (track_r.x + fill_w - rad).clamp(track_r.x + rad, track_r.right() - rad);
            let kr = (rad - 3.6).clamp(4.5, 11.5);
            if hx - kr >= left_cx + 7.5 {
                ctx.painter.fill_circle(
                    hx,
                    track_r.center_y() + 0.9,
                    kr + 0.6,
                    Color::BLACK.with_alpha(0.18),
                );
                ctx.painter.fill_circle(
                    hx,
                    track_r.center_y(),
                    kr,
                    if light {
                        Color::WHITE
                    } else {
                        Color::from_hex("#F8FAFC")
                    },
                );
                ctx.painter
                    .stroke_circle(hx, track_r.center_y(), kr, knob_rim, 0.85, false);
            }
        }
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
            Color::rgba(15, 23, 42, 0.085)
        } else {
            Color::WHITE.with_alpha(0.10)
        },
        0.85,
        false,
    );

    let bg_ref = if light {
        Color::from_hex("#F8FAFC")
    } else {
        Color::from_hex("#141B29")
    };
    let eff_c1 = bg_ref.lerp(c1, c1.a);
    let left_over_fill = !muted && fill_w >= 28.0;
    let icon_ink = if left_over_fill {
        pick_readable_ink_color(eff_c1)
    } else {
        t.text_primary
    };
    let val_ink = if muted { t.text_muted } else { t.text_primary };
    ctx.painter
        .draw_icon(icon, left_cx, track_r.center_y(), 13.0, icon_ink);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &format!("{pct}%"),
        readout_r,
        R::ControlNumeric,
        val_ink,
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
    if let Some(bid) = btn_id {
        let hit = rf(track_r.x, track_r.y, track_r.h.max(30.0), track_r.h);
        ctx.frame.push_node(LayoutNode {
            id: bid,
            bounds: hit,
            clip: ctx.clip,
            z_index: ctx.z_index + 1,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(bid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, format!("{label} sessiz"), 0),
            tooltip: Some("Sessize al / aç".into()),
        });
    }
}

/// Iconic vertical frosted glass pill slider rising bottom-to-top (`bounds.h > bounds.w * 1.4`).
pub(crate) fn draw_vertical_pill_slider(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    slider_id: NodeId,
    icon: IconKind,
    label: &str,
    pct: u8,
) {
    let t = ctx.theme;
    let rad = (rect.w * 0.44).min(20.0);
    let ratio = f32::from(pct.min(100)) / 100.0;
    ctx.painter
        .fill_rounded_rect(rect, rad, t.surface_recessed.lerp(t.surface_elevated, 0.30));

    let fill_h = (rect.h * ratio).max(if ratio > 0.01 { 26.0 } else { 0.0 });
    let top_c = t.accent_primary.lerp(t.accent_secondary, 0.36);
    let bot_c = t.accent_primary;
    let clipped = ctx.painter.push_rounded_clip(rect, rad);
    if fill_h > 2.0 {
        let fr = rf(rect.x, rect.bottom() - fill_h, rect.w, fill_h);
        ctx.painter
            .fill_linear_gradient_rounded(fr, 0.0, top_c, bot_c, true);
        ctx.painter.fill_rounded_rect(
            rf(rect.x + 7.0, fr.y + 3.0, rect.w - 14.0, 2.5),
            1.25,
            Color::WHITE.with_alpha(0.38),
        );
    }
    if clipped {
        ctx.painter.pop_rounded_clip();
    }
    ctx.painter
        .stroke_rounded_rect(rect, rad, t.border_subtle, 1.0, false);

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
        .draw_icon(icon, rect.center_x(), rect.bottom() - 19.0, 15.0, bot_ink);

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

/// Braun / Teenage Engineering matte hardware keycap tile with tactile corner LED jewel.
// Immediate-mode keycap renderer taking bounds, ids, icon, title, subtitle, active flag, and optional settings id.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_hardware_led_tile(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    id: NodeId,
    icon: IconKind,
    title: &str,
    sub: &str,
    active: bool,
    ext_id: Option<NodeId>,
) {
    let t = ctx.theme;
    let light = t.color_mode == ColorMode::Light;
    let st = ctx.state_for(id, active, false, false);
    let bg = if t.is_high_contrast {
        if active {
            t.accent_primary
        } else {
            t.surface_elevated
        }
    } else if st == InteractionState::Hover {
        t.control_hover
    } else if active {
        if light {
            Color::WHITE.with_alpha(0.94)
        } else {
            Color::from_hex("#1B2230").with_alpha(0.92)
        }
    } else if light {
        Color::WHITE.with_alpha(0.56)
    } else {
        t.surface_elevated.with_alpha(0.76)
    };
    let border = if active {
        if t.is_high_contrast {
            t.focus_indicator
        } else if light {
            Color::BLACK.with_alpha(0.14)
        } else {
            Color::WHITE.with_alpha(0.18)
        }
    } else if light {
        Color::BLACK.with_alpha(0.075)
    } else {
        t.border_subtle
    };
    if active && !t.is_high_contrast {
        ctx.painter.fill_rounded_rect(
            rf(rect.x, rect.y + 1.5, rect.w, rect.h),
            10.0,
            Color::BLACK.with_alpha(if light { 0.06 } else { 0.24 }),
        );
    }
    ctx.painter.fill_rounded_rect(rect, 10.0, bg);
    ctx.painter
        .stroke_rounded_rect(rect, 10.0, border, 0.9, false);
    if active && !t.is_high_contrast {
        ctx.painter.draw_line(
            rect.x + 10.0,
            rect.y + 0.75,
            rect.right() - 10.0,
            rect.y + 0.75,
            Color::WHITE.with_alpha(if light { 0.95 } else { 0.16 }),
            0.8,
            false,
        );
    }

    // Physical recessed bezel LED jewel (restrained Braun indicator instead of cobalt wash)
    let lx = rect.right() - 12.0;
    let ly = rect.y + 11.5;
    let led_col = if light {
        t.accent_primary.lerp(Color::from_hex("#0F766E"), 0.28)
    } else {
        t.accent_primary
    };
    ctx.painter.stroke_circle(
        lx,
        ly,
        4.2,
        if light {
            Color::BLACK.with_alpha(0.14)
        } else {
            Color::WHITE.with_alpha(0.16)
        },
        0.75,
        false,
    );
    if active {
        ctx.painter
            .fill_radial_glow(lx, ly, 6.8, 6.8, led_col.with_alpha(0.32));
        ctx.painter.fill_circle(lx, ly, 2.6, led_col);
    } else {
        ctx.painter.fill_circle(
            lx,
            ly,
            2.1,
            if light {
                Color::BLACK.with_alpha(0.10)
            } else {
                Color::WHITE.with_alpha(0.08)
            },
        );
    }

    let ico_col = if t.is_high_contrast && active {
        pick_readable_ink_color(t.accent_primary)
    } else if active {
        t.text_primary
    } else {
        t.text_secondary
    };
    let title_col = if t.is_high_contrast && active {
        pick_readable_ink_color(t.accent_primary)
    } else {
        t.text_primary
    };
    let sub_col = if t.is_high_contrast && active {
        pick_readable_ink_color(t.accent_primary)
    } else if active {
        t.text_secondary
    } else {
        t.text_muted
    };
    ctx.painter
        .draw_icon(icon, rect.x + 15.0, rect.y + 12.5, 13.0, ico_col);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    let tw = (rect.w - 34.0).max(40.0);
    ctx.painter.draw_text_role(
        title,
        rf(rect.x + 10.0, rect.bottom() - 28.0, tw, 14.0),
        R::ChipPrimary,
        title_col,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
    ctx.painter.draw_text_role(
        sub,
        rf(rect.x + 10.0, rect.bottom() - 14.0, tw, 12.5),
        R::ControlNumeric,
        sub_col,
        TextAlign::Left,
        true,
        false,
        dpi,
        tc,
    );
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
        let er = rf(rect.right() - 22.0, rect.bottom() - 24.0, 20.0, 20.0);
        if ctx.hovered == Some(eid) {
            ctx.painter.fill_rounded_rect(er, 5.0, t.control_hover);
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

/// Industrial Braun graduated stepped fader row with 14 tick marks and machined thumb cap.
// Stepped fader helper passes bounds, optional mute button, slider id, label, and live value.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_stepped_fader_row(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    btn_id: Option<NodeId>,
    slider_id: NodeId,
    icon: IconKind,
    label: &str,
    pct: u8,
    muted: bool,
) {
    let t = ctx.theme;
    let br = rf(rect.x, rect.center_y() - 13.0, 26.0, 26.0);
    ctx.painter.fill_rounded_rect(
        br,
        7.0,
        if muted {
            t.accent_primary
        } else {
            t.surface_recessed
        },
    );
    ctx.painter
        .stroke_rounded_rect(br, 7.0, t.border_subtle, 1.0, false);
    let icon_ink = if muted {
        pick_readable_ink_color(t.accent_primary)
    } else {
        t.text_primary
    };
    ctx.painter
        .draw_icon(icon, br.center_x(), br.center_y(), 12.5, icon_ink);
    if let Some(bid) = btn_id {
        ctx.frame.push_node(LayoutNode {
            id: bid,
            bounds: accessible_hit_rect(br),
            clip: ctx.clip,
            z_index: ctx.z_index + 1,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(bid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, label, 0),
            tooltip: Some(label.into()),
        });
    }

    let track = rf(
        br.right() + 10.0,
        rect.y + 4.0,
        (rect.w - 84.0).max(80.0),
        rect.h - 8.0,
    );
    let cy = track.center_y();
    let ticks = 14usize;
    let active_ticks = ((f32::from(pct.min(100)) / 100.0) * ticks as f32).round() as usize;
    let step = track.w / ticks as f32;
    let tick_active = if t.color_mode == ColorMode::Light {
        Color::rgba(51, 65, 85, 0.72)
    } else {
        t.accent_primary.with_alpha(0.84)
    };
    for i in 0..ticks {
        let tx = track.x + i as f32 * step + step * 0.5;
        let th = if i % 2 == 0 { 11.0 } else { 7.0 };
        let col = if i < active_ticks && !muted {
            tick_active
        } else {
            t.border_strong.with_alpha(0.45)
        };
        ctx.painter
            .fill_rounded_rect(rf(tx - 1.2, cy - th * 0.5, 2.4, th), 1.2, col);
    }
    let kx = (track.x + track.w * f32::from(pct.min(100)) / 100.0)
        .clamp(track.x + 4.0, track.right() - 4.0);
    ctx.painter
        .fill_rounded_rect(rf(kx - 4.5, cy - 9.0, 9.0, 18.0), 3.0, t.text_primary);
    ctx.painter
        .fill_rounded_rect(rf(kx - 0.9, cy - 5.0, 1.8, 10.0), 0.9, t.accent_primary);
    ctx.frame.push_node(LayoutNode {
        id: slider_id,
        bounds: track,
        clip: ctx.clip,
        z_index: ctx.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Slider(slider_id.0),
        a11y: A11yNode::new(A11yRole::Slider, label, 0).with_value(format!("{pct}%")),
        tooltip: Some(label.into()),
    });

    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        &format!("{pct:02}%"),
        rf(track.right() + 6.0, rect.y, 38.0, rect.h),
        R::ControlNumeric,
        t.text_primary,
        TextAlign::Right,
        true,
        false,
        dpi,
        tc,
    );
}

/// Precision circular arc telemetry gauge for the **Kokpit HUD** style.
// Circular gauge helper encapsulates card bounds, optional toggle id, icon, formatted text, and color.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_cockpit_arc_gauge(
    ctx: &mut ControlCtx<'_, '_>,
    rect: RectF,
    id: Option<NodeId>,
    icon: IconKind,
    title: &str,
    val_text: &str,
    ratio_0_1: f32,
    ring_col: Color,
) {
    let t = ctx.theme;
    let card_bg = t.surface_elevated.with_alpha(0.72);
    ctx.painter.fill_rounded_rect(rect, 11.0, card_bg);
    ctx.painter
        .stroke_rounded_rect(rect, 11.0, t.border_subtle, 1.0, false);
    let cx = rect.center_x();
    let cy = rect.y + 34.0;
    ctx.painter
        .fill_radial_glow(cx, cy, 26.0, 26.0, ring_col.with_alpha(0.20));
    ctx.painter.draw_progress_ring(
        cx,
        cy,
        22.0,
        3.8,
        ratio_0_1.clamp(0.0, 1.0),
        t.border_subtle,
        ring_col,
    );
    ctx.painter.draw_icon(icon, cx, cy, 13.5, t.text_primary);
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter.draw_text_role(
        val_text,
        rf(rect.x + 4.0, rect.bottom() - 32.0, rect.w - 8.0, 15.0),
        R::ControlNumeric,
        t.text_primary,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
    ctx.painter.draw_text_role(
        title,
        rf(rect.x + 4.0, rect.bottom() - 17.0, rect.w - 8.0, 14.0),
        R::ChipSecondary,
        t.text_secondary,
        TextAlign::Center,
        true,
        false,
        dpi,
        tc,
    );
    if let Some(nid) = id {
        ctx.frame.push_node(LayoutNode {
            id: nid,
            bounds: accessible_hit_rect(rect),
            clip: ctx.clip,
            z_index: ctx.z_index,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Toggle(nid.0),
            a11y: A11yNode::new(A11yRole::ToggleButton, title, 0),
            tooltip: Some(title.into()),
        });
    }
}
