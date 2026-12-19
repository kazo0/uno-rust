//! `Microsoft.UI.Xaml.Controls.MenuFlyoutSeparator`: the separator between menu items
//! (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/MenuFlyoutSeparator.g.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyoutSeparator.cs
//! Implements: Microsoft.UI.Xaml.Controls.MenuFlyoutSeparator
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//!
//! A `MenuFlyoutItemBase` with no properties of its own: the Fluent implicit style's template is
//! a one-pixel `Rectangle`. It creates no automation peer and is skipped by the presenter's
//! keyboard focus cycle and position-in-set count.

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_MENUFLYOUTSEPARATOR;
use uno_props::{ClassVTable, DependencyObject};

use crate::menu_flyout_item::{
    MENU_FLYOUT_ITEM_BASE_VTABLE, create_item_object, item_base_property_changed, item_for_each_child,
};

pub(crate) static MENU_FLYOUT_SEPARATOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTSEPARATOR),
    base: Some(&MENU_FLYOUT_ITEM_BASE_VTABLE),
    create: Some(create_menu_flyout_separator),
    on_property_changed: Some(item_base_property_changed),
    drain_class_data: MENU_FLYOUT_ITEM_BASE_VTABLE.drain_class_data,
    for_each_child: Some(item_for_each_child),
    ..ClassVTable::EMPTY
};

fn create_menu_flyout_separator(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_item_object(type_index, &MENU_FLYOUT_SEPARATOR_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyoutSeparator`.
pub struct MenuFlyoutSeparator;

impl MenuFlyoutSeparator {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_SEPARATOR_VTABLE
    }

    /// Creates a separator.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout_separator(TypeIndex(TYPE_MENUFLYOUTSEPARATOR))
    }

    /// Whether `object` is a `MenuFlyoutSeparator`.
    pub fn is_menu_flyout_separator(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSEPARATOR), object.type_index())
    }
}
