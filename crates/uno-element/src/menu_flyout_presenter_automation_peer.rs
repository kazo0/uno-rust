//! `Microsoft.UI.Xaml.Automation.Peers.MenuFlyoutPresenterAutomationPeer`: the peer
//! `MenuFlyoutPresenter.OnCreateAutomationPeer` returns, for a menu and its sub-menus (CTRL-04,
//! A11Y-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutPresenterAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/MenuFlyoutPresenterAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.MenuFlyoutPresenterAutomationPeer
//!
//! The ItemContainer and Scroll patterns come from `ItemsControlAutomationPeer`. As for the other
//! items controls here, the children are the containers' own peers, with no `ItemAutomationPeer`
//! around them. The constructor needs an owner, so the type is not registered for activation by
//! name (07-10).

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_MENUFLYOUTPRESENTERAUTOMATIONPEER, TYPE_MENUFLYOUTSEPARATOR};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::{
    AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
    framework_element_automation_peer::automation_peer_children,
};
use crate::items_control::ItemsControl;
use crate::menu_flyout_presenter::{MenuFlyoutPresenter, parent_flyout};
use crate::panel::Panel;
use crate::selectors::selector_automation_peer::ITEMS_CONTROL_AUTOMATION_PEER_VTABLE;
use crate::ui_element_collection::UIElementCollection;

/// `AutomationControlType.Menu`.
const CONTROL_TYPE_MENU: i64 = 9;

static MENU_FLYOUT_PRESENTER_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides =
    AutomationPeerOverrides {
        get_automation_id_core: Some(get_automation_id_core),
        get_class_name_core: Some(get_class_name_core),
        get_automation_control_type_core: Some(get_automation_control_type_core),
        get_children_core: Some(get_children_core),
        ..AutomationPeerOverrides::NONE
    };

pub(crate) static MENU_FLYOUT_PRESENTER_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTPRESENTERAUTOMATIONPEER),
    base: Some(&ITEMS_CONTROL_AUTOMATION_PEER_VTABLE),
    overrides: Some(&MENU_FLYOUT_PRESENTER_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetAutomationIdCore` (MenuFlyoutPresenterAutomationPeer_Partial.cpp:55-77): the base id, else
/// the name of the menu (`MenuFlyoutPresenter::GetOwnerName`, MenuFlyoutPresenter_Partial.cpp:484-500).
fn get_automation_id_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let id = FrameworkElementAutomationPeer::get_automation_id_core(peer)?;
    if !id.is_empty() {
        return Ok(id);
    }
    let presenter = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(parent_flyout(&presenter)
        .and_then(|flyout| uno_props::namescope::name_of(&flyout))
        .unwrap_or_default())
}

/// `GetClassNameCore` (:79-87).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("MenuFlyout".to_owned())
}

/// `GetAutomationControlTypeCore` (:89-97).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_MENU)
}

/// `ItemsControlAutomationPeer::GetChildrenCore` (ItemsControlAutomationPeer_Partial.cpp:197-212)
/// with `OnCreateItemAutomationPeerImpl` (:105-134): a peer per item, and none for a separator.
fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let mut peers = Vec::new();
    if let Some(panel) = ItemsControl::items_panel_root(&owner)
        && let Some(children) = Panel::children(&panel)
    {
        for index in 0..UIElementCollection::size(&children) {
            if let Ok(Value::Object(container)) = UIElementCollection::get_at(&children, index)
                && !is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSEPARATOR), container.type_index())
            {
                peers.extend(automation_peer_children(&container));
            }
        }
    }
    Ok(peers)
}

/// `MenuFlyoutPresenter::OnCreateAutomationPeer` (MenuFlyoutPresenter_Partial.cpp:363-385).
pub(crate) fn on_create_automation_peer(
    presenter: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    MenuFlyoutPresenterAutomationPeer::create(presenter).ok()
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.MenuFlyoutPresenterAutomationPeer`.
pub struct MenuFlyoutPresenterAutomationPeer;

impl MenuFlyoutPresenterAutomationPeer {
    /// `CreateInstanceWithOwner` (MenuFlyoutPresenterAutomationPeer_Partial.cpp:12-53): the peer
    /// for `owner`, or `InvalidArgument` when it is not a `MenuFlyoutPresenter`.
    pub fn create(owner: &Strong<DependencyObject>) -> AutomationResult<Strong<DependencyObject>> {
        if !MenuFlyoutPresenter::is_menu_flyout_presenter(owner) {
            return Err(AutomationError::InvalidArgument);
        }
        Ok(FrameworkElementAutomationPeer::create_with_vtable(
            owner,
            &MENU_FLYOUT_PRESENTER_AUTOMATION_PEER_VTABLE,
        ))
    }
}
