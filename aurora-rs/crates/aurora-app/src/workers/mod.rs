//! Background worker orchestration: typed `BgCommand`/`BgReply` channels, `DemandTracker`,
//! event-driven `MediaSessionWatcher` & `PrivacyWatcher`, and deterministic COM/probe RAII guards.

pub mod events;
pub mod file_convert;
pub mod qr_zip;
pub mod search;
pub mod slow;
pub mod telemetry;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use aurora_core::{
    AiProviderQuotaConfig, AiProviderQuotaSnapshot, AppJumpListSnapshot, AudioStateSnapshot,
    BackgroundTrayApp, BluetoothBatteryDevice, DiskUsageEntry, ExternalMonitorBrightness,
    InstalledAppEntry, JumpListItem, LocalAiStatusSnapshot, MarketSnapshot, PhysicalRect,
    PrivacySnapshot, SystemMetricsSnapshot, TrayAppMenuSnapshot, TrayMenuItem, WeatherSnapshot,
};
use aurora_design::BgraSurface;
use aurora_storage::UpdateCheckOutcome;
use aurora_ui::{FolderStackView, OmniFileEntry};
use aurora_win32::{
    BrightnessController, DemandTracker, MediaSessionEvent, MediaSessionWatcher, PrivacyWatcher,
    WpnPollUpdate,
};
use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use parking_lot::RwLock;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

/// Typed commands dispatched from the UI thread to background worker queues.
#[derive(Debug)]
pub enum BgCommand {
    // Fast local queue (`aurora-bg-fast`)
    ExtractIconBgra {
        key: String,
        hwnd: Option<isize>,
        exe_path: String,
        aumid: Option<String>,
        fallback_path: Option<String>,
        size_px: u32,
    },
    ExtractTrayIconBgra {
        key: String,
        exe_path: String,
        pid: u32,
        fallback_path: Option<String>,
        tray_icon_b64: Option<String>,
        size_px: u32,
    },
    RefreshAudioSnapshot {
        include_sessions: bool,
        allow_bt_hfp_mic: bool,
    },
    SetMonitorBrightness {
        id: String,
        pct: u8,
    },
    CheckClipboard,
    ReadFolderStack {
        path: String,
    },
    LoadWidgetPhoto {
        widget_id: String,
        path: String,
    },
    DecodeMediaArtwork {
        track_key: String,
        bytes: Vec<u8>,
    },

    // Search queue (`aurora-bg-search`)
    SearchFiles {
        query: String,
        seq: u64,
    },

    // Slow I/O, HTTP, COM, and dialog queue (`aurora-bg-slow`)
    RefreshSlowHardware,
    RefreshAiQuota(Vec<AiProviderQuotaConfig>),
    RefreshMarket,
    RefreshLocalAiAndDisks,
    RunOcr(PhysicalRect),
    StartGifRecord {
        rect: PhysicalRect,
        stop_flag: Arc<AtomicBool>,
    },
    /// Optional custom GitHub manifest URL (`""` uses the official default manifest;
    /// NEVER pass `AURORA_VERSION` here — `check_for_updates` compares against it internally).
    CheckUpdates(String),
    LoadAppJumpList {
        group_key: String,
        hwnds: Vec<isize>,
        exe_path: String,
        aumid: Option<String>,
        process_name: String,
        display_name: String,
    },
    ExecuteJumpListItem(JumpListItem),
    LaunchAppAsAdmin {
        target: String,
        app_name: String,
    },
    OpenFileProperties {
        path: String,
        app_name: String,
    },
    RevealLocalPath {
        path: String,
        app_name: String,
    },
    LoadTrayAppMenu {
        app: Box<BackgroundTrayApp>,
        force_refresh: bool,
    },
    ExecuteTrayMenuItem {
        app: Box<BackgroundTrayApp>,
        item: TrayMenuItem,
        source: String,
    },
    PickDockFolder,
    PickQrShareFile,
    ZipAndSharePaths {
        paths: Vec<String>,
    },
    ConvertPaths {
        paths: Vec<String>,
        format: Option<String>,
        reveal: bool,
    },
}

/// Typed replies delivered back to the UI thread (zero JSON serialization!).
pub enum BgReply {
    InstalledApps(Vec<InstalledAppEntry>),
    IconBgraReady {
        key: String,
        surface: BgraSurface,
        is_tray: bool,
    },
    AudioSnapshot(AudioStateSnapshot),
    Weather(WeatherSnapshot),
    AiQuota(Vec<AiProviderQuotaSnapshot>),
    Market(MarketSnapshot),
    LocalAiAndDisks {
        local_ai: LocalAiStatusSnapshot,
        disks: Vec<DiskUsageEntry>,
    },
    LiveHardware {
        gpu: aurora_widgets::GpuTelemetry,
        disk_io: aurora_widgets::DiskIoTelemetry,
    },
    LiveNetwork {
        net: aurora_win32::LiveNetworkInfo,
        ping_ms: Option<u32>,
        dns_ms: Option<u32>,
    },
    ListeningPorts(Vec<aurora_widgets::PortListenerEntry>),
    Bluetooth(Vec<BluetoothBatteryDevice>),
    Brightness(Vec<ExternalMonitorBrightness>),
    Metrics(SystemMetricsSnapshot),
    TrayApps(Vec<BackgroundTrayApp>),
    WpnUpdate(WpnPollUpdate),
    ClipboardText {
        text: String,
    },
    ClipboardImage {
        width: i32,
        height: i32,
        png_bytes: Vec<u8>,
        thumb_b64: String,
    },
    FileSearch {
        seq: u64,
        files: Vec<OmniFileEntry>,
    },
    FolderStackReady(FolderStackView),
    WidgetPhotoReady {
        widget_id: String,
        path: String,
        surface: BgraSurface,
    },
    OcrDone(Option<String>),
    GifDone(Result<(u32, u64, String), String>),
    UpdateChecked(UpdateCheckOutcome),
    AppJumpListReady {
        group_key: String,
        snapshot: AppJumpListSnapshot,
        icons: Vec<(usize, BgraSurface)>,
    },
    JumpListExecFailed {
        title: String,
        err: String,
    },
    TrayAppMenuReady {
        app: Box<BackgroundTrayApp>,
        snapshot: Box<TrayAppMenuSnapshot>,
        jump_snapshot: Option<AppJumpListSnapshot>,
        diag: String,
        elapsed_ms: u64,
    },
    TrayMenuExecFailed {
        title: String,
        err: String,
        diag: String,
    },
    DockFolderPicked(String),
    QrShareFilePicked(String),
    QrSharePrepared(Result<(PathBuf, String), String>),
    ConvertPathsDone {
        result: Result<PathBuf, String>,
        revealed: bool,
    },
    MediaArtworkReady {
        track_key: String,
        surface: BgraSurface,
    },
}

/// Non-blocking router sending commands to the appropriate specialized worker queue.
#[derive(Clone)]
pub struct BgSender {
    pub fast: Sender<BgCommand>,
    pub slow: Sender<BgCommand>,
    pub search: Sender<BgCommand>,
}

impl BgSender {
    pub fn try_send(&self, cmd: BgCommand) -> bool {
        match cmd {
            BgCommand::ExtractIconBgra { .. }
            | BgCommand::ExtractTrayIconBgra { .. }
            | BgCommand::RefreshAudioSnapshot { .. }
            | BgCommand::SetMonitorBrightness { .. }
            | BgCommand::CheckClipboard
            | BgCommand::ReadFolderStack { .. }
            | BgCommand::LoadWidgetPhoto { .. }
            | BgCommand::DecodeMediaArtwork { .. } => self.fast.try_send(cmd).is_ok(),
            BgCommand::SearchFiles { .. } => self.search.try_send(cmd).is_ok(),
            other => self.slow.try_send(other).is_ok(),
        }
    }
}

/// RAII COM STA apartment guard for background worker threads.
pub struct ComApartmentGuard;

impl ComApartmentGuard {
    pub fn enter() -> Self {
        // SAFETY: Initializes COM STA for this worker thread; paired with `CoUninitialize` in `Drop`.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        Self
    }
}

impl Drop for ComApartmentGuard {
    fn drop(&mut self) {
        // SAFETY: Pairs with the `CoInitializeEx` call on the same worker thread.
        unsafe {
            CoUninitialize();
        }
    }
}

/// RAII ticket decrementing `pending_tray_probes` cleanly on worker completion.
pub struct PendingTrayProbeGuard(pub Arc<AtomicUsize>);

impl Drop for PendingTrayProbeGuard {
    fn drop(&mut self) {
        let mut cur = self.0.load(Ordering::Acquire);
        while cur > 0 {
            match self
                .0
                .compare_exchange_weak(cur, cur - 1, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => break,
                Err(next) => cur = next,
            }
        }
    }
}

/// Live background worker handles owned by the shell host or benchmark runner.
pub struct WorkerRuntime {
    pub bg_tx: BgSender,
    pub reply_rx: Receiver<BgReply>,
    pub media_rx: Receiver<MediaSessionEvent>,
    pub privacy_rx: Receiver<PrivacySnapshot>,
    pub demand: DemandTracker,
    pub weather_loc: Arc<RwLock<(String, f64, f64)>>,
    pub pending_tray_probes: Arc<AtomicUsize>,
    media_watcher: MediaSessionWatcher,
    privacy_watcher: PrivacyWatcher,
    telemetry_wake_tx: Sender<()>,
    stop_flag: Arc<AtomicBool>,
}

impl WorkerRuntime {
    /// Spawns event-driven `MediaSessionWatcher`, `PrivacyWatcher`, demand-gated telemetry,
    /// fast local worker, slow COM/HTTP worker, and coalescing file search worker.
    pub fn start(
        wake_hwnd: isize,
        demand: DemandTracker,
        weather_loc: (String, f64, f64),
        bench_lightweight: bool,
    ) -> Self {
        let (fast_tx, fast_rx) = unbounded::<BgCommand>();
        let (slow_tx, slow_rx) = unbounded::<BgCommand>();
        let (search_tx, search_rx) = unbounded::<BgCommand>();
        let (reply_tx, reply_rx) = unbounded::<BgReply>();
        let (media_tx, media_rx) = bounded::<MediaSessionEvent>(32);
        let (privacy_tx, privacy_rx) = bounded::<PrivacySnapshot>(16);
        let (telemetry_wake_tx, telemetry_wake_rx) = bounded::<()>(4);

        let brightness = Arc::new(BrightnessController::new());
        let weather_loc = Arc::new(RwLock::new(weather_loc));
        let pending_tray_probes = Arc::new(AtomicUsize::new(0));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let mut media_watcher = MediaSessionWatcher::new();
        let _ = media_watcher.start_with_demand(media_tx, wake_hwnd, Some(demand.clone()));

        let mut privacy_watcher = PrivacyWatcher::new();
        if !bench_lightweight {
            let _ = privacy_watcher.start(privacy_tx, wake_hwnd);
        }

        if !bench_lightweight {
            events::spawn_fast_worker(
                fast_rx,
                reply_tx.clone(),
                wake_hwnd,
                Arc::clone(&brightness),
            );
            slow::spawn_slow_worker(
                slow_rx,
                reply_tx.clone(),
                wake_hwnd,
                Arc::clone(&brightness),
                Arc::clone(&pending_tray_probes),
            );
            search::spawn_search_worker(search_rx, reply_tx.clone(), wake_hwnd);
        } else {
            drop(fast_rx);
            drop(slow_rx);
            drop(search_rx);
        }

        telemetry::spawn_telemetry_worker(
            reply_tx,
            wake_hwnd,
            demand.clone(),
            Arc::clone(&weather_loc),
            telemetry_wake_rx,
            Arc::clone(&stop_flag),
            bench_lightweight,
        );

        Self {
            bg_tx: BgSender {
                fast: fast_tx,
                slow: slow_tx,
                search: search_tx,
            },
            reply_rx,
            media_rx,
            privacy_rx,
            demand,
            weather_loc,
            pending_tray_probes,
            media_watcher,
            privacy_watcher,
            telemetry_wake_tx,
            stop_flag,
        }
    }

    pub fn wake_telemetry(&self) {
        let _ = self.telemetry_wake_tx.try_send(());
    }

    pub fn refresh_media(&self) {
        self.media_watcher.request_refresh();
    }

    pub fn shutdown(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.telemetry_wake_tx.try_send(());
        self.media_watcher.stop();
        self.privacy_watcher.stop();
    }
}

impl Drop for WorkerRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}
