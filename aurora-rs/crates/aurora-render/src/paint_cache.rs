use std::collections::HashMap;
use std::hash::Hash;

use aurora_core::Color;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory1, ID2D1GeometrySink, ID2D1LinearGradientBrush,
    ID2D1PathGeometry, ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
};

/// Maximum cached gradient brushes (linear + radial combined) per `PaintCache`.
pub const MAX_GRADIENT_CACHE_ENTRIES: usize = 64;
/// Maximum cached static `ID2D1PathGeometry` entries per `PaintCache`.
pub const MAX_GEOMETRY_CACHE_ENTRIES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct QuantizedStop {
    pos_milli: u16,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl QuantizedStop {
    fn from_pair(pos: f32, c: Color) -> Self {
        Self {
            pos_milli: (pos.clamp(0.0, 1.0) * 1000.0).round() as u16,
            r: (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            a: (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GradientCacheKey {
    is_radial: bool,
    stop_count: u8,
    stops: [QuantizedStop; 4],
}

impl GradientCacheKey {
    fn from_stops(is_radial: bool, input: &[(f32, Color)]) -> Self {
        let count = input.len().min(4);
        let zero = QuantizedStop {
            pos_milli: 0,
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        };
        let mut stops = [zero; 4];
        for (dst, &(pos, col)) in stops.iter_mut().zip(input.iter()).take(count) {
            *dst = QuantizedStop::from_pair(pos, col);
        }
        Self {
            is_radial,
            stop_count: count as u8,
            stops,
        }
    }
}

enum CachedGradient {
    Linear(ID2D1LinearGradientBrush),
    Radial(ID2D1RadialGradientBrush),
}

/// Deterministic bounded LRU map using a monotonic access counter (safe Rust, zero unsafe links).
pub(crate) struct BoundedLru<K, V> {
    capacity: usize,
    tick: u64,
    entries: HashMap<K, (u64, V)>,
}

impl<K: Eq + Hash + Clone, V> BoundedLru<K, V> {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            tick: 0,
            entries: HashMap::with_capacity(capacity.min(256)),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn capacity(&self) -> usize {
        self.capacity
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.tick = 0;
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<&V> {
        let next = self.next_tick();
        if let Some((last_used, val)) = self.entries.get_mut(key) {
            *last_used = next;
            return Some(val);
        }
        None
    }

    pub(crate) fn insert(&mut self, key: K, value: V) -> Option<(K, V)> {
        let next = self.next_tick();
        if let Some(slot) = self.entries.get_mut(&key) {
            *slot = (next, value);
            return None;
        }
        let evicted = if self.entries.len() >= self.capacity {
            self.evict_lru()
        } else {
            None
        };
        self.entries.insert(key, (next, value));
        evicted
    }

    pub(crate) fn evict_lru(&mut self) -> Option<(K, V)> {
        let oldest_key = self
            .entries
            .iter()
            .min_by_key(|(_, (used, _))| *used)
            .map(|(k, _)| k.clone())?;
        self.entries
            .remove(&oldest_key)
            .map(|(_, v)| (oldest_key, v))
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }
}

fn to_d2d_color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

/// Zero-allocation COM brush & geometry cache bound to one `ID2D1DeviceContext`.
/// - Single reusable mutable `ID2D1SolidColorBrush` updated via `SetColor()` (0 per-draw allocs).
/// - Bounded LRU cache of linear & radial gradient brushes (cap 64), reusing stop collections
///   and updating start/end/center coordinates in place.
/// - Bounded LRU cache of static `ID2D1PathGeometry` shapes (cap 128).
pub struct PaintCache {
    solid_brush: Option<ID2D1SolidColorBrush>,
    solid_alloc_count: u64,
    solid_reuse_count: u64,
    gradients: BoundedLru<GradientCacheKey, CachedGradient>,
    geometries: BoundedLru<u64, ID2D1PathGeometry>,
}

impl Default for PaintCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PaintCache {
    pub fn new() -> Self {
        Self {
            solid_brush: None,
            solid_alloc_count: 0,
            solid_reuse_count: 0,
            gradients: BoundedLru::new(MAX_GRADIENT_CACHE_ENTRIES),
            geometries: BoundedLru::new(MAX_GEOMETRY_CACHE_ENTRIES),
        }
    }

    /// Clears every GPU COM resource (mandatory on device loss or target recreation).
    pub fn clear(&mut self) {
        self.solid_brush = None;
        self.gradients.clear();
        self.geometries.clear();
    }

    pub fn solid_alloc_count(&self) -> u64 {
        self.solid_alloc_count
    }

    pub fn solid_reuse_count(&self) -> u64 {
        self.solid_reuse_count
    }

    pub fn gradient_cache_len(&self) -> usize {
        self.gradients.len()
    }

    pub fn geometry_cache_len(&self) -> usize {
        self.geometries.len()
    }

    /// Returns the single reusable `ID2D1SolidColorBrush`, mutating its color in place via
    /// `SetColor` with zero COM allocations after initial creation.
    pub fn solid_brush(
        &mut self,
        dc: &ID2D1DeviceContext,
        color: Color,
    ) -> Option<ID2D1SolidColorBrush> {
        let d2d = to_d2d_color(color);
        if let Some(brush) = &self.solid_brush {
            // SAFETY: `brush` is a valid COM `ID2D1SolidColorBrush` created for `dc`; `SetColor`
            // mutates its RGBA value in place without allocating.
            unsafe {
                brush.SetColor(&d2d);
            }
            self.solid_reuse_count = self.solid_reuse_count.saturating_add(1);
            return Some(brush.clone());
        }
        // SAFETY: `dc` is an initialized Direct2D device context; `d2d` is a valid `D2D1_COLOR_F`.
        let created = unsafe { dc.CreateSolidColorBrush(&d2d, None).ok()? };
        self.solid_alloc_count = self.solid_alloc_count.saturating_add(1);
        self.solid_brush = Some(created.clone());
        Some(created)
    }

    /// Returns a cached `ID2D1LinearGradientBrush` (cap 64 LRU) with updated start/end points.
    pub fn linear_gradient_brush(
        &mut self,
        dc: &ID2D1DeviceContext,
        start: (f32, f32),
        end: (f32, f32),
        stops: &[(f32, Color)],
    ) -> Option<ID2D1LinearGradientBrush> {
        if stops.len() < 2 {
            return None;
        }
        let key = GradientCacheKey::from_stops(false, stops);
        let sp = D2D_POINT_2F {
            x: start.0,
            y: start.1,
        };
        let ep = D2D_POINT_2F { x: end.0, y: end.1 };

        if let Some(CachedGradient::Linear(brush)) = self.gradients.get(&key) {
            // SAFETY: `brush` is a valid COM linear gradient brush on `dc`; updating endpoints
            // requires no COM allocations.
            unsafe {
                brush.SetStartPoint(sp);
                brush.SetEndPoint(ep);
            }
            return Some(brush.clone());
        }

        let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .take(4)
            .map(|&(pos, col)| D2D1_GRADIENT_STOP {
                position: pos.clamp(0.0, 1.0),
                color: to_d2d_color(col),
            })
            .collect();
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: sp,
            endPoint: ep,
        };
        // SAFETY: `dc` is a valid Direct2D render target/device context and `d2d_stops` is
        // non-empty with valid float stops.
        let brush = unsafe {
            let coll = ID2D1RenderTarget::CreateGradientStopCollection(
                dc,
                &d2d_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
            .ok()?;
            dc.CreateLinearGradientBrush(&props, None, &coll).ok()?
        };
        let _ = self
            .gradients
            .insert(key, CachedGradient::Linear(brush.clone()));
        Some(brush)
    }

    /// Returns a cached `ID2D1RadialGradientBrush` (cap 64 LRU) with updated center and radii.
    pub fn radial_gradient_brush(
        &mut self,
        dc: &ID2D1DeviceContext,
        center: (f32, f32),
        rx: f32,
        ry: f32,
        stops: &[(f32, Color)],
    ) -> Option<ID2D1RadialGradientBrush> {
        if stops.len() < 2 || rx <= 0.0 || ry <= 0.0 {
            return None;
        }
        let key = GradientCacheKey::from_stops(true, stops);
        let cp = D2D_POINT_2F {
            x: center.0,
            y: center.1,
        };

        if let Some(CachedGradient::Radial(brush)) = self.gradients.get(&key) {
            // SAFETY: `brush` is a valid COM radial gradient brush on `dc`.
            unsafe {
                brush.SetCenter(cp);
                brush.SetRadiusX(rx);
                brush.SetRadiusY(ry);
            }
            return Some(brush.clone());
        }

        let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .take(4)
            .map(|&(pos, col)| D2D1_GRADIENT_STOP {
                position: pos.clamp(0.0, 1.0),
                color: to_d2d_color(col),
            })
            .collect();
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: cp,
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: rx,
            radiusY: ry,
        };
        // SAFETY: `dc` is a valid Direct2D render target/device context and `d2d_stops` is valid.
        let brush = unsafe {
            let coll = ID2D1RenderTarget::CreateGradientStopCollection(
                dc,
                &d2d_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
            .ok()?;
            dc.CreateRadialGradientBrush(&props, None, &coll).ok()?
        };
        let _ = self
            .gradients
            .insert(key, CachedGradient::Radial(brush.clone()));
        Some(brush)
    }

    /// Returns a cached static `ID2D1PathGeometry` (cap 128 LRU), constructing it on cache miss.
    pub fn path_geometry<F>(
        &mut self,
        factory: &ID2D1Factory1,
        key: u64,
        build: F,
    ) -> Option<ID2D1PathGeometry>
    where
        F: FnOnce(&ID2D1GeometrySink),
    {
        if let Some(geo) = self.geometries.get(&key) {
            return Some(geo.clone());
        }
        // SAFETY: `factory` is a valid `ID2D1Factory1`; `Open` creates a sink that must be closed
        // before returning the finalized immutable `ID2D1PathGeometry`.
        let geo = unsafe {
            let geo: ID2D1PathGeometry = factory.CreatePathGeometry().ok()?.into();
            let sink = geo.Open().ok()?;
            build(&sink);
            sink.Close().ok()?;
            geo
        };
        let _ = self.geometries.insert(key, geo.clone());
        Some(geo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_lru_enforces_capacity_and_evicts_least_recently_used() {
        let mut lru = BoundedLru::new(3);
        assert_eq!(lru.capacity(), 3);
        assert!(lru.insert(1u32, "a").is_none());
        assert!(lru.insert(2u32, "b").is_none());
        assert!(lru.insert(3u32, "c").is_none());
        // Touch key 1 so key 2 becomes LRU
        assert_eq!(lru.get(&1), Some(&"a"));
        let evicted = lru.insert(4u32, "d");
        assert_eq!(evicted, Some((2u32, "b")));
        assert_eq!(lru.len(), 3);
        assert!(lru.get(&2).is_none());
        assert_eq!(lru.get(&1), Some(&"a"));
        assert_eq!(lru.get(&4), Some(&"d"));
    }

    #[test]
    fn gradient_and_geometry_caps_match_specification() {
        let cache = PaintCache::new();
        assert_eq!(cache.gradients.capacity(), 64);
        assert_eq!(cache.geometries.capacity(), 128);
    }
}
