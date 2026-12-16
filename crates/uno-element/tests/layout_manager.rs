//! Layout manager tests (LAYT-01, LAYT-10): the UpdateLayout loop's 250-iteration cycle
//! guard, dirty-path invalidation, re-entrancy, measure counts and layout event order.
//!
//! Expectations come from WinUI's `CLayoutManager::UpdateLayout` (LayoutManager.cpp:226-488),
//! `CLayoutManager::RaiseSizeChangedEvents` (LayoutManager.cpp:571-605) and
//! `CUIElement::Measure`/`Arrange` (uielement.cpp:3909, 4221) at 14364e6c.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::{
    FrameworkElement, LayoutError, MAX_LAYOUT_ITERATIONS, RoutedEventArgs, SizeChangedEventArgs,
    UIElement, size_changed_queue_len,
};

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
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
        width: if n % 2 == 0 { 10.0 } else { 11.0 },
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
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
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
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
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
