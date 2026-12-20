//! `KeyboardAutomationInvoker`: the default "invoke" of a piece of UI for keyboard accelerators
//! (and access keys), through the owner's automation patterns.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/input/inc/KeyboardAutomationInvoker.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/KeyboardAutomationInvoker.h.mux.cs
//!
//! `InvokeAutomationAction` gets the element's automation peer, creating it through
//! `OnCreateAutomationPeer` when none exists, then tries, in the publicly documented order:
//! `Invoke` (Button), `Toggle` (CheckBox, ToggleButton), `Select` (RadioButton), and
//! `ExpandCollapse` (ComboBox: collapse when expanded, else expand). The first pattern the peer
//! provides decides the result; a pattern call that fails (a disabled peer's `ElementNotEnabled`,
//! for example) reports false, as `SUCCEEDED(hr)` does upstream.

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::automation::automation_peer::AutomationPeer;
use crate::automation::framework_element_automation_peer::FrameworkElementAutomationPeer;
use crate::automation::uia_pattern_provider::{
    self, PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE, PATTERN_SELECTION_ITEM, PATTERN_TOGGLE,
};
use crate::ui_element::is_ui_element;

/// `ExpandCollapseState::Expanded`.
const EXPAND_COLLAPSE_STATE_EXPANDED: i64 = 1;

/// `KeyboardAutomationInvoker::InvokeAutomationAction`: runs the element's default automation
/// action and returns whether one ran successfully. An element with no automation peer has no
/// default action (upstream logs a debug message suggesting an `Invoked` handler).
pub(crate) fn invoke_automation_action(element: &Strong<DependencyObject>) -> bool {
    if !is_ui_element(element) {
        return false;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(element) else {
        return false;
    };
    let pattern = |id: i64| AutomationPeer::get_pattern(&peer, id).ok().flatten();

    if let Some(provider) = pattern(PATTERN_INVOKE) {
        return uia_pattern_provider::invoke::invoke(&provider).is_ok();
    }
    if let Some(provider) = pattern(PATTERN_TOGGLE) {
        return uia_pattern_provider::toggle::toggle(&provider).is_ok();
    }
    if let Some(provider) = pattern(PATTERN_SELECTION_ITEM) {
        return uia_pattern_provider::selection_item::select(&provider).is_ok();
    }
    if let Some(provider) = pattern(PATTERN_EXPAND_COLLAPSE)
        && let Ok(state) = uia_pattern_provider::expand_collapse::expand_collapse_state(&provider)
    {
        return if state == EXPAND_COLLAPSE_STATE_EXPANDED {
            uia_pattern_provider::expand_collapse::collapse(&provider).is_ok()
        } else {
            uia_pattern_provider::expand_collapse::expand(&provider).is_ok()
        };
    }
    false
}
