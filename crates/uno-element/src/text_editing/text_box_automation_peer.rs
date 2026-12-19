//! `Microsoft.UI.Xaml.Automation.Peers.TextBoxAutomationPeer`: the peer `TextBox` returns,
//! exposing the Value pattern and the Edit control type (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/native/text/Controls/TextBoxBaseAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/TextBoxAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.TextBoxAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleTextBox.cs
//!
//! `GetClassNameCore` is `"TextBox"` and `GetAutomationControlTypeCore` is `Edit`; the peer is a
//! UIA leaf (`GetChildrenCore` is empty, as WinUI's windowless RichEdit exposes no children).
//! `GetNameCore` falls back to the `Header` text, then `PlaceholderText`; `GetHelpTextCore`
//! reports the placeholder when the header provides the name. The Value pattern reports `Text`
//! and `IsReadOnly`; `SetValue` fails with `InvalidOperation` on a read-only TextBox. The peer
//! holds its owner weakly and is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_TEXTBLOCK_TEXT, PROP_TEXTBOX_HEADER, PROP_TEXTBOX_ISREADONLY, PROP_TEXTBOX_PLACEHOLDERTEXT,
    PROP_TEXTBOX_TEXT, TYPE_TEXTBLOCK, TYPE_TEXTBOXAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_VALUE, PatternProviders, ValueProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer,
};

/// `AutomationControlType.Edit`.
const CONTROL_TYPE_EDIT: i64 = 4;

static VALUE: ValueProviderFns = ValueProviderFns {
    is_read_only,
    set_value,
    value,
};

static PATTERNS: PatternProviders = PatternProviders {
    value: Some(&VALUE),
    ..PatternProviders::NONE
};

static TEXT_BOX_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_children_core: Some(get_children_core),
    get_name_core: Some(get_name_core),
    get_help_text_core: Some(get_help_text_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static TEXT_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTBOXAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TEXT_BOX_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (TextBoxAutomationPeer.cs): the peer itself for `PatternInterface.Value`.
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_VALUE).then(|| peer.clone()))
}

/// `GetClassNameCore` (TextBoxAutomationPeer.cs): `"TextBox"`.
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("TextBox".to_owned())
}

/// `GetAutomationControlTypeCore` (TextBoxAutomationPeer.cs): `AutomationControlType.Edit`.
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_EDIT)
}

/// `GetChildrenCore` (TextBoxAutomationPeer.cs): a UIA leaf.
fn get_children_core(_peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    Ok(Vec::new())
}

fn header_text(owner: &DependencyObject) -> Option<String> {
    match owner.get_value(PropertyIndex(PROP_TEXTBOX_HEADER)) {
        Value::Str(text) if !text.is_empty() => Some(text.to_string()),
        Value::Object(header) if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), header.type_index()) => {
            match header.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) {
                Value::Str(text) if !text.is_empty() => Some(text.to_string()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn placeholder_text(owner: &DependencyObject) -> Option<String> {
    match owner.get_value(PropertyIndex(PROP_TEXTBOX_PLACEHOLDERTEXT)) {
        Value::Str(text) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

/// `GetNameCore` (TextBoxAutomationPeer.cs): the base name, else the header text, else the
/// placeholder text.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let base = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !base.is_empty() {
        return Ok(base);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(header_text(&owner)
        .or_else(|| placeholder_text(&owner))
        .unwrap_or_default())
}

/// `GetHelpTextCore` (TextBoxAutomationPeer.cs): the placeholder when the header is the name.
fn get_help_text_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let base = FrameworkElementAutomationPeer::get_help_text_core(peer)?;
    if !base.is_empty() {
        return Ok(base);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(if header_text(&owner).is_some() {
        placeholder_text(&owner).unwrap_or_default()
    } else {
        String::new()
    })
}

fn owner_text(owner: &DependencyObject) -> String {
    match owner.get_value(PropertyIndex(PROP_TEXTBOX_TEXT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

/// `IValueProvider.IsReadOnly`.
fn is_read_only(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(matches!(
        owner.get_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY)),
        Value::Bool(true)
    ))
}

/// `IValueProvider.SetValue`: a read-only TextBox rejects the write.
fn set_value(peer: &Strong<DependencyObject>, value: &str) -> AutomationResult<()> {
    if is_read_only(peer)? {
        return Err(AutomationError::InvalidOperation);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    crate::text_editing::TextBox::set_text(&owner, value)
        .map_err(|_| AutomationError::InvalidOperation)
}

/// `IValueProvider.Value`.
fn value(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(owner_text(&owner))
}

/// Raises the Value property-changed event when `Text` changes and a client listens.
pub(crate) fn raise_value_changed(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else {
        return;
    };
    AutomationPeer::raise_property_changed_event(
        &peer,
        automation_property::VALUE_VALUE,
        old,
        new,
    );
}

/// `TextBox::OnCreateAutomationPeer`.
pub(super) fn on_create_automation_peer(
    text_box: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        text_box,
        &TEXT_BOX_AUTOMATION_PEER_VTABLE,
    ))
}
