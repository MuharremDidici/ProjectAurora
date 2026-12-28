//! Child UI Automation fragment & pattern providers (`IInvokeProvider`, `IToggleProvider`,
//! `IRangeValueProvider`, `IValueProvider`, `ISelectionItemProvider`) projecting individual
//! `LayoutNode` elements with generation-token retirement.

use aurora_render::{A11yRole, NodeId};
use windows::core::{implement, IUnknown, BSTR, PCWSTR, VARIANT};
use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::VT_I4;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IInvokeProvider_Impl, IRangeValueProvider, IRangeValueProvider_Impl,
    IRawElementProviderFragment, IRawElementProviderFragmentRoot, IRawElementProviderFragment_Impl,
    IRawElementProviderSimple, IRawElementProviderSimple_Impl, ISelectionItemProvider,
    ISelectionItemProvider_Impl, IToggleProvider, IToggleProvider_Impl, IValueProvider,
    IValueProvider_Impl, NavigateDirection, NavigateDirection_NextSibling,
    NavigateDirection_Parent, NavigateDirection_PreviousSibling, ProviderOptions,
    ProviderOptions_ServerSideProvider, ProviderOptions_UseComThreading, ToggleState,
    ToggleState_Off, ToggleState_On, UIA_ControlTypePropertyId, UIA_HasKeyboardFocusPropertyId,
    UIA_InvokePatternId, UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId,
    UIA_IsEnabledPropertyId, UIA_IsKeyboardFocusablePropertyId, UIA_NamePropertyId,
    UIA_RangeValuePatternId, UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
    UiaAppendRuntimeId, UiaRect, UIA_PATTERN_ID, UIA_PROPERTY_ID,
};

use crate::a11y::{
    map_role_to_uia_control_type, A11yBridge, A11yCommand, UIA_E_ELEMENTNOTAVAILABLE,
};

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IRangeValueProvider,
    IValueProvider,
    ISelectionItemProvider
)]
pub(crate) struct NodeFragmentProvider {
    pub(crate) bridge: A11yBridge,
    pub(crate) node_id: NodeId,
    pub(crate) generation_token: u64,
}

impl IRawElementProviderSimple_Impl for NodeFragmentProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions(
            ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0,
        ))
    }

    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        let Some((node, _)) = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
        else {
            return Err(windows_core::Error::empty());
        };
        let supported = if patternid == UIA_InvokePatternId {
            matches!(
                node.a11y.role,
                A11yRole::Button | A11yRole::MenuItem | A11yRole::ListItem
            )
        } else if patternid == UIA_TogglePatternId {
            matches!(node.a11y.role, A11yRole::ToggleButton)
        } else if patternid == UIA_RangeValuePatternId {
            matches!(node.a11y.role, A11yRole::Slider)
        } else if patternid == UIA_ValuePatternId {
            matches!(node.a11y.role, A11yRole::TextEdit)
        } else if patternid == UIA_SelectionItemPatternId {
            matches!(node.a11y.role, A11yRole::TabItem | A11yRole::ListItem)
        } else {
            false
        };
        if supported {
            // SAFETY: `self` is a heap-allocated `#[implement]` COM object managed by refcounting.
            unsafe { self.cast() }
        } else {
            Err(windows_core::Error::empty())
        }
    }

    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        let Some((node, _)) = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
        else {
            return Ok(VARIANT::default());
        };
        let val = if propertyid == UIA_ControlTypePropertyId {
            VARIANT::from(map_role_to_uia_control_type(node.a11y.role).0)
        } else if propertyid == UIA_NamePropertyId {
            VARIANT::from(node.a11y.name.as_str())
        } else if propertyid == UIA_IsControlElementPropertyId
            || propertyid == UIA_IsContentElementPropertyId
        {
            VARIANT::from(true)
        } else if propertyid == UIA_IsEnabledPropertyId {
            VARIANT::from(!node.a11y.state.disabled)
        } else if propertyid == UIA_IsKeyboardFocusablePropertyId {
            VARIANT::from(node.focusable)
        } else if propertyid == UIA_HasKeyboardFocusPropertyId {
            VARIANT::from(node.a11y.state.focused)
        } else {
            VARIANT::default()
        };
        Ok(val)
    }

    fn HostRawElementProvider(&self) -> windows_core::Result<IRawElementProviderSimple> {
        Err(windows_core::Error::empty())
    }
}

impl IRawElementProviderFragment_Impl for NodeFragmentProvider_Impl {
    fn Navigate(
        &self,
        direction: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        if direction == NavigateDirection_Parent {
            return Ok(self.bridge.root_fragment());
        }
        let guard = self.bridge.frame.read();
        if !guard.is_token_valid(self.generation_token) {
            return Err(windows_core::Error::empty());
        }
        let nodes = guard.nodes();
        let pos = nodes.iter().position(|n| n.id == self.node_id);
        let neighbor = if let Some(i) = pos {
            if direction == NavigateDirection_NextSibling {
                nodes.get(i + 1).map(|n| n.id)
            } else if direction == NavigateDirection_PreviousSibling && i > 0 {
                nodes.get(i - 1).map(|n| n.id)
            } else {
                None
            }
        } else {
            None
        };
        drop(guard);
        match neighbor {
            Some(id) => Ok(self.bridge.fragment_for(id, self.generation_token)),
            None => Err(windows_core::Error::empty()),
        }
    }

    fn GetRuntimeId(&self) -> windows_core::Result<*mut SAFEARRAY> {
        create_runtime_id_safearray(self.node_id)
    }

    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let Some((node, dpi_scale)) = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
        else {
            return Ok(UiaRect::default());
        };
        Ok(self.bridge.screen_rect(node.bounds, dpi_scale))
    }

    fn GetEmbeddedFragmentRoots(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> windows_core::Result<()> {
        self.bridge.dispatch_validated(
            self.node_id,
            self.generation_token,
            A11yCommand::SetFocus {
                node_id: self.node_id,
                generation_token: self.generation_token,
            },
        )
    }

    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.bridge.root_fragment_root())
    }
}

impl IInvokeProvider_Impl for NodeFragmentProvider_Impl {
    fn Invoke(&self) -> windows_core::Result<()> {
        self.bridge.dispatch_validated(
            self.node_id,
            self.generation_token,
            A11yCommand::Invoke {
                node_id: self.node_id,
                generation_token: self.generation_token,
            },
        )
    }
}

impl IToggleProvider_Impl for NodeFragmentProvider_Impl {
    fn Toggle(&self) -> windows_core::Result<()> {
        self.bridge.dispatch_validated(
            self.node_id,
            self.generation_token,
            A11yCommand::Toggle {
                node_id: self.node_id,
                generation_token: self.generation_token,
            },
        )
    }

    fn ToggleState(&self) -> windows_core::Result<ToggleState> {
        let Some((node, _)) = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
        else {
            return Err(windows_core::Error::from(UIA_E_ELEMENTNOTAVAILABLE));
        };
        Ok(if node.a11y.state.checked {
            ToggleState_On
        } else {
            ToggleState_Off
        })
    }
}

impl IRangeValueProvider_Impl for NodeFragmentProvider_Impl {
    fn SetValue(&self, val: f64) -> windows_core::Result<()> {
        self.bridge.dispatch_validated(
            self.node_id,
            self.generation_token,
            A11yCommand::SetRangeValue {
                node_id: self.node_id,
                generation_token: self.generation_token,
                value_0_100: val.clamp(0.0, 100.0),
            },
        )
    }

    fn Value(&self) -> windows_core::Result<f64> {
        let Some((node, _)) = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
        else {
            return Err(windows_core::Error::from(UIA_E_ELEMENTNOTAVAILABLE));
        };
        let parsed = node
            .a11y
            .value
            .as_deref()
            .and_then(|v| v.trim().trim_end_matches('%').parse::<f64>().ok())
            .unwrap_or(0.0);
        Ok(parsed.clamp(0.0, 100.0))
    }

    fn IsReadOnly(&self) -> windows_core::Result<BOOL> {
        Ok(BOOL(0))
    }
    fn Maximum(&self) -> windows_core::Result<f64> {
        Ok(100.0)
    }
    fn Minimum(&self) -> windows_core::Result<f64> {
        Ok(0.0)
    }
    fn LargeChange(&self) -> windows_core::Result<f64> {
        Ok(10.0)
    }
    fn SmallChange(&self) -> windows_core::Result<f64> {
        Ok(2.0)
    }
}

impl IValueProvider_Impl for NodeFragmentProvider_Impl {
    fn SetValue(&self, val: &PCWSTR) -> windows_core::Result<()> {
        // SAFETY: `val` is a COM-provided NUL-terminated UTF-16 string pointer (`PCWSTR`).
        let text = unsafe { val.to_string() }.unwrap_or_default();
        self.bridge.dispatch_validated(
            self.node_id,
            self.generation_token,
            A11yCommand::SetTextValue {
                node_id: self.node_id,
                generation_token: self.generation_token,
                text,
            },
        )
    }

    fn Value(&self) -> windows_core::Result<BSTR> {
        let Some((node, _)) = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
        else {
            return Err(windows_core::Error::from(UIA_E_ELEMENTNOTAVAILABLE));
        };
        Ok(BSTR::from(node.a11y.value.as_deref().unwrap_or("")))
    }

    fn IsReadOnly(&self) -> windows_core::Result<BOOL> {
        let ro = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
            .is_some_and(|(n, _)| n.a11y.state.read_only);
        Ok(BOOL::from(ro))
    }
}

impl ISelectionItemProvider_Impl for NodeFragmentProvider_Impl {
    fn Select(&self) -> windows_core::Result<()> {
        self.bridge.dispatch_validated(
            self.node_id,
            self.generation_token,
            A11yCommand::Select {
                node_id: self.node_id,
                generation_token: self.generation_token,
            },
        )
    }

    fn AddToSelection(&self) -> windows_core::Result<()> {
        self.Select()
    }

    fn RemoveFromSelection(&self) -> windows_core::Result<()> {
        Ok(())
    }

    fn IsSelected(&self) -> windows_core::Result<BOOL> {
        let sel = self
            .bridge
            .snapshot_node(self.node_id, self.generation_token)
            .is_some_and(|(n, _)| n.a11y.state.selected);
        Ok(BOOL::from(sel))
    }

    fn SelectionContainer(&self) -> windows_core::Result<IRawElementProviderSimple> {
        Ok(self.bridge.root_simple())
    }
}

fn create_runtime_id_safearray(node_id: NodeId) -> windows_core::Result<*mut SAFEARRAY> {
    let vals: [i32; 2] = [UiaAppendRuntimeId as i32, (node_id.0 & 0x7FFF_FFFF) as i32];
    // SAFETY: `SafeArrayCreateVector` allocates a 2-element VT_I4 COM SAFEARRAY owned by UIA;
    // indices 0 and 1 are within bounds `[0..2)`.
    unsafe {
        let psa = SafeArrayCreateVector(VT_I4, 0, 2);
        if psa.is_null() {
            return Err(windows_core::Error::empty());
        }
        for (idx, val) in vals.iter().enumerate() {
            let i = idx as i32;
            SafeArrayPutElement(psa, &i, (val as *const i32).cast())?;
        }
        Ok(psa)
    }
}
