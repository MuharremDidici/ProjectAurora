//! Five distinct visual styles for the Dock right-side Status / Control Center cluster
//! (`^` System Tray chevron, Control Center `[Wi-Fi · Ses · Pil · Bildirim]`, and Clock).

use aurora_core::Color;
use aurora_design::{InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::IconKind;
use aurora_render::{
    A11yNode, A11yRole, LayoutFrameBuilder, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::dock::{DockComputedLayout, DockState};
use crate::dock_layout::{NODE_DOCK_CLOCK, NODE_DOCK_CONTROL_CENTER, NODE_DOCK_TRAY_CHEVRON};
use crate::dock_paint::{push_dock_node, sel};
use crate::focus::FocusManager;
use crate::snapshot::ShellViewModel;

/// Canonical selectable visual styles for the Dock right-hand Status / Control Center area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockStatusStyle {
    #[default]
    GlassCapsule,
    MinimalGlyph,
    SegmentedBento,
    BraunTelemetry,
    AuroraPill,
}

impl DockStatusStyle {
    pub const ALL: [Self; 5] = [
        Self::GlassCapsule,
        Self::MinimalGlyph,
        Self::SegmentedBento,
        Self::BraunTelemetry,
        Self::AuroraPill,
    ];

    pub fn from_pref(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "minimal-glyph" | "minimal" | "glyph" | "clean" => Self::MinimalGlyph,
            "segmented-bento" | "bento" | "segmented" | "tiles" => Self::SegmentedBento,
            "braun-telemetry" | "braun" | "telemetry" | "dial" => Self::BraunTelemetry,
            "aurora-pill" | "aurora" | "pill" | "glow" => Self::AuroraPill,
            _ => Self::GlassCapsule,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GlassCapsule => "glass-capsule",
            Self::MinimalGlyph => "minimal-glyph",
            Self::SegmentedBento => "segmented-bento",
            Self::BraunTelemetry => "braun-telemetry",
            Self::AuroraPill => "aurora-pill",
        }
    }

    pub const fn display_name_tr(self) -> &'static str {
        match self {
            Self::GlassCapsule => "Kristal Kapsül",
            Self::MinimalGlyph => "Yalın İkonlar",
            Self::SegmentedBento => "Bento Bölümler",
            Self::BraunTelemetry => "Braun Kadran",
            Self::AuroraPill => "Aurora Işıltı",
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_dock_status_cluster(
    p: &Painter<'_>,
    lay: &DockComputedLayout,
    vm: &ShellViewModel,
    state: &DockState,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
) {
    let style = DockStatusStyle::from_pref(vm.preferences.effective_dock_status_style());
    let (h, pr) = (state.hovered_node, state.pressed_node);

    if !lay.tray_chevron_rect.is_empty() {
        let r = lay.tray_chevron_rect;
        let pill_r = if lay.edge.is_vertical() {
            r.inset(1.0, 0.0)
        } else {
            let ph = (r.h - 4.0).max(26.0);
            RectF::new(r.x, r.center_y() - ph * 0.5, r.w, ph)
        };
        let st = focus.resolve_state(NODE_DOCK_TRAY_CHEVRON, h, pr, false, false, false);
        let ink = draw_chevron_chrome(p, pill_r, style, st, t);
        p.draw_icon(
            IconKind::ChevronUp,
            pill_r.center_x(),
            pill_r.center_y(),
            sel(style == DockStatusStyle::MinimalGlyph, 15.5, 14.5),
            ink,
        );
        if style == DockStatusStyle::MinimalGlyph && !lay.edge.is_vertical() {
            p.draw_hairline_divider(
                pill_r.right() + 4.0,
                pill_r.y + 6.0,
                pill_r.right() + 4.0,
                pill_r.bottom() - 6.0,
                t,
                dpi,
            );
        }
        let a11y = A11yNode::new(A11yRole::Button, "Sistem Tepsisi", 0);
        push_dock_node(
            b,
            NODE_DOCK_TRAY_CHEVRON,
            pill_r,
            2,
            900,
            a11y,
            "Sistem Tepsisi".into(),
        );
    }

    if !lay.control_center_rect.is_empty() {
        let r = lay.control_center_rect;
        let pill_r = if lay.edge.is_vertical() {
            r.inset(1.0, 0.0)
        } else {
            let ph = (r.h - 4.0).max(26.0);
            RectF::new(r.x, r.center_y() - ph * 0.5, r.w, ph)
        };
        let st = focus.resolve_state(NODE_DOCK_CONTROL_CENTER, h, pr, false, false, false);
        let ink = draw_cc_chrome(p, pill_r, style, st, vm.metrics.is_charging, t);
        let qc = &vm.quick_controls;
        let wifi_col = if qc.wifi_connected || qc.wifi_enabled {
            ink
        } else {
            t.text_disabled
        };
        let vol_ico = sel(vm.audio.is_master_muted, IconKind::Mute, IconKind::Volume);
        let vol_col = sel(vm.audio.is_master_muted, t.state_warning, ink);
        let unread = vm.notifications.len();
        let has_batt = vm.metrics.battery_present;

        if lay.edge.is_vertical() {
            draw_vertical_cc_contents(p, pill_r, vm, wifi_col, vol_ico, vol_col, unread, ink, t);
        } else if has_batt && pill_r.w >= 118.0 {
            draw_horizontal_battery_cc(
                p, pill_r, style, vm, wifi_col, vol_ico, vol_col, unread, ink, t, dpi, tc,
            );
        } else if pill_r.w >= 76.0 {
            draw_horizontal_desktop_cc(
                p, pill_r, style, vm, wifi_col, vol_ico, vol_col, unread, ink, t, dpi, tc,
            );
        } else {
            let cy = pill_r.center_y();
            p.draw_icon(IconKind::Wifi, pill_r.center_x() - 9.0, cy, 12.5, wifi_col);
            p.draw_icon(vol_ico, pill_r.center_x() + 9.0, cy, 12.5, vol_col);
            if unread > 0 {
                p.fill_circle(pill_r.right() - 5.0, pill_r.y + 5.0, 3.2, t.surface1);
                p.fill_circle(pill_r.right() - 5.0, pill_r.y + 5.0, 2.2, t.state_danger);
            }
        }

        let batt_tip = if has_batt {
            let mode = sel(vm.metrics.is_charging, "Şarj Oluyor", "Pilde");
            format!(" · Pil %{} ({mode})", vm.metrics.battery_percent)
        } else {
            String::new()
        };
        let tip = if unread > 0 {
            format!("Kontrol Merkezi{batt_tip} · {unread} bildirim")
        } else {
            format!("Kontrol Merkezi ve Bildirimler{batt_tip}")
        };
        let a11y = A11yNode::new(A11yRole::Button, "Kontrol Merkezi ve Bildirimler", 0);
        push_dock_node(b, NODE_DOCK_CONTROL_CENTER, pill_r, 2, 901, a11y, tip);
    }

    if !lay.status_tray_only && !lay.clock_rect.is_empty() {
        let r = lay.clock_rect;
        let st = focus.resolve_state(NODE_DOCK_CLOCK, h, pr, false, false, false);
        let clk = if vm.preferences.show_clock_seconds && !vm.clock_hhmmss.is_empty() {
            vm.clock_hhmmss.as_str()
        } else {
            sel(vm.clock_hhmm.is_empty(), "14:28", vm.clock_hhmm.as_str())
        };
        let date = (!vm.date_short.is_empty()).then_some(vm.date_short.as_str());
        p.draw_dock_chip_2line(r, None, clk, date, true, st, t, dpi, tc);
        let a11y = A11yNode::new(A11yRole::Button, format!("Saat {clk}"), 0);
        push_dock_node(
            b,
            NODE_DOCK_CLOCK,
            r,
            2,
            902,
            a11y,
            "Takvim ve Ajanda".into(),
        );
    }
}

fn style_radius(style: DockStatusStyle, r: RectF) -> f32 {
    match style {
        DockStatusStyle::GlassCapsule => (r.h * 0.34).clamp(8.0, 12.0),
        DockStatusStyle::MinimalGlyph => (r.h * 0.34).clamp(8.0, 12.0),
        DockStatusStyle::SegmentedBento => 8.0,
        DockStatusStyle::BraunTelemetry => 6.0,
        DockStatusStyle::AuroraPill => r.h * 0.5,
    }
}

fn draw_chevron_chrome(
    p: &Painter<'_>,
    r: RectF,
    style: DockStatusStyle,
    st: InteractionState,
    t: &ThemeSnapshot,
) -> Color {
    let rad = style_radius(style, r);
    if st != InteractionState::Default {
        return p.draw_interaction_frame(r, rad, st, false, t).ink;
    }
    match style {
        DockStatusStyle::GlassCapsule => {
            p.fill_rounded_rect(r, rad, t.surface2.with_alpha(0.58));
            p.stroke_rounded_rect(r, rad, t.border_subtle, 1.0, false);
        }
        DockStatusStyle::MinimalGlyph => {}
        DockStatusStyle::SegmentedBento => {
            p.fill_rounded_rect(r, rad, t.surface2.with_alpha(0.76));
            p.stroke_rounded_rect(r, rad, t.border_subtle.with_alpha(0.9), 1.0, false);
        }
        DockStatusStyle::BraunTelemetry => {
            p.fill_rounded_rect(r, rad, t.surface2.with_alpha(0.72));
            p.stroke_rounded_rect(r, rad, t.border_strong.with_alpha(0.72), 1.1, false);
        }
        DockStatusStyle::AuroraPill => {
            let circ_r = r.h * 0.5;
            p.fill_rounded_rect(r, circ_r, t.surface2.with_alpha(0.62));
            p.stroke_rounded_rect(r, circ_r, t.accent_primary.with_alpha(0.42), 1.0, false);
        }
    }
    t.text_primary
}

fn draw_cc_chrome(
    p: &Painter<'_>,
    r: RectF,
    style: DockStatusStyle,
    st: InteractionState,
    charging: bool,
    t: &ThemeSnapshot,
) -> Color {
    let rad = style_radius(style, r);
    if st != InteractionState::Default {
        return p.draw_interaction_frame(r, rad, st, false, t).ink;
    }
    match style {
        DockStatusStyle::GlassCapsule => {
            p.fill_rounded_rect(r, rad, t.surface2.with_alpha(0.58));
            p.stroke_rounded_rect(r, rad, t.border_subtle, 1.0, false);
        }
        DockStatusStyle::MinimalGlyph | DockStatusStyle::SegmentedBento => {}
        DockStatusStyle::BraunTelemetry => {
            p.fill_rounded_rect(r, rad, t.surface2.with_alpha(0.76));
            p.stroke_rounded_rect(r, rad, t.border_strong.with_alpha(0.76), 1.1, false);
        }
        DockStatusStyle::AuroraPill => {
            p.fill_rounded_rect(r, rad, t.surface2.with_alpha(0.66));
            let rim_col = if charging {
                t.state_success.with_alpha(0.58)
            } else {
                t.accent_primary.with_alpha(0.45)
            };
            p.stroke_rounded_rect(r, rad, rim_col, 1.05, false);
            let spec = RectF::new(r.x + 12.0, r.y + 1.0, (r.w - 24.0).max(10.0), 1.0);
            p.fill_rounded_rect(spec, 0.5, Color::WHITE.with_alpha(0.28));
        }
    }
    t.text_primary
}

#[allow(clippy::too_many_arguments)]
fn draw_vertical_cc_contents(
    p: &Painter<'_>,
    r: RectF,
    vm: &ShellViewModel,
    wifi_col: Color,
    vol_ico: IconKind,
    vol_col: Color,
    unread: usize,
    ink: Color,
    t: &ThemeSnapshot,
) {
    let has_batt = vm.metrics.battery_present;
    let top_y = r.y + sel(has_batt, 13.0, r.h * 0.5);
    p.draw_icon(IconKind::Wifi, r.center_x() - 9.0, top_y, 12.0, wifi_col);
    p.draw_icon(vol_ico, r.center_x() + 9.0, top_y, 12.0, vol_col);
    if has_batt {
        let pct = vm.metrics.battery_percent;
        let chg = vm.metrics.is_charging;
        let bcol = batt_color(pct, chg, ink, t);
        draw_mini_battery_glyph(p, r.center_x() - 10.0, r.bottom() - 11.0, pct, chg, bcol);
    }
    if unread > 0 {
        p.fill_circle(r.right() - 5.0, r.y + 5.0, 3.2, t.surface1);
        p.fill_circle(r.right() - 5.0, r.y + 5.0, 2.2, t.state_danger);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_horizontal_battery_cc(
    p: &Painter<'_>,
    r: RectF,
    style: DockStatusStyle,
    vm: &ShellViewModel,
    wifi_col: Color,
    vol_ico: IconKind,
    vol_col: Color,
    unread: usize,
    ink: Color,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
) {
    let cy = r.center_y();
    let ico_sz = (r.h * 0.44).clamp(13.5, 16.5);
    let pct = vm.metrics.battery_percent;
    let chg = vm.metrics.is_charging;
    let bcol = batt_color(pct, chg, ink, t);

    let (wifi_x, vol_x, batt_r, bell_x) = match style {
        DockStatusStyle::SegmentedBento => {
            let gap = 4.0;
            let io_r = RectF::new(r.x, r.y, 46.0, r.h);
            let br = RectF::new(io_r.right() + gap, r.y, 70.0, r.h);
            let bl_r = RectF::new(
                br.right() + gap,
                r.y,
                (r.right() - br.right() - gap).max(26.0),
                r.h,
            );
            p.fill_rounded_rect(io_r, 8.0, t.surface2.with_alpha(0.76));
            p.stroke_rounded_rect(io_r, 8.0, t.border_subtle, 1.0, false);
            let batt_bg = sel(
                chg,
                t.state_success.with_alpha(0.22),
                t.surface2.with_alpha(0.76),
            );
            let batt_bd = sel(chg, t.state_success.with_alpha(0.75), t.border_subtle);
            p.fill_rounded_rect(br, 8.0, batt_bg);
            p.stroke_rounded_rect(br, 8.0, batt_bd, 1.0, false);
            let bell_bg = sel(
                unread > 0,
                t.accent_primary.with_alpha(0.18),
                t.surface2.with_alpha(0.76),
            );
            let bell_bd = sel(
                unread > 0,
                t.accent_primary.with_alpha(0.55),
                t.border_subtle,
            );
            p.fill_rounded_rect(bl_r, 8.0, bell_bg);
            p.stroke_rounded_rect(bl_r, 8.0, bell_bd, 1.0, false);
            (
                io_r.x + 13.0,
                io_r.x + 33.5,
                RectF::new(br.x + 2.0, cy - 10.5, br.w - 4.0, 21.0),
                bl_r.center_x(),
            )
        }
        DockStatusStyle::BraunTelemetry => (
            r.x + 20.5,
            r.x + 42.5,
            RectF::new(r.x + 56.5, cy - 10.5, 67.5, 21.0),
            r.right() - 16.0,
        ),
        _ => (
            r.x + 17.0,
            r.x + 41.0,
            RectF::new(r.x + 56.0, cy - 10.5, 68.0, 21.0),
            r.right() - 16.0,
        ),
    };

    if style == DockStatusStyle::BraunTelemetry {
        let led_col = sel(
            vm.quick_controls.wifi_connected,
            t.state_success,
            t.state_warning,
        );
        p.fill_circle(r.x + 6.5, cy, 2.2, led_col);
        p.draw_hairline_divider(r.x + 53.5, r.y + 6.0, r.x + 53.5, r.bottom() - 6.0, t, dpi);
        p.draw_hairline_divider(
            r.right() - 32.0,
            r.y + 6.0,
            r.right() - 32.0,
            r.bottom() - 6.0,
            t,
            dpi,
        );
    }

    p.draw_icon(IconKind::Wifi, wifi_x, cy, ico_sz, wifi_col);
    p.draw_icon(vol_ico, vol_x, cy, ico_sz, vol_col);

    if style != DockStatusStyle::SegmentedBento {
        if chg {
            let rad = sel(
                style == DockStatusStyle::BraunTelemetry,
                4.0,
                sel(style == DockStatusStyle::AuroraPill, 10.5, 6.5),
            );
            p.fill_rounded_rect(batt_r, rad, t.state_success.with_alpha(0.22));
            p.stroke_rounded_rect(batt_r, rad, t.state_success.with_alpha(0.75), 1.0, false);
        } else if pct <= 15 {
            p.fill_rounded_rect(batt_r, 6.0, t.state_danger.with_alpha(0.18));
        }
    }

    draw_mini_battery_glyph(p, batt_r.x + 4.5, cy, pct, chg, bcol);
    let text_left = if chg {
        p.draw_icon(IconKind::Bolt, batt_r.x + 27.5, cy, 10.5, t.state_success);
        batt_r.x + 32.5
    } else {
        batt_r.x + 22.5
    };
    let pct_lbl = format!("{pct}%");
    let txt_r = RectF::new(
        text_left,
        batt_r.y,
        (batt_r.right() - text_left - 4.0).max(22.0),
        batt_r.h,
    );
    p.draw_text_role(
        &pct_lbl,
        txt_r,
        TypeRole::MicroBadge,
        bcol,
        TextAlign::Right,
        true,
        false,
        dpi,
        tc,
    );

    draw_bell_with_badge(p, style, bell_x, cy, ico_sz, unread, ink, t, dpi, tc);
}

#[allow(clippy::too_many_arguments)]
fn draw_horizontal_desktop_cc(
    p: &Painter<'_>,
    r: RectF,
    style: DockStatusStyle,
    vm: &ShellViewModel,
    wifi_col: Color,
    vol_ico: IconKind,
    vol_col: Color,
    unread: usize,
    ink: Color,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
) {
    let cy = r.center_y();
    let ico_sz = sel(
        style == DockStatusStyle::MinimalGlyph,
        (r.h * 0.48).clamp(14.5, 17.5),
        (r.h * 0.44).clamp(13.5, 16.5),
    );
    if style == DockStatusStyle::SegmentedBento {
        let gap = 4.0;
        let tile_w = ((r.w - gap * 2.0) / 3.0).max(22.0);
        let t0 = RectF::new(r.x, r.y, tile_w, r.h);
        let t1 = RectF::new(t0.right() + gap, r.y, tile_w, r.h);
        let t2 = RectF::new(t1.right() + gap, r.y, tile_w, r.h);
        for tr in [t0, t1] {
            p.fill_rounded_rect(tr, 8.0, t.surface2.with_alpha(0.76));
            p.stroke_rounded_rect(tr, 8.0, t.border_subtle, 1.0, false);
        }
        let bell_bg = sel(
            unread > 0,
            t.accent_primary.with_alpha(0.18),
            t.surface2.with_alpha(0.76),
        );
        let bell_bd = sel(
            unread > 0,
            t.accent_primary.with_alpha(0.55),
            t.border_subtle,
        );
        p.fill_rounded_rect(t2, 8.0, bell_bg);
        p.stroke_rounded_rect(t2, 8.0, bell_bd, 1.0, false);
        p.draw_icon(IconKind::Wifi, t0.center_x(), cy, ico_sz, wifi_col);
        p.draw_icon(vol_ico, t1.center_x(), cy, ico_sz, vol_col);
        draw_bell_with_badge(p, style, t2.center_x(), cy, ico_sz, unread, ink, t, dpi, tc);
        return;
    }

    let inner = r.inset(10.0, 0.0);
    let step = inner.w / 3.0;
    let cx0 = inner.x + step * 0.5;
    let cx1 = inner.x + step * 1.5;
    let cx2 = inner.x + step * 2.5;
    if style == DockStatusStyle::BraunTelemetry {
        let led_col = sel(
            vm.quick_controls.wifi_connected,
            t.state_success,
            t.state_warning,
        );
        p.fill_circle(r.x + 6.5, cy, 2.2, led_col);
        p.draw_hairline_divider(
            inner.x + step,
            r.y + 6.0,
            inner.x + step,
            r.bottom() - 6.0,
            t,
            dpi,
        );
        p.draw_hairline_divider(
            inner.x + step * 2.0,
            r.y + 6.0,
            inner.x + step * 2.0,
            r.bottom() - 6.0,
            t,
            dpi,
        );
    }
    p.draw_icon(IconKind::Wifi, cx0, cy, ico_sz, wifi_col);
    p.draw_icon(vol_ico, cx1, cy, ico_sz, vol_col);
    draw_bell_with_badge(p, style, cx2, cy, ico_sz, unread, ink, t, dpi, tc);
}

#[allow(clippy::too_many_arguments)]
fn draw_bell_with_badge(
    p: &Painter<'_>,
    style: DockStatusStyle,
    cx: f32,
    cy: f32,
    ico_sz: f32,
    unread: usize,
    ink: Color,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
) {
    let bell_col = sel(unread > 0, t.accent_primary, ink);
    p.draw_icon(IconKind::Bell, cx, cy, ico_sz, bell_col);
    if unread == 0 {
        return;
    }
    if matches!(
        style,
        DockStatusStyle::BraunTelemetry | DockStatusStyle::AuroraPill
    ) {
        let lbl = if unread > 9 {
            "9+".into()
        } else {
            unread.to_string()
        };
        let bw = sel(lbl.len() > 1, 16.0, 13.0);
        let br = RectF::new(cx + 1.0, cy - 10.0, bw, 12.0);
        let rad = sel(style == DockStatusStyle::BraunTelemetry, 3.0, 6.0);
        p.fill_rounded_rect(br, rad, t.state_danger);
        p.draw_text_role(
            &lbl,
            br,
            TypeRole::MicroBadge,
            t.accent_ink,
            TextAlign::Center,
            true,
            false,
            dpi,
            tc,
        );
    } else {
        p.fill_circle(cx + 5.2, cy - 4.8, 3.5, t.surface1);
        p.fill_circle(cx + 5.2, cy - 4.8, 2.3, t.state_danger);
    }
}

fn batt_color(pct: u8, chg: bool, ink: Color, t: &ThemeSnapshot) -> Color {
    sel(
        chg,
        t.state_success,
        sel(
            pct <= 15,
            t.state_danger,
            sel(pct <= 30, t.state_warning, ink),
        ),
    )
}

fn draw_mini_battery_glyph(p: &Painter<'_>, x: f32, cy: f32, pct: u8, charging: bool, col: Color) {
    let body = RectF::new(x, cy - 4.5, 14.5, 9.0);
    p.stroke_rounded_rect(body, 2.2, col, 1.15, false);
    p.fill_rounded_rect(RectF::new(body.right() + 0.5, cy - 2.0, 1.8, 4.0), 0.9, col);
    let fill_w = ((body.w - 3.6) * (f32::from(pct.min(100)) / 100.0)).max(1.5);
    p.fill_rounded_rect(
        RectF::new(body.x + 1.8, body.y + 1.8, fill_w, body.h - 3.6),
        1.1,
        col.with_alpha(sel(charging, 0.95, 0.85)),
    );
}
