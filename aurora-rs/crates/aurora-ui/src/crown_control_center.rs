//! 4-Tab Expanded Dynamic Island Control Deck (`Canlı Sahne` · `Süper Raf` · `Araçlar` · `Telemetri`).

use aurora_core::Color;
use aurora_design::{
    IslandSilhouetteShape, IslandStyleSpec, MaterialKind, SurfaceRadii, ThemeSnapshot, TypeRole,
};
use aurora_render::{
    HitAction, IconKind, LayoutFrameBuilder, NodeId, Painter, RectF, TextAlign, TextLayoutCache,
};

use crate::controls::{Button, ControlCtx, Slider, ToggleSwitch};
use crate::crown::{CrownState, CrownTab};
use crate::crown_drop_paint::render_crown_drop_chooser;
use crate::crown_paint::draw_top_notch_crystal_surface;
use crate::crown_tabs::{render_crown_super_shelf_tab, render_crown_tools_tab};
use crate::crown_tabs_b::{render_crown_telemetry_tab, NODE_CROWN_TAB_BASE};
use crate::focus::FocusManager;
use crate::snapshot::ShellViewModel;
use crate::surface_material::resolve_surface_material;

#[inline]
pub(crate) fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF::new(x, y, w, h)
}

pub(crate) fn draw_txt(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    text: &str,
    role: TypeRole,
    col: Color,
    align: TextAlign,
    one: bool,
) {
    let (dpi, tc) = (ctx.dpi_scale, &mut *ctx.text_cache);
    ctx.painter
        .draw_text_role(text, r, role, col, align, one, false, dpi, tc);
}

#[inline]
pub(crate) fn txt_p(ctx: &mut ControlCtx<'_, '_>, r: RectF, text: &str, role: TypeRole) {
    let col = ctx.theme.text_primary;
    draw_txt(ctx, r, text, role, col, TextAlign::Left, true);
}

#[inline]
pub(crate) fn txt_s(ctx: &mut ControlCtx<'_, '_>, r: RectF, text: &str, role: TypeRole) {
    let col = ctx.theme.text_secondary;
    draw_txt(ctx, r, text, role, col, TextAlign::Left, true);
}

#[inline]
pub(crate) fn txt_r(
    ctx: &mut ControlCtx<'_, '_>,
    r: RectF,
    text: &str,
    role: TypeRole,
    col: Color,
) {
    draw_txt(ctx, r, text, role, col, TextAlign::Right, true);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_expanded_control_center(
    painter: &Painter<'_>,
    shell_r: RectF,
    target_r: RectF,
    spec: &IslandStyleSpec,
    dpi_scale: f32,
    vm: &ShellViewModel,
    state: &CrownState,
    theme: &ThemeSnapshot,
    focus: &FocusManager,
    text_cache: &mut TextLayoutCache,
    builder: &mut LayoutFrameBuilder,
) {
    let radii = spec.radii(true);
    let radius = radii
        .outer
        .min(shell_r.w * 0.5)
        .min(shell_r.h * 0.5)
        .max(0.0);
    let mat = resolve_surface_material(MaterialKind::FrostedMica, theme, &vm.preferences);
    builder.push_opaque_shell(shell_r);
    if spec.shape == IslandSilhouetteShape::TopNotch {
        draw_top_notch_crystal_surface(painter, shell_r, radius, theme, &mat);
    } else {
        painter.draw_crystal_surface(shell_r, radius, theme, &mat, true);
    }

    let clipped = painter.push_rounded_clip(shell_r, radius);
    let mut ctx = ControlCtx {
        painter,
        theme,
        dpi_scale,
        text_cache,
        frame: builder,
        focus,
        hovered: state.hovered_node,
        pressed: state.pressed_node,
        clip: Some(shell_r),
        z_index: 6,
    };

    if state.drop_chooser_open {
        render_crown_drop_chooser(&mut ctx, target_r, radii, state);
        if clipped {
            painter.pop_rounded_clip();
        }
        return;
    }

    let tab_bar = rf(target_r.x + 16.0, target_r.y + 8.0, target_r.w - 32.0, 26.0);
    draw_crown_tab_bar(&mut ctx, tab_bar, state.active_tab, radii);
    let top = target_r.y + 42.0;
    let div_y = top - 4.0;
    ctx.painter.draw_hairline_divider(
        target_r.x + 16.0,
        div_y,
        target_r.right() - 16.0,
        div_y,
        theme,
        dpi_scale,
    );

    let body = rf(
        target_r.x + 16.0,
        top,
        (target_r.w - 32.0).max(240.0),
        (target_r.bottom() - 10.0 - top).max(120.0),
    );
    match state.active_tab {
        CrownTab::LiveStage => render_live_stage_tab(&mut ctx, body, radii, vm),
        CrownTab::SuperShelf => render_crown_super_shelf_tab(&mut ctx, body, radii, vm),
        CrownTab::Tools => render_crown_tools_tab(&mut ctx, body, radii, vm),
        CrownTab::Telemetry => render_crown_telemetry_tab(&mut ctx, body, radii, vm, state),
    }
    if clipped {
        painter.pop_rounded_clip();
    }
}

fn draw_crown_tab_bar(
    ctx: &mut ControlCtx<'_, '_>,
    bar: RectF,
    active: CrownTab,
    radii: SurfaceRadii,
) {
    let tabs = [
        (CrownTab::LiveStage, IconKind::Headphones),
        (CrownTab::SuperShelf, IconKind::Clip),
        (CrownTab::Tools, IconKind::Bolt),
        (CrownTab::Telemetry, IconKind::Activity),
    ];
    let gap = 6.0;
    let tw = ((bar.w - gap * 3.0) / 4.0).max(60.0);
    for (idx, (tab, ico)) in tabs.iter().enumerate() {
        let tr = rf(bar.x + idx as f32 * (tw + gap), bar.y, tw, bar.h);
        let nid = NodeId(NODE_CROWN_TAB_BASE + idx as u64);
        let sel = *tab == active;
        let mut b = Button::new(nid, tab.label(), HitAction::Toggle(nid.0));
        b.icon = Some(*ico);
        b.selected = sel;
        b.is_primary = sel;
        b.radius = (radii.control - 1.0).max(6.0);
        b.focus_order = Some(2 + idx as u32);
        b.draw(ctx, tr);
    }
}

fn render_live_stage_tab(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let mid = body.center_x();
    ctx.painter.draw_hairline_divider(
        mid,
        body.y + 4.0,
        mid,
        body.bottom() - 4.0,
        ctx.theme,
        ctx.dpi_scale,
    );
    draw_live_left(ctx, body, mid, radii, vm);
    draw_live_right(ctx, body, mid, vm);
}

fn draw_live_left(
    ctx: &mut ControlCtx<'_, '_>,
    body: RectF,
    mid: f32,
    radii: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let (t, dpi) = (ctx.theme, ctx.dpi_scale);
    let lx = body.x + 2.0;
    let lw = (mid - lx - 14.0).max(160.0);
    txt_s(
        ctx,
        rf(lx, body.y + 2.0, lw, 15.0),
        "Medya ve Hızlı Kontroller",
        TypeRole::SectionKicker,
    );

    let art = rf(lx, body.y + 21.0, 50.0, 50.0);
    ctx.painter
        .fill_rounded_rect(art, radii.control, t.surface_elevated);
    ctx.painter
        .stroke_rounded_rect(art, radii.control, t.border_subtle, 1.0, false);
    ctx.painter.draw_icon(
        IconKind::Headphones,
        art.center_x(),
        art.center_y(),
        20.0,
        t.accent_primary,
    );

    let title = if vm.media.title.is_empty() {
        "Aktif Medya Yok"
    } else {
        vm.media.title.as_str()
    };
    let artist = if vm.media.artist.is_empty() {
        "Çalma başlatıldığında görünür"
    } else {
        vm.media.artist.as_str()
    };
    let (mx, mw) = (art.right() + 10.0, (lw - 60.0).max(60.0));
    txt_p(ctx, rf(mx, art.y, mw, 18.0), title, TypeRole::RowTitle);
    txt_s(
        ctx,
        rf(mx, art.y + 18.0, mw, 14.0),
        artist,
        TypeRole::Caption,
    );

    let play_ico = if vm.media.is_playing {
        IconKind::Pause
    } else {
        IconKind::Play
    };
    for (id, ico, dx, w, pri, ord) in [
        (5_101u64, IconKind::Prev, 0.0, 26.0, false, 10u32),
        (5_102, play_ico, 31.0, 28.0, true, 11),
        (5_103, IconKind::Next, 64.0, 26.0, false, 12),
    ] {
        let mut b = Button::new(NodeId(id), "", HitAction::Invoke(id));
        b.icon = Some(ico);
        b.is_primary = pri;
        b.radius = 7.0;
        b.focus_order = Some(ord);
        b.draw(ctx, rf(mx + dx, art.y + 34.0, w, 22.0));
    }

    let ratio = if vm.media.duration_secs > 0 {
        (vm.media.position_secs as f32 / vm.media.duration_secs as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Slider {
        id: NodeId(5_104),
        label: "Medya Zaman Çizelgesi",
        value_0_1: ratio,
        disabled: !vm.media.can_seek,
        focus_order: Some(13),
        action: HitAction::Slider(5_104),
    }
    .draw(ctx, rf(lx, body.y + 82.0, lw, 16.0));
    let (ps, ds) = (
        format_mmss(vm.media.position_secs),
        format_mmss(vm.media.duration_secs),
    );
    txt_s(
        ctx,
        rf(lx, body.y + 98.0, 56.0, 14.0),
        &ps,
        TypeRole::ControlNumeric,
    );
    txt_r(
        ctx,
        rf(lx + lw - 56.0, body.y + 98.0, 56.0, 14.0),
        &ds,
        TypeRole::ControlNumeric,
        t.text_secondary,
    );
    ctx.painter
        .draw_hairline_divider(lx, body.y + 117.0, lx + lw, body.y + 117.0, t, dpi);

    let qc = &vm.quick_controls;
    let toggles = [
        (NodeId(5_110), IconKind::Wifi, "Wi-Fi", qc.wifi_enabled),
        (
            NodeId(5_111),
            IconKind::Bluetooth,
            "Bluetooth",
            qc.bluetooth_enabled,
        ),
        (NodeId(5_112), IconKind::Moon, "Odak", qc.focus_mode_enabled),
        (
            NodeId(5_113),
            IconKind::Coffee,
            "Uyanık",
            qc.keep_awake_enabled,
        ),
    ];
    let tile_w = (lw - 18.0) / 4.0;
    for (i, (nid, ico, lbl, on)) in toggles.iter().enumerate() {
        let tr = rf(lx + i as f32 * (tile_w + 6.0), body.y + 124.0, tile_w, 48.0);
        let mut btn = Button::new(*nid, "", HitAction::Toggle(nid.0));
        btn.selected = *on;
        btn.radius = radii.control;
        btn.focus_order = Some(20 + i as u32);
        let st = btn.draw(ctx, tr);
        let ink = aurora_design::InteractionStyle::resolve(st, false, t).ink;
        ctx.painter
            .draw_icon(*ico, tr.center_x(), tr.y + 17.0, 14.0, ink);
        draw_txt(
            ctx,
            rf(tr.x + 2.0, tr.y + 30.0, tr.w - 4.0, 14.0),
            lbl,
            TypeRole::ChipSecondary,
            ink,
            TextAlign::Center,
            true,
        );
    }

    ctx.painter
        .draw_hairline_divider(lx, body.y + 180.0, lx + lw, body.y + 180.0, t, dpi);
    let priv_col = if vm.privacy.camera_active || vm.privacy.mic_active {
        t.state_danger
    } else {
        t.state_success
    };
    let priv_lbl = if vm.privacy.camera_active {
        "Kamera Kullanımda"
    } else if vm.privacy.mic_active {
        "Mikrofon Kullanımda"
    } else {
        "Kamera ve Mikrofon Kapalı"
    };
    ctx.painter
        .fill_circle(lx + 5.0, body.y + 198.0, 3.8, priv_col);
    txt_p(
        ctx,
        rf(lx + 15.0, body.y + 190.0, lw - 15.0, 16.0),
        priv_lbl,
        TypeRole::Caption,
    );
    let bt_line = vm
        .bluetooth_devices
        .first()
        .map(|d| format!("{} · {}%", d.name, d.battery_percent))
        .unwrap_or_else(|| "Bağlı Bluetooth aksesuarı yok".into());
    txt_s(
        ctx,
        rf(lx, body.y + 210.0, lw, 16.0),
        &bt_line,
        TypeRole::Caption,
    );
}

fn draw_live_right(ctx: &mut ControlCtx<'_, '_>, body: RectF, mid: f32, vm: &ShellViewModel) {
    let (t, dpi) = (ctx.theme, ctx.dpi_scale);
    let rx = mid + 14.0;
    let rw = (body.right() - 2.0 - rx).max(160.0);
    txt_s(
        ctx,
        rf(rx, body.y + 2.0, rw, 15.0),
        "Ses, DDC/CI Parlaklık ve Mikser",
        TypeRole::SectionKicker,
    );

    let mon_name = vm
        .monitors_brightness
        .first()
        .map(|m| m.name.as_str())
        .unwrap_or("Ekran Parlaklığı");
    let mon_pct = vm
        .monitors_brightness
        .first()
        .map(|m| m.brightness_percent)
        .unwrap_or(80);
    let m_ico = if vm.audio.is_master_muted {
        IconKind::Mute
    } else {
        IconKind::Volume
    };
    let mic_ico = if vm.audio.is_mic_muted {
        IconKind::MicOff
    } else {
        IconKind::Mic
    };
    let sliders = [
        (
            NodeId(5_201),
            m_ico,
            "Ana Ses",
            vm.audio.master_volume_percent,
            false,
        ),
        (
            NodeId(5_202),
            mic_ico,
            "Mikrofon",
            vm.audio.mic_volume_percent,
            !vm.audio.mic_supported,
        ),
        (NodeId(5_203), IconKind::Sun, mon_name, mon_pct, false),
    ];
    for (i, (nid, ico, label, pct, disabled)) in sliders.iter().enumerate() {
        let y = body.y + 22.0 + i as f32 * 38.0;
        ctx.painter
            .draw_icon(*ico, rx + 7.0, y + 8.0, 13.0, t.text_primary);
        txt_p(
            ctx,
            rf(rx + 22.0, y, rw - 68.0, 16.0),
            label,
            TypeRole::RowTitle,
        );
        txt_r(
            ctx,
            rf(rx + rw - 44.0, y, 44.0, 16.0),
            &format!("{pct}%"),
            TypeRole::ControlNumeric,
            t.text_secondary,
        );
        Slider {
            id: *nid,
            label,
            value_0_1: f32::from(*pct) / 100.0,
            disabled: *disabled,
            focus_order: Some(30 + i as u32),
            action: HitAction::Slider(nid.0),
        }
        .draw(ctx, rf(rx, y + 17.0, rw, 15.0));
    }

    ctx.painter
        .draw_hairline_divider(rx, body.y + 139.0, rx + rw, body.y + 139.0, t, dpi);
    for (i, sess) in vm.audio.app_sessions.iter().take(3).enumerate() {
        let y = body.y + 146.0 + i as f32 * 37.0;
        let name = if sess.display_name.is_empty() {
            sess.process_name.as_str()
        } else {
            sess.display_name.as_str()
        };
        txt_p(ctx, rf(rx, y, rw - 94.0, 15.0), name, TypeRole::Control);
        txt_r(
            ctx,
            rf(rx + rw - 90.0, y, 42.0, 15.0),
            &format!("{}%", sess.volume_percent),
            TypeRole::ControlNumeric,
            t.text_secondary,
        );
        ToggleSwitch {
            id: NodeId(5_300 + i as u64 * 2),
            label: name,
            checked: !sess.is_muted,
            disabled: false,
            focus_order: Some(40 + i as u32 * 2),
            action: HitAction::Toggle(u64::from(sess.process_id)),
        }
        .draw(ctx, rf(rx + rw - 40.0, y - 1.0, 38.0, 17.0));
        Slider {
            id: NodeId(5_301 + i as u64 * 2),
            label: name,
            value_0_1: f32::from(sess.volume_percent) / 100.0,
            disabled: sess.is_muted,
            focus_order: Some(41 + i as u32 * 2),
            action: HitAction::Slider(u64::from(sess.process_id)),
        }
        .draw(ctx, rf(rx, y + 17.0, rw - 46.0, 14.0));
    }
}

fn format_mmss(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}
