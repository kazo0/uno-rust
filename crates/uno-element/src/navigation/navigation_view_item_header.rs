//! `Microsoft.UI.Xaml.Controls.NavigationViewItemHeader`: the section header of a NavigationView's
//! menu (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemHeader.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemHeader.cs
//! Implements: Microsoft.UI.Xaml.Controls.NavigationViewItemHeader
//!
//! A `NavigationViewItemBase` (`ContentControl`) whose Fluent template holds
//! `NavigationViewItemHeaderRootGrid`, `InnerHeaderGrid` and `HeaderText`. `OnApplyTemplate`
//! looks up the root grid and drives `PaneStates` (`HeaderTextVisible`/`HeaderTextCollapsed`:
//! collapsed when the pane is closed compact and the header is top-level) and
//! `DisplayModeStates` (`LeftMode`/`TopMode`); a depth change indents the root grid
//! (`NavigationViewItemHeader.cpp:19-88`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, TYPE_GRID, TYPE_NAVIGATIONVIEWITEMHEADER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::Thickness;

use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::navigation::navigation_view_item_base::{
    NAVIGATION_VIEW_ITEM_BASE_VTABLE, NavigationViewItemBase, NavigationViewItemBaseData,
    with_base_data, with_base_data_mut,
};
use crate::visual_state_manager::VisualStateManager;

pub(crate) static NAVIGATION_VIEW_ITEM_HEADER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEMHEADER),
    base: Some(&NAVIGATION_VIEW_ITEM_BASE_VTABLE),
    create: Some(create_navigation_view_item_header),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(header_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(header_on_apply_template),
    ..ClassVTable::EMPTY
};

fn create_navigation_view_item_header(type_index: TypeIndex) -> Strong<DependencyObject> {
    let header = create_control_with(type_index, &NAVIGATION_VIEW_ITEM_HEADER_VTABLE);
    header.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(NavigationViewItemBaseData::default()));
    });
    header
}

fn header_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = NAVIGATION_VIEW_ITEM_BASE_VTABLE.find_property_changed() {
        base(object, change);
    }
}

fn header_on_apply_template(header: &Strong<DependencyObject>) {
    let root_grid = crate::control::Control::get_template_child(header, "NavigationViewItemHeaderRootGrid")
        .filter(|child| {
            uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_GRID), child.type_index())
        })
        .map(|child| child.downgrade());
    with_base_data_mut(header, |data| {
        data.root_grid = root_grid;
        data.applied_template = true;
    });
    update_header_visual_state(header);
    update_header_indentation(header);
}

/// `NavigationViewItemHeader::UpdateVisualState` (:57-66).
pub(crate) fn update_header_visual_state(header: &Strong<DependencyObject>) {
    if !with_base_data(header, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let is_closed_compact = with_base_data(header, |data| data.is_closed_compact).unwrap_or(false);
    let is_top_level = NavigationViewItemBase::depth(header) == 0;
    VisualStateManager::go_to_state(
        header,
        if is_closed_compact && is_top_level {
            "HeaderTextCollapsed"
        } else {
            "HeaderTextVisible"
        },
        false,
    );
    if let Some(nav) = NavigationViewItemBase::navigation_view(header) {
        let top = crate::navigation::navigation_view::is_top_navigation_view(&nav);
        VisualStateManager::go_to_state(header, if top { "TopMode" } else { "LeftMode" }, false);
    }
}

/// `UpdateItemIndentation` (:76-87): `Margin.Left = Depth * 16`.
pub(crate) fn update_header_indentation(header: &Strong<DependencyObject>) {
    let Some(grid) = with_base_data(header, |data| data.root_grid.as_ref().and_then(Weak::upgrade)).flatten()
    else {
        return;
    };
    let left = f64::from(NavigationViewItemBase::depth(header)) * 16.0;
    let old = match grid.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(uno_props::StructValue::Thickness(thickness)) => thickness,
        _ => Thickness::default(),
    };
    let _ = grid.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
        Value::Struct(uno_props::StructValue::Thickness(Thickness {
            left,
            top: old.top,
            right: old.right,
            bottom: old.bottom,
        })),
    );
}

/// Entry points for `Microsoft.UI.Xaml.Controls.NavigationViewItemHeader`.
pub struct NavigationViewItemHeader;

impl NavigationViewItemHeader {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_ITEM_HEADER_VTABLE
    }

    /// Creates an empty header.
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_view_item_header(TypeIndex(TYPE_NAVIGATIONVIEWITEMHEADER))
    }
}
