//! Dedicated Pure Native `FlyoutKind::WidgetDetail` panels — Part B (Item #3):
//! Weather (Atmospheric + 4h sparkline), Battery/BT/Power, System Cockpit, and Media Studio.

use aurora_core::Color;
use aurora_design::{pick_readable_ink_color, IconLook, SurfaceRadii, TypeRole as R};
use aurora_render::{IconAtlas, IconKind, RectF};

use crate::icon_draw::draw_atlas_icon_with_fallback;
use crate::snapshot::ShellViewModel;
use crate::tray_popover::{pick, rf};
use crate::widget_detail_panel::{
    draw_weather_art, ne, spark_series, WdUi, NODE_WD_MEDIA_NEXT, NODE_WD_MEDIA_PLAY,
    NODE_WD_MEDIA_PREV, NODE_WD_POWER_BAL, NODE_WD_POWER_EFF, NODE_WD_POWER_PERF,
    NODE_WD_SLIDER_MEDIA, NODE_WD_SLIDER_VOL, NODE_WD_VOL_MUTE,
};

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
    let hex = if rain {
        "#38BDF8"
    } else if clear {
        "#F59E0B"
    } else {
        "#60A5FA"
    };
    let sky = Color::from_hex(hex);
    u.0.painter.fill_radial_glow(
        r.right() - 56.0,
        r.y + 68.0,
        130.0,
        92.0,
        sky.with_alpha(0.24),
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
            t.state_warning,
        ),
    ];
    for (i, (ico, lbl, val, col)) in pills.iter().enumerate() {
        let pr = rf(r.x + 16.0 + i as f32 * (pw + 8.0), r.y + 128.0, pw, 44.0);
        u.card(pr, rad.control);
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
    let cw = chart.w / 4.0;
    let sp = rf(chart.x + cw * 0.5, chart.y + 8.0, chart.w - cw, 34.0);
    u.0.painter.draw_sparkline(&sam, sp, sky, 0.30);
    let max_v = sam.iter().copied().fold(10.0_f32, f32::max).max(1.0);
    for (i, (hr, deg)) in hrs.iter().enumerate() {
        let px = sp.x + i as f32 * (sp.w / 3.0);
        let py = sp.bottom() - (sam[i] / max_v).clamp(0.0, 1.0) * (sp.h - 4.0) - 2.0;
        u.0.painter.fill_circle(px, py, 3.2, sky);
        u.0.painter.fill_circle(px, py, 1.5, Color::WHITE);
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
    u.header(
        r,
        "Güç ve Pil Merkezi",
        pick(m.is_charging, "Şarj Oluyor", "Pilde"),
        col,
    );

    let (cx, cy) = (r.x + 54.0, r.y + 88.0);
    u.0.painter
        .fill_radial_glow(cx, cy, 38.0, 38.0, col.with_alpha(0.18));
    u.0.painter
        .draw_progress_ring(cx, cy, 29.0, 6.0, f32::from(pct) / 100.0, t.surface3, col);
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
            u.0.painter
                .draw_progress_ring(bx, by, 16.0, 3.6, frac, t.surface3, dcol);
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
    let pw = (r.w - 44.0) / 3.0;
    let plans = [
        (NODE_WD_POWER_EFF, "efficiency", "Güç Tasarrufu"),
        (NODE_WD_POWER_BAL, "balanced", "Dengeli"),
        (NODE_WD_POWER_PERF, "performance", "Yüksek Perf."),
    ];
    for (i, (nid, key, lbl)) in plans.iter().enumerate() {
        let sel = plan.eq_ignore_ascii_case(key);
        let br = rf(r.x + 16.0 + i as f32 * (pw + 6.0), r.y + 276.0, pw, 34.0);
        u.btn(*nid, lbl, None, (sel, sel, rad.control), br);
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
            .draw_progress_ring(gx, gy, 22.0, 4.8, f, t.surface3, *col);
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

pub(crate) fn render_media_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
    atlas: &mut IconAtlas,
    dev_gen: u64,
) {
    let t = u.0.theme;
    let glow = t.accent_primary.with_alpha(0.22);
    u.0.painter
        .fill_radial_glow(r.x + 68.0, r.y + 84.0, 120.0, 88.0, glow);
    u.header(
        r,
        "Medya Stüdyosu",
        ne(&vm.media.app_name, "Medya"),
        t.accent_primary,
    );

    let art = rf(r.x + 16.0, r.y + 52.0, 78.0, 78.0);
    let drew = vm.media_artwork_key.as_deref().is_some_and(|k| {
        draw_atlas_icon_with_fallback(
            u.0.painter,
            atlas,
            dev_gen,
            &[k],
            IconLook::Squircle,
            t,
            art,
        )
    });
    if !drew {
        let top = t.accent_primary.with_alpha(0.82);
        u.0.painter
            .fill_linear_gradient_rounded(art, 12.0, top, t.surface_elevated, true);
        let (ax, ay) = (art.center_x(), art.center_y());
        u.0.painter
            .stroke_circle(ax, ay, 24.0, Color::WHITE.with_alpha(0.18), 1.0, false);
        u.0.painter
            .stroke_circle(ax, ay, 15.0, Color::WHITE.with_alpha(0.24), 1.0, false);
        let ink = pick_readable_ink_color(t.accent_primary);
        u.0.painter
            .draw_icon(IconKind::Headphones, ax, ay, 24.0, ink);
    }
    u.0.painter
        .stroke_rounded_rect(art, 12.0, Color::WHITE.with_alpha(0.24), 1.0, false);

    let tx = art.right() + 14.0;
    let tw = (r.right() - 16.0 - tx).max(120.0);
    let tt = ne(&vm.media.title, "Aktif Medya Yok");
    let ar = ne(&vm.media.artist, "Müzik başlatıldığında görünür");
    u.lp(rf(tx, art.y + 2.0, tw, 22.0), tt, R::SectionTitle);
    u.ls(rf(tx, art.y + 25.0, tw, 17.0), ar, R::Caption);
    let play_ico = pick(vm.media.is_playing, IconKind::Pause, IconKind::Play);
    for (nid, ico, dx, w, pri) in [
        (NODE_WD_MEDIA_PREV, IconKind::Prev, 0.0, 36.0, false),
        (NODE_WD_MEDIA_PLAY, play_ico, 44.0, 46.0, true),
        (NODE_WD_MEDIA_NEXT, IconKind::Next, 98.0, 36.0, false),
    ] {
        let br = rf(tx + dx, art.y + 48.0, w, 30.0);
        u.btn(nid, "", Some(ico), (pri, false, 9.0), br);
    }
    if vm.media.is_playing {
        for (i, bh) in [7.0_f32, 16.0, 11.0, 18.0, 9.0].iter().enumerate() {
            let br = rf(
                r.right() - 48.0 + i as f32 * 6.0,
                art.bottom() - *bh - 4.0,
                3.0,
                *bh,
            );
            u.0.painter.fill_rounded_rect(br, 1.5, t.accent_primary);
        }
    }

    let dur = vm.media.duration_secs;
    let ratio = pick(
        dur > 0,
        (vm.media.position_secs as f32 / dur.max(1) as f32).clamp(0.0, 1.0),
        0.0,
    );
    let sr = rf(r.x + 16.0, r.y + 144.0, r.w - 32.0, 18.0);
    u.slider(
        NODE_WD_SLIDER_MEDIA,
        "Medya İlerleme",
        ratio,
        !vm.media.can_seek && dur == 0,
        5_104,
        sr,
    );
    let (ps, ds) = (fmt_mmss(vm.media.position_secs), fmt_mmss(dur));
    u.ls(
        rf(r.x + 16.0, r.y + 163.0, 64.0, 15.0),
        &ps,
        R::ControlNumeric,
    );
    u.rs(
        rf(r.right() - 80.0, r.y + 163.0, 64.0, 15.0),
        &ds,
        R::ControlNumeric,
    );
    u.div(r, r.y + 188.0);
    u.ls(
        rf(r.x + 16.0, r.y + 196.0, 120.0, 15.0),
        "Ses Düzeyi",
        R::SectionKicker,
    );
    let vl = format!("{}%", vm.audio.master_volume_percent);
    u.rp(
        rf(r.right() - 150.0, r.y + 196.0, 134.0, 15.0),
        &vl,
        R::ControlNumeric,
    );

    let m_ico = pick(vm.audio.is_master_muted, IconKind::Mute, IconKind::Volume);
    let cfg = (false, vm.audio.is_master_muted, rad.control);
    u.btn(
        NODE_WD_VOL_MUTE,
        "",
        Some(m_ico),
        cfg,
        rf(r.x + 16.0, r.y + 218.0, 32.0, 30.0),
    );
    let vf = f32::from(vm.audio.master_volume_percent) / 100.0;
    let vr = rf(r.x + 56.0, r.y + 224.0, r.w - 72.0, 18.0);
    u.slider(NODE_WD_SLIDER_VOL, "Ana Ses", vf, false, 5_201, vr);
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
