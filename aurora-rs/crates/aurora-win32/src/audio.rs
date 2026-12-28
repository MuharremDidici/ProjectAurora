use std::collections::HashSet;
use std::sync::Arc;

use aurora_core::{AudioDeviceInfo, AudioStateSnapshot, PerAppAudioSession};
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use windows::core::{implement, IUnknown, Interface, GUID, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
    AudioSessionStateExpired, EDataFlow, ERole, IAudioSessionControl2, IAudioSessionManager2,
    IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
    ISimpleAudioVolume, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

use crate::bluetooth::{collect_bluetooth_container_ids, parse_guid_bytes};
use crate::hardware_osd::post_wake_ui;
use crate::windows_catalog::query_process_image;

const PKEY_DEVICE_CONTAINER_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C),
    pid: 2,
};
const PKEY_DEVICE_DEVICE_DESC: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
    pid: 2,
};
const PKEY_DEVICE_ENUMERATOR_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
    pid: 24,
};
const PKEY_DEVICE_INTERFACE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x026E516E_B814_414B_83CD_856D6FEF4822),
    pid: 2,
};
const PKEY_DEVICE_INSTANCE_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x78C34FC8_104A_4ACA_9EA4_524D52996E57),
    pid: 256,
};

const AURORA_AUDIO_CTX_GUID: GUID = GUID::from_u128(0x9A4F2C1E_7B83_4D6A_B1E5_3F8C2D4E6A91);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioNotifyEvent {
    VolumeChanged {
        percent: u8,
        muted: bool,
    },
    MicChanged {
        percent: u8,
        muted: bool,
        external: bool,
    },
    DevicesChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BoundMicEndpoint {
    id: String,
    is_console: bool,
    is_comms: bool,
    muted: bool,
    volume_percent: u8,
}

#[derive(Debug, Default)]
struct MicSyncState {
    endpoints: Vec<BoundMicEndpoint>,
}

/// Resolves the authoritative `(muted, volume_percent)` across bound capture endpoints
/// (`eConsole` and/or `eCommunications`).
///
/// - When only one role/endpoint is present (including deduplicated console == comms),
///   returns that endpoint's state directly.
/// - When both distinct endpoints share the same mute state, returns that mute state with
///   the firing endpoint's volume (or comms if active session, else console).
/// - When mute states differ:
///   - On snapshot queries (`comms_active_session` is `Some`), prefers `eCommunications`
///     when it has an active capture session so a live call mic is never misreported,
///     otherwise prefers `eConsole`.
///   - On notification callbacks (`comms_active_session` is `None`), follows the firing
///     endpoint when its mute bit actually changed; otherwise stays fail-safe unmuted
///     with the firing endpoint's volume.
pub(crate) fn resolve_effective_mic_state(
    console: Option<(bool, u8)>,
    comms: Option<(bool, u8)>,
    comms_active_session: Option<bool>,
    event_from_comms: Option<bool>,
    event_mute_changed: bool,
) -> Option<(bool, u8)> {
    match (console, comms) {
        (None, None) => None,
        (Some(c), None) => Some(c),
        (None, Some(m)) => Some(m),
        (Some(c), Some(m)) => {
            if c.0 == m.0 {
                let vol = match (event_from_comms, comms_active_session) {
                    (Some(true), _) | (None, Some(true)) => m.1,
                    _ => c.1,
                };
                Some((c.0, vol))
            } else if comms_active_session == Some(true) {
                Some(m)
            } else if comms_active_session == Some(false) {
                Some(c)
            } else if event_mute_changed {
                if event_from_comms == Some(true) {
                    Some(m)
                } else {
                    Some(c)
                }
            } else {
                let firing_vol = if event_from_comms == Some(true) {
                    m.1
                } else {
                    c.1
                };
                Some((false, firing_vol))
            }
        }
    }
}

fn scalar_to_percent(scalar: f32) -> u8 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeNotifyCallback {
    tx: Sender<AudioNotifyEvent>,
    wake_hwnd: isize,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeNotifyCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if !pnotify.is_null() {
            // SAFETY: CoreAudio passes a valid non-null `AUDIO_VOLUME_NOTIFICATION_DATA` pointer
            // for the synchronous duration of `OnNotify`.
            unsafe {
                let d = &*pnotify;
                let pct = scalar_to_percent(d.fMasterVolume);
                let muted = d.bMuted.as_bool();
                let _ = self.tx.try_send(AudioNotifyEvent::VolumeChanged {
                    percent: pct,
                    muted,
                });
                post_wake_ui(self.wake_hwnd);
            }
        }
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct MicVolumeNotifyCallback {
    tx: Sender<AudioNotifyEvent>,
    wake_hwnd: isize,
    endpoint_id: String,
    sync_state: Arc<Mutex<MicSyncState>>,
}

impl IAudioEndpointVolumeCallback_Impl for MicVolumeNotifyCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if pnotify.is_null() {
            return Ok(());
        }
        // SAFETY: CoreAudio passes a valid non-null `AUDIO_VOLUME_NOTIFICATION_DATA` pointer for
        // the synchronous duration of `OnNotify`.
        let (pct, muted, external) = unsafe {
            let d = &*pnotify;
            (
                scalar_to_percent(d.fMasterVolume),
                d.bMuted.as_bool(),
                d.guidEventContext != AURORA_AUDIO_CTX_GUID,
            )
        };
        let resolved = {
            let mut state = self.sync_state.lock();
            let Some(pos) = state
                .endpoints
                .iter()
                .position(|ep| ep.id.eq_ignore_ascii_case(&self.endpoint_id))
            else {
                return Ok(());
            };
            let prev_muted = state.endpoints[pos].muted;
            state.endpoints[pos].muted = muted;
            state.endpoints[pos].volume_percent = pct;
            let is_comms_only = state.endpoints[pos].is_comms && !state.endpoints[pos].is_console;
            let mute_changed = prev_muted != muted;

            let mut console_state = None;
            let mut comms_state = None;
            for ep in &state.endpoints {
                if ep.is_console {
                    console_state = Some((ep.muted, ep.volume_percent));
                }
                if ep.is_comms && (!ep.is_console || console_state.is_none()) {
                    comms_state = Some((ep.muted, ep.volume_percent));
                }
            }
            resolve_effective_mic_state(
                console_state,
                comms_state,
                None,
                Some(is_comms_only),
                mute_changed,
            )
        };
        if let Some((eff_muted, eff_pct)) = resolved {
            let _ = self.tx.try_send(AudioNotifyEvent::MicChanged {
                percent: eff_pct,
                muted: eff_muted,
                external,
            });
            post_wake_ui(self.wake_hwnd);
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct AudioDeviceNotifyClient {
    tx: Sender<AudioNotifyEvent>,
    wake_hwnd: isize,
    bt_cache: Arc<Mutex<Option<HashSet<[u8; 16]>>>>,
}

impl IMMNotificationClient_Impl for AudioDeviceNotifyClient_Impl {
    fn OnDeviceStateChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _dwnewstate: DEVICE_STATE,
    ) -> windows::core::Result<()> {
        *self.bt_cache.lock() = None;
        let _ = self.tx.try_send(AudioNotifyEvent::DevicesChanged);
        post_wake_ui(self.wake_hwnd);
        Ok(())
    }

    fn OnDeviceAdded(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        *self.bt_cache.lock() = None;
        let _ = self.tx.try_send(AudioNotifyEvent::DevicesChanged);
        post_wake_ui(self.wake_hwnd);
        Ok(())
    }

    fn OnDeviceRemoved(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        *self.bt_cache.lock() = None;
        let _ = self.tx.try_send(AudioNotifyEvent::DevicesChanged);
        post_wake_ui(self.wake_hwnd);
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _pwstrdefaultdeviceid: &PCWSTR,
    ) -> windows::core::Result<()> {
        if (flow == eRender || flow == eCapture)
            && (role == eMultimedia || role == eConsole || role == eCommunications)
        {
            *self.bt_cache.lock() = None;
            let _ = self.tx.try_send(AudioNotifyEvent::DevicesChanged);
            post_wake_ui(self.wake_hwnd);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

struct RegisteredMicCallback {
    id: String,
    is_console: bool,
    is_comms: bool,
    vol: IAudioEndpointVolume,
    cb: IAudioEndpointVolumeCallback,
}

/// Event-driven CoreAudio service with <2ms live `IAudioEndpointVolumeCallback` (render + capture)
/// and `IMMNotificationClient` (reacts to Bluetooth/USB hot-swap and console/communications role
/// changes automatically without background polling) plus Bluetooth HFP safety guard.
pub struct CoreAudioController {
    registered_vol: Option<IAudioEndpointVolume>,
    registered_cb: Option<IAudioEndpointVolumeCallback>,
    registered_device_id: Option<String>,
    registered_mics: Vec<RegisteredMicCallback>,
    mic_sync_state: Arc<Mutex<MicSyncState>>,
    registered_enumerator: Option<IMMDeviceEnumerator>,
    registered_dev_cb: Option<IMMNotificationClient>,
    notify_tx: Option<Sender<AudioNotifyEvent>>,
    notify_wake_hwnd: isize,
    bt_container_cache: Arc<Mutex<Option<HashSet<[u8; 16]>>>>,
}

impl Default for CoreAudioController {
    fn default() -> Self {
        Self::new()
    }
}

impl CoreAudioController {
    pub fn new() -> Self {
        Self {
            registered_vol: None,
            registered_cb: None,
            registered_device_id: None,
            registered_mics: Vec::new(),
            mic_sync_state: Arc::new(Mutex::new(MicSyncState::default())),
            registered_enumerator: None,
            registered_dev_cb: None,
            notify_tx: None,
            notify_wake_hwnd: 0,
            bt_container_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub fn invalidate_bt_cache(&self) {
        *self.bt_container_cache.lock() = None;
    }

    fn get_bt_containers_cached(&self) -> HashSet<[u8; 16]> {
        if let Some(cached) = self.bt_container_cache.lock().as_ref() {
            return cached.clone();
        }
        let fresh = collect_bluetooth_container_ids();
        *self.bt_container_cache.lock() = Some(fresh.clone());
        fresh
    }

    pub fn start_audio_callbacks(&mut self, tx: Sender<AudioNotifyEvent>, wake_hwnd: isize) {
        self.stop_volume_callback();
        self.invalidate_bt_cache();
        self.notify_tx = Some(tx.clone());
        self.notify_wake_hwnd = wake_hwnd;
        // SAFETY: Creates CoreAudio `IMMDeviceEnumerator` via COM and registers a reference-counted
        // `IMMNotificationClient` callback unregistered deterministically in `stop_volume_callback`.
        unsafe {
            if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                let dev_cb: IMMNotificationClient = AudioDeviceNotifyClient {
                    tx: tx.clone(),
                    wake_hwnd,
                    bt_cache: Arc::clone(&self.bt_container_cache),
                }
                .into();
                if enumerator
                    .RegisterEndpointNotificationCallback(&dev_cb)
                    .is_ok()
                {
                    self.registered_enumerator = Some(enumerator);
                    self.registered_dev_cb = Some(dev_cb);
                }
            }
        }
        self.rebind_audio_callbacks(false);
    }

    pub fn rebind_volume_callback(&mut self) {
        self.rebind_audio_callbacks(false);
    }

    pub fn rebind_audio_callbacks(&mut self, allow_bt_hfp_mic: bool) {
        self.invalidate_bt_cache();
        let Some(tx) = self.notify_tx.clone() else {
            return;
        };
        let wake_hwnd = self.notify_wake_hwnd;
        // SAFETY: Queries default CoreAudio render/capture endpoints and registers COM volume
        // callbacks unregistered deterministically via `clear_registered_*` and `Drop`.
        unsafe {
            let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
            else {
                self.clear_registered_volume();
                self.clear_registered_mics();
                return;
            };

            // 1. Render endpoint callback (skip redundant COM tear-down if unchanged)
            if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                let cur_id = read_device_id(&dev);
                let unchanged = self.registered_vol.is_some()
                    && !cur_id.is_empty()
                    && self
                        .registered_device_id
                        .as_deref()
                        .is_some_and(|prev| prev.eq_ignore_ascii_case(&cur_id));
                if !unchanged {
                    self.clear_registered_volume();
                    if let Ok(ep_vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let cb: IAudioEndpointVolumeCallback = VolumeNotifyCallback {
                            tx: tx.clone(),
                            wake_hwnd,
                        }
                        .into();
                        if ep_vol.RegisterControlChangeNotify(&cb).is_ok() {
                            self.registered_vol = Some(ep_vol);
                            self.registered_cb = Some(cb);
                            self.registered_device_id = if cur_id.is_empty() {
                                None
                            } else {
                                Some(cur_id)
                            };
                        }
                    }
                }
            } else {
                self.clear_registered_volume();
            }

            // 2. Capture endpoint callbacks for eConsole AND eCommunications (deduplicated, BT HFP guarded)
            let desired = self.collect_eligible_capture_endpoints(&enumerator, allow_bt_hfp_mic);
            let mics_unchanged = self.registered_mics.len() == desired.len()
                && self.registered_mics.iter().zip(desired.iter()).all(
                    |(reg, (id, is_con, is_com, _))| {
                        reg.id.eq_ignore_ascii_case(id)
                            && reg.is_console == *is_con
                            && reg.is_comms == *is_com
                    },
                );
            if !mics_unchanged {
                self.clear_registered_mics();
                let mut new_states = Vec::with_capacity(desired.len());
                for (id, is_console, is_comms, dev) in desired {
                    let Ok(ep_vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
                        continue;
                    };
                    let muted = ep_vol.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                    let volume_percent = ep_vol
                        .GetMasterVolumeLevelScalar()
                        .map(scalar_to_percent)
                        .unwrap_or(0);
                    let cb: IAudioEndpointVolumeCallback = MicVolumeNotifyCallback {
                        tx: tx.clone(),
                        wake_hwnd,
                        endpoint_id: id.clone(),
                        sync_state: Arc::clone(&self.mic_sync_state),
                    }
                    .into();
                    if ep_vol.RegisterControlChangeNotify(&cb).is_ok() {
                        new_states.push(BoundMicEndpoint {
                            id: id.clone(),
                            is_console,
                            is_comms,
                            muted,
                            volume_percent,
                        });
                        self.registered_mics.push(RegisteredMicCallback {
                            id,
                            is_console,
                            is_comms,
                            vol: ep_vol,
                            cb,
                        });
                    }
                }
                self.mic_sync_state.lock().endpoints = new_states;
            }
        }
    }

    unsafe fn collect_eligible_capture_endpoints(
        &self,
        enumerator: &IMMDeviceEnumerator,
        allow_bt_hfp_mic: bool,
    ) -> Vec<(String, bool, bool, IMMDevice)> {
        let mut out: Vec<(String, bool, bool, IMMDevice)> = Vec::with_capacity(2);
        for (role, is_console, is_comms) in
            [(eConsole, true, false), (eCommunications, false, true)]
        {
            // SAFETY: `enumerator` is a valid COM `IMMDeviceEnumerator` on a COM-initialized thread.
            let Ok(dev) = (unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, role) }) else {
                continue;
            };
            // SAFETY: `dev` is a live COM `IMMDevice` interface.
            let id = unsafe { read_device_id(&dev) };
            if id.is_empty() {
                continue;
            }
            if let Some(existing) = out
                .iter_mut()
                .find(|(eid, _, _, _)| eid.eq_ignore_ascii_case(&id))
            {
                existing.1 |= is_console;
                existing.2 |= is_comms;
                continue;
            }
            if !allow_bt_hfp_mic {
                // SAFETY: `dev` is a live COM `IMMDevice` interface.
                let is_bt = unsafe {
                    is_bluetooth_handsfree_device_with_cache(&dev, || {
                        self.get_bt_containers_cached()
                    })
                };
                if is_bt {
                    continue;
                }
            }
            out.push((id, is_console, is_comms, dev));
        }
        out
    }

    fn clear_registered_volume(&mut self) {
        if let (Some(vol), Some(cb)) = (self.registered_vol.take(), self.registered_cb.take()) {
            // SAFETY: Unregisters the previously registered COM volume callback before dropping it.
            unsafe {
                let _ = vol.UnregisterControlChangeNotify(&cb);
            }
        }
        self.registered_device_id = None;
    }

    fn clear_registered_mics(&mut self) {
        for entry in self.registered_mics.drain(..) {
            // SAFETY: Unregisters the previously registered capture volume callback before dropping it.
            unsafe {
                let _ = entry.vol.UnregisterControlChangeNotify(&entry.cb);
            }
        }
        self.mic_sync_state.lock().endpoints.clear();
    }

    pub fn stop_volume_callback(&mut self) {
        self.clear_registered_volume();
        self.clear_registered_mics();
        if let (Some(enumerator), Some(dev_cb)) = (
            self.registered_enumerator.take(),
            self.registered_dev_cb.take(),
        ) {
            // SAFETY: Unregisters the previously registered COM device notification callback.
            unsafe {
                let _ = enumerator.UnregisterEndpointNotificationCallback(&dev_cb);
            }
        }
        self.notify_tx = None;
        self.notify_wake_hwnd = 0;
    }

    pub fn get_snapshot(&self) -> AudioStateSnapshot {
        self.get_snapshot_opts(true, false)
    }

    pub fn get_snapshot_opts(
        &self,
        include_sessions: bool,
        allow_bt_hfp_mic: bool,
    ) -> AudioStateSnapshot {
        let mut snap = AudioStateSnapshot::default();
        // SAFETY: Enumerates CoreAudio render/capture endpoints and optional audio sessions read-only;
        // every `PWSTR` returned by `IMMDevice::GetId` is freed via `CoTaskMemFree`.
        unsafe {
            let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
            else {
                return snap;
            };

            // Default render device
            if let Ok(def_dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                if let Ok(id_pw) = def_dev.GetId() {
                    snap.default_output_id = id_pw.to_string().unwrap_or_default();
                    windows::Win32::System::Com::CoTaskMemFree(Some(id_pw.0 as *const _));
                }
                snap.default_output_name = read_device_friendly_name(&def_dev);

                if let Ok(ep_vol) = def_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Ok(scalar) = ep_vol.GetMasterVolumeLevelScalar() {
                        snap.master_volume_percent = (scalar.clamp(0.0, 1.0) * 100.0).round() as u8;
                    }
                    if let Ok(muted) = ep_vol.GetMute() {
                        snap.is_master_muted = muted.as_bool();
                    }
                }

                // Per-app audio sessions (only queried when needed — avoids idle COM churn on BT endpoints)
                if include_sessions {
                    if let Ok(mgr) = def_dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                        if let Ok(sess_enum) = mgr.GetSessionEnumerator() {
                            let count = sess_enum.GetCount().unwrap_or(0);
                            let mut seen_pids = std::collections::HashSet::new();
                            for i in 0..count {
                                let Ok(ctrl) = sess_enum.GetSession(i) else {
                                    continue;
                                };
                                if ctrl.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                                    continue;
                                }
                                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                                    continue;
                                };
                                let pid = ctrl2.GetProcessId().unwrap_or(0);
                                if pid == 0 || !seen_pids.insert(pid) {
                                    continue;
                                }
                                let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() else {
                                    continue;
                                };
                                let vol = (sav.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0)
                                    * 100.0)
                                    .round() as u8;
                                let muted = sav.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                                let (pname, _) = query_process_image(pid);
                                if pname.is_empty() || pname.eq_ignore_ascii_case("aurora") {
                                    continue;
                                }
                                snap.app_sessions.push(PerAppAudioSession {
                                    process_id: pid,
                                    display_name: capitalize(&pname),
                                    process_name: pname,
                                    volume_percent: vol,
                                    is_muted: muted,
                                    routed_device_id: None,
                                });
                            }
                        }
                    }
                }
            }

            // Enumerate all active render outputs
            if let Ok(coll) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                let count = coll.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(dev) = coll.Item(i) else { continue };
                    let id = dev
                        .GetId()
                        .map(|p| {
                            let s = p.to_string().unwrap_or_default();
                            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                            s
                        })
                        .unwrap_or_default();
                    let name = read_device_friendly_name(&dev);
                    let is_default = id.eq_ignore_ascii_case(&snap.default_output_id);
                    snap.outputs.push(AudioDeviceInfo {
                        id,
                        name,
                        is_default,
                    });
                }
            }

            // Default capture (microphone): read identity via OpenPropertyStore (safe even on BT HFP),
            // and NEVER Activate IAudioEndpointVolume on Bluetooth HFP/AG endpoints unless explicitly
            // allowed — otherwise Windows may renegotiate A2DP -> HFP and drop audio!
            let console_mic = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).ok();
            let comms_mic = enumerator
                .GetDefaultAudioEndpoint(eCapture, eCommunications)
                .ok();
            if let Some(ref mic_dev) = console_mic {
                snap.default_input_id = read_device_id(mic_dev);
                snap.default_input_name = read_capture_device_friendly_name(mic_dev);
                let console_is_bt = is_bluetooth_handsfree_device_with_cache(mic_dev, || {
                    self.get_bt_containers_cached()
                });
                if console_is_bt && !allow_bt_hfp_mic {
                    snap.mic_bt_hfp_guarded = true;
                    snap.mic_supported = false;
                } else if let Ok(mic_vol) =
                    mic_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                {
                    let console_muted = mic_vol.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                    let console_pct = mic_vol
                        .GetMasterVolumeLevelScalar()
                        .map(scalar_to_percent)
                        .unwrap_or(0);
                    let console_state = Some((console_muted, console_pct));
                    let mut comms_state = None;
                    let mut comms_active = None;
                    if let Some(ref cdev) = comms_mic {
                        let comms_id = read_device_id(cdev);
                        if !comms_id.is_empty()
                            && !comms_id.eq_ignore_ascii_case(&snap.default_input_id)
                            && (allow_bt_hfp_mic
                                || !is_bluetooth_handsfree_device_with_cache(cdev, || {
                                    self.get_bt_containers_cached()
                                }))
                        {
                            if let Ok(cvol) =
                                cdev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                            {
                                let cm = cvol.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                                let cp = cvol
                                    .GetMasterVolumeLevelScalar()
                                    .map(scalar_to_percent)
                                    .unwrap_or(0);
                                comms_state = Some((cm, cp));
                                if cm != console_muted {
                                    comms_active = Some(has_active_capture_session(cdev));
                                }
                            }
                        }
                    }
                    if let Some((eff_muted, eff_pct)) = resolve_effective_mic_state(
                        console_state,
                        comms_state,
                        comms_active,
                        None,
                        false,
                    ) {
                        snap.mic_supported = true;
                        snap.is_mic_muted = eff_muted;
                        snap.mic_volume_percent = eff_pct;
                    }
                }
            }

            // Enumerate all active capture inputs via OpenPropertyStore (never activates HFP streams)
            if let Ok(coll) = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
                let count = coll.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(dev) = coll.Item(i) else { continue };
                    let id = read_device_id(&dev);
                    let name = read_capture_device_friendly_name(&dev);
                    let is_default = !snap.default_input_id.is_empty()
                        && id.eq_ignore_ascii_case(&snap.default_input_id);
                    snap.inputs.push(AudioDeviceInfo {
                        id,
                        name,
                        is_default,
                    });
                }
            }
        }
        snap
    }

    pub fn set_master_volume(&self, pct: u8) {
        // SAFETY: Activates default CoreAudio render endpoint and sets scalar master volume.
        unsafe {
            if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let scalar = (pct.min(100) as f32) / 100.0;
                        let _ = ep.SetMasterVolumeLevelScalar(scalar, &AURORA_AUDIO_CTX_GUID);
                        if pct > 0 {
                            let _ = ep.SetMute(false, &AURORA_AUDIO_CTX_GUID);
                        }
                    }
                }
            }
        }
    }

    pub fn toggle_master_mute(&self) -> bool {
        // SAFETY: Activates default CoreAudio render endpoint and toggles its mute flag.
        unsafe {
            if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let next = !ep.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                        let _ = ep.SetMute(next, &AURORA_AUDIO_CTX_GUID);
                        return next;
                    }
                }
            }
        }
        false
    }

    pub fn toggle_mic_mute(&self, allow_bt_hfp_mic: bool) -> Option<bool> {
        // SAFETY: Activates eligible CoreAudio capture endpoints and toggles their mute state.
        unsafe {
            let enumerator = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()?;
            let endpoints = self.collect_eligible_capture_endpoints(&enumerator, allow_bt_hfp_mic);
            let mut activated = Vec::with_capacity(endpoints.len());
            for (_, _, _, dev) in endpoints {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let muted = ep.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                    activated.push((ep, muted));
                }
            }
            if activated.is_empty() {
                return None;
            }
            // If ANY default capture endpoint is currently unmuted, mute ALL of them; else unmute ALL.
            let next = activated.iter().any(|(_, muted)| !*muted);
            let mut applied = false;
            for (ep, _) in &activated {
                if ep.SetMute(next, &AURORA_AUDIO_CTX_GUID).is_ok() {
                    applied = true;
                }
            }
            if applied {
                Some(next)
            } else {
                None
            }
        }
    }

    pub fn set_mic_volume(&self, pct: u8, allow_bt_hfp_mic: bool) -> Option<(u8, bool)> {
        let clamped = pct.min(100);
        let scalar = (clamped as f32) / 100.0;
        // SAFETY: Activates eligible CoreAudio capture endpoints and sets scalar mic volume.
        unsafe {
            let enumerator = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()?;
            let endpoints = self.collect_eligible_capture_endpoints(&enumerator, allow_bt_hfp_mic);
            let mut activated = Vec::with_capacity(endpoints.len());
            for (_, _, _, dev) in endpoints {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    activated.push(ep);
                }
            }
            if activated.is_empty() {
                return None;
            }
            let mut applied = false;
            let mut any_unmuted = false;
            for ep in &activated {
                if ep
                    .SetMasterVolumeLevelScalar(scalar, &AURORA_AUDIO_CTX_GUID)
                    .is_ok()
                {
                    applied = true;
                }
                if clamped > 0 {
                    let _ = ep.SetMute(false, &AURORA_AUDIO_CTX_GUID);
                    any_unmuted = true;
                } else if !ep.GetMute().map(|m| m.as_bool()).unwrap_or(false) {
                    any_unmuted = true;
                }
            }
            if applied {
                Some((clamped, !any_unmuted))
            } else {
                None
            }
        }
    }

    pub fn set_app_volume(&self, target_pid: u32, pct: u8) {
        // SAFETY: Enumerates active render audio sessions and updates volume for `target_pid`.
        unsafe {
            let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                return;
            };
            let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                return;
            };
            let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                return;
            };
            let Ok(sess_enum) = mgr.GetSessionEnumerator() else {
                return;
            };
            let count = sess_enum.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctrl) = sess_enum.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if ctrl2.GetProcessId().unwrap_or(0) == target_pid {
                    if let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() {
                        let _ = sav
                            .SetMasterVolume((pct.min(100) as f32) / 100.0, &AURORA_AUDIO_CTX_GUID);
                        if pct > 0 {
                            let _ = sav.SetMute(false, &AURORA_AUDIO_CTX_GUID);
                        }
                    }
                }
            }
        }
    }

    pub fn toggle_app_mute(&self, target_pid: u32) -> Option<bool> {
        // SAFETY: Enumerates active render audio sessions and toggles mute for `target_pid`.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            let dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            let mgr = dev
                .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                .ok()?;
            let sess_enum = mgr.GetSessionEnumerator().ok()?;
            let count = sess_enum.GetCount().unwrap_or(0);
            let mut result = None;
            for i in 0..count {
                let Ok(ctrl) = sess_enum.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if ctrl2.GetProcessId().unwrap_or(0) == target_pid {
                    if let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() {
                        let next = !sav.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                        let _ = sav.SetMute(next, &AURORA_AUDIO_CTX_GUID);
                        result = Some(next);
                    }
                }
            }
            result
        }
    }

    pub fn adjust_app_volume(&self, target_pid: u32, delta: i8) -> Option<(u8, bool)> {
        // SAFETY: Enumerates active render audio sessions and adjusts volume for `target_pid`.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            let dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .ok()?;
            let mgr = dev
                .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                .ok()?;
            let sess_enum = mgr.GetSessionEnumerator().ok()?;
            let count = sess_enum.GetCount().unwrap_or(0);
            let mut result = None;
            for i in 0..count {
                let Ok(ctrl) = sess_enum.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if ctrl2.GetProcessId().unwrap_or(0) == target_pid {
                    if let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() {
                        let cur = (sav.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0) * 100.0)
                            .round() as i16;
                        let next = (cur + delta as i16).clamp(0, 100) as u8;
                        let _ = sav.SetMasterVolume(next as f32 / 100.0, &AURORA_AUDIO_CTX_GUID);
                        let muted = if next > 0 {
                            let _ = sav.SetMute(false, &AURORA_AUDIO_CTX_GUID);
                            false
                        } else {
                            sav.GetMute().map(|m| m.as_bool()).unwrap_or(false)
                        };
                        result = Some((next, muted));
                    }
                }
            }
            result
        }
    }

    pub fn cycle_default_output_device(&self) -> Option<String> {
        let snap = self.get_snapshot();
        if snap.outputs.len() < 2 {
            return None;
        }
        let cur = snap.outputs.iter().position(|o| o.is_default).unwrap_or(0);
        let next = &snap.outputs[(cur + 1) % snap.outputs.len()];
        if self.set_default_output_device(&next.id) {
            Some(next.name.clone())
        } else {
            None
        }
    }

    /// Sets system default audio output device via standard Windows `IPolicyConfig` COM interface.
    pub fn set_default_output_device(&self, device_id: &str) -> bool {
        set_default_endpoint(device_id)
    }

    /// Sets system default audio input (capture) device for all roles (`eConsole`, `eMultimedia`,
    /// `eCommunications`) via the shared `IPolicyConfig::SetDefaultEndpoint` COM helper.
    pub fn set_default_input_device(&self, device_id: &str) -> bool {
        set_default_endpoint(device_id)
    }
}

fn set_default_endpoint(device_id: &str) -> bool {
    if device_id.is_empty() {
        return false;
    }
    // Standard IPolicyConfigVista / IPolicyConfig CLSID ({870af99c-171d-4f9e-af0d-e63df40c2bc9})
    // IID: {f8679f50-850a-41cf-9c72-430f290290c8}
    #[repr(C)]
    struct IPolicyConfigVtbl {
        // IUnknown (3) + 10 methods before SetDefaultEndpoint (slot 13)
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
        _pad: [usize; 10],
        set_default_endpoint: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, u32) -> i32,
    }
    let clsid = windows::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    let iid = windows::core::GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Queries Windows `IPolicyConfig` COM interface by exact CLSID/IID, invokes
    // `SetDefaultEndpoint` (vtable slot 13) with NUL-terminated `wide`, and releases `raw_ptr`.
    unsafe {
        let mut raw_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let ok = raw_co_create_policy_config(&clsid, &iid, &mut raw_ptr);
        if ok && !raw_ptr.is_null() {
            let vtbl = *(raw_ptr as *const *const IPolicyConfigVtbl);
            let mut success = false;
            for role in [0u32, 1u32, 2u32] {
                if ((*vtbl).set_default_endpoint)(raw_ptr, PCWSTR(wide.as_ptr()), role) == 0 {
                    success = true;
                }
            }
            ((*vtbl).release)(raw_ptr);
            return success;
        }
    }
    false
}

unsafe fn read_device_id(dev: &IMMDevice) -> String {
    // SAFETY: Caller supplies a live `IMMDevice`; the returned `PWSTR` is immediately freed via
    // `CoTaskMemFree` after UTF-16 conversion.
    unsafe {
        dev.GetId()
            .ok()
            .map(|p| {
                let s = p.to_string().unwrap_or_default();
                windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                s
            })
            .unwrap_or_default()
    }
}

unsafe fn has_active_capture_session(dev: &IMMDevice) -> bool {
    // SAFETY: Caller supplies a live capture `IMMDevice` on a COM-initialized thread.
    unsafe {
        let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return false;
        };
        let Ok(sess_enum) = mgr.GetSessionEnumerator() else {
            return false;
        };
        let count = sess_enum.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(ctrl) = sess_enum.GetSession(i) {
                if ctrl.GetState().is_ok_and(|s| s == AudioSessionStateActive) {
                    return true;
                }
            }
        }
        false
    }
}

unsafe fn raw_co_create_policy_config(
    clsid: &windows::core::GUID,
    iid: &windows::core::GUID,
    out: &mut *mut std::ffi::c_void,
) -> bool {
    // SAFETY: Caller supplies valid CLSID/IID references and an out-pointer for the queried COM interface.
    unsafe {
        let Ok(unk) = CoCreateInstance::<_, IUnknown>(clsid, None, CLSCTX_ALL) else {
            return false;
        };
        unk.query(iid, out).is_ok() && !out.is_null()
    }
}

impl Drop for CoreAudioController {
    fn drop(&mut self) {
        self.stop_volume_callback();
    }
}

unsafe fn read_device_raw_name(dev: &IMMDevice) -> String {
    // SAFETY: Caller supplies a live `IMMDevice`; opens its read-only property store.
    unsafe {
        let Ok(store) = dev.OpenPropertyStore(STGM_READ) else {
            return String::new();
        };
        let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) else {
            return String::new();
        };
        prop.to_string()
    }
}

pub fn is_bluetooth_handsfree_name(raw: &str) -> bool {
    let low = raw.to_ascii_lowercase();
    low.contains("hands-free")
        || low.contains("ag audio")
        || low.contains("bthhfenum")
        || low.contains("bthenum")
        || low.contains("bthle")
        || low.contains("hfp")
        || low.contains("bluetooth")
        || low.contains("avrcp")
}

/// Reliably detects ANY Bluetooth capture/HFP endpoint on both Windows 10 and Windows 11
/// (including Windows 11 unified headsets that omit `"Hands-Free"` from their friendly name):
/// 1. Matches `PKEY_Device_ContainerId` against cached PnP `BTHENUM`/`BTHHFENUM`/`BTHLE`/`BTH` containers.
/// 2. Inspects `IPropertyStore` (`FriendlyName`, `DeviceDesc`, `InterfaceFriendlyName`, `EnumeratorName`, `InstanceId`).
unsafe fn is_bluetooth_handsfree_device_with_cache<F>(dev: &IMMDevice, get_containers: F) -> bool
where
    F: FnOnce() -> HashSet<[u8; 16]>,
{
    // SAFETY: Caller supplies a live `IMMDevice`; property store is opened read-only and any
    // `PWSTR` returned by `GetId()` is freed via `CoTaskMemFree`.
    unsafe {
        if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
            if let Ok(cid_prop) = store.GetValue(&PKEY_DEVICE_CONTAINER_ID) {
                let cid_str = cid_prop.to_string();
                if let Some(cid_bytes) = parse_guid_bytes(&cid_str) {
                    let bt_containers = get_containers();
                    if bt_containers.contains(&cid_bytes) {
                        return true;
                    }
                }
            }
            for key in [
                &PKEY_Device_FriendlyName,
                &PKEY_DEVICE_DEVICE_DESC,
                &PKEY_DEVICE_INTERFACE_FRIENDLY_NAME,
                &PKEY_DEVICE_ENUMERATOR_NAME,
                &PKEY_DEVICE_INSTANCE_ID,
            ] {
                if let Ok(prop) = store.GetValue(key) {
                    let val = prop.to_string();
                    if !val.is_empty() && is_bluetooth_handsfree_name(&val) {
                        return true;
                    }
                }
            }
        }
        if let Ok(id_pw) = dev.GetId() {
            let id = id_pw.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id_pw.0 as *const _));
            if is_bluetooth_handsfree_name(&id) {
                return true;
            }
        }
        false
    }
}

#[allow(dead_code)]
unsafe fn is_bluetooth_handsfree_device(dev: &IMMDevice) -> bool {
    // SAFETY: Forwards live `IMMDevice` reference to `is_bluetooth_handsfree_device_with_cache`.
    unsafe { is_bluetooth_handsfree_device_with_cache(dev, collect_bluetooth_container_ids) }
}

unsafe fn read_device_friendly_name(dev: &IMMDevice) -> String {
    // SAFETY: Caller supplies a live `IMMDevice`.
    let raw = unsafe { read_device_raw_name(dev) };
    short_audio_name(&raw)
}

unsafe fn read_capture_device_friendly_name(dev: &IMMDevice) -> String {
    // SAFETY: Caller supplies a live `IMMDevice`.
    let raw = unsafe { read_device_raw_name(dev) };
    if raw.trim().is_empty() {
        "Mikrofon".into()
    } else {
        short_audio_name(&raw)
    }
}

pub fn short_audio_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Hoparlör".into();
    }
    if let (Some(open), Some(close)) = (trimmed.find('('), trimmed.rfind(')')) {
        if open >= 2 && close > open + 1 {
            let inner = trimmed[open + 1..close]
                .trim()
                .replace("(R)", "")
                .replace("(TM)", "")
                .replace("High Definition Audio", "HD Audio");
            if inner.len() >= 2 {
                let s = inner.trim();
                return if s.chars().count() > 22 {
                    format!("{}…", s.chars().take(21).collect::<String>())
                } else {
                    s.to_string()
                };
            }
        }
    }
    if trimmed.chars().count() > 22 {
        format!("{}…", trimmed.chars().take(21).collect::<String>())
    } else {
        trimmed.to_string()
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_bluetooth_handsfree_name_detects_hfp_and_allows_stereo_or_usb() {
        assert!(is_bluetooth_handsfree_name(
            "Kulaklık (JBL Tune Hands-Free AG Audio)"
        ));
        assert!(is_bluetooth_handsfree_name(
            "Headset (WH-1000XM5 Hands-Free)"
        ));
        assert!(is_bluetooth_handsfree_name("BTHHFENUM\\Dev_001122"));
        assert!(is_bluetooth_handsfree_name("Sony BT HFP Capture"));
        assert!(!is_bluetooth_handsfree_name("Kulaklık (WH-1000XM5 Stereo)"));
        assert!(!is_bluetooth_handsfree_name("Mikrofon (HyperX SoloCast)"));
        assert!(!is_bluetooth_handsfree_name(
            "Hoparlör (Realtek High Definition Audio)"
        ));
    }

    #[test]
    fn resolve_effective_mic_state_handles_single_dual_comms_active_and_callback_roles() {
        // Empty
        assert_eq!(
            resolve_effective_mic_state(None, None, None, None, false),
            None
        );
        // Single console (or deduplicated console == comms)
        assert_eq!(
            resolve_effective_mic_state(Some((true, 42)), None, None, Some(false), true),
            Some((true, 42))
        );
        // Single comms (e.g. console BT HFP guarded)
        assert_eq!(
            resolve_effective_mic_state(None, Some((false, 77)), None, Some(true), true),
            Some((false, 77))
        );
        // Both endpoints agree on mute state -> prefer firing endpoint volume
        assert_eq!(
            resolve_effective_mic_state(
                Some((false, 60)),
                Some((false, 85)),
                None,
                Some(true),
                false
            ),
            Some((false, 85))
        );
        assert_eq!(
            resolve_effective_mic_state(
                Some((true, 40)),
                Some((true, 85)),
                None,
                Some(false),
                false
            ),
            Some((true, 40))
        );
        // Snapshot with agreeing mute state prefers comms volume only when comms session is active
        assert_eq!(
            resolve_effective_mic_state(
                Some((false, 60)),
                Some((false, 85)),
                Some(true),
                None,
                false
            ),
            Some((false, 85))
        );
        assert_eq!(
            resolve_effective_mic_state(
                Some((false, 60)),
                Some((false, 85)),
                Some(false),
                None,
                false
            ),
            Some((false, 60))
        );
        // Snapshot with differing mute states: active comms session wins so live call mic is never misreported
        assert_eq!(
            resolve_effective_mic_state(
                Some((true, 60)),
                Some((false, 85)),
                Some(true),
                None,
                false
            ),
            Some((false, 85))
        );
        assert_eq!(
            resolve_effective_mic_state(
                Some((true, 60)),
                Some((false, 85)),
                Some(false),
                None,
                false
            ),
            Some((true, 60))
        );
        // Callback with differing mute states and mute bit changed follows the firing endpoint
        assert_eq!(
            resolve_effective_mic_state(
                Some((true, 60)),
                Some((false, 85)),
                None,
                Some(true),
                true
            ),
            Some((false, 85))
        );
        assert_eq!(
            resolve_effective_mic_state(
                Some((false, 60)),
                Some((true, 85)),
                None,
                Some(false),
                true
            ),
            Some((false, 60))
        );
        // Callback with differing mute states and only volume changed stays fail-safe unmuted with firing volume
        assert_eq!(
            resolve_effective_mic_state(
                Some((true, 60)),
                Some((false, 85)),
                None,
                Some(false),
                false
            ),
            Some((false, 60))
        );
        assert_eq!(
            resolve_effective_mic_state(
                Some((true, 60)),
                Some((false, 85)),
                None,
                Some(true),
                false
            ),
            Some((false, 85))
        );
    }

    #[test]
    fn audio_controller_event_callbacks_start_rebind_and_stop_cleanly() {
        // SAFETY: Initializes COM STA on this test thread; paired with `CoUninitialize` below if Ok.
        let com_hr = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
        };
        let (tx, _rx) = crossbeam_channel::bounded(8);
        let mut ctrl = CoreAudioController::new();
        ctrl.start_audio_callbacks(tx, 0);
        // Calling rebind with identical role policy skips redundant teardown cleanly
        ctrl.rebind_audio_callbacks(false);
        ctrl.rebind_volume_callback();
        // Calling rebind with BT HFP allowance toggled also stays clean
        ctrl.rebind_audio_callbacks(true);
        ctrl.rebind_audio_callbacks(false);
        let snap = ctrl.get_snapshot_opts(false, false);
        assert!(snap.master_volume_percent <= 100);
        assert!(snap.mic_volume_percent <= 100);
        ctrl.stop_volume_callback();
        assert!(ctrl.registered_mics.is_empty());
        assert!(ctrl.registered_vol.is_none());
        assert!(ctrl.mic_sync_state.lock().endpoints.is_empty());
        if com_hr.is_ok() {
            // SAFETY: Balanced with `CoInitializeEx` above on this exact test thread.
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }

    #[test]
    fn aurora_audio_ctx_guid_is_non_zero_and_stable() {
        assert_ne!(AURORA_AUDIO_CTX_GUID, GUID::zeroed());
        assert_eq!(
            AURORA_AUDIO_CTX_GUID,
            GUID::from_u128(0x9A4F2C1E_7B83_4D6A_B1E5_3F8C2D4E6A91)
        );
    }
}
