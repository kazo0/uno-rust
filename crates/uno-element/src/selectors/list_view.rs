//! `Microsoft.UI.Xaml.Controls.ListView`: the vertical list view over `ListViewBase` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListView_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/ListView.cs
//! Implements: Microsoft.UI.Xaml.Controls.ListView
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs
//!
//! `ListView` is `ListViewBase` with `ListViewItem` containers and an `ItemsStackPanel` as its
//! default `ItemsPanel` (WinUI's `ListView` default style sets the same panel; the port has no
//! `ListView` style in the embedded corpus yet, so the default is installed at creation) and a
//! `ListViewAutomationPeer` (`list_view_automation_peer.rs`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEW;
use uno_props::{ClassVTable, DependencyObject};

use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::items_control::ItemsControl;
use crate::items_panel_template::ItemsPanelTemplate;
use crate::selectors::list_view_automation_peer;
use crate::selectors::list_view_base::{
    LIST_VIEW_BASE_VTABLE, create_list_view_base_derived, ensure_list_base_default_styles,
};
use crate::virtualization::items_stack_panel::ItemsStackPanel;

pub(crate) static LIST_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEW),
    base: Some(&LIST_VIEW_BASE_VTABLE),
    create: Some(create_list_view),
    validate_set: LIST_VIEW_BASE_VTABLE.validate_set,
    on_property_changed: LIST_VIEW_BASE_VTABLE.on_property_changed,
    for_each_child: LIST_VIEW_BASE_VTABLE.for_each_child,
    drain_class_data: LIST_VIEW_BASE_VTABLE.drain_class_data,
    overrides: LIST_VIEW_BASE_VTABLE.overrides,
    on_apply_template: LIST_VIEW_BASE_VTABLE.on_apply_template,
    on_create_automation_peer: Some(list_view_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn items_stack_panel_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    ItemsStackPanel::create()
}

fn create_list_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    ensure_list_base_default_styles();
    let control = create_list_view_base_derived(type_index, &LIST_VIEW_VTABLE);
    let panel = ItemsPanelTemplate::create(TemplateFactory::new(items_stack_panel_recipe));
    let _ = ItemsControl::set_items_panel(&control, Some(&panel));
    control
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListView`; instances are
/// `Strong<DependencyObject>`.
pub struct ListView;

impl ListView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_VTABLE
    }

    /// Creates an empty `ListView`.
    pub fn create() -> Strong<DependencyObject> {
        create_list_view(TypeIndex(TYPE_LISTVIEW))
    }
}
