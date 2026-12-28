//! Native Windows UI Automation (`WM_GETOBJECT` -> `IRawElementProviderFragmentRoot`)
//! directly projecting retained [`LayoutFrame`] nodes with strict generation-token retirement
//! (`DESIGN_SYSTEM.md` §9.2).

use std::sync::Arc;

use aurora_render::{A11yRole, LayoutFrame, LayoutNode, NodeId, RectF};
use crossbeam_channel::Sender;
use parking_lot::RwLock;
use windows::core::{implement, IUnknown, HRESULT, VARIANT};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::UI::Accessibility::{
    IRawElementProviderFragment, IRawElementProviderFragmentRoot,
    IRawElementProviderFragmentRoot_Impl, IRawElementProviderFragment_Impl,
    IRawElementProviderSimple, IRawElementProviderSimple_Impl, NavigateDirection,
    NavigateDirection_FirstChild, NavigateDirection_LastChild, ProviderOptions,
    ProviderOptions_ServerSideProvider, ProviderOptions_UseComThreading, UIA_ButtonControlTypeId,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_GroupControlTypeId,
    UIA_ImageControlTypeId, UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId,
    UIA_IsEnabledPropertyId, UIA_ListControlTypeId, UIA_ListItemControlTypeId,
    UIA_MenuControlTypeId, UIA_MenuItemControlTypeId, UIA_NamePropertyId, UIA_PaneControlTypeId,
    UIA_SliderControlTypeId, UIA_StatusBarControlTypeId, UIA_TabControlTypeId,
    UIA_TabItemControlTypeId, UIA_TextControlTypeId, UIA_ToolBarControlTypeId,
    UIA_WindowControlTypeId, UiaHostProviderFromHwnd, UiaRect, UiaReturnRawElementProvider,
    UIA_CONTROLTYPE_ID, UIA_PATTERN_ID, UIA_PROPERTY_ID,
};

use crate::a11y_fragment::NodeFragmentProvider;

/// `UIA_E_ELEMENTNOTAVAILABLE` (`0x80040201`) returned when a stale generation token retires.
pub const UIA_E_ELEMENTNOTAVAILABLE: HRESULT = HRESULT(0x8004_0201_u32 as i32);

/// Typed UIA invocation event dispatched ONLY after generation-token validation succeeds.
#[derive(Debug, Clone, PartialEq)]
pub enum A11yCommand {
    Invoke {
        node_id: NodeId,
        generation_token: u64,
    },
    Toggle {
        node_id: NodeId,
        generation_token: u64,
    },
    SetRangeValue {
        node_id: NodeId,
        generation_token: u64,
        value_0_100: f64,
    },
    SetTextValue {
        node_id: NodeId,
        generation_token: u64,
        text: String,
    },
    Select {
        node_id: NodeId,
        generation_token: u64,
    },
    SetFocus {
        node_id: NodeId,
        generation_token: u64,
    },
}

/// Shared UIA snapshot handle updated each time a surface produces a new immutable `LayoutFrame`.
#[derive(Clone)]
pub struct A11yBridge {
    hwnd_raw: isize,
    root_name: Arc<str>,
    pub(crate) frame: Arc<RwLock<LayoutFrame>>,
    tx: Sender<A11yCommand>,
}

impl A11yBridge {
    pub fn new(
        hwnd: HWND,
        root_name: impl Into<Arc<str>>,
        initial_frame: LayoutFrame,
        tx: Sender<A11yCommand>,
    ) -> Self {
        Self {
            hwnd_raw: hwnd.0 as isize,
            root_name: root_name.into(),
            frame: Arc::new(RwLock::new(initial_frame)),
            tx,
        }
    }

    /// Replaces the retained `LayoutFrame`, immediately retiring every older generation token.
    pub fn publish_frame(&self, frame: LayoutFrame) {
        *self.frame.write() = frame;
    }

    pub fn current_generation_token(&self) -> u64 {
        self.frame.read().generation_token
    }

    /// Handles `WM_GETOBJECT` (`OBJID_CLIENT`) by returning our live UIA fragment root provider.
    pub fn handle_wm_getobject(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let provider: IRawElementProviderSimple = SurfaceRootProvider {
            bridge: self.clone(),
        }
        .into();
        // SAFETY: `hwnd` is the window receiving `WM_GETOBJECT`; `provider` is a valid COM
        // `IRawElementProviderSimple` instance marshaled by `UiaReturnRawElementProvider`.
        unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &provider) }
    }

    /// Validates `(node_id, token)` against the active frame before dispatching `cmd`.
    /// Returns `Err(UIA_E_ELEMENTNOTAVAILABLE)` whenever the token retired or node vanished/disabled.
    pub fn dispatch_validated(
        &self,
        node_id: NodeId,
        token: u64,
        cmd: A11yCommand,
    ) -> windows_core::Result<()> {
        let guard = self.frame.read();
        if !guard.is_token_valid(token) {
            return Err(windows_core::Error::from(UIA_E_ELEMENTNOTAVAILABLE));
        }
        let Some(node) = guard.node_by_id(node_id) else {
            return Err(windows_core::Error::from(UIA_E_ELEMENTNOTAVAILABLE));
        };
        if !node.interactive || node.a11y.state.disabled {
            return Err(windows_core::Error::from(UIA_E_ELEMENTNOTAVAILABLE));
        }
        drop(guard);
        let _ = self.tx.try_send(cmd);
        Ok(())
    }

    pub(crate) fn hwnd(&self) -> HWND {
        HWND(self.hwnd_raw as *mut std::ffi::c_void)
    }

    pub(crate) fn screen_rect(&self, rect_dip: RectF, dpi_scale: f32) -> UiaRect {
        let scale = dpi_scale.max(0.5);
        let mut origin = POINT {
            x: (rect_dip.x * scale).round() as i32,
            y: (rect_dip.y * scale).round() as i32,
        };
        let hwnd = self.hwnd();
        if !hwnd.0.is_null() {
            // SAFETY: `hwnd` is a valid Win32 window handle; `origin` is a stack-allocated `POINT`.
            unsafe {
                let _ = ClientToScreen(hwnd, &mut origin);
            }
        }
        UiaRect {
            left: f64::from(origin.x),
            top: f64::from(origin.y),
            width: f64::from((rect_dip.w * scale).max(0.0)),
            height: f64::from((rect_dip.h * scale).max(0.0)),
        }
    }

    pub(crate) fn snapshot_node(&self, node_id: NodeId, token: u64) -> Option<(LayoutNode, f32)> {
        let guard = self.frame.read();
        if !guard.is_token_valid(token) {
            return None;
        }
        let node = guard.node_by_id(node_id)?.clone();
        Some((node, guard.dpi_scale))
    }

    pub(crate) fn fragment_for(&self, node_id: NodeId, token: u64) -> IRawElementProviderFragment {
        NodeFragmentProvider {
            bridge: self.clone(),
            node_id,
            generation_token: token,
        }
        .into()
    }

    pub(crate) fn root_fragment(&self) -> IRawElementProviderFragment {
        SurfaceRootProvider {
            bridge: self.clone(),
        }
        .into()
    }

    pub(crate) fn root_fragment_root(&self) -> IRawElementProviderFragmentRoot {
        SurfaceRootProvider {
            bridge: self.clone(),
        }
        .into()
    }

    pub(crate) fn root_simple(&self) -> IRawElementProviderSimple {
        SurfaceRootProvider {
            bridge: self.clone(),
        }
        .into()
    }
}

/// Maps Aurora's semantic [`A11yRole`] to the canonical Windows UI Automation control type ID.
pub const fn map_role_to_uia_control_type(role: A11yRole) -> UIA_CONTROLTYPE_ID {
    match role {
        A11yRole::Window => UIA_WindowControlTypeId,
        A11yRole::Pane => UIA_PaneControlTypeId,
        A11yRole::Toolbar => UIA_ToolBarControlTypeId,
        A11yRole::Button | A11yRole::ToggleButton => UIA_ButtonControlTypeId,
        A11yRole::Slider => UIA_SliderControlTypeId,
        A11yRole::TextEdit => UIA_EditControlTypeId,
        A11yRole::List => UIA_ListControlTypeId,
        A11yRole::ListItem => UIA_ListItemControlTypeId,
        A11yRole::Menu => UIA_MenuControlTypeId,
        A11yRole::MenuItem => UIA_MenuItemControlTypeId,
        A11yRole::Tab => UIA_TabControlTypeId,
        A11yRole::TabItem => UIA_TabItemControlTypeId,
        A11yRole::Status => UIA_StatusBarControlTypeId,
        A11yRole::Text => UIA_TextControlTypeId,
        A11yRole::Group => UIA_GroupControlTypeId,
        A11yRole::Image => UIA_ImageControlTypeId,
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
struct SurfaceRootProvider {
    bridge: A11yBridge,
}

impl IRawElementProviderSimple_Impl for SurfaceRootProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions(
            ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0,
        ))
    }

    fn GetPatternProvider(&self, _patternid: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        Err(windows_core::Error::empty())
    }

    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        let val = if propertyid == UIA_ControlTypePropertyId {
            VARIANT::from(UIA_PaneControlTypeId.0)
        } else if propertyid == UIA_NamePropertyId {
            VARIANT::from(self.bridge.root_name.as_ref())
        } else if propertyid == UIA_IsControlElementPropertyId
            || propertyid == UIA_IsContentElementPropertyId
            || propertyid == UIA_IsEnabledPropertyId
        {
            VARIANT::from(true)
        } else {
            VARIANT::default()
        };
        Ok(val)
    }

    fn HostRawElementProvider(&self) -> windows_core::Result<IRawElementProviderSimple> {
        let hwnd = self.bridge.hwnd();
        if hwnd.0.is_null() {
            return Err(windows_core::Error::empty());
        }
        // SAFETY: `hwnd` is the live window hosting this UIA fragment root.
        unsafe { UiaHostProviderFromHwnd(hwnd) }
    }
}

impl IRawElementProviderFragment_Impl for SurfaceRootProvider_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        let guard = self.bridge.frame.read();
        let token = guard.generation_token;
        let child = if direction == NavigateDirection_FirstChild {
            guard.nodes().first().map(|n| n.id)
        } else if direction == NavigateDirection_LastChild {
            guard.nodes().last().map(|n| n.id)
        } else {
            None
        };
        drop(guard);
        match child {
            Some(id) => Ok(self.bridge.fragment_for(id, token)),
            None => Err(windows_core::Error::empty()),
        }
    }

    fn GetRuntimeId(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let guard = self.bridge.frame.read();
        Ok(self.bridge.screen_rect(guard.viewport_dip, guard.dpi_scale))
    }

    fn GetEmbeddedFragmentRoots(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> windows_core::Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        // SAFETY: `self` is a heap-allocated `#[implement]` COM object managed by refcounting.
        unsafe { self.cast() }
    }
}

impl IRawElementProviderFragmentRoot_Impl for SurfaceRootProvider_Impl {
    fn ElementProviderFromPoint(
        &self,
        x: f64,
        y: f64,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        let guard = self.bridge.frame.read();
        let scale = guard.dpi_scale.max(0.5);
        let mut origin = POINT::default();
        let hwnd = self.bridge.hwnd();
        if !hwnd.0.is_null() {
            // SAFETY: `hwnd` is valid; `origin` maps client `(0,0)` to screen coordinates.
            unsafe {
                let _ = ClientToScreen(hwnd, &mut origin);
            }
        }
        let dip_x = (x as f32 - origin.x as f32) / scale;
        let dip_y = (y as f32 - origin.y as f32) / scale;
        let hit = guard
            .hit_test(dip_x, dip_y)
            .map(|n| (n.id, guard.generation_token));
        drop(guard);
        match hit {
            Some((id, token)) => Ok(self.bridge.fragment_for(id, token)),
            // SAFETY: `self` is a heap-allocated `#[implement]` COM object.
            None => unsafe { self.cast() },
        }
    }

    fn GetFocus(&self) -> windows_core::Result<IRawElementProviderFragment> {
        let guard = self.bridge.frame.read();
        let focused = guard
            .nodes()
            .iter()
            .find(|n| n.a11y.state.focused)
            .map(|n| (n.id, guard.generation_token));
        drop(guard);
        match focused {
            Some((id, token)) => Ok(self.bridge.fragment_for(id, token)),
            None => Err(windows_core::Error::empty()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_render::{A11yNode, A11yState, HitAction};

    fn build_frame(gen_token: u64, disabled: bool) -> LayoutFrame {
        let mut b =
            LayoutFrame::builder(gen_token, gen_token, RectF::new(0.0, 0.0, 400.0, 60.0), 1.5);
        b.push_node(LayoutNode {
            id: NodeId(7),
            bounds: RectF::new(10.0, 10.0, 80.0, 32.0),
            clip: None,
            z_index: 0,
            interactive: true,
            focusable: true,
            focus_order: Some(1),
            action: HitAction::Invoke(7),
            a11y: A11yNode::new(A11yRole::Button, "Odak Modu", gen_token).with_state(A11yState {
                disabled,
                ..Default::default()
            }),
            tooltip: None,
        });
        b.build()
    }

    #[test]
    fn uia_token_retirement_blocks_stale_invocations_after_frame_refresh() {
        let (tx, rx) = crossbeam_channel::bounded(8);
        let bridge = A11yBridge::new(HWND::default(), "Aurora Dock", build_frame(1, false), tx);

        assert!(bridge
            .dispatch_validated(
                NodeId(7),
                1,
                A11yCommand::Invoke {
                    node_id: NodeId(7),
                    generation_token: 1,
                },
            )
            .is_ok());
        assert_eq!(
            rx.try_recv().ok(),
            Some(A11yCommand::Invoke {
                node_id: NodeId(7),
                generation_token: 1,
            })
        );

        // Publish generation 2 -> token 1 is retired and fires ZERO actions
        bridge.publish_frame(build_frame(2, false));
        let stale = bridge.dispatch_validated(
            NodeId(7),
            1,
            A11yCommand::Invoke {
                node_id: NodeId(7),
                generation_token: 1,
            },
        );
        assert_eq!(
            stale.err().map(|e| e.code()),
            Some(UIA_E_ELEMENTNOTAVAILABLE)
        );
        assert!(rx.try_recv().is_err());

        // Disabled nodes also reject invocations
        bridge.publish_frame(build_frame(3, true));
        let dis = bridge.dispatch_validated(
            NodeId(7),
            3,
            A11yCommand::Invoke {
                node_id: NodeId(7),
                generation_token: 3,
            },
        );
        assert_eq!(dis.err().map(|e| e.code()), Some(UIA_E_ELEMENTNOTAVAILABLE));
    }

    #[test]
    fn uia_role_mapping_covers_interactive_controls() {
        assert_eq!(
            map_role_to_uia_control_type(A11yRole::Button),
            UIA_ButtonControlTypeId
        );
        assert_eq!(
            map_role_to_uia_control_type(A11yRole::ToggleButton),
            UIA_ButtonControlTypeId
        );
        assert_eq!(
            map_role_to_uia_control_type(A11yRole::Slider),
            UIA_SliderControlTypeId
        );
        assert_eq!(
            map_role_to_uia_control_type(A11yRole::TextEdit),
            UIA_EditControlTypeId
        );
        assert_eq!(
            map_role_to_uia_control_type(A11yRole::MenuItem),
            UIA_MenuItemControlTypeId
        );
    }
}
