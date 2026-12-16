//! VariableSizedWrapGrid layout tests (LAYT-02, D-21): oracle comparison at the four scales
//! (D-02, D-03), occupancy-map behaviour, alignment offsets and the translated Uno integration
//! suite (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT,
    PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH,
    PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION,
    PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::{
    FrameworkElement, OccupancyMap, UIElement, VariableSizedWrapGrid, compute_alignment_offsets,
};

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];

const ORIENTATION_VERTICAL: i64 = 0;
const ORIENTATION_HORIZONTAL: i64 = 1;

const ALIGN_LEFT_TOP: i64 = 0;
const ALIGN_CENTER: i64 = 1;
const ALIGN_RIGHT_BOTTOM: i64 = 2;
const ALIGN_STRETCH: i64 = 3;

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

fn set_name(element: &DependencyObject, name: &str) {
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), Value::Str(Rc::from(name)))
        .expect("Name property");
}

fn set_i32(element: &DependencyObject, property: u32, value: i32) {
    element
        .set_value(PropertyIndex(property), Value::I32(value))
        .expect("i32 property");
}

fn vswg_panel(orientation: i64) -> Strong<DependencyObject> {
    let panel = VariableSizedWrapGrid::create();
    support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH, 40.5);
    support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, 30.0);
    set_i32(&panel, PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, 3);
    support::set_enum(&panel, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, orientation);
    panel
}

fn sized_border(name: &str, width: Option<f64>, height: Option<f64>) -> Strong<DependencyObject> {
    let border = uno_element::Border::create();
    set_name(&border, name);
    if let Some(width) = width {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if let Some(height) = height {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    border
}

// --- Oracle scene -----------------------------------------------------------------------

fn build_spans_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(320.0, 180.0), scale);
    let slot_panel = support::slot_panel::create();
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", slot_panel.clone());

    let vertical = vswg_panel(ORIENTATION_VERTICAL);
    set_name(&vertical, "vswg_v");
    support::set_enum(
        &vertical,
        PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT,
        ALIGN_CENTER,
    );
    support::set_enum(
        &vertical,
        PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT,
        ALIGN_STRETCH,
    );

    let horizontal = vswg_panel(ORIENTATION_HORIZONTAL);
    set_name(&horizontal, "vswg_h");
    support::set_enum(
        &horizontal,
        PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT,
        ALIGN_RIGHT_BOTTOM,
    );
    support::set_enum(
        &horizontal,
        PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT,
        ALIGN_RIGHT_BOTTOM,
    );

    type ItemSpec = (&'static str, &'static str, i32, i32, Option<f64>, Option<f64>);
    let specs: [ItemSpec; 7] = [
        ("v_i0", "h_i0", 2, 1, Some(12.25), Some(9.25)),
        ("v_i1", "h_i1", 1, 2, Some(15.75), Some(8.25)),
        ("v_i2", "h_i2", 2, 2, None, None),
        ("v_i3", "h_i3", 1, 1, Some(10.25), Some(7.25)),
        ("v_i4", "h_i4", 1, 1, None, None),
        ("v_i5", "h_i5", 1, 1, Some(14.75), Some(6.25)),
        ("v_i6", "h_i6", 1, 1, None, None),
    ];
    for (v_name, h_name, row_span, column_span, width, height) in specs {
        let v_child = sized_border(v_name, width, height);
        set_i32(&v_child, PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, row_span);
        set_i32(&v_child, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, column_span);
        support::append_child(&vertical, &v_child);
        nodes.insert(v_name, v_child);

        let h_child = sized_border(h_name, width, height);
        set_i32(&h_child, PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, row_span);
        set_i32(&h_child, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, column_span);
        support::append_child(&horizontal, &h_child);
        nodes.insert(h_name, h_child);
    }

    nodes.insert("vswg_v", vertical.clone());
    nodes.insert("vswg_h", horizontal.clone());
    support::slot_panel::add(
        &slot_panel,
        vertical,
        size(160.0, 180.0),
        rect(0.0, 0.0, 160.0, 180.0),
    );
    support::slot_panel::add(
        &slot_panel,
        horizontal,
        size(160.0, 180.0),
        rect(160.0, 0.0, 160.0, 180.0),
    );

    root.set_content(&slot_panel);
    (root, nodes)
}

#[test]
fn vswg_spans_matches_oracle() {
    for scale in SCALES {
        let (root, nodes) = build_spans_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("vswg-spans", scale);
        let names = [
            "root", "vswg_v", "v_i0", "v_i1", "v_i2", "v_i3", "v_i4", "v_i5", "v_i6",
            "vswg_h", "h_i0", "h_i1", "h_i2", "h_i3", "h_i4", "h_i5", "h_i6",
        ];
        for name in names {
            assert_oracle_node(&nodes[name], &oracle, name, scale);
        }
    }
}

/// D-02 overrides: fields where WinUI's f32 arithmetic differs from Uno's f64 oracle value.
/// Each entry is `(scale, node, offset_override)`; see `tracking/deviations/03-17-relativepanel-vswg.md`.
fn vswg_offset_override(scale: f32, name: &str) -> Option<(f32, f32)> {
    match (scale, name) {
        // 1.25: 22.4f32 + (60 - 9.6000004f32) / 2 = 47.599998f32 -> *1.25 = 59.499998 -> round 59 -> 47.2.
        (1.25, "v_i0") => Some((33.6, 47.2)),
        // 1.25: 120 + (60 - 9.6000004f32) / 2 = 145.199997f32 -> *1.25 = 181.499996 -> round 181 -> 144.8.
        (1.25, "h_i0") => Some((91.2, 144.8)),
        // 1.25: 117.6f32 + (40.8f32 - 14.4f32) / 2 = 130.800003f32 -> *1.25 = 163.500004 -> round 164 -> 131.2.
        (1.25, "h_i5") => Some((131.2, 222.4)),
        // 1.75: 120 + (30.285715f32 - 8) / 2 = 131.142857f32 -> *1.75 = 229.499999 -> round 229 -> 130.85715.
        (1.75, "h_i1") => Some((149.71428, 130.85715)),
        // 1.75: 76.571426f32 + (40.57143f32 - 10.285714f32) / 2 = 91.714287f32 -> *1.75 = 160.500002 -> round 161 -> 92.0.
        (1.75, "h_i3") => Some((92.0, 191.42857)),
        _ => None,
    }
}

/// Asserts one oracle node; an item the occupancy map never placed has no layout slot (WinUI's
/// `GetLayoutSlot` returns an empty rect and the item is not arranged), so only its measured
/// desired size is compared.
fn assert_oracle_node(
    element: &DependencyObject,
    oracle: &support::OracleScene,
    name: &str,
    scale: f32,
) {
    if UIElement::layout_slot(element).is_none() {
        let expected = oracle.node(name);
        assert_eq!(
            expected.layout_slot,
            [0.0, 0.0, 0.0, 0.0],
            "{name} unarranged oracle slot"
        );
        assert_eq!(
            UIElement::desired_size(element),
            size(expected.desired[0] as f32, expected.desired[1] as f32),
            "{name} desired size at scale {scale}"
        );
        let offset = UIElement::layout_offset(element);
        assert_eq!((offset.x, offset.y), (0.0, 0.0), "{name} unarranged offset");
        assert_eq!(UIElement::render_size(element), size(0.0, 0.0), "{name} unarranged render");
    } else {
        support::assert_node_override(
            element,
            oracle,
            name,
            scale,
            None,
            None,
            vswg_offset_override(scale, name),
        );
    }
}

// --- Occupancy map behaviour ------------------------------------------------------------

// A fixed-size FrameworkElement for tests that need a specific desired size.
thread_local! {
    static FIXED_SIZES: RefCell<HashMap<usize, SizeF>> = RefCell::new(HashMap::new());
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

static FIXED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(fixed_measure),
    arrange_override: Some(fixed_arrange),
    ..ClassVTable::EMPTY
};

fn fixed_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    FIXED_SIZES.with(|sizes| sizes.borrow().get(&address(element)).copied().unwrap_or_default())
}

fn fixed_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn fixed_element(width: f32, height: f32) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    FIXED_SIZES.with(|sizes| {
        sizes.borrow_mut().insert(
            address(&element),
            SizeF { width, height },
        );
    });
    element
}

/// An item with RowSpan 2 / ColumnSpan 2 occupies the occupancy-map cells WinUI assigns and
/// later items flow around it, in both orientations.
#[test]
fn span_occupancy_flows_around_spanning_item() {
    // Vertical: ItemWidth/Height 10, 3 rows per column. Item 0 spans 2 rows in column 0; item 1
    // fills the remaining row of column 0; item 2 spans 2x2 at column 1 rows 0-1; item 3 flows
    // to column 1 row 2; item 4 to column 2 row 0.
    let panel = VariableSizedWrapGrid::create();
    support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH, 10.0);
    support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, 10.0);
    set_i32(&panel, PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, 3);
    support::set_enum(&panel, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, ORIENTATION_VERTICAL);

    let spans: [(i32, i32); 5] = [(2, 1), (1, 1), (2, 2), (1, 1), (1, 1)];
    let mut children = Vec::new();
    for (index, (row_span, column_span)) in spans.into_iter().enumerate() {
        let child = fixed_element(10.0, 10.0);
        set_name(&child, &format!("item{index}"));
        set_i32(&child, PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, row_span);
        set_i32(&child, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, column_span);
        support::append_child(&panel, &child);
        children.push(child);
    }

    UIElement::measure(&panel, size(30.0, 30.0));
    UIElement::arrange(&panel, rect(0.0, 0.0, 30.0, 30.0));

    let expected = [
        (0.0, 0.0, 10.0, 20.0),
        (0.0, 20.0, 10.0, 10.0),
        (10.0, 0.0, 20.0, 20.0),
        (10.0, 20.0, 10.0, 10.0),
        (20.0, 20.0, 10.0, 10.0),
    ];
    for (index, (x, y, width, height)) in expected.into_iter().enumerate() {
        let slot = UIElement::layout_slot(&children[index]).expect("arranged");
        assert_eq!(slot, rect(x, y, width, height), "item {index} slot");
    }

    // OccupancyMap directly: a 2x2 fill occupies (row, col) cells and reports the spans.
    let mut map = OccupancyMap::create_occupancy_map(
        3,
        3,
        false,
        uno_types::Size {
            width: 10.0,
            height: 10.0,
        },
        3,
    );
    assert!(!map.find_and_fill_next_available_rect(2, 2, 1), "2x2 fits");
    assert!(!map.find_and_fill_next_available_rect(1, 1, 2), "next item fits beside it");
    assert!(map.set_current_item(0), "item 0 in map");
    let item0 = map.get_current_item_rect();
    assert_eq!((item0.x, item0.y, item0.width, item0.height), (0.0, 0.0, 20.0, 20.0), "2x2 rect");
    assert!(map.set_current_item(1), "item 1 in map");
    let item1 = map.get_current_item_rect();
    assert_eq!((item1.x, item1.y, item1.width, item1.height), (0.0, 20.0, 10.0, 10.0), "flowed rect");
}

/// MaximumRowsOrColumns 3 wraps after 3 slots in both orientations.
#[test]
fn max_rows_or_columns_wraps_after_three_slots() {
    for (orientation, expected) in [
        (
            ORIENTATION_VERTICAL,
            [
                (0.0, 0.0),
                (0.0, 10.0),
                (0.0, 20.0),
                (10.0, 0.0),
                (10.0, 10.0),
            ],
        ),
        (
            ORIENTATION_HORIZONTAL,
            [
                (0.0, 0.0),
                (10.0, 0.0),
                (20.0, 0.0),
                (0.0, 10.0),
                (10.0, 10.0),
            ],
        ),
    ] {
        let panel = VariableSizedWrapGrid::create();
        support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH, 10.0);
        support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, 10.0);
        set_i32(&panel, PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, 3);
        support::set_enum(&panel, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, orientation);

        let mut children = Vec::new();
        for _ in 0..5 {
            let child = fixed_element(10.0, 10.0);
            support::append_child(&panel, &child);
            children.push(child);
        }

        UIElement::measure(&panel, size(100.0, 100.0));
        UIElement::arrange(&panel, rect(0.0, 0.0, 100.0, 100.0));

        for (index, (x, y)) in expected.into_iter().enumerate() {
            let slot = UIElement::layout_slot(&children[index]).expect("arranged");
            assert_eq!(
                (slot.x, slot.y),
                (x, y),
                "orientation {orientation} item {index}"
            );
        }
    }
}

/// ItemWidth/ItemHeight NaN use the first child's desired size (WinUI `ComputeBounds`).
#[test]
fn nan_item_size_uses_first_child_desired_size() {
    let panel = VariableSizedWrapGrid::create();
    support::set_enum(&panel, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, ORIENTATION_VERTICAL);

    let first = fixed_element(25.0, 15.0);
    support::append_child(&panel, &first);
    let mut rest = Vec::new();
    for _ in 0..3 {
        let child = fixed_element(25.0, 15.0);
        support::append_child(&panel, &child);
        rest.push(child);
    }

    UIElement::measure(&panel, size(200.0, 200.0));
    UIElement::arrange(&panel, rect(0.0, 0.0, 200.0, 200.0));

    let first_slot = UIElement::layout_slot(&first).expect("arranged");
    assert_eq!(first_slot, rect(0.0, 0.0, 25.0, 15.0), "first item uses first child's size");
    for (index, child) in rest.iter().enumerate() {
        let slot = UIElement::layout_slot(child).expect("arranged");
        assert_eq!(
            (slot.x, slot.y, slot.width, slot.height),
            (0.0, 15.0 * (index + 1) as f32, 25.0, 15.0),
            "item {} sized from first child",
            index + 1
        );
    }

    // One fixed dimension, one NaN: ItemWidth 40 is fixed, ItemHeight comes from the first child.
    let mixed = VariableSizedWrapGrid::create();
    support::set_f64(&mixed, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH, 40.0);
    support::set_enum(&mixed, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, ORIENTATION_HORIZONTAL);
    let first = fixed_element(10.0, 12.0);
    support::append_child(&mixed, &first);
    let second = fixed_element(10.0, 12.0);
    support::append_child(&mixed, &second);

    UIElement::measure(&mixed, size(200.0, 200.0));
    UIElement::arrange(&mixed, rect(0.0, 0.0, 200.0, 200.0));
    let second_slot = UIElement::layout_slot(&second).expect("arranged");
    assert_eq!(
        (second_slot.x, second_slot.y, second_slot.width, second_slot.height),
        (40.0, 0.0, 40.0, 12.0),
        "ItemWidth fixed, ItemHeight from first child"
    );
}

/// `WrapGrid::ComputeAlignmentOffsets` for each HorizontalChildrenAlignment /
/// VerticalChildrenAlignment value (WinUI `WrapGrid_Partial.cpp:1249-1305`).
#[test]
fn alignment_offsets_match_winui() {
    let available = 100.0;
    let required = 40.0;
    let lines = 2_u32;

    assert_eq!(
        compute_alignment_offsets(ALIGN_LEFT_TOP, available, required, lines),
        (0.0, 0.0),
        "Left/Top"
    );
    assert_eq!(
        compute_alignment_offsets(ALIGN_CENTER, available, required, lines),
        (30.0, 0.0),
        "Center"
    );
    assert_eq!(
        compute_alignment_offsets(ALIGN_RIGHT_BOTTOM, available, required, lines),
        (60.0, 0.0),
        "Right/Bottom"
    );
    assert_eq!(
        compute_alignment_offsets(ALIGN_STRETCH, available, required, lines),
        (0.0, 20.0),
        "Stretch justification"
    );

    assert_eq!(
        compute_alignment_offsets(ALIGN_CENTER, f64::INFINITY, required, lines),
        (0.0, 0.0),
        "infinite available size"
    );
    assert_eq_zero(
        compute_alignment_offsets(ALIGN_CENTER, 30.0, required, lines),
        "Center with required > available",
    );
    assert_eq_zero(
        compute_alignment_offsets(ALIGN_RIGHT_BOTTOM, 30.0, required, lines),
        "Right/Bottom with required > available",
    );
    assert_eq_zero(
        compute_alignment_offsets(ALIGN_STRETCH, 30.0, required, lines),
        "Stretch with required > available",
    );
}

fn assert_eq_zero(actual: (f64, f64), label: &str) {
    assert_eq!(actual, (0.0, 0.0), "{label}");
}

// --- Translated Uno VSWG integration suite ----------------------------------------------

fn panel_with_eight_items(orientation: i64) -> (Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
    let panel = VariableSizedWrapGrid::create();
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    support::set_enum(&panel, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, orientation);
    let mut children = Vec::new();
    for _ in 0..8 {
        let child = sized_border("item", Some(100.0), Some(100.0));
        support::append_child(&panel, &child);
        children.push(child);
    }
    (panel, children)
}

fn assert_item_positions(panel: &Strong<DependencyObject>, children: &[Strong<DependencyObject>], expected: &[(f32, f32)]) {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    root.set_content(panel);
    root.layout().expect("layout");
    assert!(expected.len() <= children.len(), "expected count <= children count");
    for (index, (expected_x, expected_y)) in expected.iter().enumerate() {
        let offset = UIElement::layout_offset(&children[index]);
        assert_eq!(
            (offset.x.round(), offset.y.round()),
            (*expected_x, *expected_y),
            "item {index} position"
        );
    }
}

/// `VariableSizedWrapGridIntegrationTests.CanWrapItemsHorizontally`
/// (VariableSizedWrapGridIntegrationTests.cs:16-29).
#[test]
fn can_wrap_items_horizontally() {
    let (panel, children) = panel_with_eight_items(ORIENTATION_HORIZONTAL);
    let expected: Vec<(f32, f32)> = (0..8)
        .map(|i| (100.0 * (i % 3) as f32, 100.0 * (i / 3) as f32))
        .collect();
    assert_item_positions(&panel, &children, &expected);
}

/// `VariableSizedWrapGridIntegrationTests.CanWrapItemsVertically`
/// (VariableSizedWrapGridIntegrationTests.cs:31-43).
#[test]
fn can_wrap_items_vertically() {
    let (panel, children) = panel_with_eight_items(ORIENTATION_VERTICAL);
    let expected: Vec<(f32, f32)> = (0..8)
        .map(|i| (100.0 * (i / 3) as f32, 100.0 * (i % 3) as f32))
        .collect();
    assert_item_positions(&panel, &children, &expected);
}

/// `VariableSizedWrapGridIntegrationTests.CanChangeRowAndColumnSpans`
/// (VariableSizedWrapGridIntegrationTests.cs:45-69).
#[test]
fn can_change_row_and_column_spans() {
    let (panel, children) = panel_with_eight_items(ORIENTATION_HORIZONTAL);
    set_i32(&children[0], PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, 2);
    set_i32(&children[2], PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, 2);
    let expected = [
        (50.0, 0.0),
        (200.0, 0.0),
        (0.0, 150.0),
        (100.0, 100.0),
        (200.0, 100.0),
        (100.0, 200.0),
        (200.0, 200.0),
    ];
    assert_item_positions(&panel, &children, &expected);
}

