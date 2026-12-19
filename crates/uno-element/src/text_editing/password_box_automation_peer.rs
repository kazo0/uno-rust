//! `Microsoft.UI.Xaml.Automation.Peers.PasswordBoxAutomationPeer`: the peer `PasswordBox`
//! returns; an Edit leaf with `IsPassword` and a masked Value pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PasswordBoxAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/PasswordBoxAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.PasswordBoxAutomationPeer
//!
//! `GetClassNameCore` is `"PasswordBox"`, `GetAutomationControlTypeCore` is `Edit` and
//! `IsPasswordCore` is true (PasswordBoxAutomationPeer_Partial.cpp:60-85). The peer is a UIA leaf.
//! `IValueProvider.Value` is one `•` per UTF-16 code unit of the password, never the password
//! itself (Uno `Value`, T-08-07); `IsReadOnly` is false and `SetValue` writes `Password`.
//! `GetNameCore` falls back to the `Header` text, then `PlaceholderText`. No Value change event
//! is raised for a password (Uno `ITextBoxHost.RaiseValueAutomationEvents` is empty).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_PASSWORDBOX_HEADER, PROP_PASSWORDBOX_PASSWORD, PROP_PASSWORDBOX_PLACEHOLDERTEXT,
    PROP_TEXTBLOCK_TEXT, TYPE_PASSWORDBOXAUTOMATIONPEER, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::uia_pattern_provider::{PATTERN_VALUE, PatternProviders, ValueProviderFns};
use crate::automation::{AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};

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

static PASSWORD_BOX_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_children_core: Some(get_children_core),
    get_name_core: Some(get_name_core),
    is_password_core: Some(is_password_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static PASSWORD_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PASSWORDBOXAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&PASSWORD_BOX_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_VALUE).then(|| peer.clone()))
}

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("PasswordBox".to_owned())
}

fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_EDIT)
}

fn get_children_core(_peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    Ok(Vec::new())
}

fn is_password_core(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(true)
}

fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let base = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !base.is_empty() {
        return Ok(base);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let header = match owner.get_value(PropertyIndex(PROP_PASSWORDBOX_HEADER)) {
        Value::Str(text) if !text.is_empty() => Some(text.to_string()),
        Value::Object(header) if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), header.type_index()) => {
            match header.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) {
                Value::Str(text) if !text.is_empty() => Some(text.to_string()),
                _ => None,
            }
        }
        _ => None,
    };
    Ok(header
        .or_else(|| match owner.get_value(PropertyIndex(PROP_PASSWORDBOX_PLACEHOLDERTEXT)) {
            Value::Str(text) if !text.is_empty() => Some(text.to_string()),
            _ => None,
        })
        .unwrap_or_default())
}

fn is_read_only(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(false)
}

fn set_value(peer: &Strong<DependencyObject>, value: &str) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    super::PasswordBox::set_password(&owner, value).map_err(|_| AutomationError::InvalidOperation)
}

/// The masked value: one `•` per UTF-16 code unit of the password.
fn value(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let units = match owner.get_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORD)) {
        Value::Str(text) => text.encode_utf16().count(),
        _ => 0,
    };
    Ok("\u{2022}".repeat(units))
}

/// `PasswordBox::OnCreateAutomationPeer`.
pub(super) fn on_create_automation_peer(password_box: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        password_box,
        &PASSWORD_BOX_AUTOMATION_PEER_VTABLE,
    ))
}
