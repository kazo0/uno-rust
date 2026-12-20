//! `Microsoft.UI.Xaml.Automation.Peers.ListViewBaseHeaderItemAutomationPeer`: the peer base of
//! the group header containers (A11Y-01, CTRL-02 gap G10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseHeaderItemAutomationPeer_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ListViewBaseHeaderItemAutomationPeer
//!
//! Ported: `GetClassNameCore` (`"ListViewBaseHeaderItem"`), `GetAutomationControlTypeCore`
//! (`Group`), `GetLevelCore` (an unset `AutomationProperties.Level` reads 1: headers are
//! first-level elements) and `GetChildrenCore`'s ownership rule (a header with no parent
//! `ListViewBase` has no children; with one, the header's own visual children come first).
//!
//! Not yet ported (recorded in `tracking/deviations/08-33-header-items-generic-style.md`):
//! the group's realised item peers in `GetChildrenCore`, `GetBoundingRectangleCore`
//! (`GetGroupBounds`), and the computed `GetPositionInSetCore`/`GetSizeOfSetCore` all read the
//! `ModernCollectionBasePanel` group cache (`IndexFromHeader`,
//! `GetGroupInformationFromGroupIndex`, `GetTotalGroupCount`: 08-51); until then those slots
//! return the `FrameworkElementAutomationPeer` values. The Invoke pattern needs
//! `SemanticZoom`, which is not ported.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEWBASEHEADERITEMAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer, PeerList,
};
use crate::selectors::list_view_base_header_item::ListViewBaseHeaderItem;

/// `AutomationControlType.Group`.
const CONTROL_TYPE_GROUP: i64 = 26;

static LIST_VIEW_BASE_HEADER_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_children_core: Some(get_children_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_level_core: Some(get_level_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static LIST_VIEW_BASE_HEADER_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWBASEHEADERITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&LIST_VIEW_BASE_HEADER_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetChildrenCore` (:515-603): nothing without a parent `ListViewBase`; otherwise the
/// header's own children.
fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if ListViewBaseHeaderItem::parent(&owner).is_none() {
        return Ok(PeerList::new());
    }
    FrameworkElementAutomationPeer::get_children_core(peer)
}

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListViewBaseHeaderItem".to_owned())
}

fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_GROUP)
}

/// `GetLevelCoreImpl` (:694-706).
fn get_level_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    let level = FrameworkElementAutomationPeer::get_level_core(peer)?;
    Ok(if level == -1 { 1 } else { level })
}

/// Entry points for `ListViewBaseHeaderItemAutomationPeer` (the base of the header peers).
pub struct ListViewBaseHeaderItemAutomationPeer;

impl ListViewBaseHeaderItemAutomationPeer {
    /// The class vtable, for base chaining by a subclass peer.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_BASE_HEADER_ITEM_AUTOMATION_PEER_VTABLE
    }
}
