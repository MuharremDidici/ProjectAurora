use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::workspace::{run_cargo, run_cargo_capture, WorkspacePaths};

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

const DEFAULT_GOLDEN_PACKAGES: &[&str] = &[
    "aurora-render",
    "aurora-ui",
    "aurora-widgets",
    "aurora-settings",
];

#[derive(Debug, Clone)]
pub struct GoldenOptions {
    pub out_dir: Option<PathBuf>,
    pub filter: String,
    pub packages: Vec<String>,
}

impl Default for GoldenOptions {
    fn default() -> Self {
        Self {
            out_dir: None,
            filter: "golden".to_string(),
            packages: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldenArtifact {
    pub path: PathBuf,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Deserialize)]
struct CargoMetadata {
    packages: Vec<MetadataPackage>,
}

#[derive(Deserialize)]
struct MetadataPackage {
    name: String,
    targets: Vec<MetadataTarget>,
}

#[derive(Deserialize)]
struct MetadataTarget {
    name: String,
    kind: Vec<String>,
}

enum GoldenRunner {
    Bin(String),
    Example(String),
    IntegrationTests(Vec<String>),
    TestFilter(String),
}

pub fn run_golden(paths: &WorkspacePaths, opts: &GoldenOptions) -> Result<()> {
    let out_dir = opts
        .out_dir
        .clone()
        .unwrap_or_else(|| paths.reports_dir.join("golden"));
    std::fs::create_dir_all(&out_dir)
        .with_context(|| format!("Failed creating golden output dir {}", out_dir.display()))?;

    let manifest = paths.manifest_path.to_string_lossy().to_string();
    let out_dir_str = out_dir.to_string_lossy().to_string();
    let meta = load_workspace_metadata(paths, &manifest);

    let packages: Vec<String> = if opts.packages.is_empty() {
        DEFAULT_GOLDEN_PACKAGES
            .iter()
            .map(|p| (*p).to_string())
            .collect()
    } else {
        opts.packages.clone()
    };

    for pkg_name in &packages {
        let runner = discover_golden_runner(meta.as_ref(), pkg_name, &opts.filter);
        match runner {
            GoldenRunner::Bin(bin_name) => {
                println!("[xtask golden] Running {pkg_name} binary `{bin_name}` -> {out_dir_str}");
                run_cargo(
                    paths,
                    &[
                        "run",
                        "--manifest-path",
                        &manifest,
                        "-p",
                        pkg_name,
                        "--bin",
                        &bin_name,
                    ],
                    &[("AURORA_GOLDEN_DIR", &out_dir_str)],
                )?;
            }
            GoldenRunner::Example(example_name) => {
                println!(
                    "[xtask golden] Running {pkg_name} example `{example_name}` -> {out_dir_str}"
                );
                run_cargo(
                    paths,
                    &[
                        "run",
                        "--manifest-path",
                        &manifest,
                        "-p",
                        pkg_name,
                        "--example",
                        &example_name,
                    ],
                    &[("AURORA_GOLDEN_DIR", &out_dir_str)],
                )?;
            }
            GoldenRunner::IntegrationTests(targets) => {
                for target in targets {
                    println!(
                        "[xtask golden] Running {pkg_name} integration test `{target}` -> {out_dir_str}"
                    );
                    run_cargo(
                        paths,
                        &[
                            "test",
                            "--manifest-path",
                            &manifest,
                            "-p",
                            pkg_name,
                            "--test",
                            &target,
                            "--",
                            "--nocapture",
                        ],
                        &[("AURORA_GOLDEN_DIR", &out_dir_str)],
                    )?;
                }
            }
            GoldenRunner::TestFilter(filter) => {
                println!(
                    "[xtask golden] Running {pkg_name} golden tests (`{filter}`) -> {out_dir_str}"
                );
                run_cargo(
                    paths,
                    &[
                        "test",
                        "--manifest-path",
                        &manifest,
                        "-p",
                        pkg_name,
                        &filter,
                        "--",
                        "--nocapture",
                    ],
                    &[("AURORA_GOLDEN_DIR", &out_dir_str)],
                )?;
            }
        }
    }

    let artifacts = collect_and_verify_pngs(&out_dir)?;
    if artifacts.is_empty() {
        bail!(
            "No PNG artifacts found in {} after running golden showcases.",
            out_dir.display()
        );
    }

    println!(
        "[xtask golden] Verified {} golden PNG artifact(s) in {}:",
        artifacts.len(),
        out_dir.display()
    );
    for art in &artifacts {
        println!(
            "  {}  ({}x{}, {} bytes)",
            art.path.display(),
            art.width,
            art.height,
            art.bytes
        );
    }
    Ok(())
}

fn load_workspace_metadata(paths: &WorkspacePaths, manifest: &str) -> Option<CargoMetadata> {
    let raw = run_cargo_capture(
        paths,
        &[
            "metadata",
            "--manifest-path",
            manifest,
            "--no-deps",
            "--format-version",
            "1",
        ],
    )
    .ok()?;
    serde_json::from_str::<CargoMetadata>(&raw).ok()
}

fn discover_golden_runner(
    meta: Option<&CargoMetadata>,
    pkg_name: &str,
    filter: &str,
) -> GoldenRunner {
    let Some(pkg) = meta.and_then(|m| m.packages.iter().find(|p| p.name == pkg_name)) else {
        return GoldenRunner::TestFilter(filter.to_string());
    };

    let mut integration_tests = Vec::new();
    for target in &pkg.targets {
        let lower = target.name.to_ascii_lowercase();
        if lower.contains("golden") {
            if target.kind.iter().any(|k| k == "bin") {
                return GoldenRunner::Bin(target.name.clone());
            }
            if target.kind.iter().any(|k| k == "example") {
                return GoldenRunner::Example(target.name.clone());
            }
            if target.kind.iter().any(|k| k == "test") {
                integration_tests.push(target.name.clone());
            }
        }
    }
    if !integration_tests.is_empty() {
        return GoldenRunner::IntegrationTests(integration_tests);
    }
    GoldenRunner::TestFilter(filter.to_string())
}

pub fn collect_and_verify_pngs(dir: &Path) -> Result<Vec<GoldenArtifact>> {
    let mut paths = Vec::new();
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("Failed reading golden directory {}", dir.display()))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        {
            paths.push(p);
        }
    }
    paths.sort();

    let mut verified = Vec::with_capacity(paths.len());
    for p in paths {
        let bytes = std::fs::read(&p)
            .with_context(|| format!("Failed reading PNG artifact {}", p.display()))?;
        let (width, height) = parse_png_dimensions(&bytes)
            .with_context(|| format!("Invalid PNG artifact {}", p.display()))?;
        verified.push(GoldenArtifact {
            path: p,
            bytes: bytes.len() as u64,
            width,
            height,
        });
    }
    Ok(verified)
}

pub fn parse_png_dimensions(bytes: &[u8]) -> Result<(u32, u32)> {
    if bytes.len() < 24 || bytes[..8] != PNG_MAGIC {
        bail!("Missing PNG signature");
    }
    if &bytes[12..16] != b"IHDR" {
        bail!("Missing PNG IHDR chunk");
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        bail!("PNG has zero dimension ({width}x{height})");
    }
    Ok((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_png_dimensions_validates_signature_and_ihdr() {
        let mut fake_png = Vec::new();
        fake_png.extend_from_slice(&PNG_MAGIC);
        fake_png.extend_from_slice(&13u32.to_be_bytes());
        fake_png.extend_from_slice(b"IHDR");
        fake_png.extend_from_slice(&1280u32.to_be_bytes());
        fake_png.extend_from_slice(&240u32.to_be_bytes());

        let dims = parse_png_dimensions(&fake_png);
        assert!(dims.is_ok());
        assert_eq!(dims.ok(), Some((1280, 240)));

        assert!(parse_png_dimensions(b"not a png").is_err());
    }
}
