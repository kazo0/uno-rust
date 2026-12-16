//! Canvas layout tests (LAYT-02): oracle comparisons at the four scales (D-02, D-03), the
//! attached Left/Top arrange behaviour and the tests translated from Uno's Canvas suites (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF};

use uno_element::{Canvas, FrameworkElement, LayoutStorage, UIElement};

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn fixed_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = uno_element::Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn set_left(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_CANVAS_LEFT, value);
}

fn set_top(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_CANVAS_TOP, value);
}

// --- Oracle scene ------------------------------------------------------------------------

thread_local! {
    static FIXED: RefCell<HashMap<usize, SizeF>> = RefCell::new(HashMap::new());
}

static FIXED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(fixed_measure),
    arrange_override: Some(fixed_arrange),
    ..ClassVTable::EMPTY
};

fn fixed_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    FIXED.with(|sizes| sizes.borrow().get(&address(element)).copied().unwrap_or_default())
}

fn fixed_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn fixed_element(measured: SizeF) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    FIXED.with(|sizes| sizes.borrow_mut().insert(address(&element), measured));
    element
}

/// Builds the `canvas-attached-measure` scene: the same tree as the C# oracle scene.
fn build_canvas_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        scale,
    );
    let panel = support::slot_panel::create();
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", panel.clone());

    let canvas = Canvas::create();
    nodes.insert("canvas", canvas.clone());

    let fixed_child = fixed_border(40.0, 20.0);
    set_left(&fixed_child, 10.4);
    set_top(&fixed_child, 3.6);
    support::append_child(&canvas, &fixed_child);
    nodes.insert("left_top_child", fixed_child);

    let no_size = fixed_element(SizeF {
        width: 17.3,
        height: 9.7,
    });
    set_left(&no_size, 25.6);
    set_top(&no_size, 12.2);
    support::append_child(&canvas, &no_size);
    nodes.insert("no_size_child", no_size);

    let inner = Canvas::create();
    set_left(&inner, 5.3);
    set_top(&inner, 7.7);
    let inner_child = fixed_border(10.0, 10.0);
    set_left(&inner_child, 1.4);
    set_top(&inner_child, 2.6);
    support::append_child(&inner, &inner_child);
    support::append_child(&canvas, &inner);
    nodes.insert("inner_canvas", inner);
    nodes.insert("inner_child", inner_child);

    support::slot_panel::add(
        &panel,
        canvas,
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0,
        },
    );

    root.set_content(&panel);
    (root, nodes)
}

#[test]
fn canvas_attached_measure_matches_oracle() {
    for scale in SCALES {
        let oracle = support::oracle("canvas-attached-measure", scale);
        let (root, nodes) = build_canvas_scene(scale);
        root.layout().expect("layout pass");
        for name in [
            "root",
            "canvas",
            "left_top_child",
            "no_size_child",
            "inner_canvas",
            "inner_child",
        ] {
            support::assert_node(&nodes[name], &oracle, name, scale);
        }
    }
}

// --- Behaviours --------------------------------------------------------------------------

/// `CCanvas::MeasureOverride` (canvas.cpp:20-41): the Canvas desired size is 0x0 whatever its
/// children measure to, and each child is measured with an infinite constraint.
#[test]
fn canvas_zero_desired_size_regardless_of_children() {
    let canvas = Canvas::create();
    let child = fixed_border(40.0, 20.0);
    support::append_child(&canvas, &child);
    let inner = Canvas::create();
    support::append_child(&inner, &fixed_border(10.0, 10.0));
    support::append_child(&canvas, &inner);

    UIElement::measure(
        &canvas,
        SizeF {
            width: 200.0,
            height: 100.0,
        },
    );
    assert_eq!(UIElement::desired_size(&canvas), SizeF::default());
    assert_eq!(
        UIElement::desired_size(&child),
        SizeF {
            width: 40.0,
            height: 20.0
        }
    );
    assert_eq!(UIElement::desired_size(&inner), SizeF::default());
}

/// `CCanvas::ArrangeOverride` (canvas.cpp:43-78): a child at fractional Left/Top is arranged at
/// those coordinates, rounded through layout rounding at the element's scale, with its desired
/// size.
#[test]
fn left_top_fractional_child_arranged_at_rounded_coordinates() {
    for (scale, expected_x, expected_y) in [
        (1.00_f32, 10.0_f32, 4.0_f32),
        (1.25, 10.4, 3.2),
        (1.50, 10.666667, 3.3333333),
        (1.75, 10.285714, 3.4285715),
    ] {
        let root = support::TestRoot::new(
            SizeF {
                width: 200.0,
                height: 100.0,
            },
            scale,
        );
        let canvas = Canvas::create();
        let child = fixed_border(40.0, 20.0);
        set_left(&child, 10.4);
        set_top(&child, 3.6);
        support::append_child(&canvas, &child);
        root.set_content(&canvas);
        root.layout().expect("layout pass");

        assert_eq!(
            UIElement::layout_slot(&child).expect("arranged"),
            RectF {
                x: expected_x,
                y: expected_y,
                width: 40.0,
                height: 20.0,
            },
            "child slot at scale {scale}"
        );
        assert_eq!(
            UIElement::layout_offset(&child),
            uno_types::PointF {
                x: expected_x,
                y: expected_y
            },
            "child offset at scale {scale}"
        );
        assert_eq!(
            UIElement::render_size(&child),
            SizeF {
                width: 40.0,
                height: 20.0
            }
        );
    }
}

#[derive(Default)]
struct MeasureCounter {
    measures: u32,
}

thread_local! {
    static MEASURE_COUNTERS: RefCell<HashMap<usize, MeasureCounter>> =
        RefCell::new(HashMap::new());
}

static COUNTING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(counting_measure),
    arrange_override: Some(counting_arrange),
    ..ClassVTable::EMPTY
};

fn counting_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    MEASURE_COUNTERS.with(|counters| {
        counters
            .borrow_mut()
            .entry(address(element))
            .or_default()
            .measures += 1;
    });
    SizeF {
        width: 40.0,
        height: 20.0,
    }
}

fn counting_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn measure_count(element: &DependencyObject) -> u32 {
    MEASURE_COUNTERS.with(|counters| {
        counters
            .borrow()
            .get(&address(element))
            .map_or(0, |counter| counter.measures)
    })
}

fn layout_flags(
    element: &DependencyObject,
) -> (bool, bool, bool, bool) {
    element
        .layout_storage::<LayoutStorage, _>(|state| {
            (
                state.measure_dirty,
                state.measure_dirty_path,
                state.arrange_dirty,
                state.arrange_dirty_path,
            )
        })
        .unwrap_or((false, false, false, false))
}

/// Uno `Canvas.OnLeftChanged`/`OnTopChanged` (Canvas.cs:23-33, 40-50): changing `Canvas.Left`
/// invalidates the canvas's arrange only, without re-measuring the tree.
#[test]
fn changing_canvas_left_invalidates_arrange_only() {
    MEASURE_COUNTERS.with(|counters| counters.borrow_mut().clear());
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let child = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &COUNTING_VTABLE);
    set_left(&child, 10.0);
    support::append_child(&canvas, &child);
    root.set_content(&canvas);
    root.layout().expect("layout pass");

    assert_eq!(measure_count(&child), 1, "first layout measures the child once");
    assert_eq!(
        UIElement::layout_slot(&child).expect("arranged").x,
        10.0
    );

    // Change Canvas.Left on the child: the canvas must require arrange, not measure.
    set_left(&child, 30.0);
    let (canvas_measure_dirty, canvas_measure_path, canvas_arrange_dirty, _) =
        layout_flags(&canvas);
    assert!(!canvas_measure_dirty, "Canvas.Left does not dirty measure");
    assert!(!canvas_measure_path, "Canvas.Left does not dirty the measure path");
    assert!(canvas_arrange_dirty, "Canvas.Left dirties the canvas arrange");
    assert!(
        !layout_flags(&child).0,
        "the child itself is not measure-dirty after Canvas.Left changes"
    );

    root.layout().expect("arrange-only layout pass");
    assert_eq!(
        measure_count(&child),
        1,
        "no re-measure after Canvas.Left changes"
    );
    assert_eq!(
        UIElement::layout_slot(&child).expect("arranged").x,
        30.0,
        "the child is arranged at its new Left"
    );
}

/// T-03-20: a NaN `Canvas.Left`/`Canvas.Top` is treated as 0 so no NaN reaches the layout slot
/// or the child's offset.
#[test]
fn nan_canvas_left_and_top_treated_as_zero() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let child = fixed_border(40.0, 20.0);
    set_left(&child, f64::NAN);
    set_top(&child, f64::NAN);
    support::append_child(&canvas, &child);
    root.set_content(&canvas);
    root.layout().expect("layout pass");

    let slot = UIElement::layout_slot(&child).expect("arranged");
    assert_eq!(
        slot,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 40.0,
            height: 20.0
        }
    );
    assert!(!slot.x.is_nan() && !slot.y.is_nan());
    let offset = UIElement::layout_offset(&child);
    assert_eq!((offset.x, offset.y), (0.0, 0.0));
}

// --- Ported from Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs

/// Ported from `Canvas_Measurement_Tests.When_Measure_CanvasChildren`: a Border inside a Canvas
/// is measured with infinite size like a Border outside it, so both keep their 50x50 size. The
/// original uses a Grid; here a SlotPanel stands in for the Grid (Grid is plan 03-15).
#[test]
fn when_measure_canvas_children() {
    support::slot_panel::clear();
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    let grid = support::slot_panel::create();
    let slot = RectF {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 300.0,
    };
    let available = SizeF {
        width: 400.0,
        height: 300.0,
    };

    let canvas = Canvas::create();
    let in_border = fixed_border(50.0, 50.0);
    support::set_enum(&in_border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::append_child(&canvas, &in_border);
    support::slot_panel::add(&grid, canvas, available, slot);

    let out_border = fixed_border(50.0, 50.0);
    support::set_enum(&out_border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    support::slot_panel::add(&grid, out_border.clone(), available, slot);

    root.set_content(&grid);
    root.layout().expect("layout pass");

    assert_eq!(
        UIElement::desired_size(&in_border),
        UIElement::desired_size(&out_border),
        "Border in canvas measurement"
    );
    assert_eq!(
        UIElement::render_size(&in_border),
        UIElement::render_size(&out_border),
        "Border in canvas measurement"
    );
    assert_eq!(
        UIElement::render_size(&in_border),
        SizeF {
            width: 50.0,
            height: 50.0
        }
    );
}
