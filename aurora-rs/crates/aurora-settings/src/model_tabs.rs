//! Sub-tab, gallery filter, quick color palette, and color-slot enum types for Settings Studio.

use aurora_core::{Color, ThemeColorCustomization};
use aurora_design::{ThemeCategory, ThemeSnapshot};

/// 12 curated 1-click color swatches for the Independent Color Customizer (`Bölüm 3`).
pub const QUICK_COLOR_SWATCHES: [(&str, &str); 12] = [
    ("#38BDF8", "Gökyüzü"),
    ("#3B82F6", "Kobalt"),
    ("#10B981", "Zümrüt"),
    ("#F59E0B", "Kehribar"),
    ("#F97316", "Bakır"),
    ("#EF4444", "Kızıl"),
    ("#EC4899", "Gül"),
    ("#A78BFA", "Lila"),
    ("#14B8A6", "Turkuaz"),
    ("#E2E8F0", "Gümüş"),
    ("#1E293B", "Gece"),
    ("#FFFFFF", "Saf Beyaz"),
];

/// Section jump anchors inside the unified **Tasarım Stüdyosu** workbench.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemesSubTab {
    #[default]
    PresetThemes,
    GlassAndMaterial,
    CustomColors,
    IconAppearance,
}

impl ThemesSubTab {
    pub const ALL: [Self; 4] = [
        Self::PresetThemes,
        Self::GlassAndMaterial,
        Self::CustomColors,
        Self::IconAppearance,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::PresetThemes => 0,
            Self::GlassAndMaterial => 1,
            Self::CustomColors => 2,
            Self::IconAppearance => 3,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::PresetThemes => "Hazır Temalar",
            Self::GlassAndMaterial => "Cam ve Materyal",
            Self::CustomColors => "Özel Renk (2B HSV)",
            Self::IconAppearance => "İkon Görünümü",
        }
    }
}

/// The 3 clean, spacious sub-tabs inside **Dock ve Kabuk**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DockSubTab {
    #[default]
    DesignStyle,
    LayoutAndBehavior,
    MouseAndGestures,
}

impl DockSubTab {
    pub const ALL: [Self; 3] = [
        Self::DesignStyle,
        Self::LayoutAndBehavior,
        Self::MouseAndGestures,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::DesignStyle => 0,
            Self::LayoutAndBehavior => 1,
            Self::MouseAndGestures => 2,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::DesignStyle => "Tasarım Stili (21)",
            Self::LayoutAndBehavior => "Yerleşim ve Davranış",
            Self::MouseAndGestures => "Fare ve Hareketler",
        }
    }
}

/// Filter chips for the Hazır Temalar gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeGalleryFilter {
    All,
    Signature,
    DarkFlagships,
    LightFlagships,
    TactileHardware,
    Accessibility,
}

impl ThemeGalleryFilter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Signature,
        Self::DarkFlagships,
        Self::LightFlagships,
        Self::TactileHardware,
        Self::Accessibility,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Signature => 1,
            Self::DarkFlagships => 2,
            Self::LightFlagships => 3,
            Self::TactileHardware => 4,
            Self::Accessibility => 5,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::All => "Tümü",
            Self::Signature => "İmza (8)",
            Self::DarkFlagships => "Koyu",
            Self::LightFlagships => "Porselen Açık",
            Self::TactileHardware => "Donanım",
            Self::Accessibility => "Yüksek Kontrast",
        }
    }

    pub fn matches(self, cat: ThemeCategory) -> bool {
        match self {
            Self::All => true,
            Self::Signature => cat == ThemeCategory::Signature,
            Self::DarkFlagships => cat == ThemeCategory::DarkFlagship,
            Self::LightFlagships => cat == ThemeCategory::LightFlagship,
            Self::TactileHardware => cat == ThemeCategory::TactileHardware,
            Self::Accessibility => cat == ThemeCategory::Accessibility,
        }
    }
}

/// Editable semantic color token slot targeted by the 2D HSV Color Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorSlot {
    AccentPrimary,
    AccentSecondary,
    Surface1,
    Surface2,
}

impl ColorSlot {
    pub const ALL: [Self; 4] = [
        Self::AccentPrimary,
        Self::AccentSecondary,
        Self::Surface1,
        Self::Surface2,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::AccentPrimary => 0,
            Self::AccentSecondary => 1,
            Self::Surface1 => 2,
            Self::Surface2 => 3,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::AccentPrimary => "Butonlar & Seçili Öğe",
            Self::AccentSecondary => "Widget & Rozet Rengi",
            Self::Surface1 => "Dock & Panel Zemini",
            Self::Surface2 => "Kart & İkincil Yüzey",
        }
    }

    pub const fn description_tr(self) -> &'static str {
        match self {
            Self::AccentPrimary => "Seçili butonlar, Dock aktif çizgisi, açık anahtarlar",
            Self::AccentSecondary => "Hava/medya çipleri, grafikler, bildirim rozetleri",
            Self::Surface1 => "Dock, Dinamik Ada ve açılır menü ana arka planı",
            Self::Surface2 => "Widget kartları, buton kutuları ve iç paneller",
        }
    }

    pub fn live_color(self, theme: &ThemeSnapshot) -> Color {
        match self {
            Self::AccentPrimary => theme.accent_primary,
            Self::AccentSecondary => theme.accent_secondary,
            Self::Surface1 => theme.surface1,
            Self::Surface2 => theme.surface2,
        }
    }

    pub fn set_hex(self, colors: &mut ThemeColorCustomization, hex: String) {
        match self {
            Self::AccentPrimary => colors.accent_primary = Some(hex),
            Self::AccentSecondary => colors.accent_secondary = Some(hex),
            Self::Surface1 => colors.surface1 = Some(hex),
            Self::Surface2 => colors.surface2 = Some(hex),
        }
    }
}
