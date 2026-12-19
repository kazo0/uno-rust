//! `Microsoft.UI.Xaml.Controls.NavigationViewItemSeparator`: the separator line between
//! NavigationView menu sections (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemSeparator.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemSeparator.cs
//! Implements: Microsoft.UI.Xaml.Controls.NavigationViewItemSeparator
//!
//! A `NavigationViewItemBase` (`ContentControl`) whose Fluent template holds
//! `NavigationViewItemSeparatorRootGrid` and `SeparatorLine`. `OnApplyTemplate` looks up the
//! root grid and drives `NavigationSeparatorLineStates`: `VerticalLine` in the top pane,
//! `HorizontalLineCompact` when the left pane is closed compact, `HorizontalLine` otherwise
//! (`NavigationViewItemSeparator.cpp:21-62`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, TYPE_GRID, TYPE_NAVIGATIONVIEWITEMSEPARATOR,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::Thickness;

use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::navigation::navigation_view_item_base::{
    NAVIGATION_VIEW_ITEM_BASE_VTABLE, NavigationViewItemBase, NavigationViewItemBaseData,
    POSITION_TOP_FOOTER, POSITION_TOP_PRIMARY, with_base_data, with_base_data_mut,
};
use crate::visual_state_manager::VisualStateManager;

pub(crate) static NAVIGATION_VIEW_ITEM_SEPARATOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEMSEPARATOR),
    base: Some(&NAVIGATION_VIEW_ITEM_BASE_VTABLE),
    create: Some(create_navigation_view_item_separator),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(separator_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(separator_on_apply_template),
    ..ClassVTable::EMPTY
};

fn create_navigation_view_item_separator(type_index: TypeIndex) -> Strong<DependencyObject> {
    let separator = create_control_with(type_index, &NAVIGATION_VIEW_ITEM_SEPARATOR_VTABLE);
    separator.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(NavigationViewItemBaseData::default()));
    });
    separator
}

fn separator_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = NAVIGATION_VIEW_ITEM_BASE_VTABLE.find_property_changed() {
        base(object, change);
    }
}

fn separator_on_apply_template(separator: &Strong<DependencyObject>) {
    let root_grid =
        crate::control::Control::get_template_child(separator, "NavigationViewItemSeparatorRootGrid")
            .filter(|child| {
                uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_GRID), child.type_index())
            })
            .map(|child| child.downgrade());
    with_base_data_mut(separator, |data| {
        data.root_grid = root_grid;
        data.applied_template = true;
    });
    update_separator_visual_state(separator);
    update_separator_indentation(separator);
}

/// `NavigationViewItemSeparator::UpdateVisualState` (:21-34).
pub(crate) fn update_separator_visual_state(separator: &Strong<DependencyObject>) {
    if !with_base_data(separator, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let position = NavigationViewItemBase::position(separator);
    let is_closed_compact = with_base_data(separator, |data| data.is_closed_compact).unwrap_or(false);
    let state = if matches!(position, POSITION_TOP_PRIMARY | POSITION_TOP_FOOTER) {
        "VerticalLine"
    } else if is_closed_compact {
        "HorizontalLineCompact"
    } else {
        "HorizontalLine"
    };
    VisualStateManager::go_to_state(separator, state, false);
}

/// `UpdateItemIndentation` (:64-75): `Margin.Left = Depth * 16`.
pub(crate) fn update_separator_indentation(separator: &Strong<DependencyObject>) {
    let Some(grid) = with_base_data(separator, |data| data.root_grid.as_ref().and_then(Weak::upgrade))
        .flatten()
    else {
        return;
    };
    let left = f64::from(NavigationViewItemBase::depth(separator)) * 16.0;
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

/// Entry points for `Microsoft.UI.Xaml.Controls.NavigationViewItemSeparator`.
pub struct NavigationViewItemSeparator;

impl NavigationViewItemSeparator {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_ITEM_SEPARATOR_VTABLE
    }

    /// Creates an empty separator.
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_view_item_separator(TypeIndex(TYPE_NAVIGATIONVIEWITEMSEPARATOR))
    }
}
