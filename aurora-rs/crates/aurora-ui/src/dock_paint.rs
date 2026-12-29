//! Pure Native GPU rendering helpers for all 21 Dock architectures, 5 indicator styles,
//! 4 hover styles, pinned Folder Stacks, 10-state Teams presence jewels, unread badges,
//! and per-app audio pips.

#[path = "dock_architectures.rs"]
pub mod dock_architectures;

use aurora_core::{Color, ShellRuntimePreferences};
use aurora_design::{IndicatorGeometry, InteractionState, ThemeSnapshot, TypeRole};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutFrameBuilder, LayoutNode,
    NodeId, Painter, RectF, TextLayoutCache,
};
use aurora_win32::AppPresenceStatus;

use crate::dock::{DockAppSlot, DockComputedLayout, DockEdge, DockState};
pub use crate::dock_events::{
    resolve_empty_dock_double_click, resolve_empty_dock_middle_click, resolve_empty_dock_wheel,
};
use crate::dock_layout::{
    DockFolderSlot, NODE_DOCK_CLOCK, NODE_DOCK_CONTROL_CENTER, NODE_DOCK_TRAY_CHEVRON,
};
use crate::focus::FocusManager;
use crate::icon_draw::{draw_atlas_icon_with_fallback, draw_icon_monogram_fallback};
use crate::snapshot::{DockAppView, DockWidgetSlotView, ShellViewModel};

pub use dock_architectures::{
    arch_has_bespoke_item_frame, draw_architecture_item_chrome, draw_architecture_shell,
};

#[inline]
fn sel<T>(c: bool, a: T, b: T) -> T {
    if c {
        a
    } else {
        b
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_dock_app_item(
    p: &Painter<'_>,
    lay: &DockComputedLayout,
    slot: &DockAppSlot,
    app: &DockAppView,
    vm: &ShellViewModel,
    state: &DockState,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    atlas: &mut IconAtlas,
    dev_gen: u64,
    dpi: f32,
    tc: &mut TextLayoutCache,
    b: &mut LayoutFrameBuilder,
    ord: u32,
) {
    let act = app.group.has_active;
    let st = focus.resolve_state(
        slot.node_id,
        state.hovered_node,
        state.pressed_node,
        act,
        false,
        false,
    );
    let vr = slot.visual_rect;
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    draw_architecture_item_chrome(p, lay.style.id, vr, hov, act, t);
    if hov {
        draw_hover_fx(p, vr, slot.base_rect, &vm.preferences.dock_hover_style, t);
    }
    let plate = match st {
        InteractionState::Pressed => Some(t.control_pressed),
        InteractionState::Selected => Some(t.selection_fill),
        InteractionState::Hover => Some(t.control_hover),
        _ => None,
    };
    if let Some(fill) = plate {
        p.fill_rounded_rect(vr.outset(3.0, 3.0), 10.0, fill);
    }
    if st.shows_focus_ring() {
        p.draw_focus_ring(vr.outset(2.0, 2.0), 10.0, t);
    }
    let look = app.effective_icon_look(vm.global_icon_look);
    let g = &app.group;
    let keys = [
        app.icon_key.as_str(),
        g.group_key.as_str(),
        g.executable_path.as_str(),
    ];
    if !draw_atlas_icon_with_fallback(p, atlas, dev_gen, &keys, look, t, vr) {
        draw_icon_monogram_fallback(
            p,
            vr,
            9.0,
            &g.display_name,
            "A",
            TypeRole::RowTitle,
            t.text_primary,
            t,
            dpi,
            tc,
        );
    }
    if app.is_running() || act {
        draw_running_indicator(p, lay, slot, act, &vm.preferences, t);
    }
    draw_app_overlays(p, vr, app, vm, state, t, dpi, tc);
    let a11y = A11yNode::new(A11yRole::Button, g.display_name.clone(), 0).with_state(A11yState {
        selected: act,
        focused: focus.focused() == Some(slot.node_id),
        pressed: st == InteractionState::Pressed,
        ..Default::default()
    });
    push_dock_node(
        b,
        slot.node_id,
        vr.outset(2.0, 2.0),
        3,
        ord,
        a11y,
        g.display_name.clone(),
    );
}

fn draw_hover_fx(p: &Painter<'_>, vr: RectF, base: RectF, style: &str, t: &ThemeSnapshot) {
    let acc = t.accent_primary;
    match style.trim().to_ascii_lowercase().as_str() {
        "glow" => p.fill_radial_glow(
            vr.center_x(),
            vr.center_y(),
            vr.w * 0.78,
            vr.h * 0.78,
            acc.with_alpha(0.36),
        ),
        "scale" => {
            p.stroke_rounded_rect(vr.outset(2.5, 2.5), 11.0, acc.with_alpha(0.45), 1.2, false)
        }
        "wave" | "lift" => p.fill_radial_glow(
            vr.center_x(),
            base.bottom() + 2.0,
            vr.w * 0.50,
            5.0,
            Color::BLACK.with_alpha(0.30),
        ),
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_app_overlays(
    p: &Painter<'_>,
    vr: RectF,
    app: &DockAppView,
    vm: &ShellViewModel,
    state: &DockState,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
) {
    if vm.preferences.dock_per_app_audio_enabled && app.group.audio_pid.is_some() {
        let (cx, cy) = (vr.x + 6.0, vr.bottom() - 6.0);
        p.fill_circle(cx, cy, 7.0, t.surface1);
        let (ico, col) = sel(
            app.group.audio_muted,
            (IconKind::Mute, t.state_danger),
            (IconKind::Volume, t.accent_primary),
        );
        p.draw_icon(ico, cx, cy, 9.0, col);
    }
    if vm.preferences.dock_presence_badges_enabled {
        if let Some(pres) = app.presence {
            let (jc, pulse) = teams_presence_visual(pres, t);
            let (cx, cy) = (vr.right() - 3.0, vr.bottom() - 3.0);
            if pulse && !vm.reduced_motion {
                let pr = 6.2 + state.pulse_phase.sin().abs() * 2.2;
                p.stroke_circle(cx, cy, pr, jc.with_alpha(0.45), 1.4, false);
            }
            p.draw_presence_jewel(cx, cy, jc, t.surface1);
        }
    }
    if app.unread.is_visible() {
        if app.unread.count > 0 {
            p.draw_unread_badge(vr.right() - 1.0, vr.y + 3.0, app.unread.count, t, dpi, tc);
        } else {
            p.draw_presence_jewel(vr.right() - 2.0, vr.y + 4.0, t.state_danger, t.surface1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_dock_folder_item(
    p: &Painter<'_>,
    lay: &DockComputedLayout,
    fld: &DockFolderSlot,
    state: &DockState,
    t: &ThemeSnapshot,
    focus: &FocusManager,
    tok: u64,
    b: &mut LayoutFrameBuilder,
    ord: u32,
) {
    let st = focus.resolve_state(
        fld.node_id,
        state.hovered_node,
        state.pressed_node,
        false,
        false,
        false,
    );
    let r = fld.rect;
    let hov = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    let bespoke = arch_has_bespoke_item_frame(lay.style.id);
    draw_architecture_item_chrome(p, lay.style.id, r, hov, false, t);
    let ink = if bespoke && st == InteractionState::Default {
        t.text_primary
    } else {
        p.draw_interaction_frame(r, 10.0, st, false, t).ink
    };
    if !bespoke {
        p.fill_rounded_rect(r.inset(2.0, 2.0), 8.0, t.accent_primary.with_alpha(0.16));
    }
    p.draw_icon(
        IconKind::Folder,
        r.center_x(),
        r.center_y(),
        (r.w * 0.50).clamp(14.0, 22.0),
        sel(hov, t.accent_primary, ink),
    );
    p.fill_circle(r.right() - 5.0, r.y + 5.0, 2.2, t.accent_primary);
    let a11y = A11yNode::new(A11yRole::Button, fld.label.clone(), tok).with_state(A11yState {
        focused: focus.focused() == Some(fld.node_id),
        pressed: st == InteractionState::Pressed,
        ..Default::default()
    });
    let tip = format!("{} ({})", fld.label, fld.path);
    push_dock_node(b, fld.node_id, r.outset(2.0, 2.0), 3, ord, a11y, tip);
}

pub(crate) fn draw_fallback_dock_widget(
    p: &Painter<'_>,
    r: RectF,
    slot: &DockWidgetSlotView,
    vm: &ShellViewModel,
    t: &ThemeSnapshot,
    dpi: f32,
    tc: &mut TextLayoutCache,
) {
    let k = slot.kind.trim().to_ascii_lowercase();
    let (ico, pri, sec, num) = fallback_chip_fields(&k, &slot.kind, vm);
    let def = InteractionState::Default;
    p.draw_dock_chip_2line(r, Some(ico), &pri, sec.as_deref(), num, def, t, dpi, tc);
}

fn fallback_chip_fields(
    k: &str,
    raw: &str,
    vm: &ShellViewModel,
) -> (IconKind, String, Option<String>, bool) {
    let or_def = |s: &str, fb: &str| sel(s.is_empty(), fb, s).to_string();
    match k {
        "media" => (
            sel(vm.media.is_playing, IconKind::Pause, IconKind::Play),
            or_def(&vm.media.title, "Medya"),
            (!vm.media.artist.is_empty()).then(|| vm.media.artist.clone()),
            false,
        ),
        "weather" => {
            let t = if vm.weather.valid {
                format!("{:.0}°C", vm.weather.temp_c)
            } else {
                "19°C".into()
            };
            (
                IconKind::Cloud,
                t,
                Some(or_def(&vm.weather.city, "İstanbul")),
                true,
            )
        }
        "system" => {
            let (c, r) = (
                format!("CPU {:.0}%", vm.metrics.cpu_percent),
                format!("RAM {:.0}%", vm.metrics.ram_percent),
            );
            (IconKind::Activity, c, Some(r), true)
        }
        "battery" => {
            let s = sel(vm.metrics.is_charging, "Şarj", "Pil").into();
            (
                IconKind::Battery,
                format!("{}%", vm.metrics.battery_percent),
                Some(s),
                true,
            )
        }
        "volume-slider" => {
            let ico = sel(vm.audio.is_master_muted, IconKind::Mute, IconKind::Volume);
            (
                ico,
                format!("{}%", vm.audio.master_volume_percent),
                Some("Ses".into()),
                true,
            )
        }
        "mic-privacy" => {
            let (ico, lbl) = sel(
                vm.audio.is_mic_muted,
                (IconKind::MicOff, "Kapalı"),
                (IconKind::Mic, "Mikrofon"),
            );
            (ico, lbl.into(), None, false)
        }
        "quick-tools" => (IconKind::Scissors, "Araçlar".into(), None, false),
        "clock" => (
            IconKind::Clock,
            or_def(&vm.clock_hhmm, "14:28"),
            (!vm.date_short.is_empty()).then(|| vm.date_short.clone()),
            true,
        ),
        _ => (IconKind::Sparkles, raw.into(), None, false),
    }
}

fn draw_running_indicator(
    p: &Painter<'_>,
    lay: &DockComputedLayout,
    slot: &DockAppSlot,
    active: bool,
    prefs: &ShellRuntimePreferences,
    t: &ThemeSnapshot,
) {
    let style = lay.style;
    let accent = match style.id {
        "braun-atelier" => Color::from_hex("#FF5A1F"),
        "leica-dial" => Color::from_hex("#E11D48"),
        _ => t.accent_primary,
    };
    let col = sel(active, accent, t.text_secondary.with_alpha(0.75));
    let sr = lay.shell_rect;
    let (cx, cy) = match lay.edge {
        DockEdge::Bottom => (slot.base_rect.center_x(), sr.bottom() - 4.5),
        DockEdge::Top => (slot.base_rect.center_x(), sr.y + 4.5),
        DockEdge::Left => (sr.x + 4.5, slot.base_rect.center_y()),
        DockEdge::Right => (sr.right() - 4.5, slot.base_rect.center_y()),
    };
    let orient = |w: f32, h: f32, yo: f32| {
        sel(
            lay.edge.is_vertical(),
            RectF::new(cx - h * 0.5, cy - w * 0.5, h, w),
            RectF::new(cx - w * 0.5, yo - h * 0.5, w, h),
        )
    };
    match prefs
        .dock_indicator_style
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "dot" => p.fill_circle(cx, cy, sel(active, 2.8, 1.9), col),
        "glow" => {
            let w = sel(active, 16.0, 9.0);
            if active {
                p.fill_radial_glow(cx, cy, w * 0.78, 6.0, col.with_alpha(0.48));
            }
            p.fill_rounded_rect(orient(w, 3.0, cy), 1.5, col);
        }
        "line" | "bar" => p.fill_rect(orient(sel(active, 16.0, 9.0), 2.2, cy), col),
        "underline" => {
            let w = sel(active, (slot.base_rect.w * 0.76).clamp(16.0, 32.0), 10.0);
            let uy = match lay.edge {
                DockEdge::Bottom => sr.bottom() - 2.2,
                DockEdge::Top => sr.y + 2.2,
                _ => cy,
            };
            p.fill_rounded_rect(orient(w, 2.5, uy), 1.25, col);
        }
        _ => {
            let iw = style.indicator_width_dip;
            let (w, h) = (
                sel(active, iw, (iw * 0.55).max(4.0)),
                style.indicator_height_dip.max(2.0),
            );
            match style.indicator {
                IndicatorGeometry::Dot => p.fill_circle(cx, cy, sel(active, 2.6, 1.9), col),
                IndicatorGeometry::Glow => {
                    if active {
                        p.fill_radial_glow(cx, cy, w * 0.7, 5.0, col.with_alpha(0.40));
                    }
                    p.fill_rounded_rect(orient(w, h, cy), h * 0.5, col);
                }
                IndicatorGeometry::MachinedTick => p.fill_rect(orient(w, h, cy), col),
                _ => p.fill_rounded_rect(orient(w, h, cy), h * 0.5, col),
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_dock_node(
    b: &mut LayoutFrameBuilder,
    id: NodeId,
    bounds: RectF,
    z_index: i32,
    ord: u32,
    a11y: A11yNode,
    tip: String,
) {
    b.push_node(LayoutNode {
        id,
        bounds,
        clip: None,
        z_index,
        interactive: true,
        focusable: true,
        focus_order: Some(ord),
        action: HitAction::Invoke(id.0),
        a11y,
        tooltip: Some(tip),
    });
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
    let (h, pr) = (state.hovered_node, state.pressed_node);
    if !lay.tray_chevron_rect.is_empty() {
        let r = lay.tray_chevron_rect;
        let st = focus.resolve_state(NODE_DOCK_TRAY_CHEVRON, h, pr, false, false, false);
        let ink = if st == InteractionState::Default {
            t.text_primary
        } else {
            p.draw_interaction_frame(r, 9.0, st, false, t).ink
        };
        p.draw_icon(IconKind::ChevronUp, r.center_x(), r.center_y(), 14.0, ink);
        let a11y = A11yNode::new(A11yRole::Button, "Sistem Tepsisi", 0);
        push_dock_node(
            b,
            NODE_DOCK_TRAY_CHEVRON,
            r,
            2,
            900,
            a11y,
            "Sistem Tepsisi".into(),
        );
    }
    if !lay.control_center_rect.is_empty() {
        let r = lay.control_center_rect;
        let st = focus.resolve_state(NODE_DOCK_CONTROL_CENTER, h, pr, false, false, false);
        let ink = if st == InteractionState::Default {
            t.text_primary
        } else {
            p.draw_interaction_frame(r, 9.0, st, false, t).ink
        };
        let qc = &vm.quick_controls;
        let wifi_col = if qc.wifi_connected || qc.wifi_enabled {
            ink
        } else {
            t.text_disabled
        };
        let vol_ico = if vm.audio.is_master_muted {
            IconKind::Mute
        } else {
            IconKind::Volume
        };
        let vol_col = if vm.audio.is_master_muted {
            t.state_warning
        } else {
            ink
        };
        let unread = vm.notifications.len();
        let cy = r.center_y();
        if r.w >= 54.0 {
            let step = (r.w - 8.0) / 3.0;
            let cx0 = r.x + 4.0 + step * 0.5;
            let cx1 = r.x + 4.0 + step * 1.5;
            let cx2 = r.x + 4.0 + step * 2.5;
            p.draw_icon(IconKind::Wifi, cx0, cy, 12.5, wifi_col);
            p.draw_icon(vol_ico, cx1, cy, 12.5, vol_col);
            let bell_col = if unread > 0 { t.accent_primary } else { ink };
            p.draw_icon(IconKind::Bell, cx2, cy, 12.5, bell_col);
            if unread > 0 {
                p.fill_circle(cx2 + 5.2, cy - 5.0, 2.8, t.state_danger);
            }
        } else {
            let cx0 = r.center_x() - 8.0;
            let cx1 = r.center_x() + 8.0;
            p.draw_icon(IconKind::Wifi, cx0, cy, 11.5, wifi_col);
            p.draw_icon(vol_ico, cx1, cy, 11.5, vol_col);
            if unread > 0 {
                p.fill_circle(r.right() - 5.0, r.y + 5.0, 2.8, t.state_danger);
            }
        }
        let tip = if unread > 0 {
            format!("Kontrol Merkezi · {unread} bildirim")
        } else {
            "Kontrol Merkezi ve Bildirimler".into()
        };
        let a11y = A11yNode::new(A11yRole::Button, "Kontrol Merkezi ve Bildirimler", 0);
        push_dock_node(b, NODE_DOCK_CONTROL_CENTER, r, 2, 901, a11y, tip);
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

pub fn subtle_indicator_color(theme: &ThemeSnapshot) -> Color {
    theme.border_strong.with_alpha(0.65)
}

pub fn teams_presence_visual(status: AppPresenceStatus, theme: &ThemeSnapshot) -> (Color, bool) {
    use AppPresenceStatus as P;
    match status {
        P::Available => (theme.state_success, false),
        P::InMeeting | P::InCall => (theme.state_danger, true),
        P::Presenting => (Color::from_hex("#DC2626"), true),
        P::DoNotDisturb => (theme.state_danger, false),
        P::Busy => (Color::from_hex("#EF4444"), false),
        P::BeRightBack | P::Away => (theme.state_warning, false),
        P::OutOfOffice => (Color::from_hex("#A855F7"), false),
        P::Offline => (theme.text_disabled, false),
    }
}
