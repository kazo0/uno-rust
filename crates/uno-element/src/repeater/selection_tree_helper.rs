//! `SelectionTreeHelper`: walks a `SelectionModel`'s node tree along a path, over the whole tree
//! or over a range of paths (LAYT-04, D-08a). Internal.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectionTreeHelper.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectionTreeHelper.mux.cs
//!
//! Every walk is iterative with an explicit stack (T-07-45), as upstream. No node state is
//! borrowed while `node_action` runs, so an action may realise or drop children.

use std::rc::Rc;

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::repeater::index_path::IndexPath;
use crate::repeater::selection_model::SelectionError;
use crate::repeater::selection_node::SelectionNode;

/// `TreeWalkNodeInfo`.
#[derive(Clone)]
pub(crate) struct TreeWalkNodeInfo {
    pub(crate) node: Rc<SelectionNode>,
    pub(crate) path: Strong<DependencyObject>,
    pub(crate) parent_node: Option<Rc<SelectionNode>>,
}

/// `TraverseIndexPath`'s action: `(node, path, depth, childIndex)`.
pub(crate) type IndexPathAction<'a> =
    dyn FnMut(&Rc<SelectionNode>, &DependencyObject, i32, i32) + 'a;

/// `TraverseIndexPath(root, path, realizeChildren, nodeAction)`: calls `node_action(node, path,
/// depth, childIndex)` at each level of `path`. A level that cannot be reached is
/// [`SelectionError::OutOfRange`] (WinUI throws).
pub(crate) fn traverse_index_path(
    root: &Rc<SelectionNode>,
    path: &DependencyObject,
    realize_children: bool,
    node_action: &mut IndexPathAction<'_>,
) -> Result<(), SelectionError> {
    let indices = IndexPath::indices(path);
    let mut node = root.clone();
    for (depth, &child_index) in indices.iter().enumerate() {
        node_action(&node, path, depth as i32, child_index);
        if depth + 1 < indices.len() {
            node = node
                .get_at(child_index, realize_children)?
                .ok_or(SelectionError::OutOfRange)?;
        }
    }
    Ok(())
}

/// `Traverse(root, realizeChildren, nodeAction)`: depth-first, children queued before the
/// action runs so the action may drop them.
pub(crate) fn traverse(
    root: &Rc<SelectionNode>,
    realize_children: bool,
    node_action: &mut dyn FnMut(&TreeWalkNodeInfo),
) {
    let mut pending = vec![TreeWalkNodeInfo {
        node: root.clone(),
        path: IndexPath::create_from_indices(None),
        parent_node: None,
    }];
    while let Some(next) = pending.pop() {
        let count = if realize_children {
            next.node.data_count()
        } else {
            next.node.children_node_count()
        };
        for i in (0..count).rev() {
            if let Ok(Some(child)) = next.node.get_at(i, realize_children) {
                pending.push(TreeWalkNodeInfo {
                    node: child,
                    path: IndexPath::clone_with_child_index(&next.path, i),
                    parent_node: Some(next.node.clone()),
                });
            }
        }
        node_action(&next);
    }
}

/// `TraverseRangeRealizeChildren(root, start, end, nodeAction)`: depth-first from `start` until
/// `end` is visited. `start` must compare before `end`.
pub(crate) fn traverse_range_realize_children(
    root: &Rc<SelectionNode>,
    start: &DependencyObject,
    end: &DependencyObject,
    node_action: &mut dyn FnMut(&TreeWalkNodeInfo),
) -> Result<(), SelectionError> {
    debug_assert_eq!(IndexPath::compare_to(start, end), -1);
    let start_indices = IndexPath::indices(start);
    let end_indices = IndexPath::indices(end);
    let mut pending: Vec<TreeWalkNodeInfo> = Vec::new();

    // Build the stack for the depth-first walk up to the start path.
    let mut realize_error = None;
    traverse_index_path(root, start, true, &mut |node, path, depth, _child_index| {
        let current_path = start_path(path, depth);
        let is_start_path = is_sub_set(&start_indices, &current_path);
        let is_end_path = is_sub_set(&end_indices, &current_path);
        let d = depth as usize;
        let start_index = if d < start_indices.len() && is_start_path {
            start_indices[d].max(0)
        } else {
            0
        };
        let end_index = if d < end_indices.len() && is_end_path {
            (node.data_count() - 1).min(end_indices[d])
        } else {
            node.data_count() - 1
        };
        let current_path = IndexPath::create_from_indices(Some(&current_path));
        for i in (start_index..=end_index).rev() {
            match node.get_at(i, true) {
                Ok(Some(child)) => pending.push(TreeWalkNodeInfo {
                    node: child,
                    path: IndexPath::clone_with_child_index(&current_path, i),
                    parent_node: Some(node.clone()),
                }),
                Ok(None) => {}
                Err(error) => realize_error = Some(error),
            }
        }
    })?;
    if let Some(error) = realize_error {
        return Err(error);
    }

    // From the start path, walk depth-first while the current path is before the end path.
    while let Some(info) = pending.pop() {
        let indices = IndexPath::indices(&info.path);
        let depth = indices.len();
        let is_start_path = is_sub_set(&start_indices, &indices);
        let is_end_path = is_sub_set(&end_indices, &indices);
        let start_index = if depth < start_indices.len() && is_start_path {
            start_indices[depth]
        } else {
            0
        };
        let end_index = if depth < end_indices.len() && is_end_path {
            end_indices[depth]
        } else {
            info.node.data_count() - 1
        };
        for i in (start_index..=end_index).rev() {
            if let Some(child) = info.node.get_at(i, true)? {
                pending.push(TreeWalkNodeInfo {
                    node: child,
                    path: IndexPath::clone_with_child_index(&info.path, i),
                    parent_node: Some(info.node.clone()),
                });
            }
        }

        node_action(&info);

        if IndexPath::compare_to(&info.path, end) == 0 {
            break;
        }
    }
    Ok(())
}

/// `IsSubSet(path, subset)`: `subset` is a prefix of `path`.
fn is_sub_set(path: &[i32], subset: &[i32]) -> bool {
    path.starts_with(subset)
}

/// `StartPath(path, length)`: the first `length` indices of `path`.
fn start_path(path: &DependencyObject, length: i32) -> Vec<i32> {
    let mut indices = IndexPath::indices(path);
    indices.truncate(length.max(0) as usize);
    indices
}
