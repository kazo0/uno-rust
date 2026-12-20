//! `Microsoft.UI.Xaml.Automation.Peers.ExpanderAutomationPeer`: the peer `Expander` returns,
//! with the `ExpandCollapse` pattern (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Expander/ExpanderAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Expander/ExpanderAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ExpanderAutomationPeer
//!
//! `GetPatternCore` returns the peer itself for `PatternInterface.ExpandCollapse` (:25-33);
//! `GetClassNameCore` is `"Expander"` (:35-44) and `GetAutomationControlTypeCore` is
//! `AutomationControlType.Group` (:46-50). `GetChildrenCore` (:91-112) takes the header toggle
//! button's peer out of the children (its `AutomationId` is `"ExpanderToggleButton"`) and adds
//! that peer's children instead, because the toggle button's events source is the expander's.
//! `HasKeyboardFocusCore` and `IsKeyboardFocusableCore` (:56-78) delegate to the toggle button's
//! peer, and `GetPeerFromPointCore` (:80-89) focuses the toggle button and returns its peer.
//! `Expand`/`Collapse` (:126-146) set `IsExpanded` and raise the `ExpandCollapseState` property
//! change (:148-160). Like `RepeatButtonAutomationPeer`, the constructor needs an owner, so the
//! type is not registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::TYPE_EXPANDERAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::Point;

use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{
    ExpandCollapseProviderFns, PATTERN_EXPAND_COLLAPSE, PatternProviders,
};
use crate::automation::{
    AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::focus_events::FocusState;
use crate::layout_controls::expander::Expander;
use crate::ui_element::UIElement;

/// `AutomationControlType.Group`.
const CONTROL_TYPE_GROUP: i64 = 26;
/// `ExpandCollapseState.Collapsed`.
const EXPAND_COLLAPSE_COLLAPSED: i64 = 0;
/// `ExpandCollapseState.Expanded`.
const EXPAND_COLLAPSE_EXPANDED: i64 = 1;
/// The header toggle button's `AutomationId` (`s_ExpanderToggleButtonName`, :10).
const EXPANDER_TOGGLE_BUTTON_NAME: &str = "ExpanderToggleButton";

static EXPAND_COLLAPSE: ExpandCollapseProviderFns = ExpandCollapseProviderFns {
    collapse,
    expand,
    expand_collapse_state,
};

static PATTERNS: PatternProviders = PatternProviders {
    expand_collapse: Some(&EXPAND_COLLAPSE),
    ..PatternProviders::NONE
};

static EXPANDER_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_children_core: Some(get_children_core),
    has_keyboard_focus_core: Some(has_keyboard_focus_core),
    is_keyboard_focusable_core: Some(is_keyboard_focusable_core),
    get_peer_from_point_core: Some(get_peer_from_point_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static EXPANDER_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_EXPANDERAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&EXPANDER_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (ExpanderAutomationPeer.cpp:28-36).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_EXPAND_COLLAPSE).then(|| peer.clone()))
}

/// `GetClassNameCore` (:35-44).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Expander".to_owned())
}

/// `GetAutomationControlTypeCore` (:46-50).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_GROUP)
}

/// `GetExpanderToggleButtonPeer` (:52-66): the child peer whose automation id is
/// `"ExpanderToggleButton"`, searched in the base `GetChildrenCore` list.
fn expander_toggle_button_peer(
    peer: &Strong<DependencyObject>,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    let children = FrameworkElementAutomationPeer::get_children_core(peer)?;
    for child in children {
        if AutomationPeer::get_automation_id(&child)? == EXPANDER_TOGGLE_BUTTON_NAME {
            return Ok(Some(child));
        }
    }
    Ok(None)
}

/// `HasKeyboardFocusCore` (:68-81): the toggle button's focus, because its events source is the
/// expander's.
fn has_keyboard_focus_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    match expander_toggle_button_peer(peer)? {
        Some(toggle) => AutomationPeer::has_keyboard_focus(&toggle),
        None => Ok(false),
    }
}

/// `IsKeyboardFocusableCore` (:83-94).
fn is_keyboard_focusable_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    match expander_toggle_button_peer(peer)? {
        Some(toggle) => AutomationPeer::is_keyboard_focusable(&toggle),
        None => Ok(false),
    }
}

/// `GetPeerFromPointCore` (:96-112): focus the toggle button programmatically and return its
/// peer; otherwise the base result (the peer itself).
fn get_peer_from_point_core(
    peer: &Strong<DependencyObject>,
    _point: Point,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    if let Some(toggle) = expander_toggle_button_peer(peer)? {
        let owner = FrameworkElementAutomationPeer::owner(&toggle)?;
        let _ = UIElement::focus(&owner, FocusState::Programmatic);
        return Ok(Some(toggle));
    }
    Ok(Some(peer.clone()))
}

/// `GetChildrenCore` (:114-139): drop the header toggle button peer and splice in its children.
fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    let children = FrameworkElementAutomationPeer::get_children_core(peer)?;
    let mut peers = Vec::with_capacity(children.len());
    for child in children {
        if AutomationPeer::get_automation_id(&child)? == EXPANDER_TOGGLE_BUTTON_NAME {
            peers.extend(AutomationPeer::get_children(&child)?);
        } else {
            peers.push(child);
        }
    }
    Ok(peers)
}

fn owner_expander(peer: &Strong<DependencyObject>) -> AutomationResult<Option<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(Expander::is_expander(&owner).then_some(owner))
}

/// `ExpandCollapseState` (:141-152).
fn expand_collapse_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(match owner_expander(peer)? {
        Some(owner) if Expander::is_expanded(&owner) => EXPAND_COLLAPSE_EXPANDED,
        _ => EXPAND_COLLAPSE_COLLAPSED,
    })
}

/// `Expand` (:154-161).
fn expand(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if let Some(owner) = owner_expander(peer)? {
        let _ = owner.set_value(PropertyIndex(uno_meta::tables::PROP_EXPANDER_ISEXPANDED), Value::Bool(true));
        raise_expand_collapse_automation_event(peer, EXPAND_COLLAPSE_EXPANDED);
    }
    Ok(())
}

/// `Collapse` (:163-170).
fn collapse(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if let Some(owner) = owner_expander(peer)? {
        let _ = owner.set_value(PropertyIndex(uno_meta::tables::PROP_EXPANDER_ISEXPANDED), Value::Bool(false));
        raise_expand_collapse_automation_event(peer, EXPAND_COLLAPSE_COLLAPSED);
    }
    Ok(())
}

/// `RaiseExpandCollapseAutomationEvent` (:172-184): an `ExpandCollapseState` property change
/// when a listener exists for `PropertyChanged`.
pub(crate) fn raise_expand_collapse_automation_event(
    peer: &Strong<DependencyObject>,
    new_state: i64,
) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let old_state = if new_state == EXPAND_COLLAPSE_EXPANDED {
        EXPAND_COLLAPSE_COLLAPSED
    } else {
        EXPAND_COLLAPSE_EXPANDED
    };
    AutomationPeer::raise_property_changed_event(
        peer,
        automation_property::EXPAND_COLLAPSE_STATE,
        &Value::Enum(old_state),
        &Value::Enum(new_state),
    );
}

/// Entry points for `ExpanderAutomationPeer`.
pub struct ExpanderAutomationPeer;

impl ExpanderAutomationPeer {
    /// Creates the peer for `expander` (`Expander::OnCreateAutomationPeer`, Expander.cpp:26-29).
    pub fn create(expander: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(expander, &EXPANDER_AUTOMATION_PEER_VTABLE)
    }

    /// `RaiseExpandCollapseAutomationEvent`, for the owning Expander's `UpdateExpandState`.
    pub fn raise_expand_collapse_automation_event(
        peer: &Strong<DependencyObject>,
        expanded: bool,
    ) {
        raise_expand_collapse_automation_event(
            peer,
            if expanded { EXPAND_COLLAPSE_EXPANDED } else { EXPAND_COLLAPSE_COLLAPSED },
        );
    }

    /// `ExpandCollapseState` as the UIA `ExpandCollapseState` value.
    pub fn expand_collapse_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
        expand_collapse_state(peer)
    }
}

/// `Expander::OnCreateAutomationPeer` (Expander.cpp:26-29).
pub(super) fn on_create_automation_peer(
    expander: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(ExpanderAutomationPeer::create(expander))
}
