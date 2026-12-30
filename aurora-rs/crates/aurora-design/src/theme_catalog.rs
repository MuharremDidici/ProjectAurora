//! Curated Aurora Crystal v9 theme catalog (14 existing `v8.4.9` themes + 3 `v9.0` flagships +
//! 8 original Project Aurora Signature suites) and lossless legacy alias resolution (`canonical_theme_id`).

use aurora_core::tokens::{ColorMode, ThemePalette, VisualStyle};
use serde::{Deserialize, Serialize};

use crate::geometry::RadiusProfile;
use crate::material::MaterialKind;

/// Gallery grouping category for the Settings Studio 3-column Theme Gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeCategory {
    Signature,
    DarkFlagship,
    LightFlagship,
    TactileHardware,
    Accessibility,
    Custom,
}

/// Declarative Layer-3 theme pack (built-in or validated user JSON pack).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePack {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub category: ThemeCategory,
    pub color_mode: ColorMode,
    pub visual_style: VisualStyle,
    pub default_material: MaterialKind,
    pub radius_profile: RadiusProfile,
    pub colors: ThemePalette,
    pub surface_opacity: f32,
    pub shadow_intensity: f32,
}

#[derive(Clone, Copy)]
struct BuiltInSeed {
    id: &'static str,
    display_name: &'static str,
    description: &'static str,
    category: ThemeCategory,
    color_mode: ColorMode,
    visual_style: VisualStyle,
    material: MaterialKind,
    radius_profile: RadiusProfile,
    surface_opacity: f32,
    shadow_intensity: f32,
    // Palette slots: canvas, s1, s2, s3, elevated, t1, t2, tdis, bsub, bstr, a1, a2, ok, warn, err, info
    palette: [&'static str; 16],
}

const BUILTIN_SEEDS: &[BuiltInSeed] = &[
    // 1. Tahoe Liquid Glass (v8.4.9 canonical: aurora-glass-dark)
    BuiltInSeed {
        id: "aurora-glass-dark",
        display_name: "Tahoe Liquid Glass",
        description: "Deep midnight indigo crystal, crisp ice-blue accent, and directional Snell prism rim.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.84,
        shadow_intensity: 0.48,
        palette: [
            "#0A0F1D", "#0F172A", "#162038", "#1E2C4A", "#1A2744",
            "#F8FAFC", "#B6C4D8", "#64748B", "#2A3A5C", "#47608E",
            "#38BDF8", "#818CF8", "#34D399", "#FBBF24", "#FB7185", "#60A5FA",
        ],
    },
    // 2. OLED Carbon (v8.4.9 canonical: oled-obsidian-dark)
    BuiltInSeed {
        id: "oled-obsidian-dark",
        display_name: "OLED Carbon",
        description: "Pure zero-emission #000000 black, razor 1 DIP carbon hairlines, and zero wasted glow.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LinearPrecision,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.99,
        shadow_intensity: 0.25,
        palette: [
            "#000000", "#000000", "#0A0A0D", "#141419", "#0E0E12",
            "#FFFFFF", "#B4B4BE", "#64646E", "#22222A", "#3E3E4A",
            "#38BDF8", "#A78BFA", "#34D399", "#FBBF24", "#FB7185", "#38BDF8",
        ],
    },
    // 3. Midnight Obsidian (v8.4.9 canonical: obsidian-pro-dark)
    BuiltInSeed {
        id: "obsidian-pro-dark",
        display_name: "Midnight Obsidian",
        description: "Swiss matte graphite, crisp emerald accent, razor 1 DIP geometry, and zero glow.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LinearPrecision,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Sharp,
        surface_opacity: 0.97,
        shadow_intensity: 0.30,
        palette: [
            "#090A0D", "#101217", "#161920", "#1E232D", "#181C24",
            "#F4F6F9", "#A3AEBE", "#636D7E", "#262C38", "#3F495C",
            "#10B981", "#34D399", "#22C55E", "#F59E0B", "#EF4444", "#3B82F6",
        ],
    },
    // 4. Emerald Studio (v8.4.9 canonical: midnight-emerald-dark)
    BuiltInSeed {
        id: "midnight-emerald-dark",
        display_name: "Emerald Studio",
        description: "Deep botanical forest glass with studio emerald primary and warm gold secondary.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::LiquidGlass,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.90,
        shadow_intensity: 0.50,
        palette: [
            "#040E0C", "#081A16", "#0E2620", "#15362E", "#112D26",
            "#ECFDF5", "#A7D3C5", "#5A8A7B", "#1E463B", "#347260",
            "#34D399", "#FBBF24", "#34D399", "#FBBF24", "#FB7185", "#38BDF8",
        ],
    },
    // 5. Velvet Burgundy (v8.4.9 canonical: sunset-kyoto-dark)
    BuiltInSeed {
        id: "sunset-kyoto-dark",
        display_name: "Velvet Burgundy",
        description: "Twilight plum-burgundy glass paired with warm coral-rose and studio amber.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::SpatialVision,
        material: MaterialKind::LiquidGlass,
        radius_profile: RadiusProfile::Capsule,
        surface_opacity: 0.86,
        shadow_intensity: 0.52,
        palette: [
            "#100912", "#180E1B", "#241529", "#321E38", "#2A1830",
            "#FFF5F7", "#D8B8C8", "#8B697D", "#46284F", "#734180",
            "#FB7185", "#F59E0B", "#34D399", "#FBBF24", "#F43F5E", "#60A5FA",
        ],
    },
    // 6. Arctic Night (v9.0 flagship: arctic-night-dark)
    BuiltInSeed {
        id: "arctic-night-dark",
        display_name: "Arctic Night",
        description: "Cool polar deep-slate sapphire crystal with glacier cyan accent and clean AAA contrast.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.86,
        shadow_intensity: 0.46,
        palette: [
            "#060D17", "#0B1522", "#122033", "#1A2D46", "#15253B",
            "#F0FDFA", "#A6C5D8", "#64829A", "#213752", "#3B5F88",
            "#5EEAD4", "#38BDF8", "#34D399", "#FBBF24", "#FB7185", "#38BDF8",
        ],
    },
    // 7. Spatial Vision (v8.4.9 canonical: aurora-flow-dark)
    BuiltInSeed {
        id: "aurora-flow-dark",
        display_name: "Spatial Vision",
        description: "Full-capsule floating violet-indigo crystal with soft iris accent.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::SpatialVision,
        material: MaterialKind::LiquidGlass,
        radius_profile: RadiusProfile::Capsule,
        surface_opacity: 0.82,
        shadow_intensity: 0.48,
        palette: [
            "#0D0E1B", "#14162A", "#1D203C", "#272B4E", "#212545",
            "#FAF9FF", "#C5C2E2", "#76729E", "#343866", "#565C9E",
            "#A78BFA", "#2DD4BF", "#34D399", "#FBBF24", "#FB7185", "#60A5FA",
        ],
    },
    // 8. Cyber HUD (v8.4.9 canonical: nebula-dark)
    BuiltInSeed {
        id: "nebula-dark",
        display_name: "Cyber HUD",
        description: "Tactical chamfered slate with precision cyan accents and crisp structural geometry.",
        category: ThemeCategory::DarkFlagship,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::CyberHud,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Sharp,
        surface_opacity: 0.94,
        shadow_intensity: 0.54,
        palette: [
            "#05070E", "#090E1C", "#10182E", "#182444", "#131D38",
            "#F0F9FF", "#A5CBE2", "#526D8A", "#1D3259", "#06B6D4",
            "#06B6D4", "#F43F5E", "#4ADE80", "#FACC15", "#F43F5E", "#38BDF8",
        ],
    },
    // 9. Porcelain Silk (v8.4.9 canonical: aurora-glass-light)
    BuiltInSeed {
        id: "aurora-glass-light",
        display_name: "Porcelain Silk",
        description: "Warm Scandinavian ceramic surface, pure white elevations, cobalt ink, and zero neon.",
        category: ThemeCategory::LightFlagship,
        color_mode: ColorMode::Light,
        visual_style: VisualStyle::BentoSilk,
        material: MaterialKind::PorcelainMatte,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.96,
        shadow_intensity: 0.24,
        palette: [
            "#F4F4F2", "#FAFAF8", "#EFF0EC", "#E5E6E1", "#FFFFFF",
            "#14161A", "#47505E", "#717A88", "#E1E2DC", "#C5C8C1",
            "#2563EB", "#0369A1", "#059669", "#D97706", "#E11D48", "#2563EB",
        ],
    },
    // 10. Kyoto Paper (v8.4.9 canonical: warm-latte-light)
    BuiltInSeed {
        id: "warm-latte-light",
        display_name: "Kyoto Paper",
        description: "Editorial low-blue-light cream paper with terracotta-amber ink and calm warmth.",
        category: ThemeCategory::LightFlagship,
        color_mode: ColorMode::Light,
        visual_style: VisualStyle::BentoSilk,
        material: MaterialKind::PorcelainMatte,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.96,
        shadow_intensity: 0.20,
        palette: [
            "#F6F4F0", "#FAF8F5", "#EFECE6", "#E6E2DA", "#FFFFFF",
            "#1C1917", "#544E48", "#78716C", "#E4E0D8", "#C7C1B7",
            "#B45309", "#C2410C", "#15803D", "#B45309", "#B91C1C", "#0369A1",
        ],
    },
    // 11. Alabaster Mist (v8.4.9 canonical: alabaster-mist)
    BuiltInSeed {
        id: "alabaster-mist",
        display_name: "Alabaster Mist",
        description: "Cool minimalist alabaster stone with mist petrol-teal ink and luminous daylight glass.",
        category: ThemeCategory::LightFlagship,
        color_mode: ColorMode::Light,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.90,
        shadow_intensity: 0.20,
        palette: [
            "#EEF2F6", "#F7F9FC", "#ECF0F5", "#E0E6EE", "#FFFFFF",
            "#111827", "#475569", "#6F7C8D", "#D5DCE6", "#AFBBCB",
            "#0F766E", "#2563EB", "#047857", "#B45309", "#BE123C", "#2563EB",
        ],
    },
    // 12. Nordic Frost (v8.4.9 canonical: nordic-frost-light)
    BuiltInSeed {
        id: "nordic-frost-light",
        display_name: "Nordic Frost",
        description: "Frosted glacial daylight glass paired with crisp arctic ocean blue ink.",
        category: ThemeCategory::LightFlagship,
        color_mode: ColorMode::Light,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.89,
        shadow_intensity: 0.20,
        palette: [
            "#EFF5FC", "#F6FAFE", "#E9F1FA", "#DCE8F5", "#FFFFFF",
            "#0B192C", "#334E68", "#627D98", "#CBDCEF", "#9DBBD9",
            "#0369A1", "#0369A1", "#047857", "#B45309", "#BE123C", "#0369A1",
        ],
    },
    // 13. Frosted Quartz (v8.4.9 canonical: frosted-quartz-light)
    BuiltInSeed {
        id: "frosted-quartz-light",
        display_name: "Frosted Quartz",
        description: "Airy luminous cool-pearl alabaster glass with refined crystal-violet accent.",
        category: ThemeCategory::LightFlagship,
        color_mode: ColorMode::Light,
        visual_style: VisualStyle::SpatialVision,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Capsule,
        surface_opacity: 0.88,
        shadow_intensity: 0.18,
        palette: [
            "#F6F7FB", "#FAFBFD", "#EEF0F7", "#E5E8F2", "#FFFFFF",
            "#161926", "#444B63", "#727A94", "#DFE3EF", "#BAC2D6",
            "#5E4AE3", "#4F46E5", "#047857", "#B45309", "#BE123C", "#4338CA",
        ],
    },
    // 14. Braun Atelier (v9.0 flagship: braun-atelier-theme)
    BuiltInSeed {
        id: "braun-atelier-theme",
        display_name: "Braun Atelier",
        description: "Industrial matte charcoal stone, machined recessed wells, and Signal Orange dial indicator.",
        category: ThemeCategory::TactileHardware,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LinearPrecision,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Sharp,
        surface_opacity: 0.98,
        shadow_intensity: 0.28,
        palette: [
            "#0C0D0F", "#141517", "#1C1E21", "#26292E", "#1F2226",
            "#F5F3EE", "#B5B1A8", "#777570", "#2C2F35", "#4B505A",
            "#F97316", "#EAB308", "#22C55E", "#F59E0B", "#EF4444", "#38BDF8",
        ],
    },
    // 15. Leica Dial (v9.0 flagship: leica-dial-theme)
    BuiltInSeed {
        id: "leica-dial-theme",
        display_name: "Leica Dial",
        description: "Anodized camera-body gunmetal, machined silver dial ticks, and signature crimson dot.",
        category: ThemeCategory::TactileHardware,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LinearPrecision,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Sharp,
        surface_opacity: 0.98,
        shadow_intensity: 0.30,
        palette: [
            "#090A0B", "#111214", "#191B1E", "#23262B", "#1D2024",
            "#F7F7F8", "#B2B5BC", "#747882", "#2A2D33", "#4A4F59",
            "#EF4444", "#D4D4D8", "#22C55E", "#F59E0B", "#EF4444", "#60A5FA",
        ],
    },
    // 16. Mono Matrix (v8.4.9 canonical: mono-matrix-dark)
    BuiltInSeed {
        id: "mono-matrix-dark",
        display_name: "Mono Matrix",
        description: "Matte industrial carbon, subtle dot-matrix hardware rhythm, signal red, and tabular mono.",
        category: ThemeCategory::TactileHardware,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::MonoMatrix,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.97,
        shadow_intensity: 0.35,
        palette: [
            "#08080A", "#0E0E11", "#16161A", "#202026", "#1A1A20",
            "#F5F5F7", "#A8A8B3", "#63636E", "#282830", "#484854",
            "#FF453A", "#FF9F0A", "#30D158", "#FF9F0A", "#FF453A", "#64D2FF",
        ],
    },
    // 17. High Contrast (v8.4.9 canonical: aurora-high-contrast)
    BuiltInSeed {
        id: "aurora-high-contrast",
        display_name: "High Contrast",
        description: "Zero blur, 100% opaque high-contrast surfaces, 2 DIP outlines, and maximum WCAG AAA clarity.",
        category: ThemeCategory::Accessibility,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::HighContrast,
        material: MaterialKind::ForcedHighContrast,
        radius_profile: RadiusProfile::Sharp,
        surface_opacity: 1.0,
        shadow_intensity: 0.0,
        palette: [
            "#000000", "#0A0A0A", "#141414", "#1F1F1F", "#141414",
            "#FFFFFF", "#EFEFEF", "#8C8C8C", "#A0A0A0", "#FFFFFF",
            "#00E5FF", "#FFFF00", "#00FF7F", "#FFD700", "#FF5252", "#40C4FF",
        ],
    },
    // 18. Boğaz Şafağı (Signature Suite: bosphorus-dusk)
    BuiltInSeed {
        id: "bosphorus-dusk",
        display_name: "Boğaz Şafağı",
        description: "Deep Bosphorus twilight cobalt crystal lit by warm golden-amber dawn and sky cyan.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.86,
        shadow_intensity: 0.48,
        palette: [
            "#060D1A", "#0B1628", "#12223B", "#1A3052", "#152845",
            "#F8FAFC", "#C2D2E6", "#738AA8", "#1F3659", "#385C8E",
            "#F59E0B", "#38BDF8", "#34D399", "#FBBF24", "#FB7185", "#38BDF8",
        ],
    },
    // 19. Obsidyen İpek (Signature Suite: obsidian-silk)
    BuiltInSeed {
        id: "obsidian-silk",
        display_name: "Obsidyen İpek",
        description: "Ultra-modern monochrome anthracite ink with liquid titanium-silver curves and razor precision.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LinearPrecision,
        material: MaterialKind::OledInk,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.98,
        shadow_intensity: 0.28,
        palette: [
            "#07080B", "#0E1015", "#161920", "#20242E", "#1B1F27",
            "#F8FAFC", "#C2C9D6", "#788192", "#262B36", "#4A5366",
            "#E2E8F0", "#94A3B8", "#34D399", "#FBBF24", "#FB7185", "#94A3B8",
        ],
    },
    // 20. Kuzey Fiyort (Signature Suite: alpine-fjord)
    BuiltInSeed {
        id: "alpine-fjord",
        display_name: "Kuzey Fiyort",
        description: "Nordic misty fjord slate crystal paired with calm glacier-emerald and polar sky accents.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::ClearCrystal,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.86,
        shadow_intensity: 0.46,
        palette: [
            "#061116", "#0B1C24", "#122933", "#1A3845", "#15303C",
            "#F0FDFA", "#BCD8E0", "#6D8F9B", "#1D3D4A", "#33697D",
            "#2DD4BF", "#38BDF8", "#34D399", "#FBBF24", "#FB7185", "#38BDF8",
        ],
    },
    // 21. Bakır Atölye (Signature Suite: amber-atelier)
    BuiltInSeed {
        id: "amber-atelier",
        display_name: "Bakır Atölye",
        description: "Matte architectural basalt stone illuminated by warm copper and studio amber precision.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LinearPrecision,
        material: MaterialKind::FrostedMica,
        radius_profile: RadiusProfile::Sharp,
        surface_opacity: 0.94,
        shadow_intensity: 0.36,
        palette: [
            "#0D0A08", "#16110E", "#221A15", "#30241D", "#281E18",
            "#FAF5F0", "#D4C3B4", "#8E7B6C", "#3B2C23", "#694C3B",
            "#F97316", "#FBBF24", "#34D399", "#FBBF24", "#FB7185", "#60A5FA",
        ],
    },
    // 22. Kobalt Prizma (Signature Suite: cobalt-prism)
    BuiltInSeed {
        id: "cobalt-prism",
        display_name: "Kobalt Prizma",
        description: "Luminous deep optical sapphire liquid glass refracting electric crystal blue and periwinkle.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::LiquidGlass,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.85,
        shadow_intensity: 0.50,
        palette: [
            "#050A18", "#0A142B", "#112042", "#1A2E5C", "#15274F",
            "#F4F9FF", "#C0D2EB", "#6D85A8", "#1F376B", "#385FA8",
            "#38BDF8", "#818CF8", "#34D399", "#FBBF24", "#FB7185", "#38BDF8",
        ],
    },
    // 23. Adaçayı Pavyon (Signature Suite: sage-pavilion)
    BuiltInSeed {
        id: "sage-pavilion",
        display_name: "Adaçayı Pavyon",
        description: "Tranquil Japandi dusk sage frosted stone accented with luminous mint jade and warm lantern cream.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::LiquidGlass,
        material: MaterialKind::FrostedMica,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.90,
        shadow_intensity: 0.42,
        palette: [
            "#08110E", "#101D18", "#182C25", "#223C33", "#1D342C",
            "#F2FBF7", "#BED7CD", "#759488", "#27473C", "#437866",
            "#34D399", "#FDE68A", "#34D399", "#FDE68A", "#FB7185", "#38BDF8",
        ],
    },
    // 24. Porselen Gün (Signature Suite: solar-ceramic — Light)
    BuiltInSeed {
        id: "solar-ceramic",
        display_name: "Porselen Gün",
        description: "Warm travertine-ceramic daylight matte surface with crisp deep ink and cobalt-slate clarity.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Light,
        visual_style: VisualStyle::BentoSilk,
        material: MaterialKind::PorcelainMatte,
        radius_profile: RadiusProfile::Squircle,
        surface_opacity: 0.97,
        shadow_intensity: 0.22,
        palette: [
            "#F5F3EE", "#FBFAF7", "#F0EDE7", "#E6E2DA", "#FFFFFF",
            "#14171F", "#454C58", "#6E7482", "#E3DFD7", "#C7C2B8",
            "#1D4ED8", "#B45309", "#047857", "#B45309", "#BE123C", "#1D4ED8",
        ],
    },
    // 25. İndigo Ufuk (Signature Suite: velvet-nebula)
    BuiltInSeed {
        id: "velvet-nebula",
        display_name: "İndigo Ufuk",
        description: "Deep spatial indigo ambient mesh with luminous iris-lilac capsules and serene aqua shimmer.",
        category: ThemeCategory::Signature,
        color_mode: ColorMode::Dark,
        visual_style: VisualStyle::SpatialVision,
        material: MaterialKind::LiquidGlass,
        radius_profile: RadiusProfile::Capsule,
        surface_opacity: 0.84,
        shadow_intensity: 0.48,
        palette: [
            "#0A0918", "#121029", "#1B183D", "#262254", "#211D49",
            "#FAF8FF", "#CBC6E8", "#7F79A6", "#302B66", "#524BA6",
            "#A78BFA", "#2DD4BF", "#34D399", "#FBBF24", "#FB7185", "#60A5FA",
        ],
    },
];

fn seed_to_pack(s: &BuiltInSeed) -> ThemePack {
    let p = s.palette;
    ThemePack {
        id: s.id.into(),
        display_name: s.display_name.into(),
        description: s.description.into(),
        category: s.category,
        color_mode: s.color_mode,
        visual_style: s.visual_style,
        default_material: s.material,
        radius_profile: s.radius_profile,
        colors: ThemePalette {
            canvas: p[0].into(),
            surface1: p[1].into(),
            surface2: p[2].into(),
            surface3: p[3].into(),
            surface_elevated: p[4].into(),
            text_primary: p[5].into(),
            text_secondary: p[6].into(),
            text_disabled: p[7].into(),
            border_subtle: p[8].into(),
            border_strong: p[9].into(),
            accent_primary: p[10].into(),
            accent_secondary: p[11].into(),
            state_success: p[12].into(),
            state_warning: p[13].into(),
            state_danger: p[14].into(),
            state_info: p[15].into(),
        },
        surface_opacity: s.surface_opacity,
        shadow_intensity: s.shadow_intensity,
    }
}

/// Resolves all 12 retired `v2–v8` legacy aliases plus v9 display-name aliases losslessly.
pub fn canonical_theme_id(id: &str) -> &str {
    match id.trim().to_ascii_lowercase().as_str() {
        // 12 legacy aliases preserved 100% identically to aurora-core::tokens::canonical_theme_id
        "oled-carbon" => "oled-obsidian-dark",
        "kyoto-paper" => "warm-latte-light",
        "nordic-frost" => "aurora-glass-dark",
        "rose-velvet" | "rose-velvet-dark" | "tokyo-rain-dark" => "sunset-kyoto-dark",
        "emerald-studio" => "midnight-emerald-dark",
        "crystal-sapphire-dark" | "aurora-borealis-dark" => "aurora-glass-dark",
        "matcha-paper-light" => "warm-latte-light",
        "graphite-studio-dark" | "desert-dune-dark" => "obsidian-pro-dark",
        // v9 flagship short aliases
        "tahoe-liquid-glass" => "aurora-glass-dark",
        "porcelain-silk" => "aurora-glass-light",
        "midnight-obsidian" => "obsidian-pro-dark",
        "velvet-burgundy" => "sunset-kyoto-dark",
        "arctic-night" => "arctic-night-dark",
        "braun-atelier" => "braun-atelier-theme",
        "leica-dial" => "leica-dial-theme",
        "high-contrast" => "aurora-high-contrast",
        // 8 original Project Aurora Signature theme short aliases
        "bosphorus" => "bosphorus-dusk",
        "obsidian-silk" => "obsidian-silk",
        "fjord" => "alpine-fjord",
        "atelier" => "amber-atelier",
        "prism" => "cobalt-prism",
        "pavilion" => "sage-pavilion",
        "ceramic" => "solar-ceramic",
        "nebula" => "velvet-nebula",
        _ => id.trim(),
    }
}

/// Returns all 25 curated built-in Aurora Crystal v9 theme packs.
pub fn built_in_theme_packs() -> Vec<ThemePack> {
    BUILTIN_SEEDS.iter().map(seed_to_pack).collect()
}

/// Resolves a built-in [`ThemePack`] by canonical or legacy ID, falling back to `aurora-glass-dark`.
pub fn theme_pack_by_id(id: &str) -> ThemePack {
    let target = canonical_theme_id(id);
    if let Some(seed) = BUILTIN_SEEDS
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(target))
    {
        return seed_to_pack(seed);
    }
    seed_to_pack(&BUILTIN_SEEDS[0])
}
