//! Analytical closed-form second-order harmonic spring physics for 60/120/144/240 Hz GPU motion.
//!
//! Evaluates underdamped (`zeta < 1`), critically damped (`zeta == 1`), and overdamped (`zeta > 1`)
//! regimes in exact closed form (`f64`), with zero numerical drift across monitor refresh rates,
//! rest-only pixel snapping (`snap_if_rest`), reduced-motion instant settle (`SPI_GETCLIENTAREAANIMATION`),
//! and deterministic zero-CPU settling.

use serde::{Deserialize, Serialize};

const CRITICAL_ZETA_EPS: f64 = 1e-6;

/// Damping regime of a second-order harmonic spring (`zeta = damping / (2 * sqrt(stiffness))`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DampingRegime {
    Underdamped,
    CriticallyDamped,
    Overdamped,
}

/// User and OS motion preference (`SPI_GETCLIENTAREAANIMATION` + Aurora Eco/Focus overrides).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MotionPreference {
    pub reduced_motion: bool,
}

impl MotionPreference {
    pub const fn from_system(
        client_area_animations_enabled: bool,
        aurora_reduced_motion: bool,
    ) -> Self {
        Self {
            reduced_motion: !client_area_animations_enabled || aurora_reduced_motion,
        }
    }
}

/// The six canonical Aurora Crystal v9 spring presets (`DESIGN_SYSTEM.md` §6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpringPreset {
    TactilePress,
    MicroSnap,
    FluidMorph,
    IslandBloom,
    GentleSettle,
    MagneticFollow,
}

impl SpringPreset {
    pub const ALL: [Self; 6] = [
        Self::TactilePress,
        Self::MicroSnap,
        Self::FluidMorph,
        Self::IslandBloom,
        Self::GentleSettle,
        Self::MagneticFollow,
    ];

    const fn params(self) -> (f32, f32, u32) {
        match self {
            Self::TactilePress => (36.0, 1.00, 105),
            Self::MicroSnap => (32.0, 0.90, 155),
            Self::FluidMorph => (26.0, 0.85, 210),
            Self::IslandBloom => (22.0, 0.82, 255),
            Self::GentleSettle => (16.0, 1.00, 310),
            Self::MagneticFollow => (48.0, 0.92, 85),
        }
    }

    pub const fn omega(self) -> f32 {
        self.params().0
    }

    pub const fn zeta(self) -> f32 {
        self.params().1
    }

    pub const fn approx_settle_ms(self) -> u32 {
        self.params().2
    }

    pub const fn config(self) -> SpringConfig {
        match self {
            Self::TactilePress => SpringConfig::TACTILE_PRESS,
            Self::MicroSnap => SpringConfig::MICRO_SNAP,
            Self::FluidMorph => SpringConfig::FLUID_MORPH,
            Self::IslandBloom => SpringConfig::ISLAND_BLOOM,
            Self::GentleSettle => SpringConfig::GENTLE_SETTLE,
            Self::MagneticFollow => SpringConfig::MAGNETIC_FOLLOW,
        }
    }
}

/// Parameters for a unit-mass damped harmonic oscillator (`x'' + damping * x' + stiffness * x = 0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub precision: f32,
}

impl SpringConfig {
    // Legacy v8.4.9 presets (preserved for 100% backward compatibility)
    pub const DROPLET_MORPH: Self = Self {
        stiffness: 360.0,
        damping: 29.0,
        precision: 0.08,
    };
    pub const SNAPPY: Self = Self {
        stiffness: 460.0,
        damping: 38.0,
        precision: 0.002,
    };
    pub const BLOOM: Self = Self {
        stiffness: 310.0,
        damping: 25.0,
        precision: 0.004,
    };
    pub const OSD_BAR: Self = Self {
        stiffness: 520.0,
        damping: 42.0,
        precision: 0.05,
    };

    // Aurora Crystal v9 canonical presets (DESIGN_SYSTEM.md §6.1)
    pub const TACTILE_PRESS: Self = Self::from_frequency_damping(36.0, 1.00, 0.002);
    pub const MICRO_SNAP: Self = Self::from_frequency_damping(32.0, 0.90, 0.002);
    pub const FLUID_MORPH: Self = Self::from_frequency_damping(26.0, 0.85, 0.01);
    pub const ISLAND_BLOOM: Self = Self::from_frequency_damping(22.0, 0.82, 0.005);
    pub const GENTLE_SETTLE: Self = Self::from_frequency_damping(16.0, 1.00, 0.005);
    pub const MAGNETIC_FOLLOW: Self = Self::from_frequency_damping(48.0, 0.92, 0.005);

    pub const fn from_frequency_damping(omega: f32, zeta: f32, precision: f32) -> Self {
        Self {
            stiffness: omega * omega,
            damping: 2.0 * zeta * omega,
            precision,
        }
    }

    pub const fn with_precision(self, precision: f32) -> Self {
        Self { precision, ..self }
    }

    pub fn omega(&self) -> f32 {
        if self.stiffness.is_finite() && self.stiffness > 0.0 {
            self.stiffness.sqrt()
        } else {
            0.0
        }
    }

    pub fn zeta(&self) -> f32 {
        let w = self.omega();
        if w > 0.0 && self.damping.is_finite() {
            (self.damping / (2.0 * w)).max(0.0)
        } else {
            1.0
        }
    }

    pub fn damping_regime(&self) -> DampingRegime {
        let (k, c) = (f64::from(self.stiffness), f64::from(self.damping));
        if !k.is_finite() || !c.is_finite() || k <= 0.0 {
            return DampingRegime::CriticallyDamped;
        }
        let zeta = (c / (2.0 * k.sqrt())).max(0.0);
        if (zeta - 1.0).abs() <= CRITICAL_ZETA_EPS {
            DampingRegime::CriticallyDamped
        } else if zeta < 1.0 {
            DampingRegime::Underdamped
        } else {
            DampingRegime::Overdamped
        }
    }
}

/// Evaluates exact closed-form damped harmonic motion in `f64` precision.
fn solve_closed_form(x0: f64, v0: f64, stiffness: f64, damping: f64, dt: f64) -> (f64, f64) {
    if !stiffness.is_finite() || !damping.is_finite() || stiffness <= 0.0 || dt <= 0.0 {
        return (0.0, 0.0);
    }
    let omega = stiffness.sqrt();
    let zeta = (damping / (2.0 * omega)).max(0.0);

    if (zeta - 1.0).abs() <= CRITICAL_ZETA_EPS {
        let decay = (-omega * dt).exp();
        let b = v0 + omega * x0;
        (decay * (x0 + b * dt), decay * (v0 - omega * b * dt))
    } else if zeta < 1.0 {
        let alpha = zeta * omega;
        let omega_d = omega * (1.0 - zeta * zeta).sqrt();
        let decay = (-alpha * dt).exp();
        let (sin_wt, cos_wt) = (omega_d * dt).sin_cos();
        let b = (v0 + alpha * x0) / omega_d;
        let x = decay * (x0 * cos_wt + b * sin_wt);
        let v = decay * (v0 * cos_wt - ((alpha * v0 + stiffness * x0) / omega_d) * sin_wt);
        (x, v)
    } else {
        let disc = (zeta * zeta - 1.0).sqrt();
        let r2 = -omega * (zeta + disc);
        let r1 = stiffness / r2;
        let diff = r1 - r2;
        if diff.abs() <= 1e-12 {
            let decay = (-omega * dt).exp();
            let b = v0 + omega * x0;
            return (decay * (x0 + b * dt), decay * (v0 - omega * b * dt));
        }
        let c1 = (v0 - r2 * x0) / diff;
        let c2 = x0 - c1;
        let (e1, e2) = ((r1 * dt).exp(), (r2 * dt).exp());
        (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }
}

/// Rest-only logical pixel snapping: rounds `val` ONLY when `velocity == 0.0`.
#[inline]
pub fn snap_if_rest(val: f32, velocity: f32) -> f32 {
    if velocity == 0.0 {
        val.round()
    } else {
        val
    }
}

/// Rest-only physical device-pixel snapping at `dpi_scale` (e.g. `1.25` at 125% DPI).
#[inline]
pub fn snap_if_rest_dpi(val: f32, velocity: f32, dpi_scale: f32) -> f32 {
    if velocity == 0.0 && dpi_scale.is_finite() && dpi_scale > 0.0 {
        (val * dpi_scale).round() / dpi_scale
    } else {
        val
    }
}

/// 1D analytical closed-form damped harmonic spring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub config: SpringConfig,
}

impl Spring {
    pub const fn new(initial: f32, config: SpringConfig) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            config,
        }
    }

    pub const fn from_preset(initial: f32, preset: SpringPreset) -> Self {
        Self::new(initial, preset.config())
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        let eps = self.config.precision.abs();
        (self.target - self.value).abs() <= eps && self.velocity.abs() <= eps * 4.0
    }

    /// Purely evaluates `(value, velocity)` after `dt_sec` seconds without mutating state.
    pub fn sample_at(&self, dt_sec: f32) -> (f32, f32) {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return (self.value, self.velocity);
        }
        if self.is_settled() {
            return (self.target, 0.0);
        }
        let target = f64::from(self.target);
        let (x, v) = solve_closed_form(
            f64::from(self.value) - target,
            f64::from(self.velocity),
            f64::from(self.config.stiffness),
            f64::from(self.config.damping),
            f64::from(dt_sec),
        );
        let (next_val, next_vel) = ((target + x) as f32, v as f32);
        if !next_val.is_finite() || !next_vel.is_finite() {
            (self.target, 0.0)
        } else {
            (next_val, next_vel)
        }
    }

    /// Advances the spring by `dt_sec`. Returns `true` if animating, `false` once settled.
    pub fn step(&mut self, dt_sec: f32) -> bool {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return !self.is_settled();
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        if dt_sec == 0.0 {
            return true;
        }
        let (next_val, next_vel) = self.sample_at(dt_sec);
        self.value = next_val;
        self.velocity = next_vel;
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }

    /// Advances the spring or settles immediately to `target` when `reduced_motion` is active.
    pub fn step_with_motion(&mut self, dt_sec: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.snap(self.target);
            false
        } else {
            self.step(dt_sec)
        }
    }

    #[inline]
    pub fn snap_if_rest(&self) -> f32 {
        snap_if_rest(self.value, self.velocity)
    }

    #[inline]
    pub fn snap_if_rest_dpi(&self, dpi_scale: f32) -> f32 {
        snap_if_rest_dpi(self.value, self.velocity, dpi_scale)
    }
}

/// Coupled 2D analytical closed-form spring for island bounds, drag-reorder, and surface motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring2D {
    pub x: Spring,
    pub y: Spring,
}

impl Spring2D {
    pub const fn new(x: f32, y: f32, config: SpringConfig) -> Self {
        Self {
            x: Spring::new(x, config),
            y: Spring::new(y, config),
        }
    }
    pub const fn from_preset(x: f32, y: f32, preset: SpringPreset) -> Self {
        Self::new(x, y, preset.config())
    }
    pub fn set_target(&mut self, x: f32, y: f32) {
        self.x.set_target(x);
        self.y.set_target(y);
    }
    pub fn snap(&mut self, x: f32, y: f32) {
        self.x.snap(x);
        self.y.snap(y);
    }
    pub const fn value(&self) -> (f32, f32) {
        (self.x.value, self.y.value)
    }
    pub const fn target(&self) -> (f32, f32) {
        (self.x.target, self.y.target)
    }
    pub const fn velocity(&self) -> (f32, f32) {
        (self.x.velocity, self.y.velocity)
    }
    pub fn is_settled(&self) -> bool {
        self.x.is_settled() && self.y.is_settled()
    }
    pub fn step(&mut self, dt_sec: f32) -> bool {
        let ax = self.x.step(dt_sec);
        let ay = self.y.step(dt_sec);
        ax || ay
    }
    pub fn step_with_motion(&mut self, dt_sec: f32, reduced_motion: bool) -> bool {
        let ax = self.x.step_with_motion(dt_sec, reduced_motion);
        let ay = self.y.step_with_motion(dt_sec, reduced_motion);
        ax || ay
    }
    #[inline]
    pub fn snap_if_rest(&self) -> (f32, f32) {
        (self.x.snap_if_rest(), self.y.snap_if_rest())
    }
    #[inline]
    pub fn snap_if_rest_dpi(&self, dpi_scale: f32) -> (f32, f32) {
        (
            self.x.snap_if_rest_dpi(dpi_scale),
            self.y.snap_if_rest_dpi(dpi_scale),
        )
    }
}

/// Zero-Drift Fitts's Law parabolic hover elevation curve.
pub fn fitts_hover_scale(
    cursor_pos: f32,
    item_center: f32,
    radius_px: f32,
    strength_0_to_1: f32,
    in_accordion: bool,
) -> f32 {
    if strength_0_to_1 <= 0.02 || radius_px <= 1.0 {
        return 1.0;
    }
    let dist = (cursor_pos - item_center).abs();
    if dist >= radius_px {
        return 1.0;
    }
    let t = 1.0 - (dist / radius_px);
    let smooth = t * t * (3.0 - 2.0 * t);
    let max_add = if in_accordion {
        (strength_0_to_1 * 0.16).min(0.11)
    } else {
        (strength_0_to_1 * 0.22).min(0.16)
    };
    1.0 + max_add * smooth
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_smoothly_and_settles_to_zero_cpu() {
        let mut s = Spring::new(0.0, SpringConfig::DROPLET_MORPH);
        s.set_target(100.0);
        let mut ticks = 0;
        while s.step(1.0 / 120.0) && ticks < 240 {
            ticks += 1;
        }
        assert!(ticks < 120 && s.is_settled() && s.value == 100.0 && s.velocity == 0.0);
    }

    #[test]
    fn fitts_curve_peaks_at_center_and_vanishes_outside_radius() {
        let peak = fitts_hover_scale(500.0, 500.0, 92.0, 0.5, false);
        let mid = fitts_hover_scale(546.0, 500.0, 92.0, 0.5, false);
        assert!(
            peak > mid && mid > 1.0 && fitts_hover_scale(600.0, 500.0, 92.0, 0.5, false) == 1.0
        );
    }

    #[test]
    fn analytical_semigroup_has_zero_drift_across_refresh_rates() {
        for zeta in [0.70_f32, 1.00, 1.65] {
            let cfg = SpringConfig::from_frequency_damping(26.0, zeta, 1e-6);
            let probe = Spring {
                value: 0.0,
                target: 100.0,
                velocity: 12.5,
                config: cfg,
            };
            let (ref_val, ref_vel) = probe.sample_at(0.25);
            for (n, dt) in [
                (15, 1.0 / 60.0),
                (30, 1.0 / 120.0),
                (36, 1.0 / 144.0),
                (60, 1.0 / 240.0),
            ] {
                let mut s = probe;
                for _ in 0..n {
                    s.step(dt);
                }
                assert!((s.value - ref_val).abs() < 1e-3 && (s.velocity - ref_vel).abs() < 1e-2);
            }
        }
    }

    #[test]
    fn all_three_regimes_presets_snap_and_reduced_motion_work() {
        let under = SpringConfig::from_frequency_damping(22.0, 0.5, 0.001);
        let crit = SpringConfig::from_frequency_damping(24.0, 1.0, 0.001);
        let over = SpringConfig::from_frequency_damping(24.0, 2.2, 0.001);
        assert_eq!(under.damping_regime(), DampingRegime::Underdamped);
        assert_eq!(crit.damping_regime(), DampingRegime::CriticallyDamped);
        assert_eq!(over.damping_regime(), DampingRegime::Overdamped);

        let (mut su, mut sc, mut so) = (
            Spring::new(0.0, under),
            Spring::new(0.0, crit),
            Spring::new(0.0, over),
        );
        su.set_target(100.0);
        sc.set_target(100.0);
        so.set_target(100.0);
        assert!(so.sample_at(0.10).0 < sc.sample_at(0.10).0);
        let (mut max_u, mut prev_c) = (0.0_f32, -1.0_f32);
        for _ in 0..1200 {
            su.step(1.0 / 240.0);
            sc.step(1.0 / 240.0);
            so.step(1.0 / 240.0);
            max_u = max_u.max(su.value);
            assert!(
                sc.value <= 100.0 + 1e-4 && sc.value >= prev_c - 1e-4 && so.value <= 100.0 + 1e-4
            );
            prev_c = sc.value;
        }
        assert!(max_u > 105.0 && su.is_settled() && sc.is_settled() && so.is_settled());

        assert_eq!(SpringPreset::ALL.len(), 6);
        for preset in SpringPreset::ALL {
            let cfg = preset.config();
            assert!(
                (cfg.omega() - preset.omega()).abs() < 1e-4
                    && (cfg.zeta() - preset.zeta()).abs() < 1e-4
            );
            let mut s = Spring::from_preset(0.0, preset);
            s.set_target(1.0);
            let (mut ticks, mut max_v) = (0, 0.0_f32);
            while s.step(1.0 / 120.0) && ticks < 240 {
                ticks += 1;
                max_v = max_v.max(s.value);
            }
            assert!(
                s.is_settled() && s.value == 1.0 && (preset.zeta() < 1.0 || max_v <= 1.0 + 1e-5)
            );
        }
        assert_eq!(snap_if_rest(42.37, 1.5), 42.37);
        assert_eq!(snap_if_rest(42.37, 0.0), 42.0);
        assert!((snap_if_rest_dpi(42.37, 0.0, 1.25) - 42.4).abs() < 1e-5);

        let pref = MotionPreference::from_system(false, false);
        let mut s2 = Spring2D::from_preset(0.0, 0.0, SpringPreset::FluidMorph);
        s2.set_target(320.4, 64.6);
        assert!(!s2.step_with_motion(1.0 / 120.0, pref.reduced_motion));
        assert_eq!(s2.snap_if_rest(), (320.0, 65.0));
        let mut guard = Spring::from_preset(5.0, SpringPreset::MicroSnap);
        guard.set_target(25.0);
        assert!(guard.step(f32::NAN) && guard.step(-0.1) && guard.value == 5.0);
    }
}
