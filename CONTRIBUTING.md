# Contributing to Project Aurora

Thank you for your interest in contributing to **Project Aurora** — a high-craft, Zero-UAC, Rust-native desktop shell, Dynamic Island, and desktop widget engine for Windows 11.

Before opening a pull request, please review our [Code of Conduct](CODE_OF_CONDUCT.md) and our engineering charter in [AGENTS.md](AGENTS.md).

---

## 1. Prerequisites (Windows 11 x64)

- **Operating System:** Windows 11 x64 (22H2 or newer recommended for full DirectComposition, WinRT, and Shell integration testing).
- **Rust Toolchain:** Rust `stable` (`x86_64-pc-windows-msvc`) with `rustfmt` and `clippy` components — automatically pinned via [aurora-rs/rust-toolchain.toml](aurora-rs/rust-toolchain.toml).
- **Build Tools:** Visual Studio 2022 Build Tools with the **Desktop development with C++** workload and Windows 11 SDK (required for MSVC linking and `winresource` manifest embedding).
- **Current `v8.4.9` Runtime Requirement:** Microsoft Edge WebView2 Runtime (preinstalled on Windows 11) is required while running the `v8.4.9` hybrid shell. *Target `v9.0 Pure Native` removes the WebView2 runtime dependency completely — see [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md).*

> **Toolchain Note:** Always prefer `x86_64-pc-windows-msvc` over MinGW GNU. MSVC builds embed the full `PerMonitorV2` + `asInvoker` manifest via [aurora-rs/crates/aurora-app/build.rs](aurora-rs/crates/aurora-app/build.rs) and ship zero external DLLs.

---

## 2. Repository & Workspace Layout

### Current Workspace (`v8.4.9` — 6 Crates in `aurora-rs/`)
```text
aurora-rs/
├── crates/aurora-core/      # Pure domain models, 14 WCAG AA+/AAA themes (+ aliases), 21 shell styles, 8 island styles, 19 desktop & 16 dock widgets, WorkArea physics, OmniSearch calc/AST/DST, springs
├── crates/aurora-storage/   # Atomic JSON, WAL SQLite (aurora.db, clipboard_vault.db), PrivacySafeLogger, StartupCrashSentinel, HTTPS+SHA-256+Authenticode updater
├── crates/aurora-render/    # Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WIC engine
├── crates/aurora-win32/     # AppBar, Shell_TrayWnd WM_COPYDATA proxy, CoreAudio, PrivacyWatcher, BrightnessController, GSMTC, Bluetooth, Jump Lists, DPAPI AI quota, Teams presence, LAN QR AirDrop
├── crates/aurora-app/       # Host binary (aurora.exe), watchdog, shared WebView2 host (v8.4.9) & embedded UI assets
└── crates/aurora-setup/     # ~3.7 MB zstd-19 Zero-UAC single-file installer & uninstaller
```

### Target Modular Workspace (`v9.0 Pure Native` — Planned)
As outlined in [ARCHITECTURE.md](ARCHITECTURE.md), [ROADMAP.md](ROADMAP.md), and [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md), `v9.0` expands cleanly into focused crates (`aurora-core`, `aurora-design`, `aurora-storage`, `aurora-win32`, `aurora-render`, `aurora-ui`, `aurora-widgets`, `aurora-settings`, `aurora-app`, `aurora-setup`, `aurora-xtask`) while eliminating WebView2 and decomposing legacy monolith files (`bridge.rs`, `main.rs`, `ui/*.html`).

---

## 3. Building, Formatting, Linting & Testing

All Cargo commands run against `.\aurora-rs\Cargo.toml` from the repository root (PowerShell):

```powershell
# 1. Check formatting
cargo fmt --manifest-path .\aurora-rs\Cargo.toml --all -- --check

# 2. Strict Clippy (matches .github/workflows/release.yml CI gate)
cargo clippy --manifest-path .\aurora-rs\Cargo.toml --workspace --all-targets -- -D warnings

# 3. Full workspace unit & integration tests
cargo test --manifest-path .\aurora-rs\Cargo.toml --workspace -- --nocapture

# 4. Build release shell binary (aurora-rs/target/release/aurora.exe)
cargo build --manifest-path .\aurora-rs\Cargo.toml --release -p aurora-app
```

### Launching Safely During Development
Always test shell changes with Safe Mode first so the native Windows taskbar stays visible while inspecting behavior and logs:

```powershell
# Safe Mode (keeps Windows taskbar visible, disables WorkArea reservation)
.\Start-Aurora-SafeMode.cmd
# or directly:
.\aurora-rs\target\release\aurora.exe --safe-mode

# Normal launch (uses built release binary if installed binary is absent)
.\Start-Aurora.cmd

# Launch directly into Studio / Settings
.\Open-Aurora-Studio.cmd

# Automated smoke launch (exits cleanly after N seconds)
.\aurora-rs\target\release\aurora.exe --safe-mode --smoke-exit-after-seconds=10

# Emergency Windows taskbar restore (if a dev build crashes mid-test)
.\Restore-Windows-Taskbar.cmd
```

### Building the Single-File Installer (`dist/`)
```powershell
# Produces dist/Aurora-Kurulum-v<ver>-x64.exe, release-manifest.json, and shareable .zip
.\Build-Installer.ps1 -Version "8.4.9"
```
> Keep `dist/` untracked (it is listed in [.gitignore](.gitignore)). Release tags (`v*`) build and publish automatically via [.github/workflows/release.yml](.github/workflows/release.yml), which validates that the tag matches `version` in [aurora-rs/Cargo.toml](aurora-rs/Cargo.toml).

---

## 4. Architecture & Code Quality Standards

Contributions must uphold the core engineering rules in [AGENTS.md](AGENTS.md):

1. **Zero Panics in Production:** Do not use `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `dbg!()` outside `#[cfg(test)]`. `[profile.release]` uses `panic = "abort"`.
2. **Documented `unsafe` Only:** Every `unsafe` block (Win32, COM, WinRT, DXGI, Direct2D, DirectComposition) requires a concrete `// SAFETY:` comment and RAII handle cleanup.
3. **Anti-Monolith Discipline:** Keep Rust modules cohesive (target `<= 500` lines; avoid growing `bridge.rs` or `main.rs`). Do not introduce new HTML/CSS/JS UI surfaces during the `v9.0` native transition.
4. **Design System Compliance:** Follow [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) for tokens, WCAG AA+/AAA contrast (`pick_readable_ink`), concentric radii, tabular numerals, DPI scaling (`100%–250%`), and Turkish/Unicode correctness.
5. **Shell Safety:** Never require UAC elevation, never touch/inject `explorer.exe`, never use `AttachThreadInput`, and never regress AppBar fullscreen yield or Watchdog recovery.
6. **Privacy & Security:** Never log clipboard text, notification bodies, personal filenames, or API keys in `PrivacySafeLogger`. Never add telemetry or weaken updater/backup sanitization.

---

## 5. Visual & Runtime Verification Checklist (Windows 11)

For any PR touching rendering, layout, themes, widgets, AppBar, tray, or Win32 hooks, verify on a live Windows 11 session and include notes in your PR description:

- [ ] **DPI Scaling:** Checked at `100%` and at least one scaled DPI (`125%`, `150%`, or `200%`), including mixed-DPI multi-monitor setups if available.
- [ ] **Theme Parity:** Checked in at least one Dark theme and one Light theme (plus High Contrast if touching focus/ink tokens) with readable contrast and zero clipped labels.
- [ ] **Focus & Fullscreen:** Verified `Alt+Tab`, Turkish `AltGr` input, single-click outside dismissal of popups/flyouts, and fullscreen video/browser yield (`ABN_FULLSCREENAPP`).
- [ ] **Taskbar Recovery:** Verified clean shutdown restores the Windows taskbar, and `--safe-mode` + `--restore-taskbar` work cleanly.
- [ ] **Idle Resource Check:** Confirmed zero runaway CPU spikes or leaked GDI/User handles in Task Manager / Process Explorer after 60 seconds idle.
- [ ] **Logs Clean:** Inspected `%LOCALAPPDATA%\ProjectAurora\logs\aurora-YYYYMMDD.jsonl` for unexpected errors or warnings.

---

## 6. Pull Request & Commit Conventions

1. **Branch from `main`:** Use concise, descriptive branch names (e.g., `feat/render-acrylic-brush`, `fix/appbar-fullscreen-yield`, `refactor/split-tray-bridge`).
2. **Keep PRs focused:** One logical feature, bug fix, or refactor per PR. Large refactors should be split into reviewable, independently testable steps.
3. **Commit messages:** Use clear imperative English (e.g., `fix(win32): preserve AppBar slot during fullscreen transitions`). Do **not** include AI tool attribution lines or `Co-authored-by` bot trailers.
4. **PR Description:** Include:
   - What changed and why (link relevant issue or ADR).
   - How you tested it (`cargo clippy`, `cargo test`, Windows 11 runtime verification).
   - Before/after screenshots or short recordings for visual changes.
   - Measured before/after WorkingSet RAM or CPU numbers if claiming a performance improvement.
5. **Licensing:** By submitting a contribution, you agree that your work will be licensed under the project's **MIT License** (as declared in [aurora-rs/Cargo.toml](aurora-rs/Cargo.toml)).

---

## 7. Helpful Reference Documents

- [AGENTS.md](AGENTS.md) — Engineering & Multi-Agent Charter
- [ARCHITECTURE.md](ARCHITECTURE.md) — Current (`v8.4.9`) & Target (`v9.0 Pure Native`) Architecture
- [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) — Aurora Crystal v9 Design System
- [ROADMAP.md](ROADMAP.md) — Phased `v9.0` Execution Roadmap
- [SECURITY.md](SECURITY.md) — Security Model & Vulnerability Reporting
- [PRIVACY.md](PRIVACY.md) — Privacy Guarantees & Network Inventory
- [SUPPORT.md](SUPPORT.md) — Troubleshooting & Taskbar Recovery
- [ADR-013](docs/ADR/ADR-013-Pure-Rust-Hybrid-Shell-Evolution.md) · [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md)
- [Turkish Packaging & Code Signing Guide](docs/Kod-Imzalama-ve-Dagitim.md) · [Turkish One-Click Install Guide](docs/Product/Tek_Tik_Kurulum_ve_Dagitim_Kilavuzu.md)
