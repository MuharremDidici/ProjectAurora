use std::mem::size_of;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::Serialize;
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HANDLE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows::Win32::System::Threading::{
    GetProcessHandleCount, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_VM_READ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::workspace::{atomic_write_json, WorkspacePaths};

const BYTES_PER_MIB: f64 = 1_048_576.0;
const V9_STANDARD_RAM_CEILING_MB: f64 = 25.0;
const V9_WIDGETS60_RAM_CEILING_MB: f64 = 45.0;
const V9_IDLE_CPU_CEILING_PERCENT: f64 = 0.1;
const V9_WARM_READY_CEILING_MS: f64 = 300.0;

#[derive(Debug, Clone)]
pub struct BenchOptions {
    pub pid: Option<u32>,
    pub launch_exe: Option<PathBuf>,
    pub launch_args: Vec<String>,
    pub duration_secs: u64,
    pub settle_secs: u64,
    pub first_frame_timeout_ms: u64,
    pub terminate_after: bool,
    pub out_path: Option<PathBuf>,
}

impl Default for BenchOptions {
    fn default() -> Self {
        Self {
            pid: None,
            launch_exe: None,
            launch_args: Vec::new(),
            duration_secs: 10,
            settle_secs: 2,
            first_frame_timeout_ms: 10_000,
            terminate_after: false,
            out_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchTargetEvaluation {
    pub standard_idle_ram_ceiling_mb: f64,
    pub widgets60_ram_ceiling_mb: f64,
    pub idle_cpu_ceiling_percent: f64,
    pub warm_ready_ceiling_ms: f64,
    pub webview2_process_ceiling: u32,
    pub meets_standard_ram_ceiling: bool,
    pub meets_widgets60_ram_ceiling: bool,
    pub meets_idle_cpu_ceiling: bool,
    pub meets_zero_webview2: bool,
    pub meets_warm_ready_ceiling: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchReport {
    pub schema_version: u32,
    pub measured_at_utc: String,
    pub mode: String,
    pub target_pid: u32,
    pub process_name: String,
    pub launch_args: Vec<String>,
    pub logical_cpus: u32,
    pub sample_duration_ms: u64,
    pub working_set_bytes: u64,
    pub working_set_mb: f64,
    pub peak_working_set_bytes: u64,
    pub peak_working_set_mb: f64,
    pub private_usage_bytes: u64,
    pub private_usage_mb: f64,
    pub idle_cpu_percent: f64,
    pub handle_count: u32,
    pub launch_to_first_frame_ms: Option<f64>,
    pub webview2_process_count: u32,
    pub webview2_working_set_bytes: u64,
    pub webview2_working_set_mb: f64,
    pub combined_working_set_bytes: u64,
    pub combined_working_set_mb: f64,
    pub v9_targets: BenchTargetEvaluation,
}

struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn open_process_for_metrics(pid: u32) -> Result<Self> {
        // SAFETY: `OpenProcess` accepts plain integer flags/PID and returns a new kernel handle
        // owned by the caller on success.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                false,
                pid,
            )
            .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
        }
        .with_context(|| format!("OpenProcess failed for PID {pid}"))?;
        Ok(Self(handle))
    }

    fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an exclusively owned valid Win32 handle closed once on drop.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct ChildTerminationGuard {
    child: Option<Child>,
    terminate_on_drop: bool,
}

impl ChildTerminationGuard {
    fn new(child: Child, terminate_on_drop: bool) -> Self {
        Self {
            child: Some(child),
            terminate_on_drop,
        }
    }

    fn terminate_now(&mut self) {
        if self.terminate_on_drop {
            if let Some(mut child) = self.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Drop for ChildTerminationGuard {
    fn drop(&mut self) {
        self.terminate_now();
    }
}

pub fn run_bench(paths: &WorkspacePaths, opts: &BenchOptions) -> Result<()> {
    let out_path = opts
        .out_path
        .clone()
        .unwrap_or_else(|| paths.reports_dir.join("bench-latest.json"));

    let mut child_guard: Option<ChildTerminationGuard> = None;
    let (target_pid, mode, process_name, launch_to_first_frame_ms) = if let Some(exe) =
        &opts.launch_exe
    {
        if !exe.is_file() {
            bail!(
                "Executable passed to --launch does not exist: {}",
                exe.display()
            );
        }
        let proc_name = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("aurora.exe")
            .to_string();
        println!(
            "[xtask bench] Launching {} {}...",
            exe.display(),
            opts.launch_args.join(" ")
        );
        let launch_start = Instant::now();
        let child = Command::new(exe)
            .args(&opts.launch_args)
            .spawn()
            .with_context(|| format!("Failed to spawn {}", exe.display()))?;
        let pid = child.id();
        child_guard = Some(ChildTerminationGuard::new(child, opts.terminate_after));
        let first_frame_ms =
            wait_for_first_visible_window(pid, launch_start, opts.first_frame_timeout_ms);
        if opts.settle_secs > 0 {
            println!(
                "[xtask bench] Waiting {}s for process PID {pid} to settle...",
                opts.settle_secs
            );
            std::thread::sleep(Duration::from_secs(opts.settle_secs));
        }
        (pid, "launched".to_string(), proc_name, first_frame_ms)
    } else if let Some(pid) = opts.pid {
        let name = lookup_process_name(pid).unwrap_or_else(|| format!("pid-{pid}"));
        (pid, "attached".to_string(), name, None)
    } else {
        match find_process_by_name("aurora.exe")? {
            Some(pid) => (pid, "attached".to_string(), "aurora.exe".to_string(), None),
            None => {
                bail!(
                        "No running `aurora.exe` process found. Start Aurora or pass `--pid <PID>` or `--launch <path\\to\\aurora.exe>`."
                    );
            }
        }
    };

    let sample_duration = Duration::from_secs(opts.duration_secs.max(1));
    println!(
        "[xtask bench] Measuring PID {target_pid} ({process_name}) for {}s...",
        sample_duration.as_secs()
    );
    let report = sample_process_metrics(
        target_pid,
        &mode,
        &process_name,
        &opts.launch_args,
        sample_duration,
        launch_to_first_frame_ms,
    )?;

    if let Some(guard) = child_guard.as_mut() {
        guard.terminate_now();
    }

    atomic_write_json(&out_path, &report)?;
    println!(
        "[xtask bench] Verified measurements written to {}",
        out_path.display()
    );
    println!(
        "  WorkingSet: {:.2} MB | Peak: {:.2} MB | PrivateUsage: {:.2} MB | Idle CPU: {:.3}% | Handles: {} | WebView2 procs: {} ({:.2} MB)",
        report.working_set_mb,
        report.peak_working_set_mb,
        report.private_usage_mb,
        report.idle_cpu_percent,
        report.handle_count,
        report.webview2_process_count,
        report.webview2_working_set_mb
    );
    if let Some(ff) = report.launch_to_first_frame_ms {
        println!("  Launch-to-first-frame: {:.1} ms", ff);
    }
    Ok(())
}

/// Performs real Windows 11 measurements (`K32GetProcessMemoryInfo`, `GetProcessTimes`,
/// `GetProcessHandleCount`, and `msedgewebview2.exe` process audit) with zero fabricated values.
pub fn sample_process_metrics(
    pid: u32,
    mode: &str,
    process_name: &str,
    launch_args: &[String],
    sample_duration: Duration,
    launch_to_first_frame_ms: Option<f64>,
) -> Result<BenchReport> {
    let handle = OwnedHandle::open_process_for_metrics(pid)?;
    let logical_cpus = query_logical_cpu_count();

    let t0_cpu = query_process_cpu_100ns(handle.raw())?;
    let t0_wall = Instant::now();
    std::thread::sleep(sample_duration);
    let elapsed = t0_wall.elapsed();
    let t1_cpu = query_process_cpu_100ns(handle.raw())?;

    let mem = query_process_memory(handle.raw())?;
    let handle_count = query_process_handle_count(handle.raw())?;
    let (webview2_count, webview2_ws_bytes) = audit_child_webview2_processes(pid)?;

    let wall_100ns = (elapsed.as_nanos() / 100) as f64;
    let cpu_delta_100ns = t1_cpu.saturating_sub(t0_cpu) as f64;
    let idle_cpu_percent = if wall_100ns > 0.0 {
        ((cpu_delta_100ns / (wall_100ns * f64::from(logical_cpus))) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    let working_set_bytes = mem.WorkingSetSize as u64;
    let peak_working_set_bytes = mem.PeakWorkingSetSize as u64;
    let private_usage_bytes = mem.PrivateUsage as u64;
    let combined_working_set_bytes = working_set_bytes.saturating_add(webview2_ws_bytes);
    let working_set_mb = round2(working_set_bytes as f64 / BYTES_PER_MIB);
    let peak_working_set_mb = round2(peak_working_set_bytes as f64 / BYTES_PER_MIB);
    let private_usage_mb = round2(private_usage_bytes as f64 / BYTES_PER_MIB);
    let webview2_working_set_mb = round2(webview2_ws_bytes as f64 / BYTES_PER_MIB);
    let combined_working_set_mb = round2(combined_working_set_bytes as f64 / BYTES_PER_MIB);
    let idle_cpu_rounded = round4(idle_cpu_percent);
    let first_frame_rounded = launch_to_first_frame_ms.map(round2);

    let v9_targets = BenchTargetEvaluation {
        standard_idle_ram_ceiling_mb: V9_STANDARD_RAM_CEILING_MB,
        widgets60_ram_ceiling_mb: V9_WIDGETS60_RAM_CEILING_MB,
        idle_cpu_ceiling_percent: V9_IDLE_CPU_CEILING_PERCENT,
        warm_ready_ceiling_ms: V9_WARM_READY_CEILING_MS,
        webview2_process_ceiling: 0,
        meets_standard_ram_ceiling: combined_working_set_mb <= V9_STANDARD_RAM_CEILING_MB,
        meets_widgets60_ram_ceiling: combined_working_set_mb <= V9_WIDGETS60_RAM_CEILING_MB,
        meets_idle_cpu_ceiling: idle_cpu_rounded < V9_IDLE_CPU_CEILING_PERCENT,
        meets_zero_webview2: webview2_count == 0,
        meets_warm_ready_ceiling: first_frame_rounded.map(|ms| ms < V9_WARM_READY_CEILING_MS),
    };

    Ok(BenchReport {
        schema_version: 1,
        measured_at_utc: Utc::now().to_rfc3339(),
        mode: mode.to_string(),
        target_pid: pid,
        process_name: process_name.to_string(),
        launch_args: launch_args.to_vec(),
        logical_cpus,
        sample_duration_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        working_set_bytes,
        working_set_mb,
        peak_working_set_bytes,
        peak_working_set_mb,
        private_usage_bytes,
        private_usage_mb,
        idle_cpu_percent: idle_cpu_rounded,
        handle_count,
        launch_to_first_frame_ms: first_frame_rounded,
        webview2_process_count: webview2_count,
        webview2_working_set_bytes: webview2_ws_bytes,
        webview2_working_set_mb,
        combined_working_set_bytes,
        combined_working_set_mb,
        v9_targets,
    })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

fn query_logical_cpu_count() -> u32 {
    let mut info = SYSTEM_INFO::default();
    // SAFETY: `GetSystemInfo` writes into the caller-owned `SYSTEM_INFO` struct.
    unsafe {
        GetSystemInfo(&mut info);
    }
    info.dwNumberOfProcessors.max(1)
}

fn query_process_cpu_100ns(handle: HANDLE) -> Result<u64> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `handle` is a valid process handle opened with `PROCESS_QUERY_LIMITED_INFORMATION`
    // and all four `FILETIME` pointers reference stack-owned mutable values.
    unsafe {
        GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
            .context("GetProcessTimes failed")?;
    }
    Ok(filetime_to_u64(kernel).saturating_add(filetime_to_u64(user)))
}

fn query_process_memory(handle: HANDLE) -> Result<PROCESS_MEMORY_COUNTERS_EX> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX>()).unwrap_or(0),
        ..PROCESS_MEMORY_COUNTERS_EX::default()
    };
    let cb = counters.cb;
    // SAFETY: `counters` is stack-allocated and `cb` equals `size_of::<PROCESS_MEMORY_COUNTERS_EX>()`;
    // `PROCESS_MEMORY_COUNTERS_EX` is ABI-compatible as the extended prefix of `PROCESS_MEMORY_COUNTERS`.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            handle,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            cb,
        )
    };
    if !ok.as_bool() {
        bail!("K32GetProcessMemoryInfo returned FALSE");
    }
    Ok(counters)
}

fn query_process_handle_count(handle: HANDLE) -> Result<u32> {
    let mut count = 0u32;
    // SAFETY: `handle` is a valid process handle and `count` is a valid mutable `u32`.
    unsafe {
        GetProcessHandleCount(handle, &mut count).context("GetProcessHandleCount failed")?;
    }
    Ok(count)
}

struct ProcessRecord {
    pid: u32,
    parent_pid: u32,
    name: String,
}

fn enumerate_processes() -> Result<Vec<ProcessRecord>> {
    // SAFETY: `CreateToolhelp32Snapshot` returns a snapshot handle owned by caller.
    let snap_raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .context("CreateToolhelp32Snapshot failed")?;
    let snap = OwnedHandle(snap_raw);

    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
        ..PROCESSENTRY32W::default()
    };

    let mut results = Vec::new();
    // SAFETY: `snap.raw()` is a valid Toolhelp32 snapshot handle and `entry.dwSize` is initialized.
    let mut ok = unsafe { Process32FirstW(snap.raw(), &mut entry) }.is_ok();
    while ok {
        let nul = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..nul]);
        results.push(ProcessRecord {
            pid: entry.th32ProcessID,
            parent_pid: entry.th32ParentProcessID,
            name,
        });
        // SAFETY: `snap.raw()` remains valid for the duration of this loop; `entry.dwSize` is set.
        ok = unsafe { Process32NextW(snap.raw(), &mut entry) }.is_ok();
    }
    Ok(results)
}

fn find_process_by_name(target_exe: &str) -> Result<Option<u32>> {
    let procs = enumerate_processes()?;
    Ok(procs
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(target_exe))
        .map(|p| p.pid))
}

fn lookup_process_name(pid: u32) -> Option<String> {
    enumerate_processes()
        .ok()?
        .into_iter()
        .find(|p| p.pid == pid)
        .map(|p| p.name)
}

fn collect_descendant_pids(root_pid: u32, procs: &[ProcessRecord]) -> Vec<u32> {
    let mut tree = vec![root_pid];
    let mut cursor = 0usize;
    while cursor < tree.len() {
        let parent = tree[cursor];
        cursor += 1;
        for proc_rec in procs {
            if proc_rec.parent_pid == parent && proc_rec.pid != 0 && !tree.contains(&proc_rec.pid) {
                tree.push(proc_rec.pid);
            }
        }
    }
    tree
}

fn audit_child_webview2_processes(root_pid: u32) -> Result<(u32, u64)> {
    let procs = enumerate_processes()?;
    let descendants = collect_descendant_pids(root_pid, &procs);
    let mut count = 0u32;
    let mut total_ws = 0u64;
    for proc_rec in &procs {
        if descendants.contains(&proc_rec.pid)
            && proc_rec.name.eq_ignore_ascii_case("msedgewebview2.exe")
        {
            count = count.saturating_add(1);
            if let Ok(handle) = OwnedHandle::open_process_for_metrics(proc_rec.pid) {
                if let Ok(mem) = query_process_memory(handle.raw()) {
                    total_ws = total_ws.saturating_add(mem.WorkingSetSize as u64);
                }
            }
        }
    }
    Ok((count, total_ws))
}

struct WindowProbeState {
    target_pid: u32,
    found_visible: bool,
}

unsafe extern "system" fn enum_visible_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if lparam.0 == 0 {
        return BOOL(0);
    }
    // SAFETY: `lparam` points to a stack-pinned `WindowProbeState` owned by `has_visible_window`
    // for the synchronous duration of `EnumWindows`.
    let state = unsafe { &mut *(lparam.0 as *mut WindowProbeState) };

    let mut win_pid = 0u32;
    // SAFETY: `hwnd` is supplied by `EnumWindows`; `win_pid` is a valid mutable `u32`.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
    }
    if win_pid != state.target_pid {
        return BOOL(1);
    }

    // SAFETY: `hwnd` is a top-level window enumerated by Win32.
    let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
    if !visible {
        return BOOL(1);
    }

    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is a 4-byte `u32` buffer matching `DWMWA_CLOAKED`.
    let _ = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
        )
    };
    if cloaked != 0 {
        return BOOL(1);
    }

    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid stack-owned `RECT`.
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
        && rect.right > rect.left
        && rect.bottom > rect.top
    {
        state.found_visible = true;
        return BOOL(0);
    }
    BOOL(1)
}

fn has_visible_window(pid: u32) -> bool {
    let mut state = WindowProbeState {
        target_pid: pid,
        found_visible: false,
    };
    let lparam = LPARAM((&mut state as *mut WindowProbeState) as isize);
    // SAFETY: `enum_visible_window_proc` only accesses `state` synchronously during `EnumWindows`.
    unsafe {
        let _ = EnumWindows(Some(enum_visible_window_proc), lparam);
    }
    state.found_visible
}

fn wait_for_first_visible_window(pid: u32, launch_start: Instant, timeout_ms: u64) -> Option<f64> {
    let deadline = Duration::from_millis(timeout_ms.max(100));
    while launch_start.elapsed() < deadline {
        if has_visible_window(pid) {
            return Some(launch_start.elapsed().as_secs_f64() * 1_000.0);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_current_process_returns_real_non_zero_metrics() {
        let pid = std::process::id();
        let report = sample_process_metrics(
            pid,
            "attached",
            "aurora-xtask-test.exe",
            &[],
            Duration::from_millis(50),
            None,
        );
        assert!(report.is_ok(), "real Win32 process sampling must succeed");
        if let Ok(r) = report {
            assert_eq!(r.target_pid, pid);
            assert!(r.working_set_bytes > 0);
            assert!(r.private_usage_bytes > 0);
            assert!(r.handle_count > 0);
            assert!(r.logical_cpus >= 1);
            assert!((0.0..=100.0).contains(&r.idle_cpu_percent));
            assert!(r.launch_to_first_frame_ms.is_none());
            assert_eq!(r.webview2_process_count, 0);
            assert!(r.v9_targets.meets_zero_webview2);
        }
    }

    #[test]
    fn collect_descendant_pids_isolates_target_process_tree() {
        let procs = vec![
            ProcessRecord {
                pid: 100,
                parent_pid: 4,
                name: "aurora.exe".into(),
            },
            ProcessRecord {
                pid: 101,
                parent_pid: 100,
                name: "msedgewebview2.exe".into(),
            },
            ProcessRecord {
                pid: 102,
                parent_pid: 101,
                name: "msedgewebview2.exe".into(),
            },
            ProcessRecord {
                pid: 999,
                parent_pid: 50,
                name: "msedgewebview2.exe".into(),
            },
        ];
        let tree = collect_descendant_pids(100, &procs);
        assert_eq!(tree, vec![100, 101, 102]);
        assert!(!tree.contains(&999));
    }
}
