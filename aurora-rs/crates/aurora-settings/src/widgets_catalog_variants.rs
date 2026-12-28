//! Canonical Dock & Desktop widget variant options and legacy normalizers for Settings Studio,
//! delegated directly to `aurora-widgets` as the single source of truth (zero drift).

/// Returns the selectable `(variant_id, label_tr)` options for a Dock widget kind directly from
/// [`aurora_widgets::dock_widget_variants`].
pub fn dock_widget_variant_options(kind: &str) -> &'static [(&'static str, &'static str)] {
    aurora_widgets::dock_widget_variants(kind)
}

/// Canonicalizes a persisted or user-supplied Dock widget variant string against
/// [`dock_widget_variant_options`], folding legacy `v8.4.9` and Turkish aliases cleanly.
pub fn canonical_dock_widget_variant(kind: &str, raw: &str) -> &'static str {
    let k = kind.trim().to_ascii_lowercase();
    let norm = raw.trim().to_ascii_lowercase();
    let mapped = match (k.as_str(), norm.as_str()) {
        ("clock", "editorial-seconds" | "saniyeli" | "sec") => "seconds",
        ("clock", "minimal-clock" | "time-only") => "minimal",
        ("clock", "editorial-hero" | "big") => "large",
        ("media", "compact-wave" | "mini") => "compact",
        ("media", "playback" | "player" | "buttons") => "controls",
        ("media", "turntable" | "record" | "pikap" | "vinil") => "vinyl",
        ("media", "wave" | "eq" | "equalizer" | "dalga") => "waveform",
        ("media", "tape" | "braun" | "kaset") => "cassette",
        ("media", "kristal-cd" | "cd-kutusu") => "cd-jewel",
        ("media", "b&o" | "kadran") => "beo-wheel",
        ("media", "vu-metre") => "vu-analog",
        ("media", "sahne" | "sahne-cami") => "stage-glass",
        ("system", "graph" | "chart") => "sparkline",
        ("system", "cpu-only" | "mini") => "compact",
        ("battery", "percent" | "pct") => "compact",
        ("battery", "horizontal" | "progress") => "bar",
        ("brightness-slider" | "volume-slider", "percent" | "pct" | "mini") => "compact",
        ("brightness-slider" | "volume-slider", "filled-pill" | "capsule") => "pill",
        ("mic-privacy", "dot") => "compact",
        (id, "logo") if id == "ai-quota" || id.starts_with("ai-") => "compact",
        _ => norm.as_str(),
    };
    aurora_widgets::normalize_dock_widget_variant(&k, mapped)
}

/// Returns the selectable `(variant_id, label_tr)` options for a Desktop widget kind directly from
/// [`aurora_widgets::desktop_widget_variants`].
pub fn desktop_widget_variant_options(kind: &str) -> &'static [(&'static str, &'static str)] {
    aurora_widgets::desktop_widget_variants(kind)
}

/// Canonicalizes a persisted or user-supplied Desktop widget variant string against
/// [`desktop_widget_variant_options`], delegating to
/// [`aurora_widgets::normalize_desktop_widget_variant`].
pub fn canonical_desktop_widget_variant(kind: &str, raw: &str) -> &'static str {
    let k = kind.trim().to_ascii_lowercase();
    let norm = raw.trim().to_ascii_lowercase();
    let mapped = match (k.as_str(), norm.as_str()) {
        ("media", "turntable" | "record" | "pikap" | "vinil") => "vinyl",
        ("media", "artwork" | "album" | "cover" | "vitrin") => "artwork-hero",
        ("media", "wave" | "dalga") => "minimal-wave",
        ("media", "kaset") => "cassette",
        ("clock", "braun" | "dial") => "analog",
        ("clock", "kelime") => "word-clock",
        ("clock", "split-flip" | "flip-clock") => "flip",
        ("clock", "isvicre" | "isvicre-gari" | "railway") => "swiss-railway",
        ("clock", "kronograf") => "chronograph",
        ("clock", "vakum" | "vakum-tupu") => "nixie-tube",
        ("clock", "matris" | "led-matris") => "dot-matrix",
        ("clock", "gunes" | "gunes-ufku") => "solar-horizon",
        ("weather", "mini" | "kompakt") => "compact",
        ("system", "ring" | "radial" | "halkalar") => "rings",
        _ => norm.as_str(),
    };
    aurora_widgets::normalize_desktop_widget_variant(&k, mapped)
}
