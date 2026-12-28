# Privacy Policy — Project Aurora

## 1. The Short Version

- **Local-first by design:** Your preferences, pinned shortcuts, notes, todos, clipboard vault, notification history, and widget layouts stay exclusively on your Windows 11 PC.
- **Zero analytics, zero telemetry, zero accounts:** Project Aurora contains no analytics SDKs, no crash-reporting servers, no ad trackers, no account sign-in, and no cloud sync.
- **Explicit network transparency:** Every outbound network call in the codebase is enumerated in Section 3 below and is either user-configurable/toggleable or strictly opt-in.

---

## 2. Exact Local Storage Footprint

Project Aurora runs as a standard user (`asInvoker`) and stores all runtime data inside your local Windows user profile.

### 2.1 Application Data (`%LOCALAPPDATA%\ProjectAurora\data\`)
| File | Purpose | Notes |
| --- | --- | --- |
| `shell_settings.json` | Shell preferences (theme, layout, DPI, weather city, feature toggles) | Atomic write; corrupt files rotated to `*.corrupt.<ts>.bak` |
| `widgets_layout.json` | Desktop widget layout, 16 Dock micro-widget configs, todos, countdown, AI quota settings | Atomic write; UTF-8 Turkish mojibake auto-healed |
| `aurora.db` | SQLite (WAL): pinned shortcuts, workspace profiles, persistent notification history, key-value state | Local-only; schema-compatible across upgrades |
| `clipboard_vault.db` | SQLite (WAL): local clipboard history | Automatically skips password-manager/sensitive copies (see Section 4) |
| `clip_images\` | Local image attachments referenced by `clipboard_vault.db` | Stored strictly on-device alongside clipboard history |
| `ai_vault.dpapi` | Optional AI provider API keys (`openai`, `claude`, `gemini`) | Encrypted via Windows **DPAPI** (`CryptProtectData`, bound to current user); never plaintext |
| `scratchpad.txt` | Local Quick Scratchpad plain text | Atomic write; stays strictly on-device |
| `agenda_notes.json` | Local agenda/quick notes | Atomic write |
| `drop_shelf.json` | Local Drop Shelf file references | Atomic write |
| `search_frecency.json` | Local OmniSearch frequency/recency ranking | Stays strictly on-device |
| `boot_sentinel.json` | Unclean-boot counter (`StartupCrashSentinel`) for automatic Safe Mode recovery | Triggers Safe Mode after 3 consecutive unclean boots |
| `glass_guard.json` *(Target `v9.0`)* | `GlassCrashGuard` optical backdrop trial state (`dwm.exe` PID + timestamp) | Local-only DWM crash safety fallback for WinRT Composition glass |
| `clean_exit.flag` | Clean shutdown marker checked by `--watchdog-pid` | Temporary runtime sentinel |

### 2.2 Diagnostic Logs (`%LOCALAPPDATA%\ProjectAurora\logs\`)
- Daily structured JSONL logs (`aurora-YYYYMMDD.jsonl`) written by `PrivacySafeLogger` (`aurora-storage/src/logger.rs`).
- **Automatic retention:** Logs older than **14 days** are automatically deleted on startup.
- **Sanitization guarantee:** Logs record lifecycle events, DPI/WorkArea geometry, update verification status, and sanitized error codes — **never** clipboard contents, notification message bodies, API keys, or personal file contents. Logs are never uploaded anywhere.

### 2.3 Transient Caches (`%LOCALAPPDATA%\ProjectAurora\cache\`)
- `cache\wpn_snap\` — short-lived shared-read WAL copies of the Windows notification database (cleaned automatically on startup/exit).
- `cache\ui\` and `cache\wv2_rs\` *(Current `v8.4.9` only)* — materialized local HTML/CSS/JS UI assets for `https://aurora.local/` and the single shared WebView2 profile folder. **Both directories are eliminated in `v9.0 Pure Native` ([ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md)).**

### 2.4 Installation & Registry Entries (Standard User `HKCU` Only)
- Binaries: `%LOCALAPPDATA%\Programs\ProjectAurora\` (`aurora.exe`, `uninstall.exe`; plus `WebView2Loader.dll` on GNU `v8.4.9` builds only).
- Uninstall entry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\ProjectAurora`
- Optional auto-start: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`ProjectAurora`)

---

## 3. Complete External & Network Call Inventory

Project Aurora makes **zero** analytics or background telemetry requests. The table below documents **every** network call present in `aurora-rs/` (`v8.4.9`), whether it is default-active or opt-in, and what data leaves your PC:

| Feature | Activation | Endpoint(s) | Data Sent | How to Disable |
| --- | --- | --- | --- | --- |
| **In-App Update Checker** | Enabled by default (`auto_check_updates_enabled = true`) | `https://github.com/MuharremDidici/ProjectAurora/releases/latest/download/release-manifest.json` and GitHub Releases API / official GitHub release CDNs | Standard HTTPS GET request (`User-Agent`); no device ID or personal data | Toggle **Auto-Check Updates** off in Settings |
| **Weather Widget & City Search** | Weather Dock widget enabled by default (`İstanbul` until changed); city search on user input | `https://api.open-meteo.com/v1/forecast?...` and `https://geocoding-api.open-meteo.com/v1/search?...` | Configured latitude/longitude (rounded to 4 decimals) or typed city query; never uses GPS/Windows Location | Disable the Weather Dock/Desktop widgets |
| **Market & FX Ticker** | **Opt-in only** (fires only when a `market` Dock or Desktop widget is enabled) | `https://open.er-api.com/v6/latest/USD` and `https://api.coingecko.com/api/v3/simple/price?...` | Keyless public HTTPS GET (`USD/TRY`, `EUR/TRY`, `BTC/USD`); zero personal data | Keep `market` widget disabled |
| **Desktop AI Quota (Layer 1 API)** | **Opt-in only** (fires only if you manually add an API key into `ai_vault.dpapi`) | `https://api.openai.com/v1/organization/costs` or `/v1/models`; `https://api.anthropic.com/v1/models`; `https://generativelanguage.googleapis.com/v1beta/models?pageSize=1` | Your user-supplied API key in official auth headers to query spend or rate-limit headers | Remove the API key in AI Quota settings (Layers 2 & 3 stay 100% local) |
| **Local AI Monitor (`local-ai`)** | **Opt-in only** (loopback `127.0.0.1` only — zero internet traffic) | `http://127.0.0.1:11434/api/ps` (Ollama), `http://127.0.0.1:1234/v1/models` (LM Studio) | Loopback HTTP probe only; never leaves your PC | Keep `local-ai` widget disabled |
| **LAN QR AirDrop** | **User-initiated only** (one file per share, expires in 5 min or on Stop) | Ephemeral `http://<LAN-IP>:<port>/dl/<128-bit-token>` served locally by your PC | Serves only the single file you picked to devices on your local network that scan the QR code | Click **Stop** or let the 5-minute timer expire |
| **OmniSearch Web Shortcuts** | **User-initiated only** (never sends keystrokes while typing) | Opens your default browser to `google.com`, `youtube.com`, or `github.com` only when you press Enter on a web search action | Handled directly by your web browser | Do not invoke web search shortcuts |

> **v8.4.9 WebView2 Hardening Note:** While `v8.4.9` still hosts a local WebView2 runtime, Aurora launches it with `--disable-extensions --disable-sync --disable-background-networking --disable-component-update --disable-features=Translate,OptimizationHints,MediaRouter,AutofillServerCommunication`, restricts navigation strictly to `https://aurora.local/`, and locks down `Content-Security-Policy` to `connect-src 'self' https://aurora.local`. Target `v9.0 Pure Native` removes WebView2 completely.

---

## 4. Local OS Sensors & Read-Only Privacy Guarantees

To deliver native shell features without cloud services, Aurora reads specific local Windows state **strictly on-device**:

- **Camera & Microphone Privacy Indicator (`PrivacyWatcher`):** Watches `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{microphone,webcam}` via zero-idle-CPU `RegNotifyChangeKeyValue` to display active privacy LEDs and Windows mic mute/block status. Aurora never accesses your camera feed or records microphone audio.
- **Notifications & App Badges:** Reads `%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db` via a shared-read WAL snapshot (only when metadata/WAL header changes) to render unread badges and optional local `NotificationHistory` inside `aurora.db`.
- **Microsoft Teams Live Presence (Optional):** Reads local Teams log folders (`%LOCALAPPDATA%\Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\Logs` or classic Teams `logs.txt`) solely to show your status badge on the Dock icon. Toggleable in Settings; never leaves your PC.
- **Local AI CLI Usage (AI Quota Layer 2):** When the `ai-quota` widget is enabled, optionally reads token counts and timestamps from local CLI session transcripts (`%USERPROFILE%\.claude\projects`, `.codex\sessions`, `.gemini\tmp`). Prompt/response contents are never stored or uploaded.
- **Clipboard Vault Secret Exclusion:** Honors Windows `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory == 0` markers so passwords and sensitive secrets copied from password managers are never recorded in `clipboard_vault.db`.
- **Keyboard/Mouse Hooks:** Low-level hooks (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`) detect Aurora global hotkeys, edge peeks, and outside-click popup dismissal. Aurora never logs, stores, or transmits keystrokes.

---

## 5. Exporting, Clearing, or Deleting Your Data

You have complete control over every byte Aurora stores:

1. **Clear Clipboard History / Notification History:** Clear individually or completely from Aurora's UI at any time (pinned clipboard items can also be unpinned and removed).
2. **Remove Saved AI API Keys:** Clear the provider key field in the AI Quota widget or delete `%LOCALAPPDATA%\ProjectAurora\data\ai_vault.dpapi`.
3. **Uninstall the Application (keeps your data intact by default):**
   - Windows Settings -> **Apps** -> **Installed apps** -> **Project Aurora** -> **Uninstall**, or run:
     ```powershell
     & "$env:LOCALAPPDATA\Programs\ProjectAurora\uninstall.exe" --uninstall
     ```
4. **Complete Data Erasure:** After uninstalling, delete the entire local profile directory:
   ```powershell
   Remove-Item -Recurse -Force "$env:LOCALAPPDATA\ProjectAurora"
   ```

---

## 6. Questions & Privacy Concerns

If you have questions about how Project Aurora handles local data or suspect a privacy regression, please open an issue at `https://github.com/MuharremDidici/ProjectAurora/issues` — or report privacy-sensitive security issues privately using the process in [SECURITY.md](SECURITY.md).
