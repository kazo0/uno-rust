//! `RadioMenuFlyoutItemAutomationPeer`: the radio menu item's peer.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RadioMenuFlyoutItem/RadioMenuFlyoutItem.cs
//! Implements: (internal peer; WinUI's `RadioMenuFlyoutItem` secretly derives from
//! `ToggleMenuFlyoutItem`, so it exposes `ToggleMenuFlyoutItemAutomationPeer`)
//!
//! WinUI has no public `RadioMenuFlyoutItemAutomationPeer` type: the radio item is a
//! `ToggleMenuFlyoutItem` behind the scenes and returns a `ToggleMenuFlyoutItemAutomationPeer`
//! (Uno `RadioMenuFlyoutItem.OnCreateAutomationPeer`). This module is that factory; the Toggle
//! pattern reads the radio item's `IsChecked`.

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::toggle_menu_flyout_item_automation_peer;

/// `RadioMenuFlyoutItem::OnCreateAutomationPeer`.
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(toggle_menu_flyout_item_automation_peer::create_toggle_peer(item))
}

/// Entry points for the radio menu item's automation peer.
pub struct RadioMenuFlyoutItemAutomationPeer;

impl RadioMenuFlyoutItemAutomationPeer {
    /// Creates the peer for `item` (a `ToggleMenuFlyoutItemAutomationPeer`).
    pub fn create(item: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        toggle_menu_flyout_item_automation_peer::create_toggle_peer(item)
    }
}
