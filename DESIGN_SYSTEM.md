# Aurora Crystal v9 — Design System Specification

> **Document Status & Scope:** This specification is the canonical visual language and interaction contract for **Project Aurora `v9.0 Pure Native`** (Target crate: `aurora-design`, rendered natively via `aurora-render` v2, `aurora-ui`, `aurora-widgets`, and `aurora-settings` — see [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md)).
>
> **Current (`v8.4.9`) vs. Target (`v9.0 Pure Native`):** Today's shipping `v8.4.9` build implements the mathematical WCAG AA+/AAA contrast foundation (`aurora-core/src/tokens.rs`: 14 curated themes, 12 legacy aliases, `pick_readable_ink`), spring primitives (`aurora-core/src/spring.rs`), and CSS token baseline (`aurora-app/ui/shared/tokens.css`). All `aurora-design`, WinRT Composition material, GPU `IconAtlas`, retained `LayoutFrame`, UIA bridge, and native Settings Studio specifications below define the **`v9.0 Pure Native` target architecture** unless explicitly marked **Current (`v8.4.9`)**.

**Related Documents:** [ARCHITECTURE.md](ARCHITECTURE.md) · [ROADMAP.md](ROADMAP.md) · [AGENTS.md](AGENTS.md) · [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md)

---

## 1. Design Philosophy: *Luminous Optical Instrument*

**Aurora Crystal v9** is built around one principle: **a desktop shell should feel like a precision optical instrument floating effortlessly on Windows 11, never like a web page pasted over the wallpaper.**

Every surface balances two craft traditions that define Project Aurora's identity:
1. **Physically Grounded Spatial Crystal:** Live hardware-composited translucency (`Windows.UI.Composition` backdrop blur + directional optical edge catchlights + zero-readback luminance readability limiting) that lets wallpaper atmosphere breathe while guaranteeing effortless text legibility on every pixel.
2. **Porcelain & Precision Hardware Restraint:** Calm figure-ground hierarchy across both Dark Obsidian and signature Porcelain Light surfaces, crisp `1 DIP` structural hairlines, tabular typographic alignment, strict concentric corner geometry, and a single disciplined focal accent.

### 1.1 The Five Unbreakable Visual Laws ("Zero-Clutter Charter")

Every renderer, widget, flyout, and Settings view in `v9.0` MUST obey these five laws:

| Law | Rule | Rationale |
| :--- | :--- | :--- |
| **Law 1 — Zero Glass-on-Glass** | Only the outermost container of a window (`Dock`, `Dynamic Island`, `Desktop Widget`, `Flyout`, `OmniSearch`, `Settings Window`) carries live backdrop blur. Inner rows, chips, and tiles use subtle tonal shifts (`+4%` to `+7%` luminance) or `1 DIP` hairlines — never a second blurred capsule inside a blurred capsule. | Eliminates muddy double-translucency, border noise, and redundant compositor blur passes. |
| **Law 2 — Zero Card-in-Card Nesting** | Separate logical groups with **spatial rhythm (`16 DIP`) + a single `1 DIP` inset divider**, not bordered boxes inside bordered boxes. Cards are reserved strictly for visual previews (Theme Gallery, Architecture Gallery, Desktop Widget Picker, Media Artwork). | Replaces cluttered multi-ring chrome with calm, scannable density. |
| **Law 3 — Zero Decorative Multi-Stop Gradients** | Active tabs, toggles, slider fills, primary CTAs, and text MUST use **solid semantic tokens** paired with `pick_readable_ink` foreground (`>= 4.5:1`). Multi-stop gradients are prohibited on UI chrome and typography; permitted solely for subtle optical top-edge glass sheen (`<= 10%` alpha) and semantic data scales (temperature/spectrum meters). | Prevents cheap neon washout and preserves crisp WCAG contrast across all themes. |
| **Law 4 — One Focal Accent Per Surface** | At most one primary CTA, active tab/toggle, or focused control carries solid `accent_primary` per view. Secondary actions use neutral elevated surfaces and subtle borders; semantic states (`success`, `warning`, `danger`, `info`) stay strictly tied to real system states. | When every pill and slider screams accent color, visual hierarchy collapses. |
| **Law 5 — Two-Line Optical Budget on Dock & Island Chips** | Dock and Dynamic Island widget chips display at most **2 typographic lines** (Primary `12.5–13.0 DIP` semibold + optional Secondary `10.5 DIP` regular/medium) or **1 crisp visual gauge + 1 value**. Detailed tables, multi-window AI timestamps, and 5-day forecasts live in the hover/click flyout or Desktop Widget. | Eliminates unreadable 8 px micro-text soup over complex wallpapers. |

### 1.2 Explicit Anti-Patterns (Disallowed in `v9.0`)

- **No arbitrary hex literals or ad-hoc alpha tweaks** inside `aurora-ui`, `aurora-widgets`, or `aurora-settings` — every color, stroke, shadow, radius, and font role MUST come from `ThemeSnapshot` / `aurora-design`.
- **No boxed app icon cages by default** — in the default `Original` icon look, application icons sit directly on the Dock crystal without wrapping every icon in an opaque grey square.
- **No noisy ALL-CAPS micro-header chains** — section kickers use quiet sentence/title case (`SectionKicker`) rather than shouting uppercase labels on every row.
- **No painted-plastic fake glass** — never substitute opaque `90%` dark-blue CSS-style gradients for true hardware backdrop compositing (except when explicitly rendering `Porcelain Matte`, `OLED Ink`, or `Forced High Contrast`).
- **No layout shift on hover or loading** — hovering, focusing, or showing loading state never alters sibling geometry.

---

## 2. Token Authority, Layering & Curated Theme Collection

### 2.1 Single-Authority `ThemeSnapshot` & Precedence Cascade

In `v8.4.9`, tokens live in `aurora-core/src/tokens.rs` (`ThemeTokens` -> `ResolvedTheme`) and are mirrored to `aurora-app/ui/shared/tokens.css`. In `v9.0` (`aurora-design`, *Target*), **`ThemeSnapshot`** is the sole runtime authority across Dock, Dynamic Island, Desktop Widgets, Flyouts, OmniSearch, and Settings Studio:

```text
Layer 1: Base Polarity Palette (Obsidian Dark / Porcelain Light)
   < Layer 2: Windows System Accent, Mica Preference & Forced High Contrast
      < Layer 3: Curated Theme Pack (Built-in or Validated User JSON Pack)
         < Layer 4: User Live Overrides (Theme Studio Token Overrides + Opacity/Material)
```

**Resolution & Performance Invariants:**
1. **Layer-first, alias-second resolution:** Higher layers override concrete semantic slots before derived aliases (`accent_soft`, `accent_tint`, `accent_ring`, `border_rim`, `focus_indicator`) are computed.
2. **Zero per-frame parsing:** `ThemeSnapshot` pre-resolves every token into premultiplied sRGB `f32` `Color` values once per theme change; frame rendering performs zero string parsing and zero heap allocations.
3. **Smooth lazy crossfade:** Switching themes evaluates a time-based `220 ms` cubic-ease-out interpolation between `prev_snapshot` and `target_snapshot` (instantly `0 ms` when reduced motion is active). Paint-only properties (`tint_rgb`, `rim_rgb`, text/border ink) interpolate smoothly per frame while structural backdrop effect graphs debounce at `150 ms` to avoid GPU shader recompilation stalls.

### 2.2 Mathematical WCAG AA+/AAA Contrast Contract

Aurora Crystal v9 preserves and enforces the automated contrast guarantees already unit-tested in `aurora-core/src/tokens.rs` (`all_fourteen_curated_themes_meet_wcag_contrast_requirements`):

| Token Pair | Minimum Ratio | Compliance Tier | Enforcement |
| :--- | ---: | :--- | :--- |
| `text_primary` on `surface1` (and over worst-case Adaptive Limiter backdrop) | **`>= 7.0 : 1`** | **WCAG AAA** | Automated unit test on every built-in theme |
| `text_secondary` on `surface2` / frosted scrim | **`>= 4.5 : 1`** | **WCAG AA** | Automated unit test (eliminates washed-out grey secondary text) |
| `accent_primary` on `surface1` | **`>= 4.5 : 1`** | **WCAG AA** | Automated unit test |
| `pick_readable_ink(accent_primary)` (`#050B16` vs `#FFFFFF`) on `accent_primary` | **`>= 4.5 : 1`** | **WCAG AA** | Computed dynamically for every built-in & custom accent |
| `focus_indicator` on `surface1` and `surface_elevated` | **`>= 3.0 : 1`** | **WCAG AA Non-Text** | Guaranteed on both dark and porcelain light surfaces |
| `accent_secondary` and `text_disabled` on `surface1` | **`>= 3.0 : 1`** | **Legible Floor** | Automated unit test |

When a user overrides `surface1` in Theme Studio without manually overriding `text_primary`, Aurora inspects `relative_luminance(surface1)` (threshold `0.42`) and automatically flips `ColorMode` (`Dark` <-> `Light`) and primary/secondary inks so contrast never breaks.

### 2.3 Semantic Token Groups (`aurora-design`)

| Token Group | Semantic Tokens |
| :--- | :--- |
| **Canvas & Elevation** | `canvas`, `surface1`, `surface2`, `surface3`, `surface_elevated`, `surface_recessed`, `scrim_overlay` |
| **Typography Ink** | `text_primary`, `text_secondary`, `text_muted`, `text_disabled`, `accent_ink` |
| **Borders & Optical Rims** | `border_subtle`, `border_strong`, `hairline_divider`, `rim_key_light`, `rim_exit_light`, `sheen_top` |
| **Interactive & Focus** | `control_rest`, `control_hover`, `control_pressed`, `selection_fill`, `focus_indicator` |
| **Brand & Semantic Status** | `accent_primary`, `accent_secondary`, `accent_soft`, `accent_tint`, `state_success`, `state_warning`, `state_danger`, `state_info` |
| **Material & Geometry** | `default_material`, `surface_opacity`, `blur_sigma`, `backdrop_saturation`, `radius_profile`, `shadow_intensity` |

### 2.4 Curated Theme Collection

Project Aurora `v8.4.9` currently ships **14 curated WCAG-verified themes** plus **12 lossless legacy aliases** (`canonical_theme_id` in `aurora-core/src/tokens.rs`, 26 recognized IDs). Target `v9.0` (`aurora-design`) preserves 100% of existing IDs and aliases while organizing the gallery into three distinct flagship collections plus accessibility:

#### Dark Flagships
| Theme Name | Canonical ID | Status | Default Material | Character & Palette Anchor |
| :--- | :--- | :--- | :--- | :--- |
| **Tahoe Liquid Glass** | `aurora-glass-dark` | Existing (`v8.4.9`, refined) | `Clear Crystal` / `Liquid Glass` | Deep midnight indigo crystal (`#0F172A`), crisp ice-blue accent (`#38BDF8`), bright optical prism rim |
| **OLED Carbon** | `oled-obsidian-dark` *(alias: `oled-carbon`)* | Existing (`v8.4.9`, refined) | `OLED Ink` | Pure zero-emission `#000000` black, razor `1 DIP` carbon hairlines (`#22222A`), zero wasted emission |
| **Midnight Obsidian** | `obsidian-pro-dark` | Existing (`v8.4.9`, refined) | `OLED Ink` / `Frosted Mica` | Swiss matte graphite (`#101217`), crisp emerald accent (`#10B981`), razor geometry, zero glow |
| **Emerald Studio** | `midnight-emerald-dark` *(alias: `emerald-studio`)* | Existing (`v8.4.9`, refined) | `Liquid Glass` | Deep botanical forest glass (`#081A16`), studio emerald (`#34D399`) and warm gold secondary (`#FBBF24`) |
| **Velvet Burgundy** | `sunset-kyoto-dark` *(alias: `rose-velvet`)* | Existing (`v8.4.9`, refined) | `Liquid Glass` | Twilight plum/burgundy glass (`#180E1B`), warm coral-rose (`#FB7185`) and amber secondary |
| **Arctic Night** | `arctic-night-dark` | **Target (`v9.0`)** | `Clear Crystal` | Cool polar deep-slate sapphire (`#0B1522`), crisp glacier cyan (`#5EEAD4`), ultra-clean contrast |
| *Spatial Vision* | `aurora-flow-dark` | Existing (`v8.4.9`) | `Liquid Glass` | Full-capsule floating violet-indigo crystal (`#14162A`), soft iris accent (`#A78BFA`) |
| *Cyber HUD* | `nebula-dark` | Existing (`v8.4.9`) | `OLED Ink` | Tactical chamfered slate (`#090E1C`), precision cyan (`#06B6D4`), corner reticles |

#### Light Flagships (Aurora's Signature Porcelain & Paper Craft)
| Theme Name | Canonical ID | Status | Default Material | Character & Palette Anchor |
| :--- | :--- | :--- | :--- | :--- |
| **Porcelain Silk** | `aurora-glass-light` *(v8.4.9: Bento Silk)* | Existing (`v8.4.9`, refined) | `Porcelain Matte` | Warm Scandinavian ceramic (`#F7F5F0`), elevated `#FFFFFF` surfaces, cobalt ink (`#2563EB`), zero neon |
| **Kyoto Paper** | `warm-latte-light` *(alias: `kyoto-paper`)* | Existing (`v8.4.9`, refined) | `Porcelain Matte` | Editorial low-blue-light cream paper (`#FAF6F0`), terracotta-amber ink (`#B45309`), calm daytime warmth |
| **Alabaster Mist** | `alabaster-mist` | Existing (`v8.4.9`, refined) | `Clear Crystal` / `Frosted Mica` | Cool minimalist alabaster stone (`#F4F6F9`), mist petrol-teal (`#0F766E`), luminous daylight glass |
| *Nordic Frost* | `nordic-frost-light` | Existing (`v8.4.9`) | `Clear Crystal` | Frosted glacial daylight glass (`#F2F7FD`), arctic ocean blue (`#0369A1`) |
| *Frosted Quartz* | `frosted-quartz-light` | Existing (`v8.4.9`) | `Liquid Glass` | Luminous frosted lavender quartz (`#F6F4FA`), royal amethyst accent (`#6D28D9`) |

#### Tactile & Hardware Flagships
| Theme Name | Canonical ID | Status | Default Material | Character & Palette Anchor |
| :--- | :--- | :--- | :--- | :--- |
| **Braun Atelier** | `braun-atelier-theme` | **Target (`v9.0`)** | `Porcelain Matte` / `OLED Ink` | Industrial matte charcoal/warm stone, machined recessed wells, Signal Orange (`#F97316`) dial indicator |
| **Leica Dial** | `leica-dial-theme` | **Target (`v9.0`)** | `OLED Ink` | Anodized camera-body gunmetal (`#111214`), machined scale ticks, signature crimson dot (`#EF4444`) |
| **Mono Matrix** | `mono-matrix-dark` | Existing (`v8.4.9`, refined) | `OLED Ink` | Matte industrial `#0E0E11`, subtle procedural dot-matrix texture, signal red (`#FF453A`) & monospace numerals |

#### Accessibility Flagship
| Theme Name | Canonical ID | Status | Default Material | Character & Palette Anchor |
| :--- | :--- | :--- | :--- | :--- |
| **High Contrast** | `aurora-high-contrast` | Existing (`v8.4.9`, refined) | `Forced High Contrast` | Zero blur, `100%` opaque `#0A0A0A` / OS system colors, `2.0 DIP` solid outlines, maximum WCAG AAA legibility |

> **Legacy Compatibility Guarantee:** All 12 retired theme IDs (`oled-carbon`, `kyoto-paper`, `nordic-frost`, `rose-velvet`, `rose-velvet-dark`, `emerald-studio`, `crystal-sapphire-dark`, `aurora-borealis-dark`, `matcha-paper-light`, `graphite-studio-dark`, `tokyo-rain-dark`, `desert-dune-dark`) continue resolving losslessly via `canonical_theme_id()`.

---

## 3. Material & Optical Glass Engine (DirectComposition + WinRT Composition)

### 3.1 Dual-Layer Hardware Composition Pipeline

Every translucent Aurora `v9.0` window uses `WS_EX_NOREDIRECTIONBITMAP` (zero GDI redirection bitmap overhead) with two hardware-composited visual layers synchronized on one `HWND`:
- **Layer 0 (Live Backdrop — `Windows.UI.Composition`):** A `DesktopWindowTarget` hosting a `SpriteVisual` driven by `CreateHostBackdropBrush()` -> `GaussianBlurEffect` -> `SaturationEffect` -> **Aurora Adaptive Luminance Limiter** (`ArithmeticCompositeEffect`) -> tint blend, masked by an exact `CompositionGeometricClip` (rounded rectangle, squircle, capsule, notch, or chamfered polygon matching the surface silhouette).
- **Layer 1 (Crisp Foreground — `Direct2D 1.3` + `DXGI` Swapchain):** Bound via `ICompositorInterop::CreateCompositionSurfaceForSwapChain` above Layer 0. Renders the optical specular prism rim, top sheen, chromatic hairline border, elevation shadows, DirectWrite typography, GPU-atlas icons, and vector micro-graphics with sub-pixel antialiasing.

### 3.2 Five Core Hardware Materials + Forced High Contrast

| Material | Primary Surfaces | Blur (`σ`) | Saturation | Body Scrim & Contrast Strategy | Specular Rim, Hairline & Shadow Geometry |
| :--- | :--- | ---: | ---: | :--- | :--- |
| **`Clear Crystal`** *(Default Dock & Island)* | Floating Dock, Dynamic Island (`Crown`) | `8.0 DIP` *(user `0–28`)* | `1.18` | **Adaptive Luminance Limiter** + neutral tint (`22–38%` dark / `34–48%` light) | `1.0 DIP` directional prism rim (upper-left key light `0.42` white, lower-right exit reflection `0.18`), optional screen-blended cursor sheen (`SceneLightingEffect`), dual shadow (contact `y=2, blur=8, α=0.28` + lift `y=14, blur=36, α=0.42`) |
| **`Liquid Glass`** *(Refractive)* | Tahoe Shell, Spatial Vision, Desktop Glass Widgets | `14.0 DIP` | `1.24` | **Adaptive Luminance Limiter** + `32–46%` dark / `44–58%` light tint + `<= 5%` theme atmospheric hue | Convex optical edge catchlight (`bezel = 12 DIP`, Snell `n = 1.5` falloff), `1.0 DIP` top specular highlight (`<= 10%` sheen), deep ambient lift (`y=18, blur=44`) |
| **`Frosted Mica`** *(High-Legibility Text)* | Settings Studio, OmniSearch, Context Menus, Flyouts | `32.0 DIP` *(Window)* / `20.0 DIP` *(Flyout)* | `1.05` | **High-Contrast Legibility Floor**: Dark `#12151C` at `68–76%` scrim (`>= 7.0:1` primary, `>= 5.2:1` secondary even over pure `#FFFFFF` wallpaper); Light `#F8F9FB` at `80–86%` scrim | Crisp `1.0 DIP` neutral hairline (`rgba(255,255,255,0.12)` dark / `rgba(15,23,42,0.12)` light), subtle `1.0 DIP` top inner catchlight, medium elevation (`y=12, blur=32`) |
| **`Porcelain Matte`** *(Signature Light & Editorial)* | Porcelain Silk, Kyoto Paper, Braun Atelier Light | `0` *(or `6.0 DIP` subtle Mica wash)* | `1.00` | Warm ceramic surface `#F7F5F0` / `#FAF6F0` (`95–98%` alpha), tactile depth via `#FFFFFF` elevated surfaces & `#ECE8E0` recessed wells | Crisp `#FFFFFF` `1.0 DIP` top highlight bevel + `#D6D2C8` `1.0 DIP` structural hairline + soft neutral contact shadow (`rgba(15,23,42,0.12)`) |
| **`OLED Ink`** *(Zero-Emission Dark)* | OLED Carbon, Midnight Obsidian, Leica Dial, Mono Matrix | `0` | `1.00` | Pure `#000000` (OLED) or matte carbon `#0D0F14` (`98–100%` alpha) | Razor `1.0 DIP` border (`#262B36`), `0` glow, `0` blur — minimal GPU fill-rate & OLED power draw |
| **`Forced High Contrast`** *(OS Accessibility)* | Automatic when `SPI_GETHIGHCONTRAST` is active | `0` *(backdrop released)* | `1.00` | System `COLOR_WINDOW` / `COLOR_WINDOWTEXT` / `COLOR_HIGHLIGHT` / `COLOR_HIGHLIGHTTEXT` | `2.0 DIP` solid system-color outlines; inverse colors for hover/active; zero decorative translucency |

### 3.3 Zero-Readback GPU Adaptive Luminance Limiter

Translucent text over bright white clouds or sunlit ocean waves fails readability unless the backdrop itself is bounded. Rather than taking CPU screen captures (expensive and privacy-sensitive), Aurora runs a **per-pixel Rec. 709 GPU readability limiter** directly inside the WinRT Composition `ArithmeticCompositeEffect` graph:
- **Dark Surfaces:** Clamps bright wallpaper peaks smoothly via `B_out = B - k · B · L` (where `L = 0.2126 R + 0.7152 G + 0.0722 B`), solving `k` analytically across all 8 corners of the sRGB color cube so worst-case effective background luminance guarantees `>= 4.5:1` contrast against secondary text and `>= 7.0:1` against primary text.
- **Light Surfaces:** Lifts dark wallpaper troughs smoothly via `B_out = 1 - (1 - B)(1 - k · (1 - L))`, keeping porcelain/alabaster glass luminous without black-wallpaper bleed crushing dark ink.
- **Cursor Specular Glint:** When pointer hover glides across `Clear Crystal` or `Liquid Glass`, an optional screen-blended (`D2D1_BLEND_MODE_SCREEN`) spotlight traces the rim with pure black (`#000000`) unlit pixels — ensuring bright wallpapers never acquire dark muddy halos.

### 3.4 `GlassCrashGuard` & Graceful Degradation

Live compositor backdrop effects can trigger GPU driver bugs on unstable display drivers, Remote Desktop (RDP), or WARP software fallback. Before attaching live `HostBackdropBrush` graphs, `aurora-render` v2 runs **`GlassCrashGuard`**:
1. Atomically writes `%LOCALAPPDATA%\ProjectAurora\data\glass_guard.json` recording the active `dwm.exe` PID and trial start timestamp.
2. Monitors a `20 s` stabilization window. If `dwm.exe` restarts, the GPU adapter signals `DXGI_ERROR_DEVICE_REMOVED` repeatedly, or the prior boot left an unverified trial marker, live backdrop blur automatically degrades to crisp opaque `Porcelain Matte` / `OLED Ink` without crashing or blanking the shell.
3. Also degrades automatically when Windows Transparency Effects are disabled (`HKCU\...\Themes\Personalize\EnableTransparency == 0`), `SPI_GETHIGHCONTRAST` is active, or Aurora Eco Mode is triggered on low battery.

---

## 4. Semantic Typography System (DirectWrite)

Aurora Crystal v9 replaces raw pixel font sizes and hardcoded `"tr-TR"` formatting (`aurora-render/src/device.rs` in `v8.4.9`) with a **14-role semantic `TypeRole` catalog** backed by a bounded DirectWrite `IDWriteTextLayout` LRU cache (`TextLayoutCache`).

### 4.1 Semantic `TypeRole` Catalog

| `TypeRole` | Size (DIP) | Line (DIP) | Weight | Family & OpenType | Primary Usage |
| :--- | ---: | ---: | ---: | :--- | :--- |
| `WidgetHero` | `36.0` | `40.0` | `600` | Display + `tnum` | Frameless desktop clock hero, primary weather temperature |
| `WidgetMetric` | `22.0` | `26.0` | `600` | Display + `tnum` | Desktop widget KPIs (CPU %, market price, countdown days) |
| `PageTitle` | `22.0` | `28.0` | `600` | Display | Settings Studio page heading |
| `SectionTitle` | `16.0` | `22.0` | `600` | Display | Flyout header, OmniSearch smart-card answer |
| `Body` | `13.5` | `20.0` | `400` | Text | Notes widget body, notification messages, long descriptions |
| `RowTitle` | `13.0` | `18.0` | `600` | Text | Settings row title, OmniSearch result title, context menu item |
| `Control` | `12.5` | `18.0` | `500` | Text | Buttons, dropdowns, tabs, segmented controls |
| `ChipPrimary` | `12.5` | `16.0` | `600` | Text | Dock & Dynamic Island widget primary label |
| `ChipNumeric` | `13.0` | `16.0` | `600` | Text + `tnum` | Dock clock, temperature, battery `%`, network Mbps, AI quota |
| `ControlNumeric` | `11.5` | `16.0` | `600` | Mono + `tnum` | Slider readouts (`72%`), keycap shortcuts (`Alt+Space`), hex codes |
| `ChipSecondary` | `10.5` | `14.0` | `500` | Text | Dock widget second line (date, weather condition, track artist) |
| `Caption` | `11.5` | `16.0` | `400` | Text | Settings row descriptions (`max-width: 420 DIP`), timestamps |
| `SectionKicker` | `10.5` | `14.0` | `600` | Text (`+0.04em`) | Quiet section labels (sentence/title case; never noisy ALL-CAPS) |
| `MicroBadge` | `9.5` | `12.0` | `700` | Text + `tnum` | Unread notification counts (`2`, `17`), compact status badges |

### 4.2 Tabular Numerals, DPI Scaling, Turkish & RTL Correctness

- **Mandatory Tabular Numerals (`tnum`):** Every `IDWriteTextLayout` for numeric roles attaches `IDWriteTypography` with `DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES` so ticking seconds clocks, CPU/RAM percentages, network Mbps, battery levels, and AI quotas never jitter horizontally.
- **Font Fallback & Color Emoji:** Primary UI stack resolves `Segoe UI Variable Display` / `Segoe UI Variable Text` -> `Segoe UI` -> Windows system CJK/Indic/Arabic fallback (`Yu Gothic UI`, `Microsoft YaHei UI`, `Malgun Gothic`, `Nirmala UI`) -> `Segoe UI Emoji` rendered with `D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`. Monospace uses `Cascadia Mono` -> `Consolas`.
- **Per-Monitor V2 DPI (`100%–250%`) & User Scale (`85%–150%`):** Direct2D scales logical DIPs natively per `HMONITOR` (`SetDpi(dpi, dpi)`). User text-scale preferences grow interactive control min-heights dynamically (`max(30, line_height + 12)`) so localized strings never clip, while `1 DIP` structural hairlines snap to crisp physical device pixels at rest.
- **Turkish UTF-8 & Locale Fidelity:** Locale is queried dynamically from active UI language (`GetUserDefaultLocaleName` / active Aurora locale) so Turkish glyphs (`Ç, Ğ, İ, I, Ö, Ş, Ü, ç, ğ, ı, i, ö, ş, ü`) shape and case-fold accurately (`normalize_tr`), with mojibake healing retained on persisted user files.
- **RTL & BiDi Correctness:** DirectWrite handles bidirectional text runs natively. Under RTL locales, logical padding (`inline-start`/`inline-end`), navigation flow, and directional chevrons mirror cleanly; **physical monitor edge coordinates (`Left` / `Right` Dock edge, desktop `x/y`) never mirror.**

---

## 5. Optical Spacing Scale & Concentric Radius System

### 5.1 Optical Spacing Scale (4 DIP Rhythm)

| Token | Value (DIP) | Usage |
| :--- | ---: | :--- |
| `space-2xs` | `2` | Micro-badge offset, hairline inset |
| `space-xs` | `4` | Tight icon-to-label gap inside micro-chips, segmented thumb inset |
| `space-sm` | `6` | Inner shell padding on compact Dock & flyouts |
| `space-md` | `8` | Standard gap between sibling Dock icons/chips, desktop widget inner inset |
| `space-lg` | `12` | Flyout padding, menu row horizontal inset, grid gutters |
| `space-xl` | `16` | Section rhythm between Settings groups, modal content padding |
| `space-2xl` | `24` | Settings page outer margins, major panel column gap |
| `space-3xl` | `32` | Page title top/bottom breathing room |

### 5.2 Concentric Radius Law (`r_inner = max(0, r_outer - inset)`)

Nested geometry MUST share optical centers so corners never pinch or flare outward. Every surface computes nested radii directly from its outer shell radius and physical padding inset:

```rust
pub fn concentric_radius(r_outer: f32, inset: f32) -> f32 {
    (r_outer - inset).max(0.0)
}
```

| Surface Family | Outer Shell (`r_outer`) | Inner Inset (`d`) | Inner Card / Tile (`r_card`) | Control / Pill (`r_ctrl`) | Micro Thumb / Badge (`r_micro`) |
| :--- | :--- | ---: | :--- | :--- | :--- |
| **Dock — `Capsule`** *(preset: `capsule`)* | `height * 0.50` (`26 DIP` @ `52 DIP`) | `6 DIP` | `20 DIP` | `14 DIP` | `999 DIP` (pill/dot) |
| **Dock — `Squircle`** *(default: `modern`)* | `clamp(height * 0.36, 12, 22)` (`18 DIP`) | `5 DIP` | `13 DIP` | `10 DIP` | `6 DIP` |
| **Dock — `Linear / Sharp`** *(preset: `sharp`)* | `8 DIP` | `4 DIP` | `5 DIP` | `4 DIP` | `3 DIP` |
| **Dynamic Island (`Crown`)** | `22 DIP` (collapsed) -> `24 DIP` (expanded) | `8 DIP` | `16 DIP` | `10 DIP` | `6 DIP` |
| **Desktop Widgets (`HWND_BOTTOM`)** | `20 DIP` (`M`/`L`) · `16 DIP` (`S`) | `8 DIP` | `12 DIP` | `8 DIP` | `5 DIP` |
| **OmniSearch & Flyouts** | `16 DIP` | `6 DIP` | `10 DIP` (row) | `8 DIP` (chip/input) | `5 DIP` (keycap) |
| **Context & Tray Menus** | `12 DIP` | `4 DIP` | `8 DIP` (hover row) | `6 DIP` | `4 DIP` |
| **Settings Studio** | `8 DIP` (Win11 OS window) · `14 DIP` (Modal) | `6 DIP` | `12 DIP` (preview card) | `8 DIP` (control) | `5 DIP` (segmented item) |

---

## 6. Closed-Form Spring Motion & Refresh-Rate Adaptive Engine

`v8.4.9`'s `aurora-core/src/spring.rs` introduced sub-stepped semi-implicit Euler springs and zero-drift Fitts's Law hover magnification (`fitts_hover_scale`). In `v9.0`, `aurora-core` + `aurora-render` upgrade motion to **exact analytical closed-form damped harmonic springs** (underdamped, critically damped, and overdamped solutions) so trajectories are 100% deterministic across `60 / 120 / 144 / 240 Hz` monitors and compile cleanly into cubic Hermite segments for `IDCompositionAnimation` offloading where appropriate.

### 6.1 Canonical Spring Presets

| Preset | Angular Freq (`ω`) | Damping Ratio (`ζ`) | Approx. Settle | Assigned Interactions |
| :--- | ---: | ---: | ---: | :--- |
| **`TactilePress`** | `36.0 rad/s` | `1.00` (critically damped) | `~105 ms` | Button/icon click depression (zero downward bounce) |
| **`MicroSnap`** | `32.0 rad/s` | `0.90` | `~155 ms` | Hover tint, tab indicator slide, toggle thumb, focus ring |
| **`FluidMorph`** | `26.0 rad/s` | `0.85` | `~210 ms` | Dynamic Island width/height morph, dock neighbor reflow, flyout open |
| **`IslandBloom`** | `22.0 rad/s` | `0.82` | `~255 ms` | OmniSearch open, multi-window hover hub bloom, widget edit lift |
| **`GentleSettle`** | `16.0 rad/s` | `1.00` (critically damped) | `~310 ms` | Auto-hide dock slide, OSD fade-out, toast dismiss |
| **`MagneticFollow`** | `48.0 rad/s` | `0.92` | `~85 ms` | Drag-reorder follow, Fitts magnetic dock magnification |

### 6.2 Refresh-Rate Adaptation, Rest-Only Snapping & Zero-Idle Guarantee

1. **Adaptive VBlank Pacing:** Queries active monitor cadence via `DwmGetCompositionTimingInfo` / `IDXGIOutput` (`60 / 120 / 144 / 240 Hz`). When Aurora Eco Mode or Windows Battery Saver is active, animation cadence caps cleanly at `60 Hz`.
2. **Zero-Drift Magnetic Dock Magnification:** Preserves `fitts_hover_scale` parabolic elevation so hovering icons scales smoothly toward the pointer without shifting neighboring click centers unpredictably.
3. **Dynamic Island Morph Physics:** Transitions smoothly between four canonical states — `IdleAmbient` -> `CompactAlert` -> `ExpandedControl` -> `MaximizedDetail` — preserving velocity across mid-flight interruptions (e.g., cursor leaving during expand).
4. **Rest-Only Physical Pixel Snapping (`snap_if_rest`):** While `velocity != 0.0`, coordinates remain unrounded sub-pixel floats to prevent `1 px` tail stair-stepping. The exact frame `|x - target| <= pos_eps && |v| <= vel_eps`, the spring snaps to exact `target` (`velocity = 0.0`) and quantizes layout bounds to physical device pixels for razor-sharp borders and text.
5. **Zero-Idle-Frame Guarantee:** The frame scheduler ticks **only** while `any_spring_active || theme_crossfading || live_audio_bars_visible`. Once all channels settle, the main loop returns immediately to kernel `MsgWaitForMultipleObjectsEx` sleep (`0` animation frames, `< 0.1%` idle CPU).
6. **Reduced Motion Respect:** Honors Windows `SPI_GETCLIENTAREAANIMATION` and Aurora Focus/Eco settings by collapsing all spring durations and crossfades to instant target state (`0 ms`).

---

## 7. App Icon Looks (Off-Thread Baked GPU Atlas)

In `v8.4.9`, icons are base64-encoded for WebView2 (`bridge.rs`) and `aurora-render/src/device.rs` calls `CreateBitmap` per frame. In `v9.0`, app icons are extracted lazily as raw premultiplied BGRA pixels, styled **once on a background worker thread**, and uploaded to a bounded GPU **`IconAtlas`** (`ID2D1Bitmap1` LRU capped at **256 slots / `<= 12 MB` VRAM** — zero base64 encoding, zero disk cache pollution, zero per-frame filter shaders).

| Icon Look | Visual Treatment | Best Paired With |
| :--- | :--- | :--- |
| **`Original`** *(Default)* | Native application icon rendered cleanly with **no enclosing square tile**, crisp edge antialiasing, and subtle hover elevation shadow | `Clear Crystal`, `Liquid Glass`, `Porcelain Matte` |
| **`Liquid Glass`** | Translucent convex crystal squircle refracting the icon's extracted dominant hue with an upper-left Snell specular highlight | *Tahoe Liquid Glass*, *Spatial Vision*, *Arctic Night* |
| **`Frosted`** | Uniform matte frosted/porcelain tile that harmonizes heterogeneous legacy Win32 icon silhouettes into one calm rhythm | *Porcelain Silk*, *Alabaster Mist*, *Nordic Frost* |
| **`Monochrome`** | Luminance-mapped high-contrast monochrome glyph adapted automatically to dark/light foreground ink | *Midnight Obsidian*, *OLED Carbon*, *Braun Atelier*, *Leica Dial* |
| **`Squircle`** | Continuous-curvature (`n ≈ 4.5` superellipse) badge with calibrated backdrop fill derived from icon chroma | *Kyoto Paper*, *Emerald Studio*, *Velvet Burgundy* |
| **`Minimal Line`** | Clean edge-extracted uniform-stroke silhouette for ultra-minimal monochrome workspaces | *Mono Matrix*, *Linear Studio* |

**Per-App Overrides & Live Overlays:**
- Right-clicking any Dock application allows assigning a per-app look or explicitly pinning `Original` as an opt-out (persisted by case-insensitive AUMID/EXE, capped at 256 overrides).
- **Non-Destructive Live Overlays:** Aurora's **10-state Microsoft Teams presence jewels** (with gentle pulse ring only during active calls/meetings, disabled under Reduced Motion/Eco) and **4-layer deduplicated unread notification badges** (`MicroBadge`) paint directly above the icon slot without invalidating the baked atlas entry.

---

## 8. Unified Shell, Dynamic Island & Widget Grammar

### 8.1 21 Shell Architectures & 8 Dynamic Island Silhouettes

All **21 canonical Dock architectures** (`tahoe-glass`, `fluent-mica`, `linear-studio`, `arc-split`, `braun-atelier`, `zen-ghost`, `tri-island`, `shelf-pedestal`, `peninsula-tab`, `keycap-deck`, `command-rail`, `magnetic-beads`, `origami-prism`, `vinyl-deck`, `horizon-ribbon`, `aurora-halo`, `bento-bricks`, `leica-dial`, `kinetic-wave`, `floating-cards`, `neon-monorail` + lossless migration for retired legacy IDs) and all **8 Dynamic Island (`Aurora Crown`) silhouettes** (`liquid-pill`, `mac-notch`, `twin-split`, `horizon-bar`, `nothing-glyph`, `orbital-ring`, `studio-strip`, `stealth-horizon`) are expressed declaratively in `aurora-design` via `DockStyleSpec` and `IslandStyleSpec` structs — replacing thousands of lines of brittle CSS overrides while keeping `compute_dock_reserved_work_area_for_arch` pixel-identical across horizontal (`Bottom`) and vertical (`Left`/`Right`) edges.

- **Rebalanced Expanded Crown Control Center:** Replaces the unbalanced `v8.4.9` layout with a symmetrical 2-column surface (Left: Media Live Stage + Quick Toggles + Privacy/BT Status; Right: Master/Mic Sliders + DDC/CI Multi-Monitor Brightness + Per-App Audio Mixer with native custom dropdowns), obeying Laws 1–4.

### 8.2 Dock & Dynamic Island Widget Chip Grammar (`16` -> `60+` Widgets)

Every Dock and Island widget follows one unified structural grammar:
1. **Frameless Default (`clean`):** Widget chips sit directly on the Dock/Island glass without individual nested borders; `tinted` / `hardware` per-widget glass tints remain opt-in customization choices.
2. **Compact Chip + Rich Flyout:** The resting chip strictly obeys **Law 5 (2-line max budget)**. Hovering or clicking opens the pooled native `FlyoutWindow` (e.g., AI Quota chip shows 3 compact provider bars -> click opens full ChatGPT/Gemini/Claude breakdown + manual bump; Media chip shows album art + title + live mini-waveform -> click/hover opens full seekable timeline & output picker).
3. **Conditional Visibility (`HardwareNeed`):** Widgets declare OS hardware prerequisites (`BatteryPresent`, `BluetoothBatteryAvailable`, `ActiveMediaSession`, `MicOrCamActive`) so irrelevant chips hide automatically instead of displaying empty placeholders.
4. **Deterministic Overflow Compression (`ShrinkPriority`):** On narrow monitors or dense 4-zone layouts (`far-left`, `before-apps`, `after-apps`, `far-right`), widgets compress cleanly from `First` -> `Normal` -> `Last` -> `Never` (Clock & Privacy LED never collapse) before any overflow scrolling occurs.
5. **Direct Manipulation & Widget Cycling:** Scroll-wheel scrubbing (volume, brightness, media seek, virtual desktop switch, keyboard HKL cycle), middle-click quick actions, and optional widget cycling on shared slots.

### 8.3 Desktop Widget (`HWND_BOTTOM`) Grammar (19 Canonical Kinds)

All **19 Desktop Widget kinds** (`clock`, `media`, `weather`, `battery`, `system`, `audio-mixer`, `quick-drop`, `daily-brief`, `calendar`, `notes`, `todo`, `pomodoro`, `launcher`, `market`, `countdown`, `photo-frame`, `focus-rings`, `local-ai`, `ai-quota`) render on a single transparent `HWND_BOTTOM` DirectComposition layer:
- **Five Curated Native Skins:** `Clear Crystal`, `Liquid Glass`, `Porcelain Matte`, `Frameless Wallpaper Typography` (zero container chrome — pure typographic clock/briefing directly over wallpaper), and `Hardware Dial` (Braun/Leica/Matrix industrial instrument finish), preserving backward-compatible deserialization for existing `widgets_layout.json` skin names (`frameless`, `glass`, `neoglass`, `acrylic`, `braun`, `matrix`, `editorial`).
- **Per-Widget Customization:** Individual size (`S`/`M`/`L`), opacity (`0.45–1.0`), optional subtle glass tint/accent override, snap-to-grid, monitor targeting (`widgetsMonitorId`), DIP-safe clamp, and multi-step Undo.
- **Pixel-Exact Click-Through & Occlusion Pause:** Empty desktop coordinates return `HTTRANSPARENT` + kernel region exclusion so desktop icons remain 100% native; when a fullscreen or maximized window fully covers the desktop canvas, live widget animations pause automatically (`0%` GPU/CPU).

---

## 9. Explicit Interaction States & Accessibility Contract

### 9.1 The Seven Explicit Control States

Every interactive control in `aurora-ui`, `aurora-widgets`, and `aurora-settings` MUST implement all seven visual and behavioral states:

| State | Visual Specification | Behavioral Guarantee |
| :--- | :--- | :--- |
| **`Default`** | Resting semantic fill (or transparent on glass), `1 DIP` subtle hairline where structural, AAA/AA ink | Idle; zero animation ticks |
| **`Hover`** | Smooth tonal lift (`+6%` white dark / `-5%` slate light) via `MicroSnap`; **zero geometry shift** | Cursor changes to `IDC_HAND` on actionable elements |
| **`Pressed`** | Tonal deepen + `0.86` ink opacity or `0.97` scale via `TactilePress` | Captures pointer until release or `Esc` cancel |
| **`Selected`** | Solid `accent_primary` + `pick_readable_ink` for active tabs/toggles; OR `accent_soft` fill + `1.5 DIP` `accent_primary` edge for active list/menu rows | Synchronized with UIA `SelectionItem` / `Toggle` state |
| **`FocusVisible`** | Crisp `2.0 DIP` `focus_indicator` ring (`>= 3.0:1` contrast) at `2.0 DIP` concentric outset | Shown **only on keyboard navigation** via `FocusModalityTracker` (always visible on active text inputs) |
| **`Disabled`** | `0.42` opacity; flat non-interactive tone | Pointer hover, click, and keyboard focus handlers completely detached |
| **`Loading`** | Preserves exact control dimensions; subtle pulsing indeterminate hairline inside existing bounds | Never swaps layout size or hides existing label geometry abruptly |

### 9.2 Keyboard Navigation, Touch/Pen & MSAA/UIA Accessibility

- **Single Retained Source of Truth (`LayoutFrame`):** Each native surface computes one immutable `LayoutFrame` per revision. GPU painting, pointer hit-testing, focus traversal, kernel click-through regions, and **Windows UI Automation (`WM_GETOBJECT` -> `IRawElementProviderFragmentRoot`)** all consume that exact frame — making visual/accessible bounds drift impossible.
- **Token-Retired Invocations:** Every interactive node carries a monotonic generation token; when a menu closes, page changes, or layout updates, prior tokens retire immediately so delayed UIA `Invoke` / `Toggle` / `RangeValue` / `Value` calls never trigger a stale control.
- **Universal Keyboard Model:** `Tab` / `Shift+Tab` traverses focusable regions; `Arrow` keys navigate strips, grids, sliders, and menus (RTL-aware); `Home` / `End` jump to extremities; `Enter` / `Space` activate; `Esc` pops strictly one overlay layer at a time (`Context Menu` -> `Dropdown` -> `Flyout` -> `Modal` -> `OmniSearch`) and returns focus to the previous foreground application without stealing focus.
- **Hit Targets & Pointer Ergonomics:** Every interactive control guarantees a minimum hit target of **`>= 28 x 28 DIP`** (even when its visual icon is `14–16 DIP`), with full Windows Touch and Pen support (`WM_POINTER*`).

---

## 10. On-Demand Settings Studio & Theme Studio Layout

In `v8.4.9`, Settings is mounted permanently inside the `crown.html` WebView2 DOM. In `v9.0` (`aurora-settings`, *Target*), Settings Studio becomes a **dedicated, on-demand Pure Native Direct2D + WinRT `Frosted Mica` window** spawned via `aurora.exe --studio` (or `Open-Aurora-Studio.cmd` / Dock & Crown Settings action) and **completely torn down on close (`0 MB` idle background RAM)**.

### 10.1 Responsive Window Chrome & Layout Geometry

- **Default Window Size:** `1040 x 740 DIP` (clamped to `76% x 82%` of the active monitor's work area; minimum `720 x 520 DIP`).
- **Titlebar (`38 DIP` frameless):** Left Aurora mark + window title; centered live **`Search settings...`** pill with instant fuzzy deep-jump and matching-row highlight; right native caption controls (`Minimize`, `Maximize`, `Close`).
- **Adaptive Navigation Rail:**
  - `>= 900 DIP` width: **`232 DIP` full rail** with clear icon + label items (`Appearance & Themes`, `Dock & Taskbar`, `Dynamic Island`, `Widgets`, `Windows & Shortcuts`, `Tools & Telemetry`, pinned footer: `Backup & Updates`, `Diagnostics & About`).
  - `720–899 DIP` width: Collapses cleanly into a **`56 DIP` icon rail** with native tooltips so content never cramps.
- **Zero-Clutter Control Rows:** Main pane sits on `Frosted Mica` (with high-contrast scrim guaranteeing `>= 5.2:1` secondary caption legibility). Rows are separated strictly by full-width `1 DIP` `hairline_divider` rules — **zero card-in-card nesting**:
  - Left column: `RowTitle` (`13.0 DIP` semibold) + `Caption` (`11.5 DIP`, wrapped at `max-width: 420 DIP`).
  - Right column: Fixed **`180 DIP` aligned control rail** (tactile switches, custom native dropdowns, precision sliders with right-aligned tabular readouts, single contextual `Reset` action).

### 10.2 Zero-Worker Live Preview Canvas & Unified Theme Studio

- **Zero Extra Telemetry Workers:** The top stage of `Appearance & Themes`, `Dock & Taskbar`, `Dynamic Island`, and `Widgets` renders a **live interactive miniature preview** directly using the shared `aurora-render` painter fed by read-only state snapshots from the running shell — spawning **zero duplicate audio, Bluetooth, weather, or process pollers**.
- **Curated 3-Column Theme Gallery:** Groups themes clearly into **Dark Flagships**, **Light Flagships (Porcelain & Paper)**, **Tactile & Hardware**, and **Custom Packs**. Each preview card shows a miniature rendered Dock + material swatch + two accent dots + crisp selected border/check indicator.
- **Integrated 2D HSV & Material Studio:** Preserves Aurora's signature live 2D HSV color picker, wallpaper-accent extraction button, material selector (`Clear Crystal` / `Liquid Glass` / `Frosted Mica` / `Porcelain Matte` / `OLED Ink`), blur/opacity sliders, and real-time **WCAG contrast badge** (e.g., `AAA 14.2:1` / `AA 5.8:1`), ensuring every user-crafted theme remains legible and refined.
