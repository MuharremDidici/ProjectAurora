use std::collections::{HashMap, HashSet};

use aurora_core::BluetoothBatteryDevice;
use windows::core::{w, GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
    CM_Locate_DevNodeW, CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT,
    CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_ContainerId, DEVPKEY_Device_FriendlyName, DEVPKEY_NAME, DEVPROPKEY, DEVPROPTYPE,
};

// Standard Windows 10/11 Bluetooth Hands-Free / BLE Battery Property Key
const DEVPKEY_BLUETOOTH_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
    pid: 2,
};

// Standard Windows 10/11 PnP Live Connection Status Key (`DEVPKEY_Device_IsConnected`)
const DEVPKEY_DEVICE_IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29),
    pid: 15,
};

// Base computer container GUID `{00000000-0000-0000-FFFF-FFFFFFFFFFFF}` — never a real BT device!
const BASE_COMPUTER_CONTAINER: [u8; 16] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];
const ZERO_CONTAINER: [u8; 16] = [0u8; 16];

const BT_BATTERY_ENUMERATORS: &[PCWSTR] = &[
    w!("BTHENUM"),
    w!("BTHHFENUM"),
    w!("BTHLE"),
    w!("BTHLEDevice"),
];

const BT_CONTAINER_ENUMERATORS: &[PCWSTR] = &[
    w!("BTHENUM"),
    w!("BTHHFENUM"),
    w!("BTHLE"),
    w!("BTHLEDevice"),
    w!("BTH"),
];

struct BtContainerAgg {
    primary_id: String,
    best_name: String,
    best_raw_name: String,
    name_priority: u8,
    is_connected: bool,
    battery: Option<u8>,
}

/// Skips non-battery BLE GATT child service devnodes — notably `0x1812` (BLE HID mouse/keyboard),
/// `0x1800` (Generic Access), `0x1801` (Generic Attribute), and `0x180A` (Device Information) —
/// so periodic battery scans never open/probe active BLE HID mouse devnodes unnecessarily.
/// Primary `BTHLE\DEV_*` and GATT Battery Service `0x180F` devnodes are always preserved.
pub fn should_skip_bt_devnode_id(dev_id: &str) -> bool {
    let upper = dev_id.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix("BTHLEDEVICE\\") {
        return rest.starts_with("{00001800-")
            || rest.starts_with("{00001801-")
            || rest.starts_with("{0000180A-")
            || rest.starts_with("{00001812-");
    }
    false
}

/// Enumerates ONLY present PnP devnodes under the specified Bluetooth enumerators via
/// `CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT`, avoiding a full-system
/// PnP device tree scan across unrelated USB/PCI/ACPI/HID devnodes.
unsafe fn for_each_present_bt_devnode<F>(enumerators: &[PCWSTR], mut f: F)
where
    F: FnMut(&str, &str, u32),
{
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    for &enum_name in enumerators {
        let mut len = 0u32;
        // SAFETY: `enum_name` is a static NUL-terminated UTF-16 enumerator name; `len` is a valid
        // stack mutable `u32` out-parameter for `CM_Get_Device_ID_List_SizeW`.
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, enum_name, flags) } != CR_SUCCESS
            || len == 0
        {
            continue;
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` is allocated to `len` UTF-16 code units as reported by
        // `CM_Get_Device_ID_List_SizeW` for the same `enum_name` and `flags`.
        if unsafe { CM_Get_Device_ID_ListW(enum_name, &mut buf, flags) } != CR_SUCCESS {
            continue;
        }
        for slice in buf.split(|&c| c == 0) {
            if slice.is_empty() {
                continue;
            }
            let dev_id = String::from_utf16_lossy(slice);
            let upper = dev_id.to_ascii_uppercase();
            if should_skip_bt_devnode_id(&upper) {
                continue;
            }
            let mut wide_id: Vec<u16> = slice.to_vec();
            wide_id.push(0);
            let mut devinst = 0u32;
            // SAFETY: `wide_id` is NUL-terminated UTF-16 and `devinst` is a stack `u32` out-param.
            if unsafe {
                CM_Locate_DevNodeW(
                    &mut devinst,
                    PCWSTR(wide_id.as_ptr()),
                    CM_LOCATE_DEVNODE_NORMAL,
                )
            } == CR_SUCCESS
            {
                f(&dev_id, &upper, devinst);
            }
        }
    }
}

/// Collects all `DEVPKEY_Device_ContainerId` GUIDs belonging to present Bluetooth PnP devnodes
/// (`BTHENUM\`, `BTHHFENUM\`, `BTHLE`, `BTHLEDevice\`, `BTH\`). Used by CoreAudio to reliably
/// detect Windows 10/11 unified Bluetooth headset endpoints even when `"Hands-Free"` is omitted
/// from the friendly name.
pub fn collect_bluetooth_container_ids() -> HashSet<[u8; 16]> {
    let mut ids = HashSet::new();
    // SAFETY: `BT_CONTAINER_ENUMERATORS` contains static NUL-terminated UTF-16 strings; each
    // `devinst` yielded by `for_each_present_bt_devnode` is a valid PnP devnode handle.
    unsafe {
        for_each_present_bt_devnode(BT_CONTAINER_ENUMERATORS, |_, _, devinst| {
            if let Some(cid) = read_devnode_guid(devinst, &DEVPKEY_Device_ContainerId) {
                if cid != ZERO_CONTAINER && cid != BASE_COMPUTER_CONTAINER {
                    ids.insert(cid);
                }
            }
        });
    }
    ids
}

/// Parses a standard GUID string (`{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` or without braces)
/// into the exact 16-byte little-endian Windows `GUID` layout returned by `CM_Get_DevNode_PropertyW`.
pub fn parse_guid_bytes(raw: &str) -> Option<[u8; 16]> {
    let trimmed = raw.trim().trim_start_matches('{').trim_end_matches('}');
    if !trimmed.is_ascii() {
        return None;
    }
    let mut parts = trimmed.split('-');
    let d1 = u32::from_str_radix(parts.next()?, 16).ok()?;
    let d2 = u16::from_str_radix(parts.next()?, 16).ok()?;
    let d3 = u16::from_str_radix(parts.next()?, 16).ok()?;
    let d4a = parts.next()?;
    let d4b = parts.next()?;
    if parts.next().is_some()
        || d4a.len() != 4
        || d4b.len() != 12
        || !d4a.bytes().all(|b| b.is_ascii_hexdigit())
        || !d4b.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&d1.to_le_bytes());
    out[4..6].copy_from_slice(&d2.to_le_bytes());
    out[6..8].copy_from_slice(&d3.to_le_bytes());
    let tail = format!("{d4a}{d4b}");
    for i in 0..8 {
        out[8 + i] = u8::from_str_radix(&tail[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Zero-PowerShell, enumerator-scoped `cfgmgr32.dll` PnP Bluetooth Live Device & Battery scanner.
/// Groups `BTHENUM` / `BTHHFENUM` / `BTHLE` / `BTHLEDevice` (excluding BLE HID & generic GATT
/// service child devnodes) by `DEVPKEY_Device_ContainerId`, filters strictly to **currently
/// connected (`DEVPKEY_Device_IsConnected == true`)** devices so previously paired / offline
/// devices with stale cached battery levels are NEVER shown!
pub fn query_bluetooth_batteries() -> Vec<BluetoothBatteryDevice> {
    let mut containers: HashMap<[u8; 16], BtContainerAgg> = HashMap::new();

    // SAFETY: `BT_BATTERY_ENUMERATORS` contains static NUL-terminated UTF-16 enumerator names;
    // every `devinst` passed to the callback is a valid present PnP devnode handle.
    unsafe {
        for_each_present_bt_devnode(BT_BATTERY_ENUMERATORS, |dev_id, upper, devinst| {
            let Some(cid) = read_devnode_guid(devinst, &DEVPKEY_Device_ContainerId) else {
                return;
            };
            if cid == ZERO_CONTAINER || cid == BASE_COMPUTER_CONTAINER {
                return;
            }

            let is_primary_dev =
                upper.starts_with("BTHENUM\\DEV_") || upper.starts_with("BTHLE\\DEV_");
            let is_connected = read_devnode_bool(devinst, &DEVPKEY_DEVICE_IS_CONNECTED);
            let batt = read_devnode_u8(devinst, &DEVPKEY_BLUETOOTH_BATTERY).filter(|&v| v <= 100);
            let need_name = containers.get(&cid).is_none_or(|e| e.name_priority < 3);

            let entry = containers.entry(cid).or_insert_with(|| BtContainerAgg {
                primary_id: dev_id.to_string(),
                best_name: String::new(),
                best_raw_name: String::new(),
                name_priority: 0,
                is_connected: false,
                battery: None,
            });

            if is_connected {
                entry.is_connected = true;
            }
            if let Some(b) = batt {
                // Prefer primary device battery if present, otherwise take any valid battery in this connected container
                if entry.battery.is_none() || is_primary_dev {
                    entry.battery = Some(b);
                }
            }
            if need_name {
                let raw_name = read_devnode_string(devinst, &DEVPKEY_Device_FriendlyName)
                    .or_else(|| read_devnode_string(devinst, &DEVPKEY_NAME))
                    .unwrap_or_default();
                let clean = clean_bt_name(&raw_name);
                let prio = name_priority(&clean, is_primary_dev, upper);
                if prio > entry.name_priority && !clean.is_empty() {
                    entry.name_priority = prio;
                    entry.best_name = clean;
                    entry.best_raw_name = raw_name;
                    entry.primary_id = dev_id.to_string();
                }
            }
        });
    }

    let mut results = Vec::new();

    for agg in containers.into_values() {
        // STRICT LIVE FILTER: Never show previously paired / turned-off / disconnected devices!
        if !agg.is_connected || agg.best_name.is_empty() {
            continue;
        }
        let category = classify_bt_category(&agg.best_raw_name);
        let (has_battery, battery_percent) = match agg.battery {
            Some(pct) => (true, pct),
            None => (false, 0),
        };
        results.push(BluetoothBatteryDevice {
            id: agg.primary_id,
            name: truncate_label(&agg.best_name, 22),
            battery_percent,
            category: category.into(),
            is_low: has_battery && battery_percent <= 15,
            has_battery,
            is_connected: true,
        });
    }

    // Connected devices reporting real battery come first (lowest battery first for low-battery awareness),
    // followed by connected devices without a battery sensor sorted alphabetically.
    results.sort_by(|a, b| {
        b.has_battery
            .cmp(&a.has_battery)
            .then_with(|| a.battery_percent.cmp(&b.battery_percent))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });
    results
}

fn name_priority(clean: &str, is_primary_dev: bool, upper_id: &str) -> u8 {
    if clean.is_empty() {
        return 0;
    }
    let low = clean.to_ascii_lowercase();
    if [
        "genel erişim",
        "genel öznitelik",
        "aygıt bilgileri",
        "generic access",
        "generic attribute",
        "device information",
        "standart seri",
        "standard serial",
        "gatt uyumlu",
        "gatt compliant",
        "avrcp transport",
        "bluetooth le genel",
    ]
    .iter()
    .any(|bad| low.contains(bad))
    {
        return 0;
    }
    if is_primary_dev {
        3
    } else if upper_id.starts_with("BTHENUM\\{") {
        2
    } else {
        1
    }
}

unsafe fn read_devnode_guid(devinst: u32, key: &DEVPROPKEY) -> Option<[u8; 16]> {
    let mut prop_type = DEVPROPTYPE(0);
    let mut buf = [0u8; 16];
    let mut sz = buf.len() as u32;
    // SAFETY: `buf` is a 16-byte stack buffer matching `sz` and `key`/`prop_type` are valid refs.
    if unsafe {
        CM_Get_DevNode_PropertyW(
            devinst,
            key,
            &mut prop_type,
            Some(buf.as_mut_ptr()),
            &mut sz,
            0,
        )
    } == CR_SUCCESS
        && sz == 16
    {
        Some(buf)
    } else {
        None
    }
}

unsafe fn read_devnode_bool(devinst: u32, key: &DEVPROPKEY) -> bool {
    let mut prop_type = DEVPROPTYPE(0);
    let mut buf = [0u8; 4];
    let mut sz = buf.len() as u32;
    // SAFETY: `buf` is a 4-byte stack buffer matching `sz` and `key`/`prop_type` are valid refs.
    let rc = unsafe {
        CM_Get_DevNode_PropertyW(
            devinst,
            key,
            &mut prop_type,
            Some(buf.as_mut_ptr()),
            &mut sz,
            0,
        )
    };
    rc == CR_SUCCESS && sz >= 1 && buf[0] != 0
}

unsafe fn read_devnode_u8(devinst: u32, key: &DEVPROPKEY) -> Option<u8> {
    let mut prop_type = DEVPROPTYPE(0);
    let mut buf = [0u8; 4];
    let mut sz = buf.len() as u32;
    // SAFETY: `buf` is a 4-byte stack buffer matching `sz` and `key`/`prop_type` are valid refs.
    if unsafe {
        CM_Get_DevNode_PropertyW(
            devinst,
            key,
            &mut prop_type,
            Some(buf.as_mut_ptr()),
            &mut sz,
            0,
        )
    } == CR_SUCCESS
        && sz >= 1
    {
        Some(buf[0])
    } else {
        None
    }
}

unsafe fn read_devnode_string(devinst: u32, key: &DEVPROPKEY) -> Option<String> {
    let mut prop_type = DEVPROPTYPE(0);
    let mut buf = [0u16; 256];
    let mut sz = (buf.len() * 2) as u32;
    // SAFETY: `buf` holds 512 bytes matching `sz`; `CM_Get_DevNode_PropertyW` writes at most `sz`
    // bytes of UTF-16 data into `buf`.
    if unsafe {
        CM_Get_DevNode_PropertyW(
            devinst,
            key,
            &mut prop_type,
            Some(buf.as_mut_ptr() as *mut u8),
            &mut sz,
            0,
        )
    } == CR_SUCCESS
        && sz >= 2
    {
        let chars = (sz as usize / 2).min(buf.len());
        let n = buf[..chars].iter().position(|&c| c == 0).unwrap_or(chars);
        let s = String::from_utf16_lossy(&buf[..n]).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

pub fn classify_bt_category(raw: &str) -> &'static str {
    let s = raw.to_ascii_lowercase();
    if [
        "mouse",
        "fare",
        "pebble",
        "mx master",
        "mx anywhere",
        "deathadder",
        "viper",
        "g pro",
        "g305",
        "basilisk",
        "ergo",
        "lift",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "mouse"
    } else if [
        "keyboard",
        "klavye",
        "keychron",
        "k380",
        "mx keys",
        "nuphy",
        "anne pro",
        "magic key",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "keyboard"
    } else if [
        "controller",
        "xbox",
        "dualsense",
        "dualshock",
        "gamepad",
        "joy-con",
        "8bitdo",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "gamepad"
    } else if [
        "headset",
        "headphone",
        "kulak",
        "airpods",
        "buds",
        "pods",
        "beats",
        "wh-1000",
        "wf-1000",
        "g435",
        "g733",
        "cloud",
        "arctis",
        "jbl",
        "sony",
        "bose",
        "sennheiser",
        "hands-free",
        "audio",
        "speaker",
        "hoparlör",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "headset"
    } else {
        "device"
    }
}

fn clean_bt_name(raw: &str) -> String {
    raw.replace("Hands-Free AG Audio", "")
        .replace("Hands-Free AG", "")
        .replace("Hands-Free", "")
        .replace("Avrcp Transport", "")
        .replace("Stereo", "")
        .trim()
        .trim_end_matches(['-', '(', ')'])
        .trim()
        .to_string()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        format!(
            "{}…",
            s.chars()
                .take(max_chars.saturating_sub(1))
                .collect::<String>()
        )
    } else {
        s.to_string()
    }
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn parse_guid_bytes_matches_windows_little_endian_guid_layout() {
        let g = parse_guid_bytes("{104EA319-6EE2-4701-BD47-8DDBF425BBE5}").unwrap();
        let expected = GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5);
        // SAFETY: `GUID` is a `#[repr(C)]` 16-byte POD struct with no padding; transmuting to
        // `[u8; 16]` inspects its exact in-memory Windows GUID byte layout.
        let expected_bytes: [u8; 16] = unsafe { std::mem::transmute(expected) };
        assert_eq!(g, expected_bytes);
        assert!(parse_guid_bytes("not-a-guid").is_none());
        assert!(parse_guid_bytes("{104EA319-6EE2-4701-BD47-8DDBF425BBÜŞ}").is_none());
    }

    #[test]
    fn live_bluetooth_scan_only_returns_connected_devices() {
        let devs = query_bluetooth_batteries();
        for d in &devs {
            assert!(d.is_connected, "Disconnected device leaked: {:?}", d);
            assert!(!d.name.is_empty());
            if d.has_battery {
                assert!(d.battery_percent <= 100);
            }
        }
    }

    #[test]
    fn skips_ble_hid_mouse_and_generic_gatt_service_devnodes() {
        assert!(!should_skip_bt_devnode_id(
            "BTHLE\\DEV_F3DB0D3464DB\\7&11AA79E&0&F3DB0D3464DB"
        ));
        assert!(!should_skip_bt_devnode_id(
            "BTHLEDEVICE\\{0000180F-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B021_REV&0007_F3DB0D3464DB\\8&14AFE3D4&0&001D"
        ));
        assert!(should_skip_bt_devnode_id(
            "BTHLEDEVICE\\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B021_REV&0007_F3DB0D3464DB\\8&14AFE3D4&0&0021"
        ));
        assert!(should_skip_bt_devnode_id(
            "bthledevice\\{00001800-0000-1000-8000-00805f9b34fb}_dev"
        ));
        assert!(should_skip_bt_devnode_id(
            "BTHLEDEVICE\\{00001801-0000-1000-8000-00805F9B34FB}_DEV"
        ));
        assert!(should_skip_bt_devnode_id(
            "BTHLEDEVICE\\{0000180A-0000-1000-8000-00805F9B34FB}_DEV"
        ));
        assert!(!should_skip_bt_devnode_id(
            "BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_VID&000107E3_PID&2002\\7&23CAD901&0&405899596650_C00000000"
        ));
    }

    #[test]
    fn parses_bt_category_and_name_priority_cleanly() {
        assert_eq!(classify_bt_category("Logitech Pebble"), "mouse");
        assert_eq!(classify_bt_category("MX Master 3S"), "mouse");
        assert_eq!(
            classify_bt_category("G435 Bluetooth Gaming Headset"),
            "headset"
        );
        assert_eq!(classify_bt_category("Keychron K3"), "keyboard");

        assert_eq!(
            name_priority("Genel Erişim Profili", false, "BTHLEDEVICE\\X"),
            0
        );
        assert_eq!(
            name_priority("G435 Avrcp Transport", false, "BTHENUM\\X"),
            0
        );
        assert_eq!(name_priority("Logitech Pebble", true, "BTHLE\\DEV_F3DB"), 3);
        assert_eq!(
            name_priority("G435 Headset", false, "BTHENUM\\{0000110B}"),
            2
        );
        assert_eq!(clean_bt_name("G435 Hands-Free AG Audio"), "G435");
    }

    #[test]
    fn collect_bluetooth_container_ids_excludes_base_and_zero_containers() {
        let cids = collect_bluetooth_container_ids();
        assert!(!cids.contains(&ZERO_CONTAINER));
        assert!(!cids.contains(&BASE_COMPUTER_CONTAINER));
    }
}
