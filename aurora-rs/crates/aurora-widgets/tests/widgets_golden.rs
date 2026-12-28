use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use anyhow::Result;
use aurora_core::DesktopWidgetInstance;
use aurora_design::resolve_default_theme;
use aurora_render::{GpuContext, TextLayoutCache};
use aurora_widgets::{
    build_desktop_preset, format_turkish_word_clock, generate_widget_golden_showcases,
    is_safe_local_json_path, is_safe_loopback_http_url, render_safe_template, CustomWidgetError,
    CustomWidgetManifest, DesktopCanvas, DesktopWidgetSkin, ShrinkPriority, VisibilityCondition,
    WidgetCycleGroup, WidgetDataSnapshot, WidgetDemand, WidgetRegistry, DESKTOP_PRESET_IDS,
};

fn golden_output_dir() -> PathBuf {
    if let Some(env_dir) = std::env::var_os("AURORA_GOLDEN_DIR") {
        let p = PathBuf::from(env_dir);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .unwrap_or(&manifest)
        .join(".reports")
        .join("golden")
}

#[test]
fn registry_contains_at_least_65_unique_dock_widgets_and_23_desktop_widgets() {
    let reg = WidgetRegistry::new();
    assert!(
        reg.dock_widget_count() >= 65,
        "expected >= 65 Dock/Island widgets, got {}",
        reg.dock_widget_count()
    );
    assert_eq!(reg.desktop_widget_count(), 23);

    // Every registered ID is unique and carries non-empty Turkish + English metadata.
    let mut seen_dock = HashSet::new();
    for id in reg.dock_widget_ids() {
        assert!(seen_dock.insert(id.clone()), "duplicate dock widget: {id}");
        let w = reg.dock_widget(id);
        assert!(w.is_some());
        if let Some(widget) = w {
            let m = widget.meta();
            assert!(!m.title_tr.is_empty() && !m.title_en.is_empty());
            assert!(!m.variants.is_empty());
        }
    }

    // All 9 dedicated AI provider widgets must exist.
    for ai_id in [
        "ai-claude",
        "ai-codex",
        "ai-gemini",
        "ai-copilot",
        "ai-opencode",
        "ai-cursor",
        "ai-deepseek",
        "ai-openai",
        "ai-anthropic",
    ] {
        assert!(
            reg.dock_widget(ai_id).is_some(),
            "missing dedicated AI provider chip: {ai_id}"
        );
    }

    // All 23 desktop widget kinds must exist.
    for dk in [
        "daily-brief",
        "clock",
        "media",
        "weather",
        "battery",
        "system",
        "audio-mixer",
        "quick-drop",
        "calendar",
        "notes",
        "todo",
        "pomodoro",
        "launcher",
        "market",
        "countdown",
        "photo-frame",
        "focus-rings",
        "local-ai",
        "ai-quota",
        "world-clock-desk",
        "storage-desk",
        "network-desk",
        "habits-desk",
    ] {
        assert!(
            reg.desktop_widget(dk).is_some(),
            "missing desktop widget kind: {dk}"
        );
    }

    assert_eq!(format_turkish_word_clock(14, 30), "On Dört Buçuk");
    assert_eq!(format_turkish_word_clock(9, 15), "Dokuz Çeyrek");
    assert_eq!(format_turkish_word_clock(14, 28), "On Dört Yirmi Sekiz");
    assert_eq!(format_turkish_word_clock(8, 5), "Sekiz Beş");
    assert_eq!(format_turkish_word_clock(0, 0), "Saat Gece Yarısı");
}

#[test]
fn widget_demand_union_and_display_sleep_gating() {
    let reg = WidgetRegistry::new();
    let d_active =
        reg.compute_active_demand(&["clock", "weather", "ai-claude"], &["system"], false, true);
    assert!(d_active.is_display_awake());
    assert!(d_active.contains(WidgetDemand::CLOCK_SECONDS));
    assert!(d_active.contains(WidgetDemand::WEATHER));
    assert!(d_active.contains(WidgetDemand::AI_QUOTA));
    assert!(d_active.contains(WidgetDemand::SYSTEM_METRICS));
    assert!(!d_active.contains(WidgetDemand::MARKET));

    // When desktop is occluded, desktop-only widget demands drop cleanly.
    let d_occluded = reg.compute_active_demand(&["clock"], &["system", "market"], true, true);
    assert!(d_occluded.contains(WidgetDemand::CLOCK_SECONDS));
    assert!(!d_occluded.contains(WidgetDemand::SYSTEM_METRICS));
    assert!(!d_occluded.contains(WidgetDemand::MARKET));

    // When display sleeps, effective demand collapses to NONE.
    let d_asleep = reg.compute_active_demand(&["weather", "media"], &["battery"], false, false);
    assert!(!d_asleep.is_display_awake());
    assert_eq!(d_asleep.effective(), WidgetDemand::NONE);

    // Win32 DataDemand bit projection preserves bits 0..=11 and promotes GPU/LocalAI.
    let gpu_bits =
        (WidgetDemand::GPU_TELEMETRY | WidgetDemand::DISPLAY_AWAKE).to_win32_demand_bits();
    assert_ne!(gpu_bits & WidgetDemand::SYSTEM_METRICS.bits(), 0);
    assert_ne!(gpu_bits & WidgetDemand::DISPLAY_AWAKE.bits(), 0);
}

#[test]
fn visibility_conditions_and_shrink_priority_overflow() {
    let mut data = WidgetDataSnapshot::sample_showcase();
    data.metrics.battery_percent = 25;
    data.minute_of_day = 23 * 60 + 15; // 23:15

    assert!(VisibilityCondition::Always.evaluate(&data));
    assert!(VisibilityCondition::BatteryBelow(30).evaluate(&data));
    assert!(!VisibilityCondition::BatteryBelow(20).evaluate(&data));
    assert!(VisibilityCondition::MediaPlaying.evaluate(&data));
    assert!(!VisibilityCondition::MicActive.evaluate(&data));
    assert!(VisibilityCondition::NetworkActive.evaluate(&data));
    assert!(VisibilityCondition::VpnActive.evaluate(&data));
    assert!(VisibilityCondition::AiQuotaBelow(70).evaluate(&data));
    assert!(!VisibilityCondition::AiQuotaBelow(50).evaluate(&data));

    // Overnight time window (22:00..06:00) evaluates cleanly across midnight.
    let night = VisibilityCondition::TimeWindow {
        start_min: 22 * 60,
        end_min: 6 * 60,
    };
    assert!(night.evaluate(&data));
    data.minute_of_day = 12 * 60;
    assert!(!night.evaluate(&data));

    // ShrinkPriority overflow never drops `Never` widgets (clock, mic-privacy).
    let reg = WidgetRegistry::new();
    let allocated = reg.allocate_dock_strip(
        &["clock", "mic-privacy", "weather", "market", "clipboard"],
        260.0,
        6.0,
    );
    let kept_ids: Vec<&str> = allocated.iter().map(|s| s.widget_id.as_str()).collect();
    assert!(kept_ids.contains(&"clock"));
    assert!(kept_ids.contains(&"mic-privacy"));
    assert!(allocated
        .iter()
        .filter(|s| s.priority == ShrinkPriority::Never)
        .all(|s| !s.compact));
}

#[test]
fn widget_cycle_group_handles_timer_wheel_and_page_keys() {
    let mut group = WidgetCycleGroup::new(
        "slot-telemetry",
        vec!["weather".into(), "system".into(), "ai-claude".into()],
        10,
    );
    assert_eq!(group.active_widget_id(), Some("weather"));

    // Mouse wheel forward & backward
    assert_eq!(group.cycle_wheel(1), Some("system"));
    assert_eq!(group.cycle_wheel(-1), Some("weather"));

    // PageDown / PageUp wrapping
    assert_eq!(group.handle_page_key(true), Some("ai-claude"));
    assert_eq!(group.handle_page_key(false), Some("weather"));

    // Timer rotation
    assert!(!group.tick(4.5));
    assert!(group.tick(6.0));
    assert_eq!(group.active_widget_id(), Some("system"));

    // Visibility-aware resolution skips hidden members cleanly.
    let reg = WidgetRegistry::new();
    let mut data = WidgetDataSnapshot::sample_showcase();
    data.vpn.connected = false;
    let g2 = WidgetCycleGroup::new(
        "slot-net",
        vec!["vpn-status".into(), "wifi-signal".into()],
        0,
    );
    let overrides = HashMap::new();
    assert_eq!(
        g2.active_visible_widget_id(&reg, &overrides, &data),
        Some("wifi-signal")
    );
}

#[test]
fn desktop_canvas_presets_snap_clamp_undo_redo_and_click_through() -> Result<()> {
    // All 6 presets build with strictly zero bounding-box overlap.
    for preset_id in DESKTOP_PRESET_IDS {
        let widgets = build_desktop_preset(preset_id, 1920, 1080);
        let mut c = DesktopCanvas::new(1920.0, 1080.0);
        c.widgets = widgets;
        let rects: Vec<_> = c.widgets.iter().map(|w| c.resolve_widget_rect(w)).collect();
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects[i].intersects(rects[j]),
                    "preset {preset_id} overlap between widget {i} and {j}: {:?} vs {:?}",
                    rects[i],
                    rects[j]
                );
            }
        }
    }

    let mut canvas = DesktopCanvas::with_preset("minimal-focus", 1920.0, 1080.0);
    assert!(!canvas.should_pause_animations());
    canvas.set_occluded(true);
    assert!(canvas.should_pause_animations());
    canvas.set_occluded(false);

    // Snap-to-grid + viewport clamping + Undo/Redo
    let first_id = canvas.widgets[0].id.clone();
    let orig_y = canvas.widgets[0].y;
    assert!(canvas.move_widget(&first_id, 55, 9999));
    assert_eq!(canvas.widgets[0].x % 16, 0);
    assert!(canvas.widgets[0].y <= 1080);
    assert!(canvas.can_undo());
    assert!(canvas.undo());
    assert_eq!(canvas.widgets[0].y, orig_y);
    assert!(canvas.can_redo());
    assert!(canvas.redo());

    assert!(canvas.set_widget_skin(&first_id, DesktopWidgetSkin::HardwareDial));
    assert_eq!(canvas.widgets[0].skin, "hardware-dial");

    // Click-through LayoutFrame exports ONLY widget rects (empty desktop stays transparent).
    let gpu = GpuContext::new()?;
    let reg = WidgetRegistry::new();
    let theme = resolve_default_theme();
    let data = WidgetDataSnapshot::sample_showcase();
    let mut tc = TextLayoutCache::new();
    let mut frame_holder = None;
    let _img = aurora_render::render_offscreen_rgba(&gpu, 960, 540, 96.0, |p, _, _| {
        let mut small_canvas = DesktopCanvas::new(960.0, 540.0);
        small_canvas.widgets = vec![DesktopWidgetInstance {
            id: "w-one".into(),
            kind: "clock".into(),
            variant: "editorial-hero".into(),
            skin: "frameless".into(),
            size: "M".into(),
            x: 24,
            y: 24,
            opacity: None,
            accent_hex: None,
            pinned_top: false,
            note_text: None,
            photo_path: None,
            countdown_title: None,
            countdown_date: None,
        }];
        frame_holder = Some(small_canvas.paint(p, &mut tc, &reg, &theme, 1.0, &data, 1, 7, true));
    })?;

    if let Some(frame) = frame_holder {
        assert_eq!(frame.opaque_shells().len(), 1);
        assert!(frame.hit_test(60.0, 60.0).is_some());
        assert!(
            frame.hit_test(800.0, 460.0).is_none(),
            "empty desktop coordinate must stay 100% click-through"
        );
    }
    Ok(())
}

#[test]
fn custom_widget_sdk_sanitizes_templates_and_rejects_unsafe_sources() {
    let valid_json = r#"{
        "id": "custom-build-status",
        "titleTr": "Derleme Nabzı",
        "titleEn": "Build Pulse",
        "icon": "bolt",
        "primaryRole": "chip-numeric",
        "accentToken": "state-success",
        "primaryTemplate": "{{service}}: {{latency}}ms",
        "secondaryTemplate": "durum {{ok}}",
        "dataSource": {
            "kind": "static",
            "payload": { "service": "API", "latency": 14, "ok": true }
        }
    }"#;
    let parsed = CustomWidgetManifest::parse_and_sanitize(valid_json);
    assert!(parsed.is_ok(), "valid manifest failed: {parsed:?}");
    if let Ok(m) = parsed {
        let mut reg = WidgetRegistry::new();
        let before = reg.dock_widget_count();
        let id = reg.register_custom_widget(m.clone());
        assert_eq!(id, "custom-build-status");
        assert_eq!(reg.dock_widget_count(), before + 1);
        if let aurora_widgets::CustomDataSource::Static { payload } = &m.data_source {
            assert_eq!(
                render_safe_template(&m.primary_template, payload),
                "API: 14ms"
            );
        }
    }

    // Loopback HTTP allowlist strictly rejects remote URLs, credentials, and non-HTTP schemes.
    assert!(is_safe_loopback_http_url(
        "http://127.0.0.1:8080/status.json"
    ));
    assert!(is_safe_loopback_http_url("http://localhost:11434/api/tags"));
    assert!(is_safe_loopback_http_url("http://[::1]:3000/metrics"));
    assert!(!is_safe_loopback_http_url("https://evil.example.com/steal"));
    assert!(!is_safe_loopback_http_url("http://127.0.0.1@evil.com/x"));
    assert!(!is_safe_loopback_http_url("javascript:alert(1)"));
    assert!(!is_safe_loopback_http_url("http://127.0.0.1:80/privileged"));

    // Local JSON path allowlist rejects UNC, traversal, non-JSON, and Windows dirs.
    assert!(is_safe_local_json_path(r"C:\Users\Demo\widget.json"));
    assert!(!is_safe_local_json_path(r"\\server\share\widget.json"));
    assert!(!is_safe_local_json_path(r"C:\Users\Demo\..\secret.json"));
    assert!(!is_safe_local_json_path(r"C:\Windows\System32\config.json"));
    assert!(!is_safe_local_json_path(r"C:\Users\Demo\script.ps1"));

    // Reject script injection in template.
    let xss = r#"{
        "id": "bad-xss",
        "titleTr": "Bad",
        "titleEn": "Bad",
        "primaryTemplate": "<script>alert(1)</script>",
        "dataSource": { "kind": "static", "payload": {} }
    }"#;
    assert!(matches!(
        CustomWidgetManifest::parse_and_sanitize(xss),
        Err(CustomWidgetError::UnsafeContent(_))
    ));

    // Reject oversized manifest.
    let huge = " ".repeat(20_000);
    assert!(matches!(
        CustomWidgetManifest::parse_and_sanitize(&huge),
        Err(CustomWidgetError::ManifestTooLarge(_))
    ));
}

#[test]
fn headless_golden_65_widgets_and_desktop_atelier_showcases() -> Result<()> {
    let out_dir = golden_output_dir();
    let files = generate_widget_golden_showcases(&out_dir)?;
    assert_eq!(files.len(), 6);

    let expected = [
        ("widgets-65-catalog-150dpi.png", (2520u32, 1152u32)),
        ("desktop-widgets-atelier-150dpi.png", (2520u32, 1638u32)),
        ("media-styles-showcase-150dpi.png", (2520u32, 1824u32)),
        ("dock-media-styles-150dpi.png", (2520u32, 1890u32)),
        ("desktop-styles-gallery-150dpi.png", (2520u32, 2160u32)),
        ("desktop-clocks-horology-150dpi.png", (2520u32, 1710u32)),
    ];
    for (path, (name, (ew, eh))) in files.iter().zip(expected.iter()) {
        assert!(path.exists(), "missing golden PNG: {}", path.display());
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some(*name));
        let img = image::open(path)?.to_rgba8();
        assert_eq!(img.dimensions(), (*ew, *eh));
        let non_empty = img
            .pixels()
            .filter(|px| px[3] > 200 && (px[0] > 32 || px[1] > 32 || px[2] > 32))
            .count();
        assert!(
            non_empty > ((ew * eh) as usize / 6),
            "golden PNG {} has too few lit pixels ({non_empty})",
            path.display()
        );
    }
    Ok(())
}
