use anyhow::{bail, Result};

use crate::scanner::{
    scan_workspace, WorkspaceScanReport, MODULE_HARD_LIMIT_LOC, MODULE_SOFT_WARN_LOC,
};
use crate::workspace::{run_cargo, run_rustfmt_check, WorkspacePaths};

/// Crates written or refactored for v9.0 Pure Native that must remain 100% `cargo fmt` clean.
const V9_FMT_CRATES: &[&str] = &[
    "aurora-design",
    "aurora-render",
    "aurora-ui",
    "aurora-widgets",
    "aurora-settings",
    "aurora-app",
    "aurora-xtask",
];

/// New v9.0 modules added inside legacy v8 crates (checked without reformatting untouched legacy files).
const V9_LEGACY_CRATE_FMT_FILES: &[&str] = &[
    "aurora-core/src/spring.rs",
    "aurora-storage/src/glass_guard.rs",
    "aurora-storage/src/backup_sanitize.rs",
    "aurora-win32/src/demand.rs",
];

#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    pub scan_only: bool,
    pub skip_tests: bool,
    pub fmt_all: bool,
}

pub fn run_check(paths: &WorkspacePaths, opts: &CheckOptions) -> Result<()> {
    let manifest = paths.manifest_path.to_string_lossy().to_string();

    if !opts.scan_only {
        if opts.fmt_all {
            println!("[xtask check] 1/4 Formatting check (cargo fmt --all -- --check)...");
            run_cargo(
                paths,
                &[
                    "fmt",
                    "--manifest-path",
                    &manifest,
                    "--all",
                    "--",
                    "--check",
                ],
                &[],
            )?;
        } else {
            println!(
                "[xtask check] 1/4 Formatting check (v9.0 crates + new v9.0 modules; pass --fmt-all for legacy v8 files)..."
            );
            let mut fmt_args = vec!["fmt", "--manifest-path", &manifest];
            for pkg in V9_FMT_CRATES {
                fmt_args.push("-p");
                fmt_args.push(pkg);
            }
            fmt_args.push("--");
            fmt_args.push("--check");
            run_cargo(paths, &fmt_args, &[])?;

            let extra_files: Vec<_> = V9_LEGACY_CRATE_FMT_FILES
                .iter()
                .map(|rel| paths.crates_dir.join(rel))
                .filter(|p| p.is_file())
                .collect();
            if !extra_files.is_empty() {
                run_rustfmt_check(paths, &extra_files)?;
            }
        }

        println!(
            "[xtask check] 2/4 Clippy lint gate (--workspace --all-targets -- -D warnings)..."
        );
        run_cargo(
            paths,
            &[
                "clippy",
                "--manifest-path",
                &manifest,
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            &[],
        )?;

        if !opts.skip_tests {
            println!("[xtask check] 3/4 Workspace tests (cargo test --workspace)...");
            run_cargo(
                paths,
                &["test", "--manifest-path", &manifest, "--workspace"],
                &[],
            )?;
        } else {
            println!("[xtask check] 3/4 Workspace tests skipped (--skip-tests).");
        }
    }

    println!("[xtask check] 4/4 Native Rust LOC-budget & zero-panic scanner...");
    let report = scan_workspace(&paths.crates_dir)?;
    print_scan_report(&report);

    if report.has_failures() {
        bail!(
            "Workspace policy scan failed: {} LOC violation(s), {} production panic violation(s).",
            report.hard_loc_violations.len(),
            report.panic_violations.len()
        );
    }

    println!("[xtask check] ALL GATES PASSED.");
    Ok(())
}

fn print_scan_report(report: &WorkspaceScanReport) {
    println!(
        "[xtask scan] Inspected {} Rust source files (soft warn > {} LOC, hard limit > {} LOC).",
        report.total_files, MODULE_SOFT_WARN_LOC, MODULE_HARD_LIMIT_LOC
    );

    if !report.legacy_monoliths.is_empty() {
        println!(
            "[xtask scan] Tracked v8.4.9 legacy files over {} LOC ({} total):",
            MODULE_HARD_LIMIT_LOC,
            report.legacy_monoliths.len()
        );
        for item in &report.legacy_monoliths {
            let tag = if item.is_primary_monolith {
                "PRIMARY MONOLITH"
            } else {
                "legacy-v8"
            };
            println!(
                "  [INFO:{tag}] {:>5} prod LOC ({:>5} total)  {}",
                item.prod_loc, item.total_loc, item.rel_path
            );
        }
    }

    if !report.soft_loc_warnings.is_empty() {
        println!(
            "[xtask scan] Soft LOC warnings (non-legacy files in {}..={} LOC):",
            MODULE_SOFT_WARN_LOC + 1,
            MODULE_HARD_LIMIT_LOC
        );
        for item in &report.soft_loc_warnings {
            println!(
                "  [WARN:LOC] {:>5} prod LOC ({:>5} total)  {}",
                item.prod_loc, item.total_loc, item.rel_path
            );
        }
    }

    if !report.hard_loc_violations.is_empty() {
        eprintln!(
            "[xtask scan] FAIL: Non-legacy production files exceeding {} LOC:",
            MODULE_HARD_LIMIT_LOC
        );
        for item in &report.hard_loc_violations {
            eprintln!(
                "  [FAIL:LOC] {:>5} prod LOC ({:>5} total)  {}",
                item.prod_loc, item.total_loc, item.rel_path
            );
        }
    }

    if !report.panic_violations.is_empty() {
        eprintln!("[xtask scan] FAIL: Forbidden panic constructs in production code:");
        for v in &report.panic_violations {
            eprintln!(
                "  [FAIL:PANIC] {}:{} [{}] {}",
                v.rel_path, v.line, v.pattern, v.snippet
            );
        }
    }
}
