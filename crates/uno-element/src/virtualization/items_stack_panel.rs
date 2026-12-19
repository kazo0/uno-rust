//! `Microsoft.UI.Xaml.Controls.ItemsStackPanel`: the virtualizing stacking items panel of
//! `ListView` and friends, a configuration of `ModernCollectionBasePanel` with the stacking
//! layout strategy (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsStackPanel_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsStackPanel_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemsStackPanel
//!
//! Ported in 07-26: the constructor and `Initialize` (`:17-44`), `OnPropertyChanged2`
//! (`:46-116`), the special-element overrides (`:118-202`, answered by the strategy directly),
//! `SetGroupHeaderStrategy` (`:204-216`), `GroupPaddingSizeInVirtualizingDirection`
//! (`:218-230`), `GetAverageHeaderSize`/`GetAverageContainerSize` (`:232-258`) and the
//! logical/physical orientation (`:260-282`). The orientation change does not re-evaluate the
//! group header strategy (grouping, 08-04); the group properties are stored and handed to the
//! panel until then. Since 07-27 it caches the first visible element
//! (`CacheFirstVisibleElementBeforeOrientationChange`) so the panel keeps it in view, and
//! `ItemsUpdatingScrollMode` drives the panel's viewport management.
//!
//! The model has no `ModernCollectionBasePanel` type: `ItemsStackPanel` derives from `Panel`
//! and carries the core's state ([`crate::virtualization::modern_collection_base_panel`]).
//! `CacheLength` defaults to `GetModernDoubleValue(0)` = `GetDefaultCacheLength()` = 4
//! (DependencyProperty.cpp:226-229); the read-only index properties default to -1, the value
//! WinUI's getters return before the first arrange.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED, PROP_ITEMSSTACKPANEL_CACHELENGTH,
    PROP_ITEMSSTACKPANEL_FIRSTCACHEINDEX, PROP_ITEMSSTACKPANEL_FIRSTVISIBLEINDEX,
    PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT, PROP_ITEMSSTACKPANEL_GROUPPADDING,
    PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE, PROP_ITEMSSTACKPANEL_LASTCACHEINDEX,
    PROP_ITEMSSTACKPANEL_LASTVISIBLEINDEX, PROP_ITEMSSTACKPANEL_ORIENTATION, TYPE_ITEMSSTACKPANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::Thickness;

use crate::panel::{PANEL_VTABLE, panel_default_value, panel_for_each_child};
use crate::ui_element::UIElement;
use crate::virtualization::layout_strategy_base::{GroupHeaderStrategy, Orientation};
use crate::virtualization::modern_collection_base_panel::{
    WINDOWS_DEFAULT_CACHE_LENGTH, create_modern_collection_base_panel,
    drain_modern_collection_base_panel_class_data, mcbp_arrange, mcbp_measure, put_cache_length_base,
    set_group_header_placement, with_state,
};
use crate::virtualization::modern_collection_base_panel_viewport_management::cache_first_visible_element_before_orientation_change;
use crate::virtualization::modern_collection_base_panel_window_management::process_orientation_change;
use crate::virtualization::stacking_layout_strategy::StackingLayoutStrategy;

pub(crate) static ITEMS_STACK_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSSTACKPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_items_stack_panel),
    validate_set: Some(items_stack_panel_validate_set),
    on_property_changed: Some(items_stack_panel_property_changed),
    default_value: Some(items_stack_panel_default_value),
    drain_class_data: Some(drain_modern_collection_base_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(mcbp_measure),
    arrange_override: Some(mcbp_arrange),
    ..ClassVTable::EMPTY
};

/// The index properties in `ModernCollectionBasePanel`'s base order.
const INDEX_PROPERTIES: [u32; 4] = [
    PROP_ITEMSSTACKPANEL_FIRSTCACHEINDEX,
    PROP_ITEMSSTACKPANEL_FIRSTVISIBLEINDEX,
    PROP_ITEMSSTACKPANEL_LASTVISIBLEINDEX,
    PROP_ITEMSSTACKPANEL_LASTCACHEINDEX,
];

/// `ItemsStackPanel()` + `Initialize` (`:17-44`): a stacking strategy, vertical by default.
fn create_items_stack_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    let mut stacking = StackingLayoutStrategy::new();
    // Communicate the default orientation.
    stacking.set_virtualization_direction(Orientation::Vertical);
    let panel = create_modern_collection_base_panel(
        type_index,
        &ITEMS_STACK_PANEL_VTABLE,
        Box::new(stacking),
        INDEX_PROPERTIES,
    );
    // `ItemsStackPanel()` (`:17-20`): `m_itemsUpdatingScrollMode = KeepItemsInView`.
    with_state(&panel, |state| {
        state.items_updating_scroll_mode =
            crate::virtualization::modern_collection_base_panel_viewport_management::KEEP_ITEMS_IN_VIEW;
    });
    panel
}

fn items_stack_panel_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_ITEMSSTACKPANEL_CACHELENGTH => Some(Value::F64(WINDOWS_DEFAULT_CACHE_LENGTH)),
        PROP_ITEMSSTACKPANEL_FIRSTCACHEINDEX
        | PROP_ITEMSSTACKPANEL_FIRSTVISIBLEINDEX
        | PROP_ITEMSSTACKPANEL_LASTVISIBLEINDEX
        | PROP_ITEMSSTACKPANEL_LASTCACHEINDEX => Some(Value::I32(-1)),
        _ => panel_default_value(object, property),
    }
}

/// `put_CacheLengthBase` rejects a negative length with `E_INVALIDARG` (`:3747-3750`).
fn items_stack_panel_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    if property.0 == PROP_ITEMSSTACKPANEL_CACHELENGTH
        && let Value::F64(length) = value
        && (*length < 0.0 || length.is_nan())
    {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
}

fn enum_value(value: &Value) -> i64 {
    match value {
        Value::Enum(value) => *value,
        _ => 0,
    }
}

/// `OnPropertyChanged2` (`:46-116`).
fn items_stack_panel_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = PANEL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(panel) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_ITEMSSTACKPANEL_ORIENTATION => {
            let orientation = enum_value(&change.new_value);
            if orientation != enum_value(&change.old_value) {
                cache_first_visible_element_before_orientation_change(&panel);
                with_state(&panel, |state| {
                    state
                        .strategy
                        .set_virtualization_direction(Orientation::from_enum(orientation));
                });
                // Let the base know.
                process_orientation_change(&panel);
            }
        }
        PROP_ITEMSSTACKPANEL_GROUPPADDING => {
            let thickness = match &change.new_value {
                Value::Struct(StructValue::Thickness(thickness)) => *thickness,
                _ => Thickness::default(),
            };
            with_state(&panel, |state| state.strategy.set_group_padding(thickness));
            UIElement::invalidate_measure(&panel);
        }
        PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT => {
            set_group_header_placement(&panel, enum_value(&change.new_value));
            UIElement::invalidate_measure(&panel);
        }
        PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE => {
            let mode = enum_value(&change.new_value);
            with_state(&panel, |state| state.items_updating_scroll_mode = mode);
        }
        PROP_ITEMSSTACKPANEL_CACHELENGTH => {
            if let Value::F64(new_cache_length) = change.new_value {
                put_cache_length_base(&panel, new_cache_length);
            }
        }
        PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED => {
            let enabled = matches!(change.new_value, Value::Bool(true));
            with_state(&panel, |state| state.are_sticky_group_headers_enabled = enabled);
        }
        _ => {}
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsStackPanel`.
pub struct ItemsStackPanel;

impl ItemsStackPanel {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_STACK_PANEL_VTABLE
    }

    /// Creates an ItemsStackPanel.
    pub fn create() -> Strong<DependencyObject> {
        create_items_stack_panel(TypeIndex(TYPE_ITEMSSTACKPANEL))
    }

    /// `SetGroupHeaderStrategy` (`:204-216`): notifies the layout strategy.
    pub fn set_group_header_strategy(panel: &DependencyObject, strategy: GroupHeaderStrategy) {
        with_state(panel, |state| state.strategy.set_group_header_strategy(strategy));
    }

    /// `GroupPaddingSizeInVirtualizingDirection` (`:218-230`).
    pub fn group_padding_size_in_virtualizing_direction(panel: &DependencyObject) -> f64 {
        let thickness = match panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_GROUPPADDING)) {
            Value::Struct(StructValue::Thickness(thickness)) => thickness,
            _ => Thickness::default(),
        };
        // `SizeFromThicknessInVirtualizingDirection` (ModernCollectionBasePanel_Partial.cpp:3707-3724).
        match Self::logical_orientation(panel) {
            Orientation::Horizontal => thickness.left + thickness.right,
            Orientation::Vertical => thickness.top + thickness.bottom,
        }
    }

    /// `get_LogicalOrientation` (`:260-275`): the `Orientation` property.
    pub fn logical_orientation(panel: &DependencyObject) -> Orientation {
        Orientation::from_enum(enum_value(&panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_ORIENTATION))))
    }

    /// `get_PhysicalOrientation` (`:277-282`).
    pub fn physical_orientation(panel: &DependencyObject) -> Orientation {
        Self::logical_orientation(panel)
    }

    /// `get_CacheLength` (the stored DP).
    pub fn cache_length(panel: &DependencyObject) -> f64 {
        match panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_CACHELENGTH)) {
            Value::F64(cache_length) => cache_length,
            _ => WINDOWS_DEFAULT_CACHE_LENGTH,
        }
    }

    /// `get_ItemsUpdatingScrollMode` (the value `m_itemsUpdatingScrollMode` mirrors).
    pub fn items_updating_scroll_mode(panel: &DependencyObject) -> i64 {
        with_state(panel, |state| state.items_updating_scroll_mode).unwrap_or(0)
    }

    fn index_property(panel: &DependencyObject, property: u32) -> i32 {
        match panel.get_value(PropertyIndex(property)) {
            Value::I32(value) => value,
            _ => -1,
        }
    }

    /// `FirstVisibleIndex`.
    pub fn first_visible_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSSTACKPANEL_FIRSTVISIBLEINDEX)
    }

    /// `LastVisibleIndex`.
    pub fn last_visible_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSSTACKPANEL_LASTVISIBLEINDEX)
    }

    /// `FirstCacheIndex`.
    pub fn first_cache_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSSTACKPANEL_FIRSTCACHEINDEX)
    }

    /// `LastCacheIndex`.
    pub fn last_cache_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSSTACKPANEL_LASTCACHEINDEX)
    }

    /// `GetAverageHeaderSize` (`:232-244`).
    pub fn average_header_size(panel: &DependencyObject) -> f32 {
        Self::with_stacking(panel, StackingLayoutStrategy::get_average_header_size).unwrap_or(-1.0)
    }

    /// `GetAverageContainerSize` (`:246-258`).
    pub fn average_container_size(panel: &DependencyObject) -> f32 {
        Self::with_stacking(panel, StackingLayoutStrategy::get_average_container_size).unwrap_or(-1.0)
    }

    fn with_stacking<R>(panel: &DependencyObject, f: fn(&StackingLayoutStrategy) -> R) -> Option<R> {
        with_state(panel, |state| {
            let strategy: &dyn std::any::Any = state.strategy.as_any();
            strategy.downcast_ref::<StackingLayoutStrategy>().map(f)
        })
        .flatten()
    }
}
