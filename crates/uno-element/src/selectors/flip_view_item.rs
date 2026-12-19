//! `Microsoft.UI.Xaml.Controls.FlipViewItem`: the container of a `FlipView` item (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlipViewItem_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/FlipView/FlipViewItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.FlipViewItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.cs
//!
//! `FlipViewItem` is a `SelectorItem` (focus notifications to the parent selector are the
//! base's) with:
//! - `OnKeyDown` (:128-239): a navigation key (Left/Right/Up/Down/Home/End/PageUp/PageDown)
//!   moves `SelectedIndex` through `Selector::HandleNavigationKey` (Left/Right swap under
//!   right-to-left flow), clamped so it never goes to -1 while items exist, then focuses the
//!   new item with keyboard focus and marks the key handled.
//! - `OnPointerReleased` (:288-321): a press-release on the item keeps pointer focus on the
//!   selected item.
//! - `OnCreateAutomationPeer` (:28-47): `FlipViewItemAutomationPeer`.
//!
//! Not ported: gamepad navigation keys and their orientation no-ops (no gamepad input in the
//! port) and the element sound service.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERRELEASED, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    TYPE_FLIPVIEWITEM,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::keyboard::KeyRoutedEventArgs;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::selectors::flip_view::focus_item;
use crate::selectors::flip_view_automation_peer;
use crate::selectors::selector::{self, parent_selector};
use crate::selectors::selector_item::{SELECTOR_ITEM_VTABLE, create_selector_item_derived};

const VK_PAGE_UP: u32 = 33;
const VK_PAGE_DOWN: u32 = 34;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;

pub(crate) static FLIP_VIEW_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLIPVIEWITEM),
    base: Some(&SELECTOR_ITEM_VTABLE),
    create: Some(create_flip_view_item),
    validate_set: SELECTOR_ITEM_VTABLE.validate_set,
    on_property_changed: SELECTOR_ITEM_VTABLE.on_property_changed,
    for_each_child: SELECTOR_ITEM_VTABLE.for_each_child,
    drain_class_data: SELECTOR_ITEM_VTABLE.drain_class_data,
    overrides: SELECTOR_ITEM_VTABLE.overrides,
    on_apply_template: SELECTOR_ITEM_VTABLE.on_apply_template,
    on_create_automation_peer: Some(flip_view_automation_peer::on_create_item_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_flip_view_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_selector_item_derived(type_index, &FLIP_VIEW_ITEM_VTABLE);
    add_handler_record(
        &item,
        EventIndex(EVENT_UIELEMENT_KEYDOWN),
        on_key_down as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    add_handler_record(
        &item,
        EventIndex(EVENT_UIELEMENT_POINTERRELEASED),
        on_pointer_released as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    item
}

/// `Selector::IsNavigationKey` (Selector_Partial.cpp:4326).
fn is_navigation_key(key: u32) -> bool {
    matches!(key, VK_PAGE_UP | VK_PAGE_DOWN | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN)
}

/// `Selector::HandleNavigationKey(key, scrollViewport = false)` (Selector_Partial.cpp:3667-3790)
/// for the keys `FlipViewItem::OnKeyDown` forwards.
fn navigate(selector: &DependencyObject, key: u32, index: i32, count: i32) -> i32 {
    let right_to_left = matches!(
        selector.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    );
    match key {
        VK_LEFT if right_to_left => index + 1,
        VK_LEFT | VK_UP | VK_PAGE_UP => index - 1,
        VK_RIGHT if right_to_left => index - 1,
        VK_RIGHT | VK_DOWN | VK_PAGE_DOWN => index + 1,
        VK_HOME => 0,
        VK_END => count - 1,
        _ => index,
    }
}

/// `FlipViewItem::OnKeyDown` (:128-239).
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key) else {
        return;
    };
    if !is_navigation_key(key) {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(selector) = parent_selector(&item) else {
        return;
    };
    let count = ItemCollection::size(&ItemsControl::items(&selector)) as i32;
    let old = selector::selected_index(&selector);
    let min = if count > 0 { 0 } else { -1 };
    let new = navigate(&selector, key, old, count).min(count - 1).max(min);
    let _ = selector::set_selected_index(&selector, new);
    focus_item(&selector, new, FocusState::Keyboard);
    args.set_handled(true);
}

/// `FlipViewItem::OnPointerReleased` (:288-321): the pointer press-release keeps pointer focus
/// on the selected item.
extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if let Some(selector) = parent_selector(&item) {
        focus_item(&selector, selector::selected_index(&selector), FocusState::Pointer);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.FlipViewItem`; instances are
/// `Strong<DependencyObject>`.
pub struct FlipViewItem;

impl FlipViewItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLIP_VIEW_ITEM_VTABLE
    }

    /// Creates an empty `FlipViewItem`.
    pub fn create() -> Strong<DependencyObject> {
        create_flip_view_item(TypeIndex(TYPE_FLIPVIEWITEM))
    }
}
