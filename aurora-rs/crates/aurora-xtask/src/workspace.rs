use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{bail, Context, Result};
use serde::Serialize;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Resolved paths for the Project Aurora repository and Rust workspace.
#[derive(Debug, Clone)]
pub struct WorkspacePaths {
    pub repo_root: PathBuf,
    pub manifest_path: PathBuf,
    pub crates_dir: PathBuf,
    pub reports_dir: PathBuf,
}

impl WorkspacePaths {
    /// Discovers `aurora-rs/Cargo.toml` by walking upward from the current working
    /// directory and falling back to compile-time `CARGO_MANIFEST_DIR`.
    pub fn discover() -> Result<Self> {
        let mut candidates = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd);
        }
        candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));

        for start in candidates {
            for ancestor in start.ancestors() {
                let direct = ancestor.join("aurora-rs").join("Cargo.toml");
                if direct.is_file() {
                    return Ok(Self::from_repo_root(ancestor.to_path_buf()));
                }
                let crates_sibling = ancestor.join("crates").join("aurora-xtask");
                if ancestor.join("Cargo.toml").is_file() && crates_sibling.is_dir() {
                    if let Some(repo_root) = ancestor.parent() {
                        return Ok(Self::from_repo_root(repo_root.to_path_buf()));
                    }
                }
            }
        }

        bail!("Could not locate Project Aurora workspace (`aurora-rs/Cargo.toml`).")
    }

    pub fn from_repo_root(repo_root: PathBuf) -> Self {
        let workspace_dir = repo_root.join("aurora-rs");
        Self {
            manifest_path: workspace_dir.join("Cargo.toml"),
            crates_dir: workspace_dir.join("crates"),
            reports_dir: repo_root.join(".reports"),
            repo_root,
        }
    }
}

/// Resolves the `cargo` executable cleanly even in shells where `%USERPROFILE%\.cargo\bin`
/// is not pre-populated in `PATH`.
pub fn resolve_cargo_binary() -> PathBuf {
    if let Some(env_cargo) = std::env::var_os("CARGO") {
        let path = PathBuf::from(env_cargo);
        if path.is_file() {
            return path;
        }
    }
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        let fallback = PathBuf::from(user_profile)
            .join(".cargo")
            .join("bin")
            .join("cargo.exe");
        if fallback.is_file() {
            return fallback;
        }
    }
    PathBuf::from("cargo")
}

/// Resolves the `rustfmt` executable cleanly alongside `cargo`.
pub fn resolve_rustfmt_binary() -> PathBuf {
    if let Some(env_fmt) = std::env::var_os("RUSTFMT") {
        let path = PathBuf::from(env_fmt);
        if path.is_file() {
            return path;
        }
    }
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        let fallback = PathBuf::from(user_profile)
            .join(".cargo")
            .join("bin")
            .join("rustfmt.exe");
        if fallback.is_file() {
            return fallback;
        }
    }
    PathBuf::from("rustfmt")
}

/// Runs `rustfmt --edition 2021 --check` on an explicit list of source files.
pub fn run_rustfmt_check(paths: &WorkspacePaths, files: &[PathBuf]) -> Result<()> {
    let rustfmt_bin = resolve_rustfmt_binary();
    let mut cmd = Command::new(&rustfmt_bin);
    cmd.current_dir(&paths.repo_root)
        .args(["--edition", "2021", "--check"])
        .args(files)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    let status = cmd
        .status()
        .with_context(|| format!("Failed to invoke rustfmt at {}", rustfmt_bin.display()))?;
    if !status.success() {
        bail!("rustfmt --check failed (exit {:?})", status.code());
    }
    Ok(())
}

/// Runs a `cargo` command with inherited stdio and returns an error on non-zero exit.
pub fn run_cargo(paths: &WorkspacePaths, args: &[&str], extra_env: &[(&str, &str)]) -> Result<()> {
    let cargo_bin = resolve_cargo_binary();
    println!("[xtask] > cargo {}", args.join(" "));

    let mut cmd = Command::new(&cargo_bin);
    cmd.current_dir(&paths.repo_root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }

    let status = cmd
        .status()
        .with_context(|| format!("Failed to invoke cargo at {}", cargo_bin.display()))?;
    if !status.success() {
        bail!(
            "Command failed (exit {:?}): cargo {}",
            status.code(),
            args.join(" ")
        );
    }
    Ok(())
}

/// Runs a `cargo` command and captures UTF-8 stdout.
pub fn run_cargo_capture(paths: &WorkspacePaths, args: &[&str]) -> Result<String> {
    let cargo_bin = resolve_cargo_binary();
    let output = Command::new(&cargo_bin)
        .current_dir(&paths.repo_root)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("Failed to invoke cargo at {}", cargo_bin.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "Command failed (exit {:?}): cargo {}\n{}",
            output.status.code(),
            args.join(" "),
            stderr.trim()
        );
    }
    String::from_utf8(output.stdout).context("cargo stdout was not valid UTF-8")
}

/// Atomically writes pretty-printed JSON via unique `.tmp` + `sync_all` + rename.
pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory {}", parent.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(value).context("Failed to serialize JSON output")?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("report.json");
    let tmp_name = format!("{file_name}.{pid}.{seq}.tmp");
    let tmp_path = match path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => parent.join(tmp_name),
        None => PathBuf::from(tmp_name),
    };

    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        std::io::Write::write_all(&mut f, &bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err)
            .with_context(|| format!("Failed writing temp file {}", tmp_path.display()));
    }

    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("Failed renaming report to {}", path.display()));
    }
    Ok(())
}
