//! Telemetry state slice: system metrics, CPU/RAM/Net rolling histories, weather, market,
//! local AI, disk usage, keyboard layout, and virtual desktops.

use std::collections::HashMap;
use std::time::Duration;

use aurora_core::{
    DiskUsageEntry, KeyboardLayoutInfo, LocalAiStatusSnapshot, MarketSnapshot,
    SystemMetricsSnapshot, WeatherSnapshot,
};
use aurora_widgets::{
    DiskIoTelemetry, GpuTelemetry, PingState, PortListenerEntry, VpnState, WifiState,
};

const HISTORY_CAPACITY: usize = 24;

/// Rolling in-memory telemetry snapshot for Dock, Dynamic Island, and Desktop Widgets.
pub struct TelemetrySlice {
    pub metrics: SystemMetricsSnapshot,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub net_history: Vec<f32>,
    pub net_down_history: Vec<f32>,
    pub net_up_history: Vec<f32>,
    pub weather: WeatherSnapshot,
    pub market: MarketSnapshot,
    pub local_ai: LocalAiStatusSnapshot,
    pub disks: Vec<DiskUsageEntry>,
    pub keyboard_layout: KeyboardLayoutInfo,
    pub keyboard_layouts: Vec<KeyboardLayoutInfo>,
    pub virtual_desktop_index: u8,
    pub virtual_desktop_count: u8,
    pub power_mode: String,
    pub local_ip: String,
    pub vpn_connected: bool,
    pub ping_ms: Option<u32>,
    pub gpu_percent: f32,
    pub gpu_temp_c: Option<u8>,
    pub gpu: GpuTelemetry,
    pub disk_io: DiskIoTelemetry,
    pub wifi: WifiState,
    pub vpn: VpnState,
    pub ping: PingState,
    pub dns_server: String,
    pub dns_latency_ms: u32,
    pub ports: Vec<PortListenerEntry>,
    pub wallpaper_name: String,
    pub screen_time_active_secs: u64,
    pub app_active_secs: HashMap<String, u64>,
    pub metrics_tab_active: bool,
    pub weather_net_enabled: bool,
}

impl Default for TelemetrySlice {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetrySlice {
    pub fn new() -> Self {
        Self {
            metrics: SystemMetricsSnapshot::default(),
            cpu_history: Vec::new(),
            ram_history: Vec::new(),
            net_history: Vec::new(),
            net_down_history: Vec::new(),
            net_up_history: Vec::new(),
            weather: WeatherSnapshot::default(),
            market: MarketSnapshot::default(),
            local_ai: LocalAiStatusSnapshot::default(),
            disks: Vec::new(),
            keyboard_layout: KeyboardLayoutInfo {
                code: "TRQ".into(),
                lang_code: "TR".into(),
                variant: "Q".into(),
                name: "Türkçe Q".into(),
                hkl_hex: "041F041F".into(),
            },
            keyboard_layouts: Vec::new(),
            virtual_desktop_index: 1,
            virtual_desktop_count: 1,
            power_mode: "balanced".into(),
            local_ip: String::new(),
            vpn_connected: false,
            ping_ms: None,
            gpu_percent: 0.0,
            gpu_temp_c: None,
            gpu: GpuTelemetry::default(),
            disk_io: DiskIoTelemetry::default(),
            wifi: WifiState::default(),
            vpn: VpnState::default(),
            ping: PingState::default(),
            dns_server: String::new(),
            dns_latency_ms: 0,
            ports: Vec::new(),
            wallpaper_name: String::new(),
            screen_time_active_secs: 0,
            app_active_secs: HashMap::new(),
            metrics_tab_active: false,
            weather_net_enabled: true,
        }
    }

    /// Applies live OS GPU & Disk I/O telemetry into `self`.
    pub fn record_live_hardware(&mut self, gpu: GpuTelemetry, disk_io: DiskIoTelemetry) {
        self.gpu_percent = f32::from(gpu.util_percent);
        self.gpu_temp_c = (gpu.temp_c > 0).then_some(gpu.temp_c);
        self.gpu = gpu;
        self.disk_io = disk_io;
    }

    /// Applies live OS network, Wi-Fi, VPN, DNS, and TCP ping telemetry into `self`.
    pub fn record_live_network(
        &mut self,
        net: aurora_win32::LiveNetworkInfo,
        ping_ms: Option<u32>,
        dns_ms: Option<u32>,
    ) {
        self.local_ip = net.local_ip;
        self.vpn_connected = net.vpn_connected;
        self.ping_ms = ping_ms;
        self.wifi = WifiState {
            connected: net.wifi_connected,
            ssid: if net.wifi_connected {
                net.wifi_ssid
            } else {
                net.interface_label.clone()
            },
            signal_percent: net.wifi_signal_percent,
            band: if net.wifi_connected {
                net.wifi_band
            } else {
                net.interface_label
            },
        };
        self.vpn = VpnState {
            connected: net.vpn_connected,
            provider: net.vpn_provider,
            exit_node: if net.vpn_connected {
                "Aktif"
            } else {
                "Kapalı"
            }
            .into(),
        };
        self.ping = PingState {
            host: "1.1.1.1".into(),
            latency_ms: ping_ms.unwrap_or(0),
            jitter_ms: 0,
            reachable: ping_ms.is_some(),
        };
        self.dns_server = net.dns_server;
        self.dns_latency_ms = dns_ms.unwrap_or(0);
    }

    /// Increments real active screen-time counters once per second while the display is awake.
    pub fn tick_screen_time(&mut self, active_app: Option<&str>) {
        self.screen_time_active_secs = self.screen_time_active_secs.saturating_add(1);
        if let Some(name) = active_app.map(str::trim).filter(|s| !s.is_empty()) {
            if self.app_active_secs.len() < 48 || self.app_active_secs.contains_key(name) {
                let entry = self.app_active_secs.entry(name.to_string()).or_insert(0);
                *entry = entry.saturating_add(1);
            }
        }
    }

    /// Returns the most-used foreground app tracked during this live session.
    pub fn top_active_app(&self) -> String {
        self.app_active_secs
            .iter()
            .max_by_key(|(_, secs)| **secs)
            .map(|(name, _)| name.clone())
            .unwrap_or_default()
    }

    /// Updates live system metrics and appends bounded rolling CPU/RAM/Net sparkline points.
    pub fn record_metrics(&mut self, snap: SystemMetricsSnapshot) {
        push_bounded(&mut self.cpu_history, snap.cpu_percent, HISTORY_CAPACITY);
        push_bounded(&mut self.ram_history, snap.ram_percent, HISTORY_CAPACITY);
        push_bounded(
            &mut self.net_history,
            snap.net_down_mbps + snap.net_up_mbps,
            HISTORY_CAPACITY,
        );
        push_bounded(
            &mut self.net_down_history,
            snap.net_down_mbps,
            HISTORY_CAPACITY,
        );
        push_bounded(&mut self.net_up_history, snap.net_up_mbps, HISTORY_CAPACITY);
        self.metrics = snap;
    }
}

fn push_bounded(buf: &mut Vec<f32>, value: f32, cap: usize) {
    if buf.len() >= cap {
        let excess = buf.len() + 1 - cap;
        buf.drain(0..excess);
    }
    buf.push(if value.is_finite() { value } else { 0.0 });
}

/// Diff-throttling predicate avoiding redundant UI repaints on negligible telemetry noise.
pub fn should_push_metrics(
    prev: Option<&SystemMetricsSnapshot>,
    cur: &SystemMetricsSnapshot,
    since_last_push: Duration,
) -> bool {
    let Some(p) = prev else {
        return true;
    };
    if since_last_push >= Duration::from_secs(12) {
        return true;
    }
    (cur.cpu_percent - p.cpu_percent).abs() >= 2.0
        || (cur.ram_percent - p.ram_percent).abs() >= 1.0
        || cur.battery_percent != p.battery_percent
        || cur.is_charging != p.is_charging
        || cur.battery_present != p.battery_present
        || (cur.net_down_mbps - p.net_down_mbps).abs() >= 0.25
        || (cur.net_up_mbps - p.net_up_mbps).abs() >= 0.25
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_history_stays_bounded_and_diff_throttle_filters_noise() {
        let mut tel = TelemetrySlice::new();
        for i in 0..40 {
            let s = SystemMetricsSnapshot {
                cpu_percent: i as f32,
                ..Default::default()
            };
            tel.record_metrics(s);
        }
        assert_eq!(tel.cpu_history.len(), HISTORY_CAPACITY);

        let a = SystemMetricsSnapshot {
            cpu_percent: 15.0,
            ram_percent: 42.0,
            battery_percent: 80,
            ..Default::default()
        };
        let b_same = SystemMetricsSnapshot {
            cpu_percent: 15.6,
            ..a.clone()
        };
        assert!(!should_push_metrics(
            Some(&a),
            &b_same,
            Duration::from_secs(2)
        ));
        assert!(should_push_metrics(
            Some(&a),
            &b_same,
            Duration::from_secs(13)
        ));

        let b_jump = SystemMetricsSnapshot {
            cpu_percent: 24.0,
            ..a.clone()
        };
        assert!(should_push_metrics(
            Some(&a),
            &b_jump,
            Duration::from_secs(1)
        ));
    }
}
