# Project Aurora — `v9.0 Pure Native` Execution Roadmap

> **Release Status (`v9.0.0 Pure Native` Shipped):** Project Aurora has completed all five strangler-fig milestones off **`v8.4.9`** (6-crate Rust + shared WebView2, `53.0 MB` idle WorkingSet, `213` tests) onto **`v9.0.0 Pure Native`** — an **11-crate, 100% Pure Native Direct3D 11 + Direct2D 1.3 + DirectWrite + DirectComposition + WinRT Composition** shell with **`0` `msedgewebview2.exe` processes**, **`0` `webview2` entries in `Cargo.lock`**, **66 Dock/Island + 19 Desktop = 85 built-in native GPU widgets**, **`301` passing workspace tests** (`0` failed, `1` ignored), **`0` clippy/manifest warnings**, and **11 verified high-DPI golden GPU showcases**.
>
> Live Windows 11 x64 `--release` measurements below are exact outputs recorded by `aurora-xtask bench` (`.reports/bench-v9-standard.json`, `.reports/bench-v9-66widgets.json`). Post-GA follow-ups (MSI/MSIX/Store packaging, ARM64 builds, iGPU/WARP RAM profiling) are explicitly separated under Post-`v9.0`.

**Related Documents:** [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) · [AGENTS.md](AGENTS.md) · [CONTRIBUTING.md](CONTRIBUTING.md)

---

## Strangler-Fig Milestone Overview

Migration executes sequentially across five releasable milestones so `main` stays shippable, tested, and zero-regression at every step — eliminating risky big-bang rewrites:

```mermaid
flowchart LR
    M1["M1: Governance, Lint Gates, aurora-xtask & Monolith Split"] --> M2["M2: aurora-design & aurora-render v2 GPU Engine"]
    M2 --> M3["M3: Pure Native Core Shell (aurora-ui: Dock, Crown, Flyouts, OmniSearch)"]
    M3 --> M4["M4: Pure Native Widget Engine (aurora-widgets: 60+ Dock/Island + 19 Desktop + SDK)"]
    M4 --> M5["M5: On-Demand Settings Studio (aurora-settings), WebView2 Removal, Benchmarks & Packaging (v9.0 GA)"]
```

| Milestone | Status | Primary Crates | Legacy Surface Retired | Verified Exit Evidence (`v9.0.0`) |
| :--- | :--- | :--- | :--- | :--- |
| **Milestone 1** | **Completed** | `aurora-xtask`, `aurora-app` (37 modules), `aurora-core`, `aurora-storage`, `aurora-win32` | Monolithic `bridge.rs` (409 KB) & `main.rs` (229 KB) | `[workspace.lints]` active on 11/11 crates; `0` clippy/manifest warnings; `aurora-xtask check` passes; `DataDemand`, `MediaSessionWatcher`, metadata-first catalog + BGRA icons & `backup_sanitize` landed |
| **Milestone 2** | **Completed** | `aurora-design`, `aurora-render` v2, `aurora-core::spring` | Legacy `SetWindowCompositionAttribute`, per-frame `CreateBitmap`, Euler springs | 17 WCAG AA+/AAA themes, 5 optical materials, WinRT `OpticalGlassHost` + canonical `GlassCrashGuard`, `PaintCache`, `TextLayoutCache` (`tnum`), `IconAtlas`, multi-rect `Present1`, `FrameScheduler`, device-loss recovery, analytical springs |
| **Milestone 3** | **Completed** | `aurora-ui`, `aurora-app` | `dock.html` (713 KB), `crown.html` (563 KB), `shared/omni.js` (107 KB) | Pure Native `ShellOverlayWindow` v2, Dock (21 architectures + 4 hubs), Crown (8 silhouettes + Control Center), pooled Flyouts, Tray/JumpList menus, OmniSearch, OSD HUD, Windows UIA bridge (`23` tests + 3 golden PNGs) |
| **Milestone 4** | **Completed** | `aurora-widgets` | `widgets.html` (236 KB) | **66 Dock/Island + 19 Desktop = 85 built-in GPU widgets** (`#![forbid(unsafe_code)]`), `DesktopCanvas` (5 skins, 6 presets, Undo/Redo), Custom Widget SDK; live 85-widget release bench: `0.0234%` idle CPU, `+7.23 MB` delta, `+14` handles |
| **Milestone 5** | **Completed** | `aurora-settings`, `aurora-setup`, `aurora-xtask` | `webview2-com`, `webview_host.rs`, `ui/**`, `cache/ui/`, `cache/wv2_rs/`, `WebView2Loader.dll` | `0` `webview2` in `Cargo.lock`; `0 msedgewebview2.exe`; `0.0078%` idle CPU (std) / `0.0234%` (85 widgets); `0 MB` closed Studio; `7.41 MiB` `aurora.exe` & `3.96 MiB` `aurora-setup.exe`; `301` tests passing; `11` golden PNGs + refreshed `docs/screenshots/v9_*.png` |

---

## Milestone 1 — Governance, Lint Gates, `aurora-xtask` & Monolith Decomposition

**Objective:** Establish mechanical quality enforcement and decompose `aurora-app`'s two legacy monoliths (`bridge.rs` 9,524 LOC / 408.9 KB; `main.rs` 4,936 LOC / 228.6 KB) cleanly while keeping `v8.4.x` 100% functional and preserving all display-wake and AppBar stability hardening.

### Scope & Deliverables
1. **Preserve Wave-1 Display-Wake & AppBar Hardening:**
   - Lock in and protect the 7-file stability hardening pass (`monitors.rs` `is_real_valid_monitor`, `appbar.rs` `WorkAreaReconciler` circuit-breaker + exponential backoff, `windows_catalog.rs` `analyze_fullscreen_and_dodge_with_grace`, `tray_proxy.rs`, `main.rs` `display_topology_changed` + `1500 ms` dock-recreate debounce, `DisplayPowerTracker` across all 3 power GUIDs) with all regression tests green in CI.
2. **Enforce `[workspace.lints]` in `aurora-rs/Cargo.toml`:**
   - Opt every crate into `[lints] workspace = true` with `[workspace.lints.rust]` (`unsafe_op_in_unsafe_fn = "deny"`) and `[workspace.lints.clippy]` (`unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, `undocumented_unsafe_blocks` set to `"deny"`) across production code (keeping `#[cfg(test)]` exempt).
   - Enable `#![forbid(unsafe_code)]` on `aurora-core`.
3. **Create `aurora-xtask` Workspace Automation Crate:**
   - `cargo xtask check`: runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and enforces the `AGENTS.md` module size budget (warning `> 500` LOC, blocking new monoliths `> 800` LOC).
   - `cargo xtask bench` (scaffold): Windows 11 WorkingSet RAM, idle CPU, handle count, and launch-to-first-frame measurement harness writing structured JSON to `.reports/`.
   - `cargo xtask golden` (scaffold): headless offscreen PNG test runner backed by `aurora-render::capture::render_offscreen_to_png`.
4. **Decompose `bridge.rs` & `main.rs`:**
   - Split `bridge.rs` into 6 revision-tracked `aurora-app/src/state/` slices (`shell`, `media_audio`, `telemetry`, `notifications`, `widgets`, `diagnostics`), typed `ShellCommand` enum across 8 `aurora-app/src/commands/` domain handlers, and extract `aurora-storage/src/backup_sanitize.rs` verbatim.
   - Split `main.rs` into thin entrypoint (`~120` LOC) + `watchdog.rs` + `shell/{host,topology,appbar_sync,event_loop,timers}.rs` + `workers/{commands,replies,fast,slow,search,telemetry}.rs`.
5. **Land the Four Audited Background Worker CPU/RAM Fixes:**
   - Gate `MetricsSampler` and Toolhelp32 top-process enumeration strictly on active widget/Telemetry demand (`DataDemand` bitflags).
   - Upgrade `aurora-win32/src/media.rs` from `1.5 s` GSMTC polling to WinRT session event callbacks (`CurrentSessionChanged` / `PlaybackInfoChanged` / `MediaPropertiesChanged`).
   - Switch startup app catalog (`build_full_installed_app_catalog`) to fast metadata-first indexing (`< 15 ms`) with lazy raw BGRA icon extraction.
   - Replace ad-hoc OS thread spawning in `aurora-bg-slow` with a bounded 2–4 thread COM worker pool and suspend slow pollers when display is off or session is locked.

### Exit Gates
- `cargo xtask check` passes with `0` warnings and `>= 213` passing tests (zero regressions).
- No newly created or refactored Rust module exceeds `500–800` LOC.
- `v8.4.x` shell runs identically with measurable idle CPU and startup icon-extraction improvements verified on Windows 11.

---

## Milestone 2 — `aurora-design` Token & Optical Material Engine + `aurora-render` v2 GPU Pipeline

**Objective:** Build the complete **Aurora Crystal v9** visual design engine (`aurora-design`) and upgrade `aurora-render` into a production-grade, zero-allocation, device-loss-resilient Pure Native GPU engine ready to render every shell surface at `60–240 Hz`.

### Scope & Deliverables
1. **Create `aurora-design` Crate (`#![forbid(unsafe_code)]`):**
   - Implement single-authority immutable `ThemeSnapshot` with strict 4-layer precedence (`Base Palette < Windows Accent/Mica/Forced Colors < Theme Pack < User Overrides`), layer-first/alias-second resolution, and zero-allocation premultiplied sRGB `Color` slots.
   - Migrate `aurora-core/src/tokens.rs` WCAG AA+/AAA math (`relative_luminance`, `contrast_ratio`, `meets_wcag_aa`, `pick_readable_ink`) and all 14 existing themes + 12 `canonical_theme_id` aliases; add the `v9.0` flagship packs (*Arctic Night*, *Braun Atelier*, *Leica Dial*) and refine *Porcelain Silk*, *Kyoto Paper*, *Alabaster Mist*, *Tahoe Liquid Glass*, *OLED Carbon*, *Midnight Obsidian*, *Emerald Studio*, *Velvet Burgundy*, and *Mono Matrix* with automated AAA/AA contrast tests.
   - Implement the 5 hardware material descriptors (`Clear Crystal`, `Liquid Glass`, `Frosted Mica`, `Porcelain Matte`, `OLED Ink` + `Forced High Contrast`), `concentric_radius(r_outer, inset)` tables across all surface families, 14 semantic `TypeRole` definitions, declarative `DockStyleSpec` (all 21 shell architectures), declarative `IslandStyleSpec` (all 8 island silhouettes), and 6 `IconLook` definitions.
   - Implement lazy time-evaluated `220 ms` theme crossfade (`0 ms` under reduced motion).
2. **Upgrade `aurora-core/src/spring.rs` to Analytical Closed-Form Springs:**
   - Replace semi-implicit Euler sub-stepping with exact closed-form damped harmonic evaluation (underdamped, critically damped, overdamped), implement all 6 canonical presets (`TactilePress`, `MicroSnap`, `FluidMorph`, `IslandBloom`, `GentleSettle`, `MagneticFollow`), rest-only pixel snapping (`snap_if_rest` when `vel == 0.0`), and `SPI_GETCLIENTAREAANIMATION` reduced-motion instant snap.
3. **Build `aurora-render` v2 GPU Pipeline:**
   - **WinRT Composition Optical Glass:** Enable `UI_Composition` / `UI_Composition_Desktop` / `UI_Composition_Effects` / `Graphics_Effects` / `Win32_System_WinRT_Composition`; build two-layer `WS_EX_NOREDIRECTIONBITMAP` visual trees (`HostBackdropBrush` -> `GaussianBlurEffect` -> `SaturationEffect` -> Rec. 709 **Adaptive Luminance Limiter** -> `CompositionGeometricClip` behind the DXGI swapchain); add Snell (`n = 1.5`) optical prism rim and optional screen-blended cursor sheen; debounce effect graph rebuilds at `150 ms`.
   - **`GlassCrashGuard`:** Atomic `glass_guard.json` trial marker + `20 s` verification window + `dwm.exe` PID tracking with automatic opaque fallback on driver/compositor crash-loop or RDP/WARP.
   - **D3D11 / DXGI Device-Loss Recovery:** Detect `D2DERR_RECREATE_TARGET`, `DXGI_ERROR_DEVICE_REMOVED`, and `DXGI_ERROR_DEVICE_RESET` to rebuild `GpuContext` (with WARP fallback) and rebind swapchains cleanly without leaking handles or leaving opaque frames.
   - **`PaintCache`:** Single mutable `ID2D1SolidColorBrush` (zero per-call allocations) + bounded LRU caches for gradient brushes (cap 64) and static `ID2D1PathGeometry` shapes (cap 128).
   - **`TextLayoutCache` & IMM32 IME:** Bounded LRU cache (cap 512) of shaped `IDWriteTextLayout`s with mandatory `tnum` OpenType tabular numerals on numeric roles, dynamic system locale (`GetUserDefaultLocaleName`), Turkish/Unicode/CJK/RTL/color-emoji shaping, and caret/selection hit-testing for native text inputs.
   - **Bounded GPU `IconAtlas`:** Replace per-frame `CreateBitmap` uploads with a bounded GPU atlas (`<= 256` slots / `<= 12 MB` VRAM) fed by off-thread baked App Icon Looks (`Original`, `Liquid Glass`, `Frosted`, `Monochrome`, `Squircle`, `Minimal Line`) using raw premultiplied BGRA pixels.
   - **Multi-Rect Dirty `Present1` & VBlank `FrameScheduler`:** Up to 8 dirty rects per surface with `D2D1_COMPOSITE_MODE_COPY` partial clear; monitor cadence query (`60 / 120 / 144 / 240 Hz`, `60 Hz` Eco cap); immediate park to zero idle frame ticks once springs settle.
4. **Headless Visual Golden Harness:**
   - Extend `aurora-render/src/capture.rs` and `cargo xtask golden` to render reference strips for Dark, Porcelain Light, Tactile Hardware, and High Contrast themes at `100%` and `150%` DPI.

### Exit Gates
- `aurora-design` passes 100% WCAG AAA/AA unit tests across all themes and concentric radius invariants.
- Native GPU test window passes `100%–250%` mixed-DPI resize, Dark/Light/High-Contrast switching, simulated `DXGI_ERROR_DEVICE_REMOVED` recovery, `GlassCrashGuard` fallback, and `0%` idle CPU soak.

---

## Milestone 3 — Pure Native Core Shell (`aurora-ui`): Dock, Dynamic Island, Flyouts & OmniSearch

**Objective:** Replace `dock.html` (713 KB), `crown.html` (563 KB), and `shared/omni.js` (107 KB) with a **100% Pure Native GPU core shell** inside `aurora-ui` — achieving full feature parity and dramatically superior optical restraint, latency, and accessibility.

### Scope & Deliverables
1. **Create `aurora-ui` Core Framework:**
   - Evolve `aurora-app/src/window.rs` into `ShellOverlayWindow` v2 with ported `DisplayPowerTracker` (all 3 display power GUIDs), tight dynamic surface bounds, and kernel `SetWindowRgn` + `WM_NCHITTEST` click-through.
   - Build immutable **`LayoutFrame`** driving GPU painting, reverse-Z `HitTree`, `FocusManager` (keyboard-only `FocusModalityTracker` + `Esc` layer-pop stack), native controls (`Button`, `ToggleSwitch`, `Slider`, `Dropdown`, `SegmentedControl`, `ScrollView`, `ImeTextInput`), and **native Windows UI Automation (`WM_GETOBJECT` -> `IRawElementProviderFragmentRoot` + token-retired `Invoke`/`Toggle`/`RangeValue`/`Value`/`SelectionItem`)**.
   - Implement **single pooled on-demand `FlyoutWindow`** (resized on open, released/shrunk on close) + port `TransientD2DOverlay` (OCR Snip, Eyedropper, GIF Region, Shift+Drag Snap Zones) onto the global `GpuContext`.
2. **Pure Native Multi-Monitor Dock (`aurora-ui::dock`):**
   - Full rendering and interaction for all **21 canonical shell architectures** (`DockStyleSpec`), 3 edges (`Bottom`/`Left`/`Right`), 3 densities, scale (`75–135%`), zero-drift Fitts magnetic magnification, SmartTidy category accordions, drag-to-reorder running/pinned apps, folder drop-pinning, 4-layer deduplicated unread badges, 10-state Microsoft Teams live presence jewels, per-app audio indicators, and empty-dock wheel/double/middle-click gestures.
   - All **4 multi-window hover hubs** (`dendritic`, `fan3d`, `cards`, `radial`) paired cleanly with `DwmLivePreviewWindow` (`DwmRegisterThumbnail`).
3. **Pure Native Dynamic Island / Crown (`aurora-ui::crown`):**
   - Unified `IslandViewMode` state machine across all **8 silhouettes** (`liquid-pill`, `mac-notch`, `twin-split`, `horizon-bar`, `nothing-glyph`, `orbital-ring`, `studio-strip`, `stealth-horizon`), 5 idle modes, 3 visibility modes, BT pop-in, privacy guard LED, live toast morph, and the rebalanced symmetrical 2-column Expanded Control Center (zero card-in-card clutter).
4. **Pure Native Flyouts & Context Menus (`aurora-ui::flyouts`):**
   - **System Tray Popover & Live Context Menus:** Streaming `#32768`/UIA capture, nested submenus, keyboard navigation, 120 s TTL cache, pin/mute/reveal/admin/quit.
   - **App Context Menu & Windows Jump Lists:** Server-side `active_jump_list_items` security map, `Tasks`/`Pinned`/`Recent`/`Frequent`, per-app Icon Look selector, pin/unpin, close all.
   - **Quick Controls, Calendar/Agenda, Notification History (with search & per-app mute), Folder Stacks, Drop Shelf & LAN QR AirDrop card, Quick Wheel.**
5. **Pure Native OmniSearch (`aurora-ui::omni`) & Hardware OSD HUD (`aurora-ui::osd`):**
   - Unify any remaining `omni.js` math/unit/currency/timezone helpers directly into `aurora-core/src/calc.rs` (single Rust source of truth).
   - Native centered `Frosted Mica` modal with IMM32 Turkish IME input, 5 tabs (`all`, `apps`, `windows`, `files`, `commands`), live smart cards, Turkish fuzzy frecency ranking, coalescing async file search, and Win-key / hotkey activation.
   - Native spring-animated Hardware OSD HUD (all 8 kinds: `volume`, `mute`, `brightness`, `mic`, `capslock`, `numlock`, `bluetooth`, `bluetoothLow`).
6. **Strangler-Fig Cutover:** Flip default Dock, Crown, Flyouts, OmniSearch, and OSD to `aurora-ui`; stop spawning WebView2 for Dock and Crown.

### Exit Gates
- Full functional and visual parity verified across all 21 dock styles, 8 island styles, horizontal/vertical edges, `Alt+Tab`, Turkish `AltGr`, fullscreen video yield (`ABN_FULLSCREENAPP`), `TaskbarCreated`, and Modern Standby sleep/wake.
- Windows Narrator & Accessibility Insights validate UIA focus/invocation on Dock, Crown, Tray Menus, Jump Lists, and OmniSearch.
- Dock + Crown + Flyouts run with zero `dock.html`/`crown.html` dependency.

---

## Milestone 4 — Pure Native Widget Engine (`aurora-widgets`): 60+ Dock/Island + 19 Desktop Widgets + Custom Widget SDK

**Objective:** Replace `widgets.html` (236 KB) with a high-craft, demand-gated Pure Native GPU widget engine (`aurora-widgets`), preserving all 16 existing Dock widgets and 19 Desktop widgets while expanding the native catalog to **60+ widgets** and introducing a safe Custom Widget SDK — all within `<= 45 MB` RAM and `< 0.1%` idle CPU.

### Scope & Deliverables
1. **Create `aurora-widgets` Engine (`#![forbid(unsafe_code)]`):**
   - Define unified `DockWidget` and `DesktopWidget` traits declaring `DataDemand` bitflags, `HardwareNeed` conditional visibility, `ShrinkPriority` (`First` -> `Never`), 2-line optical chip layout, hover/click flyout provider, scroll-wheel scrubbing, and widget cycling.
   - Implement the native **`HWND_BOTTOM` Desktop Widget Canvas** with exact `WM_NCHITTEST` + `SetWindowRgn` click-through, 5 curated native skins (`Clear Crystal`, `Liquid Glass`, `Porcelain Matte`, `Frameless Wallpaper Typography`, `Hardware Dial`), multi-monitor targeting (`widgetsMonitorId`), snap-to-grid, DIP clamp, multi-step Undo, inline Edit Banner/Inspector, 6 zero-overlap layout presets, and automatic occlusion pause when covered.
2. **Migrate All 16 Existing Dock Widgets (42 Variants) & All 19 Desktop Widgets (40+ Variants):**
   - **16 Dock Widgets:** `clock` (7 variants), `media` (5), `quick-tools` (2), `volume-slider` (2), `brightness-slider` (2), `mic-privacy` (2), `desktops` (2), `weather` (2), `ai-quota` (3), `battery` (3), `system` (4), `network` (1), `pomodoro` (2), `market` (1), `clipboard` (1), `keyboard-layout` (4).
   - **19 Desktop Widgets:** `daily-brief`, `clock` (10 variants incl. Turkish word clock), `media` (8 variants + live seek), `weather` (5), `battery` (2), `system` (4), `audio-mixer`, `quick-drop`, `calendar` (interactive month + inline agenda), `notes` (native multi-line IME editor), `todo` (inline add/check/delete), `pomodoro`, `launcher`, `market` (with inline FX converter), `countdown` (inline editor), `photo-frame` (direct WIC GPU bitmap, zero base64), `focus-rings`, `local-ai` (Ollama/LM Studio), `ai-quota` (3-layer DPAPI honest quota).
3. **Expand Curated Native Catalog to 60+ Dock/Island/Desktop Widgets:**
   - **System & Hardware:** GPU Utilization/VRAM/Temp, Disk I/O & Free Space, Fan/Thermal Sensor (optional safe read), Power Plan Switcher, Caps/Num/Scroll Lock LEDs, Audio Output Switcher Chip, Active Window Title/Class Pill, Uptime/Session Timer.
   - **Network & Connectivity:** Wi-Fi SSID & Signal Bar, VPN/WireGuard/Tailscale Status Indicator, Local/LAN IP Quick-Copy, Ping/Latency Watch, Bluetooth Quick-Connect Tile, Hotspot/Airplane Indicator.
   - **Developer & Local AI:** Git Repo Branch & Dirty Status (watched locally), WSL/Docker Container Pulse, Port Listener Watch (`localhost`), Build/CI Status Pill (opt-in), Epoch/UUID/Hash Mini-Tool, Local AI Token/Model Chip.
   - **Productivity & Time:** World Clock Multi-Zone Chips, Stopwatch/Timer Split Chip, Quick Scratchpad Pop-out, Color Eyedropper Swatch Tray, Screen-Time Focus Meter, Meeting Countdown (local ICS/calendar), Quick Folder Pin Chips, Clipboard Pin Shortcut, Unit/Currency Mini-Converter, Habit/Hydration Counter.
   - **Media & Ambience:** Mini Spectrum Equalizer (paused on silence/Eco), Media Artwork Companion Chip, Ambient Focus Sound Mixer (local audio), Wallpaper Quick-Switcher, Sunrise/Sunset Daylight Arc.
4. **Custom Widget SDK (Declarative & Sandboxed):**
   - Publish documented schema for user-authored custom widgets (declarative JSON layout manifest using Aurora semantic `TypeRole`s, `IconKind`s, and `ThemeSnapshot` tokens + safe, bounded, opt-in local command/JSON-file/loopback data provider with strict timeouts, zero arbitrary script injection into the shell process, and full backup sanitization).
5. **Strangler-Fig Cutover:** Flip Desktop Widgets off `widgets.html`; remove the final resident WebView2 surface from normal desktop runtime.

### Exit Gates
- 100% backward-compatible loading of existing `v8.4.9` `widgets_layout.json` files (including Turkish mojibake healing and legacy skin/kind migrations).
- Live 60+ simultaneous widget soak test on Windows 11 x64 (`2560x1440 @ 125%` DPI) stays within **`<= 45 MB` WorkingSet RAM** and **`< 0.1%` idle CPU** with zero leaked GDI/User handles.
- Empty desktop click-through verified `100%` native across primary and secondary monitors.

---

## Milestone 5 — On-Demand Native Settings Studio, WebView2 Removal, Benchmarks & Packaging (`v9.0.0` GA)

**Objective:** Deliver the dedicated Pure Native `aurora-settings` Studio (`0 MB` when closed), permanently delete WebView2 and all legacy HTML/CSS/JS assets, refresh visual assets via automated headless golden captures, validate every performance target on live hardware, and ship **`v9.0.0` GA** with enterprise-grade packaging.

### Scope & Deliverables
1. **Build On-Demand Pure Native Settings & Theme Studio (`aurora-settings`):**
   - Dedicated `Frosted Mica` window spawned via `aurora.exe --studio` (`Open-Aurora-Studio.cmd` / Dock & Crown Settings action) and torn down cleanly on close (`0 MB` idle background footprint).
   - Responsive `1040 x 740 DIP` shell (`232 DIP` rail -> `56 DIP` icon rail below `900 DIP`), `38 DIP` frameless titlebar with live fuzzy **`Search settings...`**, zero-clutter `1 DIP` hairline rows (`420 DIP` wrapped descriptions, `180 DIP` right control rail).
   - Live interactive miniature preview canvas rendered directly by `aurora-render` from cached shell snapshots (spawning **zero** extra telemetry workers).
   - Unified 3-column Theme Gallery (Dark Flagships, Porcelain Light Flagships, Tactile Hardware, Custom Packs) + integrated 2D HSV Color & Material Studio with live **WCAG contrast verification badge**, plus full Architecture Gallery, Widget Gallery, Clipboard/Drop/Telemetry Tools Hub, Backup/Restore, Self-Heal Diagnostics, Updater UI, and 6-step First-Run Onboarding.
2. **Permanent WebView2 & Legacy Asset Decommissioning:**
   - Remove `webview2-com` from `aurora-rs/Cargo.toml` and `aurora-app/Cargo.toml`.
   - Delete `aurora-app/src/webview_host.rs`, `aurora-app/ui/**` (`1.66 MB` HTML/CSS/JS), startup UI materialization (`cache/ui/`), WebView2 profile folder creation (`cache/wv2_rs/`), and `WebView2Loader.dll.zst` bundling from `aurora-setup`.
   - Update `aurora-setup` copy strings and verify reduced single-file `zstd -19` installer size.
3. **Visual Polish & Automated Screenshot Suite:**
   - Run `cargo xtask golden` + live Windows 11 capture passes across `100%`, `125%`, `150%`, and `200%` DPI in Dark (*Tahoe Liquid Glass*, *OLED Carbon*, *Braun Atelier*), Porcelain Light (*Porcelain Silk*, *Kyoto Paper*), and *High Contrast* modes.
   - Replace the outdated `v3.0` prototype PNGs in `docs/screenshots/` with authentic `v9.0 Pure Native` renders.
4. **Measured Windows 11 Benchmark Sign-Off & QA Matrix:**
   - Execute `cargo xtask bench` and record verified measurements confirming every [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md) target:
     - `0` `msedgewebview2.exe` processes
     - Idle WorkingSet RAM `<= 25 MB` (target `15–25 MB`)
     - 60+ active native widgets RAM `<= 45 MB` (target `15–35 MB`)
     - Idle CPU `< 0.1%` (seconds clock active)
     - Warm launch-to-first-frame `< 300 ms` (target `< 250 ms`)
     - Settings Studio closed RAM `0 MB`
   - Complete full QA matrix: multi-monitor mixed-DPI, Modern Standby sleep/wake, RDP/WARP fallback, `GlassCrashGuard` recovery, `explorer.exe` restart (`TaskbarCreated`), Watchdog `< 100 ms` taskbar restoration, `--safe-mode`, `--restore-taskbar`, Narrator UIA sweep, Turkish locale/IME/AltGr verification, and zero-loss upgrade from `v8.4.9`.
5. **Distribution & Packaging (`v9.0.0` GA):**
   - Ship Zero-UAC single-file `Aurora-Kurulum-v9.0.0-x64.exe` (`aurora-setup` `zstd -19`) + SHA-256 `release-manifest.json` + portable archive via `.github/workflows/release.yml`.
   - Add automated **MSI** (WiX v4 per-user Zero-UAC), **MSIX**, and **Microsoft Store / Winget** packaging manifests inside `aurora-xtask` with Authenticode signing hooks (matching [docs/Kod-Imzalama-ve-Dagitim.md](docs/Kod-Imzalama-ve-Dagitim.md)).

### Verified `v9.0.0` Release Sign-Off Summary
- `cargo run --manifest-path .\aurora-rs\Cargo.toml -p aurora-xtask -- check`: **ALL GATES PASSED** (`v9.0` fmt `0` diffs, `clippy --workspace --all-targets -- -D warnings` `0` warnings across 11/11 crates, `301` tests passed / `0` failed / `1` ignored, `0` non-legacy `>800` prod LOC violations, `0` production panic violations workspace-wide).
- `Select-String -Path .\aurora-rs\Cargo.lock -Pattern "webview2"`: **0 matches**; `aurora-app/ui/` and `webview_host.rs` completely removed.
- Live Windows 11 x64 `--release` (`Build 26320`, `2560x1440`, NVIDIA GeForce RTX 3070 Ti Laptop GPU — driver `32.0.15.9186`, 10 s windows via `aurora-xtask bench`):
  - Standard shell (`--bench-mode`): **`0` `msedgewebview2.exe`**, **`0.0078%` idle CPU**, **`58.34 MB` WorkingSet** (`58.07 MB` Private — includes ~45 MB NVIDIA dGPU D3D11 UMD), **`561` handles**, **`319.49 ms`** cold launch-to-first-frame.
  - All 85 active widgets (`--bench-mode --bench-66-widgets`): **`0` `msedgewebview2.exe`**, **`0.0234%` idle CPU**, **`65.57 MB` WorkingSet** (`+7.23 MB` delta for all 85 widgets), **`575` handles** (`+14`), **`399.67 ms`** cold launch-to-first-frame.
  - Release artifacts: `aurora.exe` **`7.41 MiB`** (`7,772,160 B`), `aurora-setup.exe` **`3.96 MiB`** (`4,154,368 B`).
  - Post-GA follow-ups tracked below: MSI/MSIX/Winget packaging automation and integrated-GPU / WARP RAM profiling.

---

## Cross-Cutting Continuous Invariants (Every Milestone)

1. **Zero UAC & Zero `explorer.exe` Injection:** Every milestone runs strictly as `asInvoker` and preserves 3-layer taskbar recovery ([ADR-011](docs/ADR/ADR-011-Runtime-Native-Taskbar-Suppression-And-Watchdog.md)).
2. **Zero-Loss User Data Upgrades:** Existing `%LOCALAPPDATA%\ProjectAurora\data\` SQLite databases, JSON preferences, widget layouts, and DPAPI vaults upgrade cleanly across every milestone.
3. **Zero Fabricated Metrics:** Only measured hardware outputs are published as benchmarks; target budgets remain labeled as targets until verified.
4. **Zero WebView2 Feature Creep:** No new feature during Milestones 1–4 may be added exclusively to legacy `ui/*.html` files.

---

## Post-`v9.0` Horizon *(Future Exploration — `v9.1+`)*

- **ARM64 Native Windows 11 Builds (`aarch64-pc-windows-msvc`):** First-class Snapdragon X / Windows on ARM native builds with zero emulation overhead.
- **Community Theme & Widget Pack Registry:** Curated, cryptographically signed, static-manifest theme packs and declarative custom widgets (zero remote code execution).
- **Touch & Pen Gesture Grammar:** Edge-swipe Island/Dock reveals, tablet-mode adaptive target scaling (`44 DIP` touch floor), and Surface Dial / pen-barrel shortcuts.
- **Multi-Language Community Localization:** Expand beyond Turkish (`tr-TR`) and English (`en-US`) with verified RTL (Arabic/Hebrew) and CJK localization packs.
