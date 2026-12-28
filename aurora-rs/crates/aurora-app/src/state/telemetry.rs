//! Telemetry state slice: system metrics, CPU/RAM/Net rolling histories, weather, market,
//! local AI, disk usage, keyboard layout, and virtual desktops.

use std::time::Duration;

use aurora_core::{
    DiskUsageEntry, KeyboardLayoutInfo, LocalAiStatusSnapshot, MarketSnapshot,
    SystemMetricsSnapshot, WeatherSnapshot,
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
            cpu_history: vec![8.0; 16],
            ram_history: vec![40.0; 16],
            net_history: vec![0.0; 16],
            net_down_history: vec![0.0; 16],
            net_up_history: vec![0.0; 16],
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
            virtual_desktop_count: 2,
            power_mode: "balanced".into(),
            local_ip: String::new(),
            vpn_connected: false,
            ping_ms: None,
            gpu_percent: 0.0,
            gpu_temp_c: None,
            metrics_tab_active: false,
            weather_net_enabled: true,
        }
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
