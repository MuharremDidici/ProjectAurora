# Project Aurora — Engineering & Multi-Agent Charter (`AGENTS.md`)

This document is the binding engineering charter for human engineers and autonomous AI agents contributing to **Project Aurora** (`MuharremDidici/ProjectAurora`). Every code change, refactor, review, and architectural proposal must obey these invariants.

> **Current vs. Target Baseline:** Project Aurora currently ships as **`v8.4.9`** (6-crate Rust workspace in `aurora-rs/` using Win32 + Direct2D/DirectComposition + one shared WebView2 environment). The repository is transitioning to **`v9.0 Pure Native`** (100% native Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT Composition with **zero WebView2** — see [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md), [ARCHITECTURE.md](ARCHITECTURE.md), and [ROADMAP.md](ROADMAP.md)). Never confuse `v8.4.9` current code with `v9.0` target crates or unmeasured claims.

---

## 1. Repository Truth & Scope Discipline

- **Inspect before asserting:** Verify every file path, crate name, symbol, CLI flag, and runtime behavior directly against `aurora-rs/` before citing or changing it.
- **No fabricated benchmarks:** Never invent, extrapolate, or state theoretical RAM, CPU, FPS, or latency figures as measured results. Clearly separate **Measured (`v8.4.9`)** baselines from **Target (`v9.0 Pure Native`)** budgets.
- **Minimal, surgical diffs:** Change only what is required for the assigned slice. Do not reformat untouched files, do not silently alter user-facing defaults, and never revert or overwrite unrelated working-tree changes.
- **Zero WebView2 regression rule:** No new feature in the `v9.0` migration may add dependencies on `webview2-com`, Chromium, Node.js, or new HTML/CSS/JS surfaces. Legacy `ui/*.html` files exist strictly for `v8.4.9` maintenance until decommissioned under [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md).

---

## 2. Rust Safety & Workspace Lint Policy

### 2.1 Zero-Panic Production Code
- **Production crates must never panic on recoverable runtime conditions.**
  - Forbidden in production code (`src/**` outside `#[cfg(test)]`): `.unwrap()`, `.expect(...)`, `panic!(...)`, `todo!(...)`, `unimplemented!(...)`, and `dbg!(...)`.
  - Use typed `Result` / `Option` propagation (`?`, `ok_or_else`, `unwrap_or_default`, saturating/checked arithmetic) and fail gracefully with sanitized `PrivacySafeLogger` diagnostics.
  - Note: `[profile.release]` in [aurora-rs/Cargo.toml](aurora-rs/Cargo.toml) sets `panic = "abort"` — an unhandled panic terminates the entire desktop shell immediately.
- **Test code exemption:** `.unwrap()` and `.expect()` are acceptable inside `#[cfg(test)]` modules and integration tests where panicking is the intended test-failure mechanism.

### 2.2 Workspace Lint Gates
- **Current (`v8.4.9`) CI Gate** (enforced in [.github/workflows/release.yml](.github/workflows/release.yml)):
  ```powershell
  cargo clippy --manifest-path .\aurora-rs\Cargo.toml --workspace --all-targets -- -D warnings
  cargo test --manifest-path .\aurora-rs\Cargo.toml --workspace
  ```
- **Target (`v9.0` Milestone 1) `[workspace.lints]` Enforcement:** Every crate in `aurora-rs/` will opt into `[lints] workspace = true` with:
  - `[workspace.lints.rust]`
    - `unsafe_op_in_unsafe_fn = "deny"`
  - `[workspace.lints.clippy]`
    - `unwrap_used = "deny"` (production targets)
    - `expect_used = "deny"` (production targets)
    - `panic = "deny"` (production targets)
    - `todo = "deny"`, `unimplemented = "deny"`, `dbg_macro = "deny"`
    - `undocumented_unsafe_blocks = "deny"`
- **No blind suppression:** Never add crate-wide `#![allow(...)]` or slap `#[allow(clippy::...)]` onto code to hide real defects. Any narrowly scoped `#[allow(...)]` must include an inline justification comment.

### 2.3 `unsafe`, Win32 FFI, and COM Lifetime Rules
- **Mandatory `// SAFETY:` comments:** Every `unsafe` block and `unsafe fn` touching Win32, COM, WinRT, DXGI, Direct2D, DirectComposition, or raw pointers MUST carry a concrete `// SAFETY:` comment explaining the upheld invariants (pointer validity, buffer length, thread apartment/STA requirement, handle ownership, ABI layout).
- **RAII for all OS handles & COM state:** Wrap `HWND`, `HICON`, `HBITMAP`, `HDC`, `HMONITOR`, `HANDLE`, `HKEY`, `HLOCAL` (`LocalFree`), `PWSTR` (`CoTaskMemFree`), and DDC/CI physical monitors (see `BrightnessController` RAII `Arc` pattern) in deterministic RAII guards so early returns never leak kernel objects or GDI handles.
- **Safe Rust boundaries:** Isolate Win32/COM FFI inside `aurora-win32` and GPU/COM rendering calls inside `aurora-render`. Domain crates (`aurora-core`, `aurora-design` *(Target)*, `aurora-storage`) must remain pure safe Rust wherever possible (`#![forbid(unsafe_code)]` for `aurora-core` and `aurora-design` *(Target)*).
- **Zero dependency bloat:** Check existing `[workspace.dependencies]` in [aurora-rs/Cargo.toml](aurora-rs/Cargo.toml) before introducing a new crate. Prefer Windows SDK APIs already enabled in the `windows` crate over pulling heavy third-party wrappers.

---

## 3. Pure Native GPU Performance Discipline (`v9.0` Budgets)

Every surface, widget, and background subsystem must justify its memory, CPU, GPU, and thread footprint.

| Resource Dimension | Measured Baseline (`v8.4.9`) | Hard Target Budget (`v9.0 Pure Native`) | Enforcement Rule |
| --- | --- | --- | --- |
| **WebView2 / Browser Processes** | 1 shared WebView2 env (~45 MB) | **0 `msedgewebview2.exe`** | Zero Chromium/JS in Dock, Crown, Flyouts, Desktop Widgets, or idle background |
| **Idle WorkingSet RAM (Standard Shell)** | 53.0 MB (`aurora.exe` 8.0 MB) | **15–25 MB** (ceiling `<= 25 MB`) | Single shared `GpuContext`; tight swapchains sized to visible bounds |
| **Active RAM (60+ Native Widgets)** | Scaling wall (DOM + compositor) | **<= 35 MB typical** (ceiling `<= 45 MB`) | Retained vector/atlas rendering; zero per-widget OS processes or threads |
| **Idle CPU (Seconds Clock Active)** | 0.052% (`aurora.exe` 0.000%) | **< 0.1%** (zero idle ticks) | Event-driven wakeups only; dirty-rect `Present1` only when revision changes |
| **Warm UI Ready Latency** | Crown 40 ms · Dock 72 ms (post-env) | **< 250 ms** (ceiling `< 300 ms`) | Lazy icon/asset hydration; no blocking I/O on UI thread |
| **Settings Studio Idle Footprint** | Embedded in shared WebView2 | **0 MB when closed** | Launch `aurora-settings` *(Target)* on-demand; tear down completely on close |

### Mandatory Runtime Efficiency Invariants
1. **No busy-loops or uncoalesced timers:** Never spin or poll on fixed high-frequency timers when an OS push notification exists (use `WM_CLIPBOARDUPDATE`, CoreAudio COM callbacks, `RegNotifyChangeKeyValue`, `SetWinEventHook`, `TaskbarCreated`, `WM_WTSSESSION_CHANGE`, `WM_DPICHANGED`).
2. **Coalesced slow polling:** Where Windows offers no push callback (e.g., network counters, weather, opt-in market ticks), coalesce onto shared background channels with adaptive backoff and pause completely when the dependent widget is disabled or the display is off/locked.
3. **Zero idle frame renders:** Upgrade `aurora-core/src/spring.rs` (currently sub-stepped semi-implicit Euler in `v8.4.9`) to analytical closed-form springs in `v9.0`, synced to the active monitor refresh rate (60/120/144/240 Hz), and stop requesting frames the instant every active spring settles.
4. **Dirty-region & revision invalidation:** Retain layout snapshots (`LayoutFrame`) so layout, rendering, pointer hit-testing, and UIA accessibility share one source of truth; skip `Present1` when the surface revision has not changed.
5. **Bounded GPU & memory caches:** Cap icon bitmap atlases, DirectWrite `IDWriteTextFormat` / `IDWriteTextLayout` caches, and notification snapshots with deterministic LRU limits. Handle `DXGI_ERROR_DEVICE_REMOVED` / `DXGI_ERROR_DEVICE_RESET`, Modern Standby resume, and DPI changes cleanly without leaking swapchains or leaving opaque frames.

---

## 4. Shell, AppBar & Explorer Recovery Safety-Critical Rules

Project Aurora operates as a **standard-user (`asInvoker`) Windows 11 desktop shell**. Breaking a user's taskbar or stealing input focus is treated as a P0 defect.

1. **Zero UAC & Zero `explorer.exe` Tampering:**
   - Never require administrator privileges (`requestedExecutionLevel level="asInvoker"`).
   - Never inject DLLs into, patch, suspend, or terminate `explorer.exe`.
   - Never mutate undocumented taskbar registry blobs (e.g., `StuckRects3`).
2. **Deterministic Three-Layer Taskbar Recovery ([ADR-011](docs/ADR/ADR-011-Runtime-Native-Taskbar-Suppression-And-Watchdog.md)):**
   - **Layer 1 (In-process):** Clean shutdown and fatal error paths must restore `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` visibility and the snapshotted `SHAppBarMessage(ABM_SETSTATE)` flags, and write `clean_exit.flag` only after clean teardown.
   - **Layer 2 (Watchdog subprocess):** `aurora.exe --watchdog-pid <PID>` blocks with `WaitForSingleObject(INFINITE)` at zero idle CPU and restores the native Windows taskbar in `< 100 ms` if the host process crashes or is terminated.
   - **Layer 3 (Offline recovery & Safe Mode):** Always preserve `aurora.exe --restore-taskbar`, `Restore-Windows-Taskbar.cmd`, `aurora.exe --safe-mode`, `Start-Aurora-SafeMode.cmd`, and `StartupCrashSentinel` (`boot_sentinel.json`, automatic Safe Mode after 3 consecutive unclean boots).
3. **AppBar & Fullscreen Coexistence:**
   - Never unregister or hide the invisible AppBar slot in ways that reset `rcWork` during `ABN_FULLSCREENAPP` (causes fullscreen video players/browsers to un-maximize).
   - Always re-attach AppBar reservations, tray proxy Z-order (`ensure_tray_proxy_topmost`), and taskbar suppression when Windows broadcasts `TaskbarCreated` after an `explorer.exe` restart.
   - Never call `SHAppBarMessage` or `SPI_SETWORKAREA` against synthetic fallback monitor coordinates.
4. **Non-Blocking Input & Focus Integrity:**
   - Never use `AttachThreadInput`.
   - Low-level hooks (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`) must return in microseconds, never perform blocking I/O, and never swallow system chords (`Alt+Tab` with `VK_MENU` guard, Turkish `AltGr`, `Win` shortcuts, `Ctrl+Alt+Del`).
   - Clicking outside any flyout, context menu, or tray popup must dismiss it on the first click and return focus cleanly without stealing foreground from user applications.
5. **Multi-Monitor & Mixed-DPI Correctness:**
   - Operate strictly in `PerMonitorV2` DPI awareness. Convert explicitly between logical DIPs and physical pixels per `HMONITOR` — never hardcode `96 DPI` or primary-monitor assumptions.

---

## 5. Modular Architecture & Anti-Monolith Rules

Project Aurora `v8.4.9` accumulated two large host files (`aurora-app/src/bridge.rs` ~409 KB, `aurora-app/src/main.rs` ~229 KB) and three monolith HTML files (`dock.html` ~713 KB, `crown.html` ~563 KB, `widgets.html` ~236 KB). `v9.0` eliminates this pattern permanently.

- **Single Responsibility & File Size Discipline:**
  - Target **<= 500 lines per Rust module**; treat **> 800 lines** as a hard refactoring trigger requiring explicit architectural justification.
  - Never add new domains or unrelated message handlers into `bridge.rs` or `main.rs`; extract cohesive submodules or dedicated crates per [ARCHITECTURE.md](ARCHITECTURE.md).
- **Clean Workspace Layering (Target `v9.0` Crate Graph):**
  - `aurora-core` -> pure domain types, WorkArea physics, OmniSearch AST/calc, zero Win32/GPU deps.
  - `aurora-design` *(Target)* -> design tokens, themes, WCAG contrast math, optical material definitions, concentric radius math.
  - `aurora-storage` -> atomic JSON, WAL SQLite (`aurora.db`, `clipboard_vault.db`), `PrivacySafeLogger`, `StartupCrashSentinel`, verified updater.
  - `aurora-win32` -> Win32/COM/WinRT shell, audio, media, tray proxy, privacy watcher, DPAPI, monitors.
  - `aurora-render` -> D3D11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT Composition engine.
  - `aurora-ui` *(Target)* -> Pure Native Dock, Dynamic Island/Crown, Flyouts, Context Menus, OmniSearch, OSD HUD, UIA bridge.
  - `aurora-widgets` *(Target)* -> Pure Native Dock & Desktop Widget Engine.
  - `aurora-settings` *(Target)* -> On-demand Native Settings & Theme Studio.
  - `aurora-app` -> lean binary entrypoint & composition root (`aurora.exe`).
  - `aurora-setup` -> standalone `zstd -19` Zero-UAC installer/uninstaller.
  - `aurora-xtask` *(Target)* -> build, lint, benchmark, and visual verification runner.
- **Single Source of Truth:** Widget registries, theme catalogs, token math, and validation rules live in one canonical place (`aurora-core` / `aurora-design` *(Target)*). Never duplicate magic constants across crates or UI surfaces.
- **Atomic Persistence:** All JSON state writes must go through `aurora_storage::atomic_write_bytes` (unique `.tmp` + `sync_all` + retry rename) and `read_json_or_rotate` (corrupt backups rotated to `*.corrupt.<ts>.bak`).

---

## 6. Design-Token, Visual Craft, DPI & Locale Compliance

All visual changes must comply with [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) ("Aurora Crystal v9"):

- **Token Authority:** Never hardcode arbitrary hex colors, ad-hoc corner radii, or magic padding inside renderers or widgets. Pull all colors, strokes, elevations, typography roles, and radii from the semantic token layer (`Base Palette < Windows Accent/Mica < Theme Pack < User Overrides`).
- **Contrast & Accessibility:** Preserve `pick_readable_ink` WCAG AA+/AAA contrast guarantees across dark, porcelain light, and high-contrast themes. Every interactive control must define explicit `Default`, `Hover`, `Pressed`, `Selected`, `FocusVisible`, `Disabled`, and `Loading` states, full keyboard navigation, and MSAA/UIA accessibility semantics.
- **Concentric Geometry & Anti-Clutter:** Enforce concentric corner math (`r_inner = max(0, r_outer - inset)`). Avoid glass-on-glass stacking, nested card borders, decorative gradient text, or noisy outlines.
- **Typography & Internationalization (Turkish + Unicode + RTL):**
  - Use tabular numerals (`tnum`) for clocks, CPU/RAM telemetry, network Mbps, battery percentages, and AI quotas so digits never jitter horizontally.
  - Preserve full UTF-8 Turkish character fidelity (`Ç, Ğ, İ, I, Ö, Ş, Ü, ç, ğ, ı, i, ö, ş, ü` — never use naive ASCII `.to_lowercase()` where Turkish dotted/dotless `İ`/`ı` folding matters, and preserve mojibake healing on persisted user strings).
  - Never clip localized strings at `100%–250%` DPI scaling; use DirectWrite wrapping/trimming cleanly.

---

## 7. Security & Privacy Invariants

Every PR must maintain the boundaries documented in [SECURITY.md](SECURITY.md) and [PRIVACY.md](PRIVACY.md):

- **Zero Telemetry:** Never add analytics, crash-upload endpoints, or hidden telemetry pings.
- **Privacy-Safe Logging:** `PrivacySafeLogger` (`%LOCALAPPDATA%\ProjectAurora\logs\aurora-YYYYMMDD.jsonl`) must never record clipboard contents, notification bodies, personal filenames, or API keys.
- **Secret Protection:** Encrypt all user-provided API keys at rest via Windows DPAPI (`CryptProtectData` with `CRYPTPROTECT_UI_FORBIDDEN`); never write secrets to `shell_settings.json`, `aurora.db`, or backup bundles.
- **Clipboard Privacy:** Honor `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory == 0` so password-manager copies never enter `clipboard_vault.db`.
- **Untrusted Input & Backup Sanitization:** Sanitize all imported backup bundles (`sanitize_backup_bundle`), external URIs (`is_safe_external_uri`, `is_safe_web_url`), release URLs (`is_allowed_release_url` HTTPS allowlist + SHA-256 + SemVer + `WinVerifyTrust`), and OmniSearch commands (`runOmniCommand` strictly isolated from `launchApp`).

---

## 8. Testing & Definition of Done

### 8.1 Test Quality Standards
- **Test real invariants, not trivial mocks:** Write unit and integration tests for geometry/WorkArea math, DPI scaling, concentric radii, theme WCAG contrast, atomic JSON corruption recovery, SQLite schema compatibility, DPAPI round-trips, URL/backup sanitization, and spring convergence.
- **Deterministic & isolated:** Tests must use unique temp paths (PID/nonce), clean up after themselves, never mutate the user's real `%LOCALAPPDATA%\ProjectAurora\data\`, and never require live internet access.

### 8.2 Definition of Done (DoD)
A task is **NOT done** until every applicable check passes cleanly:
1. `cargo fmt --manifest-path .\aurora-rs\Cargo.toml --all -- --check` passes with zero diffs.
2. `cargo clippy --manifest-path .\aurora-rs\Cargo.toml --workspace --all-targets -- -D warnings` passes with zero warnings.
3. `cargo test --manifest-path .\aurora-rs\Cargo.toml --workspace` passes with zero failures or ignored regressions.
4. No new `.unwrap()`, `.expect()`, `panic!()`, or undocumented `unsafe` blocks exist in production code.
5. Runtime/visual changes are verified on Windows 11 across `100%` and `>= 125%` DPI (and light/dark themes where UI changed), confirming clean native taskbar restoration on exit and safe recovery on `--safe-mode` / `--restore-taskbar`.
6. Relevant docs ([ARCHITECTURE.md](ARCHITECTURE.md), [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md), [SECURITY.md](SECURITY.md), [PRIVACY.md](PRIVACY.md), or ADRs) are updated if public behavior, storage schema, network endpoints, or crate boundaries changed.

---

## 9. Multi-Agent Isolation, Git Hygiene & Zero AI Attribution

- **File ownership & worktrees:** When multiple agents or contributors work concurrently, each worker must own a disjoint file set or operate in an isolated `git worktree` / branch. Never let two writers edit the same file simultaneously.
- **Clean working tree & artifacts:** Keep temporary research notes, competitive audits, and scratch benchmark dumps under `.reports/` (gitignored in [.gitignore](.gitignore)). Never commit `.reports/`, `dist/`, `aurora-rs/target/`, `*.aurora-backup`, or binary scratch dumps.
- **Commit messages — Zero AI Attribution:**
  - Write clear, imperative, conventional commit messages explaining *what* changed and *why*.
  - **NEVER** include AI attribution trailers or co-author lines (no `Co-authored-by: ...AI/Bot/Claude/Gemini/Copilot...`, no `Generated by ...`, no tool/model sign-offs) in commit messages, PR descriptions, source comments, or repository documentation.
- **Independent verification:** Non-trivial implementation slices should be verified by an independent reviewer/verifier checking compile, clippy, tests, links, git diff scope, and runtime metrics before landing on `main`.
