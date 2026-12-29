//! Live standard-user (`asInvoker`) Windows 11 hardware, network, Wi-Fi, VPN, DNS,
//! listening port, lock-LED, DXGI GPU VRAM, PDH disk/GPU utilization, and wallpaper probes.
//!
//! Uses `PdhAddEnglishCounterW` strictly so counters work identically across Turkish and
//! English Windows locales. Every kernel handle, PDH query, WLAN handle/buffer, and registry
//! key is wrapped in deterministic RAII guards.

use std::collections::HashMap;
use std::ffi::c_void;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GetExtendedTcpTable, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
    GAA_FLAG_SKIP_MULTICAST, IF_TYPE_IEEE80211, IF_TYPE_PPP, IF_TYPE_SOFTWARE_LOOPBACK,
    IP_ADAPTER_ADDRESSES_LH, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_intf_opcode_current_connection, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
    WlanOpenHandle, WlanQueryInterface, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL};
use windows_core::Interface;

/// Live DXGI GPU name, VRAM usage, and optional utilization/temperature telemetry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveGpuInfo {
    pub name: String,
    pub util_percent: u8,
    pub vram_used_gb: f32,
    pub vram_total_gb: f32,
    pub temp_c: u8,
}

/// Live PDH physical disk read/write throughput and utilization.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveDiskIoInfo {
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    pub active_percent: u8,
}

/// Live network adapter, Wi-Fi (`Wlanapi`), VPN, IPv4, and DNS snapshot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveNetworkInfo {
    pub wifi_connected: bool,
    pub wifi_ssid: String,
    pub wifi_signal_percent: u8,
    pub wifi_band: String,
    pub interface_label: String,
    pub local_ip: String,
    pub vpn_connected: bool,
    pub vpn_provider: String,
    pub dns_server: String,
}

struct PdhQueryGuard(isize);

impl Drop for PdhQueryGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: `self.0` is an owned PDH query handle opened by `PdhOpenQueryW`.
            unsafe {
                let _ = PdhCloseQuery(self.0);
            }
        }
    }
}

struct WlanHandleGuard(HANDLE);

impl Drop for WlanHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            // SAFETY: `self.0` was opened via `WlanOpenHandle` and is closed once on Drop.
            unsafe {
                let _ = WlanCloseHandle(self.0, None);
            }
        }
    }
}

struct WlanMemGuard(*mut c_void);

impl Drop for WlanMemGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by `WlanEnumInterfaces` / `WlanQueryInterface`.
            unsafe {
                WlanFreeMemory(self.0);
            }
        }
    }
}

struct OwnedSnap(HANDLE);

impl Drop for OwnedSnap {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was created by `CreateToolhelp32Snapshot`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct OwnedHkey(HKEY);

impl Drop for OwnedHkey {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was opened by `RegOpenKeyExW`.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

/// Reads live Caps Lock, Num Lock, and Scroll Lock toggle states via `GetKeyState`.
pub fn query_lock_key_states() -> (bool, bool, bool) {
    // SAFETY: `GetKeyState` takes plain virtual-key constants with no pointer aliasing.
    unsafe {
        let caps = (GetKeyState(i32::from(VK_CAPITAL.0)) & 1) != 0;
        let num = (GetKeyState(i32::from(VK_NUMLOCK.0)) & 1) != 0;
        let scroll = (GetKeyState(i32::from(VK_SCROLL.0)) & 1) != 0;
        (caps, num, scroll)
    }
}

/// Queries the primary hardware GPU adapter name and real VRAM usage/budget via DXGI 1.4.
pub fn query_primary_gpu_dxgi() -> LiveGpuInfo {
    // SAFETY: Calls standard DXGI factory/adapter enumeration and `QueryVideoMemoryInfo` using
    // stack-allocated descriptors; COM interfaces release deterministically via `Drop`.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return LiveGpuInfo::default();
        };
        let mut best: Option<(u64, LiveGpuInfo)> = None;
        for idx in 0..8u32 {
            let Ok(adapter) = factory.EnumAdapters1(idx) else {
                break;
            };
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if (desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) != 0 {
                continue;
            }
            let ded_bytes = desc.DedicatedVideoMemory as u64;
            let nul = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..nul])
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let gb = 1024.0 * 1024.0 * 1024.0;
            let total_gb = ((ded_bytes as f64 / gb) * 10.0).round() as f32 / 10.0;
            let mut used_gb = 0.0_f32;
            if let Ok(a3) = adapter.cast::<IDXGIAdapter3>() {
                let mut mem = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                if a3
                    .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut mem)
                    .is_ok()
                {
                    used_gb = ((mem.CurrentUsage as f64 / gb) * 10.0).round() as f32 / 10.0;
                }
            }
            let info = LiveGpuInfo {
                name,
                util_percent: 0,
                vram_used_gb: used_gb,
                vram_total_gb: total_gb,
                temp_c: 0,
            };
            if best.as_ref().is_none_or(|(b, _)| ded_bytes > *b) {
                best = Some((ded_bytes, info));
            }
        }
        best.map(|(_, info)| info).unwrap_or_default()
    }
}

/// Locale-independent PDH sampler using `PdhAddEnglishCounterW` for PhysicalDisk I/O
/// and wildcard GPU Engine utilization (works cleanly on Turkish & English Windows 11).
pub struct LivePerfSampler {
    query: Option<PdhQueryGuard>,
    disk_read: Option<isize>,
    disk_write: Option<isize>,
    disk_time: Option<isize>,
    gpu_util: Option<isize>,
    primed: bool,
}

impl Default for LivePerfSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl LivePerfSampler {
    pub fn new() -> Self {
        let mut hq = 0isize;
        // SAFETY: Opens a local PDH query; wrapped immediately in `PdhQueryGuard` for Drop cleanup.
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut hq) };
        if status != ERROR_SUCCESS.0 || hq == 0 {
            return Self {
                query: None,
                disk_read: None,
                disk_write: None,
                disk_time: None,
                gpu_util: None,
                primed: false,
            };
        }
        let add = |path: PCWSTR| -> Option<isize> {
            let mut hc = 0isize;
            // SAFETY: `hq` is a live PDH query and `path` is a static NUL-terminated English counter string.
            let st = unsafe { PdhAddEnglishCounterW(hq, path, 0, &mut hc) };
            (st == ERROR_SUCCESS.0 && hc != 0).then_some(hc)
        };
        let disk_read = add(w!(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec"));
        let disk_write = add(w!(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"));
        let disk_time = add(w!(r"\PhysicalDisk(_Total)\% Disk Time"));
        let gpu_util = add(w!(r"\GPU Engine(*)\Utilization Percentage"));
        // SAFETY: Collects initial baseline sample so the next call produces accurate rate deltas.
        let primed = unsafe { PdhCollectQueryData(hq) } == ERROR_SUCCESS.0;
        Self {
            query: Some(PdhQueryGuard(hq)),
            disk_read,
            disk_write,
            disk_time,
            gpu_util,
            primed,
        }
    }

    /// Samples live PhysicalDisk read/write MB/s, active %, and aggregated GPU Engine utilization %.
    pub fn sample(&mut self) -> (LiveDiskIoInfo, u8) {
        let Some(ref q) = self.query else {
            return (LiveDiskIoInfo::default(), 0);
        };
        // SAFETY: `q.0` is an owned live PDH query handle.
        if unsafe { PdhCollectQueryData(q.0) } != ERROR_SUCCESS.0 {
            return (LiveDiskIoInfo::default(), 0);
        }
        if !self.primed {
            self.primed = true;
            return (LiveDiskIoInfo::default(), 0);
        }
        let read_bps = self.disk_read.map(read_pdh_double).unwrap_or(0.0);
        let write_bps = self.disk_write.map(read_pdh_double).unwrap_or(0.0);
        let disk_pct = self
            .disk_time
            .map(read_pdh_double)
            .unwrap_or(0.0)
            .clamp(0.0, 100.0)
            .round() as u8;
        let gpu_pct = self
            .gpu_util
            .map(read_pdh_array_sum)
            .unwrap_or(0.0)
            .clamp(0.0, 100.0)
            .round() as u8;
        let io = LiveDiskIoInfo {
            read_mb_s: ((read_bps / (1024.0 * 1024.0)) * 10.0).round() as f32 / 10.0,
            write_mb_s: ((write_bps / (1024.0 * 1024.0)) * 10.0).round() as f32 / 10.0,
            active_percent: disk_pct,
        };
        (io, gpu_pct)
    }
}

fn read_pdh_double(counter: isize) -> f64 {
    let mut val = PDH_FMT_COUNTERVALUE::default();
    // SAFETY: `counter` belongs to the live query and `val` is a stack out-parameter.
    let st = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut val) };
    if st == ERROR_SUCCESS.0 {
        // SAFETY: `PDH_FMT_DOUBLE` selects the `doubleValue` union field.
        let v = unsafe { val.Anonymous.doubleValue };
        if v.is_finite() && v >= 0.0 {
            v
        } else {
            0.0
        }
    } else {
        0.0
    }
}

fn read_pdh_array_sum(counter: isize) -> f64 {
    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    let mut buf_size = 0u32;
    let mut item_count = 0u32;
    // SAFETY: First call queries required byte size for `PDH_FMT_COUNTERVALUE_ITEM_W` array.
    let st = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            None,
        )
    };
    if st != PDH_MORE_DATA || buf_size == 0 || buf_size > 2 * 1024 * 1024 {
        return 0.0;
    }
    let words = (buf_size as usize).div_ceil(8);
    let mut aligned = vec![0u64; words];
    let mut actual_size = (words * 8) as u32;
    // SAFETY: `aligned` is 8-byte aligned and at least `buf_size` bytes long for PDH array output.
    let st2 = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut actual_size,
            &mut item_count,
            Some(aligned.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
        )
    };
    if st2 != ERROR_SUCCESS.0 {
        return 0.0;
    }
    let count = item_count as usize;
    let item_sz = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    if count.saturating_mul(item_sz) > aligned.len().saturating_mul(8) {
        return 0.0;
    }
    // SAFETY: `aligned` holds `count` initialized `PDH_FMT_COUNTERVALUE_ITEM_W` entries.
    let items = unsafe {
        std::slice::from_raw_parts(
            aligned.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
            count,
        )
    };
    let mut sum = 0.0_f64;
    for item in items {
        if item.FmtValue.CStatus == 0 {
            // SAFETY: `PDH_FMT_DOUBLE` selects the `doubleValue` union field.
            let v = unsafe { item.FmtValue.Anonymous.doubleValue };
            if v.is_finite() && v > 0.0 {
                sum += v;
            }
        }
    }
    sum
}

/// Queries active adapter IPv4, Ethernet/Wi-Fi link speed, VPN provider, DNS server, and
/// live Wi-Fi SSID/signal/PHY band via native `GetAdaptersAddresses` + `Wlanapi`.
pub fn query_live_network_info() -> LiveNetworkInfo {
    let mut out = LiveNetworkInfo::default();
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut buf_len = 16_384u32;
    let mut buf = vec![0u8; buf_len as usize];
    // SAFETY: Two-pass `GetAdaptersAddresses` writes linked `IP_ADAPTER_ADDRESSES_LH` entries into `buf`.
    let rc = unsafe {
        GetAdaptersAddresses(
            AF_INET.0 as u32,
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut buf_len,
        )
    };
    if rc == 111 && buf_len <= 1024 * 1024 {
        buf.resize(buf_len as usize, 0);
        // SAFETY: `buf` was resized to the exact byte length requested by Windows.
        let rc2 = unsafe {
            GetAdaptersAddresses(
                AF_INET.0 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut buf_len,
            )
        };
        if rc2 != ERROR_SUCCESS.0 {
            fill_live_wifi_wlan(&mut out);
            return out;
        }
    } else if rc != ERROR_SUCCESS.0 {
        fill_live_wifi_wlan(&mut out);
        return out;
    }

    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    let mut fallback_ip = String::new();
    // SAFETY: Traverses `Next` pointers strictly within the populated `GetAdaptersAddresses` buffer.
    unsafe {
        while !cur.is_null() {
            let ad = &*cur;
            if ad.OperStatus == IfOperStatusUp && ad.IfType != IF_TYPE_SOFTWARE_LOOPBACK {
                let friendly = pwstr_to_string(ad.FriendlyName);
                let desc = pwstr_to_string(ad.Description);
                let low = format!("{friendly} {desc}").to_ascii_lowercase();
                if let Some(vpn_name) = detect_vpn_provider(&low, ad.IfType) {
                    out.vpn_connected = true;
                    out.vpn_provider = vpn_name;
                }
                let mut ip_str = String::new();
                let mut ua = ad.FirstUnicastAddress;
                while !ua.is_null() {
                    if let Some(v4) = sockaddr_to_ipv4((*ua).Address.lpSockaddr) {
                        if !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified() {
                            ip_str = v4.to_string();
                            break;
                        }
                    }
                    ua = (*ua).Next;
                }
                if !ip_str.is_empty() && fallback_ip.is_empty() {
                    fallback_ip = ip_str.clone();
                }
                let has_gw = !ad.FirstGatewayAddress.is_null();
                if !ip_str.is_empty() && (has_gw || out.local_ip.is_empty()) {
                    let is_wifi = ad.IfType == IF_TYPE_IEEE80211;
                    let is_vpn_if = detect_vpn_provider(&low, ad.IfType).is_some();
                    if !is_vpn_if || out.local_ip.is_empty() {
                        out.local_ip = ip_str;
                        if is_wifi {
                            out.interface_label = "Wi-Fi".into();
                        } else if !is_vpn_if {
                            out.interface_label = format_link_speed(ad.TransmitLinkSpeed);
                        }
                    }
                    if out.dns_server.is_empty() {
                        let mut dns = ad.FirstDnsServerAddress;
                        while !dns.is_null() {
                            if let Some(v4) = sockaddr_to_ipv4((*dns).Address.lpSockaddr) {
                                if !v4.is_unspecified() {
                                    out.dns_server = v4.to_string();
                                    break;
                                }
                            }
                            dns = (*dns).Next;
                        }
                    }
                }
            }
            cur = ad.Next;
        }
    }
    if out.local_ip.is_empty() {
        out.local_ip = fallback_ip;
    }
    fill_live_wifi_wlan(&mut out);
    out
}

fn fill_live_wifi_wlan(out: &mut LiveNetworkInfo) {
    let mut neg_ver = 0u32;
    let mut raw_client = HANDLE::default();
    // SAFETY: Opens a standard-user WLAN client handle wrapped in `WlanHandleGuard`.
    let st = unsafe { WlanOpenHandle(2, None, &mut neg_ver, &mut raw_client) };
    if st != ERROR_SUCCESS.0 || raw_client.is_invalid() {
        return;
    }
    let _client = WlanHandleGuard(raw_client);

    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    // SAFETY: Enumerates WLAN interfaces; `list_ptr` is freed by `WlanMemGuard`.
    if unsafe { WlanEnumInterfaces(raw_client, None, &mut list_ptr) } != ERROR_SUCCESS.0
        || list_ptr.is_null()
    {
        return;
    }
    let _list_guard = WlanMemGuard(list_ptr.cast());
    // SAFETY: `list_ptr` is non-null and initialized by `WlanEnumInterfaces`.
    let count = unsafe { (*list_ptr).dwNumberOfItems } as usize;
    // SAFETY: `list_ptr` is non-null and initialized by `WlanEnumInterfaces` with `count` entries.
    let infos =
        unsafe { std::slice::from_raw_parts((*list_ptr).InterfaceInfo.as_ptr(), count.min(16)) };
    for info in infos {
        let mut data_sz = 0u32;
        let mut data_ptr: *mut c_void = std::ptr::null_mut();
        // SAFETY: Queries current connection attributes for the valid interface GUID.
        let qst = unsafe {
            WlanQueryInterface(
                raw_client,
                &info.InterfaceGuid,
                wlan_intf_opcode_current_connection,
                None,
                &mut data_sz,
                &mut data_ptr,
                None,
            )
        };
        if qst != ERROR_SUCCESS.0 || data_ptr.is_null() {
            continue;
        }
        let _data_guard = WlanMemGuard(data_ptr);
        if (data_sz as usize) < std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
            continue;
        }
        // SAFETY: `data_sz` verifies the buffer covers `WLAN_CONNECTION_ATTRIBUTES`.
        let attrs = unsafe { &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES) };
        if attrs.isState.0 == 1 {
            let ssid = &attrs.wlanAssociationAttributes.dot11Ssid;
            let len = (ssid.uSSIDLength as usize).min(ssid.ucSSID.len());
            let ssid_str = String::from_utf8_lossy(&ssid.ucSSID[..len])
                .trim()
                .to_string();
            let phy_id = attrs.wlanAssociationAttributes.dot11PhyType.0;
            let band = match phy_id {
                4 | 6 | 7 => "2.4 GHz",
                5 | 8 | 10 => "5 GHz",
                _ => "Wi-Fi",
            };
            out.wifi_connected = true;
            out.wifi_ssid = if ssid_str.is_empty() {
                "Wi-Fi".into()
            } else {
                ssid_str
            };
            out.wifi_signal_percent =
                attrs.wlanAssociationAttributes.wlanSignalQuality.min(100) as u8;
            out.wifi_band = band.into();
            break;
        }
    }
}

fn format_link_speed(bps: u64) -> String {
    if bps >= 1_000_000_000 {
        let gbps = bps as f64 / 1_000_000_000.0;
        if (gbps - gbps.round()).abs() < 0.1 {
            format!("Ethernet · {:.0} Gbps", gbps.round())
        } else {
            format!("Ethernet · {gbps:.1} Gbps")
        }
    } else if bps >= 1_000_000 {
        format!("Ethernet · {} Mbps", bps / 1_000_000)
    } else {
        "Ethernet".into()
    }
}

fn detect_vpn_provider(lower_desc: &str, if_type: u32) -> Option<String> {
    const KNOWN: &[(&str, &str)] = &[
        ("tailscale", "Tailscale"),
        ("wireguard", "WireGuard"),
        ("wintun", "WireGuard"),
        ("nordlynx", "NordVPN"),
        ("proton", "Proton VPN"),
        ("mullvad", "Mullvad"),
        ("cloudflare warp", "Cloudflare WARP"),
        ("openvpn", "OpenVPN"),
        ("tap-windows", "OpenVPN"),
        ("anyconnect", "Cisco AnyConnect"),
        ("fortinet", "FortiClient"),
        ("fortissl", "FortiClient"),
    ];
    for &(needle, label) in KNOWN {
        if lower_desc.contains(needle) {
            return Some(label.into());
        }
    }
    (if_type == IF_TYPE_PPP).then(|| "VPN".into())
}

unsafe fn pwstr_to_string(ptr: windows::core::PWSTR) -> String {
    if ptr.0.is_null() {
        return String::new();
    }
    // SAFETY: Caller passes a valid NUL-terminated UTF-16 string from `GetAdaptersAddresses`.
    unsafe { ptr.to_string().unwrap_or_default() }
}

unsafe fn sockaddr_to_ipv4(
    sockaddr: *const windows::Win32::Networking::WinSock::SOCKADDR,
) -> Option<Ipv4Addr> {
    if sockaddr.is_null() {
        return None;
    }
    // SAFETY: Checks `sa_family == AF_INET` before reading `SOCKADDR_IN::sin_addr`.
    unsafe {
        if (*sockaddr).sa_family != AF_INET {
            return None;
        }
        let sin = &*(sockaddr as *const SOCKADDR_IN);
        let bytes = sin.sin_addr.S_un.S_addr.to_ne_bytes();
        Some(Ipv4Addr::from(bytes))
    }
}

/// Measures a real TCP handshake RTT in milliseconds (returns `None` if offline/unreachable).
pub fn probe_tcp_latency_ms(host: &str, port: u16) -> Option<u32> {
    let ip: Ipv4Addr = host.trim().parse().ok()?;
    let addr = SocketAddr::from((ip, port));
    let t0 = Instant::now();
    TcpStream::connect_timeout(&addr, Duration::from_millis(700)).ok()?;
    Some(t0.elapsed().as_millis().min(9_999) as u32)
}

/// Lists up to `max` active TCP listening localhost ports and owning process names.
pub fn query_listening_local_ports(max: usize) -> Vec<(u16, String)> {
    if max == 0 {
        return Vec::new();
    }
    let mut size = 0u32;
    // SAFETY: First call queries required table byte length.
    unsafe {
        let _ = GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        );
    }
    if size == 0 || size > 2 * 1024 * 1024 {
        return Vec::new();
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` is sized to the exact byte length returned by `GetExtendedTcpTable`.
    let st = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if st != ERROR_SUCCESS.0 {
        return Vec::new();
    }
    let pid_names = snapshot_pid_names();
    let table = buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
    // SAFETY: `table` points into `buf` and `dwNumEntries` is validated against `buf.len()`.
    let rows = unsafe {
        let n = (*table).dwNumEntries as usize;
        let max_fit = (buf.len().saturating_sub(4))
            / std::mem::size_of::<windows::Win32::NetworkManagement::IpHelper::MIB_TCPROW_OWNER_PID>(
            );
        std::slice::from_raw_parts((*table).table.as_ptr(), n.min(max_fit))
    };
    let mut out = Vec::new();
    for r in rows {
        let port = u16::from_be((r.dwLocalPort & 0xFFFF) as u16);
        let addr = Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes());
        if port == 0 || (!addr.is_loopback() && !addr.is_unspecified()) {
            continue;
        }
        if out.iter().any(|(p, _)| *p == port) {
            continue;
        }
        let pname = pid_names
            .get(&r.dwOwningPid)
            .cloned()
            .unwrap_or_else(|| format!("pid:{}", r.dwOwningPid));
        out.push((port, pname));
    }
    out.sort_by_key(|(p, _)| *p);
    out.truncate(max);
    out
}

fn snapshot_pid_names() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    // SAFETY: Creates Toolhelp32 process snapshot wrapped in `OwnedSnap`.
    unsafe {
        let Ok(raw) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return map;
        };
        let snap = OwnedSnap(raw);
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap.0, &mut pe).is_ok() {
            loop {
                let nul = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..nul]);
                let stem = name
                    .strip_suffix(".exe")
                    .or_else(|| name.strip_suffix(".EXE"))
                    .unwrap_or(&name);
                map.insert(pe.th32ProcessID, stem.to_string());
                if Process32NextW(snap.0, &mut pe).is_err() {
                    break;
                }
            }
        }
    }
    map
}

/// Reads the active Windows desktop wallpaper filename stem from `HKCU\Control Panel\Desktop\WallPaper`.
pub fn query_wallpaper_name() -> String {
    let mut raw_key = HKEY::default();
    // SAFETY: Opens HKCU Desktop key read-only and wraps it immediately in `OwnedHkey`.
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Control Panel\Desktop"),
            0,
            KEY_READ,
            &mut raw_key,
        )
    }
    .is_err()
    {
        return "Masaüstü".into();
    }
    let key = OwnedHkey(raw_key);
    let mut buf = [0u16; 520];
    let mut byte_len = (buf.len() * 2) as u32;
    // SAFETY: `buf` is a writable 520-`u16` stack buffer matching `byte_len`.
    let ok = unsafe {
        RegQueryValueExW(
            key.0,
            w!("WallPaper"),
            None,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut byte_len),
        )
    }
    .is_ok();
    if !ok {
        return "Masaüstü".into();
    }
    let units = ((byte_len as usize) / 2).min(buf.len());
    let nul = buf[..units].iter().position(|&c| c == 0).unwrap_or(units);
    let path_str = String::from_utf16_lossy(&buf[..nul]);
    Path::new(path_str.trim())
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Masaüstü")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_win32_sensor_probes_execute_safely_without_panicking() {
        let _ = query_lock_key_states();
        let gpu = query_primary_gpu_dxgi();
        let _ = gpu.vram_total_gb;
        let mut perf = LivePerfSampler::new();
        let _ = perf.sample();
        let net = query_live_network_info();
        assert!(!net.local_ip.contains("192.168.1.42") || net.wifi_ssid != "Aurora-5G");
        let _ = query_listening_local_ports(8);
        assert!(!query_wallpaper_name().is_empty());
        assert_eq!(format_link_speed(1_000_000_000), "Ethernet · 1 Gbps");
        assert_eq!(format_link_speed(100_000_000), "Ethernet · 100 Mbps");
        assert_eq!(
            detect_vpn_provider("tailscale tunnel", 0),
            Some("Tailscale".into())
        );
        assert_eq!(detect_vpn_provider("intel wi-fi 6e", 0), None);
    }
}
