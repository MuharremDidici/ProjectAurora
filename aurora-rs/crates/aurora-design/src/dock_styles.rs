//! Declarative `DockStyleSpec` catalog for all 21 canonical Project Aurora Dock architectures
//! plus lossless migration aliases for retired legacy IDs.
//!
//! Bottom heights (`[compact, standard, cozy]`) match
//! `aurora_core::models::compute_dock_reserved_work_area_for_arch` pixel-for-pixel.

use serde::{Deserialize, Serialize};

use crate::geometry::{RadiusProfile, SurfaceRadii};
use crate::material::MaterialKind;

/// Structural silhouette category for a Dock architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockSilhouetteKind {
    FloatingCapsule,
    FloatingIslands,
    FlushBar,
    FlushPeninsula,
    PedestalShelf,
    ChamferedPrism,
    RailStrip,
    MinimalGhost,
}

/// Running-application indicator geometry beneath/beside Dock app icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndicatorGeometry {
    Pill,
    Dot,
    Bar,
    Glow,
    MachinedTick,
}

/// Complete declarative geometry and material specification for one Dock architecture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockStyleSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub silhouette: DockSilhouetteKind,
    pub default_material: MaterialKind,
    pub radius_profile: RadiusProfile,
    /// Logical DIP bar heights for `[Compact, Standard, Cozy]` matching WorkArea reservation.
    pub bottom_heights_dip: [f32; 3],
    /// Gap between monitor bottom edge and Dock pill (`0.0` for flush bars).
    pub floating_margin_dip: f32,
    pub inner_padding_dip: f32,
    pub item_gap_dip: f32,
    pub rim_weight_dip: f32,
    pub indicator: IndicatorGeometry,
    pub indicator_width_dip: f32,
    pub indicator_height_dip: f32,
    pub split_zones: bool,
    pub icon_elevation_dip: f32,
    pub chamfer_dip: f32,
}

impl DockStyleSpec {
    /// Returns all 21 canonical Project Aurora Dock architectures.
    pub const fn all() -> &'static [Self] {
        DOCK_STYLES
    }

    /// Resolves any canonical or legacy retired architecture ID into its canonical ID.
    pub fn canonical_id(id: &str) -> &'static str {
        match id.trim().to_ascii_lowercase().as_str() {
            "nothing-hardware" | "braun-atelier" => "braun-atelier",
            "vision-orb" | "tahoe-glass" => "tahoe-glass",
            "swiss-editorial" | "cockpit-hud" | "linear-studio" => "linear-studio",
            "fluent-aurora" | "fluent-mica" => "fluent-mica",
            "arc-split" => "arc-split",
            "zen-ghost" => "zen-ghost",
            "tri-island" => "tri-island",
            "shelf-pedestal" | "podium-shelf" => "shelf-pedestal",
            "peninsula-tab" => "peninsula-tab",
            "keycap-deck" | "mechanical-keycap" => "keycap-deck",
            "command-rail" => "command-rail",
            "magnetic-beads" => "magnetic-beads",
            "origami-prism" => "origami-prism",
            "vinyl-deck" | "vinyl-turntable" => "vinyl-deck",
            "horizon-ribbon" | "horizon-strip" => "horizon-ribbon",
            "aurora-halo" => "aurora-halo",
            "bento-bricks" => "bento-bricks",
            "leica-dial" => "leica-dial",
            "kinetic-wave" => "kinetic-wave",
            "floating-cards" => "floating-cards",
            "neon-monorail" => "neon-monorail",
            _ => "tahoe-glass",
        }
    }

    /// Looks up a [`DockStyleSpec`] by canonical or legacy ID (falls back to `tahoe-glass`).
    pub fn by_id(id: &str) -> &'static Self {
        let canonical = Self::canonical_id(id);
        for spec in DOCK_STYLES {
            if spec.id == canonical {
                return spec;
            }
        }
        &DOCK_STYLES[0]
    }

    /// Returns the logical DIP bottom height for `"Compact" | "Standard" | "Cozy"`.
    pub fn height_for_density(&self, density: &str) -> f32 {
        if density.eq_ignore_ascii_case("Compact") {
            self.bottom_heights_dip[0]
        } else if density.eq_ignore_ascii_case("Cozy") {
            self.bottom_heights_dip[2]
        } else {
            self.bottom_heights_dip[1]
        }
    }

    /// Computes concentric [`SurfaceRadii`] for this architecture at `height_dip`.
    pub fn radii_for_height(&self, height_dip: f32) -> SurfaceRadii {
        SurfaceRadii::for_dock(height_dip, self.radius_profile)
    }
}

const fn dock(
    id: &'static str,
    display_name: &'static str,
    form: (DockSilhouetteKind, MaterialKind, RadiusProfile),
    dims: ([f32; 3], f32, f32, f32, f32),
    ind: (IndicatorGeometry, f32, f32),
    extras: (bool, f32, f32),
) -> DockStyleSpec {
    DockStyleSpec {
        id,
        display_name,
        silhouette: form.0,
        default_material: form.1,
        radius_profile: form.2,
        bottom_heights_dip: dims.0,
        floating_margin_dip: dims.1,
        inner_padding_dip: dims.2,
        item_gap_dip: dims.3,
        rim_weight_dip: dims.4,
        indicator: ind.0,
        indicator_width_dip: ind.1,
        indicator_height_dip: ind.2,
        split_zones: extras.0,
        icon_elevation_dip: extras.1,
        chamfer_dip: extras.2,
    }
}

use DockSilhouetteKind as S;
use IndicatorGeometry as I;
use MaterialKind as M;
use RadiusProfile as R;

const DOCK_STYLES: &[DockStyleSpec] = &[
    dock(
        "tahoe-glass",
        "Tahoe Glass",
        (S::FloatingCapsule, M::ClearCrystal, R::Squircle),
        ([44.0, 52.0, 60.0], 8.0, 6.0, 8.0, 1.0),
        (I::Pill, 14.0, 3.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "fluent-mica",
        "Fluent Mica",
        (S::FlushBar, M::FrostedMica, R::Sharp),
        ([44.0, 52.0, 60.0], 0.0, 6.0, 6.0, 1.0),
        (I::Pill, 16.0, 3.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "linear-studio",
        "Linear Studio",
        (S::FlushBar, M::OledInk, R::Sharp),
        ([36.0, 40.0, 46.0], 0.0, 4.0, 6.0, 1.0),
        (I::Bar, 14.0, 2.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "arc-split",
        "Arc Split",
        (S::FloatingIslands, M::ClearCrystal, R::Squircle),
        ([44.0, 52.0, 60.0], 8.0, 6.0, 8.0, 1.0),
        (I::Dot, 4.0, 4.0),
        (true, 0.0, 0.0),
    ),
    dock(
        "braun-atelier",
        "Braun Atelier",
        (S::FloatingCapsule, M::OledInk, R::Sharp),
        ([44.0, 52.0, 60.0], 8.0, 6.0, 8.0, 1.0),
        (I::MachinedTick, 10.0, 2.5),
        (false, 0.0, 0.0),
    ),
    dock(
        "zen-ghost",
        "Zen Ghost",
        (S::MinimalGhost, M::ClearCrystal, R::Capsule),
        ([44.0, 52.0, 60.0], 8.0, 6.0, 10.0, 0.5),
        (I::Dot, 4.0, 4.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "tri-island",
        "Tri Island",
        (S::FloatingIslands, M::ClearCrystal, R::Capsule),
        ([50.0, 56.0, 62.0], 8.0, 6.0, 8.0, 1.0),
        (I::Pill, 12.0, 3.0),
        (true, 0.0, 0.0),
    ),
    dock(
        "shelf-pedestal",
        "Shelf Pedestal",
        (S::PedestalShelf, M::ClearCrystal, R::Squircle),
        ([50.0, 58.0, 66.0], 6.0, 6.0, 8.0, 1.0),
        (I::Pill, 14.0, 3.0),
        (false, 7.0, 0.0),
    ),
    dock(
        "peninsula-tab",
        "Peninsula Tab",
        (S::FlushPeninsula, M::ClearCrystal, R::Squircle),
        ([42.0, 48.0, 56.0], 0.0, 6.0, 8.0, 1.0),
        (I::Bar, 14.0, 2.5),
        (false, 0.0, 0.0),
    ),
    dock(
        "keycap-deck",
        "Keycap Deck",
        (S::FloatingCapsule, M::OledInk, R::Squircle),
        ([50.0, 56.0, 62.0], 8.0, 6.0, 6.0, 1.0),
        (I::Bar, 14.0, 2.5),
        (false, 0.0, 0.0),
    ),
    dock(
        "command-rail",
        "Command Rail",
        (S::RailStrip, M::FrostedMica, R::Sharp),
        ([50.0, 56.0, 62.0], 6.0, 6.0, 6.0, 1.0),
        (I::Bar, 16.0, 2.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "magnetic-beads",
        "Magnetic Beads",
        (S::FloatingCapsule, M::LiquidGlass, R::Capsule),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.0),
        (I::Dot, 5.0, 5.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "origami-prism",
        "Origami Prism",
        (S::ChamferedPrism, M::LiquidGlass, R::Sharp),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.0),
        (I::Bar, 14.0, 2.5),
        (false, 0.0, 6.0),
    ),
    dock(
        "vinyl-deck",
        "Vinyl Deck",
        (S::FloatingCapsule, M::OledInk, R::Capsule),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.0),
        (I::Dot, 5.0, 5.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "horizon-ribbon",
        "Horizon Ribbon",
        (S::FlushBar, M::ClearCrystal, R::Sharp),
        ([42.0, 48.0, 56.0], 0.0, 6.0, 8.0, 1.0),
        (I::Bar, 16.0, 2.5),
        (false, 0.0, 0.0),
    ),
    dock(
        "aurora-halo",
        "Aurora Halo",
        (S::FloatingCapsule, M::LiquidGlass, R::Capsule),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.25),
        (I::Glow, 16.0, 3.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "bento-bricks",
        "Bento Bricks",
        (S::FloatingIslands, M::PorcelainMatte, R::Squircle),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.0),
        (I::Pill, 12.0, 3.0),
        (true, 0.0, 0.0),
    ),
    dock(
        "leica-dial",
        "Leica Dial",
        (S::FloatingCapsule, M::OledInk, R::Sharp),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.0),
        (I::MachinedTick, 10.0, 2.5),
        (false, 0.0, 0.0),
    ),
    dock(
        "kinetic-wave",
        "Kinetic Wave",
        (S::FloatingCapsule, M::LiquidGlass, R::Capsule),
        ([50.0, 56.0, 64.0], 8.0, 6.0, 8.0, 1.0),
        (I::Pill, 14.0, 3.0),
        (false, 0.0, 0.0),
    ),
    dock(
        "floating-cards",
        "Floating Cards",
        (S::FloatingIslands, M::LiquidGlass, R::Squircle),
        ([52.0, 58.0, 66.0], 10.0, 6.0, 8.0, 1.0),
        (I::Pill, 14.0, 3.0),
        (true, 0.0, 0.0),
    ),
    dock(
        "neon-monorail",
        "Neon Monorail",
        (S::RailStrip, M::OledInk, R::Sharp),
        ([52.0, 58.0, 66.0], 6.0, 6.0, 8.0, 1.0),
        (I::Glow, 16.0, 2.5),
        (false, 0.0, 0.0),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::models::{compute_dock_reserved_work_area_for_arch, PhysicalRect};
    use std::collections::HashSet;

    #[test]
    fn all_21_dock_styles_and_legacy_aliases_match_work_area_physics() {
        let styles = DockStyleSpec::all();
        assert_eq!(styles.len(), 21);
        let mut ids = HashSet::new();
        let mon = PhysicalRect::new(0, 0, 2560, 1440);
        for spec in styles {
            assert!(ids.insert(spec.id), "duplicate dock style id {}", spec.id);
            assert_eq!(DockStyleSpec::by_id(spec.id).id, spec.id);
            for density in ["Compact", "Standard", "Cozy"] {
                let expected = spec.height_for_density(density);
                let wa = compute_dock_reserved_work_area_for_arch(
                    mon, 1.0, "Bottom", 100, true, density, spec.id,
                );
                assert_eq!(mon.bottom() - wa.bottom(), expected as i32);

                let (auto_thick, auto_ico) =
                    aurora_core::dock_resolved_dimensions_dip(spec.id, density, 100, 0);
                assert!((auto_thick - expected).abs() < 0.01);
                let expected_ico =
                    (expected - spec.inner_padding_dip * 2.0 - 4.0).clamp(24.0, 56.0);
                assert!((auto_ico - expected_ico).abs() < 0.01);

                for pct in [0, 44, 50, 66, 78, 90, 92] {
                    let (t, i) =
                        aurora_core::dock_resolved_dimensions_dip(spec.id, density, 100, pct);
                    assert!(
                        (t - expected).abs() < 0.01,
                        "style={} density={} pct={pct}: thick={t} must remain {expected}",
                        spec.id,
                        density
                    );
                    let max_inside = (t - 4.0).max(20.0);
                    assert!(
                        (16.0..=max_inside).contains(&i),
                        "style={} density={} pct={pct}: ico={i} outside 16..={max_inside}",
                        spec.id,
                        density
                    );
                }
            }
        }
        for (legacy, canonical) in [
            ("nothing-hardware", "braun-atelier"),
            ("vision-orb", "tahoe-glass"),
            ("swiss-editorial", "linear-studio"),
            ("cockpit-hud", "linear-studio"),
            ("fluent-aurora", "fluent-mica"),
        ] {
            assert_eq!(DockStyleSpec::canonical_id(legacy), canonical);
            assert_eq!(DockStyleSpec::by_id(legacy).id, canonical);
        }
    }
}
