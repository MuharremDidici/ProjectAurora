//! Three-layer Windows 11 taskbar recovery watchdog, single-instance guard,
//! on-demand Settings Studio process launcher, and CLI argument parser.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use aurora_storage::aurora_data_dir;
use aurora_win32::restore_taskbar_standalone;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, OpenMutexW, OpenProcess, WaitForSingleObject, INFINITE,
    PROCESS_SYNCHRONIZE, SYNCHRONIZATION_ACCESS_RIGHTS,
};

const SINGLE_INSTANCE_MUTEX_NAME: PCWSTR = w!("Global\\ProjectAuroraV3SingleInstance");
const SYNCHRONIZE_ACCESS: SYNCHRONIZATION_ACCESS_RIGHTS =
    SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000);

/// Parsed execution mode for `aurora.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliMode {
    Normal {
        smoke_exit_secs: Option<u64>,
    },
    SafeMode {
        smoke_exit_secs: Option<u64>,
    },
    RestoreTaskbar,
    Quit,
    WatchdogPid(u32),
    Studio {
        initial_section: Option<String>,
    },
    SmokeTest,
    BenchMode {
        enable_66_widgets: bool,
        exit_after_secs: Option<u64>,
    },
}

/// Parses CLI arguments deterministically into a typed [`CliMode`].
pub fn parse_cli_args(args: &[String]) -> CliMode {
    if args.iter().any(|a| a == "--restore-taskbar") {
        return CliMode::RestoreTaskbar;
    }
    if let Some(pid) = parse_arg_value(args, "--watchdog-pid").and_then(|s| s.parse::<u32>().ok()) {
        return CliMode::WatchdogPid(pid);
    }
    if args.iter().any(|a| a == "--quit") {
        return CliMode::Quit;
    }
    if args.iter().any(|a| a == "--studio") {
        let initial_section = parse_arg_value(args, "--section");
        return CliMode::Studio { initial_section };
    }
    if args.iter().any(|a| a == "--smoke-test") {
        return CliMode::SmokeTest;
    }
    let exit_after_secs =
        parse_arg_value(args, "--smoke-exit-after-seconds").and_then(|s| s.parse::<u64>().ok());
    let bench_66 = args.iter().any(|a| a == "--bench-66-widgets");
    let bench_mode = bench_66 || args.iter().any(|a| a == "--bench-mode");
    if bench_mode {
        return CliMode::BenchMode {
            enable_66_widgets: bench_66,
            exit_after_secs,
        };
    }
    if args.iter().any(|a| a == "--safe-mode") {
        return CliMode::SafeMode {
            smoke_exit_secs: exit_after_secs,
        };
    }
    CliMode::Normal {
        smoke_exit_secs: exit_after_secs,
    }
}

/// Extracts `--flag value` or `--flag=value` from an argument list.
pub fn parse_arg_value(args: &[String], flag: &str) -> Option<String> {
    let prefix = format!("{flag}=");
    for (i, a) in args.iter().enumerate() {
        if let Some(rest) = a.strip_prefix(&prefix) {
            return Some(rest.to_string());
        }
        if a == flag {
            return args.get(i + 1).cloned();
        }
    }
    None
}

/// RAII guard for the main-shell named Win32 single-instance mutex.
pub struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    /// Acquires `Global\ProjectAuroraV3SingleInstance`. Returns `None` if another main shell
    /// instance already holds the mutex.
    pub fn try_acquire() -> Option<Self> {
        // SAFETY: `CreateMutexW` returns a new mutex handle owned by this process; `GetLastError`
        // immediately checks `ERROR_ALREADY_EXISTS` on the same thread before closing duplicates.
        unsafe {
            let handle = CreateMutexW(None, true, SINGLE_INSTANCE_MUTEX_NAME).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Self(handle))
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an exclusively owned valid mutex handle acquired in `try_acquire`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub fn clean_exit_flag_path() -> PathBuf {
    aurora_data_dir().join("clean_exit.flag")
}

pub fn clear_clean_exit_flag() {
    let _ = std::fs::remove_file(clean_exit_flag_path());
}

pub fn write_clean_exit_flag() {
    let _ = std::fs::write(clean_exit_flag_path(), b"clean");
}

/// Returns `true` if a live `aurora.exe` shell currently holds the single-instance mutex.
pub fn is_shell_instance_running() -> bool {
    // SAFETY: `OpenMutexW` opens the named single-instance mutex with `SYNCHRONIZE` access only;
    // any valid returned handle is closed immediately before returning.
    unsafe {
        if let Ok(handle) = OpenMutexW(SYNCHRONIZE_ACCESS, false, SINGLE_INSTANCE_MUTEX_NAME) {
            if !handle.is_invalid() {
                let _ = CloseHandle(handle);
                return true;
            }
        }
        false
    }
}

/// Layer-2 zero-CPU watchdog subprocess (`aurora.exe --watchdog-pid <PID>`).
/// Blocks on `WaitForSingleObject(INFINITE)` at 0% idle CPU and restores the native Windows
/// taskbar in `< 100 ms` if the host shell terminates without writing `clean_exit.flag`.
pub fn run_watchdog(parent_pid: u32) {
    // SAFETY: Trims this watchdog's working set, opens a synchronize handle to `parent_pid`,
    // blocks until the parent exits, and deterministically closes the kernel handle.
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
            let wait = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
            if wait == WAIT_OBJECT_0 {
                let flag = clean_exit_flag_path();
                if !flag.exists() {
                    if !is_shell_instance_running() {
                        restore_taskbar_standalone();
                    }
                } else {
                    let _ = std::fs::remove_file(flag);
                }
            }
        }
    }
}

/// Requests a graceful Layer-1 shutdown of any running `aurora.exe` shell via IPC and waits
/// up to 3 seconds for the single-instance mutex to clear.
pub fn run_graceful_quit() {
    crate::commands::system_cmds::broadcast_graceful_exit();
    for _ in 0..60 {
        if !is_shell_instance_running() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Spawns the Layer-2 zero-CPU watchdog subprocess monitoring the current PID.
pub fn spawn_watchdog() {
    if let Ok(exe) = std::env::current_exe() {
        let pid = std::process::id().to_string();
        let _ = Command::new(exe)
            .args(["--watchdog-pid", &pid])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Spawns the on-demand Pure Native Settings & Theme Studio in its own process
/// (`aurora.exe --studio`) so closing Studio leaves `0 MB` resident RAM in the shell.
pub fn spawn_settings_studio_process(initial_section: Option<&str>) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("--studio");
    if let Some(sec) = initial_section.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.args(["--section", sec]);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

/// Restores the native Windows taskbar synchronously (Layer-3 offline recovery).
pub fn run_restore_taskbar() {
    restore_taskbar_standalone();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn cli_parser_recognizes_all_v9_modes_and_preserves_precedence() {
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe"])),
            CliMode::Normal {
                smoke_exit_secs: None
            }
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--restore-taskbar"])),
            CliMode::RestoreTaskbar
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--quit"])),
            CliMode::Quit
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--watchdog-pid", "4242"])),
            CliMode::WatchdogPid(4242)
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--watchdog-pid=9001"])),
            CliMode::WatchdogPid(9001)
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--studio", "--section", "themes"])),
            CliMode::Studio {
                initial_section: Some("themes".into())
            }
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--safe-mode"])),
            CliMode::SafeMode {
                smoke_exit_secs: None
            }
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--smoke-test"])),
            CliMode::SmokeTest
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--bench-mode"])),
            CliMode::BenchMode {
                enable_66_widgets: false,
                exit_after_secs: None
            }
        );
        assert_eq!(
            parse_cli_args(&sv(&[
                "aurora.exe",
                "--bench-mode",
                "--bench-66-widgets",
                "--smoke-exit-after-seconds=12"
            ])),
            CliMode::BenchMode {
                enable_66_widgets: true,
                exit_after_secs: Some(12)
            }
        );
        assert_eq!(
            parse_cli_args(&sv(&["aurora.exe", "--bench-66-widgets"])),
            CliMode::BenchMode {
                enable_66_widgets: true,
                exit_after_secs: None
            }
        );
    }
}
