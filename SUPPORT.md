# Support & Troubleshooting — Project Aurora

Need help with **Project Aurora** on Windows 11? This guide covers instant taskbar recovery, Safe Mode diagnostics, common troubleshooting steps, and how to file an actionable bug report.

> **Security issues:** Never open a public GitHub issue for vulnerabilities. Use the private disclosure path in [SECURITY.md](SECURITY.md).

---

## 1. Emergency Recovery: Restoring the Native Windows 11 Taskbar

Project Aurora **never** modifies, injects into, or terminates `explorer.exe`. A built-in zero-CPU Watchdog (`aurora.exe --watchdog-pid <PID>`) automatically restores the Windows taskbar in `< 100 ms` on any unexpected exit.

If the native taskbar ever remains hidden, restore it immediately using any of the three methods below (also documented offline in [docs/QA/Native_Taskbar_Recovery_Guide.md](docs/QA/Native_Taskbar_Recovery_Guide.md)):

### Method A — One-Click Script (Fastest)
Double-click **`Restore-Windows-Taskbar.cmd`** in the repository root, or run in PowerShell:
```powershell
.\Restore-Windows-Taskbar.cmd
```
This calls `aurora.exe --restore-taskbar` if installed/built, or falls back to a standalone Win32 `SHAppBarMessage` + `ShowWindow` PowerShell recovery routine that works even if `aurora.exe` is deleted.

### Method B — Direct CLI Flag
```powershell
& "$env:LOCALAPPDATA\Programs\ProjectAurora\aurora.exe" --restore-taskbar
```

### Method C — Windows Settings (100% Built-In)
1. Press `Win + R`, type `ms-settings:taskbar`, and press `Enter`.
2. Expand **Taskbar behaviors** (*Görev çubuğu davranışları*).
3. Uncheck **Automatically hide the taskbar** (*Görev çubuğunu otomatik olarak gizle*).

---

## 2. Launching in Safe Mode

If a theme, widget layout, or multi-monitor configuration causes visual glitches or crashes:

```powershell
# From the repository root:
.\Start-Aurora-SafeMode.cmd

# Or from an installed copy:
& "$env:LOCALAPPDATA\Programs\ProjectAurora\aurora.exe" --safe-mode
```

**What Safe Mode does:**
- Keeps the native Windows 11 taskbar visible (`hide_native_taskbar_while_active = false`).
- Disables Dock WorkArea reservation (`reserve_dock_work_area = false`) so no screen area is locked.
- Lets you safely open Aurora Studio, reset a theme or widget, export a backup, or inspect logs.

> **Automatic Safe Mode (`StartupCrashSentinel`):** If Project Aurora experiences **3 consecutive unclean boots** (tracked in `%LOCALAPPDATA%\ProjectAurora\data\boot_sentinel.json`), it automatically launches into Safe Mode on the next start.

---

## 3. Common Troubleshooting Steps

### 3.1 White or Opaque Frame Around Crown/Dock After Sleep or Unlock (`v8.4.x`)
- Ensure you are running **`v8.4.9`** or newer, which includes staged post-sleep DWM/WebView2 transparency recovery (`v8.4.4`) and `ProcessFailed` self-healing.
- If a GPU driver reset leaves a stale surface, restart Aurora cleanly or run **Self-Heal** in Aurora Studio. *(Note: `v9.0 Pure Native` removes WebView2 completely to eliminate this failure class — see [ADR-014](docs/ADR/ADR-014-Pure-Native-Zero-WebView2-GPU-Shell.md).)*

### 3.2 Corrupted Preferences or Widget Layout
- Aurora automatically rotates unparseable JSON files to `*.corrupt.<unix_ts>.bak` inside `%LOCALAPPDATA%\ProjectAurora\data\` and falls back to safe defaults.
- To manually reset settings while preserving clipboard and database data, close Aurora and temporarily rename `%LOCALAPPDATA%\ProjectAurora\data\shell_settings.json` or `widgets_layout.json`.

### 3.3 Windows SmartScreen Warning on Local / Unsigned Builds
- Community releases built without an EV Authenticode certificate may trigger Windows SmartScreen on first run.
- Always verify the installer's **SHA-256** digest against `release-manifest.json` on the official [GitHub Releases](https://github.com/MuharremDidici/ProjectAurora/releases/latest) page before clicking **More info -> Run anyway**. See [docs/Kod-Imzalama-ve-Dagitim.md](docs/Kod-Imzalama-ve-Dagitim.md) for signing details.

### 3.4 Clean Uninstall
- Open **Windows Settings -> Apps -> Installed apps -> Project Aurora -> Uninstall**, or run:
  ```powershell
  & "$env:LOCALAPPDATA\Programs\ProjectAurora\uninstall.exe" --uninstall
  ```
- Uninstalling automatically restores the native Windows taskbar and removes `HKCU` Startup/Uninstall entries while preserving your user data in `%LOCALAPPDATA%\ProjectAurora\data\`. Delete `%LOCALAPPDATA%\ProjectAurora\` manually if you want a full wipe.

---

## 4. Where to Get Help

- **Bug Reports & Feature Requests:** [GitHub Issues](https://github.com/MuharremDidici/ProjectAurora/issues)
- **Installation & Upgrade Guide (Turkish):** [docs/Product/Tek_Tik_Kurulum_ve_Dagitim_Kilavuzu.md](docs/Product/Tek_Tik_Kurulum_ve_Dagitim_Kilavuzu.md)
- **Release Notes & Changelogs:** [RELEASE_NOTES.md](RELEASE_NOTES.md)
- **Offline Taskbar Recovery Reference:** [docs/QA/Native_Taskbar_Recovery_Guide.md](docs/QA/Native_Taskbar_Recovery_Guide.md)

---

## 5. Bug Report Checklist

Please include the following details when opening a GitHub Issue so maintainers can reproduce and fix it quickly:

1. **Project Aurora Version:** Exact version (e.g., `v8.4.9`) and whether installed via `Aurora-Kurulum-*.exe` or built locally from source.
2. **Windows 11 Build:** Output of `winver` (e.g., `Windows 11 24H2 Build 26100.xxxx`).
3. **Display & DPI Topology:** Number of monitors, resolutions, refresh rates (e.g., `2560x1440 @ 144Hz, 125% DPI`), and Dock edge (`Bottom` / `Left` / `Right`).
4. **Active Shell Configuration:** Theme name, Shell style, Island style, and relevant enabled Dock/Desktop widgets.
5. **Exact Steps to Reproduce:** Clear numbered steps, expected result vs. actual result, and screenshots or short video if visual.
6. **Sanitized Diagnostic Log:** Attach the relevant excerpt from `%LOCALAPPDATA%\ProjectAurora\logs\aurora-YYYYMMDD.jsonl`.

### Safety Notice Before Attaching Files to Public Issues
- `PrivacySafeLogger` strips clipboard text, notification bodies, and API keys from `aurora-YYYYMMDD.jsonl`, **but always skim any log or screenshot before uploading** to make sure window titles, usernames, or local paths you wish to keep private are redacted.
- **Never** upload `%LOCALAPPDATA%\ProjectAurora\data\ai_vault.dpapi`, `clipboard_vault.db`, or raw personal backups to a public GitHub issue.
