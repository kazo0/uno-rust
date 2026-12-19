//! `Microsoft.UI.Xaml.Controls.UniformGridLayoutState`: the per-context state of a
//! `UniformGridLayout`: its flow algorithm and the effective item size (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/UniformGridLayoutState.cpp
//!   winui@14364e6c src/controls/dev/Repeater/UniformGridLayoutState.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/UniformGridLayout/UniformGridLayoutState.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.UniformGridLayoutState
//!
//! Every item gets the size of item 0 (measured with the column width or row height it will
//! get), unless `MinItemWidth`/`MinItemHeight` preset a dimension; `ItemsStretch` then spreads
//! the leftover minor-axis pixels over the items of a line (`Fill`), keeping the aspect ratio
//! (`Uniform`). Item 0 is measured from the realised range when realised, else realised once
//! per layout pass and recycled.

use std::cell::Cell;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_UNIFORMGRIDLAYOUTSTATE;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::flow_layout_algorithm::FlowLayoutAlgorithm;
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, VirtualizingLayoutContext,
};
use crate::ui_element::UIElement;

/// `UniformGridLayoutItemsStretch` values.
pub(crate) const ITEMS_STRETCH_NONE: i64 = 0;
pub(crate) const ITEMS_STRETCH_FILL: i64 = 1;
pub(crate) const ITEMS_STRETCH_UNIFORM: i64 = 2;

/// `Orientation.Horizontal`.
const ORIENTATION_HORIZONTAL: i64 = 1;

/// The inputs of `EnsureElementSize`/`SetSize` that come from the layout's properties.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GridSizing {
    pub layout_item_width: f64,
    pub layout_item_height: f64,
    pub stretch: i64,
    pub orientation: i64,
    pub min_row_spacing: f64,
    pub min_column_spacing: f64,
    pub max_items_per_line: u32,
}

/// The fields of `UniformGridLayoutState` (UniformGridLayoutState.h:36-39).
#[derive(Default)]
pub struct UniformGridLayoutStateData {
    flow_algorithm: FlowLayoutAlgorithm,
    is_effective_size_valid: Cell<bool>,
    effective_item_width: Cell<f64>,
    effective_item_height: Cell<f64>,
}

impl UniformGridLayoutStateData {
    /// `FlowAlgorithm`.
    pub fn flow_algorithm(&self) -> &FlowLayoutAlgorithm {
        &self.flow_algorithm
    }

    /// `EffectiveItemWidth`.
    pub fn effective_item_width(&self) -> f64 {
        self.effective_item_width.get()
    }

    /// `EffectiveItemHeight`.
    pub fn effective_item_height(&self) -> f64 {
        self.effective_item_height.get()
    }

    /// `EnsureElementSize` (UniformGridLayoutState.cpp:26-68).
    pub(crate) fn ensure_element_size(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
        sizing: GridSizing,
    ) {
        let mut sizing = sizing;
        if sizing.max_items_per_line == 0 {
            sizing.max_items_per_line = 1;
        }
        if VirtualizingLayoutContext::item_count(context) <= 0 {
            return;
        }
        // When item 0 is realised, always use it to find the size (cheap).
        if let Some(realized_element) = self.flow_algorithm.get_element_if_realized(0) {
            UIElement::measure(&realized_element, calculate_available_size(available_size, sizing));
            self.set_size(UIElement::desired_size(&realized_element), available_size, sizing);
        } else if !self.is_effective_size_valid.get() {
            // Not realised by the flow layout: realise it once per layout pass, since this is
            // expensive and recycling could otherwise cause layout cycles.
            if let Some(first_element) = VirtualizingLayoutContext::get_or_create_element_at_with_options(
                context,
                0,
                ELEMENT_REALIZATION_FORCE_CREATE,
            ) {
                UIElement::measure(&first_element, calculate_available_size(available_size, sizing));
                self.set_size(UIElement::desired_size(&first_element), available_size, sizing);
                VirtualizingLayoutContext::recycle_element(context, &first_element);
            }
        }
        self.is_effective_size_valid.set(true);
    }

    /// `InvalidateElementSize` (UniformGridLayoutState.cpp:70-73).
    pub fn invalidate_element_size(&self) {
        self.is_effective_size_valid.set(false);
    }

    /// `SetSize` (UniformGridLayoutState.cpp:140-196).
    fn set_size(&self, desired_item_size: SizeF, available_size: SizeF, sizing: GridSizing) {
        let max_items_per_line = sizing.max_items_per_line.max(1);
        let mut width = if sizing.layout_item_width.is_nan() {
            desired_item_size.width as f64
        } else {
            sizing.layout_item_width
        };
        let mut height = if sizing.layout_item_height.is_nan() {
            desired_item_size.height as f64
        } else {
            sizing.layout_item_height
        };

        let horizontal = sizing.orientation == ORIENTATION_HORIZONTAL;
        let available_size_minor = if horizontal { available_size.width } else { available_size.height };
        let minor_item_spacing = if horizontal { sizing.min_column_spacing } else { sizing.min_row_spacing };
        let item_size_minor = if horizontal { width } else { height };

        let extra_minor_pixels_for_each_item = if available_size_minor.is_finite() {
            calculate_extra_pixels_in_line(
                max_items_per_line,
                available_size_minor,
                item_size_minor,
                minor_item_spacing,
            )
        } else {
            0.0
        };

        match sizing.stretch {
            ITEMS_STRETCH_FILL => {
                if horizontal {
                    width += extra_minor_pixels_for_each_item;
                } else {
                    height += extra_minor_pixels_for_each_item;
                }
            }
            ITEMS_STRETCH_UNIFORM => {
                let item_size_major = if horizontal { height } else { width };
                let extra_major_pixels_for_each_item =
                    item_size_major * (extra_minor_pixels_for_each_item / item_size_minor);
                if horizontal {
                    width += extra_minor_pixels_for_each_item;
                    height += extra_major_pixels_for_each_item;
                } else {
                    height += extra_minor_pixels_for_each_item;
                    width += extra_major_pixels_for_each_item;
                }
            }
            _ => {}
        }
        self.effective_item_width.set(width);
        self.effective_item_height.set(height);
    }
}

/// `CalculateAvailableSize` (UniformGridLayoutState.cpp:75-114): the size an item will get, so
/// aspect-ratio-keeping elements do not leave gaps.
fn calculate_available_size(available_size: SizeF, sizing: GridSizing) -> SizeF {
    if sizing.orientation == ORIENTATION_HORIZONTAL {
        if !sizing.layout_item_width.is_nan() && available_size.width.is_finite() {
            let mut allowed_column_width = sizing.layout_item_width;
            if sizing.stretch != ITEMS_STRETCH_NONE {
                allowed_column_width += calculate_extra_pixels_in_line(
                    sizing.max_items_per_line,
                    available_size.width,
                    sizing.layout_item_width,
                    sizing.min_column_spacing,
                );
            }
            return SizeF {
                width: allowed_column_width as f32,
                height: available_size.height,
            };
        }
    } else if !sizing.layout_item_height.is_nan() && available_size.height.is_finite() {
        let mut allowed_row_height = sizing.layout_item_height;
        if sizing.stretch != ITEMS_STRETCH_NONE {
            allowed_row_height += calculate_extra_pixels_in_line(
                sizing.max_items_per_line,
                available_size.height,
                sizing.layout_item_height,
                sizing.min_row_spacing,
            );
        }
        return SizeF {
            width: available_size.width,
            height: allowed_row_height as f32,
        };
    }
    available_size
}

/// `CalculateExtraPixelsInLine` (UniformGridLayoutState.cpp:116-138): the leftover minor pixels
/// per item, in whole pixels (integer arithmetic, as WinUI).
fn calculate_extra_pixels_in_line(
    max_items_per_line: u32,
    available_size_minor: f32,
    item_size_minor: f64,
    minor_item_spacing: f64,
) -> f64 {
    let num_items_based_on_size =
        (available_size_minor as f64 / (item_size_minor + minor_item_spacing)).max(1.0) as u32;
    let num_items_per_column = if num_items_based_on_size == 0 {
        max_items_per_line
    } else {
        max_items_per_line.min(num_items_based_on_size)
    };
    let used_space =
        (num_items_per_column as f64 * (item_size_minor + minor_item_spacing)) - minor_item_spacing;
    let remaining_space = (available_size_minor as f64 - used_space) as i32;
    (remaining_space / num_items_per_column as i32) as f64
}

static UNIFORM_GRID_LAYOUT_STATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UNIFORMGRIDLAYOUTSTATE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_uniform_grid_layout_state),
    ..ClassVTable::EMPTY
};

fn create_uniform_grid_layout_state(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &UNIFORM_GRID_LAYOUT_STATE_VTABLE);
    object.set_class_data(Rc::new(UniformGridLayoutStateData::default()));
    object
}

/// Entry points for `Microsoft.UI.Xaml.Controls.UniformGridLayoutState`.
pub struct UniformGridLayoutState;

impl UniformGridLayoutState {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &UNIFORM_GRID_LAYOUT_STATE_VTABLE
    }

    /// Creates an empty state.
    pub fn create() -> Strong<DependencyObject> {
        create_uniform_grid_layout_state(TypeIndex(TYPE_UNIFORMGRIDLAYOUTSTATE))
    }

    /// The Rust state of a `UniformGridLayoutState` object, `None` for any other object.
    pub fn data(state: &DependencyObject) -> Option<Rc<UniformGridLayoutStateData>> {
        state.class_data::<Rc<UniformGridLayoutStateData>, _>(Rc::clone)
    }

    /// The `UniformGridLayoutState` stored as `context`'s `LayoutState`, if any.
    pub fn from_context(context: &DependencyObject) -> Option<Rc<UniformGridLayoutStateData>> {
        match LayoutContext::layout_state(context) {
            Value::Object(state) => Self::data(&state),
            _ => None,
        }
    }

    /// `InitializeForContext(context, callbacks)` (UniformGridLayoutState.cpp:13-19).
    pub fn initialize_for_context(state: &Strong<DependencyObject>, context: &Strong<DependencyObject>) {
        if let Some(data) = Self::data(state) {
            data.flow_algorithm.initialize_for_context(context);
        }
        LayoutContext::set_layout_state(context, Value::Object(state.clone()));
    }

    /// `UninitializeForContext(context)` (UniformGridLayoutState.cpp:21-24).
    pub fn uninitialize_for_context(state: &DependencyObject, context: &Strong<DependencyObject>) {
        if let Some(data) = Self::data(state) {
            data.flow_algorithm.uninitialize_for_context(context);
        }
    }
}
