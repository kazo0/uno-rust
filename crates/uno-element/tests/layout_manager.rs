//! Layout manager tests (LAYT-01, LAYT-10): the UpdateLayout loop's 250-iteration cycle
//! guard, dirty-path invalidation, re-entrancy, measure counts and layout event order.
//!
//! Expectations come from WinUI's `CLayoutManager::UpdateLayout` (LayoutManager.cpp:226-488),
//! `CLayoutManager::RaiseSizeChangedEvents` (LayoutManager.cpp:571-605),
//! `CUIElement::Measure`/`Arrange` (uielement.cpp:3909, 4221) and
//! `CUIElement::PropagateOnPathInternal` (UIElementLayout.cpp:271-313) at 14364e6c.

mod support;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    TYPE_FRAMEWORKELEMENT, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, Size, SizeF};

use uno_element::{
    ContentRoot, FrameworkElement, LayoutError, LayoutStorage, MAX_LAYOUT_ITERATIONS, Panel,
    RoutedEventArgs, SizeChangedEventArgs, UIElement, UIElementCollection, size_changed_queue_len,
    update_layout,
};

const WINDOW: SizeF = SizeF {
    width: 200.0,
    height: 100.0,
};

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn measure_dirty(element: &DependencyObject) -> bool {
    element
        .layout_storage::<LayoutStorage, _>(|state| state.measure_dirty)
        .unwrap_or(false)
}

fn measure_dirty_path(element: &DependencyObject) -> bool {
    element
        .layout_storage::<LayoutStorage, _>(|state| state.measure_dirty_path)
        .unwrap_or(false)
}

// --- Task 1 tracer: a handler that re-dirties layout forever is stopped by the cycle guard ---

#[derive(Default)]
struct CycleState {
    measures: u32,
    size_changed: u32,
    layout_updated: u32,
    last_size_changed: Option<SizeChangedEventArgs>,
}

thread_local! {
    static CYCLE: RefCell<CycleState> = RefCell::new(CycleState::default());
}

static CYCLE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(cycle_measure),
    arrange_override: Some(cycle_arrange),
    ..ClassVTable::EMPTY
};

fn cycle_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    let n = CYCLE.with(|state| {
        let mut state = state.borrow_mut();
        state.measures += 1;
        state.measures
    });
    // Alternate the width so every measure pass changes the desired size, and with it the
    // arranged render size that SizeChanged keeps firing on.
    SizeF {
        width: if n.is_multiple_of(2) { 10.0 } else { 11.0 },
        height: 10.0,
    }
}

fn cycle_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

extern "C" fn on_cycle_size_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    CYCLE.with(|state| {
        let mut state = state.borrow_mut();
        state.size_changed += 1;
        state.last_size_changed = args.size_changed().copied();
    });
    // Re-dirty layout on every raise: without the cycle guard this never terminates.
    UIElement::invalidate_measure(sender);
}

extern "C" fn on_cycle_layout_updated(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    CYCLE.with(|state| state.borrow_mut().layout_updated += 1);
    UIElement::invalidate_measure(sender);
}

fn cycle_element() -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &CYCLE_VTABLE);
    // HorizontalAlignment.Left = 0, VerticalAlignment.Top = 0: the element is arranged at its
    // unclipped desired size (FrameworkElement::ArrangeCore), so a changed desired size changes
    // the render size and SizeChanged keeps firing.
    set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    element
}

fn cycle_counts() -> (u32, u32, u32) {
    CYCLE.with(|state| {
        let state = state.borrow();
        (state.measures, state.size_changed, state.layout_updated)
    })
}

#[test]
fn layout_cycle_stops_at_250_iterations() {
    CYCLE.with(|state| *state.borrow_mut() = CycleState::default());
    let root = support::TestRoot::new(WINDOW, 1.0);
    let element = cycle_element();
    UIElement::add_handler(
        &element,
        FrameworkElement::SIZE_CHANGED,
        on_cycle_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&element);

    let result = root.layout();
    assert_eq!(
        result,
        Err(LayoutError::Cycle),
        "a handler that re-dirties layout on every pass ends in a cycle error, not a hang"
    );
    let (measures, size_changed, _) = cycle_counts();
    // Each full cycle consumes three iterations: measure, arrange, SizeChanged raise. The
    // 250-iteration budget is 83 full cycles plus the final measure at iteration 250, which
    // re-dirtied arrange with no budget left.
    assert_eq!(size_changed, 83, "SizeChanged was raised once per full cycle");
    assert_eq!(measures, 84, "one measure per cycle plus the final iteration");
    assert_eq!(size_changed * 3 + 1, MAX_LAYOUT_ITERATIONS);
    assert_eq!(size_changed_queue_len(), 0, "the SizeChanged queue is cleared on a cycle");
    let last = CYCLE
        .with(|state| state.borrow().last_size_changed)
        .expect("SizeChanged carried a payload");
    assert_ne!(last.previous_size, last.new_size);
}

#[test]
fn layout_cycle_layout_updated_stops_at_250_iterations() {
    CYCLE.with(|state| *state.borrow_mut() = CycleState::default());
    let root = support::TestRoot::new(WINDOW, 1.0);
    let element = cycle_element();
    UIElement::add_handler(
        &element,
        FrameworkElement::LAYOUT_UPDATED,
        on_cycle_layout_updated,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&element);

    let result = root.layout();
    assert_eq!(
        result,
        Err(LayoutError::Cycle),
        "a LayoutUpdated handler that re-dirties layout ends in a cycle error, not a hang"
    );
    let (measures, _, layout_updated) = cycle_counts();
    assert_eq!(layout_updated, 83, "LayoutUpdated was raised once per full cycle");
    assert_eq!(measures, 84);
    assert_eq!(layout_updated * 3 + 1, MAX_LAYOUT_ITERATIONS);
    assert_eq!(size_changed_queue_len(), 0);
}

// --- Task 2: probe panels and leaves that count their overrides and log the call order ---

#[derive(Default, Clone, Copy)]
struct Counts {
    measures: u32,
    arranges: u32,
}

#[derive(Default)]
struct ProbeTable {
    counts: HashMap<usize, Counts>,
    labels: HashMap<usize, &'static str>,
    desired: HashMap<usize, SizeF>,
    log: Vec<String>,
    size_changes: Vec<(&'static str, SizeChangedEventArgs)>,
}

thread_local! {
    static PROBES: RefCell<ProbeTable> = RefCell::new(ProbeTable::default());
}

fn reset_probes() {
    PROBES.with(|probes| *probes.borrow_mut() = ProbeTable::default());
}

fn reset_counts_and_log() {
    PROBES.with(|probes| {
        let mut probes = probes.borrow_mut();
        probes.counts.clear();
        probes.log.clear();
        probes.size_changes.clear();
    });
}

fn record_measure(element: &DependencyObject, kind: &str) {
    let key = addr(element);
    PROBES.with(|probes| {
        let mut probes = probes.borrow_mut();
        let label = probes.labels.get(&key).copied().unwrap_or("?");
        probes.counts.entry(key).or_default().measures += 1;
        probes.log.push(format!("{kind}:{label}"));
    });
}

fn record_arrange(element: &DependencyObject, kind: &str) {
    let key = addr(element);
    PROBES.with(|probes| {
        let mut probes = probes.borrow_mut();
        let label = probes.labels.get(&key).copied().unwrap_or("?");
        probes.counts.entry(key).or_default().arranges += 1;
        probes.log.push(format!("{kind}:{label}"));
    });
}

fn measure_count(element: &DependencyObject) -> u32 {
    PROBES.with(|probes| {
        probes
            .borrow()
            .counts
            .get(&addr(element))
            .map_or(0, |counts| counts.measures)
    })
}

fn arrange_count(element: &DependencyObject) -> u32 {
    PROBES.with(|probes| {
        probes
            .borrow()
            .counts
            .get(&addr(element))
            .map_or(0, |counts| counts.arranges)
    })
}

fn set_desired(element: &DependencyObject, size: SizeF) {
    PROBES.with(|probes| probes.borrow_mut().desired.insert(addr(element), size));
}

static PROBE_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    create: Some(create_probe_panel),
    for_each_child: Some(probe_panel_children),
    measure_override: Some(probe_panel_measure),
    arrange_override: Some(probe_panel_arrange),
    ..ClassVTable::EMPTY
};

/// `Panel::Children` enumeration for the layout walks (the vtable hook is not chained
/// automatically, Panel.cs/Panel.cpp).
fn probe_panel_children(object: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
    let Some(children) = Panel::children(object) else {
        return;
    };
    for index in 0..UIElementCollection::size(&children) {
        if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
            f(&child);
        }
    }
}

fn create_probe_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    Panel::create_with_vtable(type_index, &PROBE_PANEL_VTABLE)
}

fn probe_panel(label: &'static str) -> Strong<DependencyObject> {
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PROBE_PANEL_VTABLE);
    PROBES.with(|probes| probes.borrow_mut().labels.insert(addr(&panel), label));
    panel
}

fn probe_panel_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    record_measure(element, "measure");
    let mut desired = SizeF::default();
    if let Some(children) = Panel::children(element) {
        for index in 0..UIElementCollection::size(&children) {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
                UIElement::measure(&child, available);
                let child_desired = UIElement::desired_size(&child);
                desired.width = desired.width.max(child_desired.width);
                desired.height = desired.height.max(child_desired.height);
            }
        }
    }
    desired
}

fn probe_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    record_arrange(element, "arrange");
    if let Some(children) = Panel::children(element) {
        for index in 0..UIElementCollection::size(&children) {
            if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
                UIElement::arrange(&child, final_size);
            }
        }
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

static PROBE_LEAF_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(probe_leaf_measure),
    arrange_override: Some(probe_leaf_arrange),
    ..ClassVTable::EMPTY
};

fn probe_leaf(label: &'static str) -> Strong<DependencyObject> {
    let leaf = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &PROBE_LEAF_VTABLE);
    PROBES.with(|probes| probes.borrow_mut().labels.insert(addr(&leaf), label));
    leaf
}

fn probe_leaf_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    record_measure(element, "measure");
    PROBES.with(|probes| {
        probes
            .borrow()
            .desired
            .get(&addr(element))
            .copied()
            .unwrap_or_default()
    })
}

fn probe_leaf_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    record_arrange(element, "arrange");
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

extern "C" fn on_size_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let key = addr(sender);
    PROBES.with(|probes| {
        let mut probes = probes.borrow_mut();
        let label = probes.labels.get(&key).copied().unwrap_or("?");
        probes.log.push(format!("size_changed:{label}"));
        if let Some(args) = args.size_changed() {
            probes.size_changes.push((label, *args));
        }
    });
}

extern "C" fn on_layout_updated(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let key = addr(sender);
    PROBES.with(|probes| {
        let mut probes = probes.borrow_mut();
        let label = probes.labels.get(&key).copied().unwrap_or("?");
        probes.log.push(format!("layout_updated:{label}"));
    });
}

#[test]
fn invalidate_measure_sets_dirty_path_and_update_layout_clears_it() {
    reset_probes();
    let root = support::TestRoot::new(WINDOW, 1.0);
    let root_panel = probe_panel("root");
    let mid = probe_panel("mid");
    let leaf = probe_leaf("leaf");
    append_child(&root_panel, &mid);
    append_child(&mid, &leaf);
    root.set_content(&root_panel);
    root.layout().expect("initial layout");

    UIElement::invalidate_measure(&leaf);
    assert!(measure_dirty(&leaf), "the leaf itself is measure-dirty");
    assert!(
        measure_dirty_path(&mid),
        "the intermediate ancestor is on the measure dirty path"
    );
    assert!(
        measure_dirty_path(&root_panel),
        "the root is on the measure dirty path"
    );
    assert!(!measure_dirty(&mid), "the ancestors are not themselves measure-dirty");
    assert!(!measure_dirty(&root_panel));

    root.layout().expect("dirty-path layout");
    assert!(!measure_dirty(&leaf));
    assert!(!measure_dirty_path(&leaf));
    assert!(!measure_dirty_path(&mid), "update_layout clears the dirty path");
    assert!(!measure_dirty_path(&root_panel), "update_layout clears the root dirty path");
    assert!(!measure_dirty(&mid));
    assert!(!measure_dirty(&root_panel));
}

#[test]
fn second_update_layout_with_nothing_invalidated_runs_no_remeasure() {
    reset_probes();
    let root = support::TestRoot::new(WINDOW, 1.0);
    let root_panel = probe_panel("root");
    let leaf = probe_leaf("leaf");
    append_child(&root_panel, &leaf);
    root.set_content(&root_panel);
    root.layout().expect("initial layout");
    reset_counts_and_log();

    root.layout().expect("clean layout");
    assert_eq!(measure_count(&root_panel), 0, "no measure override runs when nothing is dirty");
    assert_eq!(measure_count(&leaf), 0);
    assert_eq!(arrange_count(&root_panel), 0, "no arrange override runs when nothing is dirty");
    assert_eq!(arrange_count(&leaf), 0);
}

#[test]
fn changing_one_leaf_remeasures_leaf_and_ancestors_not_siblings() {
    reset_probes();
    let root = support::TestRoot::new(WINDOW, 1.0);
    let root_panel = probe_panel("root");
    let leaf_a = probe_leaf("a");
    let leaf_b = probe_leaf("b");
    append_child(&root_panel, &leaf_a);
    append_child(&root_panel, &leaf_b);
    root.set_content(&root_panel);
    root.layout().expect("initial layout");
    reset_counts_and_log();

    set_desired(
        &leaf_a,
        SizeF {
            width: 50.0,
            height: 20.0,
        },
    );
    UIElement::invalidate_measure(&leaf_a);
    root.layout().expect("dirty leaf layout");

    assert_eq!(measure_count(&leaf_a), 1, "the changed leaf re-measures once");
    assert_eq!(
        measure_count(&root_panel),
        1,
        "the ancestor re-measures once after its child's desired size changed"
    );
    assert_eq!(measure_count(&leaf_b), 0, "the sibling is not re-measured");
    assert_eq!(
        UIElement::desired_size(&root_panel),
        SizeF {
            width: 50.0,
            height: 20.0,
        }
    );
}

// --- re-entrant update_layout from inside a measure override ---

#[derive(Default)]
struct RenterState {
    measures: u32,
    arranges: u32,
    nested_results: Vec<Result<(), LayoutError>>,
    in_measure: bool,
    arrange_during_measure: bool,
}

thread_local! {
    static RENTER_ROOT: RefCell<Option<Rc<ContentRoot>>> = const { RefCell::new(None) };
    static RENTER: RefCell<RenterState> = RefCell::new(RenterState::default());
}

static RENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(renter_measure),
    arrange_override: Some(renter_arrange),
    ..ClassVTable::EMPTY
};

fn renter_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    let first_call = RENTER.with(|state| {
        let mut state = state.borrow_mut();
        state.measures += 1;
        state.measures == 1
    });
    if first_call {
        // Only the first call re-enters, so an unguarded implementation recurses once and is
        // caught by the counters instead of overflowing the stack.
        RENTER.with(|state| state.borrow_mut().in_measure = true);
        let result = RENTER_ROOT.with(|root| {
            let root = root.borrow().clone().expect("content root");
            update_layout(&root)
        });
        RENTER.with(|state| {
            let mut state = state.borrow_mut();
            state.in_measure = false;
            state.nested_results.push(result);
        });
    }
    SizeF {
        width: 10.0,
        height: 10.0,
    }
}

fn renter_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    RENTER.with(|state| {
        let mut state = state.borrow_mut();
        state.arranges += 1;
        if state.in_measure {
            state.arrange_during_measure = true;
        }
    });
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

#[test]
fn reentrant_update_layout_from_measure_override_returns_without_recursing() {
    RENTER.with(|state| *state.borrow_mut() = RenterState::default());
    let root = support::TestRoot::new(WINDOW, 1.0);
    RENTER_ROOT.with(|cell| *cell.borrow_mut() = Some(root.content_root()));
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &RENTER_VTABLE);
    root.set_content(&element);

    root.layout().expect("layout pass");
    RENTER.with(|state| {
        let state = state.borrow();
        assert_eq!(state.measures, 1, "the re-entrant update_layout did not re-measure");
        assert_eq!(state.arranges, 1, "the re-entrant update_layout did not run an arrange pass");
        assert_eq!(state.nested_results, vec![Ok(())], "the re-entrant update_layout returned Ok");
        assert!(!state.arrange_during_measure, "no arrange ran inside the measure override");
    });
    RENTER_ROOT.with(|cell| *cell.borrow_mut() = None);
}

#[test]
fn event_order_for_one_resize_is_measure_arrange_size_changed_layout_updated() {
    reset_probes();
    let root = support::TestRoot::new(WINDOW, 1.0);
    let root_panel = probe_panel("root");
    let child = probe_leaf("child");
    set_desired(
        &child,
        SizeF {
            width: 40.0,
            height: 20.0,
        },
    );
    append_child(&root_panel, &child);
    UIElement::add_handler(
        &root_panel,
        FrameworkElement::SIZE_CHANGED,
        on_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &child,
        FrameworkElement::SIZE_CHANGED,
        on_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &root_panel,
        FrameworkElement::LAYOUT_UPDATED,
        on_layout_updated,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&root_panel);
    root.layout().expect("initial layout");
    reset_counts_and_log();

    let new_size = SizeF {
        width: 320.0,
        height: 240.0,
    };
    root.content_root().set_size(new_size);
    root.layout().expect("resize layout");

    // WinUI enqueues SizeChanged as arrange completes (children first) and raises the batch in
    // reverse queue order (LayoutManager.cpp:583-590), so the parent's SizeChanged comes first.
    let log = PROBES.with(|probes| probes.borrow().log.clone());
    assert_eq!(
        log,
        vec![
            "measure:root",
            "measure:child",
            "arrange:root",
            "arrange:child",
            "size_changed:root",
            "size_changed:child",
            "layout_updated:root",
        ]
    );
    let changes = PROBES.with(|probes| probes.borrow().size_changes.clone());
    assert_eq!(changes.len(), 2, "both elements changed size once");
    let old = Size {
        width: 200.0,
        height: 100.0,
    };
    let new = Size {
        width: 320.0,
        height: 240.0,
    };
    assert_eq!(changes[0].0, "root");
    assert_eq!(changes[0].1.previous_size, old);
    assert_eq!(changes[0].1.new_size, new);
    assert_eq!(changes[1].0, "child");
    assert_eq!(changes[1].1.previous_size, old);
    assert_eq!(changes[1].1.new_size, new);
}

/// Closest Rust translation of Uno
/// `Given_Layouter_MeasureException.When_MeasureThrowsOnce_Then_Recovers_On_Reinvalidate`
/// (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_Layouter_MeasureException.cs:34-55).
/// Rust's `MeasureOverride` returns `SizeF` and cannot throw, so the failure half has no
/// equivalent (both upstream tests are dispositioned `n/a`); the invariant they guard — a
/// measure that ends without clearing the element's measuring state freezes the subtree — is
/// checked here as: after a measure pass the element stays measurable, and a later
/// `invalidate_measure` + `measure` runs the override again and updates `DesiredSize`.
#[test]
fn measure_reinvalidate_recovers_after_override_changes() {
    reset_probes();
    let root = support::TestRoot::new(
        SizeF {
            width: 1000.0,
            height: 1000.0,
        },
        1.0,
    );
    let leaf = probe_leaf("leaf");
    root.set_content(&leaf);
    root.layout().expect("initial measure");
    assert_eq!(UIElement::desired_size(&leaf), SizeF::default());

    set_desired(
        &leaf,
        SizeF {
            width: 300.0,
            height: 300.0,
        },
    );
    UIElement::invalidate_measure(&leaf);
    root.layout().expect("re-measure");
    assert_eq!(
        UIElement::desired_size(&leaf),
        SizeF {
            width: 300.0,
            height: 300.0,
        }
    );
}

// --- Ported from Uno Given_FrameworkElement_Layouting.cs (03-09 sweep) -------------------

thread_local! {
    static LAYOUT_UPDATED_COUNTS: RefCell<(u32, u32)> = const { RefCell::new((0, 0)) };
}

extern "C" fn on_sut_layout_updated(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow_mut().0 += 1);
}

extern "C" fn on_item_layout_updated(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow_mut().1 += 1);
}

/// Ported from `Given_FrameworkElement.When_LayoutUpdated`
/// (`src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs:25-82`):
/// direct Measure/Arrange calls do not raise LayoutUpdated; the layout loop raises it once per
/// pass and not again when the tree is clean. The original uses a Grid; here a StackPanel with
/// a Border child (Grid is plan 03-15).
#[test]
fn when_layout_updated() {
    LAYOUT_UPDATED_COUNTS.with(|counts| *counts.borrow_mut() = (0, 0));
    let sut = uno_element::StackPanel::create();
    let item = uno_element::Border::create();
    append_child(&sut, &item);
    UIElement::add_handler(
        &sut,
        FrameworkElement::LAYOUT_UPDATED,
        on_sut_layout_updated,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &item,
        FrameworkElement::LAYOUT_UPDATED,
        on_item_layout_updated,
        std::ptr::null_mut(),
        None,
        false,
    );

    let root = support::TestRoot::new(
        SizeF {
            width: 2.0,
            height: 2.0,
        },
        1.0,
    );
    root.set_content(&sut);

    UIElement::measure(
        &sut,
        SizeF {
            width: 1.0,
            height: 1.0,
        },
    );
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
    );
    let sut_update_1 = LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow().0);

    UIElement::measure(
        &sut,
        SizeF {
            width: 2.0,
            height: 2.0,
        },
    );
    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 2.0,
            height: 2.0,
        },
    );
    let sut_update_2 = LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow().0);

    UIElement::arrange(
        &sut,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 2.0,
            height: 2.0,
        },
    );
    let sut_update_3 = LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow().0);

    UIElement::invalidate_measure(&sut);
    root.layout().expect("layout pass");
    let sut_update_4 = LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow().0);

    root.layout().expect("clean layout pass");
    let sut_update_5 = LAYOUT_UPDATED_COUNTS.with(|counts| counts.borrow().0);

    assert_eq!(sut_update_1, 0, "sut-1");
    assert_eq!(sut_update_2, 0, "sut-2");
    assert_eq!(sut_update_3, 0, "sut-3");
    assert_eq!(sut_update_4, 1, "sut-4");
    assert_eq!(sut_update_5, 1, "sut-5");
}

/// Given_FrameworkElement_Layouting.When_LayoutUpdated_Not_In_Visual_Tree.
#[test]
fn when_layout_updated_not_in_visual_tree() {
    use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH};

    thread_local! {
        static CALLS: RefCell<Vec<(usize, bool)>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn record(ctx: *mut c_void, _owner: &DependencyObject, args: &mut RoutedEventArgs) {
        // The direct-event ABI always supplies the subscription owner and an envelope.
        // LayoutUpdated carries neither an event source nor an event-specific payload.
        let empty = args.original_source().is_none() && args.size_changed().is_none() && args.take_payload().is_none();
        CALLS.with(|calls| calls.borrow_mut().push((ctx as usize, empty)));
    }

    let button = uno_element::Button::create();
    let border = uno_element::Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(uno_props::SolidColorBrush::from_string("#FFFF0000").unwrap()),
        )
        .unwrap();
    CALLS.with(|calls| calls.borrow_mut().clear());
    for (owner, id) in [(&button, 1), (&button, 2), (&border, 3), (&border, 4)] {
        UIElement::add_handler(owner, FrameworkElement::LAYOUT_UPDATED, record, id as *mut c_void, None, false);
    }
    let root = support::TestRoot::new(WINDOW, 1.0);
    root.set_content(&border);
    root.layout().expect("layout");
    root.pump();
    assert!(button.parent().is_none());
    let calls = CALLS.with(|calls| calls.take());
    assert!(calls.iter().all(|&(_, empty)| empty), "unexpected LayoutUpdated data: {calls:?}");
    let order: Vec<_> = calls.iter().map(|&(id, _)| id).collect();
    assert!(order == [1, 2, 3, 4] || order == [3, 4, 1, 2], "handler order: {order:?}");
}

extern "C" fn noop_layout_updated(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
}

/// Ported from `Given_FrameworkElement.When_LayoutUpdated_Should_Not_Keep_Elements_Alive`
/// (`Given_FrameworkElement_Layouting.cs:113-132`): the LayoutUpdated subscriber list holds
/// only weak references, so subscribing does not keep an otherwise unreachable element alive.
#[test]
fn when_layout_updated_should_not_keep_elements_alive() {
    let weak = {
        let element = DependencyObject::with_type(
            TypeIndex(TYPE_FRAMEWORKELEMENT),
            FrameworkElement::class_vtable(),
        );
        UIElement::add_handler(
            &element,
            FrameworkElement::LAYOUT_UPDATED,
            noop_layout_updated,
            std::ptr::null_mut(),
            None,
            false,
        );
        element.downgrade()
    };
    assert!(
        weak.upgrade().is_none(),
        "the LayoutUpdated subscriber list must not keep the element alive"
    );
}
