//! Semantic typography catalog (14 `TypeRole`s) for DirectWrite rendering.
//!
//! Enforces mandatory OpenType tabular numerals (`tnum`) for dynamic metrics/clocks,
//! `100%–250%` PerMonitorV2 DPI + `85%–150%` user font scaling, and Turkish/Unicode
//! line-height anti-clipping guarantees (`DESIGN_SYSTEM.md` §4).

use serde::{Deserialize, Serialize};

/// Minimum supported monitor DPI scale factor (`100%` / 96 DPI).
pub const MIN_DPI_SCALE: f32 = 1.0;
/// Maximum supported monitor DPI scale factor (`250%` / 240 DPI).
pub const MAX_DPI_SCALE: f32 = 2.5;
/// Minimum user accessibility font scale (`85%`).
pub const MIN_USER_FONT_SCALE: f32 = 0.85;
/// Maximum user accessibility font scale (`150%`).
pub const MAX_USER_FONT_SCALE: f32 = 1.50;
/// Minimum line-height multiplier over font size to prevent Turkish diacritic clipping (`Ç, Ğ, İ, Ş, Ü`).
pub const MIN_LINE_HEIGHT_RATIO: f32 = 1.18;
/// Default maximum line width in DIP for wrapped Settings captions (`DESIGN_SYSTEM.md` §4.1).
pub const CAPTION_MAX_MEASURE_DIP: f32 = 420.0;

/// Primary UI Display fallback stack (`DESIGN_SYSTEM.md` §4.2).
pub const DISPLAY_FONT_STACK: &[&str] = &[
    "Segoe UI Variable Display",
    "Segoe UI",
    "Yu Gothic UI",
    "Microsoft YaHei UI",
    "Malgun Gothic",
    "Nirmala UI",
    "Segoe UI Emoji",
];

/// Primary UI Text fallback stack (`DESIGN_SYSTEM.md` §4.2).
pub const TEXT_FONT_STACK: &[&str] = &[
    "Segoe UI Variable Text",
    "Segoe UI",
    "Yu Gothic UI",
    "Microsoft YaHei UI",
    "Malgun Gothic",
    "Nirmala UI",
    "Segoe UI Emoji",
];

/// Monospace numeric/code fallback stack (`DESIGN_SYSTEM.md` §4.2).
pub const MONO_FONT_STACK: &[&str] = &[
    "Cascadia Mono",
    "Consolas",
    "Segoe UI Variable Text",
    "Segoe UI",
];

/// Logical font family group mapped to DirectWrite family chains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FontFamilyRole {
    Display,
    Text,
    Mono,
}

impl FontFamilyRole {
    /// Primary Windows 11 font family name for DirectWrite `CreateTextFormat`.
    pub const fn primary_family(self) -> &'static str {
        match self {
            Self::Display => "Segoe UI Variable Display",
            Self::Text => "Segoe UI Variable Text",
            Self::Mono => "Cascadia Mono",
        }
    }

    /// Ordered fallback chain including CJK, Indic, and Color Emoji scripts.
    pub const fn fallback_chain(self) -> &'static [&'static str] {
        match self {
            Self::Display => DISPLAY_FONT_STACK,
            Self::Text => TEXT_FONT_STACK,
            Self::Mono => MONO_FONT_STACK,
        }
    }
}

/// The 14 semantic typography roles defined in `DESIGN_SYSTEM.md` §4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TypeRole {
    /// `36.0 / 40.0 DIP`, `600`, Display + `tnum` — frameless desktop clock hero, primary temp.
    WidgetHero,
    /// `22.0 / 26.0 DIP`, `600`, Display + `tnum` — desktop widget KPIs (CPU %, market, countdown).
    WidgetMetric,
    /// `22.0 / 28.0 DIP`, `600`, Display — Settings Studio page heading.
    PageTitle,
    /// `16.0 / 22.0 DIP`, `600`, Display — flyout header, OmniSearch smart-card answer.
    SectionTitle,
    /// `13.5 / 20.0 DIP`, `400`, Text — notes body, notifications, long descriptions.
    Body,
    /// `13.0 / 18.0 DIP`, `600`, Text — settings row title, OmniSearch result, context menu item.
    RowTitle,
    /// `12.5 / 18.0 DIP`, `500`, Text — buttons, dropdowns, tabs, segmented controls.
    Control,
    /// `12.5 / 16.0 DIP`, `600`, Text — Dock & Dynamic Island widget primary label.
    ChipPrimary,
    /// `13.0 / 16.0 DIP`, `600`, Text + `tnum` — Dock clock, temp, battery %, Mbps, AI quota.
    ChipNumeric,
    /// `11.5 / 16.0 DIP`, `600`, Mono + `tnum` — slider readouts, keycaps (`Alt+Space`), hex codes.
    ControlNumeric,
    /// `10.5 / 14.0 DIP`, `500`, Text — Dock widget second line (date, weather condition, artist).
    ChipSecondary,
    /// `11.5 / 16.0 DIP`, `400`, Text — settings row descriptions (`max-width: 420 DIP`), timestamps.
    Caption,
    /// `10.5 / 14.0 DIP`, `600`, Text (`+0.04em`) — quiet sentence/title-case section labels.
    SectionKicker,
    /// `9.5 / 12.0 DIP`, `700`, Text + `tnum` — unread notification counts, compact status badges.
    MicroBadge,
}

impl TypeRole {
    /// All 14 canonical typography roles in hierarchy order.
    pub const ALL: [Self; 14] = [
        Self::WidgetHero,
        Self::WidgetMetric,
        Self::PageTitle,
        Self::SectionTitle,
        Self::Body,
        Self::RowTitle,
        Self::Control,
        Self::ChipPrimary,
        Self::ChipNumeric,
        Self::ControlNumeric,
        Self::ChipSecondary,
        Self::Caption,
        Self::SectionKicker,
        Self::MicroBadge,
    ];

    /// Compact stable numeric discriminant for `TextLayoutCache` keys.
    pub const fn cache_key(self) -> u8 {
        match self {
            Self::WidgetHero => 0,
            Self::WidgetMetric => 1,
            Self::PageTitle => 2,
            Self::SectionTitle => 3,
            Self::Body => 4,
            Self::RowTitle => 5,
            Self::Control => 6,
            Self::ChipPrimary => 7,
            Self::ChipNumeric => 8,
            Self::ControlNumeric => 9,
            Self::ChipSecondary => 10,
            Self::Caption => 11,
            Self::SectionKicker => 12,
            Self::MicroBadge => 13,
        }
    }

    /// Returns the canonical unscaled [`TypeSpec`] for this semantic role.
    pub const fn spec(self) -> TypeSpec {
        match self {
            Self::WidgetHero => TypeSpec {
                role: self,
                size_dip: 36.0,
                line_height_dip: 40.0,
                weight: 600,
                family: FontFamilyRole::Display,
                tabular_numerals: true,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::WidgetMetric => TypeSpec {
                role: self,
                size_dip: 22.0,
                line_height_dip: 26.0,
                weight: 600,
                family: FontFamilyRole::Display,
                tabular_numerals: true,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::PageTitle => TypeSpec {
                role: self,
                size_dip: 22.0,
                line_height_dip: 28.0,
                weight: 600,
                family: FontFamilyRole::Display,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::SectionTitle => TypeSpec {
                role: self,
                size_dip: 16.0,
                line_height_dip: 22.0,
                weight: 600,
                family: FontFamilyRole::Display,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::Body => TypeSpec {
                role: self,
                size_dip: 13.5,
                line_height_dip: 20.0,
                weight: 400,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::RowTitle => TypeSpec {
                role: self,
                size_dip: 13.0,
                line_height_dip: 18.0,
                weight: 600,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::Control => TypeSpec {
                role: self,
                size_dip: 12.5,
                line_height_dip: 18.0,
                weight: 500,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::ChipPrimary => TypeSpec {
                role: self,
                size_dip: 12.5,
                line_height_dip: 16.0,
                weight: 600,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::ChipNumeric => TypeSpec {
                role: self,
                size_dip: 13.0,
                line_height_dip: 16.0,
                weight: 600,
                family: FontFamilyRole::Text,
                tabular_numerals: true,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::ControlNumeric => TypeSpec {
                role: self,
                size_dip: 11.5,
                line_height_dip: 16.0,
                weight: 600,
                family: FontFamilyRole::Mono,
                tabular_numerals: true,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::ChipSecondary => TypeSpec {
                role: self,
                size_dip: 10.5,
                line_height_dip: 14.0,
                weight: 500,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
            Self::Caption => TypeSpec {
                role: self,
                size_dip: 11.5,
                line_height_dip: 16.0,
                weight: 400,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.0,
                max_measure_dip: Some(CAPTION_MAX_MEASURE_DIP),
            },
            Self::SectionKicker => TypeSpec {
                role: self,
                size_dip: 10.5,
                line_height_dip: 14.0,
                weight: 600,
                family: FontFamilyRole::Text,
                tabular_numerals: false,
                tracking_em: 0.04,
                max_measure_dip: None,
            },
            Self::MicroBadge => TypeSpec {
                role: self,
                size_dip: 9.5,
                line_height_dip: 12.0,
                weight: 700,
                family: FontFamilyRole::Text,
                tabular_numerals: true,
                tracking_em: 0.0,
                max_measure_dip: None,
            },
        }
    }

    /// Returns `true` when DirectWrite must attach `DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES` (`tnum`).
    pub const fn uses_tabular_numerals(self) -> bool {
        self.spec().tabular_numerals
    }

    /// Computes DPI-aware (`100%–250%`) and user-scaled (`85%–150%`) metrics with anti-clipping guarantees.
    pub fn scaled(self, dpi_scale: f32, user_font_scale: f32) -> ScaledTypeMetrics {
        self.spec().scaled(dpi_scale, user_font_scale)
    }
}

/// Unscaled semantic typography specification in logical DIPs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeSpec {
    pub role: TypeRole,
    pub size_dip: f32,
    pub line_height_dip: f32,
    pub weight: u16,
    pub family: FontFamilyRole,
    pub tabular_numerals: bool,
    pub tracking_em: f32,
    pub max_measure_dip: Option<f32>,
}

impl TypeSpec {
    /// Scales font size, line height, tracking, and control height cleanly across `100%–250%` DPI
    /// and `85%–150%` user text scaling without clipping ascenders or Turkish diacritics.
    pub fn scaled(self, dpi_scale: f32, user_font_scale: f32) -> ScaledTypeMetrics {
        let dpi = if dpi_scale.is_finite() {
            dpi_scale.clamp(MIN_DPI_SCALE, MAX_DPI_SCALE)
        } else {
            1.0
        };
        let user = if user_font_scale.is_finite() {
            user_font_scale.clamp(MIN_USER_FONT_SCALE, MAX_USER_FONT_SCALE)
        } else {
            1.0
        };

        let size_dip = self.size_dip * user;
        // Preserve canonical hero ratio (40/36 ~= 1.11) for large display figures while ensuring
        // all smaller UI text roles keep >= 1.18x line height so Turkish glyphs never clip.
        let min_line_ratio = if self.size_dip >= 32.0 {
            1.11
        } else {
            MIN_LINE_HEIGHT_RATIO
        };
        let raw_line = (self.line_height_dip * user).max(size_dip * min_line_ratio);
        // Round line height upward to physical device-pixel increments to avoid vertical clipping.
        let line_height_px = (raw_line * dpi).ceil();
        let line_height_dip = line_height_px / dpi;
        let size_px = size_dip * dpi;
        let min_control_height_dip = (line_height_dip + 12.0).max(30.0);

        ScaledTypeMetrics {
            role: self.role,
            family: self.family,
            size_dip,
            line_height_dip,
            size_px,
            line_height_px,
            min_control_height_dip,
            weight: self.weight,
            tabular_numerals: self.tabular_numerals,
            tracking_dip: size_dip * self.tracking_em,
            dpi_scale: dpi,
        }
    }
}

/// DPI-resolved typography metrics ready for DirectWrite `IDWriteTextFormat` / `IDWriteTextLayout`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledTypeMetrics {
    pub role: TypeRole,
    pub family: FontFamilyRole,
    pub size_dip: f32,
    pub line_height_dip: f32,
    pub size_px: f32,
    pub line_height_px: f32,
    pub min_control_height_dip: f32,
    pub weight: u16,
    pub tabular_numerals: bool,
    pub tracking_dip: f32,
    pub dpi_scale: f32,
}

/// Returns the logical DIP width of a crisp 1-physical-pixel structural hairline at `dpi_scale`.
pub fn crisp_hairline_dip(dpi_scale: f32) -> f32 {
    let dpi = if dpi_scale.is_finite() {
        dpi_scale.clamp(MIN_DPI_SCALE, MAX_DPI_SCALE)
    } else {
        1.0
    };
    (dpi.round().max(1.0)) / dpi
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fourteen_type_roles_have_unique_cache_keys_and_no_clipping() {
        assert_eq!(TypeRole::ALL.len(), 14);
        let mut seen = [false; 14];
        for role in TypeRole::ALL {
            let idx = usize::from(role.cache_key());
            assert!(idx < 14 && !seen[idx], "duplicate cache_key for {role:?}");
            seen[idx] = true;

            for dpi in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.5] {
                for user in [0.85_f32, 1.0, 1.25, 1.5] {
                    let m = role.scaled(dpi, user);
                    assert!(
                        m.line_height_dip > m.size_dip,
                        "{role:?} clipped at dpi={dpi}, user={user}: {} <= {}",
                        m.line_height_dip,
                        m.size_dip
                    );
                    assert!(m.min_control_height_dip >= 30.0);
                    assert!(m.min_control_height_dip >= m.line_height_dip + 11.99);
                }
            }
        }
    }

    #[test]
    fn numeric_roles_enable_tabular_figures() {
        for role in [
            TypeRole::WidgetHero,
            TypeRole::WidgetMetric,
            TypeRole::ChipNumeric,
            TypeRole::ControlNumeric,
            TypeRole::MicroBadge,
        ] {
            assert!(
                role.uses_tabular_numerals(),
                "{role:?} must enable OpenType tnum"
            );
        }
        assert!(!TypeRole::Body.uses_tabular_numerals());
        assert!(!TypeRole::RowTitle.uses_tabular_numerals());
        assert_eq!(TypeRole::ControlNumeric.spec().family, FontFamilyRole::Mono);
        assert!(TypeRole::SectionKicker.spec().tracking_em > 0.0);
    }

    #[test]
    fn caption_enforces_420_dip_measure_and_crisp_hairline_scales() {
        assert_eq!(TypeRole::Caption.spec().max_measure_dip, Some(420.0));
        assert!((crisp_hairline_dip(1.0) - 1.0).abs() < 1e-6);
        assert!((crisp_hairline_dip(1.25) - 0.8).abs() < 1e-6);
        assert!((crisp_hairline_dip(2.0) - 1.0).abs() < 1e-6);
    }
}
