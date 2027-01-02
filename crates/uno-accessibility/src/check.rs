//! Validation of a full, single-window update before handing it to an adapter.

use std::{collections::{HashMap, HashSet}, fmt};
use accesskit::{Node, NodeId, TreeId, TreeUpdate};

pub(crate) const LIMIT: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Root,
    Once,
    Whole,
    Focus,
    References,
    Numbers,
    Limit,
}

/// No app-provided text crosses the diagnostic boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeFault {
    pub rule: Rule,
    pub node: u64,
    pub count: usize,
}

impl fmt::Display for TreeFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} node={} count={}", self.rule, self.node, self.count)
    }
}

fn finite(n: &Node) -> bool {
    n.bounds().is_none_or(|r| [r.x0, r.x1, r.y0, r.y1].into_iter().all(f64::is_finite))
        && n.transform().is_none_or(|t| t.is_finite())
        && [n.scroll_x(), n.scroll_x_min(), n.scroll_x_max(), n.scroll_y(), n.scroll_y_min(),
            n.scroll_y_max(), n.numeric_value(), n.min_numeric_value(), n.max_numeric_value(),
            n.numeric_value_step(), n.numeric_value_jump()].into_iter().flatten().all(f64::is_finite)
        && [n.font_size(), n.font_weight()].into_iter().flatten().all(f32::is_finite)
        && [n.character_positions(), n.character_widths()].into_iter().flatten().flatten().all(|x| x.is_finite())
}

fn references(n: &Node) -> impl Iterator<Item = NodeId> + '_ {
    let text = n.text_selection().into_iter().flat_map(|s| [s.anchor.node, s.focus.node]);
    [n.controls(), n.details(), n.described_by(), n.flow_to(), n.labelled_by(), n.owns(), n.radio_group()]
        .into_iter().flatten().copied()
        .chain([n.active_descendant(), n.error_message(), n.in_page_link_target(), n.member_of(),
            n.next_on_line(), n.previous_on_line(), n.popup_for()].into_iter().flatten())
        .chain(text)
}

pub fn check(update: &TreeUpdate) -> Result<(), TreeFault> {
    let count = update.nodes.len();
    let fault = |rule, id: NodeId| TreeFault { rule, node: id.0, count };
    if count > LIMIT {
        return Err(fault(Rule::Limit, NodeId(0)));
    }
    let root = update.tree.as_ref().ok_or_else(|| fault(Rule::Root, NodeId(0)))?.root;
    if update.tree_id != TreeId::ROOT {
        return Err(fault(Rule::Root, root));
    }
    let mut nodes = HashMap::with_capacity(count);
    let mut children = HashSet::with_capacity(count);
    for (id, node) in &update.nodes {
        if node.tree_id().is_some() {
            return Err(fault(Rule::Root, *id));
        }
        if nodes.insert(*id, node).is_some() {
            return Err(fault(Rule::Once, *id));
        }
        for &child in node.children() {
            if !children.insert(child) {
                return Err(fault(Rule::Once, child));
            }
        }
        if !finite(node) {
            return Err(fault(Rule::Numbers, *id));
        }
    }
    if !nodes.contains_key(&root) {
        return Err(fault(Rule::Root, root));
    }
    if !nodes.contains_key(&update.focus) {
        return Err(fault(Rule::Focus, update.focus));
    }
    if children.contains(&root) {
        return Err(fault(Rule::Whole, root));
    }
    for (id, node) in &update.nodes {
        if *id != root && !children.contains(id) {
            return Err(fault(Rule::Whole, *id));
        }
        if let Some(missing) = references(node).find(|id| !nodes.contains_key(id)) {
            return Err(fault(Rule::References, missing));
        }
    }

    // A unique parent for each non-root node rules out reachable cycles.
    // Counting also catches a disconnected ring in which every node has a parent.
    let mut stack = vec![root];
    let mut reached = 0;
    while let Some(id) = stack.pop() {
        let node = nodes.get(&id).ok_or_else(|| fault(Rule::Whole, id))?;
        reached += 1;
        stack.extend_from_slice(node.children());
    }
    if reached != count {
        return Err(fault(Rule::Whole, root));
    }
    Ok(())
}
