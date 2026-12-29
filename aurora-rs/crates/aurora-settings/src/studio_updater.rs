//! Non-blocking verified auto-updater state machine, background Win32 wake worker,
//! allowlisted GitHub release link opener, and SHA-256 + `WinVerifyTrust` installer launcher
//! for Settings Studio (`aurora.exe --studio`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

use aurora_core::ReleaseManifest;
use aurora_storage::{
    aurora_data_dir, check_for_updates, download_and_verify_installer, is_allowed_release_url,
    is_valid_semver_version, UpdateCheckOutcome,
};
use aurora_win32::launch_target;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::model::StudioState;

/// Private Win32 message posted by the background updater worker to wake the Studio UI thread.
pub(crate) const WM_STUDIO_UPDATE_EVENT: u32 = WM_APP + 0x41;

const OFFICIAL_LATEST_RELEASE_URL: &str =
    "https://github.com/MuharremDidici/ProjectAurora/releases/latest";

/// Live lifecycle state of the Settings Studio verified updater.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum StudioUpdatePhase {
    #[default]
    Idle,
    Checking,
    UpToDate {
        checked_at_hhmm: String,
        version: String,
    },
    UpdateAvailable {
        manifest: ReleaseManifest,
        checked_at_hhmm: String,
    },
    Downloading {
        manifest: ReleaseManifest,
        progress_pct: u8,
    },
    ReadyToInstall {
        version: String,
        installer_path: PathBuf,
    },
    Error {
        message: String,
        last_manifest: Option<ReleaseManifest>,
    },
}

/// Event sent from the background updater thread to the Studio STA UI thread.
#[derive(Debug, Clone)]
pub enum StudioUpdateEvent {
    CheckFinished(UpdateCheckOutcome),
    DownloadProgress {
        version: String,
        progress_pct: u8,
    },
    DownloadFinished {
        version: String,
        manifest: ReleaseManifest,
        result: Result<PathBuf, String>,
    },
}

/// Applies a [`StudioUpdateEvent`] to `state`, updating `update_phase`,
/// `preview.update_status_label`, and `revision`. Returns `Some(installer_path)` when a
/// verified installer download finishes and is ready to launch.
pub fn apply_update_event(
    state: &mut StudioState,
    ev: StudioUpdateEvent,
    checked_at_hhmm: &str,
) -> Option<PathBuf> {
    match ev {
        StudioUpdateEvent::CheckFinished(outcome) => {
            if outcome.success && outcome.update_available {
                if let Some(manifest) = outcome.manifest {
                    state.preview.update_status_label = format!(
                        "Yeni sürüm hazır: v{} · SHA-256 doğrulandı ({checked_at_hhmm})",
                        manifest.version
                    );
                    state.update_phase = StudioUpdatePhase::UpdateAvailable {
                        manifest,
                        checked_at_hhmm: checked_at_hhmm.into(),
                    };
                } else {
                    state.preview.update_status_label = outcome.message.clone();
                    state.update_phase = StudioUpdatePhase::Error {
                        message: outcome.message,
                        last_manifest: None,
                    };
                }
            } else if outcome.success {
                state.preview.update_status_label = format!(
                    "Aurora v{} en güncel sürüm · Denetim {checked_at_hhmm}",
                    outcome.current_version
                );
                state.update_phase = StudioUpdatePhase::UpToDate {
                    checked_at_hhmm: checked_at_hhmm.into(),
                    version: outcome.current_version,
                };
            } else {
                state.preview.update_status_label = outcome.message.clone();
                state.update_phase = StudioUpdatePhase::Error {
                    message: outcome.message,
                    last_manifest: None,
                };
            }
            state.bump_revision();
            None
        }
        StudioUpdateEvent::DownloadProgress {
            version,
            progress_pct,
        } => {
            let clamped = progress_pct.min(99);
            if let StudioUpdatePhase::Downloading {
                progress_pct: ref mut p,
                ..
            } = state.update_phase
            {
                *p = clamped;
                state.preview.update_status_label =
                    format!("Aurora v{version} indiriliyor… %{clamped} (SHA-256 & WinVerifyTrust)");
                state.bump_revision();
            }
            None
        }
        StudioUpdateEvent::DownloadFinished {
            version,
            manifest,
            result,
        } => match result {
            Ok(path) => {
                state.update_phase = StudioUpdatePhase::ReadyToInstall {
                    version: version.clone(),
                    installer_path: path.clone(),
                };
                state.preview.update_status_label = format!(
                    "Aurora v{version} doğrulandı (SHA-256 & WinVerifyTrust) · Kurulum başlatılıyor…"
                );
                state.bump_revision();
                Some(path)
            }
            Err(err) => {
                state.preview.update_status_label = err.clone();
                state.update_phase = StudioUpdatePhase::Error {
                    message: err,
                    last_manifest: Some(manifest),
                };
                state.bump_revision();
                None
            }
        },
    }
}

/// Returns the allowlisted official GitHub release page URL for `manifest` (or `/releases/latest`).
pub fn official_release_page_url(manifest: Option<&ReleaseManifest>) -> String {
    if let Some(m) = manifest {
        let ver = m.version.trim().trim_start_matches(['v', 'V']);
        if is_valid_semver_version(ver) {
            return format!("https://github.com/MuharremDidici/ProjectAurora/releases/tag/v{ver}");
        }
    }
    OFFICIAL_LATEST_RELEASE_URL.into()
}

/// Opens the official GitHub release page after enforcing the HTTPS release URL allowlist.
pub fn open_official_release_page(manifest: Option<&ReleaseManifest>) -> bool {
    let url = official_release_page_url(manifest);
    if !is_allowed_release_url(&url) {
        return false;
    }
    launch_target(&url)
}

/// Launches a SHA-256 + `WinVerifyTrust`-verified installer executable.
/// Returns `Ok(true)` when launching `--update --wait-pid=<PID>` over an existing per-user install
/// (signaling Studio to close cleanly), or `Ok(false)` when opening the interactive GUI wizard.
pub fn launch_verified_installer(installer_path: &Path) -> Result<bool, String> {
    if !installer_path.is_file() {
        return Err("Doğrulanan kurulum dosyası bulunamadı.".into());
    }
    let is_exe = installer_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe {
        return Err("Geçersiz kurulum dosyası uzantısı.".into());
    }

    let installed_exe = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("Programs").join("ProjectAurora").join("aurora.exe"));
    let is_installed = installed_exe.is_some_and(|p| p.is_file());

    let mut cmd = Command::new(installer_path);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if is_installed {
        cmd.arg("--update")
            .arg(format!("--wait-pid={}", std::process::id()));
    }
    cmd.spawn()
        .map_err(|e| format!("Kurulum başlatılamadı: {e}"))?;
    Ok(is_installed)
}

/// Lightweight background worker running HTTPS update checks and verified installer downloads
/// off the Studio UI thread.
pub(crate) struct StudioUpdaterWorker {
    tx: Sender<StudioUpdateEvent>,
    rx: Receiver<StudioUpdateEvent>,
    busy: bool,
}

impl StudioUpdaterWorker {
    pub(crate) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            busy: false,
        }
    }

    pub(crate) fn start_check(&mut self, hwnd: HWND, manifest_url: String) {
        if self.busy {
            return;
        }
        self.busy = true;
        let tx = self.tx.clone();
        let hwnd_raw = hwnd.0 as isize;
        let spawned = std::thread::Builder::new()
            .name("aurora-studio-updater".into())
            .spawn(move || {
                let outcome = check_for_updates(&manifest_url);
                let _ = tx.send(StudioUpdateEvent::CheckFinished(outcome));
                post_update_wake(hwnd_raw);
            });
        if spawned.is_err() {
            self.busy = false;
            let _ = self
                .tx
                .send(StudioUpdateEvent::CheckFinished(UpdateCheckOutcome {
                    success: false,
                    update_available: false,
                    current_version: aurora_core::AURORA_VERSION.into(),
                    latest_version: aurora_core::AURORA_VERSION.into(),
                    message: "Güncelleme iş parçacığı başlatılamadı.".into(),
                    manifest: None,
                }));
            post_update_wake(hwnd_raw);
        }
    }

    pub(crate) fn start_download_and_verify(&mut self, hwnd: HWND, manifest: ReleaseManifest) {
        if self.busy {
            return;
        }
        self.busy = true;
        let tx = self.tx.clone();
        let hwnd_raw = hwnd.0 as isize;
        let ver = manifest.version.clone();
        let dest_dir = aurora_data_dir().join("updates");
        let spawned = std::thread::Builder::new()
            .name("aurora-studio-dl".into())
            .spawn(move || {
                let mut last_sent: u8 = 0;
                let tx_prog = tx.clone();
                let ver_prog = ver.clone();
                let res = download_and_verify_installer(&manifest, &dest_dir, |pct| {
                    if pct >= last_sent.saturating_add(2) || pct == 99 {
                        last_sent = pct;
                        let _ = tx_prog.send(StudioUpdateEvent::DownloadProgress {
                            version: ver_prog.clone(),
                            progress_pct: pct,
                        });
                        post_update_wake(hwnd_raw);
                    }
                })
                .map_err(|e| e.to_string());
                let _ = tx.send(StudioUpdateEvent::DownloadFinished {
                    version: ver,
                    manifest,
                    result: res,
                });
                post_update_wake(hwnd_raw);
            });
        if spawned.is_err() {
            self.busy = false;
        }
    }

    pub(crate) fn try_recv(&self) -> Option<StudioUpdateEvent> {
        self.rx.try_recv().ok()
    }

    pub(crate) fn clear_busy(&mut self) {
        self.busy = false;
    }
}

fn post_update_wake(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    if hwnd.0.is_null() {
        return;
    }
    // SAFETY: `PostMessageW` is thread-safe across threads; if the Studio window was already
    // closed while the worker finished, Win32 cleanly returns an error which we ignore.
    unsafe {
        let _ = PostMessageW(hwnd, WM_STUDIO_UPDATE_EVENT, WPARAM(0), LPARAM(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest(version: &str) -> ReleaseManifest {
        ReleaseManifest {
            version: version.into(),
            published_at_utc: "2026-12-29T16:00:00Z".into(),
            download_url: format!(
                "https://github.com/MuharremDidici/ProjectAurora/releases/download/v{version}/Aurora-Kurulum-v{version}-x64.exe"
            ),
            sha256: "A".repeat(64),
            release_notes: "Test release notes".into(),
        }
    }

    #[test]
    fn update_state_machine_transitions_cover_available_download_ready_uptodate_and_error() {
        let mut state = StudioState::default();
        assert_eq!(state.update_phase, StudioUpdatePhase::Idle);

        // 1. UpdateAvailable -> Downloading progress -> ReadyToInstall
        let man = sample_manifest("9.2.0");
        let rev0 = state.revision;
        let ready = apply_update_event(
            &mut state,
            StudioUpdateEvent::CheckFinished(UpdateCheckOutcome {
                success: true,
                update_available: true,
                current_version: "9.1.0".into(),
                latest_version: "9.2.0".into(),
                message: "Yeni sürüm hazır: v9.2.0".into(),
                manifest: Some(man.clone()),
            }),
            "19:45",
        );
        assert!(ready.is_none());
        assert!(state.revision > rev0);
        assert_eq!(
            state.update_phase,
            StudioUpdatePhase::UpdateAvailable {
                manifest: man.clone(),
                checked_at_hhmm: "19:45".into(),
            }
        );
        assert!(state.preview.update_status_label.contains("v9.2.0"));

        state.update_phase = StudioUpdatePhase::Downloading {
            manifest: man.clone(),
            progress_pct: 0,
        };
        assert!(apply_update_event(
            &mut state,
            StudioUpdateEvent::DownloadProgress {
                version: "9.2.0".into(),
                progress_pct: 42,
            },
            "19:46",
        )
        .is_none());
        assert_eq!(
            state.update_phase,
            StudioUpdatePhase::Downloading {
                manifest: man.clone(),
                progress_pct: 42,
            }
        );
        assert!(state.preview.update_status_label.contains("%42"));

        let fake_exe = PathBuf::from(r"C:\Temp\Aurora-Kurulum-v9.2.0-x64.exe");
        let launched = apply_update_event(
            &mut state,
            StudioUpdateEvent::DownloadFinished {
                version: "9.2.0".into(),
                manifest: man.clone(),
                result: Ok(fake_exe.clone()),
            },
            "19:46",
        );
        assert_eq!(launched, Some(fake_exe.clone()));
        assert_eq!(
            state.update_phase,
            StudioUpdatePhase::ReadyToInstall {
                version: "9.2.0".into(),
                installer_path: fake_exe,
            }
        );

        // 2. Download error preserves `last_manifest`
        assert!(apply_update_event(
            &mut state,
            StudioUpdateEvent::DownloadFinished {
                version: "9.2.0".into(),
                manifest: man.clone(),
                result: Err("SHA-256 doğrulama hatası".into()),
            },
            "19:47",
        )
        .is_none());
        assert_eq!(
            state.update_phase,
            StudioUpdatePhase::Error {
                message: "SHA-256 doğrulama hatası".into(),
                last_manifest: Some(man),
            }
        );

        // 3. UpToDate outcome
        assert!(apply_update_event(
            &mut state,
            StudioUpdateEvent::CheckFinished(UpdateCheckOutcome {
                success: true,
                update_available: false,
                current_version: "9.1.0".into(),
                latest_version: "9.1.0".into(),
                message: "Aurora v9.1.0 en güncel sürüm.".into(),
                manifest: None,
            }),
            "19:48",
        )
        .is_none());
        assert_eq!(
            state.update_phase,
            StudioUpdatePhase::UpToDate {
                checked_at_hhmm: "19:48".into(),
                version: "9.1.0".into(),
            }
        );
        assert!(state.preview.update_status_label.contains("19:48"));

        // 4. Check error
        assert!(apply_update_event(
            &mut state,
            StudioUpdateEvent::CheckFinished(UpdateCheckOutcome {
                success: false,
                update_available: false,
                current_version: "9.1.0".into(),
                latest_version: "9.1.0".into(),
                message: "Güncelleme sunucusuna ulaşılamadı.".into(),
                manifest: None,
            }),
            "19:49",
        )
        .is_none());
        assert_eq!(
            state.update_phase,
            StudioUpdatePhase::Error {
                message: "Güncelleme sunucusuna ulaşılamadı.".into(),
                last_manifest: None,
            }
        );
    }

    #[test]
    fn official_release_page_url_always_passes_allowlist() {
        let valid = sample_manifest("9.1.0");
        let u_valid = official_release_page_url(Some(&valid));
        assert_eq!(
            u_valid,
            "https://github.com/MuharremDidici/ProjectAurora/releases/tag/v9.1.0"
        );
        assert!(is_allowed_release_url(&u_valid));

        let bad = sample_manifest("9.1.0/../../evil");
        let u_bad = official_release_page_url(Some(&bad));
        assert_eq!(u_bad, OFFICIAL_LATEST_RELEASE_URL);
        assert!(is_allowed_release_url(&u_bad));

        let u_none = official_release_page_url(None);
        assert_eq!(u_none, OFFICIAL_LATEST_RELEASE_URL);
        assert!(is_allowed_release_url(&u_none));
    }
}
