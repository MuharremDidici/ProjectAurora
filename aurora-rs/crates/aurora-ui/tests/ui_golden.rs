//! Integration tests & headless GPU high-DPI (150% DPI) golden visual showcases for `aurora-ui`.
//!
//! Renders 3 authentic Aurora Crystal v9 showcases directly with `aurora-render` into
//! `.reports/golden/`:
//! - `ui-omnisearch-dark-150dpi.png`
//! - `ui-context-jumplist-150dpi.png`
//! - `ui-dock-styles-showcase-150dpi.png`

use std::path::PathBuf;

use anyhow::{bail, Result};
use aurora_core::{
    AppJumpListSnapshot, AppWindowEntry, BackgroundTrayApp, Color, DockAppGroup, InstalledAppEntry,
    JumpListCategory, JumpListItem, MediaSessionSnapshot, TrayAppMenuSnapshot, TrayMenuItem,
    WeatherSnapshot,
};
use aurora_design::{
    resolve_theme_by_id, BgraSurface, IconBakeContext, IconLook, IslandStyleSpec, ThemeSnapshot,
    TypeRole, WindowsSystemPalette,
};
use aurora_render::{
    render_offscreen_to_png, GpuContext, IconAtlas, LayoutFrame, Painter, RectF, TextAlign,
    TextLayoutCache,
};
use aurora_ui::{
    compute_dock_layout, draw_collapsed_silhouette, draw_osd_pill, jump_list_icon_atlas_key,
    measure_app_context_menu_height, render_app_context_jumplist_menu,
    render_app_context_menu_stateful, render_dock, render_omnisearch, render_system_tray_popover,
    render_tray_context_menu, A11yBridge, A11yCommand, AppContextMenuState, CrownState,
    DockAppView, DockState, FocusKeyOutcome, FocusManager, IslandViewMode, MenuNavigationState,
    OmniCommandEntry, OmniFileEntry, OmniSearchState, OmniTab, OsdHudState, OsdKind, OverlayLayer,
    ShellViewModel, StorageGlassPolicy, UiAction, UnreadBadgeInfo, APP_CONTEXT_MENU_WIDTH_DIP,
    NODE_OMNI_CONFIRM_CANCEL, NODE_OMNI_CONFIRM_OK, NODE_OMNI_ESC, UIA_E_ELEMENTNOTAVAILABLE,
};
use aurora_win32::AppPresenceStatus;
use windows::Win32::Foundation::HWND;

fn golden_out_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|repo| repo.join(".reports").join("golden"))
        .unwrap_or_else(|| PathBuf::from(".reports/golden"))
}

fn draw_studio_backdrop(p: &Painter<'_>, w: f32, h: f32) {
    let full = RectF::new(0.0, 0.0, w, h);
    p.fill_linear_gradient_rounded(
        full,
        0.0,
        Color::from_hex("#081021"),
        Color::from_hex("#13233E"),
        true,
    );
    p.fill_radial_glow(
        w * 0.20,
        h * 0.24,
        w * 0.36,
        h * 0.52,
        Color::from_hex("#0EA5E9").with_alpha(0.28),
    );
    p.fill_radial_glow(
        w * 0.78,
        h * 0.30,
        w * 0.34,
        h * 0.50,
        Color::from_hex("#6366F1").with_alpha(0.24),
    );
    p.fill_radial_glow(
        w * 0.50,
        h * 0.86,
        w * 0.44,
        h * 0.36,
        Color::from_hex("#14B8A6").with_alpha(0.18),
    );
}

fn synth_app_icon(dim: u32, c1: (u8, u8, u8), c2: (u8, u8, u8), accent_bar: bool) -> BgraSurface {
    let mut pixels = vec![0u8; (dim as usize) * (dim as usize) * 4];
    let fdim = dim as f32;
    let half = fdim * 0.5;
    for y in 0..dim {
        let ny = ((y as f32 + 0.5) - half) / (half * 0.86);
        let ty = y as f32 / fdim;
        for x in 0..dim {
            let nx = ((x as f32 + 0.5) - half) / (half * 0.86);
            let d = (nx.abs().powf(4.5) + ny.abs().powf(4.5)).powf(1.0 / 4.5);
            let cov = (1.0 - (d - 0.96) * (fdim * 0.22)).clamp(0.0, 1.0);
            if cov <= 0.001 {
                continue;
            }
            let mut r = (c1.0 as f32 * (1.0 - ty) + c2.0 as f32 * ty) / 255.0;
            let mut g = (c1.1 as f32 * (1.0 - ty) + c2.1 as f32 * ty) / 255.0;
            let mut b = (c1.2 as f32 * (1.0 - ty) + c2.2 as f32 * ty) / 255.0;
            let hl = ((-nx * 0.5 - ny * 0.86).clamp(0.0, 1.0)).powf(2.0) * 0.18;
            r = (r + hl).min(1.0);
            g = (g + hl).min(1.0);
            b = (b + hl).min(1.0);
            let in_glyph = (accent_bar && ny.abs() < 0.14 && nx.abs() < 0.42)
                || (!accent_bar && (nx * nx + ny * ny).sqrt() < 0.28);
            if in_glyph {
                r = 0.98;
                g = 0.99;
                b = 1.0;
            }
            let idx = ((y as usize) * (dim as usize) + (x as usize)) * 4;
            pixels[idx] = (b * cov * 255.0).round() as u8;
            pixels[idx + 1] = (g * cov * 255.0).round() as u8;
            pixels[idx + 2] = (r * cov * 255.0).round() as u8;
            pixels[idx + 3] = (cov * 255.0).round() as u8;
        }
    }
    BgraSurface {
        width: dim,
        height: dim,
        pixels,
    }
}

fn build_rich_vm() -> ShellViewModel {
    let mut vm = ShellViewModel {
        clock_hhmm: "14:28".into(),
        clock_hhmmss: "14:28:09".into(),
        date_short: "28 Ara Pzt".into(),
        weather: WeatherSnapshot {
            city: "İstanbul".into(),
            temp_c: 19.0,
            condition_tr: "Parçalı Bulutlu".into(),
            valid: true,
            ..Default::default()
        },
        media: MediaSessionSnapshot {
            is_playing: true,
            has_session: true,
            title: "Aurora Nocturne".into(),
            artist: "Hans Zimmer".into(),
            app_name: "Spotify".into(),
            position_secs: 102,
            duration_secs: 258,
            can_seek: true,
            ..Default::default()
        },
        ..Default::default()
    };
    vm.preferences.show_clock_seconds = true;

    let apps = [
        ("terminal", "Windows Terminal", true, true, None, 0, false),
        ("vscode", "Visual Studio Code", true, true, None, 0, false),
        ("browser", "Microsoft Edge", true, true, None, 0, false),
        (
            "teams",
            "Microsoft Teams",
            true,
            true,
            Some(AppPresenceStatus::InCall),
            3,
            false,
        ),
        ("spotify", "Spotify", true, true, None, 0, true),
        ("explorer", "Dosya Gezgini", true, false, None, 0, false),
    ];
    for (idx, (key, name, pinned, running, presence, unread_n, has_audio)) in
        apps.iter().enumerate()
    {
        let windows = if *running {
            vec![AppWindowEntry {
                hwnd: 10_000 + idx as isize,
                process_id: 2000 + idx as u32,
                process_name: format!("{key}.exe"),
                executable_path: format!(r"C:\Apps\{key}.exe"),
                title: format!("{name} — ProjeAurora"),
                monitor_device_id: "DISPLAY1".into(),
                is_active: idx == 1,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            }]
        } else {
            vec![]
        };
        vm.dock_apps.push(DockAppView {
            group: DockAppGroup {
                group_key: (*key).into(),
                display_name: (*name).into(),
                executable_path: format!(r"C:\Apps\{key}.exe"),
                is_pinned: *pinned,
                pin_id: if *pinned {
                    Some(format!("pin-{key}"))
                } else {
                    None
                },
                has_active: idx == 1,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
                audio_pid: if *has_audio { Some(9042) } else { None },
                audio_volume: if *has_audio { Some(78) } else { None },
                audio_muted: false,
                windows,
            },
            icon_key: (*key).into(),
            icon_look_override: None,
            unread: if *unread_n > 0 {
                UnreadBadgeInfo::resolve(*unread_n, Some(*unread_n), false, false, 0)
            } else {
                UnreadBadgeInfo::default()
            },
            presence: *presence,
            has_jump_list: true,
        });
    }

    vm.installed_apps = vec![
        InstalledAppEntry {
            id: "vscode".into(),
            name: "Visual Studio Code".into(),
            launch_path: r"C:\Apps\Code.exe".into(),
            category: "Geliştirme · IDE".into(),
            keywords: "kod rust editor".into(),
            kind: "app".into(),
            icon_base64: None,
        },
        InstalledAppEntry {
            id: "guc-pil".into(),
            name: "Güç ve Pil Ayarları".into(),
            launch_path: "ms-settings:powersleep".into(),
            category: "Windows Sistem Ayarı".into(),
            keywords: "guc enerji pil".into(),
            kind: "app".into(),
            icon_base64: None,
        },
        InstalledAppEntry {
            id: "ekran-alintisi".into(),
            name: "Ekran Alıntısı ve OCR".into(),
            launch_path: r"C:\Apps\Snip.exe".into(),
            category: "Üretkenlik Aracı".into(),
            keywords: "ekran goruntu ocr".into(),
            kind: "tool".into(),
            icon_base64: None,
        },
    ];
    vm.omni_files = vec![OmniFileEntry {
        name: "DESIGN_SYSTEM.md".into(),
        path: r"C:\Users\Lenovo\Documents\windowsTaskBar\DESIGN_SYSTEM.md".into(),
        parent_label: "windowsTaskBar · Doküman".into(),
        ext_badge: "MD".into(),
    }];
    vm.omni_commands = vec![
        OmniCommandEntry {
            command: "aurora:focus".into(),
            title: "Odak Modunu Aç / Kapat".into(),
            subtitle: "Hızlı Komut · Bildirimleri sustur ve derin çalışma aç".into(),
            shortcut_hint: "> odak".into(),
        },
        OmniCommandEntry {
            command: "aurora:lock".into(),
            title: "Ekranı Kilitle".into(),
            subtitle: "Hızlı Komut · Windows oturumunu kilitle".into(),
            shortcut_hint: "> lock".into(),
        },
    ];

    vm.tray_apps = vec![
        BackgroundTrayApp {
            id: "tray-steam".into(),
            name: "Steam".into(),
            executable_path: r"C:\Steam\steam.exe".into(),
            process_id: 4100,
            memory_mb: 142,
            subtitle: "Çevrimiçi · 142 MB".into(),
            tooltip: "Steam".into(),
            icon_uid: Some(1),
            icon_guid: None,
            is_promoted: true,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        },
        BackgroundTrayApp {
            id: "tray-discord".into(),
            name: "Discord".into(),
            executable_path: r"C:\Discord\Discord.exe".into(),
            process_id: 4101,
            memory_mb: 218,
            subtitle: "Ses Kanalı · 218 MB".into(),
            tooltip: "Discord".into(),
            icon_uid: Some(2),
            icon_guid: None,
            is_promoted: true,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        },
        BackgroundTrayApp {
            id: "tray-nvidia".into(),
            name: "NVIDIA App".into(),
            executable_path: r"C:\NVIDIA\nvapp.exe".into(),
            process_id: 4102,
            memory_mb: 64,
            subtitle: "GPU Sürücüsü Güncel".into(),
            tooltip: "NVIDIA".into(),
            icon_uid: Some(3),
            icon_guid: None,
            is_promoted: false,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        },
        BackgroundTrayApp {
            id: "tray-onedrive".into(),
            name: "OneDrive".into(),
            executable_path: r"C:\OneDrive\OneDrive.exe".into(),
            process_id: 4103,
            memory_mb: 58,
            subtitle: "Dosyalar güncel".into(),
            tooltip: "OneDrive".into(),
            icon_uid: Some(4),
            icon_guid: None,
            is_promoted: false,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        },
        BackgroundTrayApp {
            id: "tray-docker".into(),
            name: "Docker Desktop".into(),
            executable_path: r"C:\Docker\Docker.exe".into(),
            process_id: 4104,
            memory_mb: 312,
            subtitle: "3 konteyner çalışıyor".into(),
            tooltip: "Docker".into(),
            icon_uid: Some(5),
            icon_guid: None,
            is_promoted: true,
            has_native_tray_icon: true,
            tray_icon_b64: None,
        },
    ];

    vm.active_tray_menu = Some(TrayAppMenuSnapshot {
        key: "tray-discord".into(),
        app_name: "Discord · Canlı Menü".into(),
        subtitle: "native_hmenu".into(),
        tooltip: "Discord".into(),
        process_id: 4101,
        source: "native_hmenu".into(),
        has_native_popup: true,
        items: vec![
            TrayMenuItem {
                id: "tm-open".into(),
                kind: "item".into(),
                label: "Discord'u Aç".into(),
                shortcut: "Enter".into(),
                is_default: true,
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-sep1".into(),
                kind: "separator".into(),
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-mute".into(),
                kind: "item".into(),
                label: "Mikrofonu Sustur".into(),
                shortcut: "Ctrl+M".into(),
                checked: true,
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-deafen".into(),
                kind: "item".into(),
                label: "Sesi Kapat".into(),
                shortcut: "Ctrl+D".into(),
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-status".into(),
                kind: "submenu".into(),
                label: "Durum Değiştir".into(),
                children: vec![TrayMenuItem {
                    id: "tm-online".into(),
                    kind: "item".into(),
                    label: "Çevrimiçi".into(),
                    radio: true,
                    ..Default::default()
                }],
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-startup".into(),
                kind: "item".into(),
                label: "Başlangıçta Çalıştır".into(),
                checked: true,
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-sep2".into(),
                kind: "separator".into(),
                ..Default::default()
            },
            TrayMenuItem {
                id: "tm-quit".into(),
                kind: "item".into(),
                label: "Discord'dan Çık".into(),
                shortcut: "Alt+F4".into(),
                ..Default::default()
            },
        ],
    });

    vm.active_jump_list = Some(AppJumpListSnapshot {
        app_id: "vscode".into(),
        categories: vec![
            JumpListCategory {
                title: "Görevler".into(),
                kind: "tasks".into(),
                items: vec![
                    JumpListItem {
                        id: "jl-new".into(),
                        title: "Yeni Pencere".into(),
                        ..Default::default()
                    },
                    JumpListItem {
                        id: "jl-insiders".into(),
                        title: "Yeni Boş Çalışma Alanı".into(),
                        ..Default::default()
                    },
                ],
            },
            JumpListCategory {
                title: "Son Kullanılanlar".into(),
                kind: "recent".into(),
                items: vec![
                    JumpListItem {
                        id: "jl-aurora".into(),
                        title: "ProjectAurora · aurora-rs".into(),
                        ..Default::default()
                    },
                    JumpListItem {
                        id: "jl-design".into(),
                        title: "DESIGN_SYSTEM.md".into(),
                        ..Default::default()
                    },
                ],
            },
        ],
    });
    vm
}

fn populate_showcase_atlas(atlas: &mut IconAtlas, theme: &ThemeSnapshot) {
    let ctx = IconBakeContext::from_theme(theme);
    let defs = [
        ("terminal", (34, 42, 58), (15, 23, 42), true),
        ("vscode", (14, 165, 233), (37, 99, 235), true),
        ("browser", (56, 189, 248), (99, 102, 241), false),
        ("teams", (99, 102, 241), (79, 70, 229), false),
        ("spotify", (16, 185, 129), (5, 150, 105), true),
        ("explorer", (251, 191, 36), (217, 119, 6), true),
        ("tray:tray-steam", (23, 37, 84), (30, 64, 175), false),
        ("tray:tray-discord", (88, 101, 242), (71, 82, 196), false),
        ("tray:tray-nvidia", (118, 185, 0), (77, 124, 15), true),
        ("tray:tray-onedrive", (14, 165, 233), (2, 132, 199), false),
        ("tray:tray-docker", (36, 150, 237), (29, 78, 216), true),
    ];
    for &(id, c1, c2, bar) in &defs {
        let surf = synth_app_icon(64, c1, c2, bar);
        let _ = atlas.insert_with_look(id, &surf, IconLook::Original, &ctx);
    }
}

fn verify_non_blank_png(path: &PathBuf) -> Result<()> {
    let img = image::open(path)?.to_rgba8();
    if img.width() < 400 || img.height() < 200 {
        bail!(
            "Golden PNG {} has unexpected tiny dimensions",
            path.display()
        );
    }
    let non_zero = img
        .pixels()
        .filter(|px| px[3] > 200 && (px[0] > 15 || px[1] > 15 || px[2] > 15))
        .count();
    if non_zero < 20_000 {
        bail!(
            "Golden PNG {} appears unexpectedly blank ({non_zero} lit px)",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn golden_ui_omnisearch_dark_150dpi() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let w_px = (920.0 * scale).round() as u32;
    let h_px = (620.0 * scale).round() as u32;

    let vm = build_rich_vm();
    let theme = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    populate_showcase_atlas(&mut atlas, &theme);
    let dev_gen = gpu.device_generation();
    let focus = FocusManager::new();
    let mut omni = OmniSearchState::new();
    omni.open_fresh();
    omni.input.set_text("18% of 4500");
    let _ = omni.evaluate(&vm, 1_767_268_800);
    // Append sample Turkish apps & commands beneath the live math smart card for a full-featured visual check
    let mut seeded = omni.last_eval.clone();
    seeded.items.push(aurora_ui::OmniResultItem {
        id: "app:vscode".into(),
        title: "Visual Studio Code".into(),
        subtitle: "Geliştirme · IDE · Son açılan".into(),
        badge: "UYGULAMA",
        icon: aurora_render::IconKind::Grid,
        icon_key: Some("vscode".into()),
        score: 900,
        action: UiAction::LaunchApp {
            path: r"C:\Apps\Code.exe".into(),
            arguments: String::new(),
            aumid: None,
        },
        pin_action: Some((
            true,
            UiAction::TogglePinInstalledApp {
                display_name: "Visual Studio Code".into(),
                launch_path: r"C:\Apps\Code.exe".into(),
                aumid: None,
                pin: false,
            },
        )),
    });
    seeded.items.push(aurora_ui::OmniResultItem {
        id: "app:guc".into(),
        title: "Güç ve Pil Ayarları".into(),
        subtitle: "Windows Sistem Ayarı · Türkçe UTF-8".into(),
        badge: "UYGULAMA",
        icon: aurora_render::IconKind::Battery,
        icon_key: None,
        score: 860,
        action: UiAction::LaunchApp {
            path: "ms-settings:powersleep".into(),
            arguments: String::new(),
            aumid: None,
        },
        pin_action: Some((
            false,
            UiAction::TogglePinInstalledApp {
                display_name: "Güç ve Pil Ayarları".into(),
                launch_path: "ms-settings:powersleep".into(),
                aumid: None,
                pin: true,
            },
        )),
    });
    seeded.items.push(aurora_ui::OmniResultItem {
        id: "file:design".into(),
        title: "DESIGN_SYSTEM.md".into(),
        subtitle: "windowsTaskBar · Aurora Crystal v9".into(),
        badge: "DOSYA",
        icon: aurora_render::IconKind::Folder,
        icon_key: None,
        score: 820,
        action: UiAction::OpenLocalPath {
            path: r"C:\Users\Lenovo\Documents\windowsTaskBar\DESIGN_SYSTEM.md".into(),
            reveal_parent: false,
        },
        pin_action: None,
    });
    seeded.items.push(aurora_ui::OmniResultItem {
        id: "cmd:odak".into(),
        title: "Odak Modunu Aç / Kapat".into(),
        subtitle: "Hızlı Komut · Bildirimleri sustur (> odak)".into(),
        badge: "KOMUT",
        icon: aurora_render::IconKind::Bolt,
        icon_key: None,
        score: 790,
        action: UiAction::RunOmniCommand {
            command: "aurora:focus".into(),
        },
        pin_action: None,
    });
    omni.hovered_node = Some(aurora_render::NodeId(aurora_ui::NODE_OMNI_PIN_BASE + 1));
    omni.last_eval = seeded;

    let out_path = golden_out_dir().join("ui-omnisearch-dark-150dpi.png");
    let mut produced_frame: Option<LayoutFrame> = None;
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &out_path, |p, w, h| {
        draw_studio_backdrop(p, w, h);
        p.draw_text_role(
            "Aurora v9 Pure Native · Frosted Mica OmniSearch (Live Math Smart Card + Turkish Apps & Commands · 150% DPI)",
            RectF::new(28.0, 18.0, w - 56.0, 18.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        produced_frame = Some(render_omnisearch(
            p,
            RectF::new(0.0, 0.0, w, h),
            scale,
            1,
            101,
            &mut omni,
            &theme,
            &focus,
            &mut atlas,
            dev_gen,
            &mut text_cache,
        ));
    })?;

    let frame = produced_frame.ok_or_else(|| anyhow::anyhow!("OmniSearch frame not built"))?;
    assert!(!frame.nodes().is_empty());
    assert_eq!(frame.opaque_shells().len(), 1);
    let esc_node = frame
        .node_by_id(NODE_OMNI_ESC)
        .ok_or_else(|| anyhow::anyhow!("NODE_OMNI_ESC button missing"))?;
    assert_eq!(
        frame
            .hit_test(esc_node.bounds.center_x(), esc_node.bounds.center_y())
            .map(|n| n.id),
        Some(NODE_OMNI_ESC)
    );
    assert!(!frame.interactive_region_rects_px().is_empty());
    verify_non_blank_png(&out_path)?;
    Ok(())
}

#[test]
fn golden_ui_context_jumplist_150dpi() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let vm = build_rich_vm();
    let w_px = (1056.0 * scale).round() as u32;
    let jump_h = measure_app_context_menu_height(
        vm.app_by_key("vscode"),
        vm.active_jump_list.as_ref(),
        false,
        true,
    );
    let h_px = ((jump_h + 76.0).max(520.0) * scale).round() as u32;

    let theme = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    populate_showcase_atlas(&mut atlas, &theme);
    let dev_gen = gpu.device_generation();
    let focus = FocusManager::new();
    let nav = MenuNavigationState {
        selected_index: 1,
        ..Default::default()
    };

    let out_path = golden_out_dir().join("ui-context-jumplist-150dpi.png");
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &out_path, |p, w, h| {
        draw_studio_backdrop(p, w, h);
        p.draw_text_role(
            "Aurora v9 Pure Native · App Context + Windows Jump Lists + Icon Look Picker + System Tray & Live Menu (150% DPI)",
            RectF::new(28.0, 16.0, w - 56.0, 18.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        let mut builder = LayoutFrame::builder(1, 202, RectF::new(0.0, 0.0, w, h), scale);
        if let Some(app) = vm.app_by_key("vscode") {
            let jl_h = measure_app_context_menu_height(
                Some(app),
                vm.active_jump_list.as_ref(),
                false,
                true,
            );
            render_app_context_jumplist_menu(
                p,
                RectF::new(28.0, 48.0, APP_CONTEXT_MENU_WIDTH_DIP, jl_h),
                app,
                IconLook::LiquidGlass,
                vm.active_jump_list.as_ref(),
                None,
                None,
                &theme,
                &focus,
                &mut atlas,
                dev_gen,
                scale,
                &mut text_cache,
                &mut builder,
            );
        }
        let tray_items = vm.effective_tray_items();
        let _ = render_system_tray_popover(
            p,
            RectF::new(382.0, 48.0, 324.0, 274.0),
            &tray_items,
            IconLook::Original,
            None,
            None,
            &theme,
            &focus,
            &mut atlas,
            dev_gen,
            scale,
            &mut text_cache,
            &mut builder,
        );
        if let Some(ref menu) = vm.active_tray_menu {
            render_tray_context_menu(
                p,
                RectF::new(728.0, 48.0, 294.0, 344.0),
                menu,
                &nav,
                &theme,
                &focus,
                scale,
                &mut text_cache,
                &mut builder,
            );
        }
    })?;

    verify_non_blank_png(&out_path)?;
    Ok(())
}

#[test]
fn golden_ui_app_context_dark_light_150dpi() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let mut vm = build_rich_vm();
    if let Some(app) = vm
        .dock_apps
        .iter_mut()
        .find(|a| a.group.group_key == "vscode")
    {
        app.group.executable_path = r"C:\Windows\System32\notepad.exe".into();
        app.group.audio_pid = Some(1234);
        app.group.audio_volume = Some(68);
        app.group.audio_muted = false;
    }
    let dark = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let light = resolve_theme_by_id(
        "frosted-quartz-light",
        &WindowsSystemPalette::default(),
        None,
    );
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    populate_showcase_atlas(&mut atlas, &dark);
    populate_showcase_atlas(&mut atlas, &light);
    // Insert synthetic decoded Jump List icons for the first 3 items.
    for (slot, rgb) in [
        (0usize, [56u8, 189, 248]),
        (1, [52, 211, 153]),
        (2, [251, 146, 60]),
    ] {
        let mut px = Vec::with_capacity(24 * 24 * 4);
        for _ in 0..(24 * 24) {
            px.extend_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
        }
        if let Some(surf) = aurora_design::BgraSurface::from_premultiplied_bgra(24, 24, px) {
            let ctx = aurora_design::IconBakeContext::from_theme(&dark);
            let _ = atlas.insert_with_look(
                jump_list_icon_atlas_key(slot),
                &surf,
                IconLook::Original,
                &ctx,
            );
        }
    }
    let app = vm
        .app_by_key("vscode")
        .ok_or_else(|| anyhow::anyhow!("vscode app missing from rich VM"))?
        .clone();
    let jl = vm.active_jump_list.as_ref();
    let h_dark = measure_app_context_menu_height(Some(&app), jl, false, true);
    let h_light = measure_app_context_menu_height(Some(&app), jl, false, false);
    let w_px = ((APP_CONTEXT_MENU_WIDTH_DIP * 2.0 + 96.0) * scale).round() as u32;
    let h_px = ((h_dark.max(h_light) + 84.0) * scale).round() as u32;
    let dev_gen = gpu.device_generation();
    let focus = FocusManager::new();
    let out_path = golden_out_dir().join("ui-app-context-dark-light-150dpi.png");

    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &out_path, |p, w, h| {
        draw_studio_backdrop(p, w, h);
        let mut builder = LayoutFrame::builder(1, 203, RectF::new(0.0, 0.0, w, h), scale);
        let mut dark_state = AppContextMenuState {
            icon_look_expanded: true,
            ..Default::default()
        };
        render_app_context_menu_stateful(
            p,
            RectF::new(28.0, 48.0, APP_CONTEXT_MENU_WIDTH_DIP, h_dark),
            &app,
            IconLook::Original,
            &vm.preferences,
            jl,
            false,
            &mut dark_state,
            (Some(aurora_render::NodeId(6_704)), None),
            (&dark, &focus),
            (&mut atlas, dev_gen),
            scale,
            &mut text_cache,
            &mut builder,
        );
        let light_x = 28.0 + APP_CONTEXT_MENU_WIDTH_DIP + 40.0;
        // Clean alabaster-tinted backdrop behind light menu panel.
        p.fill_rounded_rect(
            RectF::new(
                light_x - 16.0,
                24.0,
                APP_CONTEXT_MENU_WIDTH_DIP + 32.0,
                h - 48.0,
            ),
            18.0,
            Color::from_hex("#E5E9F0"),
        );
        let mut light_state = AppContextMenuState {
            icon_look_expanded: false,
            ..Default::default()
        };
        render_app_context_menu_stateful(
            p,
            RectF::new(light_x, 48.0, APP_CONTEXT_MENU_WIDTH_DIP, h_light),
            &app,
            IconLook::Original,
            &vm.preferences,
            jl,
            false,
            &mut light_state,
            (Some(aurora_render::NodeId(6_705)), None),
            (&light, &focus),
            (&mut atlas, dev_gen),
            scale,
            &mut text_cache,
            &mut builder,
        );
    })?;
    verify_non_blank_png(&out_path)?;
    Ok(())
}

#[test]
fn golden_ui_dock_styles_showcase_150dpi() -> Result<()> {
    let gpu = GpuContext::new()?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let w_px = (1320.0 * scale).round() as u32;
    let h_px = (980.0 * scale).round() as u32;

    let mut base_vm = build_rich_vm();
    base_vm.metrics.cpu_percent = 24.0;
    base_vm.metrics.ram_percent = 56.0;
    base_vm.metrics.battery_percent = 88;
    base_vm.metrics.is_charging = true;
    base_vm.audio.master_volume_percent = 72;
    base_vm.dock_widget_slots = vec![
        aurora_ui::snapshot::DockWidgetSlotView {
            id: "dw-weather".into(),
            kind: "weather".into(),
            zone: "far-left".into(),
            width_dip: 86.0,
            variant: "default".into(),
        },
        aurora_ui::snapshot::DockWidgetSlotView {
            id: "dw-media".into(),
            kind: "media".into(),
            zone: "apps-left".into(),
            width_dip: 124.0,
            variant: "default".into(),
        },
        aurora_ui::snapshot::DockWidgetSlotView {
            id: "dw-system".into(),
            kind: "system".into(),
            zone: "apps-right".into(),
            width_dip: 92.0,
            variant: "default".into(),
        },
        aurora_ui::snapshot::DockWidgetSlotView {
            id: "dw-battery".into(),
            kind: "battery".into(),
            zone: "far-right".into(),
            width_dip: 72.0,
            variant: "default".into(),
        },
    ];
    base_vm.dock_folders = vec![aurora_ui::snapshot::DockFolderView {
        path: r"C:\Users\Demo\Downloads".into(),
        label: "İndirilenler".into(),
    }];

    let theme = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    populate_showcase_atlas(&mut atlas, &theme);
    let focus = FocusManager::new();
    let dev_gen = gpu.device_generation();

    let out_path = golden_out_dir().join("ui-dock-styles-showcase-150dpi.png");
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &out_path, |p, w, h| {
        draw_studio_backdrop(p, w, h);

        p.draw_text_role(
            "Aurora v9 Pure Native · 21 Distinct Dock Architectures, 3 Bar Layouts, Live 4-Zone Widgets & DWM Window Preview Hub (150% DPI)",
            RectF::new(28.0, 12.0, w - 56.0, 18.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        let dock_samples = [
            (
                "tahoe-glass",
                "Unified",
                "glow",
                "Tahoe Glass · Unified (1 DIP Hairline Dividers) + 4-Zone Widgets + Folder Stack",
            ),
            (
                "tri-island",
                "Split3Zone",
                "pill",
                "Tri Island · Split3Zone (3 Distinct Floating Crystal Islands)",
            ),
            (
                "leica-dial",
                "Unified",
                "line",
                "Leica Dial · Anodized Matte Chassis + Engraved Aperture Ticks + Iconic Red Dot",
            ),
            (
                "neon-monorail",
                "FullWidth",
                "glow",
                "Neon Monorail · FullWidth Edge-to-Edge Luminous Dual Plasma Rails",
            ),
            (
                "keycap-deck",
                "Unified",
                "underline",
                "Keycap Deck · 3D Beveled Mechanical Keycap Wells Around Every Icon",
            ),
            (
                "magnetic-beads",
                "Unified",
                "dot",
                "Magnetic Beads · Individual Floating Crystal Orbs on Magnetic Filament",
            ),
            (
                "origami-prism",
                "Unified",
                "pill",
                "Origami Prism · Chamfered Crystal Octagon + Geometric Fold Facets",
            ),
            (
                "braun-atelier",
                "Unified",
                "line",
                "Braun Atelier · Dieter Rams Matte Slab + Speaker Micro-Dots + Orange Indicator",
            ),
        ];
        for (i, &(arch_id, bar_layout, ind_style, caption)) in dock_samples.iter().enumerate() {
            let band_y = 36.0 + i as f32 * 82.0;
            p.draw_text_role(
                caption,
                RectF::new(32.0, band_y, w - 64.0, 14.0),
                TypeRole::Caption,
                theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            let mut vm = base_vm.clone();
            vm.preferences.shell_architecture = arch_id.into();
            vm.preferences.dock_bar_layout = bar_layout.into();
            vm.preferences.dock_indicator_style = ind_style.into();
            if i >= 2 {
                // Keep 2 concise widgets on secondary rows so every architecture's chrome shines
                vm.dock_widget_slots
                    .retain(|s| s.zone == "far-left" || s.zone == "apps-right");
            }
            let mut state = DockState::new();
            let band_vp = RectF::new(28.0, band_y + 12.0, w - 56.0, 68.0);
            if i == 0 {
                let lay = compute_dock_layout(band_vp, &vm, &state);
                if let Some(slot) = lay.app_slots.get(1) {
                    state.set_pointer(Some((slot.base_rect.center_x(), slot.base_rect.center_y())));
                    let _ = state.step_springs(0.25, false, &lay, 65);
                }
            }
            let _ = render_dock(
                p,
                band_vp,
                scale,
                (i + 1) as u64,
                300 + i as u64,
                &vm,
                &state,
                &theme,
                &focus,
                &mut atlas,
                dev_gen,
                &mut text_cache,
            );
        }

        // Section 2: Live Window Hover Preview Hub (Cards & Dendritic) + Dynamic Island + QuickWheel
        let hub_top = 702.0;
        p.draw_hairline_divider(28.0, hub_top - 8.0, w - 28.0, hub_top - 8.0, &theme, scale);
        p.draw_text_role(
            "Live Window Hover Preview Hub (DWM Thumbnail Stage + Focus/Min/Max/Close/JumpList) · 8-Slice QuickWheel · Dynamic Island & OSD",
            RectF::new(28.0, hub_top, w - 56.0, 16.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );

        let mut hub_app = base_vm.dock_apps[1].clone();
        hub_app.group.windows = vec![
            AppWindowEntry {
                hwnd: 101,
                process_id: 2001,
                process_name: "code.exe".into(),
                executable_path: r"C:\Apps\Code.exe".into(),
                title: "dock_architectures.rs — ProjectAurora".into(),
                monitor_device_id: "DISPLAY1".into(),
                is_active: true,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
            AppWindowEntry {
                hwnd: 102,
                process_id: 2001,
                process_name: "code.exe".into(),
                executable_path: r"C:\Apps\Code.exe".into(),
                title: "surfaces_render.rs — aurora-app".into(),
                monitor_device_id: "DISPLAY1".into(),
                is_active: false,
                is_minimized: false,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
            AppWindowEntry {
                hwnd: 103,
                process_id: 2001,
                process_name: "code.exe".into(),
                executable_path: r"C:\Apps\Code.exe".into(),
                title: "Terminal — cargo test".into(),
                monitor_device_id: "DISPLAY1".into(),
                is_active: false,
                is_minimized: true,
                is_top_most: false,
                needs_attention: false,
                progress_percent: None,
                aumid: None,
            },
        ];

        let hub_vp = RectF::new(28.0, hub_top + 22.0, 680.0, 224.0);
        let _ = aurora_ui::dock_hubs::render_window_hub_with_icons(
            p,
            aurora_ui::WindowHubStyle::Dendritic,
            &hub_app,
            IconLook::Original,
            &base_vm.preferences,
            (hub_vp.center_x(), hub_vp.bottom() + 14.0),
            hub_vp,
            scale,
            99,
            99,
            Some(aurora_render::NodeId(8_000)),
            &theme,
            &mut atlas,
            dev_gen,
            &mut text_cache,
        );

        // 8-Slice Radial QuickWheel beside WindowHub
        let mut qw_builder = LayoutFrame::builder(1, 500, RectF::new(0.0, 0.0, w, h), scale);
        aurora_ui::flyout_extras::render_quick_wheel_panel(
            p,
            RectF::new(730.0, hub_top + 18.0, 234.0, 234.0),
            Some(aurora_render::NodeId(7_501)),
            &theme,
            scale,
            &mut text_cache,
            &mut qw_builder,
        );

        // Right column: Dynamic Island silhouettes + Hardware OSD pills
        let right_x = 988.0;
        let right_w = w - right_x - 28.0;
        let mut isl_builder = LayoutFrame::builder(1, 501, RectF::new(0.0, 0.0, w, h), scale);
        for (idx, spec) in IslandStyleSpec::all().iter().take(3).enumerate() {
            let y = hub_top + 24.0 + idx as f32 * 44.0;
            let pill_r = RectF::new(right_x, y, right_w, 32.0);
            draw_collapsed_silhouette(p, pill_r, spec, &theme, &mut isl_builder);
            p.draw_text_role(
                spec.display_name,
                RectF::new(pill_r.x + 12.0, pill_r.y, pill_r.w - 64.0, pill_r.h),
                TypeRole::ChipPrimary,
                theme.text_primary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut text_cache,
            );
            p.draw_text_role(
                "14:28",
                RectF::new(pill_r.right() - 52.0, pill_r.y, 42.0, pill_r.h),
                TypeRole::ChipNumeric,
                theme.text_secondary,
                TextAlign::Right,
                true,
                false,
                scale,
                &mut text_cache,
            );
        }
        draw_osd_pill(
            p,
            RectF::new(right_x, hub_top + 162.0, right_w, 44.0),
            OsdKind::Volume,
            "Ana Ses",
            "74%",
            0.74,
            true,
            &theme,
            scale,
            &mut text_cache,
        );
        draw_osd_pill(
            p,
            RectF::new(right_x, hub_top + 214.0, right_w, 44.0),
            OsdKind::Brightness,
            "Parlaklık",
            "82%",
            0.82,
            true,
            &theme,
            scale,
            &mut text_cache,
        );
    })?;

    verify_non_blank_png(&out_path)?;
    Ok(())
}

#[test]
fn end_to_end_ui_invariants_focus_uia_tokens_island_omni_osd_and_glass_policy() -> Result<()> {
    // 1. FocusManager + Overlay Esc stack + FocusModalityTracker
    let mut fm = FocusManager::new();
    fm.push_overlay(OverlayLayer::OmniSearch);
    fm.push_overlay(OverlayLayer::Flyout);
    fm.push_overlay(OverlayLayer::ContextMenu);
    let empty = LayoutFrame::builder(1, 1, RectF::new(0.0, 0.0, 200.0, 80.0), 1.0).build();
    assert_eq!(
        fm.handle_key(&empty, 0x1B, false, false),
        FocusKeyOutcome::PoppedOverlay(OverlayLayer::ContextMenu)
    );
    assert_eq!(
        fm.handle_key(&empty, 0x1B, false, false),
        FocusKeyOutcome::PoppedOverlay(OverlayLayer::Flyout)
    );
    assert_eq!(
        fm.handle_key(&empty, 0x1B, false, false),
        FocusKeyOutcome::PoppedOverlay(OverlayLayer::OmniSearch)
    );

    // 2. UIA token retirement
    let (tx, rx) = crossbeam_channel::bounded(4);
    let bridge = A11yBridge::new(HWND::default(), "TestSurface", empty, tx);
    let res = bridge.dispatch_validated(
        aurora_render::NodeId(1),
        1,
        A11yCommand::Invoke {
            node_id: aurora_render::NodeId(1),
            generation_token: 1,
        },
    );
    assert_eq!(res.err().map(|e| e.code()), Some(UIA_E_ELEMENTNOTAVAILABLE));
    assert!(rx.try_recv().is_err());

    // 3. CrownState transitions & OmniSearch command isolation
    let vm = build_rich_vm();
    let mut crown = CrownState::new();
    assert_eq!(crown.resolve_view_mode(&vm), IslandViewMode::IdleAmbient);
    crown.toggle_expanded();
    assert_eq!(
        crown.resolve_view_mode(&vm),
        IslandViewMode::ExpandedControl
    );

    let mut omni = OmniSearchState::new();
    omni.open_fresh();
    omni.input.set_text("> tema oled-carbon");
    let _ = omni.evaluate(&vm, 0);
    assert_eq!(
        omni.activate_selected(),
        Some(UiAction::RunOmniCommand {
            command: "aurora:theme:oled-carbon".into()
        })
    );
    omni.set_tab(OmniTab::Commands);
    omni.input.set_text("kilit");
    let eval = omni.evaluate(&vm, 0);
    assert!(!eval.items.is_empty());
    assert!(eval
        .items
        .iter()
        .all(|i| matches!(i.action, UiAction::RunOmniCommand { .. })));

    // 4. OSD HUD all 8 kinds + StorageGlassPolicy round-trip
    let mut osd = OsdHudState::new();
    for kind in OsdKind::ALL {
        osd.trigger(&aurora_core::HardwareOsdEvent {
            kind: kind.as_str().into(),
            label: "Test".into(),
            value_text: "50%".into(),
            percent: Some(50),
            active: true,
            duration_ms: 900,
        });
        assert_eq!(osd.kind, kind);
    }

    let tmp_dir = std::env::temp_dir().join(format!("aurora_ui_int_glass_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let mut policy = StorageGlassPolicy::new(Some(tmp_dir.clone()), false, false);
    assert!(policy.begin_trial_at(Some(5001), 1_000).allows_live_glass());
    assert!(policy.poll_trial_at(Some(5001), 22_000).allows_live_glass());
    policy.mark_clean_shutdown();
    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(())
}

#[test]
fn golden_ui_omnisearch_in_row_power_confirmation_150dpi() -> Result<()> {
    let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let w_px = (920.0 * scale).round() as u32;
    let h_px = (620.0 * scale).round() as u32;

    let mut vm = build_rich_vm();
    vm.omni_commands = ShellViewModel::default_omni_commands();
    let theme = resolve_theme_by_id("aurora-glass-dark", &WindowsSystemPalette::default(), None);
    let mut text_cache = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    populate_showcase_atlas(&mut atlas, &theme);
    let dev_gen = gpu.device_generation();
    let focus = FocusManager::new();

    let mut omni = OmniSearchState::new();
    omni.open_fresh();
    omni.set_tab(OmniTab::Commands);
    omni.input.set_text("kapat");
    let eval = omni.evaluate(&vm, 1_767_268_800);
    let shutdown_idx = eval
        .items
        .iter()
        .position(|i| i.id == "cmd:aurora:power:shutdown")
        .ok_or_else(|| anyhow::anyhow!("shutdown command missing"))?;
    let row_nid = aurora_render::NodeId(4_200 + shutdown_idx as u64);

    let tmp = std::env::temp_dir().join(format!(
        "aurora_omni_inrow_baseline_{}.png",
        std::process::id()
    ));
    let mut baseline_frame = None;
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &tmp, |p, w, h| {
        baseline_frame = Some(render_omnisearch(
            p,
            RectF::new(0.0, 0.0, w, h),
            scale,
            1,
            1,
            &mut omni,
            &theme,
            &focus,
            &mut atlas,
            dev_gen,
            &mut text_cache,
        ));
    })?;
    let _ = std::fs::remove_file(&tmp);
    let base_row = baseline_frame
        .ok_or_else(|| anyhow::anyhow!("baseline frame missing"))?
        .node_by_id(row_nid)
        .ok_or_else(|| anyhow::anyhow!("shutdown row missing before arming"))?
        .bounds;

    // 1st click arms in-row confirmation on that exact row.
    assert_eq!(omni.handle_node_click(row_nid), None);
    assert!(omni.pending_confirm.is_some());

    let out_path = golden_out_dir().join("ui-omnisearch-confirm-150dpi.png");
    let mut armed_frame = None;
    render_offscreen_to_png(&gpu, w_px, h_px, dpi, &out_path, |p, w, h| {
        draw_studio_backdrop(p, w, h);
        p.draw_text_role(
            "Aurora v9 Pure Native · OmniSearch In-Row Power Confirmation (Zero Top Banner · 150% DPI)",
            RectF::new(28.0, 18.0, w - 56.0, 18.0),
            TypeRole::SectionKicker,
            theme.text_secondary,
            TextAlign::Left,
            true,
            false,
            scale,
            &mut text_cache,
        );
        armed_frame = Some(render_omnisearch(
            p,
            RectF::new(0.0, 0.0, w, h),
            scale,
            2,
            2,
            &mut omni,
            &theme,
            &focus,
            &mut atlas,
            dev_gen,
            &mut text_cache,
        ));
    })?;

    let frame = armed_frame.ok_or_else(|| anyhow::anyhow!("armed frame missing"))?;
    let row = frame
        .node_by_id(row_nid)
        .ok_or_else(|| anyhow::anyhow!("shutdown row missing when armed"))?;
    let ok = frame
        .node_by_id(NODE_OMNI_CONFIRM_OK)
        .ok_or_else(|| anyhow::anyhow!("NODE_OMNI_CONFIRM_OK missing"))?;
    let cancel = frame
        .node_by_id(NODE_OMNI_CONFIRM_CANCEL)
        .ok_or_else(|| anyhow::anyhow!("NODE_OMNI_CONFIRM_CANCEL missing"))?;

    assert!((row.bounds.y - base_row.y).abs() < 0.1);
    assert_eq!(ok.z_index, 9);
    assert_eq!(cancel.z_index, 9);
    assert!(ok.bounds.y >= row.bounds.y && ok.bounds.bottom() <= row.bounds.bottom());
    assert!(cancel.bounds.y >= row.bounds.y && cancel.bounds.bottom() <= row.bounds.bottom());
    assert!(ok.bounds.right() < cancel.bounds.x);
    assert!(ok.bounds.x - (row.bounds.x + 48.0) >= 240.0);
    assert_eq!(
        frame
            .hit_test(ok.bounds.center_x(), ok.bounds.center_y())
            .map(|n| n.id),
        Some(NODE_OMNI_CONFIRM_OK)
    );
    assert_eq!(
        frame
            .hit_test(cancel.bounds.center_x(), cancel.bounds.center_y())
            .map(|n| n.id),
        Some(NODE_OMNI_CONFIRM_CANCEL)
    );
    verify_non_blank_png(&out_path)?;
    Ok(())
}

fn build_control_center_showcase_vm(style: aurora_ui::ControlCenterStyle) -> ShellViewModel {
    let mut vm = build_rich_vm();
    vm.preferences.control_center_style = style.as_str().into();
    vm.local_ip = "192.168.1.42".into();
    vm.power_mode = "balanced".into();
    vm.quick_controls.wifi_connected = true;
    vm.quick_controls.wifi_enabled = true;
    vm.quick_controls.wifi_ssid = "Aurora-5G".into();
    vm.quick_controls.wifi_signal_percent = 92;
    vm.quick_controls.bluetooth_enabled = true;
    vm.quick_controls.focus_mode_enabled = true;
    vm.quick_controls.night_light_enabled = false;
    vm.quick_controls.keep_awake_enabled = true;
    vm.metrics.battery_present = true;
    vm.metrics.battery_percent = 84;
    vm.metrics.is_charging = true;
    vm.audio.master_volume_percent = 68;
    vm.audio.mic_volume_percent = 74;
    vm.audio.default_output_id = "out-1".into();
    vm.audio.default_output_name = "Studio Kulaklık".into();
    vm.audio.outputs = vec![
        aurora_core::AudioDeviceInfo {
            id: "out-1".into(),
            name: "Studio Kulaklık".into(),
            is_default: true,
        },
        aurora_core::AudioDeviceInfo {
            id: "out-2".into(),
            name: "Hoparlör".into(),
            is_default: false,
        },
    ];
    vm.audio.inputs = vec![aurora_core::AudioDeviceInfo {
        id: "in-1".into(),
        name: "Yaka Mikrofon".into(),
        is_default: true,
    }];
    vm.audio.app_sessions = vec![
        aurora_core::PerAppAudioSession {
            process_id: 4201,
            process_name: "spotify.exe".into(),
            display_name: "Spotify".into(),
            volume_percent: 72,
            is_muted: false,
            routed_device_id: None,
        },
        aurora_core::PerAppAudioSession {
            process_id: 4202,
            process_name: "chrome.exe".into(),
            display_name: "Google Chrome".into(),
            volume_percent: 48,
            is_muted: false,
            routed_device_id: None,
        },
        aurora_core::PerAppAudioSession {
            process_id: 4203,
            process_name: "teams.exe".into(),
            display_name: "Microsoft Teams".into(),
            volume_percent: 90,
            is_muted: true,
            routed_device_id: None,
        },
    ];
    vm.monitors_brightness = vec![aurora_core::ExternalMonitorBrightness {
        id: "mon-1".into(),
        name: "Dahili Ekran".into(),
        brightness_percent: 78,
        is_internal: true,
    }];
    vm.bluetooth_devices = vec![
        aurora_core::BluetoothBatteryDevice {
            id: "bt-1".into(),
            name: "WH-1000XM5".into(),
            battery_percent: 76,
            category: "headset".into(),
            is_low: false,
            has_battery: true,
            is_connected: true,
        },
        aurora_core::BluetoothBatteryDevice {
            id: "bt-2".into(),
            name: "MX Master 3S".into(),
            battery_percent: 62,
            category: "mouse".into(),
            is_low: false,
            has_battery: true,
            is_connected: true,
        },
    ];
    vm.notifications = vec![
        aurora_core::SystemToastNotification {
            notification_id: 1,
            app_name: "WhatsApp".into(),
            title: "Ahmet Yılmaz".into(),
            body: "Toplantı 15:00'te başlıyor, sunum hazır mı?".into(),
            arrived_at_utc: String::new(),
            primary_id: String::new(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        },
        aurora_core::SystemToastNotification {
            notification_id: 2,
            app_name: "Outlook".into(),
            title: "Haftalık Değerlendirme".into(),
            body: "Tasarım stüdyosu v9.1.2 onayı paylaşıldı.".into(),
            arrived_at_utc: String::new(),
            primary_id: String::new(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        },
        aurora_core::SystemToastNotification {
            notification_id: 3,
            app_name: "GitHub".into(),
            title: "ProjectAurora".into(),
            body: "CI iş akışı 0 uyarıyla başarıyla tamamlandı.".into(),
            arrived_at_utc: String::new(),
            primary_id: String::new(),
            handler_type: String::new(),
            launch_arguments: String::new(),
            activation_type: String::new(),
        },
    ];
    vm
}

#[test]
fn golden_control_center_five_styles_dark_and_light_150dpi() -> Result<()> {
    let gpu = GpuContext::new_warp()?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let mut atlas = IconAtlas::new();
    let mut tc = TextLayoutCache::new();
    let focus = FocusManager::new();
    let out_dir = golden_out_dir();
    std::fs::create_dir_all(&out_dir)?;

    // 1. All 5 styles side-by-side in Dark theme (`obsidian-silk`) at 150% DPI
    let dark_theme = resolve_theme_by_id("obsidian-silk", &WindowsSystemPalette::default(), None);
    let styles = aurora_ui::ControlCenterStyle::ALL;
    let canvas_w = 2130.0_f32;
    let canvas_h = 720.0_f32;
    let dark_out = out_dir.join("ui-control-center-styles-dark-150dpi.png");
    render_offscreen_to_png(
        &gpu,
        (canvas_w * scale) as u32,
        (canvas_h * scale) as u32,
        dpi,
        &dark_out,
        |p, w, _h| {
            draw_studio_backdrop(p, w, canvas_h);
            p.draw_text_role(
                "Aurora v9 Pure Native · Kontrol Merkezi ve Bildirim Merkezi — 5 Görsel Stil (Koyu · 150% DPI)",
                RectF::new(24.0, 14.0, w - 48.0, 22.0),
                TypeRole::SectionKicker,
                dark_theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            let mut x = 20.0_f32;
            for (idx, style) in styles.iter().enumerate() {
                let (pw, ph) = style.size_dip();
                let vm = build_control_center_showcase_vm(*style);
                p.draw_text_role(
                    &format!("{} · {}", idx + 1, style.label_tr()),
                    RectF::new(x + 4.0, 40.0, pw - 8.0, 18.0),
                    TypeRole::Control,
                    dark_theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    scale,
                    &mut tc,
                );
                let mut f = aurora_ui::FlyoutSurface::new();
                f.kind = aurora_ui::FlyoutKind::ControlCenter;
                f.active_bounds_dip = RectF::new(x, 62.0, pw, ph);
                let _ = f.render(
                    p,
                    RectF::new(0.0, 0.0, w, canvas_h),
                    scale,
                    1,
                    1,
                    &vm,
                    &dark_theme,
                    &focus,
                    &mut atlas,
                    1,
                    &mut tc,
                );
                x += pw + 18.0;
            }
        },
    )?;
    verify_non_blank_png(&dark_out)?;

    // 2. Porcelain Light (`solar-ceramic`): Braun Overview + Notifications Tab + Mixer Tab + Dock pill
    let light_theme = resolve_theme_by_id("solar-ceramic", &WindowsSystemPalette::default(), None);
    let lw = 1304.0_f32;
    let lh = 792.0_f32;
    let light_out = out_dir.join("ui-control-center-light-notifs-mixer-150dpi.png");
    let vm_light = build_control_center_showcase_vm(aurora_ui::ControlCenterStyle::AtelierMatte);
    render_offscreen_to_png(
        &gpu,
        (lw * scale) as u32,
        (lh * scale) as u32,
        dpi,
        &light_out,
        |p, w, h| {
            let full = RectF::new(0.0, 0.0, w, h);
            p.fill_linear_gradient_rounded(
                full,
                0.0,
                Color::from_hex("#F8EFEA"),
                Color::from_hex("#EAE0DA"),
                true,
            );
            p.draw_text_role(
                "Porselen Gün (Açık Tema) · Braun Atölye · Bildirimler Sekmesi · Sıvı Kapsül Mikser · Dock Durum Hapı",
                RectF::new(24.0, 14.0, w - 48.0, 22.0),
                TypeRole::SectionKicker,
                light_theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            let tabs = [
                (
                    aurora_ui::ControlCenterTab::Overview,
                    "Genel Görünüm (Braun Atölye)",
                ),
                (
                    aurora_ui::ControlCenterTab::Notifications,
                    "Bildirimler Sekmesi (Monogram + Filtre)",
                ),
                (
                    aurora_ui::ControlCenterTab::Mixer,
                    "Sıvı Kapsül Ses ve Ekran Mikseri",
                ),
            ];
            for (i, (tab, lbl)) in tabs.iter().enumerate() {
                let x = 22.0 + i as f32 * 424.0;
                p.draw_text_role(
                    lbl,
                    RectF::new(x + 4.0, 40.0, 400.0, 18.0),
                    TypeRole::Control,
                    light_theme.text_primary,
                    TextAlign::Left,
                    true,
                    false,
                    scale,
                    &mut tc,
                );
                let mut f = aurora_ui::FlyoutSurface::new();
                f.kind = aurora_ui::FlyoutKind::ControlCenter;
                f.active_bounds_dip = RectF::new(x, 62.0, 408.0, 630.0);
                f.control_center.active_tab = *tab;
                let _ = f.render(
                    p,
                    full,
                    scale,
                    1,
                    1,
                    &vm_light,
                    &light_theme,
                    &focus,
                    &mut atlas,
                    1,
                    &mut tc,
                );
            }
            let dock_state = DockState::new();
            let dock_vp = RectF::new(22.0, h - 76.0, w - 44.0, 66.0);
            let _ = render_dock(
                p,
                dock_vp,
                scale,
                1,
                1,
                &vm_light,
                &dock_state,
                &light_theme,
                &focus,
                &mut atlas,
                1,
                &mut tc,
            );
        },
    )?;
    verify_non_blank_png(&light_out)?;
    Ok(())
}

fn synth_album_cover(dim: u32) -> BgraSurface {
    let mut pixels = vec![0u8; (dim as usize) * (dim as usize) * 4];
    for y in 0..dim {
        let ty = y as f32 / dim as f32;
        for x in 0..dim {
            let tx = x as f32 / dim as f32;
            let dx = tx - 0.5;
            let dy = ty - 0.42;
            let ring = (dx * dx + dy * dy).sqrt();
            let mut r = 20.0 + 190.0 * tx * (1.0 - ty * 0.4);
            let mut g = 34.0 + 165.0 * (1.0 - ty * 0.7);
            let mut b = 88.0 + 145.0 * ty;
            if ring < 0.24 {
                r = 250.0;
                g = 204.0;
                b = 21.0;
            } else if ring < 0.28 {
                r = 255.0;
                g = 247.0;
                b = 237.0;
            }
            let idx = ((y as usize) * (dim as usize) + (x as usize)) * 4;
            pixels[idx] = b.clamp(0.0, 255.0).round() as u8;
            pixels[idx + 1] = g.clamp(0.0, 255.0).round() as u8;
            pixels[idx + 2] = r.clamp(0.0, 255.0).round() as u8;
            pixels[idx + 3] = 255;
        }
    }
    BgraSurface {
        width: dim,
        height: dim,
        pixels,
    }
}

#[test]
fn golden_ui_dynamic_island_light_kyoto_and_porcelain_150dpi() -> Result<()> {
    let gpu = GpuContext::new().or_else(|_| GpuContext::new_warp())?;
    let dpi = 144.0_f32;
    let scale = dpi / 96.0;
    let canvas_w = 1360.0_f32;
    let canvas_h = 468.0_f32;
    let out_path = golden_out_dir().join("ui-dynamic-island-light-150dpi.png");
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let kyoto_theme =
        resolve_theme_by_id("warm-latte-light", &WindowsSystemPalette::default(), None);
    let porcelain_theme =
        resolve_theme_by_id("solar-ceramic", &WindowsSystemPalette::default(), None);
    let mut tc = TextLayoutCache::new();
    let mut atlas = IconAtlas::new();
    let cover = synth_album_cover(128);
    let _ = atlas.insert_with_look(
        "__media_art__",
        &cover,
        IconLook::Original,
        &IconBakeContext::from_theme(&kyoto_theme),
    );
    let _ = atlas.insert_with_look(
        "__media_art__",
        &cover,
        IconLook::Original,
        &IconBakeContext::from_theme(&porcelain_theme),
    );
    let dev_gen = gpu.device_generation();
    let focus = FocusManager::new();

    let mut vm_kyoto =
        build_control_center_showcase_vm(aurora_ui::ControlCenterStyle::AtelierMatte);
    vm_kyoto.media.title = "Fenerbahçe Marşı (Live)".into();
    vm_kyoto.media.artist = "Berat Kunt".into();
    vm_kyoto.media.is_playing = true;
    vm_kyoto.media.position_secs = 72;
    vm_kyoto.media.duration_secs = 214;
    vm_kyoto.media_artwork_key = Some("__media_art__".into());
    vm_kyoto.quick_controls.wifi_enabled = true;
    vm_kyoto.quick_controls.bluetooth_enabled = true;
    vm_kyoto.quick_controls.focus_mode_enabled = false;
    vm_kyoto.quick_controls.keep_awake_enabled = false;
    vm_kyoto.audio.master_volume_percent = 89;
    vm_kyoto.audio.mic_volume_percent = 60;
    vm_kyoto.monitors_brightness = vec![aurora_core::ExternalMonitorBrightness {
        id: "mon-1".into(),
        name: "Dahili Ekran".into(),
        brightness_percent: 99,
        is_internal: true,
    }];
    vm_kyoto.audio.app_sessions = vec![
        aurora_core::PerAppAudioSession {
            process_id: 5001,
            process_name: "steamwebhelper.exe".into(),
            display_name: "Steamwebhelper".into(),
            volume_percent: 100,
            is_muted: false,
            routed_device_id: None,
        },
        aurora_core::PerAppAudioSession {
            process_id: 5002,
            process_name: "steam.exe".into(),
            display_name: "Steam".into(),
            volume_percent: 80,
            is_muted: true,
            routed_device_id: None,
        },
        aurora_core::PerAppAudioSession {
            process_id: 5003,
            process_name: "msedgewebview2.exe".into(),
            display_name: "Msedgewebview2".into(),
            volume_percent: 100,
            is_muted: false,
            routed_device_id: None,
        },
        aurora_core::PerAppAudioSession {
            process_id: 5004,
            process_name: "ms-teams.exe".into(),
            display_name: "".into(),
            volume_percent: 72,
            is_muted: false,
            routed_device_id: None,
        },
    ];

    let mut vm_porcelain = vm_kyoto.clone();
    vm_porcelain.quick_controls.focus_mode_enabled = true;
    vm_porcelain.quick_controls.keep_awake_enabled = true;

    let mut kyoto_pill = CrownState::new();
    let _ = kyoto_pill.step_springs(1.0, &vm_kyoto, true);
    let mut kyoto_crown = CrownState::new();
    kyoto_crown.set_expanded(true);
    let _ = kyoto_crown.step_springs(1.0, &vm_kyoto, true);

    let mut porcelain_pill = CrownState::new();
    let _ = porcelain_pill.step_springs(1.0, &vm_porcelain, true);
    let mut porcelain_crown = CrownState::new();
    porcelain_crown.set_expanded(true);
    porcelain_crown.set_media_stage_mode(1); // Halo mode showcasing circular real art clip
    let _ = porcelain_crown.step_springs(1.0, &vm_porcelain, true);

    let mut kyoto_frame: Option<LayoutFrame> = None;
    render_offscreen_to_png(
        &gpu,
        (canvas_w * scale).round() as u32,
        (canvas_h * scale).round() as u32,
        dpi,
        &out_path,
        |p, w, h| {
            let full = RectF::new(0.0, 0.0, w, h);
            p.fill_linear_gradient_rounded(
                full,
                0.0,
                Color::from_hex("#EDE6DC"),
                Color::from_hex("#DCE4EE"),
                false,
            );
            p.draw_text_role(
                "Kyoto Paper (warm-latte-light) · Inactive Odak/Uyanık + Real Album Art (Vinyl) + Humanized Mixer",
                RectF::new(24.0, 14.0, 640.0, 18.0),
                TypeRole::SectionKicker,
                kyoto_theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            p.draw_text_role(
                "Porselen Gün (solar-ceramic) · All 4 Active Pastel Porcelain Tiles + Real Album Art (Halo)",
                RectF::new(696.0, 14.0, 640.0, 18.0),
                TypeRole::SectionKicker,
                porcelain_theme.text_secondary,
                TextAlign::Left,
                true,
                false,
                scale,
                &mut tc,
            );
            let _ = aurora_ui::crown::render_crown_with_atlas(
                p,
                RectF::new(16.0, 36.0, 648.0, 56.0),
                scale,
                1,
                1,
                &vm_kyoto,
                &mut kyoto_pill,
                &kyoto_theme,
                &focus,
                &mut tc,
                Some((&mut atlas, dev_gen)),
            );
            kyoto_frame = Some(aurora_ui::crown::render_crown_with_atlas(
                p,
                RectF::new(16.0, 100.0, 648.0, 344.0),
                scale,
                2,
                2,
                &vm_kyoto,
                &mut kyoto_crown,
                &kyoto_theme,
                &focus,
                &mut tc,
                Some((&mut atlas, dev_gen)),
            ));
            let _ = aurora_ui::crown::render_crown_with_atlas(
                p,
                RectF::new(692.0, 36.0, 648.0, 56.0),
                scale,
                3,
                3,
                &vm_porcelain,
                &mut porcelain_pill,
                &porcelain_theme,
                &focus,
                &mut tc,
                Some((&mut atlas, dev_gen)),
            );
            let _ = aurora_ui::crown::render_crown_with_atlas(
                p,
                RectF::new(692.0, 100.0, 648.0, 344.0),
                scale,
                4,
                4,
                &vm_porcelain,
                &mut porcelain_crown,
                &porcelain_theme,
                &focus,
                &mut tc,
                Some((&mut atlas, dev_gen)),
            );
        },
    )?;

    verify_non_blank_png(&out_path)?;
    let img = image::open(&out_path)?.to_rgba8();
    let frame = kyoto_frame.ok_or_else(|| anyhow::anyhow!("Kyoto frame missing"))?;
    for (label, nid) in [("Odak", 5_112u64), ("Uyanık", 5_113u64)] {
        let node = frame
            .node_by_id(aurora_render::NodeId(nid))
            .ok_or_else(|| anyhow::anyhow!("Tile node {label} missing"))?;
        let x0 = ((node.bounds.x + 8.0) * scale).round() as u32;
        let x1 = ((node.bounds.right() - 8.0) * scale).round() as u32;
        let y0 = ((node.bounds.y + node.bounds.h * 0.55) * scale).round() as u32;
        let y1 = ((node.bounds.bottom() - 10.0) * scale).round() as u32;
        let mut sum = 0.0f64;
        let mut count = 0u64;
        for py in y0..y1 {
            for px in x0..x1 {
                let p = img.get_pixel(px, py);
                sum +=
                    0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]);
                count += 1;
            }
        }
        let avg_luma = sum / count.max(1) as f64;
        assert!(
            avg_luma > 150.0,
            "Inactive Light Mode tile {label} regressed dark! avg_luma={avg_luma:.1}"
        );
    }
    Ok(())
}
