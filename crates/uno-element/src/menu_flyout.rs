//! `Microsoft.UI.Xaml.Controls.MenuFlyout`: the menu flyout's open/close/placement members
//! (TREE-08, CTRL-02, D-09/D-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyout_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/MenuFlyout.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyout.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyout.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.MenuFlyout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout_PropertyPropagation.cs
//!
//! `MenuFlyout` is a `FlyoutBase` subtype: its lifecycle, show modes, light dismiss and
//! placement fallbacks are the base's (`flyout_base.rs`). What it adds here:
//!
//! - `Items` (`PROP_MENUFLYOUT_ITEMS`, a `MenuFlyoutItemBaseCollection`; an `ItemCollection`
//!   of `MenuFlyoutItemBase` objects), created with the flyout. `OnOpening` (`MenuFlyout_Partial.cpp:161-200`) pushes it
//!   into the presenter's `ItemsSource` and updates the presenter's `TemplateSettings`;
//!   `OnClosed` (:202-218) closes the sub-menus, clears the `ItemsSource` and resets the focused
//!   index.
//! - `CreatePresenter` (`MenuFlyout_Partial.cpp:109-130`) builds a `MenuFlyoutPresenter`
//!   (`menu_flyout_presenter.rs`), records the parent flyout on it and applies
//!   `MenuFlyoutPresenterStyle` to its `Style`. The Phase 5 D-09 code-built presenter is gone
//!   (`tracking/deviations/05-20-menu-flyout-presenter.md`).
//! - `ShowAt(target, point)` (`MenuFlyout::ShowAtImpl`, MenuFlyout_Partial.cpp:377-403) creates
//!   `FlyoutShowOptions` with `Position = point` and calls `ShowAtWithOptions`. Because the
//!   flyout is a `MenuFlyout`, `UpdateTargetPosition` ignores the placement property and treats
//!   the point as the presenter's top-left corner (`FlyoutBase_partial.cpp:3247-3283`), still
//!   clamped inside the root bounds (D-10, T-05-54).
//! - `MenuFlyoutPresenterStyle` (`OnPropertyChanged2`, MenuFlyout_Partial.cpp:62-72) is applied
//!   to the presenter's `Style`.
//! - Keyboard accelerators: `CMenuFlyout::EnterImpl` (core MenuFlyout.cpp:65-71,
//!   `KeyboardAcceleratorFlyoutItemEnter` :9-34) dead-enters the items so their accelerators
//!   join the live list, and `OnProcessKeyboardAcceleratorsImpl` (MenuFlyout_Partial.cpp:439-455)
//!   calls `TryInvokeKeyboardAccelerator` on every item in order.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_OPENING,
    PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE, TYPE_MENUFLYOUT,
};
use uno_props::events::{self, EventIndex};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value};
use uno_types::PointF;

use crate::flyout::apply_presenter_style;
use crate::flyout_base::{
    FLYOUT_BASE_VTABLE, create_flyout_base_with, flyout_base_drain_class_data,
};
use crate::flyout_show_options::FlyoutShowOptions;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::menu_flyout_presenter::MenuFlyoutPresenter;

pub(crate) static MENU_FLYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUT),
    base: Some(&FLYOUT_BASE_VTABLE),
    create: Some(create_menu_flyout),
    default_value: Some(menu_flyout_default_value),
    on_property_changed: Some(menu_flyout_property_changed),
    drain_class_data: Some(flyout_base_drain_class_data),
    ..ClassVTable::EMPTY
};

/// The get-only `Items` vector (the XAML content property): reads return the collection the
/// flyout was created with, so `<MenuFlyout><MenuFlyoutItem/></MenuFlyout>` adds to it.
fn menu_flyout_default_value(flyout: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property.0 == uno_meta::tables::PROP_MENUFLYOUT_ITEMS)
        .then(|| crate::flyout_base::menu_items(flyout).map(Value::Object))
        .flatten()
}

fn create_menu_flyout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let flyout = create_flyout_base_with(type_index, &MENU_FLYOUT_VTABLE);
    // `MenuFlyout.Items`: a `MenuFlyoutItemBaseCollection` (not a model type) owned by the flyout.
    crate::flyout_base::set_menu_items(&flyout, Some(ItemCollection::create()));
    // Class handlers run before app handlers added later: `OnOpening` fills the presenter
    // before the `Opening` event is raised, and `OnClosed` clears it before `Closed` is raised.
    events::add_framework_handler_record(
        &flyout,
        EventIndex(EVENT_FLYOUTBASE_OPENING),
        menu_flyout_on_opening,
        std::ptr::null_mut(),
        None,
        false,
    );
    events::add_framework_handler_record(
        &flyout,
        EventIndex(EVENT_FLYOUTBASE_CLOSED),
        menu_flyout_on_closed,
        std::ptr::null_mut(),
        None,
        false,
    );
    flyout
}

/// `MenuFlyout::OnPropertyChanged2` (MenuFlyout_Partial.cpp:62-72): a `MenuFlyoutPresenterStyle`
/// change re-applies the style to an existing presenter.
fn menu_flyout_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = MENU_FLYOUT_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property != PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE) {
        return;
    }
    let Some(flyout) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if let Some(presenter) = crate::flyout_base::presenter(&flyout) {
        apply_presenter_style(&presenter, &change.new_value);
    }
}

/// `CMenuFlyout::KeyboardAcceleratorFlyoutItemEnter` (core MenuFlyout.cpp:9-34): the items of a
/// `MenuFlyoutItemBase` collection a dead enter reaches, in order.
pub(crate) fn keyboard_accelerator_flyout_items(items: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    (0..ItemCollection::size(items))
        .filter_map(|index| match ItemCollection::get_at(items, index) {
            Ok(Value::Object(item)) => Some(item),
            _ => None,
        })
        .collect()
}

/// `MenuFlyout::OnProcessKeyboardAcceleratorsImpl` (MenuFlyout_Partial.cpp:439-455): every item's
/// `TryInvokeKeyboardAccelerator`, in order. As upstream, the loop does not stop at a handled
/// item and each call writes `Handled`.
pub(crate) fn on_process_keyboard_accelerators(
    flyout: &DependencyObject,
    args: &mut crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs,
) {
    let Some(items) = crate::flyout_base::menu_items(flyout) else {
        return;
    };
    for item in keyboard_accelerator_flyout_items(&items) {
        crate::keyboard_accelerator_utility::try_invoke_keyboard_accelerator(&item, args);
    }
}

/// `MenuFlyout::CreatePresenter` (MenuFlyout_Partial.cpp:109-130): a `MenuFlyoutPresenter`
/// holding the flyout's items, with `MenuFlyoutPresenterStyle` on its `Style`.
pub(crate) fn create_presenter(flyout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let presenter = MenuFlyoutPresenter::create();
    MenuFlyoutPresenter::set_parent_flyout(&presenter, Some(flyout));
    let style = flyout.get_value(PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE));
    apply_presenter_style(&presenter, &style);
    presenter
}

/// `MenuFlyout::OnOpening` (MenuFlyout_Partial.cpp:161-200): sets the presenter's `ItemsSource`
/// to the flyout's `Items` collection and updates its `TemplateSettings`.
extern "C" fn menu_flyout_on_opening(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(flyout) = Weak::from_ref(sender).upgrade() else { return };
    let Some(presenter) = crate::flyout_base::presenter(&flyout) else { return };
    MenuFlyoutPresenter::set_parent_flyout(&presenter, Some(&flyout));
    MenuFlyoutPresenter::update_template_settings(&presenter);
    if let Some(items) = crate::flyout_base::menu_items(&flyout) {
        let _ = ItemsControl::set_items_source(&presenter, Value::Object(items));
    }
}

/// `MenuFlyout::OnClosed` (MenuFlyout_Partial.cpp:202-218): closes sub-menus, clears the
/// presenter's `ItemsSource` and resets its focused index.
extern "C" fn menu_flyout_on_closed(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(flyout) = Weak::from_ref(sender).upgrade() else { return };
    close_sub_menu(&flyout);
    if let Some(presenter) = crate::flyout_base::presenter(&flyout) {
        MenuFlyoutPresenter::close_sub_menu(&presenter);
        let _ = ItemsControl::set_items_source(&presenter, Value::Null);
    }
}

/// `MenuFlyout::CloseSubMenu` (MenuFlyout_Partial.cpp:237-249).
pub(crate) fn close_sub_menu(flyout: &Strong<DependencyObject>) {
    if let Some(presenter) = crate::flyout_base::presenter(flyout) {
        MenuFlyoutPresenter::close_sub_menu(&presenter);
    }
}

/// `MenuFlyout::get_InputDeviceTypeUsedToOpen` (MenuFlyout_Partial.h): the input device type
/// recorded when the menu opened (0 = None; no device tracking yet).
pub(crate) fn input_device_type_used_to_open(flyout: &DependencyObject) -> i64 {
    crate::flyout_base::input_device_type_used_to_open(flyout)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyout`.
pub struct MenuFlyout;

impl MenuFlyout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_VTABLE
    }

    /// Creates an empty menu flyout.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout(TypeIndex(TYPE_MENUFLYOUT))
    }

    /// Whether `object` is a `MenuFlyout` (or derived).
    pub fn is_menu_flyout(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_MENUFLYOUT), object.type_index())
    }

    /// `MenuFlyout.Items`: the `MenuFlyoutItemBase` collection.
    pub fn items(flyout: &DependencyObject) -> Strong<DependencyObject> {
        crate::flyout_base::menu_items(flyout)
            .expect("a MenuFlyout is created with its Items collection")
    }

    /// `MenuFlyout.ShowAt(target, point)` (`MenuFlyout::ShowAtImpl`, MenuFlyout_Partial.cpp:
    /// 377-403): shows the flyout at `point` relative to `target` with the base options path.
    /// Non-finite coordinates are rejected before any state change (T-05-54).
    pub fn show_at_point(
        flyout: &Strong<DependencyObject>,
        target: &Strong<DependencyObject>,
        point: PointF,
    ) -> Result<(), PropertyError> {
        let options = FlyoutShowOptions::create();
        FlyoutShowOptions::set_position(&options, Some(point))?;
        crate::flyout_base::show_at_with_options(flyout, Some(target), Some(&options))
    }

    /// `MenuFlyout.MenuFlyoutPresenterStyle`.
    pub fn menu_flyout_presenter_style(flyout: &DependencyObject) -> Value {
        flyout.get_value(PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE))
    }

    /// Sets `MenuFlyout.MenuFlyoutPresenterStyle`.
    pub fn set_menu_flyout_presenter_style(
        flyout: &DependencyObject,
        style: Value,
    ) -> Result<(), PropertyError> {
        flyout.set_value(
            PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE),
            style,
        )
    }

    /// Closes the menu's open sub-menus (`MenuFlyout::CloseSubMenu`).
    pub fn close_sub_menu(flyout: &Strong<DependencyObject>) {
        close_sub_menu(flyout);
    }
}
