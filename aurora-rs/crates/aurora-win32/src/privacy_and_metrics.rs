use aurora_core::{
    BackgroundTrayApp, KeyboardLayoutInfo, PrivacySnapshot, SystemMetricsSnapshot, TopProcessInfo,
};
use base64::Engine;
use crossbeam_channel::{Sender, TrySendError};
use std::collections::{HashMap, HashSet};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::demand::{DataDemand, DemandTracker};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HWND, LPARAM, NO_ERROR, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetSuspendState, SetThreadExecutionState, ES_CONTINUOUS,
    ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY, KEY_READ, REG_BINARY, REG_DWORD,
    REG_EXPAND_SZ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    CreateEventW, GetSystemTimes, OpenProcess, ResetEvent, SetEvent, TerminateProcess,
    WaitForMultipleObjects, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, GetKeyboardLayoutList, HKL, KLF_SETFORPROCESS,
};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX64,
    FOLDERID_ProgramFilesX86, FOLDERID_RoamingAppData, FOLDERID_System, FOLDERID_SystemX86,
    FOLDERID_UserProgramFiles, FOLDERID_Windows, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr,
    TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_ENABLEPROFILE, TF_IPPMF_FORSESSION,
    TF_PROFILETYPE_KEYBOARDLAYOUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetGUIThreadInfo, GetWindowThreadProcessId, IsWindow, PostMessageW,
    SendNotifyMessageW, GUITHREADINFO, HWND_BROADCAST, SC_MONITORPOWER, WM_CLOSE, WM_SYSCOMMAND,
};

/// Deterministic RAII guard for owned Win32 kernel `HANDLE`s (Toolhelp32 snapshots, process handles, events).
struct OwnedHandle(HANDLE);

impl OwnedHandle {
    #[inline]
    fn new(handle: HANDLE) -> Option<Self> {
        if handle.is_invalid() {
            None
        } else {
            Some(Self(handle))
        }
    }

    #[inline]
    fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a valid owned Win32 kernel handle acquired via
            // `CreateToolhelp32Snapshot`, `OpenProcess`, or `CreateEventW`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Deterministic RAII guard for IP Helper `MIB_IF_TABLE2` buffers allocated by `GetIfTable2`.
struct OwnedMibTable(*mut MIB_IF_TABLE2);

impl OwnedMibTable {
    #[inline]
    fn as_ptr(&self) -> *const MIB_IF_TABLE2 {
        self.0
    }
}

impl Drop for OwnedMibTable {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by `GetIfTable2` and has not been freed yet.
            unsafe {
                FreeMibTable(self.0 as *const _);
            }
        }
    }
}

/// Ultra-lightweight Win32 `CreateToolhelp32Snapshot` process name set (replaces heavy .NET `Process.GetProcesses()`!).
pub fn snapshot_running_process_names() -> HashSet<String> {
    let mut set = HashSet::with_capacity(200);
    // SAFETY: `CreateToolhelp32Snapshot` returns an owned handle wrapped immediately in
    // `OwnedHandle`; `PROCESSENTRY32W::dwSize` is initialized to its exact struct size.
    unsafe {
        let Ok(raw_snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return set;
        };
        let Some(snap) = OwnedHandle::new(raw_snap) else {
            return set;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap.raw(), &mut pe).is_ok() {
            loop {
                let n = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                let stem = exe
                    .trim_end_matches(".exe")
                    .trim_end_matches(".EXE")
                    .to_ascii_lowercase();
                if !stem.is_empty() {
                    set.insert(stem);
                }
                if Process32NextW(snap.raw(), &mut pe).is_err() {
                    break;
                }
            }
        }
    }
    set
}

const MIC_CONSENT_SUBKEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
const CAM_CONSENT_SUBKEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam";
const PRIVACY_BURST_DEBOUNCE_MS: u32 = 60;
const PRIVACY_ACTIVE_GHOST_GUARD_MS: u32 = 8_000;

/// Returns `true` when a CapabilityAccessManager `Value` string denies access (case-insensitive `"Deny"`).
pub(crate) fn is_consent_value_denied(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().eq_ignore_ascii_case("Deny"))
}

/// Returns `INFINITE` when idle (0.000% CPU) or `8000ms` while mic/camera is active (ghost-crash guard).
pub(crate) fn privacy_wait_timeout_ms(snap: &PrivacySnapshot) -> u32 {
    if snap.mic_active || snap.camera_active {
        PRIVACY_ACTIVE_GHOST_GUARD_MS
    } else {
        INFINITE
    }
}

fn read_consent_value_denied(root: HKEY, subkey: &str) -> bool {
    let path_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Opens consent registry key read-only with NUL-terminated `path_w` and closes `h_cap`.
    unsafe {
        let mut h_cap = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(path_w.as_ptr()), 0, KEY_READ, &mut h_cap).is_err() {
            return false;
        }
        let val = read_reg_string_value(h_cap, "Value");
        let _ = RegCloseKey(h_cap);
        is_consent_value_denied(val.as_deref())
    }
}

/// Zero-UAC Camera & Microphone Privacy LED detector with ghost-crash guard and privacy-block detection.
pub fn query_privacy_snapshot() -> PrivacySnapshot {
    let mut cached_procs: Option<HashSet<String>> = None;
    let cam_apps = read_consent_capability("webcam", &mut cached_procs);
    let mic_apps = read_consent_capability("microphone", &mut cached_procs);
    let mic_privacy_blocked = read_consent_value_denied(HKEY_CURRENT_USER, MIC_CONSENT_SUBKEY)
        || read_consent_value_denied(HKEY_LOCAL_MACHINE, MIC_CONSENT_SUBKEY);
    PrivacySnapshot {
        camera_active: !cam_apps.is_empty(),
        mic_active: !mic_apps.is_empty(),
        mic_privacy_blocked,
        camera_apps: cam_apps,
        mic_apps,
    }
}

struct WatchedConsentKey {
    subkey: &'static str,
    hkey: Option<HKEY>,
    event: HANDLE,
    armed: bool,
}

impl WatchedConsentKey {
    fn new(subkey: &'static str) -> Option<Self> {
        // SAFETY: Creates an unnamed auto-reset Win32 event closed deterministically in `Drop`.
        let event = unsafe { CreateEventW(None, false, false, None).ok()? };
        Some(Self {
            subkey,
            hkey: None,
            event,
            armed: false,
        })
    }

    fn ensure_armed(&mut self) -> bool {
        if self.armed && self.hkey.is_some() {
            return true;
        }
        if self.hkey.is_none() {
            let path_w: Vec<u16> = self
                .subkey
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut h = HKEY::default();
            // SAFETY: Opens HKCU consent subkey with `KEY_NOTIFY`; closed via `close_key()`/`Drop`.
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(path_w.as_ptr()),
                    0,
                    KEY_NOTIFY,
                    &mut h,
                )
            };
            if opened.is_err() {
                return false;
            }
            self.hkey = Some(h);
        }
        let Some(hkey) = self.hkey else {
            return false;
        };
        // SAFETY: `hkey` and `self.event` are live handles owned by `self`; on failure `hkey` is
        // closed immediately so no handle leaks.
        unsafe {
            let _ = ResetEvent(self.event);
            let res = RegNotifyChangeKeyValue(
                hkey,
                true,
                REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
                self.event,
                true,
            );
            if res.is_ok() {
                self.armed = true;
                true
            } else {
                let _ = RegCloseKey(hkey);
                self.hkey = None;
                self.armed = false;
                false
            }
        }
    }

    fn close_key(&mut self) {
        if let Some(hkey) = self.hkey.take() {
            // SAFETY: `hkey` was exclusively owned by `self` and is closed once.
            unsafe {
                let _ = RegCloseKey(hkey);
            }
        }
        self.armed = false;
    }
}

impl Drop for WatchedConsentKey {
    fn drop(&mut self) {
        self.close_key();
        if !self.event.is_invalid() {
            // SAFETY: `self.event` was created in `new` and is closed once on Drop.
            unsafe {
                let _ = CloseHandle(self.event);
            }
        }
    }
}

/// Zero-idle-CPU event-driven watcher for Windows CapabilityAccessManager `microphone` and `webcam`
/// registry trees using `RegNotifyChangeKeyValue` + `WaitForMultipleObjects`.
pub struct PrivacyWatcher {
    stop_event: Option<isize>,
    join: Option<JoinHandle<()>>,
}

impl Default for PrivacyWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl PrivacyWatcher {
    pub fn new() -> Self {
        Self {
            stop_event: None,
            join: None,
        }
    }

    pub fn start(&mut self, tx: Sender<PrivacySnapshot>, wake_hwnd: isize) -> bool {
        self.stop();
        // SAFETY: Creates a manual-reset stop event closed deterministically in `stop()` or on spawn failure.
        let stop_handle = match unsafe { CreateEventW(None, true, false, None) } {
            Ok(h) => h,
            Err(_) => return false,
        };
        let stop_raw = stop_handle.0 as isize;
        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<()>(1);
        let spawned = thread::Builder::new()
            .name("aurora-privacy-watcher".into())
            .spawn(move || {
                run_privacy_watcher_loop(stop_raw, tx, wake_hwnd, ready_tx);
            });
        match spawned {
            Ok(jh) => {
                self.stop_event = Some(stop_raw);
                self.join = Some(jh);
                let _ = ready_rx.recv();
                true
            }
            Err(_) => {
                // SAFETY: Worker thread did not spawn, so close `stop_handle` immediately.
                unsafe {
                    let _ = CloseHandle(stop_handle);
                }
                false
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(raw) = self.stop_event {
            // SAFETY: Signals the live manual-reset `stop_event` owned by `self` before joining worker.
            unsafe {
                let _ = SetEvent(HANDLE(raw as *mut _));
            }
        }
        if let Some(jh) = self.join.take() {
            let _ = jh.join();
        }
        if let Some(raw) = self.stop_event.take() {
            // SAFETY: Worker thread has been joined, so closing `stop_event` has exclusive ownership.
            unsafe {
                let _ = CloseHandle(HANDLE(raw as *mut _));
            }
        }
    }
}

impl Drop for PrivacyWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_privacy_watcher_loop(
    stop_raw: isize,
    tx: Sender<PrivacySnapshot>,
    wake_hwnd: isize,
    ready_tx: Sender<()>,
) {
    let stop_event = HANDLE(stop_raw as *mut _);
    let mut keys: Vec<WatchedConsentKey> = [MIC_CONSENT_SUBKEY, CAM_CONSENT_SUBKEY]
        .into_iter()
        .filter_map(WatchedConsentKey::new)
        .collect();

    for key in &mut keys {
        let _ = key.ensure_armed();
    }

    let mut last_snap = query_privacy_snapshot();
    match tx.try_send(last_snap.clone()) {
        Ok(()) => crate::hardware_osd::post_wake_ui(wake_hwnd),
        Err(TrySendError::Full(_)) => {}
        Err(TrySendError::Disconnected(_)) => {
            let _ = ready_tx.send(());
            return;
        }
    }
    let _ = ready_tx.send(());

    let mut handles: Vec<HANDLE> = Vec::with_capacity(1 + keys.len());
    let mut key_indices: Vec<usize> = Vec::with_capacity(keys.len());

    loop {
        handles.clear();
        key_indices.clear();
        handles.push(stop_event);
        for (idx, key) in keys.iter_mut().enumerate() {
            if key.armed && key.hkey.is_some() {
                handles.push(key.event);
                key_indices.push(idx);
            }
        }

        let timeout_ms = privacy_wait_timeout_ms(&last_snap);
        // SAFETY: `handles` holds valid live event handles (`stop_event` + owned `WatchedConsentKey` events).
        let wait_res = unsafe { WaitForMultipleObjects(&handles, false, timeout_ms) };
        if wait_res == WAIT_OBJECT_0 {
            break;
        }

        let wait_code = wait_res.0;
        let stop_base = WAIT_OBJECT_0.0;
        if wait_res == WAIT_TIMEOUT {
            // Active-state ghost-crash guard wake: re-query without tearing down armed watchers.
        } else if wait_code > stop_base && (wait_code - stop_base) < handles.len() as u32 {
            let triggered_slot = (wait_code - stop_base - 1) as usize;
            keys[key_indices[triggered_slot]].armed = false;

            // Coalesce bursty registry updates; abort immediately if stop() fires.
            // SAFETY: `stop_event` remains live until `PrivacyWatcher::stop` joins this thread.
            if unsafe { WaitForSingleObject(stop_event, PRIVACY_BURST_DEBOUNCE_MS) }
                == WAIT_OBJECT_0
            {
                break;
            }

            // Consume any sibling key event that also fired during the debounce window.
            for &ki in &key_indices {
                if keys[ki].armed
                    // SAFETY: `keys[ki].event` is owned by `keys` on this thread.
                    && unsafe { WaitForSingleObject(keys[ki].event, 0) } == WAIT_OBJECT_0
                {
                    keys[ki].armed = false;
                }
            }

            // Re-arm before querying so updates racing with query_privacy_snapshot() are never lost.
            for key in &mut keys {
                let _ = key.ensure_armed();
            }
        } else {
            // WAIT_FAILED or WAIT_ABANDONED: exit cleanly instead of busy-looping.
            break;
        }

        let snap = query_privacy_snapshot();
        if snap != last_snap {
            last_snap = snap.clone();
            match tx.try_send(snap) {
                Ok(()) => crate::hardware_osd::post_wake_ui(wake_hwnd),
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => break,
            }
        }
    }
}

fn read_consent_capability(cap: &str, cached_procs: &mut Option<HashSet<String>>) -> Vec<String> {
    let mut active = Vec::new();
    let path_w: Vec<u16> = format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{cap}"
    )
    .encode_utf16()
    .chain(std::iter::once(0))
    .collect();

    // SAFETY: Read-only HKCU ConsentStore enumeration; every opened `HKEY` (`h_cap`, `h_np`,
    // `h_app`) is closed via `RegCloseKey` before exiting its scope.
    unsafe {
        let mut h_cap = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path_w.as_ptr()),
            0,
            KEY_READ,
            &mut h_cap,
        )
        .is_err()
        {
            return active;
        }
        let mut idx = 0u32;
        loop {
            let mut sub_buf = [0u16; 256];
            let mut sub_len = sub_buf.len() as u32;
            if RegEnumKeyExW(
                h_cap,
                idx,
                windows::core::PWSTR(sub_buf.as_mut_ptr()),
                &mut sub_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            idx += 1;
            let sub = String::from_utf16_lossy(&sub_buf[..sub_len as usize]);
            if sub.eq_ignore_ascii_case("NonPackaged") {
                let mut h_np = HKEY::default();
                if RegOpenKeyExW(h_cap, PCWSTR(sub_buf.as_ptr()), 0, KEY_READ, &mut h_np).is_ok() {
                    let mut i2 = 0u32;
                    loop {
                        let mut eb = [0u16; 320];
                        let mut el = eb.len() as u32;
                        if RegEnumKeyExW(
                            h_np,
                            i2,
                            windows::core::PWSTR(eb.as_mut_ptr()),
                            &mut el,
                            None,
                            windows::core::PWSTR::null(),
                            None,
                            None,
                        )
                        .is_err()
                        {
                            break;
                        }
                        i2 += 1;
                        let mut h_app = HKEY::default();
                        if RegOpenKeyExW(h_np, PCWSTR(eb.as_ptr()), 0, KEY_READ, &mut h_app).is_ok()
                        {
                            if is_consent_active(h_app) {
                                let raw =
                                    String::from_utf16_lossy(&eb[..el as usize]).replace('#', "\\");
                                let stem = std::path::Path::new(&raw)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                let procs =
                                    cached_procs.get_or_insert_with(snapshot_running_process_names);
                                if !stem.is_empty()
                                    && !stem.to_ascii_lowercase().contains("aurora")
                                    && procs.contains(&stem.to_ascii_lowercase())
                                {
                                    active.push(stem);
                                }
                            }
                            let _ = RegCloseKey(h_app);
                        }
                    }
                    let _ = RegCloseKey(h_np);
                }
            } else {
                let mut h_app = HKEY::default();
                if RegOpenKeyExW(h_cap, PCWSTR(sub_buf.as_ptr()), 0, KEY_READ, &mut h_app).is_ok() {
                    if is_consent_active(h_app) && !sub.to_ascii_lowercase().contains("aurora") {
                        let friendly = sub.split('_').next().unwrap_or(&sub).to_string();
                        let procs = cached_procs.get_or_insert_with(snapshot_running_process_names);
                        let pkg_low = friendly.to_ascii_lowercase();
                        let mut matched = procs.contains(&pkg_low);
                        if !matched {
                            for token in pkg_low.split(['.', '-', ' ']) {
                                if token.len() >= 4
                                    && !matches!(
                                        token,
                                        "microsoft" | "windows" | "desktop" | "store"
                                    )
                                    && procs
                                        .iter()
                                        .any(|p| p.contains(token) || token.contains(p.as_str()))
                                {
                                    matched = true;
                                    break;
                                }
                            }
                        }
                        if matched {
                            active.push(friendly);
                        }
                    }
                    let _ = RegCloseKey(h_app);
                }
            }
        }
        let _ = RegCloseKey(h_cap);
    }
    active.truncate(4);
    active
}

unsafe fn is_consent_active(hkey: HKEY) -> bool {
    let mut start = 0u64;
    let mut stop = 1u64;
    let mut sz1 = 8u32;
    let mut sz2 = 8u32;
    // SAFETY: Caller supplies an open readable `HKEY`; `start`/`stop` are 8-byte stack `u64`s matching `sz1`/`sz2`.
    let (ok1, ok2) = unsafe {
        (
            RegQueryValueExW(
                hkey,
                windows::core::w!("LastUsedTimeStart"),
                None,
                None,
                Some(&mut start as *mut _ as *mut u8),
                Some(&mut sz1),
            )
            .is_ok(),
            RegQueryValueExW(
                hkey,
                windows::core::w!("LastUsedTimeStop"),
                None,
                None,
                Some(&mut stop as *mut _ as *mut u8),
                Some(&mut sz2),
            )
            .is_ok(),
        )
    };
    ok1 && ok2 && start > 0 && stop == 0
}

/// Stateful CPU + RAM + Live Network Mbps + Battery + Top-3 Process sampler with strict
/// [`DataDemand`] gating (0 Win32 syscalls when demand is off or display is asleep/locked).
pub struct MetricsSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    cpu_baseline_valid: bool,
    prev_net_in: u64,
    prev_net_out: u64,
    prev_net_at: Option<Instant>,
}

impl Default for MetricsSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricsSampler {
    /// Data slices handled by [`MetricsSampler`].
    pub const RELEVANT_DEMAND: DataDemand = DataDemand::from_bits_truncate(
        DataDemand::SYSTEM_METRICS.bits()
            | DataDemand::NETWORK_SPEED.bits()
            | DataDemand::TOP_PROCESSES.bits()
            | DataDemand::BATTERY_BT.bits(),
    );

    pub fn new() -> Self {
        let (idle, kernel, user) = read_system_times();
        let (net_in, net_out, net_at) = match read_active_interface_octets() {
            Some((i, o)) => (i, o, Some(Instant::now())),
            None => (0, 0, None),
        };
        Self {
            prev_idle: idle,
            prev_kernel: kernel,
            prev_user: user,
            cpu_baseline_valid: idle != 0 || kernel != 0 || user != 0,
            prev_net_in: net_in,
            prev_net_out: net_out,
            prev_net_at: net_at,
        }
    }

    /// Creates a lazy sampler that performs zero Win32 syscalls until a demanded slice is sampled.
    pub fn new_lazy() -> Self {
        Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            cpu_baseline_valid: false,
            prev_net_in: 0,
            prev_net_out: 0,
            prev_net_at: None,
        }
    }

    /// Backward-compatible unconditional sampler (`v8.4.9` callers).
    /// Delegates cleanly through [`Self::sample_with_demand`].
    pub fn sample(&mut self, include_top_processes: bool) -> SystemMetricsSnapshot {
        let mut demand = DataDemand::DISPLAY_AWAKE
            | DataDemand::SYSTEM_METRICS
            | DataDemand::NETWORK_SPEED
            | DataDemand::BATTERY_BT;
        if include_top_processes {
            demand |= DataDemand::TOP_PROCESSES;
        }
        self.sample_with_demand(demand).unwrap_or_default()
    }

    /// Demand-gated sampler querying [`DemandTracker::effective`] directly.
    /// Returns `None` with zero Win32 calls when the display is off/locked or no metrics slice is demanded.
    pub fn sample_with_tracker(
        &mut self,
        tracker: &DemandTracker,
    ) -> Option<SystemMetricsSnapshot> {
        self.sample_with_demand(tracker.effective())
    }

    /// Demand-gated sampler: completely skips `GetSystemTimes`, `GlobalMemoryStatusEx`, `GetIfTable2`,
    /// `GetSystemPowerStatus`, and `CreateToolhelp32Snapshot` whenever their corresponding
    /// [`DataDemand`] flags are unset OR [`DataDemand::DISPLAY_AWAKE`] is cleared.
    ///
    /// Returns `None` when the display is off/locked or none of [`Self::RELEVANT_DEMAND`] are requested.
    pub fn sample_with_demand(&mut self, demand: DataDemand) -> Option<SystemMetricsSnapshot> {
        self.sample_with_demand_using(
            demand,
            Instant::now(),
            read_system_times,
            read_memory_status,
            read_active_interface_octets,
            read_battery_status,
            || query_top_memory_processes(3),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_with_demand_using<FCpu, FMem, FNet, FBatt, FProcs>(
        &mut self,
        demand: DataDemand,
        now: Instant,
        mut read_cpu: FCpu,
        mut read_mem: FMem,
        mut read_net: FNet,
        mut read_batt: FBatt,
        mut read_procs: FProcs,
    ) -> Option<SystemMetricsSnapshot>
    where
        FCpu: FnMut() -> (u64, u64, u64),
        FMem: FnMut() -> (f32, f32, f32),
        FNet: FnMut() -> Option<(u64, u64)>,
        FBatt: FnMut() -> (bool, u8, bool),
        FProcs: FnMut() -> Vec<TopProcessInfo>,
    {
        let effective = demand.effective();
        if !effective.intersects(Self::RELEVANT_DEMAND) {
            // Invalidate delta baselines while parked/asleep so waking does not compute stale deltas.
            self.cpu_baseline_valid = false;
            self.prev_net_at = None;
            return None;
        }

        let want_sys = effective.contains(DataDemand::SYSTEM_METRICS);
        let want_net = effective.contains(DataDemand::NETWORK_SPEED);
        let want_batt = effective.contains(DataDemand::BATTERY_BT);
        let want_procs = effective.contains(DataDemand::TOP_PROCESSES);

        let (cpu_percent, ram_percent, ram_used_gb, ram_total_gb) = if want_sys {
            let (idle, kernel, user) = read_cpu();
            let cpu = if self.cpu_baseline_valid {
                let d_idle = idle.saturating_sub(self.prev_idle);
                let d_tot = kernel
                    .saturating_sub(self.prev_kernel)
                    .saturating_add(user.saturating_sub(self.prev_user));
                if d_tot > 0 {
                    (((d_tot.saturating_sub(d_idle)) as f64 / d_tot as f64) * 100.0)
                        .clamp(0.0, 100.0) as f32
                } else {
                    0.0
                }
            } else {
                0.0
            };
            self.prev_idle = idle;
            self.prev_kernel = kernel;
            self.prev_user = user;
            self.cpu_baseline_valid = true;

            let (rp, ru, rt) = read_mem();
            (cpu, rp, ru, rt)
        } else {
            self.cpu_baseline_valid = false;
            (0.0, 0.0, 0.0, 0.0)
        };

        let (net_down_mbps, net_up_mbps) = if want_net {
            if let Some((cur_in, cur_out)) = read_net() {
                let speeds = if let Some(prev_at) = self.prev_net_at {
                    let elapsed = now.saturating_duration_since(prev_at).as_secs_f64();
                    compute_net_mbps(
                        self.prev_net_in,
                        self.prev_net_out,
                        cur_in,
                        cur_out,
                        elapsed,
                    )
                } else {
                    (0.0, 0.0)
                };
                self.prev_net_in = cur_in;
                self.prev_net_out = cur_out;
                self.prev_net_at = Some(now);
                speeds
            } else {
                (0.0, 0.0)
            }
        } else {
            self.prev_net_at = None;
            (0.0, 0.0)
        };

        let (battery_present, battery_percent, is_charging) = if want_batt {
            read_batt()
        } else {
            (false, 100, true)
        };

        let top_processes = if want_procs { read_procs() } else { vec![] };

        Some(SystemMetricsSnapshot {
            cpu_percent,
            ram_percent,
            ram_used_gb,
            ram_total_gb,
            net_down_mbps,
            net_up_mbps,
            battery_present,
            battery_percent,
            is_charging,
            top_processes,
        })
    }
}

fn read_memory_status() -> (f32, f32, f32) {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `mem.dwLength` is initialized to `size_of::<MEMORYSTATUSEX>()` and `&mut mem` is valid.
    unsafe {
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            let tot = mem.ullTotalPhys as f32 / (1024.0 * 1024.0 * 1024.0);
            let avail = mem.ullAvailPhys as f32 / (1024.0 * 1024.0 * 1024.0);
            (mem.dwMemoryLoad as f32, (tot - avail).max(0.0), tot)
        } else {
            (0.0, 0.0, 16.0)
        }
    }
}

/// Queries the live OS battery/AC status directly (`(battery_present, percent, is_charging)`).
pub fn query_system_power_status() -> (bool, u8, bool) {
    read_battery_status()
}

fn read_battery_status() -> (bool, u8, bool) {
    let mut pwr = SYSTEM_POWER_STATUS::default();
    // SAFETY: `&mut pwr` points to a valid zero-initialized `SYSTEM_POWER_STATUS` struct.
    unsafe {
        if GetSystemPowerStatus(&mut pwr).is_ok()
            && pwr.BatteryFlag != 128
            && pwr.BatteryLifePercent <= 100
        {
            (true, pwr.BatteryLifePercent, pwr.ACLineStatus == 1)
        } else {
            (false, 100, true)
        }
    }
}

pub fn compute_net_mbps(
    prev_in: u64,
    prev_out: u64,
    cur_in: u64,
    cur_out: u64,
    elapsed_secs: f64,
) -> (f32, f32) {
    if elapsed_secs <= 0.01 {
        return (0.0, 0.0);
    }
    let d_in = cur_in.saturating_sub(prev_in) as f64;
    let d_out = cur_out.saturating_sub(prev_out) as f64;
    let down = ((d_in * 8.0) / (elapsed_secs * 1_000_000.0)).max(0.0) as f32;
    let up = ((d_out * 8.0) / (elapsed_secs * 1_000_000.0)).max(0.0) as f32;
    ((down * 100.0).round() / 100.0, (up * 100.0).round() / 100.0)
}

const IF_FLAG_HARDWARE_INTERFACE: u8 = 0x01;
const IF_FLAG_FILTER_INTERFACE: u8 = 0x02;

/// Returns `true` only for active, non-loopback, non-tunnel hardware NIC rows,
/// excluding NDIS filter/virtual overlay layers that duplicate physical NIC octets.
pub(crate) fn should_count_interface_row(oper_up: bool, if_type: u32, flags_bitfield: u8) -> bool {
    let is_hardware = (flags_bitfield & IF_FLAG_HARDWARE_INTERFACE) != 0;
    let is_filter = (flags_bitfield & IF_FLAG_FILTER_INTERFACE) != 0;
    oper_up
        && if_type != IF_TYPE_SOFTWARE_LOOPBACK
        && if_type != IF_TYPE_TUNNEL
        && is_hardware
        && !is_filter
}

fn read_active_interface_octets() -> Option<(u64, u64)> {
    // SAFETY: `GetIfTable2` allocates a valid `MIB_IF_TABLE2` buffer with `NumEntries` rows
    // stored contiguously at `Table`. Wrapping in `OwnedMibTable` guarantees `FreeMibTable`
    // executes deterministically on all exit paths.
    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr) != NO_ERROR || table_ptr.is_null() {
            return None;
        }
        let table = OwnedMibTable(table_ptr);
        let num = (*table.as_ptr()).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table.as_ptr()).Table.as_ptr(), num);
        let mut total_in = 0u64;
        let mut total_out = 0u64;
        for row in rows {
            if should_count_interface_row(
                row.OperStatus == IfOperStatusUp,
                row.Type,
                row.InterfaceAndOperStatusFlags._bitfield,
            ) {
                total_in = total_in.saturating_add(row.InOctets);
                total_out = total_out.saturating_add(row.OutOctets);
            }
        }
        Some((total_in, total_out))
    }
}

fn read_system_times() -> (u64, u64, u64) {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: All three `FILETIME` pointers reference stack-allocated initialized storage.
    unsafe {
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | (t.dwLowDateTime as u64);
            return (f(idle), f(kernel), f(user));
        }
    }
    (0, 0, 0)
}

pub fn query_top_memory_processes(limit: usize) -> Vec<TopProcessInfo> {
    let mut list = Vec::new();
    let own_pid = std::process::id();
    // SAFETY: Toolhelp32 snapshot handle and every per-process `OpenProcess` handle are wrapped in
    // `OwnedHandle` RAII guards so no early return can leak kernel handles.
    unsafe {
        let Ok(raw_snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return list;
        };
        let Some(snap) = OwnedHandle::new(raw_snap) else {
            return list;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap.raw(), &mut pe).is_ok() {
            loop {
                let pid = pe.th32ProcessID;
                if pid > 4 && pid != own_pid {
                    let n = pe
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(pe.szExeFile.len());
                    let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                    let stem = exe
                        .trim_end_matches(".exe")
                        .trim_end_matches(".EXE")
                        .to_string();
                    let low = stem.to_ascii_lowercase();
                    if !matches!(
                        low.as_str(),
                        "explorer" | "dwm" | "csrss" | "svchost" | "system" | "aurora"
                    ) {
                        if let Ok(raw_hp) =
                            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                        {
                            if let Some(hp) = OwnedHandle::new(raw_hp) {
                                let mut pmc = PROCESS_MEMORY_COUNTERS::default();
                                if GetProcessMemoryInfo(
                                    hp.raw(),
                                    &mut pmc,
                                    std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                )
                                .is_ok()
                                {
                                    let mb = (pmc.WorkingSetSize / (1024 * 1024)) as u32;
                                    if mb >= 25 {
                                        list.push(TopProcessInfo {
                                            pid,
                                            name: stem,
                                            memory_mb: mb,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                if Process32NextW(snap.raw(), &mut pe).is_err() {
                    break;
                }
            }
        }
    }
    list.sort_by_key(|a| std::cmp::Reverse(a.memory_mb));
    list.truncate(limit);
    list
}

/// Returns `false` for critical OS processes and Aurora itself.
pub fn is_safe_to_terminate(name: &str) -> bool {
    let low_full = name.trim().to_ascii_lowercase();
    let low = low_full.trim_end_matches(".exe");
    !low.is_empty()
        && !matches!(
            low,
            "system"
                | "idle"
                | "registry"
                | "memory compression"
                | "explorer"
                | "dwm"
                | "csrss"
                | "wininit"
                | "winlogon"
                | "lsass"
                | "lsaiso"
                | "smss"
                | "services"
                | "svchost"
                | "fontdrvhost"
                | "audiodg"
                | "conhost"
                | "runtimebroker"
                | "sihost"
                | "taskhostw"
                | "spoolsv"
                | "werfault"
                | "ctfmon"
                | "smartscreen"
                | "taskmgr"
                | "aurora"
                | "aurora.app"
        )
}

/// Extracts the executable stem (without `.exe` or directory prefix) from a process name or full path.
pub fn extract_exe_stem(name_or_path: &str) -> &str {
    let trimmed = name_or_path.trim().trim_matches('"');
    let leaf = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim();
    if leaf.len() >= 4 && leaf[leaf.len() - 4..].eq_ignore_ascii_case(".exe") {
        &leaf[..leaf.len() - 4]
    } else {
        leaf
    }
}

struct ClosePidCtx {
    pid: u32,
    sent: usize,
}

unsafe extern "system" fn post_wm_close_for_pid_proc(
    hwnd: HWND,
    lparam: LPARAM,
) -> windows::Win32::Foundation::BOOL {
    // SAFETY: `lparam` points to stack-owned `ClosePidCtx` in `terminate_user_process_safe` for
    // the synchronous duration of `EnumWindows`.
    let ctx = unsafe { &mut *(lparam.0 as *mut ClosePidCtx) };
    let mut w_pid = 0u32;
    // SAFETY: `hwnd` is supplied by `EnumWindows` and `w_pid` is a stack `u32` out-parameter.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut w_pid)) };
    // SAFETY: `PostMessageW(WM_CLOSE)` is asynchronous and safely ignores invalid handles.
    if w_pid == ctx.pid && unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() {
        ctx.sent += 1;
    }
    windows::Win32::Foundation::BOOL(1)
}

/// Safe user-process termination guard: strictly verifies live process image stem matches `name`
/// (or stem extracted from an executable path) and forbids terminating critical OS processes or Aurora itself!
/// Sends graceful `WM_CLOSE` to matching PID windows and waits up to 800ms before escalating to `TerminateProcess`.
pub fn terminate_user_process_safe(name: &str, pid: u32) -> bool {
    let expected_stem = extract_exe_stem(name);
    if pid <= 4 || pid == std::process::id() || !is_safe_to_terminate(expected_stem) {
        return false;
    }
    let (live_stem, _) = crate::windows_catalog::query_process_image(pid);
    if live_stem.is_empty()
        || !live_stem.eq_ignore_ascii_case(expected_stem)
        || !is_safe_to_terminate(&live_stem)
    {
        return false;
    }
    // SAFETY: `OpenProcess` handle is wrapped immediately in `OwnedHandle`; `ClosePidCtx`
    // lives on the stack for the full synchronous duration of `EnumWindows`.
    unsafe {
        let raw_hp = match OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => h,
            Err(_) => match OpenProcess(PROCESS_TERMINATE, false, pid) {
                Ok(h) => h,
                Err(_) => return false,
            },
        };
        let Some(hp) = OwnedHandle::new(raw_hp) else {
            return false;
        };
        let mut ctx = ClosePidCtx { pid, sent: 0 };
        let _ = EnumWindows(
            Some(post_wm_close_for_pid_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
        if ctx.sent > 0 && WaitForSingleObject(hp.raw(), 800) == WAIT_OBJECT_0 {
            return true;
        }
        TerminateProcess(hp.raw(), 1).is_ok()
    }
}

/// Variant of `terminate_user_process_safe` that prefers the real exe stem from `executable_path`
/// when available (e.g. for tray entries whose display `name` differs from the binary stem).
pub fn terminate_user_process_with_path(name: &str, executable_path: &str, pid: u32) -> bool {
    let target = if !executable_path.trim().is_empty() {
        executable_path
    } else {
        name
    };
    terminate_user_process_safe(target, pid)
}

fn read_reg_string_value(hkey: HKEY, name: &str) -> Option<String> {
    let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut ty = REG_VALUE_TYPE::default();
    let mut bytes_len = 0u32;
    // SAFETY: Two-pass `RegQueryValueExW` on an open readable `hkey` with NUL-terminated `wide_name`
    // and a right-sized `Vec<u16>` output buffer.
    unsafe {
        let rc = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut bytes_len),
        );
        if rc.is_err() || bytes_len < 2 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
            return None;
        }
        let mut buf = vec![0u16; (bytes_len as usize).div_ceil(2) + 1];
        let mut buf_bytes = (buf.len() * 2) as u32;
        let rc2 = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut buf_bytes),
        );
        if rc2.is_err() || buf_bytes < 2 {
            return None;
        }
        let max_chars = (buf_bytes as usize / 2).min(buf.len());
        let end = buf[..max_chars]
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(max_chars);
        let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MAX_ICON_SNAPSHOT_BYTES: u32 = 512 * 1024;

/// Parsed metadata from a Windows 11 `HKCU\Control Panel\NotifyIconSettings\<id>` entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotifyIconRegistryEntry {
    pub tooltip: String,
    pub executable_path: String,
    pub icon_uid: Option<u32>,
    pub icon_guid: Option<String>,
    pub is_promoted: bool,
    pub icon_snapshot_b64: Option<String>,
}

fn read_reg_dword_value(hkey: HKEY, name: &str) -> Option<u32> {
    let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut ty = REG_VALUE_TYPE::default();
    let mut value = 0u32;
    let mut bytes_len = std::mem::size_of::<u32>() as u32;
    // SAFETY: Reads a 4-byte `REG_DWORD` into stack `value` from an open readable `hkey`.
    unsafe {
        let rc = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut bytes_len),
        );
        if rc.is_ok() && ty == REG_DWORD && bytes_len >= 4 {
            Some(value)
        } else {
            None
        }
    }
}

fn read_reg_binary_value(hkey: HKEY, name: &str, max_bytes: u32) -> Option<Vec<u8>> {
    let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut ty = REG_VALUE_TYPE::default();
    let mut bytes_len = 0u32;
    // SAFETY: Two-pass `RegQueryValueExW` on an open readable `hkey` capped by `max_bytes`.
    unsafe {
        let rc = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut bytes_len),
        );
        if rc.is_err() || ty != REG_BINARY || bytes_len == 0 || bytes_len > max_bytes {
            return None;
        }
        let mut buf = vec![0u8; bytes_len as usize];
        let mut actual_len = bytes_len;
        let rc2 = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut actual_len),
        );
        if rc2.is_err() || ty != REG_BINARY {
            return None;
        }
        buf.truncate(actual_len as usize);
        Some(buf)
    }
}

/// Validates the 8-byte PNG signature before base64-encoding an `IconSnapshot` blob.
pub fn encode_png_snapshot_b64(bytes: &[u8]) -> Option<String> {
    if bytes.len() > PNG_MAGIC.len() && bytes.starts_with(PNG_MAGIC) {
        Some(base64::engine::general_purpose::STANDARD.encode(bytes))
    } else {
        None
    }
}

/// Expands a leading Windows KnownFolder `{GUID}\...` prefix using the provided `(guid, path)` map.
pub fn expand_known_folder_prefix(raw: &str, known_folders: &[(&str, &str)]) -> String {
    let trimmed = raw.trim().trim_matches('"');
    if !trimmed.starts_with('{') {
        return trimmed.to_string();
    }
    let Some(close_idx) = trimmed.find('}') else {
        return trimmed.to_string();
    };
    let guid_token = &trimmed[..=close_idx];
    let rest = &trimmed[close_idx + 1..];
    if !rest.is_empty() && !rest.starts_with('\\') && !rest.starts_with('/') {
        return trimmed.to_string();
    }
    for &(guid, folder_raw) in known_folders {
        if guid_token.eq_ignore_ascii_case(guid) {
            let folder = folder_raw.trim().trim_end_matches(['\\', '/']);
            if !folder.is_empty() {
                if rest.is_empty() {
                    return folder.to_string();
                }
                let rest_norm = rest.replace('/', "\\");
                return format!("{folder}{rest_norm}");
            }
        }
    }
    trimmed.to_string()
}

fn collect_tray_known_folders() -> Vec<(&'static str, String)> {
    let specs: &[(&str, &GUID)] = &[
        (
            "{6D809377-6AF0-444B-8957-A3773F02200E}",
            &FOLDERID_ProgramFilesX64,
        ),
        (
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
            &FOLDERID_ProgramFilesX86,
        ),
        (
            "{905E63B6-C1BF-494E-B29C-65B732D3D21A}",
            &FOLDERID_ProgramFiles,
        ),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", &FOLDERID_System),
        (
            "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}",
            &FOLDERID_SystemX86,
        ),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", &FOLDERID_Windows),
        (
            "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}",
            &FOLDERID_LocalAppData,
        ),
        (
            "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}",
            &FOLDERID_RoamingAppData,
        ),
        (
            "{5CD7AEE2-2219-4A67-B85D-6C9CE15660CB}",
            &FOLDERID_UserProgramFiles,
        ),
        ("{5E6C858F-0E22-4760-9AFE-EA3317B67173}", &FOLDERID_Profile),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for &(guid_str, folder_id) in specs {
        // SAFETY: `folder_id` points to a static `FOLDERID_*` GUID; returned `PWSTR` is freed via `CoTaskMemFree`.
        let resolved = unsafe {
            SHGetKnownFolderPath(folder_id, KF_FLAG_DEFAULT, None)
                .ok()
                .and_then(|pw| {
                    let s = pw.to_string().ok();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    s
                })
        };
        if let Some(path) = resolved
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            out.push((guid_str, path));
        }
    }
    out
}

fn score_notify_entry(entry: &NotifyIconRegistryEntry, path_exists: bool) -> i32 {
    let mut score = 0;
    if path_exists {
        score += 4;
    }
    if entry.is_promoted {
        score += 2;
    }
    if entry.icon_snapshot_b64.is_some() {
        score += 2;
    }
    if !is_generic_tray_tooltip(&entry.tooltip) {
        score += 1;
    }
    if entry.icon_uid.is_some() || entry.icon_guid.is_some() {
        score += 1;
    }
    score
}

fn is_generic_tray_tooltip(tip: &str) -> bool {
    let low = tip.trim().to_ascii_lowercase();
    low.is_empty()
        || low.starts_with("notifyicon")
        || low == "not connected"
        || low == "ready"
        || low == "filtre tuşları"
}

/// Reads active Windows 11 system tray registrations from `HKCU\Control Panel\NotifyIconSettings`
/// keyed by lowercase executable stem with KnownFolder GUID expansion and PNG `IconSnapshot`.
pub fn read_windows_notify_icon_registry_entries() -> HashMap<String, NotifyIconRegistryEntry> {
    let mut out: HashMap<String, (i32, bool, NotifyIconRegistryEntry)> = HashMap::new();
    let known_folders = collect_tray_known_folders();
    let kf_pairs: Vec<(&str, &str)> = known_folders
        .iter()
        .map(|(g, p)| (*g, p.as_str()))
        .collect();

    let subkey: Vec<u16> = "Control Panel\\NotifyIconSettings"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: Read-only HKCU NotifyIconSettings enumeration; both `root` and every `item_key`
    // are closed via `RegCloseKey`.
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut root,
        )
        .is_err()
        {
            return HashMap::new();
        }
        let mut idx = 0u32;
        let mut name_buf = [0u16; 260];
        loop {
            let mut name_len = name_buf.len() as u32;
            let rc = RegEnumKeyExW(
                root,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            );
            if rc.is_err() {
                break;
            }
            idx += 1;
            let mut item_key = HKEY::default();
            if RegOpenKeyExW(root, PCWSTR(name_buf.as_ptr()), 0, KEY_READ, &mut item_key).is_ok() {
                if let Some(raw_exe_path) = read_reg_string_value(item_key, "ExecutablePath") {
                    let expanded_path = expand_known_folder_prefix(&raw_exe_path, &kf_pairs);
                    let leaf = expanded_path.rsplit(['\\', '/']).next().unwrap_or("");
                    let stem = leaf
                        .trim_end_matches(".exe")
                        .trim_end_matches(".EXE")
                        .to_ascii_lowercase();
                    if !stem.is_empty() {
                        let tip = read_reg_string_value(item_key, "InitialTooltip")
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default();
                        let icon_uid = read_reg_dword_value(item_key, "UID");
                        let icon_guid = read_reg_string_value(item_key, "IconGuid");
                        let is_promoted =
                            read_reg_dword_value(item_key, "IsPromoted").unwrap_or(0) != 0;
                        let icon_snapshot_b64 = read_reg_binary_value(
                            item_key,
                            "IconSnapshot",
                            MAX_ICON_SNAPSHOT_BYTES,
                        )
                        .and_then(|bytes| encode_png_snapshot_b64(&bytes));

                        let path_exists = !expanded_path.starts_with('{')
                            && std::path::Path::new(&expanded_path).is_file();
                        let candidate = NotifyIconRegistryEntry {
                            tooltip: tip,
                            executable_path: expanded_path,
                            icon_uid,
                            icon_guid,
                            is_promoted,
                            icon_snapshot_b64,
                        };
                        let cand_score = score_notify_entry(&candidate, path_exists);

                        match out.get_mut(&stem) {
                            None => {
                                out.insert(stem, (cand_score, path_exists, candidate));
                            }
                            Some((best_score, best_exists, best)) => {
                                let should_replace = (path_exists && !*best_exists)
                                    || (path_exists == *best_exists && cand_score > *best_score);
                                if should_replace {
                                    let prev_tip = std::mem::take(&mut best.tooltip);
                                    let prev_snap = best.icon_snapshot_b64.take();
                                    *best = candidate;
                                    *best_score = cand_score;
                                    *best_exists = path_exists;
                                    if (is_generic_tray_tooltip(&best.tooltip)
                                        && !is_generic_tray_tooltip(&prev_tip))
                                        || (best.tooltip.is_empty() && !prev_tip.is_empty())
                                    {
                                        best.tooltip = prev_tip;
                                    }
                                    if best.icon_snapshot_b64.is_none()
                                        && path_exists == *best_exists
                                    {
                                        best.icon_snapshot_b64 = prev_snap;
                                    }
                                } else {
                                    if (is_generic_tray_tooltip(&best.tooltip)
                                        && !is_generic_tray_tooltip(&candidate.tooltip))
                                        || (best.tooltip.is_empty()
                                            && !candidate.tooltip.is_empty())
                                    {
                                        best.tooltip = candidate.tooltip;
                                    }
                                    if best.icon_snapshot_b64.is_none()
                                        && candidate.icon_snapshot_b64.is_some()
                                        && (path_exists || !*best_exists)
                                    {
                                        best.icon_snapshot_b64 = candidate.icon_snapshot_b64;
                                    }
                                    if best.icon_uid.is_none() && path_exists == *best_exists {
                                        best.icon_uid = candidate.icon_uid;
                                    }
                                    if best.icon_guid.is_none() && path_exists == *best_exists {
                                        best.icon_guid = candidate.icon_guid;
                                    }
                                }
                            }
                        }
                    }
                }
                let _ = RegCloseKey(item_key);
            }
        }
        let _ = RegCloseKey(root);
    }
    out.into_iter().map(|(k, (_, _, v))| (k, v)).collect()
}

/// Reads active Windows 11 system tray registrations from `HKCU\Control Panel\NotifyIconSettings`
/// keyed by lowercase executable stem (`(best_tooltip, expanded_path)`).
pub fn read_windows_notify_icon_registry() -> HashMap<String, (String, String)> {
    read_windows_notify_icon_registry_entries()
        .into_iter()
        .map(|(stem, entry)| (stem, (entry.tooltip, entry.executable_path)))
        .collect()
}

fn title_case_tray_stem(stem: &str) -> String {
    let mut words = Vec::new();
    for part in stem.split(['_', '-', '.']) {
        let p = part.trim();
        if p.is_empty() || p.eq_ignore_ascii_case("root") || p.eq_ignore_ascii_case("app") {
            continue;
        }
        let mut ch = p.chars();
        if let Some(first) = ch.next() {
            words.push(format!("{}{}", first.to_uppercase(), ch.as_str()));
        }
    }
    if words.is_empty() {
        stem.to_string()
    } else {
        words.join(" ")
    }
}

/// Discovers active Windows 11 system tray & resident user applications using real Windows
/// `NotifyIconSettings` registrations cross-referenced with running processes + `KNOWN_TRAY`
/// friendly names, keeping live tray apps (WhatsApp, Spotify, Teams, MuMuPlayer, GlobalProtect,
/// NVIDIA, Vanguard, Security, Docker, RustWTM, etc.) visible just like Windows 11's tray.
pub fn query_background_tray_apps(
    visible_window_procs: &HashSet<String>,
) -> Vec<BackgroundTrayApp> {
    const KNOWN_TRAY: &[(&str, &str, &str)] = &[
        ("steam", "Steam", "Oyun Platformu"),
        ("steamwebhelper", "Steam", "Oyun Platformu"),
        ("discord", "Discord", "Ses & Sohbet"),
        ("spotify", "Spotify", "Müzik"),
        ("onedrive", "OneDrive", "Bulut Senkron"),
        ("lghub", "Logitech G HUB", "Donanım"),
        ("lghub_agent", "Logitech G HUB", "Donanım"),
        ("nvcontainer", "NVIDIA Ayarları", "Grafik"),
        ("nvdisplay.container", "NVIDIA Ayarları", "Grafik"),
        ("nvidia overlay", "NVIDIA Overlay", "Grafik"),
        ("radeonsoftware", "AMD Adrenalin", "Grafik"),
        ("igcctray", "Intel Graphics", "Grafik"),
        ("sharex", "ShareX", "Ekran Görüntüsü"),
        ("powertoys", "PowerToys", "Araçlar"),
        ("obs64", "OBS Studio", "Yayın / Kayıt"),
        ("telegram", "Telegram", "Mesajlaşma"),
        ("whatsapp", "WhatsApp", "Mesajlaşma"),
        ("whatsapp.root", "WhatsApp", "Mesajlaşma"),
        ("teams", "Microsoft Teams", "İletişim"),
        ("ms-teams", "Microsoft Teams", "İletişim"),
        ("docker desktop", "Docker Desktop", "Konteyner"),
        ("everything", "Everything", "Hızlı Arama"),
        ("razercentral", "Razer Synapse", "Donanım"),
        ("icue", "Corsair iCUE", "Donanım"),
        ("epicgameslauncher", "Epic Games", "Oyun Platformu"),
        ("vanguard", "Riot Vanguard", "Güvenlik"),
        ("vgtray", "Riot Vanguard", "Güvenlik"),
        ("riotclientservices", "Riot Client", "Oyun Platformu"),
        ("riotclientux", "Riot Client", "Oyun Platformu"),
        ("googledrivefs", "Google Drive", "Bulut"),
        ("dropbox", "Dropbox", "Bulut"),
        ("cloudflare-warp", "Cloudflare WARP", "VPN / Ağ"),
        ("tailscale-ipn", "Tailscale", "VPN / Ağ"),
        ("wireguard", "WireGuard", "VPN / Ağ"),
        ("nordvpn", "NordVPN", "VPN / Ağ"),
        ("protonvpn", "Proton VPN", "VPN / Ağ"),
        ("pangpa", "GlobalProtect VPN", "VPN / Ağ"),
        ("bitwarden", "Bitwarden", "Parola Kasası"),
        ("1password", "1Password", "Parola Kasası"),
        ("keepassxc", "KeePassXC", "Parola Kasası"),
        ("wallpaper64", "Wallpaper Engine", "Masaüstü"),
        ("wallpaper32", "Wallpaper Engine", "Masaüstü"),
        ("msiafterburner", "MSI Afterburner", "Donanım"),
        ("rtss", "RivaTuner", "Performans"),
        ("steelseriesgg", "SteelSeries GG", "Ses / Donanım"),
        ("lenovovantage", "Lenovo Vantage", "Sistem"),
        ("batterywidgethost", "Lenovo Pil Araçları", "Donanım"),
        ("imcontroller", "Lenovo System", "Sistem"),
        ("securityhealthsystray", "Windows Güvenliği", "Güvenlik"),
        ("phoneexperiencehost", "Telefon Bağlantısı", "Cihazlar"),
        ("yourphone", "Telefon Bağlantısı", "Cihazlar"),
        ("chatgpt", "ChatGPT", "Yapay Zeka"),
        ("claude", "Claude", "Yapay Zeka"),
        ("mumunxmain", "MuMuPlayer", "Emülatör"),
        ("rustwtm", "RustWTM", "Sistem / Görev"),
        ("rdpwin", "Secret Server RDP", "Uzak Masaüstü"),
        ("dbeaver", "DBeaver", "Veritabanı"),
        ("f.lux", "f.lux", "Ekran"),
        ("earrumpet", "EarTrumpet", "Ses"),
        ("eartrumpet", "EarTrumpet", "Ses"),
        ("qbittorrent", "qBittorrent", "İndirme"),
        ("idm", "IDM", "İndirme"),
        ("idman", "Internet Download Manager", "İndirme"),
        ("fortitray", "FortiClient", "VPN / Güvenlik"),
        ("vpnui", "Cisco AnyConnect", "VPN / Ağ"),
        ("openvpn-gui", "OpenVPN", "VPN / Ağ"),
        ("slack", "Slack", "İletişim"),
        ("zoom", "Zoom", "İletişim"),
        ("flameshot", "Flameshot", "Ekran Görüntüsü"),
        ("greenshot", "Greenshot", "Ekran Görüntüsü"),
        ("syncthing", "Syncthing", "Senkronizasyon"),
        ("nextcloud", "Nextcloud", "Bulut Senkron"),
        ("parsec", "Parsec", "Uzak Masaüstü"),
        ("hwinfo64", "HWiNFO64", "Donanım"),
        ("fancontrol", "FanControl", "Donanım"),
    ];
    const SKIP_NOISE_STEMS: &[&str] = &[
        "explorer",
        "aurora",
        "msedge",
        "chrome",
        "brave",
        "firefox",
        "opera",
        "vivaldi",
        "applicationframehost",
        "shellexperiencehost",
        "startmenuexperiencehost",
        "searchhost",
        "textinputhost",
        "runtimebroker",
        "systemsettings",
        "monotificationux",
        "svchost",
        "conhost",
        "dllhost",
        "cmd",
        "powershell",
        "pwsh",
        "windowsterminal",
    ];
    const EDITOR_NOISE_STEMS: &[&str] = &["antigravity", "code", "cursor", "devenv", "idea64"];

    let notify_reg = read_windows_notify_icon_registry_entries();
    let mut by_name: HashMap<String, BackgroundTrayApp> = HashMap::new();

    // SAFETY: Toolhelp32 snapshot handle is wrapped immediately in `OwnedHandle` so all
    // return paths deterministically close the kernel snapshot handle.
    unsafe {
        let Ok(raw_snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let Some(snap) = OwnedHandle::new(raw_snap) else {
            return Vec::new();
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap.raw(), &mut pe).is_ok() {
            loop {
                let n = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                let stem = exe
                    .trim_end_matches(".exe")
                    .trim_end_matches(".EXE")
                    .to_ascii_lowercase();

                if !stem.is_empty()
                    && !SKIP_NOISE_STEMS.contains(&stem.as_str())
                    && !(EDITOR_NOISE_STEMS.contains(&stem.as_str())
                        && visible_window_procs.contains(&stem))
                {
                    let reg_entry = notify_reg.get(&stem);
                    let resolved: Option<(String, String)> = if let Some(&(_, friendly, sub)) =
                        KNOWN_TRAY.iter().find(|&&(k, _, _)| k == stem)
                    {
                        Some((friendly.to_string(), sub.to_string()))
                    } else if let Some(reg) = reg_entry {
                        let clean_tip = reg
                            .tooltip
                            .split(['·', '\n', '\r'])
                            .next()
                            .unwrap_or("")
                            .trim();
                        let friendly = if !is_generic_tray_tooltip(clean_tip)
                            && clean_tip.len() >= 2
                            && clean_tip.len() <= 36
                        {
                            clean_tip.to_string()
                        } else {
                            title_case_tray_stem(&stem)
                        };
                        let sub = if visible_window_procs.contains(&stem) {
                            "Tepside Aktif".to_string()
                        } else {
                            "Arka Plan".to_string()
                        };
                        Some((friendly, sub))
                    } else {
                        None
                    };

                    if let Some((friendly, sub)) = resolved {
                        let (mem_mb, live_path) = query_process_ws_and_path(pe.th32ProcessID);
                        let key_low = friendly.to_ascii_lowercase();
                        let fallback_reg_path = reg_entry
                            .map(|r| r.executable_path.as_str())
                            .filter(|p| !p.is_empty() && !p.starts_with('{'))
                            .unwrap_or("");
                        let full_path = if !live_path.is_empty() {
                            live_path.clone()
                        } else {
                            fallback_reg_path.to_string()
                        };
                        let has_native = reg_entry.is_some();
                        let tooltip = reg_entry.map(|r| r.tooltip.clone()).unwrap_or_default();
                        let icon_uid = reg_entry.and_then(|r| r.icon_uid);
                        let icon_guid = reg_entry.and_then(|r| r.icon_guid.clone());
                        let is_promoted = reg_entry.is_some_and(|r| r.is_promoted);
                        let tray_icon_b64 = reg_entry.and_then(|r| r.icon_snapshot_b64.clone());

                        let mut is_new = false;
                        let entry = by_name.entry(key_low).or_insert_with(|| {
                            is_new = true;
                            BackgroundTrayApp {
                                id: format!("tray-{}", stem),
                                name: friendly.clone(),
                                executable_path: full_path.clone(),
                                process_id: pe.th32ProcessID,
                                memory_mb: 0,
                                subtitle: sub,
                                tooltip: tooltip.clone(),
                                icon_uid,
                                icon_guid: icon_guid.clone(),
                                is_promoted,
                                has_native_tray_icon: has_native,
                                tray_icon_b64: tray_icon_b64.clone(),
                            }
                        });
                        entry.memory_mb = entry.memory_mb.saturating_add(mem_mb);
                        if !is_new {
                            if !entry.has_native_tray_icon && has_native {
                                entry.id = format!("tray-{}", stem);
                                entry.process_id = pe.th32ProcessID;
                                entry.has_native_tray_icon = true;
                                entry.tooltip = tooltip;
                                entry.icon_uid = icon_uid;
                                entry.icon_guid = icon_guid;
                                entry.is_promoted = is_promoted;
                                entry.tray_icon_b64 = tray_icon_b64;
                                if !full_path.is_empty() {
                                    entry.executable_path = full_path;
                                }
                            } else {
                                if entry.executable_path.is_empty() && !full_path.is_empty() {
                                    entry.executable_path = full_path;
                                }
                                if entry.tooltip.is_empty() && !tooltip.is_empty() {
                                    entry.tooltip = tooltip;
                                }
                                if entry.tray_icon_b64.is_none() && tray_icon_b64.is_some() {
                                    entry.tray_icon_b64 = tray_icon_b64;
                                }
                            }
                        }
                    }
                }
                if Process32NextW(snap.raw(), &mut pe).is_err() {
                    break;
                }
            }
        }
    }

    // Merge live icon state captured directly from Aurora's Shell_TrayWnd WM_COPYDATA proxy.
    for live in crate::tray_proxy::snapshot_live_tray_icons() {
        let live_stem = live.exe_stem.to_ascii_lowercase();
        let live_guid = live
            .guid
            .as_ref()
            .map(crate::tray_proxy::format_guid_braced);
        let matched = by_name.values_mut().find(|a| {
            (live.pid != 0 && a.process_id == live.pid)
                || (live_guid.is_some()
                    && a.icon_guid.as_deref().is_some_and(|g| {
                        g.eq_ignore_ascii_case(live_guid.as_deref().unwrap_or(""))
                    }))
                || (!live_stem.is_empty() && a.id == format!("tray-{live_stem}"))
        });
        if let Some(entry) = matched {
            entry.has_native_tray_icon = true;
            entry.icon_uid = Some(live.uid);
            if live_guid.is_some() {
                entry.icon_guid = live_guid;
            }
            if !live.tooltip.trim().is_empty() {
                entry.tooltip = live.tooltip.trim().to_string();
            }
            if live.icon_b64.is_some() {
                entry.tray_icon_b64 = live.icon_b64;
            }
            if entry.executable_path.is_empty() && !live.exe_path.is_empty() {
                entry.executable_path = live.exe_path;
            }
        } else if !live_stem.is_empty()
            && !SKIP_NOISE_STEMS.contains(&live_stem.as_str())
            && !(EDITOR_NOISE_STEMS.contains(&live_stem.as_str())
                && visible_window_procs.contains(&live_stem))
        {
            let (friendly, sub) =
                if let Some(&(_, f, s)) = KNOWN_TRAY.iter().find(|&&(k, _, _)| k == live_stem) {
                    (f.to_string(), s.to_string())
                } else {
                    let clean_tip = live
                        .tooltip
                        .split(['·', '\n', '\r'])
                        .next()
                        .unwrap_or("")
                        .trim();
                    let f = if !is_generic_tray_tooltip(clean_tip)
                        && clean_tip.len() >= 2
                        && clean_tip.len() <= 36
                    {
                        clean_tip.to_string()
                    } else {
                        title_case_tray_stem(&live_stem)
                    };
                    let s = if visible_window_procs.contains(&live_stem) {
                        "Tepside Aktif".to_string()
                    } else {
                        "Arka Plan".to_string()
                    };
                    (f, s)
                };
            let key_low = friendly.to_ascii_lowercase();
            let (mem_mb, live_path) = query_process_ws_and_path(live.pid);
            let full_path = if !live_path.is_empty() {
                live_path
            } else {
                live.exe_path
            };
            by_name.entry(key_low).or_insert(BackgroundTrayApp {
                id: format!("tray-{live_stem}"),
                name: friendly,
                executable_path: full_path,
                process_id: live.pid,
                memory_mb: mem_mb,
                subtitle: sub,
                tooltip: live.tooltip,
                icon_uid: Some(live.uid),
                icon_guid: live_guid,
                is_promoted: false,
                has_native_tray_icon: true,
                tray_icon_b64: live.icon_b64,
            });
        }
    }

    let mut out: Vec<BackgroundTrayApp> = by_name.into_values().collect();
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    out
}

fn query_process_ws_and_path(pid: u32) -> (u64, String) {
    // SAFETY: `OpenProcess` handle is wrapped immediately in `OwnedHandle` for deterministic cleanup;
    // `buf` and `pmc` are valid stack-allocated output buffers.
    unsafe {
        let Ok(raw_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (0, String::new());
        };
        let Some(h) = OwnedHandle::new(raw_h) else {
            return (0, String::new());
        };
        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
        let mem_mb = if GetProcessMemoryInfo(
            h.raw(),
            &mut pmc,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .is_ok()
        {
            (pmc.WorkingSetSize as u64) / (1024 * 1024)
        } else {
            0
        };
        let mut buf = [0u16; 1024];
        let mut sz = buf.len() as u32;
        let path = if windows::Win32::System::Threading::QueryFullProcessImageNameW(
            h.raw(),
            windows::Win32::System::Threading::PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut sz,
        )
        .is_ok()
            && sz > 0
        {
            String::from_utf16_lossy(&buf[..sz as usize])
        } else {
            String::new()
        };
        (mem_mb, path)
    }
}

pub fn describe_keyboard_hkl(hkl_raw: usize) -> KeyboardLayoutInfo {
    let hkl_u32 = hkl_raw as u32;
    let hkl_hex = format!("{hkl_u32:08X}");
    let lang_id = hkl_raw & 0xFFFF;
    let primary = lang_id & 0x3FF;
    let sublang = (lang_id >> 10) & 0x3F;
    let device = (hkl_raw >> 16) & 0xFFFF;

    let (code, lang_code, variant, name): (String, String, &str, &str) = match primary {
        0x1F => {
            if device == 0xF014 {
                ("TRF".into(), "TR".into(), "F", "Türkçe F")
            } else {
                ("TRQ".into(), "TR".into(), "Q", "Türkçe Q")
            }
        }
        0x09 => {
            if device == 0x0809 || sublang == 0x02 {
                ("ENG".into(), "EN".into(), "UK", "English (UK)")
            } else if device == 0xF002 {
                ("ENG".into(), "EN".into(), "DV", "English (Dvorak)")
            } else if device == 0xF001 {
                ("ENG".into(), "EN".into(), "INTL", "English (US Intl)")
            } else {
                ("ENG".into(), "EN".into(), "US", "English (US)")
            }
        }
        0x07 => ("DEU".into(), "DE".into(), "", "Deutsch"),
        0x0C => ("FRA".into(), "FR".into(), "", "Français"),
        0x19 => ("RUS".into(), "RU".into(), "", "Русский"),
        0x0A => ("ESP".into(), "ES".into(), "", "Español"),
        0x10 => ("ITA".into(), "IT".into(), "", "Italiano"),
        0x01 => ("ARA".into(), "AR".into(), "", "العربية"),
        0x2C => ("AZE".into(), "AZ".into(), "", "Azərbaycan"),
        0x16 => ("POR".into(), "PT".into(), "", "Português"),
        0x13 => ("NLD".into(), "NL".into(), "", "Nederlands"),
        0x15 => ("POL".into(), "PL".into(), "", "Polski"),
        0x08 => ("ELL".into(), "EL".into(), "", "Ελληνικά"),
        0x22 => ("UKR".into(), "UK".into(), "", "Українська"),
        0x11 => ("JPN".into(), "JA".into(), "", "日本語"),
        0x12 => ("KOR".into(), "KO".into(), "", "한국어"),
        0x04 => ("ZHO".into(), "ZH".into(), "", "中文"),
        _ => {
            let hex = format!("{:02X}", lang_id & 0xFF);
            (hex.clone(), hex, "", "Klavye")
        }
    };

    KeyboardLayoutInfo {
        hkl_hex,
        code,
        lang_code,
        variant: variant.into(),
        name: name.into(),
    }
}

fn raw_keyboard_layout_list() -> Vec<HKL> {
    // SAFETY: `hkls` is a stack array of 32 `HKL` slots passed to `GetKeyboardLayoutList`.
    unsafe {
        let mut hkls = [HKL::default(); 32];
        let count = (GetKeyboardLayoutList(Some(&mut hkls)) as usize).min(hkls.len());
        let mut out = Vec::with_capacity(count);
        let mut seen = HashSet::with_capacity(count);
        for &h in &hkls[..count] {
            let key = h.0 as u32;
            if key != 0 && seen.insert(key) {
                out.push(h);
            }
        }
        out
    }
}

pub fn list_keyboard_layouts() -> Vec<KeyboardLayoutInfo> {
    raw_keyboard_layout_list()
        .into_iter()
        .map(|h| describe_keyboard_hkl(h.0 as usize))
        .collect()
}

fn active_keyboard_hkl(fg_hwnd: isize) -> HKL {
    // SAFETY: Validates `hwnd` with `IsWindow`, initializes `gui.cbSize`, and queries active HKL read-only.
    unsafe {
        let mut hkl = HKL::default();
        if fg_hwnd != 0 {
            let hwnd = HWND(fg_hwnd as *mut _);
            if IsWindow(hwnd).as_bool() {
                let tid = GetWindowThreadProcessId(hwnd, None);
                if tid != 0 {
                    let mut gui = GUITHREADINFO {
                        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                        ..Default::default()
                    };
                    if GetGUIThreadInfo(tid, &mut gui).is_ok() && !gui.hwndFocus.0.is_null() {
                        let focus_tid = GetWindowThreadProcessId(gui.hwndFocus, None);
                        if focus_tid != 0 {
                            hkl = GetKeyboardLayout(focus_tid);
                        }
                    }
                    if hkl.0.is_null() {
                        hkl = GetKeyboardLayout(tid);
                    }
                }
            }
        }
        if hkl.0.is_null() {
            hkl = GetKeyboardLayout(0);
        }
        hkl
    }
}

pub fn get_active_keyboard_layout(fg_hwnd: isize) -> KeyboardLayoutInfo {
    describe_keyboard_hkl(active_keyboard_hkl(fg_hwnd).0 as usize)
}

pub fn get_keyboard_layout_code(fg_hwnd: isize) -> (String, String) {
    let info = get_active_keyboard_layout(fg_hwnd);
    (info.code, info.name)
}

fn apply_keyboard_layout_hkl(fg_hwnd: isize, target: HKL) {
    // SAFETY: Activates keyboard layout via TSF COM profile manager / `ActivateKeyboardLayout`
    // and posts `WM_INPUTLANGCHANGEREQUEST` asynchronously to valid foreground/focus windows.
    unsafe {
        if let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let lang_id = (target.0 as usize & 0xFFFF) as u16;
            let _ = mgr.ActivateProfile(
                TF_PROFILETYPE_KEYBOARDLAYOUT,
                lang_id,
                &GUID::zeroed(),
                &GUID::zeroed(),
                target,
                TF_IPPMF_FORSESSION
                    | TF_IPPMF_ENABLEPROFILE
                    | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
            );
        }
        let _ = ActivateKeyboardLayout(target, KLF_SETFORPROCESS);
        if fg_hwnd != 0 {
            let hwnd = HWND(fg_hwnd as *mut _);
            if IsWindow(hwnd).as_bool() {
                let tid = GetWindowThreadProcessId(hwnd, None);
                if tid != 0 {
                    let mut gui = GUITHREADINFO {
                        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                        ..Default::default()
                    };
                    if GetGUIThreadInfo(tid, &mut gui).is_ok()
                        && !gui.hwndFocus.0.is_null()
                        && gui.hwndFocus != hwnd
                    {
                        let _ = PostMessageW(
                            gui.hwndFocus,
                            0x0050, // WM_INPUTLANGCHANGEREQUEST
                            WPARAM(0),
                            LPARAM(target.0 as isize),
                        );
                    }
                }
                let _ = PostMessageW(
                    hwnd,
                    0x0050, // WM_INPUTLANGCHANGEREQUEST
                    WPARAM(0),
                    LPARAM(target.0 as isize),
                );
            }
        }
    }
}

pub fn cycle_keyboard_layout_delta(fg_hwnd: isize, delta: i32) -> KeyboardLayoutInfo {
    let hkls = raw_keyboard_layout_list();
    if hkls.len() >= 2 {
        let cur = active_keyboard_hkl(fg_hwnd);
        let cur_u32 = cur.0 as u32;
        let cur_idx = hkls
            .iter()
            .position(|&h| (h.0 as u32) == cur_u32)
            .unwrap_or(0) as isize;
        let step = if delta == 0 { 1 } else { delta as isize };
        let next_idx = (cur_idx + step).rem_euclid(hkls.len() as isize) as usize;
        let next = hkls[next_idx];
        apply_keyboard_layout_hkl(fg_hwnd, next);
        return describe_keyboard_hkl(next.0 as usize);
    }
    get_active_keyboard_layout(fg_hwnd)
}

pub fn cycle_keyboard_layout(fg_hwnd: isize) -> (String, String) {
    let info = cycle_keyboard_layout_delta(fg_hwnd, 1);
    (info.code, info.name)
}

pub fn select_keyboard_layout_by_hkl(fg_hwnd: isize, hkl_hex: &str) -> Option<KeyboardLayoutInfo> {
    let target_u32 = u32::from_str_radix(hkl_hex.trim(), 16).ok()?;
    let target = raw_keyboard_layout_list()
        .into_iter()
        .find(|&h| (h.0 as u32) == target_u32)?;
    apply_keyboard_layout_hkl(fg_hwnd, target);
    Some(describe_keyboard_hkl(target.0 as usize))
}

pub fn set_awake_keep_alive(active: bool) {
    // SAFETY: `SetThreadExecutionState` takes plain bitflags and requires no pointers.
    unsafe {
        if active {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        } else {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

/// Locks the active Windows user session immediately via Win32 `LockWorkStation`.
pub fn lock_workstation() {
    // SAFETY: `LockWorkStation` takes no arguments and safely locks the interactive session.
    unsafe {
        let _ = LockWorkStation();
    }
}

/// Puts the PC to sleep immediately via Win32 `SetSuspendState(false, false, false)`.
pub fn sleep_system() {
    // SAFETY: `SetSuspendState` takes plain boolean arguments requesting S3/Modern Standby sleep.
    unsafe {
        let _ = SetSuspendState(false, false, false);
    }
}

/// Turns off attached displays via non-blocking `SendNotifyMessageW(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER, 2)`.
pub fn turn_off_monitors() {
    // SAFETY: Non-blocking `SendNotifyMessageW` broadcasts standard `SC_MONITORPOWER` off signal.
    unsafe {
        let _ = SendNotifyMessageW(
            HWND_BROADCAST,
            WM_SYSCOMMAND,
            WPARAM(SC_MONITORPOWER as usize),
            LPARAM(2),
        );
    }
}

pub fn trigger_lock_workstation() {
    lock_workstation();
}

pub fn trigger_sleep() {
    sleep_system();
}

pub fn trigger_power_command(restart: bool) {
    let flag = if restart { "/r" } else { "/s" };
    let _ = std::process::Command::new("shutdown.exe")
        .args([flag, "/t", "0"])
        .spawn();
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn notify_icon_registry_and_tray_query_return_deduplicated_apps() {
        let reg = read_windows_notify_icon_registry();
        assert!(reg.len() < 10_000);
        let trays = query_background_tray_apps(&HashSet::new());
        let mut names = HashSet::new();
        for t in &trays {
            assert!(
                names.insert(t.name.to_ascii_lowercase()),
                "duplicate tray app {}",
                t.name
            );
        }
    }

    #[test]
    fn safe_to_terminate_blocks_expanded_critical_windows_processes() {
        for critical in [
            "svchost",
            "conhost",
            "werfault",
            "audiodg",
            "sihost",
            "ctfmon",
            "smartscreen",
            "taskmgr",
            "explorer",
            "aurora",
        ] {
            assert!(
                !is_safe_to_terminate(critical),
                "{critical} must be blocked"
            );
        }
        assert!(is_safe_to_terminate("spotify"));
    }

    #[test]
    fn network_mbps_delta_computes_accurate_megabits_and_handles_wraps() {
        // 12,500,000 bytes in 1.0s = 100.0 Mbps; 625,000 bytes in 1.0s = 5.0 Mbps
        let (down, up) = compute_net_mbps(1_000_000, 500_000, 13_500_000, 1_125_000, 1.0);
        assert!(
            (down - 100.0).abs() < 0.01,
            "expected 100.0 Mbps, got {down}"
        );
        assert!((up - 5.0).abs() < 0.01, "expected 5.0 Mbps, got {up}");

        // Counter reset / smaller cur than prev -> saturates cleanly to 0.0
        assert_eq!(compute_net_mbps(5_000, 5_000, 100, 100, 1.0), (0.0, 0.0));
        // Tiny/zero elapsed -> 0.0
        assert_eq!(
            compute_net_mbps(0, 0, 1_000_000, 1_000_000, 0.0),
            (0.0, 0.0)
        );
    }

    #[test]
    fn extract_exe_stem_handles_full_paths_and_case() {
        assert_eq!(
            extract_exe_stem(r#""C:\Program Files\Discord\Discord.EXE""#),
            "Discord"
        );
        assert_eq!(extract_exe_stem("/opt/app/spotify.exe"), "spotify");
        assert_eq!(extract_exe_stem("notepad"), "notepad");
        assert!(!is_safe_to_terminate(extract_exe_stem(
            r"C:\Windows\explorer.exe"
        )));
    }

    #[test]
    fn should_count_interface_row_excludes_ndis_filters_virtual_loopback_tunnel_and_down() {
        const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
        const IF_TYPE_IEEE80211: u32 = 71;

        // Hardware Ethernet / Wi-Fi NICs (HardwareInterface=1, FilterInterface=0) -> counted
        assert!(should_count_interface_row(
            true,
            IF_TYPE_ETHERNET_CSMACD,
            0x01
        ));
        assert!(should_count_interface_row(true, IF_TYPE_IEEE80211, 0x05)); // Hardware + ConnectorPresent

        // NDIS light-weight filter / overlay layers -> excluded even when HardwareInterface is set
        assert!(!should_count_interface_row(
            true,
            IF_TYPE_ETHERNET_CSMACD,
            0x02
        )); // FilterInterface only
        assert!(!should_count_interface_row(
            true,
            IF_TYPE_ETHERNET_CSMACD,
            0x03
        )); // Hardware + Filter
        assert!(!should_count_interface_row(true, IF_TYPE_IEEE80211, 0x07)); // Hardware + Filter + ConnectorPresent

        // Non-hardware virtual interfaces -> excluded
        assert!(!should_count_interface_row(
            true,
            IF_TYPE_ETHERNET_CSMACD,
            0x00
        ));
        assert!(!should_count_interface_row(
            true,
            IF_TYPE_ETHERNET_CSMACD,
            0x04
        )); // ConnectorPresent only

        // Loopback & tunnel -> excluded even if hardware flag is set
        assert!(!should_count_interface_row(
            true,
            IF_TYPE_SOFTWARE_LOOPBACK,
            0x01
        ));
        assert!(!should_count_interface_row(true, IF_TYPE_TUNNEL, 0x01));

        // Down interface -> excluded
        assert!(!should_count_interface_row(
            false,
            IF_TYPE_ETHERNET_CSMACD,
            0x01
        ));
    }

    #[test]
    fn keyboard_hkl_decoder_handles_turkish_q_f_english_and_64bit_sign_extension() {
        let trq = describe_keyboard_hkl(0x041F_041F);
        assert_eq!(trq.hkl_hex, "041F041F");
        assert_eq!(trq.code, "TRQ");
        assert_eq!(trq.lang_code, "TR");
        assert_eq!(trq.variant, "Q");
        assert_eq!(trq.name, "Türkçe Q");

        let trf = describe_keyboard_hkl(0xF014_041F);
        assert_eq!(trf.hkl_hex, "F014041F");
        assert_eq!(trf.code, "TRF");
        assert_eq!(trf.lang_code, "TR");
        assert_eq!(trf.variant, "F");
        assert_eq!(trf.name, "Türkçe F");

        let trf_sign_ext = describe_keyboard_hkl(0xFFFF_FFFF_F014_041F_usize);
        assert_eq!(trf_sign_ext, trf);

        let en_us = describe_keyboard_hkl(0x0409_0409);
        assert_eq!(en_us.code, "ENG");
        assert_eq!(en_us.variant, "US");
        assert_eq!(en_us.name, "English (US)");

        let en_uk = describe_keyboard_hkl(0x0809_0809);
        assert_eq!(en_uk.code, "ENG");
        assert_eq!(en_uk.variant, "UK");
        assert_eq!(en_uk.name, "English (UK)");

        let deu = describe_keyboard_hkl(0x0407_0407);
        assert_eq!(deu.code, "DEU");
        assert_eq!(deu.name, "Deutsch");

        let fra = describe_keyboard_hkl(0x040C_040C);
        assert_eq!(fra.code, "FRA");
        assert_eq!(fra.name, "Français");

        let rus = describe_keyboard_hkl(0x0419_0419);
        assert_eq!(rus.code, "RUS");
        assert_eq!(rus.name, "Русский");

        let unknown = describe_keyboard_hkl(0x0000_0499);
        assert_eq!(unknown.code, "99");
        assert_eq!(unknown.name, "Klavye");
    }

    #[test]
    fn list_keyboard_layouts_returns_installed_layouts_on_windows() {
        let layouts = list_keyboard_layouts();
        assert!(!layouts.is_empty());
        for l in &layouts {
            assert_eq!(l.hkl_hex.len(), 8);
            assert!(!l.code.is_empty());
            assert!(!l.name.is_empty());
        }
    }

    #[test]
    fn expand_known_folder_prefix_expands_case_insensitively_with_boundary() {
        let map = [
            (
                "{6D809377-6AF0-444B-8957-A3773F02200E}",
                r"C:\Program Files",
            ),
            (
                "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
                r"C:\Windows\System32\",
            ),
        ];
        assert_eq!(
            expand_known_folder_prefix(
                r"{6d809377-6af0-444b-8957-a3773f02200e}\Fortinet\FortiClient\FortiTray.exe",
                &map
            ),
            r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe"
        );
        assert_eq!(
            expand_known_folder_prefix(
                r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}/SecurityHealthSystray.exe",
                &map
            ),
            r"C:\Windows\System32\SecurityHealthSystray.exe"
        );
        assert_eq!(
            expand_known_folder_prefix(
                r"{6D809377-6AF0-444B-8957-A3773F02200E}extra\foo.exe",
                &map
            ),
            r"{6D809377-6AF0-444B-8957-A3773F02200E}extra\foo.exe"
        );
        assert_eq!(
            expand_known_folder_prefix(r"C:\Custom\app.exe", &map),
            r"C:\Custom\app.exe"
        );
    }

    #[test]
    fn encode_png_snapshot_b64_validates_png_magic_header() {
        let mut valid = PNG_MAGIC.to_vec();
        valid.extend_from_slice(b"\x00\x00\x00\rIHDR");
        let b64 = encode_png_snapshot_b64(&valid).expect("valid PNG must encode");
        assert!(b64.starts_with("iVBORw0KGgo"));
        assert!(encode_png_snapshot_b64(b"GIF89a......").is_none());
        assert!(encode_png_snapshot_b64(PNG_MAGIC).is_none());
    }

    #[test]
    fn consent_value_denied_and_privacy_timeout_logic() {
        assert!(is_consent_value_denied(Some("Deny")));
        assert!(is_consent_value_denied(Some("deny")));
        assert!(is_consent_value_denied(Some("  DENY  ")));
        assert!(!is_consent_value_denied(Some("Allow")));
        assert!(!is_consent_value_denied(Some("")));
        assert!(!is_consent_value_denied(None));

        let idle = PrivacySnapshot::default();
        assert_eq!(privacy_wait_timeout_ms(&idle), INFINITE);
        let mic_on = PrivacySnapshot {
            mic_active: true,
            ..Default::default()
        };
        assert_eq!(privacy_wait_timeout_ms(&mic_on), 8_000);
        let cam_on = PrivacySnapshot {
            camera_active: true,
            ..Default::default()
        };
        assert_eq!(privacy_wait_timeout_ms(&cam_on), 8_000);
    }

    #[test]
    fn privacy_watcher_starts_emits_initial_snapshot_and_stops_cleanly() {
        let (tx, rx) = crossbeam_channel::bounded(8);
        let mut watcher = PrivacyWatcher::new();
        assert!(watcher.start(tx, 0), "PrivacyWatcher must start cleanly");
        let initial = rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("PrivacyWatcher must emit initial snapshot");
        let direct = query_privacy_snapshot();
        assert_eq!(initial.mic_privacy_blocked, direct.mic_privacy_blocked);
        let stop_started = Instant::now();
        watcher.stop();
        assert!(
            stop_started.elapsed() < std::time::Duration::from_secs(2),
            "PrivacyWatcher::stop must return promptly without hanging"
        );
        // Repeated stop() and Drop must be idempotent and never hang
        watcher.stop();
    }

    #[test]
    fn metrics_sampler_skips_all_probes_when_undemanded_or_display_asleep() {
        let mut sampler = MetricsSampler::new_lazy();
        let t0 = Instant::now();
        let mut cpu_calls = 0usize;
        let mut mem_calls = 0usize;
        let mut net_calls = 0usize;
        let mut batt_calls = 0usize;
        let mut proc_calls = 0usize;

        // 1. Display asleep even with ALL_DATA set -> zero Win32 probes, returns None.
        let asleep = sampler.sample_with_demand_using(
            DataDemand::ALL_DATA,
            t0,
            || {
                cpu_calls += 1;
                (100, 200, 100)
            },
            || {
                mem_calls += 1;
                (50.0, 8.0, 16.0)
            },
            || {
                net_calls += 1;
                Some((1_000, 500))
            },
            || {
                batt_calls += 1;
                (true, 80, false)
            },
            || {
                proc_calls += 1;
                vec![TopProcessInfo {
                    pid: 42,
                    name: "demo".into(),
                    memory_mb: 120,
                }]
            },
        );
        assert!(asleep.is_none());
        assert_eq!(
            (cpu_calls, mem_calls, net_calls, batt_calls, proc_calls),
            (0, 0, 0, 0, 0)
        );

        // 2. Display awake, but only unrelated slices (WEATHER | MEDIA) -> zero Win32 probes.
        let unrelated = sampler.sample_with_demand_using(
            DataDemand::DISPLAY_AWAKE | DataDemand::WEATHER | DataDemand::MEDIA,
            t0,
            || {
                cpu_calls += 1;
                (100, 200, 100)
            },
            || {
                mem_calls += 1;
                (50.0, 8.0, 16.0)
            },
            || {
                net_calls += 1;
                Some((1_000, 500))
            },
            || {
                batt_calls += 1;
                (true, 80, false)
            },
            || {
                proc_calls += 1;
                vec![]
            },
        );
        assert!(unrelated.is_none());
        assert_eq!(
            (cpu_calls, mem_calls, net_calls, batt_calls, proc_calls),
            (0, 0, 0, 0, 0)
        );

        // 3. Only SYSTEM_METRICS demanded -> CPU + RAM probed, Toolhelp32/Net/Battery completely skipped!
        let sys_only = sampler
            .sample_with_demand_using(
                DataDemand::DISPLAY_AWAKE | DataDemand::SYSTEM_METRICS,
                t0,
                || {
                    cpu_calls += 1;
                    (100, 200, 100)
                },
                || {
                    mem_calls += 1;
                    (42.0, 6.7, 16.0)
                },
                || {
                    net_calls += 1;
                    Some((1_000, 500))
                },
                || {
                    batt_calls += 1;
                    (true, 80, false)
                },
                || {
                    proc_calls += 1;
                    vec![TopProcessInfo {
                        pid: 42,
                        name: "demo".into(),
                        memory_mb: 120,
                    }]
                },
            )
            .expect("SYSTEM_METRICS must produce a snapshot");
        assert_eq!(
            (cpu_calls, mem_calls, net_calls, batt_calls, proc_calls),
            (1, 1, 0, 0, 0)
        );
        assert!((sys_only.ram_percent - 42.0).abs() < 0.01);
        assert!(sys_only.top_processes.is_empty());

        // 4. Only NETWORK_SPEED demanded -> Net probed, CPU/RAM/Toolhelp32 skipped!
        let t1 = t0 + std::time::Duration::from_secs(1);
        let net_base = sampler
            .sample_with_demand_using(
                DataDemand::DISPLAY_AWAKE | DataDemand::NETWORK_SPEED,
                t0,
                || {
                    cpu_calls += 1;
                    (200, 400, 200)
                },
                || {
                    mem_calls += 1;
                    (42.0, 6.7, 16.0)
                },
                || {
                    net_calls += 1;
                    Some((1_000_000, 500_000))
                },
                || {
                    batt_calls += 1;
                    (true, 80, false)
                },
                || {
                    proc_calls += 1;
                    vec![]
                },
            )
            .expect("NETWORK_SPEED must produce a snapshot");
        assert_eq!((net_base.net_down_mbps, net_base.net_up_mbps), (0.0, 0.0));
        let net_next = sampler
            .sample_with_demand_using(
                DataDemand::DISPLAY_AWAKE | DataDemand::NETWORK_SPEED,
                t1,
                || {
                    cpu_calls += 1;
                    (200, 400, 200)
                },
                || {
                    mem_calls += 1;
                    (42.0, 6.7, 16.0)
                },
                || {
                    net_calls += 1;
                    Some((13_500_000, 1_125_000))
                },
                || {
                    batt_calls += 1;
                    (true, 80, false)
                },
                || {
                    proc_calls += 1;
                    vec![]
                },
            )
            .expect("second NETWORK_SPEED sample must compute delta Mbps");
        assert!((net_next.net_down_mbps - 100.0).abs() < 0.01);
        assert!((net_next.net_up_mbps - 5.0).abs() < 0.01);
        assert_eq!(
            (cpu_calls, mem_calls, net_calls, batt_calls, proc_calls),
            (1, 1, 2, 0, 0)
        );

        // 5. TOP_PROCESSES explicitly enabled -> Toolhelp32 invoked exactly once.
        let procs_only = sampler
            .sample_with_demand_using(
                DataDemand::DISPLAY_AWAKE | DataDemand::TOP_PROCESSES,
                t1,
                || {
                    cpu_calls += 1;
                    (0, 0, 0)
                },
                || {
                    mem_calls += 1;
                    (0.0, 0.0, 0.0)
                },
                || {
                    net_calls += 1;
                    None
                },
                || {
                    batt_calls += 1;
                    (false, 100, true)
                },
                || {
                    proc_calls += 1;
                    vec![TopProcessInfo {
                        pid: 99,
                        name: "rust".into(),
                        memory_mb: 256,
                    }]
                },
            )
            .expect("TOP_PROCESSES must produce a snapshot");
        assert_eq!(procs_only.top_processes.len(), 1);
        assert_eq!(procs_only.top_processes[0].name, "rust");
        assert_eq!(
            (cpu_calls, mem_calls, net_calls, batt_calls, proc_calls),
            (1, 1, 2, 0, 1)
        );
    }

    #[test]
    fn metrics_sampler_live_backward_compatible_and_tracker_gated() {
        let tracker = DemandTracker::new();
        let mut sampler = MetricsSampler::new();
        assert!(sampler.sample_with_tracker(&tracker).is_none());

        tracker.enable(DataDemand::SYSTEM_METRICS);
        let snap = sampler
            .sample_with_tracker(&tracker)
            .expect("demanded SYSTEM_METRICS must return snapshot");
        assert!(snap.ram_total_gb > 0.0);
        assert!(snap.top_processes.is_empty());

        tracker.set_display_awake(false);
        assert!(sampler.sample_with_tracker(&tracker).is_none());

        // Legacy v8.4.9 sample(false) still works cleanly.
        let legacy = sampler.sample(false);
        assert!(legacy.ram_total_gb > 0.0);
        assert!(legacy.top_processes.is_empty());
    }
}
