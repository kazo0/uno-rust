//! Grid layout tests (LAYT-02): oracle comparisons at the four scales (D-02, D-03) and the
//! layout tests translated from Uno's Grid suites (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_COLUMNDEFINITION_MAXWIDTH, PROP_COLUMNDEFINITION_MINWIDTH, PROP_COLUMNDEFINITION_WIDTH,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_MAXWIDTH, PROP_FRAMEWORKELEMENT_MINHEIGHT,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN, PROP_GRID_COLUMNSPACING, PROP_GRID_COLUMNSPAN,
    PROP_GRID_PADDING, PROP_GRID_ROW, PROP_GRID_ROWSPACING, PROP_GRID_ROWSPAN,
    PROP_ROWDEFINITION_HEIGHT, PROP_ROWDEFINITION_MAXHEIGHT, PROP_ROWDEFINITION_MINHEIGHT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::{GridLength, GridUnitType, RectF, SizeF, Thickness};

use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, Grid, RowDefinition,
    RowDefinitionCollection, TextBlock, UIElement,
};

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];

const HORIZONTAL_LEFT: i64 = 0;
const HORIZONTAL_CENTER: i64 = 1;
const HORIZONTAL_RIGHT: i64 = 2;
const HORIZONTAL_STRETCH: i64 = 3;
const VERTICAL_TOP: i64 = 0;
const VERTICAL_CENTER: i64 = 1;
const VERTICAL_BOTTOM: i64 = 2;
const VERTICAL_STRETCH: i64 = 3;

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn grid_length(value: f64, unit: GridUnitType) -> GridLength {
    GridLength { value, unit }
}

fn set_grid_length(element: &DependencyObject, property: u32, length: GridLength) {
    element
        .set_value(
            PropertyIndex(property),
            Value::Struct(StructValue::GridLength(length)),
        )
        .expect("GridLength property");
}

fn set_attached(element: &DependencyObject, property: u32, value: i32) {
    element
        .set_value(PropertyIndex(property), Value::I32(value))
        .expect("attached property");
}

fn add_row(grid: &DependencyObject, height: GridLength) -> Strong<DependencyObject> {
    let definition = RowDefinition::create();
    set_grid_length(&definition, PROP_ROWDEFINITION_HEIGHT, height);
    let collection = Grid::row_definitions(grid);
    RowDefinitionCollection::append(&collection, Value::Object(definition.clone()))
        .expect("append row definition");
    definition
}

fn add_row_minmax(
    grid: &DependencyObject,
    height: GridLength,
    min_height: f64,
    max_height: f64,
) -> Strong<DependencyObject> {
    let definition = add_row(grid, height);
    support::set_f64(&definition, PROP_ROWDEFINITION_MINHEIGHT, min_height);
    support::set_f64(&definition, PROP_ROWDEFINITION_MAXHEIGHT, max_height);
    definition
}

fn add_column(grid: &DependencyObject, width: GridLength) -> Strong<DependencyObject> {
    let definition = ColumnDefinition::create();
    set_grid_length(&definition, PROP_COLUMNDEFINITION_WIDTH, width);
    let collection = Grid::column_definitions(grid);
    ColumnDefinitionCollection::append(&collection, Value::Object(definition.clone()))
        .expect("append column definition");
    definition
}

fn add_column_minmax(
    grid: &DependencyObject,
    width: GridLength,
    min_width: f64,
    max_width: f64,
) -> Strong<DependencyObject> {
    let definition = add_column(grid, width);
    support::set_f64(&definition, PROP_COLUMNDEFINITION_MINWIDTH, min_width);
    support::set_f64(&definition, PROP_COLUMNDEFINITION_MAXWIDTH, max_width);
    definition
}

fn place(
    child: &DependencyObject,
    row: i32,
    column: i32,
    row_span: i32,
    column_span: i32,
) {
    set_attached(child, PROP_GRID_ROW, row);
    set_attached(child, PROP_GRID_COLUMN, column);
    if row_span != 1 {
        set_attached(child, PROP_GRID_ROWSPAN, row_span);
    }
    if column_span != 1 {
        set_attached(child, PROP_GRID_COLUMNSPAN, column_span);
    }
}

fn fixed_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn border_with_alignments(
    width: Option<f64>,
    height: Option<f64>,
    horizontal: Option<i64>,
    vertical: Option<i64>,
) -> Strong<DependencyObject> {
    let border = Border::create();
    if let Some(width) = width {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if let Some(height) = height {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    if let Some(horizontal) = horizontal {
        support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, horizontal);
    }
    if let Some(vertical) = vertical {
        support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, vertical);
    }
    border
}

// --- Custom FrameworkElement (`Given_GridLayouting.View`) -------------------------------

#[derive(Default)]
struct ViewState {
    requested: Option<SizeF>,
    desired_selector: Option<fn(SizeF) -> SizeF>,
    measure_count: u32,
    arrange_count: u32,
    size_passed_to_measure: Option<SizeF>,
    size_passed_to_arrange: Option<SizeF>,
}

thread_local! {
    static VIEWS: RefCell<HashMap<usize, ViewState>> = RefCell::new(HashMap::new());
}

static VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(uno_element::FrameworkElement::class_vtable()),
    measure_override: Some(view_measure),
    arrange_override: Some(view_arrange),
    ..ClassVTable::EMPTY
};

fn view_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        let state = views.entry(address(element)).or_default();
        state.measure_count += 1;
        state.size_passed_to_measure = Some(available);
        if let Some(selector) = state.desired_selector {
            selector(available)
        } else {
            state.requested.unwrap_or_default()
        }
    })
}

fn view_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        let state = views.entry(address(element)).or_default();
        state.arrange_count += 1;
        state.size_passed_to_arrange = Some(SizeF {
            width: final_size.width,
            height: final_size.height,
        });
    });
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn view(requested: Option<SizeF>) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &VIEW_VTABLE);
    VIEWS.with(|views| {
        views.borrow_mut().insert(
            address(&element),
            ViewState {
                requested,
                ..ViewState::default()
            },
        );
    });
    element
}

fn view_with_selector(selector: fn(SizeF) -> SizeF) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &VIEW_VTABLE);
    VIEWS.with(|views| {
        views.borrow_mut().insert(
            address(&element),
            ViewState {
                desired_selector: Some(selector),
                ..ViewState::default()
            },
        );
    });
    element
}

fn view_state(element: &DependencyObject) -> ViewState {
    VIEWS.with(|views| {
        let views = views.borrow();
        let state = views.get(&address(element));
        ViewState {
            requested: state.and_then(|s| s.requested),
            desired_selector: state.and_then(|s| s.desired_selector),
            measure_count: state.map_or(0, |s| s.measure_count),
            arrange_count: state.map_or(0, |s| s.arrange_count),
            size_passed_to_measure: state.and_then(|s| s.size_passed_to_measure),
            size_passed_to_arrange: state.and_then(|s| s.size_passed_to_arrange),
        }
    })
}

fn size(width: f32, height: f32) -> SizeF {
    SizeF { width, height }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}

fn slot_of(element: &DependencyObject) -> RectF {
    UIElement::layout_slot(element).expect("element was arranged")
}

// --- Oracle scenes -----------------------------------------------------------------------

/// Builds the `grid-star-auto-pixel` scene: the same tree as the C# oracle scene.
fn build_star_auto_pixel_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(200.0, 160.0), scale);
    let panel = support::slot_panel::create();
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", panel.clone());

    let grid = Grid::create();
    support::set_f64(&grid, PROP_GRID_ROWSPACING, 2.5);
    support::set_f64(&grid, PROP_GRID_COLUMNSPACING, 1.5);
    add_row(&grid, grid_length(1.0, GridUnitType::Star));
    add_row(&grid, grid_length(40.5, GridUnitType::Pixel));
    add_row(&grid, grid_length(1.0, GridUnitType::Auto));
    add_column(&grid, grid_length(1.0, GridUnitType::Star));
    add_column(&grid, grid_length(2.0, GridUnitType::Star));
    add_column(&grid, grid_length(1.0, GridUnitType::Auto));

    let cells: [(&str, i32, i32, f64, f64); 7] = [
        ("c00", 0, 0, 33.3, 21.7),
        ("c01", 0, 1, 27.25, 18.5),
        ("c02", 0, 2, 15.5, 9.25),
        ("c10", 1, 0, 44.4, 25.25),
        ("c11", 1, 1, 12.75, 30.25),
        ("c21", 2, 1, 35.25, 14.75),
        ("c22", 2, 2, 19.5, 11.5),
    ];
    for (name, row, column, width, height) in cells {
        let child = fixed_border(width, height);
        place(&child, row, column, 1, 1);
        support::append_child(&grid, &child);
        nodes.insert(name, child);
    }
    nodes.insert("grid", grid.clone());
    support::slot_panel::add(
        &panel,
        grid,
        size(200.0, 160.0),
        rect(0.0, 0.0, 200.0, 160.0),
    );

    root.set_content(&panel);
    (root, nodes)
}

/// D-02 overrides: fields where WinUI's f32 arithmetic differs from Uno's f64 oracle value.
/// Each entry is `(scale, node, slot_override, offset_override)`; see
/// `tracking/deviations/03-15-grid.md` for the arithmetic.
fn star_auto_pixel_override(
    scale: f32,
    name: &str,
) -> (Option<RectF>, Option<(f32, f32)>) {
    match (scale, name) {
        // 1.25: 107.6f32 * 1.25 = 134.499998 -> XcpRound 134 -> 107.2 (Uno f64 rounds 134.5 up to 108).
        (1.25, "c11") => (None, Some((113.6, 107.2))),
        // 1.50: the 2* column resolves to 118.666664 leaving 59.000008f32 for the 1* column, which
        // layout-rounds to 59.333332 (Uno f64 leaves 58.99999999999999 -> 58.666668). The column
        // slot and the children's centered offsets follow the WinUI width.
        (1.50, "c00") => (
            Some(rect(0.0, 0.0, 59.333332, 99.333336)),
            Some((13.333333, 38.666668)),
        ),
        (1.50, "c01") => (
            Some(rect(60.666668, 0.0, 118.666664, 99.333336)),
            Some((106.0, 40.666668)),
        ),
        (1.50, "c02") => (
            Some(rect(180.66667, 0.0, 19.333334, 99.333336)),
            Some((182.66667, 45.333332)),
        ),
        (1.50, "c10") => (
            Some(rect(0.0, 102.0, 59.333332, 40.666668)),
            Some((7.3333335, 109.333336)),
        ),
        (1.50, "c11") => (
            Some(rect(60.666668, 102.0, 118.666664, 40.666668)),
            Some((114.0, 107.333336)),
        ),
        (1.50, "c21") => (
            Some(rect(60.666668, 145.33333, 118.666664, 14.666667)),
            Some((102.0, 145.33333)),
        ),
        (1.50, "c22") => (
            Some(rect(180.66667, 145.33333, 19.333334, 14.666667)),
            Some((180.66667, 147.33333)),
        ),
        // 1.75: 61.142857f32 + 41.42857f32 = 102.571426f32 -> *1.75 = 179.499996 -> XcpRound 179
        // -> 102.28571 (Uno f64 rounds the exact tie 179.5 up to 180 -> 102.85714).
        (1.75, "c21") => (None, Some((102.28571, 145.14285))),
        _ => (None, None),
    }
}

#[test]
fn grid_star_auto_pixel_matches_oracle() {
    for scale in SCALES {
        let (root, nodes) = build_star_auto_pixel_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("grid-star-auto-pixel", scale);
        for name in ["root", "grid", "c00", "c01", "c02", "c10", "c11", "c21", "c22"] {
            let (slot_override, offset_override) = star_auto_pixel_override(scale, name);
            support::assert_node_override(
                &nodes[name],
                &oracle,
                name,
                scale,
                None,
                slot_override,
                offset_override,
            );
        }
    }
}

/// Builds the `grid-span-minmax` scene: the same tree as the C# oracle scene.
fn build_span_minmax_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(200.0, 140.0), scale);
    let panel = support::slot_panel::create();
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", panel.clone());

    let grid = Grid::create();
    add_column_minmax(&grid, grid_length(1.0, GridUnitType::Star), 30.0, 80.0);
    add_column(&grid, grid_length(1.0, GridUnitType::Auto));
    add_column_minmax(
        &grid,
        grid_length(1.0, GridUnitType::Star),
        40.0,
        f64::INFINITY,
    );
    add_row_minmax(&grid, grid_length(1.0, GridUnitType::Star), 25.0, 60.0);
    add_row(&grid, grid_length(1.0, GridUnitType::Star));

    let span_auto = fixed_border(90.0, 30.0);
    place(&span_auto, 0, 0, 1, 2);
    support::append_child(&grid, &span_auto);
    nodes.insert("span_auto", span_auto);

    let auto_child = fixed_border(36.5, 17.25);
    place(&auto_child, 1, 1, 1, 1);
    support::append_child(&grid, &auto_child);
    nodes.insert("auto_child", auto_child);

    let tall = fixed_border(22.5, 70.0);
    place(&tall, 0, 2, 2, 1);
    support::append_child(&grid, &tall);
    nodes.insert("tall", tall);

    let small = fixed_border(11.25, 9.5);
    place(&small, 1, 0, 1, 1);
    support::append_child(&grid, &small);
    nodes.insert("small", small);

    nodes.insert("grid", grid.clone());
    support::slot_panel::add(
        &panel,
        grid,
        size(200.0, 140.0),
        rect(0.0, 0.0, 200.0, 140.0),
    );

    root.set_content(&panel);
    (root, nodes)
}

#[test]
fn grid_span_minmax_matches_oracle() {
    for scale in SCALES {
        let (root, nodes) = build_span_minmax_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("grid-span-minmax", scale);
        for name in ["root", "grid", "span_auto", "auto_child", "tall", "small"] {
            support::assert_node(&nodes[name], &oracle, name, scale);
        }
    }
}

// --- Shared assertion helpers for the translated Uno tests --------------------------------

fn assert_size(actual: SizeF, expected: SizeF, label: &str) {
    assert_eq!(actual, expected, "{label}");
}

fn assert_rect(actual: RectF, expected: RectF, label: &str) {
    assert_eq!(actual, expected, "{label}");
}

fn assert_offset(element: &DependencyObject, x: f32, y: f32, label: &str) {
    let offset = UIElement::layout_offset(element);
    assert_eq!((offset.x, offset.y), (x, y), "{label}");
}

fn passed_measure(element: &DependencyObject) -> SizeF {
    view_state(element).size_passed_to_measure.unwrap_or_default()
}

fn passed_arrange(element: &DependencyObject) -> SizeF {
    view_state(element).size_passed_to_arrange.unwrap_or_default()
}

fn measure_arrange(
    element: &Strong<DependencyObject>,
    available: SizeF,
    final_rect: RectF,
) -> SizeF {
    UIElement::measure(element, available);
    let desired = UIElement::desired_size(element);
    UIElement::arrange(element, final_rect);
    desired
}

fn measure_arrange_full(element: &Strong<DependencyObject>, available: SizeF) -> SizeF {
    measure_arrange(
        element,
        available,
        rect(0.0, 0.0, available.width, available.height),
    )
}

fn assert_approx(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "{label}: expected {expected}, got {actual}"
    );
}

// --- Given_Grid.cs (UnitTests) XAML syntax tests (D-12: trees built in Rust) -------------

fn parse_definition_list(list: &str) -> Vec<GridLength> {
    list.split(',')
        .map(|part| {
            uno_types::grid_length_from_string(part.trim()).expect("GridLength from string")
        })
        .collect()
}

fn build_syntax_grid(rows: &str, columns: &str, content_property_syntax: bool) -> Strong<DependencyObject> {
    // The three XAML pages (GridTests/Controls/Grid_Uses_Common_Syntax.xaml:16-28,
    // Grid_Uses_New_Assigned_ContentProperty_Syntax.xaml:16-28 and
    // Grid_Uses_New_Succinct_Syntax.xaml:16-19) all produce the same GridLength lists.
    let _ = content_property_syntax;
    let grid = Grid::create();
    for length in parse_definition_list(columns) {
        add_column(&grid, length);
    }
    for length in parse_definition_list(rows) {
        add_row(&grid, length);
    }
    grid
}

fn assert_syntax_grid_lengths(grid: &DependencyObject) {
    let row_lengths = parse_definition_list("1*, Auto, 25, 14, 20");
    let column_lengths = parse_definition_list("1*, 2*, Auto, *, 300");
    let rows = Grid::row_definitions(grid);
    assert_eq!(RowDefinitionCollection::size(&rows), row_lengths.len() as u32);
    for (index, expected) in row_lengths.iter().enumerate() {
        let definition = RowDefinitionCollection::get(&rows, index as u32).expect("row");
        assert_eq!(RowDefinition::height(&definition), *expected, "row {index} Height");
    }
    let columns = Grid::column_definitions(grid);
    assert_eq!(
        ColumnDefinitionCollection::size(&columns),
        column_lengths.len() as u32
    );
    for (index, expected) in column_lengths.iter().enumerate() {
        let definition = ColumnDefinitionCollection::get(&columns, index as u32).expect("column");
        assert_eq!(
            ColumnDefinition::width(&definition),
            *expected,
            "column {index} Width"
        );
    }
}

/// `Given_Grid.When_Grid_Uses_Common_Syntax` (GridTests/Given_Grid.cs:23): the XAML tree of
/// Grid_Uses_Common_Syntax.xaml:16-28 parsed into GridLength definitions.
#[test]
fn when_grid_uses_common_syntax() {
    let grid = build_syntax_grid("1*, Auto, 25, 14, 20", "1*, 2*, Auto, *, 300", false);
    assert_syntax_grid_lengths(&grid);
}

/// `Given_Grid.When_Grid_Uses_New_Succinct_Syntax` (GridTests/Given_Grid.cs:50): the
/// `RowDefinitions="1*, Auto, 25, 14, 20"` / `ColumnDefinitions="1*, 2*, Auto, *, 300"`
/// attributes of Grid_Uses_New_Succinct_Syntax.xaml:16-19.
#[test]
fn when_grid_uses_new_succinct_syntax() {
    let grid = build_syntax_grid("1*, Auto, 25, 14, 20", "1*, 2*, Auto, *, 300", false);
    assert_syntax_grid_lengths(&grid);
}

/// `Given_Grid.When_Grid_Uses_New_Assigned_ContentProperty_Syntax` (GridTests/Given_Grid.cs:77):
/// the `<RowDefinition>1*</RowDefinition>` content-property form of
/// Grid_Uses_New_Assigned_ContentProperty_Syntax.xaml:16-28.
#[test]
fn when_grid_uses_new_assigned_content_property_syntax() {
    let grid = build_syntax_grid("1*, Auto, 25, 14, 20", "1*, 2*, Auto, *, 300", true);
    assert_syntax_grid_lengths(&grid);
}

// --- Given_Grid_Def_ActualSize.cs --------------------------------------------------------

fn construct_def_actual_size_grid(
    row_definitions: &[(GridUnitType, f64)],
    column_definitions: &[(GridUnitType, f64)],
    cells: &[(i32, i32, f64, f64)],
) -> Strong<DependencyObject> {
    let grid = Grid::create();
    for &(unit, value) in row_definitions {
        add_row(&grid, grid_length(value, unit));
    }
    for &(unit, value) in column_definitions {
        add_column(&grid, grid_length(value, unit));
    }
    for &(row, column, width, height) in cells {
        let child = fixed_border(width, height);
        place(&child, row, column, 1, 1);
        support::append_child(&grid, &child);
    }
    grid
}

#[allow(clippy::too_many_arguments)]
fn construct_and_test_def_actual_size(
    available: SizeF,
    should_stretch: bool,
    row_definitions: &[(GridUnitType, f64)],
    expected_row_heights: &[f64],
    column_definitions: &[(GridUnitType, f64)],
    expected_column_widths: &[f64],
    cells: &[(i32, i32, f64, f64)],
) -> Strong<DependencyObject> {
    assert_eq!(row_definitions.len(), expected_row_heights.len());
    assert_eq!(column_definitions.len(), expected_column_widths.len());
    let grid = construct_def_actual_size_grid(row_definitions, column_definitions, cells);
    UIElement::measure(&grid, available);
    let desired = UIElement::desired_size(&grid);
    let final_size = if should_stretch { available } else { desired };
    UIElement::arrange(&grid, rect(0.0, 0.0, final_size.width, final_size.height));

    let rows = Grid::row_definitions(&grid);
    assert_eq!(RowDefinitionCollection::size(&rows), expected_row_heights.len() as u32);
    for (index, expected) in expected_row_heights.iter().enumerate() {
        let definition = RowDefinitionCollection::get(&rows, index as u32).expect("row");
        assert_approx(
            RowDefinition::actual_height(&definition),
            *expected,
            &format!("row {index} ActualHeight"),
        );
    }
    let columns = Grid::column_definitions(&grid);
    assert_eq!(
        ColumnDefinitionCollection::size(&columns),
        expected_column_widths.len() as u32
    );
    for (index, expected) in expected_column_widths.iter().enumerate() {
        let definition = ColumnDefinitionCollection::get(&columns, index as u32).expect("column");
        assert_approx(
            ColumnDefinition::actual_width(&definition),
            *expected,
            &format!("column {index} ActualWidth"),
        );
    }
    grid
}

const AUTO: GridUnitType = GridUnitType::Auto;
const STAR: GridUnitType = GridUnitType::Star;

/// `Given_Grid_Def_ActualSize.When_Single_Row_All_Auto` (Given_Grid_Def_ActualSize.cs:17-47).
#[test]
fn when_single_row_all_auto() {
    let first = construct_and_test_def_actual_size(
        size(1000.0, 1000.0),
        false,
        &[],
        &[],
        &[(AUTO, 1.0), (AUTO, 1.0), (AUTO, 1.0)],
        &[100.0, 30.0, 222.0],
        &[(0, 0, 100.0, 20.0), (0, 1, 30.0, 20.0), (0, 2, 222.0, 20.0)],
    );
    let second = construct_and_test_def_actual_size(
        size(1000.0, 1000.0),
        false,
        &[],
        &[],
        &[(AUTO, 1.0), (AUTO, 1.0), (AUTO, 1.0)],
        &[222.0, 30.0, 0.0],
        &[(0, 0, 100.0, 20.0), (0, 1, 30.0, 20.0), (0, 0, 222.0, 20.0)],
    );
    for grid in [&first, &second] {
        assert_eq!(RowDefinitionCollection::size(&Grid::row_definitions(grid)), 0);
        assert_eq!(
            ColumnDefinitionCollection::size(&Grid::column_definitions(grid)),
            3
        );
    }
}

/// `Given_Grid_Def_ActualSize.When_Single_Row_Star_And_Auto`
/// (Given_Grid_Def_ActualSize.cs:50-77).
#[test]
fn when_single_row_star_and_auto() {
    let first = construct_and_test_def_actual_size(
        size(700.0, 1000.0),
        true,
        &[],
        &[],
        &[(STAR, 1.0), (AUTO, 1.0), (STAR, 2.0)],
        &[200.0, 100.0, 400.0],
        &[(0, 0, 10.0, 20.0), (0, 1, 100.0, 20.0), (0, 2, 10.0, 20.0)],
    );
    let second = construct_and_test_def_actual_size(
        size(700.0, 1000.0),
        false,
        &[],
        &[],
        &[(STAR, 1.0), (AUTO, 1.0), (STAR, 1.0)],
        &[14.0, 100.0, 14.0],
        &[(0, 0, 14.0, 20.0), (0, 1, 100.0, 20.0), (0, 2, 14.0, 20.0)],
    );
    for grid in [&first, &second] {
        assert_eq!(RowDefinitionCollection::size(&Grid::row_definitions(grid)), 0);
        assert_eq!(
            ColumnDefinitionCollection::size(&Grid::column_definitions(grid)),
            3
        );
    }
}

/// `Given_Grid_Def_ActualSize.When_Single_Row_Multiple_Star_And_Auto`
/// (Given_Grid_Def_ActualSize.cs:79-101): Uno marks this `[Ignore]` because its f64
/// implementation gives the 2* column 28 where UWP/WinUI gives 22; the WinUI f32 port asserts
/// the WinUI numbers.
#[test]
fn when_single_row_multiple_star_and_auto() {
    let grid = construct_and_test_def_actual_size(
        size(700.0, 1000.0),
        false,
        &[],
        &[],
        &[(STAR, 1.0), (AUTO, 1.0), (STAR, 2.0)],
        &[14.0, 100.0, 22.0],
        &[(0, 0, 14.0, 20.0), (0, 1, 100.0, 20.0), (0, 2, 22.0, 20.0)],
    );
    assert_eq!(
        ColumnDefinitionCollection::size(&Grid::column_definitions(&grid)),
        3
    );
}

/// `Given_Grid_Def_ActualSize.When_Single_Column_All_Auto`
/// (Given_Grid_Def_ActualSize.cs:104-134).
#[test]
fn when_single_column_all_auto() {
    let first = construct_and_test_def_actual_size(
        size(1000.0, 1000.0),
        false,
        &[(AUTO, 1.0), (AUTO, 1.0), (AUTO, 1.0)],
        &[100.0, 30.0, 222.0],
        &[],
        &[],
        &[(0, 0, 20.0, 100.0), (1, 0, 20.0, 30.0), (2, 0, 20.0, 222.0)],
    );
    let second = construct_and_test_def_actual_size(
        size(1000.0, 1000.0),
        false,
        &[(AUTO, 1.0), (AUTO, 1.0), (AUTO, 1.0)],
        &[222.0, 30.0, 0.0],
        &[],
        &[],
        &[(0, 0, 20.0, 100.0), (1, 0, 20.0, 30.0), (0, 0, 20.0, 222.0)],
    );
    for grid in [&first, &second] {
        assert_eq!(RowDefinitionCollection::size(&Grid::row_definitions(grid)), 3);
        assert_eq!(
            ColumnDefinitionCollection::size(&Grid::column_definitions(grid)),
            0
        );
    }
}

// --- Given_Grid_And_Min_Max.cs -----------------------------------------------------------

#[derive(Clone, Copy)]
struct MinMaxColumn {
    expected_width: f64,
    unit: GridUnitType,
    size: f64,
    min_width: Option<f64>,
    max_width: Option<f64>,
}

#[derive(Clone, Copy)]
struct MinMaxRow {
    expected_height: f64,
    unit: GridUnitType,
    size: f64,
    min_height: Option<f64>,
    max_height: Option<f64>,
}

fn construct_single_row_grid(columns: &[MinMaxColumn]) -> (Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let grid = Grid::create();
    let mut children = Vec::new();
    for (index, column) in columns.iter().enumerate() {
        let definition = add_column_minmax(
            &grid,
            grid_length(column.size, column.unit),
            column.min_width.unwrap_or(0.0),
            column.max_width.unwrap_or(f64::INFINITY),
        );
        let _ = definition;
        let child = border_with_alignments(
            if column.unit == GridUnitType::Auto {
                Some(column.size)
            } else {
                None
            },
            None,
            Some(HORIZONTAL_STRETCH),
            Some(VERTICAL_STRETCH),
        );
        set_attached(&child, PROP_GRID_COLUMN, index as i32);
        support::append_child(&grid, &child);
        children.push(child);
    }
    add_row(&grid, grid_length(50.0, GridUnitType::Pixel));
    (grid, children)
}

fn construct_single_column_grid(rows: &[MinMaxRow]) -> (Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let grid = Grid::create();
    let mut children = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        add_row_minmax(
            &grid,
            grid_length(row.size, row.unit),
            row.min_height.unwrap_or(0.0),
            row.max_height.unwrap_or(f64::INFINITY),
        );
        let child = border_with_alignments(
            None,
            if row.unit == GridUnitType::Auto {
                Some(row.size)
            } else {
                None
            },
            Some(HORIZONTAL_STRETCH),
            Some(VERTICAL_STRETCH),
        );
        set_attached(&child, PROP_GRID_ROW, index as i32);
        support::append_child(&grid, &child);
        children.push(child);
    }
    add_column(&grid, grid_length(50.0, GridUnitType::Pixel));
    (grid, children)
}

fn construct_and_test_single_row_grid(grid_width: f64, columns: &[MinMaxColumn]) -> Vec<f64> {
    let (grid, children) = construct_single_row_grid(columns);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, grid_width);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    assert_eq!(children.len(), columns.len());
    UIElement::measure(&grid, size(10000.0, 10000.0));
    let desired = UIElement::desired_size(&grid);
    UIElement::arrange(&grid, rect(0.0, 0.0, desired.width, desired.height));
    let mut actual = Vec::with_capacity(columns.len());
    for (index, column) in columns.iter().enumerate() {
        let width = f64::from(UIElement::render_size(&children[index]).width);
        assert_approx(width, column.expected_width, &format!("column {index} child ActualWidth"));
        actual.push(width);
    }
    actual
}

fn construct_and_test_single_column_grid(grid_height: f64, rows: &[MinMaxRow]) -> Vec<f64> {
    let (grid, children) = construct_single_column_grid(rows);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, grid_height);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    assert_eq!(children.len(), rows.len());
    UIElement::measure(&grid, size(10000.0, 10000.0));
    let desired = UIElement::desired_size(&grid);
    UIElement::arrange(&grid, rect(0.0, 0.0, desired.width, desired.height));
    let mut actual = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let height = f64::from(UIElement::render_size(&children[index]).height);
        assert_approx(height, row.expected_height, &format!("row {index} child ActualHeight"));
        actual.push(height);
    }
    actual
}

fn col(expected: f64, unit: GridUnitType, size: f64, min: Option<f64>, max: Option<f64>) -> MinMaxColumn {
    MinMaxColumn {
        expected_width: expected,
        unit,
        size,
        min_width: min,
        max_width: max,
    }
}

fn row(expected: f64, unit: GridUnitType, size: f64, min: Option<f64>, max: Option<f64>) -> MinMaxRow {
    MinMaxRow {
        expected_height: expected,
        unit,
        size,
        min_height: min,
        max_height: max,
    }
}

/// `Given_Grid_And_Min_Max.When_Max_Width_Star` (Given_Grid_And_Min_Max.cs:20-26).
#[test]
fn when_max_width_star() {
    let actual = construct_and_test_single_row_grid(
        400.0,
        &[
            col(60.0, STAR, 1.0, None, Some(60.0)),
            col(100.0, STAR, 1.0, None, Some(100.0)),
            col(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![60.0, 100.0, 40.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Max_Width_Star_2` (Given_Grid_And_Min_Max.cs:29-35).
#[test]
fn when_max_width_star_2() {
    let actual = construct_and_test_single_row_grid(
        400.0,
        &[
            col(100.0, STAR, 1.0, None, Some(100.0)),
            col(60.0, STAR, 1.0, None, Some(60.0)),
            col(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![100.0, 60.0, 40.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Max_Width_Star_3` (Given_Grid_And_Min_Max.cs:38-44).
#[test]
fn when_max_width_star_3() {
    let actual = construct_and_test_single_row_grid(
        400.0,
        &[
            col(100.0, STAR, 1.0, None, Some(100.0)),
            col(60.0, STAR, 1.0, None, Some(60.0)),
            col(240.0, STAR, 1.0, None, None),
        ],
    );
    assert_eq!(actual, vec![100.0, 60.0, 240.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Min_Width_Star` (Given_Grid_And_Min_Max.cs:47-53).
#[test]
fn when_min_width_star() {
    let actual = construct_and_test_single_row_grid(
        300.0,
        &[
            col(150.0, STAR, 1.0, Some(150.0), None),
            col(90.0, STAR, 1.0, Some(90.0), None),
            col(60.0, STAR, 1.0, None, None),
        ],
    );
    assert_eq!(actual, vec![150.0, 90.0, 60.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Min_And_Max_Width_Star` (Given_Grid_And_Min_Max.cs:56-62).
#[test]
fn when_min_and_max_width_star() {
    let actual = construct_and_test_single_row_grid(
        350.0,
        &[
            col(100.0, STAR, 1.0, None, Some(100.0)),
            col(210.0, STAR, 1.0, Some(60.0), None),
            col(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![100.0, 210.0, 40.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Min_And_Max_Width_Star_2` (Given_Grid_And_Min_Max.cs:65-71).
#[test]
fn when_min_and_max_width_star_2() {
    let actual = construct_and_test_single_row_grid(
        350.0,
        &[
            col(210.0, STAR, 1.0, Some(60.0), None),
            col(100.0, STAR, 1.0, None, Some(100.0)),
            col(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![210.0, 100.0, 40.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_All_Max_Width_Star` (Given_Grid_And_Min_Max.cs:74-83).
#[test]
fn when_all_max_width_star() {
    let actual = construct_and_test_single_row_grid(
        400.0,
        &[
            col(30.0, STAR, 1.0, None, Some(30.0)),
            col(20.0, STAR, 1.0, None, Some(20.0)),
            col(30.0, STAR, 1.0, None, Some(30.0)),
            col(20.0, STAR, 1.0, None, Some(20.0)),
            col(30.0, STAR, 1.0, None, Some(30.0)),
            col(20.0, STAR, 1.0, None, Some(20.0)),
        ],
    );
    assert_eq!(actual, vec![30.0, 20.0, 30.0, 20.0, 30.0, 20.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Max_Width_Auto` (Given_Grid_And_Min_Max.cs:86-91).
#[test]
fn when_max_width_auto() {
    let actual = construct_and_test_single_row_grid(
        350.0,
        &[
            col(70.0, AUTO, 70.0, None, Some(30.0)),
            col(60.0, AUTO, 60.0, None, None),
        ],
    );
    assert_eq!(actual, vec![70.0, 60.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Min_Width_Auto` (Given_Grid_And_Min_Max.cs:94-100).
#[test]
fn when_min_width_auto() {
    let actual = construct_and_test_single_row_grid(
        350.0,
        &[
            col(60.0, AUTO, 60.0, Some(100.0), None),
            col(180.0, STAR, 1.0, None, None),
            col(70.0, AUTO, 70.0, None, None),
        ],
    );
    assert_eq!(actual, vec![60.0, 180.0, 70.0], "arranged child widths");
}

/// `Given_Grid_And_Min_Max.When_Max_Height_Star` (Given_Grid_And_Min_Max.cs:103-109).
#[test]
fn when_max_height_star() {
    let actual = construct_and_test_single_column_grid(
        400.0,
        &[
            row(60.0, STAR, 1.0, None, Some(60.0)),
            row(100.0, STAR, 1.0, None, Some(100.0)),
            row(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![60.0, 100.0, 40.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Max_Height_Star_2` (Given_Grid_And_Min_Max.cs:112-118).
#[test]
fn when_max_height_star_2() {
    let actual = construct_and_test_single_column_grid(
        400.0,
        &[
            row(100.0, STAR, 1.0, None, Some(100.0)),
            row(60.0, STAR, 1.0, None, Some(60.0)),
            row(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![100.0, 60.0, 40.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Max_Height_Star_3` (Given_Grid_And_Min_Max.cs:121-127).
#[test]
fn when_max_height_star_3() {
    let actual = construct_and_test_single_column_grid(
        400.0,
        &[
            row(100.0, STAR, 1.0, None, Some(100.0)),
            row(60.0, STAR, 1.0, None, Some(60.0)),
            row(240.0, STAR, 1.0, None, None),
        ],
    );
    assert_eq!(actual, vec![100.0, 60.0, 240.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Min_Height_Star` (Given_Grid_And_Min_Max.cs:130-136).
#[test]
fn when_min_height_star() {
    let actual = construct_and_test_single_column_grid(
        300.0,
        &[
            row(150.0, STAR, 1.0, Some(150.0), None),
            row(90.0, STAR, 1.0, Some(90.0), None),
            row(60.0, STAR, 1.0, None, None),
        ],
    );
    assert_eq!(actual, vec![150.0, 90.0, 60.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Min_And_Max_Height_Star` (Given_Grid_And_Min_Max.cs:139-145).
#[test]
fn when_min_and_max_height_star() {
    let actual = construct_and_test_single_column_grid(
        350.0,
        &[
            row(100.0, STAR, 1.0, None, Some(100.0)),
            row(210.0, STAR, 1.0, Some(60.0), None),
            row(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![100.0, 210.0, 40.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Min_And_Max_Height_Star_2` (Given_Grid_And_Min_Max.cs:148-154).
#[test]
fn when_min_and_max_height_star_2() {
    let actual = construct_and_test_single_column_grid(
        350.0,
        &[
            row(210.0, STAR, 1.0, Some(60.0), None),
            row(100.0, STAR, 1.0, None, Some(100.0)),
            row(40.0, AUTO, 40.0, None, None),
        ],
    );
    assert_eq!(actual, vec![210.0, 100.0, 40.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_All_Max_Height_Star` (Given_Grid_And_Min_Max.cs:157-166).
#[test]
fn when_all_max_height_star() {
    let actual = construct_and_test_single_column_grid(
        400.0,
        &[
            row(30.0, STAR, 1.0, None, Some(30.0)),
            row(20.0, STAR, 1.0, None, Some(20.0)),
            row(30.0, STAR, 1.0, None, Some(30.0)),
            row(20.0, STAR, 1.0, None, Some(20.0)),
            row(30.0, STAR, 1.0, None, Some(30.0)),
            row(20.0, STAR, 1.0, None, Some(20.0)),
        ],
    );
    assert_eq!(actual, vec![30.0, 20.0, 30.0, 20.0, 30.0, 20.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Max_Height_Auto` (Given_Grid_And_Min_Max.cs:169-174).
#[test]
fn when_max_height_auto() {
    let actual = construct_and_test_single_column_grid(
        350.0,
        &[
            row(70.0, AUTO, 70.0, None, Some(30.0)),
            row(60.0, AUTO, 60.0, None, None),
        ],
    );
    assert_eq!(actual, vec![70.0, 60.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_Min_Height_Auto` (Given_Grid_And_Min_Max.cs:177-183).
#[test]
fn when_min_height_auto() {
    let actual = construct_and_test_single_column_grid(
        350.0,
        &[
            row(60.0, AUTO, 60.0, Some(100.0), None),
            row(180.0, STAR, 1.0, None, None),
            row(70.0, AUTO, 70.0, None, None),
        ],
    );
    assert_eq!(actual, vec![60.0, 180.0, 70.0], "arranged child heights");
}

/// `Given_Grid_And_Min_Max.When_SingleRow_And_MinWidth_And_Same_Width`
/// (Given_Grid_And_Min_Max.cs:186-199).
#[test]
fn when_single_row_and_min_width_and_same_width() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, AUTO));
    add_column_minmax(&sut, grid_length(1.0, STAR), 48.0, f64::INFINITY);
    let inner = fixed_border(343.0, 0.0);
    support::append_child(&sut, &inner);
    UIElement::measure(&sut, size(343.0, 979.0));
    assert_size(UIElement::desired_size(&sut), size(343.0, 0.0), "sut DesiredSize");
}

/// `Given_Grid_And_Min_Max.When_SingleColumn_And_MinHeight_And_Same_Height`
/// (Given_Grid_And_Min_Max.cs:202-215).
#[test]
fn when_single_column_and_min_height_and_same_height() {
    let sut = Grid::create();
    add_row(&sut, grid_length(1.0, AUTO));
    add_row_minmax(&sut, grid_length(1.0, STAR), 48.0, f64::INFINITY);
    let inner = fixed_border(0.0, 343.0);
    support::append_child(&sut, &inner);
    UIElement::measure(&sut, size(979.0, 343.0));
    assert_size(UIElement::desired_size(&sut), size(0.0, 343.0), "sut DesiredSize");
}

// --- Given_GridLayouting.cs translations (D-12: Uno's custom `View` uses a static vtable) ---

fn set_width(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, value);
}

fn set_height(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, value);
}

fn set_min_width(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_MINWIDTH, value);
}

fn set_min_height(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_MINHEIGHT, value);
}

fn set_max_width(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_MAXWIDTH, value);
}

fn set_max_height(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_MAXHEIGHT, value);
}

fn set_horizontal_alignment(element: &DependencyObject, value: i64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, value);
}

fn set_vertical_alignment(element: &DependencyObject, value: i64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, value);
}

fn set_margin(element: &DependencyObject, margin: Thickness) {
    support::set_thickness(element, PROP_FRAMEWORKELEMENT_MARGIN, margin);
}

fn child_count(grid: &DependencyObject) -> u32 {
    uno_element::Panel::children(grid)
        .map(|children| uno_element::UIElementCollection::size(&children))
        .unwrap_or(0)
}

fn thickness_all(value: f64) -> Thickness {
    Thickness {
        left: value,
        top: value,
        right: value,
        bottom: value,
    }
}

fn thickness4(left: f64, top: f64, right: f64, bottom: f64) -> Thickness {
    Thickness {
        left,
        top,
        right,
        bottom,
    }
}

fn assert_children(grid: &DependencyObject, expected: u32) {
    assert_eq!(child_count(grid), expected, "children count");
}

fn assert_arrange_passed(child: &DependencyObject, width: f32, height: f32, label: &str) {
    assert_size(passed_arrange(child), size(width, height), label);
}

fn assert_slot(child: &DependencyObject, x: f32, y: f32, width: f32, height: f32, label: &str) {
    assert_rect(slot_of(child), rect(x, y, width, height), label);
}

/// `Given_GridLayouting.When_Empty_And_MeasuredEmpty` (Given_GridLayouting.cs:53-66).
#[test]
fn when_empty_and_measured_empty() {
    let sut = Grid::create();
    UIElement::measure(&sut, SizeF::default());
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(&sut, RectF::default());
    assert_size(measured, SizeF::default(), "sut DesiredSize");
    assert_children(&sut, 0);
}

/// `Given_GridLayouting.When_Empty_And_Measured_Non_Empty` (Given_GridLayouting.cs:68-81).
#[test]
fn when_empty_and_measured_non_empty() {
    let sut = Grid::create();
    UIElement::measure(&sut, size(10.0, 10.0));
    let measured = UIElement::desired_size(&sut);
    UIElement::arrange(&sut, RectF::default());
    assert_size(measured, SizeF::default(), "sut DesiredSize");
    assert_children(&sut, 0);
}

/// `Given_GridLayouting.When_Grid_Has_One_Element` (Given_GridLayouting.cs:83-104).
#[test]
fn when_grid_has_one_element() {
    let sut = Grid::create();
    let child = view(Some(size(10.0, 10.0)));
    support::append_child(&sut, &child);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&child, 20.0, 20.0, "child arrange size");
    assert_slot(&child, 0.0, 0.0, 20.0, 20.0, "child slot");
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 1);
}

/// `When_Grid_Has_One_Element_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center`
/// (Given_GridLayouting.cs:106-137).
#[test]
fn when_grid_has_one_element_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center() {
    let sut = Grid::create();
    set_min_width(&sut, 40.0);
    set_min_height(&sut, 40.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    let child = view(None);
    set_width(&child, 20.0);
    set_height(&child, 20.0);
    support::append_child(&sut, &child);
    let measured = measure_arrange_full(&sut, size(60.0, 60.0));
    assert_arrange_passed(&child, 20.0, 20.0, "child arrange size");
    assert_slot(&child, 0.0, 0.0, 40.0, 40.0, "child slot");
    assert_offset(&child, 10.0, 10.0, "child offset");
    assert_size(measured, size(40.0, 40.0), "sut DesiredSize");
    assert_children(&sut, 1);
}

/// `When_Grid_Has_Two_Elements_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_And_Centered`
/// (Given_GridLayouting.cs:139-183).
#[test]
fn when_grid_has_two_elements_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 40.0);
    set_min_height(&sut, 40.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    let c1 = view(Some(size(20.0, 20.0)));
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(20.0, 20.0)));
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    let measured = measure_arrange_full(&sut, size(60.0, 60.0));
    assert_arrange_passed(&c1, 40.0, 40.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 40.0, 40.0, "c1 slot");
    assert_offset(&c1, 0.0, 0.0, "c1 offset");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 0.0, 0.0, 40.0, 40.0, "c2 slot");
    assert_offset(&c2, 10.0, 10.0, "c2 offset");
    assert_size(measured, size(40.0, 40.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_Grid_Has_One_Colums_And_One_Row_And_No_Size_Spec`
/// (Given_GridLayouting.cs:185-218).
#[test]
fn when_grid_has_one_colums_and_one_row_and_no_size_spec() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    support::append_child(&sut, &c2);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 0.0, 0.0, 20.0, 20.0, "c2 slot");
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_Grid_Has_Two_Colums_And_One_Row_And_No_Size_Spec`
/// (Given_GridLayouting.cs:220-259).
#[test]
fn when_grid_has_two_colums_and_one_row_and_no_size_spec() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(10.0, 10.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_COLUMN, 0);
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 10.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 10.0, 20.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 10.0, 0.0, 10.0, 20.0, "c2 slot");
    assert_size(measured, size(20.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `When_Grid_Has_Two_Colums_And_One_Row_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_And_Centered`
/// (Given_GridLayouting.cs:261-313).
#[test]
fn when_grid_has_two_colums_and_one_row_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_width(&c1, 20.0);
    set_height(&c1, 20.0);
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_width(&c2, 20.0);
    set_height(&c2, 20.0);
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_COLUMN, 0);
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 40.0, 80.0, "c1 slot");
    assert_offset(&c1, 10.0, 30.0, "c1 offset");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 40.0, 0.0, 40.0, 80.0, "c2 slot");
    assert_offset(&c2, 50.0, 30.0, "c2 offset");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `When_Grid_Has_Two_Colums_And_One_Row_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Stretch_And_Padding`
/// (Given_GridLayouting.cs:315-364).
#[test]
fn when_grid_has_two_colums_and_one_row_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_stretch_and_padding() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    support::set_thickness(&sut, PROP_GRID_PADDING, thickness4(10.0, 20.0, 10.0, 20.0));
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_STRETCH);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    let c1 = view(Some(size(20.0, 20.0)));
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(20.0, 20.0)));
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_COLUMN, 0);
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    let measured = measure_arrange_full(&sut, size(160.0, 160.0));
    assert_arrange_passed(&c1, 120.0, 40.0, "c1 arrange size");
    assert_slot(&c1, 10.0, 20.0, 120.0, 40.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 130.0, 20.0, 20.0, 40.0, "c2 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `When_Grid_Has_Two_Colums_And_One_Row_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_With_ColumnSpan_And_Centered`
/// (Given_GridLayouting.cs:366-418).
#[test]
fn when_grid_has_two_colums_and_one_row_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_with_column_span_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_width(&c1, 20.0);
    set_height(&c1, 20.0);
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 2);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_width(&c2, 20.0);
    set_height(&c2, 20.0);
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_COLUMN, 0);
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 80.0, 80.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 40.0, 0.0, 40.0, 80.0, "c2 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `When_Grid_Has_Two_Rows_And_One_Column_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_With_RowSpan_And_Centered`
/// (Given_GridLayouting.cs:420-471).
#[test]
fn when_grid_has_two_rows_and_one_column_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_with_row_span_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_width(&c1, 20.0);
    set_height(&c1, 20.0);
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    set_attached(&c1, PROP_GRID_ROWSPAN, 2);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_width(&c2, 20.0);
    set_height(&c2, 20.0);
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_ROW, 0);
    set_attached(&c2, PROP_GRID_ROW, 1);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 80.0, 80.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 0.0, 40.0, 80.0, 40.0, "c2 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `When_Grid_Has_Two_Rows_And_One_Column_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_And_Centered`
/// (Given_GridLayouting.cs:473-523).
#[test]
fn when_grid_has_two_rows_and_one_column_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_width(&c1, 20.0);
    set_height(&c1, 20.0);
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_width(&c2, 20.0);
    set_height(&c2, 20.0);
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_ROW, 0);
    set_attached(&c2, PROP_GRID_ROW, 1);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 80.0, 40.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 0.0, 40.0, 80.0, 40.0, "c2 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `When_Grid_Has_Two_Rows_And_One_Column_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Stretch_And_Padding`
/// (Given_GridLayouting.cs:525-576).
#[test]
fn when_grid_has_two_rows_and_one_column_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_stretch_and_padding() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    support::set_thickness(&sut, PROP_GRID_PADDING, thickness4(10.0, 20.0, 10.0, 20.0));
    set_vertical_alignment(&sut, VERTICAL_STRETCH);
    set_horizontal_alignment(&sut, HORIZONTAL_LEFT);
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    let c1 = view(None);
    set_width(&c1, 20.0);
    set_height(&c1, 20.0);
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_width(&c2, 20.0);
    set_height(&c2, 20.0);
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    support::append_child(&sut, &c2);
    set_attached(&c1, PROP_GRID_ROW, 0);
    set_attached(&c2, PROP_GRID_ROW, 1);
    let measured = measure_arrange_full(&sut, size(160.0, 160.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 10.0, 20.0, 60.0, 100.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 10.0, 120.0, 60.0, 20.0, "c2 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_Grid_Has_Two_Colums_And_Two_Rows_And_No_Size_Spec`
/// (Given_GridLayouting.cs:578-646).
#[test]
fn when_grid_has_two_colums_and_two_rows_and_no_size_spec() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(10.0, 10.0)));
    place(&c1, 0, 0, 1, 1);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    place(&c2, 0, 1, 1, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(10.0, 10.0)));
    place(&c3, 1, 0, 1, 1);
    support::append_child(&sut, &c3);
    let c4 = view(Some(size(10.0, 10.0)));
    place(&c4, 1, 1, 1, 1);
    support::append_child(&sut, &c4);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 10.0, 10.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 10.0, 10.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 10.0, "c2 arrange size");
    assert_slot(&c2, 10.0, 0.0, 10.0, 10.0, "c2 slot");
    assert_arrange_passed(&c3, 10.0, 10.0, "c3 arrange size");
    assert_slot(&c3, 0.0, 10.0, 10.0, 10.0, "c3 slot");
    assert_arrange_passed(&c4, 10.0, 10.0, "c4 arrange size");
    assert_slot(&c4, 10.0, 10.0, 10.0, 10.0, "c4 slot");
    assert_size(measured, size(20.0, 20.0), "sut DesiredSize");
    assert_children(&sut, 4);
}

/// `When_Grid_Has_Two_Colums_And_Two_Rows_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_And_Centered`
/// (Given_GridLayouting.cs:648-733).
#[test]
fn when_grid_has_two_colums_and_two_rows_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_min_width(&c1, 20.0);
    set_min_height(&c1, 20.0);
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    place(&c1, 0, 0, 1, 1);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_min_width(&c2, 20.0);
    set_min_height(&c2, 20.0);
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    place(&c2, 0, 1, 1, 1);
    support::append_child(&sut, &c2);
    let c3 = view(None);
    set_min_width(&c3, 20.0);
    set_min_height(&c3, 20.0);
    set_horizontal_alignment(&c3, HORIZONTAL_CENTER);
    set_vertical_alignment(&c3, VERTICAL_CENTER);
    place(&c3, 1, 0, 1, 1);
    support::append_child(&sut, &c3);
    let c4 = view(None);
    set_min_width(&c4, 20.0);
    set_min_height(&c4, 20.0);
    set_horizontal_alignment(&c4, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c4, VERTICAL_STRETCH);
    place(&c4, 1, 1, 1, 1);
    support::append_child(&sut, &c4);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 40.0, 40.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 40.0, 40.0, "c1 slot");
    assert_arrange_passed(&c2, 20.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 40.0, 0.0, 40.0, 40.0, "c2 slot");
    assert_arrange_passed(&c3, 20.0, 20.0, "c3 arrange size");
    assert_slot(&c3, 0.0, 40.0, 40.0, 40.0, "c3 slot");
    assert_arrange_passed(&c4, 40.0, 40.0, "c4 arrange size");
    assert_slot(&c4, 40.0, 40.0, 40.0, 40.0, "c4 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 4);
}

/// `Given_GridLayouting.When_Grid_Has_Two_Star_Uneven_Colums_And_One_Row`
/// (Given_GridLayouting.cs:735-780).
#[test]
fn when_grid_has_two_star_uneven_colums_and_one_row() {
    let sut = Grid::create();
    add_column(&sut, grid_length(2.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_min_width(&c1, 10.0);
    set_min_height(&c1, 10.0);
    place(&c1, 0, 0, 1, 1);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_min_width(&c2, 10.0);
    set_min_height(&c2, 10.0);
    place(&c2, 0, 1, 1, 1);
    support::append_child(&sut, &c2);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 13.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 13.0, 20.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 20.0, "c2 arrange size");
    assert_slot(&c2, 13.0, 0.0, 7.0, 20.0, "c2 slot");
    assert_size(measured, size(17.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_Grid_Has_One_Absolute_Column_And_One_Star_Column_And_One_Row`
/// (Given_GridLayouting.cs:782-829).
#[test]
fn when_grid_has_one_absolute_column_and_one_star_column_and_one_row() {
    let sut = Grid::create();
    add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_width(&c1, 10.0);
    set_height(&c1, 10.0);
    place(&c1, 0, 0, 1, 1);
    support::append_child(&sut, &c1);
    let c2 = view(None);
    set_width(&c2, 10.0);
    set_height(&c2, 10.0);
    place(&c2, 0, 1, 1, 1);
    support::append_child(&sut, &c2);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&c1), size(5.0, 10.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(10.0, 10.0), "c2 DesiredSize");
    assert_arrange_passed(&c1, 10.0, 10.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 5.0, 20.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 10.0, "c2 arrange size");
    assert_slot(&c2, 5.0, 0.0, 15.0, 20.0, "c2 slot");
    assert_size(measured, size(15.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 2);
}

fn selector_wide_then_small(s: SizeF) -> SizeF {
    if s.width > 10.0 {
        size(20.0, 5.0)
    } else {
        size(10.0, 10.0)
    }
}

fn selector_five_by_five(_s: SizeF) -> SizeF {
    size(5.0, 5.0)
}

/// `Given_GridLayouting.When_Grid_Has_One_Variable_Sized_Element_With_ColSpan_and_Three_Columns`
/// (Given_GridLayouting.cs:831-868).
#[test]
fn when_grid_has_one_variable_sized_element_with_col_span_and_three_columns() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view_with_selector(selector_wide_then_small);
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 2);
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(30.0, 30.0));
    assert_size(UIElement::desired_size(&sut), size(20.0, 5.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(20.0, 5.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 30.0, 30.0));
    assert_slot(&sut, 0.0, 0.0, 30.0, 30.0, "sut slot");
    assert_arrange_passed(&c1, 20.0, 30.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 20.0, 30.0, "c1 slot");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_Grid_Has_Two_Variable_Sized_Element_With_ColSpan_and_One_Auto_Columns`
/// (Given_GridLayouting.cs:870-923).
#[test]
fn when_grid_has_two_variable_sized_element_with_col_span_and_one_auto_columns() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view_with_selector(selector_wide_then_small);
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 2);
    let c2 = view_with_selector(selector_five_by_five);
    set_attached(&c2, PROP_GRID_ROW, 0);
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c1);
    support::append_child(&sut, &c2);
    UIElement::measure(&sut, size(30.0, 30.0));
    assert_size(UIElement::desired_size(&sut), size(18.0, 5.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(18.0, 5.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(5.0, 5.0), "c2 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 30.0, 30.0));
    assert_slot(&sut, 0.0, 0.0, 30.0, 30.0, "sut slot");
    assert_arrange_passed(&c1, 20.0, 30.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 18.0, 30.0, "c1 slot");
    assert_arrange_passed(&c2, 5.0, 30.0, "c2 arrange size");
    assert_slot(&c2, 13.0, 0.0, 5.0, 30.0, "c2 slot");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_Grid_Has_One_Element_With_ColSpan_and_Three_Columns`
/// (Given_GridLayouting.cs:925-956).
#[test]
fn when_grid_has_one_element_with_col_span_and_three_columns() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(10.0, 10.0)));
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 2);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 14.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 14.0, 20.0, "c1 slot");
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_Grid_Has_Three_Element_With_ColSpan_and_Four_Progressing_Columns`
/// (Given_GridLayouting.cs:958-1019).
#[test]
fn when_grid_has_three_element_with_col_span_and_four_progressing_columns() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(2.0, STAR));
    add_column(&sut, grid_length(3.0, STAR));
    add_column(&sut, grid_length(4.0, STAR));
    add_row(&sut, grid_length(10.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(11.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(12.0, GridUnitType::Pixel));
    let c1 = view(Some(size(10.0, 10.0)));
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 2);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    place(&c2, 1, 1, 1, 2);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(10.0, 10.0)));
    place(&c3, 2, 2, 1, 2);
    support::append_child(&sut, &c3);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(17.0, 20.0), "sut DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_arrange_passed(&c1, 10.0, 10.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 6.0, 10.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 11.0, "c2 arrange size");
    assert_slot(&c2, 2.0, 10.0, 10.0, 11.0, "c2 slot");
    assert_arrange_passed(&c3, 14.0, 12.0, "c3 arrange size");
    assert_slot(&c3, 6.0, 21.0, 14.0, 12.0, "c3 slot");
    assert_children(&sut, 3);
}

/// `Given_GridLayouting.When_Grid_Has_One_Element_With_ColSpan_and_RowSpan_and_Three_Columns`
/// (Given_GridLayouting.cs:1021-1057).
#[test]
fn when_grid_has_one_element_with_col_span_and_row_span_and_three_columns() {
    let sut = Grid::create();
    for _ in 0..3 {
        add_column(&sut, grid_length(1.0, STAR));
        add_row(&sut, grid_length(1.0, STAR));
    }
    let c1 = view(Some(size(10.0, 10.0)));
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 2);
    set_attached(&c1, PROP_GRID_ROWSPAN, 2);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 14.0, 14.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 14.0, 14.0, "c1 slot");
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_Grid_Has_One_Element_With_ColSpan_and_RowSpan_and_Three_Columns_And_Middle`
/// (Given_GridLayouting.cs:1059-1094).
#[test]
fn when_grid_has_one_element_with_col_span_and_row_span_and_three_columns_and_middle() {
    let sut = Grid::create();
    for _ in 0..3 {
        add_column(&sut, grid_length(1.0, STAR));
        add_row(&sut, grid_length(1.0, STAR));
    }
    let c1 = view(Some(size(10.0, 10.0)));
    place(&c1, 1, 1, 2, 2);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 13.0, 13.0, "c1 arrange size");
    assert_slot(&c1, 7.0, 7.0, 13.0, 13.0, "c1 slot");
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_Grid_Has_One_Element_With_ColSpan_Overflow_and_Three_Columns`
/// (Given_GridLayouting.cs:1096-1127).
#[test]
fn when_grid_has_one_element_with_col_span_overflow_and_three_columns() {
    let sut = Grid::create();
    for _ in 0..3 {
        add_column(&sut, grid_length(1.0, STAR));
    }
    let c1 = view(Some(size(10.0, 10.0)));
    set_attached(&c1, PROP_GRID_COLUMNSPAN, 4);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_arrange_passed(&c1, 20.0, 20.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_Grid_RowCollection_Changes` (Given_GridLayouting.cs:1129-1165).
#[test]
fn when_grid_row_collection_changes() {
    let sut = Grid::create();
    let child = view(Some(size(10.0, 10.0)));
    set_attached(&child, PROP_GRID_ROW, 1);
    support::append_child(&sut, &child);
    let available = size(20.0, 20.0);
    UIElement::measure(&sut, available);
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_arrange_passed(&child, 20.0, 20.0, "child arrange size before defs");
    assert_slot(&child, 0.0, 0.0, 20.0, 20.0, "child slot before defs");

    let _row1 = add_row(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(1.0, AUTO));
    UIElement::measure(&sut, available);
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_arrange_passed(&child, 20.0, 10.0, "child arrange size after defs");
    assert_slot(&child, 0.0, 5.0, 20.0, 10.0, "child slot after defs");

    // Changing a definition's Height invalidates the Grid's measure.
    set_grid_length(&_row1, PROP_ROWDEFINITION_HEIGHT, grid_length(10.0, GridUnitType::Pixel));
    UIElement::measure(&sut, available);
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&child, 0.0, 10.0, 20.0, 10.0, "child slot after height change");
}

/// `Given_GridLayouting.When_Grid_ColumnCollection_Changes` (Given_GridLayouting.cs:1178-1213).
#[test]
fn when_grid_column_collection_changes() {
    let sut = Grid::create();
    let child = view(Some(size(10.0, 10.0)));
    set_attached(&child, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &child);
    UIElement::measure(&sut, size(20.0, 20.0));
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_arrange_passed(&child, 20.0, 20.0, "child arrange size before defs");
    assert_slot(&child, 0.0, 0.0, 20.0, 20.0, "child slot before defs");

    let _col1 = add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(1.0, AUTO));
    UIElement::measure(&sut, size(20.0, 20.0));
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_arrange_passed(&child, 10.0, 20.0, "child arrange size after defs");
    assert_slot(&child, 5.0, 0.0, 10.0, 20.0, "child slot after defs");

    set_grid_length(&_col1, PROP_COLUMNDEFINITION_WIDTH, grid_length(10.0, GridUnitType::Pixel));
    UIElement::measure(&sut, size(20.0, 20.0));
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&child, 10.0, 0.0, 10.0, 20.0, "child slot after width change");
}

/// `Given_GridLayouting.When_Grid_Column_Min_MaxWidth_Changes` (Given_GridLayouting.cs:1226-1264).
#[test]
fn when_grid_column_min_max_width_changes() {
    let sut = Grid::create();
    UIElement::measure(&sut, size(20.0, 20.0));
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    let column1 = add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    UIElement::measure(&sut, size(20.0, 20.0));
    add_column(&sut, grid_length(1.0, AUTO));
    support::set_f64(&column1, PROP_COLUMNDEFINITION_MAXWIDTH, 22.0);
    UIElement::measure(&sut, size(20.0, 20.0));
    support::set_f64(&column1, PROP_COLUMNDEFINITION_MAXWIDTH, 23.0);
    support::set_f64(&column1, PROP_COLUMNDEFINITION_MINWIDTH, 5.0);
    UIElement::measure(&sut, size(20.0, 20.0));
    support::set_f64(&column1, PROP_COLUMNDEFINITION_MINWIDTH, 6.0);
    UIElement::measure(&sut, size(20.0, 20.0));
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_approx(ColumnDefinition::actual_width(&column1), 6.0, "column1 ActualWidth");
}

/// `Given_GridLayouting.When_Grid_Has_Two_Columns_And_VerticalAlignment_Top`
/// (Given_GridLayouting.cs:1266-1299).
#[test]
fn when_grid_has_two_columns_and_vertical_alignment_top() {
    let sut = Grid::create();
    set_vertical_alignment(&sut, VERTICAL_TOP);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let child = view(Some(size(10.0, 10.0)));
    support::append_child(&sut, &child);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_arrange_passed(&child, 10.0, 10.0, "child arrange size");
    assert_slot(&child, 0.0, 0.0, 10.0, 10.0, "child slot");
    assert_children(&sut, 1);
}

/// `When_Grid_Has_Two_StarColums_One_Variable_Column_And_Two_StarRows_One_Variable_Row_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_And_Centered`
/// (Given_GridLayouting.cs:1301-1362).
#[test]
fn when_grid_has_two_star_colums_one_variable_column_and_two_star_rows_one_variable_row_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_and_centered() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    place(&c1, 0, 0, 1, 1);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    place(&c2, 1, 1, 1, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c3, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c3, VERTICAL_STRETCH);
    place(&c3, 2, 1, 1, 1);
    support::append_child(&sut, &c3);
    let c4 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c4, HORIZONTAL_CENTER);
    set_vertical_alignment(&c4, VERTICAL_CENTER);
    place(&c4, 2, 2, 1, 1);
    support::append_child(&sut, &c4);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 35.0, 35.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 35.0, 35.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 10.0, "c2 arrange size");
    assert_slot(&c2, 35.0, 35.0, 10.0, 10.0, "c2 slot");
    assert_arrange_passed(&c3, 10.0, 35.0, "c3 arrange size");
    assert_slot(&c3, 35.0, 45.0, 10.0, 35.0, "c3 slot");
    assert_arrange_passed(&c4, 10.0, 10.0, "c4 arrange size");
    assert_slot(&c4, 45.0, 45.0, 35.0, 35.0, "c4 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 4);
}

/// `When_Grid_Has_Two_StarColums_One_Variable_Column_And_Two_StarRows_One_Variable_Row_And_MinWidth_MinHeight_VerticalAlignment_Top_HorizontalAlignment_Center_And_Child_Stretched_And_Centered_With_RowSpan_And_ColumnSpan`
/// (Given_GridLayouting.cs:1364-1445).
#[test]
fn when_grid_has_two_star_colums_one_variable_column_and_two_star_rows_one_variable_row_and_min_width_min_height_vertical_alignment_top_horizontal_alignment_center_and_child_stretched_and_centered_with_row_span_and_column_span() {
    let sut = Grid::create();
    set_min_width(&sut, 80.0);
    set_min_height(&sut, 80.0);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    set_horizontal_alignment(&sut, HORIZONTAL_CENTER);
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    place(&c1, 0, 0, 1, 2);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c2, HORIZONTAL_CENTER);
    set_vertical_alignment(&c2, VERTICAL_CENTER);
    place(&c2, 0, 2, 1, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c3, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c3, VERTICAL_STRETCH);
    place(&c3, 1, 0, 2, 1);
    support::append_child(&sut, &c3);
    let c4 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c4, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c4, VERTICAL_STRETCH);
    place(&c4, 1, 1, 1, 2);
    support::append_child(&sut, &c4);
    let c5 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c5, HORIZONTAL_CENTER);
    set_vertical_alignment(&c5, VERTICAL_CENTER);
    place(&c5, 2, 1, 1, 2);
    support::append_child(&sut, &c5);
    let c6 = view(Some(size(10.0, 10.0)));
    set_horizontal_alignment(&c6, HORIZONTAL_CENTER);
    set_vertical_alignment(&c6, VERTICAL_CENTER);
    place(&c6, 1, 1, 1, 1);
    support::append_child(&sut, &c6);
    let measured = measure_arrange_full(&sut, size(100.0, 100.0));
    assert_arrange_passed(&c1, 45.0, 35.0, "c1 arrange size");
    assert_slot(&c1, 0.0, 0.0, 45.0, 35.0, "c1 slot");
    assert_arrange_passed(&c2, 10.0, 10.0, "c2 arrange size");
    assert_slot(&c2, 45.0, 0.0, 35.0, 35.0, "c2 slot");
    assert_arrange_passed(&c3, 35.0, 45.0, "c3 arrange size");
    assert_slot(&c3, 0.0, 35.0, 35.0, 45.0, "c3 slot");
    assert_arrange_passed(&c4, 45.0, 10.0, "c4 arrange size");
    assert_slot(&c4, 35.0, 35.0, 45.0, 10.0, "c4 slot");
    assert_arrange_passed(&c5, 10.0, 10.0, "c5 arrange size");
    assert_slot(&c5, 35.0, 45.0, 45.0, 35.0, "c5 slot");
    assert_arrange_passed(&c6, 10.0, 10.0, "c6 arrange size");
    assert_slot(&c6, 35.0, 35.0, 10.0, 10.0, "c6 slot");
    assert_size(measured, size(80.0, 80.0), "sut DesiredSize");
    assert_children(&sut, 6);
}

/// `Given_GridLayouting.When_Row_Out_Of_Range` (Given_GridLayouting.cs:1447-1473).
#[test]
fn when_row_out_of_range() {
    let sut = Grid::create();
    add_row(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    let c1 = view(Some(size(100.0, 100.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(100.0, 100.0)));
    set_attached(&c2, PROP_GRID_ROW, 3);
    support::append_child(&sut, &c2);
    let measured = measure_arrange_full(&sut, size(100.0, 1000.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&sut, 0.0, 0.0, 100.0, 1000.0, "sut slot");
}

/// `Given_GridLayouting.When_Column_Out_Of_Range` (Given_GridLayouting.cs:1475-1499).
#[test]
fn when_column_out_of_range() {
    let sut = Grid::create();
    add_row(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(5.0, GridUnitType::Pixel));
    let c1 = view(Some(size(100.0, 100.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(100.0, 100.0)));
    set_attached(&c2, PROP_GRID_COLUMN, 3);
    support::append_child(&sut, &c2);
    UIElement::measure(&sut, size(10.0, 10.0));
    assert_size(UIElement::desired_size(&sut), size(10.0, 10.0), "sut DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 10.0, 10.0));
}

/// `Given_GridLayouting.When_RowSpan_Out_Of_Range` (Given_GridLayouting.cs:1501-1525).
#[test]
fn when_row_span_out_of_range() {
    let sut = Grid::create();
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(100.0, 100.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(100.0, 100.0)));
    place(&c2, 1, 0, 3, 1);
    support::append_child(&sut, &c2);
    measure_assert_and_arrange(&sut, size(100.0, 1000.0), size(100.0, 200.0));
}

fn measure_assert_and_arrange(
    sut: &Strong<DependencyObject>,
    available: SizeF,
    expected: SizeF,
) {
    UIElement::measure(sut, available);
    assert_size(UIElement::desired_size(sut), expected, "sut DesiredSize");
    UIElement::arrange(sut, rect(0.0, 0.0, available.width, available.height));
}

/// `Given_GridLayouting.When_ColumnSpan_Out_Of_Range` (Given_GridLayouting.cs:1527-1551).
#[test]
fn when_column_span_out_of_range() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(100.0, 100.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(100.0, 100.0)));
    place(&c2, 0, 1, 1, 3);
    support::append_child(&sut, &c2);
    measure_assert_and_arrange(&sut, size(1000.0, 100.0), size(200.0, 100.0));
}

/// `Given_GridLayouting.When_Clear_ColumnDefinitions` (Given_GridLayouting.cs:1553-1563).
#[test]
fn when_clear_column_definitions() {
    let sut = Grid::create();
    let columns = Grid::column_definitions(&sut);
    ColumnDefinitionCollection::clear(&columns).expect("clear");
    add_column(&sut, grid_length(1.0, AUTO));
    ColumnDefinitionCollection::clear(&columns).expect("clear");
    assert_eq!(ColumnDefinitionCollection::size(&columns), 0);
}

/// `Given_GridLayouting.When_Clear_RowDefinitions` (Given_GridLayouting.cs:1565-1577).
#[test]
fn when_clear_row_definitions() {
    let sut = Grid::create();
    add_row(&sut, grid_length(1.0, AUTO));
    let rows = Grid::row_definitions(&sut);
    RowDefinitionCollection::clear(&rows).expect("clear");
    assert_eq!(RowDefinitionCollection::size(&rows), 0);
}

/// `Given_GridLayouting.When_Zero_Star_Size` (Given_GridLayouting.cs:1579-1604).
#[test]
fn when_zero_star_size() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(0.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, AUTO));
    for (col_index, row_index) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let border = fixed_border(50.0, 50.0);
        place(&border, row_index, col_index, 1, 1);
        support::append_child(&sut, &border);
    }
    UIElement::measure(&sut, size(800.0, 800.0));
    assert_size(UIElement::desired_size(&sut), size(50.0, 100.0), "sut DesiredSize");
}

/// `Given_GridLayouting.When_RowSpan_Reuse` (Given_GridLayouting.cs:1606-1644).
#[test]
fn when_row_span_reuse() {
    let sut = uno_element::StackPanel::create();
    let top_level = Grid::create();
    support::append_child(&sut, &top_level);
    add_row(&top_level, grid_length(1.0, AUTO));
    add_row(&top_level, grid_length(10.0, GridUnitType::Pixel));
    add_row(&top_level, grid_length(1.0, AUTO));
    add_row(&top_level, grid_length(10.0, GridUnitType::Pixel));
    add_column(&top_level, grid_length(1.0, AUTO));
    add_column_minmax(&top_level, grid_length(12.0, GridUnitType::Pixel), 0.0, 12.0);
    add_column(&top_level, grid_length(12.0, GridUnitType::Pixel));
    add_column(&top_level, grid_length(1.0, AUTO));
    add_column(&top_level, grid_length(1.0, STAR));

    let spacer = Grid::create();
    set_margin(&spacer, thickness4(0.0, 5.0, 0.0, 5.0));
    support::append_child(&top_level, &spacer);
    place(&spacer, 1, 0, 3, 3);

    let knob = Grid::create();
    set_horizontal_alignment(&knob, HORIZONTAL_LEFT);
    set_width(&knob, 20.0);
    set_height(&knob, 20.0);
    set_attached(&spacer, PROP_GRID_ROW, 2);
    support::append_child(&top_level, &knob);

    UIElement::measure(&sut, size(800.0, 800.0));
    assert_size(UIElement::desired_size(&knob), size(20.0, 20.0), "knob DesiredSize");
}

/// `Given_GridLayouting.When_One_Child_With_Margin_5` (Given_GridLayouting.cs:1646-1684).
#[test]
fn when_one_child_with_margin_5() {
    let sut = Grid::create();
    let c1 = view(None);
    set_margin(&c1, thickness_all(5.0));
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(10.0, 10.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(10.0, 10.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&sut, 0.0, 0.0, 20.0, 20.0, "sut slot");
    assert_arrange_passed(&c1, 10.0, 10.0, "c1 arrange size");
    assert_size(passed_measure(&c1), size(10.0, 10.0), "c1 measure size");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_Margin_1234` (Given_GridLayouting.cs:1686-1728).
#[test]
fn when_one_child_with_margin_1234() {
    let sut = Grid::create();
    support::set_thickness(&sut, PROP_GRID_PADDING, thickness_all(2.0));
    let c1 = view(None);
    set_margin(&c1, thickness4(1.0, 2.0, 3.0, 4.0));
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(8.0, 10.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(4.0, 6.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&sut, 0.0, 0.0, 20.0, 20.0, "sut slot");
    assert_arrange_passed(&c1, 12.0, 10.0, "c1 arrange size");
    assert_size(passed_measure(&c1), size(12.0, 10.0), "c1 measure size");
    assert_slot(&c1, 2.0, 2.0, 16.0, 16.0, "c1 slot");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_Margin_1234_Size8`
/// (Given_GridLayouting.cs:1730-1783).
#[test]
fn when_one_child_with_margin_1234_size8() {
    let sut = Grid::create();
    support::set_thickness(&sut, PROP_GRID_PADDING, thickness_all(2.0));
    let c1 = view(None);
    set_margin(&c1, thickness4(1.0, 2.0, 3.0, 4.0));
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(8.0, 8.0));
    assert_size(UIElement::desired_size(&sut), size(8.0, 8.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(4.0, 4.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 8.0, 8.0));
    assert_slot(&sut, 0.0, 0.0, 8.0, 8.0, "sut slot");
    assert_size(passed_arrange(&c1), SizeF::default(), "c1 arrange size");
    assert_size(passed_measure(&c1), SizeF::default(), "c1 measure size");
    assert_slot(&c1, 2.0, 2.0, 4.0, 4.0, "c1 slot");
    assert_children(&sut, 1);
}

fn assert_margin_center_case(vertical_alignment: i64) {
    let sut = Grid::create();
    let c1 = view(None);
    set_margin(&c1, thickness4(0.0, 0.0, 0.0, 30.0));
    set_horizontal_alignment(&c1, HORIZONTAL_CENTER);
    set_vertical_alignment(&c1, vertical_alignment);
    set_height(&c1, 10.0);
    set_width(&c1, 10.0);
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(10.0, 20.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(10.0, 20.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 50.0, 50.0));
    assert_arrange_passed(&c1, 10.0, 10.0, "c1 arrange size");
    assert_size(passed_measure(&c1), size(10.0, 10.0), "c1 measure size");
    assert_slot(&c1, 0.0, 0.0, 50.0, 50.0, "c1 slot");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_Margin_Center_And_Center`
/// (Given_GridLayouting.cs:1785-1836).
#[test]
fn when_one_child_with_margin_center_and_center() {
    assert_margin_center_case(VERTICAL_CENTER);
}

/// `Given_GridLayouting.When_One_Child_With_Margin_Center_And_Bottom`
/// (Given_GridLayouting.cs:1838-1893).
#[test]
fn when_one_child_with_margin_center_and_bottom() {
    assert_margin_center_case(VERTICAL_BOTTOM);
}

/// `Given_GridLayouting.When_One_Child_With_Margin_Center_And_Top`
/// (Given_GridLayouting.cs:1895-1943).
#[test]
fn when_one_child_with_margin_center_and_top() {
    assert_margin_center_case(VERTICAL_TOP);
}

/// `Given_GridLayouting.When_One_Fixed_Size_Child_With_Margin_Right_And_Stretch`
/// (Given_GridLayouting.cs:1945-1984).
#[test]
fn when_one_fixed_size_child_with_margin_right_and_stretch() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(None);
    set_margin(&c1, thickness4(0.0, 0.0, 50.0, 0.0));
    set_horizontal_alignment(&c1, HORIZONTAL_STRETCH);
    set_vertical_alignment(&c1, VERTICAL_STRETCH);
    set_height(&c1, 50.0);
    set_width(&c1, 50.0);
    place(&c1, 0, 1, 1, 1);
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(300.0, 300.0));
    assert_size(UIElement::desired_size(&sut), size(100.0, 50.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(100.0, 50.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 300.0, 300.0));
    assert_slot(&c1, 100.0, 0.0, 100.0, 300.0, "c1 slot");
    assert_arrange_passed(&c1, 50.0, 50.0, "c1 arrange size");
    assert_size(passed_measure(&c1), size(50.0, 50.0), "c1 measure size");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Auto_Columns_and_one_star_and_two_children`
/// (Given_GridLayouting.cs:1999-2027).
#[test]
fn when_one_auto_columns_and_one_star_and_two_children() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(5.0, 5.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c2);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(15.0, 10.0), "sut DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 5.0, 20.0, "c1 slot");
    assert_slot(&c2, 5.0, 0.0, 15.0, 20.0, "c2 slot");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_Two_Auto_Columns_two_children` (Given_GridLayouting.cs:2029-2057).
#[test]
fn when_two_auto_columns_two_children() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, AUTO));
    let c1 = view(Some(size(5.0, 5.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c2);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(15.0, 10.0), "sut DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 5.0, 20.0, "c1 slot");
    assert_slot(&c2, 5.0, 0.0, 10.0, 20.0, "c2 slot");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_One_Auto_and_one_abs_and_one_star_and_three_children`
/// (Given_GridLayouting.cs:2059-2097).
#[test]
fn when_one_auto_and_one_abs_and_one_star_and_three_children() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(6.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(5.0, 5.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(10.0, 10.0)));
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(10.0, 7.0)));
    set_attached(&c3, PROP_GRID_COLUMN, 2);
    support::append_child(&sut, &c3);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(20.0, 10.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(5.0, 5.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(6.0, 10.0), "c2 DesiredSize");
    assert_size(UIElement::desired_size(&c3), size(9.0, 7.0), "c3 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 5.0, 20.0, "c1 slot");
    assert_slot(&c2, 5.0, 0.0, 6.0, 20.0, "c2 slot");
    assert_slot(&c3, 11.0, 0.0, 9.0, 20.0, "c3 slot");
    assert_children(&sut, 3);
}

/// `Given_GridLayouting.When_Nine_grid_and_one_auto_cell_and_three_children`
/// (Given_GridLayouting.cs:2099-2143).
#[test]
fn when_nine_grid_and_one_auto_cell_and_three_children() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(5.0, 5.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(3.0, 4.0)));
    place(&c2, 1, 1, 1, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(8.0, 9.0)));
    place(&c3, 2, 2, 1, 1);
    support::append_child(&sut, &c3);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(16.0, 17.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(5.0, 5.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(3.0, 4.0), "c2 DesiredSize");
    assert_size(UIElement::desired_size(&c3), size(8.0, 8.0), "c3 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 9.0, 8.0, "c1 slot");
    assert_slot(&c2, 9.0, 8.0, 3.0, 4.0, "c2 slot");
    assert_slot(&c3, 12.0, 12.0, 8.0, 8.0, "c3 slot");
    assert_children(&sut, 3);
}

/// `Given_GridLayouting.When_Quad_two_auto_and_four_children`
/// (Given_GridLayouting.cs:2145-2190).
#[test]
fn when_quad_two_auto_and_four_children() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, STAR));
    let c1 = view(Some(size(3.0, 4.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(4.0, 5.0)));
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(6.0, 7.0)));
    set_attached(&c3, PROP_GRID_ROW, 1);
    support::append_child(&sut, &c3);
    let c4 = view(Some(size(8.0, 9.0)));
    place(&c4, 1, 1, 1, 1);
    support::append_child(&sut, &c4);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(14.0, 14.0), "sut DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 12.0, 5.0, "c1 slot");
    assert_slot(&c2, 12.0, 0.0, 8.0, 5.0, "c2 slot");
    assert_slot(&c3, 0.0, 5.0, 12.0, 15.0, "c3 slot");
    assert_slot(&c4, 12.0, 5.0, 8.0, 15.0, "c4 slot");
    assert_children(&sut, 4);
}

/// `Given_GridLayouting.When_Nine_grid_and_one_auto_cell_and_four_children`
/// (Given_GridLayouting.cs:2192-2243).
#[test]
fn when_nine_grid_and_one_auto_cell_and_four_children() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    let c1 = view(Some(size(5.0, 5.0)));
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(3.0, 4.0)));
    place(&c2, 1, 1, 1, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(8.0, 9.0)));
    place(&c3, 2, 2, 1, 1);
    support::append_child(&sut, &c3);
    let c4 = view(Some(size(5.0, 5.0)));
    place(&c4, 1, 0, 1, 1);
    support::append_child(&sut, &c4);
    UIElement::measure(&sut, size(20.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(16.0, 19.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(5.0, 5.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(3.0, 4.0), "c2 DesiredSize");
    assert_size(UIElement::desired_size(&c3), size(8.0, 9.0), "c3 DesiredSize");
    assert_size(UIElement::desired_size(&c4), size(5.0, 5.0), "c4 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 9.0, 6.0, "c1 slot");
    assert_slot(&c2, 9.0, 6.0, 3.0, 5.0, "c2 slot");
    assert_slot(&c3, 12.0, 11.0, 8.0, 9.0, "c3 slot");
    assert_slot(&c4, 0.0, 6.0, 9.0, 5.0, "c4 slot");
    assert_children(&sut, 4);
}

/// `Given_GridLayouting.When_Three_Rows_One_Auto_Two_Fixed_And_Row_Span_Full`
/// (Given_GridLayouting.cs:2245-2284).
#[test]
fn when_three_rows_one_auto_two_fixed_and_row_span_full() {
    let sut = Grid::create();
    set_height(&sut, 44.0);
    add_row(&sut, grid_length(18.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(18.0, GridUnitType::Pixel));
    let c1 = view(Some(size(0.0, 10.0)));
    set_attached(&c1, PROP_GRID_ROW, 1);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(30.0, 0.0)));
    set_attached(&c2, PROP_GRID_ROW, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(8.0, 24.0)));
    set_attached(&c3, PROP_GRID_ROWSPAN, 3);
    support::append_child(&sut, &c3);
    UIElement::measure(&sut, size(100.0, 44.0));
    assert_size(UIElement::desired_size(&sut), size(30.0, 44.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(0.0, 10.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(30.0, 0.0), "c2 DesiredSize");
    assert_size(UIElement::desired_size(&c3), size(8.0, 24.0), "c3 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 44.0));
    assert_slot(&c1, 0.0, 18.0, 30.0, 10.0, "c1 slot");
    assert_slot(&c2, 0.0, 18.0, 30.0, 10.0, "c2 slot");
    assert_slot(&c3, 0.0, 0.0, 30.0, 46.0, "c3 slot");
    assert_children(&sut, 3);
}

/// `Given_GridLayouting.When_Three_Colums_One_Auto_Two_Fixed_And_Column_Span_Full`
/// (Given_GridLayouting.cs:2286-2325).
#[test]
fn when_three_colums_one_auto_two_fixed_and_column_span_full() {
    let sut = Grid::create();
    set_width(&sut, 44.0);
    add_column(&sut, grid_length(18.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(18.0, GridUnitType::Pixel));
    let c1 = view(Some(size(10.0, 0.0)));
    set_attached(&c1, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(0.0, 30.0)));
    set_attached(&c2, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c2);
    let c3 = view(Some(size(24.0, 8.0)));
    set_attached(&c3, PROP_GRID_COLUMNSPAN, 3);
    support::append_child(&sut, &c3);
    UIElement::measure(&sut, size(44.0, 100.0));
    assert_size(UIElement::desired_size(&sut), size(44.0, 30.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(10.0, 0.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(0.0, 30.0), "c2 DesiredSize");
    assert_size(UIElement::desired_size(&c3), size(24.0, 8.0), "c3 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 44.0, 20.0));
    assert_slot(&c1, 18.0, 0.0, 10.0, 30.0, "c1 slot");
    assert_slot(&c2, 18.0, 0.0, 10.0, 30.0, "c2 slot");
    assert_slot(&c3, 0.0, 0.0, 46.0, 30.0, "c3 slot");
    assert_children(&sut, 3);
}

/// `Given_GridLayouting.When_One_Child_With_VerticalTopAlignment_and_Fixed_Height`
/// (Given_GridLayouting.cs:2327-2353).
#[test]
fn when_one_child_with_vertical_top_alignment_and_fixed_height() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_height(&c1, 10.0);
    set_vertical_alignment(&c1, VERTICAL_TOP);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_size(UIElement::render_size(&c1), size(20.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_VerticalBottomAlignment_and_Fixed_Height`
/// (Given_GridLayouting.cs:2355-2382).
#[test]
fn when_one_child_with_vertical_bottom_alignment_and_fixed_height() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_height(&c1, 10.0);
    set_vertical_alignment(&c1, VERTICAL_BOTTOM);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 0.0, 10.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(20.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_VerticalCenterAlignment_and_Fixed_Height`
/// (Given_GridLayouting.cs:2384-2412).
#[test]
fn when_one_child_with_vertical_center_alignment_and_fixed_height() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_height(&c1, 10.0);
    set_vertical_alignment(&c1, VERTICAL_CENTER);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 0.0, 5.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(20.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_HorizontalLeftAlignment_and_Fixed_Width`
/// (Given_GridLayouting.cs:2414-2441).
#[test]
fn when_one_child_with_horizontal_left_alignment_and_fixed_width() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_width(&c1, 10.0);
    set_horizontal_alignment(&c1, HORIZONTAL_LEFT);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 0.0, 0.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(10.0, 20.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_HorizontalRightAlignment_and_Fixed_Width`
/// (Given_GridLayouting.cs:2443-2471).
#[test]
fn when_one_child_with_horizontal_right_alignment_and_fixed_width() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_width(&c1, 10.0);
    set_horizontal_alignment(&c1, HORIZONTAL_RIGHT);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 10.0, 0.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(10.0, 20.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_HorizontalCenterAlignment_and_Fixed_Width`
/// (Given_GridLayouting.cs:2473-2502).
#[test]
fn when_one_child_with_horizontal_center_alignment_and_fixed_width() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_width(&c1, 10.0);
    set_horizontal_alignment(&c1, HORIZONTAL_CENTER);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 5.0, 0.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(10.0, 20.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_VerticalTopAlignment_and_Variable_Height`
/// (Given_GridLayouting.cs:2504-2530).
#[test]
fn when_one_child_with_vertical_top_alignment_and_variable_height() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_vertical_alignment(&c1, VERTICAL_TOP);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_size(UIElement::render_size(&c1), size(20.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_VerticalCenterAlignment_and_Variable_Height`
/// (Given_GridLayouting.cs:2532-2559).
#[test]
fn when_one_child_with_vertical_center_alignment_and_variable_height() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_vertical_alignment(&c1, VERTICAL_CENTER);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 0.0, 5.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(20.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_HorizontalStretchAlignment_and_MaxWidth`
/// (Given_GridLayouting.cs:2561-2587).
#[test]
fn when_one_child_with_horizontal_stretch_alignment_and_max_width() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_max_width(&c1, 10.0);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 5.0, 0.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(10.0, 20.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_With_VerticalStretchAlignment_and_MaxHeight`
/// (Given_GridLayouting.cs:2589-2617).
#[test]
fn when_one_child_with_vertical_stretch_alignment_and_max_height() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_max_height(&c1, 10.0);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 0.0, 5.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(20.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `When_One_Child_With_VerticalCenterAlignment_HorizontalCenterAlignment_and_Variable_Height_and_Variable_Width`
/// (Given_GridLayouting.cs:2619-2647).
#[test]
fn when_one_child_with_vertical_center_alignment_horizontal_center_alignment_and_variable_height_and_variable_width() {
    let sut = Grid::create();
    let c1 = view(Some(size(10.0, 10.0)));
    set_vertical_alignment(&c1, VERTICAL_CENTER);
    set_horizontal_alignment(&c1, HORIZONTAL_CENTER);
    support::append_child(&sut, &c1);
    let measured = measure_arrange_full(&sut, size(20.0, 20.0));
    assert_size(measured, size(10.0, 10.0), "sut DesiredSize");
    assert_slot(&c1, 0.0, 0.0, 20.0, 20.0, "c1 slot");
    assert_offset(&c1, 5.0, 5.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(10.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_Centered_And_Auto_row_And_Fixed_Column`
/// (Given_GridLayouting.cs:2649-2686).
#[test]
fn when_one_child_centered_and_auto_row_and_fixed_column() {
    let sut = Grid::create();
    add_column(&sut, grid_length(20.0, GridUnitType::Pixel));
    add_row(&sut, grid_length(1.0, AUTO));
    let c1 = view_with_selector(|s| {
        if s.width > 20.0 {
            size(20.0, 5.0)
        } else {
            size(10.0, 10.0)
        }
    });
    set_vertical_alignment(&c1, VERTICAL_CENTER);
    set_horizontal_alignment(&c1, HORIZONTAL_CENTER);
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(100.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(20.0, 10.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(10.0, 10.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 100.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 20.0, 10.0, "c1 slot");
    assert_offset(&c1, 5.0, 0.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(10.0, 10.0), "c1 RenderSize");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_One_Child_Centered_And_Auto_row_And_Star_Column`
/// (Given_GridLayouting.cs:2688-2747).
#[test]
fn when_one_child_centered_and_auto_row_and_star_column() {
    let sut = Grid::create();
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    let c1 = view_with_selector(|s| {
        if s.width > 20.0 {
            size(20.0, 5.0)
        } else {
            size(10.0, 10.0)
        }
    });
    set_vertical_alignment(&c1, VERTICAL_CENTER);
    set_horizontal_alignment(&c1, HORIZONTAL_CENTER);
    set_attached(&c1, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &c1);
    let c2 = view(Some(size(11.0, 11.0)));
    support::append_child(&sut, &c2);
    UIElement::measure(&sut, size(100.0, 20.0));
    assert_size(UIElement::desired_size(&sut), size(31.0, 11.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(20.0, 5.0), "c1 DesiredSize");
    assert_size(UIElement::desired_size(&c2), size(11.0, 11.0), "c2 DesiredSize");
    assert_eq!(view_state(&c1).measure_count, 1, "c1 MeasureCallCount");
    assert_eq!(view_state(&c2).measure_count, 1, "c2 MeasureCallCount");
    assert_eq!(view_state(&c1).arrange_count, 0, "c1 ArrangeCallCount");
    assert_eq!(view_state(&c2).arrange_count, 0, "c2 ArrangeCallCount");
    UIElement::arrange(&sut, rect(0.0, 0.0, 100.0, 20.0));
    assert_slot(&c1, 11.0, 0.0, 89.0, 11.0, "c1 slot");
    assert_offset(&c1, 46.0, 3.0, "c1 offset");
    assert_size(UIElement::render_size(&c1), size(20.0, 5.0), "c1 RenderSize");
    assert_slot(&c2, 0.0, 0.0, 11.0, 11.0, "c2 slot");
    assert_eq!(view_state(&c1).measure_count, 1, "c1 MeasureCallCount after");
    assert_eq!(view_state(&c2).measure_count, 1, "c2 MeasureCallCount after");
    assert_eq!(view_state(&c1).arrange_count, 1, "c1 ArrangeCallCount after");
    assert_eq!(view_state(&c2).arrange_count, 1, "c2 ArrangeCallCount after");
    assert_children(&sut, 2);
}

/// `Given_GridLayouting.When_One_Child_and_Measure_Bigger_than_arrange`
/// (Given_GridLayouting.cs:2875-2900).
#[test]
fn when_one_child_and_measure_bigger_than_arrange() {
    let sut = Grid::create();
    let c1 = view_with_selector(|s| s);
    support::append_child(&sut, &c1);
    UIElement::measure(&sut, size(100.0, 100.0));
    assert_size(UIElement::desired_size(&sut), size(100.0, 100.0), "sut DesiredSize");
    assert_size(UIElement::desired_size(&c1), size(100.0, 100.0), "c1 DesiredSize");
    UIElement::arrange(&sut, rect(0.0, 0.0, 20.0, 20.0));
    assert_slot(&c1, 0.0, 0.0, 100.0, 100.0, "c1 slot");
    assert_children(&sut, 1);
}

/// `Given_GridLayouting.When_Grid_Child_Has_Large_Bottom_Margin_Grid_ActualSize_Constrained`
/// (Given_GridLayouting.cs:2902-2914): a Grid inside a fixed-size Border is constrained to the
/// Border's size even when a stretch child carries a huge bottom margin.
#[test]
fn when_grid_child_has_large_bottom_margin_grid_actual_size_constrained() {
    let container = Border::create();
    set_width(&container, 400.0);
    set_height(&container, 400.0);
    let sut = Grid::create();
    set_max_width(&sut, 9999.0);
    set_max_height(&sut, 9999.0);
    let push_rect = Border::create();
    set_horizontal_alignment(&push_rect, HORIZONTAL_STRETCH);
    set_vertical_alignment(&push_rect, VERTICAL_STRETCH);
    set_margin(&push_rect, thickness4(0.0, 0.0, 0.0, 9999.0));
    support::set_f64(&push_rect, uno_meta::tables::PROP_UIELEMENT_OPACITY, 0.0);
    support::append_child(&sut, &push_rect);
    Border::set_child(&container, Some(&sut)).expect("container child");
    measure_arrange_full(&container, size(400.0, 400.0));
    let render = UIElement::render_size(&sut);
    assert!(
        (render.height - 400.0).abs() <= 1.0,
        "Grid ActualHeight must be constrained to the container height, got {}",
        render.height
    );
    assert!(
        (render.width - 400.0).abs() <= 1.0,
        "Grid ActualWidth must be constrained to the container width, got {}",
        render.width
    );
}

// --- Given_Grid.cs (RuntimeTests) translations -------------------------------------------

struct SpacingCase {
    column_spacing: f64,
    row_spacing: f64,
    desired: SizeF,
    children: [[f32; 4]; 7],
}

fn spacing_child(
    column: i32,
    row: i32,
    column_span: Option<i32>,
    row_span: Option<i32>,
    width: Option<f64>,
    height: Option<f64>,
) -> Strong<DependencyObject> {
    let child = Border::create();
    set_attached(&child, PROP_GRID_COLUMN, column);
    set_attached(&child, PROP_GRID_ROW, row);
    if let Some(span) = column_span {
        set_attached(&child, PROP_GRID_COLUMNSPAN, span);
    }
    if let Some(span) = row_span {
        set_attached(&child, PROP_GRID_ROWSPAN, span);
    }
    if let Some(width) = width {
        set_width(&child, width);
    } else {
        set_horizontal_alignment(&child, HORIZONTAL_STRETCH);
    }
    if let Some(height) = height {
        set_height(&child, height);
    } else {
        set_vertical_alignment(&child, VERTICAL_STRETCH);
    }
    child
}

/// `Given_Grid.When_Has_ColumnSpacing` (RuntimeTests Given_Grid.cs:46-210): the six DataRow
/// cases, with negative spacing included.
#[test]
fn when_has_column_spacing() {
    let cases = [
        SpacingCase {
            column_spacing: 20.0,
            row_spacing: 20.0,
            desired: size(70.0, 60.0),
            children: [
                [0.0, 0.0, 90.0, 20.0],
                [110.0, 0.0, 30.0, 20.0],
                [160.0, 0.0, 90.0, 20.0],
                [0.0, 40.0, 90.0, 260.0],
                [110.0, 40.0, 30.0, 120.0],
                [160.0, 40.0, 90.0, 120.0],
                [110.0, 180.0, 140.0, 120.0],
            ],
        },
        SpacingCase {
            column_spacing: 20.0,
            row_spacing: 80.0,
            desired: size(70.0, 180.0),
            children: [
                [0.0, 0.0, 90.0, 20.0],
                [110.0, 0.0, 30.0, 20.0],
                [160.0, 0.0, 90.0, 20.0],
                [0.0, 100.0, 90.0, 200.0],
                [110.0, 100.0, 30.0, 60.0],
                [160.0, 100.0, 90.0, 60.0],
                [110.0, 240.0, 140.0, 60.0],
            ],
        },
        SpacingCase {
            column_spacing: 80.0,
            row_spacing: 80.0,
            desired: size(190.0, 180.0),
            children: [
                [0.0, 0.0, 30.0, 20.0],
                [110.0, 0.0, 30.0, 20.0],
                [220.0, 0.0, 30.0, 20.0],
                [0.0, 100.0, 30.0, 200.0],
                [110.0, 100.0, 30.0, 60.0],
                [220.0, 100.0, 30.0, 60.0],
                [110.0, 240.0, 140.0, 60.0],
            ],
        },
        SpacingCase {
            column_spacing: -20.0,
            row_spacing: 20.0,
            desired: size(0.0, 60.0),
            children: [
                [0.0, 0.0, 130.0, 20.0],
                [110.0, 0.0, 30.0, 20.0],
                [120.0, 0.0, 130.0, 20.0],
                [0.0, 40.0, 130.0, 260.0],
                [110.0, 40.0, 30.0, 120.0],
                [120.0, 40.0, 130.0, 120.0],
                [110.0, 180.0, 140.0, 120.0],
            ],
        },
        SpacingCase {
            column_spacing: 20.0,
            row_spacing: -20.0,
            desired: size(70.0, 0.0),
            children: [
                [0.0, 0.0, 90.0, 20.0],
                [110.0, 0.0, 30.0, 20.0],
                [160.0, 0.0, 90.0, 20.0],
                [0.0, 0.0, 90.0, 300.0],
                [110.0, 0.0, 30.0, 160.0],
                [160.0, 0.0, 90.0, 160.0],
                [110.0, 140.0, 140.0, 160.0],
            ],
        },
        SpacingCase {
            column_spacing: -20.0,
            row_spacing: -20.0,
            desired: size(0.0, 0.0),
            children: [
                [0.0, 0.0, 130.0, 20.0],
                [110.0, 0.0, 30.0, 20.0],
                [120.0, 0.0, 130.0, 20.0],
                [0.0, 0.0, 130.0, 300.0],
                [110.0, 0.0, 30.0, 160.0],
                [120.0, 0.0, 130.0, 160.0],
                [110.0, 140.0, 140.0, 160.0],
            ],
        },
    ];

    for case in &cases {
        let grid = Grid::create();
        support::set_f64(&grid, PROP_GRID_COLUMNSPACING, case.column_spacing);
        support::set_f64(&grid, PROP_GRID_ROWSPACING, case.row_spacing);
        add_column(&grid, grid_length(1.0, STAR));
        add_column(&grid, grid_length(1.0, AUTO));
        add_column(&grid, grid_length(1.0, STAR));
        add_row(&grid, grid_length(1.0, AUTO));
        add_row(&grid, grid_length(1.0, STAR));
        add_row(&grid, grid_length(1.0, STAR));
        let children = [
            spacing_child(0, 0, None, None, None, Some(20.0)),
            spacing_child(1, 0, None, None, Some(30.0), Some(20.0)),
            spacing_child(2, 0, None, None, None, Some(20.0)),
            spacing_child(0, 1, None, Some(2), None, None),
            spacing_child(1, 1, None, None, Some(30.0), None),
            spacing_child(2, 1, None, None, None, None),
            spacing_child(1, 2, Some(2), None, None, None),
        ];
        for child in &children {
            support::append_child(&grid, child);
        }
        let outer = Border::create();
        set_width(&outer, 250.0);
        set_height(&outer, 300.0);
        Border::set_child(&outer, Some(&grid)).expect("outer child");
        measure_arrange_full(&outer, size(250.0, 300.0));
        let label = format!(
            "columnSpacing {} rowSpacing {}",
            case.column_spacing, case.row_spacing
        );
        assert_size(UIElement::desired_size(&grid), case.desired, &format!("{label} desired"));
        for (index, expected) in case.children.iter().enumerate() {
            assert_slot(
                &children[index],
                expected[0],
                expected[1],
                expected[2],
                expected[3],
                &format!("{label} child {index}"),
            );
        }
    }
}

/// `Given_Grid.When_ColumnDefinition_Width_Changed` (RuntimeTests Given_Grid.cs:237-271).
#[test]
fn when_column_definition_width_changed() {
    let outer = Grid::create();
    set_width(&outer, 290.0);
    set_height(&outer, 220.0);
    let sut = Grid::create();
    let col_def_0 = add_column(&sut, grid_length(1.0, STAR));
    let col_def_1 = add_column(&sut, grid_length(1.0, STAR));
    support::append_child(&outer, &sut);
    let border_0 = border_with_alignments(None, None, Some(HORIZONTAL_STRETCH), Some(VERTICAL_STRETCH));
    place(&border_0, 0, 0, 1, 1);
    support::append_child(&sut, &border_0);
    let border_1 = border_with_alignments(None, None, Some(HORIZONTAL_STRETCH), Some(VERTICAL_STRETCH));
    place(&border_1, 0, 1, 1, 1);
    support::append_child(&sut, &border_1);
    measure_arrange_full(&outer, size(290.0, 220.0));

    let expected_col_width = 145.0;
    assert_approx(ColumnDefinition::actual_width(&col_def_0), expected_col_width, "colDef0");
    assert_approx(ColumnDefinition::actual_width(&col_def_1), expected_col_width, "colDef1");

    set_grid_length(&col_def_0, PROP_COLUMNDEFINITION_WIDTH, grid_length(80.0, GridUnitType::Pixel));
    assert_approx(
        ColumnDefinition::actual_width(&col_def_0),
        expected_col_width,
        "colDef0 before relayout",
    );
    assert_approx(
        ColumnDefinition::actual_width(&col_def_1),
        expected_col_width,
        "colDef1 before relayout",
    );

    measure_arrange_full(&outer, size(290.0, 220.0));
    assert_approx(ColumnDefinition::actual_width(&col_def_0), 80.0, "colDef0 after relayout");
    assert_approx(ColumnDefinition::actual_width(&col_def_1), 210.0, "colDef1 after relayout");
}

/// `Given_Grid.Change_Grid_Row_After_Load` (RuntimeTests Given_Grid.cs:367-418): moving a child
/// to another row after the first layout moves both children.
#[test]
fn change_grid_row_after_load() {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let container = Grid::create();
    let sut = Grid::create();
    set_horizontal_alignment(&sut, HORIZONTAL_LEFT);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, STAR));
    add_row(&sut, grid_length(1.0, AUTO));
    let first = fixed_border(100.0, 100.0);
    let second = fixed_border(100.0, 100.0);
    set_attached(&first, PROP_GRID_ROW, 0);
    set_attached(&second, PROP_GRID_ROW, 1);
    support::append_child(&sut, &first);
    support::append_child(&sut, &second);
    support::append_child(&container, &sut);
    root.set_content(&container);
    root.layout().expect("initial layout");

    assert_eq!(UIElement::layout_offset(&first).y, 0.0, "first initial Y");
    assert_eq!(UIElement::layout_offset(&second).y, 100.0, "second initial Y");

    set_attached(&first, PROP_GRID_ROW, 2);
    root.layout().expect("relayout");
    assert_eq!(UIElement::layout_offset(&first).y, 100.0, "first Y after move");
    assert_eq!(UIElement::layout_offset(&second).y, 0.0, "second Y after move");
}

/// `Given_Grid.Change_Grid_Column_After_Load` (RuntimeTests Given_Grid.cs:420-473).
#[test]
fn change_grid_column_after_load() {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let container = Grid::create();
    let sut = Grid::create();
    set_horizontal_alignment(&sut, HORIZONTAL_LEFT);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, STAR));
    add_column(&sut, grid_length(1.0, AUTO));
    let first = fixed_border(100.0, 100.0);
    let second = fixed_border(100.0, 100.0);
    set_attached(&first, PROP_GRID_COLUMN, 0);
    set_attached(&second, PROP_GRID_COLUMN, 1);
    support::append_child(&sut, &first);
    support::append_child(&sut, &second);
    support::append_child(&container, &sut);
    root.set_content(&container);
    root.layout().expect("initial layout");

    assert_eq!(UIElement::layout_offset(&first).x, 0.0, "first initial X");
    assert_eq!(UIElement::layout_offset(&second).x, 100.0, "second initial X");

    set_attached(&first, PROP_GRID_COLUMN, 2);
    root.layout().expect("relayout");
    assert_eq!(UIElement::layout_offset(&first).x, 100.0, "first X after move");
    assert_eq!(UIElement::layout_offset(&second).x, 0.0, "second X after move");
}

/// `Given_Grid.Change_Grid_RowSpan_After_Load` (RuntimeTests Given_Grid.cs:475-520).
#[test]
fn change_grid_row_span_after_load() {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let container = Grid::create();
    let sut = Grid::create();
    set_horizontal_alignment(&sut, HORIZONTAL_LEFT);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    support::set_f64(&sut, PROP_GRID_ROWSPACING, 10.0);
    add_row(&sut, grid_length(1.0, AUTO));
    add_row(&sut, grid_length(1.0, AUTO));
    let child = fixed_border(100.0, 100.0);
    set_attached(&child, PROP_GRID_ROWSPAN, 2);
    support::append_child(&sut, &child);
    support::append_child(&container, &sut);
    root.set_content(&container);
    root.layout().expect("initial layout");
    assert_eq!(UIElement::render_size(&sut).height, 100.0, "height with span 2");

    set_attached(&child, PROP_GRID_ROWSPAN, 1);
    root.layout().expect("relayout");
    assert_eq!(UIElement::render_size(&sut).height, 110.0, "height with span 1");
}

/// `Given_Grid.Change_Grid_ColumnSpan_After_Load` (RuntimeTests Given_Grid.cs:522-567).
#[test]
fn change_grid_column_span_after_load() {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let container = Grid::create();
    let sut = Grid::create();
    set_horizontal_alignment(&sut, HORIZONTAL_LEFT);
    set_vertical_alignment(&sut, VERTICAL_TOP);
    support::set_f64(&sut, PROP_GRID_COLUMNSPACING, 10.0);
    add_column(&sut, grid_length(1.0, AUTO));
    add_column(&sut, grid_length(1.0, AUTO));
    let child = fixed_border(100.0, 100.0);
    set_attached(&child, PROP_GRID_COLUMNSPAN, 2);
    support::append_child(&sut, &child);
    support::append_child(&container, &sut);
    root.set_content(&container);
    root.layout().expect("initial layout");
    assert_eq!(UIElement::render_size(&sut).width, 100.0, "width with span 2");

    set_attached(&child, PROP_GRID_COLUMNSPAN, 1);
    root.layout().expect("relayout");
    assert_eq!(UIElement::render_size(&sut).width, 110.0, "width with span 1");
}

thread_local! {
    static PADDING_SUT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn on_padding_size_changed(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    _args: &mut uno_element::RoutedEventArgs,
) {
    PADDING_SUT.with(|cell| {
        if let Some(sut) = cell.borrow().as_ref() {
            support::set_thickness(sut, PROP_GRID_PADDING, thickness4(0.0, 200.0, 0.0, 0.0));
        }
    });
}

/// `Given_Grid.When_Padding_Set_In_SizeChanged` (RuntimeTests Given_Grid.cs:310-347): the
/// SizeChanged handler sets Padding and the layout loop re-runs with the new padding.
#[test]
fn when_padding_set_in_size_changed() {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let sut = Grid::create();
    add_row(&sut, grid_length(200.0, GridUnitType::Pixel));
    add_column(&sut, grid_length(200.0, GridUnitType::Pixel));
    let border = Border::create();
    let inner = Border::create();
    Border::set_child(&border, Some(&inner)).expect("border child");
    support::append_child(&sut, &border);
    PADDING_SUT.with(|cell| *cell.borrow_mut() = Some(sut.clone()));
    UIElement::add_handler(
        &sut,
        uno_element::FrameworkElement::SIZE_CHANGED,
        on_padding_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&sut);
    root.layout().expect("layout");
    assert_eq!(UIElement::layout_offset(&border).y, 200.0, "child offset Y");
    PADDING_SUT.with(|cell| *cell.borrow_mut() = None);
}

/// `Given_Grid.When_Definitions_Cleared_And_Empty` (RuntimeTests Given_Grid.cs): clearing the
/// column definitions leaves the grid arranging its children; the TextBlock still measures
/// above zero.
#[test]
fn when_definitions_cleared_and_empty() {
    support::install_committed_fonts();
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let sut = Grid::create();
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    set_attached(&border, PROP_GRID_ROW, 0);
    set_attached(&border, PROP_GRID_COLUMN, 0);
    support::append_child(&sut, &border);
    let text_block = TextBlock::create();
    TextBlock::set_text(&text_block, Value::Str("Text".into())).expect("Text");
    set_attached(&text_block, PROP_GRID_ROW, 0);
    set_attached(&text_block, PROP_GRID_COLUMN, 0);
    support::append_child(&sut, &text_block);

    root.set_content(&sut);
    ColumnDefinitionCollection::clear(&Grid::column_definitions(&sut)).expect("clear columns");
    root.layout().expect("layout");
    let size = UIElement::render_size(&text_block);
    assert!(size.width > 0.0, "TextBlock width is {}", size.width);
    assert!(size.height > 0.0, "TextBlock height is {}", size.height);
}

// --- Definition invalidation (B-CR-01) ----------------------------------------------------

/// Grid (100x100) with rows Pixel 30 / Star and two 50x20 children (second in row 1); lays out,
/// clears the row definitions, lays out, re-adds the same rows and lays out again.
fn build_cleared_and_readded_grid() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(size(200.0, 200.0), 1.0);
    let grid = Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let first = fixed_border(50.0, 20.0);
    let second = fixed_border(50.0, 20.0);
    set_attached(&second, PROP_GRID_ROW, 1);
    support::append_child(&grid, &first);
    support::append_child(&grid, &second);
    add_row(&grid, grid_length(30.0, GridUnitType::Pixel));
    add_row(&grid, grid_length(1.0, GridUnitType::Star));
    root.set_content(&grid);
    root.layout().expect("layout with definitions");

    RowDefinitionCollection::clear(&Grid::row_definitions(&grid)).expect("clear rows");
    root.layout().expect("layout without definitions");

    let first_row = add_row(&grid, grid_length(30.0, GridUnitType::Pixel));
    add_row(&grid, grid_length(1.0, GridUnitType::Star));
    root.layout().expect("layout after re-add");
    (root, first, second, first_row)
}

#[test]
fn grid_relayouts_after_definitions_cleared_and_readded() {
    let (_root, first, second, _first_row) = build_cleared_and_readded_grid();
    assert_rect(slot_of(&first), rect(0.0, 0.0, 100.0, 30.0), "row 0 child slot");
    assert_rect(slot_of(&second), rect(0.0, 30.0, 100.0, 70.0), "row 1 child slot");
}

#[test]
fn grid_relayouts_on_height_change_after_readd() {
    let (root, _first, second, first_row) = build_cleared_and_readded_grid();
    set_grid_length(
        &first_row,
        PROP_ROWDEFINITION_HEIGHT,
        grid_length(50.0, GridUnitType::Pixel),
    );
    root.layout().expect("layout after height change");
    assert_rect(slot_of(&second), rect(0.0, 50.0, 100.0, 50.0), "row 1 child slot");
}

// --- A spanning child over Auto and star tracks (11-15) -------------------------------------
//
// `SortDefinitionsForSpanMaxSizeDistribution` (`Grid.cpp:1515-1556`) puts the non-Auto
// definitions first, so a spanning child gives its size to the star tracks before the Auto ones.
// Grids measured with infinite size take that branch: the star tracks then have no preferred
// size, and no maximum of their own. The Fluent ScrollViewer template is such a Grid.

const INFINITE: SizeF = SizeF {
    width: f32::INFINITY,
    height: f32::INFINITY,
};

fn unit(unit: GridUnitType) -> GridLength {
    grid_length(1.0, unit)
}

/// A Grid with these tracks, a 96x65 child over all of them, and an empty child in one cell.
/// Returns the slots of the two children.
fn spanned_and_cell(
    rows: &[GridUnitType],
    columns: &[GridUnitType],
    cell: (i32, i32),
    available: SizeF,
    final_size: SizeF,
) -> (RectF, RectF) {
    let grid = Grid::create();
    rows.iter().for_each(|row| drop(add_row(&grid, unit(*row))));
    columns.iter().for_each(|column| drop(add_column(&grid, unit(*column))));
    let spanning = fixed_border(96.0, 65.0);
    place(&spanning, 0, 0, rows.len().max(1) as i32, columns.len().max(1) as i32);
    let empty = Border::create();
    place(&empty, cell.0, cell.1, 1, 1);
    support::append_child(&grid, &spanning);
    support::append_child(&grid, &empty);
    let desired = measure_arrange(
        &grid,
        available,
        rect(0.0, 0.0, final_size.width, final_size.height),
    );
    assert_size(desired, size(96.0, 65.0), "the Grid is as large as the spanning child");
    (slot_of(&spanning), slot_of(&empty))
}

#[test]
fn a_spanning_child_leaves_the_auto_corner_empty() {
    use GridUnitType::{Auto, Star};
    let tracks = [Star, Auto];
    let (spanning, corner) =
        spanned_and_cell(&tracks, &tracks, (1, 1), INFINITE, size(96.0, 65.0));
    assert_rect(corner, rect(96.0, 65.0, 0.0, 0.0), "corner cell");
    assert_rect(spanning, rect(0.0, 0.0, 96.0, 65.0), "spanning child");
}

#[test]
fn a_spanning_child_leaves_the_auto_row_empty() {
    use GridUnitType::{Auto, Star};
    let (_, last) = spanned_and_cell(&[Star, Auto], &[], (1, 0), INFINITE, size(96.0, 65.0));
    assert_rect(last, rect(0.0, 65.0, 96.0, 0.0), "Auto row");
}

#[test]
fn a_spanning_child_leaves_the_auto_column_empty() {
    use GridUnitType::{Auto, Star};
    let (_, last) = spanned_and_cell(&[], &[Star, Auto], (0, 1), INFINITE, size(96.0, 65.0));
    assert_rect(last, rect(96.0, 0.0, 0.0, 65.0), "Auto column");
}

#[test]
fn a_spanning_child_leaves_an_auto_track_before_the_star_empty() {
    use GridUnitType::{Auto, Star};
    let tracks = [Auto, Star];
    let (_, corner) = spanned_and_cell(&tracks, &tracks, (0, 0), INFINITE, size(96.0, 65.0));
    assert_rect(corner, rect(0.0, 0.0, 0.0, 0.0), "Auto cell");
    let (_, star) = spanned_and_cell(&tracks, &tracks, (1, 1), INFINITE, size(96.0, 65.0));
    assert_rect(star, rect(0.0, 0.0, 96.0, 65.0), "star cell");
}

/// With a finite size the star tracks have a preferred size, so the other sort is used.
#[test]
fn a_spanning_child_with_a_finite_measure_leaves_the_auto_corner_empty() {
    use GridUnitType::{Auto, Star};
    let tracks = [Star, Auto];
    let finite = size(200.0, 100.0);
    let (spanning, corner) = spanned_and_cell(&tracks, &tracks, (1, 1), finite, finite);
    assert_rect(corner, rect(200.0, 100.0, 0.0, 0.0), "corner cell");
    assert_rect(spanning, rect(0.0, 0.0, 200.0, 100.0), "spanning child");
}

/// The star track takes 50 of 96, its maximum. The Auto track with the smaller maximum comes
/// next although it is the last one: min(46 / 2, 20) = 20. The other one gets the last 26.
#[test]
fn a_spanning_child_fills_the_auto_tracks_by_ascending_maximum() {
    let grid = Grid::create();
    let maxima = [50.0f32, 40.0, 20.0];
    for (kind, maximum) in [GridUnitType::Star, GridUnitType::Auto, GridUnitType::Auto]
        .into_iter()
        .zip(maxima)
    {
        add_column_minmax(&grid, unit(kind), 0.0, maximum.into());
    }
    let spanning = fixed_border(96.0, 65.0);
    place(&spanning, 0, 0, 1, 3);
    support::append_child(&grid, &spanning);
    let cells = [0, 1, 2].map(|column| {
        let cell = Border::create();
        place(&cell, 0, column, 1, 1);
        support::append_child(&grid, &cell);
        cell
    });
    measure_arrange(&grid, INFINITE, rect(0.0, 0.0, 96.0, 65.0));
    let slots = cells.map(|cell| (slot_of(&cell).x, slot_of(&cell).width));
    assert_eq!(slots, [(0.0, 50.0), (50.0, 26.0), (76.0, 20.0)]);
}
