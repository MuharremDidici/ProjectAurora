use std::collections::HashSet;
use std::sync::Arc;

use aurora_core::{AudioDeviceInfo, AudioStateSnapshot, PerAppAudioSession};
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use windows::core::{implement, IUnknown, Interface, GUID, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eMultimedia, eRender, AudioSessionStateExpired, EDataFlow, ERole,
    IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator,
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CLSCTX_ALL, CLSCTX_INPROC_SERVER, STGM_READ,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioNotifyEvent {
    VolumeChanged { percent: u8, muted: bool },
    DevicesChanged,
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeNotifyCallback {
    tx: Sender<AudioNotifyEvent>,
    wake_hwnd: isize,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeNotifyCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if !pnotify.is_null() {
            unsafe {
                let d = &*pnotify;
                let pct = (d.fMasterVolume.clamp(0.0, 1.0) * 100.0).round() as u8;
                let muted = d.bMuted.as_bool();
                let _ = self.tx.try_send(AudioNotifyEvent::VolumeChanged { percent: pct, muted });
                post_wake_ui(self.wake_hwnd);
            }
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
        if (flow == eRender || flow == eCapture) && (role == eMultimedia || role == eConsole) {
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

/// Event-driven CoreAudio service with <2ms live `IAudioEndpointVolumeCallback` + `IMMNotificationClient`
/// (reacts to Bluetooth/USB hot-swap automatically without background polling) and Bluetooth HFP safety guard.
pub struct CoreAudioController {
    registered_vol: Option<IAudioEndpointVolume>,
    registered_cb: Option<IAudioEndpointVolumeCallback>,
    registered_device_id: Option<String>,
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
        unsafe {
            if let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
            {
                let dev_cb: IMMNotificationClient = AudioDeviceNotifyClient {
                    tx: tx.clone(),
                    wake_hwnd,
                    bt_cache: Arc::clone(&self.bt_container_cache),
                }
                .into();
                if enumerator.RegisterEndpointNotificationCallback(&dev_cb).is_ok() {
                    self.registered_enumerator = Some(enumerator);
                    self.registered_dev_cb = Some(dev_cb);
                }
            }
        }
        self.rebind_volume_callback();
    }

    pub fn rebind_volume_callback(&mut self) {
        self.invalidate_bt_cache();
        let Some(tx) = self.notify_tx.clone() else {
            return;
        };
        let wake_hwnd = self.notify_wake_hwnd;
        unsafe {
            let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
            else {
                self.clear_registered_volume();
                return;
            };
            let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                self.clear_registered_volume();
                return;
            };
            let cur_id = dev
                .GetId()
                .ok()
                .map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
                .unwrap_or_default();
            // Skip redundant COM tear-down & re-activation when the default render endpoint did not change
            // (prevents churn on Bluetooth A2DP endpoints during HFP/idle transitions).
            if self.registered_vol.is_some()
                && !cur_id.is_empty()
                && self
                    .registered_device_id
                    .as_deref()
                    .is_some_and(|prev| prev.eq_ignore_ascii_case(&cur_id))
            {
                return;
            }
            self.clear_registered_volume();
            let Ok(ep_vol): windows::core::Result<IAudioEndpointVolume> = dev.Activate(CLSCTX_ALL, None) else {
                return;
            };
            let cb: IAudioEndpointVolumeCallback = VolumeNotifyCallback { tx, wake_hwnd }.into();
            if ep_vol.RegisterControlChangeNotify(&cb).is_ok() {
                self.registered_vol = Some(ep_vol);
                self.registered_cb = Some(cb);
                self.registered_device_id = if cur_id.is_empty() { None } else { Some(cur_id) };
            }
        }
    }

    fn clear_registered_volume(&mut self) {
        if let (Some(vol), Some(cb)) = (self.registered_vol.take(), self.registered_cb.take()) {
            unsafe {
                let _ = vol.UnregisterControlChangeNotify(&cb);
            }
        }
        self.registered_device_id = None;
    }

    pub fn stop_volume_callback(&mut self) {
        if let (Some(vol), Some(cb)) = (self.registered_vol.take(), self.registered_cb.take()) {
            unsafe {
                let _ = vol.UnregisterControlChangeNotify(&cb);
            }
        }
        self.registered_device_id = None;
        if let (Some(enumerator), Some(dev_cb)) = (
            self.registered_enumerator.take(),
            self.registered_dev_cb.take(),
        ) {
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

    pub fn get_snapshot_opts(&self, include_sessions: bool, allow_bt_hfp_mic: bool) -> AudioStateSnapshot {
        let mut snap = AudioStateSnapshot::default();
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
                                let Ok(ctrl) = sess_enum.GetSession(i) else { continue };
                                if ctrl.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                                    continue;
                                }
                                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                                let pid = ctrl2.GetProcessId().unwrap_or(0);
                                if pid == 0 || !seen_pids.insert(pid) {
                                    continue;
                                }
                                let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
                                let vol = (sav.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0) * 100.0).round() as u8;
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
                    snap.outputs.push(AudioDeviceInfo { id, name, is_default });
                }
            }

            // Default capture (microphone): NEVER Activate IAudioEndpointVolume on Bluetooth HFP/AG endpoints
            // unless explicitly allowed — otherwise Windows may renegotiate A2DP -> HFP and drop audio!
            if let Ok(mic_dev) = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) {
                if allow_bt_hfp_mic || !is_bluetooth_handsfree_device_with_cache(&mic_dev, || self.get_bt_containers_cached()) {
                    if let Ok(mic_vol) = mic_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        snap.mic_supported = true;
                        snap.is_mic_muted = mic_vol.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                    }
                }
            }
        }
        snap
    }

    pub fn set_master_volume(&self, pct: u8) {
        unsafe {
            if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) {
                if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let scalar = (pct.min(100) as f32) / 100.0;
                        let _ = ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
                        if pct > 0 {
                            let _ = ep.SetMute(false, std::ptr::null());
                        }
                    }
                }
            }
        }
    }

    pub fn toggle_master_mute(&self) -> bool {
        unsafe {
            if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) {
                if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let next = !ep.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                        let _ = ep.SetMute(next, std::ptr::null());
                        return next;
                    }
                }
            }
        }
        false
    }

    pub fn toggle_mic_mute(&self, allow_bt_hfp_mic: bool) -> Option<bool> {
        unsafe {
            let enumerator = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            let dev = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
            if !allow_bt_hfp_mic
                && is_bluetooth_handsfree_device_with_cache(&dev, || self.get_bt_containers_cached())
            {
                return None;
            }
            let ep = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            let next = !ep.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            let _ = ep.SetMute(next, std::ptr::null());
            Some(next)
        }
    }

    pub fn set_app_volume(&self, target_pid: u32, pct: u8) {
        unsafe {
            let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) else {
                return;
            };
            let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else { return };
            let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return };
            let Ok(sess_enum) = mgr.GetSessionEnumerator() else { return };
            let count = sess_enum.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctrl) = sess_enum.GetSession(i) else { continue };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                if ctrl2.GetProcessId().unwrap_or(0) == target_pid {
                    if let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() {
                        let _ = sav.SetMasterVolume((pct.min(100) as f32) / 100.0, std::ptr::null());
                        if pct > 0 {
                            let _ = sav.SetMute(false, std::ptr::null());
                        }
                    }
                }
            }
        }
    }

    pub fn toggle_app_mute(&self, target_pid: u32) -> Option<bool> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            let dev = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let mgr = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok()?;
            let sess_enum = mgr.GetSessionEnumerator().ok()?;
            let count = sess_enum.GetCount().unwrap_or(0);
            let mut result = None;
            for i in 0..count {
                let Ok(ctrl) = sess_enum.GetSession(i) else { continue };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                if ctrl2.GetProcessId().unwrap_or(0) == target_pid {
                    if let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() {
                        let next = !sav.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                        let _ = sav.SetMute(next, std::ptr::null());
                        result = Some(next);
                    }
                }
            }
            result
        }
    }

    pub fn adjust_app_volume(&self, target_pid: u32, delta: i8) -> Option<(u8, bool)> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            let dev = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let mgr = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok()?;
            let sess_enum = mgr.GetSessionEnumerator().ok()?;
            let count = sess_enum.GetCount().unwrap_or(0);
            let mut result = None;
            for i in 0..count {
                let Ok(ctrl) = sess_enum.GetSession(i) else { continue };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                if ctrl2.GetProcessId().unwrap_or(0) == target_pid {
                    if let Ok(sav) = ctrl.cast::<ISimpleAudioVolume>() {
                        let cur = (sav.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0) * 100.0).round() as i16;
                        let next = (cur + delta as i16).clamp(0, 100) as u8;
                        let _ = sav.SetMasterVolume(next as f32 / 100.0, std::ptr::null());
                        let muted = if next > 0 {
                            let _ = sav.SetMute(false, std::ptr::null());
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

    /// Sets system default audio output device via undocumented standard Windows `IPolicyConfig` COM interface.
    pub fn set_default_output_device(&self, device_id: &str) -> bool {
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
}

unsafe fn raw_co_create_policy_config(
    clsid: &windows::core::GUID,
    iid: &windows::core::GUID,
    out: &mut *mut std::ffi::c_void,
) -> bool {
    let Ok(unk) = CoCreateInstance::<_, IUnknown>(clsid, None, CLSCTX_ALL) else {
        return false;
    };
    unk.query(iid, out).is_ok() && !out.is_null()
}

impl Drop for CoreAudioController {
    fn drop(&mut self) {
        self.stop_volume_callback();
    }
}

unsafe fn read_device_raw_name(dev: &IMMDevice) -> String {
    let Ok(store) = dev.OpenPropertyStore(STGM_READ) else {
        return String::new();
    };
    let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) else {
        return String::new();
    };
    prop.to_string()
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

#[allow(dead_code)]
unsafe fn is_bluetooth_handsfree_device(dev: &IMMDevice) -> bool {
    is_bluetooth_handsfree_device_with_cache(dev, collect_bluetooth_container_ids)
}

unsafe fn read_device_friendly_name(dev: &IMMDevice) -> String {
    let raw = read_device_raw_name(dev);
    short_audio_name(&raw)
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
        assert!(is_bluetooth_handsfree_name("Kulaklık (JBL Tune Hands-Free AG Audio)"));
        assert!(is_bluetooth_handsfree_name("Headset (WH-1000XM5 Hands-Free)"));
        assert!(is_bluetooth_handsfree_name("BTHHFENUM\\Dev_001122"));
        assert!(is_bluetooth_handsfree_name("Sony BT HFP Capture"));
        assert!(!is_bluetooth_handsfree_name("Kulaklık (WH-1000XM5 Stereo)"));
        assert!(!is_bluetooth_handsfree_name("Mikrofon (HyperX SoloCast)"));
        assert!(!is_bluetooth_handsfree_name("Hoparlör (Realtek High Definition Audio)"));
    }

    #[test]
    fn audio_controller_event_callbacks_start_and_stop_cleanly() {
        let com_hr = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
        };
        let (tx, _rx) = crossbeam_channel::bounded(8);
        let mut ctrl = CoreAudioController::new();
        ctrl.start_audio_callbacks(tx, 0);
        ctrl.rebind_volume_callback();
        ctrl.stop_volume_callback();
        let snap = ctrl.get_snapshot_opts(false, false);
        assert!(snap.master_volume_percent <= 100);
        if com_hr.is_ok() {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}
