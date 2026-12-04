use std::path::{Path, PathBuf};

fn candidate_target_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "release".into());
    if let Some(target_dir) = std::env::var_os("CARGO_TARGET_DIR") {
        let tb = PathBuf::from(target_dir);
        dirs.push(tb.join(&profile));
        if profile != "release" {
            dirs.push(tb.join("release"));
        }
    }
    if let Ok(out_dir) = std::env::var("OUT_DIR") {
        if let Some(profile_dir) = Path::new(&out_dir).ancestors().nth(3) {
            dirs.push(profile_dir.to_path_buf());
        }
    }
    dirs.push(PathBuf::from("../../target/release"));
    dirs
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../../../assets/aurora.ico");
    println!("cargo:rerun-if-env-changed=AURORA_PAYLOAD_BIN");
    println!("cargo:rerun-if-env-changed=AURORA_WEBVIEW2_LOADER_DLL");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");

    let Ok(out_dir_var) = std::env::var("OUT_DIR") else {
        println!("cargo:warning=OUT_DIR not set; skipping aurora-setup build script");
        return Ok(());
    };
    let out_dir = PathBuf::from(out_dir_var);
    let out_zst = out_dir.join("aurora.exe.zst");
    let out_dll_zst = out_dir.join("WebView2Loader.dll.zst");
    let target_dirs = candidate_target_dirs();

    let payload_path = std::env::var_os("AURORA_PAYLOAD_BIN")
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| {
            target_dirs
                .iter()
                .map(|d| d.join("aurora.exe"))
                .find(|p| p.exists())
        });

    if let Some(bin_path) = payload_path {
        println!("cargo:rerun-if-changed={}", bin_path.display());
        let raw = std::fs::read(&bin_path)
            .map_err(|e| format!("failed to read aurora.exe payload {}: {e}", bin_path.display()))?;
        let compressed = zstd::bulk::compress(&raw, 19)
            .map_err(|e| format!("zstd compress failed for {}: {e}", bin_path.display()))?;
        std::fs::write(&out_zst, compressed)
            .map_err(|e| format!("failed to write {}: {e}", out_zst.display()))?;
        println!("cargo:rustc-cfg=has_embedded_payload");
    } else {
        std::fs::write(&out_zst, []).map_err(|e| {
            format!("failed to write empty payload placeholder {}: {e}", out_zst.display())
        })?;
    }

    let is_msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let dll_path = if !is_msvc {
        std::env::var_os("AURORA_WEBVIEW2_LOADER_DLL")
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .or_else(|| {
                target_dirs
                    .iter()
                    .map(|d| d.join("WebView2Loader.dll"))
                    .find(|p| p.exists())
            })
    } else {
        None
    };

    if let Some(dll) = dll_path {
        println!("cargo:rerun-if-changed={}", dll.display());
        let raw = std::fs::read(&dll)
            .map_err(|e| format!("failed to read WebView2Loader.dll {}: {e}", dll.display()))?;
        let compressed = zstd::bulk::compress(&raw, 19)
            .map_err(|e| format!("zstd compress dll failed for {}: {e}", dll.display()))?;
        std::fs::write(&out_dll_zst, compressed)
            .map_err(|e| format!("failed to write {}: {e}", out_dll_zst.display()))?;
    } else {
        std::fs::write(&out_dll_zst, []).map_err(|e| {
            format!(
                "failed to write empty WebView2Loader.dll placeholder {}: {e}",
                out_dll_zst.display()
            )
        })?;
    }

    println!("cargo:rustc-check-cfg=cfg(has_embedded_payload)");

    let pkg_ver = env!("CARGO_PKG_VERSION");
    let win_ver = {
        let parts: Vec<&str> = pkg_ver.split('.').collect();
        match parts.len() {
            1 => format!("{pkg_ver}.0.0.0"),
            2 => format!("{pkg_ver}.0.0"),
            3 => format!("{pkg_ver}.0"),
            _ => pkg_ver.to_string(),
        }
    };
    let desc = format!("Project Aurora v{pkg_ver} Kurulum Sihirbazı (Sıfır UAC)");

    println!("cargo:rerun-if-changed=../../Cargo.toml");
    let mut res = winresource::WindowsResource::new();
    let ico = Path::new("../../../assets/aurora.ico");
    if ico.exists() {
        if let Some(ico_str) = ico.to_str() {
            res.set_icon(ico_str);
        }
    }
    res.set("ProductName", "Project Aurora Kurulum");
    res.set("FileDescription", &desc);
    res.set("CompanyName", "Muharrem Didici");
    res.set("ProductVersion", &win_ver);
    res.set("FileVersion", &win_ver);
    // MinGW GCC links `default-manifest.o` unconditionally, so embedding a second RT_MANIFEST
    // via `winresource` on `gnu` triggers `.rsrc merge failure: multiple non-default manifests`.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        let manifest_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="{win_ver}" processorArchitecture="amd64" name="ProjectAurora.Setup" type="win32"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#
        );
        res.set_manifest(&manifest_xml);
    }
    if let Err(e) = res.compile() {
        println!("cargo:warning=winresource compile skipped: {e}");
    }
    Ok(())
}
