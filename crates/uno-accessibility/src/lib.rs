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
}

#[derive(Default)]
pub struct AccessTree {
    ids: Ids,
    entries: HashMap<NodeId, Entry>,
}

impl AccessTree {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace action targets only after validation of the whole update.
    pub fn update(&mut self, root: &ContentRoot, scale: f64) -> Result<TreeUpdate, TreeFault> {
        let mut entries = HashMap::new();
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
                return Err(TreeFault { rule: Rule::Limit, node: id.0, count: nodes.len() + 1 });
            }
            nodes[parent].1.push_child(id);
            entries.insert(id, Entry {
                owner: owner.downgrade(), peer: peer.downgrade(), parent: nodes[parent].0, key,
            });
            let index = nodes.len();
            nodes.push((id, roles::node(&peer, scale)));
            if let Ok(children) = AutomationPeer::get_children(&peer) {
                stack.extend(children.into_iter().rev().map(|p| (index, p)));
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
        check::check(&update)?;
        self.entries = entries;
        self.ids.collect();
        Ok(update)
    }
}
