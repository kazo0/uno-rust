//! `AccessKeyStringBuilder`: the UIA access-key message of an element (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AccessKeyStringBuilder.cpp
//!
//! `GetAccessKeyMessageFromElement` (:58-115): an element's `AccessKey` (at most three
//! characters) interleaved with `", "` and prefixed by its scope owner's peer access key, or by
//! `"Alt"` when there is no scope owner peer; empty when no `AccessKey` is set. Only
//! `FrameworkElement` owners reach it in Phase 7 (`TextElement` peers arrive with the text
//! controls).

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_UIELEMENT_ACCESSKEY, PROP_UIELEMENT_ACCESSKEYSCOPEOWNER};
use uno_props::{DependencyObject, Value};

use super::automation_peer::{AutomationPeer, AutomationResult};
use super::framework_element_automation_peer::FrameworkElementAutomationPeer;

/// `AccessKeyStringBuilder::GetAccessKeyMessageFromElement`.
pub(crate) fn access_key_message(owner: &DependencyObject) -> AutomationResult<String> {
    let access_key = match owner.get_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEY)) {
        Value::Str(key) => key.to_string(),
        _ => String::new(),
    };
    if access_key.is_empty() {
        return Ok(String::new());
    }
    let scope_peer = match owner.get_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEYSCOPEOWNER)) {
        Value::Object(scope) => FrameworkElementAutomationPeer::from_element(&scope),
        _ => None,
    };
    let mut message = match scope_peer {
        Some(peer) => AutomationPeer::get_access_key(&peer)?,
        None => "Alt".to_owned(),
    };
    // `InterleaveStringWithDelimiters` (:17-31): access keys are at most three characters.
    for character in access_key.chars().take(3) {
        message.push_str(", ");
        message.push(character);
    }
    Ok(message)
}
