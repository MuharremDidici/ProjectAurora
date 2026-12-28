use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aurora_core::BackgroundTrayApp;
use parking_lot::{Mutex, RwLock};
use windows::core::{w, GUID};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EnumWindows, GetMessageW, GetWindowThreadProcessId, IsWindow, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SendMessageTimeoutW, SendNotifyMessageW,
    SetWindowPos, TranslateMessage, HWND_TOPMOST, MSG, MSGFLT_ALLOW, SMTO_ABORTIFHUNG,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_COPYDATA, WM_DESTROY, WM_USER, WNDCLASSEXW,
    WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::appbar::find_explorer_tray_wnd;
use crate::privacy_and_metrics::extract_exe_stem;
use crate::shell_extras::encode_bgra_to_png_base64;
use crate::windows_catalog::{hicon_to_premultiplied_bgra, query_process_image};

const SHELLTRAYDATA_SIGNATURE: u32 = 0x3475_3423;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETFOCUS: u32 = 3;
const NIM_SETVERSION: u32 = 4;

const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;
const NIF_STATE: u32 = 0x0000_0008;
const NIF_GUID: u32 = 0x0000_0020;
const NIS_HIDDEN: u32 = 0x0000_0001;

const WM_PROXY_SHUTDOWN: u32 = WM_USER + 0x411;

/// Empirically verified on Windows 11 Build 26320 x64 (`cbData == 1484 = 8 + 956 + 520`):
/// - `0..4`:   `dwSignature` (`0x34753423`)
/// - `4..8`:   `dwMessage` (`NIM_ADD..=NIM_SETVERSION`)
/// - `8..12`:  `cbSize` (`956 = 0x03BC` for `NOTIFYICONDATA32W`)
/// - `12..16`: `hWnd` (32-bit zero-extended wire handle)
/// - `16..20`: `uID`
/// - `20..24`: `uFlags`
/// - `24..28`: `uCallbackMessage`
/// - `28..32`: `hIcon` (32-bit zero-extended wire handle)
/// - `32..288`: `szTip` (`[u16; 128]`)
/// - `288..292`: `dwState`
/// - `292..296`: `dwStateMask`
/// - `296..808`: `szInfo` (`[u16; 256]`)
/// - `808..812`: `uTimeoutOrVersion`
/// - `812..940`: `szInfoTitle` (`[u16; 64]`)
/// - `940..944`: `dwInfoFlags`
/// - `944..960`: `guidItem` (`GUID`, 16 bytes)
/// - `960..964`: `hBalloonIcon` (32-bit wire handle)
/// - `964..1484`: optional `szExePath` (`[u16; 260]`)
const MIN_SHELLTRAYDATA_BYTES: usize = 960;
const EXE_PATH_OFFSET: usize = 964;
const EXE_PATH_BYTES: usize = 520;

/// Live system tray icon captured directly via Aurora's invisible `Shell_TrayWnd` `WM_COPYDATA` proxy.
#[derive(Debug, Clone)]
pub struct LiveTrayIcon {
    pub hwnd: isize,
    pub uid: u32,
    pub callback_msg: u32,
    pub version: u32,
    pub guid: Option<GUID>,
    pub pid: u32,
    pub exe_path: String,
    pub exe_stem: String,
    pub tooltip: String,
    pub icon_b64: Option<String>,
    pub hidden: bool,
    pub last_updated: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedShellTrayData {
    nim_message: u32,
    hwnd: u32,
    uid: u32,
    flags: u32,
    callback_msg: u32,
    hicon: u32,
    tooltip: String,
    state: u32,
    state_mask: u32,
    version: u32,
    guid: Option<GUID>,
    raw_exe_path: String,
}

struct ProxyState {
    thread: Option<JoinHandle<()>>,
}

static PROXY_STATE: Mutex<ProxyState> = Mutex::new(ProxyState { thread: None });
static PROXY_HWND: AtomicIsize = AtomicIsize::new(0);
static PROXY_RUNNING: AtomicBool = AtomicBool::new(false);
static LIVE_ICONS: once_cell_map::LiveIconMap = once_cell_map::LiveIconMap::new();

mod once_cell_map {
    use super::*;
    use std::sync::OnceLock;

    pub struct LiveIconMap(OnceLock<RwLock<HashMap<(isize, u32), LiveTrayIcon>>>);

    impl LiveIconMap {
        pub const fn new() -> Self {
            Self(OnceLock::new())
        }

        pub fn get(&self) -> &RwLock<HashMap<(isize, u32), LiveTrayIcon>> {
            self.0.get_or_init(|| RwLock::new(HashMap::new()))
        }
    }
}

/// Formats a Win32 `GUID` as uppercase braced string `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
pub fn format_guid_braced(guid: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4[0],
        guid.data4[1],
        guid.data4[2],
        guid.data4[3],
        guid.data4[4],
        guid.data4[5],
        guid.data4[6],
        guid.data4[7],
    )
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let slice: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(slice))
}

fn read_guid_le(bytes: &[u8], off: usize) -> Option<GUID> {
    let b = bytes.get(off..off + 16)?;
    let data1 = u32::from_le_bytes(b[0..4].try_into().ok()?);
    let data2 = u16::from_le_bytes(b[4..6].try_into().ok()?);
    let data3 = u16::from_le_bytes(b[6..8].try_into().ok()?);
    let data4: [u8; 8] = b[8..16].try_into().ok()?;
    let g = GUID {
        data1,
        data2,
        data3,
        data4,
    };
    if g == GUID::zeroed() {
        None
    } else {
        Some(g)
    }
}

fn read_utf16z(bytes: &[u8], off: usize, max_bytes: usize) -> String {
    let end_limit = off.saturating_add(max_bytes).min(bytes.len());
    if off >= end_limit {
        return String::new();
    }
    let slice = &bytes[off..end_limit];
    let mut u16s = Vec::with_capacity(slice.len() / 2);
    for chunk in slice.as_chunks::<2>().0 {
        let code = u16::from_le_bytes(*chunk);
        if code == 0 {
            break;
        }
        u16s.push(code);
    }
    String::from_utf16_lossy(&u16s).trim().to_string()
}

fn parse_shell_tray_data(bytes: &[u8]) -> Option<ParsedShellTrayData> {
    if bytes.len() < MIN_SHELLTRAYDATA_BYTES {
        return None;
    }
    let sig = read_u32_le(bytes, 0)?;
    if sig != SHELLTRAYDATA_SIGNATURE {
        return None;
    }
    let nim_message = read_u32_le(bytes, 4)?;
    let cb_nid = read_u32_le(bytes, 8)?;
    if cb_nid < 952 {
        return None;
    }
    let hwnd = read_u32_le(bytes, 12)?;
    let uid = read_u32_le(bytes, 16)?;
    let flags = read_u32_le(bytes, 20)?;
    let callback_msg = read_u32_le(bytes, 24)?;
    let hicon = read_u32_le(bytes, 28)?;
    let tooltip = read_utf16z(bytes, 32, 256);
    let state = read_u32_le(bytes, 288).unwrap_or(0);
    let state_mask = read_u32_le(bytes, 292).unwrap_or(0);
    let version = read_u32_le(bytes, 808).unwrap_or(0);
    let guid = read_guid_le(bytes, 944);
    let raw_exe_path = if bytes.len() >= EXE_PATH_OFFSET + 2 {
        read_utf16z(bytes, EXE_PATH_OFFSET, EXE_PATH_BYTES)
    } else {
        String::new()
    };

    Some(ParsedShellTrayData {
        nim_message,
        hwnd,
        uid,
        flags,
        callback_msg,
        hicon,
        tooltip,
        state,
        state_mask,
        version,
        guid,
        raw_exe_path,
    })
}

fn convert_hicon_to_png_b64(hicon_u32: u32) -> Option<String> {
    if hicon_u32 == 0 {
        return None;
    }
    // SAFETY: `hicon_u32` is a non-zero kernel HICON handle carried in `NOTIFYICONDATA`;
    // `hicon_to_premultiplied_bgra` inspects it read-only without destroying caller ownership.
    unsafe {
        let hicon = windows::Win32::UI::WindowsAndMessaging::HICON(hicon_u32 as usize as *mut _);
        let (w, h, bgra) = hicon_to_premultiplied_bgra(hicon)?;
        encode_bgra_to_png_base64(w, h, &bgra, true)
    }
}

fn handle_shell_tray_data(parsed: ParsedShellTrayData) {
    let hwnd_isize = parsed.hwnd as usize as isize;
    let hwnd = HWND(hwnd_isize as *mut _);

    if parsed.nim_message == NIM_DELETE {
        let mut map = LIVE_ICONS.get().write();
        if hwnd_isize != 0 {
            map.remove(&(hwnd_isize, parsed.uid));
        }
        if let Some(g) = parsed.guid {
            map.retain(|_, v| v.guid != Some(g));
        }
        return;
    }

    if parsed.nim_message == NIM_SETFOCUS {
        return;
    }

    if hwnd_isize == 0 {
        if let Some(g) = parsed.guid {
            let mut map = LIVE_ICONS.get().write();
            if let Some(entry) = map.values_mut().find(|v| v.guid == Some(g)) {
                if parsed.nim_message == NIM_SETVERSION {
                    entry.version = parsed.version;
                    entry.last_updated = Instant::now();
                }
            }
        }
        return;
    }

    let mut pid = 0u32;
    // SAFETY: `pid` is a valid stack out-parameter; `GetWindowThreadProcessId` leaves it 0 if
    // `hwnd` is no longer a valid window.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return;
    }

    let should_convert_icon = parsed.hicon != 0
        && (parsed.nim_message == NIM_ADD
            || (parsed.flags & NIF_ICON) != 0
            || LIVE_ICONS
                .get()
                .read()
                .get(&(hwnd_isize, parsed.uid))
                .is_none_or(|e| e.icon_b64.is_none()));
    let new_icon_b64 = if should_convert_icon {
        convert_hicon_to_png_b64(parsed.hicon)
    } else {
        None
    };

    let (live_stem, live_path) = query_process_image(pid);
    let resolved_path = if !live_path.is_empty() {
        live_path
    } else if !parsed.raw_exe_path.is_empty() && !parsed.raw_exe_path.starts_with('{') {
        parsed.raw_exe_path.clone()
    } else {
        String::new()
    };
    let exe_stem = if !live_stem.is_empty() {
        live_stem.to_ascii_lowercase()
    } else {
        extract_exe_stem(&resolved_path).to_ascii_lowercase()
    };

    let now = Instant::now();
    let mut map = LIVE_ICONS.get().write();

    // If NIF_GUID matches an existing entry registered under a recycled HWND/UID, migrate it cleanly.
    if (parsed.flags & NIF_GUID) != 0 {
        if let Some(g) = parsed.guid {
            let key = (hwnd_isize, parsed.uid);
            if !map.contains_key(&key) {
                if let Some(old_key) = map
                    .iter()
                    .find_map(|(&k, v)| (v.guid == Some(g)).then_some(k))
                {
                    if let Some(mut migrated) = map.remove(&old_key) {
                        migrated.hwnd = hwnd_isize;
                        migrated.uid = parsed.uid;
                        migrated.pid = pid;
                        map.insert(key, migrated);
                    }
                }
            }
        }
    }

    let entry = map
        .entry((hwnd_isize, parsed.uid))
        .or_insert_with(|| LiveTrayIcon {
            hwnd: hwnd_isize,
            uid: parsed.uid,
            callback_msg: 0,
            version: 0,
            guid: parsed.guid,
            pid,
            exe_path: resolved_path.clone(),
            exe_stem: exe_stem.clone(),
            tooltip: String::new(),
            icon_b64: None,
            hidden: false,
            last_updated: now,
        });

    entry.pid = pid;
    entry.last_updated = now;
    if !resolved_path.is_empty() {
        entry.exe_path = resolved_path;
    }
    if !exe_stem.is_empty() {
        entry.exe_stem = exe_stem;
    }

    if parsed.nim_message == NIM_SETVERSION {
        entry.version = parsed.version;
        return;
    }

    if parsed.callback_msg != 0
        && (parsed.nim_message == NIM_ADD
            || (parsed.flags & NIF_MESSAGE) != 0
            || entry.callback_msg == 0)
    {
        entry.callback_msg = parsed.callback_msg;
    }
    if (!parsed.tooltip.is_empty() && (parsed.nim_message == NIM_ADD || entry.tooltip.is_empty()))
        || (parsed.nim_message == NIM_MODIFY && (parsed.flags & NIF_TIP) != 0)
        || (parsed.nim_message == NIM_ADD && (parsed.flags & NIF_TIP) != 0)
    {
        entry.tooltip = parsed.tooltip;
    }
    if new_icon_b64.is_some() {
        entry.icon_b64 = new_icon_b64;
    }
    if (parsed.flags & NIF_GUID) != 0 || (entry.guid.is_none() && parsed.guid.is_some()) {
        entry.guid = parsed.guid;
    }
    if (parsed.flags & NIF_STATE) != 0 && (parsed.state_mask & NIS_HIDDEN) != 0 {
        entry.hidden = (parsed.state & NIS_HIDDEN) != 0;
    }
}

fn collect_explorer_pids() -> HashSet<u32> {
    let mut set = HashSet::new();
    // SAFETY: Creates a Toolhelp32 snapshot, initializes `pe.dwSize` to exact struct size,
    // enumerates processes, and closes `snap` before returning.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return set;
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let n = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let exe = String::from_utf16_lossy(&pe.szExeFile[..n]);
                if exe.eq_ignore_ascii_case("explorer.exe") {
                    set.insert(pe.th32ProcessID);
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    set
}

struct BroadcastCtx {
    tb_msg: u32,
    self_pid: u32,
    explorer_pids: HashSet<u32>,
}

unsafe extern "system" fn broadcast_taskbar_created_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to stack-owned `BroadcastCtx` in `broadcast_taskbar_created` for
    // the synchronous duration of `EnumWindows`.
    let ctx = unsafe { &*(lparam.0 as *const BroadcastCtx) };
    let mut pid = 0u32;
    // SAFETY: `hwnd` is supplied by `EnumWindows` and `pid` is a stack `u32` out-parameter.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != 0 && pid != ctx.self_pid && !ctx.explorer_pids.contains(&pid) {
        // SAFETY: `SendNotifyMessageW` delivers the registered `TaskbarCreated` message asynchronously.
        let _ = unsafe { SendNotifyMessageW(hwnd, ctx.tb_msg, WPARAM(0), LPARAM(0)) };
    }
    BOOL(1)
}

/// Broadcasts `TaskbarCreated` to all non-Aurora, non-Explorer top-level windows so running
/// tray applications re-register their `NOTIFYICONDATA` directly with Aurora's invisible proxy.
pub fn broadcast_taskbar_created() {
    // SAFETY: Static NUL-terminated UTF-16 window message name.
    let tb_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if tb_msg == 0 {
        return;
    }
    let ctx = BroadcastCtx {
        tb_msg,
        self_pid: std::process::id(),
        explorer_pids: collect_explorer_pids(),
    };
    // SAFETY: `ctx` lives on the stack across the synchronous `EnumWindows` callback.
    unsafe {
        let _ = EnumWindows(
            Some(broadcast_taskbar_created_proc),
            LPARAM(&ctx as *const _ as isize),
        );
    }
}

/// Re-asserts Aurora's invisible `Shell_TrayWnd` proxy at the top of the Z-order without
/// showing it or activating it, so `shell32.dll`'s `FindWindowW("Shell_TrayWnd", NULL)`
/// continues routing tray registrations through Aurora after Explorer restarts.
pub fn ensure_tray_proxy_topmost() {
    let raw = PROXY_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return;
    }
    // SAFETY: Validates `hwnd` with `IsWindow` before adjusting its non-activating topmost Z-order.
    unsafe {
        let hwnd = HWND(raw as *mut _);
        if IsWindow(hwnd).as_bool() {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

unsafe fn forward_to_explorer(
    self_hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Locates Explorer's `Shell_TrayWnd` handle cleanly without mutating it.
    let explorer = unsafe { find_explorer_tray_wnd() };
    if explorer.0.is_null() || explorer == self_hwnd {
        return LRESULT(0);
    }
    let timeout_ms = if msg == WM_COPYDATA { 500 } else { 200 };
    let mut res = 0usize;
    // SAFETY: Forwards the Win32 message synchronously with `SMTO_ABORTIFHUNG` and a stack `res` out-param.
    let ok = unsafe {
        SendMessageTimeoutW(
            explorer,
            msg,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            timeout_ms,
            Some(&mut res),
        )
    };
    if ok.0 != 0 {
        LRESULT(res as isize)
    } else {
        LRESULT(0)
    }
}

unsafe extern "system" fn proxy_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            if lparam.0 != 0 {
                // SAFETY: `WM_COPYDATA` guarantees `lparam` points to a valid `COPYDATASTRUCT`
                // whose `lpData` buffer has `cbData` readable bytes for this message dispatch.
                let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
                if cds.dwData == 1
                    && !cds.lpData.is_null()
                    && cds.cbData as usize >= MIN_SHELLTRAYDATA_BYTES
                {
                    // SAFETY: `cds.lpData` is non-null with at least `cds.cbData` readable bytes.
                    let bytes = unsafe {
                        std::slice::from_raw_parts(
                            cds.lpData as *const u8,
                            (cds.cbData as usize).min(4096),
                        )
                    };
                    if let Some(parsed) = parse_shell_tray_data(bytes) {
                        handle_shell_tray_data(parsed);
                    }
                }
            }
            // Always forward EVERY WM_COPYDATA (dwData == 0, 1, 3, ...) to Explorer!
            // SAFETY: Forwards the live `WM_COPYDATA` parameters to Explorer's `Shell_TrayWnd`.
            unsafe { forward_to_explorer(hwnd, msg, wparam, lparam) }
        }
        WM_PROXY_SHUTDOWN => {
            // SAFETY: Destroys this proxy window on its owning thread.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Signals the proxy message loop to terminate cleanly.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        other if other >= WM_USER => {
            // SAFETY: Forwards custom shell-tray `WM_USER+` messages to Explorer's `Shell_TrayWnd`.
            unsafe { forward_to_explorer(hwnd, other, wparam, lparam) }
        }
        _ => {
            // SAFETY: Delegates unhandled messages to the standard Win32 default window procedure.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

/// Starts Aurora's invisible 0×0 `Shell_TrayWnd` `WM_COPYDATA` proxy on a dedicated message-loop
/// thread (`aurora-tray-proxy`). Idempotent: returns `true` if already running or started cleanly.
pub fn start_tray_proxy() -> bool {
    let mut state = PROXY_STATE.lock();
    if PROXY_RUNNING.load(Ordering::Acquire) {
        ensure_tray_proxy_topmost();
        return true;
    }

    let (ready_tx, ready_rx) = mpsc::channel::<bool>();
    let join = match std::thread::Builder::new()
        .name("aurora-tray-proxy".into())
        .spawn(move || {
            // SAFETY: Dedicated proxy thread registers invisible `Shell_TrayWnd`/`TrayNotifyWnd`
            // window classes, creates the 0x0 proxy window, pumps messages until `WM_PROXY_SHUTDOWN`,
            // and clears global HWND state on exit.
            unsafe {
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(proxy_wnd_proc),
                    hInstance: hinst.into(),
                    lpszClassName: w!("Shell_TrayWnd"),
                    ..Default::default()
                };
                let _atom = RegisterClassExW(&wc);

                unsafe extern "system" fn child_wnd_proc(
                    h: HWND,
                    m: u32,
                    w: WPARAM,
                    l: LPARAM,
                ) -> LRESULT {
                    // SAFETY: Delegates all child window messages to `DefWindowProcW`.
                    unsafe { DefWindowProcW(h, m, w, l) }
                }
                let child_wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(child_wnd_proc),
                    hInstance: hinst.into(),
                    lpszClassName: w!("TrayNotifyWnd"),
                    ..Default::default()
                };
                let _child_atom = RegisterClassExW(&child_wc);

                // Invisible (no WS_VISIBLE) 0x0 topmost tool/no-activate Shell_TrayWnd proxy.
                let Ok(proxy_hwnd) = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    w!("Shell_TrayWnd"),
                    w!(""),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    HWND::default(),
                    None,
                    hinst,
                    None,
                ) else {
                    let _ = ready_tx.send(false);
                    return;
                };
                if proxy_hwnd.0.is_null() {
                    let _ = ready_tx.send(false);
                    return;
                }
                let _ = CreateWindowExW(
                    Default::default(),
                    w!("TrayNotifyWnd"),
                    w!(""),
                    WS_CHILD,
                    0,
                    0,
                    0,
                    0,
                    proxy_hwnd,
                    None,
                    hinst,
                    None,
                );
                let _ = ChangeWindowMessageFilterEx(proxy_hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
                PROXY_HWND.store(proxy_hwnd.0 as isize, Ordering::Release);
                PROXY_RUNNING.store(true, Ordering::Release);
                ensure_tray_proxy_topmost();
                let _ = ready_tx.send(true);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                PROXY_RUNNING.store(false, Ordering::Release);
                PROXY_HWND.store(0, Ordering::Release);
            }
        }) {
        Ok(h) => h,
        Err(_) => return false,
    };

    let ok = ready_rx
        .recv_timeout(Duration::from_secs(3))
        .unwrap_or(false);
    if ok {
        state.thread = Some(join);
        drop(state);
        broadcast_taskbar_created();
        true
    } else {
        let _ = join.join();
        false
    }
}

/// Stops Aurora's invisible `Shell_TrayWnd` proxy cleanly and clears captured icon state.
pub fn stop_tray_proxy() {
    let join = {
        let mut state = PROXY_STATE.lock();
        let raw = PROXY_HWND.load(Ordering::Acquire);
        if raw != 0 {
            // SAFETY: Posts shutdown message asynchronously to the proxy window's message thread.
            unsafe {
                let _ = PostMessageW(HWND(raw as *mut _), WM_PROXY_SHUTDOWN, WPARAM(0), LPARAM(0));
            }
        }
        state.thread.take()
    };
    if let Some(h) = join {
        let _ = h.join();
    }
    PROXY_RUNNING.store(false, Ordering::Release);
    PROXY_HWND.store(0, Ordering::Release);
    LIVE_ICONS.get().write().clear();
}

/// Returns all currently live proxy-captured tray icons, pruning destroyed owner HWNDs.
pub fn snapshot_live_tray_icons() -> Vec<LiveTrayIcon> {
    let mut map = LIVE_ICONS.get().write();
    map.retain(|&(hwnd_raw, _), _| {
        // SAFETY: `IsWindow` safely validates whether `hwnd_raw` still refers to a live window.
        unsafe { IsWindow(HWND(hwnd_raw as *mut _)).as_bool() }
    });
    map.values().cloned().collect()
}

/// Resolves the live proxy-captured [`LiveTrayIcon`] for `app`, matching strictly in priority order:
/// 1. `PID + icon_uid`
/// 2. `icon_guid`
/// 3. `PID + exe_stem` (or `PID`)
/// 4. `exe_stem` (only when `callback_msg != 0`)
/// 5. live tooltip score (`>= MIN_BUTTON_MATCH_SCORE`)
pub fn find_live_tray_icon_for_app(app: &BackgroundTrayApp) -> Option<LiveTrayIcon> {
    let icons = snapshot_live_tray_icons();
    if icons.is_empty() {
        return None;
    }
    let app_stem_src = if !app.executable_path.trim().is_empty() {
        app.executable_path.as_str()
    } else if let Some(s) = app.id.strip_prefix("tray-") {
        s
    } else {
        app.name.as_str()
    };
    let app_stem = extract_exe_stem(app_stem_src).to_ascii_lowercase();
    let app_guid = app
        .icon_guid
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let pick_best = |iter: Vec<&LiveTrayIcon>| -> Option<LiveTrayIcon> {
        iter.into_iter()
            .max_by_key(|ic| (ic.callback_msg != 0, !ic.hidden, ic.last_updated))
            .cloned()
    };

    if app.process_id != 0 {
        if let Some(uid) = app.icon_uid {
            let m: Vec<_> = icons
                .iter()
                .filter(|ic| ic.pid == app.process_id && ic.uid == uid)
                .collect();
            if let Some(hit) = pick_best(m) {
                return Some(hit);
            }
        }
    }
    if let Some(ag) = app_guid {
        let m: Vec<_> = icons
            .iter()
            .filter(|ic| {
                ic.guid
                    .as_ref()
                    .is_some_and(|g| format_guid_braced(g).eq_ignore_ascii_case(ag))
            })
            .collect();
        if let Some(hit) = pick_best(m) {
            return Some(hit);
        }
    }
    if app.process_id != 0 && !app_stem.is_empty() {
        let m: Vec<_> = icons
            .iter()
            .filter(|ic| ic.pid == app.process_id && ic.exe_stem == app_stem)
            .collect();
        if let Some(hit) = pick_best(m) {
            return Some(hit);
        }
    }
    if app.process_id != 0 {
        let m: Vec<_> = icons.iter().filter(|ic| ic.pid == app.process_id).collect();
        if let Some(hit) = pick_best(m) {
            return Some(hit);
        }
    }
    if !app_stem.is_empty() {
        let m: Vec<_> = icons
            .iter()
            .filter(|ic| ic.exe_stem == app_stem && ic.callback_msg != 0)
            .collect();
        if let Some(hit) = pick_best(m) {
            return Some(hit);
        }
    }
    icons
        .iter()
        .filter(|ic| ic.callback_msg != 0)
        .filter_map(|ic| {
            let score = crate::tray_menu::score_tray_button_match(app, &ic.tooltip);
            (score >= 450).then_some((score, ic))
        })
        .max_by_key(|&(s, ic)| (s, !ic.hidden, ic.last_updated))
        .map(|(_, ic)| ic.clone())
}

#[cfg(test)]
// Test assertions may use unwrap/expect/panic per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn build_fake_shell_tray_data(p: &ParsedShellTrayData) -> Vec<u8> {
        let mut buf = vec![0u8; 1484];
        buf[0..4].copy_from_slice(&SHELLTRAYDATA_SIGNATURE.to_le_bytes());
        buf[4..8].copy_from_slice(&p.nim_message.to_le_bytes());
        buf[8..12].copy_from_slice(&956u32.to_le_bytes());
        buf[12..16].copy_from_slice(&p.hwnd.to_le_bytes());
        buf[16..20].copy_from_slice(&p.uid.to_le_bytes());
        buf[20..24].copy_from_slice(&p.flags.to_le_bytes());
        buf[24..28].copy_from_slice(&p.callback_msg.to_le_bytes());
        buf[28..32].copy_from_slice(&p.hicon.to_le_bytes());
        for (i, unit) in p.tooltip.encode_utf16().take(127).enumerate() {
            let off = 32 + i * 2;
            buf[off..off + 2].copy_from_slice(&unit.to_le_bytes());
        }
        buf[808..812].copy_from_slice(&p.version.to_le_bytes());
        if let Some(g) = p.guid {
            buf[944..948].copy_from_slice(&g.data1.to_le_bytes());
            buf[948..950].copy_from_slice(&g.data2.to_le_bytes());
            buf[950..952].copy_from_slice(&g.data3.to_le_bytes());
            buf[952..960].copy_from_slice(&g.data4);
        }
        for (i, unit) in p.raw_exe_path.encode_utf16().take(259).enumerate() {
            let off = EXE_PATH_OFFSET + i * 2;
            buf[off..off + 2].copy_from_slice(&unit.to_le_bytes());
        }
        buf
    }

    #[test]
    fn parses_win11_26320_shelltraydata_exact_offsets() {
        let g = GUID::from_values(
            0xBA82_E2DC,
            0xF405,
            0x47AD,
            [0xB0, 0x32, 0xCF, 0x0F, 0xAA, 0x0E, 0x39, 0x33],
        );
        let sample = ParsedShellTrayData {
            nim_message: NIM_MODIFY,
            hwnd: 0x0003_0974,
            uid: 129,
            flags: NIF_TIP | NIF_MESSAGE | NIF_ICON | NIF_GUID,
            callback_msg: 0x040A,
            hicon: 0x0001_02CB,
            tooltip: "FortiClient 7.4.8.2066 - Connected to CarrefourSA".into(),
            state: 0,
            state_mask: 0,
            version: 4,
            guid: Some(g),
            raw_exe_path: r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe".into(),
        };
        let raw = build_fake_shell_tray_data(&sample);
        let parsed = parse_shell_tray_data(&raw).expect("valid SHELLTRAYDATA must parse");
        assert_eq!(parsed.nim_message, NIM_MODIFY);
        assert_eq!(parsed.hwnd, 0x0003_0974);
        assert_eq!(parsed.uid, 129);
        assert_eq!(parsed.callback_msg, 0x040A);
        assert_eq!(parsed.hicon, 0x0001_02CB);
        assert_eq!(
            parsed.tooltip,
            "FortiClient 7.4.8.2066 - Connected to CarrefourSA"
        );
        assert_eq!(parsed.version, 4);
        assert_eq!(
            parsed.guid.map(|x| format_guid_braced(&x)),
            Some("{BA82E2DC-F405-47AD-B032-CF0FAA0E3933}".into())
        );
        assert_eq!(
            parsed.raw_exe_path,
            r"C:\Program Files\Fortinet\FortiClient\FortiTray.exe"
        );

        let mut bad = raw;
        bad[0] = 0xFF;
        assert!(parse_shell_tray_data(&bad).is_none());
        assert!(parse_shell_tray_data(&[0u8; 64]).is_none());
    }
}
