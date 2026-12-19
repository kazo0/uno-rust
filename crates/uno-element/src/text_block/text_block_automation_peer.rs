//! `Microsoft.UI.Xaml.Automation.Peers.TextBlockAutomationPeer`: the peer
//! `TextBlock.OnCreateAutomationPeer` returns (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBlockAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TextBlockAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/TextBlockAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.TextBlockAutomationPeer
//!
//! - `GetPatternCore(Text)` (TextBlockAutomationPeer_Partial.cpp:66-96) creates the TextBlock's
//!   `TextAdapter` once and returns it; every other pattern goes to the base (none).
//! - `GetClassNameCore` is `"TextBlock"` and `GetAutomationControlTypeCore` is `Text` (:98-113).
//! - `GetChildrenCore` (:115-144) appends each inline's automation children: a `Span` adds its
//!   own peer or recurses into its inlines (Span_Partial.cpp:39-73), every other text element
//!   adds nothing (TextElement_Partial.cpp:226-229). No ported text element creates a peer
//!   (`Hyperlink` is not ported), so the list is empty today.
//! - The core `HasKeyboardFocusHelper`/`IsKeyboardFocusableHelper` (TextBlockAutomationPeer.cpp:
//!   8-41) require `IsTabStop` (caret browsing is never enabled here).
//! - The name falls back to the text through `TextBlock::GetPlainText` (TextBlock_Partial.cpp:
//!   46-54), which `FrameworkElementAutomationPeer::GetNameCore` reads.
//! - The constructor needs an owner, so the type is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_UIELEMENT_ISTABSTOP, TYPE_TEXTBLOCKAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use super::text_adapter::TextAdapter;
use super::{Span, TextBlockData, inlines_collection, push_inlines_reversed};
use crate::automation::uia_pattern_provider::PATTERN_TEXT;
use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer, PeerList,
};
use crate::focus_events::FocusState;
use crate::focus_properties::is_focusable;
use crate::ui_element::UIElement;

/// `AutomationControlType.Text`.
const CONTROL_TYPE_TEXT: i64 = 20;

type Peer = Strong<DependencyObject>;

static TEXT_BLOCK_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_children_core: Some(get_children_core),
    get_class_name_core: Some(get_class_name_core),
    get_pattern_core: Some(get_pattern_core),
    has_keyboard_focus_core: Some(has_keyboard_focus_core),
    is_keyboard_focusable_core: Some(is_keyboard_focusable_core),
    ..AutomationPeerOverrides::NONE
};

static TEXT_BLOCK_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTBLOCKAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&TEXT_BLOCK_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `TextBlock::OnCreateAutomationPeer` (TextBlock_Partial.cpp:25-44): a new
/// `TextBlockAutomationPeer` owned by `block`.
pub(super) fn on_create_automation_peer(block: &Peer) -> Option<Peer> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        block,
        &TEXT_BLOCK_AUTOMATION_PEER_VTABLE,
    ))
}

/// `GetPatternCore` (TextBlockAutomationPeer_Partial.cpp:66-96).
fn get_pattern_core(peer: &Peer, pattern: i64) -> AutomationResult<Option<Peer>> {
    if pattern != PATTERN_TEXT {
        return Ok(None);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let existing = owner
        .class_data::<TextBlockData, _>(|data| data.text_adapter.clone())
        .flatten();
    if let Some(adapter) = existing {
        return Ok(Some(adapter));
    }
    let adapter = TextAdapter::create(&owner);
    owner.class_data_mut::<TextBlockData, _>(|data| data.text_adapter = Some(adapter.clone()));
    Ok(Some(adapter))
}

/// `GetClassNameCore` (TextBlockAutomationPeer_Partial.cpp:98-106).
fn get_class_name_core(_peer: &Peer) -> AutomationResult<String> {
    Ok("TextBlock".to_owned())
}

/// `GetAutomationControlTypeCore` (TextBlockAutomationPeer_Partial.cpp:108-113).
fn get_automation_control_type_core(_peer: &Peer) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_TEXT)
}

/// `GetChildrenCore` (TextBlockAutomationPeer_Partial.cpp:115-144) with
/// `Span::AppendAutomationPeerChildren` (Span_Partial.cpp:39-73), iterative (T-03-36).
fn get_children_core(peer: &Peer) -> AutomationResult<PeerList> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let mut children = Vec::new();
    let mut stack = Vec::new();
    push_inlines_reversed(&inlines_collection(&owner), &mut stack);
    while let Some(inline) = stack.pop() {
        if !Span::is_span(&inline) {
            continue;
        }
        match inline
            .class()
            .find_on_create_automation_peer()
            .and_then(|create| create(&inline))
        {
            Some(span_peer) => children.push(span_peer),
            None => push_inlines_reversed(&Span::inlines(&inline), &mut stack),
        }
    }
    Ok(children)
}

fn is_tab_stop(owner: &DependencyObject) -> bool {
    matches!(
        owner.get_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP)),
        Value::Bool(true)
    )
}

/// `CTextBlockAutomationPeer::HasKeyboardFocusHelper` (TextBlockAutomationPeer.cpp:8-24).
fn has_keyboard_focus_core(peer: &Peer) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(UIElement::focus_state(&owner) != FocusState::Unfocused && is_tab_stop(&owner))
}

/// `CTextBlockAutomationPeer::IsKeyboardFocusableHelper` (TextBlockAutomationPeer.cpp:26-41).
fn is_keyboard_focusable_core(peer: &Peer) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(is_focusable(&owner) && is_tab_stop(&owner))
}
