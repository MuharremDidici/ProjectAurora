#![windows_subsystem = "windows"]
#![recursion_limit = "512"]
// AGENTS.md §2.1 exempts `#[cfg(test)]` code from unwrap/expect/panic lints;
// production code remains strictly denied via `[workspace.lints]`.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

//! **Project Aurora v9.0 Pure Native** (`aurora.exe`) — Lean binary entrypoint.
//!
//! 100% Pure Native Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT
//! Composition desktop shell with **zero WebView2** and **zero Chromium processes**.

mod commands;
mod shell;
mod state;
mod watchdog;
mod workers;

use aurora_core::AURORA_VERSION;
use aurora_storage::PrivacySafeLogger;
use aurora_win32::{enable_per_monitor_dpi_v2, restore_taskbar_standalone};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

use crate::watchdog::{
    parse_cli_args, run_restore_taskbar, run_watchdog, CliMode, SingleInstanceGuard,
};

struct MainComGuard;

impl MainComGuard {
    fn init_sta() -> Self {
        // SAFETY: Initializes COM STA on the main UI thread; paired with `CoUninitialize` in `Drop`.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        Self
    }
}

impl Drop for MainComGuard {
    fn drop(&mut self) {
        // SAFETY: Uninitializes COM STA acquired on the main UI thread in `init_sta`.
        unsafe {
            CoUninitialize();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match parse_cli_args(&args) {
        CliMode::RestoreTaskbar => {
            run_restore_taskbar();
        }
        CliMode::Quit => {
            crate::watchdog::run_graceful_quit();
        }
        CliMode::WatchdogPid(pid) => {
            run_watchdog(pid);
        }
        CliMode::Studio { initial_section } => {
            enable_per_monitor_dpi_v2();
            let _com = MainComGuard::init_sta();
            if let Err(e) = commands::system_cmds::run_studio_mode(initial_section) {
                let logger = PrivacySafeLogger::new(None);
                logger.error(
                    "STUDIO",
                    "FATAL",
                    &format!("Aurora Studio v{AURORA_VERSION}: {e}"),
                );
                std::process::exit(1);
            }
        }
        CliMode::SmokeTest => {
            enable_per_monitor_dpi_v2();
            let _com = MainComGuard::init_sta();
            if let Err(e) = shell::bench_mode::run_smoke_test() {
                eprintln!("aurora --smoke-test failed: {e:#}");
                std::process::exit(1);
            }
        }
        CliMode::BenchMode {
            enable_66_widgets,
            exit_after_secs,
        } => {
            enable_per_monitor_dpi_v2();
            let _com = MainComGuard::init_sta();
            if let Err(e) = shell::bench_mode::run_bench_mode(enable_66_widgets, exit_after_secs) {
                eprintln!("aurora --bench-mode failed: {e:#}");
                std::process::exit(1);
            }
        }
        CliMode::SafeMode { smoke_exit_secs } => {
            run_guarded_shell(true, smoke_exit_secs);
        }
        CliMode::Normal { smoke_exit_secs } => {
            run_guarded_shell(false, smoke_exit_secs);
        }
    }
}

fn run_guarded_shell(force_safe_mode: bool, smoke_exit_secs: Option<u64>) {
    let Some(_instance_guard) = SingleInstanceGuard::try_acquire() else {
        return;
    };
    enable_per_monitor_dpi_v2();
    let _com = MainComGuard::init_sta();

    if let Err(e) = shell::host::run_shell_host(force_safe_mode, smoke_exit_secs) {
        let logger = PrivacySafeLogger::new(None);
        logger.error(
            "APP",
            "FATAL",
            &format!("Aurora v{AURORA_VERSION} exit: {e}"),
        );
        restore_taskbar_standalone();
    }
}
