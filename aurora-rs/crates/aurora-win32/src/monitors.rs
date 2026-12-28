use aurora_core::{MonitorDescriptor, PhysicalRect};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};

const MONITORINFOF_PRIMARY: u32 = 1;
pub const PRIMARY_FALLBACK_DEVICE_ID: &str = "PRIMARY_FALLBACK";
pub const MIN_VALID_MONITOR_WIDTH: i32 = 320;
pub const MIN_VALID_MONITOR_HEIGHT: i32 = 200;

pub fn enable_per_monitor_dpi_v2() {
    // SAFETY: `SetProcessDpiAwarenessContext` accepts a process-wide predefined DPI context token.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[derive(Debug, Clone)]
pub struct LiveMonitorHandle {
    pub hmonitor: HMONITOR,
    pub descriptor: MonitorDescriptor,
}

/// Returns `true` only for real physical/virtual displays with usable bounds
/// (rejects `PRIMARY_FALLBACK` and transient/degenerate rects during display wake).
pub fn is_real_valid_monitor(desc: &MonitorDescriptor) -> bool {
    desc.device_id != PRIMARY_FALLBACK_DEVICE_ID
        && desc.bounds.width >= MIN_VALID_MONITOR_WIDTH
        && desc.bounds.height >= MIN_VALID_MONITOR_HEIGHT
}

/// Drops degenerate monitors (`width < 320 || height < 200`) and sorts deterministically
/// by primary first, then ASCII case-insensitive `device_id`.
pub fn filter_and_sort_monitors(mut list: Vec<LiveMonitorHandle>) -> Vec<LiveMonitorHandle> {
    list.retain(|m| {
        m.descriptor.bounds.width >= MIN_VALID_MONITOR_WIDTH
            && m.descriptor.bounds.height >= MIN_VALID_MONITOR_HEIGHT
    });
    list.sort_by(|a, b| {
        b.descriptor
            .is_primary
            .cmp(&a.descriptor.is_primary)
            .then_with(|| {
                a.descriptor
                    .device_id
                    .to_ascii_lowercase()
                    .cmp(&b.descriptor.device_id.to_ascii_lowercase())
            })
    });
    list
}

pub fn enumerate_monitors() -> Vec<LiveMonitorHandle> {
    let mut results: Vec<LiveMonitorHandle> = Vec::with_capacity(4);
    // SAFETY: `results` lives on the stack for the synchronous duration of `EnumDisplayMonitors`,
    // and `enum_mon_proc` casts `lparam` back to `&mut Vec<LiveMonitorHandle>`.
    unsafe {
        let ptr = &mut results as *mut Vec<LiveMonitorHandle>;
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_mon_proc),
            LPARAM(ptr as isize),
        );
    }
    results = filter_and_sort_monitors(results);
    if results.is_empty() {
        results.push(LiveMonitorHandle {
            hmonitor: HMONITOR::default(),
            descriptor: MonitorDescriptor {
                device_id: PRIMARY_FALLBACK_DEVICE_ID.into(),
                friendly_name: "Birincil Ekran".into(),
                is_primary: true,
                effective_dpi: 96,
                bounds: PhysicalRect::new(0, 0, 1920, 1080),
                work_area: PhysicalRect::new(0, 0, 1920, 1032),
            },
        });
    }
    for (idx, mon) in results.iter_mut().enumerate() {
        let mw = mon.descriptor.bounds.width;
        let mh = mon.descriptor.bounds.height;
        mon.descriptor.friendly_name = if mon.descriptor.is_primary {
            format!("Birincil Ekran ({mw}×{mh})")
        } else {
            format!("Ekran {} ({mw}×{mh})", idx + 1)
        };
    }
    results
}

unsafe extern "system" fn enum_mon_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    // SAFETY: `lparam` was constructed from `&mut results` in `enumerate_monitors` and remains
    // exclusively accessible on this thread for the duration of `EnumDisplayMonitors`.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<LiveMonitorHandle>) };
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `hmon` is supplied by `EnumDisplayMonitors` and `mi.monitorInfo.cbSize` is set to
    // `size_of::<MONITORINFOEXW>()` as required by `GetMonitorInfoW`.
    if unsafe { GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _) }.as_bool() {
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        // SAFETY: `hmon` is a valid monitor handle and `dpi_x`/`dpi_y` are stack out-parameters.
        let _ = unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        let is_primary = (mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let nul_pos = mi
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(mi.szDevice.len());
        let dev = String::from_utf16_lossy(&mi.szDevice[..nul_pos])
            .trim()
            .to_string();
        let idx = list.len() + 1;
        let device_id = if dev.is_empty() {
            format!("DISPLAY_{idx}")
        } else {
            dev
        };
        let mr = mi.monitorInfo.rcMonitor;
        let wr = mi.monitorInfo.rcWork;
        let mw = mr.right - mr.left;
        let mh = mr.bottom - mr.top;
        let friendly = if is_primary {
            format!("Birincil Ekran ({mw}×{mh})")
        } else {
            format!("Ekran {idx} ({mw}×{mh})")
        };
        list.push(LiveMonitorHandle {
            hmonitor: hmon,
            descriptor: MonitorDescriptor {
                device_id,
                friendly_name: friendly,
                is_primary,
                effective_dpi: dpi_x.max(96),
                bounds: PhysicalRect::new(mr.left, mr.top, mw, mh),
                work_area: PhysicalRect::new(
                    wr.left,
                    wr.top,
                    wr.right - wr.left,
                    wr.bottom - wr.top,
                ),
            },
        });
    }
    BOOL(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_mon(device_id: &str, is_primary: bool, w: i32, h: i32) -> LiveMonitorHandle {
        LiveMonitorHandle {
            hmonitor: HMONITOR::default(),
            descriptor: MonitorDescriptor {
                device_id: device_id.into(),
                friendly_name: String::new(),
                is_primary,
                effective_dpi: 96,
                bounds: PhysicalRect::new(0, 0, w, h),
                work_area: PhysicalRect::new(0, 0, w, h - 48),
            },
        }
    }

    #[test]
    fn filter_and_sort_monitors_drops_degenerate_rects_and_sorts_deterministically() {
        let input_a = vec![
            mk_mon(r"\\.\DISPLAY2", false, 1280, 1024),
            mk_mon("TINY_ZERO", false, 0, 0),
            mk_mon("TINY_SMALL", false, 319, 200),
            mk_mon(r"\\.\DISPLAY1", false, 2560, 1440),
            mk_mon(r"\\.\DISPLAY3", true, 2560, 1440),
        ];
        let input_b = vec![
            mk_mon(r"\\.\DISPLAY1", false, 2560, 1440),
            mk_mon(r"\\.\DISPLAY3", true, 2560, 1440),
            mk_mon(r"\\.\DISPLAY2", false, 1280, 1024),
        ];
        let ids_a: Vec<String> = filter_and_sort_monitors(input_a)
            .into_iter()
            .map(|m| m.descriptor.device_id)
            .collect();
        let ids_b: Vec<String> = filter_and_sort_monitors(input_b)
            .into_iter()
            .map(|m| m.descriptor.device_id)
            .collect();
        assert_eq!(
            ids_a,
            vec![r"\\.\DISPLAY3", r"\\.\DISPLAY1", r"\\.\DISPLAY2"]
        );
        assert_eq!(ids_a, ids_b);
    }

    #[test]
    fn is_real_valid_monitor_rejects_fallback_and_tiny_displays() {
        assert!(!is_real_valid_monitor(
            &mk_mon(PRIMARY_FALLBACK_DEVICE_ID, true, 1920, 1080).descriptor
        ));
        assert!(!is_real_valid_monitor(
            &mk_mon(r"\\.\DISPLAY1", true, 300, 200).descriptor
        ));
        assert!(!is_real_valid_monitor(
            &mk_mon(r"\\.\DISPLAY1", true, 640, 199).descriptor
        ));
        assert!(is_real_valid_monitor(
            &mk_mon(r"\\.\DISPLAY1", true, 1920, 1080).descriptor
        ));
    }
}
