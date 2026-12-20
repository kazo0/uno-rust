//! `Microsoft.UI.Xaml.Controls.ItemsWrapGrid`: the virtualizing wrapping items panel of
//! `GridView` and friends, a configuration of `ModernCollectionBasePanel` with the wrapping
//! layout strategy (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsWrapGrid_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsWrapGrid_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemsWrapGrid
//!
//! Ported in 07-28: the constructor and `Initialize` (`:24-40`), `OnPropertyChanged2`
//! (`:42-166`), `get_LogicalOrientation`/`get_PhysicalOrientation` (`:168-210`),
//! `GetItemsPerPageImpl` (`:212-226`), the special-element overrides (`:228-297`),
//! `SetGroupHeaderStrategy` (`:299-310`) and `OnCollectionChangeProcessed`'s group-cache
//! invalidation (`:312-326`, `LayoutStrategy::invalidate_group_cache` after each collection
//! change since 08-51). `ReevaluateGroupHeaderStrategy` in the Orientation handler lands with
//! grouped generation; the
//! `GroupHeaderPlacement`/`GroupPadding` properties are stored and handed to the panel/strategy
//! until then.
//!
//! The model has no `ModernCollectionBasePanel` type: `ItemsWrapGrid` derives from `Panel`
//! and carries the core's state ([`crate::virtualization::modern_collection_base_panel`]).
//! `Orientation` is the stacking direction: `Vertical` (the default) lays items out
//! top-to-bottom first and wraps into columns (horizontal scrolling), `Horizontal` lays them
//! out left-to-right first and wraps into rows (vertical scrolling). `CacheLength` defaults to
//! `GetModernDoubleValue(0)` = `GetDefaultCacheLength()` = 4; the read-only index properties
//! default to -1, the value WinUI's getters return before the first arrange.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMSWRAPGRID_ARESTICKYGROUPHEADERSENABLED, PROP_ITEMSWRAPGRID_CACHELENGTH,
    PROP_ITEMSWRAPGRID_FIRSTCACHEINDEX, PROP_ITEMSWRAPGRID_FIRSTVISIBLEINDEX,
    PROP_ITEMSWRAPGRID_GROUPHEADERPLACEMENT, PROP_ITEMSWRAPGRID_GROUPPADDING,
    PROP_ITEMSWRAPGRID_ITEMHEIGHT, PROP_ITEMSWRAPGRID_ITEMWIDTH,
    PROP_ITEMSWRAPGRID_LASTCACHEINDEX, PROP_ITEMSWRAPGRID_LASTVISIBLEINDEX,
    PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS, PROP_ITEMSWRAPGRID_ORIENTATION, TYPE_ITEMSWRAPGRID,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::{RectF, SizeF, Thickness};

use crate::panel::{PANEL_VTABLE, panel_default_value, panel_for_each_child};
use crate::ui_element::UIElement;
use crate::virtualization::layout_strategy_base::{GroupHeaderStrategy, Orientation};
use crate::virtualization::modern_collection_base_panel::{
    WINDOWS_DEFAULT_CACHE_LENGTH, create_modern_collection_base_panel,
    drain_modern_collection_base_panel_class_data, mcbp_arrange, mcbp_measure, put_cache_length_base,
    set_bounds_for_element, set_group_header_placement, total_item_count, with_state,
};
use crate::virtualization::modern_collection_base_panel_viewport_management::cache_first_visible_element_before_orientation_change;
use crate::virtualization::modern_collection_base_panel_window_management::{
    process_orientation_change, reset_cache_buffers,
};
use crate::virtualization::wrapping_layout_strategy::WrappingLayoutStrategy;

pub(crate) static ITEMS_WRAP_GRID_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSWRAPGRID),
    base: Some(&PANEL_VTABLE),
    create: Some(create_items_wrap_grid),
    validate_set: Some(items_wrap_grid_validate_set),
    on_property_changed: Some(items_wrap_grid_property_changed),
    default_value: Some(items_wrap_grid_default_value),
    drain_class_data: Some(drain_modern_collection_base_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(items_wrap_grid_measure),
    arrange_override: Some(mcbp_arrange),
    ..ClassVTable::EMPTY
};

/// The index properties in `ModernCollectionBasePanel`'s base order.
const INDEX_PROPERTIES: [u32; 4] = [
    PROP_ITEMSWRAPGRID_FIRSTCACHEINDEX,
    PROP_ITEMSWRAPGRID_FIRSTVISIBLEINDEX,
    PROP_ITEMSWRAPGRID_LASTVISIBLEINDEX,
    PROP_ITEMSWRAPGRID_LASTCACHEINDEX,
];

/// `ItemsWrapGrid()` + `Initialize` (`:24-40`): a wrapping strategy. `Orientation` defaults to
/// `Vertical`, so the default virtualization direction is `Horizontal` (the strategy's default).
fn create_items_wrap_grid(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_wrapping_panel(type_index, false)
}

fn create_wrapping_panel(type_index: TypeIndex, grid_view_default: bool) -> Strong<DependencyObject> {
    let mut wrapping = WrappingLayoutStrategy::new();
    wrapping.grid_view_default = grid_view_default;
    wrapping.set_virtualization_direction(Orientation::Horizontal);
    create_modern_collection_base_panel(
        type_index,
        &ITEMS_WRAP_GRID_VTABLE,
        Box::new(wrapping),
        INDEX_PROPERTIES,
    )
}

/// The built-in GridView in Uno uses WrapPanel (uno@2644c82a6f
/// UI/Xaml/Controls/WrapPanel/WrapPanel.Layout.cs). Once the entire collection is
/// realized, measure its auto-sized items against the available row width. Using the
/// first label as a width constraint here clips wider labels at larger text scales.
/// Explicit ItemsWrapGrid panels and virtualized windows retain the uniform WinUI cells.
fn items_wrap_grid_measure(panel: &DependencyObject, available: SizeF) -> SizeF {
    let uniform = mcbp_measure(panel, available);
    if !ItemsWrapGrid::with_wrapping(panel, |strategy| strategy.auto_grid_rows()).unwrap_or(false) {
        return uniform;
    }
    let count = total_item_count(panel);
    let Some(Some(items)) = with_state(panel, |state| {
        let containers = &state.container_manager;
        if count <= 0 || containers.get_valid_container_count() != count {
            return None;
        }
        (0..count).map(|index| containers.get_container_at_item_index(index)).collect::<Option<Vec<_>>>()
    }) else {
        return uniform;
    };
    let max_columns = match panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS)) {
        Value::I32(n) if n > 0 => n as usize,
        _ => usize::MAX,
    };
    let mut extent = SizeF::default();
    let mut start = 0;
    while start < items.len() {
        let mut end = start;
        let mut width = 0.0;
        let mut height = 0.0_f32;
        while end < items.len() && end - start < max_columns {
            UIElement::measure(&items[end], available);
            let size = UIElement::desired_size(&items[end]);
            if end > start && width + size.width > available.width {
                break;
            }
            width += size.width;
            height = height.max(size.height);
            end += 1;
        }
        let mut x = 0.0;
        for item in &items[start..end] {
            let width = UIElement::desired_size(item).width;
            set_bounds_for_element(panel, item, RectF { x, y: extent.height, width, height });
            x += width;
        }
        extent.width = extent.width.max(width);
        extent.height += height;
        start = end;
    }
    with_state(panel, |state| state.estimated_size = extent);
    extent
}

fn items_wrap_grid_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_ITEMSWRAPGRID_CACHELENGTH => Some(Value::F64(WINDOWS_DEFAULT_CACHE_LENGTH)),
        PROP_ITEMSWRAPGRID_FIRSTCACHEINDEX
        | PROP_ITEMSWRAPGRID_FIRSTVISIBLEINDEX
        | PROP_ITEMSWRAPGRID_LASTVISIBLEINDEX
        | PROP_ITEMSWRAPGRID_LASTCACHEINDEX => Some(Value::I32(-1)),
        _ => panel_default_value(object, property),
    }
}

/// `put_CacheLengthBase` rejects a negative length with `E_INVALIDARG` (`:3742-3758`).
fn items_wrap_grid_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    if property.0 == PROP_ITEMSWRAPGRID_CACHELENGTH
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

fn opposite_orientation(orientation: i64) -> Orientation {
    if orientation == 1 {
        Orientation::Vertical
    } else {
        Orientation::Horizontal
    }
}

/// `OnPropertyChanged2` (`:42-166`).
fn items_wrap_grid_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = PANEL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(panel) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_ITEMSWRAPGRID_ORIENTATION => {
            let orientation = enum_value(&change.new_value);
            if orientation != enum_value(&change.old_value) {
                cache_first_visible_element_before_orientation_change(&panel);
                // IWG orientation is the stacking direction, the opposite of the
                // virtualization direction.
                with_state(&panel, |state| {
                    state
                        .strategy
                        .set_virtualization_direction(opposite_orientation(orientation));
                });
                // ReevaluateGroupHeaderStrategy needs grouping (08-04).
                process_orientation_change(&panel);
            }
        }
        PROP_ITEMSWRAPGRID_GROUPPADDING => {
            let thickness = match &change.new_value {
                Value::Struct(StructValue::Thickness(thickness)) => *thickness,
                _ => Thickness::default(),
            };
            with_state(&panel, |state| state.strategy.set_group_padding(thickness));
            UIElement::invalidate_measure(&panel);
        }
        PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS => {
            let max_rows_or_columns = match change.new_value {
                Value::I32(value) => value,
                _ => -1,
            };
            with_state(&panel, |state| {
                let strategy: &mut dyn std::any::Any = state.strategy.as_any_mut();
                if let Some(wrapping) = strategy.downcast_mut::<WrappingLayoutStrategy>() {
                    wrapping.set_maximum_rows_or_columns(max_rows_or_columns);
                }
            });
            UIElement::invalidate_measure(&panel);
            // Likely to cause a change in wrapping that could bring in many more containers:
            // reset the cache length to avoid a delay.
            reset_cache_buffers(&panel);
        }
        PROP_ITEMSWRAPGRID_ITEMWIDTH => {
            if let Value::F64(item_width) = change.new_value {
                with_state(&panel, |state| {
                    let strategy: &mut dyn std::any::Any = state.strategy.as_any_mut();
                    if let Some(wrapping) = strategy.downcast_mut::<WrappingLayoutStrategy>() {
                        wrapping.set_item_width(item_width);
                    }
                });
            }
            UIElement::invalidate_measure(&panel);
            reset_cache_buffers(&panel);
        }
        PROP_ITEMSWRAPGRID_ITEMHEIGHT => {
            if let Value::F64(item_height) = change.new_value {
                with_state(&panel, |state| {
                    let strategy: &mut dyn std::any::Any = state.strategy.as_any_mut();
                    if let Some(wrapping) = strategy.downcast_mut::<WrappingLayoutStrategy>() {
                        wrapping.set_item_height(item_height);
                    }
                });
            }
            UIElement::invalidate_measure(&panel);
            reset_cache_buffers(&panel);
        }
        PROP_ITEMSWRAPGRID_GROUPHEADERPLACEMENT => {
            set_group_header_placement(&panel, enum_value(&change.new_value));
            UIElement::invalidate_measure(&panel);
        }
        PROP_ITEMSWRAPGRID_CACHELENGTH => {
            if let Value::F64(new_cache_length) = change.new_value {
                put_cache_length_base(&panel, new_cache_length);
            }
        }
        PROP_ITEMSWRAPGRID_ARESTICKYGROUPHEADERSENABLED => {
            let enabled = matches!(change.new_value, Value::Bool(true));
            with_state(&panel, |state| state.are_sticky_group_headers_enabled = enabled);
        }
        _ => {}
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsWrapGrid`.
pub struct ItemsWrapGrid;

impl ItemsWrapGrid {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_WRAP_GRID_VTABLE
    }

    /// Creates an ItemsWrapGrid.
    pub fn create() -> Strong<DependencyObject> {
        create_items_wrap_grid(TypeIndex(TYPE_ITEMSWRAPGRID))
    }

    pub(crate) fn for_grid_view() -> Strong<DependencyObject> {
        create_wrapping_panel(TypeIndex(TYPE_ITEMSWRAPGRID), true)
    }

    /// `SetGroupHeaderStrategy` (`:299-310`): notifies the layout strategy.
    pub fn set_group_header_strategy(panel: &DependencyObject, strategy: GroupHeaderStrategy) {
        with_state(panel, |state| state.strategy.set_group_header_strategy(strategy));
    }

    /// `get_LogicalOrientation` (`:168-188`): the `Orientation` property.
    pub fn logical_orientation(panel: &DependencyObject) -> Orientation {
        Orientation::from_enum(enum_value(&panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_ORIENTATION))))
    }

    /// `get_PhysicalOrientation` (`:190-210`): the opposite of the `Orientation` property.
    pub fn physical_orientation(panel: &DependencyObject) -> Orientation {
        match Self::logical_orientation(panel) {
            Orientation::Vertical => Orientation::Horizontal,
            Orientation::Horizontal => Orientation::Vertical,
        }
    }

    /// `GetItemsPerPageImpl` (`:212-226`).
    pub fn get_items_per_page(panel: &DependencyObject, window: RectF) -> f64 {
        Self::with_wrapping(panel, |strategy| strategy.get_items_per_page(window)).unwrap_or(0.0)
    }

    /// `get_CacheLength` (the stored DP).
    pub fn cache_length(panel: &DependencyObject) -> f64 {
        match panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_CACHELENGTH)) {
            Value::F64(cache_length) => cache_length,
            _ => WINDOWS_DEFAULT_CACHE_LENGTH,
        }
    }

    fn index_property(panel: &DependencyObject, property: u32) -> i32 {
        match panel.get_value(PropertyIndex(property)) {
            Value::I32(value) => value,
            _ => -1,
        }
    }

    /// `FirstVisibleIndex`.
    pub fn first_visible_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSWRAPGRID_FIRSTVISIBLEINDEX)
    }

    /// `LastVisibleIndex`.
    pub fn last_visible_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSWRAPGRID_LASTVISIBLEINDEX)
    }

    /// `FirstCacheIndex`.
    pub fn first_cache_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSWRAPGRID_FIRSTCACHEINDEX)
    }

    /// `LastCacheIndex`.
    pub fn last_cache_index(panel: &DependencyObject) -> i32 {
        Self::index_property(panel, PROP_ITEMSWRAPGRID_LASTCACHEINDEX)
    }

    fn with_wrapping<R>(panel: &DependencyObject, f: impl FnOnce(&WrappingLayoutStrategy) -> R) -> Option<R> {
        with_state(panel, |state| {
            let strategy: &dyn std::any::Any = state.strategy.as_any();
            strategy.downcast_ref::<WrappingLayoutStrategy>().map(f)
        })
        .flatten()
    }
}
