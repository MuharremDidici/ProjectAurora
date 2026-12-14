use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use anyhow::{anyhow, Context, Result};
use aurora_core::PhysicalRect;
use aurora_win32::{force_foreground_window, is_window_owned_by, post_wake_ui, WM_AURORA_WAKE};
use crossbeam_channel::Sender;
use serde_json::Value;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
    ICoreWebView2File, ICoreWebView2Settings3, ICoreWebView2WebMessageReceivedEventArgs2,
    ICoreWebView2_19, ICoreWebView2_3, COREWEBVIEW2_COLOR,
    COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED,
};
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    CoreWebView2EnvironmentOptions, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler,
    WebMessageReceivedEventHandler,
};
use windows::core::{w, Interface, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY, DWM_BB_BLURREGION,
    DWM_BB_ENABLE, DWM_BLURBEHIND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CombineRgn, CreateRectRgn, DeleteObject, EndPaint, FillRect, GetStockObject,
    RedrawWindow, SetWindowRgn, BLACK_BRUSH, HBRUSH, HRGN, PAINTSTRUCT, RDW_ALLCHILDREN,
    RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW, RGN_OR,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
    POWERBROADCAST_SETTING,
};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::WinRT::EventRegistrationToken;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, DestroyWindow, GetForegroundWindow,
    GetWindowLongPtrW, IsIconic, IsWindow, IsWindowVisible, LoadCursorW, RegisterClassW,
    RegisterShellHookWindow, RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, DEVICE_NOTIFY_WINDOW_HANDLE, GWLP_USERDATA, GWL_EXSTYLE,
    HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WA_INACTIVE, WINDOWPOS, WM_ACTIVATE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ERASEBKGND, WM_HOTKEY, WM_MOUSEACTIVATE, WM_PAINT, WM_WINDOWPOSCHANGING, WNDCLASSW,
    WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_THEMECHANGED: u32 = 0x031A;
const WM_DWMCOMPOSITIONCHANGED: u32 = 0x031E;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
const GUID_SESSION_DISPLAY_STATUS: GUID = GUID::from_u128(0x2b84c20e_ad23_4ddf_93db_05ffbd7efca5);

#[derive(Debug, Clone)]
pub enum SurfaceMessage {
    Ready {
        surface_id: usize,
        source: &'static str,
    },
    Diag {
        surface_id: usize,
        detail: String,
    },
    ProcessFailed {
        surface_id: usize,
        reason: String,
    },
    BridgeAction {
        monitor_id: String,
        payload: Value,
        dropped_files: Vec<String>,
    },
    Hotkey {
        id: i32,
    },
    Deactivated {
        surface_id: usize,
    },
    WindowFlashed {
        hwnd: isize,
    },
    DisplayChanged,
    PowerChanged,
    PowerResumed,
    SessionUnlocked,
    CompositorReset,
    ClipboardChanged,
    TaskbarRecreated,
}

#[derive(Debug, Clone, Copy)]
struct DipRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RgnState {
    Empty,
    FullCanvas,
    Rects(Vec<(i32, i32, i32, i32)>),
}

struct HitState {
    bounds_px: PhysicalRect,
    dpi_scale: f32,
    is_crown: bool,
    is_desktop_layer: bool,
    force_interactive: bool,
    full_canvas: bool,
    viewport_w: f64,
    viewport_h: f64,
    rects: Vec<DipRect>,
    last_rgn: Option<RgnState>,
}

impl HitState {
    fn compute_target_rgn(&self) -> RgnState {
        let max_w = self.bounds_px.width.max(1);
        let max_h = self.bounds_px.height.max(1);
        // INDUSTRIAL CLICK-THROUGH INVARIANT:
        // NEVER expand SetWindowRgn to the full (0,0,max_w,max_h) invisible window even when
        // `force_interactive` is true! Transparent pixels around open popups MUST pass straight
        // through the OS kernel to underlying apps so clicking outside NEVER feels blocked and
        // immediately triggers WM_ACTIVATE(WA_INACTIVE) to close the popup cleanly!
        // Only the desktop widget layer during an active widget drag temporarily unclips the
        // canvas so moving cards never disappear outside their pre-drag bounding box.
        if self.is_desktop_layer && self.full_canvas {
            return RgnState::FullCanvas;
        }
        if self.rects.is_empty() {
            return if self.is_desktop_layer {
                // Desktop widget layer uses exact empty region when no widgets are visible -> 0% desktop blocking!
                RgnState::Empty
            } else {
                // Keep a minimal 1x1 non-intrusive region until first DOM hitRects arrives
                RgnState::Rects(vec![(0, 0, 1, 1)])
            };
        }

        let sx = if self.viewport_w > 10.0 {
            max_w as f64 / self.viewport_w
        } else {
            self.dpi_scale.max(1.0) as f64
        };
        let sy = if self.viewport_h > 10.0 {
            max_h as f64 / self.viewport_h
        } else {
            self.dpi_scale.max(1.0) as f64
        };
        let vw = if self.viewport_w > 10.0 {
            self.viewport_w
        } else {
            max_w as f64 / self.dpi_scale.max(1.0) as f64
        };
        let vh = if self.viewport_h > 10.0 {
            self.viewport_h
        } else {
            max_h as f64 / self.dpi_scale.max(1.0) as f64
        };

        let rects: Vec<(i32, i32, i32, i32)> = self
            .rects
            .iter()
            .filter_map(|r| {
                if r.w <= 0.5 || r.h <= 0.5 {
                    return None;
                }
                // Edge-to-edge Fixed Bar gets 0px extra top/side padding so WhatsApp / Antigravity
                // typing boxes right above the 44/52/60px bar are NEVER covered!
                let is_edge_bar =
                    !self.is_crown && !self.is_desktop_layer && (r.w >= vw - 4.0 || r.h >= vh - 4.0);
                let (pad_l, pad_t, pad_r, pad_b) = if is_edge_bar {
                    (0.0, 0.0, 0.0, 0.0)
                } else if self.is_desktop_layer {
                    // Tight 10 DIP halo around desktop widgets keeps adjacent desktop icons 100% clickable!
                    (10.0 * sx, 10.0 * sy, 10.0 * sx, 12.0 * sy)
                } else {
                    // Generous 24 DIP shadow halo around floating pills/cards keeps CSS drop-shadows unclipped!
                    (24.0 * sx, 20.0 * sy, 24.0 * sx, 26.0 * sy)
                };
                let x0 = ((r.x * sx - pad_l).floor() as i32).clamp(0, max_w);
                let y0 = ((r.y * sy - pad_t).floor() as i32).clamp(0, max_h);
                let x1 = (((r.x + r.w) * sx + pad_r).ceil() as i32).clamp(0, max_w);
                let y1 = (((r.y + r.h) * sy + pad_b).ceil() as i32).clamp(0, max_h);
                if x1 > x0 && y1 > y0 {
                    Some((x0, y0, x1, y1))
                } else {
                    None
                }
            })
            .collect();

        if rects.is_empty() {
            RgnState::Empty
        } else {
            RgnState::Rects(rects)
        }
    }

    fn sync_rgn(&mut self, hwnd: HWND) {
        let target = self.compute_target_rgn();
        if self.last_rgn.as_ref() == Some(&target) {
            return;
        }
        let max_w = self.bounds_px.width.max(1);
        let max_h = self.bounds_px.height.max(1);
        unsafe {
            match &target {
                RgnState::FullCanvas => {
                    if SetWindowRgn(hwnd, HRGN::default(), true) == 0 {
                        let full = CreateRectRgn(0, 0, max_w, max_h);
                        if SetWindowRgn(hwnd, full, true) == 0 {
                            let _ = DeleteObject(full);
                        }
                    }
                }
                RgnState::Empty => {
                    let empty = CreateRectRgn(0, 0, 0, 0);
                    if SetWindowRgn(hwnd, empty, true) == 0 {
                        let _ = DeleteObject(empty);
                    }
                }
                RgnState::Rects(rects) => {
                    let (x0, y0, x1, y1) = rects[0];
                    let base = CreateRectRgn(x0, y0, x1, y1);
                    for &(ax0, ay0, ax1, ay1) in &rects[1..] {
                        let next = CreateRectRgn(ax0, ay0, ax1, ay1);
                        let _ = CombineRgn(base, base, next, RGN_OR);
                        let _ = DeleteObject(next);
                    }
                    if SetWindowRgn(hwnd, base, true) == 0 {
                        let _ = DeleteObject(base);
                    }
                }
            }
        }
        self.last_rgn = Some(target);
    }
}

struct HostBridge {
    surface_id: usize,
    allow_activate: bool,
    pin_to_bottom: bool,
    taskbar_created_msg: u32,
    shell_hook_msg: u32,
    display_power_state: Cell<u8>,
    tx: Sender<SurfaceMessage>,
    wake_hwnd: isize,
    hit_state: Option<Rc<RefCell<HitState>>>,
    controller: Option<ICoreWebView2Controller>,
}

fn is_power_resume_wparam(evt: usize) -> bool {
    evt == 0x07 || evt == 0x12
}

fn is_session_resume_event(evt: usize) -> bool {
    matches!(evt, 0x1 | 0x3 | 0x8)
}

fn is_display_power_wake(prev: Option<u8>, next: u8) -> bool {
    next == 1 && matches!(prev, Some(0) | Some(2))
}

unsafe fn apply_dwm_transparency(hwnd: HWND, reset_frame: bool) {
    let nc = DWMNCRP_DISABLED.0;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_NCRENDERING_POLICY,
        &nc as *const _ as *const _,
        std::mem::size_of_val(&nc) as u32,
    );
    let no_border: u32 = 0xFFFF_FFFE;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &no_border as *const _ as *const _,
        std::mem::size_of_val(&no_border) as u32,
    );
    if reset_frame {
        let zero_margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &zero_margins);
    }
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    let empty_rgn = CreateRectRgn(0, 0, -1, -1);
    let bb = DWM_BLURBEHIND {
        dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
        fEnable: BOOL(1),
        hRgnBlur: empty_rgn,
        fTransitionOnMaximized: BOOL(0),
    };
    let _ = DwmEnableBlurBehindWindow(hwnd, &bb);
    let _ = DeleteObject(empty_rgn);
}

fn is_allowed_webview_url(uri: &str) -> bool {
    let trimmed = uri.trim();
    trimmed.eq_ignore_ascii_case("about:blank")
        || trimmed.starts_with("https://aurora.local/")
        || trimmed.eq_ignore_ascii_case("https://aurora.local")
}

/// Creates ONE shared ultra-lean `CoreWebView2Environment` using `--process-per-site` + stripped
/// Chromium features so ALL monitors/surfaces share ONE single Chromium renderer process!
pub fn create_shared_webview_env(user_data_dir: &Path) -> Result<ICoreWebView2Environment> {
    let _ = std::fs::create_dir_all(user_data_dir);
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "00000000");
    let data_dir_w = HSTRING::from(user_data_dir.to_string_lossy().as_ref());

    let opts = CoreWebView2EnvironmentOptions::default();
    unsafe {
        opts.set_additional_browser_arguments(
            "--process-per-site --renderer-process-limit=1 --disable-extensions --disable-sync --disable-background-networking --disable-component-update --disable-back-forward-cache --gpu-program-cache-size-kb=2048 --disable-features=Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,BackForwardCache --js-flags=--max-old-space-size=128".into(),
        );
    }
    let opts_iface: ICoreWebView2EnvironmentOptions = opts.into();

    let env_cell: Rc<RefCell<Option<ICoreWebView2Environment>>> = Rc::new(RefCell::new(None));
    let env_out = Rc::clone(&env_cell);
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(data_dir_w.as_ptr()),
                &opts_iface,
                &handler,
            )
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, env| {
            hr?;
            *env_out.borrow_mut() = env;
            Ok(())
        }),
    )
    .map_err(|e| anyhow!("CreateCoreWebView2EnvironmentWithOptions failed: {e:?}"))?;

    let env = env_cell.borrow_mut().take();
    env.context("WebView2 environment returned None (Edge WebView2 Runtime missing?)")
}

/// Ultra-lean per-surface Rust Win32 + `CoreWebView2` host with DWM per-pixel transparency,
/// kernel-level `SetWindowRgn` click-through (0% idle polling!), and `https://aurora.local/` virtual origin.
pub struct WebViewOverlaySurface {
    pub surface_id: usize,
    pub monitor_id: String,
    pub hwnd: HWND,
    pub bounds_px: PhysicalRect,
    pub dpi_scale: f32,
    pub suppressed_fullscreen: bool,
    pub is_desktop_layer: bool,
    desktop_elevated: bool,
    target_url: String,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    hit_state: Rc<RefCell<HitState>>,
    bridge_ptr: *mut HostBridge,
    wts_registered: bool,
    power_notify_handles: Vec<HPOWERNOTIFY>,
}

impl WebViewOverlaySurface {
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        surface_id: usize,
        monitor_id: String,
        is_crown: bool,
        env: &ICoreWebView2Environment,
        ui_dir: &Path,
        page_file: &str,
        bounds_px: PhysicalRect,
        dpi_scale: f32,
        tx: Sender<SurfaceMessage>,
        wake_hwnd_override: Option<isize>,
        defer_navigate: bool,
    ) -> Result<Self> {
        Self::create_internal(
            surface_id,
            monitor_id,
            is_crown,
            false,
            env,
            ui_dir,
            page_file,
            bounds_px,
            dpi_scale,
            tx,
            wake_hwnd_override,
            defer_navigate,
        )
    }

    /// Creates a desktop-layer (`HWND_BOTTOM`) shared WebView2 surface for customizable Desktop Widgets.
    /// Strictly stays behind normal windows and uses kernel `SetWindowRgn` so empty desktop stays 100% native!
    #[allow(clippy::too_many_arguments)]
    pub fn create_desktop_widgets(
        surface_id: usize,
        monitor_id: String,
        env: &ICoreWebView2Environment,
        ui_dir: &Path,
        bounds_px: PhysicalRect,
        dpi_scale: f32,
        tx: Sender<SurfaceMessage>,
        wake_hwnd_override: Option<isize>,
        defer_navigate: bool,
    ) -> Result<Self> {
        Self::create_internal(
            surface_id,
            monitor_id,
            false,
            true,
            env,
            ui_dir,
            "widgets.html",
            bounds_px,
            dpi_scale,
            tx,
            wake_hwnd_override,
            defer_navigate,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn create_internal(
        surface_id: usize,
        monitor_id: String,
        is_crown: bool,
        is_desktop_layer: bool,
        env: &ICoreWebView2Environment,
        ui_dir: &Path,
        page_file: &str,
        bounds_px: PhysicalRect,
        dpi_scale: f32,
        tx: Sender<SurfaceMessage>,
        wake_hwnd_override: Option<isize>,
        defer_navigate: bool,
    ) -> Result<Self> {
        let hwnd = create_transparent_host_hwnd(bounds_px, is_desktop_layer)?;
        let wake_hwnd = wake_hwnd_override.unwrap_or(hwnd.0 as isize);
        let tb_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let shell_hook_msg = if surface_id == 0 {
            unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) }
        } else {
            0
        };
        let bridge = Box::new(HostBridge {
            surface_id,
            allow_activate: false,
            pin_to_bottom: is_desktop_layer,
            taskbar_created_msg: tb_msg,
            shell_hook_msg,
            display_power_state: Cell::new(u8::MAX),
            tx: tx.clone(),
            wake_hwnd,
            hit_state: None,
            controller: None,
        });
        let bridge_ptr = Box::into_raw(bridge);
        struct PartialHostCleanup {
            hwnd: HWND,
            surface_id: usize,
            bridge_ptr: *mut HostBridge,
            wts_registered: bool,
            power_notify_handles: Vec<HPOWERNOTIFY>,
            armed: bool,
        }
        impl Drop for PartialHostCleanup {
            fn drop(&mut self) {
                if self.armed {
                    unsafe {
                        for h in self.power_notify_handles.drain(..) {
                            let _ = UnregisterPowerSettingNotification(h);
                        }
                        if self.wts_registered {
                            let _ = WTSUnRegisterSessionNotification(self.hwnd);
                        }
                        if self.surface_id == 0 {
                            let _ = RemoveClipboardFormatListener(self.hwnd);
                            let _ = DeregisterShellHookWindow(self.hwnd);
                        }
                        SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                        let _ = DestroyWindow(self.hwnd);
                        if !self.bridge_ptr.is_null() {
                            drop(Box::from_raw(self.bridge_ptr));
                        }
                    }
                }
            }
        }
        let mut cleanup_guard = PartialHostCleanup {
            hwnd,
            surface_id,
            bridge_ptr,
            wts_registered: false,
            power_notify_handles: Vec::new(),
            armed: true,
        };
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, bridge_ptr as isize);
            if surface_id == 0 {
                // Zero-polling OS clipboard change notifications (WM_CLIPBOARDUPDATE) & HSHELL_FLASH!
                let _ = AddClipboardFormatListener(hwnd);
                let _ = RegisterShellHookWindow(hwnd);
                if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).is_ok() {
                    cleanup_guard.wts_registered = true;
                }
                for guid in [&GUID_CONSOLE_DISPLAY_STATE, &GUID_SESSION_DISPLAY_STATUS] {
                    if let Ok(h) = RegisterPowerSettingNotification(
                        HANDLE(hwnd.0),
                        guid,
                        DEVICE_NOTIFY_WINDOW_HANDLE,
                    ) {
                        if !h.is_invalid() {
                            cleanup_guard.power_notify_handles.push(h);
                        }
                    }
                }
            }
        }

        // Create CoreWebView2Controller synchronously via message-pumping handler
        let env_clone = env.clone();
        let ctrl_cell: Rc<RefCell<Option<ICoreWebView2Controller>>> = Rc::new(RefCell::new(None));
        let ctrl_out = Rc::clone(&ctrl_cell);
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                env_clone
                    .CreateCoreWebView2Controller(hwnd, &handler)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr, ctrl| {
                hr?;
                *ctrl_out.borrow_mut() = ctrl;
                Ok(())
            }),
        )
        .map_err(|e| anyhow!("CreateCoreWebView2Controller failed: {e:?}"))?;

        let controller = ctrl_cell
            .borrow_mut()
            .take()
            .context("WebView2 controller returned None")?;
        let webview = unsafe { controller.CoreWebView2()? };

        // Per-pixel transparent WebView2 background + Low Memory Target + Clean UX settings
        unsafe {
            if let Ok(ctrl2) = controller.cast::<ICoreWebView2Controller2>() {
                let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 0, R: 0, G: 0, B: 0 });
            }
            if let Ok(settings) = webview.Settings() {
                let _ = settings.SetAreDefaultContextMenusEnabled(false);
                let _ = settings.SetAreDevToolsEnabled(false);
                let _ = settings.SetIsStatusBarEnabled(false);
                let _ = settings.SetIsZoomControlEnabled(false);
                if let Ok(s3) = settings.cast::<ICoreWebView2Settings3>() {
                    let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
                }
            }
            if let Ok(wv19) = webview.cast::<ICoreWebView2_19>() {
                let _ = wv19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            }

            let rc = RECT {
                left: 0,
                top: 0,
                right: bounds_px.width.max(4),
                bottom: bounds_px.height.max(4),
            };
            let _ = controller.SetBounds(rc);
            let _ = controller.SetIsVisible(true);

            // Map shared virtual host `https://aurora.local/` so `--process-per-site` shares 1 renderer!
            if let Ok(wv3) = webview.cast::<ICoreWebView2_3>() {
                let host = HSTRING::from("aurora.local");
                let folder = HSTRING::from(ui_dir.to_string_lossy().as_ref());
                let _ = wv3.SetVirtualHostNameToFolderMapping(
                    &host,
                    &folder,
                    COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
                );
            }
        }

        let hit_state = Rc::new(RefCell::new(HitState {
            bounds_px,
            dpi_scale: dpi_scale.max(1.0),
            is_crown,
            is_desktop_layer,
            force_interactive: false,
            full_canvas: false,
            viewport_w: 0.0,
            viewport_h: 0.0,
            rects: Vec::new(),
            last_rgn: None,
        }));
        unsafe {
            (*bridge_ptr).hit_state = Some(Rc::clone(&hit_state));
            (*bridge_ptr).controller = Some(controller.clone());
        }

        // Wire JS -> Rust message handler (+ native WebView2 File Drag-and-Drop!)
        let hs_cb = Rc::clone(&hit_state);
        let mon_cb = monitor_id.clone();
        let tx_cb = tx.clone();
        let mut token = EventRegistrationToken::default();
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_wv, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut dropped_files = Vec::new();
            unsafe {
                if let Ok(args2) = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>() {
                    if let Ok(objs) = args2.AdditionalObjects() {
                        let mut count = 0u32;
                        if objs.Count(&mut count).is_ok() && count > 0 {
                            for i in 0..count {
                                if let Ok(item) = objs.GetValueAtIndex(i) {
                                    if let Ok(wf) = item.cast::<ICoreWebView2File>() {
                                        let mut pw = PWSTR::null();
                                        if wf.Path(&mut pw).is_ok() && !pw.0.is_null() {
                                            if let Ok(p) = pw.to_string() {
                                                if !p.is_empty() {
                                                    dropped_files.push(p);
                                                }
                                            }
                                            CoTaskMemFree(Some(pw.0 as *const _));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut json_pw = PWSTR::null();
            let raw_json = unsafe {
                if args.WebMessageAsJson(&mut json_pw).is_ok() && !json_pw.0.is_null() {
                    let s = json_pw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(json_pw.0 as *const _));
                    s
                } else {
                    String::new()
                }
            };
            if raw_json.is_empty() && dropped_files.is_empty() {
                return Ok(());
            }

            let val: Value = serde_json::from_str(&raw_json).unwrap_or(Value::Null);
            if val.get("type").and_then(|v| v.as_str()) == Some("uiReady") {
                let _ = tx_cb.try_send(SurfaceMessage::Ready {
                    surface_id,
                    source: "uiReady",
                });
                post_wake_ui(wake_hwnd);
                return Ok(());
            }
            if val.get("type").and_then(|v| v.as_str()) == Some("uiDiag") {
                let detail = val
                    .get("detail")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let _ = tx_cb.try_send(SurfaceMessage::Diag { surface_id, detail });
                post_wake_ui(wake_hwnd);
                return Ok(());
            }
            if val.get("type").and_then(|v| v.as_str()) == Some("hitRects") {
                let mut hs = hs_cb.borrow_mut();
                let first_hit = matches!(hs.last_rgn, None | Some(RgnState::Empty))
                    || matches!(
                        hs.last_rgn.as_ref(),
                        Some(RgnState::Rects(r)) if r.as_slice() == [(0, 0, 1, 1)]
                    );
                if let Some(vw) = val.get("vw").and_then(|v| v.as_f64()) {
                    hs.viewport_w = vw;
                }
                if let Some(vh) = val.get("vh").and_then(|v| v.as_f64()) {
                    hs.viewport_h = vh;
                }
                let full_canvas = val
                    .get("fullCanvas")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                hs.full_canvas = hs.is_desktop_layer && full_canvas;
                let arr_opt = val.get("rects").and_then(|v| v.as_array());
                if let Some(arr) = arr_opt {
                    hs.rects.clear();
                    for item in arr {
                        let x = item.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let y = item.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let w = item.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let h = item.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        hs.rects.push(DipRect { x, y, w, h });
                    }
                }
                if arr_opt.is_some() || hs.full_canvas {
                    hs.sync_rgn(hwnd);
                    if first_hit {
                        let _ = tx_cb.try_send(SurfaceMessage::Diag {
                            surface_id,
                            detail: format!(
                                "first hitRects vw={:.0} vh={:.0} bounds=({},{},{}x{}) rgn={:?}",
                                hs.viewport_w,
                                hs.viewport_h,
                                hs.bounds_px.x,
                                hs.bounds_px.y,
                                hs.bounds_px.width,
                                hs.bounds_px.height,
                                hs.last_rgn
                            ),
                        });
                        post_wake_ui(wake_hwnd);
                    }
                }
                return Ok(());
            }

            let _ = tx_cb.try_send(SurfaceMessage::BridgeAction {
                monitor_id: mon_cb.clone(),
                payload: val,
                dropped_files,
            });
            post_wake_ui(wake_hwnd);
            Ok(())
        }));
        unsafe {
            let _ = webview.add_WebMessageReceived(&handler, &mut token);
            let tx_nav = tx.clone();
            let mut nav_token = EventRegistrationToken::default();
            let nav_handler = NavigationCompletedEventHandler::create(Box::new(move |wv, args| {
                let mut ok = false;
                let mut err_code = 0i32;
                if let Some(a) = args {
                    let mut b = BOOL(0);
                    if a.IsSuccess(&mut b).is_ok() {
                        ok = b.as_bool();
                    }
                    let mut st = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_ERROR_STATUS(0);
                    if a.WebErrorStatus(&mut st).is_ok() {
                        err_code = st.0;
                    }
                }
                let mut src_str = String::new();
                if let Some(w) = wv {
                    let mut pw = PWSTR::null();
                    if w.Source(&mut pw).is_ok() && !pw.0.is_null() {
                        src_str = pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pw.0 as *const _));
                    }
                }
                if ok {
                    let _ = tx_nav.try_send(SurfaceMessage::Ready {
                        surface_id,
                        source: "nav",
                    });
                } else {
                    let _ = tx_nav.try_send(SurfaceMessage::Diag {
                        surface_id,
                        detail: format!("navComplete FAILED ok={ok} err={err_code} url={src_str}"),
                    });
                }
                post_wake_ui(wake_hwnd);
                Ok(())
            }));
            let _ = webview.add_NavigationCompleted(&nav_handler, &mut nav_token);

            // Trust lockdown: allow only https://aurora.local/ and about:blank; block popups/external windows
            let tx_nav_start = tx.clone();
            let mut nav_start_token = EventRegistrationToken::default();
            let nav_start_handler = NavigationStartingEventHandler::create(Box::new(move |_wv, args| {
                if let Some(a) = args {
                    let mut uri_pw = PWSTR::null();
                    let uri = if a.Uri(&mut uri_pw).is_ok() && !uri_pw.0.is_null() {
                        let s = uri_pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(uri_pw.0 as *const _));
                        s
                    } else {
                        String::new()
                    };
                    if !is_allowed_webview_url(&uri) {
                        let _ = a.SetCancel(true);
                        let _ = tx_nav_start.try_send(SurfaceMessage::Diag {
                            surface_id,
                            detail: format!("blocked external navigation url={uri}"),
                        });
                        post_wake_ui(wake_hwnd);
                    }
                }
                Ok(())
            }));
            let _ = webview.add_NavigationStarting(&nav_start_handler, &mut nav_start_token);

            let mut new_win_token = EventRegistrationToken::default();
            let new_win_handler = NewWindowRequestedEventHandler::create(Box::new(move |_wv, args| {
                if let Some(a) = args {
                    let _ = a.SetHandled(true);
                }
                Ok(())
            }));
            let _ = webview.add_NewWindowRequested(&new_win_handler, &mut new_win_token);

            let tx_pf = tx.clone();
            let mut pf_token = EventRegistrationToken::default();
            let pf_handler = ProcessFailedEventHandler::create(Box::new(move |_wv, args| {
                let mut reason = "ProcessFailed".to_string();
                if let Some(a) = args {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
                    if a.ProcessFailedKind(&mut kind).is_ok() {
                        reason = match kind {
                            k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                                "BrowserProcessExited".to_string()
                            }
                            k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                                "RenderProcessExited".to_string()
                            }
                            k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                                "RenderProcessUnresponsive".to_string()
                            }
                            k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => {
                                "FrameRenderProcessExited".to_string()
                            }
                            k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED => {
                                "UtilityProcessExited".to_string()
                            }
                            k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => {
                                "GpuProcessExited".to_string()
                            }
                            k => format!("ProcessFailed({})", k.0),
                        };
                    }
                }
                let _ = tx_pf.try_send(SurfaceMessage::ProcessFailed { surface_id, reason });
                post_wake_ui(wake_hwnd);
                Ok(())
            }));
            let _ = webview.add_ProcessFailed(&pf_handler, &mut pf_token);

            let target_url = format!("https://aurora.local/{page_file}");
            if !defer_navigate {
                let url = HSTRING::from(target_url.as_str());
                let _ = webview.Navigate(&url);
            }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let z_after = if is_desktop_layer { HWND_BOTTOM } else { HWND_TOPMOST };
            let _ = SetWindowPos(
                hwnd,
                z_after,
                bounds_px.x,
                bounds_px.y,
                bounds_px.width.max(4),
                bounds_px.height.max(4),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            if is_desktop_layer {
                // Start with an empty region until widgets report their exact boxes!
                hit_state.borrow_mut().sync_rgn(hwnd);
            }

            cleanup_guard.armed = false;
            let wts_registered = cleanup_guard.wts_registered;
            let power_notify_handles = std::mem::take(&mut cleanup_guard.power_notify_handles);
            Ok(Self {
                surface_id,
                monitor_id,
                hwnd,
                bounds_px,
                dpi_scale: dpi_scale.max(1.0),
                suppressed_fullscreen: false,
                is_desktop_layer,
                desktop_elevated: false,
                target_url,
                controller,
                webview,
                hit_state,
                bridge_ptr,
                wts_registered,
                power_notify_handles,
            })
        }
    }

    pub fn navigate_to_page(&self) {
        let url = HSTRING::from(self.target_url.as_str());
        unsafe {
            let _ = self.webview.Navigate(&url);
        }
    }

    pub fn post_json(&self, json: &str) {
        let wide = HSTRING::from(json);
        unsafe {
            let _ = self.webview.PostWebMessageAsJson(&wide);
        }
    }

    fn reapply_transparent_bg(&self, pulse_alpha: bool) {
        unsafe {
            if let Ok(ctrl2) = self.controller.cast::<ICoreWebView2Controller2>() {
                if pulse_alpha {
                    let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                        A: 255,
                        R: 0,
                        G: 0,
                        B: 0,
                    });
                }
                let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 0,
                    R: 0,
                    G: 0,
                    B: 0,
                });
            }
        }
    }

    pub fn set_bounds_px(&mut self, new_bounds: PhysicalRect, dpi_scale: f32) {
        let scale = dpi_scale.max(1.0);
        let dpi_changed = (self.dpi_scale - scale).abs() >= 0.01;
        if self.bounds_px == new_bounds && !dpi_changed {
            return;
        }
        self.bounds_px = new_bounds;
        self.dpi_scale = scale;
        let z_after = if self.is_desktop_layer && !self.desktop_elevated {
            HWND_BOTTOM
        } else {
            HWND_TOPMOST
        };
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                z_after,
                new_bounds.x,
                new_bounds.y,
                new_bounds.width.max(4),
                new_bounds.height.max(4),
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            if dpi_changed {
                apply_dwm_transparency(self.hwnd, true);
                self.reapply_transparent_bg(false);
            }
            let rc = RECT {
                left: 0,
                top: 0,
                right: new_bounds.width.max(4),
                bottom: new_bounds.height.max(4),
            };
            let _ = self.controller.SetBounds(rc);
            let _ = self.controller.NotifyParentWindowPositionChanged();
        }
        {
            let mut hs = self.hit_state.borrow_mut();
            hs.bounds_px = new_bounds;
            hs.dpi_scale = scale;
            hs.last_rgn = None;
            hs.sync_rgn(self.hwnd);
        }
        self.post_json(r#"{"type":"syncLayout"}"#);
    }

    /// Re-asserts Aurora's topmost band cleanly without stealing keyboard focus (`SWP_NOACTIVATE`),
    /// preventing newly pinned-top user windows or elevated desktop widgets from covering Dock/Crown.
    pub fn reassert_topmost_noactivate(&self) {
        if self.suppressed_fullscreen || (self.is_desktop_layer && !self.desktop_elevated) {
            return;
        }
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Toggles desktop-layer widget canvas between strictly behind apps (`HWND_BOTTOM`)
    /// and temporarily elevated (`HWND_TOPMOST`) during Edit Mode or pinned-top widgets.
    /// Returns `true` when the canvas transitioned from bottom-pinned into elevated topmost.
    pub fn set_desktop_elevated(&mut self, elevated: bool, allow_activate: bool) -> bool {
        if !self.is_desktop_layer {
            return false;
        }
        let mut transitioned_up = false;
        if self.desktop_elevated != elevated {
            self.desktop_elevated = elevated;
            transitioned_up = elevated;
            unsafe {
                if !self.bridge_ptr.is_null() {
                    (*self.bridge_ptr).pin_to_bottom = !elevated;
                }
                let z = if elevated { HWND_TOPMOST } else { HWND_NOTOPMOST };
                let _ = SetWindowPos(self.hwnd, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                if !elevated {
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_BOTTOM,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            if !elevated {
                let mut hs = self.hit_state.borrow_mut();
                if hs.full_canvas {
                    hs.full_canvas = false;
                    hs.sync_rgn(self.hwnd);
                }
            }
        }
        self.set_allow_activate(allow_activate);
        transitioned_up
    }

    pub fn set_suppressed_fullscreen(&mut self, suppressed: bool) {
        if self.suppressed_fullscreen == suppressed {
            return;
        }
        if suppressed && self.hit_state.borrow().force_interactive {
            return;
        }
        self.suppressed_fullscreen = suppressed;
        let z_after = if self.is_desktop_layer && !self.desktop_elevated {
            HWND_BOTTOM
        } else {
            HWND_TOPMOST
        };
        unsafe {
            if suppressed {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            } else {
                apply_dwm_transparency(self.hwnd, false);
                self.reapply_transparent_bg(false);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    z_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                let _ = self.controller.NotifyParentWindowPositionChanged();
            }
        }
    }

    fn is_foreground_owned(&self) -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            !fg.0.is_null() && is_window_owned_by(fg.0 as isize, self.hwnd)
        }
    }

    /// Enables keyboard input on a Dock popover or Desktop Sticky Note without breaking Z-order.
    pub fn focus_for_inline_input(&mut self) {
        let already_allowed =
            unsafe { !self.bridge_ptr.is_null() && (*self.bridge_ptr).allow_activate };
        if already_allowed && self.is_foreground_owned() {
            return;
        }
        self.set_allow_activate(true);
        force_foreground_window(self.hwnd);
        unsafe {
            let _ = self.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    /// Restores non-activating (`WS_EX_NOACTIVATE`) state after inline input finishes.
    pub fn release_inline_input(&mut self) {
        if self.is_desktop_layer && self.desktop_elevated {
            return;
        }
        self.set_allow_activate(false);
    }

    /// If this surface (or an owned WebView2 popup) still owns foreground focus,
    /// cleanly restores keyboard focus to `restore_hwnd` (the last active user window).
    pub fn yield_focus_if_owned(&self, restore_hwnd: isize) {
        if restore_hwnd == 0 {
            return;
        }
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() || !is_window_owned_by(fg.0 as isize, self.hwnd) {
                return;
            }
            let target = HWND(restore_hwnd as *mut _);
            if target != self.hwnd
                && !is_window_owned_by(restore_hwnd, self.hwnd)
                && IsWindow(target).as_bool()
                && IsWindowVisible(target).as_bool()
                && !IsIconic(target).as_bool()
            {
                let _ = SetForegroundWindow(target);
            }
        }
    }

    pub fn release_inline_input_to(&mut self, restore_hwnd: isize) {
        self.release_inline_input();
        self.yield_focus_if_owned(restore_hwnd);
    }

    /// Gives full reliable keyboard focus to OmniSearch / Bento Deck / Calendar / Tour!
    pub fn focus_and_activate(&mut self) {
        let was_suppressed = self.suppressed_fullscreen;
        if was_suppressed {
            self.suppressed_fullscreen = false;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
        {
            let mut hs = self.hit_state.borrow_mut();
            hs.force_interactive = true;
            hs.sync_rgn(self.hwnd);
        }
        self.set_allow_activate(true);
        if !was_suppressed && self.is_foreground_owned() {
            return;
        }
        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
        force_foreground_window(self.hwnd);
        unsafe {
            let _ = self.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    pub fn release_interactive(&mut self) {
        self.set_allow_activate(false);
        let mut hs = self.hit_state.borrow_mut();
        hs.force_interactive = false;
        hs.sync_rgn(self.hwnd);
    }

    pub fn release_interactive_to(&mut self, restore_hwnd: isize) {
        self.release_interactive();
        self.yield_focus_if_owned(restore_hwnd);
    }

    pub fn is_interactive(&self) -> bool {
        self.hit_state.borrow().force_interactive
    }

    /// Rebuilds DWM glass frame, Chromium transparent background, WebView2 composition tree,
    /// `SetWindowRgn` clip shape, and Z-order after sleep/resume, unlock, DWM reset, or DPI change.
    pub fn repair_transparency_and_compositor(&mut self) {
        unsafe {
            apply_dwm_transparency(self.hwnd, true);
        }
        self.reapply_transparent_bg(true);

        if !self.suppressed_fullscreen {
            let z_after = if self.is_desktop_layer && !self.desktop_elevated {
                HWND_BOTTOM
            } else {
                HWND_TOPMOST
            };
            let w = self.bounds_px.width.max(4);
            let h = self.bounds_px.height.max(4);
            let interactive = self.is_interactive();
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    z_after,
                    self.bounds_px.x,
                    self.bounds_px.y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
                if !interactive {
                    let _ = self.controller.SetIsVisible(false);
                    let _ = self.controller.SetIsVisible(true);
                }
                let nudge_rc = RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: (h - 1).max(4),
                };
                let full_rc = RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                };
                let _ = self.controller.SetBounds(nudge_rc);
                let _ = self.controller.SetBounds(full_rc);
                let _ = self.controller.NotifyParentWindowPositionChanged();
                let _ = RedrawWindow(
                    self.hwnd,
                    None,
                    None,
                    RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN,
                );
            }
        }
        {
            let mut hs = self.hit_state.borrow_mut();
            hs.last_rgn = None;
            hs.sync_rgn(self.hwnd);
        }
        self.post_json(r#"{"type":"syncLayout"}"#);
    }

    /// Forces immediate `SetWindowRgn` recomputation + Z-order restore + DOM layout sync (e.g. after monitor hot-plug or sleep resume).
    pub fn force_resync_region(&mut self) {
        self.repair_transparency_and_compositor();
    }

    fn set_allow_activate(&self, allow: bool) {
        unsafe {
            if !self.bridge_ptr.is_null() {
                if (*self.bridge_ptr).allow_activate == allow {
                    return;
                }
                (*self.bridge_ptr).allow_activate = allow;
                let cur = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
                let next = if allow {
                    cur & !WS_EX_NOACTIVATE.0
                } else {
                    cur | WS_EX_NOACTIVATE.0
                };
                if next != cur {
                    SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next as isize);
                    let _ = SetWindowPos(
                        self.hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }
        }
    }
}

impl Drop for WebViewOverlaySurface {
    fn drop(&mut self) {
        unsafe {
            for h in self.power_notify_handles.drain(..) {
                let _ = UnregisterPowerSettingNotification(h);
            }
            if self.wts_registered {
                let _ = WTSUnRegisterSessionNotification(self.hwnd);
            }
            if self.surface_id == 0 {
                let _ = DeregisterShellHookWindow(self.hwnd);
                let _ = RemoveClipboardFormatListener(self.hwnd);
            }
            let _ = self.controller.Close();
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            if !self.bridge_ptr.is_null() {
                drop(Box::from_raw(self.bridge_ptr));
                self.bridge_ptr = std::ptr::null_mut();
            }
        }
    }
}

fn create_transparent_host_hwnd(bounds_px: PhysicalRect, is_desktop_layer: bool) -> Result<HWND> {
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let cls = w!("ProjectAuroraWebViewHostV3");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(host_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let ex_style = if is_desktop_layer {
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
        } else {
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
        };
        let hwnd = CreateWindowExW(
            ex_style,
            cls,
            w!("Project Aurora"),
            WS_POPUP | WS_CLIPCHILDREN,
            bounds_px.x,
            bounds_px.y,
            bounds_px.width.max(4),
            bounds_px.height.max(4),
            None,
            None,
            hinst,
            None,
        )?;

        // Exact DWM per-pixel transparency (zero border, zero white flash, crisp CSS alpha!)
        apply_dwm_transparency(hwnd, false);

        Ok(hwnd)
    }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HostBridge;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    // Scope shared reference so it never aliases across DefWindowProcW re-entrancy!
    {
        let bridge = &*ptr;

        if msg == bridge.taskbar_created_msg && bridge.taskbar_created_msg != 0 {
            let _ = bridge.tx.try_send(SurfaceMessage::TaskbarRecreated);
            post_wake_ui(bridge.wake_hwnd);
            return LRESULT(0);
        }

        if msg == bridge.shell_hook_msg && bridge.shell_hook_msg != 0 {
            const HSHELL_FLASH: usize = 0x8006;
            if wparam.0 == HSHELL_FLASH && lparam.0 != 0 {
                let _ = bridge.tx.try_send(SurfaceMessage::WindowFlashed { hwnd: lparam.0 });
                post_wake_ui(bridge.wake_hwnd);
            }
            return LRESULT(0);
        }

        match msg {
            WM_AURORA_WAKE => return LRESULT(0),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !hdc.is_invalid() {
                    let _ = FillRect(hdc, &ps.rcPaint, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_DWMCOMPOSITIONCHANGED | WM_THEMECHANGED => {
                apply_dwm_transparency(hwnd, true);
                let _ = bridge.tx.try_send(SurfaceMessage::CompositorReset);
                post_wake_ui(bridge.wake_hwnd);
            }
            WM_WTSSESSION_CHANGE => {
                if is_session_resume_event(wparam.0) {
                    apply_dwm_transparency(hwnd, true);
                    let _ = bridge.tx.try_send(SurfaceMessage::SessionUnlocked);
                    post_wake_ui(bridge.wake_hwnd);
                }
            }
            WM_WINDOWPOSCHANGING => {
                if bridge.pin_to_bottom && lparam.0 != 0 {
                    let wp = &mut *(lparam.0 as *mut WINDOWPOS);
                    wp.hwndInsertAfter = HWND_BOTTOM;
                    wp.flags &= !SWP_NOZORDER;
                }
            }
            WM_MOUSEACTIVATE => {
                if !bridge.allow_activate {
                    return LRESULT(MA_NOACTIVATE as isize);
                }
            }
            WM_ACTIVATE => {
                let state = (wparam.0 & 0xFFFF) as u32;
                if state == WA_INACTIVE {
                    let _ = bridge.tx.try_send(SurfaceMessage::Deactivated {
                        surface_id: bridge.surface_id,
                    });
                    post_wake_ui(bridge.wake_hwnd);
                }
            }
            WM_HOTKEY => {
                let _ = bridge.tx.try_send(SurfaceMessage::Hotkey { id: wparam.0 as i32 });
                post_wake_ui(bridge.wake_hwnd);
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE => {
                let _ = bridge.tx.try_send(SurfaceMessage::DisplayChanged);
                post_wake_ui(bridge.wake_hwnd);
            }
            WM_DPICHANGED => {
                if lparam.0 != 0 {
                    let new_dpi = ((wparam.0 & 0xFFFF) as u16).max(96) as f32;
                    let new_scale = (new_dpi / 96.0).max(1.0);
                    let suggested = *(lparam.0 as *const RECT);
                    let w = (suggested.right - suggested.left).max(4);
                    let h = (suggested.bottom - suggested.top).max(4);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        suggested.left,
                        suggested.top,
                        w,
                        h,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    apply_dwm_transparency(hwnd, true);
                    if let Some(ref ctrl) = bridge.controller {
                        let rc = RECT { left: 0, top: 0, right: w, bottom: h };
                        let _ = ctrl.SetBounds(rc);
                        let _ = ctrl.NotifyParentWindowPositionChanged();
                    }
                    if let Some(ref hs_rc) = bridge.hit_state {
                        if let Ok(mut hs) = hs_rc.try_borrow_mut() {
                            hs.bounds_px = PhysicalRect {
                                x: suggested.left,
                                y: suggested.top,
                                width: w,
                                height: h,
                            };
                            hs.dpi_scale = new_scale;
                            hs.viewport_w = w as f64 / new_scale as f64;
                            hs.viewport_h = h as f64 / new_scale as f64;
                            hs.last_rgn = None;
                            hs.sync_rgn(hwnd);
                        }
                    }
                }
                let _ = bridge.tx.try_send(SurfaceMessage::DisplayChanged);
                post_wake_ui(bridge.wake_hwnd);
                return LRESULT(0);
            }
            0x031D /* WM_CLIPBOARDUPDATE */ => {
                let _ = bridge.tx.try_send(SurfaceMessage::ClipboardChanged);
                post_wake_ui(bridge.wake_hwnd);
                return LRESULT(0);
            }
            0x0218 /* WM_POWERBROADCAST */ => {
                let evt = wparam.0;
                if evt == 0x0A /* PBT_APMPOWERSTATUSCHANGE */ {
                    let _ = bridge.tx.try_send(SurfaceMessage::PowerChanged);
                    post_wake_ui(bridge.wake_hwnd);
                } else if is_power_resume_wparam(evt) {
                    apply_dwm_transparency(hwnd, true);
                    let _ = bridge.tx.try_send(SurfaceMessage::PowerResumed);
                    post_wake_ui(bridge.wake_hwnd);
                } else if evt == PBT_POWERSETTINGCHANGE && lparam.0 != 0 {
                    let pbs = &*(lparam.0 as *const POWERBROADCAST_SETTING);
                    if pbs.DataLength >= 1
                        && (pbs.PowerSetting == GUID_CONSOLE_DISPLAY_STATE
                            || pbs.PowerSetting == GUID_SESSION_DISPLAY_STATUS)
                    {
                        let next = pbs.Data[0];
                        let prev_raw = bridge.display_power_state.replace(next);
                        let prev = if prev_raw == u8::MAX {
                            None
                        } else {
                            Some(prev_raw)
                        };
                        if is_display_power_wake(prev, next) {
                            apply_dwm_transparency(hwnd, true);
                            let _ = bridge.tx.try_send(SurfaceMessage::PowerResumed);
                            post_wake_ui(bridge.wake_hwnd);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop_hit_state(w: i32, h: i32, dpi: f32) -> HitState {
        HitState {
            bounds_px: PhysicalRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
            dpi_scale: dpi,
            is_crown: false,
            is_desktop_layer: true,
            force_interactive: false,
            full_canvas: false,
            viewport_w: (w as f64) / (dpi as f64),
            viewport_h: (h as f64) / (dpi as f64),
            rects: vec![DipRect {
                x: 100.0,
                y: 120.0,
                w: 320.0,
                h: 140.0,
            }],
            last_rgn: None,
        }
    }

    #[test]
    fn desktop_layer_uses_tight_halo_when_not_dragging() {
        let hs = desktop_hit_state(1920, 1080, 1.0);
        assert_eq!(
            hs.compute_target_rgn(),
            RgnState::Rects(vec![(90, 110, 430, 272)])
        );
    }

    #[test]
    fn desktop_layer_expands_to_full_canvas_during_drag_and_restores_on_drop() {
        let mut hs = desktop_hit_state(2560, 1440, 1.25);
        hs.full_canvas = true;
        assert_eq!(hs.compute_target_rgn(), RgnState::FullCanvas);

        // Moving the widget to a far corner and ending drag restores tight halo at the new position
        hs.full_canvas = false;
        hs.rects = vec![DipRect {
            x: 1500.0,
            y: 800.0,
            w: 320.0,
            h: 140.0,
        }];
        assert_eq!(
            hs.compute_target_rgn(),
            RgnState::Rects(vec![(1862, 987, 2288, 1190)])
        );
    }

    #[test]
    fn non_desktop_layer_never_expands_to_full_canvas() {
        let mut hs = desktop_hit_state(1920, 1080, 1.0);
        hs.is_desktop_layer = false;
        hs.force_interactive = true;
        hs.full_canvas = true;
        assert_eq!(
            hs.compute_target_rgn(),
            RgnState::Rects(vec![(76, 100, 444, 286)])
        );
    }

    #[test]
    fn allowed_webview_url_restricts_to_aurora_local_and_about_blank() {
        assert!(is_allowed_webview_url("https://aurora.local/crown.html"));
        assert!(is_allowed_webview_url("https://aurora.local/dock.html?v=1"));
        assert!(is_allowed_webview_url("about:blank"));
        assert!(!is_allowed_webview_url("https://evil.com/phish"));
        assert!(!is_allowed_webview_url("http://aurora.local/crown.html"));
        assert!(!is_allowed_webview_url("file:///C:/Windows/win.ini"));
        assert!(!is_allowed_webview_url("javascript:alert(1)"));
    }

    #[test]
    fn desktop_layer_empty_rects_without_drag_remains_empty() {
        let mut hs = desktop_hit_state(1920, 1080, 1.0);
        hs.rects.clear();
        assert_eq!(hs.compute_target_rgn(), RgnState::Empty);
        hs.full_canvas = true;
        assert_eq!(hs.compute_target_rgn(), RgnState::FullCanvas);
    }

    #[test]
    fn display_power_wake_ignores_initial_registration_and_requires_off_or_dim_to_on() {
        assert!(!is_display_power_wake(None, 1));
        assert!(!is_display_power_wake(Some(1), 1));
        assert!(!is_display_power_wake(Some(1), 0));
        assert!(!is_display_power_wake(Some(1), 2));
        assert!(is_display_power_wake(Some(0), 1));
        assert!(is_display_power_wake(Some(2), 1));
    }

    #[test]
    fn session_and_power_resume_predicates_match_expected_win32_events() {
        assert!(is_power_resume_wparam(0x07));
        assert!(is_power_resume_wparam(0x12));
        assert!(!is_power_resume_wparam(0x0A));

        assert!(is_session_resume_event(0x1));
        assert!(is_session_resume_event(0x3));
        assert!(is_session_resume_event(0x8));
        assert!(!is_session_resume_event(0x7));
    }
}
