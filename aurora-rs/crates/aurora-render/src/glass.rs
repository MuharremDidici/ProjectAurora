use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use aurora_core::{Color, ColorMode};
use aurora_design::{MaterialKind, MaterialSpec, EFFECT_GRAPH_DEBOUNCE_MS};
use windows::core::{IUnknown, Interface};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionDevice2};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionColorBrush, CompositionGeometricClip,
    CompositionRoundedRectangleGeometry, Compositor, ContainerVisual, SpriteVisual, Visual,
};

#[path = "glass_blur.rs"]
pub mod glass_blur;

use glass_blur::{ensure_thread_dispatcher_queue, to_winrt_color};

pub use crate::glass_guard::{
    is_os_high_contrast, is_rdp_session, is_windows_transparency_enabled, probe_glass_environment,
    GlassDegradeReason, GlassEnvironment, GlassPolicy, StaticGlassPolicy,
};

#[cfg(test)]
pub(crate) type SlotDebugMetrics = ((f32, f32), (f32, f32), f32);

/// Maximum simultaneous pooled WinRT glass backdrop rectangles per overlay HWND
/// (supports `Unified`, `ArcSplit` 2-island, `Split3Zone` / `TriIsland` 3-island, and up to 4).
pub const MAX_GLASS_RECTS: usize = 4;

/// Debounce interval for structural WinRT Composition backdrop/effect rebuilds (`150 ms`).
pub const EFFECT_REBUILD_DEBOUNCE: Duration =
    Duration::from_millis(EFFECT_GRAPH_DEBOUNCE_MS as u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StructuralGlassSig {
    kind: MaterialKind,
    blur_tenths: u16,
    sat_hundredths: u16,
    live_backdrop: bool,
}

impl StructuralGlassSig {
    fn from_spec(spec: &MaterialSpec, live_backdrop: bool) -> Self {
        let sigma = if spec.blur_sigma.is_finite() {
            spec.blur_sigma.clamp(0.0, 32.0)
        } else {
            0.0
        };
        Self {
            kind: spec.kind,
            blur_tenths: (sigma * 10.0).round() as u16,
            sat_hundredths: (spec.saturation.clamp(0.0, 4.0) * 100.0).round() as u16,
            live_backdrop,
        }
    }

    fn blur_sigma(self) -> f32 {
        f32::from(self.blur_tenths) / 10.0
    }
}

/// Outcome of applying a `MaterialSpec` to `OpticalGlassHost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassUpdateOutcome {
    /// Geometry and/or paint tint updated immediately without rebuilding the backdrop graph.
    PaintOnly,
    /// Structural backdrop graph was rebuilt immediately.
    RebuiltBackdrop,
    /// Structural rebuild was queued to obey the `150 ms` effect-rebuild debounce window.
    Debounced,
    /// Live glass degraded cleanly to opaque fallback (`PorcelainMatte` / `OledInk` / High Contrast).
    DegradedOpaque,
}

struct GlassSlot {
    visual: SpriteVisual,
    clip_geometry: CompositionRoundedRectangleGeometry,
    _clip: CompositionGeometricClip,
    offset_px: (f32, f32),
    bounds_px: (f32, f32),
    radius_px: f32,
}

impl GlassSlot {
    fn new(compositor: &Compositor, brush: &CompositionBrush) -> Result<Self> {
        let visual = compositor.CreateSpriteVisual()?;
        let clip_geometry = compositor.CreateRoundedRectangleGeometry()?;
        let clip = compositor.CreateGeometricClipWithGeometry(&clip_geometry)?;
        visual.SetClip(&clip)?;
        visual.SetBrush(brush)?;
        let z2 = Vector2::default();
        visual.SetOffset(Vector3::default())?;
        visual.SetSize(z2)?;
        clip_geometry.SetOffset(z2)?;
        clip_geometry.SetSize(z2)?;
        clip_geometry.SetCornerRadius(z2)?;
        Ok(Self {
            visual,
            clip_geometry,
            _clip: clip,
            offset_px: (0.0, 0.0),
            bounds_px: (0.0, 0.0),
            radius_px: 0.0,
        })
    }

    fn apply_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32) -> Result<bool> {
        let changed = (x - self.offset_px.0).abs() > 0.01
            || (y - self.offset_px.1).abs() > 0.01
            || (w - self.bounds_px.0).abs() > 0.01
            || (h - self.bounds_px.1).abs() > 0.01
            || (rad - self.radius_px).abs() > 0.01;
        if !changed {
            return Ok(false);
        }
        self.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
        self.visual.SetSize(Vector2 { X: w, Y: h })?;
        self.clip_geometry.SetOffset(Vector2 { X: 0.0, Y: 0.0 })?;
        self.clip_geometry.SetSize(Vector2 { X: w, Y: h })?;
        self.clip_geometry
            .SetCornerRadius(Vector2 { X: rad, Y: rad })?;
        self.offset_px = (x, y);
        self.bounds_px = (w, h);
        self.radius_px = rad;
        Ok(true)
    }
}

/// Pure Native `Windows.UI.Composition` Layer-0 optical backdrop host (`DESIGN_SYSTEM.md` §3).
/// Attaches `Compositor` + `DesktopWindowTarget` (`istopmost = false`) + a pooled `ContainerVisual`
/// holding up to [`MAX_GLASS_RECTS`] rounded `SpriteVisual` backdrops sharing ONE `HostBackdropBrush`
/// (giving full-richness optical glass to `Unified`, `ArcSplit`, and `Split3Zone` / `TriIsland` alike).
pub struct OpticalGlassHost {
    _dispatcher_queue: Option<IUnknown>,
    compositor: Compositor,
    _target: DesktopWindowTarget,
    _root_container: ContainerVisual,
    slots: Vec<GlassSlot>,
    fallback_brush: CompositionColorBrush,
    active_rects: usize,
    live_backdrop_active: bool,
    blur_effect_active: bool,
    applied_blur_sigma: f32,
    last_structural: Option<StructuralGlassSig>,
    last_rebuild_at: Option<Instant>,
    pending_structural: Option<(StructuralGlassSig, MaterialSpec, ColorMode)>,
}

impl OpticalGlassHost {
    /// Attaches a WinRT `DesktopWindowTarget` behind `hwnd`'s foreground DirectComposition layer.
    pub fn attach(hwnd: HWND, policy: &mut dyn GlassPolicy) -> Result<Self> {
        let allow_live = policy.begin_live_glass_trial();
        let dispatcher = ensure_thread_dispatcher_queue();

        let compositor = Compositor::new().context("WinRT Compositor::new failed")?;
        let interop: ICompositorDesktopInterop = compositor
            .cast()
            .context("Compositor -> ICompositorDesktopInterop cast failed")?;

        // SAFETY: `hwnd` is a valid Win32 window handle; `istopmost = false` mounts Layer 0
        // strictly behind our DirectComposition foreground swapchain (`istopmost = true`).
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let root_container = compositor.CreateContainerVisual()?;
        let children = root_container.Children()?;

        let fallback_brush =
            compositor.CreateColorBrushWithColor(to_winrt_color(Color::TRANSPARENT))?;
        let mut live_backdrop_active = false;
        let initial_brush: CompositionBrush = if allow_live {
            match compositor
                .CreateHostBackdropBrush()
                .and_then(|b| b.cast::<CompositionBrush>())
            {
                Ok(brush) => {
                    live_backdrop_active = true;
                    brush
                }
                Err(_) => {
                    policy.mark_compositor_unavailable();
                    fallback_brush.cast()?
                }
            }
        } else {
            fallback_brush.cast()?
        };

        let mut slots = Vec::with_capacity(MAX_GLASS_RECTS);
        for _ in 0..MAX_GLASS_RECTS {
            let slot = GlassSlot::new(&compositor, &initial_brush)?;
            let vis_base: Visual = slot.visual.cast()?;
            children.InsertAtTop(&vis_base)?;
            slots.push(slot);
        }
        let root_base: Visual = root_container.cast()?;
        target.SetRoot(&root_base)?;

        Ok(Self {
            _dispatcher_queue: dispatcher,
            compositor,
            _target: target,
            _root_container: root_container,
            slots,
            fallback_brush,
            active_rects: 0,
            live_backdrop_active,
            blur_effect_active: false,
            applied_blur_sigma: 0.0,
            last_structural: None,
            last_rebuild_at: None,
            pending_structural: None,
        })
    }

    pub fn is_live_backdrop_active(&self) -> bool {
        self.live_backdrop_active
    }

    /// Returns `true` when a hardware `CLSID_D2D1GaussianBlur` WinRT `CompositionEffectBrush`
    /// is actively bound to the pooled backdrop visuals.
    pub fn is_blur_effect_active(&self) -> bool {
        self.blur_effect_active
    }

    /// Last applied Gaussian blur standard deviation in DIPs (`0.0` when unblurred or opaque).
    pub fn applied_blur_sigma(&self) -> f32 {
        self.applied_blur_sigma
    }

    /// Number of currently active non-empty glass backdrop rectangles (`0..=MAX_GLASS_RECTS`).
    pub fn active_rect_count(&self) -> usize {
        self.active_rects
    }

    /// Current applied visual offset in physical pixels for slot 0 relative to the HWND origin.
    pub fn offset_px(&self) -> (f32, f32) {
        self.slots.first().map_or((0.0, 0.0), |s| s.offset_px)
    }

    /// Current applied visual & clip geometry bounds in physical pixels for slot 0.
    pub fn size_px(&self) -> (f32, f32) {
        self.slots.first().map_or((0.0, 0.0), |s| s.bounds_px)
    }

    /// Current applied rounded-rectangle clip corner radius in physical pixels for slot 0.
    pub fn corner_radius_px(&self) -> f32 {
        self.slots.first().map(|s| s.radius_px).unwrap_or(0.0)
    }

    #[cfg(test)]
    pub(crate) fn debug_visual_and_clip_sizes(&self) -> Result<((f32, f32), (f32, f32))> {
        let slot = self
            .slots
            .first()
            .ok_or_else(|| anyhow::anyhow!("missing pooled glass slot 0"))?;
        let v = slot.visual.Size()?;
        let c = slot.clip_geometry.Size()?;
        Ok(((v.X, v.Y), (c.X, c.Y)))
    }

    #[cfg(test)]
    pub(crate) fn debug_slot_sizes(&self) -> Result<Vec<SlotDebugMetrics>> {
        let mut out = Vec::with_capacity(self.slots.len());
        for slot in &self.slots {
            let (off, sz, cr) = (
                slot.visual.Offset()?,
                slot.visual.Size()?,
                slot.clip_geometry.CornerRadius()?,
            );
            out.push(((off.X, off.Y), (sz.X, sz.Y), cr.X));
        }
        Ok(out)
    }

    /// Immediately aligns up to [`MAX_GLASS_RECTS`] pooled `SpriteVisual` + rounded clip backdrops
    /// to exact physical pill/island rectangles (`(x_px, y_px, w_px, h_px, radius_px)`).
    /// Unused slots collapse cleanly to `0x0` with zero halo. NEVER debounced.
    pub fn set_content_rects_px(&mut self, rects: &[(f32, f32, f32, f32, f32)]) -> Result<bool> {
        let mut any_changed = false;
        let mut active = 0usize;
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            let (x, y, w, h, rad) = rects
                .get(idx)
                .map(|&(rx, ry, rw, rh, rr)| clamp_glass_content_rect(rx, ry, rw, rh, rr))
                .unwrap_or((0.0, 0.0, 0.0, 0.0, 0.0));
            if w > 0.5 && h > 0.5 {
                active += 1;
            }
            if slot.apply_rect(x, y, w, h, rad)? {
                any_changed = true;
            }
        }
        self.active_rects = active;
        if any_changed {
            self.commit_compositor();
        }
        Ok(any_changed)
    }

    /// Immediately aligns slot 0 to a single physical pill/panel rectangle and collapses all
    /// remaining pooled slots cleanly (delegates to [`Self::set_content_rects_px`]).
    pub fn set_content_rect_px(
        &mut self,
        x_px: f32,
        y_px: f32,
        width_px: f32,
        height_px: f32,
        radius_px: f32,
    ) -> Result<bool> {
        self.set_content_rects_px(&[(x_px, y_px, width_px, height_px, radius_px)])
    }

    /// Immediately updates slot 0 bounds at origin `(0, 0)` and rounded clip radius (NEVER debounced).
    pub fn resize_bounds(&mut self, width_px: f32, height_px: f32, radius_px: f32) -> Result<bool> {
        let (w, h, rad) = clamp_glass_bounds(width_px, height_px, radius_px);
        self.set_content_rects_px(&[(0.0, 0.0, w, h, rad)])
    }

    /// Updates material backdrop & fallback tint while preserving the current content rect clip.
    /// Structural blur/backdrop rebuilds are debounced at `150 ms`.
    pub fn update_material(
        &mut self,
        material: &MaterialSpec,
        mode: ColorMode,
        policy: &mut dyn GlassPolicy,
        now: Instant,
    ) -> Result<GlassUpdateOutcome> {
        let want_live = policy.is_live_glass_allowed() && material.kind.uses_host_backdrop();
        let next_sig = StructuralGlassSig::from_spec(material, want_live);

        // Layer-0 fallback tint policy (zero alpha-over-alpha double compositing):
        // - Live backdrop: Layer 0 only blurs the desktop; Layer 1 (`draw_crystal_surface`)
        //   paints `material.tint_color` at exact user opacity.
        // - Opaque materials (`PorcelainMatte`, `OledInk`, `ForcedHighContrast`): Layer 1 already
        //   paints the exact shaped opaque surface, so Layer 0 stays transparent (`Color::TRANSPARENT`).
        // - Degraded translucent glass (e.g., RDP/WARP/transparency disabled): fill Layer 0 with
        //   the safe opaque fallback tint so translucent Layer 1 remains readable.
        let fallback_tint = resolve_fallback_tint(material, mode, want_live);
        self.fallback_brush
            .SetColor(to_winrt_color(fallback_tint))?;

        if self.last_structural == Some(next_sig) {
            self.commit_compositor();
            return Ok(if self.live_backdrop_active {
                GlassUpdateOutcome::PaintOnly
            } else {
                GlassUpdateOutcome::DegradedOpaque
            });
        }

        if should_debounce_effect_rebuild(self.last_rebuild_at, now) {
            self.pending_structural = Some((next_sig, *material, mode));
            self.commit_compositor();
            return Ok(GlassUpdateOutcome::Debounced);
        }

        let outcome = self.apply_structural(next_sig, material, mode, policy, now)?;
        self.commit_compositor();
        Ok(outcome)
    }

    /// Updates visual bounds at `(0, 0)`, rounded clip geometry, and material backdrop.
    /// Geometry size is ALWAYS applied immediately without debouncing; only structural
    /// blur/backdrop effect-graph rebuilds are debounced at `150 ms`.
    #[allow(clippy::too_many_arguments)]
    pub fn update_surface(
        &mut self,
        material: &MaterialSpec,
        mode: ColorMode,
        width_px: f32,
        height_px: f32,
        radius_px: f32,
        policy: &mut dyn GlassPolicy,
        now: Instant,
    ) -> Result<GlassUpdateOutcome> {
        let _bounds_changed = self.resize_bounds(width_px, height_px, radius_px)?;
        self.update_material(material, mode, policy, now)
    }

    /// Commits a queued structural backdrop rebuild once the `150 ms` debounce window expires.
    pub fn flush_debounced_rebuild(
        &mut self,
        policy: &mut dyn GlassPolicy,
        now: Instant,
    ) -> Result<Option<GlassUpdateOutcome>> {
        let Some((sig, mat, mode)) = self.pending_structural else {
            return Ok(None);
        };
        if should_debounce_effect_rebuild(self.last_rebuild_at, now) {
            return Ok(None);
        }
        self.pending_structural = None;
        let outcome = self.apply_structural(sig, &mat, mode, policy, now)?;
        self.commit_compositor();
        Ok(Some(outcome))
    }

    fn commit_compositor(&self) {
        // WinRT `Compositor` shares the underlying DirectComposition device; explicitly committing
        // when `IDCompositionDevice`/`IDCompositionDevice2` is available ensures live resize bounds
        // reach DWM immediately even during modal Win32 size/move loops.
        if let Ok(dcomp) = self.compositor.cast::<IDCompositionDevice>() {
            // SAFETY: `dcomp` is a valid COM interface obtained via `QueryInterface` on `compositor`.
            let _ = unsafe { dcomp.Commit() };
        } else if let Ok(dcomp2) = self.compositor.cast::<IDCompositionDevice2>() {
            // SAFETY: `dcomp2` is a valid COM interface obtained via `QueryInterface` on `compositor`.
            let _ = unsafe { dcomp2.Commit() };
        }
    }

    fn apply_structural(
        &mut self,
        sig: StructuralGlassSig,
        material: &MaterialSpec,
        mode: ColorMode,
        policy: &mut dyn GlassPolicy,
        now: Instant,
    ) -> Result<GlassUpdateOutcome> {
        self.last_structural = Some(sig);
        self.last_rebuild_at = Some(now);
        if sig.live_backdrop {
            let sigma = sig.blur_sigma();
            if let Ok((brush, blur_active)) =
                glass_blur::build_live_backdrop_brush(&self.compositor, sigma)
            {
                for slot in &self.slots {
                    slot.visual.SetBrush(&brush)?;
                }
                self.live_backdrop_active = true;
                self.blur_effect_active = blur_active;
                self.applied_blur_sigma = if blur_active { sigma } else { 0.0 };
                return Ok(GlassUpdateOutcome::RebuiltBackdrop);
            }
            policy.mark_compositor_unavailable();
            let degraded = resolve_fallback_tint(material, mode, false);
            self.fallback_brush.SetColor(to_winrt_color(degraded))?;
        }
        let brush: CompositionBrush = self.fallback_brush.cast()?;
        for slot in &self.slots {
            slot.visual.SetBrush(&brush)?;
        }
        self.live_backdrop_active = false;
        self.blur_effect_active = false;
        self.applied_blur_sigma = 0.0;
        Ok(GlassUpdateOutcome::DegradedOpaque)
    }
}

fn resolve_fallback_tint(material: &MaterialSpec, mode: ColorMode, want_live: bool) -> Color {
    if want_live || material.kind.is_opaque() {
        Color::TRANSPARENT
    } else {
        MaterialSpec::degraded_opaque(mode, material.tint_color.with_alpha(1.0), Color::WHITE)
            .tint_color
    }
}

/// Pure helper clamping an arbitrary physical content rect (`0` size collapses cleanly to hidden).
pub fn clamp_glass_content_rect(
    x_px: f32,
    y_px: f32,
    width_px: f32,
    height_px: f32,
    radius_px: f32,
) -> (f32, f32, f32, f32, f32) {
    if !width_px.is_finite() || !height_px.is_finite() || width_px <= 0.5 || height_px <= 0.5 {
        return (0.0, 0.0, 0.0, 0.0, 0.0);
    }
    let x = if x_px.is_finite() { x_px.max(0.0) } else { 0.0 };
    let y = if y_px.is_finite() { y_px.max(0.0) } else { 0.0 };
    let (w, h, rad) = clamp_glass_bounds(width_px, height_px, radius_px);
    (x, y, w, h, rad)
}

/// Pure helper clamping physical visual bounds and rounded-rectangle clip radius cleanly.
pub fn clamp_glass_bounds(width_px: f32, height_px: f32, radius_px: f32) -> (f32, f32, f32) {
    let fin = |v: f32, min_v: f32| if v.is_finite() { v.max(min_v) } else { min_v };
    let (w, h, r) = (fin(width_px, 1.0), fin(height_px, 1.0), fin(radius_px, 0.0));
    (w, h, r.min(w * 0.5).min(h * 0.5))
}

/// Pure helper evaluating `150 ms` debounce timing cleanly in unit tests without needing an HWND.
pub fn should_debounce_effect_rebuild(last_rebuild: Option<Instant>, now: Instant) -> bool {
    match last_rebuild {
        Some(prev) => now.saturating_duration_since(prev) < EFFECT_REBUILD_DEBOUNCE,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_rebuild_debounce_enforces_150ms_window() {
        let t0 = Instant::now();
        assert!(!should_debounce_effect_rebuild(None, t0));
        assert!(should_debounce_effect_rebuild(
            Some(t0),
            t0 + Duration::from_millis(80)
        ));
        assert!(!should_debounce_effect_rebuild(
            Some(t0),
            t0 + Duration::from_millis(150)
        ));
    }

    #[test]
    fn clamp_glass_content_rect_aligns_pills_and_zeroes_hidden_surfaces() {
        assert_eq!(
            clamp_glass_content_rect(48.0, 8.0, 360.0, 38.0, 22.0),
            (48.0, 8.0, 360.0, 38.0, 19.0)
        );
        assert_eq!(
            clamp_glass_content_rect(12.0, 8.0, 432.0, 62.0, 20.0),
            (12.0, 8.0, 432.0, 62.0, 20.0)
        );
        assert_eq!(
            clamp_glass_content_rect(20.0, 10.0, 0.0, 0.0, 20.0),
            (0.0, 0.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(
            clamp_glass_content_rect(-5.0, f32::NAN, 120.0, 40.0, f32::INFINITY),
            (0.0, 0.0, 120.0, 40.0, 0.0)
        );
    }

    #[test]
    fn multi_rect_glass_supports_split3zone_and_collapses_unused_slots() -> Result<()> {
        use windows::core::w;
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
            WS_EX_NOREDIRECTIONBITMAP, WS_POPUP,
        };

        unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            // SAFETY: Standard Win32 fallback for hidden test window.
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        // SAFETY: Creates a minimal hidden test HWND cleaned up unconditionally before return.
        let hwnd = unsafe {
            let hi = GetModuleHandleW(None)?;
            let cls = w!("ProjectAuroraGlassMultiRectTest");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wp),
                hInstance: hi.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                cls,
                w!("GlassMultiRectTest"),
                WS_POPUP,
                -32000,
                -32000,
                1280,
                90,
                None,
                None,
                hi,
                None,
            )?
        };
        let mut policy = StaticGlassPolicy::from_environment(GlassEnvironment {
            is_warp: false,
            is_rdp: false,
            is_high_contrast: false,
            transparency_enabled: true,
        });
        let res = (|| -> Result<()> {
            let Ok(mut glass) = OpticalGlassHost::attach(hwnd, &mut policy) else {
                return Ok(());
            };
            // 3 simultaneous Split3Zone islands
            let islands = [
                (16.0, 8.0, 220.0, 56.0, 22.0),
                (252.0, 8.0, 540.0, 56.0, 22.0),
                (808.0, 8.0, 240.0, 56.0, 22.0),
            ];
            assert!(glass.set_content_rects_px(&islands)?);
            assert!(!glass.set_content_rects_px(&islands)?);
            assert_eq!(glass.active_rect_count(), 3);
            let slots = glass.debug_slot_sizes()?;
            assert_eq!(slots.len(), MAX_GLASS_RECTS);
            assert_eq!(slots[0], ((16.0, 8.0), (220.0, 56.0), 22.0));
            assert_eq!(slots[1], ((252.0, 8.0), (540.0, 56.0), 22.0));
            assert_eq!(slots[2], ((808.0, 8.0), (240.0, 56.0), 22.0));
            assert_eq!(slots[3], ((0.0, 0.0), (0.0, 0.0), 0.0));

            // Collapsing to empty zeroes all 4 slots cleanly
            assert!(glass.set_content_rects_px(&[])?);
            assert_eq!(glass.active_rect_count(), 0);
            for slot in glass.debug_slot_sizes()? {
                assert_eq!(slot.1, (0.0, 0.0));
            }
            Ok(())
        })();
        // SAFETY: Destroys our owned hidden test HWND after `OpticalGlassHost` drops.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        res
    }

    #[test]
    fn structural_sig_tracks_blur_sigma_and_fallback_tint_avoids_double_composite() {
        let base = MaterialSpec::resolve(
            MaterialKind::ClearCrystal,
            ColorMode::Dark,
            Color::from_hex("#141E30"),
            Color::from_hex("#3B4D6B"),
            false,
            true,
        );
        let sig_4 = StructuralGlassSig::from_spec(&base.with_user_blur(4.0), true);
        let sig_24 = StructuralGlassSig::from_spec(&base.with_user_blur(24.0), true);
        assert_ne!(sig_4, sig_24);
        assert!((sig_4.blur_sigma() - 4.0).abs() < 1e-4);
        assert!((sig_24.blur_sigma() - 24.0).abs() < 1e-4);

        // Live glass and opaque materials keep Layer-0 fallback transparent (no double-composite).
        assert_eq!(
            resolve_fallback_tint(&base, ColorMode::Dark, true),
            Color::TRANSPARENT
        );
        let oled = MaterialSpec::resolve(
            MaterialKind::OledInk,
            ColorMode::Dark,
            Color::from_hex("#0A0D14"),
            Color::WHITE,
            false,
            true,
        );
        assert_eq!(
            resolve_fallback_tint(&oled, ColorMode::Dark, false),
            Color::TRANSPARENT
        );
        // Degraded translucent glass gets a readable opaque Layer-0 fallback tint.
        let degraded = resolve_fallback_tint(&base, ColorMode::Dark, false);
        assert!(degraded.a >= 0.95);
    }

    #[test]
    fn optical_glass_host_applies_live_gaussian_blur_and_flushes_debounced_sigma() -> Result<()> {
        use windows::core::w;
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
            WS_EX_NOREDIRECTIONBITMAP, WS_POPUP,
        };

        unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            // SAFETY: Standard Win32 fallback for hidden test window.
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        // SAFETY: Creates a minimal hidden test HWND cleaned up unconditionally before return.
        let hwnd = unsafe {
            let hi = GetModuleHandleW(None)?;
            let cls = w!("ProjectAuroraGlassBlurEffectTest");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wp),
                hInstance: hi.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                cls,
                w!("GlassBlurEffectTest"),
                WS_POPUP,
                -32000,
                -32000,
                640,
                90,
                None,
                None,
                hi,
                None,
            )?
        };
        let mut policy = StaticGlassPolicy::from_environment(GlassEnvironment {
            is_warp: false,
            is_rdp: false,
            is_high_contrast: false,
            transparency_enabled: true,
        });
        let res = (|| -> Result<()> {
            let Ok(mut glass) = OpticalGlassHost::attach(hwnd, &mut policy) else {
                return Ok(());
            };
            let t0 = Instant::now();
            let base = MaterialSpec::resolve(
                MaterialKind::ClearCrystal,
                ColorMode::Dark,
                Color::from_hex("#141E30"),
                Color::from_hex("#3B4D6B"),
                false,
                true,
            );
            let out1 = glass.update_material(
                &base.with_user_blur(14.0),
                ColorMode::Dark,
                &mut policy,
                t0,
            )?;
            if glass.is_live_backdrop_active() {
                assert_eq!(out1, GlassUpdateOutcome::RebuiltBackdrop);
                assert!(
                    glass.is_blur_effect_active(),
                    "live GaussianBlurEffect must bind on Windows 11"
                );
                assert!((glass.applied_blur_sigma() - 14.0).abs() < 0.05);

                // Rapid blur slider change inside 150ms debounces, then flushes cleanly at +160ms
                let out2 = glass.update_material(
                    &base.with_user_blur(24.0),
                    ColorMode::Dark,
                    &mut policy,
                    t0 + Duration::from_millis(50),
                )?;
                assert_eq!(out2, GlassUpdateOutcome::Debounced);
                let flushed =
                    glass.flush_debounced_rebuild(&mut policy, t0 + Duration::from_millis(165))?;
                assert_eq!(flushed, Some(GlassUpdateOutcome::RebuiltBackdrop));
                assert!(glass.is_blur_effect_active());
                assert!((glass.applied_blur_sigma() - 24.0).abs() < 0.05);

                // Zero blur disables effect graph and uses crisp unblurred HostBackdropBrush
                let out3 = glass.update_material(
                    &base.with_user_blur(0.0),
                    ColorMode::Dark,
                    &mut policy,
                    t0 + Duration::from_millis(400),
                )?;
                assert_eq!(out3, GlassUpdateOutcome::RebuiltBackdrop);
                assert!(!glass.is_blur_effect_active());
                assert_eq!(glass.applied_blur_sigma(), 0.0);
            }

            // Opaque OLED Ink deactivates live backdrop cleanly
            let oled = MaterialSpec::resolve(
                MaterialKind::OledInk,
                ColorMode::Dark,
                Color::from_hex("#0A0D14"),
                Color::WHITE,
                false,
                true,
            );
            let out4 = glass.update_material(
                &oled,
                ColorMode::Dark,
                &mut policy,
                t0 + Duration::from_millis(700),
            )?;
            assert_eq!(out4, GlassUpdateOutcome::DegradedOpaque);
            assert!(!glass.is_live_backdrop_active());
            assert!(!glass.is_blur_effect_active());
            Ok(())
        })();
        // SAFETY: Destroys our owned hidden test HWND after `OpticalGlassHost` drops.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        res
    }
}
