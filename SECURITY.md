# Security Policy

Project Aurora is a desktop shell that runs continuously in the user's Windows 11 session. We treat privilege isolation, OS integrity, secret handling, supply-chain verification, and attack-surface minimization as first-class architectural invariants.

For additional internal background, see [docs/Security/Theme_Package_And_Privacy_Boundary.md](docs/Security/Theme_Package_And_Privacy_Boundary.md) and [PRIVACY.md](PRIVACY.md).

---

## 1. Supported Versions

| Version Line | Architecture | Security Support Status |
| --- | --- | --- |
| **`v8.4.x`** (latest: `v8.4.9`) | 6-crate Pure Rust + 1 Shared WebView2 | **Actively Supported** |
| **`v9.0.x`** *(Planned)* | 100% Pure Native Rust GPU (Zero WebView2) | **Upcoming Primary Line** |
| `v3.0.x` – `v8.3.x` | Earlier Rust hybrid releases | Upgrade to latest `v8.4.x` |
| `v0.x` – `v2.5.1` | Legacy C# / `.NET 10` (retired in `v7.2.0`) | **Unsupported (EOL)** |

---

## 2. Threat Model & Security Architecture

### 2.1 Zero-UAC Execution & Zero `explorer.exe` Injection
- **Standard-User Privilege Only (`asInvoker`):** Both `aurora.exe` ([aurora-rs/crates/aurora-app/build.rs](aurora-rs/crates/aurora-app/build.rs)) and `aurora-setup` execute with `requestedExecutionLevel level="asInvoker" uiAccess="false"`. Project Aurora never requests UAC elevation, installs no Windows services, loads no kernel drivers, and writes only to `%LOCALAPPDATA%` and `HKCU`.
- **Zero Explorer Patching or DLL Injection:** Project Aurora never injects DLLs into `explorer.exe`, never hooks private Explorer internals, never terminates `explorer.exe`, and never writes undocumented registry blobs such as `StuckRects3`.
- **Non-Destructive Shell Interop:** Native taskbar suppression uses documented `SHAppBarMessage` + `ShowWindow` on `Shell_TrayWnd` / `Shell_SecondaryTrayWnd`, paired with an out-of-process zero-CPU Watchdog (`--watchdog-pid`) and offline recovery (`Restore-Windows-Taskbar.cmd`). System tray icons are discovered via documented `NotifyIconSettings` and a transparent standard-user `Shell_TrayWnd` `WM_COPYDATA` proxy that forwards messages safely to Explorer.

### 2.2 Secret Encryption (Windows DPAPI) & Clipboard Secret Exclusion
- **At-Rest Encryption for AI API Keys (`aurora-win32/src/ai_quota.rs`):** Optional API keys entered for the Desktop AI Quota widget (OpenAI / Anthropic / Google Gemini) are encrypted with Windows **DPAPI** (`CryptProtectData` / `CryptUnprotectData` with `CRYPTPROTECT_UI_FORBIDDEN`), cryptographically bound to the current Windows user account, and written atomically to `%LOCALAPPDATA%\ProjectAurora\data\ai_vault.dpapi`. Keys are never written to `shell_settings.json`, SQLite databases, logs, or exported backup bundles.
- **Clipboard Secret Exclusion (`aurora-win32/src/hooks_and_overlays.rs`):** The `WM_CLIPBOARDUPDATE` listener inspects Windows standard clipboard privacy formats — `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory == 0` — before capturing any item. Sensitive copies from password managers (e.g., KeePass, 1Password, Bitwarden, Windows Security) are dropped immediately and never stored in `clipboard_vault.db`.

### 2.3 Hardened Auto-Updater (HTTPS + Allowlist + SemVer + SHA-256 + Authenticode)
Implemented in [aurora-rs/crates/aurora-storage/src/updater.rs](aurora-rs/crates/aurora-storage/src/updater.rs):
- **Strict HTTPS Origin Allowlist (`is_allowed_release_url`):** Rejects non-HTTPS URLs, whitespace/control bytes, path traversal (`..`, `\`), embedded credentials (`user@host`), and any origin outside Project Aurora's official GitHub & GitHub release CDN prefixes:
  - `https://github.com/MuharremDidici/ProjectAurora/`
  - `https://api.github.com/repos/MuharremDidici/ProjectAurora/`
  - `https://raw.githubusercontent.com/MuharremDidici/ProjectAurora/`
  - `https://objects.githubusercontent.com/`
  - `https://release-assets.githubusercontent.com/`
  - `https://github-releases.githubusercontent.com/`
- **Strict SemVer & Anti-Downgrade:** Validates SemVer syntax (`is_valid_semver_version`) and compares versions before offering or staging updates.
- **Mandatory SHA-256 Verification:** Downloaded installers must match the cryptographic SHA-256 digest from `release-manifest.json` (or GitHub Releases API `assets[*].digest` fallback) before execution.
- **Authenticode Integrity (`WinVerifyTrust`):** Calls Windows `WinVerifyTrust` (`WINTRUST_ACTION_GENERIC_VERIFY_V2`). Any tampered or invalid Authenticode signature (`InvalidSignature`) is unconditionally rejected; unsigned community builds rely on mandatory SHA-256 verification and log an explicit `AUTHENTICODE_UNSIGNED` audit event.

### 2.4 Backup Import Sanitization & Command Boundary Hardening
- **Backup Sanitization (`sanitize_backup_bundle` in `aurora-app/src/bridge.rs`):** Importing an `AuroraBackupBundle` JSON file preserves the existing trusted `update_manifest_url` (preventing update-redirect hijacking), strips unsafe widget kinds and photo paths, sanitizes widget IDs to `[A-Za-z0-9_-]{1,64}`, and drops pinned shortcuts targeting script interpreters/shells (`powershell`, `pwsh`, `cmd`, `mshta`, `wscript`, `cscript`, `.ps1`, `.bat`, `.cmd`, `.vbs`, `.hta`, `-EncodedCommand`, `Invoke-Expression`).
- **Command Execution Separation:** OmniSearch quick commands (`runOmniCommand`) are strictly separated from general app launch and URI opening (`openWebUrl` allows only `http://`/`https://`; `openUri` validates via `is_safe_external_uri`).
- **Ephemeral LAN QR AirDrop (`LanQrShareServer` in `aurora-win32/src/productivity.rs`):** Runs **only** when explicitly started by the user for a single regular file; binds an ephemeral port on LAN IPv4; requires a 128-bit Windows CSPRNG (`BCryptGenRandom`) capability token (`/dl/<32-hex>`); allows HTTP `GET` only; enforces a hard cap of 8 concurrent transfers; serves `Content-Type: application/octet-stream`, `X-Content-Type-Options: nosniff`, `Cache-Control: no-store`, and sanitized `Content-Disposition: attachment`; and automatically shuts down after 300 seconds (5 minutes) or immediately on user stop. Note that LAN AirDrop uses plaintext HTTP over the user's local network — avoid sharing confidential files over untrusted public Wi-Fi.

### 2.5 Attack-Surface Elimination: `v8.4.9` WebView2 Hardening -> `v9.0` Total Removal
- **Current (`v8.4.9`) WebView2 Containment:**
  - All HTML/CSS/JS surfaces load exclusively from a virtual local origin (`https://aurora.local/`) backed by embedded assets.
  - `<meta http-equiv="Content-Security-Policy">` restricts `default-src`, `img-src`, and `connect-src` to `'self' https://aurora.local` (plus `data: blob:` where needed), blocking external script/network loads inside the renderer. Because the legacy `v8.4.9` HTML bundles still use inline scripts and styles, `script-src` and `style-src` currently permit `'unsafe-inline'` — a known hybrid-era limitation that `v9.0 Pure Native` eliminates completely by removing WebView2, HTML, and JavaScript.
  - `NavigationStarting` cancels any navigation outside `https://aurora.local/` or `about:blank`; `NewWindowRequested` blocks popup creation.
  - `AuroraOmni` uses a zero-`eval()` recursive-descent AST evaluator (`aurora-core/src/calc.rs` & `ui/shared/omni.js`).
  - `ProcessFailed` implements rate-limited surface recovery (halting after 5 retries in 60s).
- **Target (`v9.0 Pure Native`) Complete Browser Surface Elimination ([ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md)):**
  - Moving Dock, Crown, Flyouts, Desktop Widgets, and on-demand Settings Studio to 100% Pure Native Rust + Direct3D 11 / Direct2D 1.3 / DirectWrite / DirectComposition **permanently eliminates** the entire Chromium/WebView2 process tree, JavaScript/V8 engine, DOM/XSS/HTML-injection class, CSP maintenance burden, and serialized JSON web-message IPC bridge.

---

## 3. Reporting a Vulnerability

**Please do NOT report security vulnerabilities in public GitHub Issues, Discussions, or Pull Requests.**

### Preferred Reporting Channels
1. **GitHub Private Vulnerability Reporting (Recommended):** Open a private security advisory directly at:
   `https://github.com/MuharremDidici/ProjectAurora/security/advisories/new`
2. If private advisories are temporarily unavailable, contact the repository maintainer (`@MuharremDidici`) via GitHub profile contact channels and request an encrypted/private coordination path before sharing exploit details.

### What to Include in Your Report
To help us triage and remediate rapidly, please provide:
- Project Aurora version (e.g., `v8.4.9`) and build target (`MSVC x64` / `GNU` / custom build).
- Windows 11 build number (`winver`).
- Affected component (e.g., updater, DPAPI vault, backup importer, OmniSearch, LAN QR AirDrop, WebView2 bridge, Win32 hook/tray proxy).
- Clear step-by-step reproduction instructions or minimal proof of concept.
- Assessment of potential impact and any suggested remediation.

### Response & Disclosure Timeline
- **Initial acknowledgment:** Within **72 hours** (3 business days).
- **Triage & severity confirmation:** Within **7 days**.
- **Fix & coordinated disclosure:** We aim to release fixes for Critical/High issues within **14–30 days** (and Medium/Low issues in the next scheduled release) and coordinate public disclosure once a patched release is available. We will credit reporters in release notes unless you prefer to remain anonymous.

### In-Scope vs. Out-of-Scope
- **In Scope:** Privilege escalation, arbitrary code/command execution (RCE), XSS/HTML injection in `v8.4.9` surfaces, update verification bypass (URL/SHA-256/Authenticode), secret exposure (DPAPI/clipboard/logs), backup-import bypasses, path traversal, or persistent taskbar lockouts.
- **Out of Scope:** Local attacks that already require arbitrary code execution or administrator access under the victim's Windows user session, social engineering, or upstream vulnerabilities solely within Microsoft Windows / Edge WebView2 (please report those to Microsoft MSRC; note that `v9.0` removes WebView2 altogether).
