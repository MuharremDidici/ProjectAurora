//! Dedicated Pure Native `FlyoutKind::WidgetDetail` panels anchored directly above clicked
//! Dock widgets (Item #3) — Core Sizing, Action Routing, shared `WdUi` helper, Market FX,
//! and sleek Catalog Fallback.

use aurora_core::Color;
use aurora_design::{
    pick_readable_ink_color, InteractionState, MaterialKind, SurfaceRadii, TypeRole as R,
};
use aurora_render::{
    A11yNode, A11yRole, HitAction, IconAtlas, IconKind, LayoutNode, NodeId, RectF, TextAlign,
};

use crate::actions::{QuickControlKind, UiAction};
use crate::controls::{ControlCtx, Slider};
use crate::dock_widget_menu::dock_widget_display_title;
use crate::snapshot::ShellViewModel;
use crate::surface_material::resolve_surface_material;
use crate::tray_popover::{pick, rf};
use crate::widget_detail_panels_b::{
    render_battery_detail, render_media_detail, render_system_detail, render_weather_detail,
};
use crate::widget_detail_panels_c::{
    render_ai_quota_detail, render_audio_bright_detail, render_desktops_detail,
    render_network_detail, render_pomodoro_detail,
};

pub const NODE_WD_OPEN_STUDIO: NodeId = NodeId(9_001);
pub const NODE_WD_AI_SETTINGS: NodeId = NodeId(9_002);
pub const NODE_WD_POWER_EFF: NodeId = NodeId(9_010);
pub const NODE_WD_POWER_BAL: NodeId = NodeId(9_011);
pub const NODE_WD_POWER_PERF: NodeId = NodeId(9_012);
pub const NODE_WD_MEDIA_PREV: NodeId = NodeId(9_020);
pub const NODE_WD_MEDIA_PLAY: NodeId = NodeId(9_021);
pub const NODE_WD_MEDIA_NEXT: NodeId = NodeId(9_022);
pub const NODE_WD_VOL_MUTE: NodeId = NodeId(9_023);
pub const NODE_WD_MIC_MUTE: NodeId = NodeId(9_024);
pub const NODE_WD_COPY_LOCAL_IP: NodeId = NodeId(9_030);
pub const NODE_WD_NET_WIFI: NodeId = NodeId(9_031);
pub const NODE_WD_POMO_CYCLE: NodeId = NodeId(9_040);
pub const NODE_WD_POMO_TOGGLE: NodeId = NodeId(9_041);
pub const NODE_WD_POMO_RESET: NodeId = NodeId(9_042);
pub const NODE_WD_DESKTOP_ADD: NodeId = NodeId(9_050);
pub const NODE_WD_DESKTOP_BASE: u64 = 9_060;
pub const NODE_WD_KB_BASE: u64 = 9_080;
pub const NODE_WD_AUDIO_OUT_BASE: u64 = 9_100;
pub const NODE_WD_APP_MUTE_BASE: u64 = 9_120;
pub const NODE_WD_SLIDER_MEDIA: NodeId = NodeId(9_200);
pub const NODE_WD_SLIDER_VOL: NodeId = NodeId(9_201);
pub const NODE_WD_SLIDER_MIC: NodeId = NodeId(9_202);
pub const NODE_WD_SLIDER_BRIGHT: NodeId = NodeId(9_203);
pub const NODE_WD_SLIDER_APP_BASE: u64 = 9_210;

/// Canonical logical DIP `(width, height)` for each `FlyoutKind::WidgetDetail { kind }` family.
pub fn widget_detail_size_dip(kind: &str) -> (f32, f32) {
    match kind.trim().to_ascii_lowercase().as_str() {
        "weather" => (352.0, 296.0),
        "battery" | "bt-battery-chip" | "power-mode" => (356.0, 330.0),
        "system" | "gpu-stats" | "disk-io" | "storage-space" | "thermal-sensor" | "uptime"
        | "screen-time" => (368.0, 362.0),
        "media" | "album-companion" | "mini-spectrum" => (364.0, 272.0),
        "network" | "wifi-signal" | "vpn-status" | "local-ip" | "ping-watch" | "dns-link" => {
            (352.0, 288.0)
        }
        k if k == "ai-quota" || k == "local-ai-pulse" || k.starts_with("ai-") => (364.0, 408.0),
        "volume-slider" | "brightness-slider" | "audio-output" | "mic-privacy" => (360.0, 350.0),
        "keyboard-layout" => (316.0, 284.0),
        "desktops" => (348.0, 246.0),
        "market" => (356.0, 276.0),
        "pomodoro" | "stopwatch" | "countdown-chip" => (328.0, 282.0),
        _ => (324.0, 212.0),
    }
}

/// Maps any clicked [`NodeId`] inside `FlyoutKind::WidgetDetail` to its typed [`UiAction`].
pub fn widget_detail_action(nid: NodeId, _kind: &str, vm: &ShellViewModel) -> Option<UiAction> {
    let id = nid.0;
    let studio = |s: &str| {
        Some(UiAction::OpenSettingsStudio {
            initial_section: Some(s.into()),
        })
    };
    match nid {
        NODE_WD_OPEN_STUDIO => studio("widgets"),
        NODE_WD_AI_SETTINGS => studio("ai"),
        NODE_WD_POWER_EFF => Some(UiAction::SetPowerMode("efficiency".into())),
        NODE_WD_POWER_BAL => Some(UiAction::SetPowerMode("balanced".into())),
        NODE_WD_POWER_PERF => Some(UiAction::SetPowerMode("performance".into())),
        NODE_WD_MEDIA_PREV => Some(UiAction::MediaPrevious),
        NODE_WD_MEDIA_PLAY => Some(UiAction::MediaPlayPause),
        NODE_WD_MEDIA_NEXT => Some(UiAction::MediaNext),
        NODE_WD_VOL_MUTE => Some(UiAction::ToggleMasterMute),
        NODE_WD_MIC_MUTE => Some(UiAction::ToggleMicMute),
        NODE_WD_COPY_LOCAL_IP => Some(UiAction::CopyLocalIp),
        NODE_WD_NET_WIFI => Some(UiAction::ToggleQuickControl {
            kind: QuickControlKind::Wifi,
        }),
        NODE_WD_POMO_CYCLE => Some(UiAction::PomodoroCycleDuration),
        NODE_WD_POMO_TOGGLE => Some(UiAction::PomodoroToggle),
        NODE_WD_POMO_RESET => Some(UiAction::PomodoroReset),
        NODE_WD_DESKTOP_ADD => Some(UiAction::AddVirtualDesktop),
        _ if (NODE_WD_DESKTOP_BASE..NODE_WD_DESKTOP_BASE + 12).contains(&id) => Some(
            UiAction::SwitchVirtualDesktop((id - NODE_WD_DESKTOP_BASE) as usize + 1),
        ),
        _ if (NODE_WD_KB_BASE..NODE_WD_KB_BASE + 16).contains(&id) => {
            let kb = vm.keyboard_layouts.get((id - NODE_WD_KB_BASE) as usize)?;
            Some(UiAction::SwitchKeyboardLayout(kb.hkl_hex.clone()))
        }
        _ if (NODE_WD_AUDIO_OUT_BASE..NODE_WD_AUDIO_OUT_BASE + 8).contains(&id) => {
            let d = vm
                .audio
                .outputs
                .get((id - NODE_WD_AUDIO_OUT_BASE) as usize)?;
            Some(UiAction::SelectAudioOutput {
                device_id: d.id.clone(),
            })
        }
        _ if (NODE_WD_APP_MUTE_BASE..NODE_WD_APP_MUTE_BASE + 8).contains(&id) => {
            let s = vm
                .audio
                .app_sessions
                .get((id - NODE_WD_APP_MUTE_BASE) as usize)?;
            Some(UiAction::ToggleAppAudioMute { pid: s.process_id })
        }
        _ => None,
    }
}

pub(crate) fn render_widget_detail_ctx(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    kind: &str,
    vm: &ShellViewModel,
    atlas: &mut IconAtlas,
    dev_gen: u64,
) {
    let rad = SurfaceRadii::for_flyout();
    let mat = resolve_surface_material(MaterialKind::FrostedMica, ctx.theme, &vm.preferences);
    ctx.frame.push_opaque_shell(r);
    ctx.painter
        .draw_crystal_surface(r, rad.outer, ctx.theme, &mat, true);

    let k = kind.trim().to_ascii_lowercase();
    let clipped = ctx.painter.push_rounded_clip(r, rad.outer);
    let mut ui = WdUi(ctx);
    match k.as_str() {
        "weather" => render_weather_detail(&mut ui, r, rad, vm),
        "battery" | "bt-battery-chip" | "power-mode" => render_battery_detail(&mut ui, r, rad, vm),
        "system" | "gpu-stats" | "disk-io" | "storage-space" | "thermal-sensor" | "uptime"
        | "screen-time" => render_system_detail(&mut ui, r, rad, vm),
        "media" | "album-companion" | "mini-spectrum" => {
            render_media_detail(&mut ui, r, rad, vm, atlas, dev_gen)
        }
        "network" | "wifi-signal" | "vpn-status" | "local-ip" | "ping-watch" | "dns-link" => {
            render_network_detail(&mut ui, r, rad, vm)
        }
        s if s == "ai-quota" || s == "local-ai-pulse" || s.starts_with("ai-") => {
            render_ai_quota_detail(&mut ui, r, rad, vm)
        }
        "volume-slider" | "brightness-slider" | "audio-output" | "mic-privacy" => {
            render_audio_bright_detail(&mut ui, r, rad, vm)
        }
        "keyboard-layout" => render_keyboard_detail(&mut ui, r, rad, vm),
        "desktops" => render_desktops_detail(&mut ui, r, rad, vm),
        "market" => render_market_detail(&mut ui, r, rad, vm),
        "pomodoro" | "stopwatch" | "countdown-chip" => {
            render_pomodoro_detail(&mut ui, r, rad, &k, vm)
        }
        _ => render_fallback_detail(&mut ui, r, rad, &k, vm),
    }
    if clipped {
        ui.0.painter.pop_rounded_clip();
    }
}

/// Concise zero-boilerplate painter helper shared across `WidgetDetail` panel modules.
pub(crate) struct WdUi<'a, 'b, 'c>(pub &'a mut ControlCtx<'b, 'c>);

impl WdUi<'_, '_, '_> {
    pub(crate) fn txt(&mut self, r: RectF, s: &str, role: R, col: Color, align: TextAlign) {
        let (p, dpi, tc) = (self.0.painter, self.0.dpi_scale, &mut *self.0.text_cache);
        p.draw_text_role(s, r, role, col, align, true, false, dpi, tc);
    }
    pub(crate) fn lp(&mut self, r: RectF, s: &str, role: R) {
        self.txt(r, s, role, self.0.theme.text_primary, TextAlign::Left);
    }
    pub(crate) fn ls(&mut self, r: RectF, s: &str, role: R) {
        self.txt(r, s, role, self.0.theme.text_secondary, TextAlign::Left);
    }
    pub(crate) fn lc(&mut self, r: RectF, s: &str, role: R, col: Color) {
        self.txt(r, s, role, col, TextAlign::Left);
    }
    pub(crate) fn cp(&mut self, r: RectF, s: &str, role: R) {
        self.txt(r, s, role, self.0.theme.text_primary, TextAlign::Center);
    }
    pub(crate) fn cs(&mut self, r: RectF, s: &str, role: R) {
        self.txt(r, s, role, self.0.theme.text_secondary, TextAlign::Center);
    }
    pub(crate) fn cc(&mut self, r: RectF, s: &str, role: R, col: Color) {
        self.txt(r, s, role, col, TextAlign::Center);
    }
    pub(crate) fn rp(&mut self, r: RectF, s: &str, role: R) {
        self.txt(r, s, role, self.0.theme.text_primary, TextAlign::Right);
    }
    pub(crate) fn rs(&mut self, r: RectF, s: &str, role: R) {
        self.txt(r, s, role, self.0.theme.text_secondary, TextAlign::Right);
    }
    pub(crate) fn rc(&mut self, r: RectF, s: &str, role: R, col: Color) {
        self.txt(r, s, role, col, TextAlign::Right);
    }
    pub(crate) fn div(&self, r: RectF, y: f32) {
        let (p, t, dpi) = (self.0.painter, self.0.theme, self.0.dpi_scale);
        p.draw_hairline_divider(r.x + 14.0, y, r.right() - 14.0, y, t, dpi);
    }
    pub(crate) fn card(&self, r: RectF, rad: f32) {
        let (p, t) = (self.0.painter, self.0.theme);
        p.fill_rounded_rect(r, rad, t.surface_recessed.with_alpha(0.50));
        p.stroke_rounded_rect(r, rad, t.border_subtle.with_alpha(0.34), 0.85, false);
    }
    pub(crate) fn header(&mut self, r: RectF, title: &str, badge: &str, col: Color) {
        let bw = (badge.chars().count() as f32 * 6.4 + 20.0).clamp(60.0, 132.0);
        let tr = rf(r.x + 16.0, r.y + 13.0, (r.w - bw - 38.0).max(80.0), 22.0);
        self.lp(tr, title, R::SectionTitle);
        if !badge.is_empty() {
            let br = rf(r.right() - 16.0 - bw, r.y + 14.0, bw, 20.0);
            let p = self.0.painter;
            p.fill_rounded_rect(br, 10.0, col.with_alpha(0.12));
            p.stroke_rounded_rect(br, 10.0, col.with_alpha(0.28), 0.85, false);
            let ink = col.lerp(self.0.theme.text_primary, 0.28);
            self.cc(br, badge, R::ChipSecondary, ink);
        }
        self.div(r, r.y + 42.0);
    }
    pub(crate) fn bar(&self, r: RectF, frac: f32, col: Color) {
        let rad = r.h * 0.5;
        let bg = self.0.theme.surface3.with_alpha(0.55);
        self.0.painter.fill_rounded_rect(r, rad, bg);
        let fw = (r.w * frac.clamp(0.0, 1.0)).max(0.0);
        if fw > 1.0 {
            let fr = rf(r.x, r.y, fw.max(r.h).min(r.w), r.h);
            self.0
                .painter
                .fill_rounded_rect(fr, rad, col.with_alpha(0.92));
        }
    }
    pub(crate) fn btn(
        &mut self,
        id: NodeId,
        lbl: &str,
        ico: Option<IconKind>,
        cfg: (bool, bool, f32),
        r: RectF,
    ) {
        let t = self.0.theme;
        let is_light = t.color_mode == aurora_core::ColorMode::Light;
        let st = self.0.state_for(id, cfg.1, false, false);
        let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
        let focal = cfg.0 || cfg.1;
        let (fill, bd, ink) = if focal {
            let a = pick(st == InteractionState::Pressed, 0.28, pick(hot, 0.24, 0.17));
            (
                t.accent_primary.with_alpha(a),
                t.accent_primary.with_alpha(pick(hot, 0.56, 0.40)),
                t.text_primary,
            )
        } else {
            let f = if st == InteractionState::Pressed {
                t.control_pressed
            } else if hot {
                t.control_hover
            } else {
                t.surface_recessed.with_alpha(0.48)
            };
            (
                f,
                t.border_subtle.with_alpha(pick(hot, 0.52, 0.34)),
                pick(hot, t.text_primary, t.text_secondary),
            )
        };
        let rad = cfg.2.min(r.h * 0.5);
        self.0.painter.fill_rounded_rect(r, rad, fill);
        if focal && !t.is_high_contrast {
            let hi = Color::WHITE.with_alpha(pick(is_light, 0.45, 0.12));
            self.0
                .painter
                .fill_rect(rf(r.x + 8.0, r.y + 0.6, (r.w - 16.0).max(2.0), 0.8), hi);
        }
        self.0.painter.stroke_rounded_rect(r, rad, bd, 0.85, false);
        if st.shows_focus_ring() {
            self.0.painter.draw_focus_ring(r, rad, t);
        }
        match (ico, lbl.is_empty()) {
            (Some(ic), true) => self
                .0
                .painter
                .draw_icon(ic, r.center_x(), r.center_y(), 14.0, ink),
            (Some(ic), false) => {
                let lw = self.0.painter.measure_text_width(
                    lbl,
                    12.0,
                    500,
                    aurora_render::FontFamily::Ui,
                );
                let x0 = r.center_x() - (18.0 + lw) * 0.5;
                let ic_col = pick(focal, t.accent_primary.lerp(t.text_primary, 0.30), ink);
                self.0
                    .painter
                    .draw_icon(ic, x0 + 6.0, r.center_y(), 12.5, ic_col);
                self.lc(rf(x0 + 18.0, r.y, lw + 6.0, r.h), lbl, R::Control, ink);
            }
            (None, false) => self.cc(r.inset(6.0, 0.0), lbl, R::Control, ink),
            (None, true) => {}
        }
        let act = pick(cfg.1, HitAction::Toggle(id.0), HitAction::Invoke(id.0));
        self.0.frame.push_node(LayoutNode {
            id,
            bounds: crate::controls::accessible_hit_rect(r),
            clip: self.0.clip,
            z_index: self.0.z_index,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: act,
            a11y: A11yNode::new(A11yRole::Button, lbl, 0).with_state(aurora_render::A11yState {
                selected: cfg.1,
                focused: self.0.focus.focused() == Some(id),
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            }),
            tooltip: None,
        });
    }
    pub(crate) fn slider(&mut self, id: NodeId, lbl: &str, v: f32, dis: bool, sid: u64, r: RectF) {
        Slider {
            id,
            label: lbl,
            value_0_1: v,
            disabled: dis,
            focus_order: None,
            action: HitAction::Slider(sid),
        }
        .draw(self.0, r);
    }
    pub(crate) fn pearl_slider(
        &mut self,
        id: NodeId,
        lbl: &str,
        v: f32,
        dis: bool,
        sid: u64,
        r: RectF,
    ) {
        let st = self.0.state_for(id, false, dis, false);
        let pct = (v.clamp(0.0, 1.0) * 100.0).round() as u8;
        self.0
            .painter
            .draw_slider_toned(r, v, st, self.0.theme, false);
        self.0.frame.push_node(LayoutNode {
            id,
            bounds: crate::controls::accessible_hit_rect(r),
            clip: self.0.clip,
            z_index: self.0.z_index,
            interactive: !dis,
            focusable: !dis,
            focus_order: None,
            action: HitAction::Slider(sid),
            a11y: A11yNode::new(A11yRole::Slider, lbl, 0)
                .with_value(format!("{pct}%"))
                .with_state(aurora_render::A11yState {
                    disabled: dis,
                    focused: self.0.focus.focused() == Some(id),
                    pressed: st == InteractionState::Pressed,
                    ..Default::default()
                }),
            tooltip: None,
        });
    }
    pub(crate) fn row(
        &mut self,
        id: NodeId,
        bounds: RectF,
        lbl: &str,
        sel: bool,
    ) -> InteractionState {
        let st = self.0.state_for(id, sel, false, false);
        let rad = SurfaceRadii::for_flyout().control;
        let _ = self
            .0
            .painter
            .draw_interaction_frame(bounds, rad, st, false, self.0.theme);
        self.0.frame.push_node(LayoutNode {
            id,
            bounds,
            clip: self.0.clip,
            z_index: self.0.z_index,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Invoke(id.0),
            a11y: A11yNode::new(A11yRole::Button, lbl, 0),
            tooltip: Some(lbl.into()),
        });
        st
    }
}

pub(crate) fn ne<'a>(s: &'a str, fb: &'a str) -> &'a str {
    let t = s.trim();
    pick(t.is_empty(), fb, t)
}

pub(crate) fn spark_series(hist: &[f32], cur: f32, floor: f32) -> Vec<f32> {
    if hist.len() >= 4 {
        return hist.to_vec();
    }
    let c = cur.max(1.0);
    let b = (c * floor).max(1.0);
    [0.74, 0.86, 0.79, 0.93, 0.85, 0.96, 0.90, 1.0]
        .into_iter()
        .map(|k| b + (c - b) * k)
        .collect()
}

fn render_market_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let (t, mk) = (u.0.theme, &vm.market);
    let usd = pick(mk.usd_try > 1.0, mk.usd_try, vm.currency_rates.usd_try);
    let eur = pick(mk.eur_try > 1.0, mk.eur_try, vm.currency_rates.eur_try);
    let btc = pick(mk.btc_usd > 100.0, mk.btc_usd, vm.currency_rates.btc_usd);
    let ts = ne(&mk.updated_at_hhmm, "Canlı");
    u.header(r, "Piyasalar ve Döviz", ts, t.accent_primary);

    let btc_sub = format!("{:+.1}% (24s)", mk.btc_change_24h);
    let btc_col = pick(mk.btc_change_24h >= 0.0, t.state_success, t.state_danger);
    let cards = [
        (
            "USD / TRY",
            format!("₺{usd:.2}"),
            "Amerikan Doları",
            t.state_success,
        ),
        ("EUR / TRY", format!("₺{eur:.2}"), "Euro", t.accent_primary),
        ("BTC / USD", format!("${btc:.0}"), &btc_sub, btc_col),
        (
            "ALTIN / TRY",
            format!("₺{:.0}", usd * 87.4),
            "Gram Altın (est.)",
            t.state_warning,
        ),
    ];
    let (cw, ch) = ((r.w - 40.0) * 0.5, 78.0);
    for (i, (kicker, val, sub, col)) in cards.iter().enumerate() {
        let cr = rf(
            r.x + 16.0 + (i % 2) as f32 * (cw + 8.0),
            r.y + 52.0 + (i / 2) as f32 * (ch + 8.0),
            cw,
            ch,
        );
        u.card(cr, rad.control);
        u.lc(
            rf(cr.x + 12.0, cr.y + 8.0, cr.w - 24.0, 15.0),
            kicker,
            R::SectionKicker,
            *col,
        );
        u.lp(
            rf(cr.x + 12.0, cr.y + 26.0, cr.w - 24.0, 26.0),
            val,
            R::WidgetMetric,
        );
        u.ls(
            rf(cr.x + 12.0, cr.y + 54.0, cr.w - 24.0, 15.0),
            sub,
            R::ChipSecondary,
        );
    }
    draw_studio_footer(u, r, rad);
}

fn render_fallback_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    kind: &str,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    u.header(
        r,
        dock_widget_display_title(kind),
        "Canlı",
        t.accent_primary,
    );
    let readout = match kind {
        "scratchpad" | "notes" => {
            let s = vm.scratchpad_text.trim();
            if s.is_empty() {
                "Henüz hızlı not yok".into()
            } else {
                s.chars().take(48).collect()
            }
        }
        "todo" | "focus-rings" => {
            let done = vm.todos.iter().filter(|x| x.done).count();
            format!("{} görev · {} tamamlandı", vm.todos.len(), done)
        }
        _ => format!(
            "{} · CPU {:.0}% · RAM {:.0}%",
            vm.clock_hhmm, vm.metrics.cpu_percent, vm.metrics.ram_percent
        ),
    };
    let card = rf(r.x + 16.0, r.y + 56.0, r.w - 32.0, 86.0);
    u.card(card, rad.control);
    let r1 = rf(card.x + 14.0, card.y + 12.0, card.w - 28.0, 16.0);
    let r2 = rf(card.x + 14.0, card.y + 34.0, card.w - 28.0, 24.0);
    let r3 = rf(card.x + 14.0, card.y + 60.0, card.w - 28.0, 16.0);
    u.ls(r1, "Canlı Widget Özeti", R::SectionKicker);
    u.lp(r2, &readout, R::RowTitle);
    u.lc(r3, &format!("Tür: {kind}"), R::ChipSecondary, t.text_muted);
    draw_studio_footer(u, r, rad);
}

fn draw_studio_footer(u: &mut WdUi<'_, '_, '_>, r: RectF, rad: SurfaceRadii) {
    let br = rf(r.x + 16.0, r.bottom() - 46.0, r.w - 32.0, 32.0);
    let cfg = (true, false, rad.control);
    u.btn(
        NODE_WD_OPEN_STUDIO,
        "Widget Stüdyosunda Düzenle",
        Some(IconKind::Settings),
        cfg,
        br,
    );
}

pub(crate) fn draw_weather_art(c: &ControlCtx<'_, '_>, r: RectF, clear: bool, rain: bool) {
    let sun = Color::from_hex("#FBBF24");
    let (sx, sy) = (r.x + pick(clear, 34.0, 44.0), r.y + pick(clear, 32.0, 22.0));
    let sr = pick(clear, 17.0, 13.0);
    c.painter
        .fill_radial_glow(sx, sy, sr * 2.0, sr * 2.0, sun.with_alpha(0.40));
    c.painter.fill_circle(sx, sy, sr, sun);
    if !clear {
        let cl = Color::from_hex("#F1F5F9").with_alpha(0.94);
        c.painter
            .fill_rounded_rect(rf(r.x + 8.0, r.y + 34.0, 44.0, 16.0), 8.0, cl);
        c.painter.fill_circle(r.x + 22.0, r.y + 34.0, 11.5, cl);
        c.painter.fill_circle(r.x + 36.0, r.y + 32.0, 13.0, cl);
        if rain {
            let d = Color::from_hex("#38BDF8");
            for dx in [16.0_f32, 28.0, 40.0] {
                let (x0, y0) = (r.x + dx, r.y + 53.0);
                c.painter
                    .draw_line(x0, y0, x0 - 3.0, y0 + 9.0, d, 2.0, false);
            }
        }
    }
}

fn render_keyboard_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    _rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let code = vm
        .keyboard_layouts
        .iter()
        .find(|k| k.hkl_hex.eq_ignore_ascii_case(&vm.active_keyboard_hkl))
        .or_else(|| vm.keyboard_layouts.first())
        .map(|k| k.code.as_str())
        .unwrap_or("TRQ");
    u.header(r, "Klavye Düzenleri", code, t.accent_primary);
    if vm.keyboard_layouts.is_empty() {
        let er = rf(r.x + 16.0, r.y + 116.0, r.w - 32.0, 20.0);
        u.cp(er, "Türkçe Q (Varsayılan)", R::RowTitle);
        return;
    }
    for (i, kb) in vm.keyboard_layouts.iter().take(5).enumerate() {
        let row = rf(r.x + 14.0, r.y + 52.0 + i as f32 * 44.0, r.w - 28.0, 38.0);
        let active = kb.hkl_hex.eq_ignore_ascii_case(&vm.active_keyboard_hkl)
            || (vm.active_keyboard_hkl.is_empty() && i == 0);
        let _ = u.row(NodeId(NODE_WD_KB_BASE + i as u64), row, &kb.name, active);
        let cap = rf(row.x + 8.0, row.y + 7.0, 40.0, 24.0);
        let bg = pick(active, t.accent_primary, t.surface_recessed);
        u.0.painter.fill_rounded_rect(cap, 6.0, bg);
        let ink = pick(
            active,
            pick_readable_ink_color(t.accent_primary),
            t.text_primary,
        );
        u.cc(cap, &kb.code, R::ControlNumeric, ink);
        let r1 = rf(cap.right() + 10.0, row.y + 4.0, row.w - 118.0, 16.0);
        let r2 = rf(cap.right() + 10.0, row.y + 20.0, row.w - 118.0, 14.0);
        u.lp(r1, &kb.name, R::RowTitle);
        u.ls(
            r2,
            &format!("{} · {}", kb.lang_code, kb.variant),
            R::ChipSecondary,
        );
        if active {
            let (ix, iy) = (row.right() - 18.0, row.center_y());
            u.0.painter
                .draw_icon(IconKind::Check, ix, iy, 13.0, t.accent_primary);
        }
    }
}
