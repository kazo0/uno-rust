//! `Microsoft.UI.Xaml.Controls.SelectionModel`: selection over flat or nested data addressed by
//! index, group/item and `IndexPath` (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectionModel.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectionModel.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.SelectionModel
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/SelectionModelTests.mux.cs
//!
//! The model owns a root [`SelectionNode`] over `Source` and one shared leaf node. Its state
//! lives in the object's class data; every read or write borrows it only for that access, so
//! `SelectionChanged` and `PropertyChanged` handlers run with nothing borrowed (ADR 0003). The
//! events are plain callback lists with a context pointer (the `ItemsSourceView`
//! `CollectionChanged` shape); a raise calls a snapshot of the handlers, as WinRT's
//! `event_source` does.
//!
//! `IReference<bool>` results are `Option<bool>` (`None` is partially selected). Calls WinUI
//! answers by throwing (an index outside the realised tree, a null anchor, a path with a
//! negative index) return a [`SelectionError`] (T-07-46). `SelectedItem` is also readable
//! through `get_value(PROP_SELECTIONMODEL_SELECTEDITEM)`, the binding reach WinUI gives it
//! through `ICustomPropertyProvider::GetCustomProperty("SelectedItem")`.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_SELECTIONMODEL_SELECTEDITEM, TYPE_SELECTIONMODEL};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::index_path::IndexPath;
use crate::repeater::index_range::IndexRange;
use crate::repeater::items_source_view::{ItemsSourceView, is_items_source_view};
use crate::repeater::selected_items::{SelectedItemInfo, SelectedItems, locate};
use crate::repeater::selection_model_children_requested_event_args::SelectionModelChildrenRequestedEventArgs;
use crate::repeater::selection_model_selection_changed_event_args::SelectionModelSelectionChangedEventArgs;
use crate::repeater::selection_node::{SelectionNode, convert_to_nullable_bool};
use crate::repeater::selection_tree_helper::{
    TreeWalkNodeInfo, traverse, traverse_index_path, traverse_range_realize_children,
};

/// A call WinUI answers by throwing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionError {
    /// An index outside the data or the realised tree (`out_of_range` / `E_BOUNDS`).
    OutOfRange,
    /// A null or invalid path argument (`E_INVALIDARG` / null dereference upstream).
    InvalidArgument,
    /// The selection changed since `SelectedItems`/`SelectedIndices` was read (`E_FAIL`).
    SelectionChanged,
    /// `ChildrenRequested` args read outside the handler (`E_FAIL`).
    AccessOutsideHandler,
}

/// `PropertyChangedEventArgs`: the name of the changed property.
pub struct PropertyChangedEventArgs<'a> {
    pub property_name: &'a str,
}

/// `PropertyChanged` handler.
pub type PropertyChangedFn =
    extern "C" fn(ctx: *mut c_void, sender: &DependencyObject, args: &PropertyChangedEventArgs);

/// `SelectionChanged` / `ChildrenRequested` handler; `args` is the event-args object.
pub type SelectionModelEventFn =
    extern "C" fn(ctx: *mut c_void, sender: &DependencyObject, args: &DependencyObject);

type Handlers<F> = Vec<(u64, F, *mut c_void)>;

struct SelectionModelData {
    root: Rc<SelectionNode>,
    leaf: Rc<SelectionNode>,
    single_select: bool,
    selection_invalidated_due_to_collection_change: bool,
    selected_indices_cached: Option<Rc<SelectedItems<Strong<DependencyObject>>>>,
    selected_items_cached: Option<Rc<SelectedItems<Value>>>,
    next_token: u64,
    property_changed: Handlers<PropertyChangedFn>,
    selection_changed: Handlers<SelectionModelEventFn>,
    selection_changed_args: Option<Strong<DependencyObject>>,
    children_requested: Handlers<SelectionModelEventFn>,
    children_requested_args: Option<Strong<DependencyObject>>,
}

static SELECTION_MODEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTIONMODEL),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_selection_model),
    default_value: Some(selection_model_default_value),
    ..ClassVTable::EMPTY
};

fn create_selection_model(type_index: TypeIndex) -> Strong<DependencyObject> {
    let model = DependencyObject::with_type(type_index, &SELECTION_MODEL_VTABLE);
    let manager = model.downgrade();
    model.set_class_data(SelectionModelData {
        root: SelectionNode::new(manager.clone(), std::rc::Weak::new()),
        leaf: SelectionNode::new(manager, std::rc::Weak::new()),
        single_select: false,
        selection_invalidated_due_to_collection_change: false,
        selected_indices_cached: None,
        selected_items_cached: None,
        next_token: 1,
        property_changed: Vec::new(),
        selection_changed: Vec::new(),
        selection_changed_args: None,
        children_requested: Vec::new(),
        children_requested_args: None,
    });
    model
}

fn selection_model_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    (property.0 == PROP_SELECTIONMODEL_SELECTEDITEM).then(|| SelectionModel::selected_item(object))
}

fn with_data<R>(
    model: &DependencyObject,
    f: impl FnOnce(&mut SelectionModelData) -> R,
) -> Option<R> {
    model.class_data_mut::<SelectionModelData, _>(f)
}

fn root(model: &DependencyObject) -> Option<Rc<SelectionNode>> {
    with_data(model, |data| data.root.clone())
}

/// `SharedLeafNode()`.
pub(crate) fn shared_leaf_node(model: &DependencyObject) -> Option<Rc<SelectionNode>> {
    with_data(model, |data| data.leaf.clone())
}

/// `ResolvePath(data, dataIndexPath)`: the children of `data`. A `ChildrenRequested` handler
/// supplies them through the reused args, which are cleared again once the handlers return.
/// With no handler, data that is an `ItemsSourceView` or exposes a collection is its own
/// children; anything else is a leaf.
pub(crate) fn resolve_path(
    model: &DependencyObject,
    data: &Value,
    data_index_path: &Strong<DependencyObject>,
) -> Value {
    let handlers = with_data(model, |data| data.children_requested.clone()).unwrap_or_default();
    if !handlers.is_empty() {
        type Args = SelectionModelChildrenRequestedEventArgs;
        let cached = with_data(model, |data| data.children_requested_args.clone()).flatten();
        let args = match cached {
            Some(args) => {
                Args::initialize(&args, data.clone(), Some(data_index_path.clone()), false);
                args
            }
            None => {
                let args = Args::create(data.clone(), Some(data_index_path.clone()), false);
                with_data(model, |data| {
                    data.children_requested_args = Some(args.clone())
                });
                args
            }
        };
        for (_, handler, ctx) in handlers {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of SelectionModel.ChildrenRequested keep calling each other."),
                handler as usize,
                ctx.addr(),
                Some(model),
                Listener::App,
            ) {
                handler(ctx, model, &args);
            }
        }
        let resolved = Args::children(&args);
        // The args cannot be used after the handlers return.
        Args::initialize(&args, Value::Null, None, true);
        return resolved;
    }
    match data {
        Value::Object(object)
            if is_items_source_view(object)
                || object
                    .class()
                    .find_collection()
                    .is_some_and(|hook| hook(object).is_some()) =>
        {
            data.clone()
        }
        _ => Value::Null,
    }
}

/// `OnSelectionInvalidatedDueToCollectionChange()`.
pub(crate) fn on_selection_invalidated_due_to_collection_change(model: &DependencyObject) {
    with_data(model, |data| {
        data.selection_invalidated_due_to_collection_change = true
    });
    on_selection_changed(model);
    with_data(model, |data| {
        data.selection_invalidated_due_to_collection_change = false
    });
}

fn raise_property_changed(model: &DependencyObject, name: &str) {
    let handlers = with_data(model, |data| data.property_changed.clone()).unwrap_or_default();
    let args = PropertyChangedEventArgs {
        property_name: name,
    };
    for (_, handler, ctx) in handlers {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of SelectionModel.PropertyChanged keep calling each other."),
            handler as usize,
            ctx.addr(),
            Some(model),
            Listener::App,
        ) {
            handler(ctx, model, &args);
        }
    }
}

fn invalidate_caches(model: &DependencyObject) {
    let dropped = with_data(model, |data| {
        (
            data.selected_indices_cached.take(),
            data.selected_items_cached.take(),
        )
    });
    drop(dropped);
}

/// `OnSelectionChanged()`: drops the cached views, raises `SelectionChanged`, then
/// `PropertyChanged` for the selection properties.
fn on_selection_changed(model: &DependencyObject) {
    invalidate_caches(model);
    let handlers = with_data(model, |data| data.selection_changed.clone()).unwrap_or_default();
    if !handlers.is_empty() {
        let cached = with_data(model, |data| data.selection_changed_args.clone()).flatten();
        let args = cached.unwrap_or_else(|| {
            let args = SelectionModelSelectionChangedEventArgs::create();
            with_data(model, |data| {
                data.selection_changed_args = Some(args.clone())
            });
            args
        });
        for (_, handler, ctx) in handlers {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of SelectionModel.SelectionChanged keep calling each other."),
                handler as usize,
                ctx.addr(),
                Some(model),
                Listener::App,
            ) {
                handler(ctx, model, &args);
            }
        }
    }
    raise_property_changed(model, "SelectedIndex");
    raise_property_changed(model, "SelectedIndices");
    if root(model).is_some_and(|root| root.source() != Value::Null) {
        raise_property_changed(model, "SelectedItem");
        raise_property_changed(model, "SelectedItems");
    }
}

/// `ClearSelection(resetAnchor, raiseSelectionChanged)`.
fn clear_selection_impl(
    model: &DependencyObject,
    reset_anchor: bool,
    raise_selection_changed: bool,
) {
    if let Some(root) = root(model) {
        traverse(&root, false, &mut |info| info.node.clear());
    }
    if reset_anchor {
        // A null anchor cannot fail.
        let _ = SelectionModel::set_anchor_index_path(model, None);
    }
    if raise_selection_changed {
        on_selection_changed(model);
    }
}

/// The nodes with selected entries, with their paths.
fn selected_nodes(root: &Rc<SelectionNode>) -> Vec<(Rc<SelectionNode>, Strong<DependencyObject>)> {
    let mut nodes = Vec::new();
    traverse(root, false, &mut |info: &TreeWalkNodeInfo| {
        if info.node.selected_count() > 0 {
            nodes.push((info.node.clone(), info.path.clone()));
        }
    });
    nodes
}

fn selected_item_at(infos: &[SelectedItemInfo], index: u32) -> Result<Value, SelectionError> {
    Ok(match locate(infos, index)? {
        Some((node, _, target)) => node
            .items_source_view()
            .map_or(Value::Null, |view| ItemsSourceView::get_at(&view, target)),
        None => Value::Null,
    })
}

fn selected_index_at(
    infos: &[SelectedItemInfo],
    index: u32,
) -> Result<Strong<DependencyObject>, SelectionError> {
    match locate(infos, index)? {
        Some((_, info, target)) => Ok(IndexPath::clone_with_child_index(&info.path, target)),
        None => Err(SelectionError::OutOfRange),
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SelectionModel`.
pub struct SelectionModel;

impl SelectionModel {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTION_MODEL_VTABLE
    }

    /// `SelectionModel()`.
    pub fn create() -> Strong<DependencyObject> {
        create_selection_model(TypeIndex(TYPE_SELECTIONMODEL))
    }

    /// `Source`.
    pub fn source(model: &DependencyObject) -> Value {
        root(model).map_or(Value::Null, |root| root.source())
    }

    /// Sets `Source`: clears the selection and anchor, then raises `SelectionChanged`.
    pub fn set_source(model: &DependencyObject, value: Value) {
        clear_selection_impl(model, true, false);
        if let Some(root) = root(model) {
            root.set_source(value);
        }
        on_selection_changed(model);
        raise_property_changed(model, "Source");
    }

    /// `SingleSelect`.
    pub fn single_select(model: &DependencyObject) -> bool {
        with_data(model, |data| data.single_select).unwrap_or(false)
    }

    /// Sets `SingleSelect`. Switching to single select with more than one selected entry keeps
    /// only the first.
    pub fn set_single_select(model: &DependencyObject, value: bool) {
        if Self::single_select(model) == value {
            return;
        }
        with_data(model, |data| data.single_select = value);
        let selected_indices = Self::selected_indices(model);
        if value
            && selected_indices.size() > 1
            && let Ok(first) = selected_indices.get_at(0)
        {
            clear_selection_impl(model, true, false);
            let _ = select_with_path_impl(model, &first, true, true);
        }
        raise_property_changed(model, "SingleSelect");
    }

    /// `AnchorIndex`: the anchor path, `None` when unset.
    pub fn anchor_index(model: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let root = root(model)?;
        if root.anchor_index() < 0 {
            return None;
        }
        let mut path = Vec::new();
        let mut current = Some(root);
        while let Some(node) = current.filter(|node| node.anchor_index() >= 0) {
            path.push(node.anchor_index());
            current = node.get_at(node.anchor_index(), false).ok().flatten();
        }
        Some(IndexPath::create_from_indices(Some(&path)))
    }

    /// Sets `AnchorIndex`; `None` clears it.
    pub fn set_anchor_index_path(
        model: &DependencyObject,
        value: Option<&DependencyObject>,
    ) -> Result<(), SelectionError> {
        let root = root(model).ok_or(SelectionError::InvalidArgument)?;
        let result = match value {
            Some(path) => traverse_index_path(&root, path, true, &mut |node, path, depth, _| {
                node.set_anchor_index(IndexPath::get_at(path, depth).unwrap_or(-1));
            }),
            None => {
                root.set_anchor_index(-1);
                Ok(())
            }
        };
        raise_property_changed(model, "AnchorIndex");
        result
    }

    /// `SelectedIndex`: the first selected path.
    pub fn selected_index(model: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let indices = Self::selected_indices(model);
        (indices.size() > 0)
            .then(|| indices.get_at(0).ok())
            .flatten()
    }

    /// Sets `SelectedIndex`: makes `value` the only selected entry.
    pub fn set_selected_index(
        model: &DependencyObject,
        value: &DependencyObject,
    ) -> Result<(), SelectionError> {
        if Self::is_selected_at(model, value)? != Some(true) {
            clear_selection_impl(model, true, false);
            select_with_path_impl(model, value, true, false)?;
            on_selection_changed(model);
        }
        Ok(())
    }

    /// `SelectedItem`: the item at the first selected path.
    pub fn selected_item(model: &DependencyObject) -> Value {
        let items = Self::selected_items(model);
        if items.size() > 0 {
            items.get_at(0).unwrap_or(Value::Null)
        } else {
            Value::Null
        }
    }

    /// `SelectedItems`: a lazy view over the selected items, cached until the selection
    /// changes.
    pub fn selected_items(model: &DependencyObject) -> Rc<SelectedItems<Value>> {
        if let Some(cached) = with_data(model, |data| data.selected_items_cached.clone()).flatten()
        {
            return cached;
        }
        let nodes = match root(model) {
            Some(root) if root.source() != Value::Null => selected_nodes(&root),
            _ => Vec::new(),
        };
        let items = Rc::new(SelectedItems::new(&nodes, selected_item_at));
        with_data(model, |data| {
            data.selected_items_cached = Some(items.clone())
        });
        items
    }

    /// `SelectedIndices`: a lazy view over the selected paths, cached until the selection
    /// changes.
    pub fn selected_indices(
        model: &DependencyObject,
    ) -> Rc<SelectedItems<Strong<DependencyObject>>> {
        if let Some(cached) =
            with_data(model, |data| data.selected_indices_cached.clone()).flatten()
        {
            return cached;
        }
        let nodes = root(model)
            .map(|root| selected_nodes(&root))
            .unwrap_or_default();
        let indices = Rc::new(SelectedItems::new(&nodes, selected_index_at));
        with_data(model, |data| {
            data.selected_indices_cached = Some(indices.clone())
        });
        indices
    }

    /// `SetAnchorIndex(index)`.
    pub fn set_anchor_index(model: &DependencyObject, index: i32) -> Result<(), SelectionError> {
        Self::set_anchor_index_path(model, Some(&IndexPath::create_from(index)))
    }

    /// `SetAnchorIndex(groupIndex, itemIndex)`.
    pub fn set_anchor_index_with_group(
        model: &DependencyObject,
        group_index: i32,
        item_index: i32,
    ) -> Result<(), SelectionError> {
        let path = IndexPath::create_from_group_and_item_index(group_index, item_index);
        Self::set_anchor_index_path(model, Some(&path))
    }

    /// `Select(index)`.
    pub fn select(model: &DependencyObject, index: i32) {
        select_impl(model, index, true);
    }

    /// `Select(groupIndex, itemIndex)`.
    pub fn select_with_group(
        model: &DependencyObject,
        group_index: i32,
        item_index: i32,
    ) -> Result<(), SelectionError> {
        select_with_group_impl(model, group_index, item_index, true)
    }

    /// `SelectAt(index)`.
    pub fn select_at(
        model: &DependencyObject,
        index: &DependencyObject,
    ) -> Result<(), SelectionError> {
        select_with_path_impl(model, index, true, true)
    }

    /// `Deselect(index)`.
    pub fn deselect(model: &DependencyObject, index: i32) {
        select_impl(model, index, false);
    }

    /// `Deselect(groupIndex, itemIndex)`.
    pub fn deselect_with_group(
        model: &DependencyObject,
        group_index: i32,
        item_index: i32,
    ) -> Result<(), SelectionError> {
        select_with_group_impl(model, group_index, item_index, false)
    }

    /// `DeselectAt(index)`.
    pub fn deselect_at(
        model: &DependencyObject,
        index: &DependencyObject,
    ) -> Result<(), SelectionError> {
        select_with_path_impl(model, index, false, true)
    }

    /// `IsSelected(index)`.
    pub fn is_selected(model: &DependencyObject, index: i32) -> Option<bool> {
        root(model).map_or(Some(false), |root| root.is_selected_with_partial(index))
    }

    /// `IsSelected(groupIndex, itemIndex)`.
    pub fn is_selected_with_group(
        model: &DependencyObject,
        group_index: i32,
        item_index: i32,
    ) -> Option<bool> {
        root(model)
            .and_then(|root| root.get_at(group_index, false).ok().flatten())
            .map_or(Some(false), |child| {
                child.is_selected_with_partial(item_index)
            })
    }

    /// `IsSelectedAt(index)`: a path with a negative index is
    /// [`SelectionError::InvalidArgument`].
    pub fn is_selected_at(
        model: &DependencyObject,
        index: &DependencyObject,
    ) -> Result<Option<bool>, SelectionError> {
        if !IndexPath::is_valid(index) {
            return Err(SelectionError::InvalidArgument);
        }
        let Some(mut node) = root(model) else {
            return Ok(Some(false));
        };
        let indices = IndexPath::indices(index);
        let Some((&last, parents)) = indices.split_last() else {
            return Ok(convert_to_nullable_bool(
                node.evaluate_is_selected_based_on_children_nodes(),
            ));
        };
        for &child_index in parents {
            match node.get_at(child_index, false).ok().flatten() {
                Some(child) => node = child,
                None => return Ok(Some(false)),
            }
        }
        Ok(node.is_selected_with_partial(last))
    }

    /// `SelectRangeFromAnchor(index)`.
    pub fn select_range_from_anchor(model: &DependencyObject, index: i32) {
        select_range_from_anchor_impl(model, index, true);
    }

    /// `SelectRangeFromAnchor(groupIndex, itemIndex)`.
    pub fn select_range_from_anchor_with_group(
        model: &DependencyObject,
        group_index: i32,
        item_index: i32,
    ) -> Result<(), SelectionError> {
        select_range_from_anchor_with_group_impl(model, group_index, item_index, true)
    }

    /// `SelectRangeFromAnchorTo(index)`: no anchor is [`SelectionError::InvalidArgument`].
    pub fn select_range_from_anchor_to(
        model: &DependencyObject,
        index: &DependencyObject,
    ) -> Result<(), SelectionError> {
        let anchor = Self::anchor_index(model).ok_or(SelectionError::InvalidArgument)?;
        select_range_impl(model, &anchor, index, true)
    }

    /// `DeselectRangeFromAnchor(index)`.
    pub fn deselect_range_from_anchor(model: &DependencyObject, index: i32) {
        select_range_from_anchor_impl(model, index, false);
    }

    /// `DeselectRangeFromAnchor(groupIndex, itemIndex)`.
    pub fn deselect_range_from_anchor_with_group(
        model: &DependencyObject,
        group_index: i32,
        item_index: i32,
    ) -> Result<(), SelectionError> {
        select_range_from_anchor_with_group_impl(model, group_index, item_index, false)
    }

    /// `DeselectRangeFromAnchorTo(index)`: no anchor is [`SelectionError::InvalidArgument`].
    pub fn deselect_range_from_anchor_to(
        model: &DependencyObject,
        index: &DependencyObject,
    ) -> Result<(), SelectionError> {
        let anchor = Self::anchor_index(model).ok_or(SelectionError::InvalidArgument)?;
        select_range_impl(model, &anchor, index, false)
    }

    /// `SelectRange(start, end)`.
    pub fn select_range(
        model: &DependencyObject,
        start: &DependencyObject,
        end: &DependencyObject,
    ) -> Result<(), SelectionError> {
        select_range_impl(model, start, end, true)
    }

    /// `DeselectRange(start, end)`.
    pub fn deselect_range(
        model: &DependencyObject,
        start: &DependencyObject,
        end: &DependencyObject,
    ) -> Result<(), SelectionError> {
        select_range_impl(model, start, end, false)
    }

    /// `SelectAll()`: realises and selects every level.
    pub fn select_all(model: &DependencyObject) {
        if let Some(root) = root(model) {
            traverse(&root, true, &mut |info| {
                if info.node.data_count() > 0 {
                    info.node.select_all();
                }
            });
        }
        on_selection_changed(model);
    }

    /// `SelectAllFlat()`: selects every item of a flat source without realising children.
    pub fn select_all_flat(model: &DependencyObject) {
        if let Some(root) = root(model) {
            root.select_all();
        }
        on_selection_changed(model);
    }

    /// `ClearSelection()`.
    pub fn clear_selection(model: &DependencyObject) {
        clear_selection_impl(model, true, true);
    }

    /// The protected `OnPropertyChanged(propertyName)`: raises `PropertyChanged`, for derived
    /// models.
    pub fn on_property_changed(model: &DependencyObject, property_name: &str) {
        raise_property_changed(model, property_name);
    }

    /// Whether the current `SelectionChanged` comes from a source collection change.
    pub fn selection_invalidated_due_to_collection_change(model: &DependencyObject) -> bool {
        with_data(model, |data| {
            data.selection_invalidated_due_to_collection_change
        })
        .unwrap_or(false)
    }

    /// Subscribes to `PropertyChanged`; returns the token for
    /// [`Self::remove_property_changed`].
    pub fn add_property_changed(
        model: &DependencyObject,
        handler: PropertyChangedFn,
        ctx: *mut c_void,
    ) -> u64 {
        with_data(model, |data| {
            let token = data.next_token;
            data.next_token += 1;
            data.property_changed.push((token, handler, ctx));
            token
        })
        .unwrap_or(0)
    }

    /// Unsubscribes a `PropertyChanged` handler.
    pub fn remove_property_changed(model: &DependencyObject, token: u64) {
        with_data(model, |data| {
            data.property_changed.retain(|(t, _, _)| *t != token)
        });
    }

    /// Subscribes to `SelectionChanged` (`EVENT_SELECTIONMODEL_SELECTIONCHANGED`); returns the token for
    /// [`Self::remove_selection_changed`].
    pub fn add_selection_changed(
        model: &DependencyObject,
        handler: SelectionModelEventFn,
        ctx: *mut c_void,
    ) -> u64 {
        with_data(model, |data| {
            let token = data.next_token;
            data.next_token += 1;
            data.selection_changed.push((token, handler, ctx));
            token
        })
        .unwrap_or(0)
    }

    /// Subscribes to `ChildrenRequested` (`EVENT_SELECTIONMODEL_CHILDRENREQUESTED`); returns the token for
    /// [`Self::remove_children_requested`].
    pub fn add_children_requested(
        model: &DependencyObject,
        handler: SelectionModelEventFn,
        ctx: *mut c_void,
    ) -> u64 {
        with_data(model, |data| {
            let token = data.next_token;
            data.next_token += 1;
            data.children_requested.push((token, handler, ctx));
            token
        })
        .unwrap_or(0)
    }

    /// Unsubscribes a `ChildrenRequested` handler.
    pub fn remove_children_requested(model: &DependencyObject, token: u64) {
        with_data(model, |data| {
            data.children_requested.retain(|(t, _, _)| *t != token)
        });
    }

    /// Unsubscribes a `SelectionChanged` handler.
    pub fn remove_selection_changed(model: &DependencyObject, token: u64) {
        with_data(model, |data| {
            data.selection_changed.retain(|(t, _, _)| *t != token)
        });
    }
}

/// `SelectImpl(index, select)`.
fn select_impl(model: &DependencyObject, index: i32, select: bool) {
    let Some(root) = root(model) else {
        return;
    };
    if root.is_selected(index) == select {
        return;
    }
    if SelectionModel::single_select(model) {
        clear_selection_impl(model, true, false);
    }
    if root.select(index, select) {
        let _ = SelectionModel::set_anchor_index_path(model, Some(&IndexPath::create_from(index)));
    }
    on_selection_changed(model);
}

/// `SelectWithGroupImpl(groupIndex, itemIndex, select)`.
fn select_with_group_impl(
    model: &DependencyObject,
    group_index: i32,
    item_index: i32,
    select: bool,
) -> Result<(), SelectionError> {
    let root = root(model).ok_or(SelectionError::InvalidArgument)?;
    if SelectionModel::single_select(model) {
        clear_selection_impl(model, true, false);
    }
    let child = root
        .get_at(group_index, true)?
        .ok_or(SelectionError::OutOfRange)?;
    if child.select(item_index, select) {
        let path = IndexPath::create_from_group_and_item_index(group_index, item_index);
        SelectionModel::set_anchor_index_path(model, Some(&path))?;
    }
    on_selection_changed(model);
    Ok(())
}

/// `SelectWithPathImpl(index, select, raiseSelectionChanged)`.
fn select_with_path_impl(
    model: &DependencyObject,
    index: &DependencyObject,
    select: bool,
    raise_selection_changed: bool,
) -> Result<(), SelectionError> {
    let single_select = SelectionModel::single_select(model);
    let mut new_selection = true;
    if single_select {
        match SelectionModel::selected_index(model) {
            // Selecting the selected path again changes nothing.
            Some(selected) => {
                new_selection = !(select && IndexPath::compare_to(&selected, index) == 0)
            }
            // With nothing selected, only a select is a change.
            None => new_selection = select,
        }
    }
    if !new_selection {
        return Ok(());
    }

    let root = root(model).ok_or(SelectionError::InvalidArgument)?;
    if single_select && select {
        clear_selection_impl(model, true, false);
    }
    let mut selected = false;
    let mut changed_selection = false;
    let result = traverse_index_path(&root, index, true, &mut |node, path, depth, child_index| {
        if depth == IndexPath::get_size(path) - 1 {
            if node.is_selected(child_index) != select {
                changed_selection = true;
            }
            selected = node.select(child_index, select);
        }
    });
    if selected {
        SelectionModel::set_anchor_index_path(model, Some(index))?;
    }
    // The walk can change indices; the next read must rebuild the views.
    invalidate_caches(model);
    if raise_selection_changed && changed_selection {
        on_selection_changed(model);
    }
    result
}

/// `SelectRangeFromAnchorImpl(index, select)`.
fn select_range_from_anchor_impl(model: &DependencyObject, index: i32, select: bool) {
    let anchor_index = SelectionModel::anchor_index(model)
        .and_then(|anchor| IndexPath::get_at(&anchor, 0))
        .unwrap_or(0);
    let selected = root(model)
        .is_some_and(|root| root.select_range(IndexRange::new(anchor_index, index), select));
    if selected {
        on_selection_changed(model);
    }
}

/// `SelectRangeFromAnchorWithGroupImpl(endGroupIndex, endItemIndex, select)`.
fn select_range_from_anchor_with_group_impl(
    model: &DependencyObject,
    end_group_index: i32,
    end_item_index: i32,
    select: bool,
) -> Result<(), SelectionError> {
    let root = root(model).ok_or(SelectionError::InvalidArgument)?;
    let (mut start_group, mut start_item) = SelectionModel::anchor_index(model)
        .map(|anchor| {
            (
                IndexPath::get_at(&anchor, 0).unwrap_or(0),
                IndexPath::get_at(&anchor, 1).unwrap_or(0),
            )
        })
        .unwrap_or((0, 0));
    let (mut end_group, mut end_item) = (end_group_index, end_item_index);
    if start_group > end_group || (start_group == end_group && start_item > end_item) {
        std::mem::swap(&mut start_group, &mut end_group);
        std::mem::swap(&mut start_item, &mut end_item);
    }

    let mut selected = false;
    for group in start_group..=end_group {
        let group_node = root
            .get_at(group, true)?
            .ok_or(SelectionError::OutOfRange)?;
        let start_index = if group == start_group { start_item } else { 0 };
        let end_index = if group == end_group {
            end_item
        } else {
            group_node.data_count() - 1
        };
        selected |= group_node.select_range(IndexRange::new(start_index, end_index), select);
    }
    if selected {
        on_selection_changed(model);
    }
    Ok(())
}

/// `SelectRangeImpl(start, end, select)`.
fn select_range_impl(
    model: &DependencyObject,
    start: &DependencyObject,
    end: &DependencyObject,
    select: bool,
) -> Result<(), SelectionError> {
    let compare = IndexPath::compare_to(end, start);
    let result = if compare == 0 {
        if select {
            SelectionModel::select_at(model, start)
        } else {
            SelectionModel::deselect_at(model, start)
        }
    } else {
        let (start, end) = if compare == -1 {
            (end, start)
        } else {
            (start, end)
        };
        let root = root(model).ok_or(SelectionError::InvalidArgument)?;
        // The tree depth is unknown, so walk to each leaf; select only leaves.
        traverse_range_realize_children(&root, start, end, &mut |info| {
            if info.node.data_count() == 0
                && let Some(parent) = &info.parent_node
                && let Some(last) =
                    IndexPath::get_at(&info.path, IndexPath::get_size(&info.path) - 1)
            {
                parent.select(last, select);
            }
        })
    };
    on_selection_changed(model);
    result
}
