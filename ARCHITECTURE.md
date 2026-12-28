# Project Aurora — System Architecture (`v8.4.9` Historical -> `v9.0.0 Pure Native` Current)

> **Architectural Truth Policy:** This document reflects the **shipped `v9.0.0 Pure Native` 11-crate workspace** verified directly against `aurora-rs/` (`203` `src/` files, `90,136` `src/` LOC, `301` passing tests, `0` warnings, `0` `webview2` references in `Cargo.lock`) alongside the historical `v8.4.9` hybrid baseline and exact live Windows 11 `--release` measurements from `aurora-xtask bench`.

**Related Documents:** [ADR-011](docs/ADR/ADR-011-Runtime-Native-Taskbar-Suppression-And-Watchdog.md) · [ADR-013](docs/ADR/ADR-013-Pure-Rust-Hybrid-Shell-Evolution.md) · [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md) · [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) · [ROADMAP.md](ROADMAP.md) · [AGENTS.md](AGENTS.md) · [SECURITY.md](SECURITY.md) · [PRIVACY.md](PRIVACY.md)

---

## 1. Architectural Evolution at a Glance

| Dimension | Historical Baseline (`v8.4.9` Hybrid) | Current Shipped (`v9.0.0 Pure Native`) |
| :--- | :--- | :--- |
| **Workspace Topology** | **6 crates** (`50,659` `src/` LOC) in `aurora-rs/` | **11 modular crates** (`203` `src/` files, `90,136` `src/` LOC; `[workspace.lints]` active on 11/11 crates; `301` tests passed, `0` warnings) |
| **UI Rendering Stack** | Single shared WebView2 (`webview2-com 0.34`) rendering `1.66 MB` embedded HTML/CSS/JS + partial Direct2D | **100% Pure Native GPU**: Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT `Windows.UI.Composition` across **every surface** (`0 B` HTML/CSS/JS) |
| **Browser Processes** | Shared `msedgewebview2.exe` tree (`~45.0 MB` idle) | **`0` `msedgewebview2.exe` processes** (`0` `webview2` entries in `Cargo.lock`) |
| **Idle WorkingSet RAM** | **53.0 MB measured** (`aurora.exe` 8.0 MB + WebView2 45.0 MB) | **58.34 MB measured on RTX 3070 Ti dGPU\*** (`58.07 MB` Private; ideal iGPU/core target `15–25 MB`) |
| **Active RAM (85 Native Widgets)** | DOM + compositor scaling wall | **65.57 MB measured** (**`+7.23 MB`** delta / `+14` handles for all **66 Dock + 19 Desktop = 85 widgets**) |
| **Idle CPU** | **0.052% measured** | **`0.0078%` measured (standard)** · **`0.0234%` measured (85 active widgets)** |
| **Startup Latency** | Crown `40 ms` · Dock `72 ms` (post-WebView2 env init) | **`319.5 ms` cold launch-to-first-frame (std)** · **`399.7 ms` (85 widgets)** |
| **Settings Studio Idle RAM** | Permanently mounted in `crown.html` WebView2 DOM | **`0 MB`** (separate on-demand `aurora.exe --studio` process torn down on close) |
| **Release Binaries** | `8.86 MiB` `aurora.exe` · `~3.7–3.98 MiB` setup | **`7.41 MiB` `aurora.exe`** · **`3.96 MiB` `aurora-setup.exe`** (`zstd -19`, zero `WebView2Loader.dll`) |
| **Privilege & Explorer Safety** | Zero-UAC (`asInvoker`), zero `explorer.exe` injection, 3-layer Watchdog recovery | **Preserved identically** + `WorkAreaReconciler`, `DisplayPowerTracker`, `GlassCrashGuard` |
| **Local Data Compatibility** | `%LOCALAPPDATA%\ProjectAurora\data\` (SQLite WAL + atomic JSON + DPAPI) | **100% forward-compatible**; eliminates `cache/ui/` and `cache/wv2_rs/` (`0 bytes`) |

> \* On discrete NVIDIA RTX 3070 Ti hardware, NVIDIA's Direct3D 11 user-mode driver (`nvwgf2umx.dll` + `nvgpucomp64.dll`) maps ~45 MB into any hardware D3D11/D2D process. Rust core + watchdog without dGPU UMD is ~2.1–13 MB.

---

## 2. Historical Baseline (`v8.4.9` — Retired 6-Crate Hybrid Workspace)

### 2.1 Historical `v8.4.9` Workspace Inventory (`aurora-rs/`)

Archived baseline prior to `v9.0.0` Pure Native cutover (`v8.4.9`, `rustc 1.100.0`, `x86_64-pc-windows-msvc`; baseline `cargo test --workspace`: **213 passed, 0 failed, 1 ignored**; `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**):

| Crate | Source Files | Rust LOC | Embedded Assets | Historical `v8.4.9` Responsibilities |
| :--- | ---: | ---: | :--- | :--- |
| **`aurora-core`** | 5 | `4,899` | — | Pure safe Rust domain models (`models.rs`: 2,352 LOC), 14 WCAG-verified themes + 12 legacy aliases (`tokens.rs`: 1,066 LOC), `AuroraOmni` AST/unit/DST/Turkish fuzzy parser (`calc.rs`: 1,339 LOC), Euler springs (`spring.rs`: 127 LOC), WorkArea physics |
| **`aurora-storage`** | 8 | `3,167` | — | Atomic writes (`unique .tmp` + `sync_all` + retry rename) & corrupt JSON rotation, WAL SQLite (`aurora.db`, `clipboard_vault.db`), `ShellPreferencesStore`, `WidgetsLayoutStore`, `AuxiliaryStateStore`, `StartupCrashSentinel`, `PrivacySafeLogger` (14-day retention), HTTPS+SemVer+SHA-256+`WinVerifyTrust` updater |
| **`aurora-win32`** | 20 (`lib.rs` + 19 modules) | `21,641` | — | Mature UI-agnostic Windows 11 OS backend (`lib.rs` + 19 modules): Native AppBar (`TaskbarCreated`, `WorkAreaReconciler`), `Shell_TrayWnd` `WM_COPYDATA` proxy, streaming HMENU/UIA tray menus, Jump Lists, CoreAudio (`IAudioEndpointVolumeCallback` + `IMMNotificationClient` + BT HFP guard), WinRT GSMTC media, DDC/CI + WMI `BrightnessController`, `PrivacyWatcher`, `MetricsSampler` (`GetIfTable2`), WPN notification snapshot + Teams 10-state presence, `cfgmgr32` Bluetooth, DPAPI AI quotas, OCR/Eyedropper/GIF/LAN QR AirDrop, hooks & DWM thumbnails |
| **`aurora-render`** | 6 | `1,616` | — | Shared `GpuContext` (`D3D11` HW+WARP, `D2D 1.3`, `DirectWrite`, `DirectComposition`, `WIC`), `CompositionSurface` (`FLIP_SEQUENTIAL` + `PREMULTIPLIED` + single-rect `Present1`), `Painter` (64 vector icons, sparklines, QR matrix, chamfered shells), headless offscreen PNG capture (`capture.rs`) |
| **`aurora-app`** | 5 + `build.rs` | `18,375` (`18,312` `src/` + `63` `build.rs`) | 6 files / `31,440` LOC / `1.66 MB` (`dock.html`, `crown.html`, `widgets.html`, `shared/{omni.js,common.js,tokens.css}`) | Shell binary (`aurora.exe`, `8.86 MiB` release): `bridge.rs` (`9,524` LOC / `408.9 KB`), `main.rs` (`4,936` LOC / `228.6 KB`), `webview_host.rs` (`1,886` LOC), `actions.rs` (`1,415` LOC), native DComp overlay seed `window.rs` (`551` LOC) |
| **`aurora-setup`** | 1 + `build.rs` | `1,172` (`1,024` `src/` + `148` `build.rs`) | Embedded `zstd -19` payload | Zero-UAC Pure Native Direct2D `540x360` installer/uninstaller (`~3.7–3.98 MiB`) |
| **Total (`v8.4.9`)** | **45 `src/` + 2 `build.rs`** | **`50,870` (`50,659` `src/` + `211` `build.rs`)** | **`1,661,558 B`** | **6 crates** |

### 2.2 Structural Bottlenecks Requiring `v9.0 Pure Native`

1. **Irreducible Chromium Memory Floor:** Even with `--process-per-site --renderer-process-limit=1 --js-flags=--max-old-space-size=128`, `msedgewebview2.exe` consumes **~45.0 MB (~85%)** of Aurora's 53.0 MB idle WorkingSet (`aurora.exe` itself is only **8.0 MB**), and grows sharply under multi-monitor surfaces and 60+ active widgets.
2. **Monolithic Host & Embedded Web Bundles:** `bridge.rs` (`408.9 KB`), `main.rs` (`228.6 KB`), `dock.html` (`712.8 KB`), `crown.html` (`562.6 KB`), and `widgets.html` (`236.3 KB`) couple domain state, JSON DTO serialization (~1,500 LOC), base64 icon caching, and DOM presentation.
3. **Oversized Permanent Transparent HWNDs:** Hosting popovers inside the same WebView2 DOM requires permanent large transparent canvases (`1260x640` Crown, `mon_w x 660` Dock per monitor) plus `ResizeObserver` -> `SetWindowRgn` IPC and multi-phase post-sleep WebView2 transparency repair (`v8.4.4`).
4. **Render & Worker Hotspots Audited in `v8.4.9` (Resolved in `v9.0.0`):**
   - `v8.4.9`'s `aurora-render` recreated `ID2D1Bitmap1` from CPU buffers on every `draw_cached_icon` call, allocated fresh COM brushes/geometries per draw call, hardcoded `"tr-TR"` DirectWrite locale without `tnum`, used legacy undocumented `SetWindowCompositionAttribute`, and lacked `DXGI_ERROR_DEVICE_REMOVED` recovery.
   - `v8.4.9`'s `main.rs` ran `metrics.sample(true)` (Toolhelp32 process walk) and `query_media_session()` on 1.5 s intervals even when idle, eagerly extracted ~300 base64 app icons on startup, and spawned a fresh `GpuContext::new()` for transient OCR/Snap overlays.

---

## 3. Current Architecture (`v9.0.0 Pure Native` — 11-Crate Modular Workspace)

`v9.0.0 Pure Native` preserves Aurora's battle-tested Rust OS backend (`aurora-win32`, `aurora-storage`, `aurora-core`) while eliminating WebView2 completely and decomposing `aurora-app` into an acyclic **11-crate workspace** enforcing `AGENTS.md` module-size discipline (`<= 500` LOC target, `> 800` LOC refactoring trigger) and `[workspace.lints]` zero-panic rules across all 11 crates.

### 3.1 Shipped Workspace Dependency Graph (Acyclic DAG)

```mermaid
flowchart TD
    CORE["aurora-core (Pure Safe Rust)"]
    DESIGN["aurora-design (Tokens, 17 Themes, 5 Materials, Styles)"]
    STORAGE["aurora-storage (SQLite WAL, Atomic JSON, GlassCrashGuard, Updater)"]
    WIN32["aurora-win32 (21 Win32/COM/WinRT OS Services)"]
    RENDER["aurora-render v2 (D3D11, D2D 1.3, DWrite, DComp, WinRT Glass)"]
    UI["aurora-ui (LayoutFrame, Dock, Crown, Flyouts, OmniSearch, UIA)"]
    WIDGETS["aurora-widgets (66 Dock/Island + 19 Desktop Widgets, Custom SDK)"]
    SETTINGS["aurora-settings (On-Demand Frosted Mica Settings Studio)"]
    APP["aurora-app (Lean Composition Root: aurora.exe)"]
    SETUP["aurora-setup (Zero-UAC D2D Installer)"]
    XTASK["aurora-xtask (Check, Golden PNGs, Win11 Benchmarks)"]

    DESIGN --> CORE
    STORAGE --> CORE
    WIN32 --> CORE
    WIN32 --> STORAGE
    RENDER --> CORE
    RENDER --> DESIGN
    UI --> CORE
    UI --> DESIGN
    UI --> RENDER
    UI --> WIN32
    WIDGETS --> CORE
    WIDGETS --> DESIGN
    WIDGETS --> RENDER
    WIDGETS --> UI
    SETTINGS --> CORE
    SETTINGS --> DESIGN
    SETTINGS --> STORAGE
    SETTINGS --> RENDER
    SETTINGS --> UI
    APP --> CORE
    APP --> DESIGN
    APP --> STORAGE
    APP --> WIN32
    APP --> RENDER
    APP --> UI
    APP --> WIDGETS
    APP --> SETTINGS
    SETUP --> CORE
    SETUP --> RENDER
    SETUP --> WIN32
    XTASK --> RENDER
```

### 3.2 Shipped `v9.0.0` Crate Inventory & Safety Boundaries

Verified against `aurora-rs/Cargo.toml` (`v9.0.0`, `x86_64-pc-windows-msvc`; `aurora-xtask check`: **301 passed, 0 failed, 1 ignored**; `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**; `[workspace.lints]` active on **11/11** crates):

| Crate | `src/` Files | `src/` LOC | Tests | Unsafe Policy | Responsibility |
| :--- | ---: | ---: | ---: | :--- | :--- |
| **`aurora-core`** | `5` | `5,317` | `32` | `#![forbid(unsafe_code)]` | Domain models, `ShellRuntimePreferences`, WorkArea physics, unified `AuroraOmni` AST/unit/DST/fuzzy engine, analytical closed-form `Spring`/`Spring2D`, WCAG contrast math |
| **`aurora-design`** | `13` | `4,155` | `20` | `#![forbid(unsafe_code)]` | Aurora Crystal v9 `ThemeSnapshot`, 4-layer token cascade, 17 curated WCAG AA+/AAA themes + aliases, 5 optical materials + `ForcedHighContrast`, Adaptive Luminance Limiter, Snell `n=1.5` rim, concentric radii, 14 `TypeRole`s, 21 `DockStyleSpec`s, 8 `IslandStyleSpec`s, 6 `IconLook` premultiplied BGRA bakers |
| **`aurora-storage`** | `10` | `4,502` | `35` | Documented `// SAFETY:` | Atomic JSON, corrupt rotation, WAL SQLite (`aurora.db`, `clipboard_vault.db`), `GlassCrashGuard`, `backup_sanitize`, `PrivacySafeLogger`, `StartupCrashSentinel`, verified HTTPS+SemVer+SHA-256+Authenticode updater |
| **`aurora-win32`** | `21` | `25,544` | `118` *(+1 ign)* | Documented `// SAFETY:` + RAII | 21 Win32/COM/WinRT modules: Native AppBar (`TaskbarCreated`, `WorkAreaReconciler`), `Shell_TrayWnd` proxy, Jump Lists, CoreAudio, event-driven WinRT GSMTC `MediaSessionWatcher`, `DataDemand`/`DemandTracker`, demand-gated `MetricsSampler`, metadata-first catalog + raw premultiplied BGRA icon extraction, DDC/CI, `PrivacyWatcher`, Bluetooth, Teams presence, DPAPI AI quotas, LAN QR AirDrop |
| **`aurora-render`** | `24` | `7,769` | `19` | Documented `// SAFETY:` + RAII | Shared `GpuContext`, `OpticalGlassHost` (WinRT `HostBackdropBrush` + `GlassPolicy`), `PaintCache`, `TextLayoutCache` (`tnum`), bounded GPU `IconAtlas`, multi-rect dirty `Present1`, VBlank `FrameScheduler`, immutable `LayoutFrame`, device-loss recovery, headless golden PNG capture |
| **`aurora-ui`** | `28` | `10,260` | `23` | Documented `// SAFETY:` (`WndProc`/UIA) | `ShellOverlayWindow` v2 (`DisplayPowerTracker`), `StorageGlassPolicy`, native controls + IMM32 IME, `FocusManager`, Windows UIA bridge, Pure Native Dock (21 styles + 4 hubs), Dynamic Island/Crown (8 silhouettes + Control Center), pooled Flyouts & Tray/JumpList menus, OmniSearch, OSD HUD |
| **`aurora-widgets`** | `33` | `10,215` | `7` | `#![forbid(unsafe_code)]` | Trait-based engine with **66 Dock/Island + 19 Desktop = 85 built-in GPU widgets**, `WidgetDemand`, `VisibilityCondition`, `ShrinkPriority`, `WidgetCycleGroup`, `DesktopCanvas` (5 skins, 6 presets, snap/clamp/undo, click-through), and declarative Custom Widget SDK |
| **`aurora-settings`** | `25` | `8,214` | `15` | Documented `// SAFETY:` (window) | On-demand Pure Native `Frosted Mica` Settings & Theme Studio (`--studio`, `0 MB` closed): responsive nav rail, bilingual fuzzy search, zero-worker live preview canvas, 3-column Theme Gallery, 2D HSV + live WCAG badge, 21 Shell / 8 Island / 85 Widget galleries, 6-step Onboarding |
| **`aurora-app`** | `37` | `10,753` | `21` | Documented `// SAFETY:` | Lean composition root (`aurora.exe`, `7.41 MiB`, every file `<= 500` prod LOC): CLI (`--studio`, `--safe-mode`, `--restore-taskbar`, `--watchdog-pid`, `--smoke-test`, `--bench-mode`, `--bench-66-widgets`), `state/`, `commands/`, `shell/`, `workers/` — zero WebView2 |
| **`aurora-setup`** | `1` | `1,131` | `4` | Documented `// SAFETY:` | `3.96 MiB` Pure Native D2D `zstd -19` Zero-UAC installer/uninstaller (zero `WebView2Loader.dll`, cleans legacy `v8.x` WebView2 caches on upgrade) |
| **`aurora-xtask`** | `6` | `2,276` | `7` | Documented `// SAFETY:` (Win32 bench) | Workspace automation: `check` (fmt, clippy `-D warnings`, workspace tests, LOC/zero-panic scanner), `bench` (real Win11 RAM/CPU/handle/first-frame JSON), `golden` (all 4 GPU crate golden suites -> 11 PNGs) |
| **Total (`v9.0.0`)** | **`203`** | **`90,136`** | **`301`** *(+1 ign)* | **11/11 `[workspace.lints]`** | **11 crates · `0 B` embedded HTML/CSS/JS · `0` `webview2` in `Cargo.lock`** |

> **Single-Engine Advantage:** Unlike dual-renderer shells that embed a separate third-party UI toolkit for Settings and suffer gradient/radius/crossfade/accessibility drift between the Dock and Settings window, **Project Aurora `v9.0` uses one unified Pure Native `aurora-render` + `aurora-design` + `aurora-ui` stack everywhere** — guaranteeing 100% optical parity, a smaller binary, and zero external UI framework forks.

---

## 4. Monolith Decomposition Blueprint (`bridge.rs` & `main.rs`)

### 4.1 Exact Decomposition of `aurora-app/src/bridge.rs` (`9,524` LOC / `408.9 KB`)

Roughly **25% of `bridge.rs`** exists solely to serialize JSON DTOs and deduplicate base64 icons for WebView2. Splitting it into typed Rust slices and commands eliminates that entire serialization layer:

| Current Range (`bridge.rs`) | LOC | Current Role | Target Module / Crate (`v9.0`) | Migration Action |
| :--- | ---: | :--- | :--- | :--- |
| L53–135 | 83 | `BgCommand`, `BgSender` | `aurora-app/src/workers/commands.rs` | Keep; replace base64 icon commands with raw BGRA atlas uploads |
| L136–207 | 72 | `InstalledAppIconIndex` | `aurora-app/src/state/app_catalog.rs` | O(1) AUMID/PFN/path index pointing to `IconAtlas` keys |
| L208–800 | 593 | `RuntimeState` (123 fields) & query helpers | `aurora-app/src/state/{mod,shell,media_audio,telemetry,notifications,widgets,diagnostics}.rs` | Split into **6 revision-tracked domain slices** (`revision: u64` per slice) for zero-cost dirty invalidation |
| **L801–2309** | **1,509** | JSON DTO builders (`build_*_state_json`, 15 DTO helpers) | **DELETED (`~1,500` LOC removed)** | Native GPU renderers borrow `&RuntimeState` slices directly with zero JSON allocation |
| L2310–2502 | 193 | `BridgeEnv`, `post_toast`, `post_osd`, `launch_dock_group_reliably` | `aurora-app/src/commands/{context,launcher}.rs` | Replace `post_json` with typed `UiNotice::Toast` / `UiNotice::Osd` events |
| L2503–6094 | 3,592 | 237-arm `handle_bridge_action` monolith (239 actions) | Typed `ShellCommand` enum across **8 domain handlers** in `aurora-app/src/commands/`: `dock_apps.rs`, `dock_widgets.rs`, `desktop_widgets.rs`, `audio_media_hw.rs`, `appearance_prefs.rs`, `notifications_tray.rs`, `productivity.rs`, `system_profiles.rs` | Compile-time checked dispatch; removes all stringly-typed JSON extraction (`str_prop`, `i64_prop`) |
| L6116–6311 | 196 | FNV-1a base64 icon delta cache | `aurora-app/src/state/icon_resolver.rs` (**base64 delta deleted**) | Retain icon fallback priority chain feeding GPU `IconAtlas` |
| L6312–6563 | 252 | Safe URL/path validators & jump-list resolver | `aurora-app/src/commands/jump_lists.rs` | Preserve `is_safe_web_url`, `is_rejected_launch_path`, server-side `active_jump_list_items` map verbatim |
| L6564–6987 | 424 | Tray menu 120 s TTL cache & `ResolvedTrayMenuAction` | `aurora-app/src/commands/tray_menu.rs` | Preserve 120 s TTL cache, `tm:`/`tjl:` security mapping, and pin/mute matching verbatim |
| L6988–7793 | 806 | Widget clamping/presets, architecture presets, `sanitize_backup_bundle`, `apply_workspace_profile` | `aurora-widgets/src/presets.rs`, `aurora-design/src/presets.rs`, `aurora-storage/src/backup_sanitize.rs` | Preserve all backup import security filters (script interpreters, UNC, `update_manifest_url` protection) verbatim |
| L7794–9524 | 1,731 | 29 unit tests | Co-located tests in each new submodule | Keep 100% of security, migration, jump-list, tray, and badge tests green |

### 4.2 Exact Decomposition of `aurora-app/src/main.rs` (`4,936` LOC / `228.6 KB`)

| Current Range (`main.rs`) | LOC | Current Role | Target Module / Crate (`v9.0`) | Migration Action |
| :--- | ---: | :--- | :--- | :--- |
| L100–106 | 7 | `include_str!` of `1.66 MB` HTML/CSS/JS | **DELETED** | Removes `1.66 MB` binary payload and startup UI asset materialization |
| L108–200 | 93 | `BgReply` enum | `aurora-app/src/workers/replies.rs` | Swap base64 icon/photo strings for `CachedPixelImage` premultiplied BGRA buffers |
| L202–415 | 214 | `TransientD2DOverlay` (OCR/Pipette/GIF/SnapZones) | `aurora-ui/src/overlays/transient_tools.rs` | **Fix:** Share global `GpuContext` instead of creating a new D3D11 device per snip |
| L417–566 | 150 | `main()` CLI, single-instance mutex, `run_watchdog`, `materialize_ui_assets` | `aurora-app/src/main.rs` (`~120` LOC) + `aurora-app/src/watchdog.rs` | Add on-demand `--studio` process dispatch; delete `materialize_ui_assets` |
| L567–749 | 183 | Topology diff, recreate debounce, `sync_taskbar_and_appbar` | `aurora-app/src/shell/{topology,appbar_sync}.rs` | Preserve `display_topology_changed`, `1500 ms` dock-recreate debounce, wake settle/grace, `PRIMARY_FALLBACK` guard, and `WorkAreaReconciler` |
| L750–1088 | 339 | `run_shell_host` bootstrap | `aurora-app/src/shell/host.rs` | Instantiate single `GpuContext` + tight native `DockSurface[]`, `CrownSurface`, optional `DesktopWidgetsSurface`, and pooled `FlyoutWindow` |
| L1089–3876 | 2,788 | 14-stage main event loop & JSON push | `aurora-app/src/shell/{event_loop,frame_scheduler,audio_events,hook_events,worker_replies,timers}.rs` | Replace JSON change-hash pushing with revision-gated dirty repaints + spring-driven `FrameScheduler` |
| L3910–4733 | 824 | 4 background workers (`fast`, `slow`, `search`, `telemetry`) | `aurora-app/src/workers/{fast,slow,search,telemetry}.rs` | Apply all 4 audited CPU/RAM optimizations (see §6.2) |
| L4734–4936 | 203 | Helpers & 4 unit tests | Co-located in `telemetry.rs` / `topology.rs` | Preserve all regression tests verbatim |

---

## 5. Pure Native GPU Rendering Pipeline (`aurora-render` v2 + `aurora-ui`)

### 5.1 End-to-End Frame Dataflow

```mermaid
flowchart LR
    STATE["State Slices (revision: u64)"] --> LAYOUT["aurora-ui::layout (Single Pass)"]
    DESIGN["aurora-design (ThemeSnapshot + StyleSpec)"] --> LAYOUT
    SPRING["Closed-Form Springs + FrameScheduler"] --> LAYOUT

    LAYOUT --> FRAME["Immutable Retained LayoutFrame"]

    FRAME --> PAINT["D2D 1.3 Paint + Multi-Rect Present1"]
    FRAME --> HIT["HitTree + Pointer/Drag + SetWindowRgn"]
    FRAME --> FOCUS["FocusManager + Keyboard/IME"]
    FRAME --> UIA["Windows UIA (WM_GETOBJECT Providers)"]

    WINRT["WinRT Composition Layer 0 (HostBackdropBrush + Adaptive Limiter + Clip)"] --> COMPOSITE["DWM Hardware Composition"]
    PAINT --> COMPOSITE
```

### 5.2 Ten Core Upgrades in `aurora-render` v2

Building directly on the working `v8.4.9` seed (`device.rs`, `surface.rs`, `painter.rs`, `icons.rs`, `capture.rs`), `aurora-render` v2 adds ten foundational capabilities:

1. **WinRT Composition Optical Glass (`Windows.UI.Composition`):** Initializes a UI-thread `DispatcherQueueController` + `Compositor` + `DesktopWindowTarget` (`ICompositorDesktopInterop`) per transparent `WS_EX_NOREDIRECTIONBITMAP` HWND. Layer 0 renders live `HostBackdropBrush` -> `GaussianBlurEffect` -> `SaturationEffect` -> Rec. 709 Adaptive Luminance Limiter -> geometric clip (`CompositionGeometricClip`); Layer 1 binds the DXGI swapchain (`CreateCompositionSurfaceForSwapChain`) for crisp specular rim, typography, icons, and shadows. Replaces legacy `SetWindowCompositionAttribute` and protects live glass with **`GlassCrashGuard`** (20 s trial marker + `dwm.exe` PID check).
2. **D3D11 / DXGI Device-Loss & Wake Recovery:** Handles `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED`, and `DXGI_ERROR_DEVICE_RESET` deterministically by flushing caches, rebuilding `GpuContext` (with automatic `D3D_DRIVER_TYPE_WARP` fallback), rebinding every `CompositionSurface` + WinRT `DesktopWindowTarget`, and forcing one clean full-surface repaint. Ports `DisplayPowerTracker` (all 3 display power GUIDs: `GUID_CONSOLE_DISPLAY_STATE`, `GUID_SESSION_DISPLAY_STATUS`, `GUID_MONITOR_POWER_ON`) directly into native `ShellOverlayWindow`.
3. **Zero-Allocation `PaintCache`:** Maintains one mutable `ID2D1SolidColorBrush` updated via `SetColor()` (eliminating thousands of COM brush allocations per second), plus bounded LRU caches for `ID2D1LinearGradientBrush` / `ID2D1RadialGradientBrush` (cap 64) and static `ID2D1PathGeometry` shapes (notches, chamfered octagons, arcs, vector glyphs; cap 128).
4. **DirectWrite `TextLayoutCache` & Native IMM32 IME Editing:** Bounded LRU cache (cap 512) of shaped `IDWriteTextLayout` + `DWRITE_TEXT_METRICS`, enabling OpenType tabular numerals (`DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES`), dynamic system locale, color emoji, and exposing `HitTestPoint` / `HitTestTextPosition` + Win32 `WM_IME_COMPOSITION` / `ImmSetCompositionWindow` for native OmniSearch, Notes, Todo, and Settings inputs.
5. **Bounded GPU `IconAtlas` & Off-Thread Icon Looks:** Replaces per-frame `CreateBitmap` uploads and unbounded CPU maps with a bounded GPU texture cache (`<= 256` slots / `<= 12 MB` VRAM). App Icon Looks (`Original`, `Liquid Glass`, `Frosted`, `Monochrome`, `Squircle`, `Minimal Line`) bake **once on a worker thread** into premultiplied BGRA before a single GPU upload.
6. **Immutable Retained `LayoutFrame`:** One layout snapshot per surface revision feeds GPU painting, reverse-Z pointer hit-testing, keyboard focus order, `SetWindowRgn` shells, and UIA fragment trees — guaranteeing zero coordinate drift.
7. **Analytical Closed-Form Springs & VBlank `FrameScheduler`:** Exact frame-rate-independent damped harmonic springs (`60 / 120 / 144 / 240 Hz`) synced via `DwmGetCompositionTimingInfo`, with rest-only pixel snapping (`snap_if_rest` when `vel == 0.0`) and immediate park to kernel sleep (`0` idle frame ticks) when all springs settle.
8. **Multi-Rect Dirty Invalidation (`Present1`):** Tracks up to 8 disjoint dirty rectangles per surface (collapsing to full-frame when area `> 60%` or on resize/theme change). Partial frames push axis-aligned clips, clear only dirty regions with `D2D1_COMPOSITE_MODE_COPY`, repaint intersecting `UiNode`s, and submit `DXGI_PRESENT_PARAMETERS` dirty rects. Static frames execute **0 D2D draw calls**; 1 Hz seconds clock ticks touch only `~80 x 36 DIP`.
9. **Native UI Automation Bridge (`aurora-ui::a11y`):** Handles `WM_GETOBJECT` (`OBJID_CLIENT`) via `UiaReturnRawElementProvider`, exposing `IRawElementProviderFragmentRoot`, `IInvokeProvider`, `IToggleProvider`, `IRangeValueProvider`, `IValueProvider`, and `ISelectionItemProvider` directly from `LayoutFrame` with generation-retired action tokens.
10. **Tight Dynamic Surface Bounds & Pooled `FlyoutWindow`:** Sizes always-resident surfaces strictly to visible strips (e.g., `mon_w x 76 px` Dock, `420 x 64 px` collapsed Crown, `0 px` when hidden) and reuses **one pooled on-demand `FlyoutWindow`** for Tray Context Menus, Jump Lists, Quick Controls, Calendar/Notifications, Folder Stacks, and Window Hubs — slashing DXGI swapchain VRAM by **6–10×** on multi-monitor 4K setups.

---

## 6. Event-Driven Data Plane & Demand-Gated Workers

### 6.1 OS Push-First Event Sources (Zero Polling)

| Subsystem | OS Mechanism (`aurora-win32`) | Idle Cost |
| :--- | :--- | :--- |
| **Audio Volume, Mute & Hot-Swap** | CoreAudio `IAudioEndpointVolumeCallback` + `IMMNotificationClient` + `eCapture` mic sync + BT HFP guard | **0% idle CPU** |
| **Media Playback & Track Changes** | WinRT GSMTC `MediaSessionWatcher` (`CurrentSessionChanged` / `PlaybackInfoChanged` / `MediaPropertiesChanged` / `TimelinePropertiesChanged` — replaced `v8.4.9` 1.5 s polling in `v9.0.0`) | **0% idle CPU** |
| **Camera & Mic Privacy LEDs** | `PrivacyWatcher` via `RegNotifyChangeKeyValue` on `ConsentStore\{microphone,webcam}` | **0% idle CPU** |
| **System Tray Discovery & Menus** | Invisible `Shell_TrayWnd` `WM_COPYDATA` (`SHELLTRAYDATA`) proxy + streaming `#32768` / UIA capture (120 s TTL cache) | **0% idle CPU** |
| **Clipboard Vault** | `AddClipboardFormatListener` (`WM_CLIPBOARDUPDATE`) with secret exclusion (`ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory == 0`) | **0% idle CPU** |
| **Window Lifecycle & Focus** | `SetWinEventHook`, `RegisterShellHookWindow` (`HSHELL_FLASH`), `WH_KEYBOARD_LL` (hotkeys/OSD), dynamic `WH_MOUSE_LL` (enabled only during Alt+Drag, Shift+Drag Snap, or open flyout outside-click watch) | **0% idle CPU** |
| **Display, Power, Session & Explorer** | `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, `WM_WTSSESSION_CHANGE`, `PBT_POWERSETTINGCHANGE` (3 display power GUIDs), `TaskbarCreated` | **0% idle CPU** |

### 6.2 Demand-Gated Coalesced Workers (`DataDemand` Bitflags)

Where Windows provides no push callback, widgets register exact subscriptions via a bitfield (`CLOCK_SEC`, `METRICS_BASIC`, `METRICS_PROCS`, `NETWORK`, `AUDIO_SESSIONS`, `WEATHER`, `MARKET`, `AI_QUOTA`, `LOCAL_AI`, `BLUETOOTH`, `WPN_NOTIFS`, `TEAMS_PRESENCE`). Four audited `v8.4.9` hotspots are eliminated in Wave 2:

1. **Park `MetricsSampler` & Toolhelp32 When Unused:** `GetSystemTimes` / `GlobalMemoryStatusEx` / `GetIfTable2` (NDIS-filtered network Mbps) run **only** when a visible `system` or `network` widget or Telemetry view subscribes; expensive Toolhelp32 top-process enumeration activates **strictly** while the Telemetry process list is open.
2. **Event-Driven GSMTC Media Push:** Replace the `1.5 s` `query_media_session()` polling loop with WinRT session event subscriptions on `aurora-winrt-media`, waking only when playback starts, changes track, or seeks.
3. **Lazy On-Demand BGRA Icon Extraction:** Replace startup eager extraction of ~300 base64 app icons (`build_full_installed_app_catalog(true)`) with fast metadata indexing (`< 15 ms`) + lazy raw BGRA decoding into the bounded GPU `IconAtlas` as rows become visible.
4. **Bounded COM Worker Pool & Display-Off Suspension:** Replace ad-hoc OS thread spawning in `aurora-bg-slow` with a bounded 2–4 thread COM pool; suspend all coalesced slow pollers (Weather, opt-in Market, opt-in DPAPI AI Quota, Bluetooth `cfgmgr32`, DDC/CI `BrightnessController` RAII `Arc`) automatically whenever the display is off or session is locked.

### 6.3 Scaling to 60+ Native Widgets

Every Dock chip (`trait DockWidget`) and Desktop card (`trait DesktopWidget`) in `aurora-widgets` is a lightweight Rust struct declaring its `DataDemand`, `HardwareNeed`, and `ShrinkPriority`. Disabled or hidden widgets allocate **zero runtime buffers, zero OS threads, and zero timers** — allowing the catalog to expand from today's 35 widgets (16 Dock + 19 Desktop) to **60+ simultaneously active native widgets** inside a `<= 45 MB` RAM ceiling.

---

## 7. Process, Lifecycle, Focus & Recovery Architecture

### 7.1 Process Topology

```text
User Session (Standard User — requestedExecutionLevel level="asInvoker", ZERO UAC)
├── aurora.exe (Main Resident Shell — Single Instance: Global\ProjectAuroraV3SingleInstance)
│   ├── UI Thread (STA): Single GpuContext + WinRT Compositor + MsgWaitForMultipleObjectsEx
│   │   ├── DockSurface[0..N] (Per-Monitor tight strip, PerMonitorV2 DPI)
│   │   ├── CrownSurface (Dynamic Island tight strip)
│   │   ├── DesktopWidgetsSurface (Optional HWND_BOTTOM click-through layer)
│   │   └── Pooled FlyoutWindow + OmniSearch Modal + Transient OCR/Snap Overlay
│   └── Parked/Demand-Gated Background Workers (fast, slow COM pool, search, winrt-media, privacy, hooks)
├── aurora.exe --watchdog-pid <PID> (Zero-CPU Recovery Watchdog: K32EmptyWorkingSet + WaitForSingleObject(INFINITE))
└── aurora.exe --studio [On-Demand ONLY] (Pure Native Settings Studio; 0 MB when closed; IPC/file sync with main host)

msedgewebview2.exe: 0 PROCESSES (v9.0.0 Shipped)
```

### 7.2 Safety-Critical Shell, AppBar & Recovery Invariants

1. **Zero `explorer.exe` Tampering:** Never injects DLLs into, suspends, or terminates `explorer.exe`, and never mutates `StuckRects3`.
2. **Deterministic Three-Layer Taskbar Recovery ([ADR-011](docs/ADR/ADR-011-Runtime-Native-Taskbar-Suppression-And-Watchdog.md)):**
   - *Layer 1 (In-Process):* Clean shutdown and fatal-error handlers restore `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` visibility and snapshotted `SHAppBarMessage(ABM_SETSTATE)` flags, writing `clean_exit.flag` only after clean teardown.
   - *Layer 2 (Watchdog Subprocess):* `aurora.exe --watchdog-pid <PID>` blocks at 0% CPU on `WaitForSingleObject(INFINITE)` and restores the native taskbar in `< 100 ms` if `aurora.exe` dies without `clean_exit.flag`.
   - *Layer 3 (Offline & Safe Mode):* `aurora.exe --restore-taskbar`, `Restore-Windows-Taskbar.cmd`, `aurora.exe --safe-mode`, `Start-Aurora-SafeMode.cmd`, and `StartupCrashSentinel` (automatic Safe Mode after 3 consecutive unclean boots via `boot_sentinel.json`).
3. **Display-Wake, `TaskbarCreated` & Fullscreen Coexistence (Preserving Wave-1 Hardening):**
   - `monitors.rs` filters transient degenerate wake monitors (`is_real_valid_monitor`, `MIN_VALID_MONITOR_WIDTH = 320`, `MIN_VALID_MONITOR_HEIGHT = 200`, never calling `SHAppBarMessage` against synthetic `PRIMARY_FALLBACK` coordinates).
   - `appbar.rs` enforces `WorkAreaReconciler` (circuit-breaker + exponential backoff: max 3 attempts, 2.5 s -> 30 s cap, 10 s healthy reset) and ignores work-area-only diffs (`display_topology_changed`) + `1500 ms` dock-recreate debounce so display wake never oscillates.
   - `ABN_FULLSCREENAPP` never hides the AppBar slot in ways that reset `rcWork` behind fullscreen video players, while `analyze_fullscreen_and_dodge_with_grace` distinguishes true F11/borderless/D3D fullscreen from normal maximized windows and ignores `LockApp`/`LogonUI`.
   - On `TaskbarCreated` (after an `explorer.exe` restart), Aurora automatically re-attaches AppBar reservations, tray proxy Z-order, and taskbar suppression.
4. **Non-Blocking Focus & Input Integrity:** Zero `AttachThreadInput`; `WS_EX_NOACTIVATE` remains set on resting Dock/Crown surfaces and toggles off strictly while an editable field (OmniSearch, Notes, Todo) holds focus; Turkish `AltGr` (`VK_RMENU`) is strictly excluded from Alt+Drag; `Alt+Tab` preserves `VK_MENU` integrity; outside-clicking any popup dismisses it on the first click and restores prior foreground focus.

---

## 8. Storage, Security & Continuity Boundaries

All user state lives strictly under `%LOCALAPPDATA%\ProjectAurora\` with **100% upgrade continuity** from `v2.x` and `v8.4.9` into `v9.0`:
- **`data\`:** `shell_settings.json`, `widgets_layout.json`, `aurora.db` (WAL SQLite: pinned shortcuts, workspace profiles, notification history, KV state), `clipboard_vault.db` (WAL SQLite, secret-excluded) + `clip_images\` (image attachments), `ai_vault.dpapi` (Windows DPAPI `CryptProtectData` with `CRYPTPROTECT_UI_FORBIDDEN`), `scratchpad.txt`, `agenda_notes.json`, `drop_shelf.json`, `search_frecency.json`, `boot_sentinel.json`, `glass_guard.json` (`GlassCrashGuard`), `clean_exit.flag`.
- **`logs\`:** Daily privacy-sanitized JSONL (`aurora-YYYYMMDD.jsonl`, 14-day auto-pruning; never logs clipboard text, notification bodies, personal filenames, or API keys).
- **`cache\`:** Transient `wpn_snap\` only in `v9.0` (`cache\ui\` and `cache\wv2_rs\` are permanently eliminated).
- **Security Invariants:** Full threat model, HTTPS allowlist + SemVer + SHA-256 + `WinVerifyTrust` updater, `sanitize_backup_bundle`, `runOmniCommand` isolation, and ephemeral 128-bit CSPRNG LAN QR AirDrop rules are governed by [SECURITY.md](SECURITY.md) and [PRIVACY.md](PRIVACY.md).

---

## 9. Concrete Performance Measurements & Verification Protocol

### 9.1 Historical Baseline (`v8.4.9`) vs. Live Measured `v9.0.0 Pure Native`

*`v9.0.0` measured environment: Windows 11 x64 (`Build 26320`, `2560x1440`, NVIDIA GeForce RTX 3070 Ti Laptop GPU — driver `32.0.15.9186`, 20 logical CPUs), 10 s steady-state windows measured via `aurora-xtask bench` against `--release` `aurora.exe` (`.reports/bench-v9-standard.json`, `.reports/bench-v9-66widgets.json`).*

| Metric | Measured Baseline (`v8.4.9`) | Engineering Target (`v9.0` Ideal/iGPU) | Measured `v9.0.0` (Standard Shell) | Measured `v9.0.0` (85 Live Widgets) |
| :--- | :--- | :--- | :--- | :--- |
| **`msedgewebview2.exe` Processes** | 1 shared env (multiple Chromium procs) | **`0` processes** | **`0`** (`0.00 MB`) | **`0`** (`0.00 MB`) |
| **Idle WorkingSet RAM** | **53.0 MB** (`aurora.exe` 8.0 MB + WebView2 45.0 MB) | `15–25 MB` (std) · `<= 45 MB` (60+ widgets) | **`58.34 MB`** *(Private `58.07 MB`)*\* | **`65.57 MB`** *(+7.23 MB for 85 widgets)*\* |
| **Idle CPU** | **0.052%** | **`< 0.1%`** | **`0.0078%`** *(PASS)* | **`0.0234%`** *(PASS)* |
| **Open Kernel Handles** | — | Bounded | **`561`** | **`575`** *(+14 across 85 widgets)* |
| **Launch-to-First-Frame** | Crown `40 ms` · Dock `72 ms` (post-WebView2 env) | `< 250–300 ms` warm | **`319.49 ms`** *(cold launch + D3D11)* | **`399.67 ms`** *(cold launch + 85 widgets)* |
| **Settings Studio Idle RAM (Closed)** | Coupled inside shared WebView2 | **`0 MB`** | **`0 MB`** *(separate `--studio`)* | **`0 MB`** |
| **Local UI / WebView2 Disk Cache** | `cache/ui/` + `cache/wv2_rs/` | **`0 bytes`** | **`0 bytes`** | **`0 bytes`** |
| **Release Binary Sizes** | `8.86 MiB` `aurora.exe` · `~3.7–3.98 MiB` setup | Lean single-file | **`7.41 MiB` `aurora.exe`** | **`3.96 MiB` `aurora-setup.exe`** |

> \* **Hardware WorkingSet Attribution:** On discrete NVIDIA RTX 3070 Ti hardware, NVIDIA's Direct3D 11 user-mode driver (`nvwgf2umx.dll` + `nvgpucomp64.dll`) maps ~45 MB into any hardware D3D11/D2D process. Enabling all **85 live native widgets** simultaneously adds only **`+7.23 MB`** (`~85 KB`/widget) and `+14` handles while maintaining **`0.0234%` idle CPU** and **`0` WebView2 processes**.

### 9.2 Target Memory Budget Breakdown (`v9.0 Pure Native`)

| Subsystem Component | Target WorkingSet Allocation | Enforcement Lever |
| :--- | ---: | :--- |
| `aurora.exe` binary pages + Rust core heap | `6–10 MB` | Zero `1.66 MB` HTML assets, zero JSON DTO buffers, zero base64 icon strings |
| DXGI swapchains (1–2 monitors, 1440p) | `4–8 MB` | Tight dynamic strip bounds + single pooled on-demand `FlyoutWindow` |
| GPU `IconAtlas` & `TextLayoutCache` | `2–5 MB` | Strict LRU caps (`256` icon slots / `512` text layouts) + lazy BGRA decoding |
| Desktop Widgets `HWND_BOTTOM` layer *(optional)* | `+3–8 MB` (`0 MB` when disabled) | Single tight-dirty DirectComposition surface, occlusion pause |
| On-Demand `aurora-settings` Studio *(only while open)* | `0 MB` idle (`+10–14 MB` open) | Dedicated process/window torn down immediately on close |
| **Total Standard Idle (Dock + Crown)** | **`15–25 MB` (`<= 25 MB` ceiling)** | Verified automatically in `aurora-xtask bench` |
| **Total 60+ Active Widgets** | **`28–35 MB` typical (`<= 45 MB` ceiling)** | Demand-gated pollers + zero per-widget threads/processes |
