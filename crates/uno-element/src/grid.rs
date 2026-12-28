//! `Microsoft.UI.Xaml.Controls.Grid`: pixel, auto and star rows/columns with spans, definition
//! min/max, spacing, border thickness and padding (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Grid.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/Grid.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/GridCells.h
//!   winui@14364e6c src/dxaml/xcp/components/Collection/GridDefinitionCollections.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/Grid.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/Grid.h.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/Grid.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/Grid.Definitions.cs
//! Implements: Microsoft.UI.Xaml.Controls.Grid
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid_And_Min_Max.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid_Def_ActualSize.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_GridLayouting.cs
//!
//! `MeasureOverride` (`Grid.cpp:981-1264`): with no user definitions the Grid is a
//! pass-through panel (every child measured with the inner available size, desired is the max).
//! Otherwise it validates the definitions (`ValidateDefinitions`, `Grid.cpp:194-243`), classifies
//! children into four cell groups (`ValidateCells`, `Grid.cpp:245-352`) to break cyclic
//! auto/star dependencies, measures the groups in order while accumulating auto/pixel sizes and
//! span allocations (`MeasureCellsGroup`/`MeasureCell`/`EnsureMinSizeInDefinitionRange`), and
//! resolves stars (`ResolveStar`/`DistributeStarSpace`) in `f32` (D-01) with WinUI's layout
//! rounding points. `ArrangeOverride` (`Grid.cpp:1266-1343`) computes final offsets/sizes with
//! `SetFinalSize` (stars redistributed for the final size, overflow shaved back down) and
//! arranges each child over its span range.
//!
//! T-03-34: child row/column indices and spans are clamped to the definition count
//! (`GetRowIndex`/`GetRowSpan`, `Grid.cpp:18-60`) and per-child cell state is sized by the
//! children count, so an oversized span or index never allocates or indexes out of range.
//! T-03-35: definition `GridLength` writes are validated in `grid_definitions.rs`, and star
//! weights below `REAL_EPSILON` resolve to 0 with weights clamped to `GRID_STARVALUE_MAX`
//! (`Grid.cpp:851-891`), as in WinUI.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_GRID_COLUMN, PROP_GRID_COLUMNDEFINITIONS, PROP_GRID_COLUMNSPACING, PROP_GRID_COLUMNSPAN,
    PROP_GRID_ROW, PROP_GRID_ROWDEFINITIONS, PROP_GRID_ROWSPACING, PROP_GRID_ROWSPAN,
    PROP_COLUMNDEFINITION_WIDTH, PROP_ROWDEFINITION_HEIGHT, TYPE_GRID,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, StructValue, Value};
use uno_types::{ConvertError, GridUnitType, RectF, SizeF, grid_lengths_from_string};

use crate::border::{helper_get_combined_thickness, helper_get_inner_rect};
use crate::grid_definitions::{
    ColumnDefinition, ColumnDefinitionCollection, DefinitionKind, RowDefinition,
    RowDefinitionCollection, effective_min_size, effective_unit_type,
    final_offset, measure_arrange_size, preferred_size, set_effective_min_size,
    set_effective_unit_type, set_final_offset, set_measure_arrange_size, set_size_cache,
    size_cache, update_effective_min_size, user_max_size, user_min_size, user_size_type,
    user_size_value,
};
use crate::live_tree::children_of;
use crate::panel::{
    PANEL_VTABLE, create_panel_object, drain_panel_class_data, panel_extra, panel_extra_mut,
    panel_for_each_child, set_panel_extra,
};
use crate::ui_element::{UIElement, use_layout_rounding};

/// `FLT_EPSILON` (`Grid.cs:21`).
const REAL_EPSILON: f32 = 1.192_092_9e-7;
/// `GRID_STARVALUE_MAX` (`Grid.h:6`): `FLT_MAX / UINT32_MAX - 1`.
const GRID_STARVALUE_MAX: f32 = f32::MAX / (u32::MAX as f32) - 1.0;

const HAS_STAR_ROWS: u8 = 0x01;
const HAS_STAR_COLUMNS: u8 = 0x02;
const HAS_AUTO_ROWS_AND_STAR_COLUMN: u8 = 0x04;
const DEFINITIONS_CHANGED: u8 = 0x08;

const CELL_AUTO: u8 = 0x01;
const CELL_STAR: u8 = 0x02;
const CELL_PIXEL: u8 = 0x04;

/// `CGrid`'s non-Children state: the lazily created definition collections, the effective
/// rows/columns of the last initialization, and the `DefinitionsChanged` flag.
#[derive(Default)]
struct GridData {
    row_definitions: Option<Strong<DependencyObject>>,
    column_definitions: Option<Strong<DependencyObject>>,
    rows: Option<Strong<DependencyObject>>,
    columns: Option<Strong<DependencyObject>>,
    flags: u8,
}

pub(crate) static GRID_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRID),
    base: Some(&PANEL_VTABLE),
    create: Some(create_grid),
    default_value: Some(grid_default_value),
    on_property_changed: Some(grid_property_changed),
    drain_class_data: Some(grid_drain_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(grid_measure),
    arrange_override: Some(grid_arrange),
    ..ClassVTable::EMPTY
};

fn create_grid(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_panel_object(type_index, &GRID_VTABLE);
    // `Grid.Definitions.cs:9-35`: the RowDefinitions/ColumnDefinitions collections are created
    // on demand and owned by the Grid; creating them here (with the Grid strong handle) gives
    // the same lazily-visible collections without a strong self-reference cycle.
    let row_definitions = RowDefinitionCollection::create_with_owner(&object);
    let column_definitions = ColumnDefinitionCollection::create_with_owner(&object);
    set_panel_extra(
        &object,
        GridData {
            row_definitions: Some(row_definitions),
            column_definitions: Some(column_definitions),
            ..GridData::default()
        },
    );
    object
}

fn row_definitions_collection(grid: &DependencyObject) -> Strong<DependencyObject> {
    panel_extra::<GridData, _>(grid, |data| data.row_definitions.clone())
        .flatten()
        .expect("Grid owns its RowDefinitions collection")
}

fn column_definitions_collection(grid: &DependencyObject) -> Strong<DependencyObject> {
    panel_extra::<GridData, _>(grid, |data| data.column_definitions.clone())
        .flatten()
        .expect("Grid owns its ColumnDefinitions collection")
}

/// `CGrid`'s default value hook: lazily creates the `RowDefinitions`/`ColumnDefinitions`
/// collections, otherwise chains to `Panel` (`Children`).
fn grid_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_GRID_ROWDEFINITIONS) {
        return Some(Value::Object(row_definitions_collection(object)));
    }
    if property == PropertyIndex(PROP_GRID_COLUMNDEFINITIONS) {
        return Some(Value::Object(column_definitions_collection(object)));
    }
    PANEL_VTABLE
        .default_value
        .and_then(|hook| hook(object, property))
}

/// `CGrid::OnPropertyChanged` (`Grid.cpp:1630-1640`): a `RowDefinitions`/`ColumnDefinitions`
/// change invalidates the definition structure. The base `UIElement` hook propagates
/// `AffectsMeasure` from `BorderThickness`/`Padding`/`RowSpacing`/`ColumnSpacing`.
fn grid_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = GRID_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_GRID_ROWDEFINITIONS)
        || change.property == PropertyIndex(PROP_GRID_COLUMNDEFINITIONS)
    {
        invalidate_definitions(object);
    }
}

fn grid_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let extra = object
        .class_data_mut::<crate::panel::PanelData, _>(|data| data.extra.take())
        .flatten();
    if let Some(extra) = extra
        && let Ok(data) = extra.downcast::<GridData>()
    {
        let GridData {
            row_definitions,
            column_definitions,
            rows,
            columns,
            ..
        } = *data;
        for collection in [row_definitions, column_definitions, rows, columns]
            .into_iter()
            .flatten()
        {
            if !out.iter().any(|existing| existing.ptr_eq(&collection)) {
                out.push(collection);
            }
        }
    }
    drain_panel_class_data(object, out);
}

/// `CGrid::InvalidateDefinitions` (`Grid.h:215-218`): marks the definition structure stale and
/// invalidates the Grid's measure. WinUI gets the measure invalidation from the property system on
/// every definition/collection change (`GridDefinitionCollections.cpp:19-75`), so it never depends
/// on the flag being newly set. Uno's `TrySetGridFlags` gate (`Grid.h.cs:278-284`) is not ported:
/// it leaves the flag stuck after all definitions are removed (deviation 03-25).
pub(crate) fn invalidate_definitions(grid: &DependencyObject) {
    panel_extra_mut::<GridData, _>(grid, |data| data.flags |= DEFINITIONS_CHANGED);
    UIElement::invalidate_measure(grid);
}

fn definitions_changed(grid: &DependencyObject) -> bool {
    panel_extra::<GridData, _>(grid, |data| data.flags & DEFINITIONS_CHANGED != 0).unwrap_or(false)
}

fn collection_definitions(
    collection: &Strong<DependencyObject>,
    kind: DefinitionKind,
) -> Vec<Strong<DependencyObject>> {
    let size = match kind {
        DefinitionKind::Row => RowDefinitionCollection::size(collection),
        DefinitionKind::Column => ColumnDefinitionCollection::size(collection),
    };
    (0..size)
        .filter_map(|index| match kind {
            DefinitionKind::Row => RowDefinitionCollection::get(collection, index),
            DefinitionKind::Column => ColumnDefinitionCollection::get(collection, index),
        })
        .collect()
}

fn rows_of(grid: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    panel_extra::<GridData, _>(grid, |data| data.rows.clone())
        .flatten()
        .map(|collection| collection_definitions(&collection, DefinitionKind::Row))
        .unwrap_or_default()
}

fn columns_of(grid: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    panel_extra::<GridData, _>(grid, |data| data.columns.clone())
        .flatten()
        .map(|collection| collection_definitions(&collection, DefinitionKind::Column))
        .unwrap_or_default()
}

/// `CGrid::IsWithoutRowAndColumnDefinitions` (`Grid.cpp:1708-1711`).
fn is_without_row_and_column_definitions(grid: &DependencyObject) -> bool {
    let rows = Grid::row_definitions(grid);
    let columns = Grid::column_definitions(grid);
    RowDefinitionCollection::size(&rows) == 0 && ColumnDefinitionCollection::size(&columns) == 0
}

/// `CGrid::InitializeDefinitionStructure` (`Grid.cpp:120-188`): the effective rows/columns are
/// the user collections, or a single default definition when a collection is null/empty.
fn ensure_definition_structure(grid: &DependencyObject) -> (
    Vec<Strong<DependencyObject>>,
    Vec<Strong<DependencyObject>>,
) {
    let needs_init = panel_extra::<GridData, _>(grid, |data| {
        data.flags & DEFINITIONS_CHANGED != 0 || data.rows.is_none() || data.columns.is_none()
    })
    .unwrap_or(true);
    if needs_init {
        panel_extra_mut::<GridData, _>(grid, |data| data.flags &= !DEFINITIONS_CHANGED);
        let user_rows = Grid::row_definitions(grid);
        let rows = if RowDefinitionCollection::size(&user_rows) == 0 {
            let collection = RowDefinitionCollection::create();
            let empty = RowDefinition::create();
            let _ = RowDefinitionCollection::append(&collection, Value::Object(empty));
            collection
        } else {
            user_rows
        };
        let user_columns = Grid::column_definitions(grid);
        let columns = if ColumnDefinitionCollection::size(&user_columns) == 0 {
            let collection = ColumnDefinitionCollection::create();
            let empty = ColumnDefinition::create();
            let _ = ColumnDefinitionCollection::append(&collection, Value::Object(empty));
            collection
        } else {
            user_columns
        };
        panel_extra_mut::<GridData, _>(grid, |data| {
            data.rows = Some(rows);
            data.columns = Some(columns);
        });
    }
    (rows_of(grid), columns_of(grid))
}

/// `CGrid::ValidateDefinitions` (`Grid.cpp:194-243`): resolves each definition's effective unit
/// type, min size and measure/arrange size from its user values.
fn validate_definitions(
    grid: &DependencyObject,
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
    treat_star_as_auto: bool,
) {
    let use_rounding = use_layout_rounding(grid);
    for definition in definitions {
        let mut user_size = f32::INFINITY;
        let mut user_min_size = user_min_size(definition, kind);
        let mut user_max_size = user_max_size(definition, kind);
        if use_rounding {
            user_min_size = UIElement::layout_round(grid, user_min_size);
            user_max_size = UIElement::layout_round(grid, user_max_size);
        }
        match user_size_type(definition, kind) {
            GridUnitType::Pixel => {
                user_size = user_size_value(definition, kind);
                if use_rounding {
                    user_size = UIElement::layout_round(grid, user_size);
                }
                user_min_size = user_min_size.max(user_size.min(user_max_size));
                set_effective_unit_type(definition, GridUnitType::Pixel);
            }
            GridUnitType::Auto => set_effective_unit_type(definition, GridUnitType::Auto),
            GridUnitType::Star => set_effective_unit_type(
                definition,
                if treat_star_as_auto {
                    GridUnitType::Auto
                } else {
                    GridUnitType::Star
                },
            ),
        }
        set_effective_min_size(definition, user_min_size);
        set_measure_arrange_size(
            definition,
            user_min_size.max(user_size.min(user_max_size)),
        );
    }
}

// --- Child cell classification -----------------------------------------------------------

struct CellCache {
    child: Strong<DependencyObject>,
    row_height_types: u8,
    column_width_types: u8,
}

struct CellGroups {
    group1: Vec<usize>,
    group2: Vec<usize>,
    group3: Vec<usize>,
    group4: Vec<usize>,
}

fn is_star(unit_types: u8) -> bool {
    unit_types & CELL_STAR == CELL_STAR
}

fn is_auto(unit_types: u8) -> bool {
    unit_types & CELL_AUTO == CELL_AUTO
}

fn attached_i32(child: &DependencyObject, property: u32) -> i32 {
    match child.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => 0,
    }
}

/// `CGrid::GetRowIndex` (`Grid.cpp:18-23`): clamped to the row count (T-03-34).
fn row_index(child: &DependencyObject, rows: &[Strong<DependencyObject>]) -> usize {
    let count = rows.len();
    if count == 0 {
        return 0;
    }
    attached_i32(child, PROP_GRID_ROW).clamp(0, count as i32 - 1) as usize
}

/// `CGrid::GetColumnIndex` (`Grid.cpp:26-31`).
fn column_index(child: &DependencyObject, columns: &[Strong<DependencyObject>]) -> usize {
    let count = columns.len();
    if count == 0 {
        return 0;
    }
    attached_i32(child, PROP_GRID_COLUMN).clamp(0, count as i32 - 1) as usize
}

/// `CGrid::GetRowSpan` (`Grid.cpp:34-40`): clamped to the remaining rows (T-03-34).
fn row_span(child: &DependencyObject, rows: &[Strong<DependencyObject>]) -> usize {
    let index = row_index(child, rows);
    let span = attached_i32(child, PROP_GRID_ROWSPAN).max(1) as usize;
    span.min(rows.len() - index)
}

/// `CGrid::GetColumnSpan` (`Grid.cpp:43-49`).
fn column_span(child: &DependencyObject, columns: &[Strong<DependencyObject>]) -> usize {
    let index = column_index(child, columns);
    let span = attached_i32(child, PROP_GRID_COLUMNSPAN).max(1) as usize;
    span.min(columns.len() - index)
}

/// `CGrid::GetLengthTypeForRange` (`Grid.cpp:706-733`).
fn get_length_type_for_range(
    definitions: &[Strong<DependencyObject>],
    start: usize,
    count: usize,
) -> u8 {
    let mut unit_types = 0u8;
    let mut index = start + count - 1;
    loop {
        unit_types |= match effective_unit_type(&definitions[index]) {
            GridUnitType::Auto => CELL_AUTO,
            GridUnitType::Pixel => CELL_PIXEL,
            GridUnitType::Star => CELL_STAR,
        };
        if index > start {
            index -= 1;
        } else {
            break;
        }
    }
    unit_types
}

/// `CGrid::ValidateCells` (`Grid.cpp:245-352`): classifies each child into the four measure
/// groups. The C++ builds the group linked lists in reverse child order with prepend, which
/// yields ascending child order; pushing in ascending order is equivalent.
fn validate_cells(
    children: &[Strong<DependencyObject>],
    rows: &[Strong<DependencyObject>],
    columns: &[Strong<DependencyObject>],
) -> (CellGroups, Vec<CellCache>, u8) {
    let mut flags = 0u8;
    let mut groups = CellGroups {
        group1: Vec::new(),
        group2: Vec::new(),
        group3: Vec::new(),
        group4: Vec::new(),
    };
    let mut cell_cache = Vec::with_capacity(children.len());
    for (child_index, child) in children.iter().enumerate() {
        let row = row_index(child, rows);
        let row_count = row_span(child, rows);
        let column = column_index(child, columns);
        let column_count = column_span(child, columns);
        let row_height_types = get_length_type_for_range(rows, row, row_count);
        let column_width_types = get_length_type_for_range(columns, column, column_count);
        cell_cache.push(CellCache {
            child: child.clone(),
            row_height_types,
            column_width_types,
        });
        if !is_star(row_height_types) {
            if !is_star(column_width_types) {
                groups.group1.push(child_index);
            } else {
                groups.group3.push(child_index);
                if is_auto(row_height_types) {
                    flags |= HAS_AUTO_ROWS_AND_STAR_COLUMN;
                }
            }
        } else {
            flags |= HAS_STAR_ROWS;
            if is_auto(column_width_types) && !is_star(column_width_types) {
                groups.group2.push(child_index);
            } else {
                groups.group4.push(child_index);
            }
        }
        if is_star(column_width_types) {
            flags |= HAS_STAR_COLUMNS;
        }
    }
    (groups, cell_cache, flags)
}

// --- Span allocation ---------------------------------------------------------------------

struct SpanStoreEntry {
    span_start: usize,
    span_count: usize,
    desired_size: f32,
    is_column_definition: bool,
}

/// `CGrid::RegisterSpan` (`Grid.cpp:461-494`): keeps the largest desired size per range.
fn register_span(
    span_store: &mut Vec<SpanStoreEntry>,
    span_start: usize,
    span_count: usize,
    desired_size: f32,
    is_column_definition: bool,
) {
    if let Some(entry) = span_store.iter_mut().find(|entry| {
        entry.is_column_definition == is_column_definition
            && entry.span_start == span_start
            && entry.span_count == span_count
    }) {
        if entry.desired_size < desired_size {
            entry.desired_size = desired_size;
        }
    } else {
        span_store.push(SpanStoreEntry {
            span_start,
            span_count,
            desired_size,
            is_column_definition,
        });
    }
}

/// `CGrid::EnsureMinSizeInDefinitionRange` (`Grid.cpp:505-699`).
fn ensure_min_size_in_definition_range(
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
    span_start: usize,
    span_count: usize,
    spacing: f32,
    child_desired_size: f32,
) {
    let requested_size =
        (child_desired_size - spacing * (span_count as f32 - 1.0)).max(0.0);
    if requested_size <= REAL_EPSILON {
        return;
    }
    let span_end = span_start + span_count;
    let mut auto_definitions_count = 0usize;
    let mut range_min_size = 0.0f32;
    let mut range_max_size = 0.0f32;
    let mut range_preferred_size = 0.0f32;
    let mut max_max_size = 0.0f32;
    let mut temp: Vec<usize> = (span_start..span_end).collect();

    for (offset, index) in (span_start..span_end).enumerate() {
        let definition = &definitions[index];
        let def_min = effective_min_size(definition);
        let def_preferred = preferred_size(definition);
        let max_size = user_max_size(definition, kind).max(def_min);
        range_min_size += def_min;
        range_preferred_size += def_preferred;
        range_max_size += max_size;
        set_size_cache(definition, max_size);
        max_max_size = max_max_size.max(max_size);
        if user_size_type(definition, kind) == GridUnitType::Auto {
            auto_definitions_count += 1;
        }
        temp[offset] = index;
    }

    if requested_size <= range_min_size {
        return;
    }
    if requested_size <= range_preferred_size {
        let mut size_to_distribute = requested_size;
        sort_definitions_for_span_preferred_distribution(&mut temp, definitions, kind);
        for &index in temp.iter().take(auto_definitions_count) {
            size_to_distribute -= effective_min_size(&definitions[index]);
        }
        for (i, &index) in temp.iter().enumerate().skip(auto_definitions_count) {
            let definition = &definitions[index];
            let new_min_size = (size_to_distribute / (span_count - i) as f32)
                .min(preferred_size(definition));
            update_effective_min_size(definition, new_min_size);
            size_to_distribute -= new_min_size;
            if size_to_distribute < REAL_EPSILON {
                break;
            }
        }
    } else if requested_size <= range_max_size {
        let mut size_to_distribute = requested_size - range_preferred_size;
        sort_definitions_for_span_max_size_distribution(&mut temp, definitions, kind);
        let non_auto_definitions_count = span_count - auto_definitions_count;
        for (i, &index) in temp.iter().enumerate() {
            let definition = &definitions[index];
            let def_preferred = preferred_size(definition);
            let mut new_min_size = def_preferred;
            if i < non_auto_definitions_count {
                new_min_size += size_to_distribute / (non_auto_definitions_count - i) as f32;
            } else {
                new_min_size += size_to_distribute / (span_count - i) as f32;
            }
            new_min_size = new_min_size.min(size_cache(definition));
            update_effective_min_size(definition, new_min_size);
            size_to_distribute -= effective_min_size(definition) - def_preferred;
            if size_to_distribute < REAL_EPSILON {
                break;
            }
        }
    } else {
        let equally_distributed_size = requested_size / span_count as f32;
        if equally_distributed_size < max_max_size
            && (max_max_size - equally_distributed_size) > REAL_EPSILON
        {
            let total_remaining_size = max_max_size * span_count as f32 - range_max_size;
            let size_to_distribute = requested_size - range_max_size;
            for &index in &temp {
                let definition = &definitions[index];
                let cache = size_cache(definition);
                let delta_size =
                    (max_max_size - cache) * size_to_distribute / total_remaining_size;
                update_effective_min_size(definition, cache + delta_size);
            }
        } else {
            for &index in &temp {
                update_effective_min_size(&definitions[index], equally_distributed_size);
            }
        }
    }
}

/// `CGrid::SortDefinitionsForSpanPreferredDistribution` (`Grid.cpp:1452-1501`): stable
/// insertion sort, Auto definitions first, then ascending preferred size.
fn sort_definitions_for_span_preferred_distribution(
    indices: &mut [usize],
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
) {
    for i in 1..indices.len() {
        let temp = indices[i];
        let temp_auto = user_size_type(&definitions[temp], kind) == GridUnitType::Auto;
        let mut j = i;
        while j > 0 {
            let prev = indices[j - 1];
            let prev_auto = user_size_type(&definitions[prev], kind) == GridUnitType::Auto;
            let should_break = if temp_auto {
                prev_auto && effective_min_size(&definitions[temp])
                    >= effective_min_size(&definitions[prev])
            } else if !prev_auto {
                preferred_size(&definitions[temp]) >= preferred_size(&definitions[prev])
            } else {
                true
            };
            if should_break {
                break;
            }
            indices[j] = indices[j - 1];
            j -= 1;
        }
        indices[j] = temp;
    }
}

/// `CGrid::SortDefinitionsForSpanMaxSizeDistribution` (`Grid.cpp:1515-1556`): stable insertion
/// sort, non-Auto definitions first, then Auto, each ascending by size cache.
fn sort_definitions_for_span_max_size_distribution(
    indices: &mut [usize],
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
) {
    for i in 1..indices.len() {
        let temp = indices[i];
        let temp_auto = user_size_type(&definitions[temp], kind) == GridUnitType::Auto;
        let mut j = i;
        while j > 0 {
            let prev = indices[j - 1];
            let prev_auto = user_size_type(&definitions[prev], kind) == GridUnitType::Auto;
            let should_break = if temp_auto {
                !prev_auto || size_cache(&definitions[temp]) >= size_cache(&definitions[prev])
            } else {
                !prev_auto && size_cache(&definitions[temp]) >= size_cache(&definitions[prev])
            };
            if should_break {
                break;
            }
            indices[j] = indices[j - 1];
            j -= 1;
        }
        indices[j] = temp;
    }
}

/// `CGrid::SortDefinitionsForOverflowSizeDistribution` (`Grid.cpp:1560-1586`): stable
/// insertion sort ascending by `measureArrangeSize - effectiveMinSize`.
fn sort_definitions_for_overflow_size_distribution(
    indices: &mut [usize],
    definitions: &[Strong<DependencyObject>],
) {
    for i in 1..indices.len() {
        let temp = indices[i];
        let mut j = i;
        while j > 0 {
            let prev = indices[j - 1];
            let slack = |index: usize| {
                measure_arrange_size(&definitions[index])
                    - effective_min_size(&definitions[index])
            };
            if slack(temp) >= slack(prev) {
                break;
            }
            indices[j] = indices[j - 1];
            j -= 1;
        }
        indices[j] = temp;
    }
}

/// `CGrid::SortDefinitionsForStarSizeDistribution` (`Grid.cpp:1593-1620`): stable insertion
/// sort ascending by size cache (`maxSize / starValue`).
fn sort_definitions_for_star_size_distribution(
    indices: &mut [usize],
    definitions: &[Strong<DependencyObject>],
) {
    for i in 1..indices.len() {
        let temp = indices[i];
        let mut j = i;
        while j > 0 {
            let prev = indices[j - 1];
            if size_cache(&definitions[temp]) >= size_cache(&definitions[prev]) {
                break;
            }
            indices[j] = indices[j - 1];
            j -= 1;
        }
        indices[j] = temp;
    }
}

// --- Star resolution ---------------------------------------------------------------------

/// `CGrid::ResolveStar` (`Grid.cpp:812-898`).
fn resolve_star(
    grid: &DependencyObject,
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
    available_size: f32,
) {
    let mut star_indices: Vec<usize> = Vec::new();
    let mut taken_size = 0.0f32;
    let mut effective_available_size = available_size;

    for (index, definition) in definitions.iter().enumerate() {
        if effective_unit_type(definition) == GridUnitType::Star {
            star_indices.push(index);
            let star_value = user_size_value(definition, kind);
            if star_value < REAL_EPSILON {
                set_measure_arrange_size(definition, 0.0);
                set_size_cache(definition, 0.0);
            } else {
                let star_value = star_value.min(GRID_STARVALUE_MAX);
                set_measure_arrange_size(definition, star_value);
                let max_size = GRID_STARVALUE_MAX
                    .min(effective_min_size(definition).max(user_max_size(definition, kind)));
                set_size_cache(definition, max_size / star_value);
            }
        } else if effective_unit_type(definition) == GridUnitType::Pixel {
            taken_size += measure_arrange_size(definition);
        } else if effective_unit_type(definition) == GridUnitType::Auto {
            taken_size += effective_min_size(definition);
        }
    }

    if use_layout_rounding(grid) {
        taken_size = UIElement::layout_round(grid, taken_size);
        effective_available_size = UIElement::layout_round(grid, effective_available_size);
    }

    distribute_star_space(
        grid,
        definitions,
        kind,
        &mut star_indices,
        effective_available_size - taken_size,
        &mut taken_size,
    );
}

/// `CGrid::DistributeStarSpace` (`Grid.cpp:905-950`).
fn distribute_star_space(
    grid: &DependencyObject,
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
    star_indices: &mut [usize],
    available_size: f32,
    total_resolved_size: &mut f32,
) {
    let mut total_star_resolved_size = 0.0f32;
    sort_definitions_for_star_size_distribution(star_indices, definitions);

    let mut all_star_weights = 0.0f32;
    let mut i = star_indices.len();
    while i > 0 {
        i -= 1;
        let definition = &definitions[star_indices[i]];
        all_star_weights += measure_arrange_size(definition);
        set_size_cache(definition, all_star_weights);
    }

    for &index in star_indices.iter() {
        let definition = &definitions[index];
        let star_value = measure_arrange_size(definition);
        let mut resolved_size;
        if star_value == 0.0 {
            resolved_size = effective_min_size(definition);
        } else {
            resolved_size = (available_size - total_star_resolved_size).max(0.0)
                * (star_value / size_cache(definition));
            resolved_size = effective_min_size(definition)
                .max(resolved_size.min(user_max_size(definition, kind)));
        }
        if use_layout_rounding(grid) {
            resolved_size = UIElement::layout_round(grid, resolved_size);
        }
        set_measure_arrange_size(definition, resolved_size);
        total_star_resolved_size += resolved_size;
    }
    *total_resolved_size += total_star_resolved_size;
}

// --- Measure -----------------------------------------------------------------------------

/// `CGrid::GetAvailableSizeForRange` (`Grid.cpp:735-756`).
fn get_available_size_for_range(
    definitions: &[Strong<DependencyObject>],
    start: usize,
    count: usize,
    spacing: f32,
) -> f32 {
    let mut available_size = 0.0f32;
    let mut index = start + count - 1;
    loop {
        let definition = &definitions[index];
        available_size += if effective_unit_type(definition) == GridUnitType::Auto {
            effective_min_size(definition)
        } else {
            measure_arrange_size(definition)
        };
        if index > start {
            index -= 1;
        } else {
            break;
        }
    }
    available_size += spacing * (count as f32 - 1.0);
    available_size
}

/// `CGrid::GetFinalSizeForRange` (`Grid.cpp:758-779`).
fn get_final_size_for_range(
    definitions: &[Strong<DependencyObject>],
    start: usize,
    count: usize,
    spacing: f32,
) -> f32 {
    let mut final_size = 0.0f32;
    let mut index = start + count - 1;
    loop {
        final_size += measure_arrange_size(&definitions[index]);
        if index > start {
            index -= 1;
        } else {
            break;
        }
    }
    final_size += spacing * (count as f32 - 1.0);
    final_size
}

/// `CGrid::GetDesiredInnerSize` (`Grid.cpp:781-793`).
fn get_desired_inner_size(definitions: &[Strong<DependencyObject>]) -> f32 {
    definitions.iter().map(|def| effective_min_size(def)).sum()
}

/// `CGrid::MeasureCell` (`Grid.cpp:421-459`).
#[allow(clippy::too_many_arguments)]
fn measure_cell(
    child: &Strong<DependencyObject>,
    rows: &[Strong<DependencyObject>],
    columns: &[Strong<DependencyObject>],
    row_height_types: u8,
    column_width_types: u8,
    force_row_to_infinity: bool,
    row_spacing: f32,
    column_spacing: f32,
) {
    let available_width = if is_auto(column_width_types) && !is_star(column_width_types) {
        f32::INFINITY
    } else {
        get_available_size_for_range(
            columns,
            column_index(child, columns),
            column_span(child, columns),
            column_spacing,
        )
    };
    let available_height = if force_row_to_infinity
        || (is_auto(row_height_types) && !is_star(row_height_types))
    {
        f32::INFINITY
    } else {
        get_available_size_for_range(
            rows,
            row_index(child, rows),
            row_span(child, rows),
            row_spacing,
        )
    };
    UIElement::measure(
        child,
        SizeF {
            width: available_width,
            height: available_height,
        },
    );
}

/// `CGrid::MeasureCellsGroup` (`Grid.cpp:358-416`).
#[allow(clippy::too_many_arguments)]
fn measure_cells_group(
    rows: &[Strong<DependencyObject>],
    columns: &[Strong<DependencyObject>],
    group: &[usize],
    cell_cache: &[CellCache],
    row_spacing: f32,
    column_spacing: f32,
    ignore_column_desired_size: bool,
    force_row_to_infinity: bool,
) {
    let mut span_store: Vec<SpanStoreEntry> = Vec::new();
    for &child_index in group {
        let cell = &cell_cache[child_index];
        let child = &cell.child;
        measure_cell(
            child,
            rows,
            columns,
            cell.row_height_types,
            cell.column_width_types,
            force_row_to_infinity,
            row_spacing,
            column_spacing,
        );
        let desired = UIElement::desired_size(child);
        if !ignore_column_desired_size {
            let col_span = column_span(child, columns);
            if col_span == 1 {
                let col = column_index(child, columns);
                update_effective_min_size(&columns[col], desired.width);
            } else {
                register_span(
                    &mut span_store,
                    column_index(child, columns),
                    col_span,
                    desired.width,
                    true,
                );
            }
        }
        if !force_row_to_infinity {
            let r_span = row_span(child, rows);
            if r_span == 1 {
                let row = row_index(child, rows);
                update_effective_min_size(&rows[row], desired.height);
            } else {
                register_span(
                    &mut span_store,
                    row_index(child, rows),
                    r_span,
                    desired.height,
                    false,
                );
            }
        }
    }
    for entry in span_store {
        if entry.is_column_definition {
            ensure_min_size_in_definition_range(
                columns,
                DefinitionKind::Column,
                entry.span_start,
                entry.span_count,
                column_spacing,
                entry.desired_size,
            );
        } else {
            ensure_min_size_in_definition_range(
                rows,
                DefinitionKind::Row,
                entry.span_start,
                entry.span_count,
                row_spacing,
                entry.desired_size,
            );
        }
    }
}

fn row_spacing(grid: &DependencyObject) -> f32 {
    match grid.get_value(PropertyIndex(PROP_GRID_ROWSPACING)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

fn column_spacing(grid: &DependencyObject) -> f32 {
    match grid.get_value(PropertyIndex(PROP_GRID_COLUMNSPACING)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// `CGrid::MeasureOverride` (`Grid.cpp:981-1264`).
fn grid_measure(grid: &DependencyObject, available_size: SizeF) -> SizeF {
    let combined_thickness = helper_get_combined_thickness(grid);
    let mut inner_available_size = SizeF {
        width: available_size.width - combined_thickness.width,
        height: available_size.height - combined_thickness.height,
    };
    let mut desired_size = SizeF::default();

    if is_without_row_and_column_definitions(grid) {
        for child in children_of(grid) {
            UIElement::measure(&child, inner_available_size);
            let child_desired = UIElement::desired_size(&child);
            desired_size.width = desired_size.width.max(child_desired.width);
            desired_size.height = desired_size.height.max(child_desired.height);
        }
    } else {
        let (rows, columns) = ensure_definition_structure(grid);
        validate_definitions(
            grid,
            &rows,
            DefinitionKind::Row,
            inner_available_size.height == f32::INFINITY,
        );
        validate_definitions(
            grid,
            &columns,
            DefinitionKind::Column,
            inner_available_size.width == f32::INFINITY,
        );
        let row_spacing = row_spacing(grid);
        let column_spacing = column_spacing(grid);
        let combined_row_spacing = row_spacing * (rows.len() as f32 - 1.0);
        let combined_column_spacing = column_spacing * (columns.len() as f32 - 1.0);
        inner_available_size.width -= combined_column_spacing;
        inner_available_size.height -= combined_row_spacing;

        let children = children_of(grid);
        let (groups, cell_cache, flags) = validate_cells(&children, &rows, &columns);

        measure_cells_group(
            &rows,
            &columns,
            &groups.group1,
            &cell_cache,
            row_spacing,
            column_spacing,
            false,
            false,
        );

        if flags & HAS_AUTO_ROWS_AND_STAR_COLUMN == 0 {
            if flags & HAS_STAR_ROWS != 0 {
                resolve_star(grid, &rows, DefinitionKind::Row, inner_available_size.height);
            }
            measure_cells_group(
                &rows,
                &columns,
                &groups.group2,
                &cell_cache,
                row_spacing,
                column_spacing,
                false,
                false,
            );
            if flags & HAS_STAR_COLUMNS != 0 {
                resolve_star(
                    grid,
                    &columns,
                    DefinitionKind::Column,
                    inner_available_size.width,
                );
            }
            measure_cells_group(
                &rows,
                &columns,
                &groups.group3,
                &cell_cache,
                row_spacing,
                column_spacing,
                false,
                false,
            );
        } else if groups.group2.is_empty() {
            if flags & HAS_STAR_COLUMNS != 0 {
                resolve_star(
                    grid,
                    &columns,
                    DefinitionKind::Column,
                    inner_available_size.width,
                );
            }
            measure_cells_group(
                &rows,
                &columns,
                &groups.group3,
                &cell_cache,
                row_spacing,
                column_spacing,
                false,
                false,
            );
            if flags & HAS_STAR_ROWS != 0 {
                resolve_star(grid, &rows, DefinitionKind::Row, inner_available_size.height);
            }
        } else {
            measure_cells_group(
                &rows,
                &columns,
                &groups.group2,
                &cell_cache,
                row_spacing,
                column_spacing,
                false,
                true,
            );
            if flags & HAS_STAR_COLUMNS != 0 {
                resolve_star(
                    grid,
                    &columns,
                    DefinitionKind::Column,
                    inner_available_size.width,
                );
            }
            measure_cells_group(
                &rows,
                &columns,
                &groups.group3,
                &cell_cache,
                row_spacing,
                column_spacing,
                false,
                false,
            );
            if flags & HAS_STAR_ROWS != 0 {
                resolve_star(grid, &rows, DefinitionKind::Row, inner_available_size.height);
            }
            measure_cells_group(
                &rows,
                &columns,
                &groups.group2,
                &cell_cache,
                row_spacing,
                column_spacing,
                true,
                false,
            );
        }

        measure_cells_group(
            &rows,
            &columns,
            &groups.group4,
            &cell_cache,
            row_spacing,
            column_spacing,
            false,
            false,
        );

        desired_size.width = get_desired_inner_size(&columns) + combined_column_spacing;
        desired_size.height = get_desired_inner_size(&rows) + combined_row_spacing;
    }

    desired_size.width += combined_thickness.width;
    desired_size.height += combined_thickness.height;
    desired_size
}

// --- Arrange -----------------------------------------------------------------------------

/// `CGrid::SetFinalSize` (`Grid.cpp:1348-1450`): offsets and final sizes for one dimension.
fn set_final_size(
    grid: &DependencyObject,
    definitions: &[Strong<DependencyObject>],
    kind: DefinitionKind,
    final_size: f32,
) {
    let count = definitions.len();
    if count == 0 {
        return;
    }
    let mut all_preferred_arrange_size = 0.0f32;
    let mut temp = vec![0usize; count];
    let mut star_definitions = 0usize;
    let mut non_star_definitions = count;

    for (index, definition) in definitions.iter().enumerate() {
        if user_size_type(definition, kind) == GridUnitType::Star {
            temp[star_definitions] = index;
            star_definitions += 1;
            let star_value = user_size_value(definition, kind);
            if star_value < REAL_EPSILON {
                set_measure_arrange_size(definition, 0.0);
                set_size_cache(definition, 0.0);
            } else {
                let star_value = star_value.min(GRID_STARVALUE_MAX);
                set_measure_arrange_size(definition, star_value);
                let max_size = GRID_STARVALUE_MAX
                    .min(effective_min_size(definition).max(user_max_size(definition, kind)));
                set_size_cache(definition, max_size / star_value);
            }
        } else {
            let use_rounding = use_layout_rounding(grid);
            let mut user_size = 0.0f32;
            let mut def_max_size = user_max_size(definition, kind);
            if use_rounding {
                def_max_size = UIElement::layout_round(grid, def_max_size);
            }
            non_star_definitions -= 1;
            temp[non_star_definitions] = index;
            match user_size_type(definition, kind) {
                GridUnitType::Pixel => {
                    user_size = user_size_value(definition, kind);
                    if use_rounding {
                        user_size = UIElement::layout_round(grid, user_size);
                    }
                }
                GridUnitType::Auto => user_size = effective_min_size(definition),
                GridUnitType::Star => {}
            }
            set_measure_arrange_size(
                definition,
                effective_min_size(definition).max(user_size.min(def_max_size)),
            );
            all_preferred_arrange_size += measure_arrange_size(definition);
        }
    }

    distribute_star_space(
        grid,
        definitions,
        kind,
        &mut temp[..star_definitions],
        final_size - all_preferred_arrange_size,
        &mut all_preferred_arrange_size,
    );

    if all_preferred_arrange_size > final_size
        && (all_preferred_arrange_size - final_size).abs() > REAL_EPSILON
    {
        sort_definitions_for_overflow_size_distribution(&mut temp, definitions);
        let mut size_to_distribute = final_size - all_preferred_arrange_size;
        for (i, &index) in temp.iter().enumerate() {
            let definition = &definitions[index];
            let current = measure_arrange_size(definition);
            let mut final_measure_arrange_size =
                current + size_to_distribute / (count - i) as f32;
            final_measure_arrange_size =
                final_measure_arrange_size.max(effective_min_size(definition));
            final_measure_arrange_size = final_measure_arrange_size.min(current);
            size_to_distribute -= final_measure_arrange_size - current;
            set_measure_arrange_size(definition, final_measure_arrange_size);
        }
    }

    set_final_offset(&definitions[0], 0.0);
    for i in 0..count - 1 {
        let offset = final_offset(&definitions[i]) + measure_arrange_size(&definitions[i]);
        set_final_offset(&definitions[i + 1], offset);
    }
}

/// `CGrid::ArrangeOverride` (`Grid.cpp:1266-1343`).
fn grid_arrange(grid: &DependencyObject, final_size: RectF) -> SizeF {
    let inner_rect = helper_get_inner_rect(
        grid,
        SizeF {
            width: final_size.width,
            height: final_size.height,
        },
    );

    if is_without_row_and_column_definitions(grid) {
        let mut inner = inner_rect;
        for child in children_of(grid) {
            let child_desired = UIElement::desired_size(&child);
            inner.width = inner.width.max(child_desired.width);
            inner.height = inner.height.max(child_desired.height);
            UIElement::arrange(&child, inner);
        }
    } else {
        // Uno's NRE guard (`Grid.cs:1383-1389`): a definition change after measure must be
        // followed by a measure before arranging.
        if definitions_changed(grid) {
            return SizeF::default();
        }
        let (rows, columns) = ensure_definition_structure(grid);
        let row_spacing = row_spacing(grid);
        let column_spacing = column_spacing(grid);
        let combined_row_spacing = row_spacing * (rows.len() as f32 - 1.0);
        let combined_column_spacing = column_spacing * (columns.len() as f32 - 1.0);

        set_final_size(
            grid,
            &rows,
            DefinitionKind::Row,
            inner_rect.height - combined_row_spacing,
        );
        set_final_size(
            grid,
            &columns,
            DefinitionKind::Column,
            inner_rect.width - combined_column_spacing,
        );

        for child in children_of(grid) {
            let row = row_index(&child, &rows);
            let column = column_index(&child, &columns);
            let arrange_rect = RectF {
                x: final_offset(&columns[column])
                    + inner_rect.x
                    + column_spacing * column as f32,
                y: final_offset(&rows[row]) + inner_rect.y + row_spacing * row as f32,
                width: get_final_size_for_range(
                    &columns,
                    column,
                    column_span(&child, &columns),
                    column_spacing,
                ),
                height: get_final_size_for_range(
                    &rows,
                    row,
                    row_span(&child, &rows),
                    row_spacing,
                ),
            };
            UIElement::arrange(&child, arrange_rect);
        }
    }

    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Grid`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Grid;

impl Grid {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRID_VTABLE
    }

    /// Creates an empty Grid.
    pub fn create() -> Strong<DependencyObject> {
        create_grid(TypeIndex(TYPE_GRID))
    }

    /// The Grid's `RowDefinitions` collection (lazily created, owned by the Grid).
    pub fn row_definitions(grid: &DependencyObject) -> Strong<DependencyObject> {
        match grid.get_value(PropertyIndex(PROP_GRID_ROWDEFINITIONS)) {
            Value::Object(collection) => collection,
            _ => row_definitions_collection(grid),
        }
    }

    /// The Grid's `ColumnDefinitions` collection (lazily created, owned by the Grid).
    pub fn column_definitions(grid: &DependencyObject) -> Strong<DependencyObject> {
        match grid.get_value(PropertyIndex(PROP_GRID_COLUMNDEFINITIONS)) {
            Value::Object(collection) => collection,
            _ => column_definitions_collection(grid),
        }
    }

    /// Appends a definition for each length in `text`, such as `*,Auto`, to the `RowDefinitions`
    /// or `ColumnDefinitions` of `grid`, as `property` says (`CRowDefinitionCollection::FromString`,
    /// GridDefinitionCollections.cpp:78-115). Bad text appends nothing.
    pub fn append_definitions_from_string(
        grid: &DependencyObject,
        property: PropertyIndex,
        text: &str,
    ) -> Result<(), ConvertError> {
        let is_rows = property.0 == PROP_GRID_ROWDEFINITIONS;
        for length in grid_lengths_from_string(text)? {
            let length = Value::Struct(StructValue::GridLength(length));
            // A new definition takes a valid length, and the collection a new definition.
            if is_rows {
                let row = RowDefinition::create();
                let _ = row.set_value(PropertyIndex(PROP_ROWDEFINITION_HEIGHT), length);
                let _ = RowDefinitionCollection::append(&Self::row_definitions(grid), Value::Object(row));
            } else {
                let column = ColumnDefinition::create();
                let _ = column.set_value(PropertyIndex(PROP_COLUMNDEFINITION_WIDTH), length);
                let _ = ColumnDefinitionCollection::append(&Self::column_definitions(grid), Value::Object(column));
            }
        }
        Ok(())
    }
}
