//! Selectable visual variants & width estimators for Pure Native Dock Widgets (Bug #6).
//!
//! Exports canonical `(variant_id, plain_turkish_label)` pairs via [`dock_widget_variants`],
//! backward-compatible normalization via [`normalize_dock_widget_variant`], and per-variant
//! DIP width estimation via [`preferred_dock_widget_width_dip_variant`].

use crate::data::WidgetDataSnapshot;
use crate::dock_slot_render::{canonical_dock_widget_kind, shared_registry};

const VARIANTS_SLIDER: &[(&str, &str)] = &[
    ("default", "Sürgülü Çubuk"),
    ("compact", "Kompakt %"),
    ("pill", "Dolgulu Hap"),
];

const VARIANTS_CLOCK: &[(&str, &str)] = &[
    ("default", "Saat + Tarih"),
    ("seconds", "Saniyeli"),
    ("minimal", "Yalnız Saat"),
    ("large", "Büyük Tipografi"),
];

const VARIANTS_MEDIA: &[(&str, &str)] = &[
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
];

const VARIANTS_SYSTEM: &[(&str, &str)] = &[
    ("default", "CPU + RAM"),
    ("sparkline", "Grafikli"),
    ("compact", "Kompakt CPU"),
];

const VARIANTS_BATTERY: &[(&str, &str)] = &[
    ("default", "Halka + BT"),
    ("compact", "Kompakt %"),
    ("bar", "Yatay Çubuk"),
];

const VARIANTS_WEATHER: &[(&str, &str)] = &[("default", "Şehir + Derece"), ("compact", "Kompakt")];

const VARIANTS_MIC_PRIVACY: &[(&str, &str)] =
    &[("default", "Durum + Etiket"), ("compact", "Kompakt LED")];

const VARIANTS_QUICK_TOOLS: &[(&str, &str)] =
    &[("default", "3 Hızlı Araç"), ("compact", "Kompakt")];

const VARIANTS_AI: &[(&str, &str)] = &[("default", "Çubuk + %"), ("compact", "Logo + %")];

const VARIANTS_FALLBACK: &[(&str, &str)] = &[("default", "Standart"), ("compact", "Kompakt")];

/// Returns canonical `(variant_id, turkish_label)` visual style options for any Dock widget kind.
pub fn dock_widget_variants(kind: &str) -> &'static [(&'static str, &'static str)] {
    let canonical = canonical_dock_widget_kind(kind);
    match canonical {
        "brightness-slider" | "volume-slider" => VARIANTS_SLIDER,
        "clock" => VARIANTS_CLOCK,
        "media" => VARIANTS_MEDIA,
        "system" => VARIANTS_SYSTEM,
        "battery" => VARIANTS_BATTERY,
        "weather" => VARIANTS_WEATHER,
        "mic-privacy" => VARIANTS_MIC_PRIVACY,
        "quick-tools" => VARIANTS_QUICK_TOOLS,
        "ai-quota" => VARIANTS_AI,
        id if id.starts_with("ai-") => VARIANTS_AI,
        _ => VARIANTS_FALLBACK,
    }
}

/// Normalizes canonical & legacy `v8.4.9` Dock widget variant strings to a canonical variant ID
/// present in [`dock_widget_variants`].
pub fn normalize_dock_widget_variant(kind: &str, raw_variant: &str) -> &'static str {
    let canonical = canonical_dock_widget_kind(kind);
    let v = raw_variant.trim().to_ascii_lowercase();
    let v_ref = v.as_str();
    match canonical {
        "brightness-slider" | "volume-slider" => match v_ref {
            "compact" => "compact",
            "pill" => "pill",
            _ => "default",
        },
        "clock" => match v_ref {
            "seconds" | "seconds-tnum" => "seconds",
            "minimal" | "compact-time" | "compact" => "minimal",
            "large" | "hero" => "large",
            _ => "default",
        },
        "media" => match v_ref {
            "vinyl" | "record" | "disc" => "vinyl",
            "controls" | "transport" => "controls",
            "waveform" | "wave" | "eq" | "spectrum" => "waveform",
            "cassette" | "braun" | "tape" => "cassette",
            "compact" | "mini-pill" | "minimal" | "badge" => "compact",
            "cd-jewel" | "cd" | "jewel" | "jewel-case" | "crystal-cd" => "cd-jewel",
            "beo-wheel" | "beo" | "wheel" | "click-wheel" | "dial" => "beo-wheel",
            "vu-analog" | "vu" | "vu-meter" | "meter" | "analog-vu" => "vu-analog",
            "stage-glass" | "stage" | "cinema" | "hero-bar" => "stage-glass",
            _ => "default",
        },
        "system" => match v_ref {
            "sparkline" => "sparkline",
            "compact" => "compact",
            _ => "default",
        },
        "battery" => match v_ref {
            "compact" => "compact",
            "bar" => "bar",
            _ => "default",
        },
        "weather" => match v_ref {
            "compact" => "compact",
            _ => "default",
        },
        "mic-privacy" => match v_ref {
            "compact" | "led" => "compact",
            _ => "default",
        },
        "quick-tools" => match v_ref {
            "compact" => "compact",
            _ => "default",
        },
        "ai-quota" => match v_ref {
            "compact" => "compact",
            _ => "default",
        },
        id if id.starts_with("ai-") => match v_ref {
            "compact" | "compact-badge" => "compact",
            _ => "default",
        },
        _ => {
            if v_ref == "compact" {
                "compact"
            } else {
                "default"
            }
        }
    }
}

/// Computes the crisp preferred DIP width for a Dock widget slot honoring its selected `variant`.
pub fn preferred_dock_widget_width_dip_variant(
    kind: &str,
    variant: &str,
    data: &WidgetDataSnapshot,
) -> f32 {
    let canonical = canonical_dock_widget_kind(kind);
    let norm = normalize_dock_widget_variant(canonical, variant);
    let Some(widget) = shared_registry().dock_widget(canonical) else {
        return if norm == "compact" { 72.0 } else { 96.0 };
    };
    let meta = widget.meta();

    match (canonical, norm) {
        ("volume-slider" | "brightness-slider", "compact") => 68.0,
        ("volume-slider" | "brightness-slider", "pill") => 106.0,
        ("volume-slider" | "brightness-slider", _) => 118.0,

        ("clock", "seconds") => 118.0,
        ("clock", "minimal") => 72.0,
        ("clock", "large") => 94.0,
        ("clock", _) => 108.0,

        ("media", "compact") => 126.0,
        ("media", "controls") => 208.0,
        ("media", "vinyl") => 174.0,
        ("media", "waveform") => 184.0,
        ("media", "cassette") => 186.0,
        ("media", "cd-jewel") => 188.0,
        ("media", "beo-wheel") => 198.0,
        ("media", "vu-analog") => 196.0,
        ("media", "stage-glass") => 220.0,
        ("media", _) => {
            if !data.media.has_session || data.media.title.trim().is_empty() {
                162.0
            } else {
                let chars = data.media.title.chars().count().min(18) as f32;
                (148.0 + chars * 2.4).clamp(156.0, 194.0)
            }
        }

        ("system", "sparkline") => 148.0,
        ("system", "compact") => 74.0,
        ("system", _) => 124.0,

        ("battery", "compact") => 68.0,
        ("battery", "bar") => 116.0,
        ("battery", _) => 112.0,

        ("weather", "compact") => 68.0,
        ("weather", _) => {
            let chars = data.weather.city.chars().count().min(12) as f32;
            (98.0 + chars * 2.2).clamp(104.0, 136.0)
        }

        ("mic-privacy", "compact") => 56.0,
        ("mic-privacy", _) => 104.0,

        ("quick-tools", "compact") => 68.0,
        ("quick-tools", _) => 104.0,

        ("ai-quota", "compact") => 74.0,
        ("ai-quota", _) => 128.0,

        (id, "compact") if id.starts_with("ai-") => 72.0,
        (id, _) if id.starts_with("ai-") => 118.0,

        (_, "compact") => meta.min_width_dip.clamp(64.0, 88.0),
        ("network", _) => 116.0,
        ("desktops", _) => 96.0,
        ("pomodoro", _) => 112.0,
        ("market", _) => 122.0,
        ("clipboard", _) => 126.0,
        ("keyboard-layout", _) => 94.0,
        _ => meta.preferred_width_dip.clamp(72.0, 156.0),
    }
}
