//! Dedicated Pure Native `FlyoutKind::WidgetDetail` panels — Part B (Item #3):
//! Weather (Atmospheric + smooth 4h curve), Battery/BT/Power (3-way pill segmented control),
//! System Cockpit, and sculptural grooved Vinyl Media Studio.

use aurora_core::{Color, ColorMode};
use aurora_design::{InteractionState, SurfaceRadii, TypeRole as R};
use aurora_render::{
    A11yNode, A11yRole, A11yState, HitAction, IconAtlas, IconKind, LayoutNode, NodeId, RectF,
};

use crate::controls::accessible_hit_rect;
use crate::snapshot::ShellViewModel;
use crate::tray_popover::{pick, rf};
use crate::widget_detail_panel::{
    draw_weather_art, ne, spark_series, WdUi, NODE_WD_MEDIA_NEXT, NODE_WD_MEDIA_PLAY,
    NODE_WD_MEDIA_PREV, NODE_WD_POWER_BAL, NODE_WD_POWER_EFF, NODE_WD_POWER_PERF,
    NODE_WD_SLIDER_MEDIA, NODE_WD_SLIDER_VOL, NODE_WD_VOL_MUTE,
};

fn smooth_curve_samples(samples: &[f32], steps_per_seg: usize) -> Vec<f32> {
    if samples.len() < 2 || steps_per_seg == 0 {
        return samples.to_vec();
    }
    let mut out = Vec::with_capacity((samples.len() - 1) * steps_per_seg + 1);
    for i in 0..(samples.len() - 1) {
        let (a, b) = (samples[i], samples[i + 1]);
        for s in 0..steps_per_seg {
            let t = s as f32 / steps_per_seg as f32;
            let eased = 0.5 - 0.5 * (t * std::f32::consts::PI).cos();
            out.push(a + (b - a) * eased);
        }
    }
    if let Some(&last) = samples.last() {
        out.push(last);
    }
    out
}

pub(crate) fn render_weather_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let (t, w) = (u.0.theme, &vm.weather);
    let (city, cond) = (
        ne(&w.city, "İstanbul"),
        ne(&w.condition_tr, "Parçalı Bulutlu"),
    );
    let cl = aurora_core::normalize_tr(cond);
    let rain = cl.contains("yagmur") || cl.contains("saganak") || cl.contains("firtina");
    let clear = cl.contains("acik") || cl.contains("gunes");
    let sky = if rain {
        Color::from_hex("#38BDF8")
    } else if clear {
        Color::from_hex("#F59E0B")
    } else {
        Color::from_hex("#60A5FA")
    };
    // Subtle warm amber sunlit atmospheric corner wash on clear / partly cloudy weather.
    if !rain {
        u.0.painter.fill_radial_glow(
            r.x + 56.0,
            r.y + 72.0,
            156.0,
            116.0,
            Color::from_hex("#F59E0B").with_alpha(pick(clear, 0.28, 0.20)),
        );
    }
    u.0.painter.fill_radial_glow(
        r.right() - 48.0,
        r.y + 62.0,
        124.0,
        88.0,
        sky.with_alpha(0.18),
    );
    u.header(r, city, cond, sky);

    let art = rf(r.x + 18.0, r.y + 52.0, 68.0, 66.0);
    draw_weather_art(u.0, art, clear, rain);
    let temp = pick(w.valid, w.temp_c, 19.0);
    let feels = w.feels_like_c.unwrap_or(temp.round() as i32 - 1);
    let (hum, wind) = (w.humidity_pct.unwrap_or(62), w.wind_kmh.unwrap_or(14));
    let hr = rf(art.right() + 14.0, r.y + 52.0, 118.0, 42.0);
    let sr = rf(art.right() + 14.0, r.y + 96.0, r.w - art.w - 46.0, 18.0);
    u.lp(hr, &format!("{temp:.0}°"), R::WidgetHero);
    u.ls(sr, &format!("Hissedilen {feels}°C · {cond}"), R::Caption);

    let pw = (r.w - 48.0) / 3.0;
    let pills = [
        (IconKind::Cloud, "Nem", format!("%{hum}"), sky),
        (
            IconKind::Activity,
            "Rüzgar",
            format!("{wind} km/s"),
            t.accent_primary,
        ),
        (
            IconKind::Sun,
            "Hissedilen",
            format!("{feels}°C"),
            Color::from_hex("#F59E0B"),
        ),
    ];
    for (i, (ico, lbl, val, col)) in pills.iter().enumerate() {
        let pr = rf(r.x + 16.0 + i as f32 * (pw + 8.0), r.y + 128.0, pw, 44.0);
        u.card(pr, rad.control);
        u.0.painter
            .fill_radial_glow(pr.x + 15.0, pr.center_y(), 12.0, 12.0, col.with_alpha(0.18));
        u.0.painter
            .draw_icon(*ico, pr.x + 15.0, pr.center_y(), 13.0, *col);
        u.ls(
            rf(pr.x + 27.0, pr.y + 5.0, pr.w - 31.0, 14.0),
            lbl,
            R::ChipSecondary,
        );
        u.lp(
            rf(pr.x + 27.0, pr.y + 20.0, pr.w - 31.0, 18.0),
            val,
            R::ControlNumeric,
        );
    }

    let chart = rf(r.x + 16.0, r.y + 202.0, r.w - 32.0, 78.0);
    u.card(chart, rad.card);
    u.ls(
        rf(r.x + 16.0, r.y + 182.0, 160.0, 16.0),
        "4 Saatlik Tahmin",
        R::SectionKicker,
    );
    u.rc(
        rf(r.right() - 76.0, r.y + 182.0, 60.0, 16.0),
        "°C Trend",
        R::ChipSecondary,
        sky,
    );

    let t0 = temp.round() as i32;
    let hrs: Vec<(String, i32)> = if w.hourly_forecast.len() >= 4 {
        w.hourly_forecast
            .iter()
            .take(4)
            .map(|h| (h.hour.clone(), h.temp_c))
            .collect()
    } else {
        [
            ("15:00", t0 + 1),
            ("16:00", t0),
            ("17:00", t0 - 2),
            ("18:00", t0 - 3),
        ]
        .into_iter()
        .map(|(h, v)| (h.into(), v))
        .collect()
    };
    let min_t = hrs.iter().map(|e| e.1).min().unwrap_or(10) as f32;
    let sam: Vec<f32> = hrs
        .iter()
        .map(|e| (e.1 as f32 - min_t + 3.0).max(1.0))
        .collect();
    let smooth = smooth_curve_samples(&sam, 9);
    let cw = chart.w / 4.0;
    let sp = rf(chart.x + cw * 0.5, chart.y + 9.0, chart.w - cw, 33.0);
    let clipped = u.0.painter.push_rounded_clip(chart, rad.card);
    u.0.painter.draw_sparkline(&smooth, sp, sky, 0.36);
    u.0.painter.draw_line(
        chart.x + 12.0,
        sp.bottom(),
        chart.right() - 12.0,
        sp.bottom(),
        t.border_subtle.with_alpha(0.28),
        0.75,
        false,
    );
    if clipped {
        u.0.painter.pop_rounded_clip();
    }
    let max_v = smooth.iter().copied().fold(10.0_f32, f32::max).max(1.0);
    for (i, (hr, deg)) in hrs.iter().enumerate() {
        let px = sp.x + i as f32 * (sp.w / 3.0);
        let py = sp.bottom() - (sam[i] / max_v).clamp(0.0, 1.0) * (sp.h - 4.0) - 2.0;
        u.0.painter
            .fill_radial_glow(px, py, 7.5, 7.5, sky.with_alpha(0.45));
        u.0.painter.fill_circle(px, py, 3.0, sky);
        u.0.painter.fill_circle(px, py, 1.4, Color::WHITE);
        let cx = chart.x + i as f32 * cw;
        u.cp(
            rf(cx, chart.y + 45.0, cw, 15.0),
            &format!("{deg}°"),
            R::ChipNumeric,
        );
        u.cs(rf(cx, chart.y + 60.0, cw, 14.0), hr, R::ChipSecondary);
    }
}

pub(crate) fn render_battery_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let (t, m) = (u.0.theme, &vm.metrics);
    let pct = pick(m.battery_present, m.battery_percent, 84);
    let col = if pct <= 18 {
        t.state_danger
    } else if pct <= 35 {
        t.state_warning
    } else {
        t.state_success
    };
    u.0.painter
        .fill_radial_glow(r.x + 58.0, r.y + 88.0, 118.0, 88.0, col.with_alpha(0.14));
    u.header(
        r,
        "Güç ve Pil Merkezi",
        pick(m.is_charging, "Şarj Oluyor", "Pilde"),
        col,
    );

    let (cx, cy) = (r.x + 54.0, r.y + 88.0);
    // Layered subtle emerald radial glow behind the battery ring.
    u.0.painter
        .fill_radial_glow(cx, cy, 52.0, 52.0, col.with_alpha(0.16));
    u.0.painter
        .fill_radial_glow(cx, cy, 35.0, 35.0, col.with_alpha(0.24));
    u.0.painter.draw_progress_ring(
        cx,
        cy,
        29.0,
        5.8,
        f32::from(pct) / 100.0,
        t.surface3.with_alpha(0.55),
        col,
    );
    u.cp(
        rf(cx - 28.0, cy - 13.0, 56.0, 26.0),
        &format!("{pct}%"),
        R::WidgetMetric,
    );
    let (lx, lw) = (r.x + 98.0, r.w - 114.0);
    u.lp(rf(lx, r.y + 58.0, lw, 18.0), "Dizüstü Pil", R::RowTitle);
    let sub = if m.is_charging {
        "AC adaptöre bağlı · Hızlı şarj aktif"
    } else if vm.quick_controls.eco_mode_active {
        "Eco güç koruyucu otomatik devrede"
    } else {
        "Dengeli güç profili · Pil sağlıklı"
    };
    u.ls(rf(lx, r.y + 78.0, lw, 16.0), sub, R::Caption);
    if m.is_charging {
        u.0.painter
            .draw_icon(IconKind::Bolt, lx + 7.0, r.y + 106.0, 12.0, col);
        let gr = rf(lx + 18.0, r.y + 98.0, lw - 18.0, 16.0);
        u.lc(gr, "Güç kaynağı algılandı", R::ChipSecondary, col);
    }

    u.div(r, r.y + 132.0);
    u.ls(
        rf(r.x + 16.0, r.y + 140.0, 180.0, 16.0),
        "Bluetooth Aksesuarları",
        R::SectionKicker,
    );
    let bt_c = format!("{} cihaz", vm.bluetooth_devices.len());
    u.rs(
        rf(r.right() - 88.0, r.y + 140.0, 72.0, 16.0),
        &bt_c,
        R::ControlNumeric,
    );

    if vm.bluetooth_devices.is_empty() {
        let er = rf(r.x + 16.0, r.y + 184.0, r.w - 32.0, 20.0);
        u.cs(er, "Bağlı Bluetooth pil cihazı yok", R::Caption);
    } else {
        let n = vm.bluetooth_devices.len().min(4);
        let cw = (r.w - 32.0 - 8.0 * (n.saturating_sub(1) as f32)) / n as f32;
        for (i, d) in vm.bluetooth_devices.iter().take(4).enumerate() {
            let cr = rf(r.x + 16.0 + i as f32 * (cw + 8.0), r.y + 160.0, cw, 78.0);
            u.card(cr, rad.control);
            let low = d.is_low || d.battery_percent <= 20;
            let dcol = pick(low, t.state_danger, t.accent_primary);
            let ico = match d.category.as_str() {
                "headset" => IconKind::Headphones,
                "mouse" => IconKind::Mouse,
                "keyboard" => IconKind::Keyboard,
                _ => IconKind::Bluetooth,
            };
            let frac = f32::from(d.battery_percent) / 100.0;
            let (bx, by) = (cr.center_x(), cr.y + 25.0);
            u.0.painter.draw_progress_ring(
                bx,
                by,
                16.0,
                3.4,
                frac,
                t.surface3.with_alpha(0.55),
                dcol,
            );
            u.0.painter.draw_icon(ico, bx, by, 12.0, t.text_primary);
            let pl = format!("{}%", d.battery_percent);
            u.cp(
                rf(cr.x + 2.0, cr.y + 45.0, cr.w - 4.0, 15.0),
                &pl,
                R::ControlNumeric,
            );
            u.cs(
                rf(cr.x + 4.0, cr.y + 60.0, cr.w - 8.0, 14.0),
                &d.name,
                R::ChipSecondary,
            );
        }
    }

    let fb = pick(vm.quick_controls.eco_mode_active, "efficiency", "balanced");
    let plan = ne(&vm.power_mode, fb);
    u.div(r, r.y + 248.0);
    u.ls(
        rf(r.x + 16.0, r.y + 256.0, 140.0, 16.0),
        "Güç Planı",
        R::SectionKicker,
    );

    // Sleek recessed 3-way pill segmented control with calm frosted active capsule.
    let trough = rf(r.x + 16.0, r.y + 276.0, r.w - 32.0, 34.0);
    let is_light = t.color_mode == ColorMode::Light;
    let trough_bg = pick(
        is_light,
        Color::BLACK.with_alpha(0.05),
        Color::BLACK.with_alpha(0.24),
    );
    u.0.painter.fill_rounded_rect(trough, 17.0, trough_bg);
    u.0.painter
        .stroke_rounded_rect(trough, 17.0, t.border_subtle.with_alpha(0.32), 0.85, false);

    let inner = trough.inset(3.0, 3.0);
    let pw = inner.w / 3.0;
    let plans = [
        (NODE_WD_POWER_EFF, "efficiency", "Güç Tasarrufu"),
        (NODE_WD_POWER_BAL, "balanced", "Dengeli"),
        (NODE_WD_POWER_PERF, "performance", "Yüksek Perf."),
    ];
    for (i, (nid, key, lbl)) in plans.iter().enumerate() {
        let seg = rf(inner.x + i as f32 * pw, inner.y, pw, inner.h);
        let sel = plan.eq_ignore_ascii_case(key);
        let st = u.0.state_for(*nid, sel, false, false);
        let rad_s = inner.h * 0.5;
        if sel {
            let cap_fill = if t.is_high_contrast {
                t.accent_primary
            } else if is_light {
                Color::WHITE.with_alpha(0.90)
            } else {
                t.accent_primary.with_alpha(0.18)
            };
            u.0.painter.fill_rounded_rect(seg, rad_s, cap_fill);
            if !t.is_high_contrast {
                u.0.painter.fill_rect(
                    rf(seg.x + 10.0, seg.y + 0.6, seg.w - 20.0, 0.8),
                    Color::WHITE.with_alpha(pick(is_light, 0.50, 0.13)),
                );
                u.0.painter.stroke_rounded_rect(
                    seg,
                    rad_s,
                    t.accent_primary.with_alpha(0.38),
                    0.9,
                    false,
                );
            }
        } else if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            u.0.painter.fill_rounded_rect(seg, rad_s, t.control_hover);
        }
        if st.shows_focus_ring() {
            u.0.painter.draw_focus_ring(seg, rad_s, t);
        }
        let ink = if sel {
            pick(t.is_high_contrast, t.accent_ink, t.text_primary)
        } else if matches!(st, InteractionState::Hover | InteractionState::Pressed) {
            t.text_primary
        } else {
            t.text_secondary
        };
        u.cc(seg.inset(3.0, 0.0), lbl, R::ChipSecondary, ink);
        u.0.frame.push_node(LayoutNode {
            id: *nid,
            bounds: accessible_hit_rect(seg),
            clip: u.0.clip,
            z_index: u.0.z_index,
            interactive: true,
            focusable: true,
            focus_order: None,
            action: HitAction::Invoke(nid.0),
            a11y: A11yNode::new(A11yRole::TabItem, *lbl, 0).with_state(A11yState {
                selected: sel,
                focused: u.0.focus.focused() == Some(*nid),
                pressed: st == InteractionState::Pressed,
                ..Default::default()
            }),
            tooltip: None,
        });
    }
}

pub(crate) fn render_system_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let (t, m) = (u.0.theme, &vm.metrics);
    let est = (m.cpu_percent * 0.62).clamp(4.0, 100.0);
    let gpu = pick(vm.gpu_percent > 0.1, vm.gpu_percent, est);
    let up = fmt_uptime(vm.uptime_secs);
    let badge = vm
        .gpu_temp_c
        .map(|v| format!("↑ {up} · {v}°C"))
        .unwrap_or_else(|| format!("↑ {up}"));
    u.header(r, "Sistem Kokpiti", &badge, t.accent_primary);

    let g_sub = vm
        .gpu_temp_c
        .map(|v| format!("{v}°C"))
        .unwrap_or_else(|| "Grafik".into());
    let r_sub = format!("{:.1} GB", m.ram_used_gb);
    let gw = (r.w - 48.0) / 3.0;
    let items = [
        ("CPU", m.cpu_percent, "İşlemci", t.accent_primary),
        ("RAM", m.ram_percent, r_sub.as_str(), t.state_success),
        ("GPU", gpu, g_sub.as_str(), t.state_warning),
    ];
    for (i, (lbl, pct, sub, col)) in items.iter().enumerate() {
        let cr = rf(r.x + 16.0 + i as f32 * (gw + 8.0), r.y + 50.0, gw, 86.0);
        u.card(cr, rad.control);
        let (gx, gy) = (cr.center_x(), cr.y + 34.0);
        let f = (*pct / 100.0).clamp(0.0, 1.0);
        u.0.painter
            .draw_progress_ring(gx, gy, 22.0, 4.6, f, t.surface3.with_alpha(0.55), *col);
        u.cp(
            rf(gx - 22.0, gy - 8.0, 44.0, 16.0),
            &format!("{pct:.0}%"),
            R::ChipNumeric,
        );
        let sl = format!("{lbl} · {sub}");
        u.cs(
            rf(cr.x + 4.0, cr.y + 62.0, cr.w - 8.0, 18.0),
            &sl,
            R::ChipSecondary,
        );
    }

    let sp = rf(r.x + 16.0, r.y + 144.0, r.w - 32.0, 56.0);
    u.card(sp, rad.control);
    let rs = spark_series(&vm.ram_history, m.ram_percent, 0.88);
    let cs = spark_series(&vm.cpu_history, m.cpu_percent, 0.72);
    u.0.painter
        .draw_sparkline(&rs, sp.inset(8.0, 8.0), t.state_success, 0.16);
    u.0.painter
        .draw_sparkline(&cs, sp.inset(8.0, 8.0), t.accent_primary, 0.28);

    u.ls(
        rf(r.x + 16.0, r.y + 208.0, 200.0, 15.0),
        "En Çok Bellek Kullananlar",
        R::SectionKicker,
    );
    let max_mb = m
        .top_processes
        .iter()
        .map(|p| p.memory_mb)
        .max()
        .unwrap_or(512)
        .max(1) as f32;
    for (i, pr) in m.top_processes.iter().take(5).enumerate() {
        let y = r.y + 226.0 + i as f32 * 18.0;
        let br = rf(r.x + 168.0, y + 6.0, r.w - 252.0, 5.0);
        u.bar(br, pr.memory_mb as f32 / max_mb, t.accent_primary);
        u.lp(rf(r.x + 16.0, y, 148.0, 16.0), &pr.name, R::Caption);
        let mb = format!("{} MB", pr.memory_mb);
        u.rs(rf(r.right() - 78.0, y, 62.0, 16.0), &mb, R::ControlNumeric);
    }

    let dy = r.bottom() - 36.0;
    u.div(r, dy - 4.0);
    let drives: Vec<String> = if vm.storage_drives.is_empty() {
        vec!["C:\\ Hazır".into()]
    } else {
        vm.storage_drives
            .iter()
            .take(2)
            .map(|d| format!("{} {}% ({:.0}G boş)", d.drive, d.used_percent, d.free_gb))
            .collect()
    };
    u.ls(
        rf(r.x + 16.0, dy + 4.0, r.w - 32.0, 18.0),
        &drives.join("  ·  "),
        R::ControlNumeric,
    );
}

fn draw_media_circle_btn(
    u: &mut WdUi<'_, '_, '_>,
    id: NodeId,
    cx: f32,
    cy: f32,
    diam: f32,
    ico: IconKind,
    focal: bool,
) {
    let t = u.0.theme;
    let is_light = t.color_mode == ColorMode::Light;
    let br = rf(cx - diam * 0.5, cy - diam * 0.5, diam, diam);
    let st = u.0.state_for(id, false, false, false);
    let hot = matches!(st, InteractionState::Hover | InteractionState::Pressed);
    let rad = diam * 0.5;
    if focal {
        // Sculptural circular focal Play/Pause button (pearl/luminous calm craft).
        let bg = if t.is_high_contrast {
            t.accent_primary
        } else if is_light {
            t.text_primary.with_alpha(pick(hot, 0.88, 0.96))
        } else {
            Color::WHITE.with_alpha(pick(
                st == InteractionState::Pressed,
                0.78,
                pick(hot, 0.96, 0.90),
            ))
        };
        if !t.is_high_contrast {
            u.0.painter.fill_radial_glow(
                cx,
                cy + 1.5,
                rad + 6.0,
                rad + 6.0,
                Color::BLACK.with_alpha(0.28),
            );
            u.0.painter.fill_radial_glow(
                cx,
                cy,
                rad + 8.0,
                rad + 8.0,
                t.accent_primary.with_alpha(0.16),
            );
        }
        u.0.painter.fill_circle(cx, cy, rad, bg);
        let ink = if is_light {
            Color::WHITE
        } else {
            Color::from_hex("#0F172A")
        };
        u.0.painter.draw_icon(ico, cx, cy, 14.0, ink);
    } else {
        if hot {
            let hf = pick(
                st == InteractionState::Pressed,
                t.control_pressed,
                t.control_hover,
            );
            u.0.painter.fill_circle(cx, cy, rad, hf);
        }
        let ink = pick(hot, t.text_primary, t.text_secondary);
        u.0.painter.draw_icon(ico, cx, cy, 13.5, ink);
    }
    if st.shows_focus_ring() {
        u.0.painter.draw_focus_ring(br, rad, t);
    }
    u.0.frame.push_node(LayoutNode {
        id,
        bounds: accessible_hit_rect(br),
        clip: u.0.clip,
        z_index: u.0.z_index,
        interactive: true,
        focusable: true,
        focus_order: None,
        action: HitAction::Invoke(id.0),
        a11y: A11yNode::new(A11yRole::Button, "Medya", 0),
        tooltip: None,
    });
}

pub(crate) fn render_media_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    _rad: SurfaceRadii,
    vm: &ShellViewModel,
    _atlas: &mut IconAtlas,
    _dev_gen: u64,
) {
    let t = u.0.theme;
    // Soft violet/accent studio glow behind the grooved Vinyl Now Playing stage.
    u.0.painter.fill_radial_glow(
        r.x + 76.0,
        r.y + 92.0,
        136.0,
        96.0,
        Color::from_hex("#8B5CF6").with_alpha(0.20),
    );
    u.0.painter.fill_radial_glow(
        r.right() - 62.0,
        r.y + 84.0,
        118.0,
        82.0,
        t.accent_primary.with_alpha(0.12),
    );
    u.header(
        r,
        "Medya Stüdyosu",
        ne(&vm.media.app_name, "Medya"),
        Color::from_hex("#A78BFA"),
    );

    // Sculptural grooved Vinyl Now Playing stage with stationary specular reflections.
    let stage = rf(r.x + 12.0, r.y + 49.0, 134.0, 86.0);
    let phase = if vm.media.is_playing {
        (vm.media.position_secs as f32 * 0.45).sin() * 0.8 + 0.9
    } else {
        0.0
    };
    u.0.painter.draw_vinyl_media_stage(
        stage,
        None,
        Color::from_hex("#8B5CF6"),
        t.accent_primary,
        t,
        0,
        phase,
    );

    let tx = stage.right() + 10.0;
    let tw = (r.right() - 16.0 - tx).max(110.0);
    let tt = ne(&vm.media.title, "Aktif Medya Yok");
    let ar = ne(&vm.media.artist, "Müzik başlatıldığında görünür");
    u.lp(rf(tx, stage.y + 1.0, tw, 22.0), tt, R::SectionTitle);
    u.ls(rf(tx, stage.y + 24.0, tw, 16.0), ar, R::Caption);

    let play_ico = pick(vm.media.is_playing, IconKind::Pause, IconKind::Play);
    let ctrl_cy = stage.y + 66.0;
    draw_media_circle_btn(
        u,
        NODE_WD_MEDIA_PREV,
        tx + 15.0,
        ctrl_cy,
        28.0,
        IconKind::Prev,
        false,
    );
    draw_media_circle_btn(
        u,
        NODE_WD_MEDIA_PLAY,
        tx + 55.0,
        ctrl_cy,
        36.0,
        play_ico,
        true,
    );
    draw_media_circle_btn(
        u,
        NODE_WD_MEDIA_NEXT,
        tx + 95.0,
        ctrl_cy,
        28.0,
        IconKind::Next,
        false,
    );

    if vm.media.is_playing {
        for (i, bh) in [6.0_f32, 13.0, 9.0, 16.0, 7.0].iter().enumerate() {
            let br = rf(
                r.right() - 46.0 + i as f32 * 5.8,
                ctrl_cy + 8.0 - *bh,
                2.8,
                *bh,
            );
            u.0.painter
                .fill_rounded_rect(br, 1.4, Color::from_hex("#C4B5FD").with_alpha(0.78));
        }
    }

    let dur = vm.media.duration_secs;
    let ratio = pick(
        dur > 0,
        (vm.media.position_secs as f32 / dur.max(1) as f32).clamp(0.0, 1.0),
        0.0,
    );
    let sr = rf(r.x + 16.0, r.y + 146.0, r.w - 32.0, 18.0);
    u.pearl_slider(
        NODE_WD_SLIDER_MEDIA,
        "Medya İlerleme",
        ratio,
        !vm.media.can_seek && dur == 0,
        5_104,
        sr,
    );
    let (ps, ds) = (fmt_mmss(vm.media.position_secs), fmt_mmss(dur));
    u.ls(
        rf(r.x + 16.0, r.y + 165.0, 64.0, 15.0),
        &ps,
        R::ControlNumeric,
    );
    u.rs(
        rf(r.right() - 80.0, r.y + 165.0, 64.0, 15.0),
        &ds,
        R::ControlNumeric,
    );
    u.div(r, r.y + 190.0);
    u.ls(
        rf(r.x + 16.0, r.y + 198.0, 120.0, 15.0),
        "Ses Düzeyi",
        R::SectionKicker,
    );
    let vl = format!("{}%", vm.audio.master_volume_percent);
    u.rp(
        rf(r.right() - 150.0, r.y + 198.0, 134.0, 15.0),
        &vl,
        R::ControlNumeric,
    );

    let m_ico = pick(vm.audio.is_master_muted, IconKind::Mute, IconKind::Volume);
    draw_media_circle_btn(
        u,
        NODE_WD_VOL_MUTE,
        r.x + 30.0,
        r.y + 233.0,
        28.0,
        m_ico,
        false,
    );
    let vf = f32::from(vm.audio.master_volume_percent) / 100.0;
    let vr = rf(r.x + 52.0, r.y + 224.0, r.w - 68.0, 18.0);
    u.pearl_slider(NODE_WD_SLIDER_VOL, "Ana Ses", vf, false, 5_201, vr);
}

fn fmt_mmss(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn fmt_uptime(secs: u64) -> String {
    let s = pick(secs == 0, 15_480, secs);
    let (h, m) = (s / 3600, (s % 3600) / 60);
    if h >= 24 {
        format!("{}g {}s", h / 24, h % 24)
    } else {
        format!("{h}s {m}d")
    }
}
