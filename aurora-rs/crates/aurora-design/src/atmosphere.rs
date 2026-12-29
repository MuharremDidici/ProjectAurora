//! Original Project Aurora Signature theme suites and procedural desktop scene mapping.
//!
//! Maps every built-in Aurora Crystal v9 theme (8 original Signature suites + 17 existing
//! curated themes) deterministically onto an [`AuroraSceneId`] rendered natively by
//! `aurora-render` and optionally synchronized with the Windows desktop wallpaper.

use serde::{Deserialize, Serialize};

use crate::theme_catalog::canonical_theme_id;

/// Procedural desktop wallpaper & preview scene identifier for Aurora Crystal v9 themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuroraSceneId {
    // 8 original Project Aurora Signature suites
    BosphorusDusk,
    ObsidianSilk,
    AlpineFjord,
    AmberAtelier,
    CobaltPrism,
    SagePavilion,
    SolarCeramic,
    VelvetNebula,
    // 8 coordinated procedural scenes for all 17 existing built-in themes
    TahoeCrystal,
    OledCarbon,
    EmeraldCanopy,
    VelvetTwilight,
    CyberGrid,
    PorcelainHorizon,
    KyotoSilk,
    HardwareAtelier,
}

impl AuroraSceneId {
    /// Complete ordered list of all 16 procedural scenes (8 Signature suites + 8 existing styles).
    pub const ALL: [Self; 16] = [
        Self::BosphorusDusk,
        Self::ObsidianSilk,
        Self::AlpineFjord,
        Self::AmberAtelier,
        Self::CobaltPrism,
        Self::SagePavilion,
        Self::SolarCeramic,
        Self::VelvetNebula,
        Self::TahoeCrystal,
        Self::OledCarbon,
        Self::EmeraldCanopy,
        Self::VelvetTwilight,
        Self::CyberGrid,
        Self::PorcelainHorizon,
        Self::KyotoSilk,
        Self::HardwareAtelier,
    ];

    /// Returns `true` for the 8 original Project Aurora Signature suite scenes.
    pub const fn is_signature_suite(self) -> bool {
        matches!(
            self,
            Self::BosphorusDusk
                | Self::ObsidianSilk
                | Self::AlpineFjord
                | Self::AmberAtelier
                | Self::CobaltPrism
                | Self::SagePavilion
                | Self::SolarCeramic
                | Self::VelvetNebula
        )
    }
}

/// Canonical theme IDs of the 8 original Project Aurora Signature suites in gallery display order.
pub const SIGNATURE_THEME_IDS: [&str; 8] = [
    "bosphorus-dusk",
    "obsidian-silk",
    "alpine-fjord",
    "amber-atelier",
    "cobalt-prism",
    "sage-pavilion",
    "solar-ceramic",
    "velvet-nebula",
];

/// Resolves any canonical or aliased built-in theme ID to its deterministic [`AuroraSceneId`].
/// Unknown or custom theme IDs safely fall back to [`AuroraSceneId::TahoeCrystal`].
pub fn scene_for_theme(theme_id: &str) -> AuroraSceneId {
    let canonical = canonical_theme_id(theme_id);
    match canonical.to_ascii_lowercase().as_str() {
        // 8 original Project Aurora Signature suites
        "bosphorus-dusk" => AuroraSceneId::BosphorusDusk,
        "obsidian-silk" => AuroraSceneId::ObsidianSilk,
        "alpine-fjord" => AuroraSceneId::AlpineFjord,
        "amber-atelier" => AuroraSceneId::AmberAtelier,
        "cobalt-prism" => AuroraSceneId::CobaltPrism,
        "sage-pavilion" => AuroraSceneId::SagePavilion,
        "solar-ceramic" => AuroraSceneId::SolarCeramic,
        "velvet-nebula" => AuroraSceneId::VelvetNebula,
        // 17 existing curated built-in themes
        "aurora-glass-dark" | "arctic-night-dark" => AuroraSceneId::TahoeCrystal,
        "oled-obsidian-dark" | "obsidian-pro-dark" | "aurora-high-contrast" => {
            AuroraSceneId::OledCarbon
        }
        "midnight-emerald-dark" => AuroraSceneId::EmeraldCanopy,
        "sunset-kyoto-dark" | "aurora-flow-dark" => AuroraSceneId::VelvetTwilight,
        "nebula-dark" => AuroraSceneId::CyberGrid,
        "aurora-glass-light" | "alabaster-mist" | "nordic-frost-light" => {
            AuroraSceneId::PorcelainHorizon
        }
        "warm-latte-light" | "frosted-quartz-light" => AuroraSceneId::KyotoSilk,
        "braun-atelier-theme" | "leica-dial-theme" | "mono-matrix-dark" => {
            AuroraSceneId::HardwareAtelier
        }
        _ => AuroraSceneId::TahoeCrystal,
    }
}

/// Crisp poetic Turkish subtitle describing the scene for UI cards & previews.
pub fn scene_subtitle_tr(scene: AuroraSceneId) -> &'static str {
    match scene {
        AuroraSceneId::BosphorusDusk => "İstanbul kobaltı, altın yansıma",
        AuroraSceneId::ObsidianSilk => "Derin antrasit, sıvı gümüş kıvrım",
        AuroraSceneId::AlpineFjord => "Buzul arduvaz, zümrüt su",
        AuroraSceneId::AmberAtelier => "Mat bazalt, sıcak kehribar ışık",
        AuroraSceneId::CobaltPrism => "Optik safir, cam kırılımı",
        AuroraSceneId::SagePavilion => "Sakin yeşim, mat taş",
        AuroraSceneId::SolarCeramic => "Sıcak seramik beyaz, gün ışığı",
        AuroraSceneId::VelvetNebula => "Derin lacivert, yumuşak lila ışık",
        AuroraSceneId::TahoeCrystal => "Gece yarısı camı, kutup kırılması",
        AuroraSceneId::OledCarbon => "Sıfır parıltı, saf karbon derinliği",
        AuroraSceneId::EmeraldCanopy => "Zümrüt orman camı, altın sızıntı",
        AuroraSceneId::VelvetTwilight => "Kadife mürdüm, alacakaranlık parıltısı",
        AuroraSceneId::CyberGrid => "Taktik ufuk çizgisi, camgöbeği ızgara",
        AuroraSceneId::PorcelainHorizon => "Gün ışığı porseleni, berrak ufuk",
        AuroraSceneId::KyotoSilk => "Sıcak krem kağıt, dingin ipek tonu",
        AuroraSceneId::HardwareAtelier => "Anodize metal, hassas stüdyo kadranı",
    }
}

/// Crisp poetic English subtitle describing the scene for UI cards & previews.
pub fn scene_subtitle_en(scene: AuroraSceneId) -> &'static str {
    match scene {
        AuroraSceneId::BosphorusDusk => "Bosphorus cobalt, amber dawn",
        AuroraSceneId::ObsidianSilk => "Deep anthracite, liquid titanium",
        AuroraSceneId::AlpineFjord => "Slate fjord, emerald calm",
        AuroraSceneId::AmberAtelier => "Matte basalt, warm copper light",
        AuroraSceneId::CobaltPrism => "Optical sapphire, prism refraction",
        AuroraSceneId::SagePavilion => "Tranquil sage jade, matte stone",
        AuroraSceneId::SolarCeramic => "Warm alabaster ceramic, daylight",
        AuroraSceneId::VelvetNebula => "Deep indigo, spatial lilac mist",
        AuroraSceneId::TahoeCrystal => "Midnight glass, arctic refraction",
        AuroraSceneId::OledCarbon => "Zero glow, pure carbon depth",
        AuroraSceneId::EmeraldCanopy => "Emerald forest glass, warm gold",
        AuroraSceneId::VelvetTwilight => "Velvet plum, twilight shimmer",
        AuroraSceneId::CyberGrid => "Tactical horizon, precision cyan grid",
        AuroraSceneId::PorcelainHorizon => "Daylight porcelain, clear horizon",
        AuroraSceneId::KyotoSilk => "Warm cream paper, calm silk tone",
        AuroraSceneId::HardwareAtelier => "Anodized metal, precision studio dial",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::theme_catalog::{built_in_theme_packs, ThemeCategory};

    #[test]
    fn all_eight_signature_suites_map_uniquely_and_have_exact_subtitles() {
        let expected = [
            (
                "bosphorus-dusk",
                "bosphorus",
                AuroraSceneId::BosphorusDusk,
                "İstanbul kobaltı, altın yansıma",
                "Bosphorus cobalt, amber dawn",
            ),
            (
                "obsidian-silk",
                "obsidian-silk",
                AuroraSceneId::ObsidianSilk,
                "Derin antrasit, sıvı gümüş kıvrım",
                "Deep anthracite, liquid titanium",
            ),
            (
                "alpine-fjord",
                "fjord",
                AuroraSceneId::AlpineFjord,
                "Buzul arduvaz, zümrüt su",
                "Slate fjord, emerald calm",
            ),
            (
                "amber-atelier",
                "atelier",
                AuroraSceneId::AmberAtelier,
                "Mat bazalt, sıcak kehribar ışık",
                "Matte basalt, warm copper light",
            ),
            (
                "cobalt-prism",
                "prism",
                AuroraSceneId::CobaltPrism,
                "Optik safir, cam kırılımı",
                "Optical sapphire, prism refraction",
            ),
            (
                "sage-pavilion",
                "pavilion",
                AuroraSceneId::SagePavilion,
                "Sakin yeşim, mat taş",
                "Tranquil sage jade, matte stone",
            ),
            (
                "solar-ceramic",
                "ceramic",
                AuroraSceneId::SolarCeramic,
                "Sıcak seramik beyaz, gün ışığı",
                "Warm alabaster ceramic, daylight",
            ),
            (
                "velvet-nebula",
                "nebula",
                AuroraSceneId::VelvetNebula,
                "Derin lacivert, yumuşak lila ışık",
                "Deep indigo, spatial lilac mist",
            ),
        ];

        assert_eq!(SIGNATURE_THEME_IDS.len(), expected.len());
        let mut seen = HashSet::new();
        for (idx, (id, alias, scene, tr, en)) in expected.into_iter().enumerate() {
            assert_eq!(SIGNATURE_THEME_IDS[idx], id);
            assert!(scene.is_signature_suite());
            assert!(seen.insert(scene));
            assert_eq!(scene_for_theme(id), scene);
            assert_eq!(scene_for_theme(alias), scene);
            assert_eq!(
                scene_for_theme(&format!("  {}  ", id.to_ascii_uppercase())),
                scene
            );
            assert_eq!(scene_subtitle_tr(scene), tr);
            assert_eq!(scene_subtitle_en(scene), en);
        }
    }

    #[test]
    fn every_builtin_theme_and_every_scene_variant_is_covered() {
        let packs = built_in_theme_packs();
        assert_eq!(packs.len(), 25);

        let signature_packs: Vec<&str> = packs
            .iter()
            .filter(|p| p.category == ThemeCategory::Signature)
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(signature_packs, SIGNATURE_THEME_IDS);

        let mut covered = HashSet::new();
        for pack in &packs {
            let scene = scene_for_theme(&pack.id);
            covered.insert(scene);
            assert!(!scene_subtitle_tr(scene).is_empty());
            assert!(!scene_subtitle_en(scene).is_empty());
        }
        for scene in AuroraSceneId::ALL {
            assert!(
                covered.contains(&scene),
                "scene {scene:?} is not mapped by any built-in theme"
            );
            assert!(!scene_subtitle_tr(scene).is_empty());
            assert!(!scene_subtitle_en(scene).is_empty());
        }

        // Legacy alias and unknown fallback behavior
        assert_eq!(scene_for_theme("oled-carbon"), AuroraSceneId::OledCarbon);
        assert_eq!(scene_for_theme("kyoto-paper"), AuroraSceneId::KyotoSilk);
        assert_eq!(
            scene_for_theme("unknown-custom-theme"),
            AuroraSceneId::TahoeCrystal
        );
    }
}
