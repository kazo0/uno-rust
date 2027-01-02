//! One full AccessKit tree per window, built from WinUI automation peers.
//!
//! Hosts must create nothing here until a reader asks. After activation build
//! on the UI thread after changed frames, focus changes and actions, outside
//! the adapter lock. Queue reader requests back onto that same UI thread.
//! Submit only successful updates. On error keep the previous tree and log
//! only the fault. The host owns scheduling and window activation.

mod actions;
pub mod check;
mod ids;
mod roles;

use std::collections::HashMap;
use accesskit::{Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use uno_base::{Strong, Weak};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer as Fe, window_root_children};
use uno_element::{ContentRoot, FocusManager, VisualTreeHelper};
use uno_props::DependencyObject;

pub use check::{Rule, TreeFault};
use ids::{Ids, Key};

type Element = Strong<DependencyObject>;
const ROOT: NodeId = NodeId(1);

struct Entry {
    owner: Weak<DependencyObject>,
    peer: Weak<DependencyObject>,
    parent: NodeId,
    key: Key,
    branch: usize,
}

#[derive(Default)]
pub struct AccessTree {
    ids: Ids,
    dialog: Option<(NodeId, usize)>,
    entries: HashMap<NodeId, Entry>,
}

impl AccessTree {
    pub fn new() -> Self {
        Self::default()
    }

    /// Only the topmost dialog and later root branches are available.
    pub fn behind_dialog(&self, mut id: NodeId) -> bool {
        let Some((dialog, branch)) = self.dialog else { return false };
        while let Some(entry) = self.entries.get(&id) {
            if id == dialog || entry.branch > branch {
                return false;
            }
            id = entry.parent;
        }
        true
    }

    /// Replace action targets only after validation of the whole update.
    pub fn update(&mut self, root: &ContentRoot, scale: f64) -> Result<TreeUpdate, TreeFault> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(TreeFault { rule: Rule::Numbers, node: ROOT.0, count: 0 });
        }
        let mut entries = HashMap::new();
        let mut controls = Vec::new();
        let mut dialog = None;
        let mut nodes = vec![(ROOT, Node::new(Role::Window))];
        let mut stack: Vec<_> = window_root_children(root).into_iter().rev().map(|p| (0, p)).collect();
        while let Some((parent, peer)) = stack.pop() {
            let owner = Fe::owner(&peer).unwrap_or_else(|_| peer.clone());
            let key = Key::new(&owner);
            let id = self.ids.id_of(key.clone());
            if entries.contains_key(&id) {
                continue;
            }
            if nodes.len() >= check::LIMIT {
                self.ids.collect();
                return Err(TreeFault { rule: Rule::Limit, node: id.0, count: nodes.len() + 1 });
            }
            nodes[parent].1.push_child(id);
            if nodes[parent].1.size_of_set().is_none()
                && let Ok(size @ 1..) = AutomationPeer::get_size_of_set(&peer)
            {
                nodes[parent].1.set_size_of_set(size as usize);
            }
            let branch = nodes[0].1.children().len();
            entries.insert(id, Entry {
                branch,
                owner: owner.downgrade(), peer: peer.downgrade(), parent: nodes[parent].0, key,
            });
            let index = nodes.len();
            let node = roles::node(&peer, &owner, scale);
            if node.is_modal() {
                dialog = Some((id, branch));
            }
            nodes.push((id, node));
            if let Ok(targets) = AutomationPeer::get_controlled_peers(&peer) {
                controls.extend(targets.into_iter().map(|target| (index, target)));
            }
            if let Ok(children) = AutomationPeer::get_children(&peer) {
                stack.extend(children.into_iter().rev().map(|p| (index, p)));
            }
        }

        // Resolve forward references only after the entire walk.
        for (index, peer) in controls {
            let owner = Fe::owner(&peer).unwrap_or(peer);
            if let Some(id) = self.ids.lookup(&owner).filter(|id| entries.contains_key(id)) {
                nodes[index].1.push_controlled(id);
            }
        }

        let mut focus = ROOT;
        let mut current = FocusManager::get_focused_element(&root.xaml_root());
        while let Some(element) = current {
            if let Some(id) = self.ids.lookup(&element).filter(|id| entries.contains_key(id)) {
                focus = id;
                break;
            }
            current = VisualTreeHelper::get_parent(&element);
        }
        let update = TreeUpdate {
            nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus,
        };
        self.ids.collect();
        check::check(&update)?;
        self.dialog = dialog;
        self.entries = entries;
        Ok(update)
    }
}
