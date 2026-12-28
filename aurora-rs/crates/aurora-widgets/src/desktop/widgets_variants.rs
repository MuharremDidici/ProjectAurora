//! Canonical selectable visual style variants for all 23 Pure Native Desktop Widgets.
//!
//! Single source of truth consumed by `aurora-widgets` renderers, `DesktopCanvas` Edit Mode
//! `[Stil]` cyclers, and `aurora-settings` Studio `Widget Galerisi -> Masaüstü (23)`.

const MEDIA_VARIANTS: &[(&str, &str)] = &[
    ("default", "Stüdyo Cam"),
    ("vinyl", "Vinil Pikap"),
    ("artwork-hero", "Albüm Vitrin"),
    ("minimal-wave", "Minimal Dalga"),
    ("cassette", "Braun Kaset"),
];

const CLOCK_VARIANTS: &[(&str, &str)] = &[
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
];

const WEATHER_VARIANTS: &[(&str, &str)] = &[
    ("default", "Atmosferik"),
    ("compact", "Kompakt"),
    ("forecast-grid", "4 Günlük Tahmin"),
    ("minimal-editorial", "Tipografik Hava"),
];

const SYSTEM_VARIANTS: &[(&str, &str)] = &[
    ("default", "iStat Kokpit"),
    ("rings", "Halkalar"),
    ("sparkline-pro", "Canlı Grafikler"),
    ("braun-meter", "Braun LED Bar"),
];

const BATTERY_VARIANTS: &[(&str, &str)] = &[
    ("default", "Çoklu Halka"),
    ("bars", "Çubuklar"),
    ("power-card", "Güç Kartı"),
    ("minimal-pill", "Minimal Şarj"),
];

const POMODORO_VARIANTS: &[(&str, &str)] = &[
    ("default", "60-Tik Kadran"),
    ("minimal", "Minimal"),
    ("flip-timer", "Flip Sayaç"),
    ("progress-bar", "Odak Şeridi"),
];

const CALENDAR_VARIANTS: &[(&str, &str)] = &[
    ("today", "Bugün"),
    ("month", "Etkileşimli Ay"),
    ("agenda-timeline", "Zaman Çizelgesi"),
    ("minimal-date", "Editoryal Tarih"),
];

const NOTES_VARIANTS: &[(&str, &str)] = &[
    ("glass", "Kristal Cam"),
    ("paper", "Defter Kağıdı"),
    ("sticky-amber", "Yapışkan Not"),
    ("terminal-mono", "Geliştirici Notu"),
];

const TODO_VARIANTS: &[(&str, &str)] = &[
    ("default", "Görev Listesi"),
    ("kanban-chips", "Öncelik Rozetli"),
    ("minimal-check", "Sade Liste"),
];

const COUNTDOWN_VARIANTS: &[(&str, &str)] = &[
    ("default", "Geri Sayım"),
    ("flip-days", "Flip Gün Kartları"),
    ("ring-milestone", "Halka Hedef"),
];

const AI_QUOTA_VARIANTS: &[(&str, &str)] = &[
    ("default", "Kartlar"),
    ("bars", "Çubuklar"),
    ("radial-hub", "Çoklu Halka"),
    ("compact-strip", "Yoğun Şerit"),
];

const WORLD_CLOCK_VARIANTS: &[(&str, &str)] = &[
    ("default", "Analog Kadranlar"),
    ("digital", "Dijital Şerit"),
    ("day-night-band", "Gündüz/Gece"),
    ("hero-dual", "Çift Büyük Saat"),
];

const STORAGE_VARIANTS: &[(&str, &str)] = &[
    ("default", "Segmentli Çubuk"),
    ("compact", "Kompakt"),
    ("donut-drives", "Halka Diskler"),
];

const NETWORK_VARIANTS: &[(&str, &str)] = &[
    ("default", "Çift Grafik"),
    ("compact", "Kompakt"),
    ("speedometer", "Hız Kadranı"),
];

const HABITS_VARIANTS: &[(&str, &str)] = &[
    ("default", "Nokta Izgara"),
    ("compact", "Kompakt"),
    ("streak-rings", "Seri Halkaları"),
];

const FOCUS_VARIANTS: &[(&str, &str)] = &[
    ("default", "Halkalar"),
    ("compact", "Kompakt"),
    ("bars-breakdown", "Hedef Çubukları"),
];

const BRIEF_VARIANTS: &[(&str, &str)] = &[
    ("brief", "Özet"),
    ("editorial", "Editoryal"),
    ("magazine", "Dergi Kapağı"),
];

const PHOTO_VARIANTS: &[(&str, &str)] = &[
    ("polaroid", "Polaroid"),
    ("frameless", "Çerçevesiz"),
    ("gallery-mat", "Müze Paspartu"),
    ("film-strip", "35mm Film"),
];

const LOCAL_AI_VARIANTS: &[(&str, &str)] = &[
    ("status", "Durum"),
    ("models", "Modeller"),
    ("vram-gauge", "VRAM Kokpit"),
];

const AUDIO_MIXER_VARIANTS: &[(&str, &str)] = &[
    ("default", "Mikser"),
    ("studio-faders", "Stüdyo Fader"),
    ("compact", "Kompakt"),
];

const LAUNCHER_VARIANTS: &[(&str, &str)] = &[
    ("default", "Izgara"),
    ("pill-deck", "Hızlı Şerit"),
    ("minimal-grid", "Sade Kareler"),
];

const QUICK_DROP_VARIANTS: &[(&str, &str)] = &[
    ("default", "Bırakma Alanı"),
    ("qr-ready", "QR AirDrop"),
    ("compact", "Kompakt Raf"),
];

const MARKET_VARIANTS: &[(&str, &str)] = &[
    ("default", "Döviz Kartları"),
    ("ticker-strip", "Canlı Şerit"),
    ("spark-cards", "Grafikli Piyasa"),
];

const CLIPBOARD_VARIANTS: &[(&str, &str)] = &[("default", "Pano Akışı"), ("compact", "Kompakt")];

const STOPWATCH_VARIANTS: &[(&str, &str)] = &[("default", "Kronometre"), ("laps", "Tur Zamanlı")];

const DEFAULT_ONLY: &[(&str, &str)] = &[("default", "Standart")];

/// Returns canonical `(variant_id, turkish_label)` visual style pairs for any Desktop widget kind.
pub fn desktop_widget_variants(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind.trim().to_ascii_lowercase().as_str() {
        "media" => MEDIA_VARIANTS,
        "clock" => CLOCK_VARIANTS,
        "weather" => WEATHER_VARIANTS,
        "system" => SYSTEM_VARIANTS,
        "battery" => BATTERY_VARIANTS,
        "pomodoro" => POMODORO_VARIANTS,
        "calendar" => CALENDAR_VARIANTS,
        "notes" => NOTES_VARIANTS,
        "todo" => TODO_VARIANTS,
        "countdown" => COUNTDOWN_VARIANTS,
        "ai-quota" => AI_QUOTA_VARIANTS,
        "world-clock-desk" => WORLD_CLOCK_VARIANTS,
        "storage-desk" => STORAGE_VARIANTS,
        "network-desk" => NETWORK_VARIANTS,
        "habits-desk" => HABITS_VARIANTS,
        "focus-rings" => FOCUS_VARIANTS,
        "daily-brief" => BRIEF_VARIANTS,
        "photo-frame" => PHOTO_VARIANTS,
        "local-ai" => LOCAL_AI_VARIANTS,
        "audio-mixer" => AUDIO_MIXER_VARIANTS,
        "launcher" | "quick-launch" => LAUNCHER_VARIANTS,
        "quick-drop" => QUICK_DROP_VARIANTS,
        "market" => MARKET_VARIANTS,
        "clipboard" => CLIPBOARD_VARIANTS,
        "stopwatch" => STOPWATCH_VARIANTS,
        _ => DEFAULT_ONLY,
    }
}

/// Normalizes canonical & legacy `v8.4.9` desktop widget variant IDs to canonical values.
pub fn normalize_desktop_widget_variant(kind: &str, raw_variant: &str) -> &'static str {
    let k = kind.trim().to_ascii_lowercase();
    let v = raw_variant.trim().to_ascii_lowercase();
    match k.as_str() {
        "media" => match v.as_str() {
            "vinyl" => "vinyl",
            "artwork-hero" | "poster" | "ambient" | "lyrics" => "artwork-hero",
            "minimal-wave" | "minimal" | "waveform" | "compact" => "minimal-wave",
            "cassette" | "braun" | "tape" => "cassette",
            _ => "default",
        },
        "clock" => match v.as_str() {
            "analog" | "braun" | "braun-aw10" | "braun-pro" => "analog",
            "word-clock" | "word-tr" | "word" => "word-clock",
            "flip" | "split-flap" => "flip",
            "orbital" => "orbital",
            "swiss-railway" | "sbb" | "mondaine" | "swiss" => "swiss-railway",
            "chronograph" | "swiss-chrono" | "chrono" | "mechanical" => "chronograph",
            "nixie-tube" | "nixie" | "vacuum" | "tube" => "nixie-tube",
            "dot-matrix" | "dotmatrix-led" | "led" | "matrix" | "nothing" => "dot-matrix",
            "solar-horizon" | "solar" | "horizon" | "sun" => "solar-horizon",
            _ => "default",
        },
        "weather" => match v.as_str() {
            "compact" | "minimal" => "compact",
            "forecast-grid" | "forecast" | "grid" => "forecast-grid",
            "minimal-editorial" | "editorial" | "typo" => "minimal-editorial",
            _ => "default",
        },
        "system" => match v.as_str() {
            "rings" | "hardware" | "minimal" => "rings",
            "sparkline-pro" | "sparkline" | "graphs" => "sparkline-pro",
            "braun-meter" | "braun" | "led" => "braun-meter",
            _ => "default",
        },
        "battery" => match v.as_str() {
            "bars" => "bars",
            "power-card" | "card" | "hero" => "power-card",
            "minimal-pill" | "minimal" | "pill" => "minimal-pill",
            _ => "default",
        },
        "pomodoro" => match v.as_str() {
            "minimal" => "minimal",
            "flip-timer" | "flip" => "flip-timer",
            "progress-bar" | "bar" | "strip" => "progress-bar",
            _ => "default",
        },
        "calendar" => match v.as_str() {
            "month" => "month",
            "agenda-timeline" | "timeline" | "agenda" => "agenda-timeline",
            "minimal-date" | "minimal" | "editorial" => "minimal-date",
            _ => "today",
        },
        "notes" => match v.as_str() {
            "paper" => "paper",
            "sticky-amber" | "sticky" | "amber" => "sticky-amber",
            "terminal-mono" | "terminal" | "mono" | "dev" => "terminal-mono",
            _ => "glass",
        },
        "todo" => match v.as_str() {
            "kanban-chips" | "kanban" | "chips" => "kanban-chips",
            "minimal-check" | "minimal" => "minimal-check",
            _ => "default",
        },
        "countdown" => match v.as_str() {
            "flip-days" | "flip" => "flip-days",
            "ring-milestone" | "ring" | "milestone" => "ring-milestone",
            _ => "default",
        },
        "ai-quota" => match v.as_str() {
            "bars" => "bars",
            "radial-hub" | "rings" | "radial" => "radial-hub",
            "compact-strip" | "compact" | "strip" => "compact-strip",
            _ => "default",
        },
        "world-clock-desk" => match v.as_str() {
            "digital" => "digital",
            "day-night-band" | "day-night" | "solar" => "day-night-band",
            "hero-dual" | "dual" | "hero" => "hero-dual",
            _ => "default",
        },
        "storage-desk" => match v.as_str() {
            "compact" => "compact",
            "donut-drives" | "donut" | "rings" => "donut-drives",
            _ => "default",
        },
        "network-desk" => match v.as_str() {
            "compact" => "compact",
            "speedometer" | "gauge" | "dial" => "speedometer",
            _ => "default",
        },
        "habits-desk" => match v.as_str() {
            "compact" => "compact",
            "streak-rings" | "rings" | "streak" => "streak-rings",
            _ => "default",
        },
        "focus-rings" => match v.as_str() {
            "compact" => "compact",
            "bars-breakdown" | "bars" | "breakdown" => "bars-breakdown",
            _ => "default",
        },
        "daily-brief" => match v.as_str() {
            "editorial" => "editorial",
            "magazine" | "cover" => "magazine",
            _ => "brief",
        },
        "photo-frame" => match v.as_str() {
            "frameless" => "frameless",
            "gallery-mat" | "gallery" | "mat" => "gallery-mat",
            "film-strip" | "film" | "35mm" => "film-strip",
            _ => "polaroid",
        },
        "local-ai" => match v.as_str() {
            "models" => "models",
            "vram-gauge" | "vram" | "gauge" => "vram-gauge",
            _ => "status",
        },
        "audio-mixer" => match v.as_str() {
            "studio-faders" | "faders" | "studio" => "studio-faders",
            "compact" => "compact",
            _ => "default",
        },
        "launcher" | "quick-launch" => match v.as_str() {
            "pill-deck" | "pills" | "deck" => "pill-deck",
            "minimal-grid" | "minimal" => "minimal-grid",
            _ => "default",
        },
        "quick-drop" => match v.as_str() {
            "qr-ready" | "qr" | "airdrop" => "qr-ready",
            "compact" => "compact",
            _ => "default",
        },
        "market" => match v.as_str() {
            "ticker-strip" | "ticker" | "strip" => "ticker-strip",
            "spark-cards" | "spark" | "sparkline" => "spark-cards",
            _ => "default",
        },
        "clipboard" => match v.as_str() {
            "compact" => "compact",
            _ => "default",
        },
        "stopwatch" => match v.as_str() {
            "laps" => "laps",
            _ => "default",
        },
        _ => "default",
    }
}

/// Returns the Turkish display label for a desktop widget's active variant.
pub fn desktop_widget_variant_label_tr(kind: &str, variant: &str) -> &'static str {
    let norm = normalize_desktop_widget_variant(kind, variant);
    desktop_widget_variants(kind)
        .iter()
        .find(|&&(id, _)| id == norm)
        .map(|&(_, label)| label)
        .unwrap_or("Standart")
}
