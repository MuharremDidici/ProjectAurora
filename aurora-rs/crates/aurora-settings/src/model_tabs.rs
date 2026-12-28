//! Sub-tab, gallery filter, and color-slot enum types for Settings Studio (`model.rs`).

use aurora_design::ThemeCategory;

/// The 4 calm, spacious sub-tabs inside **Temalar ve Optik**.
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
    DarkFlagships,
    LightFlagships,
    TactileHardware,
    Accessibility,
}

impl ThemeGalleryFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::DarkFlagships,
        Self::LightFlagships,
        Self::TactileHardware,
        Self::Accessibility,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::DarkFlagships => 1,
            Self::LightFlagships => 2,
            Self::TactileHardware => 3,
            Self::Accessibility => 4,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            Self::All => "Tümü",
            Self::DarkFlagships => "Koyu",
            Self::LightFlagships => "Porselen Açık",
            Self::TactileHardware => "Donanım",
            Self::Accessibility => "Yüksek Kontrast",
        }
    }

    pub fn matches(self, cat: ThemeCategory) -> bool {
        match self {
            Self::All => true,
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
            Self::AccentPrimary => "Ana Vurgu",
            Self::AccentSecondary => "İkincil Renk",
            Self::Surface1 => "Arka Plan",
            Self::Surface2 => "Yüzey Kartı",
        }
    }
}
