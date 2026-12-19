//! `MenuFlyoutSubItemAutomationPeer`: the internal peer of `MenuFlyoutSubItem` with the
//! ExpandCollapse pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutSubItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/MenuFlyoutSubItemAutomationPeer.cs
//! Implements: (internal peer; XamlOM declares no public `MenuFlyoutSubItemAutomationPeer`)
//!
//! The vtable borrows the `FrameworkElementAutomationPeer` TypeIndex and is never registered
//! (the internal-peer precedent). `GetPatternCore` returns the peer for
//! `PatternInterface.ExpandCollapse`; `Expand` opens the sub-menu and `Collapse` closes it;
//! `ExpandCollapseState` reports Expanded while open; `GetClassNameCore` is `"MenuFlyoutSubItem"`
//! and the control type `MenuItem`; `GetNameCore` falls back to `Text`;
//! `GetPositionInSetCore`/`GetSizeOfSetCore` ask the parent presenter.
//! `RaiseExpandCollapseAutomationEvent` raises the `ExpandCollapseState` property change.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_MENUFLYOUTSUBITEM_TEXT, TYPE_FRAMEWORKELEMENTAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{
    ExpandCollapseProviderFns, PATTERN_EXPAND_COLLAPSE, PatternProviders,
};
use crate::automation::{
    AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::menu_flyout_item_automation_peer::CONTROL_TYPE_MENU_ITEM;
use crate::menu_flyout_presenter::MenuFlyoutPresenter;
use crate::menu_flyout_sub_item::MenuFlyoutSubItem;

/// `ExpandCollapseState.Collapsed` / `Expanded`.
const EXPAND_COLLAPSE_COLLAPSED: i64 = 0;
const EXPAND_COLLAPSE_EXPANDED: i64 = 1;

static EXPAND_COLLAPSE: ExpandCollapseProviderFns = ExpandCollapseProviderFns {
    collapse,
    expand,
    expand_collapse_state,
};

static PATTERNS: PatternProviders = PatternProviders {
    expand_collapse: Some(&EXPAND_COLLAPSE),
    ..PatternProviders::NONE
};

static MENU_FLYOUT_SUB_ITEM_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_pattern_core: Some(get_pattern_core),
        get_class_name_core: Some(get_class_name_core),
        get_automation_control_type_core: Some(get_automation_control_type_core),
        get_name_core: Some(get_name_core),
        get_position_in_set_core: Some(get_position_in_set_core),
        get_size_of_set_core: Some(get_size_of_set_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };

pub(crate) static MENU_FLYOUT_SUB_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&MENU_FLYOUT_SUB_ITEM_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (MenuFlyoutSubItemAutomationPeer_Partial.cpp:16-30).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_EXPAND_COLLAPSE).then(|| peer.clone()))
}

/// `GetClassNameCore` (:32-38).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("MenuFlyoutSubItem".to_owned())
}

/// `GetAutomationControlTypeCore` (:40-46).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_MENU_ITEM)
}

/// `GetNameCore`: the base name, else the sub-item's `Text`.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(match owner.get_value(PropertyIndex(PROP_MENUFLYOUTSUBITEM_TEXT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    })
}

/// `GetPositionInSetCoreImpl` (:48-65).
fn get_position_in_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(MenuFlyoutPresenter::position_in_set(&owner))
}

/// `GetSizeOfSetCoreImpl` (:67-84).
fn get_size_of_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(MenuFlyoutPresenter::size_of_set(&owner))
}

/// `ExpandImpl` (:86-94).
fn expand(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    MenuFlyoutSubItem::open(&owner);
    Ok(())
}

/// `CollapseImpl` (:96-104).
fn collapse(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    MenuFlyoutSubItem::close(&owner);
    Ok(())
}

/// `get_ExpandCollapseStateImpl` (:106-119).
fn expand_collapse_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(if MenuFlyoutSubItem::is_open(&owner) {
        EXPAND_COLLAPSE_EXPANDED
    } else {
        EXPAND_COLLAPSE_COLLAPSED
    })
}

/// `RaiseExpandCollapseAutomationEvent` (:121-142): an `ExpandCollapseState` property change
/// when a `PropertyChanged` listener exists.
pub(crate) fn raise_expand_collapse_automation_event(owner: &Strong<DependencyObject>, is_open: bool) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else {
        return;
    };
    let (old, new) = if is_open {
        (EXPAND_COLLAPSE_COLLAPSED, EXPAND_COLLAPSE_EXPANDED)
    } else {
        (EXPAND_COLLAPSE_EXPANDED, EXPAND_COLLAPSE_COLLAPSED)
    };
    AutomationPeer::raise_property_changed_event(
        &peer,
        automation_property::EXPAND_COLLAPSE_STATE,
        &Value::Enum(old),
        &Value::Enum(new),
    );
}

/// `MenuFlyoutSubItem::OnCreateAutomationPeer` (MenuFlyoutSubItem.partial.mux.cs:571).
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(create_sub_item_peer(item))
}

/// Creates the peer for a `MenuFlyoutSubItem`.
pub(crate) fn create_sub_item_peer(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &MENU_FLYOUT_SUB_ITEM_AUTOMATION_PEER_VTABLE,
    )
}

/// Entry points for `MenuFlyoutSubItemAutomationPeer`.
pub struct MenuFlyoutSubItemAutomationPeer;

impl MenuFlyoutSubItemAutomationPeer {
    /// Creates the peer for `item`.
    pub fn create(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        create_sub_item_peer(item)
    }
}
