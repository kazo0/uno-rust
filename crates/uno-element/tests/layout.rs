//! FrameworkElement layout tests (LAYT-01). Expected numbers come from the committed Uno
//! oracle JSON in `tests/oracle/layout` (D-02, D-03), never from this implementation.

mod support;

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_MAXWIDTH, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FRAMEWORKELEMENT,
    TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::{RectF, SizeF, Thickness};

use uno_element::{ContentControl, FrameworkElement, Panel, StackPanel, UIElement, UIElementCollection};

thread_local! {
    /// Per-element measured size returned by `TEST_VTABLE`'s measure override.
    static MEASURED: RefCell<HashMap<usize, SizeF>> = RefCell::new(HashMap::new());
    /// Per-panel `(available, slot)` pairs for `SLOT_PANEL_VTABLE`.
    static SLOTS: RefCell<HashMap<usize, Vec<(SizeF, RectF)>>> = RefCell::new(HashMap::new());
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

// --- Task 1 tracer: a fixed-size custom FrameworkElement -------------------------------

/// A custom `FrameworkElement` with fixed measure/arrange overrides: the Rust counterpart of
/// the oracle scene's `FixedElement`.
static FIXED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(fixed_measure),
    arrange_override: Some(fixed_arrange),
    ..ClassVTable::EMPTY
};

fn fixed_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    SizeF {
        width: 33.3,
        height: 17.7,
    }
}

fn fixed_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn fixed_element() -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    // HorizontalAlignment.Center = 1, VerticalAlignment.Center = 1 (the oracle scene's values).
    set_enum(
        &element,
        PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
        1,
    );
    set_enum(&element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    element
}

#[test]
fn fe_fixed_measure_matches_oracle_at_four_scales() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-fixed-measure", scale);
        let window = SizeF {
            width: oracle.window[0] as f32,
            height: oracle.window[1] as f32,
        };
        let root = support::TestRoot::new(window, scale);
        let fixed = fixed_element();
        root.set_content(&fixed);
        root.layout().expect("layout pass");

        assert_node(&fixed, &oracle, "fixed", scale);
    }
}

// --- Task 2: FrameworkElement constraints ----------------------------------------------

/// A custom `FrameworkElement` whose measure override returns a per-element measured size
/// (`MEASURED`, default 0x0) and whose arrange override returns the final size.
static TEST_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(test_measure),
    arrange_override: Some(test_arrange),
    ..ClassVTable::EMPTY
};

fn test_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    let ptr = address(element);
    MEASURED.with(|sizes| sizes.borrow().get(&ptr).copied().unwrap_or_default())
}

fn test_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// A minimal custom `Panel` that measures each child with a given available size and arranges
/// it in a given slot: the Rust counterpart of the oracle scene's `SlotPanel`.
static SLOT_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    create: Some(create_slot_panel),
    measure_override: Some(slot_panel_measure),
    arrange_override: Some(slot_panel_arrange),
    ..ClassVTable::EMPTY
};

fn create_slot_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    Panel::create_with_vtable(type_index, &SLOT_PANEL_VTABLE)
}

fn slots_for(element: &DependencyObject) -> Vec<(SizeF, RectF)> {
    let ptr = address(element);
    SLOTS.with(|slots| slots.borrow().get(&ptr).cloned().unwrap_or_default())
}

fn slot_panel_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    let slots = slots_for(element);
    if let Some(children) = Panel::children(element) {
        for (index, (available, _)) in slots.iter().enumerate() {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index as u32) {
                UIElement::measure(&child, *available);
            }
        }
    }
    SizeF::default()
}

fn slot_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let slots = slots_for(element);
    if let Some(children) = Panel::children(element) {
        for (index, (_, slot)) in slots.iter().enumerate() {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index as u32) {
                UIElement::arrange(&child, *slot);
            }
        }
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn set_margin(element: &DependencyObject, margin: Thickness) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(StructValue::Thickness(margin)),
        )
        .expect("margin");
}

fn set_measured(element: &DependencyObject, size: SizeF) {
    let ptr = address(element);
    MEASURED.with(|sizes| {
        sizes.borrow_mut().insert(ptr, size);
    });
}

fn new_test_element() -> Strong<DependencyObject> {
    DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &TEST_VTABLE)
}

const SLOT_FULL: RectF = RectF {
    x: 0.0,
    y: 0.0,
    width: 200.0,
    height: 100.0,
};

const AVAILABLE_FULL: SizeF = SizeF {
    width: 200.0,
    height: 100.0,
};

/// Builds the `fe-margin-alignment-minmax` tree: the same cases and slots as the oracle scene.
fn build_constraint_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    // Each scale rebuilds the tree on the same test thread; clear per-address state so an
    // element address reused from the previous scale starts fresh.
    MEASURED.with(|sizes| sizes.borrow_mut().clear());
    SLOTS.with(|slots| slots.borrow_mut().clear());
    let root = support::TestRoot::new(AVAILABLE_FULL, scale);
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &SLOT_PANEL_VTABLE);
    let children = Panel::children(&panel).expect("panel children");
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    let mut specs: Vec<(SizeF, RectF)> = Vec::new();

    // margin: Width 40, Height 20, Margin(10,5,0,0), Center/Center, slot 0,0,200,100.
    let margin = new_test_element();
    set_f64(&margin, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    set_f64(&margin, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    set_margin(
        &margin,
        Thickness {
            left: 10.0,
            top: 5.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    set_enum(&margin, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    set_enum(&margin, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    nodes.insert("margin", margin.clone());
    specs.push((AVAILABLE_FULL, SLOT_FULL));
    UIElementCollection::append(&children, Value::Object(margin)).expect("append margin");

    // min_wins: MinWidth 50, MaxWidth 30, Height 20; available 49, 50, 51; slot 0,0,50,20.
    for (name, available) in [
        ("min_wins_49", 49.0_f32),
        ("min_wins_50", 50.0),
        ("min_wins_51", 51.0),
    ] {
        let element = new_test_element();
        set_f64(&element, PROP_FRAMEWORKELEMENT_MINWIDTH, 50.0);
        set_f64(&element, PROP_FRAMEWORKELEMENT_MAXWIDTH, 30.0);
        set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        nodes.insert(name, element.clone());
        specs.push((
            SizeF {
                width: available,
                height: 20.0,
            },
            RectF {
                x: 0.0,
                y: 0.0,
                width: 50.0,
                height: 20.0,
            },
        ));
        UIElementCollection::append(&children, Value::Object(element)).expect("append min_wins");
    }

    // max_clamps: Width 60, MaxWidth 40, Height 20, slot 0,0,200,100.
    let max_clamps = new_test_element();
    set_f64(&max_clamps, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    set_f64(&max_clamps, PROP_FRAMEWORKELEMENT_MAXWIDTH, 40.0);
    set_f64(&max_clamps, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    nodes.insert("max_clamps", max_clamps.clone());
    specs.push((AVAILABLE_FULL, SLOT_FULL));
    UIElementCollection::append(&children, Value::Object(max_clamps)).expect("append max_clamps");

    // stretch_explicit: Width 60, Height 20, default Stretch alignment.
    let stretch_explicit = new_test_element();
    set_f64(&stretch_explicit, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    set_f64(&stretch_explicit, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    nodes.insert("stretch_explicit", stretch_explicit.clone());
    specs.push((AVAILABLE_FULL, SLOT_FULL));
    UIElementCollection::append(&children, Value::Object(stretch_explicit))
        .expect("append stretch_explicit");

    // unclipped: override returns 300x150, available 100x50, slot 0,0,100,50.
    let unclipped = new_test_element();
    set_measured(
        &unclipped,
        SizeF {
            width: 300.0,
            height: 150.0,
        },
    );
    nodes.insert("unclipped", unclipped.clone());
    specs.push((
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        RectF {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
    ));
    UIElementCollection::append(&children, Value::Object(unclipped)).expect("append unclipped");

    let ptr = address(&panel);
    SLOTS.with(|slots| {
        slots.borrow_mut().insert(ptr, specs);
    });
    root.set_content(&panel);
    (root, nodes)
}

/// Asserts `element`'s desired size, layout slot, render size and offset against the oracle
/// node `name` as `f32` (D-01).
fn assert_node(
    element: &DependencyObject,
    oracle: &support::OracleScene,
    name: &str,
    scale: f32,
) {
    assert_node_with_offset(element, oracle, name, scale, None);
}

/// `assert_node`, with `offset_override` supplying the WinUI C++ value where Uno's f64 layout
/// disagrees by a sub-pixel amount (D-02; see `tracking/deviations/03-04-layout-rounding.md`).
fn assert_node_with_offset(
    element: &DependencyObject,
    oracle: &support::OracleScene,
    name: &str,
    scale: f32,
    offset_override: Option<(f32, f32)>,
) {
    let expected = oracle.node(name);
    assert_eq!(
        UIElement::desired_size(element),
        SizeF {
            width: expected.desired[0] as f32,
            height: expected.desired[1] as f32,
        },
        "{name} desired size at scale {scale}"
    );
    assert_eq!(
        UIElement::layout_slot(element).expect("arranged"),
        RectF {
            x: expected.layout_slot[0] as f32,
            y: expected.layout_slot[1] as f32,
            width: expected.layout_slot[2] as f32,
            height: expected.layout_slot[3] as f32,
        },
        "{name} layout slot at scale {scale}"
    );
    assert_eq!(
        UIElement::render_size(element),
        SizeF {
            width: expected.render_size[0] as f32,
            height: expected.render_size[1] as f32,
        },
        "{name} render size at scale {scale}"
    );
    let offset = UIElement::layout_offset(element);
    let expected_offset = offset_override.unwrap_or((
        expected.actual_offset[0] as f32,
        expected.actual_offset[1] as f32,
    ));
    assert_eq!(
        (offset.x, offset.y),
        expected_offset,
        "{name} actual offset at scale {scale}"
    );
}

#[test]
fn margin_alignment_offsets_match_oracle_at_four_scales() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-margin-alignment-minmax", scale);
        let (root, nodes) = build_constraint_scene(scale);
        root.layout().expect("layout pass");
        // D-02: WinUI's f32 chain disagrees with Uno's f64 arithmetic on margin's ActualOffset
        // at two scales (see tracking/deviations/03-04-layout-rounding.md):
        //   1.5, Y: rounded margin top = LayoutRound(5, 1.5) = 8 / 1.5 = 5.3333335f;
        //     client height 100 - 5.3333335f = 94.666664f;
        //     offset (94.666664f - 20f) / 2 + 5f = 42.333332f;
        //     42.33333206176758 * 1.5 = 63.4999981 -> floor(63.9999981) = 63 -> 63 / 1.5 = 42.0.
        //     Uno (f64) gets 63.5 -> 64 / 1.5 = 42.666668.
        //   1.75, X: rounded margin left = LayoutRound(10, 1.75) = 18 / 1.75 = 10.285715f;
        //     client width 200 - 10.285715f = 189.71428f;
        //     offset (189.71428f - 40f) / 2 + 10f = 84.85714f;
        //     84.85713958740234 * 1.75 = 148.499994 -> floor(148.999994) = 148
        //     -> 148 / 1.75 = 84.57143.
        //     Uno (f64) gets 148.5 -> 149 / 1.75 = 85.14286.
        let expected = oracle.node("margin");
        let oracle_offset = (expected.actual_offset[0] as f32, expected.actual_offset[1] as f32);
        let winui_offset = match scale {
            1.5 => Some((oracle_offset.0, (63.0_f64 / 1.5) as f32)),
            1.75 => Some(((148.0_f64 / 1.75) as f32, oracle_offset.1)),
            _ => None,
        };
        assert_node_with_offset(&nodes["margin"], &oracle, "margin", scale, winui_offset);
    }
}

#[test]
fn min_wins_over_max_and_boundary_available_sizes_match_oracle() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-margin-alignment-minmax", scale);
        let (root, nodes) = build_constraint_scene(scale);
        root.layout().expect("layout pass");
        for name in ["min_wins_49", "min_wins_50", "min_wins_51"] {
            assert_node(&nodes[name], &oracle, name, scale);
            // MinWidth 50 wins over MaxWidth 30: the arranged width is never below Min.
            assert!(
                UIElement::render_size(&nodes[name]).width >= 50.0,
                "{name} width at scale {scale} is at least MinWidth"
            );
        }
    }
}

#[test]
fn max_clamps_explicit_width_matches_oracle() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-margin-alignment-minmax", scale);
        let (root, nodes) = build_constraint_scene(scale);
        root.layout().expect("layout pass");
        assert_node(&nodes["max_clamps"], &oracle, "max_clamps", scale);
        assert!(
            UIElement::render_size(&nodes["max_clamps"]).width <= 40.0,
            "Width 60 is clamped by MaxWidth 40 at scale {scale}"
        );
    }
}

#[test]
fn stretch_explicit_size_centers_like_winui() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-margin-alignment-minmax", scale);
        let (root, nodes) = build_constraint_scene(scale);
        root.layout().expect("layout pass");
        assert_node(&nodes["stretch_explicit"], &oracle, "stretch_explicit", scale);
    }
}

#[test]
fn unclipped_desired_size_kept_and_clip_flag_set() {
    for scale in [1.00_f32, 1.25, 1.50, 1.75] {
        let oracle = support::oracle("fe-margin-alignment-minmax", scale);
        let (root, nodes) = build_constraint_scene(scale);
        root.layout().expect("layout pass");
        let unclipped = &nodes["unclipped"];
        assert_node(unclipped, &oracle, "unclipped", scale);
        assert!(
            UIElement::needs_clip(unclipped),
            "desired 300x150 in a 100x50 slot sets the clip flag at scale {scale}"
        );
    }
}

/// Ported from Uno `Given_FrameworkElement_LayoutSlot.When_Centered_At_Half_Pixel_Then_Rounds_Half_Up`
/// (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_LayoutSlot.cs:20-40): the
/// DataRow cases (67,29) and (71,31) centre a 10x10 element in a square slot at scale 1. The
/// original uses Border in a Grid; here a 10x10 custom element sits in a custom panel slot.
#[test]
fn when_centered_at_half_pixel_then_rounds_half_up() {
    for (container_size, expected_offset) in [(67.0_f32, 29.0_f32), (71.0, 31.0)] {
        SLOTS.with(|slots| slots.borrow_mut().clear());
        let root = support::TestRoot::new(
            SizeF {
                width: container_size,
                height: container_size,
            },
            1.0,
        );
        let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &SLOT_PANEL_VTABLE);
        let children = Panel::children(&panel).expect("panel children");
        let element = new_test_element();
        set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
        set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
        set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
        set_enum(&element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
        let ptr = address(&panel);
        SLOTS.with(|slots| {
            slots.borrow_mut().insert(
                ptr,
                vec![(
                    SizeF {
                        width: container_size,
                        height: container_size,
                    },
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        width: container_size,
                        height: container_size,
                    },
                )],
            );
        });
        UIElementCollection::append(&children, Value::Object(element.clone())).expect("append");
        root.set_content(&panel);
        root.layout().expect("layout pass");
        let offset = UIElement::layout_offset(&element);
        assert_eq!(
            (offset.x, offset.y),
            (expected_offset, expected_offset),
            "centred offset for container {container_size} rounds half up"
        );
    }
}

/// Ported from Uno `Given_FrameworkElement_Layouting.When_MaxWidth_NaN`
/// (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs:155-163):
/// setting MaxWidth/MaxHeight to NaN is refused (WinUI `ValidateFloatValue`), while Width NaN
/// (auto) is accepted and negative Width is refused.
#[test]
fn when_max_width_na_n() {
    let control = ContentControl::create();
    assert_eq!(
        control.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MAXWIDTH),
            Value::F64(f64::NAN)
        ),
        Err(PropertyError::InvalidValue),
        "MaxWidth NaN is refused"
    );
    assert_eq!(
        control.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MAXHEIGHT),
            Value::F64(f64::NAN)
        ),
        Err(PropertyError::InvalidValue),
        "MaxHeight NaN is refused"
    );
    assert!(
        control
            .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(f64::NAN))
            .is_ok(),
        "Width NaN means auto and is accepted"
    );
    assert_eq!(
        control.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(-1.0)),
        Err(PropertyError::InvalidValue),
        "negative Width is refused"
    );
}

// --- Threat T-03-07: an override reading its own layout state ---------------------------

static REENTRANT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(reentrant_measure),
    arrange_override: Some(reentrant_arrange),
    ..ClassVTable::EMPTY
};

fn reentrant_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    // Reads its own layout state inside the override callout: must not panic on a re-entrant
    // borrow (ADR 0003, T-03-07).
    let own = UIElement::desired_size(element);
    SizeF {
        width: 10.0 + own.width,
        height: 10.0 + own.height,
    }
}

fn reentrant_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let _ = UIElement::render_size(element);
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

#[test]
fn override_reading_own_desired_size_does_not_panic() {
    let root = support::TestRoot::new(AVAILABLE_FULL, 1.0);
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &REENTRANT_VTABLE);
    root.set_content(&element);
    root.layout().expect("layout pass");
    assert_eq!(
        UIElement::desired_size(&element),
        SizeF {
            width: 10.0,
            height: 10.0
        }
    );
    assert_eq!(
        UIElement::render_size(&element),
        SizeF {
            width: 200.0,
            height: 100.0
        }
    );
}

// --- Sizes of an app that are not finite (D-03, plan 28-05) -----------------------------

const NAN: f32 = f32::NAN;
const INFINITY: f32 = f32::INFINITY;

thread_local! {
    /// What the overrides of [`NOTING_VTABLE`] got.
    static MEASURED_WITH: RefCell<Vec<(f32, f32)>> = const { RefCell::new(Vec::new()) };
    static ARRANGED_AT: RefCell<Vec<(f32, f32)>> = const { RefCell::new(Vec::new()) };
}

static NOTING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(noting_measure),
    arrange_override: Some(noting_arrange),
    ..ClassVTable::EMPTY
};

fn noting_measure(_: &DependencyObject, available: SizeF) -> SizeF {
    MEASURED_WITH.with_borrow_mut(|seen| seen.push((available.width, available.height)));
    SizeF { width: 10.0, height: 10.0 }
}

fn noting_arrange(_: &DependencyObject, size: RectF) -> SizeF {
    ARRANGED_AT.with_borrow_mut(|seen| seen.push((size.width, size.height)));
    SizeF { width: size.width, height: size.height }
}

/// A panel that gives its one child these numbers, laid out once.
fn panel_that_gives(available: (f32, f32), slot: RectF) -> (support::TestRoot, [Strong<DependencyObject>; 2]) {
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &SLOT_PANEL_VTABLE);
    let child = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &NOTING_VTABLE);
    support::append_child(&panel, &child);
    give(&panel, available, slot);
    let root = support::TestRoot::new(AVAILABLE_FULL, 1.0);
    root.set_content(&panel);
    root.layout().expect("layout");
    (root, [panel, child])
}

fn give(panel: &DependencyObject, (width, height): (f32, f32), slot: RectF) {
    SLOTS.with_borrow_mut(|slots| slots.insert(address(panel), vec![(SizeF { width, height }, slot)]));
}

/// The child of the panel gets the numbers of the panel again.
fn lay_out_again(root: &support::TestRoot, panel: &DependencyObject) {
    UIElement::invalidate_measure(panel);
    UIElement::invalidate_arrange(panel);
    root.layout().expect("layout");
}

fn replaced_numbers() -> usize {
    let records = uno_props::diagnostics::take_records();
    records.iter().filter(|record| record.kind == uno_props::diagnostics::DiagnosticKind::NumberReplaced).count()
}

#[test]
fn a_measure_with_nan_is_one_with_zero() {
    for (available, expected) in [
        ((NAN, 50.0), (0.0, 50.0)),
        ((50.0, NAN), (50.0, 0.0)),
        ((NAN, NAN), (0.0, 0.0)),
        ((INFINITY, 50.0), (INFINITY, 50.0)),
    ] {
        let (root, [panel, child]) = panel_that_gives(available, SLOT_FULL);
        for _ in 0..3 {
            lay_out_again(&root, &panel);
        }
        assert_eq!(MEASURED_WITH.take(), [expected], "{available:?}");
        assert_eq!(UIElement::desired_size(&child).width, expected.0.min(10.0));
        assert_eq!(replaced_numbers(), usize::from(available.0.is_nan() || available.1.is_nan()));
    }
}

#[test]
fn an_arrange_with_numbers_that_are_not_finite_is_one_with_zero() {
    let rect = |x, y, width, height| RectF { x, y, width, height };
    for (slot, expected) in [
        (rect(NAN, 5.0, 50.0, 50.0), rect(0.0, 5.0, 50.0, 50.0)),
        (rect(-INFINITY, INFINITY, 50.0, 50.0), rect(0.0, 0.0, 50.0, 50.0)),
        (rect(5.0, 5.0, NAN, 50.0), rect(5.0, 5.0, 0.0, 50.0)),
        (rect(5.0, 5.0, 50.0, INFINITY), rect(5.0, 5.0, 50.0, 0.0)),
    ] {
        let (root, [panel, child]) = panel_that_gives((200.0, 100.0), slot);
        for _ in 0..3 {
            lay_out_again(&root, &panel);
        }
        assert_eq!(ARRANGED_AT.take().len(), 1, "{slot:?}");
        assert_eq!(UIElement::layout_slot(&child), Some(expected));
        let offset = UIElement::layout_offset(&child);
        assert_eq!((offset.x, offset.y), (expected.x, expected.y));
        assert_eq!(replaced_numbers(), 1, "{slot:?}");
    }
}

#[test]
fn a_number_is_recorded_again_after_a_valid_one() {
    let (root, [panel, child]) = panel_that_gives((NAN, 50.0), SLOT_FULL);
    assert_eq!(replaced_numbers(), 1);
    // The child alone is laid out with the numbers from before, which are valid by now.
    UIElement::invalidate_measure(&child);
    root.layout().expect("layout");
    lay_out_again(&root, &panel);
    assert_eq!(replaced_numbers(), 0);
    give(&panel, (50.0, 50.0), SLOT_FULL);
    lay_out_again(&root, &panel);
    assert_eq!(replaced_numbers(), 0);
    give(&panel, (NAN, 50.0), SLOT_FULL);
    lay_out_again(&root, &panel);
    assert_eq!(replaced_numbers(), 1);
}

static NAN_VTABLE: ClassVTable = ClassVTable {
    measure_override: Some(nan_measure),
    arrange_override: Some(nan_arrange),
    ..NOTING_VTABLE
};

fn nan_measure(_: &DependencyObject, available: SizeF) -> SizeF {
    MEASURED_WITH.with_borrow_mut(|seen| seen.push((available.width, available.height)));
    SizeF { width: NAN, height: NAN }
}

fn nan_arrange(_: &DependencyObject, _: RectF) -> SizeF {
    SizeF { width: NAN, height: NAN }
}

#[test]
fn an_override_that_returns_nan_comes_to_rest() {
    let (root, [panel, child]) = panel_that_gives((50.0, 50.0), SLOT_FULL);
    let stack = StackPanel::create();
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &NAN_VTABLE);
    support::append_child(&stack, &element);
    root.set_content(&stack);
    support::append_child(&stack, &panel);
    assert_eq!(root.layout(), Ok(()));
    MEASURED_WITH.take();
    assert_eq!(root.layout(), Ok(()));
    assert_eq!(MEASURED_WITH.take(), []);
    let slot = UIElement::layout_slot(&element).expect("a slot");
    assert!(slot.width.is_finite() && slot.height.is_finite());
    drop(child);
}
