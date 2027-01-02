use accesskit::{Action, ActionRequest, NodeId, TreeId};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer as Fe, uia_pattern_provider::*};
use uno_element::focus_properties::{are_all_ancestors_visible, is_visible};
use uno_element::{ContentRoot, UIElement};
use crate::{AccessTree, Element, ROOT, ids};

impl AccessTree {
    fn target(&self, root: &ContentRoot, mut id: NodeId) -> Option<Element> {
        let mut target = None;
        while id != ROOT {
            let entry = self.entries.get(&id)?;
            let owner = entry.owner.upgrade()?;
            let peer = entry.peer.upgrade()?;
            if !ids::still_means(&entry.key, &owner)
                || !Fe::owner(&peer).ok()?.ptr_eq(&owner)
                || UIElement::xaml_root(&owner)? != root.xaml_root()
                || !is_visible(&owner) || !are_all_ancestors_visible(&owner)
            {
                return None;
            }
            target.get_or_insert(peer);
            id = entry.parent;
        }
        target
    }

    /// Only Invoke is dispatched here. Ignore unknown, stale or foreign requests.
    pub fn perform(&mut self, root: &ContentRoot, request: &ActionRequest) -> bool {
        if request.target_tree != TreeId::ROOT || request.action != Action::Click || request.data.is_some()
            || self.behind_dialog(request.target_node)
        {
            return false;
        }
        let Some(peer) = self.target(root, request.target_node) else { return false };
        let Ok(Some(provider)) = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE) else { return false };
        invoke::invoke(&provider).is_ok()
    }
}
