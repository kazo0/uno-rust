//! A change of the size and the scale of a window (HOST-03, D-04, CO-54): every element is
//! measured again.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp (the new layout after "zoom scaled is changed")
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp (`RecursiveInvalidateMeasure`)

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::composition_target::layout_is_clean;
use uno_element::host_driver::{FrameOutcome, HostDriver};
use uno_element::{
    Border, FrameworkElement, LayoutStorage, Popup, UIElement,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF};

type Element = Strong<DependencyObject>;

const SMALL: SizeF = SizeF { width: 200.0, height: 100.0 };
const LARGE: SizeF = SizeF { width: 400.0, height: 300.0 };

thread_local! {
    static MEASURED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

// --- Every element again ----------------------------------------------------------------------

static COUNTING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(counting_measure),
    ..ClassVTable::EMPTY
};

fn address(element: &DependencyObject) -> usize {
    std::ptr::from_ref(element) as usize
}

fn counting_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    MEASURED.with_borrow_mut(|measured| measured.push(address(element)));
    SizeF { width: 33.3, height: 17.7 }
}

fn counting() -> Element {
    DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &COUNTING_VTABLE)
}

/// `child` below `levels` borders of a fixed size, which hide a change of its size from their parents.
fn below(child: &Element, levels: usize) -> Element {
    let mut top = child.clone();
    for _ in 0..levels {
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
        Border::set_child(&border, Some(&top)).expect("child");
        top = border;
    }
    top
}

fn is_measure_dirty(element: &DependencyObject) -> bool {
    element.layout_storage::<LayoutStorage, _>(|state| state.measure_dirty).expect("layout storage")
}

#[test]
fn every_element_is_measured_again() {
    for depth in [1, 5, 50] {
        for in_popup in [false, true] {
            let root = TestRoot::new(SMALL, 1.0);
            let element = counting();
            let content = below(&element, depth);
            let popup = Popup::create();
            if in_popup {
                Popup::set_child(&popup, Some(&content)).expect("child");
                root.set_content(&popup);
                Popup::set_is_open(&popup, true).expect("IsOpen");
            } else {
                root.set_content(&content);
            }
            root.layout().expect("the first layout");
            MEASURED.take();
            root.layout().expect("a layout without a change");
            assert!(MEASURED.take().is_empty());

            root.content_root().set_rasterization_scale(1.5);
            root.layout().expect("the layout at the new scale");
            let count = MEASURED.take().iter().filter(|measured| **measured == address(&element)).count();
            assert!(count >= 1, "depth {depth}, in a popup: {in_popup}");
            assert!(layout_is_clean(&root.content_root()), "depth {depth}, in a popup: {in_popup}");
            // 33.3 at 1.5 is 50 pixels.
            assert_eq!(UIElement::desired_size(&element), SizeF { width: 50.0 / 1.5, height: 27.0 / 1.5 });
        }
    }
}

/// Two levels of sizes that the scale rounds, as (DesiredSize, slot) of the inner one.
fn inner_layout(page: &Element) -> (SizeF, RectF) {
    let inner = Border::child(page).expect("child");
    (UIElement::desired_size(&inner), UIElement::layout_slot(&inner).expect("arranged"))
}

#[test]
fn a_page_out_of_the_tree_comes_back_right() {
    let page_of = || below(&counting(), 2);
    let fresh = {
        let root = TestRoot::new(SMALL, 1.5);
        let page = page_of();
        root.set_content(&page);
        root.layout().expect("layout");
        inner_layout(&page)
    };
    let root = TestRoot::new(SMALL, 1.0);
    let page = page_of();
    root.set_content(&page);
    root.layout().expect("layout");
    root.set_content(&Border::create());
    root.content_root().set_rasterization_scale(1.5);
    root.layout().expect("layout");
    root.set_content(&page);
    root.layout().expect("layout");
    assert_eq!(inner_layout(&page), fresh);
}

/// Only the walk: a layout of this depth is not its business.
#[test]
fn a_tree_of_two_thousand_levels_is_walked() {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let levels: Vec<Element> = (0..2000).map(|_| Border::create()).collect();
            for pair in levels.windows(2) {
                Border::set_child(&pair[0], Some(&pair[1])).expect("child");
            }
            for level in &levels {
                level.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.measure_dirty = false;
                    state.measure_dirty_path = false;
                });
            }
            UIElement::recursive_invalidate_measure(&levels[0]);
            let dirty = levels.iter().filter(|level| is_measure_dirty(level)).count();
            // Apart, because a drop of the whole chain is a recursion.
            for level in &levels {
                Border::set_child(level, None).expect("no child");
            }
            assert_eq!(dirty, 2000);
        })
        .expect("thread")
        .join()
        .expect("the walk of a deep tree");
}

/// A timer that a handler starts counts from now, and a change owes a frame.
#[test]
fn the_driver_takes_the_time_and_owes_a_frame() {
    let queue = uno_dispatch::DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let driver = HostDriver::new(queue);
    driver.begin_frame();
    driver.finished(FrameOutcome::Shown, 0);
    assert!(!driver.next(0).draw);
    driver.set_metrics(LARGE, 1.5, 7_000);
    assert_eq!(driver.queue().now_ns(), Some(7_000));
    assert_eq!((driver.content_root().size(), driver.content_root().rasterization_scale()), (LARGE, 1.5));
    assert!(driver.next(7_000).draw);
    driver.begin_frame();
    driver.set_metrics(LARGE, 1.5, 8_000);
    assert!(!driver.finished(FrameOutcome::Shown, 8_000).draw, "the same values again");
    driver.end(9_000);
    driver.set_metrics(SMALL, 2.0, 10_000);
    assert_eq!(driver.content_root().size(), LARGE, "after the end");
}

extern "C" fn noop(_: *mut c_void) {}
