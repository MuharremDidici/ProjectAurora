use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aurora_core::MediaSessionSnapshot;
use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};
use parking_lot::{Condvar, Mutex};
use windows::core::{IUnknown, Interface, RuntimeType};
use windows::Foundation::{
    AsyncOperationCompletedHandler, AsyncStatus, EventRegistrationToken, IAsyncOperation,
    TypedEventHandler,
};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

use crate::demand::{DataDemand, DemandTracker};

const WINRT_ASYNC_TIMEOUT: Duration = Duration::from_millis(800);
const MEDIA_EVENT_DEBOUNCE: Duration = Duration::from_millis(25);
const WIN_EPOCH_DIFF_100NS: i64 = 116_444_736_000_000_000;
/// Maximum duration (15s) to preserve a previously valid timeline on the exact same session
/// and track when GSMTC transiently reports zeroed timeline fields (e.g. during play/pause).
pub const MAX_TIMELINE_PRESERVE_MS: i64 = 15_000;

/// RAII WinRT apartment initializer (`RO_INIT_MULTITHREADED`) ensuring `RoUninitialize` runs
/// strictly after all WinRT COM interfaces on the worker thread have been dropped.
struct RoInitGuard(bool);

impl RoInitGuard {
    fn init_mta() -> Self {
        // SAFETY: `RoInitialize` initializes the current thread's WinRT MTA apartment.
        // We pair every `Ok(())` (`S_OK` / `S_FALSE`) with a matching `RoUninitialize` on Drop.
        let ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED).is_ok() };
        Self(ok)
    }
}

impl Drop for RoInitGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balanced with the successful `RoInitialize` call on this exact thread.
            unsafe { RoUninitialize() };
        }
    }
}

/// Lock-free generation guard used to discard stale WinRT event callbacks arriving from a
/// detached media session or after [`MediaSessionWatcher::stop`].
#[derive(Debug, Clone)]
pub struct GenerationGate {
    gen: Arc<AtomicU64>,
}

impl Default for GenerationGate {
    fn default() -> Self {
        Self::new()
    }
}

impl GenerationGate {
    pub fn new() -> Self {
        Self {
            gen: Arc::new(AtomicU64::new(1)),
        }
    }

    #[inline]
    pub fn current(&self) -> u64 {
        self.gen.load(Ordering::Acquire)
    }

    /// Advances the generation monotonically and returns the new generation number.
    #[inline]
    pub fn advance(&self) -> u64 {
        self.gen.fetch_add(1, Ordering::AcqRel).saturating_add(1)
    }

    /// Returns `true` iff `expected` matches the current live generation.
    #[inline]
    pub fn matches(&self, expected: u64) -> bool {
        self.current() == expected
    }
}

/// Raw GSMTC timeline and transport-capability observation for a single session poll/event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaTimelineObservation {
    pub start_100ns: i64,
    pub end_100ns: i64,
    pub pos_100ns: i64,
    pub last_updated_filetime_100ns: i64,
    pub is_playing: bool,
    /// Strictly whether the session's current `Controls().IsPlaybackPositionEnabled()` is `true`.
    pub transport_can_seek: bool,
    pub now_unix_ms: i64,
}

/// Reconciled media timeline separating timeline validity from live transport seek capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedMediaTimeline {
    pub position_secs: u32,
    pub duration_secs: u32,
    pub timeline_updated_ms: i64,
    /// `true` when `duration_secs > 0` (either freshly reported or bounded-preserved for the same track).
    pub has_valid_timeline: bool,
    /// `true` only when `has_valid_timeline` AND the current transport explicitly allows seeking.
    pub can_seek: bool,
    /// `true` if `position_secs`/`duration_secs` were preserved across a transient blank read on the same track.
    pub preserved_from_previous: bool,
}

#[derive(Debug, Clone)]
struct PreservedTimeline {
    session_id: String,
    track_key: String,
    position_secs: u32,
    duration_secs: u32,
    anchor_unix_ms: i64,
    was_playing: bool,
}

/// Stateful per-worker timeline reconciler that:
/// 1. Separates raw timeline validity (`duration > 0`) from current transport `can_seek`.
/// 2. Preserves a valid timeline briefly (<= [`MAX_TIMELINE_PRESERVE_MS`]) only on the exact same
///    session AND exact same track when GSMTC transiently emits `(0, 0)` during metadata/play transitions.
/// 3. Never carries stale position or duration across track changes, session switches, or expired windows.
#[derive(Debug, Default, Clone)]
pub struct MediaTimelineTracker {
    last_valid: Option<PreservedTimeline>,
}

impl MediaTimelineTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.last_valid = None;
    }

    pub fn reconcile(
        &mut self,
        session_id: &str,
        track_key: &str,
        obs: &MediaTimelineObservation,
    ) -> ResolvedMediaTimeline {
        let valid_bounds = obs.end_100ns > obs.start_100ns && obs.pos_100ns >= obs.start_100ns;
        let (position_secs, duration_secs) = if valid_bounds {
            compute_effective_timeline_secs(
                obs.start_100ns,
                obs.end_100ns,
                obs.pos_100ns,
                obs.last_updated_filetime_100ns,
                obs.now_unix_ms,
                obs.is_playing,
            )
        } else {
            (0, 0)
        };

        // Guard against bogus absurdly large durations (> 7 days).
        const MAX_REASONABLE_DURATION_SECS: u32 = 7 * 24 * 3600;
        let has_fresh_timeline =
            valid_bounds && duration_secs > 0 && duration_secs <= MAX_REASONABLE_DURATION_SECS;

        if has_fresh_timeline {
            self.last_valid = Some(PreservedTimeline {
                session_id: session_id.to_string(),
                track_key: track_key.to_string(),
                position_secs,
                duration_secs,
                anchor_unix_ms: obs.now_unix_ms,
                was_playing: obs.is_playing,
            });
            return ResolvedMediaTimeline {
                position_secs,
                duration_secs,
                timeline_updated_ms: obs.now_unix_ms,
                has_valid_timeline: true,
                can_seek: obs.transport_can_seek,
                preserved_from_previous: false,
            };
        }

        if let Some(prev) = self.last_valid.as_ref() {
            let same_session = !session_id.is_empty() && prev.session_id == session_id;
            let same_track = !track_key.is_empty() && prev.track_key == track_key;
            let age_ms = obs.now_unix_ms.saturating_sub(prev.anchor_unix_ms);
            if same_session && same_track && (0..=MAX_TIMELINE_PRESERVE_MS).contains(&age_ms) {
                let extrapolated = if prev.was_playing && obs.is_playing {
                    prev.position_secs
                        .saturating_add((age_ms / 1000) as u32)
                        .min(prev.duration_secs)
                } else {
                    prev.position_secs.min(prev.duration_secs)
                };
                return ResolvedMediaTimeline {
                    position_secs: extrapolated,
                    duration_secs: prev.duration_secs,
                    timeline_updated_ms: obs.now_unix_ms,
                    has_valid_timeline: true,
                    can_seek: obs.transport_can_seek,
                    preserved_from_previous: true,
                };
            }
        }

        // Track changed, session changed, or preservation window expired: never carry stale state.
        self.last_valid = None;
        ResolvedMediaTimeline {
            position_secs: 0,
            duration_secs: 0,
            timeline_updated_ms: obs.now_unix_ms,
            has_valid_timeline: false,
            can_seek: false,
            preserved_from_previous: false,
        }
    }
}

/// Cause of an event-driven [`MediaSessionEvent`] emitted by [`MediaSessionWatcher`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaWakeReason {
    Initial,
    CurrentSessionChanged,
    SessionsChanged,
    PlaybackInfoChanged,
    MediaPropertiesChanged,
    TimelinePropertiesChanged,
    ManualRefresh,
}

/// Generation-tagged media session update emitted by [`MediaSessionWatcher`].
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSessionEvent {
    pub generation: u64,
    pub reason: MediaWakeReason,
    pub snapshot: MediaSessionSnapshot,
}

enum WatcherSignal {
    Wake {
        reason: MediaWakeReason,
        force_emit: bool,
    },
    Stop,
}

enum MediaEventSink {
    Channel {
        tx: Sender<MediaSessionEvent>,
        wake_hwnd: isize,
    },
    Callback(Box<dyn Fn(MediaSessionEvent) + Send + 'static>),
}

impl MediaEventSink {
    fn emit(&self, event: MediaSessionEvent) -> bool {
        match self {
            Self::Channel { tx, wake_hwnd } => match tx.try_send(event) {
                Ok(()) => {
                    if *wake_hwnd != 0 {
                        crate::hardware_osd::post_wake_ui(*wake_hwnd);
                    }
                    true
                }
                Err(TrySendError::Full(_)) => true,
                Err(TrySendError::Disconnected(_)) => false,
            },
            Self::Callback(cb) => {
                cb(event);
                true
            }
        }
    }
}

struct ManagerEventGuard {
    manager: GlobalSystemMediaTransportControlsSessionManager,
    current_token: Option<EventRegistrationToken>,
    sessions_token: Option<EventRegistrationToken>,
}

impl ManagerEventGuard {
    fn attach(
        manager: GlobalSystemMediaTransportControlsSessionManager,
        watcher_gate: &GenerationGate,
        expected_watcher_gen: u64,
        signal_tx: &Sender<WatcherSignal>,
    ) -> Self {
        let gate_cur = watcher_gate.clone();
        let tx_cur = signal_tx.clone();
        let cur_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            if gate_cur.matches(expected_watcher_gen) {
                let _ = tx_cur.try_send(WatcherSignal::Wake {
                    reason: MediaWakeReason::CurrentSessionChanged,
                    force_emit: false,
                });
            }
            Ok(())
        });
        let current_token = manager.CurrentSessionChanged(&cur_handler).ok();

        let gate_sess = watcher_gate.clone();
        let tx_sess = signal_tx.clone();
        let sess_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            SessionsChangedEventArgs,
        >::new(move |_, _| {
            if gate_sess.matches(expected_watcher_gen) {
                let _ = tx_sess.try_send(WatcherSignal::Wake {
                    reason: MediaWakeReason::SessionsChanged,
                    force_emit: false,
                });
            }
            Ok(())
        });
        let sessions_token = manager.SessionsChanged(&sess_handler).ok();

        Self {
            manager,
            current_token,
            sessions_token,
        }
    }
}

impl Drop for ManagerEventGuard {
    fn drop(&mut self) {
        if let Some(tok) = self.current_token.take() {
            let _ = self.manager.RemoveCurrentSessionChanged(tok);
        }
        if let Some(tok) = self.sessions_token.take() {
            let _ = self.manager.RemoveSessionsChanged(tok);
        }
    }
}

struct SessionEventGuard {
    session: GlobalSystemMediaTransportControlsSession,
    session_identity: String,
    playback_token: Option<EventRegistrationToken>,
    props_token: Option<EventRegistrationToken>,
    timeline_token: Option<EventRegistrationToken>,
}

impl SessionEventGuard {
    fn attach(
        session: GlobalSystemMediaTransportControlsSession,
        session_identity: String,
        watcher_gate: &GenerationGate,
        expected_watcher_gen: u64,
        session_gate: &GenerationGate,
        expected_session_gen: u64,
        signal_tx: &Sender<WatcherSignal>,
    ) -> Self {
        let wg1 = watcher_gate.clone();
        let sg1 = session_gate.clone();
        let tx1 = signal_tx.clone();
        let pb_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            PlaybackInfoChangedEventArgs,
        >::new(move |_, _| {
            if wg1.matches(expected_watcher_gen) && sg1.matches(expected_session_gen) {
                let _ = tx1.try_send(WatcherSignal::Wake {
                    reason: MediaWakeReason::PlaybackInfoChanged,
                    force_emit: false,
                });
            }
            Ok(())
        });
        let playback_token = session.PlaybackInfoChanged(&pb_handler).ok();

        let wg2 = watcher_gate.clone();
        let sg2 = session_gate.clone();
        let tx2 = signal_tx.clone();
        let mp_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            MediaPropertiesChangedEventArgs,
        >::new(move |_, _| {
            if wg2.matches(expected_watcher_gen) && sg2.matches(expected_session_gen) {
                let _ = tx2.try_send(WatcherSignal::Wake {
                    reason: MediaWakeReason::MediaPropertiesChanged,
                    force_emit: false,
                });
            }
            Ok(())
        });
        let props_token = session.MediaPropertiesChanged(&mp_handler).ok();

        let wg3 = watcher_gate.clone();
        let sg3 = session_gate.clone();
        let tx3 = signal_tx.clone();
        let tl_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            TimelinePropertiesChangedEventArgs,
        >::new(move |_, _| {
            if wg3.matches(expected_watcher_gen) && sg3.matches(expected_session_gen) {
                let _ = tx3.try_send(WatcherSignal::Wake {
                    reason: MediaWakeReason::TimelinePropertiesChanged,
                    force_emit: false,
                });
            }
            Ok(())
        });
        let timeline_token = session.TimelinePropertiesChanged(&tl_handler).ok();

        Self {
            session,
            session_identity,
            playback_token,
            props_token,
            timeline_token,
        }
    }
}

impl Drop for SessionEventGuard {
    fn drop(&mut self) {
        if let Some(tok) = self.playback_token.take() {
            let _ = self.session.RemovePlaybackInfoChanged(tok);
        }
        if let Some(tok) = self.props_token.take() {
            let _ = self.session.RemoveMediaPropertiesChanged(tok);
        }
        if let Some(tok) = self.timeline_token.take() {
            let _ = self.session.RemoveTimelinePropertiesChanged(tok);
        }
    }
}

/// Zero-idle-CPU event-driven WinRT GSMTC session watcher.
///
/// Subscribes directly to `CurrentSessionChanged`, `SessionsChanged`, `PlaybackInfoChanged`,
/// `MediaPropertiesChanged`, and `TimelinePropertiesChanged` on a dedicated WinRT MTA thread
/// with generation-guarded wake notifications — eliminating 1.5s background polling completely.
pub struct MediaSessionWatcher {
    watcher_gate: GenerationGate,
    running: Arc<AtomicBool>,
    signal_tx: Option<Sender<WatcherSignal>>,
    join: Option<JoinHandle<()>>,
}

impl Default for MediaSessionWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaSessionWatcher {
    pub fn new() -> Self {
        Self {
            watcher_gate: GenerationGate::new(),
            running: Arc::new(AtomicBool::new(false)),
            signal_tx: None,
            join: None,
        }
    }

    /// Starts the event-driven watcher pushing updates to `tx` (and posting `WM_AURORA_WAKE` to `wake_hwnd`).
    pub fn start(&mut self, tx: Sender<MediaSessionEvent>, wake_hwnd: isize) -> bool {
        self.start_inner(MediaEventSink::Channel { tx, wake_hwnd }, None)
    }

    /// Starts the event-driven watcher gated by an optional [`DemandTracker`] (`DataDemand::MEDIA`).
    pub fn start_with_demand(
        &mut self,
        tx: Sender<MediaSessionEvent>,
        wake_hwnd: isize,
        demand: Option<DemandTracker>,
    ) -> bool {
        self.start_inner(MediaEventSink::Channel { tx, wake_hwnd }, demand)
    }

    /// Starts the event-driven watcher invoking `on_event` on every generation-valid media change.
    pub fn start_with_callback<F>(&mut self, on_event: F) -> bool
    where
        F: Fn(MediaSessionEvent) + Send + 'static,
    {
        self.start_inner(MediaEventSink::Callback(Box::new(on_event)), None)
    }

    fn start_inner(&mut self, sink: MediaEventSink, demand: Option<DemandTracker>) -> bool {
        self.stop();
        let active_gen = self.watcher_gate.advance();
        let (signal_tx, signal_rx) = bounded::<WatcherSignal>(16);
        let (ready_tx, ready_rx) = bounded::<()>(1);
        let watcher_gate = self.watcher_gate.clone();
        let running = Arc::clone(&self.running);
        let worker_tx = signal_tx.clone();

        let spawned = std::thread::Builder::new()
            .name("aurora-media-watcher".into())
            .spawn(move || {
                running.store(true, Ordering::Release);
                run_media_watcher_loop(
                    active_gen,
                    watcher_gate,
                    worker_tx,
                    signal_rx,
                    sink,
                    demand,
                    ready_tx,
                );
                running.store(false, Ordering::Release);
            });

        match spawned {
            Ok(jh) => {
                self.signal_tx = Some(signal_tx);
                self.join = Some(jh);
                let _ = ready_rx.recv_timeout(Duration::from_secs(2));
                true
            }
            Err(_) => {
                let _ = self.watcher_gate.advance();
                false
            }
        }
    }

    /// Triggers an immediate snapshot refresh (e.g. after `DataDemand::MEDIA` or display wake).
    pub fn request_refresh(&self) {
        if let Some(tx) = self.signal_tx.as_ref() {
            let _ = tx.try_send(WatcherSignal::Wake {
                reason: MediaWakeReason::ManualRefresh,
                force_emit: true,
            });
        }
    }

    /// Returns the watcher's current generation counter.
    pub fn current_generation(&self) -> u64 {
        self.watcher_gate.current()
    }

    /// Returns `true` if the watcher thread is currently active.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// Stops the watcher cleanly, invalidates all in-flight WinRT callbacks via generation bump,
    /// unregisters all WinRT `EventRegistrationToken`s, and joins the worker thread.
    pub fn stop(&mut self) {
        let _ = self.watcher_gate.advance();
        if let Some(tx) = self.signal_tx.take() {
            let _ = tx.send_timeout(WatcherSignal::Stop, Duration::from_millis(250));
        }
        if let Some(jh) = self.join.take() {
            let _ = jh.join();
        }
        self.running.store(false, Ordering::Release);
    }
}

impl Drop for MediaSessionWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn session_identity_key(session: &GlobalSystemMediaTransportControlsSession) -> String {
    let aumid = session
        .SourceAppUserModelId()
        .map(|h| h.to_string())
        .unwrap_or_default();
    let ptr_id = session
        .cast::<IUnknown>()
        .map(|u| u.as_raw() as usize)
        .unwrap_or(0);
    format!("{aumid}#{ptr_id:x}")
}

fn run_media_watcher_loop(
    watcher_gen: u64,
    watcher_gate: GenerationGate,
    signal_tx: Sender<WatcherSignal>,
    signal_rx: Receiver<WatcherSignal>,
    sink: MediaEventSink,
    demand: Option<DemandTracker>,
    ready_tx: Sender<()>,
) {
    // Declare `_ro` first so it drops LAST after every WinRT COM object & event guard.
    let _ro = RoInitGuard::init_mta();
    let session_gate = GenerationGate::new();
    let mut thumb_cache = MediaThumbnailCache::new();
    let mut timeline_tracker = MediaTimelineTracker::new();

    let manager = wait_async_op(
        GlobalSystemMediaTransportControlsSessionManager::RequestAsync(),
        WINRT_ASYNC_TIMEOUT,
    );

    let Some(mgr) = manager else {
        let _ = sink.emit(MediaSessionEvent {
            generation: watcher_gen,
            reason: MediaWakeReason::Initial,
            snapshot: MediaSessionSnapshot::default(),
        });
        let _ = ready_tx.send(());
        return;
    };

    let _mgr_guard = ManagerEventGuard::attach(mgr.clone(), &watcher_gate, watcher_gen, &signal_tx);
    let mut session_guard: Option<SessionEventGuard> = None;

    let initial_snap = sync_and_query_watcher_session(
        &mgr,
        &watcher_gate,
        watcher_gen,
        &session_gate,
        &signal_tx,
        &mut session_guard,
        &mut thumb_cache,
        &mut timeline_tracker,
        true,
    );
    let mut last_emitted = initial_snap.clone();
    if !sink.emit(MediaSessionEvent {
        generation: watcher_gen,
        reason: MediaWakeReason::Initial,
        snapshot: initial_snap,
    }) {
        let _ = ready_tx.send(());
        return;
    }
    let _ = ready_tx.send(());

    while let Ok(sig) = signal_rx.recv() {
        let (mut reason, mut force_emit) = match sig {
            WatcherSignal::Stop => break,
            WatcherSignal::Wake { reason, force_emit } => (reason, force_emit),
        };
        if !watcher_gate.matches(watcher_gen) {
            break;
        }

        // Coalesce bursty WinRT playback/metadata/timeline events before querying async properties.
        let mut should_stop = false;
        while let Ok(next_sig) = signal_rx.recv_timeout(MEDIA_EVENT_DEBOUNCE) {
            match next_sig {
                WatcherSignal::Stop => {
                    should_stop = true;
                    break;
                }
                WatcherSignal::Wake {
                    reason: r2,
                    force_emit: f2,
                } => {
                    if matches!(
                        r2,
                        MediaWakeReason::CurrentSessionChanged | MediaWakeReason::SessionsChanged
                    ) || !matches!(
                        reason,
                        MediaWakeReason::CurrentSessionChanged | MediaWakeReason::SessionsChanged
                    ) {
                        reason = r2;
                    }
                    force_emit |= f2;
                }
            }
        }
        if should_stop || !watcher_gate.matches(watcher_gen) {
            break;
        }

        // Skip expensive WinRT metadata/thumbnail reads when MEDIA is not demanded or display is off.
        if let Some(tracker) = demand.as_ref() {
            if !force_emit && !tracker.is_demanded(DataDemand::MEDIA) {
                if matches!(
                    reason,
                    MediaWakeReason::CurrentSessionChanged | MediaWakeReason::SessionsChanged
                ) {
                    rebind_session_guard_lightweight(
                        &mgr,
                        &watcher_gate,
                        watcher_gen,
                        &session_gate,
                        &signal_tx,
                        &mut session_guard,
                    );
                }
                continue;
            }
        }

        let rebind_session = matches!(
            reason,
            MediaWakeReason::CurrentSessionChanged
                | MediaWakeReason::SessionsChanged
                | MediaWakeReason::ManualRefresh
        ) || session_guard.is_none();

        let snap = sync_and_query_watcher_session(
            &mgr,
            &watcher_gate,
            watcher_gen,
            &session_gate,
            &signal_tx,
            &mut session_guard,
            &mut thumb_cache,
            &mut timeline_tracker,
            rebind_session,
        );

        if force_emit || media_snapshot_meaningfully_changed(&last_emitted, &snap) {
            last_emitted = snap.clone();
            if !sink.emit(MediaSessionEvent {
                generation: watcher_gen,
                reason,
                snapshot: snap,
            }) {
                break;
            }
        }
    }
    // Explicitly drop session & manager event guards before `_ro` runs `RoUninitialize`.
    drop(session_guard);
    drop(_mgr_guard);
}

fn rebind_session_guard_lightweight(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    watcher_gate: &GenerationGate,
    watcher_gen: u64,
    session_gate: &GenerationGate,
    signal_tx: &Sender<WatcherSignal>,
    session_guard: &mut Option<SessionEventGuard>,
) {
    let Ok(cur) = mgr.GetCurrentSession() else {
        let _ = session_gate.advance();
        *session_guard = None;
        return;
    };
    let ident = session_identity_key(&cur);
    if session_guard
        .as_ref()
        .is_some_and(|g| g.session_identity == ident)
    {
        return;
    }
    let next_sess_gen = session_gate.advance();
    *session_guard = None;
    *session_guard = Some(SessionEventGuard::attach(
        cur,
        ident,
        watcher_gate,
        watcher_gen,
        session_gate,
        next_sess_gen,
        signal_tx,
    ));
}

#[allow(clippy::too_many_arguments)]
fn sync_and_query_watcher_session(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    watcher_gate: &GenerationGate,
    watcher_gen: u64,
    session_gate: &GenerationGate,
    signal_tx: &Sender<WatcherSignal>,
    session_guard: &mut Option<SessionEventGuard>,
    thumb_cache: &mut MediaThumbnailCache,
    timeline_tracker: &mut MediaTimelineTracker,
    allow_rebind: bool,
) -> MediaSessionSnapshot {
    let Some((session, session_id, mut snap, thumb_ref)) =
        pick_best_session_with_timeline(mgr, timeline_tracker)
    else {
        let _ = session_gate.advance();
        *session_guard = None;
        thumb_cache.clear();
        timeline_tracker.clear();
        return MediaSessionSnapshot::default();
    };

    if allow_rebind
        || session_guard
            .as_ref()
            .is_none_or(|g| g.session_identity != session_id)
    {
        let next_sess_gen = session_gate.advance();
        *session_guard = None;
        *session_guard = Some(SessionEventGuard::attach(
            session,
            session_id,
            watcher_gate,
            watcher_gen,
            session_gate,
            next_sess_gen,
            signal_tx,
        ));
    }

    snap.thumbnail_bytes =
        thumb_cache.get_or_fetch(&snap.title, &snap.artist, &snap.app_name, || {
            thumb_ref.as_ref().and_then(read_stream_ref_bytes)
        });
    snap
}

fn media_snapshot_meaningfully_changed(
    prev: &MediaSessionSnapshot,
    next: &MediaSessionSnapshot,
) -> bool {
    prev.has_session != next.has_session
        || prev.is_playing != next.is_playing
        || prev.title != next.title
        || prev.artist != next.artist
        || prev.app_name != next.app_name
        || prev.duration_secs != next.duration_secs
        || prev.position_secs != next.position_secs
        || prev.can_seek != next.can_seek
        || prev.thumbnail_bytes.is_some() != next.thumbnail_bytes.is_some()
}

fn wait_async_op<T: RuntimeType>(
    op_res: windows::core::Result<IAsyncOperation<T>>,
    timeout: Duration,
) -> Option<T> {
    let op = op_res.ok()?;
    if op.Status().ok() != Some(AsyncStatus::Started) {
        return op.GetResults().ok();
    }
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let pair_cb = Arc::clone(&pair);
    let handler = AsyncOperationCompletedHandler::new(move |_, _| {
        let (lock, cvar) = &*pair_cb;
        *lock.lock() = true;
        cvar.notify_all();
        Ok(())
    });
    if op.SetCompleted(&handler).is_err() {
        return op.GetResults().ok();
    }
    let (lock, cvar) = &*pair;
    let mut done = lock.lock();
    if !*done && op.Status().ok() == Some(AsyncStatus::Started) {
        let _ = cvar.wait_for(&mut done, timeout);
    }
    if op.Status().ok() == Some(AsyncStatus::Completed) {
        op.GetResults().ok()
    } else {
        let _ = op.Cancel();
        None
    }
}

enum MediaReq {
    Query(Sender<MediaSessionSnapshot>),
    Command(String),
    Seek(u32),
}

/// Builds the canonical track cache key (`title|artist|app_name`).
pub fn media_track_cache_key(title: &str, artist: &str, app_name: &str) -> String {
    format!("{title}|{artist}|{app_name}")
}

/// Single-slot track thumbnail cache owned by the WinRT MTA worker to avoid
/// re-opening and re-reading `IRandomAccessStreamReference` streams on unchanged tracks.
#[derive(Debug, Default, Clone)]
pub struct MediaThumbnailCache {
    last_key: Option<String>,
    last_bytes: Option<Vec<u8>>,
}

impl MediaThumbnailCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last_key(&self) -> Option<&str> {
        self.last_key.as_deref()
    }

    pub fn get_or_fetch<F>(
        &mut self,
        title: &str,
        artist: &str,
        app_name: &str,
        fetch: F,
    ) -> Option<Vec<u8>>
    where
        F: FnOnce() -> Option<Vec<u8>>,
    {
        let key = media_track_cache_key(title, artist, app_name);
        if self.last_key.as_deref() == Some(key.as_str()) {
            return self.last_bytes.clone();
        }
        let bytes = fetch();
        self.last_key = Some(key);
        self.last_bytes = bytes.clone();
        bytes
    }

    pub fn clear(&mut self) {
        self.last_key = None;
        self.last_bytes = None;
    }
}

/// Persistent WinRT MTA (`RO_INIT_MULTITHREADED`) media worker.
/// Calling WinRT `IAsyncOperation::get()` on an STA (`COINIT_APARTMENTTHREADED`) thread without
/// a message pump can fail or stall; running GSMTC on a dedicated MTA thread guarantees instant,
/// reliable Spotify / YouTube / Opera / Chrome / Edge / VLC detection from any caller thread!
fn media_worker_tx() -> &'static Sender<MediaReq> {
    static TX: OnceLock<Sender<MediaReq>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = bounded::<MediaReq>(8);
        let _ = std::thread::Builder::new()
            .name("aurora-winrt-media".into())
            .spawn(move || {
                let _ro = RoInitGuard::init_mta();
                let mut cached_mgr: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
                let mut last_mgr_refresh = std::time::Instant::now() - Duration::from_secs(60);
                let mut thumb_cache = MediaThumbnailCache::new();
                let mut timeline_tracker = MediaTimelineTracker::new();

                while let Ok(req) = rx.recv() {
                    if cached_mgr.is_none() {
                        cached_mgr = wait_async_op(
                            GlobalSystemMediaTransportControlsSessionManager::RequestAsync(),
                            WINRT_ASYNC_TIMEOUT,
                        );
                        last_mgr_refresh = std::time::Instant::now();
                    }
                    match req {
                        MediaReq::Query(mut reply) => {
                            // Coalesce any queued redundant Query requests to the latest responder
                            while let Ok(next_req) = rx.try_recv() {
                                match next_req {
                                    MediaReq::Query(newer_reply) => {
                                        let _ = reply.send(MediaSessionSnapshot::default());
                                        reply = newer_reply;
                                    }
                                    MediaReq::Command(cmd) => {
                                        let handled = cached_mgr
                                            .as_ref()
                                            .is_some_and(|mgr| dispatch_smtc_command(mgr, &cmd));
                                        if !handled {
                                            send_hardware_media_key(&cmd);
                                        }
                                    }
                                    MediaReq::Seek(target_secs) => {
                                        if let Some(mgr) = cached_mgr.as_ref() {
                                            let _ = dispatch_smtc_seek(mgr, target_secs);
                                        }
                                    }
                                }
                            }
                            let snap = match cached_mgr.as_ref() {
                                Some(mgr) => {
                                    let res = query_from_manager(
                                        mgr,
                                        &mut thumb_cache,
                                        &mut timeline_tracker,
                                    );
                                    if !res.has_session
                                        && last_mgr_refresh.elapsed() >= Duration::from_secs(30)
                                    {
                                        // Throttled manager refresh (30s) when idle — never hammer WinRT Broker every 1.5s!
                                        last_mgr_refresh = std::time::Instant::now();
                                        if let Some(fresh) = wait_async_op(
                                            GlobalSystemMediaTransportControlsSessionManager::RequestAsync(),
                                            WINRT_ASYNC_TIMEOUT,
                                        ) {
                                            let r2 = query_from_manager(
                                                &fresh,
                                                &mut thumb_cache,
                                                &mut timeline_tracker,
                                            );
                                            cached_mgr = Some(fresh);
                                            r2
                                        } else {
                                            res
                                        }
                                    } else {
                                        res
                                    }
                                }
                                None => {
                                    thumb_cache.clear();
                                    timeline_tracker.clear();
                                    MediaSessionSnapshot::default()
                                }
                            };
                            let _ = reply.send(snap);
                        }
                        MediaReq::Command(cmd) => {
                            let handled = cached_mgr
                                .as_ref()
                                .is_some_and(|mgr| dispatch_smtc_command(mgr, &cmd));
                            if !handled {
                                send_hardware_media_key(&cmd);
                            }
                        }
                        MediaReq::Seek(target_secs) => {
                            if let Some(mgr) = cached_mgr.as_ref() {
                                let _ = dispatch_smtc_seek(mgr, target_secs);
                            }
                        }
                    }
                }
            });
        tx
    })
}

/// Native WinRT GSMTC Media Session query (Spotify, YouTube, Edge, Opera, Chrome, VLC).
/// Safe to call from ANY thread (STA UI, STA telemetry, or MTA) with bounded timeout.
pub fn query_media_session() -> MediaSessionSnapshot {
    let (reply_tx, reply_rx) = bounded(1);
    if media_worker_tx()
        .try_send(MediaReq::Query(reply_tx))
        .is_err()
    {
        return MediaSessionSnapshot::default();
    }
    reply_rx
        .recv_timeout(Duration::from_millis(1200))
        .unwrap_or_default()
}

/// Dispatches `play_pause` | `next` | `prev` to the best active SMTC session, falling back to
/// native Windows hardware media keys (`VK_MEDIA_*`) when no SMTC session is registered yet!
pub fn send_media_command(cmd: &str) {
    let _ = media_worker_tx().try_send(MediaReq::Command(cmd.to_string()));
}

/// Seeks playback position (in seconds relative to `StartTime`) on the active SMTC media session.
pub fn seek_media_position_secs(target_secs: u32) {
    let _ = media_worker_tx().try_send(MediaReq::Seek(target_secs));
}

pub fn compute_effective_timeline_secs(
    start_100ns: i64,
    end_100ns: i64,
    pos_100ns: i64,
    last_updated_filetime_100ns: i64,
    now_unix_ms: i64,
    is_playing: bool,
) -> (u32, u32) {
    let duration_secs =
        ((end_100ns.saturating_sub(start_100ns)).max(0) / 10_000_000).min(u32::MAX as i64) as u32;
    let raw_pos =
        ((pos_100ns.saturating_sub(start_100ns)).max(0) / 10_000_000).min(u32::MAX as i64) as u32;
    let effective_pos =
        if is_playing && duration_secs > 0 && last_updated_filetime_100ns > WIN_EPOCH_DIFF_100NS {
            let last_upd_ms = (last_updated_filetime_100ns - WIN_EPOCH_DIFF_100NS) / 10_000;
            let elapsed_secs =
                (now_unix_ms.saturating_sub(last_upd_ms).clamp(0, 86_400_000) / 1000) as u32;
            raw_pos.saturating_add(elapsed_secs).min(duration_secs)
        } else if duration_secs > 0 {
            raw_pos.min(duration_secs)
        } else {
            raw_pos
        };
    (effective_pos, duration_secs)
}

fn read_session_snapshot(
    session: &GlobalSystemMediaTransportControlsSession,
) -> (
    MediaSessionSnapshot,
    MediaTimelineObservation,
    Option<IRandomAccessStreamReference>,
) {
    let playback_info = session.GetPlaybackInfo().ok();
    let status = playback_info
        .as_ref()
        .and_then(|pi| pi.PlaybackStatus().ok());
    let is_playing =
        status == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let is_paused = status == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused);

    let app_name = session
        .SourceAppUserModelId()
        .map(|h| friendly_media_app(&h.to_string()))
        .unwrap_or_else(|_| "Medya".into());

    let (mut title, artist, thumb_ref) = if let Some(props) =
        wait_async_op(session.TryGetMediaPropertiesAsync(), WINRT_ASYNC_TIMEOUT)
    {
        let t = props
            .Title()
            .map(|s| s.to_string())
            .unwrap_or_default()
            .trim()
            .to_string();
        let a = props
            .Artist()
            .map(|s| s.to_string())
            .unwrap_or_default()
            .trim()
            .to_string();
        let r = props.Thumbnail().ok();
        (t, a, r)
    } else {
        (String::new(), String::new(), None)
    };

    if title.is_empty() && (is_playing || is_paused) {
        title = app_name.clone();
    }

    let now_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let (start_100ns, end_100ns, pos_100ns, upd_100ns) = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            (
                tl.StartTime().map(|t| t.Duration).unwrap_or(0),
                tl.EndTime().map(|t| t.Duration).unwrap_or(0),
                tl.Position().map(|t| t.Duration).unwrap_or(0),
                tl.LastUpdatedTime().map(|t| t.UniversalTime).unwrap_or(0),
            )
        })
        .unwrap_or((0, 0, 0, 0));
    let transport_can_seek = playback_info
        .as_ref()
        .and_then(|pi| pi.Controls().ok())
        .and_then(|c| c.IsPlaybackPositionEnabled().ok())
        .unwrap_or(false);
    let obs = MediaTimelineObservation {
        start_100ns,
        end_100ns,
        pos_100ns,
        last_updated_filetime_100ns: upd_100ns,
        is_playing,
        transport_can_seek,
        now_unix_ms,
    };
    let (position_secs, duration_secs) =
        if obs.end_100ns > obs.start_100ns && obs.pos_100ns >= obs.start_100ns {
            compute_effective_timeline_secs(
                obs.start_100ns,
                obs.end_100ns,
                obs.pos_100ns,
                obs.last_updated_filetime_100ns,
                obs.now_unix_ms,
                obs.is_playing,
            )
        } else {
            (0, 0)
        };
    let can_seek = duration_secs > 0 && transport_can_seek;

    let snap = MediaSessionSnapshot {
        is_playing,
        has_session: !title.is_empty() || is_playing || is_paused,
        title,
        artist,
        app_name,
        thumbnail_bytes: None,
        position_secs,
        duration_secs,
        timeline_updated_ms: now_unix_ms,
        can_seek,
    };
    (snap, obs, thumb_ref)
}

fn pick_best_session(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<(
    GlobalSystemMediaTransportControlsSession,
    MediaSessionSnapshot,
    MediaTimelineObservation,
    Option<IRandomAccessStreamReference>,
)> {
    let mut best: Option<(
        u8,
        GlobalSystemMediaTransportControlsSession,
        MediaSessionSnapshot,
        MediaTimelineObservation,
        Option<IRandomAccessStreamReference>,
    )> = None;

    let mut cur_unk: Option<*mut std::ffi::c_void> = None;
    let mut cur_aumid: Option<String> = None;
    let mut cur_has_session = false;
    if let Ok(cur) = mgr.GetCurrentSession() {
        cur_unk = cur.cast::<IUnknown>().ok().map(|u| u.as_raw());
        cur_aumid = cur.SourceAppUserModelId().ok().map(|h| h.to_string());
        if let Some(item) = score_session(cur, true) {
            cur_has_session = item.2.has_session;
            best = Some(item);
        }
    }
    if let Ok(all) = mgr.GetSessions() {
        let count = all.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(sess) = all.GetAt(i) {
                let same_unk = cur_unk.is_some()
                    && sess.cast::<IUnknown>().ok().map(|u| u.as_raw()) == cur_unk;
                let same_aumid = cur_has_session
                    && cur_aumid.as_ref().is_some_and(|ca| {
                        sess.SourceAppUserModelId()
                            .ok()
                            .is_some_and(|a| a == ca.as_str())
                    });
                if same_unk || same_aumid {
                    continue;
                }
                if let Some(item) = score_session(sess, false) {
                    if best.as_ref().is_none_or(|(bs, _, _, _, _)| item.0 > *bs) {
                        best = Some(item);
                    }
                }
            }
        }
    }

    best.map(|(_, s, snap, obs, thumb_ref)| (s, snap, obs, thumb_ref))
}

fn pick_best_session_with_timeline(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    timeline_tracker: &mut MediaTimelineTracker,
) -> Option<(
    GlobalSystemMediaTransportControlsSession,
    String,
    MediaSessionSnapshot,
    Option<IRandomAccessStreamReference>,
)> {
    let (sess, mut snap, obs, thumb_ref) = pick_best_session(mgr)?;
    let session_id = session_identity_key(&sess);
    let track_key = media_track_cache_key(&snap.title, &snap.artist, &snap.app_name);
    let resolved = timeline_tracker.reconcile(&session_id, &track_key, &obs);
    snap.position_secs = resolved.position_secs;
    snap.duration_secs = resolved.duration_secs;
    snap.timeline_updated_ms = resolved.timeline_updated_ms;
    snap.can_seek = resolved.can_seek;
    Some((sess, session_id, snap, thumb_ref))
}

fn score_session(
    sess: GlobalSystemMediaTransportControlsSession,
    is_current: bool,
) -> Option<(
    u8,
    GlobalSystemMediaTransportControlsSession,
    MediaSessionSnapshot,
    MediaTimelineObservation,
    Option<IRandomAccessStreamReference>,
)> {
    let (snap, obs, thumb_ref) = read_session_snapshot(&sess);
    if !snap.has_session {
        return None;
    }
    let app_low = snap.app_name.to_ascii_lowercase();
    let is_music_app = app_low.contains("spotify")
        || app_low.contains("music")
        || app_low.contains("vlc")
        || app_low.contains("tidal")
        || app_low.contains("deezer")
        || app_low.contains("foobar");
    let mut score = 0u8;
    if snap.is_playing {
        score += 100;
    }
    if !snap.title.is_empty() && !snap.title.eq_ignore_ascii_case(&snap.app_name) {
        score += 20;
    }
    if is_music_app {
        score += 15;
    }
    if is_current {
        score += 10;
    }
    if thumb_ref.is_some() {
        score += 5;
    }
    Some((score, sess, snap, obs, thumb_ref))
}

fn query_from_manager(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    thumb_cache: &mut MediaThumbnailCache,
    timeline_tracker: &mut MediaTimelineTracker,
) -> MediaSessionSnapshot {
    let Some((_, _, mut snap, thumb_ref)) = pick_best_session_with_timeline(mgr, timeline_tracker)
    else {
        thumb_cache.clear();
        timeline_tracker.clear();
        return MediaSessionSnapshot::default();
    };
    snap.thumbnail_bytes =
        thumb_cache.get_or_fetch(&snap.title, &snap.artist, &snap.app_name, || {
            thumb_ref.as_ref().and_then(read_stream_ref_bytes)
        });
    snap
}

fn dispatch_smtc_command(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    cmd: &str,
) -> bool {
    let target = pick_best_session(mgr)
        .map(|(s, _, _, _)| s)
        .or_else(|| mgr.GetCurrentSession().ok());
    let Some(session) = target else {
        return false;
    };
    match cmd {
        "play_pause" => {
            wait_async_op(session.TryTogglePlayPauseAsync(), WINRT_ASYNC_TIMEOUT).unwrap_or(false)
        }
        "next" => wait_async_op(session.TrySkipNextAsync(), WINRT_ASYNC_TIMEOUT).unwrap_or(false),
        "prev" => {
            wait_async_op(session.TrySkipPreviousAsync(), WINRT_ASYNC_TIMEOUT).unwrap_or(false)
        }
        _ => false,
    }
}

fn dispatch_smtc_seek(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    target_secs: u32,
) -> bool {
    let target = pick_best_session(mgr)
        .map(|(s, _, _, _)| s)
        .or_else(|| mgr.GetCurrentSession().ok());
    let Some(session) = target else {
        return false;
    };
    let start_100ns = session
        .GetTimelineProperties()
        .ok()
        .and_then(|tl| tl.StartTime().ok())
        .map(|ts| ts.Duration)
        .unwrap_or(0);
    let requested = start_100ns.saturating_add((target_secs as i64).saturating_mul(10_000_000));
    wait_async_op(
        session.TryChangePlaybackPositionAsync(requested),
        WINRT_ASYNC_TIMEOUT,
    )
    .unwrap_or(false)
}

fn send_hardware_media_key(cmd: &str) {
    let vk: VIRTUAL_KEY = match cmd {
        "play_pause" => VK_MEDIA_PLAY_PAUSE,
        "next" => VK_MEDIA_NEXT_TRACK,
        "prev" => VK_MEDIA_PREV_TRACK,
        _ => return,
    };
    let down = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: KEYEVENTF_EXTENDEDKEY,
                ..Default::default()
            },
        },
    };
    let up = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP,
                ..Default::default()
            },
        },
    };
    // SAFETY: `down` and `up` are stack-allocated valid `INPUT` structs passed with exact element size.
    unsafe {
        let _ = SendInput(&[down, up], std::mem::size_of::<INPUT>() as i32);
    }
}

fn read_stream_ref_bytes(r: &IRandomAccessStreamReference) -> Option<Vec<u8>> {
    let stream = wait_async_op(r.OpenReadAsync(), WINRT_ASYNC_TIMEOUT)?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let load_op = reader
        .LoadAsync(size as u32)
        .ok()?
        .cast::<IAsyncOperation<u32>>();
    wait_async_op(load_op, WINRT_ASYNC_TIMEOUT)?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn friendly_media_app(aumid: &str) -> String {
    let low = aumid.to_ascii_lowercase();
    if low.contains("spotify") {
        "Spotify".into()
    } else if low.contains("opera") {
        "Opera".into()
    } else if low.contains("chrome") {
        "Chrome".into()
    } else if low.contains("msedge") || low.contains("edge") {
        "Edge".into()
    } else if low.contains("firefox") {
        "Firefox".into()
    } else if low.contains("vlc") {
        "VLC".into()
    } else if low.contains("applemusic") || low.contains("itunes") {
        "Apple Music".into()
    } else {
        aumid
            .split(['!', '.', '\\'])
            .next()
            .unwrap_or("Medya")
            .to_string()
    }
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn timeline_interpolation_clamps_to_duration_cleanly() {
        const DIFF: i64 = 116_444_736_000_000_000;
        let now_ms = 1_760_000_000_000i64;
        let upd_filetime = DIFF + (now_ms - 5_000) * 10_000;
        let (pos, dur) = compute_effective_timeline_secs(
            0,
            141 * 10_000_000,
            10 * 10_000_000,
            upd_filetime,
            now_ms,
            true,
        );
        assert_eq!(dur, 141);
        assert_eq!(pos, 15);

        let (clamped_pos, clamped_dur) = compute_effective_timeline_secs(
            0,
            141 * 10_000_000,
            139 * 10_000_000,
            upd_filetime,
            now_ms,
            true,
        );
        assert_eq!(clamped_dur, 141);
        assert_eq!(clamped_pos, 141);
    }

    #[test]
    fn media_thumbnail_cache_hits_on_unchanged_track_and_misses_on_track_change() {
        let mut cache = MediaThumbnailCache::new();
        let mut fetch_calls = 0usize;

        let art_a = cache.get_or_fetch("Midnight City", "M83", "Spotify", || {
            fetch_calls += 1;
            Some(vec![0x89, 0x50, 0x4E, 0x47])
        });
        assert_eq!(fetch_calls, 1);
        assert_eq!(art_a.as_deref(), Some(&[0x89, 0x50, 0x4E, 0x47][..]));
        assert_eq!(cache.last_key(), Some("Midnight City|M83|Spotify"));

        // Repeated 1.5s polls with identical track key MUST NOT re-read WinRT stream
        for _ in 0..5 {
            let cached = cache.get_or_fetch("Midnight City", "M83", "Spotify", || {
                fetch_calls += 1;
                Some(vec![1, 2, 3])
            });
            assert_eq!(fetch_calls, 1);
            assert_eq!(cached.as_deref(), Some(&[0x89, 0x50, 0x4E, 0x47][..]));
        }

        // Changing title, artist, or app_name triggers a cache miss and fetches once
        let art_b = cache.get_or_fetch("Outro", "M83", "Spotify", || {
            fetch_calls += 1;
            Some(vec![0xFF, 0xD8, 0xFF])
        });
        assert_eq!(fetch_calls, 2);
        assert_eq!(art_b.as_deref(), Some(&[0xFF, 0xD8, 0xFF][..]));
        assert_eq!(cache.last_key(), Some("Outro|M83|Spotify"));

        // Repeated poll on new track hits cache
        let _ = cache.get_or_fetch("Outro", "M83", "Spotify", || {
            fetch_calls += 1;
            None
        });
        assert_eq!(fetch_calls, 2);

        // Switching app_name misses cache
        let art_c = cache.get_or_fetch("Outro", "M83", "Opera", || {
            fetch_calls += 1;
            None
        });
        assert_eq!(fetch_calls, 3);
        assert!(art_c.is_none());

        // Clear resets cache
        cache.clear();
        assert!(cache.last_key().is_none());
    }

    #[test]
    fn generation_gate_rejects_stale_callbacks_monotonically() {
        let gate = GenerationGate::new();
        let g1 = gate.current();
        assert!(gate.matches(g1));

        let g2 = gate.advance();
        assert!(g2 > g1);
        assert!(!gate.matches(g1));
        assert!(gate.matches(g2));

        let g3 = gate.advance();
        assert!(g3 > g2);
        assert!(!gate.matches(g1));
        assert!(!gate.matches(g2));
        assert!(gate.matches(g3));
    }

    #[test]
    fn timeline_tracker_distinguishes_validity_from_seek_and_never_leaks_across_tracks() {
        let mut tracker = MediaTimelineTracker::new();
        let t0 = 1_760_000_000_000i64;
        let upd0 = WIN_EPOCH_DIFF_100NS + t0 * 10_000;

        // 1. Valid timeline on Track A where transport does NOT support seeking (e.g. ad/restricted player):
        //    timeline IS valid (progress bar renders), but can_seek MUST be false!
        let r1 = tracker.reconcile(
            "spotify#1",
            "Track A|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 180 * 10_000_000,
                pos_100ns: 30 * 10_000_000,
                last_updated_filetime_100ns: upd0,
                is_playing: true,
                transport_can_seek: false,
                now_unix_ms: t0,
            },
        );
        assert!(r1.has_valid_timeline);
        assert!(!r1.can_seek);
        assert!(!r1.preserved_from_previous);
        assert_eq!((r1.position_secs, r1.duration_secs), (30, 180));

        // 2. Transient zeroed timeline 4s later on the EXACT same session & track, now transport_can_seek=true:
        //    bounded preservation keeps Track A's timeline, advances by 4s, and reflects CURRENT can_seek!
        let r2 = tracker.reconcile(
            "spotify#1",
            "Track A|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 0,
                pos_100ns: 0,
                last_updated_filetime_100ns: 0,
                is_playing: true,
                transport_can_seek: true,
                now_unix_ms: t0 + 4_000,
            },
        );
        assert!(r2.has_valid_timeline);
        assert!(r2.preserved_from_previous);
        assert!(r2.can_seek);
        assert_eq!((r2.position_secs, r2.duration_secs), (34, 180));

        // 3. Track changes to Track B with blank timeline -> MUST NEVER carry Track A's 34/180!
        let r3 = tracker.reconcile(
            "spotify#1",
            "Track B|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 0,
                pos_100ns: 0,
                last_updated_filetime_100ns: 0,
                is_playing: true,
                transport_can_seek: true,
                now_unix_ms: t0 + 5_000,
            },
        );
        assert!(!r3.has_valid_timeline);
        assert!(!r3.can_seek);
        assert!(!r3.preserved_from_previous);
        assert_eq!((r3.position_secs, r3.duration_secs), (0, 0));

        // 4. Fresh valid timeline on Track B, then session changes -> MUST NOT carry across session change!
        let r4 = tracker.reconcile(
            "spotify#1",
            "Track B|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 200 * 10_000_000,
                pos_100ns: 50 * 10_000_000,
                last_updated_filetime_100ns: WIN_EPOCH_DIFF_100NS + (t0 + 6_000) * 10_000,
                is_playing: true,
                transport_can_seek: true,
                now_unix_ms: t0 + 6_000,
            },
        );
        assert!(r4.has_valid_timeline && r4.can_seek);

        let r5 = tracker.reconcile(
            "edge#2",
            "Track B|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 0,
                pos_100ns: 0,
                last_updated_filetime_100ns: 0,
                is_playing: true,
                transport_can_seek: true,
                now_unix_ms: t0 + 7_000,
            },
        );
        assert!(!r5.has_valid_timeline);
        assert!(!r5.can_seek);
        assert_eq!((r5.position_secs, r5.duration_secs), (0, 0));

        // 5. Bounded preservation MUST expire cleanly once age exceeds MAX_TIMELINE_PRESERVE_MS.
        let _ = tracker.reconcile(
            "spotify#3",
            "Track C|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 120 * 10_000_000,
                pos_100ns: 10 * 10_000_000,
                last_updated_filetime_100ns: WIN_EPOCH_DIFF_100NS + (t0 + 10_000) * 10_000,
                is_playing: true,
                transport_can_seek: true,
                now_unix_ms: t0 + 10_000,
            },
        );
        let r6 = tracker.reconcile(
            "spotify#3",
            "Track C|Artist|Spotify",
            &MediaTimelineObservation {
                start_100ns: 0,
                end_100ns: 0,
                pos_100ns: 0,
                last_updated_filetime_100ns: 0,
                is_playing: true,
                transport_can_seek: true,
                now_unix_ms: t0 + 10_000 + MAX_TIMELINE_PRESERVE_MS + 1,
            },
        );
        assert!(!r6.has_valid_timeline);
        assert!(!r6.can_seek);
        assert_eq!((r6.position_secs, r6.duration_secs), (0, 0));
    }

    #[test]
    fn media_session_watcher_starts_emits_initial_refreshes_and_stops_cleanly() {
        let (tx, rx) = bounded(16);
        let tracker = DemandTracker::new();
        tracker.enable(DataDemand::MEDIA);

        let mut watcher = MediaSessionWatcher::new();
        assert!(
            watcher.start_with_demand(tx, 0, Some(tracker)),
            "MediaSessionWatcher must start cleanly"
        );
        let gen_running = watcher.current_generation();
        let initial = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("MediaSessionWatcher must emit initial snapshot");
        assert_eq!(initial.reason, MediaWakeReason::Initial);
        assert_eq!(initial.generation, gen_running);

        watcher.request_refresh();
        let refreshed = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("MediaSessionWatcher must respond to manual refresh");
        assert_eq!(refreshed.reason, MediaWakeReason::ManualRefresh);
        assert_eq!(refreshed.generation, gen_running);

        let stop_started = std::time::Instant::now();
        watcher.stop();
        assert!(
            stop_started.elapsed() < Duration::from_secs(2),
            "MediaSessionWatcher::stop must return promptly without hanging"
        );
        assert!(!watcher.is_running());
        assert!(watcher.current_generation() > gen_running);
        // Repeated stop() and Drop must be idempotent.
        watcher.stop();
    }
}
