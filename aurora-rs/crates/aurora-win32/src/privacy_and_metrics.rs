use std::collections::{HashMap, HashSet};
use std::time::Instant;
use aurora_core::{BackgroundTrayApp, KeyboardLayoutInfo, PrivacySnapshot, SystemMetricsSnapshot, TopProcessInfo};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, NO_ERROR, WAIT_OBJECT_0, WPARAM};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetSuspendState, SetThreadExecutionState, ES_CONTINUOUS,
    ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, GetKeyboardLayoutList, HKL, KLF_SETFORPROCESS,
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

/// Ultra-lightweight Win32 `CreateToolhelp32Snapshot` process name set (replaces heavy .NET `Process.GetProcesses()`!).
pub fn snapshot_running_process_names() -> HashSet<String> {
    let mut set = HashSet::with_capacity(200);
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return set;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let n = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                let stem = exe.trim_end_matches(".exe").trim_end_matches(".EXE").to_ascii_lowercase();
                if !stem.is_empty() {
                    set.insert(stem);
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    set
}

/// Zero-UAC Camera & Microphone Privacy LED detector with ghost-crash guard.
pub fn query_privacy_snapshot() -> PrivacySnapshot {
    let mut cached_procs: Option<HashSet<String>> = None;
    let cam_apps = read_consent_capability("webcam", &mut cached_procs);
    let mic_apps = read_consent_capability("microphone", &mut cached_procs);
    PrivacySnapshot {
        camera_active: !cam_apps.is_empty(),
        mic_active: !mic_apps.is_empty(),
        camera_apps: cam_apps,
        mic_apps,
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

    unsafe {
        let mut h_cap = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(path_w.as_ptr()), 0, KEY_READ, &mut h_cap).is_err() {
            return active;
        }
        let mut idx = 0u32;
        loop {
            let mut sub_buf = [0u16; 256];
            let mut sub_len = sub_buf.len() as u32;
            if RegEnumKeyExW(h_cap, idx, windows::core::PWSTR(sub_buf.as_mut_ptr()), &mut sub_len, None, windows::core::PWSTR::null(), None, None).is_err() {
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
                        if RegEnumKeyExW(h_np, i2, windows::core::PWSTR(eb.as_mut_ptr()), &mut el, None, windows::core::PWSTR::null(), None, None).is_err() {
                            break;
                        }
                        i2 += 1;
                        let mut h_app = HKEY::default();
                        if RegOpenKeyExW(h_np, PCWSTR(eb.as_ptr()), 0, KEY_READ, &mut h_app).is_ok() {
                            if is_consent_active(h_app) {
                                let raw = String::from_utf16_lossy(&eb[..el as usize]).replace('#', "\\");
                                let stem = std::path::Path::new(&raw)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                let procs = cached_procs.get_or_insert_with(snapshot_running_process_names);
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
                                    && !matches!(token, "microsoft" | "windows" | "desktop" | "store")
                                    && procs.iter().any(|p| p.contains(token) || token.contains(p.as_str()))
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
    let ok1 = RegQueryValueExW(hkey, windows::core::w!("LastUsedTimeStart"), None, None, Some(&mut start as *mut _ as *mut u8), Some(&mut sz1)).is_ok();
    let ok2 = RegQueryValueExW(hkey, windows::core::w!("LastUsedTimeStop"), None, None, Some(&mut stop as *mut _ as *mut u8), Some(&mut sz2)).is_ok();
    ok1 && ok2 && start > 0 && stop == 0
}

/// Stateful CPU + RAM + Live Network Mbps + Battery + Top-3 Process sampler (0% idle cost when Telemetry tab is closed!).
pub struct MetricsSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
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
            prev_net_in: net_in,
            prev_net_out: net_out,
            prev_net_at: net_at,
        }
    }

    pub fn sample(&mut self, include_top_processes: bool) -> SystemMetricsSnapshot {
        let (idle, kernel, user) = read_system_times();
        let d_idle = idle.saturating_sub(self.prev_idle);
        let d_tot = kernel.saturating_sub(self.prev_kernel) + user.saturating_sub(self.prev_user);
        self.prev_idle = idle;
        self.prev_kernel = kernel;
        self.prev_user = user;
        let cpu_percent = if d_tot > 0 {
            (((d_tot.saturating_sub(d_idle)) as f64 / d_tot as f64) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };

        let (net_down_mbps, net_up_mbps) = if let Some((cur_in, cur_out)) = read_active_interface_octets() {
            let now = Instant::now();
            let speeds = if let Some(prev_at) = self.prev_net_at {
                let elapsed = now.saturating_duration_since(prev_at).as_secs_f64();
                compute_net_mbps(self.prev_net_in, self.prev_net_out, cur_in, cur_out, elapsed)
            } else {
                (0.0, 0.0)
            };
            self.prev_net_in = cur_in;
            self.prev_net_out = cur_out;
            self.prev_net_at = Some(now);
            speeds
        } else {
            (0.0, 0.0)
        };

        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let (ram_percent, ram_used_gb, ram_total_gb) = unsafe {
            if GlobalMemoryStatusEx(&mut mem).is_ok() {
                let tot = mem.ullTotalPhys as f32 / (1024.0 * 1024.0 * 1024.0);
                let avail = mem.ullAvailPhys as f32 / (1024.0 * 1024.0 * 1024.0);
                (mem.dwMemoryLoad as f32, (tot - avail).max(0.0), tot)
            } else {
                (0.0, 0.0, 16.0)
            }
        };

        let mut pwr = SYSTEM_POWER_STATUS::default();
        let (battery_present, battery_percent, is_charging) = unsafe {
            if GetSystemPowerStatus(&mut pwr).is_ok() && pwr.BatteryFlag != 128 && pwr.BatteryLifePercent <= 100 {
                (true, pwr.BatteryLifePercent, pwr.ACLineStatus == 1)
            } else {
                (false, 100, true)
            }
        };

        let top_processes = if include_top_processes {
            query_top_memory_processes(3)
        } else {
            vec![]
        };

        SystemMetricsSnapshot {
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
    (
        (down * 100.0).round() / 100.0,
        (up * 100.0).round() / 100.0,
    )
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
    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr) != NO_ERROR || table_ptr.is_null() {
            return None;
        }
        let num = (*table_ptr).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), num);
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
        FreeMibTable(table_ptr as *const _);
        Some((total_in, total_out))
    }
}

fn read_system_times() -> (u64, u64, u64) {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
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
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return list };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let pid = pe.th32ProcessID;
                if pid > 4 && pid != own_pid {
                    let n = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                    let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                    let stem = exe.trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
                    let low = stem.to_ascii_lowercase();
                    if !matches!(low.as_str(), "explorer" | "dwm" | "csrss" | "svchost" | "system" | "aurora") {
                        if let Ok(hp) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                            let mut pmc = PROCESS_MEMORY_COUNTERS::default();
                            if GetProcessMemoryInfo(hp, &mut pmc, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32).is_ok() {
                                let mb = (pmc.WorkingSetSize / (1024 * 1024)) as u32;
                                if mb >= 25 {
                                    list.push(TopProcessInfo { pid, name: stem, memory_mb: mb });
                                }
                            }
                            let _ = CloseHandle(hp);
                        }
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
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
    let ctx = &mut *(lparam.0 as *mut ClosePidCtx);
    let mut w_pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut w_pid));
    if w_pid == ctx.pid && PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() {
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
    unsafe {
        let hp = match OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => h,
            Err(_) => match OpenProcess(PROCESS_TERMINATE, false, pid) {
                Ok(h) => h,
                Err(_) => return false,
            },
        };
        let mut ctx = ClosePidCtx { pid, sent: 0 };
        let _ = EnumWindows(
            Some(post_wm_close_for_pid_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
        if ctx.sent > 0 && WaitForSingleObject(hp, 800) == WAIT_OBJECT_0 {
            let _ = CloseHandle(hp);
            return true;
        }
        let ok = TerminateProcess(hp, 1).is_ok();
        let _ = CloseHandle(hp);
        ok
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
        let end = buf[..max_chars].iter().position(|&c| c == 0).unwrap_or(max_chars);
        let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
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
/// keyed by lowercase executable stem (`(best_tooltip, raw_path)`).
pub fn read_windows_notify_icon_registry() -> HashMap<String, (String, String)> {
    let mut out: HashMap<String, (String, String)> = HashMap::new();
    let subkey: Vec<u16> = "Control Panel\\NotifyIconSettings"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut root).is_err() {
            return out;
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
                if let Some(exe_path) = read_reg_string_value(item_key, "ExecutablePath") {
                    let leaf = exe_path.rsplit(['\\', '/']).next().unwrap_or("");
                    let stem = leaf
                        .trim_end_matches(".exe")
                        .trim_end_matches(".EXE")
                        .to_ascii_lowercase();
                    if !stem.is_empty() {
                        let tip = read_reg_string_value(item_key, "InitialTooltip").unwrap_or_default();
                        let entry = out.entry(stem).or_insert_with(|| (String::new(), exe_path.clone()));
                        if (is_generic_tray_tooltip(&entry.0) && !is_generic_tray_tooltip(&tip))
                            || (entry.0.is_empty() && !tip.trim().is_empty())
                        {
                            entry.0 = tip.trim().to_string();
                        }
                    }
                }
                let _ = RegCloseKey(item_key);
            }
        }
        let _ = RegCloseKey(root);
    }
    out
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
pub fn query_background_tray_apps(visible_window_procs: &HashSet<String>) -> Vec<BackgroundTrayApp> {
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

    let notify_reg = read_windows_notify_icon_registry();
    let mut by_name: HashMap<String, BackgroundTrayApp> = HashMap::new();

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let n = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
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
                    let resolved: Option<(String, String)> =
                        if let Some(&(_, friendly, sub)) = KNOWN_TRAY.iter().find(|&&(k, _, _)| k == stem) {
                            Some((friendly.to_string(), sub.to_string()))
                        } else if let Some((tip, _)) = notify_reg.get(&stem) {
                            let clean_tip = tip
                                .split(['·', '\n', '\r'])
                                .next()
                                .unwrap_or("")
                                .trim();
                            let friendly = if !is_generic_tray_tooltip(clean_tip) && clean_tip.len() >= 2 && clean_tip.len() <= 36 {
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
                        let entry = by_name.entry(key_low).or_insert_with(|| {
                            let mut full_path = live_path.clone();
                            if full_path.is_empty() {
                                if let Some((_, reg_path)) = notify_reg.get(&stem) {
                                    if !reg_path.starts_with('{') {
                                        full_path = reg_path.clone();
                                    }
                                }
                            }
                            BackgroundTrayApp {
                                id: format!("tray-{}", stem),
                                name: friendly.clone(),
                                executable_path: full_path,
                                process_id: pe.th32ProcessID,
                                memory_mb: 0,
                                subtitle: sub,
                            }
                        });
                        entry.memory_mb = entry.memory_mb.saturating_add(mem_mb);
                        if entry.executable_path.is_empty() && !live_path.is_empty() {
                            entry.executable_path = live_path;
                        }
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    let mut out: Vec<BackgroundTrayApp> = by_name.into_values().collect();
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    out
}

fn query_process_ws_and_path(pid: u32) -> (u64, String) {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (0, String::new());
        };
        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
        let mem_mb = if GetProcessMemoryInfo(
            h,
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
            h,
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
        let _ = CloseHandle(h);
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
    unsafe {
        let _ = LockWorkStation();
    }
}

/// Puts the PC to sleep immediately via Win32 `SetSuspendState(false, false, false)`.
pub fn sleep_system() {
    unsafe {
        let _ = SetSuspendState(false, false, false);
    }
}

/// Turns off attached displays via non-blocking `SendNotifyMessageW(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER, 2)`.
pub fn turn_off_monitors() {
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
mod tests {
    use super::*;

    #[test]
    fn notify_icon_registry_and_tray_query_return_deduplicated_apps() {
        let reg = read_windows_notify_icon_registry();
        assert!(reg.len() < 10_000);
        let trays = query_background_tray_apps(&HashSet::new());
        let mut names = HashSet::new();
        for t in &trays {
            assert!(names.insert(t.name.to_ascii_lowercase()), "duplicate tray app {}", t.name);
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
            assert!(!is_safe_to_terminate(critical), "{critical} must be blocked");
        }
        assert!(is_safe_to_terminate("spotify"));
    }

    #[test]
    fn network_mbps_delta_computes_accurate_megabits_and_handles_wraps() {
        // 12,500,000 bytes in 1.0s = 100.0 Mbps; 625,000 bytes in 1.0s = 5.0 Mbps
        let (down, up) = compute_net_mbps(1_000_000, 500_000, 13_500_000, 1_125_000, 1.0);
        assert!((down - 100.0).abs() < 0.01, "expected 100.0 Mbps, got {down}");
        assert!((up - 5.0).abs() < 0.01, "expected 5.0 Mbps, got {up}");

        // Counter reset / smaller cur than prev -> saturates cleanly to 0.0
        assert_eq!(compute_net_mbps(5_000, 5_000, 100, 100, 1.0), (0.0, 0.0));
        // Tiny/zero elapsed -> 0.0
        assert_eq!(compute_net_mbps(0, 0, 1_000_000, 1_000_000, 0.0), (0.0, 0.0));
    }

    #[test]
    fn extract_exe_stem_handles_full_paths_and_case() {
        assert_eq!(
            extract_exe_stem(r#""C:\Program Files\Discord\Discord.EXE""#),
            "Discord"
        );
        assert_eq!(extract_exe_stem("/opt/app/spotify.exe"), "spotify");
        assert_eq!(extract_exe_stem("notepad"), "notepad");
        assert!(!is_safe_to_terminate(extract_exe_stem(r"C:\Windows\explorer.exe")));
    }

    #[test]
    fn should_count_interface_row_excludes_ndis_filters_virtual_loopback_tunnel_and_down() {
        const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
        const IF_TYPE_IEEE80211: u32 = 71;

        // Hardware Ethernet / Wi-Fi NICs (HardwareInterface=1, FilterInterface=0) -> counted
        assert!(should_count_interface_row(true, IF_TYPE_ETHERNET_CSMACD, 0x01));
        assert!(should_count_interface_row(true, IF_TYPE_IEEE80211, 0x05)); // Hardware + ConnectorPresent

        // NDIS light-weight filter / overlay layers -> excluded even when HardwareInterface is set
        assert!(!should_count_interface_row(true, IF_TYPE_ETHERNET_CSMACD, 0x02)); // FilterInterface only
        assert!(!should_count_interface_row(true, IF_TYPE_ETHERNET_CSMACD, 0x03)); // Hardware + Filter
        assert!(!should_count_interface_row(true, IF_TYPE_IEEE80211, 0x07)); // Hardware + Filter + ConnectorPresent

        // Non-hardware virtual interfaces -> excluded
        assert!(!should_count_interface_row(true, IF_TYPE_ETHERNET_CSMACD, 0x00));
        assert!(!should_count_interface_row(true, IF_TYPE_ETHERNET_CSMACD, 0x04)); // ConnectorPresent only

        // Loopback & tunnel -> excluded even if hardware flag is set
        assert!(!should_count_interface_row(true, IF_TYPE_SOFTWARE_LOOPBACK, 0x01));
        assert!(!should_count_interface_row(true, IF_TYPE_TUNNEL, 0x01));

        // Down interface -> excluded
        assert!(!should_count_interface_row(false, IF_TYPE_ETHERNET_CSMACD, 0x01));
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
}
