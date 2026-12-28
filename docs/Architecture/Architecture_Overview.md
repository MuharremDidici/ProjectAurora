# Project Aurora — Architecture Overview

> **Canonical Documentation Notice:** The full, authoritative system architecture, visual design language, and `v9.0 Pure Native` migration plan live at the repository root. Use this overview as a quick index into the primary engineering specifications:
>
> - **[ARCHITECTURE.md](../../ARCHITECTURE.md)** — Definitive Current (`v8.4.9`) vs. Target (`v9.0 Pure Native`) system architecture, monolith decomposition, GPU rendering pipeline, event-driven workers, recovery model, and performance budgets.
> - **[DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md)** — *Aurora Crystal v9* visual language: Zero-Clutter Charter, 4-layer token cascade, WCAG AA+/AAA contrast math, WinRT Composition optical materials, DirectWrite typography (`tnum`), concentric radii, closed-form springs, baked GPU Icon Looks, and UIA/MSAA contract.
> - **[ROADMAP.md](../../ROADMAP.md)** — Five-milestone strangler-fig execution plan from `v8.4.9` to `v9.0.0` GA.
> - **[ADR-013](../ADR/ADR-013-Pure-Rust-Hybrid-Shell-Evolution.md)** — Historical `.NET 10` -> 6-crate Pure Rust + Shared WebView2 transition (`v3.0` -> `v8.4.9`).
> - **[ADR-014](../ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md)** — Binding architecture decision replacing WebView2 with 100% Pure Native Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT Composition (`v9.0`).

---

## 1. Workspace Topology: Current (`v8.4.9`) vs. Target (`v9.0 Pure Native`)

### Current Shipping Workspace (`v8.4.9` — 6 Crates in `aurora-rs/`)

| Crate | Role in `v8.4.9` |
| :--- | :--- |
| **`aurora-core`** | Pure safe Rust domain models, 14 WCAG AA+/AAA themes (+ 12 legacy aliases, `pick_readable_ink`), 21 canonical shell styles, 8 Dynamic Island styles, 19 Desktop & 16 Dock widget models, WorkArea physics, `AuroraOmni` AST/DST/fuzzy engine, springs |
| **`aurora-storage`** | Atomic JSON (`unique .tmp` + `sync_all` + retry rename) & corrupt rotation, WAL SQLite (`aurora.db`, `clipboard_vault.db`), `PrivacySafeLogger` (14-day retention), `StartupCrashSentinel`, HTTPS + SemVer + SHA-256 + `WinVerifyTrust` updater |
| **`aurora-render`** | Shared Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WIC engine (currently powers `aurora-setup`, transient OCR/Eyedropper/GIF/Snap overlays, and headless PNG `capture.rs`) |
| **`aurora-win32`** | 20 files (`lib.rs` + 19 UI-agnostic Windows 11 OS modules): AppBar (`TaskbarCreated` + `WorkAreaReconciler`), `Shell_TrayWnd` `WM_COPYDATA` proxy, streaming HMENU/UIA tray menus, Jump Lists, CoreAudio (`eCapture` mic sync + BT HFP guard), WinRT GSMTC, DDC/CI `BrightnessController` RAII `Arc`, zero-CPU `PrivacyWatcher`, `GetIfTable2` network Mbps, Teams 10-state presence, DPAPI AI quotas, LAN QR AirDrop, OCR/GIF |
| **`aurora-app`** | Host shell binary (`aurora.exe`), zero-CPU Watchdog (`--watchdog-pid`), single shared WebView2 host (`--process-per-site`, `https://aurora.local/`, CSP + `ProcessFailed` recovery), and embedded UI assets (`dock.html`, `crown.html`, `widgets.html`, `ui/shared/{tokens.css,common.js,omni.js}`) |
| **`aurora-setup`** | Single-file (`~3.7 MB`) `zstd -19` Zero-UAC Pure Native Direct2D installer and uninstaller |

### Target Modular Workspace (`v9.0 Pure Native` — 11 Crates, Planned)

Under [ADR-014](../ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md) and [ARCHITECTURE.md](../../ARCHITECTURE.md), `v9.0` eliminates `webview2-com`, `webview_host.rs`, and all `1.66 MB` of embedded HTML/CSS/JS assets, expanding into **11 focused crates**:

- **Retained & Hardened:** `aurora-core`, `aurora-storage`, `aurora-win32`, `aurora-render` (upgraded to v2 with WinRT Composition glass + `GlassCrashGuard`, bounded GPU `IconAtlas`, `TextLayoutCache`, `PaintCache`, device-loss recovery, multi-rect dirty `Present1`), `aurora-app` (slimmed entrypoint + `state/` + typed `commands/` + `shell/` + `workers/`), `aurora-setup` (zero `WebView2Loader.dll`).
- **New Target Crates (`v9.0`):** `aurora-design` (tokens, materials, styles), `aurora-ui` (retained `LayoutFrame`, Pure Native Dock/Crown/Flyouts/OmniSearch/OSD, UIA/MSAA bridge), `aurora-widgets` (60+ Dock/Island + 19 Desktop widgets + Custom Widget SDK), `aurora-settings` (on-demand Pure Native Settings Studio, `0 MB` when closed), `aurora-xtask` (lint, LOC budgets, golden PNGs, benchmarks, packaging).

---

## 2. Core Non-Negotiable Architecture Invariants

1. **Zero UAC & Zero `explorer.exe` Tampering:** Executes strictly as `asInvoker`, never injects DLLs into or terminates `explorer.exe`, and maintains deterministic 3-layer taskbar recovery ([ADR-011](../ADR/ADR-011-Runtime-Native-Taskbar-Suppression-And-Watchdog.md): in-process restore, `< 100 ms` `--watchdog-pid` subprocess, offline `Restore-Windows-Taskbar.cmd` + `--safe-mode` + `StartupCrashSentinel`).
2. **Zero-Loss Data Continuity:** `%LOCALAPPDATA%\ProjectAurora\data\` (`shell_settings.json`, `widgets_layout.json`, `aurora.db`, `clipboard_vault.db`, `clip_images\`, `ai_vault.dpapi`, `scratchpad.txt`, `agenda_notes.json`, `drop_shelf.json`, `search_frecency.json`, `boot_sentinel.json`) upgrades seamlessly from `v2.x` and `v8.4.9` into `v9.0`.
3. **Security & Privacy First:** Windows DPAPI encryption for optional AI API keys, password-manager clipboard exclusion, zero telemetry/analytics, strict backup sanitization, and verified HTTPS + SemVer + SHA-256 + Authenticode updates ([SECURITY.md](../../SECURITY.md), [PRIVACY.md](../../PRIVACY.md)).
4. **Measured Discipline:** `v8.4.9` measured baseline is `53.0 MB` idle WorkingSet (`aurora.exe` `8.0 MB` + shared WebView2 `45.0 MB`) and `0.052%` idle CPU. Target `v9.0 Pure Native` budgets are **`0` `msedgewebview2.exe`**, **`15–25 MB` idle RAM** (`<= 25 MB` ceiling), **`<= 45 MB` with 60+ active widgets**, **`< 0.1%` idle CPU**, and **`< 300 ms` warm startup** — verified via `aurora-xtask` benchmarks before release.

---

## 3. Additional Technical References

- [Engineering & Multi-Agent Charter (`AGENTS.md`)](../../AGENTS.md)
- [Contributing Guide (`CONTRIBUTING.md`)](../../CONTRIBUTING.md)
- [Security Policy (`SECURITY.md`)](../../SECURITY.md) · [Privacy Policy (`PRIVACY.md`)](../../PRIVACY.md) · [Support & Recovery (`SUPPORT.md`)](../../SUPPORT.md)
- [Offline Native Taskbar Recovery Guide](../QA/Native_Taskbar_Recovery_Guide.md)
- [One-Click Installation & Distribution Guide (Turkish)](../Product/Tek_Tik_Kurulum_ve_Dagitim_Kilavuzu.md)
- [Code Signing & Distribution Guide (Turkish)](../Kod-Imzalama-ve-Dagitim.md)
