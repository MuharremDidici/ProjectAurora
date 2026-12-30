//! Dedicated Pure Native `FlyoutKind::WidgetDetail` panels — Part C (Item #3):
//! Network/VPN/IP, AI Kota Merkezi (9 providers), Audio/Brightness/Per-App Mixer,
//! Keyboard Layouts, Virtual Desktops, and Pomodoro/Focus Timer + Golden Showcase Test.

use aurora_core::Color;
use aurora_design::{SurfaceRadii, TypeRole as R};
use aurora_render::{HitAction, IconKind, NodeId, RectF};

use crate::controls::ToggleSwitch;
use crate::snapshot::ShellViewModel;
use crate::tray_popover::{pick, rf};
use crate::widget_detail_panel::{
    ne, spark_series, WdUi, NODE_WD_AI_SETTINGS, NODE_WD_APP_MUTE_BASE, NODE_WD_AUDIO_OUT_BASE,
    NODE_WD_COPY_LOCAL_IP, NODE_WD_DESKTOP_ADD, NODE_WD_DESKTOP_BASE, NODE_WD_MIC_MUTE,
    NODE_WD_NET_WIFI, NODE_WD_POMO_CYCLE, NODE_WD_POMO_RESET, NODE_WD_POMO_TOGGLE,
    NODE_WD_SLIDER_APP_BASE, NODE_WD_SLIDER_BRIGHT, NODE_WD_SLIDER_MIC, NODE_WD_SLIDER_VOL,
    NODE_WD_VOL_MUTE,
};

const AI_PROVIDERS_9: [(&str, &str, &str, &str); 9] = [
    ("claude", "CL", "Claude", "#D97757"),
    ("codex", "CX", "Codex", "#10B981"),
    ("gemini", "GM", "Gemini", "#3B82F6"),
    ("copilot", "CP", "Copilot", "#8B5CF6"),
    ("opencode", "OC", "OpenCode", "#06B6D4"),
    ("cursor", "CR", "Cursor", "#6366F1"),
    ("deepseek", "DS", "DeepSeek", "#2563EB"),
    ("openai", "OA", "OpenAI", "#14B8A6"),
    ("anthropic", "AN", "Anthropic", "#F59E0B"),
];

pub(crate) fn render_network_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let (t, on) = (u.0.theme, vm.quick_controls.wifi_enabled);
    let st_col = pick(on, t.state_success, t.state_warning);
    u.header(
        r,
        "Ağ ve Bağlantı",
        pick(on, "Çevrimiçi", "Çevrimdışı"),
        st_col,
    );

    let kw = (r.w - 40.0) * 0.5;
    let kpis = [
        (
            "İndirme",
            format!("↓ {:.1} Mbps", vm.metrics.net_down_mbps),
            t.accent_primary,
        ),
        (
            "Yükleme",
            format!("↑ {:.1} Mbps", vm.metrics.net_up_mbps),
            t.state_success,
        ),
    ];
    for (i, (lbl, val, col)) in kpis.iter().enumerate() {
        let cr = rf(r.x + 16.0 + i as f32 * (kw + 8.0), r.y + 50.0, kw, 48.0);
        u.card(cr, rad.control);
        u.ls(
            rf(cr.x + 10.0, cr.y + 5.0, cr.w - 20.0, 14.0),
            lbl,
            R::ChipSecondary,
        );
        u.lc(
            rf(cr.x + 10.0, cr.y + 21.0, cr.w - 20.0, 22.0),
            val,
            R::ChipNumeric,
            *col,
        );
    }

    let sp = rf(r.x + 16.0, r.y + 106.0, r.w - 32.0, 62.0);
    u.card(sp, rad.control);
    let tot = (vm.metrics.net_down_mbps + vm.metrics.net_up_mbps).max(1.0);
    let ser = spark_series(&vm.net_history, tot, 0.58);
    u.0.painter
        .draw_sparkline(&ser, sp.inset(8.0, 8.0), t.accent_primary, 0.28);

    let ssid = ne(&vm.quick_controls.wifi_ssid, "Wi-Fi");
    let wr = rf(r.x + 16.0, r.y + 176.0, 128.0, 30.0);
    u.btn(
        NODE_WD_NET_WIFI,
        ssid,
        Some(IconKind::Wifi),
        (false, on, rad.control),
        wr,
    );
    let vpn_r = rf(r.x + 150.0, r.y + 176.0, 102.0, 30.0);
    let ping_r = rf(
        r.x + 258.0,
        r.y + 176.0,
        (r.right() - 16.0 - (r.x + 258.0)).max(68.0),
        30.0,
    );
    let ip_r = rf(r.x + 16.0, r.y + 242.0, r.w - 150.0, 32.0);
    u.card(vpn_r, rad.control);
    u.card(ping_r, rad.control);
    u.card(ip_r, rad.control);
    let vcol = pick(vm.vpn_connected, t.state_success, t.text_secondary);
    u.cc(
        vpn_r,
        pick(vm.vpn_connected, "VPN Aktif", "VPN Kapalı"),
        R::ChipSecondary,
        vcol,
    );
    let pl = vm
        .ping_ms
        .map(|p| format!("{p} ms"))
        .unwrap_or_else(|| "LAN".into());
    u.cp(ping_r, &pl, R::ControlNumeric);
    u.div(r, r.y + 216.0);
    u.ls(
        rf(r.x + 16.0, r.y + 224.0, 120.0, 14.0),
        "Yerel IP Adresi",
        R::SectionKicker,
    );
    u.lp(
        ip_r.inset(10.0, 0.0),
        ne(&vm.local_ip, "192.168.1.42"),
        R::ControlNumeric,
    );
    let cr = rf(ip_r.right() + 8.0, r.y + 242.0, 110.0, 32.0);
    u.btn(
        NODE_WD_COPY_LOCAL_IP,
        "IP Kopyala",
        Some(IconKind::Copy),
        (true, false, rad.control),
        cr,
    );
}

pub(crate) fn render_ai_quota_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    _rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    // Soft indigo studio atmospheric corner wash on AI Quota.
    u.0.painter.fill_radial_glow(
        r.right() - 56.0,
        r.y + 62.0,
        158.0,
        118.0,
        Color::from_hex("#6366F1").with_alpha(0.22),
    );
    u.0.painter.fill_radial_glow(
        r.x + 56.0,
        r.bottom() - 58.0,
        134.0,
        96.0,
        Color::from_hex("#8B5CF6").with_alpha(0.11),
    );
    u.header(
        r,
        "AI Kota Merkezi",
        "9 Sağlayıcı",
        Color::from_hex("#818CF8"),
    );

    for (i, (id, badge, name, hex)) in AI_PROVIDERS_9.iter().enumerate() {
        let row = rf(r.x + 14.0, r.y + 49.0 + i as f32 * 34.0, r.w - 28.0, 30.0);
        let brand = Color::from_hex(hex);
        let snap = vm.ai_providers.iter().find(|p| {
            p.provider.eq_ignore_ascii_case(id) || p.display_name.eq_ignore_ascii_case(name)
        });
        let pill = rf(row.x + 2.0, row.y + 4.0, 26.0, 22.0);
        u.0.painter
            .fill_rounded_rect(pill, 7.0, brand.with_alpha(0.18));
        u.0.painter
            .stroke_rounded_rect(pill, 7.0, brand.with_alpha(0.34), 0.85, false);

        let (frac, pct_lbl, src) = if let Some(s) = snap {
            let f = f32::from(s.remaining_percent) / 100.0;
            (
                f,
                format!("{}%", s.remaining_percent),
                ne(&s.source_badge, "Sayaç"),
            )
        } else {
            (0.0, "—".into(), "Hazır")
        };
        let tag_r = rf(row.right() - 62.0, row.y + 6.0, 60.0, 18.0);
        let pct_r = rf(tag_r.x - 44.0, row.y + 6.0, 38.0, 18.0);
        let bw = (pct_r.x - (row.x + 118.0)).max(36.0);
        u.bar(
            rf(row.x + 112.0, row.center_y() - 2.75, bw, 5.5),
            frac,
            brand,
        );
        let live = src.contains("Canlı") || src.contains("CLI");
        let tag_col = pick(live, t.state_success, t.text_secondary);
        u.0.painter
            .fill_rounded_rect(tag_r, 9.0, tag_col.with_alpha(0.11));
        u.0.painter
            .stroke_rounded_rect(tag_r, 9.0, tag_col.with_alpha(0.24), 0.75, false);
        u.cc(pill, badge, R::MicroBadge, brand.lerp(t.text_primary, 0.25));
        u.lp(
            rf(pill.right() + 8.0, row.y + 5.0, 76.0, 20.0),
            name,
            R::Control,
        );
        u.rp(pct_r, &pct_lbl, R::ControlNumeric);
        u.cc(
            tag_r,
            src,
            R::MicroBadge,
            tag_col.lerp(t.text_primary, 0.20),
        );
    }

    let fy = r.bottom() - 44.0;
    let loc = if vm.local_ai.ollama_running {
        format!("Ollama · {} model", vm.local_ai.ollama_models.len())
    } else if vm.local_ai.lmstudio_running {
        format!("LM Studio · {} model", vm.local_ai.lmstudio_models.len())
    } else {
        "Yerel AI: Beklemede".into()
    };
    u.div(r, fy - 4.0);
    u.ls(
        rf(r.x + 16.0, fy + 6.0, r.w - 134.0, 22.0),
        &loc,
        R::Caption,
    );
    let sr = rf(r.right() - 114.0, fy + 4.0, 98.0, 28.0);
    u.btn(
        NODE_WD_AI_SETTINGS,
        "AI Ayarları",
        Some(IconKind::Settings),
        (false, false, 14.0),
        sr,
    );
}

pub(crate) fn render_audio_bright_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let out = ne(&vm.audio.default_output_name, "Hoparlör");
    u.header(r, "Ses ve Parlaklık", out, t.accent_primary);

    let mon = vm
        .monitors_brightness
        .first()
        .map(|m| (m.name.as_str(), m.brightness_percent))
        .unwrap_or(("DDC/CI Parlaklık", 80));
    let v_ico = pick(vm.audio.is_master_muted, IconKind::Mute, IconKind::Volume);
    let m_ico = pick(vm.audio.is_mic_muted, IconKind::MicOff, IconKind::Mic);
    let rows = [
        (
            Some(NODE_WD_VOL_MUTE),
            v_ico,
            vm.audio.is_master_muted,
            "Ana Ses",
            vm.audio.master_volume_percent,
            NODE_WD_SLIDER_VOL,
            5_201u64,
            false,
        ),
        (
            Some(NODE_WD_MIC_MUTE),
            m_ico,
            vm.audio.is_mic_muted,
            "Mikrofon",
            vm.audio.mic_volume_percent,
            NODE_WD_SLIDER_MIC,
            5_202u64,
            !vm.audio.mic_supported,
        ),
        (
            None,
            IconKind::Sun,
            false,
            mon.0,
            mon.1,
            NODE_WD_SLIDER_BRIGHT,
            5_203u64,
            false,
        ),
    ];
    for (i, (mid, ico, muted, lbl, pct, sid, act_id, dis)) in rows.iter().enumerate() {
        let y = r.y + 52.0 + i as f32 * 44.0;
        if let Some(m) = mid {
            let br = rf(r.x + 16.0, y + 6.0, 28.0, 28.0);
            u.btn(*m, "", Some(*ico), (false, *muted, 7.0), br);
        } else {
            u.0.painter
                .draw_icon(*ico, r.x + 30.0, y + 20.0, 15.0, t.state_warning);
        }
        u.lp(rf(r.x + 52.0, y, r.w - 114.0, 16.0), lbl, R::RowTitle);
        u.rs(
            rf(r.right() - 58.0, y, 42.0, 16.0),
            &format!("{pct}%"),
            R::ControlNumeric,
        );
        let sr = rf(r.x + 52.0, y + 19.0, r.w - 68.0, 16.0);
        u.slider(*sid, lbl, f32::from(*pct) / 100.0, *dis, *act_id, sr);
    }

    let mut y = r.y + 188.0;
    u.div(r, y);
    y += 8.0;
    if vm.audio.outputs.len() > 1 {
        let ow = (r.w - 40.0) * 0.5;
        for (i, dev) in vm.audio.outputs.iter().take(2).enumerate() {
            let br = rf(r.x + 16.0 + i as f32 * (ow + 8.0), y, ow, 26.0);
            let id = NodeId(NODE_WD_AUDIO_OUT_BASE + i as u64);
            u.btn(
                id,
                &dev.name,
                None,
                (false, dev.is_default, rad.control),
                br,
            );
        }
        y += 34.0;
    }

    u.ls(
        rf(r.x + 16.0, y, 180.0, 15.0),
        "Uygulama Ses Mikseri",
        R::SectionKicker,
    );
    y += 20.0;
    if vm.audio.app_sessions.is_empty() {
        u.ls(
            rf(r.x + 16.0, y + 8.0, r.w - 32.0, 18.0),
            "Aktif ses akışı yok",
            R::Caption,
        );
        return;
    }
    for (i, s) in vm.audio.app_sessions.iter().take(3).enumerate() {
        let ry = y + i as f32 * 36.0;
        if ry + 32.0 > r.bottom() - 6.0 {
            break;
        }
        let nm = ne(&s.display_name, &s.process_name);
        u.lp(rf(r.x + 16.0, ry, r.w - 116.0, 15.0), nm, R::Control);
        let pl = format!("{}%", s.volume_percent);
        u.rs(
            rf(r.right() - 100.0, ry, 40.0, 15.0),
            &pl,
            R::ControlNumeric,
        );
        let sw = ToggleSwitch {
            id: NodeId(NODE_WD_APP_MUTE_BASE + i as u64),
            label: nm,
            checked: !s.is_muted,
            disabled: false,
            focus_order: None,
            action: HitAction::Toggle(u64::from(s.process_id)),
        };
        sw.draw(u.0, rf(r.right() - 54.0, ry - 1.0, 38.0, 17.0));
        let sr = rf(r.x + 16.0, ry + 17.0, r.w - 76.0, 14.0);
        let nid = NodeId(NODE_WD_SLIDER_APP_BASE + i as u64);
        let vf = f32::from(s.volume_percent) / 100.0;
        u.slider(nid, nm, vf, s.is_muted, u64::from(s.process_id), sr);
    }
}

pub(crate) fn render_desktops_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let cnt = vm.virtual_desktop_count.clamp(1, 6);
    let cur = vm.virtual_desktop_index.clamp(1, cnt);
    u.header(
        r,
        "Sanal Masaüstleri",
        &format!("{cur} / {cnt}"),
        t.accent_primary,
    );

    let (cw, ch) = ((r.w - 40.0) * 0.5, 58.0);
    for i in 0..cnt.min(4) {
        let tx = r.x + 16.0 + (i % 2) as f32 * (cw + 8.0);
        let ty = r.y + 52.0 + (i / 2) as f32 * (ch + 8.0);
        let tile = rf(tx, ty, cw, ch);
        let (idx1, active) = (i + 1, i + 1 == cur);
        let lbl = format!("Masaüstü {idx1}");
        let _ = u.row(NodeId(NODE_WD_DESKTOP_BASE + i as u64), tile, &lbl, active);
        let scr = rf(tile.x + 10.0, tile.y + 10.0, 34.0, 24.0);
        let fill = pick(active, t.accent_soft, t.surface_recessed);
        let rim = pick(active, t.accent_primary, t.border_subtle);
        u.0.painter.fill_rounded_rect(scr, 5.0, fill);
        u.0.painter.stroke_rounded_rect(scr, 5.0, rim, 1.2, false);
        let col = pick(active, t.accent_primary, t.text_secondary);
        u.cc(scr, &format!("{idx1}"), R::ControlNumeric, col);
        u.lp(
            rf(scr.right() + 10.0, tile.y + 11.0, tile.w - 58.0, 18.0),
            &lbl,
            R::RowTitle,
        );
        let sub = pick(active, "Aktif çalışma alanı", "Geçmek için tıkla");
        u.lc(
            rf(scr.right() + 10.0, tile.y + 30.0, tile.w - 58.0, 14.0),
            sub,
            R::ChipSecondary,
            col,
        );
    }
    let ar = rf(r.x + 16.0, r.bottom() - 46.0, r.w - 32.0, 32.0);
    u.btn(
        NODE_WD_DESKTOP_ADD,
        "+ Yeni Masaüstü",
        Some(IconKind::Plus),
        (true, false, rad.control),
        ar,
    );
}

pub(crate) fn render_pomodoro_detail(
    u: &mut WdUi<'_, '_, '_>,
    r: RectF,
    rad: SurfaceRadii,
    kind: &str,
    vm: &ShellViewModel,
) {
    let t = u.0.theme;
    let is_cd = kind == "countdown-chip";
    let badge = if is_cd {
        format!("{} gün", vm.countdown_days_left.max(0))
    } else {
        pick(vm.pomodoro_running, "Çalışıyor", "Hazır").into()
    };
    let col = pick(vm.pomodoro_running, t.accent_primary, t.state_success);
    u.header(
        r,
        pick(is_cd, "Geri Sayım", "Odak Zamanlayıcı"),
        &badge,
        col,
    );

    let mins = pick(vm.pomodoro_minutes == 0, 25, vm.pomodoro_minutes);
    let (cx, cy, rr) = (r.center_x(), r.y + 136.0, 56.0);
    u.0.painter
        .fill_radial_glow(cx, cy, rr + 14.0, rr + 14.0, col.with_alpha(0.16));
    let frac = if is_cd {
        0.72
    } else {
        pick(vm.pomodoro_running, 0.68, 1.0)
    };
    u.0.painter
        .draw_progress_ring(cx, cy, rr, 6.5, frac, t.surface3, col);
    for tick in 0..12 {
        let ang = (tick as f32 / 12.0) * std::f32::consts::TAU;
        let (x0, y0) = (cx + ang.cos() * (rr - 9.0), cy + ang.sin() * (rr - 9.0));
        let (x1, y1) = (cx + ang.cos() * (rr - 5.5), cy + ang.sin() * (rr - 5.5));
        u.0.painter
            .draw_line(x0, y0, x1, y1, t.text_muted.with_alpha(0.5), 1.4, false);
    }
    let hero = if is_cd {
        format!("{}g", vm.countdown_days_left.max(0))
    } else if vm.pomodoro_label.trim().is_empty() {
        format!("{mins:02}:00")
    } else {
        vm.pomodoro_label.trim().trim_start_matches("Odak ").into()
    };
    let sub = if is_cd {
        ne(&vm.countdown_title, "Hedef Tarih")
    } else {
        "Derin Çalışma"
    };
    u.cp(
        rf(cx - 50.0, cy - 22.0, 100.0, 36.0),
        &hero,
        R::WidgetMetric,
    );
    u.cs(rf(cx - 48.0, cy + 12.0, 96.0, 16.0), sub, R::ChipSecondary);

    let (by, cyc_lbl) = (r.bottom() - 48.0, format!("{mins}d"));
    let cfg_n = (false, false, rad.control);
    u.btn(
        NODE_WD_POMO_CYCLE,
        &cyc_lbl,
        None,
        cfg_n,
        rf(r.x + 16.0, by, 58.0, 34.0),
    );
    let t_ico = pick(vm.pomodoro_running, IconKind::Pause, IconKind::Play);
    let t_lbl = pick(vm.pomodoro_running, "Duraklat", "Başlat");
    let tr = rf(r.x + 82.0, by, r.w - 178.0, 34.0);
    u.btn(
        NODE_WD_POMO_TOGGLE,
        t_lbl,
        Some(t_ico),
        (true, false, rad.control),
        tr,
    );
    let rr_btn = rf(r.right() - 88.0, by, 72.0, 34.0);
    u.btn(
        NODE_WD_POMO_RESET,
        "Sıfırla",
        Some(IconKind::Refresh),
        cfg_n,
        rr_btn,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::UiAction;
    use crate::flyouts::{FlyoutKind, FlyoutSurface};
    use crate::focus::FocusManager;
    use crate::widget_detail_panel::*;
    use aurora_core::{
        AiProviderQuotaSnapshot, BluetoothBatteryDevice, DiskUsageEntry, KeyboardLayoutInfo,
        PerAppAudioSession, TopProcessInfo, WeatherHourEntry,
    };
    use aurora_design::{resolve_theme_by_id, WindowsSystemPalette};
    use aurora_render::{
        render_offscreen_to_png, GpuContext, IconAtlas, TextAlign, TextLayoutCache,
    };

    fn rich_showcase_vm() -> ShellViewModel {
        let mut vm = ShellViewModel {
            clock_hhmm: "14:28".into(),
            power_mode: "balanced".into(),
            local_ip: "192.168.1.42".into(),
            vpn_connected: true,
            ping_ms: Some(14),
            gpu_percent: 38.0,
            gpu_temp_c: Some(54),
            uptime_secs: 15_480,
            virtual_desktop_index: 2,
            virtual_desktop_count: 4,
            active_keyboard_hkl: "041F041F".into(),
            pomodoro_minutes: 25,
            pomodoro_label: "24:15".into(),
            pomodoro_running: true,
            ..Default::default()
        };
        vm.weather.valid = true;
        vm.weather.city = "İstanbul".into();
        vm.weather.temp_c = 19.0;
        vm.weather.condition_tr = "Parçalı Bulutlu".into();
        vm.weather.feels_like_c = Some(18);
        vm.weather.humidity_pct = Some(62);
        vm.weather.wind_kmh = Some(14);
        vm.weather.hourly_forecast = vec![
            WeatherHourEntry {
                hour: "15:00".into(),
                temp_c: 20,
                summary: "Güneşli".into(),
            },
            WeatherHourEntry {
                hour: "16:00".into(),
                temp_c: 19,
                summary: "Bulutlu".into(),
            },
            WeatherHourEntry {
                hour: "17:00".into(),
                temp_c: 17,
                summary: "Serin".into(),
            },
            WeatherHourEntry {
                hour: "18:00".into(),
                temp_c: 15,
                summary: "Akşam".into(),
            },
        ];
        vm.metrics.battery_present = true;
        vm.metrics.battery_percent = 84;
        vm.metrics.is_charging = true;
        vm.metrics.cpu_percent = 28.0;
        vm.metrics.ram_percent = 54.0;
        vm.metrics.ram_used_gb = 17.2;
        vm.metrics.net_down_mbps = 48.5;
        vm.metrics.net_up_mbps = 12.4;
        vm.metrics.top_processes = vec![
            TopProcessInfo {
                pid: 1,
                name: "Code.exe".into(),
                memory_mb: 920,
            },
            TopProcessInfo {
                pid: 2,
                name: "opera.exe".into(),
                memory_mb: 740,
            },
            TopProcessInfo {
                pid: 3,
                name: "rust-analyzer.exe".into(),
                memory_mb: 610,
            },
        ];
        vm.storage_drives = vec![
            DiskUsageEntry {
                drive: "C:\\".into(),
                free_gb: 142.0,
                total_gb: 512.0,
                used_percent: 72,
            },
            DiskUsageEntry {
                drive: "D:\\".into(),
                free_gb: 610.0,
                total_gb: 1000.0,
                used_percent: 39,
            },
        ];
        vm.bluetooth_devices = vec![
            BluetoothBatteryDevice {
                id: "1".into(),
                name: "WH-1000XM5".into(),
                battery_percent: 82,
                category: "headset".into(),
                is_low: false,
                has_battery: true,
                is_connected: true,
            },
            BluetoothBatteryDevice {
                id: "2".into(),
                name: "MX Master 3S".into(),
                battery_percent: 64,
                category: "mouse".into(),
                is_low: false,
                has_battery: true,
                is_connected: true,
            },
            BluetoothBatteryDevice {
                id: "3".into(),
                name: "Keychron Q1".into(),
                battery_percent: 18,
                category: "keyboard".into(),
                is_low: true,
                has_battery: true,
                is_connected: true,
            },
        ];
        vm.media.has_session = true;
        vm.media.is_playing = true;
        vm.media.app_name = "Spotify".into();
        vm.media.title = "Aurora Nocturne".into();
        vm.media.artist = "Hans Zimmer · Live in Prague".into();
        vm.media.position_secs = 94;
        vm.media.duration_secs = 248;
        vm.media.can_seek = true;
        vm.audio.master_volume_percent = 72;
        vm.audio.default_output_name = "WH-1000XM5 Stereo".into();
        vm.audio.app_sessions.push(PerAppAudioSession {
            process_id: 4040,
            process_name: "Spotify.exe".into(),
            display_name: "Spotify".into(),
            volume_percent: 78,
            is_muted: false,
            routed_device_id: None,
        });
        vm.keyboard_layouts = vec![
            KeyboardLayoutInfo {
                hkl_hex: "041F041F".into(),
                code: "TRQ".into(),
                lang_code: "TR".into(),
                variant: "Q".into(),
                name: "Türkçe Q".into(),
            },
            KeyboardLayoutInfo {
                hkl_hex: "04090409".into(),
                code: "ENU".into(),
                lang_code: "EN".into(),
                variant: "US".into(),
                name: "İngilizce (ABD)".into(),
            },
        ];
        let mk_ai = |prov: &str, name: &str, pct: u8, src: &str| AiProviderQuotaSnapshot {
            provider: prov.into(),
            display_name: name.into(),
            plan_name: "Pro".into(),
            source_badge: src.into(),
            remaining_percent: pct,
            primary_label: format!("{pct}%"),
            secondary_label: String::new(),
            used_count: 10,
            limit_count: 100,
            tokens_today: 120_000,
            api_spend_usd: None,
            has_api_key: true,
            usage_url: String::new(),
            updated_at_hhmm: "14:28".into(),
        };
        vm.ai_providers = vec![
            mk_ai("claude", "Claude", 82, "CLI Log"),
            mk_ai("codex", "Codex", 91, "CLI Log"),
            mk_ai("gemini", "Gemini", 100, "CLI Log"),
            mk_ai("copilot", "Copilot", 74, "API Canlı"),
            mk_ai("opencode", "OpenCode", 88, "CLI Log"),
            mk_ai("cursor", "Cursor", 63, "Sayaç"),
            mk_ai("deepseek", "DeepSeek", 95, "API Canlı"),
            mk_ai("openai", "OpenAI", 79, "API Canlı"),
            mk_ai("anthropic", "Anthropic", 68, "API Canlı"),
        ];
        vm.local_ai.ollama_running = true;
        vm.local_ai.ollama_models = vec!["qwen2.5-coder".into(), "llama3.2".into()];
        vm
    }

    #[test]
    fn widget_detail_actions_and_all_12_families_render_cleanly() -> anyhow::Result<()> {
        let vm = rich_showcase_vm();
        assert_eq!(
            widget_detail_action(NODE_WD_POWER_EFF, "battery", &vm),
            Some(UiAction::SetPowerMode("efficiency".into()))
        );
        assert_eq!(
            widget_detail_action(NODE_WD_POWER_PERF, "battery", &vm),
            Some(UiAction::SetPowerMode("performance".into()))
        );
        assert_eq!(
            widget_detail_action(NODE_WD_COPY_LOCAL_IP, "network", &vm),
            Some(UiAction::CopyLocalIp)
        );
        assert_eq!(
            widget_detail_action(NodeId(NODE_WD_KB_BASE + 1), "keyboard-layout", &vm),
            Some(UiAction::SwitchKeyboardLayout("04090409".into()))
        );
        assert_eq!(
            widget_detail_action(NodeId(NODE_WD_DESKTOP_BASE + 2), "desktops", &vm),
            Some(UiAction::SwitchVirtualDesktop(3))
        );
        assert_eq!(
            widget_detail_action(NODE_WD_DESKTOP_ADD, "desktops", &vm),
            Some(UiAction::AddVirtualDesktop)
        );
        assert_eq!(
            widget_detail_action(NODE_WD_MEDIA_PLAY, "media", &vm),
            Some(UiAction::MediaPlayPause)
        );
        assert_eq!(
            widget_detail_action(NODE_WD_POMO_CYCLE, "pomodoro", &vm),
            Some(UiAction::PomodoroCycleDuration)
        );
        assert_eq!(
            widget_detail_action(NODE_WD_OPEN_STUDIO, "custom-chip", &vm),
            Some(UiAction::OpenSettingsStudio {
                initial_section: Some("widgets".into())
            })
        );

        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut atlas = IconAtlas::new();
        let mut tc = TextLayoutCache::new();
        let tmp = std::env::temp_dir().join(format!("aurora_wd_all12_{}.png", std::process::id()));
        for kind in [
            "weather",
            "battery",
            "system",
            "media",
            "network",
            "ai-quota",
            "volume-slider",
            "keyboard-layout",
            "desktops",
            "market",
            "pomodoro",
            "scratchpad",
        ] {
            let (pw, ph) = widget_detail_size_dip(kind);
            let mut f = FlyoutSurface::new();
            f.kind = FlyoutKind::WidgetDetail { kind: kind.into() };
            f.active_bounds_dip = rf(0.0, 0.0, pw, ph);
            let mut frame = None;
            render_offscreen_to_png(&gpu, pw as u32, ph as u32, 96.0, &tmp, |p, w, h| {
                frame = Some(f.render(
                    p,
                    rf(0.0, 0.0, w, h),
                    1.0,
                    1,
                    1,
                    &vm,
                    &theme,
                    &focus,
                    &mut atlas,
                    gpu.device_generation(),
                    &mut tc,
                ));
            })?;
            let fr = frame.ok_or_else(|| anyhow::anyhow!("missing frame for {kind}"))?;
            assert_eq!(
                fr.opaque_shells().len(),
                1,
                "expected 1 opaque shell for {kind}"
            );
        }
        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn golden_render_widget_details_4_flagship_panels_150dpi() -> anyhow::Result<()> {
        use std::path::PathBuf;
        let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
        let theme =
            resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
        let focus = FocusManager::new();
        let mut atlas = IconAtlas::new();
        let mut cache = TextLayoutCache::new();
        let vm = rich_showcase_vm();

        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let out_dir = manifest
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .unwrap_or(&manifest)
            .join(".reports")
            .join("golden");
        std::fs::create_dir_all(&out_dir)?;
        let out_path = out_dir.join("ui-widget-details-150dpi.png");

        let panels = ["weather", "battery", "ai-quota", "media"];
        let mut flyouts: Vec<FlyoutSurface> = panels
            .iter()
            .map(|k| {
                let mut f = FlyoutSurface::new();
                f.kind = FlyoutKind::WidgetDetail { kind: (*k).into() };
                f
            })
            .collect();

        render_offscreen_to_png(&gpu, 2340, 729, 144.0, &out_path, |p, w, h| {
            p.fill_linear_gradient_rounded(
                rf(0.0, 0.0, w, h),
                0.0,
                Color::from_hex("#081021"),
                Color::from_hex("#13223D"),
                true,
            );
            p.fill_radial_glow(
                w * 0.18,
                h * 0.28,
                w * 0.30,
                h * 0.55,
                Color::from_hex("#0EA5E9").with_alpha(0.24),
            );
            p.fill_radial_glow(
                w * 0.82,
                h * 0.34,
                w * 0.30,
                h * 0.55,
                Color::from_hex("#6366F1").with_alpha(0.24),
            );
            p.draw_text_role(
                "Aurora Crystal v9 · Dedicated Native Dock WidgetDetail Flyouts (Hava · Pil & BT · AI Kota Merkezi · Medya Stüdyosu)",
                rf(28.0, 14.0, w - 56.0, 20.0),
                R::SectionKicker,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                1.5,
                &mut cache,
            );
            let mut x = 28.0_f32;
            for (i, kind) in panels.iter().enumerate() {
                let (pw, ph) = widget_detail_size_dip(kind);
                let bounds = rf(x, 48.0, pw, ph);
                flyouts[i].active_bounds_dip = bounds;
                let frame = flyouts[i].render(
                    p,
                    rf(0.0, 0.0, w, h),
                    1.5,
                    1 + i as u64,
                    1,
                    &vm,
                    &theme,
                    &focus,
                    &mut atlas,
                    gpu.device_generation(),
                    &mut cache,
                );
                assert_eq!(frame.opaque_shells().len(), 1);
                x += pw + 22.0;
            }
        })?;
        assert!(out_path.exists());
        Ok(())
    }
}
