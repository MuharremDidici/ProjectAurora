//! Media, CoreAudio, DDC/CI brightness, Bluetooth battery, PrivacyWatcher, and Hardware OSD slice.

use std::time::Instant;

use aurora_core::{
    AudioStateSnapshot, BluetoothBatteryDevice, ExternalMonitorBrightness, HardwareOsdEvent,
    MediaSessionSnapshot, PrivacySnapshot,
};
use aurora_ui::{BluetoothPopInView, QuickControlsView};

/// Maximum seconds of local playback extrapolation when GSMTC timeline updates stall.
const MAX_MEDIA_EXTRAPOLATION_SECS: u64 = 30;

/// In-memory state for media playback, CoreAudio, monitor brightness, Bluetooth, privacy, and OSD.
pub struct MediaAudioSlice {
    pub media: MediaSessionSnapshot,
    pub media_synced_at: Option<Instant>,
    pub last_live_media_sec: Option<u32>,
    pub audio: AudioStateSnapshot,
    pub monitors_brightness: Vec<ExternalMonitorBrightness>,
    pub fallback_brightness_percent: u8,
    pub bluetooth_devices: Vec<BluetoothBatteryDevice>,
    pub privacy: PrivacySnapshot,
    pub wifi_enabled: bool,
    pub bluetooth_enabled: bool,
    pub focus_mode_enabled: bool,
    pub awake_mode: String,
    pub awake_until_ms: Option<u64>,
    pub night_light_enabled: bool,
    pub active_bt_popin: Option<BluetoothPopInView>,
    pub bt_popin_until_ms: u64,
    pub active_osd: Option<HardwareOsdEvent>,
    pub bt_boot_initialized: bool,
    pub media_artwork_track_key: String,
    pub media_artwork_loaded: bool,
}

impl MediaAudioSlice {
    pub fn new(focus_mode_enabled: bool) -> Self {
        Self {
            media: MediaSessionSnapshot::default(),
            media_synced_at: None,
            last_live_media_sec: None,
            audio: AudioStateSnapshot::default(),
            monitors_brightness: Vec::new(),
            fallback_brightness_percent: 80,
            bluetooth_devices: Vec::new(),
            privacy: PrivacySnapshot::default(),
            wifi_enabled: true,
            bluetooth_enabled: true,
            focus_mode_enabled,
            awake_mode: "off".into(),
            awake_until_ms: None,
            night_light_enabled: false,
            active_bt_popin: None,
            bt_popin_until_ms: 0,
            active_osd: None,
            bt_boot_initialized: false,
            media_artwork_track_key: String::new(),
            media_artwork_loaded: false,
        }
    }

    pub fn keep_awake_active(&self) -> bool {
        self.awake_mode != "off"
    }

    /// Applies an incoming GSMTC media snapshot and stamps `media_synced_at` for smooth
    /// 1-second playback extrapolation between ~5s OS updates (zero extra COM polling).
    pub fn apply_media_snapshot(&mut self, snap: MediaSessionSnapshot, now: Instant) {
        self.last_live_media_sec = Some(snap.position_secs);
        self.media = snap;
        self.media_synced_at = Some(now);
    }

    /// Applies an explicit user seek position and resets the 1-second extrapolation anchor.
    pub fn apply_media_seek(&mut self, position_secs: u32, now: Instant) {
        let clamped = if self.media.duration_secs > 0 {
            position_secs.min(self.media.duration_secs)
        } else {
            position_secs
        };
        self.media.position_secs = clamped;
        self.media_synced_at = Some(now);
        self.last_live_media_sec = Some(clamped);
    }

    /// Returns `true` when an active track is playing with a known duration and needs 1Hz ticks.
    pub fn is_media_playing_with_duration(&self) -> bool {
        self.media.has_session && self.media.is_playing && self.media.duration_secs > 0
    }

    /// Projects live media playback position with smooth 1-second extrapolation while playing,
    /// capped cleanly at `duration_secs` (and max `+30s` drift), and frozen cleanly while paused.
    pub fn live_media_info(&self, now: Instant) -> MediaSessionSnapshot {
        let mut m = self.media.clone();
        if m.has_session && m.is_playing && m.duration_secs > 0 {
            if let Some(synced) = self.media_synced_at {
                let elapsed = now
                    .saturating_duration_since(synced)
                    .as_secs()
                    .min(MAX_MEDIA_EXTRAPOLATION_SECS) as u32;
                m.position_secs = m.position_secs.saturating_add(elapsed).min(m.duration_secs);
            }
        }
        m
    }

    pub fn quick_controls_view(
        &self,
        wifi: &aurora_widgets::WifiState,
        eco_mode_active: bool,
        notif_bridge_enabled: bool,
    ) -> QuickControlsView {
        QuickControlsView {
            wifi_enabled: wifi.connected || self.wifi_enabled,
            wifi_connected: wifi.connected,
            wifi_ssid: wifi.ssid.clone(),
            wifi_signal_percent: wifi.signal_percent,
            wifi_band: wifi.band.clone(),
            bluetooth_enabled: self.bluetooth_enabled,
            focus_mode_enabled: self.focus_mode_enabled,
            keep_awake_enabled: self.keep_awake_active(),
            awake_mode: self.awake_mode.clone(),
            night_light_enabled: self.night_light_enabled,
            eco_mode_active,
            notification_bridge_enabled: notif_bridge_enabled,
        }
    }

    pub fn primary_brightness_percent(&self) -> u8 {
        self.monitors_brightness
            .first()
            .map(|m| m.brightness_percent.min(100))
            .unwrap_or(self.fallback_brightness_percent.min(100))
    }

    /// Triggers an OSD pill event when `hardware_osd_enabled` is true.
    pub fn set_osd(&mut self, enabled: bool, event: HardwareOsdEvent) {
        if !enabled {
            return;
        }
        self.active_osd = Some(event);
    }

    /// Detects newly connected or low-battery Bluetooth peripherals and updates `active_bt_popin`.
    pub fn update_bluetooth(
        &mut self,
        fresh: Vec<BluetoothBatteryDevice>,
        now_ms: u64,
        popin_enabled: bool,
    ) {
        if self.bt_boot_initialized && popin_enabled {
            for dev in &fresh {
                let prev = self.bluetooth_devices.iter().find(|d| d.id == dev.id);
                let newly_connected = prev.is_none_or(|p| !p.is_connected) && dev.is_connected;
                let low_batt = dev.is_connected
                    && dev.battery_percent <= 15
                    && prev.is_none_or(|p| p.battery_percent > 15);
                if newly_connected || low_batt {
                    self.active_bt_popin = Some(BluetoothPopInView {
                        device_name: dev.name.clone(),
                        category: dev.category.clone(),
                        battery_percent: Some(dev.battery_percent),
                        connected: dev.is_connected,
                        is_low_battery: low_batt,
                    });
                    self.bt_popin_until_ms = now_ms.saturating_add(4500);
                    break;
                }
            }
        }
        self.bt_boot_initialized = true;
        self.bluetooth_devices = fresh;
    }
}

/// Stable cache key identifying the currently playing track's GSMTC album artwork.
pub fn media_track_artwork_key(snap: &MediaSessionSnapshot) -> String {
    if !snap.has_session {
        return String::new();
    }
    let thumb_len = snap.thumbnail_bytes.as_ref().map_or(0, Vec::len);
    format!(
        "{}|{}|{}|{thumb_len}",
        snap.app_name, snap.title, snap.artist
    )
}

/// Returns `true` when GSMTC media state has changed meaningfully enough to trigger a UI repaint.
pub fn media_meaningfully_changed(a: &MediaSessionSnapshot, b: &MediaSessionSnapshot) -> bool {
    a.has_session != b.has_session
        || a.is_playing != b.is_playing
        || a.title != b.title
        || a.artist != b.artist
        || a.app_name != b.app_name
        || a.duration_secs != b.duration_secs
        || a.position_secs != b.position_secs
        || a.thumbnail_bytes.as_ref().map(Vec::len) != b.thumbnail_bytes.as_ref().map(Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn sample_media(playing: bool, pos: u32, dur: u32) -> MediaSessionSnapshot {
        MediaSessionSnapshot {
            has_session: true,
            is_playing: playing,
            title: "Aurora Nocturne".into(),
            artist: "Hans Zimmer".into(),
            app_name: "Spotify".into(),
            position_secs: pos,
            duration_secs: dur,
            can_seek: true,
            ..Default::default()
        }
    }

    #[test]
    fn live_media_info_extrapolates_every_second_clamps_duration_and_freezes_when_paused() {
        let mut slice = MediaAudioSlice::new(false);
        let t0 = Instant::now();
        slice.apply_media_snapshot(sample_media(true, 72, 100), t0);
        assert!(slice.is_media_playing_with_duration());

        assert_eq!(slice.live_media_info(t0).position_secs, 72);
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(1))
                .position_secs,
            73
        );
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(2))
                .position_secs,
            74
        );
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(5))
                .position_secs,
            77
        );
        // Caps cleanly at duration_secs (100) and never exceeds +30s drift.
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(45))
                .position_secs,
            100
        );

        // Long track caps drift at +30s if GSMTC stalled.
        slice.apply_media_snapshot(sample_media(true, 10, 300), t0);
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(60))
                .position_secs,
            40
        );

        // Seek resets extrapolation anchor cleanly.
        slice.apply_media_seek(120, t0 + Duration::from_secs(10));
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(13))
                .position_secs,
            123
        );

        // Paused playback stays completely frozen.
        slice.apply_media_snapshot(sample_media(false, 74, 100), t0);
        assert!(!slice.is_media_playing_with_duration());
        assert_eq!(
            slice
                .live_media_info(t0 + Duration::from_secs(10))
                .position_secs,
            74
        );
    }

    #[test]
    fn media_meaningfully_changed_preserves_one_second_position_updates() {
        let a = sample_media(true, 72, 180);
        let b = sample_media(true, 73, 180);
        assert!(media_meaningfully_changed(&a, &b));
        assert!(!media_meaningfully_changed(&a, &a));
    }
}
