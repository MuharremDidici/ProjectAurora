//! Lightweight safe COM `IDropTarget` implementation (`register_ole_drop_target` /
//! `revoke_ole_drop_target`) delivering live `DragEnter`/`DragOver`/`DragLeave`/`Drop`
//! coordinates for Explorer `CF_HDROP` file & folder drags (`Item #2`).
//!
//! Fails gracefully if the calling thread cannot initialize OLE (e.g. MTA thread), keeping
//! standard `WM_DROPFILES` fallback intact.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::implement;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, OleUninitialize, RegisterDragDrop,
    ReleaseStgMedium, RevokeDragDrop, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

const MAX_DROPPED_ITEMS: u32 = 4096;
const MAX_DROPPED_PATH_CHARS: usize = 32_768;

/// Callbacks invoked on the UI STA thread during live OLE `CF_HDROP` drag-and-drop gestures.
pub struct DropTargetCallbacks {
    pub on_drag_over: Box<dyn Fn(i32, i32) + Send + Sync>,
    pub on_drag_leave: Box<dyn Fn() + Send + Sync>,
    pub on_drop: Box<dyn Fn(Vec<String>, i32, i32) + Send + Sync>,
}

impl DropTargetCallbacks {
    pub fn new(
        on_drag_over: impl Fn(i32, i32) + Send + Sync + 'static,
        on_drag_leave: impl Fn() + Send + Sync + 'static,
        on_drop: impl Fn(Vec<String>, i32, i32) + Send + Sync + 'static,
    ) -> Self {
        Self {
            on_drag_over: Box::new(on_drag_over),
            on_drag_leave: Box::new(on_drag_leave),
            on_drop: Box::new(on_drop),
        }
    }
}

/// Canonical `FORMATETC` descriptor matching Explorer `CF_HDROP` file/folder payloads.
pub(crate) fn hdrop_formatetc() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// Deterministic RAII guard releasing an OLE `STGMEDIUM` via `ReleaseStgMedium` on drop.
struct StgMediumGuard(STGMEDIUM);

impl Drop for StgMediumGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` was populated by a successful `IDataObject::GetData` call and is
        // released exactly once here; we never call `DragFinish` on OLE-owned `HDROP` handles.
        unsafe {
            ReleaseStgMedium(&mut self.0);
        }
    }
}

fn data_object_has_hdrop(data_obj: Option<&IDataObject>) -> bool {
    let Some(obj) = data_obj else {
        return false;
    };
    let fmt = hdrop_formatetc();
    // SAFETY: `obj` is a valid COM `IDataObject` pointer passed by OLE; `fmt` is stack-owned.
    unsafe { obj.QueryGetData(&fmt).is_ok() }
}

fn extract_paths_from_data_object(data_obj: Option<&IDataObject>) -> Vec<String> {
    let Some(obj) = data_obj else {
        return Vec::new();
    };
    let fmt = hdrop_formatetc();
    // SAFETY: `obj` is a live COM `IDataObject`; returned `STGMEDIUM` is owned by `StgMediumGuard`.
    let Ok(medium) = (unsafe { obj.GetData(&fmt) }) else {
        return Vec::new();
    };
    let guard = StgMediumGuard(medium);
    if guard.0.tymed != TYMED_HGLOBAL.0 as u32 {
        return Vec::new();
    }
    // SAFETY: `tymed == TYMED_HGLOBAL` guarantees the `hGlobal` union arm is active; `DragQueryFileW`
    // only reads the `DROPFILES` buffer while `guard` holds the medium alive (never `DragFinish`).
    unsafe {
        let hglobal = guard.0.u.hGlobal;
        if hglobal.0.is_null() {
            return Vec::new();
        }
        let hdrop = HDROP(hglobal.0);
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        if count == u32::MAX || count == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(count.min(MAX_DROPPED_ITEMS) as usize);
        for i in 0..count.min(MAX_DROPPED_ITEMS) {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            if len > 0 && len < MAX_DROPPED_PATH_CHARS {
                let mut buf = vec![0u16; len + 1];
                let copied = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
                let path = String::from_utf16_lossy(&buf[..copied]);
                if !path.is_empty() {
                    out.push(path);
                }
            }
        }
        out
    }
}

fn write_drop_effect(pdweffect: *mut DROPEFFECT, effect: DROPEFFECT) {
    if !pdweffect.is_null() {
        // SAFETY: OLE passes a valid writable `*mut DROPEFFECT` out-parameter to `IDropTarget`.
        unsafe {
            *pdweffect = effect;
        }
    }
}

#[implement(IDropTarget)]
struct AuroraDropTarget {
    callbacks: DropTargetCallbacks,
    accepts_drag: AtomicBool,
}

impl IDropTarget_Impl for AuroraDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let accepted = data_object_has_hdrop(pdataobj);
        self.accepts_drag.store(accepted, Ordering::Release);
        if accepted {
            write_drop_effect(pdweffect, DROPEFFECT_COPY);
            (self.callbacks.on_drag_over)(pt.x, pt.y);
        } else {
            write_drop_effect(pdweffect, DROPEFFECT_NONE);
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        if self.accepts_drag.load(Ordering::Acquire) {
            write_drop_effect(pdweffect, DROPEFFECT_COPY);
            (self.callbacks.on_drag_over)(pt.x, pt.y);
        } else {
            write_drop_effect(pdweffect, DROPEFFECT_NONE);
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows_core::Result<()> {
        if self.accepts_drag.swap(false, Ordering::AcqRel) {
            (self.callbacks.on_drag_leave)();
        }
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let was_accepted = self.accepts_drag.swap(false, Ordering::AcqRel);
        let paths = extract_paths_from_data_object(pdataobj);
        if !paths.is_empty() {
            write_drop_effect(pdweffect, DROPEFFECT_COPY);
            (self.callbacks.on_drop)(paths, pt.x, pt.y);
        } else {
            write_drop_effect(pdweffect, DROPEFFECT_NONE);
            if was_accepted {
                (self.callbacks.on_drag_leave)();
            }
        }
        Ok(())
    }
}

/// Initializes OLE on the current UI STA thread and registers an `IDropTarget` for `hwnd`.
///
/// Returns `true` on success (caller should later call [`revoke_ole_drop_target`] before
/// `DestroyWindow`). Returns `false` cleanly if OLE initialization or `RegisterDragDrop` fails,
/// leaving standard `WM_DROPFILES` handling intact.
pub fn register_ole_drop_target(hwnd: HWND, callbacks: DropTargetCallbacks) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    // SAFETY: Validates `hwnd`, initializes per-thread OLE (which requires STA; fails gracefully
    // on MTA threads), and registers our ref-counted COM `IDropTarget`. If `RegisterDragDrop`
    // fails, `OleUninitialize` balances the `OleInitialize` call immediately.
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return false;
        }
        if OleInitialize(None).is_err() {
            return false;
        }
        let target: IDropTarget = AuroraDropTarget {
            callbacks,
            accepts_drag: AtomicBool::new(false),
        }
        .into();
        if RegisterDragDrop(hwnd, &target).is_ok() {
            true
        } else {
            OleUninitialize();
            false
        }
    }
}

/// Revokes a previously registered OLE `IDropTarget` on `hwnd` and balances `OleUninitialize`.
/// Returns `true` when an active OLE registration was revoked.
pub fn revoke_ole_drop_target(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    // SAFETY: `RevokeDragDrop` succeeds only if `hwnd` currently has an active OLE drop target,
    // ensuring `OleUninitialize` is paired 1:1 with the earlier successful `register_ole_drop_target`.
    unsafe {
        if RevokeDragDrop(hwnd).is_ok() {
            OleUninitialize();
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;
    use windows::core::w;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::DragAcceptFiles;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
        WS_EX_ACCEPTFILES, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    unsafe extern "system" fn test_def_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: Delegates test window messages to standard Win32 `DefWindowProcW`.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    #[test]
    fn hdrop_formatetc_matches_cf_hdrop_and_hglobal() {
        let fmt = hdrop_formatetc();
        assert_eq!(fmt.cfFormat, CF_HDROP.0);
        assert_eq!(fmt.dwAspect, DVASPECT_CONTENT.0);
        assert_eq!(fmt.lindex, -1);
        assert_eq!(fmt.tymed, TYMED_HGLOBAL.0 as u32);
    }

    #[test]
    fn register_and_revoke_ole_drop_target_roundtrips_on_live_hwnd() {
        assert!(!register_ole_drop_target(
            HWND::default(),
            DropTargetCallbacks::new(|_, _| {}, || {}, |_, _, _| {}),
        ));
        assert!(!revoke_ole_drop_target(HWND::default()));

        let handle = std::thread::spawn(|| {
            let over_count = Arc::new(AtomicUsize::new(0));
            let oc = Arc::clone(&over_count);
            // SAFETY: Dedicated test thread creates a hidden popup HWND with `WS_EX_ACCEPTFILES`
            // + `DragAcceptFiles`, registers/revokes COM `IDropTarget`, and destroys the HWND.
            unsafe {
                let hinst = GetModuleHandleW(None).unwrap();
                let cls = w!("AuroraOleDropTestWnd");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(test_def_wnd_proc),
                    hInstance: hinst.into(),
                    lpszClassName: cls,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES,
                    cls,
                    w!("DropTest"),
                    WS_POPUP,
                    -32000,
                    -32000,
                    32,
                    32,
                    None,
                    None,
                    hinst,
                    None,
                )
                .unwrap();
                DragAcceptFiles(hwnd, true);

                let ok = register_ole_drop_target(
                    hwnd,
                    DropTargetCallbacks::new(
                        move |_, _| {
                            oc.fetch_add(1, Ordering::Relaxed);
                        },
                        || {},
                        |_, _, _| {},
                    ),
                );
                assert!(
                    ok,
                    "OLE IDropTarget registration must succeed on fresh STA thread"
                );
                assert!(revoke_ole_drop_target(hwnd));
                // Second revoke is a safe no-op (never double-calls OleUninitialize)
                assert!(!revoke_ole_drop_target(hwnd));
                let _ = DestroyWindow(hwnd);
            }
        });
        handle.join().unwrap();
    }

    #[test]
    fn register_ole_drop_target_fails_gracefully_on_mta_thread() {
        let handle = std::thread::spawn(|| {
            // SAFETY: Initializes COM as MTA on this isolated test thread to verify graceful
            // fallback (`false`) when `OleInitialize` returns `RPC_E_CHANGED_MODE`.
            unsafe {
                let init_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let hinst = GetModuleHandleW(None).unwrap();
                let cls = w!("AuroraOleMtaTestWnd");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(test_def_wnd_proc),
                    hInstance: hinst.into(),
                    lpszClassName: cls,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES,
                    cls,
                    w!("MtaDropTest"),
                    WS_POPUP,
                    -32000,
                    -32000,
                    16,
                    16,
                    None,
                    None,
                    hinst,
                    None,
                )
                .unwrap();
                let ok = register_ole_drop_target(
                    hwnd,
                    DropTargetCallbacks::new(|_, _| {}, || {}, |_, _, _| {}),
                );
                assert!(!ok, "OLE init must fail gracefully on MTA thread");
                let _ = DestroyWindow(hwnd);
                if init_ok {
                    CoUninitialize();
                }
            }
        });
        handle.join().unwrap();
    }
}
