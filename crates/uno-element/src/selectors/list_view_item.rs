//! `Microsoft.UI.Xaml.Controls.ListViewItem` and `ListViewItemTemplateSettings` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewItem_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/ListViewBaseItem.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/ListViewItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.ListViewItem, Microsoft.UI.Xaml.Controls.Primitives.ListViewItemTemplateSettings
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBaseItem.cs
//!
//! `ListViewItem` is a `SelectorItem` whose Fluent default style (`DefaultListViewItemStyle` in
//! the embedded corpus) roots on `ListViewItemPresenter`; its CommonStates/DisabledStates/
//! MultiSelectStates states are driven by `SelectorItem::change_visual_state`. `PrepareState`
//! (ListViewItem_Partial.cpp:38-52) creates `TemplateSettings` (`DragItemsCount`).
//! `OnCreateAutomationPeer` returns a `ListViewItemAutomationPeer`
//! (`list_view_automation_peer.rs`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTROL_ISENABLED, PROP_LISTVIEWITEM_TEMPLATESETTINGS, PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY,
    PROP_UIELEMENT_OPACITY, TYPE_LISTVIEWITEM, TYPE_LISTVIEWITEMPRESENTER, TYPE_LISTVIEWITEMTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};

use crate::content_presenter::ContentPresenter;
use crate::control::Control;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::selectors::list_view_automation_peer;
use crate::selectors::selector_item::{SELECTOR_ITEM_VTABLE, create_selector_item_derived};

pub(crate) static LIST_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWITEMTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

pub(crate) static LIST_VIEW_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWITEM),
    base: Some(&SELECTOR_ITEM_VTABLE),
    create: Some(create_list_view_item),
    validate_set: SELECTOR_ITEM_VTABLE.validate_set,
    on_property_changed: Some(list_view_item_property_changed),
    for_each_child: SELECTOR_ITEM_VTABLE.for_each_child,
    drain_class_data: SELECTOR_ITEM_VTABLE.drain_class_data,
    overrides: SELECTOR_ITEM_VTABLE.overrides,
    on_apply_template: SELECTOR_ITEM_VTABLE.on_apply_template,
    on_create_automation_peer: Some(list_view_automation_peer::on_create_item_automation_peer),
    ..ClassVTable::EMPTY
};

fn list_view_item_property_changed(item: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SELECTOR_ITEM_VTABLE.on_property_changed {
        base(item, change);
    }
    // CListViewBaseItemChrome::GoToChromedState (3289-3310): rounded chrome
    // changes only the existing template child on a DisabledStates transition.
    // An item that starts disabled enters the state before it has a child.
    if change.property.0 == PROP_CONTROL_ISENABLED
        && let Some(presenter) = Control::template_root(item)
        && presenter.type_index() == TypeIndex(TYPE_LISTVIEWITEMPRESENTER)
        && let Some(child) = ContentPresenter::child(&presenter)
    {
        let opacity = if matches!(change.new_value, Value::Bool(false)) {
            match presenter.get_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY)) {
                Value::F64(opacity) => opacity,
                _ => 0.3, // GetDefaultDisabledOpacity(true)
            }
        } else {
            1.0
        };
        let _ = child.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(opacity));
    }
}

fn create_list_view_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_selector_item_derived(type_index, &LIST_VIEW_ITEM_VTABLE);
    // `PrepareState`: `put_TemplateSettings(new ListViewItemTemplateSettings())`.
    let settings = DependencyObject::new(&LIST_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE);
    let _ = item.set_value_internal(
        PropertyIndex(PROP_LISTVIEWITEM_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    item
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListViewItem`; instances are
/// `Strong<DependencyObject>`.
pub struct ListViewItem;

impl ListViewItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_ITEM_VTABLE
    }

    /// Creates an empty `ListViewItem`.
    pub fn create() -> Strong<DependencyObject> {
        create_list_view_item(TypeIndex(TYPE_LISTVIEWITEM))
    }

    /// `ListViewItem.TemplateSettings`.
    pub fn template_settings(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match item.get_value(PropertyIndex(PROP_LISTVIEWITEM_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }
}

/// Entry points for `ListViewItemTemplateSettings`.
pub struct ListViewItemTemplateSettings;

impl ListViewItemTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE
    }
}
