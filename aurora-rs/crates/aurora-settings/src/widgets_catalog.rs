//! Canonical metadata catalog of all 66 native Dock/Island widgets, 23 Desktop Widgets,
//! and 6 zero-overlap Desktop Presets for the Settings Studio Widgets Gallery & Search Index.

use aurora_render::IconKind;

pub use crate::widgets_catalog_dock::DOCK_WIDGET_CATALOG;
pub use crate::widgets_catalog_variants::{
    canonical_desktop_widget_variant, canonical_dock_widget_variant,
    desktop_widget_variant_options, dock_widget_variant_options,
};

/// Category filter tabs displayed in the Widgets Gallery page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetGalleryFilter {
    All,
    Core,
    System,
    Network,
    DeveloperAi,
    Productivity,
    Media,
    Desktop19,
}

impl WidgetGalleryFilter {
    pub const ALL: [Self; 8] = [
        Self::All,
        Self::Core,
        Self::System,
        Self::Network,
        Self::DeveloperAi,
        Self::Productivity,
        Self::Media,
        Self::Desktop19,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Core => 1,
            Self::System => 2,
            Self::Network => 3,
            Self::DeveloperAi => 4,
            Self::Productivity => 5,
            Self::Media => 6,
            Self::Desktop19 => 7,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::All => "Tümü (66)",
            Self::Core => "Temel (16)",
            Self::System => "Sistem (12)",
            Self::Network => "Ağ (8)",
            Self::DeveloperAi => "Geliştirici & AI (15)",
            Self::Productivity => "Üretkenlik (10)",
            Self::Media => "Medya (5)",
            Self::Desktop19 => "Masaüstü (23)",
        }
    }
}

/// Metadata descriptor for one Dock/Island or Desktop widget displayed in Settings Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetCatalogEntry {
    pub id: &'static str,
    pub title_tr: &'static str,
    pub title_en: &'static str,
    pub category: WidgetGalleryFilter,
    pub icon: IconKind,
    pub default_enabled: bool,
    pub condition_hint: &'static str,
    pub variant_count: u8,
}

pub(crate) const fn entry(
    names: (&'static str, &'static str, &'static str),
    cat_icon: (WidgetGalleryFilter, IconKind),
    meta: (bool, &'static str, u8),
) -> WidgetCatalogEntry {
    WidgetCatalogEntry {
        id: names.0,
        title_tr: names.1,
        title_en: names.2,
        category: cat_icon.0,
        icon: cat_icon.1,
        default_enabled: meta.0,
        condition_hint: meta.1,
        variant_count: meta.2,
    }
}

use IconKind as I;
use WidgetGalleryFilter as F;

/// All 23 canonical Aurora Desktop Widget kinds (`HWND_BOTTOM` layer).
pub const DESKTOP_WIDGET_CATALOG: &[WidgetCatalogEntry] = &[
    entry(
        ("daily-brief", "Günlük Özet", "Daily Brief"),
        (F::Desktop19, I::Calendar),
        (true, "Masaüstü", 3),
    ),
    entry(
        ("clock", "Masaüstü Saati", "Desktop Clock"),
        (F::Desktop19, I::Clock),
        (true, "Masaüstü", 10),
    ),
    entry(
        ("media", "Medya Stüdyosu", "Media Studio"),
        (F::Desktop19, I::Headphones),
        (true, "Masaüstü", 5),
    ),
    entry(
        ("weather", "Atmosferik Hava", "Weather Card"),
        (F::Desktop19, I::Cloud),
        (true, "Masaüstü", 4),
    ),
    entry(
        ("battery", "Çoklu Pil Halkası", "Battery Rings"),
        (F::Desktop19, I::Battery),
        (true, "Masaüstü", 4),
    ),
    entry(
        ("system", "Kokpit Telemetri", "System Cockpit"),
        (F::Desktop19, I::Activity),
        (false, "Masaüstü", 4),
    ),
    entry(
        (
            "world-clock-desk",
            "Dünya Saatleri Stüdyo",
            "World Clock Studio",
        ),
        (F::Desktop19, I::Globe),
        (false, "Masaüstü", 4),
    ),
    entry(
        ("storage-desk", "Depolama & Diskler", "Storage & Drives"),
        (F::Desktop19, I::Folder),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("network-desk", "Ağ Hız Ölçer", "Network Speedometer"),
        (F::Desktop19, I::Wifi),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("habits-desk", "Alışkanlık & Su Takibi", "Habits & Water"),
        (F::Desktop19, I::Check),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("audio-mixer", "Ses Mikseri", "Audio Mixer"),
        (F::Desktop19, I::Sliders),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("quick-drop", "Hızlı Bırak & QR", "Quick Drop"),
        (F::Desktop19, I::Qr),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("calendar", "Takvim & Ajanda", "Calendar Agenda"),
        (F::Desktop19, I::Calendar),
        (false, "Masaüstü", 4),
    ),
    entry(
        ("notes", "Cam Not Defteri", "Glass Notes"),
        (F::Desktop19, I::Note),
        (false, "Masaüstü", 4),
    ),
    entry(
        ("todo", "Yapılacaklar", "Todo List"),
        (F::Desktop19, I::Check),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("pomodoro", "Odak Pomodoro", "Pomodoro Ring"),
        (F::Desktop19, I::Coffee),
        (false, "Masaüstü", 4),
    ),
    entry(
        ("launcher", "Hızlı Başlatıcı", "App Launcher"),
        (F::Desktop19, I::Grid),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("market", "Döviz & Kripto", "Market Cards"),
        (F::Desktop19, I::Activity),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("countdown", "Geri Sayım Kartı", "Countdown Card"),
        (F::Desktop19, I::Calendar),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("photo-frame", "Fotoğraf Çerçevesi", "Photo Frame"),
        (F::Desktop19, I::Camera),
        (false, "Masaüstü", 4),
    ),
    entry(
        ("focus-rings", "Odak Halkaları", "Focus Rings"),
        (F::Desktop19, I::Sparkles),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("local-ai", "Yerel AI Durumu", "Local AI Status"),
        (F::Desktop19, I::Bolt),
        (false, "Masaüstü", 3),
    ),
    entry(
        ("ai-quota", "Hibrit AI Kotası", "AI Quota Cards"),
        (F::Desktop19, I::Sparkles),
        (false, "Masaüstü", 4),
    ),
];

/// Six curated zero-overlap Desktop Widget layout presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopPresetSpec {
    pub id: &'static str,
    pub label_tr: &'static str,
    pub summary_tr: &'static str,
}

/// Six curated Desktop Widget surface skins exposed in `Widget Galerisi`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopWidgetSkinSpec {
    pub id: &'static str,
    pub label_tr: &'static str,
    pub subtitle_tr: &'static str,
}

pub const DESKTOP_WIDGET_SKINS: &[DesktopWidgetSkinSpec] = &[
    DesktopWidgetSkinSpec {
        id: "clear-crystal",
        label_tr: "Kristal Cam",
        subtitle_tr: "Buzlu optik cam",
    },
    DesktopWidgetSkinSpec {
        id: "liquid-glass",
        label_tr: "Sıvı Cam",
        subtitle_tr: "Parlak cam yansıma",
    },
    DesktopWidgetSkinSpec {
        id: "porcelain-matte",
        label_tr: "Porselen Mat",
        subtitle_tr: "Sıcak mat porselen",
    },
    DesktopWidgetSkinSpec {
        id: "frameless",
        label_tr: "Çerçevesiz",
        subtitle_tr: "Yüzen tipografi",
    },
    DesktopWidgetSkinSpec {
        id: "hardware-dial",
        label_tr: "Donanım Kadranı",
        subtitle_tr: "Braun mat panel",
    },
    DesktopWidgetSkinSpec {
        id: "neon-hud",
        label_tr: "Neon HUD",
        subtitle_tr: "Işıltılı kokpit",
    },
];

/// Canonicalizes a Desktop Widget skin string (including `v8.4.9` legacy aliases)
/// into one of the 6 canonical v9.0 skin IDs.
pub fn canonical_desktop_widget_skin(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "liquid-glass" | "neoglass" | "acrylic" | "liquid" => "liquid-glass",
        "porcelain-matte" | "porcelain" | "editorial" | "matte" => "porcelain-matte",
        "frameless" | "frameless-typography" | "typography" => "frameless",
        "hardware-dial" | "hardware" | "braun" | "matrix" | "dial" => "hardware-dial",
        "neon-hud" | "neon" | "hud" => "neon-hud",
        _ => "clear-crystal",
    }
}

pub const DESKTOP_PRESETS: &[DesktopPresetSpec] = &[
    DesktopPresetSpec {
        id: "atelier-showcase",
        label_tr: "Atelier Vitrin",
        summary_tr: "Özet, Saat, Pil, Hava, Medya",
    },
    DesktopPresetSpec {
        id: "minimal-focus",
        label_tr: "Minimal Odak",
        summary_tr: "Çerçevesiz Saat + Odak Halkası",
    },
    DesktopPresetSpec {
        id: "developer-cockpit",
        label_tr: "Geliştirici Kokpiti",
        summary_tr: "CPU/RAM + Yerel AI + AI Kota",
    },
    DesktopPresetSpec {
        id: "media-studio",
        label_tr: "Medya Stüdyosu",
        summary_tr: "Medya + Ses Mikseri + Fotoğraf",
    },
    DesktopPresetSpec {
        id: "productivity-desk",
        label_tr: "Üretkenlik Masası",
        summary_tr: "Takvim + Notlar + Yapılacaklar",
    },
    DesktopPresetSpec {
        id: "clean-editorial",
        label_tr: "Sade Editoryal",
        summary_tr: "Yalnızca Tipografik Saat ve Hava",
    },
];

/// Filters the catalog for the active [`WidgetGalleryFilter`] tab.
pub fn filtered_widget_entries(filter: WidgetGalleryFilter) -> Vec<&'static WidgetCatalogEntry> {
    match filter {
        WidgetGalleryFilter::All => DOCK_WIDGET_CATALOG.iter().collect(),
        WidgetGalleryFilter::Desktop19 => DESKTOP_WIDGET_CATALOG.iter().collect(),
        other => DOCK_WIDGET_CATALOG
            .iter()
            .filter(|e| e.category == other)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogs_have_65_plus_unique_dock_widgets_and_23_desktop_widgets() {
        assert_eq!(DOCK_WIDGET_CATALOG.len(), 66);
        assert!(DOCK_WIDGET_CATALOG.len() >= 65);
        assert_eq!(DESKTOP_WIDGET_CATALOG.len(), 23);
        assert_eq!(DESKTOP_PRESETS.len(), 6);

        let dock_ids: HashSet<&str> = DOCK_WIDGET_CATALOG.iter().map(|e| e.id).collect();
        assert_eq!(dock_ids.len(), DOCK_WIDGET_CATALOG.len());

        let desk_ids: HashSet<&str> = DESKTOP_WIDGET_CATALOG.iter().map(|e| e.id).collect();
        assert_eq!(desk_ids.len(), 23);
        for new_kind in [
            "world-clock-desk",
            "storage-desk",
            "network-desk",
            "habits-desk",
        ] {
            assert!(desk_ids.contains(new_kind), "missing {new_kind}");
        }
        assert_eq!(DESKTOP_WIDGET_SKINS.len(), 6);
        assert_eq!(desktop_widget_variant_options("media").len(), 5);
        assert_eq!(desktop_widget_variant_options("clock").len(), 10);
        assert_eq!(desktop_widget_variant_options("weather").len(), 4);
        assert_eq!(desktop_widget_variant_options("system").len(), 4);
        assert_eq!(canonical_desktop_widget_variant("media", "vinyl"), "vinyl");
        assert_eq!(
            canonical_desktop_widget_variant("media", "cassette"),
            "cassette"
        );
        assert_eq!(
            canonical_desktop_widget_variant("media", "artwork-hero"),
            "artwork-hero"
        );
        assert_eq!(
            canonical_desktop_widget_variant("clock", "braun-pro"),
            "analog"
        );
        assert_eq!(
            canonical_desktop_widget_variant("clock", "word"),
            "word-clock"
        );
        assert_eq!(
            canonical_desktop_widget_variant("clock", "orbital"),
            "orbital"
        );
        assert_eq!(canonical_desktop_widget_variant("system", "rings"), "rings");
        assert_eq!(
            canonical_desktop_widget_variant("system", "braun-meter"),
            "braun-meter"
        );

        assert_eq!(canonical_desktop_widget_skin("neon-hud"), "neon-hud");
        assert_eq!(canonical_desktop_widget_skin("braun"), "hardware-dial");
        assert_eq!(canonical_desktop_widget_skin("glass"), "clear-crystal");
        assert_eq!(canonical_dock_widget_variant("clock", "seconds"), "seconds");
        assert_eq!(
            canonical_dock_widget_variant("clock", "editorial-2line"),
            "default"
        );
        assert_eq!(
            canonical_dock_widget_variant("volume-slider", "pill"),
            "pill"
        );
        assert_eq!(
            canonical_dock_widget_variant("system", "sparkline"),
            "sparkline"
        );

        // 1:1 ID parity with `aurora_core::SUPPORTED_DESKTOP_WIDGET_KINDS` and `aurora_widgets::WidgetRegistry`
        let core_kinds: HashSet<&str> = aurora_core::SUPPORTED_DESKTOP_WIDGET_KINDS
            .iter()
            .copied()
            .collect();
        assert_eq!(desk_ids, core_kinds);
        let reg = aurora_widgets::WidgetRegistry::new();
        let reg_kinds: HashSet<&str> = reg
            .desktop_widget_kinds()
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(desk_ids, reg_kinds);

        // Dock Media always-visible metadata & 10 verbatim luxury styles
        let media_dock = DOCK_WIDGET_CATALOG
            .iter()
            .find(|e| e.id == "media")
            .unwrap();
        assert!(media_dock.default_enabled);
        assert_eq!(media_dock.condition_hint, "Her zaman");
        assert_eq!(media_dock.variant_count, 10);
        assert_eq!(
            dock_widget_variant_options("media"),
            &[
                ("default", "Stüdyo Kapsül"),
                ("vinyl", "Vinil Disk"),
                ("controls", "Tam Kontrollü"),
                ("waveform", "Canlı Dalga"),
                ("cassette", "Braun Kaset"),
                ("compact", "Minimal Rozet"),
                ("cd-jewel", "Kristal CD Kutusu"),
                ("beo-wheel", "B&O Kadran"),
                ("vu-analog", "Analog VU Metre"),
                ("stage-glass", "Sahne Camı"),
            ]
        );
        assert_eq!(
            desktop_widget_variant_options("clock"),
            &[
                ("default", "Editoryal"),
                ("analog", "Braun AW10"),
                ("word-clock", "Kelime Saati"),
                ("flip", "Mekanik Flip"),
                ("orbital", "Yörünge Kronograf"),
                ("swiss-railway", "İsviçre Garı (SBB)"),
                ("chronograph", "Mekanik Kronograf"),
                ("nixie-tube", "Nixie Vakum Tüpü"),
                ("dot-matrix", "LED Matris"),
                ("solar-horizon", "Güneş Ufku"),
            ]
        );

        // 1:1 variant count & verbatim sync across ALL 23 Desktop Widgets and ALL 66 Dock Widgets
        for e in DESKTOP_WIDGET_CATALOG {
            let opts = desktop_widget_variant_options(e.id);
            assert_eq!(opts, aurora_widgets::desktop_widget_variants(e.id));
            assert_eq!(
                usize::from(e.variant_count),
                opts.len(),
                "DESKTOP_WIDGET_CATALOG variant_count mismatch for {}",
                e.id
            );
            assert!(
                opts.len() >= 3,
                "expected >= 3 styles for desktop widget {}",
                e.id
            );
            for &(vid, _) in opts {
                assert_eq!(canonical_desktop_widget_variant(e.id, vid), vid);
            }
        }
        for e in DOCK_WIDGET_CATALOG {
            let opts = dock_widget_variant_options(e.id);
            assert_eq!(opts, aurora_widgets::dock_widget_variants(e.id));
            for &(vid, _) in opts {
                assert_eq!(canonical_dock_widget_variant(e.id, vid), vid);
            }
        }
    }
}
