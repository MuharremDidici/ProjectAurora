//! Dedicated Pure Native on-demand Win32 + `CompositionSurface` + `OpticalGlassHost` (`Frosted Mica`)
//! Settings Studio window host (`aurora.exe --studio`).
//!
//! Mounts cleanly on launch, handles pointer/drag/wheel/keyboard (`Tab`, Arrows, `Enter`, `Space`,
//! `Esc`, `Ctrl+F`), `WM_DPICHANGED`, and `DXGI_ERROR_DEVICE_REMOVED` recovery, and tears down
//! every GPU/COM/Win32 resource deterministically on `WM_CLOSE` (`0 MB` idle footprint when closed).

use std::cell::RefCell;

use anyhow::{Context, Result};
use aurora_render::glass_guard::{probe_glass_environment, GlassEnvironment, GlassPolicy};
use aurora_render::{
    CompositionSurface, GpuContext, IconAtlas, LayoutFrame, OpticalGlassHost, RectF,
    TextLayoutCache,
};
use aurora_storage::{GlassCrashGuard, GlassEnvironmentCheck, GlassFallbackReason};
use windows::core::w;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetMessageW, LoadCursorW, RegisterClassW, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TranslateMessage, CS_DBLCLKS, GWLP_USERDATA, IDC_ARROW, MSG,
    SWP_FRAMECHANGED, SWP_NOZORDER, SW_SHOW, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

use crate::action_ids::StudioHitTarget;
use crate::layout::StudioLayout;
use crate::model::{StudioCommand, StudioSection, StudioState};
use crate::studio_host::{
    query_primary_work_area, widgets_changed_message_id, StudioHost, StudioHwndGuard,
};
use crate::studio_updater::StudioUpdaterWorker;
use crate::studio_wndproc::studio_wnd_proc;

/// Typed callback invoked synchronously whenever the Settings Studio emits a [`StudioCommand`].
pub type CommandCallback = Box<dyn FnMut(&StudioCommand)>;

/// Typed callback invoked whenever external disk/desktop state changes (registered OS message
/// `"AuroraV9WidgetsChanged"` or window re-activation `WM_ACTIVATE` with `LOWORD != WA_INACTIVE`).
/// Returns `true` when [`StudioState`] was modified so the Studio host immediately invalidates
/// its composition surface and repaints.
pub type ExternalSyncCallback = Box<dyn FnMut(&mut StudioState) -> bool>;

/// Bridges `aurora_storage::GlassCrashGuard` cleanly to `aurora_render::GlassPolicy` with zero
/// duplicate persistence files (`glass_guard.json` stays solely owned by `aurora-storage`).
pub struct StorageGlassPolicy {
    guard: GlassCrashGuard,
    env: GlassEnvironment,
    live_allowed: bool,
}

impl StorageGlassPolicy {
    pub fn new(guard: GlassCrashGuard, is_warp: bool) -> Self {
        let env = probe_glass_environment(is_warp);
        Self {
            guard,
            env,
            live_allowed: env.is_live_glass_supported(),
        }
    }

    pub fn from_environment(guard: GlassCrashGuard, env: GlassEnvironment) -> Self {
        Self {
            guard,
            env,
            live_allowed: env.is_live_glass_supported(),
        }
    }

    pub fn guard(&self) -> &GlassCrashGuard {
        &self.guard
    }

    fn storage_env_check(&self) -> GlassEnvironmentCheck {
        GlassEnvironmentCheck {
            is_rdp_session: self.env.is_rdp,
            is_warp_adapter: self.env.is_warp,
            high_contrast_enabled: self.env.is_high_contrast,
            transparency_disabled: !self.env.transparency_enabled,
            eco_mode_active: false,
        }
    }
}

impl GlassPolicy for StorageGlassPolicy {
    fn begin_live_glass_trial(&mut self) -> bool {
        let decision = self.guard.begin_startup_trial_now(self.storage_env_check());
        self.live_allowed = decision.allows_live_glass();
        self.live_allowed
    }

    fn is_live_glass_allowed(&self) -> bool {
        self.live_allowed
    }

    fn mark_compositor_unavailable(&mut self) {
        self.live_allowed = false;
        self.guard
            .force_opaque_fallback(GlassFallbackReason::EnvironmentUnsupported);
    }
}

/// Configuration options for launching the on-demand Settings Studio window.
pub struct StudioWindowOptions {
    pub title: String,
    pub custom_glass_guard_dir: Option<std::path::PathBuf>,
    pub on_command: Option<CommandCallback>,
    pub on_external_sync: Option<ExternalSyncCallback>,
}

impl Default for StudioWindowOptions {
    fn default() -> Self {
        Self {
            title: "Project Aurora — Settings Studio".into(),
            custom_glass_guard_dir: None,
            on_command: None,
            on_external_sync: None,
        }
    }
}

/// Pure testable keyboard handler shared by the Win32 WndProc and headless unit tests.
/// Returns `true` if the window should close (`Esc` when search is empty and unfocused).
pub fn handle_studio_key_event(
    state: &mut StudioState,
    frame: Option<&LayoutFrame>,
    vk: u16,
    ctrl: bool,
    shift: bool,
) -> bool {
    if ctrl && (vk == b'F' as u16 || vk == b'f' as u16) {
        state.search_focused = true;
        state.keyboard_focus_visible = true;
        state.bump_revision();
        return false;
    }

    if vk == VK_ESCAPE.0 {
        if !state.search_query.is_empty() {
            state.search_query.clear();
            state.bump_revision();
            return false;
        }
        if state.search_focused {
            state.search_focused = false;
            state.bump_revision();
            return false;
        }
        return true;
    }

    if state.search_focused && vk == VK_BACK.0 {
        if state.search_query.pop().is_some() {
            state.bump_revision();
        }
        return false;
    }

    if vk == VK_TAB.0 {
        state.search_focused = false;
        state.keyboard_focus_visible = true;
        if let Some(f) = frame {
            state.focused_node = f.next_focus(state.focused_node, shift);
            state.bump_revision();
        }
        return false;
    }

    if !state.search_focused && (vk == VK_UP.0 || vk == VK_DOWN.0) {
        let cur = state.active_section.index();
        let next = if vk == VK_UP.0 {
            if cur == 0 {
                StudioSection::ALL.len() - 1
            } else {
                cur - 1
            }
        } else {
            (cur + 1) % StudioSection::ALL.len()
        };
        if let Some(sec) = StudioSection::from_index(next) {
            state.set_section(sec);
        }
        return false;
    }

    if !state.search_focused && (vk == VK_PRIOR.0 || vk == VK_NEXT.0) {
        let page_step = (state.viewport_h_dip * 0.65).max(200.0);
        let delta = if vk == VK_PRIOR.0 {
            -page_step
        } else {
            page_step
        };
        let next = (state.scroll_y + delta).clamp(0.0, state.max_scroll_y);
        if (next - state.scroll_y).abs() > 0.5 {
            state.scroll_y = next;
            state.bump_revision();
        }
        return false;
    }

    if !state.search_focused && (vk == VK_LEFT.0 || vk == VK_RIGHT.0) {
        let delta = if vk == VK_LEFT.0 { -1.0_f32 } else { 1.0_f32 };
        if state.active_section == StudioSection::ThemesAndOptics {
            let next_blur = (state.blur_sigma + delta * 2.0).clamp(0.0, 32.0);
            state.set_blur_sigma(next_blur);
        }
        return false;
    }

    if vk == VK_RETURN.0 || (!state.search_focused && vk == VK_SPACE.0) {
        if state.search_focused && !state.search_query.is_empty() {
            let _ = state.apply_hit_action(
                StudioHitTarget::SearchResult(0).to_hit_action(),
                0.0,
                0.0,
                RectF::default(),
            );
            return false;
        }
        if let (Some(f), Some(fid)) = (frame, state.focused_node) {
            if let Some(node) = f.node_by_id(fid) {
                let _ = state.apply_hit_action(
                    node.action,
                    node.bounds.center_x(),
                    node.bounds.center_y(),
                    node.bounds,
                );
            }
        }
    }
    false
}

/// Handles printable UTF-16/Unicode character entry when the live search pill is focused.
pub fn handle_studio_char_input(state: &mut StudioState, ch: char) {
    if !state.search_focused || ch.is_control() {
        return;
    }
    if state.search_query.chars().count() < 64 {
        state.search_query.push(ch);
        state.bump_revision();
    }
}

/// Runs the dedicated Pure Native On-Demand Settings & Theme Studio window until closed.
/// On return, every GPU swapchain, WinRT `OpticalGlassHost`, `IconAtlas`, `TextLayoutCache`,
/// and Win32 `HWND` has been deterministically dropped (`0 MB` idle footprint when closed!).
pub fn run_settings_studio(
    state: &mut StudioState,
    mut opts: StudioWindowOptions,
) -> Result<Vec<StudioCommand>> {
    let work_area = query_primary_work_area();
    let gpu = GpuContext::new().context("Failed to initialize GpuContext for Settings Studio")?;
    let guard = GlassCrashGuard::new(opts.custom_glass_guard_dir.take());
    state.glass_guard_status = guard.load_state().status;
    state.glass_fallback_reason = guard.load_state().fallback_reason;
    let mut policy = StorageGlassPolicy::new(guard, gpu.is_warp());

    // SAFETY: Registers a dedicated class and creates a standard top-level frameless
    // `WS_EX_NOREDIRECTIONBITMAP` window with deterministic RAII `StudioHwndGuard` teardown.
    let hwnd = unsafe {
        let hinst = GetModuleHandleW(None)?;
        let cls = w!("ProjectAuroraSettingsStudioV9");
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(studio_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let title_w: Vec<u16> = opts
            .title
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let initial = StudioLayout::initial_window_rect_px(work_area, 1.0);
        CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            cls,
            windows::core::PCWSTR(title_w.as_ptr()),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU,
            initial.x,
            initial.y,
            initial.width,
            initial.height,
            None,
            None,
            hinst,
            None,
        )?
    };
    let _hwnd_guard = StudioHwndGuard { hwnd };

    // SAFETY: `hwnd` is a valid newly created window owned by this STA thread.
    let dpi = unsafe { GetDpiForWindow(hwnd).max(96) } as f32;
    let dpi_scale = dpi / 96.0;
    let rect_px = StudioLayout::initial_window_rect_px(work_area, dpi_scale);
    // SAFETY: Sizes and centers our owned window to its DPI-clamped initial bounds.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            rect_px.x,
            rect_px.y,
            rect_px.width,
            rect_px.height,
            SWP_NOZORDER | SWP_FRAMECHANGED,
        );
    }

    let init_w_px = rect_px.width.max(4) as u32;
    let init_h_px = rect_px.height.max(4) as u32;
    state.viewport_w_dip = init_w_px as f32 / dpi_scale;
    state.viewport_h_dip = init_h_px as f32 / dpi_scale;
    let glass = OpticalGlassHost::attach(hwnd, &mut policy).ok();
    let surface = CompositionSurface::new(&gpu, hwnd, init_w_px, init_h_px, dpi)?;

    let host = RefCell::new(StudioHost {
        hwnd,
        gpu,
        surface,
        glass,
        policy,
        text_cache: TextLayoutCache::new(),
        atlas: IconAtlas::new(),
        state,
        on_command: opts.on_command.take(),
        on_external_sync: opts.on_external_sync.take(),
        widgets_changed_msg: widgets_changed_message_id(),
        updater: StudioUpdaterWorker::new(),
        in_command_callback: false,
        pending_external_sync: false,
        last_frame: None,
        active_drag: None,
        dpi_scale,
        width_px: init_w_px,
        height_px: init_h_px,
        tracking_leave: false,
        emitted_commands: Vec::new(),
        closed: false,
    });

    let host_ptr: *const RefCell<StudioHost<'_>> = &host;
    // SAFETY: `host` lives on this stack frame for the entire lifetime of the modal message loop;
    // `GWLP_USERDATA` is reset to 0 before `host` drops and inside `StudioHwndGuard::drop`.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, host_ptr as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    host.borrow_mut().repaint();

    let mut msg = MSG::default();
    // SAFETY: Standard Win32 STA message loop running until `WM_CLOSE` posts `WM_QUIT`.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }

    host.borrow().policy.guard().mark_clean_shutdown();
    let commands = std::mem::take(&mut host.borrow_mut().emitted_commands);
    Ok(commands)
}
