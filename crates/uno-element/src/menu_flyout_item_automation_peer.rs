//! `Microsoft.UI.Xaml.Automation.Peers.MenuFlyoutItemAutomationPeer`: the peer
//! `MenuFlyoutItem.OnCreateAutomationPeer` returns, with the Invoke pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/MenuFlyoutItemAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.MenuFlyoutItemAutomationPeer
//!
//! `GetPatternCore` returns the peer for `PatternInterface.Invoke`; `GetClassNameCore` is
//! `"MenuFlyoutItem"` and the control type `MenuItem`; `GetAcceleratorKeyCore` falls back to
//! `KeyboardAcceleratorTextOverride`; `GetNameCore` falls back to `Text`;
//! `GetPositionInSetCore`/`GetSizeOfSetCore` ask the parent presenter (separators and collapsed
//! items excluded). `Invoke` fails with `ElementNotEnabled` on a disabled owner and otherwise
//! calls `MenuFlyoutItem::Invoke`. The peer holds its owner weakly.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE, PROP_MENUFLYOUTITEM_TEXT,
    TYPE_MENUFLYOUTITEMAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer,
};
use crate::menu_flyout_item::{self, MenuFlyoutItem};
use crate::menu_flyout_presenter::MenuFlyoutPresenter;

/// `AutomationControlType.MenuItem`.
pub(crate) const CONTROL_TYPE_MENU_ITEM: i64 = 11;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders =
    PatternProviders { invoke: Some(&INVOKE), ..PatternProviders::NONE };

static MENU_FLYOUT_ITEM_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_pattern_core: Some(get_pattern_core),
        get_class_name_core: Some(get_class_name_core),
        get_automation_control_type_core: Some(get_automation_control_type_core),
        get_name_core: Some(get_name_core),
        get_accelerator_key_core: Some(get_accelerator_key_core),
        get_position_in_set_core: Some(get_position_in_set_core),
        get_size_of_set_core: Some(get_size_of_set_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };

pub(crate) static MENU_FLYOUT_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&MENU_FLYOUT_ITEM_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (MenuFlyoutItemAutomationPeer_Partial.cpp:684-703).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore` (:705-713).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("MenuFlyoutItem".to_owned())
}

/// `GetAutomationControlTypeCore` (:715-723).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_MENU_ITEM)
}

/// `GetNameCore`: the base name, else the item's `Text`.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(match owner.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEXT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    })
}

/// `GetAcceleratorKeyCore` (:725-742): `AutomationProperties.AcceleratorKey`, else the trimmed
/// `KeyboardAcceleratorTextOverride`.
fn get_accelerator_key_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let key = FrameworkElementAutomationPeer::get_accelerator_key_core(peer)?;
    if !key.is_empty() {
        return Ok(key);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(
        match owner.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE)) {
            Value::Str(text) => text.trim().to_owned(),
            _ => String::new(),
        },
    )
}

/// `GetPositionInSetCoreImpl` (:744-761).
fn get_position_in_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(MenuFlyoutPresenter::position_in_set(&owner))
}

/// `GetSizeOfSetCoreImpl` (:763-780).
fn get_size_of_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(MenuFlyoutPresenter::size_of_set(&owner))
}

/// `InvokeImpl` (:782-801).
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if !AutomationPeer::is_enabled(peer)? || !menu_flyout_item::item_is_enabled(&owner) {
        return Err(AutomationError::ElementNotEnabled);
    }
    MenuFlyoutItem::invoke(&owner);
    Ok(())
}

/// `MenuFlyoutItem::OnCreateAutomationPeer` (MenuFlyoutItem_Partial.cpp:820-837).
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &MENU_FLYOUT_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.MenuFlyoutItemAutomationPeer`.
pub struct MenuFlyoutItemAutomationPeer;

impl MenuFlyoutItemAutomationPeer {
    /// Creates the peer for `item`.
    pub fn create(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(
            item,
            &MENU_FLYOUT_ITEM_AUTOMATION_PEER_VTABLE,
        )
    }
}
