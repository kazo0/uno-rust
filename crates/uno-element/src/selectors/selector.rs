//! `Microsoft.UI.Xaml.Controls.Primitives.Selector`: the selection model shared by `ListBox`,
//! `ListViewBase`, `ComboBox` and `FlipView` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Selector_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListBox_Partial.cpp (keyboard)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBase_Partial_Interaction.cpp (keyboard, item focus)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/Selector.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.Selector
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.TransformToVisual.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Automation/Given_AutomationPeerProviderTargets.cs
//!
//! Ported (Selector_Partial.cpp / Selector.cs):
//! - `SelectedIndex` (default -1) and `SelectedItem` (default null) drive one selection:
//!   `OnSelectedIndexChanged` (:547-628) selects just that item, rejects an out-of-range index
//!   while items exist (reverting to the old value), and stores a pending index while the
//!   collection is empty; `OnSelectedItemChanged` (:640-720) maps an item in `Items` to its
//!   index and keeps an item not yet in an empty `ItemsSource` pending (`m_itemPendingSelection`).
//! - `SelectedValue`/`SelectedValuePath` (Selector.cs:222-258): the selected item, or the value at
//!   `SelectedValuePath` (dot-separated property path); setting `SelectedValue` selects the item
//!   whose path value matches.
//! - `IsSynchronizedWithCurrentItem` is stored; `true` is refused (WinUI's `OnIsSynchronized...
//!   Changed`, :766-786) and no `ICollectionView` exists in the port.
//! - `SelectionChanged` raises `SelectionChangedEventArgs` (`AddedItems`/`RemovedItems`) through
//!   the routed event (`InvokeSelectionChanged`, Selector_Partial.cpp:920-1010).
//! - `GetIsSelectionActive` (SelectorFactory::GetIsSelectionActiveImpl, :4053-4066): whether the
//!   selector or a descendant holds focus.
//! - Container sync (`PrepareContainerForItemOverride`, Selector.cs:505-517): a `SelectorItem`
//!   container's `IsSelected` follows the selection; setting a container's `IsSelected` from
//!   outside selects/deselects its item.
//! - Custom values (`SetAllowCustomValues`, :4686): an editable `ComboBox` may hold a
//!   `SelectedItem` that is not in `Items`, with `SelectedIndex` -1.
//! - Multi-selection (`SelectedItems`, selection modes, ranges, keyboard) lives in `ListBox`
//!   (08-07) and `ListViewBase` (08-07); the selection engine and its re-entrancy queue are here.
//!
//! Re-entrancy (T-08-10, ADR 0003): no `RefCell` borrow is held across a callback. A selection
//! request made while `SelectionChanged` is being raised (a handler mutating `SelectedIndex`,
//! `SelectedItem`, `ItemsSource` or `Items`) is queued and applied after the raise completes, so
//! the final selection is consistent and no borrow panics.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_SELECTOR_SELECTIONCHANGED, PROP_ITEMSCONTROL_ITEMSSOURCE, PROP_LISTBOX_SELECTEDITEMS,
    PROP_LISTBOX_SELECTIONMODE, PROP_LISTVIEWBASE_SELECTEDITEMS, PROP_LISTVIEWBASE_SELECTIONMODE,
    PROP_SELECTOR_ISSYNCHRONIZEDWITHCURRENTITEM, PROP_SELECTOR_SELECTEDINDEX,
    PROP_SELECTOR_SELECTEDITEM, PROP_SELECTOR_SELECTEDVALUE, PROP_SELECTOR_SELECTEDVALUEPATH,
    PROP_SELECTORITEM_ISSELECTED, TYPE_LISTBOX, TYPE_LISTVIEWBASE,
    TYPE_LISTVIEWBASEHEADERITEM, TYPE_SELECTOR,
};
use uno_props::events::RoutedEventArgs;
use uno_props::handler_nesting::{self, Raised};
use uno_props::{
    ClassVTable, CollectionChange, DependencyObject, PropertyChange, PropertyError, Value,
};
use uno_types::Rect;

use crate::event_manager::raise_routed_event;
use crate::focus_events::{FocusNavigationDirection, FocusState, GettingFocusEventArgs};
use crate::focus_manager::{focus_state_of, focused_element_for, has_focused_element_in};
use crate::focus_properties;
use crate::host_driver::drop_dead;
use crate::item_collection::ItemCollection;
use crate::items_control::{ITEMS_CONTROL_VTABLE, ItemsControl, ItemsControlOverrides};
use crate::observable_vector::Rounds;
use crate::routed_event::EventIndex;
use crate::routed_event_args::BringIntoViewOptions;
use crate::scrolling::scroll_viewer::{ScrollViewer, scroll_in_direction};
use crate::scrolling::scroll_viewer_focus::{
    VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_PAGE_DOWN, VK_PAGE_UP, VK_RIGHT, VK_UP,
};
use crate::selectors::selector_item::is_selector_item;
use crate::ui_element::UIElement;
use crate::virtualization::modern_collection_base_panel::{self as mcbp, ModernCollectionBasePanel};
use crate::virtualization::modern_collection_base_panel_interaction::{
    KeyNavigationAction, get_target_index_from_navigation_action,
};
use crate::virtualization::modern_collection_base_panel_sticky_headers::tallest_sticky_header;
use crate::virtualization::modern_collection_base_panel_window_management::{
    ScrollIntoViewAlignment, scroll_item_into_view,
};
use crate::virtualization::oriented_virtualizing_panel::OrientedVirtualizingPanel;
use crate::virtualization::virtualizing_panel::VirtualizingPanel;

/// `SelectionMode` for `ListBox` (0 Single, 1 Multiple, 2 Extended) and
/// `ListViewSelectionMode` for `ListViewBase` (0 None, 1 Single, 2 Multiple, 3 Extended),
/// reduced to the four behaviours the selection engine needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionModeKind {
    None,
    Single,
    Multiple,
    Extended,
}

/// `SelectionChangedEventArgs` payload (`Microsoft.UI.Xaml.Controls.SelectionChangedEventArgs`):
/// the items added to and removed from the selection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelectionChangedEventArgs {
    added: Vec<Value>,
    removed: Vec<Value>,
}

impl SelectionChangedEventArgs {
    /// Builds args from the added and removed items.
    pub fn new(added: Vec<Value>, removed: Vec<Value>) -> Self {
        SelectionChangedEventArgs { added, removed }
    }

    /// `SelectionChangedEventArgs.AddedItems`.
    pub fn added_items(&self) -> &[Value] {
        &self.added
    }

    /// `SelectionChangedEventArgs.RemovedItems`.
    pub fn removed_items(&self) -> &[Value] {
        &self.removed
    }
}

/// `ItemClickEventArgs` payload (`Microsoft.UI.Xaml.Controls.ItemClickEventArgs`):
/// `ClickedItem`.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemClickEventArgs {
    clicked_item: Value,
}

impl ItemClickEventArgs {
    /// Builds the args for a clicked item.
    pub fn new(clicked_item: Value) -> Self {
        ItemClickEventArgs { clicked_item }
    }

    /// `ItemClickEventArgs.ClickedItem`.
    pub fn clicked_item(&self) -> Value {
        self.clicked_item.clone()
    }
}

/// A queued selection operation (applied after a raise that is in progress completes).
#[derive(Clone, Debug)]
enum Op {
    SetIndex(i32),
    /// A `SelectedItem` that is not in `Items` (`m_customValuesAllowed`).
    SetCustom(Value),
    Toggle(usize),
    Range { target: usize, clear: bool },
    SelectAll,
    DeselectAll,
    Revalidate,
}

/// Per-selector state, in the thread-local registry keyed by the control's identity.
struct SelectorState {
    link: u64,
    weak: Weak<DependencyObject>,
    /// Selected indices, sorted and deduplicated.
    selected: Vec<usize>,
    /// The selected items' values, parallel to `selected` (used to re-map the selection when
    /// the items collection changes).
    selected_values: Vec<Value>,
    /// The selected value that is not in `Items`; `selected` is empty while it is set.
    custom_value: Option<Value>,
    /// `m_customValuesAllowed`.
    custom_values_allowed: bool,
    /// The `SelectedIndex` before the last change (`OnSelectionChanged`'s `oldSelectedIndex`).
    old_index: i32,
    /// The extended-selection anchor index (`m_pAnchorIndex`), -1 when unset.
    anchor: i32,
    /// The focused item index (`m_iFocusedIndex`), -1 when none.
    focused_index: i32,
    /// The item that Tab goes back to (`m_lastFocusedIndex`); it stays when the focus leaves.
    last_focused_index: i32,
    /// An index set before any item existed (`m_selectedIndexValueSetBeforeItemsAvailable`).
    pending_index: Option<i32>,
    /// An item set before the items existed (`m_itemPendingSelection`).
    pending_selection: Option<Value>,
    /// A `SelectionChanged` raise is in progress; selection requests are queued.
    raising: bool,
    /// An internal property write is in progress; property-change hooks ignore it.
    writing: bool,
    /// The selector is syncing container `IsSelected`; item notifications are ignored.
    applying: bool,
    /// `m_inCollectionChange`: the items are changing, so nothing is scrolled into view.
    in_collection_change: bool,
    /// Requests queued while a raise or apply was in progress.
    queued: VecDeque<Op>,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static SELECTORS: ManuallyDrop<RefCell<Vec<SelectorState>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

/// Drops the selected values of controls that are gone, and says whether there was one.
pub(crate) fn drop_dead_selectors() -> bool {
    SELECTORS.with(|list| drop_dead(list, |entry| &entry.weak))
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn with_state<R>(control: &DependencyObject, f: impl FnOnce(&mut SelectorState) -> R) -> Option<R> {
    drop_dead_selectors();
    SELECTORS.with(|list| {
        let mut list = list.borrow_mut();
        list.iter_mut()
            .find(|entry| entry.weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, control)))
            .map(f)
    })
}

fn register(control: &Strong<DependencyObject>) -> u64 {
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    SELECTORS.with(|list| {
        list.borrow_mut().push(SelectorState {
            link,
            weak: control.downgrade(),
            selected: Vec::new(),
            selected_values: Vec::new(),
            custom_value: None,
            custom_values_allowed: false,
            old_index: -1,
            anchor: -1,
            focused_index: -1,
            last_focused_index: 0,
            pending_index: None,
            pending_selection: None,
            raising: false,
            writing: false,
            applying: false,
            in_collection_change: false,
            queued: VecDeque::new(),
        });
    });
    link
}

pub(crate) static SELECTOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTOR),
    base: Some(&ITEMS_CONTROL_VTABLE),
    create: Some(create_selector),
    validate_set: Some(selector_validate_set),
    on_property_changed: Some(selector_property_changed),
    for_each_child: ITEMS_CONTROL_VTABLE.for_each_child,
    drain_class_data: ITEMS_CONTROL_VTABLE.drain_class_data,
    overrides: Some(&SELECTOR_OVERRIDES),
    on_apply_template: Some(selector_on_apply_template),
    ..ClassVTable::EMPTY
};

static SELECTOR_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    prepare_container_for_item_override: Some(selector_prepare_container),
    ..ItemsControlOverrides::NONE
};

fn create_selector(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_selector_derived(type_index, &SELECTOR_VTABLE)
}

/// Allocates a `Selector` subclass instance with `vtable` and starts its selection state and
/// `Items` change tracking. Shared by `ListBox` and `ListViewBase`.
pub(crate) fn create_selector_derived(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let control = ItemsControl::create_derived(type_index, vtable);
    let link = register(&control);
    let items = ItemsControl::items(&control);
    ItemCollection::add_framework_vector_changed(&items, on_items_changed, link_ctx(link));
    control
}

fn selector_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if let Some(validate) = ITEMS_CONTROL_VTABLE.validate_set {
        validate(object, property, value)?;
    }
    // `IsSynchronizedWithCurrentItem` accepts only false or null (`OnIsSynchronized...Changed`,
    // Selector_Partial.cpp:766-786).
    if property.0 == PROP_SELECTOR_ISSYNCHRONIZEDWITHCURRENTITEM && matches!(value, Value::Bool(true)) {
        return Err(PropertyError::TypeMismatch);
    }
    Ok(())
}

/// `Selector::OnApplyTemplate` (Selector_Partial.cpp:101-140): the selector moves its
/// `ScrollViewer` part itself, so the part leaves the keys to it.
fn selector_on_apply_template(control: &Strong<DependencyObject>) {
    let _ = crate::control::Control::get_template_child(control, "ScrollViewer");
    if let Some(viewer) = scroll_viewer(control) {
        ScrollViewer::set_templated_parent_handles_scrolling(&viewer, true);
    }
}

/// `Selector::PrepareContainerForItemOverride` (Selector.cs:505-517): the base preparation, then
/// the container's `IsSelected` follows the selection.
fn selector_prepare_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    prepare_selector_container(control, container, item);
}

/// The `Selector` part of container preparation, called by `ListBox`/`ListViewBase` after their
/// own `ItemsControl` preparation. The container is not in the control's entries yet while
/// `PrepareContainerForItemOverride` runs, so the selection is matched by the item's value.
pub(crate) fn prepare_selector_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    let selected = with_state(control, |state| {
        state.selected_values.iter().any(|value| value == item)
    })
    .unwrap_or(false);
    with_state(control, |state| state.applying = true);
    set_container_selected(container, selected);
    with_state(control, |state| state.applying = false);
}

/// The `Selector` part of clearing a container: its `IsSelected` goes, the selection of the item
/// that it showed stays.
pub(crate) fn clear_selector_container(control: &DependencyObject, container: &DependencyObject) {
    if is_selector_item(container) {
        with_state(control, |state| state.applying = true);
        set_container_selected(container, false);
        with_state(control, |state| state.applying = false);
    }
}

fn set_container_selected(container: &DependencyObject, selected: bool) {
    if matches!(container.get_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED)), Value::Bool(value) if value == selected) {
        return;
    }
    let _ = container.set_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED), Value::Bool(selected));
}

fn set_container_selected_at(control: &DependencyObject, index: usize, selected: bool) {
    if let Some(container) = ItemsControl::container_from_index(control, index as u32) {
        set_container_selected(&container, selected);
    }
}

/// Whether `object` is a `Selector` (or derived).
pub(crate) fn is_selector(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_SELECTOR), object.type_index())
}

/// The selection mode of `control`, read from `ListBox.SelectionMode` or
/// `ListViewBase.SelectionMode`.
pub(crate) fn selection_mode(control: &DependencyObject) -> SelectionModeKind {
    let type_index = control.type_index();
    if is_assignable_from(TypeIndex(TYPE_LISTBOX), type_index) {
        match control.get_value(PropertyIndex(PROP_LISTBOX_SELECTIONMODE)) {
            Value::Enum(1) => SelectionModeKind::Multiple,
            Value::Enum(2) => SelectionModeKind::Extended,
            _ => SelectionModeKind::Single,
        }
    } else if is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), type_index) {
        match control.get_value(PropertyIndex(PROP_LISTVIEWBASE_SELECTIONMODE)) {
            Value::Enum(0) => SelectionModeKind::None,
            Value::Enum(2) => SelectionModeKind::Multiple,
            Value::Enum(3) => SelectionModeKind::Extended,
            _ => SelectionModeKind::Single,
        }
    } else {
        SelectionModeKind::Single
    }
}

fn single_selection_follows_focus(control: &DependencyObject) -> bool {
    let type_index = control.type_index();
    let property = if is_assignable_from(TypeIndex(TYPE_LISTBOX), type_index) {
        uno_meta::tables::PROP_LISTBOX_SINGLESELECTIONFOLLOWSFOCUS
    } else if is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), type_index) {
        uno_meta::tables::PROP_LISTVIEWBASE_SINGLESELECTIONFOLLOWSFOCUS
    } else {
        return false;
    };
    matches!(control.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// The `SelectedItems` collection of a `ListBox` or `ListViewBase`, when it has one.
fn selected_items_collection(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let property = if is_assignable_from(TypeIndex(TYPE_LISTBOX), control.type_index()) {
        PROP_LISTBOX_SELECTEDITEMS
    } else if is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), control.type_index()) {
        PROP_LISTVIEWBASE_SELECTEDITEMS
    } else {
        return None;
    };
    match control.get_value(PropertyIndex(property)) {
        Value::Object(collection) => Some(collection),
        _ => None,
    }
}

/// The current items of `control`, copied out.
pub fn item_values(control: &DependencyObject) -> Vec<Value> {
    let items = ItemsControl::items(control);
    let count = ItemCollection::size(&items);
    (0..count)
        .filter_map(|index| ItemCollection::get_at(&items, index).ok())
        .collect()
}

fn write_property(control: &DependencyObject, property: u32, value: Value) {
    with_state(control, |state| state.writing = true);
    let _ = control.set_value_internal(PropertyIndex(property), value);
    with_state(control, |state| state.writing = false);
}

fn selected_value_path(control: &DependencyObject) -> String {
    match control.get_value(PropertyIndex(PROP_SELECTOR_SELECTEDVALUEPATH)) {
        Value::Str(path) => path.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn resolve_path(item: &Value, path: &str) -> Option<Value> {
    let mut current = item.clone();
    for segment in path.split('.').filter(|segment| !segment.is_empty()) {
        let source = uno_binding::BindingSource::from_value(&current)?;
        current = source.get(segment).ok()??;
    }
    Some(current)
}

fn update_selected_value(control: &DependencyObject, selected_item: &Value) {
    let path = selected_value_path(control);
    let value = if path.is_empty() {
        selected_item.clone()
    } else if *selected_item == Value::Null {
        Value::Null
    } else {
        resolve_path(selected_item, &path).unwrap_or(Value::Null)
    };
    write_property(control, PROP_SELECTOR_SELECTEDVALUE, value);
}

/// `Selector.GetIsSelectionActive` (`GetIsSelectionActiveImpl`, Selector_Partial.cpp:4053-4066):
/// the selector or one of its descendants holds focus.
pub fn get_is_selection_active(control: &DependencyObject) -> bool {
    focused_element_for(control).is_some_and(|focused| has_focused_element_in(control, &focused))
}

/// The selector's current selection, as sorted indices.
pub fn selected_indices(control: &DependencyObject) -> Vec<usize> {
    with_state(control, |state| state.selected.clone()).unwrap_or_default()
}

/// `Selector.SelectedIndex`.
pub fn selected_index(control: &DependencyObject) -> i32 {
    match control.get_value(PropertyIndex(PROP_SELECTOR_SELECTEDINDEX)) {
        Value::I32(index) => index,
        _ => -1,
    }
}

/// `Selector.SelectedItem`.
pub fn selected_item(control: &DependencyObject) -> Value {
    control.get_value(PropertyIndex(PROP_SELECTOR_SELECTEDITEM))
}

/// `Selector.SelectedValue`.
pub fn selected_value(control: &DependencyObject) -> Value {
    control.get_value(PropertyIndex(PROP_SELECTOR_SELECTEDVALUE))
}

/// Sets `SelectedIndex` through the public property (validation, revert and event flow included).
pub fn set_selected_index(
    control: &DependencyObject,
    index: i32,
) -> Result<(), PropertyError> {
    // An explicit -1 cancels a pending index/item even when `SelectedIndex` already reads -1
    // (`When_Index_Is_Explicitly_Set_To_Negative_After_Out_Of_Range_Value`).
    if index == -1 {
        with_state(control, |state| {
            state.pending_index = None;
            state.pending_selection = None;
        });
    }
    control.set_value(PropertyIndex(PROP_SELECTOR_SELECTEDINDEX), Value::I32(index))
}

/// The `SelectedIndex` before the change that `SelectionChanged` reports.
pub(crate) fn old_selected_index(control: &DependencyObject) -> i32 {
    with_state(control, |state| state.old_index).unwrap_or(-1)
}

/// `Selector::SetAllowCustomValues` (Selector_Partial.cpp:4686): `SelectedItem` may be a value
/// outside `Items`. Only an editable `ComboBox` sets this.
pub(crate) fn set_allow_custom_values(control: &DependencyObject, allow: bool) {
    with_state(control, |state| state.custom_values_allowed = allow);
}

fn custom_values_allowed(control: &DependencyObject) -> bool {
    with_state(control, |state| state.custom_values_allowed).unwrap_or(false)
}

/// Sets `SelectedItem` through the public property.
pub fn set_selected_item(
    control: &DependencyObject,
    item: Value,
) -> Result<(), PropertyError> {
    control.set_value(PropertyIndex(PROP_SELECTOR_SELECTEDITEM), item)
}

/// Sets `SelectedValue` through the public property.
pub fn set_selected_value(
    control: &DependencyObject,
    value: Value,
) -> Result<(), PropertyError> {
    control.set_value(PropertyIndex(PROP_SELECTOR_SELECTEDVALUE), value)
}

/// Sets `SelectedValuePath` through the public property.
pub fn set_selected_value_path(
    control: &DependencyObject,
    path: &str,
) -> Result<(), PropertyError> {
    control.set_value(
        PropertyIndex(PROP_SELECTOR_SELECTEDVALUEPATH),
        Value::Str(path.into()),
    )
}

/// `Selector.SelectedIndex` change (`OnSelectedIndexChanged`, Selector_Partial.cpp:547-628).
fn on_selected_index_changed(control: &Strong<DependencyObject>, change: &PropertyChange) {
    let new_index = match change.new_value {
        Value::I32(index) => index,
        _ => -1,
    };
    let count = item_values(control).len();
    if new_index == -1 {
        // An explicit -1 cancels any pending index/item (`When_Index_Is_Explicitly_Set_To_Negative_After_Out_Of_Range_Value`).
        with_state(control, |state| {
            state.pending_index = None;
            state.pending_selection = None;
        });
        request(control, Op::SetIndex(-1));
    } else if count == 0 {
        // No items yet: store the index and apply it when items arrive (`m_selectedIndexValueSetBeforeItemsAvailable`).
        write_property(control, PROP_SELECTOR_SELECTEDINDEX, Value::I32(-1));
        with_state(control, |state| {
            state.pending_index = Some(new_index);
            state.pending_selection = None;
        });
    } else if new_index < -1 || new_index as usize >= count {
        // Out of range while items exist: undo the change (`E_INVALIDARG` in WinUI; a refused
        // property write in this port).
        write_property(control, PROP_SELECTOR_SELECTEDINDEX, change.old_value.clone());
    } else {
        request(control, Op::SetIndex(new_index));
    }
}

/// `Selector.SelectedItem` change (`OnSelectedItemChanged`, Selector_Partial.cpp:640-720).
fn on_selected_item_changed(control: &Strong<DependencyObject>, change: &PropertyChange) {
    let new_item = change.new_value.clone();
    if new_item == Value::Null {
        request(control, Op::SetIndex(-1));
        return;
    }
    let items = item_values(control);
    if let Some(index) = items.iter().position(|item| *item == new_item) {
        request(control, Op::SetIndex(index as i32));
        return;
    }
    // A custom value is not undone (Selector_Partial.cpp:662-663).
    if custom_values_allowed(control) {
        request(control, Op::SetCustom(new_item));
        return;
    }
    if items.is_empty()
        && control.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE)) == Value::Null
    {
        with_state(control, |state| {
            state.pending_selection = Some(new_item);
            state.pending_index = None;
        });
        write_property(control, PROP_SELECTOR_SELECTEDITEM, Value::Null);
    } else {
        write_property(control, PROP_SELECTOR_SELECTEDITEM, change.old_value.clone());
    }
}

fn selector_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SELECTOR_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(control) = Weak::from_ref(object).upgrade() else {
        return;
    };
    let writing = with_state(object, |state| state.writing).unwrap_or(false);
    if writing {
        return;
    }
    match change.property.0 {
        PROP_SELECTOR_SELECTEDINDEX => on_selected_index_changed(&control, change),
        PROP_SELECTOR_SELECTEDITEM => on_selected_item_changed(&control, change),
        PROP_SELECTOR_SELECTEDVALUEPATH => {
            let item = control.get_value(PropertyIndex(PROP_SELECTOR_SELECTEDITEM));
            update_selected_value(&control, &item);
        }
        PROP_SELECTOR_SELECTEDVALUE => {
            let path = selected_value_path(&control);
            let wanted = change.new_value.clone();
            let found = item_values(&control).iter().position(|item| {
                let value = if path.is_empty() {
                    item.clone()
                } else {
                    resolve_path(item, &path).unwrap_or(Value::Null)
                };
                value == wanted
            });
            if let Some(index) = found {
                request(&control, Op::SetIndex(index as i32));
            }
        }
        // `Selector::OnItemsSourceChanged` unselects everything. An item of the old source that is
        // also in the new one stays selected in this port, but a custom value never does.
        PROP_ITEMSCONTROL_ITEMSSOURCE
            if with_state(object, |state| state.custom_value.is_some()).unwrap_or(false) =>
        {
            request(&control, Op::DeselectAll);
        }
        _ => {}
    }
}

extern "C" fn on_items_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let link = ctx.addr() as u64;
    let Some(control) = SELECTORS.with(|list| {
        list.borrow()
            .iter()
            .find(|state| state.link == link)
            .and_then(|state| state.weak.upgrade())
    }) else {
        return;
    };
    request(&control, Op::Revalidate);
}

fn request(control: &Strong<DependencyObject>, op: Op) {
    let busy = with_state(control, |state| state.raising || state.applying).unwrap_or(false);
    if busy {
        with_state(control, |state| state.queued.push_back(op));
        return;
    }
    let mut rounds = Rounds::default();
    rounds.go_on(1);
    perform(control, op);
    loop {
        let waiting = with_state(control, |state| state.queued.len()).unwrap_or(0);
        if waiting == 0 {
            break;
        }
        if !rounds.go_on(waiting) {
            stop_loop(control);
            break;
        }
        if let Some(op) = with_state(control, |state| state.queued.pop_front()).flatten() {
            perform(control, op);
        }
    }
}

/// Ends a loop of `SelectionChanged` handlers that answer each change with another one. What waits
/// in the queue is dropped, with the check of the selection against the items that may be in it, so
/// that check runs here in any case. The app hears of it when an item is gone; what it selects then
/// is dropped too. The second check hears no code of the app. It writes the properties back from the
/// selection that is shown, because the last write of a handler is in them.
fn stop_loop(control: &Strong<DependencyObject>) {
    let drop_queue = || drop(with_state(control, |state| std::mem::take(&mut state.queued)));
    drop_queue();
    perform(control, Op::Revalidate);
    drop_queue();
    let quiet = handler_nesting::without_app_listeners();
    perform(control, Op::Revalidate);
    drop_queue();
    let event = EventIndex(EVENT_SELECTOR_SELECTIONCHANGED);
    handler_nesting::loop_stopped(Some(control), Raised::Event { ty: control.type_index(), event });
    // Last, because the app hears of the stop now and may select something.
    drop(quiet);
}

fn perform(control: &Strong<DependencyObject>, op: Op) {
    let mode = selection_mode(control);
    match op {
        Op::SetIndex(index) => {
            if mode == SelectionModeKind::None {
                apply_selection(control, Vec::new(), false);
                write_property(control, PROP_SELECTOR_SELECTEDINDEX, Value::I32(-1));
                write_property(control, PROP_SELECTOR_SELECTEDITEM, Value::Null);
                update_selected_value(control, &Value::Null);
                return;
            }
            let selected = if index < 0 { Vec::new() } else { vec![index as usize] };
            with_state(control, |state| state.anchor = index);
            apply_selection(control, selected, true);
        }
        Op::SetCustom(value) => {
            with_state(control, |state| {
                state.anchor = -1;
                state.pending_index = None;
                state.pending_selection = None;
            });
            // The mode can end while the request waits in the queue.
            if custom_values_allowed(control) {
                apply_selection_or_custom(control, Vec::new(), Some(value), true);
            } else {
                apply_selection(control, selected_indices(control), true);
            }
        }
        Op::Toggle(index) => {
            if mode == SelectionModeKind::None || mode == SelectionModeKind::Single {
                return;
            }
            let mut selected = selected_indices(control);
            if let Some(position) = selected.iter().position(|value| *value == index) {
                selected.remove(position);
            } else {
                selected.push(index);
            }
            with_state(control, |state| state.anchor = index as i32);
            apply_selection(control, selected, true);
        }
        Op::Range { target, clear } => {
            if mode != SelectionModeKind::Extended {
                return;
            }
            let anchor = with_state(control, |state| state.anchor).unwrap_or(-1);
            let anchor = if anchor >= 0 {
                anchor as usize
            } else {
                selected_indices(control).first().copied().unwrap_or(target)
            };
            let (low, high) = if anchor <= target {
                (anchor, target)
            } else {
                (target, anchor)
            };
            let mut selected = if clear {
                Vec::new()
            } else {
                selected_indices(control)
            };
            selected.extend(low..=high);
            apply_selection(control, selected, true);
        }
        Op::SelectAll => {
            if mode == SelectionModeKind::None || mode == SelectionModeKind::Single {
                return;
            }
            let selected: Vec<usize> = (0..item_values(control).len()).collect();
            apply_selection(control, selected, true);
        }
        Op::DeselectAll => apply_selection(control, Vec::new(), true),
        Op::Revalidate => revalidate(control),
    }
}

/// Applies the selection after the items collection changed: clamps removed indices, applies a
/// pending index/item now that items exist, and raises `SelectionChanged` for what changed.
fn revalidate(control: &Strong<DependencyObject>) {
    let items = item_values(control);
    let selected_values =
        with_state(control, |state| state.selected_values.clone()).unwrap_or_default();
    let mut selected: Vec<usize> = selected_values
        .iter()
        .filter_map(|value| items.iter().position(|item| item == value))
        .collect();
    let pending_index = with_state(control, |state| state.pending_index).flatten();
    let pending_item = with_state(control, |state| state.pending_selection.clone()).flatten();
    // A pending index/item stays pending until the items make it valid
    // (`When_Index_Is_Out_Of_Range_And_Later_Becomes_Valid`).
    if let Some(index) = pending_index
        && index >= 0
        && (index as usize) < items.len()
    {
        with_state(control, |state| state.pending_index = None);
        selected = vec![index as usize];
    } else if let Some(item) = pending_item
        && let Some(index) = items.iter().position(|value| *value == item)
    {
        with_state(control, |state| state.pending_selection = None);
        selected = vec![index];
    }
    let custom = with_state(control, |state| state.custom_value.clone())
        .flatten()
        .filter(|_| selected.is_empty());
    with_state(control, |state| state.in_collection_change = true);
    apply_selection_or_custom(control, selected, custom, true);
    with_state(control, |state| state.in_collection_change = false);
}

fn apply_selection(control: &Strong<DependencyObject>, new_selected: Vec<usize>, raise: bool) {
    apply_selection_or_custom(control, new_selected, None, raise);
}

/// `Selector::SelectJustThisItemInternal` accepts index -1 with an item when custom values are
/// allowed (Selector_Partial.cpp:2308). `custom` needs an empty `new_selected`.
fn apply_selection_or_custom(
    control: &Strong<DependencyObject>,
    new_selected: Vec<usize>,
    custom: Option<Value>,
    raise: bool,
) {
    let items = item_values(control);
    let mut selected: Vec<usize> = new_selected
        .into_iter()
        .filter(|index| *index < items.len())
        .collect();
    selected.sort_unstable();
    selected.dedup();
    let selected_values: Vec<Value> = selected
        .iter()
        .filter_map(|index| items.get(*index).cloned())
        .collect();
    let (old, old_custom, item_changed) = with_state(control, |state| {
        // An item added before the selected one moves only its index. Equal items count as one.
        let item_changed = state.selected_values.first() != selected_values.first();
        state.selected_values = selected_values;
        state.old_index = state.selected.first().map_or(-1, |index| *index as i32);
        (
            std::mem::replace(&mut state.selected, selected.clone()),
            std::mem::replace(&mut state.custom_value, custom.clone()),
            item_changed,
        )
    })
    .unwrap_or_default();

    let mut removed: Vec<Value> = old
        .iter()
        .filter(|index| !selected.contains(index))
        .filter_map(|index| items.get(*index).cloned())
        .collect();
    let mut added: Vec<Value> = selected
        .iter()
        .filter(|index| !old.contains(index))
        .filter_map(|index| items.get(*index).cloned())
        .collect();
    let custom_changed = old_custom != custom;
    if custom_changed {
        removed.extend(old_custom);
        added.extend(custom.clone());
    }

    let first = selected.first().copied();
    let selected_index = first.map_or(-1, |index| index as i32);
    let selected_item = first
        .map(|index| items[index].clone())
        .or(custom)
        .unwrap_or(Value::Null);
    write_property(control, PROP_SELECTOR_SELECTEDINDEX, Value::I32(selected_index));
    write_property(control, PROP_SELECTOR_SELECTEDITEM, selected_item.clone());
    update_selected_value(control, &selected_item);

    if let Some(collection) = selected_items_collection(control) {
        ItemCollection::clear(&collection);
        for index in &selected {
            if let Some(item) = items.get(*index) {
                ItemCollection::append(&collection, item.clone());
            }
        }
    }

    with_state(control, |state| state.applying = true);
    for index in &old {
        if !selected.contains(index) {
            set_container_selected_at(control, *index, false);
        }
    }
    for index in &selected {
        if !old.contains(index) {
            set_container_selected_at(control, *index, true);
        }
    }
    with_state(control, |state| state.applying = false);

    if item_changed && let Some(index) = first {
        focus_selected_item(control, index as i32);
    }
    if raise && (old != selected || custom_changed) {
        raise_selection_changed(control, added, removed);
    }
}

/// `Selector::OnSelectionChanged` (Selector_Partial.cpp:976-995) and `SetFocusedItem`
/// (:2325-2456) for `ListBox` and `ListViewBase`: Tab goes to the selected item, and while the
/// list has the focus the item is brought into view and the focus moves there, with the state it
/// had. Outside of `Single` mode the focus stays where it is.
fn focus_selected_item(control: &Strong<DependencyObject>, index: i32) {
    if !has_keyboard_selection(control) {
        return;
    }
    let focused = focused_element_for(control).filter(|focused| has_focused_element_in(control, focused));
    if focused.is_some() && selection_mode(control) != SelectionModeKind::Single {
        return;
    }
    with_state(control, |state| state.last_focused_index = index);
    let Some(focused) = focused else {
        return;
    };
    let previous = with_state(control, |state| std::mem::replace(&mut state.focused_index, index));
    if previous != Some(index) {
        // App code in the layout or a handler of the focus change may select: that request waits
        // for this one.
        with_state(control, |state| state.raising = true);
        if let Some(container) = bring_into_view(control, index, false)
            && !has_focused_element_in(&container, &focused)
        {
            UIElement::focus(&container, focus_state_of(&focused));
        }
        with_state(control, |state| state.raising = false);
    }
}

/// Whether `control` is a `ListBox` or a `ListViewBase`, the selectors that use [`handle_key`].
fn has_keyboard_selection(control: &DependencyObject) -> bool {
    [TYPE_LISTBOX, TYPE_LISTVIEWBASE].into_iter().any(|ty| is_assignable_from(TypeIndex(ty), control.type_index()))
}

/// `GettingFocus` of a `ListBox` or a `ListViewBase`: Tab from outside goes to one item.
/// - `ListBox`: the last focused item (`Selector::GetFirstFocusableElementOverride`,
///   Selector_Partial.cpp:3917-3958).
/// - `ListViewBase` with `TabNavigation` `Once`: the selected item when the selection follows the
///   focus (`ListViewBase::OnGettingFocus`, ListViewBase_Partial.cpp:2837-2965), else the last
///   focused item (`GetFocusableElement`, :1078-1137). Its header and footer keep the focus.
pub(crate) extern "C" fn on_getting_focus(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(focus_args) = args.payload_mut::<GettingFocusEventArgs>() else { return };
    if !matches!(focus_args.direction(), FocusNavigationDirection::Next | FocusNavigationDirection::Previous)
        || focus_args.old_focused_element().is_some_and(|old| has_focused_element_in(sender, old))
    {
        return;
    }
    let Some(new_focused) = focus_args.new_focused_element().cloned() else { return };
    let mut index = with_state(sender, |state| state.last_focused_index).unwrap_or(-1);
    if is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), sender.type_index()) {
        if focus_properties::tab_navigation(sender) != focus_properties::KEYBOARD_NAVIGATION_ONCE
            || !is_in_item_or_group_header(sender, &new_focused)
        {
            return;
        }
        let selected = selected_index(sender);
        if selected >= 0
            && selection_mode(sender) == SelectionModeKind::Single
            && single_selection_follows_focus(sender)
        {
            index = selected;
        }
    }
    if index >= 0
        && let Some(control) = Weak::from_ref(sender).upgrade()
        && let Some(container) = bring_into_view(&control, index, false)
        && can_take_focus(&container)
        && !has_focused_element_in(&container, &new_focused)
        && focus_args.try_set_new_focused_element(Some(&container))
    {
        args.set_handled(true);
    }
}

/// Whether `element` is in an item container or a group header of `control`
/// (`ListViewBase::IdentifyParentElement`). A container that waits in the panel to be used again has
/// no index, and the focus search can still find it.
fn is_in_item_or_group_header(control: &DependencyObject, element: &Strong<DependencyObject>) -> bool {
    let mut current = Some(element.clone());
    while let Some(element) = current.filter(|element| !std::ptr::eq(&**element, control)) {
        if ItemsControl::index_from_container(control, &element) >= 0
            || is_selector_item(&element) && parent_selector(&element).is_some_and(|parent| std::ptr::eq(&*parent, control))
            || is_assignable_from(TypeIndex(TYPE_LISTVIEWBASEHEADERITEM), element.type_index())
        {
            return true;
        }
        current = element.parent();
    }
    false
}

fn raise_selection_changed(
    control: &Strong<DependencyObject>,
    added: Vec<Value>,
    removed: Vec<Value>,
) {
    with_state(control, |state| state.raising = true);
    let mut args = RoutedEventArgs::new();
    args.set_payload(SelectionChangedEventArgs::new(added, removed));
    raise_routed_event(
        control,
        EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
        &mut args,
    );
    with_state(control, |state| state.raising = false);
}

/// `Selector::OnSelectorItemIsSelectedChanged` (Selector.cs:104-115): a container's `IsSelected`
/// was changed from outside the selector.
pub(crate) fn on_item_is_selected_changed(item: &Strong<DependencyObject>, selected: bool) {
    let Some(selector) = parent_selector(item) else {
        return;
    };
    if with_state(&selector, |state| state.applying).unwrap_or(false) {
        return;
    }
    let index = ItemsControl::index_from_container(&selector, item);
    if index < 0 {
        return;
    }
    let index = index as usize;
    let mode = selection_mode(&selector);
    if selected {
        match mode {
            SelectionModeKind::None => {
                with_state(&selector, |state| state.applying = true);
                set_container_selected(item, false);
                with_state(&selector, |state| state.applying = false);
            }
            SelectionModeKind::Single => {
                with_state(&selector, |state| state.anchor = index as i32);
                apply_selection(&selector, vec![index], true);
            }
            SelectionModeKind::Multiple | SelectionModeKind::Extended => {
                let mut selected = selected_indices(&selector);
                if !selected.contains(&index) {
                    selected.push(index);
                    apply_selection(&selector, selected, true);
                }
            }
        }
    } else {
        let selected = selected_indices(&selector);
        if selected.contains(&index) {
            apply_selection(
                &selector,
                selected.into_iter().filter(|value| *value != index).collect(),
                true,
            );
        }
    }
}

/// `SelectorItem` focus notification (`Selector::ItemFocused`): tracks the focused index. The
/// focus alone selects only in a single-selection `ListViewBase` that follows the focus and whose
/// `TabNavigation` is not `Once` (`ListViewBase::ItemFocused`,
/// ListViewBase_Partial_Interaction.cpp:164-190); the default styles set `Once`.
pub(crate) fn on_item_focused(item: &Strong<DependencyObject>, focused: bool) {
    let Some(selector) = parent_selector(item) else {
        return;
    };
    let index = ItemsControl::index_from_container(&selector, item);
    if index < 0 {
        return;
    }
    with_state(&selector, |state| {
        if focused {
            state.focused_index = index;
            state.last_focused_index = index;
        } else if state.focused_index == index {
            state.focused_index = -1;
        }
    });
    if focused
        && is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), selector.type_index())
        && focus_properties::tab_navigation(&selector) != focus_properties::KEYBOARD_NAVIGATION_ONCE
        && single_selection_follows_focus(&selector)
        && selection_mode(&selector) == SelectionModeKind::Single
    {
        request(&selector, Op::SetIndex(index));
    }
}

/// The nearest ancestor of `element` that is a `Selector`.
pub(crate) fn parent_selector(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = element.parent();
    while let Some(parent) = current {
        if is_selector(&parent) {
            return Some(parent);
        }
        current = parent.parent();
    }
    None
}

/// `SelectorItem` click (pointer release or right-tap): `OnSelectorItemClicked` (ListBox) /
/// `OnItemClicked` (ListViewBase). `modifiers` are `VirtualKeyModifiers` bits.
pub(crate) fn on_item_clicked(item: &Strong<DependencyObject>, modifiers: u32) {
    let Some(selector) = parent_selector(item) else {
        return;
    };
    let index = ItemsControl::index_from_container(&selector, item);
    if index < 0 {
        return;
    }
    let index = index as usize;
    let mode = selection_mode(&selector);
    let is_list_view_base =
        is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), selector.type_index());
    if is_list_view_base {
        // `ListViewBase.OnItemClicked`: `ItemClick` when enabled, then the selection change.
        if matches!(
            selector.get_value(PropertyIndex(uno_meta::tables::PROP_LISTVIEWBASE_ISITEMCLICKENABLED)),
            Value::Bool(true)
        ) {
            let items = item_values(&selector);
            let clicked = items.get(index).cloned().unwrap_or(Value::Null);
            let mut args = RoutedEventArgs::new();
            args.set_payload(ItemClickEventArgs::new(clicked));
            raise_routed_event(
                &selector,
                EventIndex(uno_meta::tables::EVENT_LISTVIEWBASE_ITEMCLICK),
                &mut args,
            );
        }
    }
    let ctrl = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0;
    let shift = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT != 0;
    match mode {
        SelectionModeKind::None => {}
        SelectionModeKind::Single => {
            if ctrl && !is_list_view_base {
                request(&selector, Op::Toggle(index));
            } else {
                with_state(&selector, |state| state.anchor = index as i32);
                request(&selector, Op::SetIndex(index as i32));
            }
        }
        SelectionModeKind::Multiple => request(&selector, Op::Toggle(index)),
        SelectionModeKind::Extended => {
            if shift && ctrl && is_list_view_base {
                request(&selector, Op::Range { target: index, clear: false });
            } else if shift {
                request(&selector, Op::Range { target: index, clear: true });
            } else if ctrl {
                request(&selector, Op::Toggle(index));
            } else {
                with_state(&selector, |state| state.anchor = index as i32);
                request(&selector, Op::SetIndex(index as i32));
            }
        }
    }
    // `ComboBox::OnItemClicked` (ComboBox.custom.cs:287-291): a click selects and closes the
    // dropdown.
    if crate::dropdowns::combo_box::is_combo_box(&selector) {
        crate::dropdowns::combo_box::on_item_clicked(&selector);
    }
}

/// The selection-mode change hook: switching to a single-selection mode keeps only the current
/// index (`ListBox::OnSelectionModeChanged`, ListBox_Partial.cpp:46-66).
pub(crate) fn on_selection_mode_changed(control: &Strong<DependencyObject>) {
    if selection_mode(control) == SelectionModeKind::Single {
        let index = selected_index(control);
        if index > -1 {
            apply_selection(control, vec![index as usize], true);
        }
    }
    // `ListViewBaseItem::ChangeVisualState` MultiSelectStates follow the selection mode
    // (`When_SelectionMode_And_CheckBox_Change_Refresh_MultiSelect_States`).
    let count = item_values(control).len() as u32;
    let containers: Vec<Strong<DependencyObject>> = (0..count)
        .filter_map(|index| ItemsControl::container_from_index(control, index))
        .collect();
    for container in containers {
        crate::selectors::selector_item::change_visual_state(&container, false);
    }
}

/// The `Orientation` of a stacking items panel, `None` for any other panel.
fn stacking_orientation(control: &DependencyObject) -> Option<i64> {
    use uno_meta::tables as t;
    let panel = ItemsControl::items_panel_root(control)?;
    let property = [
        (t::TYPE_ITEMSSTACKPANEL, t::PROP_ITEMSSTACKPANEL_ORIENTATION),
        (t::TYPE_VIRTUALIZINGSTACKPANEL, t::PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION),
        (t::TYPE_STACKPANEL, t::PROP_STACKPANEL_ORIENTATION),
    ]
    .into_iter()
    .find_map(|(ty, property)| is_assignable_from(TypeIndex(ty), panel.type_index()).then_some(property))?;
    match panel.get_value(PropertyIndex(property)) {
        Value::Enum(orientation) => Some(orientation),
        _ => Some(0),
    }
}

/// The part `ScrollViewer` (`Selector::m_tpScrollViewer`).
fn scroll_viewer(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::find_template_name(control, "ScrollViewer")
        .filter(|part| is_assignable_from(TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER), part.type_index()))
}

/// Whether the items go on horizontally from page to page
/// (`ItemsControl::GetItemsHostOrientations`, the physical orientation).
fn scrolls_horizontally(control: &DependencyObject) -> bool {
    use uno_meta::tables as t;
    if let Some(orientation) = stacking_orientation(control) {
        return orientation == 1;
    }
    // A wrapping panel scrolls across its `Orientation`.
    ItemsControl::items_panel_root(control).is_some_and(|panel| {
        [
            (t::TYPE_ITEMSWRAPGRID, t::PROP_ITEMSWRAPGRID_ORIENTATION),
            (t::TYPE_WRAPGRID, t::PROP_WRAPGRID_ORIENTATION),
            (t::TYPE_VARIABLESIZEDWRAPGRID, t::PROP_VARIABLESIZEDWRAPGRID_ORIENTATION),
        ]
        .into_iter()
        .any(|(ty, property)| {
            is_assignable_from(TypeIndex(ty), panel.type_index())
                && panel.get_value(PropertyIndex(property)) != Value::Enum(1)
        })
    })
}

/// The height that a sticky group header takes from the top of the page.
fn sticky_header_height(control: &DependencyObject) -> f64 {
    ItemsControl::items_panel_root(control).map_or(0.0, |panel| tallest_sticky_header(&panel))
}

/// `Selector::IsOnCurrentPage` (Selector_Partial.cpp:3102-3200): `container` is wholly, or with
/// `partially` at least in part, inside what `viewer` shows of the scrolling axis, below a sticky
/// group header (`m_lastVisibleWindowClippingHeight`, ModernCollectionBasePanel_Partial.cpp:2486).
fn is_on_page(
    control: &DependencyObject,
    viewer: &DependencyObject,
    container: &Strong<DependencyObject>,
    partially: bool,
) -> bool {
    let Some(presenter) = ScrollViewer::presenter(viewer) else {
        return true;
    };
    let position = UIElement::transform_to_visual(container, Some(&presenter));
    let (item, page) = (UIElement::render_size(container), UIElement::render_size(&presenter));
    let (start, length, page) = if scrolls_horizontally(control) {
        (position.offset_x, item.width, page.width)
    } else {
        (position.offset_y, item.height, page.height)
    };
    let (end, top, page) = (start + f64::from(length), sticky_header_height(control), f64::from(page));
    // Layout rounding moves an edge by less than half a pixel.
    if partially { end > top + 0.5 && start < page - 0.5 } else { start > top - 0.5 && end < page + 0.5 }
}

/// Whether a modern `panel` shows the item at `index` in its own container; one that waits to be
/// used again can still have the index.
fn is_connected(panel: &DependencyObject, index: i32) -> bool {
    mcbp::with_state(panel, |state| state.container_manager.is_item_connected(index)) == Some(true)
}

/// Scrolls until the item at `index` of a grouped list has a container: first to where it would be
/// among equal lines, which is exact at both ends, then by halves.
// ponytail: one layout for each step, at most 16; the grouped branches of `DoScrollItemIntoView`
// (ModernCollectionBasePanel_WindowManagement_Partial.cpp:2292-2568) go there at once.
fn search_grouped_item(
    control: &Strong<DependencyObject>,
    viewer: &Strong<DependencyObject>,
    panel: &DependencyObject,
    index: i32,
) {
    let horizontal = scrolls_horizontally(control);
    let end = || {
        if horizontal { ScrollViewer::scrollable_width(viewer) } else { ScrollViewer::scrollable_height(viewer) }
    };
    let last = ItemCollection::size(&ItemsControl::items(control)).max(2) - 1;
    let (mut low, mut high) = (0.0, end());
    let mut offset = high * f64::from(index) / f64::from(last);
    for _ in 0..16 {
        let (x, y) = if horizontal { (Some(offset), None) } else { (None, Some(offset)) };
        let _ = ScrollViewer::change_view_with_animation(viewer, x, y, None, true);
        crate::layout_manager::update_layout_of(control);
        if is_connected(panel, index) {
            return;
        }
        if ModernCollectionBasePanel::first_realized_index(panel) > index {
            high = offset;
        } else {
            low = offset;
            // The extent is an estimate, which each layout corrects.
            high = high.max(end());
        }
        offset = (low + high) / 2.0;
    }
}

/// `Selector::ScrollIntoView` with `ensureContainerRealized` and the `UpdateLayout` after it
/// (Selector_Partial.cpp:1622-1760): realizes the item at `index`, brings it into view, with
/// `leading` to the start of the page, and returns its container. While the items change it
/// returns the container that exists (`CanScrollIntoView`, :1596-1619).
///
/// The layout runs app code: the items can be others after this call.
pub(crate) fn bring_into_view(
    control: &Strong<DependencyObject>,
    index: i32,
    leading: bool,
) -> Option<Strong<DependencyObject>> {
    let container = || ItemsControl::container_from_index(control, index as u32);
    let blocked = with_state(control, |state| state.in_collection_change).unwrap_or(true);
    if let Some(viewer) = scroll_viewer(control).filter(|_| !blocked && index >= 0)
        && let Some(panel) = ItemsControl::items_panel_root(control)
    {
        // An item without a container is placed by an estimated size: the second round corrects it.
        for _ in 0..if leading { 1 } else { 3 } {
            if !leading && container().is_some_and(|container| is_on_page(control, &viewer, &container, false)) {
                break;
            }
            if ModernCollectionBasePanel::is_modern_collection_base_panel(&panel) {
                if let Some(container) = container().filter(|_| !leading && is_connected(&panel, index)) {
                    // Cheaper than a window command, which builds the cache of the panel anew.
                    let (size, above) = (UIElement::render_size(&container), sticky_header_height(control));
                    let options = BringIntoViewOptions {
                        animation_desired: false,
                        target_rect: Some(Rect {
                            x: 0.0,
                            y: -above,
                            width: size.width.into(),
                            height: f64::from(size.height) + above,
                        }),
                        ..Default::default()
                    };
                    let _ = UIElement::start_bring_into_view_with_options(&container, &options);
                } else if ItemsControl::is_grouping(control) {
                    search_grouped_item(control, &viewer, &panel, index);
                } else {
                    let alignment =
                        if leading { ScrollIntoViewAlignment::Leading } else { ScrollIntoViewAlignment::Default };
                    scroll_item_into_view(&panel, index, alignment, 0.0);
                }
            } else if OrientedVirtualizingPanel::is_oriented_virtualizing_panel(&panel) {
                VirtualizingPanel::bring_index_into_view(&panel, index);
            } else {
                // Any other panel realizes everything, and the focus scrolls to the container.
                break;
            }
            crate::layout_manager::update_layout_of(control);
        }
    }
    container()
}

/// `ItemsControl::IsFocusableHelper` (ItemsControl_Partial.cpp:3623): an enabled container that
/// takes the focus itself or through a child.
fn can_take_focus(container: &DependencyObject) -> bool {
    focus_properties::is_enabled(container)
        && (focus_properties::is_focusable(container)
            || focus_properties::can_have_focusable_children(container))
}

/// `Selector::GetFirstItemOnCurrentPage` (Selector_Partial.cpp:2902-2979): from `from` on, the first
/// item that is in view at least in part, and then the last one of those that are wholly in view
/// behind it. `from` when no item is in view. The first one can be in a row of which all items are
/// cut (`ModernCollectionBasePanel::GetLastVisibleContainer` passes over them).
fn end_of_page(
    control: &DependencyObject,
    viewer: &DependencyObject,
    from: i32,
    count: i32,
    forward: bool,
) -> i32 {
    let step = if forward { 1 } else { -1 };
    let on_page = |index: i32, partially| {
        (0..count).contains(&index)
            && ItemsControl::container_from_index(control, index as u32)
                .is_some_and(|container| is_on_page(control, viewer, &container, partially))
    };
    let mut index = from;
    while !on_page(index, true) {
        index += step;
        if !(0..count).contains(&index) {
            return from;
        }
    }
    let mut next = index + step;
    while on_page(next, true) {
        if on_page(next, false) {
            index = next;
        } else if on_page(index, false) {
            break;
        }
        next += step;
    }
    index
}

/// The item that a page key moves to from `from`, `None` when there is none
/// (`Selector::NavigateByPage`, Selector_Partial.cpp:2982-3095;
/// `ModernCollectionBasePanel::GetTargetIndexFromNavigationActionByPage`,
/// ModernCollectionBasePanel_Interaction_Partial.cpp:222-342): the last item in view, or from there
/// the last one of the next page, at least one item on. A `ListViewBase` goes on from an item that
/// cannot take the focus. A modern panel scrolls back afterwards: only the target decides how far
/// the list scrolls.
pub(crate) fn page_target(control: &Strong<DependencyObject>, from: i32, count: i32, forward: bool) -> Option<i32> {
    let viewer = scroll_viewer(control)?;
    let (step, end) = if forward { (1, count - 1) } else { (-1, 0) };
    let key = if forward { VK_PAGE_DOWN } else { VK_PAGE_UP };
    let horizontal = scrolls_horizontally(control);
    let is_list_view_base = is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), control.type_index());
    let scrolls_back = !ItemsControl::is_grouping(control)
        && ItemsControl::items_panel_root(control)
            .is_some_and(|panel| ModernCollectionBasePanel::is_modern_collection_base_panel(&panel));
    let offset = || {
        if horizontal { ScrollViewer::horizontal_offset(&viewer) } else { ScrollViewer::vertical_offset(&viewer) }
    };
    let old_offset = offset();
    let mut target = None;
    // Code can have removed the items from there on.
    let mut index = from.clamp(0, count - 1);
    // Each round moves on by at least one item.
    while target.is_none() && index != end {
        let source = index;
        let shown = ItemsControl::container_from_index(control, source as u32)
            .is_some_and(|container| is_on_page(control, &viewer, &container, true));
        if !shown {
            bring_into_view(control, source, scrolls_back);
        }
        if shown || !scrolls_back {
            index = end_of_page(control, &viewer, source, count, forward);
        }
        if index == source {
            scroll_in_direction(&viewer, key, horizontal);
            crate::layout_manager::update_layout_of(control);
            index = end_of_page(control, &viewer, source, count, forward);
        }
        if index == source {
            index += step;
        }
        if !is_list_view_base || bring_into_view(control, index, false).is_none_or(|item| can_take_focus(&item)) {
            target = Some(index);
        }
    }
    if scrolls_back && offset() != old_offset {
        let (x, y) = if horizontal { (Some(old_offset), None) } else { (None, Some(old_offset)) };
        let _ = ScrollViewer::change_view_with_animation(&viewer, x, y, None, true);
        crate::layout_manager::update_layout_of(control);
    }
    target
}

/// Brings the line that follows `from` into view when it has no containers. The layout strategy of
/// WinUI computes the target of an arrow key, the port looks for it among the containers
/// (`get_target_index_from_navigation_action`), which end at the edge of the page with
/// `CacheLength` 0.
fn realize_next_line(control: &Strong<DependencyObject>, from: i32, count: i32, step: i32, horizontal: bool) {
    let Some(panel) = ItemsControl::items_panel_root(control)
        .filter(|panel| ModernCollectionBasePanel::is_modern_collection_base_panel(panel))
    else {
        return;
    };
    let line_of = |index: i32| {
        let container = ItemsControl::container_from_index(control, index as u32)?;
        UIElement::layout_slot(&container).map(|slot| if horizontal { slot.x } else { slot.y })
    };
    let mut next = from + step;
    while (0..count).contains(&next) {
        if !is_connected(&panel, next) {
            bring_into_view(control, next, false);
            return;
        }
        if line_of(next) != line_of(from) {
            return;
        }
        next += step;
    }
}

/// The item that an arrow key moves to, or `None` when no item in that direction takes the
/// focus. A stacking panel moves by one item in its own direction only
/// (`Selector::HandleNavigationKey`, Selector_Partial.cpp:3667-3800); any other panel answers for
/// itself (ListViewBase_Partial_Interaction.cpp:1740-1920), except in a grouped list. An item
/// that cannot take the focus is passed over (`SelectItemHelper`, Selector_Partial.cpp:2570-2612);
/// one without a container counts as focusable.
fn arrow_target(control: &Strong<DependencyObject>, from: i32, count: i32, action: KeyNavigationAction) -> Option<i32> {
    let step = match action {
        KeyNavigationAction::Left | KeyNavigationAction::Up => -1,
        _ => 1,
    };
    let horizontal = matches!(action, KeyNavigationAction::Left | KeyNavigationAction::Right);
    let orientation = stacking_orientation(control);
    if orientation.is_some_and(|orientation| (orientation == 1) != horizontal) {
        return None;
    }
    let grouping = ItemsControl::is_grouping(control);
    let ask_panel = orientation.is_none() && !grouping;
    if ask_panel || grouping {
        // The panel answers from the containers around the item, which it has only near the page.
        bring_into_view(control, from, false);
    }
    let mut index = from;
    let along = scrolls_horizontally(control) == horizontal;
    loop {
        if ask_panel && along {
            realize_next_line(control, index, count, step, horizontal);
        }
        let next = if ask_panel && ItemsControl::container_from_index(control, index as u32).is_some() {
            get_target_index_from_navigation_action(control, index, action).0
        } else {
            index + step
        };
        // The panel's nearest item can lie behind the source, in the full row above a last row.
        if (next - index) * step <= 0 || !(0..count).contains(&next) {
            return None;
        }
        index = next;
        if ItemsControl::container_from_index(control, index as u32).is_none_or(|container| can_take_focus(&container)) {
            return Some(index);
        }
    }
}

/// Keyboard handling shared by `ListBox::OnKeyDown` (ListBox_Partial.cpp:248-410) and
/// `ListViewBase::OnKeyDown` (ListViewBase_Partial_Interaction.cpp:1235-1300). A navigation key
/// moves the focus; it also selects in `Extended` mode, and in `Single` mode when
/// `SingleSelectionFollowsFocus` is true, but not with Ctrl. `key` is a `VirtualKey`; `modifiers`
/// are `VirtualKeyModifiers` bits. Returns whether the key was handled: a key that moves nothing
/// scrolls the list and goes on to an outer element (`Selector::HandleNavigationKey`,
/// Selector_Partial.cpp:3667-3800).
pub(crate) fn handle_key(control: &Strong<DependencyObject>, key: u32, modifiers: u32) -> bool {
    const VK_ENTER: u32 = 13;
    const VK_SPACE: u32 = 32;
    const VK_A: u32 = 65;

    let ctrl = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0;
    let shift = modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT != 0;
    let mode = selection_mode(control);
    let scroll = |horizontal| {
        if let Some(viewer) = scroll_viewer(control) {
            scroll_in_direction(&viewer, key, horizontal);
        }
    };
    let is_list_view_base = is_assignable_from(TypeIndex(TYPE_LISTVIEWBASE), control.type_index());
    // From the header or the footer these keys only scroll
    // (ListViewBase_Partial_Interaction.cpp:726-741).
    if is_list_view_base
        && matches!(key, VK_HOME | VK_END | VK_PAGE_UP | VK_PAGE_DOWN)
        && focused_element_for(control).is_some_and(|focused| {
            !std::ptr::eq(&*focused, &**control)
                && has_focused_element_in(control, &focused)
                && !is_in_item_or_group_header(control, &focused)
        })
    {
        scroll(scrolls_horizontally(control));
        return true;
    }
    let count = item_values(control).len();
    if count == 0 {
        return false;
    }
    let focused = with_state(control, |state| state.focused_index).unwrap_or(-1);
    let current = if focused >= 0 {
        focused
    } else {
        selected_indices(control)
            .first()
            .map_or(0, |index| *index as i32)
    };
    let last = count as i32 - 1;

    match key {
        VK_SPACE | VK_ENTER => {
            let index = if focused >= 0 { focused } else { current };
            if index < 0 || index >= count as i32 {
                return false;
            }
            if is_list_view_base {
                let items = item_values(control);
                let clicked = items.get(index as usize).cloned().unwrap_or(Value::Null);
                if matches!(
                    control.get_value(PropertyIndex(
                        uno_meta::tables::PROP_LISTVIEWBASE_ISITEMCLICKENABLED
                    )),
                    Value::Bool(true)
                ) {
                    let mut args = RoutedEventArgs::new();
                    args.set_payload(
                        ItemClickEventArgs::new(clicked),
                    );
                    raise_routed_event(
                        control,
                        EventIndex(uno_meta::tables::EVENT_LISTVIEWBASE_ITEMCLICK),
                        &mut args,
                    );
                }
            }
            match mode {
                SelectionModeKind::None => return false,
                SelectionModeKind::Single => {
                    if ctrl {
                        if is_assignable_from(TypeIndex(TYPE_LISTBOX), control.type_index()) {
                            request(control, Op::Toggle(index as usize));
                        } else {
                            request(control, Op::SetIndex(index));
                        }
                    } else {
                        with_state(control, |state| state.anchor = index);
                        request(control, Op::SetIndex(index));
                    }
                }
                SelectionModeKind::Multiple => {
                    if ctrl || key == VK_SPACE {
                        request(control, Op::Toggle(index as usize));
                    } else {
                        with_state(control, |state| state.anchor = index);
                        request(control, Op::SetIndex(index));
                    }
                }
                SelectionModeKind::Extended => {
                    if ctrl {
                        request(control, Op::Toggle(index as usize));
                    } else if shift {
                        request(control, Op::Range { target: index as usize, clear: true });
                    } else {
                        with_state(control, |state| state.anchor = index);
                        request(control, Op::SetIndex(index));
                    }
                }
            }
            true
        }
        VK_A if ctrl && mode != SelectionModeKind::Single && mode != SelectionModeKind::None => {
            let selected = selected_indices(control);
            if selected.len() == count {
                request(control, Op::DeselectAll);
            } else {
                request(control, Op::SelectAll);
            }
            true
        }
        VK_HOME | VK_END | VK_PAGE_UP | VK_PAGE_DOWN | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN => {
            let arrow = |action| arrow_target(control, current, count as i32, action);
            // A `ListViewBase` passes over an item that cannot take the focus
            // (`QueryPanelForItemNavigation`, ListViewBase_Partial_Interaction.cpp:2470-2602), a
            // `ListBox` does not look (ListBox_Partial.cpp:290-311).
            let focusable = |index: &i32| {
                !is_list_view_base
                    || bring_into_view(control, *index, false).is_none_or(|container| can_take_focus(&container))
            };
            let new_index = match key {
                VK_HOME => (0..=last).find(focusable),
                VK_END => (0..=last).rev().find(focusable),
                VK_PAGE_UP | VK_PAGE_DOWN => page_target(control, current, count as i32, key == VK_PAGE_DOWN),
                VK_LEFT => arrow(KeyNavigationAction::Left),
                VK_UP => arrow(KeyNavigationAction::Up),
                VK_RIGHT => arrow(KeyNavigationAction::Right),
                _ => arrow(KeyNavigationAction::Down),
            };
            let Some(new_index) = new_index.filter(|index| *index != current || focused < 0) else {
                scroll(match key {
                    VK_LEFT | VK_RIGHT => true,
                    VK_UP | VK_DOWN => false,
                    _ => scrolls_horizontally(control),
                });
                return false;
            };
            // Before the selection is requested: the selection moves the focus only to an item that
            // is not the focused one.
            with_state(control, |state| state.focused_index = new_index);
            match mode {
                SelectionModeKind::None => {}
                SelectionModeKind::Single => {
                    if !ctrl && single_selection_follows_focus(control) {
                        with_state(control, |state| state.anchor = new_index);
                        request(control, Op::SetIndex(new_index));
                    }
                }
                SelectionModeKind::Multiple => {}
                SelectionModeKind::Extended => {
                    if shift {
                        request(control, Op::Range {
                            target: new_index as usize,
                            clear: !ctrl,
                        });
                    } else if !ctrl {
                        with_state(control, |state| state.anchor = new_index);
                        request(control, Op::SetIndex(new_index));
                    }
                }
            }
            if let Some(container) = bring_into_view(control, new_index, false) {
                UIElement::focus(&container, FocusState::Keyboard);
            }
            true
        }
        _ => false,
    }
}

/// `ListBox.SelectAll` / `ListViewBase.SelectAll`: selects every item in a multi-select mode.
pub(crate) fn request_select_all(control: &Strong<DependencyObject>) {
    request(control, Op::SelectAll);
}

/// Clears the selection (`ListViewBase.DeselectRange` over every item).
pub(crate) fn request_deselect_all(control: &Strong<DependencyObject>) {
    request(control, Op::DeselectAll);
}

/// Selects just `index` (`MakeSingleSelection`).
pub(crate) fn request_set_index(control: &Strong<DependencyObject>, index: i32) {
    with_state(control, |state| state.anchor = index);
    request(control, Op::SetIndex(index));
}

/// Toggles `index` (`MakeToggleSelection`).
pub(crate) fn request_toggle(control: &Strong<DependencyObject>, index: usize) {
    request(control, Op::Toggle(index));
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.Selector`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Selector;

impl Selector {
    /// The class vtable, for base chaining by `ListBox`, `ListViewBase` and the other selectors.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTOR_VTABLE
    }

    /// Creates a `Selector` instance (abstract in the API model; subclasses use their own vtables).
    pub fn create() -> Strong<DependencyObject> {
        create_selector(TypeIndex(TYPE_SELECTOR))
    }

    /// `Selector.SelectedIndex`.
    pub fn selected_index(control: &DependencyObject) -> i32 {
        selected_index(control)
    }

    /// `Selector.SelectedItem`.
    pub fn selected_item(control: &DependencyObject) -> Value {
        selected_item(control)
    }

    /// `Selector.SelectedValue`.
    pub fn selected_value(control: &DependencyObject) -> Value {
        selected_value(control)
    }

    /// `Selector.SelectedValuePath`.
    pub fn selected_value_path(control: &DependencyObject) -> String {
        selected_value_path(control)
    }

    /// `Selector.GetIsSelectionActive` (the attached getter).
    pub fn get_is_selection_active(control: &DependencyObject) -> bool {
        get_is_selection_active(control)
    }

    /// Sets `SelectedIndex`.
    pub fn set_selected_index(control: &DependencyObject, index: i32) -> Result<(), PropertyError> {
        set_selected_index(control, index)
    }

    /// Sets `SelectedItem`.
    pub fn set_selected_item(control: &DependencyObject, item: Value) -> Result<(), PropertyError> {
        set_selected_item(control, item)
    }

    /// Sets `SelectedValue`.
    pub fn set_selected_value(control: &DependencyObject, value: Value) -> Result<(), PropertyError> {
        set_selected_value(control, value)
    }

    /// Sets `SelectedValuePath`.
    pub fn set_selected_value_path(control: &DependencyObject, path: &str) -> Result<(), PropertyError> {
        set_selected_value_path(control, path)
    }
}
