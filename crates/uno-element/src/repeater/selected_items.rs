//! `SelectedItems<T>`: the lazy read-only vector view behind `SelectionModel.SelectedItems` and
//! `SelectedIndices` (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectedItems.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectedItems.cs
//!
//! The view holds the selected nodes (weakly) with their paths and computes `GetAt(index)`
//! through a plain function, so the selection tree is exposed as one flat vector without
//! copying it. A node dropped since the view was read makes `GetAt` fail with
//! [`SelectionError::SelectionChanged`], as WinUI throws `E_FAIL`. `IndexOf` and `GetMany` are
//! `E_NOTIMPL` upstream and are not exposed.

use std::rc::{Rc, Weak};

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::repeater::selection_model::SelectionError;
use crate::repeater::selection_node::SelectionNode;

/// `SelectedItemInfo`: a node with selected entries and the path to it.
pub(crate) struct SelectedItemInfo {
    pub(crate) node: Weak<SelectionNode>,
    pub(crate) path: Strong<DependencyObject>,
}

/// `GetAt` implementation over the infos.
pub(crate) type GetAtImplFn<T> =
    fn(infos: &[SelectedItemInfo], index: u32) -> Result<T, SelectionError>;

/// A flat read-only view over the selected entries of a selection tree.
pub struct SelectedItems<T> {
    infos: Vec<SelectedItemInfo>,
    total_count: u32,
    get_at_impl: GetAtImplFn<T>,
}

impl<T> SelectedItems<T> {
    /// `SelectedItems(infos, getAtImpl)`: `nodes` are the live nodes behind `infos`, used for
    /// the total count.
    pub(crate) fn new(
        nodes: &[(Rc<SelectionNode>, Strong<DependencyObject>)],
        get_at_impl: GetAtImplFn<T>,
    ) -> SelectedItems<T> {
        SelectedItems {
            infos: nodes
                .iter()
                .map(|(node, path)| SelectedItemInfo {
                    node: Rc::downgrade(node),
                    path: path.clone(),
                })
                .collect(),
            total_count: nodes
                .iter()
                .map(|(node, _)| node.selected_count() as u32)
                .sum(),
            get_at_impl,
        }
    }

    /// `Size`.
    pub fn size(&self) -> u32 {
        self.total_count
    }

    /// `GetAt(index)`.
    pub fn get_at(&self, index: u32) -> Result<T, SelectionError> {
        if index >= self.total_count {
            return Err(SelectionError::OutOfRange);
        }
        (self.get_at_impl)(&self.infos, index)
    }

    /// `First()`: every entry in order.
    pub fn iter(&self) -> impl Iterator<Item = Result<T, SelectionError>> + '_ {
        (0..self.total_count).map(|index| self.get_at(index))
    }
}

/// A node, its info and the index within the node's selection.
pub(crate) type Located<'a> = (Rc<SelectionNode>, &'a SelectedItemInfo, i32);

/// Finds the node holding flat `index` and the index within that node's selection.
pub(crate) fn locate(
    infos: &[SelectedItemInfo],
    index: u32,
) -> Result<Option<Located<'_>>, SelectionError> {
    let mut current = 0u32;
    for info in infos {
        let node = info
            .node
            .upgrade()
            .ok_or(SelectionError::SelectionChanged)?;
        let count = node.selected_count() as u32;
        if index >= current && index < current + count {
            let target = node
                .selected_indices()
                .get((index - current) as usize)
                .copied()
                .ok_or(SelectionError::SelectionChanged)?;
            return Ok(Some((node, info, target)));
        }
        current += count;
    }
    Ok(None)
}
