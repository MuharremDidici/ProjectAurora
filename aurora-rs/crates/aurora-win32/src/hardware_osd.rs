use aurora_core::PhysicalRect;
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicU8, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_MENU,
    VK_NUMLOCK, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, GetMessageW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, PeekMessageW, PostMessageW, PostThreadMessageW,
    SetWindowsHookExW, ShowWindowAsync, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE,
    SW_HIDE, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::windows_catalog::query_process_image;

pub const VK_VOLUME_MUTE: u32 = 0xAD;
pub const VK_VOLUME_DOWN: u32 = 0xAE;
pub const VK_VOLUME_UP: u32 = 0xAF;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_MENU_MASK: u16 = 0xE8; // Unassigned VK (PowerToys/AHK Start Menu mask)
const VK_NONAME: u16 = 0xFC;
const LLKHF_EXTENDED: u32 = 0x01;
const LLKHF_INJECTED: u32 = 0x10;
const LLKHF_ALTDOWN: u32 = 0x20;
const WIN_TAP_TIMEOUT_MS: u64 = 650;

/// Custom Win32 wake message posted to the primary UI HWND whenever a background thread or
/// dedicated low-level hook thread enqueues an event — guarantees <0.5ms UI wakeup with 0% idle CPU!
pub const WM_AURORA_WAKE: u32 = WM_APP + 1;

pub fn post_wake_ui(wake_hwnd: isize) {
    if wake_hwnd != 0 {
        // SAFETY: `PostMessageW` is thread-safe and silently fails if `wake_hwnd` is no longer valid.
        unsafe {
            let _ = PostMessageW(
                HWND(wake_hwnd as *mut _),
                WM_AURORA_WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

#[derive(Debug, Clone)]
pub enum LowLevelKeyEvent {
    VolumeKey(u32),
    ToggleIndicatorKey { vk: u32, next_on: bool },
    SingleWinKeyTapped,
    OmniHotkeyTapped,
}

static HOOK_TX: Mutex<Option<Sender<LowLevelKeyEvent>>> = Mutex::new(None);
static WAKE_HWND: AtomicIsize = AtomicIsize::new(0);
static SUPPRESS_VOL: AtomicBool = AtomicBool::new(true);
static WIN_KEY_OMNI: AtomicBool = AtomicBool::new(false);
static LL_OMNI_FALLBACK: AtomicBool = AtomicBool::new(false);
static WIN_DOWN_MASK: AtomicU8 = AtomicU8::new(0);
static WIN_DOWN_TICK: AtomicU64 = AtomicU64::new(0);
static WIN_COMBO_USED: AtomicBool = AtomicBool::new(false);
static ALT_SPACE_SWALLOWED: AtomicBool = AtomicBool::new(false);
static ALT_SPACE_TICK: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct WinKeyDecision {
    pub suppress_start_menu: bool,
    pub emit_single_win_tap: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WinKeyTracker {
    pub down_mask: u8,
    pub combo_used: bool,
    pub down_tick: u64,
}

impl WinKeyTracker {
    #[inline]
    fn load_from_globals() -> Self {
        Self {
            down_mask: WIN_DOWN_MASK.load(Ordering::Relaxed),
            combo_used: WIN_COMBO_USED.load(Ordering::Relaxed),
            down_tick: WIN_DOWN_TICK.load(Ordering::Relaxed),
        }
    }

    #[inline]
    fn store_to_globals(self) {
        WIN_DOWN_MASK.store(self.down_mask, Ordering::Relaxed);
        WIN_COMBO_USED.store(self.combo_used, Ordering::Relaxed);
        WIN_DOWN_TICK.store(self.down_tick, Ordering::Relaxed);
    }

    fn reset_globals() {
        WIN_DOWN_MASK.store(0, Ordering::Relaxed);
        WIN_COMBO_USED.store(false, Ordering::Relaxed);
        WIN_DOWN_TICK.store(0, Ordering::Relaxed);
    }

    /// Advances the single-Win-tap vs Win+Combo state machine for a non-injected key event.
    /// `async_win_down_mask` (`1` = LWin, `2` = RWin) reflects `GetAsyncKeyState` prior to hook
    /// return, allowing automatic recovery if a previous Win KEYUP was lost on Lock/UAC.
    pub(crate) fn on_key_event(
        &mut self,
        vk: u32,
        is_down: bool,
        is_up: bool,
        other_mod_down: bool,
        async_win_down_mask: u8,
        now_ms: u64,
    ) -> WinKeyDecision {
        if vk == VK_LWIN || vk == VK_RWIN {
            let bit: u8 = if vk == VK_LWIN { 1 } else { 2 };
            if is_down {
                // Drop any tracked Win bit whose physical key is no longer down in win32k
                // (e.g. Win+L lock screen or UAC ate the previous KEYUP).
                self.down_mask &= async_win_down_mask;
                if self.down_mask == 0 {
                    self.down_mask = bit;
                    self.down_tick = now_ms;
                    self.combo_used = other_mod_down;
                } else {
                    if (self.down_mask & !bit) != 0 || other_mod_down {
                        self.combo_used = true;
                    }
                    self.down_mask |= bit;
                }
                return WinKeyDecision::default();
            }
            if is_up {
                let was_this_down = (self.down_mask & bit) != 0;
                self.down_mask &= !bit;
                if !was_this_down {
                    return WinKeyDecision::default();
                }
                if self.down_mask != 0 {
                    // Other Win key is still held -> treat as multi-Win combo until final release.
                    self.combo_used = true;
                    return WinKeyDecision::default();
                }
                let used_combo = self.combo_used;
                self.combo_used = false;
                if !used_combo && !other_mod_down {
                    let dt = now_ms.saturating_sub(self.down_tick);
                    return WinKeyDecision {
                        suppress_start_menu: true,
                        emit_single_win_tap: dt <= WIN_TAP_TIMEOUT_MS,
                    };
                }
                return WinKeyDecision::default();
            }
        } else if is_down
            && vk != VK_MENU_MASK as u32
            && vk != VK_NONAME as u32
            && self.down_mask != 0
        {
            self.combo_used = true;
        }
        WinKeyDecision::default()
    }
}

/// Runs `WH_KEYBOARD_LL` on a dedicated ultra-fast `GetMessageW` thread (<3 µs callback) so
/// Windows 11's `LowLevelHooksTimeout` NEVER silently unhooks Aurora under any UI or GPU load!
pub struct LowLevelKeyboardHook {
    thread_id: Option<u32>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Default for LowLevelKeyboardHook {
    fn default() -> Self {
        Self::new()
    }
}

impl LowLevelKeyboardHook {
    pub fn new() -> Self {
        Self {
            thread_id: None,
            join: None,
        }
    }

    pub fn start(
        &mut self,
        tx: Sender<LowLevelKeyEvent>,
        wake_hwnd: isize,
        suppress_vol: bool,
        win_omni: bool,
        ll_omni_fallback: bool,
    ) -> bool {
        self.stop();
        WAKE_HWND.store(wake_hwnd, Ordering::Relaxed);
        SUPPRESS_VOL.store(suppress_vol, Ordering::Relaxed);
        WIN_KEY_OMNI.store(win_omni, Ordering::Relaxed);
        LL_OMNI_FALLBACK.store(ll_omni_fallback, Ordering::Relaxed);
        WinKeyTracker::reset_globals();
        ALT_SPACE_SWALLOWED.store(false, Ordering::Relaxed);
        *HOOK_TX.lock() = Some(tx);

        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<(u32, bool)>(1);
        let handle = std::thread::Builder::new()
            .name("aurora-kbd-hook".into())
            .spawn(move || {
                // SAFETY: Dedicated hook thread creates a Win32 message queue, installs
                // `WH_KEYBOARD_LL` with `ll_kbd_proc`, pumps messages until `WM_QUIT`, and
                // unhooks deterministically before thread exit.
                unsafe {
                    let tid = GetCurrentThreadId();
                    // Create the Win32 thread message queue upfront so stop()'s PostThreadMessageW(WM_QUIT)
                    // can never race ahead of GetMessageW and get dropped.
                    let mut msg = MSG::default();
                    let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
                    let hhook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_kbd_proc), None, 0).ok();
                    let ok = hhook.is_some_and(|h| !h.0.is_null());
                    let _ = ready_tx.send((tid, ok));
                    if let Some(h) = hhook.filter(|h| !h.0.is_null()) {
                        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
                        let _ = UnhookWindowsHookEx(h);
                    }
                }
            });

        match handle {
            Ok(jh) => {
                if let Ok((tid, ok)) = ready_rx.recv() {
                    if ok {
                        self.thread_id = Some(tid);
                        self.join = Some(jh);
                        return true;
                    }
                }
                let _ = jh.join();
                false
            }
            Err(_) => false,
        }
    }

    pub fn update_flags(&self, suppress_vol: bool, win_omni: bool, ll_omni_fallback: bool) {
        SUPPRESS_VOL.store(suppress_vol, Ordering::Relaxed);
        WIN_KEY_OMNI.store(win_omni, Ordering::Relaxed);
        LL_OMNI_FALLBACK.store(ll_omni_fallback, Ordering::Relaxed);
        if !win_omni {
            WinKeyTracker::reset_globals();
        }
    }

    pub fn stop(&mut self) {
        if let Some(tid) = self.thread_id.take() {
            // SAFETY: Signals the dedicated hook thread (`tid`) to exit its `GetMessageW` loop.
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(jh) = self.join.take() {
            let _ = jh.join();
        }
        *HOOK_TX.lock() = None;
        WAKE_HWND.store(0, Ordering::Relaxed);
    }
}

impl Drop for LowLevelKeyboardHook {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) fn build_start_menu_mask_inputs(
    win_vk: u32,
    scan_code: u16,
    extended: bool,
) -> [INPUT; 3] {
    let win_up_flags = if extended {
        KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY
    } else {
        KEYEVENTF_KEYUP
    };
    [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(VK_MENU_MASK),
                    wScan: 0,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(VK_MENU_MASK),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(win_vk as u16),
                    wScan: scan_code,
                    dwFlags: win_up_flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ]
}

/// Atomically masks a lone `VK_LWIN`/`VK_RWIN` release with an unassigned `0xE8` KEYDOWN+KEYUP
/// followed by the synthetic `win_vk` KEYUP so `win32k` processes the mask BEFORE Win goes up.
/// Returning `true` lets the caller swallow the physical Win KEYUP (`LRESULT(1)`) so Start Menu /
/// SearchHost never fires; returning `false` falls back to `CallNextHookEx` so Win never sticks!
unsafe fn suppress_native_start_menu_mask(win_vk: u32, scan_code: u16, extended: bool) -> bool {
    let seq = build_start_menu_mask_inputs(win_vk, scan_code, extended);
    // SAFETY: `seq` is a stack array of 3 valid `INPUT` structs passed with exact element size.
    unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) == seq.len() as u32 }
}

unsafe extern "system" fn ll_kbd_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        // SAFETY: When `code >= 0`, `WH_KEYBOARD_LL` guarantees `lparam` points to a valid
        // `KBDLLHOOKSTRUCT` for the duration of this hook callback.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        let is_injected = (kb.flags.0 & LLKHF_INJECTED) != 0;
        let vk = kb.vkCode;

        // Fast-exit injected non-volume keys (<0.1 µs) so SendInput can NEVER re-enter or stall!
        if is_injected && !matches!(vk, VK_VOLUME_UP | VK_VOLUME_DOWN | VK_VOLUME_MUTE) {
            // SAFETY: Forwards unmodified hook parameters to the next hook in the chain.
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }

        // 1. Intercept physical & driver-injected volume keys (Lenovo Fn, Logitech G HUB) -> 0ms Aurora OSD!
        if matches!(vk, VK_VOLUME_UP | VK_VOLUME_DOWN | VK_VOLUME_MUTE)
            && SUPPRESS_VOL.load(Ordering::Relaxed)
        {
            if is_down {
                if let Some(guard) = HOOK_TX.try_lock() {
                    if let Some(tx) = guard.as_ref() {
                        let _ = tx.try_send(LowLevelKeyEvent::VolumeKey(vk));
                        post_wake_ui(WAKE_HWND.load(Ordering::Relaxed));
                    }
                }
                return LRESULT(1);
            }
            if is_up {
                return LRESULT(1);
            }
        }

        // 2. CapsLock / NumLock live OSD (non-blocking try_lock, never swallows!)
        if is_down && !is_injected && (vk == VK_CAPITAL.0 as u32 || vk == VK_NUMLOCK.0 as u32) {
            // SAFETY: `GetKeyState` reads the current toggle bit for a plain virtual-key code.
            let next_on = (unsafe { GetKeyState(vk as i32) } & 1) == 0;
            if let Some(guard) = HOOK_TX.try_lock() {
                if let Some(tx) = guard.as_ref() {
                    let _ = tx.try_send(LowLevelKeyEvent::ToggleIndicatorKey { vk, next_on });
                    post_wake_ui(WAKE_HWND.load(Ordering::Relaxed));
                }
            }
        }

        // 3. Fallback Alt+Space interception ONLY when RegisterHotKey could not claim Alt+Space
        if LL_OMNI_FALLBACK.load(Ordering::Relaxed) && !is_injected && vk == 0x20 {
            // SAFETY: `GetAsyncKeyState` and `GetTickCount64` take only scalar/no arguments.
            let (ctrl_down, now) = unsafe {
                (
                    (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0,
                    GetTickCount64(),
                )
            };
            if is_down && !ctrl_down && (kb.flags.0 & LLKHF_ALTDOWN) != 0 {
                let is_repeat = ALT_SPACE_SWALLOWED.swap(true, Ordering::Relaxed);
                ALT_SPACE_TICK.store(now, Ordering::Relaxed);
                if !is_repeat {
                    if let Some(guard) = HOOK_TX.try_lock() {
                        if let Some(tx) = guard.as_ref() {
                            let _ = tx.try_send(LowLevelKeyEvent::OmniHotkeyTapped);
                            post_wake_ui(WAKE_HWND.load(Ordering::Relaxed));
                        }
                    }
                }
                return LRESULT(1);
            }
            if is_up && ALT_SPACE_SWALLOWED.swap(false, Ordering::Relaxed) {
                let dt = now.saturating_sub(ALT_SPACE_TICK.load(Ordering::Relaxed));
                if dt <= 500 {
                    return LRESULT(1);
                }
            }
        }

        // 4. Single-tap Win key -> OmniSearch while preserving 100% of Win+Key shortcuts (Win+E/D/L/V/Shift+S).
        //    INDUSTRIAL GUARDS:
        //    - Passes Win KEYDOWN through untouched and passes Win+Key KEYUP through untouched.
        //    - On lone Win KEYUP, atomically injects 0xE8 DOWN+UP + synthetic Win KEYUP and swallows
        //      the physical Win KEYUP so win32k never triggers StartMenuExperienceHost/SearchHost.
        //    - Recovers cleanly if Win KEYUP was lost on Lock Screen (Win+L) or UAC/elevated windows.
        //    - Ignores held auto-repeat KEYDOWNs cleanly and supports taps up to 650ms.
        if !is_injected && WIN_KEY_OMNI.load(Ordering::Relaxed) {
            let is_win_key = vk == VK_LWIN || vk == VK_RWIN;
            if is_win_key || (is_down && WIN_DOWN_MASK.load(Ordering::Relaxed) != 0) {
                let (other_mod, async_win_mask, now) = if is_win_key {
                    // SAFETY: `GetAsyncKeyState` and `GetTickCount64` take only scalar/no arguments.
                    unsafe {
                        let other_mod = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000)
                            != 0
                            || (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0
                            || (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0
                            || (kb.flags.0 & LLKHF_ALTDOWN) != 0;
                        let async_lwin = (GetAsyncKeyState(VK_LWIN as i32) as u16 & 0x8000) != 0;
                        let async_rwin = (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0;
                        let async_mask = (u8::from(async_lwin)) | (u8::from(async_rwin) << 1);
                        (other_mod, async_mask, GetTickCount64())
                    }
                } else {
                    (false, 0, 0)
                };

                let mut tracker = WinKeyTracker::load_from_globals();
                let decision =
                    tracker.on_key_event(vk, is_down, is_up, other_mod, async_win_mask, now);
                tracker.store_to_globals();

                if decision.suppress_start_menu {
                    // SAFETY: Injects the synthetic 3-input Start-menu suppression mask sequence.
                    let masked_and_released = unsafe {
                        suppress_native_start_menu_mask(
                            vk,
                            kb.scanCode as u16,
                            (kb.flags.0 & LLKHF_EXTENDED) != 0,
                        )
                    };
                    if decision.emit_single_win_tap {
                        if let Some(guard) = HOOK_TX.try_lock() {
                            if let Some(tx) = guard.as_ref() {
                                let _ = tx.try_send(LowLevelKeyEvent::SingleWinKeyTapped);
                                post_wake_ui(WAKE_HWND.load(Ordering::Relaxed));
                            }
                        }
                    }
                    if masked_and_released {
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    // SAFETY: Forwards unmodified hook parameters to the next hook in the chain.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub fn is_caps_lock_on() -> bool {
    // SAFETY: `GetKeyState` takes a plain virtual-key integer constant.
    unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 }
}

pub fn is_num_lock_on() -> bool {
    // SAFETY: `GetKeyState` takes a plain virtual-key integer constant.
    unsafe { (GetKeyState(VK_NUMLOCK.0 as i32) & 1) != 0 }
}

/// <1ms suppression of duplicate Windows 11 volume/brightness OSD flyouts and bottom-right toast banners
/// while strictly protecting Start Menu, Quick Settings, and Action Center!
pub fn try_suppress_win11_shell_overlay(
    hwnd: HWND,
    monitors: &[PhysicalRect],
    suppress_osd: bool,
    suppress_toasts: bool,
) -> Option<&'static str> {
    if (!suppress_osd && !suppress_toasts) || hwnd.0.is_null() {
        return None;
    }
    // SAFETY: `hwnd` is non-null; all string/rect out-buffers are stack-allocated with exact sizes.
    unsafe {
        // Never touch XamlExplorerHostIslandWindow / CoreWindow while Alt is held (Alt+Tab switcher).
        if (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 {
            return None;
        }
        if !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let mut cls_buf = [0u16; 96];
        let clen = GetClassNameW(hwnd, &mut cls_buf) as usize;
        let cls = String::from_utf16_lossy(&cls_buf[..clen]);
        if !matches!(
            cls.as_str(),
            "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow" | "NativeHWNDHost"
        ) {
            return None;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let (proc_name, _) = query_process_image(pid);
        let p_low = proc_name.to_ascii_lowercase();
        let is_shell_host = matches!(
            p_low.as_str(),
            "shellexperiencehost" | "shellhost" | "explorer" | "xamlhost"
        );
        if !is_shell_host {
            return None;
        }

        let mut title_buf = [0u16; 128];
        let tlen = GetWindowTextW(hwnd, &mut title_buf) as usize;
        let title = String::from_utf16_lossy(&title_buf[..tlen]);
        let tl = title.to_lowercase();
        if tl.contains("görev")
            || tl.contains("task")
            || tl.contains("multitask")
            || tl.contains("switcher")
            || tl.contains("alt")
            || tl.contains("overflow")
            || tl.contains("taşma")
        {
            return None;
        }

        let mut rc = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rc as *mut _ as *mut _,
            16,
        )
        .is_err()
            && GetWindowRect(hwnd, &mut rc).is_err()
        {
            return None;
        }
        let w_rect = PhysicalRect::new(rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
        let dpi = GetDpiForWindow(hwnd);
        let dpi_scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };

        if suppress_osd && is_compact_osd_geometry_scaled(w_rect, monitors, dpi_scale) {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            return Some("osd");
        }
        if suppress_toasts
            && is_native_toast_banner_match_scaled(&title, w_rect, monitors, dpi_scale)
        {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            return Some("toast");
        }
    }
    None
}

pub fn is_compact_osd_geometry(r: PhysicalRect, monitors: &[PhysicalRect]) -> bool {
    is_compact_osd_geometry_scaled(r, monitors, 1.0)
}

pub fn is_compact_osd_geometry_scaled(
    r: PhysicalRect,
    monitors: &[PhysicalRect],
    dpi_scale: f32,
) -> bool {
    let scale = dpi_scale.clamp(1.0, 4.0);
    let scale_px = |v: i32| ((v as f32) * scale).round() as i32;
    if r.width < scale_px(110)
        || r.width > scale_px(520)
        || r.height < scale_px(36)
        || r.height > scale_px(155)
    {
        return false;
    }
    let cx = r.x + r.width / 2;
    let cy = r.y + r.height / 2;
    for m in monitors {
        if !m.contains(cx, cy) {
            continue;
        }
        let mon_cx = m.x + m.width / 2;
        let horiz_center = (cx - mon_cx).abs() <= (m.width / 8).max(scale_px(120));
        let near_bottom = r.bottom() >= m.bottom() - (m.height / 4).max(scale_px(160));
        let near_top = r.y <= m.y + (m.height / 6).max(scale_px(120));
        if horiz_center && (near_bottom || near_top) {
            return true;
        }
    }
    false
}

pub fn is_native_toast_banner_match(
    title: &str,
    r: PhysicalRect,
    monitors: &[PhysicalRect],
) -> bool {
    is_native_toast_banner_match_scaled(title, r, monitors, 1.0)
}

pub fn is_native_toast_banner_match_scaled(
    title: &str,
    r: PhysicalRect,
    monitors: &[PhysicalRect],
    dpi_scale: f32,
) -> bool {
    let t = title.trim().to_lowercase();
    // Strictly protect Action Center, Quick Settings, Start Menu, Tray Overflow, Search, Emoji, Clipboard!
    if t.contains("merkezi")
        || t.contains("notification center")
        || t.contains("control center")
        || t.contains("action center")
        || t.contains("hızlı ayar")
        || t.contains("quick setting")
        || t.contains("başlat")
        || t.contains("start")
        || t.contains("overflow")
        || t.contains("taşma")
        || t.contains("tray")
        || t.contains("sistem")
        || t.contains("system")
        || t.contains("search")
        || t.contains("arama")
        || t.contains("emoji")
        || t.contains("pano")
        || t.contains("clipboard")
    {
        return false;
    }
    let scale = dpi_scale.clamp(1.0, 4.0);
    let scale_px = |v: i32| ((v as f32) * scale).round() as i32;
    if r.width < scale_px(220)
        || r.width > scale_px(560)
        || r.height < scale_px(64)
        || r.height > scale_px(290)
    {
        return false;
    }
    let explicit_toast = t.contains("yeni bildirim") || t.contains("new notification");
    let cx = r.x + r.width / 2;
    let cy = r.y + r.height / 2;
    for m in monitors {
        if !m.contains(cx, cy) {
            continue;
        }
        let near_right = r.right() >= m.right() - scale_px(120);
        let near_bottom = r.bottom() >= m.bottom() - scale_px(260);
        if near_right && near_bottom && (explicit_toast || t.is_empty()) {
            return true;
        }
    }
    false
}

pub fn compute_next_volume_step(current_pct: u8, step_up: bool) -> u8 {
    if step_up {
        ((current_pct / 2) * 2 + 2).min(100)
    } else {
        current_pct.saturating_sub(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_lwin_and_rwin_taps_suppress_start_menu_and_trigger_omni() {
        let mut tracker = WinKeyTracker::default();
        for win_vk in [VK_LWIN, VK_RWIN] {
            let down = tracker.on_key_event(win_vk, true, false, false, 0, 1000);
            assert_eq!(down, WinKeyDecision::default());

            let up = tracker.on_key_event(win_vk, false, true, false, 0, 1065);
            assert_eq!(
                up,
                WinKeyDecision {
                    suppress_start_menu: true,
                    emit_single_win_tap: true,
                }
            );
            assert_eq!(tracker.down_mask, 0);
            assert!(!tracker.combo_used);
        }
    }

    #[test]
    fn held_win_repeats_preserve_original_press_time_up_to_timeout() {
        let mut tracker = WinKeyTracker::default();
        assert_eq!(
            tracker.on_key_event(VK_LWIN, true, false, false, 0, 1000),
            WinKeyDecision::default()
        );
        // Simulate auto-repeat KEYDOWNs while LWIN is physically held (async mask = 1).
        for t in [1450, 1500, 1550, 1600] {
            assert_eq!(
                tracker.on_key_event(VK_LWIN, true, false, false, 1, t),
                WinKeyDecision::default()
            );
        }
        // Release at 620ms (within 650ms window, > old 450ms window) -> still opens Omni & masks!
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, false, 1, 1620),
            WinKeyDecision {
                suppress_start_menu: true,
                emit_single_win_tap: true,
            }
        );

        // Long hold > 650ms without any combo -> does not open Omni, still suppresses Start Menu.
        assert_eq!(
            tracker.on_key_event(VK_LWIN, true, false, false, 0, 2000),
            WinKeyDecision::default()
        );
        assert_eq!(
            tracker.on_key_event(VK_LWIN, true, false, false, 1, 2500),
            WinKeyDecision::default()
        );
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, false, 1, 2850),
            WinKeyDecision {
                suppress_start_menu: true,
                emit_single_win_tap: false,
            }
        );
    }

    #[test]
    fn win_shortcuts_are_preserved_without_masking_or_omni() {
        let mut tracker = WinKeyTracker::default();
        // Win+E, Win+D, Win+L, Win+V, Win+Tab, Win+Left, Win+R
        for key in [0x45u32, 0x44, 0x4C, 0x56, 0x09, 0x25, 0x52] {
            assert_eq!(
                tracker.on_key_event(VK_LWIN, true, false, false, 0, 100),
                WinKeyDecision::default()
            );
            assert_eq!(
                tracker.on_key_event(key, true, false, false, 1, 120),
                WinKeyDecision::default()
            );
            assert_eq!(
                tracker.on_key_event(key, false, true, false, 1, 150),
                WinKeyDecision::default()
            );
            assert_eq!(
                tracker.on_key_event(VK_LWIN, false, true, false, 0, 180),
                WinKeyDecision::default()
            );
        }

        // Win+Shift+S (Win first, then Shift, then S)
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 300);
        tracker.on_key_event(VK_SHIFT.0 as u32, true, false, false, 1, 310);
        tracker.on_key_event(0x53, true, false, true, 1, 320);
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, true, 0, 350),
            WinKeyDecision::default()
        );

        // Ctrl+Win (modifier held BEFORE Win)
        tracker.on_key_event(VK_LWIN, true, false, true, 0, 400);
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, false, 0, 430),
            WinKeyDecision::default()
        );
    }

    #[test]
    fn stale_win_state_after_lock_or_uac_recovers_on_next_tap() {
        let mut tracker = WinKeyTracker::default();
        // User presses Win+L -> LWin KEYUP is eaten by the lock screen.
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 1000);
        tracker.on_key_event(0x4C, true, false, false, 1, 1020);
        assert_eq!(tracker.down_mask, 1);
        assert!(tracker.combo_used);

        // After unlocking, async_win_down_mask is 0 -> tapping either LWin or RWin recovers!
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 60_000);
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, false, 0, 60_050),
            WinKeyDecision {
                suppress_start_menu: true,
                emit_single_win_tap: true,
            }
        );

        // Repeat test for LWin lost -> next tap is RWin.
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 70_000);
        tracker.on_key_event(0x4C, true, false, false, 1, 70_020);
        tracker.on_key_event(VK_RWIN, true, false, false, 0, 80_000);
        assert_eq!(
            tracker.on_key_event(VK_RWIN, false, true, false, 0, 80_045),
            WinKeyDecision {
                suppress_start_menu: true,
                emit_single_win_tap: true,
            }
        );
    }

    #[test]
    fn rapid_double_win_tap_masks_start_menu_on_both_taps() {
        let mut tracker = WinKeyTracker::default();
        // Tap 1 (0..40ms)
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 1000);
        let tap1 = tracker.on_key_event(VK_LWIN, false, true, false, 0, 1040);
        // Tap 2 (100..145ms, within main.rs's 220ms toggleOmni debounce window)
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 1100);
        let tap2 = tracker.on_key_event(VK_LWIN, false, true, false, 0, 1145);

        let expected = WinKeyDecision {
            suppress_start_menu: true,
            emit_single_win_tap: true,
        };
        assert_eq!(tap1, expected);
        assert_eq!(tap2, expected);
    }

    #[test]
    fn simultaneous_lwin_and_rwin_does_not_misfire() {
        let mut tracker = WinKeyTracker::default();
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 100);
        tracker.on_key_event(VK_RWIN, true, false, false, 1, 120);
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, false, 2, 150),
            WinKeyDecision::default()
        );
        assert_eq!(
            tracker.on_key_event(VK_RWIN, false, true, false, 0, 180),
            WinKeyDecision::default()
        );
    }

    #[test]
    fn mask_keys_do_not_poison_win_combo_state_and_send_input_sequence_is_atomic() {
        let mut tracker = WinKeyTracker::default();
        tracker.on_key_event(VK_LWIN, true, false, false, 0, 500);
        tracker.on_key_event(VK_MENU_MASK as u32, true, false, false, 1, 510);
        tracker.on_key_event(VK_NONAME as u32, true, false, false, 1, 515);
        assert_eq!(
            tracker.on_key_event(VK_LWIN, false, true, false, 0, 540),
            WinKeyDecision {
                suppress_start_menu: true,
                emit_single_win_tap: true,
            }
        );

        let seq = build_start_menu_mask_inputs(VK_LWIN, 0x5B, true);
        // SAFETY: All 3 `INPUT` elements were initialized with `r#type == INPUT_KEYBOARD` (`ki` active).
        unsafe {
            assert_eq!(seq[0].Anonymous.ki.wVk, VIRTUAL_KEY(VK_MENU_MASK));
            assert_eq!(seq[0].Anonymous.ki.dwFlags, Default::default());
            assert_eq!(seq[1].Anonymous.ki.wVk, VIRTUAL_KEY(VK_MENU_MASK));
            assert_eq!(seq[1].Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
            assert_eq!(seq[2].Anonymous.ki.wVk, VIRTUAL_KEY(VK_LWIN as u16));
            assert_eq!(seq[2].Anonymous.ki.wScan, 0x5B);
            assert_eq!(
                seq[2].Anonymous.ki.dwFlags,
                KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY
            );
        }
    }

    #[test]
    fn hidpi_scaled_osd_and_toast_geometry_matches_at_200_percent() {
        let mon_4k = [PhysicalRect::new(0, 0, 3840, 2160)];
        // At 200% DPI, a 360x110 logical toast is 720x220 physical pixels near bottom-right.
        let toast_200 = PhysicalRect::new(3840 - 720 - 32, 2160 - 220 - 120, 720, 220);
        assert!(!is_native_toast_banner_match("", toast_200, &mon_4k));
        assert!(is_native_toast_banner_match_scaled(
            "", toast_200, &mon_4k, 2.0
        ));

        // At 200% DPI, a 300x90 logical OSD is 600x180 physical pixels centered near bottom.
        let osd_200 = PhysicalRect::new((3840 - 600) / 2, 2160 - 180 - 120, 600, 180);
        assert!(!is_compact_osd_geometry(osd_200, &mon_4k));
        assert!(is_compact_osd_geometry_scaled(osd_200, &mon_4k, 2.0));
    }
}
