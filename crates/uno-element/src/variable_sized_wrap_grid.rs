//! `Microsoft.UI.Xaml.Controls.VariableSizedWrapGrid`: a wrapping panel of variable-size tiles
//! (LAYT-02, D-21).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/VariableSizedWrapGrid/VariableSizedWrapGrid.partial.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/VariableSizedWrapGrid/VariableSizedWrapGrid.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/VariableSizedWrapGrid/VariableSizedWrapGrid.OccupancyMap.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.VariableSizedWrapGrid
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/IntegrationTests/dxaml/controls/variablesizedwrapgrid/VariableSizedWrapGridIntegrationTests.cs
//!
//! `MeasureOverride` (`VariableSizedWrapGrid_Partial.cpp:158-228`) computes the item size
//! (`ItemWidth`/`ItemHeight`, falling back to the first child's desired size when NaN),
//! builds the occupancy map (`CalculateOccupancyMap`, `:231-331`), measures the remaining
//! children at `itemSize * span`, and returns the occupied size plus the alignment offsets.
//! `ArrangeOverride` (`:335-442`) places every item at its occupancy-map rect adjusted by the
//! shared `WrapGrid::ComputeAlignmentOffsets` starting/justification offsets. The dxaml layer
//! works in doubles, so the port computes in `f64` and converts to `f32` at the Measure/Arrange
//! boundary (D-01).
//!
//! The WinUI `WrapGrid` class is LAYT-03 in Phase 7 (D-21); only its shared alignment helper is
//! ported, in `wrap_grid.rs`.
//!
//! T-03-39, T-28-18: `variable_sized_wrap_grid_occupancy_map.rs` cuts the spans to the bounds of the
//! occupancy map and limits the map itself.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT,
    PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH,
    PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION,
    PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT,
    TYPE_VARIABLESIZEDWRAPGRID,
};
use uno_props::diagnostics::{DiagnosticKind, record_always};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::{Rect, RectF, Size, SizeF};

use crate::live_tree::children_of;
use crate::panel::{
    PANEL_VTABLE, create_panel_object, drain_panel_class_data, panel_default_value,
    panel_extra_mut, panel_for_each_child, set_panel_extra,
};
use crate::ui_element::UIElement;
use crate::variable_sized_wrap_grid_occupancy_map::OccupancyMap;
use crate::wrap_grid::compute_alignment_offsets;

/// `Orientation` enum values (`Microsoft.UI.Xaml.Controls.Orientation`).
const ORIENTATION_VERTICAL: i64 = 0;
const ORIENTATION_HORIZONTAL: i64 = 1;

/// `OrientedSize` (`winui@14364e6c src/dxaml/xcp/dxaml/lib/OrientedSize.h`, Uno
/// `DirectUI/OrientedSize.cs`): a size whose `direct` dimension grows along the layout direction
/// and whose `indirect` dimension grows across it.
#[derive(Clone, Copy)]
struct OrientedSize {
    orientation: i64,
    direct: f64,
    indirect: f64,
}

impl OrientedSize {
    fn new(orientation: i64) -> OrientedSize {
        OrientedSize {
            orientation,
            direct: 0.0,
            indirect: 0.0,
        }
    }

    fn direct(&self) -> f64 {
        self.direct
    }

    fn indirect(&self) -> f64 {
        self.indirect
    }

    fn set_direct(&mut self, value: f64) {
        self.direct = value;
    }

    fn set_indirect(&mut self, value: f64) {
        self.indirect = value;
    }

    fn width(&self) -> f64 {
        if self.orientation == ORIENTATION_HORIZONTAL {
            self.direct
        } else {
            self.indirect
        }
    }

    fn set_width(&mut self, value: f64) {
        if self.orientation == ORIENTATION_HORIZONTAL {
            self.direct = value;
        } else {
            self.indirect = value;
        }
    }

    fn height(&self) -> f64 {
        if self.orientation == ORIENTATION_HORIZONTAL {
            self.indirect
        } else {
            self.direct
        }
    }

    fn set_height(&mut self, value: f64) {
        if self.orientation == ORIENTATION_HORIZONTAL {
            self.indirect = value;
        } else {
            self.direct = value;
        }
    }

    /// `OrientedSize::AsUnorientedSize`.
    fn as_unoriented(&self) -> Size {
        Size {
            width: self.width(),
            height: self.height(),
        }
    }
}

/// `CVariableSizedWrapGrid`'s non-Children state (`VariableSizedWrapGrid_Partial.h:232-244`).
#[derive(Default)]
struct VariableSizedWrapGridData {
    item_size: Size,
    map: Option<OccupancyMap>,
    items_per_line: u32,
    line_count: u32,
    /// The last map was cut to its limits, which is on record.
    is_cut: bool,
}

pub(crate) static VARIABLE_SIZED_WRAP_GRID_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VARIABLESIZEDWRAPGRID),
    base: Some(&PANEL_VTABLE),
    create: Some(create_variable_sized_wrap_grid),
    default_value: Some(panel_default_value),
    on_property_changed: Some(vswg_property_changed),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(vswg_measure),
    arrange_override: Some(vswg_arrange),
    ..ClassVTable::EMPTY
};

fn create_variable_sized_wrap_grid(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_panel_object(type_index, &VARIABLE_SIZED_WRAP_GRID_VTABLE);
    set_panel_extra(&object, VariableSizedWrapGridData::default());
    object
}

/// `VariableSizedWrapGrid::OnPropertyChanged2` (`VariableSizedWrapGrid_Partial.cpp:34-58`): these
/// properties invalidate the panel's measure.
fn vswg_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VARIABLE_SIZED_WRAP_GRID_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if matches!(
        change.property.0,
        PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT
            | PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH
            | PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN
            | PROP_VARIABLESIZEDWRAPGRID_ROWSPAN
            | PROP_VARIABLESIZEDWRAPGRID_ORIENTATION
            | PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT
            | PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT
            | PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS
    ) {
        UIElement::invalidate_measure(object);
    }
}

fn take_data(element: &DependencyObject) -> VariableSizedWrapGridData {
    panel_extra_mut::<VariableSizedWrapGridData, _>(element, |data| {
        VariableSizedWrapGridData {
            item_size: data.item_size,
            map: data.map.take(),
            items_per_line: data.items_per_line,
            line_count: data.line_count,
            is_cut: data.is_cut,
        }
    })
    .unwrap_or_default()
}

fn store_data(element: &DependencyObject, data: VariableSizedWrapGridData) {
    panel_extra_mut::<VariableSizedWrapGridData, _>(element, |slot| {
        slot.item_size = data.item_size;
        slot.map = data.map;
        slot.items_per_line = data.items_per_line;
        slot.line_count = data.line_count;
        slot.is_cut = data.is_cut;
    });
}

fn f64_property(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => f64::NAN,
    }
}

fn i32_property(element: &DependencyObject, property: u32) -> i32 {
    match element.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => 0,
    }
}

fn enum_property(element: &DependencyObject, property: u32, default: i64) -> i64 {
    match element.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => default,
    }
}

fn orientation_of(element: &DependencyObject) -> i64 {
    enum_property(element, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, ORIENTATION_VERTICAL)
}

/// `VariableSizedWrapGrid::GetRowAndColumnSpan` (`VariableSizedWrapGrid_Partial.cpp:445-480`):
/// `RowSpan`/`ColumnSpan` with values `<= 0` clamped to 1.
fn get_row_and_column_span(item: &DependencyObject) -> (u32, u32) {
    let row_span = i32_property(item, PROP_VARIABLESIZEDWRAPGRID_ROWSPAN).max(1) as u32;
    let column_span = i32_property(item, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN).max(1) as u32;
    (row_span, column_span)
}

struct Bounds {
    item_size: OrientedSize,
    maximum_panel_size: OrientedSize,
    are_items_oriented: bool,
}

/// `VariableSizedWrapGrid::ComputeBounds` (`VariableSizedWrapGrid_Partial.cpp:77-154`).
fn compute_bounds(
    element: &DependencyObject,
    children: &[Strong<DependencyObject>],
    available_size: SizeF,
) -> Bounds {
    let orientation = orientation_of(element);
    let item_width = f64_property(element, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH);
    let item_height = f64_property(element, PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT);
    let available_width = f64::from(available_size.width);
    let available_height = f64::from(available_size.height);

    let mut maximum_size = OrientedSize::new(orientation);
    maximum_size.set_width(available_width);
    maximum_size.set_height(available_height);

    let has_fixed_width = !item_width.is_nan();
    let has_fixed_height = !item_height.is_nan();
    let mut item_size = OrientedSize::new(orientation);
    item_size.set_width(if has_fixed_width {
        item_width
    } else {
        available_width
    });
    item_size.set_height(if has_fixed_height {
        item_height
    } else {
        available_height
    });
    let m_item_size = item_size.as_unoriented();

    let mut first_item_desired_size = Size {
        width: 0.0,
        height: 0.0,
    };
    if let Some(first_item) = children.first() {
        let (first_row_span, first_column_span) = get_row_and_column_span(first_item);
        let first_measure_size = SizeF {
            width: (if has_fixed_width {
                m_item_size.width * f64::from(first_column_span)
            } else {
                m_item_size.width
            }) as f32,
            height: (if has_fixed_height {
                m_item_size.height * f64::from(first_row_span)
            } else {
                m_item_size.height
            }) as f32,
        };
        UIElement::measure(first_item, first_measure_size);
        let desired = UIElement::desired_size(first_item);
        first_item_desired_size = Size {
            width: f64::from(desired.width),
            height: f64::from(desired.height),
        };
    }

    if !has_fixed_width || !has_fixed_height {
        if !has_fixed_width {
            item_size.set_width(first_item_desired_size.width);
        }
        if !has_fixed_height {
            item_size.set_height(first_item_desired_size.height);
        }
    }
    Bounds {
        item_size,
        maximum_panel_size: maximum_size,
        are_items_oriented: orientation != ORIENTATION_VERTICAL,
    }
}

struct MeasurePlan {
    items_per_line: u32,
    line_count: u32,
    map: Option<OccupancyMap>,
    row_spans: Vec<u32>,
    column_spans: Vec<u32>,
}

/// `VariableSizedWrapGrid::CalculateOccupancyMap` (`VariableSizedWrapGrid_Partial.cpp:231-331`).
fn calculate_occupancy_map(
    element: &DependencyObject,
    children: &[Strong<DependencyObject>],
    is_horizontal_orientation: bool,
    item_size: &OrientedSize,
    maximum_size: &OrientedSize,
) -> MeasurePlan {
    let item_count = children.len();
    if item_count == 0 {
        return MeasurePlan {
            items_per_line: 0,
            line_count: 0,
            map: None,
            row_spans: Vec::new(),
            column_spans: Vec::new(),
        };
    }

    let max_items_per_line = i32_property(element, PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS);

    let mut row_spans = Vec::with_capacity(item_count);
    let mut column_spans = Vec::with_capacity(item_count);
    let mut row_tile_count = 0_u32;
    let mut column_tile_count = 0_u32;
    for child in children {
        let (row_span, column_span) = get_row_and_column_span(child);
        row_spans.push(row_span);
        column_spans.push(column_span);
        row_tile_count = row_tile_count.saturating_add(row_span);
        column_tile_count = column_tile_count.saturating_add(column_span);
    }

    // Determine the number of items that will fit per line. No item can stand behind the sum of the
    // spans, so a line is never longer than that.
    let tile_count = if is_horizontal_orientation {
        column_tile_count
    } else {
        row_tile_count
    };
    let mut items_per_line = if maximum_size.direct().is_infinite() {
        tile_count
    } else if item_size.direct() > 0.0 && item_size.direct().is_finite() {
        ((maximum_size.direct() / item_size.direct()) as u32).min(tile_count)
    } else {
        0
    };
    items_per_line = items_per_line.max(1);
    if max_items_per_line > 0 {
        items_per_line = items_per_line.min(max_items_per_line as u32);
    }

    // If the growing size is infinity use tileCount for maxCol; else maxSize.Indirect/itemSize.Indirect.
    let mut max_col = if is_horizontal_orientation {
        row_tile_count
    } else {
        column_tile_count
    };
    if !maximum_size.indirect().is_infinite()
        && item_size.indirect() > 0.0
        && item_size.indirect().is_finite()
    {
        max_col = ((maximum_size.indirect() / item_size.indirect()).floor() as u32).min(max_col);
    }
    max_col = max_col.max(1);

    let max_row = items_per_line;
    let unoriented_item_size = item_size.as_unoriented();
    let mut map = OccupancyMap::create_occupancy_map(
        max_row,
        max_col,
        is_horizontal_orientation,
        unoriented_item_size,
        item_count as u32,
    );

    for i in 0..item_count {
        let is_panel_full = map.find_and_fill_next_available_rect(
            row_spans[i],
            column_spans[i],
            (i + 1) as u32,
        );
        if is_panel_full {
            map.update_element_count(i as u32);
            break;
        }
    }

    // FindUsedGridSize(pLineCount, pItemsPerLine).
    let (line_count, items_per_line) = map.find_used_grid_size();
    MeasurePlan {
        items_per_line,
        line_count,
        map: Some(map),
        row_spans,
        column_spans,
    }
}

/// `VariableSizedWrapGrid::ComputeHorizontalAndVerticalAlignment`
/// (`VariableSizedWrapGrid_Partial.cpp:525-584`).
fn compute_horizontal_and_vertical_alignment(
    element: &DependencyObject,
    available_size: SizeF,
    item_size: Size,
    items_per_line: u32,
    line_count: u32,
) -> (OrientedSize, OrientedSize) {
    let orientation = orientation_of(element);
    let is_horizontal = orientation == ORIENTATION_HORIZONTAL;
    let horizontal_align = enum_property(
        element,
        PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT,
        0,
    );
    let vertical_align = enum_property(
        element,
        PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT,
        0,
    );

    let mut starting_size = OrientedSize::new(orientation);
    let mut justification_size = OrientedSize::new(orientation);

    let (starting_offset, justification_offset) = compute_alignment_offsets(
        if is_horizontal {
            vertical_align
        } else {
            horizontal_align
        },
        f64::from(available_size.width),
        item_size.width * f64::from(if is_horizontal { items_per_line } else { line_count }),
        if is_horizontal {
            items_per_line
        } else {
            line_count
        },
    );
    starting_size.set_width(starting_offset);
    justification_size.set_width(justification_offset);

    let (starting_offset, justification_offset) = compute_alignment_offsets(
        if is_horizontal {
            horizontal_align
        } else {
            vertical_align
        },
        f64::from(available_size.height),
        item_size.height * f64::from(if is_horizontal { line_count } else { items_per_line }),
        if is_horizontal {
            line_count
        } else {
            items_per_line
        },
    );
    starting_size.set_height(starting_offset);
    justification_size.set_height(justification_offset);

    (starting_size, justification_size)
}

/// `VariableSizedWrapGrid::MeasureOverride` (`VariableSizedWrapGrid_Partial.cpp:158-228`).
fn vswg_measure(element: &DependencyObject, available_size: SizeF) -> SizeF {
    let children = children_of(element);
    let item_count = children.len();
    let mut data = take_data(element);
    data.items_per_line = 0;
    data.line_count = 0;
    // `CalculateOccupancyMap` deletes the map from before first (:308-311).
    data.map = None;

    let bounds = compute_bounds(element, &children, available_size);
    let item_size = bounds.item_size;
    let is_horizontal_orientation = bounds.are_items_oriented;
    data.item_size = item_size.as_unoriented();

    let plan = calculate_occupancy_map(
        element,
        &children,
        is_horizontal_orientation,
        &item_size,
        &bounds.maximum_panel_size,
    );
    data.items_per_line = plan.items_per_line;
    data.line_count = plan.line_count;
    data.map = plan.map;
    let is_cut = data.map.as_ref().is_some_and(OccupancyMap::is_cut);
    if is_cut && !data.is_cut {
        let reason = "the spans or the item size ask for too many cells, so the spans were cut";
        record_always(DiagnosticKind::NumberReplaced, element, None, "VariableSizedWrapGrid", reason);
    }
    data.is_cut = is_cut;

    // Measure the 2nd and later children (ComputeBounds measured the first one).
    for index in 1..item_count {
        let measure_size = SizeF {
            width: (data.item_size.width * f64::from(plan.column_spans[index])) as f32,
            height: (data.item_size.height * f64::from(plan.row_spans[index])) as f32,
        };
        UIElement::measure(&children[index], measure_size);
    }

    let orientation = if is_horizontal_orientation {
        ORIENTATION_HORIZONTAL
    } else {
        ORIENTATION_VERTICAL
    };
    let (starting_size, justification_size) = compute_horizontal_and_vertical_alignment(
        element,
        available_size,
        data.item_size,
        data.items_per_line,
        data.line_count,
    );

    let mut total_size = OrientedSize::new(orientation);
    total_size.set_direct(
        item_size.direct() * f64::from(data.items_per_line)
            + justification_size.direct() * f64::from(data.items_per_line + 1)
            + starting_size.direct() * 2.0,
    );
    total_size.set_indirect(
        item_size.indirect() * f64::from(data.line_count)
            + justification_size.indirect() * f64::from(data.line_count + 1)
            + starting_size.indirect() * 2.0,
    );

    store_data(element, data);
    let unoriented = total_size.as_unoriented();
    SizeF {
        width: unoriented.width as f32,
        height: unoriented.height as f32,
    }
}

/// `VariableSizedWrapGrid::ArrangeOverride` (`VariableSizedWrapGrid_Partial.cpp:335-442`).
fn vswg_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let orientation = orientation_of(element);
    let children = children_of(element);
    let item_count = children.len();
    let return_value = SizeF {
        width: final_size.width,
        height: final_size.height,
    };
    if item_count == 0 {
        return return_value;
    }

    let mut data = take_data(element);
    let Some(mut map) = data.map.take() else {
        store_data(element, data);
        return return_value;
    };
    if data.items_per_line == 0 {
        data.map = Some(map);
        store_data(element, data);
        return return_value;
    }

    let final_size_f64 = SizeF {
        width: final_size.width,
        height: final_size.height,
    };
    let (oriented_starting_size, oriented_justification_size) =
        compute_horizontal_and_vertical_alignment(
            element,
            final_size_f64,
            data.item_size,
            data.items_per_line,
            data.line_count,
        );
    let justification_size = oriented_justification_size.as_unoriented();
    let starting_size = oriented_starting_size.as_unoriented();
    let mut total_justification_size = Size {
        width: 0.0,
        height: 0.0,
    };

    for i in 0..item_count as u32 {
        if !map.set_current_item(i) {
            break;
        }
        let mut element_rect: Rect = map.get_current_item_rect();

        // Avoid force clipping a tile whose span exceeds the wrap line (WinUI comment
        // VariableSizedWrapGrid_Partial.cpp:383-408).
        if element_rect.y == 0.0 || element_rect.x == 0.0 {
            let (row_span, col_span) = get_row_and_column_span(&children[i as usize]);
            if orientation == ORIENTATION_VERTICAL
                && element_rect.y == 0.0
                && row_span >= data.items_per_line
            {
                let height = (f64::from(row_span) * data.item_size.height)
                    .min(f64::from(final_size.height));
                element_rect.height = element_rect.height.max(f64::from(height as f32));
            } else if orientation == ORIENTATION_HORIZONTAL
                && element_rect.x == 0.0
                && col_span >= data.items_per_line
            {
                let width = (f64::from(col_span) * data.item_size.width)
                    .min(f64::from(final_size.width));
                element_rect.width = element_rect.width.max(f64::from(width as f32));
            }
        }

        if i % data.items_per_line == 0 {
            if orientation == ORIENTATION_HORIZONTAL {
                total_justification_size.width = 0.0;
                total_justification_size.height = justification_size.height
                    * (f64::from(i / data.items_per_line) + 1.0);
            } else {
                total_justification_size.height = 0.0;
                total_justification_size.width = justification_size.width
                    * (f64::from(i / data.items_per_line) + 1.0);
            }
        }

        if orientation == ORIENTATION_HORIZONTAL {
            total_justification_size.width += justification_size.width;
        } else {
            total_justification_size.height += justification_size.height;
        }

        element_rect.x += starting_size.width + total_justification_size.width;
        element_rect.y += starting_size.height + total_justification_size.height;

        UIElement::arrange(
            &children[i as usize],
            RectF {
                x: element_rect.x as f32,
                y: element_rect.y as f32,
                width: element_rect.width as f32,
                height: element_rect.height as f32,
            },
        );
    }

    data.map = Some(map);
    store_data(element, data);
    return_value
}

/// Entry points for `Microsoft.UI.Xaml.Controls.VariableSizedWrapGrid`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct VariableSizedWrapGrid;

impl VariableSizedWrapGrid {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VARIABLE_SIZED_WRAP_GRID_VTABLE
    }

    /// Creates an empty VariableSizedWrapGrid.
    pub fn create() -> Strong<DependencyObject> {
        create_variable_sized_wrap_grid(TypeIndex(TYPE_VARIABLESIZEDWRAPGRID))
    }
}
