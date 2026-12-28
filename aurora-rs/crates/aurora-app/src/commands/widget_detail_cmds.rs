//! Command handlers for dedicated Dock `WidgetDetail` flyout controls (Bug #3):
//! Windows Power Plan switching, Keyboard Layout selection, Virtual Desktop management,
//! LAN IPv4 detection & clipboard copy, system uptime query, and Pomodoro minute selection.

use std::net::UdpSocket;

use aurora_win32::{
    create_virtual_desktop, get_active_keyboard_layout, list_keyboard_layouts,
    select_keyboard_layout_by_hkl, set_clipboard_text, switch_virtual_desktop_to_index,
};
use windows::core::GUID;
use windows::Win32::System::Power::PowerSetActiveScheme;
use windows::Win32::System::SystemInformation::GetTickCount64;

use super::CommandContext;

/// Canonical Windows Power Plan GUIDs (Power Saver / Balanced / High Performance).
const GUID_POWER_SAVER: GUID = GUID::from_u128(0xa184_1308_3541_4fab_bc81_f715_56f2_0b4a);
const GUID_BALANCED: GUID = GUID::from_u128(0x381b_4222_f694_41f0_9685_ff5b_b260_df2e);
const GUID_HIGH_PERFORMANCE: GUID = GUID::from_u128(0x8c5e_7fda_e8bf_4a96_9a85_a6e2_3a8c_635c);

/// Normalizes a power mode token into `"efficiency" | "balanced" | "performance"`.
pub fn canonical_power_mode(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "efficiency" | "eco" | "saver" | "power-saver" => "efficiency",
        "performance" | "high" | "turbo" | "high-performance" => "performance",
        _ => "balanced",
    }
}

/// Returns the local host's primary LAN IPv4 address without sending network traffic.
pub fn detect_local_ipv4() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("0.") {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".into()
}

/// Returns current Windows uptime in whole seconds via `GetTickCount64`.
pub fn system_uptime_secs() -> u64 {
    // SAFETY: `GetTickCount64` takes no arguments and returns monotonic milliseconds since boot.
    unsafe { GetTickCount64() / 1000 }
}

/// Applies the requested Windows Power Plan (`efficiency` / `balanced` / `performance`) cleanly.
pub fn set_power_mode_cmd(ctx: &mut CommandContext<'_>, raw_mode: &str) {
    let mode = canonical_power_mode(raw_mode);
    let (guid, label) = match mode {
        "efficiency" => (GUID_POWER_SAVER, "Güç Tasarrufu"),
        "performance" => (GUID_HIGH_PERFORMANCE, "Yüksek Performans"),
        _ => (GUID_BALANCED, "Dengeli"),
    };
    // SAFETY: `guid` is a valid stack-allocated Windows Power Scheme `GUID`.
    let _ = unsafe { PowerSetActiveScheme(None, Some(&guid)) };
    ctx.state.telemetry.power_mode = mode.to_string();
    ctx.osd("power", "Güç Modu", label.into(), None, true, 1400);
    ctx.state.bump_all();
}

/// Switches the active Windows keyboard layout to `hkl_hex` and refreshes cached layout lists.
pub fn switch_keyboard_layout_cmd(ctx: &mut CommandContext<'_>, hkl_hex: &str) {
    let target_hwnd = ctx.state.shell.last_external_hwnd;
    let next = select_keyboard_layout_by_hkl(target_hwnd, hkl_hex)
        .unwrap_or_else(|| get_active_keyboard_layout(target_hwnd));
    ctx.state.telemetry.keyboard_layout = next;
    ctx.state.telemetry.keyboard_layouts = list_keyboard_layouts();
    ctx.state.bump_all();
}

/// Switches Windows virtual desktop to 1-based `target_index`.
pub fn switch_virtual_desktop_cmd(ctx: &mut CommandContext<'_>, target_index: usize) {
    let cnt = usize::from(ctx.state.telemetry.virtual_desktop_count.max(1));
    let cur = usize::from(ctx.state.telemetry.virtual_desktop_index.max(1)).min(cnt);
    let target = target_index.clamp(1, cnt);
    if target != cur {
        switch_virtual_desktop_to_index(cur as u32, target as u32);
        ctx.state.telemetry.virtual_desktop_index = target as u8;
        ctx.state.bump_all();
    }
}

/// Creates a new Windows virtual desktop and activates it.
pub fn add_virtual_desktop_cmd(ctx: &mut CommandContext<'_>) {
    create_virtual_desktop();
    let next_count = ctx
        .state
        .telemetry
        .virtual_desktop_count
        .saturating_add(1)
        .clamp(2, 16);
    ctx.state.telemetry.virtual_desktop_count = next_count;
    ctx.state.telemetry.virtual_desktop_index = next_count;
    ctx.state.bump_all();
}

/// Copies the machine's live LAN IPv4 address to the Windows clipboard.
pub fn copy_local_ip_cmd(ctx: &mut CommandContext<'_>) {
    let ip = detect_local_ipv4();
    ctx.state.telemetry.local_ip = ip.clone();
    if set_clipboard_text(&ip) {
        ctx.toast("Yerel IP Kopyalandı", &ip);
    }
    ctx.state.bump_flyout();
    ctx.state.bump_widgets();
}

/// Sets the Pomodoro timer duration in minutes (`1..=180`) cleanly.
pub fn pomodoro_set_minutes(state: &mut crate::state::AppState, mins: u32) {
    let secs = mins.clamp(1, 180).saturating_mul(60);
    let p = &mut state.widgets.pomodoro;
    p.total_secs = secs;
    p.remaining_secs = secs;
    p.running = false;
    p.is_break = false;
    state.bump_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_mode_normalization_and_network_uptime_helpers_are_deterministic() {
        assert_eq!(canonical_power_mode("efficiency"), "efficiency");
        assert_eq!(canonical_power_mode("ECO"), "efficiency");
        assert_eq!(canonical_power_mode("performance"), "performance");
        assert_eq!(canonical_power_mode("high"), "performance");
        assert_eq!(canonical_power_mode("balanced"), "balanced");
        assert_eq!(canonical_power_mode("unknown"), "balanced");

        let ip = detect_local_ipv4();
        assert!(!ip.is_empty());
        assert!(ip.contains('.'));
        assert!(system_uptime_secs() > 0);
    }
}
