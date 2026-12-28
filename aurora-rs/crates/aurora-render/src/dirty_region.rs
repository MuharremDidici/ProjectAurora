use aurora_core::{Color, PhysicalRect};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DWMWCP_ROUND,
};

/// Maximum disjoint dirty rectangles submitted per partial `Present1` call.
pub const MAX_DIRTY_RECTS: usize = 8;

/// Fraction of total surface area above which partial dirty rects collapse to a full repaint.
const FULL_REPAINT_AREA_RATIO: f32 = 0.60;

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut std::ffi::c_void,
    cb_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

/// Legacy compatibility helper preserved for `aurora-setup` and `v8.4.9` surfaces.
/// Pure Native v9.0 surfaces use `OpticalGlassHost` (`Windows.UI.Composition`) in `glass.rs`.
pub fn apply_dwm_acrylic_backdrop(hwnd: HWND, enable: bool, tint: Color, round_corners: bool) {
    let corner = if round_corners {
        DWMWCP_ROUND.0
    } else {
        DWMWCP_DONOTROUND.0
    };
    let disable_trans: i32 = 1;
    // SAFETY: `DwmSetWindowAttribute` receives stack-allocated `i32` pointers with exact `cbAttribute`
    // sizes matching `DWMWA_WINDOW_CORNER_PREFERENCE` and `DWMWA_TRANSITIONS_FORCEDISABLED`.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&disable_trans as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }

    // SAFETY: `user32.dll` is loaded for the lifetime of any Win32 GUI process; `GetProcAddress`
    // resolves `SetWindowCompositionAttribute` and `WindowCompositionAttribData` matches the ABI.
    unsafe {
        let user32 = windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::w!(
            "user32.dll"
        ));
        if let Ok(module) = user32 {
            if let Some(proc) = windows::Win32::System::LibraryLoader::GetProcAddress(
                module,
                windows::core::s!("SetWindowCompositionAttribute"),
            ) {
                let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc);
                let mut policy = AccentPolicy {
                    accent_state: if enable { 4 } else { 0 },
                    accent_flags: if enable { 2 } else { 0 },
                    gradient_color: if enable { tint.to_abgr_u32() } else { 0 },
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttribData {
                    attrib: 19,
                    pv_data: (&mut policy as *mut AccentPolicy).cast(),
                    cb_data: std::mem::size_of::<AccentPolicy>(),
                };
                let _ = func(hwnd, &mut data);
            }
        }
    }
}

/// Multi-rect dirty region tracker (up to 8 disjoint physical-pixel rects).
/// Automatically collapses to a full repaint when more than 8 rects accumulate or dirty area
/// exceeds 60% of the surface.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirtyRegion {
    full: bool,
    rects: Vec<PhysicalRect>,
}

impl DirtyRegion {
    pub fn new() -> Self {
        Self {
            full: false,
            rects: Vec::with_capacity(MAX_DIRTY_RECTS),
        }
    }

    pub fn full_dirty() -> Self {
        Self {
            full: true,
            rects: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.full && self.rects.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.full
    }

    pub fn rects(&self) -> &[PhysicalRect] {
        &self.rects
    }

    pub fn mark_full(&mut self) {
        self.full = true;
        self.rects.clear();
    }

    pub fn clear(&mut self) {
        self.full = false;
        self.rects.clear();
    }

    pub fn add_rect(&mut self, rect: PhysicalRect, surface_w: u32, surface_h: u32) {
        if self.full || surface_w == 0 || surface_h == 0 {
            return;
        }
        let max_w = surface_w as i32;
        let max_h = surface_h as i32;
        let left = rect.x.clamp(0, max_w);
        let top = rect.y.clamp(0, max_h);
        let right = rect.right().clamp(0, max_w);
        let bottom = rect.bottom().clamp(0, max_h);
        if right <= left || bottom <= top {
            return;
        }
        let mut candidate = PhysicalRect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        };

        let mut idx = 0;
        while idx < self.rects.len() {
            if rects_overlap_or_touch(self.rects[idx], candidate) {
                candidate = union_physical_rect(self.rects.swap_remove(idx), candidate);
                idx = 0;
            } else {
                idx += 1;
            }
        }
        self.rects.push(candidate);

        let total_surface_area = (surface_w as f32) * (surface_h as f32);
        let dirty_area: f32 = self
            .rects
            .iter()
            .map(|r| (r.width.max(0) as f32) * (r.height.max(0) as f32))
            .sum();
        if self.rects.len() > MAX_DIRTY_RECTS
            || (total_surface_area > 0.0
                && dirty_area / total_surface_area > FULL_REPAINT_AREA_RATIO)
        {
            self.mark_full();
        }
    }
}

fn rects_overlap_or_touch(a: PhysicalRect, b: PhysicalRect) -> bool {
    a.x <= b.right() && a.right() >= b.x && a.y <= b.bottom() && a.bottom() >= b.y
}

fn union_physical_rect(a: PhysicalRect, b: PhysicalRect) -> PhysicalRect {
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = a.right().max(b.right());
    let bottom = a.bottom().max(b.bottom());
    PhysicalRect {
        x: left,
        y: top,
        width: (right - left).max(0),
        height: (bottom - top).max(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_region_tracks_up_to_8_disjoint_rects_and_collapses_overflow() {
        let mut dirty = DirtyRegion::new();
        assert!(dirty.is_empty());
        for i in 0..8 {
            dirty.add_rect(
                PhysicalRect {
                    x: i * 50,
                    y: 0,
                    width: 20,
                    height: 20,
                },
                1000,
                200,
            );
        }
        assert!(!dirty.is_full());
        assert_eq!(dirty.rects().len(), 8);

        dirty.add_rect(
            PhysicalRect {
                x: 600,
                y: 0,
                width: 20,
                height: 20,
            },
            1000,
            200,
        );
        assert!(dirty.is_full());
        assert!(dirty.rects().is_empty());
    }

    #[test]
    fn dirty_region_merges_overlapping_rects_and_promotes_large_area() {
        let mut dirty = DirtyRegion::new();
        dirty.add_rect(
            PhysicalRect {
                x: 10,
                y: 10,
                width: 40,
                height: 40,
            },
            400,
            200,
        );
        dirty.add_rect(
            PhysicalRect {
                x: 40,
                y: 20,
                width: 40,
                height: 40,
            },
            400,
            200,
        );
        assert_eq!(dirty.rects().len(), 1);
        assert_eq!(
            dirty.rects()[0],
            PhysicalRect {
                x: 10,
                y: 10,
                width: 70,
                height: 50
            }
        );

        dirty.add_rect(
            PhysicalRect {
                x: 0,
                y: 0,
                width: 350,
                height: 160,
            },
            400,
            200,
        );
        assert!(dirty.is_full());
    }
}
