//! `Microsoft.UI.Xaml.Controls.GridViewItem` and `GridViewItemTemplateSettings` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GridViewItem_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/GridView/GridViewItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.GridViewItem, Microsoft.UI.Xaml.Controls.Primitives.GridViewItemTemplateSettings
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_GridView_Items.cs
//!
//! `GridViewItem` is a `SelectorItem` whose Fluent default style (`DefaultGridViewItemStyle` in
//! the embedded corpus) roots on `ListViewItemPresenter`; its visual states are driven by
//! `SelectorItem::change_visual_state`. `PrepareState` (GridViewItem_Partial.cpp:38-52) creates
//! `TemplateSettings` (`DragItemsCount`). `OnCreateAutomationPeer` returns a
//! `GridViewItemAutomationPeer` (`grid_view_automation_peer.rs`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_GRIDVIEWITEM_TEMPLATESETTINGS, TYPE_GRIDVIEWITEM, TYPE_GRIDVIEWITEMTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::selectors::grid_view_automation_peer;
use crate::selectors::selector_item::{SELECTOR_ITEM_VTABLE, create_selector_item_derived};

pub(crate) static GRID_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRIDVIEWITEMTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

pub(crate) static GRID_VIEW_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRIDVIEWITEM),
    base: Some(&SELECTOR_ITEM_VTABLE),
    create: Some(create_grid_view_item),
    validate_set: SELECTOR_ITEM_VTABLE.validate_set,
    on_property_changed: SELECTOR_ITEM_VTABLE.on_property_changed,
    for_each_child: SELECTOR_ITEM_VTABLE.for_each_child,
    drain_class_data: SELECTOR_ITEM_VTABLE.drain_class_data,
    overrides: SELECTOR_ITEM_VTABLE.overrides,
    on_apply_template: SELECTOR_ITEM_VTABLE.on_apply_template,
    on_create_automation_peer: Some(grid_view_automation_peer::on_create_item_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_grid_view_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_selector_item_derived(type_index, &GRID_VIEW_ITEM_VTABLE);
    let settings = DependencyObject::new(&GRID_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE);
    let _ = item.set_value_internal(
        PropertyIndex(PROP_GRIDVIEWITEM_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    item
}

/// Entry points for `Microsoft.UI.Xaml.Controls.GridViewItem`; instances are
/// `Strong<DependencyObject>`.
pub struct GridViewItem;

impl GridViewItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRID_VIEW_ITEM_VTABLE
    }

    /// Creates an empty `GridViewItem`.
    pub fn create() -> Strong<DependencyObject> {
        create_grid_view_item(TypeIndex(TYPE_GRIDVIEWITEM))
    }

    /// `GridViewItem.TemplateSettings`.
    pub fn template_settings(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match item.get_value(PropertyIndex(PROP_GRIDVIEWITEM_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }
}

/// Entry points for `GridViewItemTemplateSettings`.
pub struct GridViewItemTemplateSettings;

impl GridViewItemTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRID_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE
    }
}
