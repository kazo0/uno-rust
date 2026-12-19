//! `SelectionNode`: one level of a `SelectionModel`'s selection tree, mapping to one
//! `ItemsSourceView` and keeping its selected ranges current across collection changes
//! (LAYT-04, D-08a). Internal.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectionNode.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectionNode.mux.cs
//!
//! WinUI keeps nodes in `shared_ptr`s with a raw back pointer to the parent and the manager;
//! here a node is an `Rc` with a `Weak` parent and a weak handle to the `SelectionModel`
//! object. Every field is a `Cell`/`RefCell` borrowed only for the duration of a read or write,
//! so `ResolvePath` (which raises `ChildrenRequested`) and the manager's `SelectionChanged`
//! run with no node state borrowed (ADR 0003).
//!
//! `CollectionChanged` reaches a node through a weak registry keyed by a link id carried as the
//! handler context, the `inspecting_data_source.rs` shape: a node dropped mid-raise is simply
//! not found. Indices outside the realised children return [`SelectionError::OutOfRange`]
//! where WinUI's `m_childrenNodes.at(index)` throws (T-07-46). A child whose resolved source is
//! the source of this node or an ancestor is treated as a leaf, so a self-referencing source
//! cannot grow the tree without bound (T-07-45).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::{Rc, Weak};

use uno_base::Strong;
use uno_props::{DependencyObject, Value};

use crate::repeater::index_path::IndexPath;
use crate::repeater::index_range::IndexRange;
use crate::repeater::inspecting_data_source::InspectingDataSource;
use crate::repeater::items_source_view::{
    ItemsSourceView, NotifyCollectionChangedAction, NotifyCollectionChangedArgs,
    is_items_source_view,
};
use crate::repeater::selection_model::{self, SelectionError};

/// `SelectionState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionState {
    Selected,
    NotSelected,
    PartiallySelected,
}

pub(crate) struct SelectionNode {
    manager: uno_base::Weak<DependencyObject>,
    parent: Weak<SelectionNode>,
    this: Weak<SelectionNode>,
    children: RefCell<Vec<Option<Rc<SelectionNode>>>>,
    selected: RefCell<Vec<IndexRange>>,
    source: RefCell<Value>,
    data_source: RefCell<Option<Strong<DependencyObject>>>,
    changed_token: Cell<u64>,
    link: Cell<u64>,
    selected_count: Cell<i32>,
    selected_indices_cache: RefCell<Option<Vec<i32>>>,
    anchor_index: Cell<i32>,
    realized_children_count: Cell<i32>,
}

thread_local! {
    // ponytail: linear registry scan per collection change; a map if nodes number in thousands.
    static LINKS: RefCell<Vec<(u64, Weak<SelectionNode>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

impl Drop for SelectionNode {
    fn drop(&mut self) {
        self.unhook_collection_changed_handler();
    }
}

impl SelectionNode {
    /// `SelectionNode(manager, parent)`.
    pub(crate) fn new(
        manager: uno_base::Weak<DependencyObject>,
        parent: Weak<SelectionNode>,
    ) -> Rc<SelectionNode> {
        Rc::new_cyclic(|this| SelectionNode {
            manager,
            parent,
            this: this.clone(),
            children: RefCell::new(Vec::new()),
            selected: RefCell::new(Vec::new()),
            source: RefCell::new(Value::Null),
            data_source: RefCell::new(None),
            changed_token: Cell::new(0),
            link: Cell::new(0),
            selected_count: Cell::new(0),
            selected_indices_cache: RefCell::new(None),
            anchor_index: Cell::new(-1),
            realized_children_count: Cell::new(0),
        })
    }

    pub(crate) fn source(&self) -> Value {
        self.source.borrow().clone()
    }

    /// `Source(value)`: clears the selection, then views `value` through an `ItemsSourceView`
    /// (the value itself when it is one) and listens to its changes.
    pub(crate) fn set_source(&self, value: Value) {
        if *self.source.borrow() == value {
            return;
        }
        self.clear_selection();
        self.unhook_collection_changed_handler();
        let old_source = self.source.replace(value.clone());
        let new_data_source = match &value {
            Value::Null => None,
            Value::Object(object) if is_items_source_view(object) => Some(object.clone()),
            other => InspectingDataSource::create(other),
        };
        let old_data_source = self.data_source.replace(new_data_source);
        drop((old_source, old_data_source));
        self.hookup_collection_changed_handler();
        self.on_selection_changed();
    }

    /// `ItemsSourceView()`.
    pub(crate) fn items_source_view(&self) -> Option<Strong<DependencyObject>> {
        self.data_source.borrow().clone()
    }

    /// `DataCount()`.
    pub(crate) fn data_count(&self) -> i32 {
        self.items_source_view()
            .map_or(0, |view| ItemsSourceView::count(&view))
    }

    pub(crate) fn children_node_count(&self) -> i32 {
        self.children.borrow().len() as i32
    }

    pub(crate) fn realized_children_node_count(&self) -> i32 {
        self.realized_children_count.get()
    }

    pub(crate) fn anchor_index(&self) -> i32 {
        self.anchor_index.get()
    }

    pub(crate) fn set_anchor_index(&self, value: i32) {
        self.anchor_index.set(value);
    }

    /// The index of `child` among this node's children.
    fn index_of_child(&self, child: &SelectionNode) -> Option<usize> {
        self.children.borrow().iter().position(|node| {
            node.as_ref()
                .is_some_and(|node| std::ptr::eq(Rc::as_ptr(node), child))
        })
    }

    /// `IndexPath()`: the path from the root to this node.
    pub(crate) fn index_path(&self) -> Strong<DependencyObject> {
        let mut path = Vec::new();
        let mut child: Option<Rc<SelectionNode>> = None;
        let mut parent = self.parent.upgrade();
        while let Some(current) = parent {
            let index = match &child {
                Some(child) => current.index_of_child(child),
                None => current.index_of_child(self),
            };
            path.insert(0, index.map_or(-1, |i| i as i32));
            parent = current.parent.upgrade();
            child = Some(current);
        }
        IndexPath::create_from_indices(Some(&path))
    }

    /// Whether `value` is the source of this node or of one of its ancestors (T-07-45).
    fn is_own_or_ancestor_source(&self, value: &Value) -> bool {
        if matches!(value, Value::Object(_)) && *self.source.borrow() == *value {
            return true;
        }
        let mut parent = self.parent.upgrade();
        while let Some(node) = parent {
            if *node.source.borrow() == *value {
                return true;
            }
            parent = node.parent.upgrade();
        }
        false
    }

    /// `GetAt(index, realizeChild)`. Realising resolves the child's data through the manager's
    /// `ResolvePath`; data that resolves to nothing shares the manager's leaf node.
    pub(crate) fn get_at(
        &self,
        index: i32,
        realize_child: bool,
    ) -> Result<Option<Rc<SelectionNode>>, SelectionError> {
        if !realize_child {
            let children = self.children.borrow();
            if children.is_empty() {
                return Ok(None);
            }
            return Ok(usize::try_from(index)
                .ok()
                .and_then(|i| children.get(i).cloned())
                .flatten());
        }

        let view = self.items_source_view();
        {
            let mut children = self.children.borrow_mut();
            if children.is_empty()
                && let Some(view) = &view
            {
                children.resize(ItemsSourceView::count(view).max(0) as usize, None);
            }
            let slot = usize::try_from(index)
                .ok()
                .and_then(|i| children.get(i))
                .ok_or(SelectionError::OutOfRange)?;
            if let Some(child) = slot {
                return Ok(Some(child.clone()));
            }
        }

        let Some(manager) = self.manager.upgrade() else {
            return Ok(None);
        };
        let child_data = view.map_or(Value::Null, |view| ItemsSourceView::get_at(&view, index));
        let mut child = None;
        if child_data != Value::Null {
            let child_path = IndexPath::clone_with_child_index(&self.index_path(), index);
            let resolved = selection_model::resolve_path(&manager, &child_data, &child_path);
            if resolved != Value::Null && !self.is_own_or_ancestor_source(&resolved) {
                let node = SelectionNode::new(self.manager.clone(), self.this.clone());
                node.set_source(resolved);
                child = Some(node);
            }
        }
        let Some(child) = child.or_else(|| selection_model::shared_leaf_node(&manager)) else {
            return Ok(None);
        };

        // A ChildrenRequested handler may have changed the source; store only into a slot
        // that still exists.
        let mut children = self.children.borrow_mut();
        if let Some(slot) = usize::try_from(index)
            .ok()
            .and_then(|i| children.get_mut(i))
        {
            *slot = Some(child.clone());
            self.realized_children_count
                .set(self.realized_children_count.get() + 1);
        }
        Ok(Some(child))
    }

    pub(crate) fn selected_count(&self) -> i32 {
        self.selected_count.get()
    }

    /// `IsSelected(index)`.
    pub(crate) fn is_selected(&self, index: i32) -> bool {
        self.selected
            .borrow()
            .iter()
            .any(|range| range.contains(index))
    }

    /// `IsSelectedWithPartial()`: this node's state as seen from its parent.
    pub(crate) fn is_selected_with_partial_self(&self) -> Option<bool> {
        let Some(parent) = self.parent.upgrade() else {
            return Some(false);
        };
        match parent.index_of_child(self) {
            Some(index) => parent.is_selected_with_partial(index as i32),
            None => Some(false),
        }
    }

    /// `IsSelectedWithPartial(index)`: `Some(true)` selected, `Some(false)` not selected,
    /// `None` when some descendants are selected and some are not.
    pub(crate) fn is_selected_with_partial(&self, index: i32) -> Option<bool> {
        let target = usize::try_from(index)
            .ok()
            .and_then(|i| self.children.borrow().get(i).cloned())
            .flatten();
        let leaf = self
            .manager
            .upgrade()
            .and_then(|manager| selection_model::shared_leaf_node(&manager));
        let state = match target {
            Some(target) if !leaf.is_some_and(|leaf| Rc::ptr_eq(&leaf, &target)) => {
                target.evaluate_is_selected_based_on_children_nodes()
            }
            _ if self.is_selected(index) => SelectionState::Selected,
            _ => SelectionState::NotSelected,
        };
        convert_to_nullable_bool(state)
    }

    /// `SelectedIndices()`: the sorted, de-duplicated selected indices (cached).
    pub(crate) fn selected_indices(&self) -> Vec<i32> {
        if let Some(cached) = self.selected_indices_cache.borrow().as_ref() {
            return cached.clone();
        }
        let mut indices: Vec<i32> = self
            .selected
            .borrow()
            .iter()
            .flat_map(|range| range.begin()..=range.end())
            .collect();
        indices.sort_unstable();
        indices.dedup();
        *self.selected_indices_cache.borrow_mut() = Some(indices.clone());
        indices
    }

    /// `Select(index, select)`.
    pub(crate) fn select(&self, index: i32, select: bool) -> bool {
        self.select_with_raise(index, select, true)
    }

    /// `SelectAll()`.
    pub(crate) fn select_all(&self) {
        let size = self.data_count();
        if self.items_source_view().is_some() && size > 0 {
            self.select_range(IndexRange::new(0, size - 1), true);
        }
    }

    /// `Clear()`.
    pub(crate) fn clear(&self) {
        self.clear_selection();
    }

    /// `SelectRange(range, select)`.
    pub(crate) fn select_range(&self, range: IndexRange, select: bool) -> bool {
        if self.is_valid_index(range.begin()) && self.is_valid_index(range.end()) {
            if select {
                self.add_range(range, true);
            } else {
                self.remove_range(range, true);
            }
            return true;
        }
        false
    }

    fn hookup_collection_changed_handler(&self) {
        let Some(view) = self.items_source_view() else {
            return;
        };
        let link = NEXT_LINK.with(|next| {
            let id = next.get();
            next.set(id + 1);
            id
        });
        LINKS.with(|links| links.borrow_mut().push((link, self.this.clone())));
        let token = ItemsSourceView::add_collection_changed(
            &view,
            on_source_list_changed,
            std::ptr::without_provenance_mut::<c_void>(link as usize),
        );
        self.link.set(link);
        self.changed_token.set(token);
    }

    fn unhook_collection_changed_handler(&self) {
        let link = self.link.replace(0);
        if link == 0 {
            return;
        }
        let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link));
        let view = self.data_source.borrow().clone();
        if let Some(view) = view {
            ItemsSourceView::remove_collection_changed(&view, self.changed_token.replace(0));
        }
    }

    fn is_valid_index(&self, index: i32) -> bool {
        match self.items_source_view() {
            None => true,
            Some(view) => index >= 0 && index < ItemsSourceView::count(&view),
        }
    }

    fn add_range(&self, add_range: IndexRange, raise_on_selection_changed: bool) {
        let old_count = self.selected_count.get();
        for i in add_range.begin()..=add_range.end() {
            if !self.is_selected(i) {
                self.selected_count.set(self.selected_count.get() + 1);
            }
        }
        if old_count != self.selected_count.get() {
            self.selected.borrow_mut().push(add_range);
            if raise_on_selection_changed {
                self.on_selection_changed();
            }
        }
    }

    fn remove_range(&self, remove_range: IndexRange, raise_on_selection_changed: bool) {
        let old_count = self.selected_count.get();
        for i in remove_range.begin()..=remove_range.end() {
            if self.is_selected(i) {
                self.selected_count.set(self.selected_count.get() - 1);
            }
        }
        if old_count == self.selected_count.get() {
            return;
        }

        let mut to_remove = Vec::new();
        let mut to_add = Vec::new();
        for range in self.selected.borrow().iter() {
            if !remove_range.intersects(range) {
                continue;
            }
            // Anything left of the removed range's start stays.
            if range.contains(remove_range.begin() - 1) {
                to_add.push(range.split(remove_range.begin() - 1).0);
            }
            // Anything right of the removed range's end stays.
            if range.contains(remove_range.end())
                && let (_, Some(after)) = range.split(remove_range.end())
            {
                to_add.push(after);
            }
            to_remove.push(*range);
        }

        if !to_remove.is_empty() || !to_add.is_empty() {
            {
                let mut selected = self.selected.borrow_mut();
                for remove in &to_remove {
                    if let Some(position) = selected.iter().position(|r| r == remove) {
                        selected.remove(position);
                    }
                }
                selected.extend(to_add);
            }
            if raise_on_selection_changed {
                self.on_selection_changed();
            }
        }
    }

    /// `ClearSelection()`: drops every range and every child node. WinUI leaves
    /// `m_realizedChildrenNodeCount` untouched here; so does this port.
    fn clear_selection(&self) {
        let had_selection = !self.selected.borrow().is_empty();
        if had_selection {
            self.selected.borrow_mut().clear();
            self.on_selection_changed();
        }
        self.selected_count.set(0);
        self.anchor_index.set(-1);
        let children = std::mem::take(&mut *self.children.borrow_mut());
        drop(children);
    }

    fn select_with_raise(
        &self,
        index: i32,
        select: bool,
        raise_on_selection_changed: bool,
    ) -> bool {
        if !self.is_valid_index(index) {
            return false;
        }
        if self.is_selected(index) == select {
            return true;
        }
        let range = IndexRange::new(index, index);
        if select {
            self.add_range(range, raise_on_selection_changed);
        } else {
            self.remove_range(range, raise_on_selection_changed);
        }
        true
    }

    /// `OnSourceListChanged(dataSource, args)` (SelectionNode.cpp:497-534).
    fn on_source_list_changed(&self, args: &NotifyCollectionChangedArgs) {
        let invalidated = match args.action {
            NotifyCollectionChangedAction::Add => {
                self.on_items_added(args.new_starting_index, args.new_items_count)
            }
            NotifyCollectionChangedAction::Remove => {
                self.on_items_removed(args.old_starting_index, args.old_items_count)
            }
            NotifyCollectionChangedAction::Reset => {
                self.clear_selection();
                true
            }
            NotifyCollectionChangedAction::Replace => {
                let removed = self.on_items_removed(args.old_starting_index, args.old_items_count);
                self.on_items_added(args.new_starting_index, args.new_items_count) | removed
            }
            NotifyCollectionChangedAction::Move => false,
        };
        if invalidated {
            self.on_selection_changed();
            if let Some(manager) = self.manager.upgrade() {
                selection_model::on_selection_invalidated_due_to_collection_change(&manager);
            }
        }
    }

    /// `OnItemsAdded(index, count)` (SelectionNode.cpp:536-609).
    fn on_items_added(&self, index: i32, count: i32) -> bool {
        let mut invalidated = false;
        {
            let mut selected = self.selected.borrow_mut();
            let mut to_add = Vec::new();
            for range in selected.iter_mut() {
                // The range is after the inserted items: shift it right.
                if range.end() >= index {
                    let mut begin = range.begin();
                    // Split off the part left of the insertion point.
                    if range.contains(index - 1) {
                        to_add.push(range.split(index - 1).0);
                        begin = index;
                    }
                    *range = IndexRange::new(begin + count, range.end() + count);
                    invalidated = true;
                }
            }
            selected.extend(to_add);
        }

        {
            let mut children = self.children.borrow_mut();
            if !children.is_empty() {
                invalidated = true;
                let at = (index.max(0) as usize).min(children.len());
                for _ in 0..count {
                    children.insert(at, None);
                }
            }
        }

        if self.anchor_index() >= index {
            self.set_anchor_index(self.anchor_index() + count);
        }

        // A selected ancestor becomes partially selected.
        if !invalidated {
            let mut parent = self.parent.upgrade();
            while let Some(node) = parent {
                if node.is_selected_with_partial_self() == Some(true) {
                    invalidated = true;
                    break;
                }
                parent = node.parent.upgrade();
            }
        }
        invalidated
    }

    /// `OnItemsRemoved(index, count)` (SelectionNode.cpp:611-702).
    fn on_items_removed(&self, index: i32, count: i32) -> bool {
        let mut invalidated = false;
        if self.data_count() > 0 {
            if (index..index + count).any(|i| self.is_selected(i)) {
                self.remove_range(IndexRange::new(index, index + count - 1), false);
                invalidated = true;
            }

            for range in self.selected.borrow_mut().iter_mut() {
                // The range is after the removed items: shift it left.
                if range.end() > index {
                    debug_assert!(!range.contains(index));
                    *range = IndexRange::new(range.begin() - count, range.end() - count);
                    invalidated = true;
                }
            }

            let removed: Vec<Option<Rc<SelectionNode>>> = {
                let mut children = self.children.borrow_mut();
                let mut removed = Vec::new();
                if !children.is_empty() {
                    invalidated = true;
                    for _ in 0..count {
                        let Some(at) = usize::try_from(index).ok().filter(|&i| i < children.len())
                        else {
                            break;
                        };
                        removed.push(children.remove(at));
                    }
                }
                removed
            };
            let realized = removed.iter().filter(|node| node.is_some()).count() as i32;
            self.realized_children_count
                .set(self.realized_children_count.get() - realized);
            drop(removed);

            if self.anchor_index() >= index {
                self.set_anchor_index(self.anchor_index() - count);
            }
        } else {
            // No more items: clear.
            self.clear_selection();
            self.realized_children_count.set(0);
            invalidated = true;
        }

        // A partially selected ancestor may now be selected.
        if !invalidated {
            let mut parent = self.parent.upgrade();
            while let Some(node) = parent {
                if node.is_selected_with_partial_self().is_none() {
                    invalidated = true;
                    break;
                }
                parent = node.parent.upgrade();
            }
        }
        invalidated
    }

    fn on_selection_changed(&self) {
        *self.selected_indices_cache.borrow_mut() = None;
    }

    /// `EvaluateIsSelectedBasedOnChildrenNodes()` (SelectionNode.cpp:726-797).
    pub(crate) fn evaluate_is_selected_based_on_children_nodes(&self) -> SelectionState {
        let realized_children = self.realized_children_node_count();
        let mut selected_count = self.selected_count();
        if realized_children == 0 && selected_count == 0 {
            return SelectionState::NotSelected;
        }

        let data_count = self.data_count();
        if realized_children == 0 && selected_count > 0 {
            // Only leaves below: compare the selected count with the data count.
            return if data_count == selected_count {
                SelectionState::Selected
            } else {
                SelectionState::PartiallySelected
            };
        }

        selected_count = 0;
        let mut not_selected_count = 0;
        for i in 0..self.children_node_count() {
            let realized = self.get_at(i, false).ok().flatten().is_some();
            let child_selected = if realized {
                match self.is_selected_with_partial(i) {
                    None => return SelectionState::PartiallySelected,
                    Some(selected) => selected,
                }
            } else {
                self.is_selected(i)
            };
            if child_selected {
                selected_count += 1;
            } else {
                not_selected_count += 1;
            }
            if selected_count > 0 && not_selected_count > 0 {
                return SelectionState::PartiallySelected;
            }
        }

        if selected_count != 0 && selected_count != data_count {
            SelectionState::PartiallySelected
        } else if selected_count == data_count {
            SelectionState::Selected
        } else {
            SelectionState::NotSelected
        }
    }
}

/// `ConvertToNullableBool(state)`.
pub(crate) fn convert_to_nullable_bool(state: SelectionState) -> Option<bool> {
    match state {
        SelectionState::Selected => Some(true),
        SelectionState::NotSelected => Some(false),
        SelectionState::PartiallySelected => None,
    }
}

/// The `CollectionChanged` handler: finds the node by link id, with no borrow held while it
/// handles the change.
extern "C" fn on_source_list_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &NotifyCollectionChangedArgs,
) {
    let id = ctx.addr() as u64;
    let node = LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, node)| node.upgrade())
    });
    if let Some(node) = node {
        node.on_source_list_changed(args);
    }
}
