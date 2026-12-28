//! Declarative `IslandStyleSpec` catalog for all 8 canonical Dynamic Island (`Aurora Crown`)
//! silhouettes plus lossless legacy aliases.

use serde::{Deserialize, Serialize};

use crate::geometry::{concentric_radius, SurfaceRadii};
use crate::material::MaterialKind;

/// Silhouette geometry classification for Dynamic Island (`Aurora Crown`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IslandSilhouetteShape {
    Pill,
    TopNotch,
    SplitPills,
    SlimBar,
    GlyphPod,
    OrbitalCapsule,
    StudioBar,
    EdgeHairline,
}

/// Complete declarative geometry and material specification for one Dynamic Island silhouette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IslandStyleSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub shape: IslandSilhouetteShape,
    pub default_material: MaterialKind,
    pub collapsed_width_dip: f32,
    pub collapsed_height_dip: f32,
    pub expanded_width_dip: f32,
    pub expanded_height_dip: f32,
    pub top_margin_dip: f32,
    pub collapsed_radius_dip: f32,
    pub expanded_radius_dip: f32,
    pub rim_weight_dip: f32,
    pub dot_matrix_overlay: bool,
    pub split_gap_dip: f32,
}

impl IslandStyleSpec {
    /// Returns all 8 canonical Dynamic Island (`Aurora Crown`) silhouettes.
    pub const fn all() -> &'static [Self] {
        ISLAND_STYLES
    }

    /// Resolves any canonical or legacy Dynamic Island style ID.
    pub fn canonical_id(id: &str) -> &'static str {
        match id.trim().to_ascii_lowercase().as_str() {
            "mac-notch" | "compact-notch" => "mac-notch",
            "twin-split" => "twin-split",
            "horizon-bar" | "glass-bar" => "horizon-bar",
            "nothing-glyph" | "hardware-pod" => "nothing-glyph",
            "orbital-ring" | "orbital-halo" => "orbital-ring",
            "studio-strip" => "studio-strip",
            "stealth-horizon" | "edge-horizon" => "stealth-horizon",
            _ => "liquid-pill",
        }
    }

    /// Looks up an [`IslandStyleSpec`] by canonical or legacy ID (falls back to `liquid-pill`).
    pub fn by_id(id: &str) -> &'static Self {
        let canonical = Self::canonical_id(id);
        for spec in ISLAND_STYLES {
            if spec.id == canonical {
                return spec;
            }
        }
        &ISLAND_STYLES[0]
    }

    /// Computes concentric [`SurfaceRadii`] for this silhouette in collapsed or expanded state.
    pub const fn radii(&self, expanded: bool) -> SurfaceRadii {
        let outer = if expanded {
            self.expanded_radius_dip
        } else {
            self.collapsed_radius_dip
        };
        let inset = 8.0;
        SurfaceRadii {
            outer,
            inset,
            card: concentric_radius(outer, inset),
            control: 10.0,
            micro: 6.0,
        }
    }
}

const fn island(
    id: &'static str,
    display_name: &'static str,
    shape: IslandSilhouetteShape,
    default_material: MaterialKind,
    collapsed: (f32, f32, f32),
    expanded: (f32, f32, f32),
    extras: (f32, f32, bool, f32),
) -> IslandStyleSpec {
    IslandStyleSpec {
        id,
        display_name,
        shape,
        default_material,
        collapsed_width_dip: collapsed.0,
        collapsed_height_dip: collapsed.1,
        collapsed_radius_dip: collapsed.2,
        expanded_width_dip: expanded.0,
        expanded_height_dip: expanded.1,
        expanded_radius_dip: expanded.2,
        top_margin_dip: extras.0,
        rim_weight_dip: extras.1,
        dot_matrix_overlay: extras.2,
        split_gap_dip: extras.3,
    }
}

use IslandSilhouetteShape as Sh;
use MaterialKind as M;

const ISLAND_STYLES: &[IslandStyleSpec] = &[
    island(
        "liquid-pill",
        "Liquid Pill",
        Sh::Pill,
        M::ClearCrystal,
        (360.0, 38.0, 22.0),
        (640.0, 320.0, 24.0),
        (8.0, 1.0, false, 0.0),
    ),
    island(
        "mac-notch",
        "Mac Notch",
        Sh::TopNotch,
        M::OledInk,
        (320.0, 34.0, 18.0),
        (620.0, 312.0, 22.0),
        (0.0, 1.0, false, 0.0),
    ),
    island(
        "twin-split",
        "Twin Split",
        Sh::SplitPills,
        M::ClearCrystal,
        (420.0, 38.0, 20.0),
        (640.0, 320.0, 24.0),
        (8.0, 1.0, false, 10.0),
    ),
    island(
        "horizon-bar",
        "Horizon Bar",
        Sh::SlimBar,
        M::FrostedMica,
        (520.0, 32.0, 12.0),
        (660.0, 316.0, 18.0),
        (0.0, 1.0, false, 0.0),
    ),
    island(
        "nothing-glyph",
        "Nothing Glyph",
        Sh::GlyphPod,
        M::OledInk,
        (350.0, 38.0, 18.0),
        (630.0, 318.0, 22.0),
        (8.0, 1.0, true, 0.0),
    ),
    island(
        "orbital-ring",
        "Orbital Ring",
        Sh::OrbitalCapsule,
        M::LiquidGlass,
        (372.0, 40.0, 22.0),
        (640.0, 324.0, 24.0),
        (8.0, 1.25, false, 0.0),
    ),
    island(
        "studio-strip",
        "Studio Strip",
        Sh::StudioBar,
        M::FrostedMica,
        (460.0, 34.0, 12.0),
        (656.0, 320.0, 18.0),
        (6.0, 1.0, false, 0.0),
    ),
    island(
        "stealth-horizon",
        "Stealth Horizon",
        Sh::EdgeHairline,
        M::ClearCrystal,
        (220.0, 24.0, 10.0),
        (620.0, 312.0, 20.0),
        (0.0, 1.0, false, 0.0),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_8_island_styles_and_legacy_aliases_resolve_cleanly() {
        let styles = IslandStyleSpec::all();
        assert_eq!(styles.len(), 8);
        let mut ids = HashSet::new();
        for spec in styles {
            assert!(ids.insert(spec.id), "duplicate island style id {}", spec.id);
            assert_eq!(IslandStyleSpec::by_id(spec.id).id, spec.id);
            assert!(spec.expanded_width_dip > spec.collapsed_width_dip);
            assert!(spec.expanded_height_dip > spec.collapsed_height_dip);
            let r_exp = spec.radii(true);
            assert_eq!(r_exp.card, concentric_radius(r_exp.outer, r_exp.inset));
        }
        for (legacy, canonical) in [
            ("compact-notch", "mac-notch"),
            ("glass-bar", "horizon-bar"),
            ("hardware-pod", "nothing-glyph"),
            ("orbital-halo", "orbital-ring"),
            ("edge-horizon", "stealth-horizon"),
        ] {
            assert_eq!(IslandStyleSpec::canonical_id(legacy), canonical);
            assert_eq!(IslandStyleSpec::by_id(legacy).id, canonical);
        }
    }
}
