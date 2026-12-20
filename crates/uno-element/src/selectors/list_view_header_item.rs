//! `Microsoft.UI.Xaml.Controls.ListViewHeaderItem`: the group header container of a grouped
//! `ListView` (CTRL-02, gap G10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewHeaderItem_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewHeaderItem_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.ListViewHeaderItem
//!
//! A `ListViewBaseHeaderItem` whose only override is `OnCreateAutomationPeer`, returning a
//! `ListViewHeaderItemAutomationPeer`. Its default style is generic.xaml's (:9447-9481),
//! registered by `list_view_base_header_item.rs`.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEWHEADERITEM;
use uno_props::{ClassVTable, DependencyObject};

use crate::selectors::list_view_base_header_item::{
    LIST_VIEW_BASE_HEADER_ITEM_VTABLE, create_header_item_derived, ensure_list_view_header_default_style,
};
use crate::selectors::list_view_header_item_automation_peer;

pub(crate) static LIST_VIEW_HEADER_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWHEADERITEM),
    base: Some(&LIST_VIEW_BASE_HEADER_ITEM_VTABLE),
    create: Some(create_list_view_header_item),
    validate_set: LIST_VIEW_BASE_HEADER_ITEM_VTABLE.validate_set,
    on_property_changed: LIST_VIEW_BASE_HEADER_ITEM_VTABLE.on_property_changed,
    for_each_child: LIST_VIEW_BASE_HEADER_ITEM_VTABLE.for_each_child,
    drain_class_data: LIST_VIEW_BASE_HEADER_ITEM_VTABLE.drain_class_data,
    on_apply_template: LIST_VIEW_BASE_HEADER_ITEM_VTABLE.on_apply_template,
    on_create_automation_peer: Some(list_view_header_item_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_list_view_header_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    ensure_list_view_header_default_style(TypeIndex(TYPE_LISTVIEWHEADERITEM));
    create_header_item_derived(type_index, &LIST_VIEW_HEADER_ITEM_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListViewHeaderItem`; instances are
/// `Strong<DependencyObject>`.
pub struct ListViewHeaderItem;

impl ListViewHeaderItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_HEADER_ITEM_VTABLE
    }

    /// Creates an empty `ListViewHeaderItem`.
    pub fn create() -> Strong<DependencyObject> {
        create_list_view_header_item(TypeIndex(TYPE_LISTVIEWHEADERITEM))
    }
}
