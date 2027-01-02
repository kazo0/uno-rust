//! VariableSizedWrapGrid layout tests (LAYT-02, D-21): oracle comparison at the four scales
//! (D-02, D-03), occupancy-map behaviour, alignment offsets and the translated Uno integration
//! suite (D-12).

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_UIELEMENT_USELAYOUTROUNDING, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, PROP_VARIABLESIZEDWRAPGRID_HORIZONTALCHILDRENALIGNMENT,
    PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH,
    PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION,
    PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, PROP_VARIABLESIZEDWRAPGRID_VERTICALCHILDRENALIGNMENT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::diagnostics::DiagnosticKind;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, Size, SizeF};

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

// --- Numbers of an app that are tiny or huge (D-03, plan 28-06) --------------------------

/// Counts the memory that the thread of a test has, and the most it had.
struct Counting;

thread_local! {
    static CURRENT: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(bytes: isize) {
    let _ = CURRENT.try_with(|current| {
        current.set(current.get() + bytes);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(current.get())));
    });
}

// SAFETY: every call goes to `System` with the arguments of the caller, so the contract is the one
// of `System`. The counters are cells without a destructor and never change a pointer.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        // SAFETY: see the impl.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        // SAFETY: see the impl.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MIB: isize = 1024 * 1024;

/// Runs `body` and returns the most memory that it had at one time. It must end in two seconds.
fn peak_of(what: &str, body: impl FnOnce()) -> isize {
    let before = CURRENT.get();
    PEAK.set(before);
    let start = Instant::now();
    body();
    let (elapsed, peak) = (start.elapsed(), PEAK.get() - before);
    println!("{what}: {elapsed:?}, {} KiB", peak / 1024);
    assert!(elapsed < Duration::from_secs(2), "{what}: {elapsed:?}");
    assert!(peak < 64 * MIB, "{what}: {peak} bytes");
    peak
}

fn wrap_grid(orientation: i64, item_width: f64, item_height: f64) -> Strong<DependencyObject> {
    let panel = VariableSizedWrapGrid::create();
    support::set_enum(&panel, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, orientation);
    support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH, item_width);
    support::set_f64(&panel, PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, item_height);
    panel
}

fn add_items(panel: &Strong<DependencyObject>, spans: &[(i32, i32)]) -> Vec<Strong<DependencyObject>> {
    let item = |(row_span, column_span): &(i32, i32)| {
        let child = fixed_element(1.0, 1.0);
        set_i32(&child, PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, *row_span);
        set_i32(&child, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, *column_span);
        support::append_child(panel, &child);
        child
    };
    spans.iter().map(item).collect()
}

fn lay_out(panel: &Strong<DependencyObject>, available: SizeF) {
    UIElement::measure(panel, available);
    let desired = UIElement::desired_size(panel);
    UIElement::arrange(panel, rect(0.0, 0.0, desired.width, desired.height));
}

fn replaced_numbers() -> usize {
    let records = uno_props::diagnostics::take_records();
    records.iter().filter(|record| record.kind == DiagnosticKind::NumberReplaced).count()
}

const ENDLESS: SizeF = SizeF { width: f32::INFINITY, height: f32::INFINITY };

#[test]
fn a_tiny_item_size_needs_little_memory() {
    for orientation in [ORIENTATION_HORIZONTAL, ORIENTATION_VERTICAL] {
        for tiny in [0.001, 0.000_001] {
            let (width, height) = if orientation == ORIENTATION_HORIZONTAL { (tiny, 10.0) } else { (10.0, tiny) };
            let panel = wrap_grid(orientation, width, height);
            let children = add_items(&panel, &[(1, 1); 10]);
            let peak = peak_of(&format!("ten items of {width} x {height}"), || lay_out(&panel, size(1000.0, 1000.0)));
            assert!(peak < MIB, "{peak} bytes");
            for child in &children {
                assert!(UIElement::layout_slot(child).is_some());
            }
            assert_eq!(replaced_numbers(), 0, "nothing was cut");
        }
    }
}

#[test]
fn huge_spans_need_little_memory() {
    const HUGE: i32 = i32::MAX;
    for orientation in [ORIENTATION_HORIZONTAL, ORIENTATION_VERTICAL] {
        for spans in [(HUGE, 1), (1, HUGE), (HUGE, HUGE)] {
            for items in [1, 20] {
                for (available, item) in [(ENDLESS, 10.0), (size(1000.0, 1000.0), 0.000_001)] {
                    let panel = wrap_grid(orientation, item, item);
                    let children = add_items(&panel, &vec![spans; items]);
                    // An item of 0.000001 px would be rounded to 0.
                    for child in &children {
                        let rounding = PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING);
                        child.set_value(rounding, Value::Bool(false)).expect("UseLayoutRounding");
                    }
                    let what = format!("{items} items of {spans:?}, {orientation}, {item}");
                    replaced_numbers();
                    let peak = peak_of(&what, || lay_out(&panel, available));
                    // `MAX_CELLS` are 16 MiB, and the list has half of that before it grows for the last time.
                    assert!(peak < 32 * MIB, "{what}: {peak} bytes");
                    for child in &children {
                        let slot = UIElement::layout_slot(child).unwrap_or_else(|| panic!("{what}: no place"));
                        assert!(slot.width > 0.0 && slot.height > 0.0, "{what}: {slot:?}");
                    }
                    assert_eq!(replaced_numbers(), 1, "{what}");
                    // The same numbers again: no second map beside the first one, and no second record.
                    UIElement::invalidate_measure(&panel);
                    peak_of(&what, || lay_out(&panel, available));
                    assert_eq!(replaced_numbers(), 0, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_cut_is_recorded_again_after_ordinary_numbers() {
    let panel = wrap_grid(ORIENTATION_HORIZONTAL, 10.0, 10.0);
    let child = add_items(&panel, &[(i32::MAX, i32::MAX)]).remove(0);
    let mut records = Vec::new();
    for span in [i32::MAX, 2, 2, i32::MAX] {
        set_i32(&child, PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, span);
        set_i32(&child, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN, span);
        lay_out(&panel, ENDLESS);
        records.push(replaced_numbers());
    }
    assert_eq!(records, [1, 0, 0, 1]);
}

const ITEM: Size = Size { width: 10.0, height: 7.0 };

/// The first column of an item, its first row, its columns and its rows.
fn place_of(map: &mut OccupancyMap, index: u32) -> Option<[f64; 4]> {
    map.set_current_item(index).then(|| {
        let rect = map.get_current_item_rect();
        [rect.x / ITEM.width, rect.y / ITEM.height, rect.width / ITEM.width, rect.height / ITEM.height]
    })
}

#[test]
fn many_items_stand_as_before() {
    const ITEMS: u32 = 200_000;
    for line in [ITEMS, 100] {
        let peak = peak_of(&format!("{ITEMS} items in lines of {line}"), || {
            let mut map = OccupancyMap::create_occupancy_map(line, ITEMS, false, ITEM, ITEMS);
            for item in 0..ITEMS {
                assert!(!map.find_and_fill_next_available_rect(1, 1, item + 1));
            }
            assert_eq!(map.find_used_grid_size(), (ITEMS.div_ceil(line), line));
            for item in 0..ITEMS {
                let expected = [f64::from(item / line), f64::from(item % line), 1.0, 1.0];
                assert_eq!(place_of(&mut map, item), Some(expected));
            }
            assert!(!map.is_cut());
        });
        // Four bytes for each cell and eight for each item, and the list while it grows.
        assert!(peak < 4 * MIB, "{peak} bytes");
    }
}

/// An item that reaches over the limit of the cells is cut, and the others keep what they ask for.
#[test]
fn only_an_item_that_does_not_fit_is_cut() {
    // 65,536 rows leave room for 64 columns.
    let mut map = OccupancyMap::create_occupancy_map(65_536, 1_000_000, false, ITEM, 5);
    for (index, rows, columns) in [(1, 60_000, 50), (2, 5_000, 50)] {
        assert!(!map.find_and_fill_next_available_rect(rows, columns, index));
    }
    assert!(!map.is_cut());
    for (index, rows, columns) in [(3, u32::MAX, u32::MAX), (4, 1, 1), (5, u32::MAX, 20)] {
        assert!(!map.find_and_fill_next_available_rect(rows, columns, index));
    }
    assert!(map.is_cut());
    let places: Vec<_> = (0..5).map(|index| place_of(&mut map, index).expect("a place")).collect();
    assert_eq!(places, [
        [0.0, 0.0, 50.0, 60_000.0],
        [0.0, 60_000.0, 50.0, 5_000.0],
        // 14 columns are left for three items.
        [50.0, 0.0, 4.0, 65_536.0],
        [54.0, 0.0, 1.0, 1.0],
        [55.0, 0.0, 9.0, 65_536.0],
    ]);
    assert!(map.find_and_fill_next_available_rect(1, 1, 6), "the map is full");
}

/// Numbers from a fixed seed (xorshift).
struct Seed(u64);

impl Seed {
    /// A number from `low` to `high`, both included.
    fn next(&mut self, low: u32, high: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + (self.0 % u64::from(high - low + 1)) as u32
    }
}

/// A grid as an app makes one.
#[derive(Debug)]
struct Ordinary {
    orientation: i64,
    spans: Vec<(i32, i32)>,
    available: SizeF,
    limit: u32,
}

impl Ordinary {
    fn next(seed: &mut Seed) -> Ordinary {
        let mut length = || if seed.next(0, 2) == 0 { f32::INFINITY } else { seed.next(5, 200) as f32 };
        let available = size(length(), length());
        let orientation = i64::from(seed.next(0, 1));
        let limit = if seed.next(0, 1) == 0 { 0 } else { seed.next(1, 8) };
        let items = seed.next(1, 30);
        let spans = (0..items).map(|_| (seed.next(1, 6) as i32, seed.next(1, 6) as i32)).collect();
        Ordinary { orientation, spans, available, limit }
    }

    /// The rows and the columns that `calculate_occupancy_map` asked for before plan 28-06, and the
    /// sum of the spans along a line.
    fn rows_and_columns(&self) -> (u32, u32, u32) {
        let rows: i32 = self.spans.iter().map(|(rows, _)| rows).sum();
        let columns: i32 = self.spans.iter().map(|(_, columns)| columns).sum();
        let (width, height) = (f64::from(self.available.width), f64::from(self.available.height));
        let (direct, indirect, line, lines) = if self.orientation == ORIENTATION_HORIZONTAL {
            (width / ITEM.width, height / ITEM.height, columns as u32, rows as u32)
        } else {
            (height / ITEM.height, width / ITEM.width, rows as u32, columns as u32)
        };
        let mut places = if direct.is_infinite() { line } else { (direct as u32).max(1) };
        if self.limit > 0 {
            places = places.min(self.limit);
        }
        (places, (indirect as u32).min(lines).max(1), line)
    }
}

/// Every item of 2,000 ordinary grids stands where the old map put it, and the keys find the same
/// neighbours.
#[test]
fn ordinary_grids_are_as_before() {
    let mut seed = Seed(0x2806_2027);
    for _ in 0..2000 {
        let grid = Ordinary::next(&mut seed);
        let is_horizontal = grid.orientation == ORIENTATION_HORIZONTAL;
        let (places, lines, sum) = grid.rows_and_columns();
        let items = grid.spans.len() as u32;
        let mut old = before::OccupancyMap::create_occupancy_map(places, lines, is_horizontal, ITEM, items);
        let mut new = OccupancyMap::create_occupancy_map(places.min(sum), lines, is_horizontal, ITEM, items);
        for (index, (rows, columns)) in (0..).zip(&grid.spans) {
            let (rows, columns) = (*rows as u32, *columns as u32);
            let is_full = old.find_and_fill_next_available_rect(rows, columns, index + 1);
            assert_eq!(new.find_and_fill_next_available_rect(rows, columns, index + 1), is_full, "{grid:?}");
            if is_full {
                old.update_element_count(index);
                new.update_element_count(index);
                break;
            }
        }
        let (line_count, items_per_line) = old.find_used_grid_size();
        assert_eq!(new.find_used_grid_size(), (line_count, items_per_line), "{grid:?}");
        assert!(!new.is_cut());

        for index in 0..items {
            for action in 0..8 {
                old.set_current_item(index);
                new.set_current_item(index);
                assert_eq!(
                    new.get_target_index_from_navigation_action(index, action, false),
                    old.get_target_index_from_navigation_action(index, action, false),
                    "item {index}, key {action}, {grid:?}"
                );
            }
        }

        let panel = wrap_grid(grid.orientation, ITEM.width, ITEM.height);
        set_i32(&panel, PROP_VARIABLESIZEDWRAPGRID_MAXIMUMROWSORCOLUMNS, grid.limit as i32);
        let children = add_items(&panel, &grid.spans);
        lay_out(&panel, grid.available);
        let desired = UIElement::desired_size(&panel);
        for (index, child) in (0..).zip(&children) {
            let expected = old.set_current_item(index).then(|| {
                let mut place = old.get_current_item_rect();
                // `vswg_arrange` does not clip an item that is longer than a line.
                let (rows, columns) = grid.spans[index as usize];
                if is_horizontal && place.x == 0.0 && columns as u32 >= items_per_line {
                    let width = (f64::from(columns) * ITEM.width).min(f64::from(desired.width));
                    place.width = place.width.max(width);
                } else if !is_horizontal && place.y == 0.0 && rows as u32 >= items_per_line {
                    let height = (f64::from(rows) * ITEM.height).min(f64::from(desired.height));
                    place.height = place.height.max(height);
                }
                rect(place.x as f32, place.y as f32, place.width as f32, place.height as f32)
            });
            assert_eq!(UIElement::layout_slot(child), expected, "item {index}, {grid:?}");
        }
        FIXED_SIZES.with_borrow_mut(HashMap::clear);
    }
}

/// The occupancy map from before plan 28-06, as it was, without its comments.
mod before {
    use uno_element::variable_sized_wrap_grid_occupancy_map::*;
    use uno_types::{Rect, Size};

    const BLOCK_SIZE: u32 = 50;

    pub struct OccupancyBlock {
        max_row: u32,
        max_col: u32,
        occupancy_array: Vec<Vec<u32>>,
        next_block: Option<Box<OccupancyBlock>>,
    }

    impl OccupancyBlock {
        pub fn create_occupancy_block(max_row: u32, max_col: u32) -> OccupancyBlock {
            let column_size = max_col.min(BLOCK_SIZE);
            OccupancyBlock {
                max_row,
                max_col,
                occupancy_array: (0..max_row)
                    .map(|_| vec![0_u32; column_size as usize])
                    .collect(),
                next_block: None,
            }
        }

        pub fn set_item(&mut self, row_index: u32, col_index: u32, element_index: u32) {
            if col_index >= self.max_col || row_index >= self.max_row {
                return;
            }
            let mut col = col_index;
            let block = self.get_block(&mut col);
            if let Some(slot) = block
                .occupancy_array
                .get_mut(row_index as usize)
                .and_then(|row| row.get_mut(col as usize))
            {
                *slot = element_index;
            }
        }

        pub fn is_occupied(&mut self, row_index: u32, col_index: u32) -> bool {
            self.get_item(row_index, col_index) != 0
        }

        pub fn get_item(&mut self, row_index: u32, col_index: u32) -> u32 {
            if col_index >= self.max_col || row_index >= self.max_row {
                return 0;
            }
            let mut col = col_index;
            let block = self.get_block(&mut col);
            block
                .occupancy_array
                .get(row_index as usize)
                .and_then(|row| row.get(col as usize))
                .copied()
                .unwrap_or(0)
        }

        fn get_block(&mut self, col_index: &mut u32) -> &mut OccupancyBlock {
            let mut max_col = self.max_col;
            let mut block = self;
            while *col_index >= BLOCK_SIZE {
                *col_index -= BLOCK_SIZE;
                if block.next_block.is_none() {
                    max_col = max_col.saturating_sub(BLOCK_SIZE);
                    block.next_block = Some(Box::new(OccupancyBlock::create_occupancy_block(
                        block.max_row,
                        max_col,
                    )));
                }
                block = block.next_block.as_mut().expect("next block was created");
            }
            block
        }
    }

    #[derive(Clone, Copy, Default)]
    struct MapLocation {
        col_index: u32,
        row_index: u32,
    }

    pub struct OccupancyMap {
        is_horizontal_orientation: bool,
        max_col: u32,
        max_row: u32,
        current_row_index: u32,
        current_column_index: u32,
        item_size: Size,
        occupancy_block: OccupancyBlock,
        element_location: Vec<MapLocation>,
        element_count: u32,
        max_used_row: u32,
        max_used_col: u32,
    }

    impl OccupancyMap {
        pub fn create_occupancy_map(
            max_row: u32,
            max_col: u32,
            is_horizontal_orientation: bool,
            item_size: Size,
            item_count: u32,
        ) -> OccupancyMap {
            OccupancyMap {
                is_horizontal_orientation,
                max_col,
                max_row,
                current_row_index: 0,
                current_column_index: 0,
                item_size,
                occupancy_block: OccupancyBlock::create_occupancy_block(max_row, max_col),
                element_location: vec![MapLocation::default(); item_count as usize],
                element_count: item_count,
                max_used_row: 0,
                max_used_col: 0,
            }
        }

        pub fn get_current_element_index(&mut self) -> u32 {
            self.occupancy_block
                .get_item(self.current_row_index, self.current_column_index)
        }

        pub fn update_element_count(&mut self, element_count: u32) {
            self.element_count = element_count;
        }

        pub fn set_current_item(&mut self, element_index: u32) -> bool {
            self.current_column_index = 0;
            self.current_row_index = 0;

            if self.element_count > element_index {
                let point = self.element_location[element_index as usize];
                self.current_column_index = point.col_index;
                self.current_row_index = point.row_index;
                true
            } else {
                false
            }
        }

        pub fn get_current_item_rect(&mut self) -> Rect {
            let mut element_rect = Rect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            };
            let value = self.get_current_element_index();

            let mut col_left_index = self.current_column_index as i32;
            let mut out_value = value;
            while value == out_value {
                col_left_index -= 1;
                if col_left_index < 0 {
                    break;
                }
                out_value = self
                    .occupancy_block
                    .get_item(self.current_row_index, col_left_index as u32);
            }
            col_left_index += 1;

            let mut col_right_index = self.current_column_index as i32;
            out_value = value;
            while value == out_value {
                col_right_index += 1;
                if col_right_index >= self.max_col as i32 {
                    break;
                }
                out_value = self
                    .occupancy_block
                    .get_item(self.current_row_index, col_right_index as u32);
            }
            col_right_index -= 1;

            let mut row_top_index = self.current_row_index as i32;
            out_value = value;
            while value == out_value {
                row_top_index -= 1;
                if row_top_index < 0 {
                    break;
                }
                out_value = self
                    .occupancy_block
                    .get_item(row_top_index as u32, self.current_column_index);
            }
            row_top_index += 1;

            let mut row_bottom_index = self.current_row_index as i32;
            out_value = value;
            while value == out_value {
                row_bottom_index += 1;
                if row_bottom_index >= self.max_row as i32 {
                    break;
                }
                out_value = self
                    .occupancy_block
                    .get_item(row_bottom_index as u32, self.current_column_index);
            }
            row_bottom_index -= 1;

            let col_span = (col_right_index - col_left_index + 1) as f64;
            let row_span = (row_bottom_index - row_top_index + 1) as f64;
            if self.is_horizontal_orientation {
                element_rect.x = self.item_size.width * f64::from(self.current_row_index);
                element_rect.y = self.item_size.height * f64::from(self.current_column_index);
                element_rect.width = self.item_size.width * row_span;
                element_rect.height = self.item_size.height * col_span;
            } else {
                element_rect.x = self.item_size.width * f64::from(self.current_column_index);
                element_rect.y = self.item_size.height * f64::from(self.current_row_index);
                element_rect.width = self.item_size.width * col_span;
                element_rect.height = self.item_size.height * row_span;
            }

            element_rect
        }

        pub fn fill_current_item_rect(
            &mut self,
            row_span: u32,
            column_span: u32,
            element_index: u32,
        ) {
            for column in 0..column_span {
                for row in 0..row_span {
                    if self.current_column_index + column < self.max_col
                        && self.current_row_index + row < self.max_row
                    {
                        self.occupancy_block.set_item(
                            self.current_row_index + row,
                            self.current_column_index + column,
                            element_index,
                        );
                    }
                }
            }

            let location = MapLocation {
                row_index: self.current_row_index,
                col_index: self.current_column_index,
            };
            if let Some(slot) = self.element_location.get_mut(element_index.saturating_sub(1) as usize)
            {
                *slot = location;
            }

            self.current_row_index += row_span;
            if self.current_row_index >= self.max_row {
                self.current_row_index = 0;
                self.current_column_index += 1;
            }
        }

        pub fn find_and_fill_next_available_rect(
            &mut self,
            row_span: u32,
            column_span: u32,
            value: u32,
        ) -> bool {
            let (row_span_oriented, column_span_oriented) = if self.is_horizontal_orientation {
                (column_span, row_span)
            } else {
                (row_span, column_span)
            };

            let is_map_full = self.find_next_available_rect_internal(
                row_span_oriented,
                column_span_oriented,
            );
            if !is_map_full {
                self.fill_current_item_rect(row_span_oriented, column_span_oriented, value);
            }
            is_map_full
        }

        fn find_next_available_rect_internal(&mut self, mut row_span: u32, mut column_span: u32) -> bool {
            if row_span > self.max_row {
                row_span = self.max_row;
            }
            if column_span > self.max_col {
                column_span = self.max_col;
            }

            while self.current_column_index < self.max_col {
                let mut is_occupied = true;

                if self.current_row_index == self.max_row {
                    self.current_row_index = 0;
                    self.current_column_index += 1;
                }

                for j in 0..column_span {
                    if j + self.current_column_index >= self.max_col {
                        column_span = self.max_col - self.current_column_index;
                        break;
                    }

                    for i in 0..row_span {
                        is_occupied = true;
                        if self.current_row_index + i < self.max_row
                            && self.current_column_index + j < self.max_col
                        {
                            is_occupied = self.occupancy_block.is_occupied(
                                self.current_row_index + i,
                                self.current_column_index + j,
                            );
                        }

                        if is_occupied {
                            break;
                        }
                    }

                    if is_occupied {
                        break;
                    }
                }

                if is_occupied {
                    self.current_row_index += 1;
                    if self.current_row_index == self.max_row
                        || self.current_row_index + row_span > self.max_row
                    {
                        self.current_row_index = 0;
                        self.current_column_index += 1;
                    }
                } else {
                    break;
                }
            }

            if self.current_column_index >= self.max_col || self.current_row_index >= self.max_row {
                self.current_column_index = 0;
                self.current_row_index = 0;
                true
            } else {
                false
            }
        }

        pub fn find_used_grid_size(&mut self) -> (u32, u32) {
            let mut colindex = 0_u32;
            let mut rowindex = 0_u32;

            for j in 0..self.max_col {
                for i in 0..self.max_row {
                    if self.occupancy_block.is_occupied(i, j) {
                        colindex = j;
                        break;
                    }
                }
            }

            for j in 0..self.max_row {
                for i in 0..self.max_col {
                    if self.occupancy_block.is_occupied(j, i) {
                        rowindex = j;
                        break;
                    }
                }
            }

            let max_col_index = colindex + 1;
            let max_row_index = rowindex + 1;
            self.max_used_row = rowindex + 1;
            self.max_used_col = colindex + 1;
            (max_col_index, max_row_index)
        }

        pub fn get_target_index_from_navigation_action(
            &mut self,
            source_index: u32,
            action: i64,
            _allow_wrap: bool,
        ) -> (u32, bool) {
            let mut action_valid_for_source_index = false;
            let mut computed_target_index = 0_u32;

            if source_index > self.element_count {
                return (computed_target_index, action_valid_for_source_index);
            }

            let current_element_index = self
                .occupancy_block
                .get_item(self.current_row_index, self.current_column_index);

            if current_element_index != source_index + 1
                && let Some(point) = self.element_location.get(source_index as usize).copied() {
                    self.current_row_index = point.row_index;
                    self.current_column_index = point.col_index;
                }

            if action == KEY_NAVIGATION_FIRST || action == KEY_NAVIGATION_LAST {
                if action == KEY_NAVIGATION_FIRST {
                    self.current_row_index = 0;
                    self.current_column_index = 0;
                    action_valid_for_source_index = true;
                } else if self.element_count > 0 {
                    let point = self.element_location[(self.element_count - 1) as usize];
                    self.current_row_index = point.row_index;
                    self.current_column_index = point.col_index;
                    action_valid_for_source_index = true;
                }
            } else if self.is_horizontal_orientation {
                match action {
                    KEY_NAVIGATION_LEFT => {
                        let mut index = self.current_row_index;
                        action_valid_for_source_index = self.move_up_or_left(&mut index);
                    }
                    KEY_NAVIGATION_RIGHT => {
                        let mut index = self.current_row_index;
                        action_valid_for_source_index =
                            self.move_down_or_right(&mut index, self.max_used_row);
                    }
                    KEY_NAVIGATION_UP => {
                        let mut index = self.current_column_index;
                        action_valid_for_source_index = self.move_up_or_left(&mut index);
                    }
                    KEY_NAVIGATION_DOWN => {
                        let mut index = self.current_column_index;
                        action_valid_for_source_index =
                            self.move_down_or_right(&mut index, self.max_used_col);
                    }
                    _ => {}
                }
            } else {
                match action {
                    KEY_NAVIGATION_LEFT => {
                        let mut index = self.current_column_index;
                        action_valid_for_source_index = self.move_up_or_left(&mut index);
                    }
                    KEY_NAVIGATION_RIGHT => {
                        let mut index = self.current_column_index;
                        action_valid_for_source_index =
                            self.move_down_or_right(&mut index, self.max_used_col);
                    }
                    KEY_NAVIGATION_UP => {
                        let mut index = self.current_row_index;
                        action_valid_for_source_index = self.move_up_or_left(&mut index);
                    }
                    KEY_NAVIGATION_DOWN => {
                        let mut index = self.current_row_index;
                        action_valid_for_source_index =
                            self.move_down_or_right(&mut index, self.max_used_row);
                    }
                    _ => {}
                }
            }

            if action_valid_for_source_index {
                computed_target_index = self
                    .occupancy_block
                    .get_item(self.current_row_index, self.current_column_index);
            }

            (computed_target_index, action_valid_for_source_index)
        }

        fn move_up_or_left(&mut self, move_direction_index: &mut u32) -> bool {
            let mut is_handled = false;
            let mut current_element_index = self
                .occupancy_block
                .get_item(self.current_row_index, self.current_column_index);
            let element_index = current_element_index;

            while element_index == current_element_index || current_element_index == 0 {
                if *move_direction_index == 0 {
                    return is_handled;
                } else {
                    *move_direction_index -= 1;
                }

                current_element_index = self
                    .occupancy_block
                    .get_item(self.current_row_index, self.current_column_index);
            }

            is_handled = true;
            is_handled
        }

        fn move_down_or_right(
            &mut self,
            move_direction_index: &mut u32,
            max_count_in_move_direction: u32,
        ) -> bool {
            let mut is_handled = false;
            let mut current_element_index = self
                .occupancy_block
                .get_item(self.current_row_index, self.current_column_index);
            let element_index = current_element_index;

            while element_index == current_element_index || current_element_index == 0 {
                if *move_direction_index >= max_count_in_move_direction.saturating_sub(1) {
                    return is_handled;
                } else {
                    *move_direction_index += 1;
                }

                current_element_index = self
                    .occupancy_block
                    .get_item(self.current_row_index, self.current_column_index);
            }

            is_handled = true;
            is_handled
        }
    }
}
