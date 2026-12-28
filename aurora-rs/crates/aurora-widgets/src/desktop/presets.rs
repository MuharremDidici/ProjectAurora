//! Six zero-overlap Desktop Widget Canvas presets, DIP viewport clamping, and
//! deterministic collision-free card sizing (`atelier-showcase`, `minimal-focus`,
//! `developer-cockpit`, `media-studio`, `productivity-desk`, `clean-editorial`).

use aurora_core::DesktopWidgetInstance;

/// All 6 canonical Desktop Widget Canvas presets.
pub const DESKTOP_PRESET_IDS: &[&str] = &[
    "atelier-showcase",
    "minimal-focus",
    "developer-cockpit",
    "media-studio",
    "productivity-desk",
    "clean-editorial",
];

/// Metadata for a Desktop Canvas layout preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopPresetInfo {
    pub id: &'static str,
    pub title_tr: &'static str,
    pub title_en: &'static str,
}

pub fn desktop_preset_catalog() -> &'static [DesktopPresetInfo] {
    &[
        DesktopPresetInfo {
            id: "atelier-showcase",
            title_tr: "Atelier Vitrin",
            title_en: "Atelier Showcase",
        },
        DesktopPresetInfo {
            id: "minimal-focus",
            title_tr: "Minimal Odak",
            title_en: "Minimal Focus",
        },
        DesktopPresetInfo {
            id: "developer-cockpit",
            title_tr: "Geliştirici Kokpit",
            title_en: "Developer Cockpit",
        },
        DesktopPresetInfo {
            id: "media-studio",
            title_tr: "Medya Stüdyosu",
            title_en: "Media Studio",
        },
        DesktopPresetInfo {
            id: "productivity-desk",
            title_tr: "Üretkenlik Masası",
            title_en: "Productivity Desk",
        },
        DesktopPresetInfo {
            id: "clean-editorial",
            title_tr: "Temiz Editoryal",
            title_en: "Clean Editorial",
        },
    ]
}

/// Estimates deterministic DIP `(width, height)` for a desktop widget instance.
pub fn estimate_card_size_dip(w: &DesktopWidgetInstance) -> (f32, f32) {
    let sz = w.size.trim().to_ascii_uppercase();
    let var = w.variant.trim().to_ascii_lowercase();

    if w.kind == "media" {
        return match var.as_str() {
            "artwork-hero" | "poster" => match sz.as_str() {
                "S" => (296.0, 148.0),
                "L" => (416.0, 196.0),
                _ => (356.0, 168.0),
            },
            "vinyl" | "cassette" => match sz.as_str() {
                "S" => (316.0, 134.0),
                "L" => (424.0, 174.0),
                _ => (368.0, 152.0),
            },
            "minimal-wave" | "minimal" | "waveform" => match sz.as_str() {
                "S" => (304.0, 118.0),
                "L" => (416.0, 148.0),
                _ => (364.0, 132.0),
            },
            _ => match sz.as_str() {
                "S" => (320.0, 118.0),
                "L" => (430.0, 146.0),
                _ => (368.0, 132.0),
            },
        };
    }

    let width = match w.kind.as_str() {
        "daily-brief" | "world-clock-desk" => match sz.as_str() {
            "S" => 296.0,
            "L" => 420.0,
            _ => 364.0,
        },
        _ => match sz.as_str() {
            "S" => 248.0,
            "L" => 396.0,
            _ => 348.0,
        },
    };

    let base_h: f32 = match sz.as_str() {
        "S" => 136.0,
        "L" => 228.0,
        _ => 172.0,
    };

    let extra_h: f32 = match w.kind.as_str() {
        "ai-quota" | "calendar" | "audio-mixer" => 28.0,
        "system" | "todo" | "focus-rings" | "weather" => 18.0,
        "network-desk" | "storage-desk" | "habits-desk" => 10.0,
        "world-clock-desk" => 4.0,
        "clock"
            if w.skin == "frameless" && matches!(var.as_str(), "default" | "editorial-hero") =>
        {
            -14.0
        }
        _ => 0.0,
    };
    (width, (base_h + extra_h).max(108.0))
}

/// Clamps every desktop widget cleanly inside `(viewport_w_dip, viewport_h_dip)` with 12 DIP margin.
pub fn clamp_widgets_to_viewport(
    widgets: &mut [DesktopWidgetInstance],
    viewport_w_dip: i32,
    viewport_h_dip: i32,
) {
    let max_w = viewport_w_dip.max(640);
    let max_h = viewport_h_dip.max(480);
    for w in widgets {
        w.normalize();
        let (cw_f, ch_f) = estimate_card_size_dip(w);
        let cw = cw_f.round() as i32;
        let ch = ch_f.round() as i32;
        if w.x >= 0 {
            w.x = w.x.clamp(12, (max_w - cw - 12).max(12));
        } else {
            w.x = w.x.clamp(-(max_w - 12), -(cw + 12).min(max_w - 12));
        }
        w.y = w.y.clamp(12, (max_h - ch - 12).max(12));
    }
}

/// Resolves any bounding-box overlaps so every preset is strictly zero-overlap.
pub fn resolve_zero_overlap(
    widgets: &mut [DesktopWidgetInstance],
    viewport_w_dip: i32,
    viewport_h_dip: i32,
) {
    const GAP: i32 = 16;
    let vw = viewport_w_dip.max(800);
    let vh = viewport_h_dip.max(600);
    let mut placed: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(widgets.len());

    for w in widgets.iter_mut() {
        w.normalize();
        let (cw_f, ch_f) = estimate_card_size_dip(w);
        let cw = cw_f.round() as i32;
        let ch = ch_f.round() as i32;
        let mut left = if w.x < 0 { vw + w.x } else { w.x };
        left = left.clamp(12, (vw - cw - 12).max(12));
        let mut top = w.y.clamp(12, (vh - ch - 12).max(12));

        for _ in 0..48 {
            let hit = placed.iter().find(|&&(px, py, pw, ph)| {
                left < px + pw + GAP
                    && left + cw + GAP > px
                    && top < py + ph + GAP
                    && top + ch + GAP > py
            });
            let Some(&(_px, py, _pw, ph)) = hit else {
                break;
            };
            let next_top = py + ph + GAP;
            if next_top + ch + 12 <= vh {
                top = next_top;
            } else {
                top = 36;
                left = (left - cw - GAP).max(12);
            }
        }

        w.x = if left >= vw / 2 { left - vw } else { left };
        w.y = top;
        placed.push((left, top, cw, ch));
    }
}

/// Finds the first free non-overlapping desktop grid slot for `new_widget` inside
/// `(viewport_w_dip, viewport_h_dip)` while **NEVER moving any widget in `existing`**.
///
/// Scans columns across the real viewport with a `16 DIP` gap (preferring right-side desktop
/// columns first, then stepping cleanly across the entire work area), falls back to a tight
/// scan, and if the screen is 100% full cascades cleanly without ever piling up at `(12, 36)`.
pub fn place_new_desktop_widget_without_moving_existing(
    existing: &[DesktopWidgetInstance],
    new_widget: &mut DesktopWidgetInstance,
    viewport_w_dip: i32,
    viewport_h_dip: i32,
) {
    const MARGIN_X: i32 = 16;
    const TOP_MARGIN: i32 = 36;
    const BOTTOM_MARGIN: i32 = 16;
    const GAP: i32 = 16;
    const GRID: i32 = 16;

    new_widget.normalize();
    let vw = viewport_w_dip.max(640);
    let vh = viewport_h_dip.max(480);

    let (nw_f, nh_f) = estimate_card_size_dip(new_widget);
    let nw = nw_f.round() as i32;
    let nh = nh_f.round() as i32;
    let max_x = (vw - nw - MARGIN_X).max(12);
    let max_y = (vh - nh - BOTTOM_MARGIN).max(TOP_MARGIN);

    let occupied: Vec<(i32, i32, i32, i32)> = existing
        .iter()
        .map(|w| {
            let (cw_f, ch_f) = estimate_card_size_dip(w);
            let cw = cw_f.round() as i32;
            let ch = ch_f.round() as i32;
            let left = (if w.x < 0 { vw + w.x } else { w.x }).clamp(12, (vw - cw - 12).max(12));
            let top = w.y.clamp(12, (vh - ch - 12).max(12));
            (left, top, cw, ch)
        })
        .collect();

    // Build ordered column candidates: right-edge atelier columns first, then left edge.
    let mut cols: Vec<i32> = Vec::new();
    let mut cx = max_x;
    while cx >= 12 {
        cols.push(cx);
        let next = cx - (nw + GAP);
        if next < 12 {
            break;
        }
        cx = next;
    }
    if !cols.contains(&16) && 16 <= max_x {
        cols.push(16);
    }

    let try_find_slot = |col_list: &[i32], gap: i32| -> Option<(i32, i32)> {
        for &col_x in col_list {
            let mut y = TOP_MARGIN;
            for _ in 0..96 {
                if y > max_y {
                    break;
                }
                let blocker = occupied.iter().find(|&&(px, py, pw, ph)| {
                    col_x < px + pw + gap
                        && col_x + nw + gap > px
                        && y < py + ph + gap
                        && y + nh + gap > py
                });
                let Some(&(_px, py, _pw, ph)) = blocker else {
                    return Some((col_x, y));
                };
                let raw_next = py + ph + gap;
                let snapped = ((raw_next + GRID - 1) / GRID) * GRID;
                y = snapped.max(y + GRID);
            }
        }
        None
    };

    // Pass 1: clean coarse atelier columns with full 16 DIP gap.
    let found = try_find_slot(&cols, GAP)
        .or_else(|| {
            // Pass 2: fine horizontal sweep across the entire viewport with 16 DIP gap.
            let mut fine_cols = Vec::new();
            let mut x = max_x;
            while x >= 12 {
                fine_cols.push(x);
                x -= 32;
            }
            try_find_slot(&fine_cols, GAP)
        })
        .or_else(|| {
            // Pass 3: tightly packed screen retry with 4 DIP gap.
            let mut fine_cols = Vec::new();
            let mut x = max_x;
            while x >= 12 {
                fine_cols.push(x);
                x -= 32;
            }
            try_find_slot(&fine_cols, 4)
        });

    let (left, top) = found.unwrap_or_else(|| {
        // Deterministic cascade when every pixel on screen is already occupied (never piles at 12,36).
        let idx = existing.len() as i32;
        let span_x = (max_x - 24).max(1);
        let span_y = (max_y - TOP_MARGIN).max(1);
        let cx = 24 + ((idx.saturating_mul(48)) % span_x);
        let cy = TOP_MARGIN + ((idx.saturating_mul(40)) % span_y);
        (cx.clamp(12, max_x), cy.clamp(TOP_MARGIN, max_y))
    });

    new_widget.x = if left >= vw / 2 { left - vw } else { left };
    new_widget.y = top;
}

fn mk_preset_widget(
    idx: usize,
    kind: &str,
    variant: &str,
    skin: &str,
    size: &str,
    x: i32,
    y: i32,
) -> DesktopWidgetInstance {
    let mut w = DesktopWidgetInstance {
        id: format!("w-p-{kind}-{idx}"),
        kind: kind.into(),
        variant: variant.into(),
        skin: skin.into(),
        size: size.into(),
        x,
        y,
        opacity: None,
        accent_hex: None,
        pinned_top: false,
        note_text: (kind == "notes")
            .then(|| "Bugünkü odak notları: Aurora v9.0 GPU mimarisi.".into()),
        photo_path: None,
        countdown_title: (kind == "countdown").then(|| "v9.0 Lansman".into()),
        countdown_date: (kind == "countdown").then(|| "2027-01-15".into()),
    };
    w.normalize();
    w
}

/// Builds one of the 6 curated zero-overlap desktop presets (supporting legacy alias names too).
pub fn build_desktop_preset(
    preset_id: &str,
    viewport_w_dip: i32,
    viewport_h_dip: i32,
) -> Vec<DesktopWidgetInstance> {
    let key = preset_id.trim().to_ascii_lowercase();
    let mut list = match key.as_str() {
        "atelier-showcase" => vec![
            mk_preset_widget(0, "clock", "default", "frameless", "M", -376, 32),
            mk_preset_widget(1, "daily-brief", "brief", "glass", "M", -760, 32),
            mk_preset_widget(2, "battery", "default", "glass", "M", -376, 206),
            mk_preset_widget(3, "weather", "default", "neoglass", "M", -760, 224),
            mk_preset_widget(4, "system", "default", "braun", "M", -376, 400),
            mk_preset_widget(5, "media", "default", "neoglass", "M", -768, 434),
            mk_preset_widget(6, "calendar", "today", "glass", "M", -760, 586),
            mk_preset_widget(7, "focus-rings", "default", "glass", "M", -376, 610),
            mk_preset_widget(8, "ai-quota", "default", "braun", "M", -1140, 32),
        ],
        "minimal-focus" | "minimal-studio" => vec![
            mk_preset_widget(0, "clock", "word-clock", "frameless", "M", -376, 40),
            mk_preset_widget(1, "daily-brief", "brief", "glass", "M", -376, 212),
            mk_preset_widget(2, "pomodoro", "default", "glass", "M", -376, 404),
        ],
        "developer-cockpit" | "dev-cockpit" => vec![
            mk_preset_widget(0, "world-clock-desk", "default", "braun", "M", -376, 36),
            mk_preset_widget(1, "system", "default", "braun", "M", -376, 228),
            mk_preset_widget(2, "storage-desk", "default", "braun", "M", -376, 436),
            mk_preset_widget(3, "ai-quota", "default", "braun", "M", -760, 36),
            mk_preset_widget(4, "network-desk", "default", "braun", "M", -760, 256),
        ],
        "media-studio" | "media-lounge" => vec![
            mk_preset_widget(0, "media", "default", "neoglass", "M", -400, 36),
            mk_preset_widget(1, "audio-mixer", "mixer", "glass", "M", -400, 190),
            mk_preset_widget(2, "battery", "default", "glass", "M", -780, 36),
            mk_preset_widget(3, "photo-frame", "polaroid", "editorial", "M", -780, 230),
        ],
        "productivity-desk" | "productivity" => vec![
            mk_preset_widget(0, "daily-brief", "brief", "neoglass", "M", -376, 36),
            mk_preset_widget(1, "calendar", "today", "glass", "M", -376, 228),
            mk_preset_widget(2, "habits-desk", "default", "glass", "M", -376, 444),
            mk_preset_widget(3, "todo", "list", "glass", "M", -760, 36),
            mk_preset_widget(4, "notes", "glass", "editorial", "M", -760, 244),
            mk_preset_widget(5, "countdown", "card", "glass", "M", -760, 438),
        ],
        "clean-editorial" | "clean" => vec![
            mk_preset_widget(0, "clock", "default", "frameless", "M", -376, 44),
            mk_preset_widget(1, "weather", "compact", "editorial", "S", -376, 218),
        ],
        _ => vec![
            mk_preset_widget(0, "clock", "default", "frameless", "M", -376, 40),
            mk_preset_widget(1, "media", "default", "neoglass", "M", -376, 214),
        ],
    };
    resolve_zero_overlap(&mut list, viewport_w_dip, viewport_h_dip);
    clamp_widgets_to_viewport(&mut list, viewport_w_dip, viewport_h_dip);
    list
}
