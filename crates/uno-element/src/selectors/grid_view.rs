//! `Microsoft.UI.Xaml.Controls.GridView`: the wrapping grid view over `ListViewBase` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GridView_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/GridView/GridView.cs
//! Implements: Microsoft.UI.Xaml.Controls.GridView
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_GridView_Items.cs
//!
//! `GridView` is `ListViewBase` with `GridViewItem` containers and an `ItemsWrapGrid` as its
//! default `ItemsPanel` (WinUI's `GridView` default style sets the same panel; the port has no
//! `GridView` style in the embedded corpus yet, so the default is installed at creation) and a
//! `GridViewAutomationPeer` (`grid_view_automation_peer.rs`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::TYPE_GRIDVIEW;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::items_control::ItemsControl;
use crate::items_panel_template::ItemsPanelTemplate;
use crate::selectors::grid_view_automation_peer;
use crate::selectors::list_view_base::{
    LIST_VIEW_BASE_VTABLE, create_list_view_base_derived, ensure_list_base_default_styles,
};
use crate::virtualization::items_wrap_grid::ItemsWrapGrid;

pub(crate) static GRID_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRIDVIEW),
    base: Some(&LIST_VIEW_BASE_VTABLE),
    create: Some(create_grid_view),
    validate_set: LIST_VIEW_BASE_VTABLE.validate_set,
    on_property_changed: LIST_VIEW_BASE_VTABLE.on_property_changed,
    for_each_child: LIST_VIEW_BASE_VTABLE.for_each_child,
    drain_class_data: LIST_VIEW_BASE_VTABLE.drain_class_data,
    overrides: LIST_VIEW_BASE_VTABLE.overrides,
    on_apply_template: LIST_VIEW_BASE_VTABLE.on_apply_template,
    on_create_automation_peer: Some(grid_view_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn items_wrap_grid_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let panel = ItemsWrapGrid::for_grid_view();
    // The generic.xaml GridView default style's ItemsPanel: `<ItemsWrapGrid
    // Orientation="Horizontal" />` (:9375-9378) — the items wrap into rows.
    let _ = panel.set_value(
        PropertyIndex(uno_meta::tables::PROP_ITEMSWRAPGRID_ORIENTATION),
        Value::Enum(ITEMS_WRAP_GRID_HORIZONTAL),
    );
    panel
}

/// `Orientation.Horizontal` (the metadata raw value).
const ITEMS_WRAP_GRID_HORIZONTAL: i64 = 1;

fn create_grid_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    ensure_list_base_default_styles();
    let control = create_list_view_base_derived(type_index, &GRID_VIEW_VTABLE);
    let panel = ItemsPanelTemplate::create(TemplateFactory::new(items_wrap_grid_recipe));
    let _ = ItemsControl::set_items_panel(&control, Some(&panel));
    control
}

/// Entry points for `Microsoft.UI.Xaml.Controls.GridView`; instances are
/// `Strong<DependencyObject>`.
pub struct GridView;

impl GridView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRID_VIEW_VTABLE
    }

    /// Creates an empty `GridView`.
    pub fn create() -> Strong<DependencyObject> {
        create_grid_view(TypeIndex(TYPE_GRIDVIEW))
    }
}
