use aurora_core::PhysicalRect;
use crossbeam_channel::Sender;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU8, Ordering};
use std::sync::OnceLock;
use windows::core::w;
use windows::Win32::Foundation::{
    CloseHandle, BOOL, COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmSetWindowAttribute,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, RegisterClipboardFormatW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    SetThreadPriority, PROCESS_QUERY_LIMITED_INFORMATION, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, IsWindowEnabled, RegisterHotKey, SendInput, UnregisterHotKey,
    HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_ALT,
    MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LMENU, VK_LWIN,
    VK_MENU, VK_RBUTTON, VK_RMENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, CallNextHookEx, CreateWindowExW, DefWindowProcW,
    DestroyWindow, GetAncestor, GetClassNameW, GetForegroundWindow, GetLastActivePopup,
    GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, IsZoomed, PeekMessageW,
    PostThreadMessageW, RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes,
    SetWindowPos, SetWindowsHookExW, ShowWindow, ShowWindowAsync, SwitchToThisWindow,
    UnhookWindowsHookEx, ASFW_ANY, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GA_ROOT, GA_ROOTOWNER, GWL_EXSTYLE,
    GW_OWNER, HHOOK, HTTRANSPARENT, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, MA_NOACTIVATE, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOW, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_NCHITTEST, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::hardware_osd::post_wake_ui;

#[derive(Debug, Clone)]
pub enum ShellHookEvent {
    WindowCatalogChanged {
        foreground_hwnd: isize,
    },
    ObjectShown {
        hwnd: isize,
    },
    MoveSizeStarted {
        hwnd: isize,
    },
    MoveSizeEnded {
        hwnd: isize,
    },
    ShiftDragMoved {
        hwnd: isize,
        px: i32,
        py: i32,
    },
    ShiftDragDropped {
        hwnd: isize,
        px: i32,
        py: i32,
    },
    AltDragMove {
        hwnd: isize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    },
    ExternalMouseClick {
        px: i32,
        py: i32,
    },
}

const WM_SYNC_MOUSE_HOOK: u32 = WM_APP + 1;

static EVENT_TX: Mutex<Option<Sender<ShellHookEvent>>> = Mutex::new(None);
static MOUSE_WAKE_HWND: AtomicIsize = AtomicIsize::new(0);
static MOUSE_HOOK_TID: AtomicU32 = AtomicU32::new(0);
static ALT_DRAG_ENABLED: AtomicBool = AtomicBool::new(true);
static ALT_DRAG_ACTIVE: AtomicBool = AtomicBool::new(false);
static ALT_SWALLOWED_BTN: AtomicU8 = AtomicU8::new(0);
static SNAP_ZONES_ENABLED: AtomicBool = AtomicBool::new(true);
static WATCH_EXTERNAL_CLICKS: AtomicBool = AtomicBool::new(false);
static LAST_FG_LOC_TICK: AtomicU32 = AtomicU32::new(0);
static LAST_FG_LOC_RECT: Mutex<(isize, [i32; 4])> = Mutex::new((0, [0; 4]));
static LAST_ALT_MOVE_TICK: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct AltDragState {
    mode: u8,          // 0=idle, 1=move, 2=resize
    swallowed_btn: u8, // 0=none, 1=LMB, 2=RMB (ensures matching UP is swallowed even if Alt released first)
    hwnd: isize,
    start_x: i32,
    start_y: i32,
    orig_rc: RECT,
    last_sent: [i32; 4],
}

#[derive(Debug, PartialEq, Eq)]
enum AltMoveStep {
    Inactive,
    Cancelled,
    Throttled,
    Move { hwnd: isize, rect: [i32; 4] },
}

impl AltDragState {
    fn begin(&mut self, btn: u8, hwnd: isize, x: i32, y: i32, rc: RECT) {
        self.mode = btn;
        self.swallowed_btn = btn;
        self.hwnd = hwnd;
        self.start_x = x;
        self.start_y = y;
        self.orig_rc = rc;
        self.last_sent = [rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top];
    }

    fn reset_all(&mut self) {
        self.mode = 0;
        self.swallowed_btn = 0;
        self.hwnd = 0;
    }

    fn step_move(
        &mut self,
        x: i32,
        y: i32,
        time: u32,
        prev_tick: u32,
        pure_left_alt: bool,
        btn_still_down: bool,
    ) -> AltMoveStep {
        if self.mode == 0 || self.hwnd == 0 {
            return AltMoveStep::Inactive;
        }
        if !pure_left_alt || !btn_still_down {
            self.mode = 0;
            self.hwnd = 0;
            if !btn_still_down {
                self.swallowed_btn = 0;
            }
            return AltMoveStep::Cancelled;
        }
        let dx = x - self.start_x;
        let dy = y - self.start_y;
        let (nx, ny, nw, nh) = if self.mode == 1 {
            (
                self.orig_rc.left + dx,
                self.orig_rc.top + dy,
                self.orig_rc.right - self.orig_rc.left,
                self.orig_rc.bottom - self.orig_rc.top,
            )
        } else {
            (
                self.orig_rc.left,
                self.orig_rc.top,
                (self.orig_rc.right - self.orig_rc.left + dx).max(240),
                (self.orig_rc.bottom - self.orig_rc.top + dy).max(160),
            )
        };
        let next_rect = [nx, ny, nw, nh];
        if next_rect != self.last_sent && time.wrapping_sub(prev_tick) >= 8 {
            self.last_sent = next_rect;
            AltMoveStep::Move {
                hwnd: self.hwnd,
                rect: next_rect,
            }
        } else {
            AltMoveStep::Throttled
        }
    }

    /// Returns `true` when the button-up event belongs to an Alt-Drag sequence and must be swallowed.
    fn handle_button_up(&mut self, up_btn: u8, pure_left_alt: impl FnOnce() -> bool) -> bool {
        if self.swallowed_btn == up_btn || self.mode == up_btn {
            self.reset_all();
            true
        } else if self.mode != 0 && !pure_left_alt() {
            self.mode = 0;
            self.hwnd = 0;
            false
        } else {
            false
        }
    }
}

#[inline]
fn sync_alt_atomics(st: &AltDragState) {
    ALT_DRAG_ACTIVE.store(st.mode != 0 && st.hwnd != 0, Ordering::Release);
    ALT_SWALLOWED_BTN.store(st.swallowed_btn, Ordering::Release);
}

static ALT_STATE: Mutex<AltDragState> = Mutex::new(AltDragState {
    mode: 0,
    swallowed_btn: 0,
    hwnd: 0,
    start_x: 0,
    start_y: 0,
    orig_rc: RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    },
    last_sent: [0; 4],
});

static SHIFT_DRAG_HWND: AtomicIsize = AtomicIsize::new(0);

/// Returns true whenever at least one `WH_MOUSE_LL` feature is active so the low-level hook
/// stays completely uninstalled (zero kernel hook overhead) when idle/disabled.
pub fn should_install_mouse_hook_for_flags(
    alt_drag: bool,
    snap_zones: bool,
    watch_external: bool,
) -> bool {
    alt_drag || snap_zones || watch_external
}

#[inline]
fn should_install_mouse_hook() -> bool {
    should_install_mouse_hook_for_flags(
        ALT_DRAG_ENABLED.load(Ordering::Relaxed),
        SNAP_ZONES_ENABLED.load(Ordering::Relaxed),
        WATCH_EXTERNAL_CLICKS.load(Ordering::Relaxed),
    )
}

#[inline]
pub fn is_mouse_move_fast_path_bypass(msg: u32, alt_drag_active: bool) -> bool {
    msg == WM_MOUSEMOVE && !alt_drag_active
}

fn sync_mouse_hook_state() {
    let tid = MOUSE_HOOK_TID.load(Ordering::Acquire);
    if tid != 0 {
        // SAFETY: Signals the dedicated mouse-hook thread (`tid`) to synchronize its hook handle.
        unsafe {
            let _ = PostThreadMessageW(tid, WM_SYNC_MOUSE_HOOK, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe fn sync_hook_handle(hhook: &mut Option<HHOOK>) -> bool {
    let want = should_install_mouse_hook();
    match (want, *hhook) {
        (true, None) => {
            // SAFETY: Installs `WH_MOUSE_LL` on the dedicated message-pumping hook thread.
            *hhook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), None, 0) }
                .ok()
                .filter(|h| !h.0.is_null());
            hhook.is_some()
        }
        (false, Some(h)) => {
            // SAFETY: Unhooks the previously installed `WH_MOUSE_LL` handle owned by this thread.
            let _ = unsafe { UnhookWindowsHookEx(h) };
            *hhook = None;
            true
        }
        _ => true,
    }
}

pub fn set_alt_drag_enabled(enabled: bool) {
    ALT_DRAG_ENABLED.store(enabled, Ordering::Relaxed);
    if !enabled {
        let mut st = ALT_STATE.lock();
        st.reset_all();
        sync_alt_atomics(&st);
    }
    sync_mouse_hook_state();
}

pub fn set_snap_zones_enabled(enabled: bool) {
    SNAP_ZONES_ENABLED.store(enabled, Ordering::Relaxed);
    if !enabled {
        SHIFT_DRAG_HWND.store(0, Ordering::Relaxed);
    }
    sync_mouse_hook_state();
}

/// Enables zero-overhead read-only click observation ONLY while a Crown popup is open, so clicking
/// outside ALWAYS dismisses the popup on click #1 even when Windows Foreground Lock is active!
pub fn set_watch_external_clicks(active: bool) {
    WATCH_EXTERNAL_CLICKS.store(active, Ordering::Relaxed);
    sync_mouse_hook_state();
}

/// Event-driven WinEventHook listener + dedicated `aurora-mouse-hook` thread for `WH_MOUSE_LL`
/// (zero-polling foreground/create/destroy/title/minimize/movesize & immune to hook timeouts!).
pub struct ShellEventHooks {
    win_hooks: Vec<HWINEVENTHOOK>,
    mouse_tid: Option<u32>,
    mouse_join: Option<std::thread::JoinHandle<()>>,
    pub mouse_hook_ok: bool,
}

impl ShellEventHooks {
    pub fn install(tx: Sender<ShellHookEvent>, wake_hwnd: isize) -> Self {
        MOUSE_WAKE_HWND.store(wake_hwnd, Ordering::Relaxed);
        *EVENT_TX.lock() = Some(tx);
        let mut win_hooks = Vec::new();
        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
        ];
        // SAFETY: Registers out-of-context WinEvent hooks on the UI thread; handles are stored in
        // `win_hooks` and deterministically removed via `UnhookWinEvent` in `Drop`.
        unsafe {
            for (lo, hi) in ranges {
                let h = SetWinEventHook(
                    lo,
                    hi,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
                if !h.0.is_null() {
                    win_hooks.push(h);
                }
            }
        }

        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<(u32, bool)>(1);
        let mut mouse_tid = None;
        let mut mouse_join = None;
        let mut mouse_hook_ok = false;

        if let Ok(jh) = std::thread::Builder::new()
            .name("aurora-mouse-hook".into())
            .spawn(move || {
                // SAFETY: Dedicated mouse-hook thread elevates thread priority, creates a Win32
                // message queue, manages its `WH_MOUSE_LL` handle via `sync_hook_handle`, and
                // unhooks deterministically on `WM_QUIT`.
                unsafe {
                    // Elevate priority so high-rate BT/2.4GHz mouse move packets are never starved by UI/background load.
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                    let tid = GetCurrentThreadId();
                    // Create the Win32 thread message queue upfront so PostThreadMessageW never races after ready_tx.
                    let mut msg = MSG::default();
                    let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);

                    let mut hhook = None;
                    let ok = sync_hook_handle(&mut hhook);
                    if ok {
                        MOUSE_HOOK_TID.store(tid, Ordering::Release);
                    }
                    let _ = ready_tx.send((tid, ok));
                    if ok {
                        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                            if msg.message == WM_SYNC_MOUSE_HOOK {
                                let _ = sync_hook_handle(&mut hhook);
                            }
                        }
                        MOUSE_HOOK_TID.store(0, Ordering::Release);
                        if let Some(h) = hhook.take() {
                            let _ = UnhookWindowsHookEx(h);
                        }
                    }
                }
            })
        {
            if let Ok((tid, ok)) = ready_rx.recv() {
                if ok {
                    mouse_tid = Some(tid);
                    mouse_join = Some(jh);
                    mouse_hook_ok = true;
                    sync_mouse_hook_state();
                } else {
                    let _ = jh.join();
                }
            } else {
                let _ = jh.join();
            }
        }

        Self {
            win_hooks,
            mouse_tid,
            mouse_join,
            mouse_hook_ok,
        }
    }
}

impl Drop for ShellEventHooks {
    fn drop(&mut self) {
        MOUSE_HOOK_TID.store(0, Ordering::Release);
        // SAFETY: Unhooks every owned `HWINEVENTHOOK` and posts `WM_QUIT` to the mouse-hook thread.
        unsafe {
            for h in self.win_hooks.drain(..) {
                let _ = UnhookWinEvent(h);
            }
            if let Some(tid) = self.mouse_tid.take() {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(jh) = self.mouse_join.take() {
            let _ = jh.join();
        }
        *EVENT_TX.lock() = None;
        MOUSE_WAKE_HWND.store(0, Ordering::Relaxed);
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != 0 || id_child != 0 || hwnd.0.is_null() {
        return;
    }
    let h = hwnd.0 as isize;
    // Fast lock-free filter for high-frequency LOCATIONCHANGE events:
    // - Forward Shift+Drag snap moves immediately.
    // - Also wake fullscreen/dodge detector (throttled to 120ms) when the foreground window resizes
    //   so entering/exiting fullscreen YouTube/Netflix/VLC hides & restores Dock instantaneously!
    if event == EVENT_OBJECT_LOCATIONCHANGE {
        if SHIFT_DRAG_HWND.load(Ordering::Relaxed) == h
            && SNAP_ZONES_ENABLED.load(Ordering::Relaxed)
        {
            // SAFETY: `GetAsyncKeyState` takes a plain virtual-key integer constant.
            let shift_down = (unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } as u16 & 0x8000) != 0;
            if shift_down {
                if let Some(guard) = EVENT_TX.try_lock() {
                    if let Some(tx) = guard.as_ref() {
                        let mut pt = POINT::default();
                        // SAFETY: `pt` is a stack-allocated `POINT` out-parameter.
                        let _ = unsafe {
                            windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt)
                        };
                        let _ = tx.try_send(ShellHookEvent::ShiftDragMoved {
                            hwnd: h,
                            px: pt.x,
                            py: pt.y,
                        });
                    }
                }
            }
            return;
        }
        // Filter non-foreground windows immediately, then bypass the 120ms throttle on sudden
        // size jumps (>=120px width/height, e.g. Chromium SC_RESTORE -> fullscreen resize).
        // SAFETY: `GetForegroundWindow` takes no pointer arguments.
        if hwnd == unsafe { GetForegroundWindow() } {
            let mut rc = RECT::default();
            // SAFETY: `hwnd` is non-null and `rc` is a stack-allocated `RECT` out-parameter.
            if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok() {
                let rect_arr = [rc.left, rc.top, rc.right, rc.bottom];
                let prev_tick = LAST_FG_LOC_TICK.load(Ordering::Relaxed);
                let elapsed = _time.wrapping_sub(prev_tick);
                let emit = LAST_FG_LOC_RECT
                    .try_lock()
                    .map(|mut guard| {
                        let (prev_hwnd, prev_rc) = *guard;
                        if should_emit_fg_location_change(elapsed, prev_hwnd, prev_rc, h, rect_arr)
                        {
                            *guard = (h, rect_arr);
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if emit {
                    LAST_FG_LOC_TICK.store(_time, Ordering::Relaxed);
                    if let Some(guard) = EVENT_TX.try_lock() {
                        if let Some(tx) = guard.as_ref() {
                            let _ = tx.try_send(ShellHookEvent::WindowCatalogChanged {
                                foreground_hwnd: h,
                            });
                            post_wake_ui(MOUSE_WAKE_HWND.load(Ordering::Relaxed));
                        }
                    }
                }
            }
        }
        return;
    }
    let Some(guard) = EVENT_TX.try_lock() else {
        return;
    };
    let Some(tx) = guard.as_ref() else { return };
    match event {
        EVENT_SYSTEM_FOREGROUND => {
            let _ = tx.try_send(ShellHookEvent::WindowCatalogChanged { foreground_hwnd: h });
        }
        EVENT_SYSTEM_MOVESIZESTART => {
            SHIFT_DRAG_HWND.store(h, Ordering::Relaxed);
            let _ = tx.try_send(ShellHookEvent::MoveSizeStarted { hwnd: h });
        }
        EVENT_SYSTEM_MOVESIZEEND => {
            let prev = SHIFT_DRAG_HWND.swap(0, Ordering::Relaxed);
            let _ = tx.try_send(ShellHookEvent::MoveSizeEnded {
                hwnd: if prev != 0 { prev } else { h },
            });
        }
        EVENT_OBJECT_SHOW => {
            let _ = tx.try_send(ShellHookEvent::ObjectShown { hwnd: h });
        }
        EVENT_SYSTEM_MINIMIZESTART
        | EVENT_SYSTEM_MINIMIZEEND
        | EVENT_OBJECT_CREATE
        | EVENT_OBJECT_DESTROY
        | EVENT_OBJECT_NAMECHANGE => {
            let _ = tx.try_send(ShellHookEvent::WindowCatalogChanged { foreground_hwnd: 0 });
        }
        _ => {}
    }
}

/// Decides whether a foreground `EVENT_OBJECT_LOCATIONCHANGE` should wake fullscreen/catalog scan.
/// Smooth drags/moves are throttled to 120ms, while sudden size jumps (>=120px width or height,
/// e.g. Chromium's `SC_RESTORE` -> `SetWindowPos(fullscreen)` 2-step transition) bypass the throttle.
pub fn should_emit_fg_location_change(
    elapsed_ms: u32,
    prev_hwnd: isize,
    prev_rc: [i32; 4],
    hwnd: isize,
    next_rc: [i32; 4],
) -> bool {
    if prev_hwnd == hwnd && prev_rc == next_rc {
        return false;
    }
    if prev_hwnd != hwnd || elapsed_ms >= 120 {
        return true;
    }
    let prev_w = prev_rc[2].saturating_sub(prev_rc[0]);
    let prev_h = prev_rc[3].saturating_sub(prev_rc[1]);
    let next_w = next_rc[2].saturating_sub(next_rc[0]);
    let next_h = next_rc[3].saturating_sub(next_rc[1]);
    (next_w - prev_w).abs() >= 120 || (next_h - prev_h).abs() >= 120
}

static SELF_ELEVATED: OnceLock<bool> = OnceLock::new();

unsafe fn is_handle_token_elevated(hproc: windows::Win32::Foundation::HANDLE) -> Option<bool> {
    // SAFETY: Caller passes a valid process handle with query rights; `htok` is unconditionally
    // closed via `CloseHandle` after `GetTokenInformation` writes into stack `TOKEN_ELEVATION`.
    unsafe {
        let mut htok = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(hproc, TOKEN_QUERY, &mut htok).is_err() {
            return None;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut out_len = 0u32;
        let res = if GetTokenInformation(
            htok,
            TokenElevation,
            Some(&mut elev as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut out_len,
        )
        .is_ok()
        {
            Some(elev.TokenIsElevated != 0)
        } else {
            None
        };
        let _ = CloseHandle(htok);
        res
    }
}

fn is_self_process_elevated() -> bool {
    *SELF_ELEVATED.get_or_init(|| {
        // SAFETY: `GetCurrentProcess` returns the pseudo-handle for the current process.
        unsafe { is_handle_token_elevated(GetCurrentProcess()).unwrap_or(false) }
    })
}

/// Lightweight UIPI guard for `Alt+Drag`: returns `true` when Aurora is non-elevated and
/// `target_pid` is elevated (or inaccessible via `PROCESS_QUERY_LIMITED_INFORMATION` / `TOKEN_QUERY`),
/// so Aurora must NOT swallow `WM_LBUTTONDOWN`/`WM_RBUTTONDOWN` on windows it cannot move.
fn is_target_uipi_blocked_for_alt_drag(target_pid: u32) -> bool {
    if target_pid == 0 || is_self_process_elevated() {
        return false;
    }
    // SAFETY: Opens `target_pid` with limited query rights, inspects its elevation token, and
    // unconditionally closes `hp`.
    unsafe {
        let Ok(hp) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, target_pid) else {
            return true;
        };
        let blocked = is_handle_token_elevated(hp).unwrap_or(true);
        let _ = CloseHandle(hp);
        blocked
    }
}

#[inline]
unsafe fn is_pure_left_alt_now() -> bool {
    // SAFETY: `GetAsyncKeyState` takes plain virtual-key integer constants.
    unsafe {
        let lalt_down = (GetAsyncKeyState(VK_LMENU.0 as i32) as u16 & 0x8000) != 0;
        if !lalt_down {
            return false;
        }
        let ralt_down = (GetAsyncKeyState(VK_RMENU.0 as i32) as u16 & 0x8000) != 0;
        let ctrl_down = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        is_pure_left_alt_drag(true, ralt_down, ctrl_down)
    }
}

unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: When `code >= 0`, `WH_MOUSE_LL` guarantees `lparam` points to a valid
    // `MSLLHOOKSTRUCT` for this hook callback; all Win32 queries are non-blocking and stack-buffered.
    unsafe {
        if code >= 0 && lparam.0 != 0 {
            let msg = wparam.0 as u32;

            // <50ns lock-free fast-path: normal WM_MOUSEMOVE (and wheel/aux events) bypass ALL
            // GetAsyncKeyState syscalls and mutexes when no Left-Alt drag is active!
            if is_mouse_move_fast_path_bypass(msg, ALT_DRAG_ACTIVE.load(Ordering::Relaxed)) {
                return CallNextHookEx(None, code, wparam, lparam);
            }
            if msg != WM_MOUSEMOVE
                && msg != WM_LBUTTONDOWN
                && msg != WM_RBUTTONDOWN
                && msg != WM_LBUTTONUP
                && msg != WM_RBUTTONUP
            {
                return CallNextHookEx(None, code, wparam, lparam);
            }

            let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);

            // 0. Read-only click observation while a Crown popup is open (NEVER swallows the click!).
            //    Allows 1-click outside-dismiss even when Windows Foreground Lock blocked SetForegroundWindow!
            if (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN)
                && WATCH_EXTERNAL_CLICKS.load(Ordering::Relaxed)
            {
                if let Some(guard) = EVENT_TX.try_lock() {
                    if let Some(tx) = guard.as_ref() {
                        let _ = tx.try_send(ShellHookEvent::ExternalMouseClick {
                            px: info.pt.x,
                            py: info.pt.y,
                        });
                        post_wake_ui(MOUSE_WAKE_HWND.load(Ordering::Relaxed));
                    }
                }
            }

            // 1. Shift+Drag drop detection for Snap Zones (non-blocking, NEVER swallows WM_LBUTTONUP!)
            if msg == WM_LBUTTONUP && SHIFT_DRAG_HWND.load(Ordering::Relaxed) != 0 {
                let drag_hwnd = SHIFT_DRAG_HWND.swap(0, Ordering::Relaxed);
                if drag_hwnd != 0 && SNAP_ZONES_ENABLED.load(Ordering::Relaxed) {
                    let shift_down = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                    if let Some(guard) = EVENT_TX.try_lock() {
                        if let Some(tx) = guard.as_ref() {
                            if shift_down {
                                let _ = tx.try_send(ShellHookEvent::ShiftDragDropped {
                                    hwnd: drag_hwnd,
                                    px: info.pt.x,
                                    py: info.pt.y,
                                });
                            } else {
                                let _ =
                                    tx.try_send(ShellHookEvent::MoveSizeEnded { hwnd: drag_hwnd });
                            }
                            post_wake_ui(MOUSE_WAKE_HWND.load(Ordering::Relaxed));
                        }
                    }
                }
            }

            // 2. Industrial-safe Left-Alt+Drag ONLY (STRICTLY excludes Turkish AltGr / VK_RMENU & Ctrl+Alt!).
            //    ZERO blocking SetWindowPos inside WH_MOUSE_LL; NEVER swallows clicks if AltGr/Ctrl is active!
            if ALT_DRAG_ENABLED.load(Ordering::Relaxed) {
                match msg {
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                        if is_pure_left_alt_now() {
                            let target =
                                windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(info.pt);
                            let root = GetAncestor(target, GA_ROOT);
                            if !root.0.is_null() && !IsZoomed(root).as_bool() {
                                let mut pid = 0u32;
                                GetWindowThreadProcessId(root, Some(&mut pid));
                                if pid != 0 && pid != std::process::id() {
                                    let mut cls_buf = [0u16; 64];
                                    let clen = GetClassNameW(root, &mut cls_buf) as usize;
                                    let cls = String::from_utf16_lossy(&cls_buf[..clen]);
                                    if !is_forbidden_alt_drag_class(&cls) {
                                        let mut rc = RECT::default();
                                        if GetWindowRect(root, &mut rc).is_ok() {
                                            // Never intercept Left-Alt+Click on borderless fullscreen windows/games!
                                            let hmon =
                                                MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST);
                                            let mut mi = MONITORINFO {
                                                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                                                ..Default::default()
                                            };
                                            let is_fullscreen = GetMonitorInfoW(hmon, &mut mi)
                                                .as_bool()
                                                && rc.left <= mi.rcMonitor.left + 2
                                                && rc.top <= mi.rcMonitor.top + 2
                                                && rc.right >= mi.rcMonitor.right - 2
                                                && rc.bottom >= mi.rcMonitor.bottom - 2;
                                            if !is_fullscreen
                                                && !is_target_uipi_blocked_for_alt_drag(pid)
                                            {
                                                if let Some(mut st) = ALT_STATE.try_lock() {
                                                    let btn =
                                                        if msg == WM_LBUTTONDOWN { 1 } else { 2 };
                                                    st.begin(
                                                        btn,
                                                        root.0 as isize,
                                                        info.pt.x,
                                                        info.pt.y,
                                                        rc,
                                                    );
                                                    sync_alt_atomics(&st);
                                                    return LRESULT(1);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    WM_MOUSEMOVE => {
                        let pure_left_alt = is_pure_left_alt_now();
                        if let Some(mut st) = ALT_STATE.try_lock() {
                            let btn_still_down = match st.mode {
                                1 => (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0,
                                2 => (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0,
                                _ => false,
                            };
                            let prev_tick = LAST_ALT_MOVE_TICK.load(Ordering::Relaxed);
                            match st.step_move(
                                info.pt.x,
                                info.pt.y,
                                info.time,
                                prev_tick,
                                pure_left_alt,
                                btn_still_down,
                            ) {
                                AltMoveStep::Inactive | AltMoveStep::Cancelled => {
                                    sync_alt_atomics(&st);
                                }
                                AltMoveStep::Throttled => {}
                                AltMoveStep::Move {
                                    hwnd: drag_hwnd,
                                    rect: [nx, ny, nw, nh],
                                } => {
                                    LAST_ALT_MOVE_TICK.store(info.time, Ordering::Relaxed);
                                    drop(st);
                                    // Dispatch window move off the WH_MOUSE_LL hook thread (<1 µs hook return!)
                                    if let Some(guard) = EVENT_TX.try_lock() {
                                        if let Some(tx) = guard.as_ref() {
                                            let _ = tx.try_send(ShellHookEvent::AltDragMove {
                                                hwnd: drag_hwnd,
                                                x: nx,
                                                y: ny,
                                                w: nw,
                                                h: nh,
                                            });
                                            post_wake_ui(MOUSE_WAKE_HWND.load(Ordering::Relaxed));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    WM_LBUTTONUP | WM_RBUTTONUP
                        if ALT_DRAG_ACTIVE.load(Ordering::Relaxed)
                            || ALT_SWALLOWED_BTN.load(Ordering::Relaxed) != 0 =>
                    {
                        if let Some(mut st) = ALT_STATE.try_lock() {
                            let up_btn = if msg == WM_LBUTTONUP { 1 } else { 2 };
                            let swallow = st.handle_button_up(up_btn, || is_pure_left_alt_now());
                            sync_alt_atomics(&st);
                            if swallow {
                                return LRESULT(1);
                            }
                        }
                    }
                    _ => {}
                }
            } else if ALT_DRAG_ACTIVE.load(Ordering::Relaxed)
                || ALT_SWALLOWED_BTN.load(Ordering::Relaxed) != 0
            {
                if let Some(mut st) = ALT_STATE.try_lock() {
                    st.reset_all();
                    sync_alt_atomics(&st);
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// Global Hotkey IDs registered on Aurora's primary message HWND.
pub const HOTKEY_OMNI_SEARCH: i32 = 0xA001;
pub const HOTKEY_CROWN_DECK: i32 = 0xA002;
pub const HOTKEY_OCR_SNIP: i32 = 0xA003;
pub const HOTKEY_EYEDROPPER: i32 = 0xA004;
pub const HOTKEY_GIF_RECORDER: i32 = 0xA005;

pub fn register_aurora_hotkeys(hwnd: HWND, omni_preset: &str) -> Vec<(&'static str, bool)> {
    unregister_aurora_hotkeys(hwnd);
    // SAFETY: Registers process-owned global hotkeys on Aurora's UI message HWND.
    unsafe {
        let (mods, vk): (HOT_KEY_MODIFIERS, u32) = match omni_preset {
            "Ctrl+Space" => (MOD_CONTROL | MOD_NOREPEAT, 0x20),
            "Ctrl+Shift+Space" => (MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x20),
            _ => (MOD_ALT | MOD_NOREPEAT, 0x20),
        };
        let r_omni = RegisterHotKey(hwnd, HOTKEY_OMNI_SEARCH, mods, vk).is_ok();
        let r_deck = RegisterHotKey(
            hwnd,
            HOTKEY_CROWN_DECK,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'A' as u32,
        )
        .is_ok();
        let r_ocr = RegisterHotKey(
            hwnd,
            HOTKEY_OCR_SNIP,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'S' as u32,
        )
        .is_ok();
        let r_eye = RegisterHotKey(
            hwnd,
            HOTKEY_EYEDROPPER,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'C' as u32,
        )
        .is_ok();
        let (gif_label, r_gif) = if RegisterHotKey(
            hwnd,
            HOTKEY_GIF_RECORDER,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'R' as u32,
        )
        .is_ok()
        {
            ("GifRec", true)
        } else if RegisterHotKey(
            hwnd,
            HOTKEY_GIF_RECORDER,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'R' as u32,
        )
        .is_ok()
        {
            ("GifRec(Ctrl+Alt+Shift+R)", true)
        } else {
            ("GifRec", false)
        };
        vec![
            ("OmniSearch", r_omni),
            ("CrownDeck", r_deck),
            ("OCR", r_ocr),
            ("Eyedropper", r_eye),
            (gif_label, r_gif),
        ]
    }
}

/// Pure helper evaluating Windows clipboard sensitivity exclusion semantics:
/// `ExcludeClipboardContentFromMonitorProcessing` presence OR `CanIncludeInClipboardHistory == 0`.
pub fn is_clipboard_history_value_excluded(
    exclude_monitor_present: bool,
    can_include_history_dword: Option<u32>,
) -> bool {
    exclude_monitor_present || matches!(can_include_history_dword, Some(0))
}

/// Checks Windows clipboard privacy markers (`ExcludeClipboardContentFromMonitorProcessing` and
/// `CanIncludeInClipboardHistory`) so password managers and sensitive copies are never captured into
/// `clipboard_vault.db`.
pub fn clipboard_has_excluded_format() -> bool {
    // SAFETY: Queries standard registered Windows clipboard privacy formats read-only; if the
    // clipboard is opened to inspect `CanIncludeInClipboardHistory`, `GlobalUnlock` and
    // `CloseClipboard` run before returning.
    unsafe {
        let fmt_exclude =
            RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if fmt_exclude != 0 && IsClipboardFormatAvailable(fmt_exclude).is_ok() {
            return true;
        }
        let fmt_history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if fmt_history != 0 && IsClipboardFormatAvailable(fmt_history).is_ok() {
            let can_include = if crate::productivity::open_clipboard_retry() {
                let val = GetClipboardData(fmt_history).ok().and_then(|h| {
                    let hglob = HGLOBAL(h.0);
                    if GlobalSize(hglob) < std::mem::size_of::<u32>() {
                        return None;
                    }
                    let ptr = GlobalLock(hglob) as *const u32;
                    if ptr.is_null() {
                        return None;
                    }
                    let dword = std::ptr::read_unaligned(ptr);
                    let _ = GlobalUnlock(hglob);
                    Some(dword)
                });
                let _ = CloseClipboard();
                val.unwrap_or(0)
            } else {
                0
            };
            return is_clipboard_history_value_excluded(false, Some(can_include));
        }
        false
    }
}

/// Returns true ONLY for pure Left-Alt drag — strictly excluding Turkish `AltGr` (`VK_RMENU`)
/// and `Ctrl+Alt` chords so typing `@`, `{`, `}`, `[`, `]`, `\` can NEVER hijack mouse clicks!
pub fn is_pure_left_alt_drag(lalt_down: bool, ralt_down: bool, ctrl_down: bool) -> bool {
    lalt_down && !ralt_down && !ctrl_down
}

/// System desktop, taskbar, popup-menu, Alt+Tab switcher, and language-bar classes that Alt+Drag must NEVER intercept.
pub fn is_forbidden_alt_drag_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "MultitaskingViewFrame"
            | "XamlExplorerHostIslandWindow"
            | "Windows.UI.Core.CoreWindow"
            | "TaskListThumbnailWnd"
            | "ForegroundStaging"
            | "ApplicationManager_DesktopShellWindow"
            | "Shell_InputSwitchTopLevelWindow"
            | "#32768"
            | "tooltips_class32"
    )
}

/// Returns true if `hwnd_raw` is `owner` itself or an owned popup (such as a WebView2 `<select>` or
/// `<input type="color">` picker spawned from `owner`).
pub fn is_window_owned_by(hwnd_raw: isize, owner: HWND) -> bool {
    if hwnd_raw == 0 || owner.0.is_null() {
        return false;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    if hwnd == owner {
        return true;
    }
    // SAFETY: `GetAncestor` and `GetWindow` safely handle arbitrary window handles read-only.
    unsafe {
        if GetAncestor(hwnd, GA_ROOTOWNER) == owner {
            return true;
        }
        GetWindow(hwnd, GW_OWNER)
            .map(|o| o == owner)
            .unwrap_or(false)
    }
}

/// Returns true if screen point `(px, py)` hits `owner` itself or any owned child/popup of `owner`.
pub fn is_point_inside_window_or_owned(px: i32, py: i32, owner: HWND) -> bool {
    if owner.0.is_null() {
        return false;
    }
    // SAFETY: `WindowFromPoint` and `GetAncestor` are read-only Win32 window queries.
    unsafe {
        let hit = windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(POINT { x: px, y: py });
        if hit.0.is_null() {
            return false;
        }
        if hit == owner {
            return true;
        }
        let root = GetAncestor(hit, GA_ROOT);
        if root == owner || is_window_owned_by(root.0 as isize, owner) {
            return true;
        }
        // Also cover in-process child windows of owner (e.g. WebView2 Chrome_WidgetWin_0)
        GetAncestor(hit, GA_ROOTOWNER) == owner
    }
}

/// Resolves the actual activatable window target: if `hwnd` has a visible, enabled modal popup
/// (e.g. Java `SunAwtDialog` owned by `SunAwtFrame`), returns that popup instead of the blocked parent.
pub fn resolve_active_popup_target(hwnd: HWND) -> HWND {
    // SAFETY: Validates `hwnd` and its popup with `IsWindow` before querying visibility/enabled state.
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return hwnd;
        }
        let popup = GetLastActivePopup(hwnd);
        if !popup.0.is_null()
            && popup != hwnd
            && IsWindow(popup).as_bool()
            && IsWindowVisible(popup).as_bool()
            && IsWindowEnabled(popup).as_bool()
        {
            return popup;
        }
        hwnd
    }
}

const VK_MENU_MASK: u16 = 0xE8;

/// Builds a balanced 4-event `[VK_MENU DOWN, 0xE8 DOWN, 0xE8 UP, VK_MENU UP]` sequence.
/// Injecting this only when Windows 11 Foreground Lock resists `SetForegroundWindow` satisfies the
/// kernel's foreground-unlock input check without activating any menu bar in the prior window or
/// calling deadlock-prone `AttachThreadInput`.
pub(crate) fn build_foreground_unlock_inputs() -> [INPUT; 4] {
    let mk = |vk: u16, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    [
        mk(VK_MENU.0, Default::default()),
        mk(VK_MENU_MASK, Default::default()),
        mk(VK_MENU_MASK, KEYEVENTF_KEYUP),
        mk(VK_MENU.0, KEYEVENTF_KEYUP),
    ]
}

#[inline]
pub(crate) fn should_run_foreground_unlock(
    is_already_foreground: bool,
    target_hung: bool,
    modifier_physically_down: bool,
) -> bool {
    !is_already_foreground && !target_hung && !modifier_physically_down
}

unsafe fn any_modifier_physically_down() -> bool {
    [
        VK_CONTROL.0 as i32,
        VK_MENU.0 as i32,
        VK_SHIFT.0 as i32,
        VK_LWIN.0 as i32,
        VK_RWIN.0 as i32,
    ]
    .into_iter()
    .any(|vk| {
        // SAFETY: `GetAsyncKeyState` takes plain virtual-key integer constants.
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    })
}

/// 5-Stage Deadlock-Free Industrial Foreground & Z-Order Engine (v8.3.4):
/// - NEVER calls `AttachThreadInput`, so foreign Electron/Java/UWP queues can NEVER deadlock!
/// - Resolves active modal popups (`GetLastActivePopup`, fixes Java `SunAwtFrame` + `SunAwtDialog`).
/// - Restores iconic windows & lifts healthy non-topmost Z-order SYNCHRONOUSLY (`ShowWindow` /
///   `SetWindowPos` without `SWP_ASYNCWINDOWPOS`) so later `BringWindowToTop` / `SetForegroundWindow`
///   never race ahead of restore, while preserving `WS_EX_TOPMOST` windows in the topmost band.
/// - Falls back to menu-masked `SendInput` (`VK_MENU` + `0xE8`) + `SwitchToThisWindow(target, true)`
///   ONLY if Windows Foreground Lock (`WS_EX_NOACTIVATE` Dock clicks) still rejects activation.
pub fn force_foreground_window(hwnd: HWND) {
    // SAFETY: Validates `hwnd` and resolved modal popup via `IsWindow` before performing non-deadlocking
    // restore, Z-order lift, foreground transfer, and balanced 4-event `SendInput` fallback.
    unsafe {
        if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return;
        }

        let target = resolve_active_popup_target(hwnd);
        let hwnd_hung = target != hwnd && IsHungAppWindow(hwnd).as_bool();
        let target_hung = IsHungAppWindow(target).as_bool();

        // Stage 1: Restore iconic windows synchronously when healthy (so Z-lift & focus never race restore)
        if target != hwnd && IsIconic(hwnd).as_bool() {
            if hwnd_hung {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
        }
        if IsIconic(target).as_bool() {
            if target_hung {
                let _ = ShowWindowAsync(target, SW_RESTORE);
            } else {
                let _ = ShowWindow(target, SW_RESTORE);
            }
        } else if !IsWindowVisible(target).as_bool() {
            if target_hung {
                let _ = ShowWindowAsync(target, SW_SHOW);
            } else {
                let _ = ShowWindow(target, SW_SHOW);
            }
        }

        // Stage 2: Grant explicit foreground transfer permission to target PID + ASFW_ANY
        let mut target_pid = 0u32;
        GetWindowThreadProcessId(target, Some(&mut target_pid));
        if target_pid != 0 {
            let _ = AllowSetForegroundWindow(target_pid);
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);

        // Stage 3: Synchronous physical Z-order elevation bump for healthy windows;
        // hung windows keep SWP_ASYNCWINDOWPOS, and WS_EX_TOPMOST windows NEVER get stripped with HWND_NOTOPMOST.
        let lift_z_order = |w: HWND| {
            if w.0.is_null() || !IsWindow(w).as_bool() {
                return;
            }
            let hung = IsHungAppWindow(w).as_bool();
            let base_flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let flags = if hung {
                base_flags | SWP_ASYNCWINDOWPOS
            } else {
                base_flags
            };
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            let was_topmost = (ex & WS_EX_TOPMOST.0) != 0;
            if was_topmost {
                let _ = SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, flags);
            } else {
                let topmost_ok = SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, flags).is_ok();
                if topmost_ok {
                    let _ = SetWindowPos(w, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                }
            }
        };

        if target != hwnd {
            lift_z_order(hwnd);
        }
        lift_z_order(target);

        // Stage 4: Standard activation & Z-top bring
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);

        // Stage 5: SwitchToThisWindow + menu-masked SendInput unlock if Foreground Lock resisted
        if GetForegroundWindow() != target {
            SwitchToThisWindow(target, true);
            let _ = BringWindowToTop(target);
            let _ = SetForegroundWindow(target);
        }
        if should_run_foreground_unlock(
            GetForegroundWindow() == target,
            target_hung,
            any_modifier_physically_down(),
        ) {
            let seq = build_foreground_unlock_inputs();
            let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
            let _ = BringWindowToTop(target);
            let _ = SetForegroundWindow(target);
            if GetForegroundWindow() != target {
                SwitchToThisWindow(target, true);
            }
        }
    }
}

pub fn unregister_aurora_hotkeys(hwnd: HWND) {
    // SAFETY: Unregisters Aurora's fixed set of hotkey IDs from `hwnd`.
    unsafe {
        for id in [
            HOTKEY_OMNI_SEARCH,
            HOTKEY_CROWN_DECK,
            HOTKEY_OCR_SNIP,
            HOTKEY_EYEDROPPER,
            HOTKEY_GIF_RECORDER,
        ] {
            let _ = UnregisterHotKey(hwnd, id);
        }
    }
}

/// Extracts dropped file paths from a `WM_DROPFILES` handle cleanly.
pub fn extract_dropped_files(hdrop: HDROP) -> Vec<String> {
    let mut out = Vec::new();
    // SAFETY: Queries file count and UTF-16 paths from `WM_DROPFILES` `hdrop` into right-sized
    // `Vec<u16>` buffers, then releases `hdrop` with `DragFinish`.
    unsafe {
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        if count != u32::MAX {
            for i in 0..count.min(4096) {
                let len = DragQueryFileW(hdrop, i, None) as usize;
                if len > 0 && len < 32_768 {
                    let mut buf = vec![0u16; len + 1];
                    let copied = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
                    let s = String::from_utf16_lossy(&buf[..copied]);
                    if !s.is_empty() {
                        out.push(s);
                    }
                }
            }
        }
        DragFinish(hdrop);
    }
    out
}

const MAX_DWM_LIVE_SLOTS: usize = 6;

struct DwmSlotHost {
    hwnd: HWND,
    thumb: isize,
    source_hwnd: isize,
}

impl DwmSlotHost {
    fn create() -> Option<Self> {
        // SAFETY: Registers the preview window class once, creates a non-activating click-through
        // rounded popup window, and destroys the owned `HWND` in `Drop`.
        unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let cls = w!("AuroraDwmLivePreviewV3");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(preview_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT
                    | WS_EX_LAYERED,
                cls,
                w!("Aurora Live Preview"),
                WS_POPUP,
                0,
                0,
                260,
                160,
                None,
                None,
                hinst,
                None,
            )
            .ok()?;

            // SAFETY: `hwnd` is a newly created `WS_EX_LAYERED | WS_EX_TRANSPARENT` popup; setting
            // `LWA_ALPHA = 255` preserves full DWM thumbnail clarity while making the window 100%
            // click-through so `WindowHub` cards underneath receive clicks directly.
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);

            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
            Some(Self {
                hwnd,
                thumb: 0,
                source_hwnd: 0,
            })
        }
    }

    fn show(&mut self, source_hwnd: isize, target_rect: PhysicalRect) {
        if source_hwnd == 0 || target_rect.width <= 0 || target_rect.height <= 0 {
            self.hide();
            return;
        }
        // SAFETY: Manages DWM thumbnail registration owned by `self.thumb` and positions `self.hwnd`.
        unsafe {
            if self.source_hwnd != source_hwnd {
                if self.thumb != 0 {
                    let _ = DwmUnregisterThumbnail(self.thumb);
                    self.thumb = 0;
                }
                if let Ok(t) = DwmRegisterThumbnail(self.hwnd, HWND(source_hwnd as *mut _)) {
                    self.thumb = t;
                    self.source_hwnd = source_hwnd;
                } else {
                    self.hide();
                    return;
                }
            }

            let src_sz = DwmQueryThumbnailSourceSize(self.thumb).unwrap_or(SIZE {
                cx: target_rect.width,
                cy: target_rect.height,
            });
            let pad = 2;
            let inner_w = (target_rect.width - pad * 2).max(32);
            let inner_h = (target_rect.height - pad * 2).max(24);
            let (dst_w, dst_h) = if src_sz.cx > 0 && src_sz.cy > 0 {
                let s = (inner_w as f32 / src_sz.cx as f32).min(inner_h as f32 / src_sz.cy as f32);
                ((src_sz.cx as f32 * s) as i32, (src_sz.cy as f32 * s) as i32)
            } else {
                (inner_w, inner_h)
            };
            let ox = (target_rect.width - dst_w) / 2;
            let oy = (target_rect.height - dst_h) / 2;

            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_RECTDESTINATION
                    | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT {
                    left: ox,
                    top: oy,
                    right: ox + dst_w,
                    bottom: oy + dst_h,
                },
                rcSource: RECT::default(),
                opacity: 250,
                fVisible: BOOL(1),
                fSourceClientAreaOnly: BOOL(0),
            };
            let _ = DwmUpdateThumbnailProperties(self.thumb, &props);
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                target_rect.x,
                target_rect.y,
                target_rect.width,
                target_rect.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    fn hide(&mut self) {
        // SAFETY: Unregisters any active owned DWM thumbnail handle and hides `self.hwnd`.
        unsafe {
            if self.thumb != 0 {
                let _ = DwmUnregisterThumbnail(self.thumb);
                self.thumb = 0;
            }
            self.source_hwnd = 0;
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for DwmSlotHost {
    fn drop(&mut self) {
        self.hide();
        // SAFETY: Destroys the popup `HWND` exclusively owned by this `DwmSlotHost`.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Hardware-composited DWM Live Thumbnail preview pool (`DwmRegisterThumbnail`) for hovering
/// over Dock icons — mounts up to 6 simultaneous real-time GPU window reflections at ZERO CPU cost!
pub struct DwmLivePreviewWindow {
    slots: Vec<DwmSlotHost>,
}

impl DwmLivePreviewWindow {
    pub fn create() -> Option<Self> {
        let first = DwmSlotHost::create()?;
        Some(Self { slots: vec![first] })
    }

    pub fn show(&mut self, source_hwnd: isize, target_rect: PhysicalRect) {
        self.show_many(&[(source_hwnd, target_rect)]);
    }

    /// Mounts live hardware DWM thumbnails for every `(source_hwnd, target_rect)` slot
    /// simultaneously (up to [`MAX_DWM_LIVE_SLOTS`]), hiding any unused pool entries.
    pub fn show_many(&mut self, targets: &[(isize, PhysicalRect)]) {
        let valid_count = targets.len().min(MAX_DWM_LIVE_SLOTS);
        while self.slots.len() < valid_count {
            let Some(host) = DwmSlotHost::create() else {
                break;
            };
            self.slots.push(host);
        }
        let mut active = 0usize;
        for &(source_hwnd, target_rect) in targets.iter().take(self.slots.len()) {
            if let Some(slot) = self.slots.get_mut(active) {
                if source_hwnd != 0 && target_rect.width > 0 && target_rect.height > 0 {
                    slot.show(source_hwnd, target_rect);
                    active += 1;
                }
            }
        }
        for slot in &mut self.slots[active..] {
            slot.hide();
        }
    }

    pub fn hide(&mut self) {
        for slot in &mut self.slots {
            slot.hide();
        }
    }
}

impl Drop for DwmLivePreviewWindow {
    fn drop(&mut self) {
        self.hide();
        self.slots.clear();
    }
}

unsafe extern "system" fn preview_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // SAFETY: Delegates non-hit-test preview window messages to standard Win32 `DefWindowProcW`.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_move_fast_path_bypasses_when_alt_drag_idle() {
        assert!(is_mouse_move_fast_path_bypass(WM_MOUSEMOVE, false));
        assert!(!is_mouse_move_fast_path_bypass(WM_MOUSEMOVE, true));
        assert!(!is_mouse_move_fast_path_bypass(WM_LBUTTONDOWN, false));
        assert!(!is_mouse_move_fast_path_bypass(WM_LBUTTONUP, false));
        assert!(!is_mouse_move_fast_path_bypass(WM_RBUTTONDOWN, false));
        assert!(!is_mouse_move_fast_path_bypass(WM_RBUTTONUP, false));
    }

    #[test]
    fn alt_drag_state_transitions_and_swallow_preservation() {
        let mut st = AltDragState::default();
        let rc = RECT {
            left: 100,
            top: 200,
            right: 600,
            bottom: 500,
        };

        // Idle move -> inactive
        assert_eq!(
            st.step_move(110, 210, 1000, 0, false, false),
            AltMoveStep::Inactive
        );

        // Start Left-Alt + LMB move
        st.begin(1, 0x1234, 150, 250, rc);
        assert_eq!(st.mode, 1);
        assert_eq!(st.swallowed_btn, 1);

        // Move within 8ms throttle window -> Throttled
        assert_eq!(
            st.step_move(170, 280, 1004, 1000, true, true),
            AltMoveStep::Throttled
        );

        // Move after >=8ms -> Move rect shifted by (+20, +30)
        assert_eq!(
            st.step_move(170, 280, 1010, 1000, true, true),
            AltMoveStep::Move {
                hwnd: 0x1234,
                rect: [120, 230, 500, 300]
            }
        );

        // Releasing Alt before LMB stops active dragging, but preserves swallowed_btn=1
        assert_eq!(
            st.step_move(180, 290, 1020, 1010, false, true),
            AltMoveStep::Cancelled
        );
        assert_eq!(st.mode, 0);
        assert_eq!(st.hwnd, 0);
        assert_eq!(st.swallowed_btn, 1);

        // Unrelated RMB up does not clear LMB swallow
        assert!(!st.handle_button_up(2, || false));
        assert_eq!(st.swallowed_btn, 1);

        // Matching LMB up IS swallowed and resets state completely
        assert!(st.handle_button_up(1, || false));
        assert_eq!(st.mode, 0);
        assert_eq!(st.swallowed_btn, 0);
        assert_eq!(st.hwnd, 0);
    }

    #[test]
    fn alt_drag_resize_clamps_minimum_window_size() {
        let mut st = AltDragState::default();
        let rc = RECT {
            left: 50,
            top: 60,
            right: 350,
            bottom: 260,
        }; // 300x200
        st.begin(2, 0xABCD, 340, 250, rc);

        assert_eq!(
            st.step_move(140, 50, 200, 100, true, true),
            AltMoveStep::Move {
                hwnd: 0xABCD,
                rect: [50, 60, 240, 160]
            }
        );

        // Releasing button during move clears both mode and swallowed_btn
        assert_eq!(
            st.step_move(140, 50, 220, 200, true, false),
            AltMoveStep::Cancelled
        );
        assert_eq!(st.mode, 0);
        assert_eq!(st.swallowed_btn, 0);
    }

    #[test]
    fn dynamic_mouse_hook_gating_flags() {
        assert!(!should_install_mouse_hook_for_flags(false, false, false));
        assert!(should_install_mouse_hook_for_flags(true, false, false));
        assert!(should_install_mouse_hook_for_flags(false, true, false));
        assert!(should_install_mouse_hook_for_flags(false, false, true));
        assert!(should_install_mouse_hook_for_flags(true, true, true));
    }

    #[test]
    fn shell_event_hooks_install_toggle_and_drop_cleanly() {
        let (tx, _rx) = crossbeam_channel::bounded(8);
        set_alt_drag_enabled(false);
        set_snap_zones_enabled(false);
        set_watch_external_clicks(false);

        let hooks = ShellEventHooks::install(tx, 0);
        assert!(
            hooks.mouse_hook_ok,
            "aurora-mouse-hook thread must start cleanly"
        );

        // Dynamically toggle hook installation on and back off
        set_watch_external_clicks(true);
        set_alt_drag_enabled(true);
        set_snap_zones_enabled(true);
        set_watch_external_clicks(false);
        set_alt_drag_enabled(false);
        set_snap_zones_enabled(false);

        drop(hooks);
        // Restore defaults
        set_alt_drag_enabled(true);
        set_snap_zones_enabled(true);
    }

    #[test]
    fn foreground_unlock_inputs_emit_balanced_menu_masked_alt_sequence() {
        let seq = build_foreground_unlock_inputs();
        for inp in &seq {
            assert_eq!(inp.r#type, INPUT_KEYBOARD);
        }
        // SAFETY: All 4 `INPUT` elements were initialized with `r#type == INPUT_KEYBOARD` (`ki` active).
        unsafe {
            assert_eq!(seq[0].Anonymous.ki.wVk, VK_MENU);
            assert_eq!(seq[0].Anonymous.ki.dwFlags, Default::default());
            assert_eq!(seq[1].Anonymous.ki.wVk, VIRTUAL_KEY(VK_MENU_MASK));
            assert_eq!(seq[1].Anonymous.ki.dwFlags, Default::default());
            assert_eq!(seq[2].Anonymous.ki.wVk, VIRTUAL_KEY(VK_MENU_MASK));
            assert_eq!(seq[2].Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
            assert_eq!(seq[3].Anonymous.ki.wVk, VK_MENU);
            assert_eq!(seq[3].Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
        }

        // Stage 5 unlock only fires when not already foreground, target is responsive, and no modifier is held.
        assert!(should_run_foreground_unlock(false, false, false));
        assert!(!should_run_foreground_unlock(true, false, false));
        assert!(!should_run_foreground_unlock(false, true, false));
        assert!(!should_run_foreground_unlock(false, false, true));
    }

    #[test]
    fn clipboard_exclusion_helper_respects_monitor_exclude_and_history_dword() {
        assert!(is_clipboard_history_value_excluded(true, None));
        assert!(is_clipboard_history_value_excluded(true, Some(1)));
        assert!(is_clipboard_history_value_excluded(false, Some(0)));
        assert!(!is_clipboard_history_value_excluded(false, Some(1)));
        assert!(!is_clipboard_history_value_excluded(false, None));
        // Smoke-check live Win32 clipboard API call never panics
        let _ = clipboard_has_excluded_format();
    }

    #[test]
    fn uipi_elevation_check_handles_invalid_and_self_pids_safely() {
        assert!(!is_target_uipi_blocked_for_alt_drag(0));
        if !is_self_process_elevated() {
            assert!(!is_target_uipi_blocked_for_alt_drag(std::process::id()));
        }
    }

    #[test]
    fn fg_location_change_bypasses_throttle_on_fullscreen_size_jump() {
        let hwnd = 0x1234isize;
        let restored = [100, 100, 1380, 820];
        let moved = [110, 105, 1390, 825];
        let fullscreen = [0, 0, 2560, 1440];
        let shrunk = [0, 0, 2560, 1384]; // 56px delta (< 120px)

        // Identical rect never emits
        assert!(!should_emit_fg_location_change(
            500, hwnd, restored, hwnd, restored
        ));
        // Small move within 120ms window is throttled
        assert!(!should_emit_fg_location_change(
            15, hwnd, restored, hwnd, moved
        ));
        // Small move after 120ms emits
        assert!(should_emit_fg_location_change(
            125, hwnd, restored, hwnd, moved
        ));
        // Sudden size jump (Chromium SC_RESTORE -> fullscreen 5ms later) bypasses throttle
        assert!(should_emit_fg_location_change(
            5, hwnd, restored, hwnd, fullscreen
        ));
        // Small resize within 120ms is still throttled
        assert!(!should_emit_fg_location_change(
            5, hwnd, fullscreen, hwnd, shrunk
        ));
        // New foreground HWND bypasses throttle immediately
        assert!(should_emit_fg_location_change(
            5, hwnd, restored, 0x5678, restored
        ));
    }

    #[test]
    fn normal_clicks_and_popup_menus_are_never_swallowed_by_alt_drag_state() {
        assert!(is_forbidden_alt_drag_class("#32768"));
        assert!(is_forbidden_alt_drag_class("tooltips_class32"));
        let mut st = AltDragState::default();
        // Idle state NEVER swallows normal LMB/RMB button-up events!
        assert!(!st.handle_button_up(1, || false));
        assert!(!st.handle_button_up(2, || false));
        assert!(!st.handle_button_up(1, || true));
        assert!(!st.handle_button_up(2, || true));
    }

    #[test]
    fn dwm_live_preview_wnd_proc_is_strictly_click_through_and_no_activate() {
        // SAFETY: `WM_NCHITTEST` and `WM_MOUSEACTIVATE` short-circuit before calling Win32 APIs.
        unsafe {
            assert_eq!(
                preview_wnd_proc(HWND::default(), WM_NCHITTEST, WPARAM(0), LPARAM(0)),
                LRESULT(HTTRANSPARENT as isize)
            );
            assert_eq!(
                preview_wnd_proc(HWND::default(), WM_MOUSEACTIVATE, WPARAM(0), LPARAM(0)),
                LRESULT(MA_NOACTIVATE as isize)
            );
        }
    }
}
