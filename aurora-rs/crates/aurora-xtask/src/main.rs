mod bench;
mod check;
mod golden;
mod scanner;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{bail, Result};

use crate::bench::{run_bench, BenchOptions};
use crate::check::{run_check, CheckOptions};
use crate::golden::{run_golden, GoldenOptions};
use crate::workspace::WorkspacePaths;

fn main() -> ExitCode {
    match dispatch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[xtask] ERROR: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(subcmd) = args.first().map(String::as_str) else {
        print_usage();
        return Ok(());
    };

    if matches!(subcmd, "-h" | "--help" | "help") {
        print_usage();
        return Ok(());
    }

    let paths = WorkspacePaths::discover()?;
    let rest = &args[1..];

    match subcmd {
        "check" => {
            let opts = parse_check_opts(rest)?;
            run_check(&paths, &opts)
        }
        "bench" => {
            let opts = parse_bench_opts(rest)?;
            run_bench(&paths, &opts)
        }
        "golden" => {
            let opts = parse_golden_opts(rest)?;
            run_golden(&paths, &opts)
        }
        other => {
            print_usage();
            bail!("Unknown xtask subcommand: `{other}`")
        }
    }
}

fn parse_check_opts(args: &[String]) -> Result<CheckOptions> {
    let mut opts = CheckOptions::default();
    for arg in args {
        match arg.as_str() {
            "--scan-only" => opts.scan_only = true,
            "--skip-tests" => opts.skip_tests = true,
            "--fmt-all" => opts.fmt_all = true,
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            other => bail!("Unknown option for `check`: `{other}`"),
        }
    }
    Ok(opts)
}

fn parse_bench_opts(args: &[String]) -> Result<BenchOptions> {
    let mut opts = BenchOptions::default();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--pid" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--pid requires a numeric PID"))?;
                opts.pid = Some(raw.parse::<u32>()?);
            }
            "--launch" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--launch requires an executable path"))?;
                opts.launch_exe = Some(PathBuf::from(raw));
            }
            "--arg" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--arg requires a child argument value"))?;
                opts.launch_args.push(raw.clone());
            }
            "--" => {
                opts.launch_args.extend(args[i + 1..].iter().cloned());
                break;
            }
            "--duration-secs" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--duration-secs requires a value"))?;
                opts.duration_secs = raw.parse::<u64>()?;
            }
            "--settle-secs" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--settle-secs requires a value"))?;
                opts.settle_secs = raw.parse::<u64>()?;
            }
            "--first-frame-timeout-ms" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--first-frame-timeout-ms requires a value"))?;
                opts.first_frame_timeout_ms = raw.parse::<u64>()?;
            }
            "--out" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--out requires an output file path"))?;
                opts.out_path = Some(PathBuf::from(raw));
            }
            "--terminate" => opts.terminate_after = true,
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            other => bail!("Unknown option for `bench`: `{other}`"),
        }
        i += 1;
    }
    Ok(opts)
}

fn parse_golden_opts(args: &[String]) -> Result<GoldenOptions> {
    let mut opts = GoldenOptions::default();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--out requires a directory path"))?;
                opts.out_dir = Some(PathBuf::from(raw));
            }
            "--filter" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--filter requires a test filter"))?;
                opts.filter = raw.clone();
            }
            "-p" | "--package" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| anyhow::anyhow!("--package requires a crate name"))?;
                opts.packages.push(raw.clone());
            }
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            other => bail!("Unknown option for `golden`: `{other}`"),
        }
        i += 1;
    }
    Ok(opts)
}

fn print_usage() {
    println!(
        "Project Aurora Workspace Automation (aurora-xtask)\n\n\
         USAGE:\n\
           cargo run --manifest-path .\\aurora-rs\\Cargo.toml -p aurora-xtask -- <SUBCOMMAND> [OPTIONS]\n\n\
         SUBCOMMANDS:\n\
           check   [--scan-only] [--skip-tests] [--fmt-all]\n\
                   Run fmt, clippy (-D warnings), workspace tests, and native LOC/zero-panic scan.\n\
           bench   [--pid <PID> | --launch <EXE>] [--arg <VAL>...] [--duration-secs <N>] [--settle-secs <N>]\n\
                   [--first-frame-timeout-ms <MS>] [--terminate] [--out <JSON>] [-- <CHILD_ARGS...>]\n\
                   Measure real Win11 WorkingSet/PrivateUsage, idle CPU %, handle count, WebView2 procs,\n\
                   and launch-to-first-frame timing into .reports/bench-latest.json.\n\
           golden  [--out <DIR>] [--filter <PATTERN>] [-p|--package <CRATE>...]\n\
                   Run Pure Native GPU golden showcases across aurora-render/ui/widgets/settings and verify PNGs."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bench_opts_supports_arg_and_passthrough_args() {
        let raw: Vec<String> = [
            "--launch",
            "aurora.exe",
            "--arg",
            "--bench-mode",
            "--duration-secs",
            "10",
            "--terminate",
            "--",
            "--bench-66-widgets",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        let parsed = parse_bench_opts(&raw);
        assert!(parsed.is_ok());
        if let Ok(opts) = parsed {
            assert_eq!(opts.duration_secs, 10);
            assert!(opts.terminate_after);
            assert_eq!(
                opts.launch_args,
                vec!["--bench-mode".to_string(), "--bench-66-widgets".to_string()]
            );
        }
    }
}
