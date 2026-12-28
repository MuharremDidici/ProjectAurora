use aurora_core::ExternalMonitorBrightness;
use crossbeam_channel::{unbounded, Sender};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, SetMonitorBrightness,
    SetVCPFeature, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
};

use crate::monitors::enumerate_monitors;

/// Reference-counted RAII wrapper around a Win32 `hPhysicalMonitor` handle.
/// Ensures `DestroyPhysicalMonitors` is called exactly once when the final `Arc` reference drops
/// (even if `discover()` replaces the monitor list while `aurora-ddcci` is mid-I2C write).
struct PhysicalMonitorHandle {
    hphys: windows::Win32::Foundation::HANDLE,
    destroy_win32: bool,
    #[cfg(test)]
    drop_counter: Option<Arc<std::sync::atomic::AtomicUsize>>,
}

impl PhysicalMonitorHandle {
    fn new(hphys: windows::Win32::Foundation::HANDLE) -> Self {
        Self {
            hphys,
            destroy_win32: true,
            #[cfg(test)]
            drop_counter: None,
        }
    }

    #[cfg(test)]
    fn new_synthetic(raw: isize, drop_counter: Arc<std::sync::atomic::AtomicUsize>) -> Self {
        Self {
            hphys: windows::Win32::Foundation::HANDLE(raw as *mut _),
            destroy_win32: false,
            drop_counter: Some(drop_counter),
        }
    }

    fn raw(&self) -> windows::Win32::Foundation::HANDLE {
        self.hphys
    }
}

// SAFETY: DXVA2 physical monitor handles are opaque OS handles synchronized via `Arc` ownership
// and single-worker DDC/CI writes (`aurora-ddcci`).
unsafe impl Send for PhysicalMonitorHandle {}
// SAFETY: Shared references only read the immutable `HANDLE` value; destruction occurs once on
// final `Arc` drop.
unsafe impl Sync for PhysicalMonitorHandle {}

impl Drop for PhysicalMonitorHandle {
    fn drop(&mut self) {
        if self.destroy_win32 {
            // SAFETY: This `PhysicalMonitorHandle` exclusively owns `self.hphys` and runs once on
            // final `Arc` drop, releasing the DXVA2 physical monitor handle cleanly.
            unsafe {
                let pm = PHYSICAL_MONITOR {
                    hPhysicalMonitor: self.hphys,
                    szPhysicalMonitorDescription: [0u16; 128],
                };
                let _ = DestroyPhysicalMonitors(&[pm]);
            }
        }
        #[cfg(test)]
        if let Some(counter) = &self.drop_counter {
            counter.fetch_add(1, Ordering::SeqCst);
        }
    }
}

struct MonEntry {
    id: String,
    name: String,
    handle: Arc<PhysicalMonitorHandle>,
    cur_pct: u8,
    min_v: u32,
    max_v: u32,
    use_vcp: bool,
    #[cfg(test)]
    skip_win32_io: bool,
}

/// Native EDID + DXVA2 DDC/CI External Monitor Brightness Controller with last-value-wins async
/// I2C write coalescing (zero UI stall while dragging brightness sliders!) + `hPhysicalMonitor == 0` safe!
pub struct BrightnessController {
    monitors: Arc<Mutex<Vec<MonEntry>>>,
    write_tx: Option<Sender<(String, u8)>>,
    shutdown: Arc<AtomicBool>,
    worker_join: Option<std::thread::JoinHandle<()>>,
}

impl Default for BrightnessController {
    fn default() -> Self {
        Self::new()
    }
}

impl BrightnessController {
    pub fn new() -> Self {
        let monitors: Arc<Mutex<Vec<MonEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = unbounded::<(String, u8)>();
        let shutdown = Arc::new(AtomicBool::new(false));
        let mons_bg = Arc::clone(&monitors);
        let shutdown_bg = Arc::clone(&shutdown);

        let worker_join = std::thread::Builder::new()
            .name("aurora-ddcci".into())
            .spawn(move || {
                while let Ok((mut id, mut pct)) = rx.recv() {
                    if shutdown_bg.load(Ordering::Acquire) {
                        break;
                    }
                    // Last-value-wins coalescing while user drags slider rapidly
                    let mut latest: HashMap<String, u8> = HashMap::new();
                    latest.insert(id, pct);
                    while let Ok((nid, npct)) = rx.try_recv() {
                        id = nid;
                        pct = npct;
                        latest.insert(id, pct);
                    }
                    let work: Vec<(String, Arc<PhysicalMonitorHandle>, u32, bool, u8, bool)> = {
                        let guard = mons_bg.lock();
                        latest
                            .into_iter()
                            .filter_map(|(mid, target_pct)| {
                                guard.iter().find(|m| m.id == mid).map(|entry| {
                                    let span =
                                        (entry.max_v.saturating_sub(entry.min_v)).max(1) as u64;
                                    let raw = (entry.min_v as u64)
                                        .saturating_add(((target_pct as u64) * span + 50) / 100)
                                        .min(entry.max_v as u64)
                                        as u32;
                                    #[cfg(test)]
                                    let skip_io = entry.skip_win32_io;
                                    #[cfg(not(test))]
                                    let skip_io = false;
                                    (
                                        mid,
                                        Arc::clone(&entry.handle),
                                        raw,
                                        entry.use_vcp,
                                        target_pct,
                                        skip_io,
                                    )
                                })
                            })
                            .collect()
                    };
                    for (_, handle, raw, use_vcp, _, skip_io) in &work {
                        if shutdown_bg.load(Ordering::Acquire) {
                            break;
                        }
                        if *skip_io {
                            continue;
                        }
                        let hphys = handle.raw();
                        // SAFETY: `handle` holds a live `Arc<PhysicalMonitorHandle>` keeping
                        // `hphys` valid across the synchronous DXVA2 DDC/CI brightness call.
                        unsafe {
                            if *use_vcp || SetMonitorBrightness(hphys, *raw) == 0 {
                                let _ = SetVCPFeature(hphys, 0x10, *raw);
                            }
                        }
                    }
                    if shutdown_bg.load(Ordering::Acquire) {
                        break;
                    }
                    let mut guard = mons_bg.lock();
                    for (mid, _, _, _, target_pct, _) in work {
                        if let Some(entry) = guard.iter_mut().find(|m| m.id == mid) {
                            entry.cur_pct = target_pct;
                        }
                    }
                }
            })
            .ok();

        Self {
            monitors,
            write_tx: Some(tx),
            shutdown,
            worker_join,
        }
    }

    pub fn discover(&self) -> Vec<ExternalMonitorBrightness> {
        let edid_map = read_edid_friendly_names();
        let live_mons = enumerate_monitors();
        let mut discovered = Vec::new();

        // SAFETY: `lm.hmonitor` is checked non-null; physical monitor handles returned by
        // `GetPhysicalMonitorsFromHMONITOR` are immediately wrapped in `PhysicalMonitorHandle`
        // RAII guards so every handle is deterministically released via `DestroyPhysicalMonitors`.
        unsafe {
            for (idx, lm) in live_mons.iter().enumerate() {
                if lm.hmonitor.0.is_null() {
                    continue;
                }
                let mut count = 0u32;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(lm.hmonitor, &mut count).is_err()
                    || count == 0
                {
                    continue;
                }
                let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
                if GetPhysicalMonitorsFromHMONITOR(lm.hmonitor, &mut phys).is_err() {
                    continue;
                }
                let hw_code = query_monitor_hw_code(&lm.descriptor.device_id);
                for (sub, pm) in phys.into_iter().enumerate() {
                    // Wrap immediately in RAII handle so any early continue cleanly destroys it.
                    let handle = Arc::new(PhysicalMonitorHandle::new(pm.hPhysicalMonitor));
                    // NOTE: On Windows dxva2.dll, hPhysicalMonitor == 0 IS a valid 0-based index handle!
                    let mut min_b = 0u32;
                    let mut cur_b = 0u32;
                    let mut max_b = 100u32;
                    let mut use_vcp = false;
                    let ok_hl =
                        GetMonitorBrightness(handle.raw(), &mut min_b, &mut cur_b, &mut max_b) != 0
                            && max_b > min_b;
                    let ok_vcp = if !ok_hl {
                        use_vcp = true;
                        let mut vcp_cur = 0u32;
                        let mut vcp_max = 100u32;
                        let ok = GetVCPFeatureAndVCPFeatureReply(
                            handle.raw(),
                            0x10,
                            None,
                            &mut vcp_cur,
                            Some(&mut vcp_max),
                        ) != 0
                            && vcp_max > 0;
                        if ok {
                            min_b = 0;
                            cur_b = vcp_cur;
                            max_b = vcp_max;
                        }
                        ok
                    } else {
                        true
                    };

                    if !ok_hl && !ok_vcp {
                        drop(handle);
                        continue;
                    }

                    let span = max_b.saturating_sub(min_b).max(1) as u64;
                    let pct = (((cur_b.saturating_sub(min_b) as u64) * 100) / span).min(100) as u8;
                    let desc_arr = pm.szPhysicalMonitorDescription;
                    let raw_desc_len = desc_arr
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc_arr.len());
                    let dxva_desc = String::from_utf16_lossy(&desc_arr[..raw_desc_len])
                        .trim()
                        .to_string();

                    let edid_name = hw_code.as_deref().and_then(|c| edid_map.get(c)).cloned();
                    let friendly = edid_name.unwrap_or_else(|| {
                        if !dxva_desc.is_empty()
                            && !dxva_desc.to_ascii_lowercase().contains("generic")
                        {
                            dxva_desc
                        } else {
                            format!("Ekran {}", idx + 1)
                        }
                    });
                    let clean_dev = lm.descriptor.device_id.replace(['\\', '.'], "");
                    discovered.push(MonEntry {
                        id: format!("ddc-{clean_dev}-{sub}"),
                        name: friendly,
                        handle,
                        cur_pct: pct,
                        min_v: min_b,
                        max_v: max_b,
                        use_vcp,
                        #[cfg(test)]
                        skip_win32_io: false,
                    });
                }
            }
        }

        let snap: Vec<ExternalMonitorBrightness> = discovered
            .iter()
            .map(|m| ExternalMonitorBrightness {
                id: m.id.clone(),
                name: m.name.clone(),
                brightness_percent: m.cur_pct,
                is_internal: false,
            })
            .collect();

        // Swap under lock, then drop old entries outside the mutex so DestroyPhysicalMonitors
        // runs without blocking concurrent set_brightness/snapshot calls and never invalidates
        // any handle whose Arc clone is still held by aurora-ddcci.
        let old_entries = {
            let mut guard = self.monitors.lock();
            std::mem::replace(&mut *guard, discovered)
        };
        drop(old_entries);
        snap
    }

    pub fn snapshot(&self) -> Vec<ExternalMonitorBrightness> {
        self.monitors
            .lock()
            .iter()
            .map(|m| ExternalMonitorBrightness {
                id: m.id.clone(),
                name: m.name.clone(),
                brightness_percent: m.cur_pct,
                is_internal: false,
            })
            .collect()
    }

    pub fn set_brightness(&self, id: &str, pct: u8) {
        let clamped = pct.min(100);
        if let Some(m) = self.monitors.lock().iter_mut().find(|m| m.id == id) {
            m.cur_pct = clamped;
        }
        if let Some(tx) = &self.write_tx {
            let _ = tx.try_send((id.to_string(), clamped));
        }
    }
}

impl Drop for BrightnessController {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        drop(self.write_tx.take());
        if let Some(jh) = self.worker_join.take() {
            let _ = jh.join();
        }
        let old_entries = std::mem::take(&mut *self.monitors.lock());
        drop(old_entries);
    }
}

fn query_monitor_hw_code(device_name: &str) -> Option<String> {
    let wide: Vec<u16> = device_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 and `dd.cb` is initialized to the exact struct size.
    unsafe {
        let mut dd = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if EnumDisplayDevicesW(PCWSTR(wide.as_ptr()), 0, &mut dd, 0).as_bool() {
            let n = dd
                .DeviceID
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(dd.DeviceID.len());
            let dev_id = String::from_utf16_lossy(&dd.DeviceID[..n]);
            return extract_hw_code(&dev_id);
        }
    }
    None
}

pub fn extract_hw_code(device_id: &str) -> Option<String> {
    let parts: Vec<&str> = device_id.split('\\').collect();
    if parts.len() >= 2 && !parts[1].is_empty() {
        Some(parts[1].to_ascii_uppercase())
    } else {
        None
    }
}

/// Parses real EDID 18-byte descriptor blocks (tag `0xFC` monitor name) directly from HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY!
fn read_edid_friendly_names() -> HashMap<String, String> {
    let mut map = HashMap::new();
    // SAFETY: Read-only HKLM DISPLAY registry enumeration; every opened `HKEY` (`h_disp`, `h_hw`,
    // `h_dp`) is closed via `RegCloseKey` before exiting its scope, and all buffers match lengths.
    unsafe {
        let base = windows::core::w!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY");
        let mut h_disp = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, base, 0, KEY_READ, &mut h_disp).is_err() {
            return map;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = RegEnumKeyExW(
                h_disp,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            );
            idx += 1;
            if rc == ERROR_MORE_DATA {
                continue;
            }
            if rc.is_err() || rc == ERROR_NO_MORE_ITEMS {
                break;
            }
            let hw = String::from_utf16_lossy(&name_buf[..name_len as usize]).to_ascii_uppercase();
            let mut h_hw = HKEY::default();
            if RegOpenKeyExW(h_disp, PCWSTR(name_buf.as_ptr()), 0, KEY_READ, &mut h_hw).is_ok() {
                let mut i2 = 0u32;
                loop {
                    let mut inst_buf = [0u16; 256];
                    let mut inst_len = inst_buf.len() as u32;
                    let rc2 = RegEnumKeyExW(
                        h_hw,
                        i2,
                        windows::core::PWSTR(inst_buf.as_mut_ptr()),
                        &mut inst_len,
                        None,
                        windows::core::PWSTR::null(),
                        None,
                        None,
                    );
                    i2 += 1;
                    if rc2 == ERROR_MORE_DATA {
                        continue;
                    }
                    if rc2.is_err() || rc2 == ERROR_NO_MORE_ITEMS {
                        break;
                    }
                    let inst = String::from_utf16_lossy(&inst_buf[..inst_len as usize]);
                    let dp: Vec<u16> = format!(r"{inst}\Device Parameters")
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    let mut h_dp = HKEY::default();
                    if RegOpenKeyExW(h_hw, PCWSTR(dp.as_ptr()), 0, KEY_READ, &mut h_dp).is_ok() {
                        let mut edid = vec![0u8; 512];
                        let mut sz = edid.len() as u32;
                        let mut q_rc = RegQueryValueExW(
                            h_dp,
                            windows::core::w!("EDID"),
                            None,
                            None,
                            Some(edid.as_mut_ptr()),
                            Some(&mut sz),
                        );
                        if q_rc == ERROR_MORE_DATA && (128..=8192).contains(&sz) {
                            edid.resize(sz as usize, 0);
                            q_rc = RegQueryValueExW(
                                h_dp,
                                windows::core::w!("EDID"),
                                None,
                                None,
                                Some(edid.as_mut_ptr()),
                                Some(&mut sz),
                            );
                        }
                        if q_rc.is_ok() && sz >= 128 {
                            if let Some(model) =
                                parse_edid_model_name(&edid[..(sz as usize).min(edid.len())])
                            {
                                map.insert(hw.clone(), model);
                            }
                        }
                        let _ = RegCloseKey(h_dp);
                    }
                }
                let _ = RegCloseKey(h_hw);
            }
        }
        let _ = RegCloseKey(h_disp);
    }
    map
}

pub fn parse_edid_model_name(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 {
        return None;
    }
    for offset in [54usize, 72, 90, 108] {
        if edid[offset] == 0 && edid[offset + 1] == 0 && edid[offset + 3] == 0xFC {
            let raw = &edid[offset + 5..offset + 18];
            let s: String = raw
                .iter()
                .take_while(|&&b| b != 0x0A && b != 0x00)
                .filter(|&&b| (0x20..=0x7E).contains(&b))
                .map(|&b| b as char)
                .collect();
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn physical_monitor_handle_arc_prevents_use_after_free_across_discover_and_drop() {
        let drops = Arc::new(AtomicUsize::new(0));
        let ctrl = BrightnessController::new();

        let h1 = Arc::new(PhysicalMonitorHandle::new_synthetic(
            101,
            Arc::clone(&drops),
        ));
        {
            let mut guard = ctrl.monitors.lock();
            guard.push(MonEntry {
                id: "ddc-test-0".into(),
                name: "Test Monitor".into(),
                handle: Arc::clone(&h1),
                cur_pct: 40,
                min_v: 0,
                max_v: 100,
                use_vcp: false,
                skip_win32_io: true,
            });
        }
        drop(h1);

        // Simulate worker thread holding an Arc clone mid-I2C write while discover() replaces the list.
        let worker_held = Arc::clone(&ctrl.monitors.lock()[0].handle);
        assert_eq!(drops.load(Ordering::SeqCst), 0);

        let h2 = Arc::new(PhysicalMonitorHandle::new_synthetic(
            202,
            Arc::clone(&drops),
        ));
        let old = {
            let mut guard = ctrl.monitors.lock();
            std::mem::replace(
                &mut *guard,
                vec![MonEntry {
                    id: "ddc-test-0".into(),
                    name: "Test Monitor".into(),
                    handle: h2,
                    cur_pct: 50,
                    min_v: 0,
                    max_v: 100,
                    use_vcp: false,
                    skip_win32_io: true,
                }],
            )
        };
        drop(old);

        // Old handle must NOT be destroyed while worker_held still holds an Arc reference!
        assert_eq!(drops.load(Ordering::SeqCst), 0);
        assert_eq!(worker_held.raw().0 as isize, 101);
        drop(worker_held);
        assert_eq!(drops.load(Ordering::SeqCst), 1);

        // Concurrent set_brightness + monitor replacement + Drop must join cleanly and destroy h2.
        let mut threads = Vec::new();
        for i in 0..4u8 {
            let mons = Arc::clone(&ctrl.monitors);
            let tx = ctrl.write_tx.clone();
            let drops_c = Arc::clone(&drops);
            threads.push(std::thread::spawn(move || {
                for step in 0..25u8 {
                    let pct = (i * 20 + step) % 101;
                    if let Some(m) = mons.lock().iter_mut().find(|m| m.id == "ddc-test-0") {
                        m.cur_pct = pct;
                    }
                    if let Some(ref s) = tx {
                        let _ = s.try_send(("ddc-test-0".into(), pct));
                    }
                    if step % 10 == 0 {
                        let replacement = Arc::new(PhysicalMonitorHandle::new_synthetic(
                            300 + (i as isize) * 10 + step as isize,
                            Arc::clone(&drops_c),
                        ));
                        let prev = {
                            let mut g = mons.lock();
                            std::mem::replace(
                                &mut *g,
                                vec![MonEntry {
                                    id: "ddc-test-0".into(),
                                    name: "Test Monitor".into(),
                                    handle: replacement,
                                    cur_pct: pct,
                                    min_v: 0,
                                    max_v: 100,
                                    use_vcp: false,
                                    skip_win32_io: true,
                                }],
                            )
                        };
                        drop(prev);
                    }
                }
            }));
        }
        for t in threads {
            t.join()
                .expect("concurrent brightness thread should finish");
        }
        drop(ctrl);

        // Initial 2 handles + 4 threads * 3 replacements (steps 0, 10, 20) = 14 total handles dropped.
        assert_eq!(drops.load(Ordering::SeqCst), 14);
    }
}
