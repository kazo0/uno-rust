//! OBJM-09 on real elements: 10k-wide and 10k-deep live trees free completely after Leave,
//! and handler contexts never keep their element alive or release twice.
//!
//! Loaded follows a layout pass (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177), so
//! each pump that expects it comes after `update_layout`.

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::{Strong, Weak, live_objects};
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Canvas, ContentRoot, FrameworkElement, Panel, RoutedEventArgs, UIElement, UIElementCollection,
    is_live, raise_direct_event, update_layout,
};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_UIELEMENT_VISIBILITY;
use uno_props::{DependencyObject, Value};

const N: usize = 10_000;

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

thread_local! {
    static RELEASES: Cell<usize> = const { Cell::new(0) };
    static CALLS: Cell<usize> = const { Cell::new(0) };
    static SAW_ALIVE: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn count_call(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CALLS.with(|c| c.set(c.get() + 1));
}

extern "C" fn count_release(_: *mut c_void) {
    RELEASES.with(|c| c.set(c.get() + 1));
}

/// Loaded handler whose ctx is a boxed `Weak` to its own element.
extern "C" fn weak_ctx_loaded(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    // SAFETY: ctx is the `Box<Weak<DependencyObject>>` created in the test; it lives until
    // `release_weak_ctx` runs, which happens only after the handler is gone.
    let weak = unsafe { &*(ctx as *const Weak<DependencyObject>) };
    if let Some(element) = weak.upgrade()
        && std::ptr::eq(&*element, sender)
    {
        SAW_ALIVE.with(|c| c.set(c.get() + 1));
    }
}

extern "C" fn release_weak_ctx(ctx: *mut c_void) {
    // SAFETY: ctx came from `Box::into_raw(Box<Weak<DependencyObject>>)`; release runs once.
    drop(unsafe { Box::from_raw(ctx as *mut Weak<DependencyObject>) });
    RELEASES.with(|c| c.set(c.get() + 1));
}

fn append(parent: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child)).expect("append child");
}

#[test]
fn wide_10k_live_children_detach_pump_drop_to_baseline() {
    let queue = queue();
    let baseline = live_objects();
    {
        let root = Canvas::create();
        for i in 0..N {
            let child = Canvas::create();
            if i % 100 == 0 {
                UIElement::add_handler(&child, FrameworkElement::LOADED, count_call, std::ptr::null_mut(), None, false);
                UIElement::add_handler(&child, FrameworkElement::UNLOADED, count_call, std::ptr::null_mut(), None, false);
            }
            append(&root, child);
        }
        let content_root = ContentRoot::new();
        content_root.set_root_visual(Some(root.clone())).unwrap();
        update_layout(&content_root).unwrap();
        queue.pump(0).unwrap();
        assert_eq!(CALLS.with(Cell::get), N / 100, "Loaded once per handled child");

        content_root.set_root_visual(None).unwrap();
        assert!(!is_live(&root));
        queue.pump(0).unwrap();
        assert_eq!(CALLS.with(Cell::get), 2 * N / 100, "Unloaded once per handled child");
    }
    assert_eq!(live_objects(), baseline);
}

#[test]
fn deep_10k_live_chain_on_a_256_kib_stack_drops_to_baseline() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let queue = queue();
            let baseline = live_objects();
            {
                // Built bottom-up so each append's cycle check walks no ancestors.
                let mut top = Canvas::create();
                let leaf = top.clone();
                UIElement::add_handler(&leaf, FrameworkElement::LOADED, count_call, std::ptr::null_mut(), None, false);
                for _ in 1..N {
                    let parent = Canvas::create();
                    append(&parent, top);
                    top = parent;
                }
                // Measure would recurse 10,000 levels. A collapsed element is not measured, and
                // Loaded is still raised below it (uielement.cpp:4065-4078).
                top.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1)).unwrap();
                let content_root = ContentRoot::new();
                content_root.set_root_visual(Some(top.clone())).unwrap();
                assert!(is_live(&leaf));
                update_layout(&content_root).unwrap();
                queue.pump(0).unwrap();
                assert_eq!(CALLS.with(Cell::get), 1);

                content_root.set_root_visual(None).unwrap();
                assert!(!is_live(&leaf));
                queue.pump(0).unwrap();
            }
            assert_eq!(live_objects(), baseline);
        })
        .expect("spawn")
        .join()
        .expect("no stack overflow");
}

#[test]
fn weak_ctx_handler_does_not_keep_its_element_alive_and_releases_once() {
    let queue = queue();
    let baseline = live_objects();
    {
        let element = Canvas::create();
        let ctx = Box::into_raw(Box::new(element.downgrade())) as *mut c_void;
        UIElement::add_handler(
            &element,
            FrameworkElement::LOADED,
            weak_ctx_loaded,
            ctx,
            Some(release_weak_ctx),
            false,
        );
        let content_root = ContentRoot::new();
        content_root.set_root_visual(Some(element.clone())).unwrap();
        update_layout(&content_root).unwrap();
        queue.pump(0).unwrap();
        assert_eq!(SAW_ALIVE.with(Cell::get), 1, "handler ran and upgraded its weak ctx");

        content_root.set_root_visual(None).unwrap();
        queue.pump(0).unwrap();
        assert_eq!(RELEASES.with(Cell::get), 0, "still registered while the element lives");
    }
    assert_eq!(live_objects(), baseline, "the weak ctx did not keep the element alive");
    assert_eq!(RELEASES.with(Cell::get), 1, "release ran once when the element was freed");
}

#[test]
fn remove_handler_release_once_and_not_called_after() {
    let element = Canvas::create();
    let token = UIElement::add_handler(
        &element,
        FrameworkElement::LOADED,
        count_call,
        std::ptr::null_mut(),
        Some(count_release),
        false,
    );
    assert!(UIElement::remove_handler(&element, token));
    assert_eq!(RELEASES.with(Cell::get), 1);

    raise_direct_event(&element, FrameworkElement::LOADED, &mut RoutedEventArgs::new());
    assert_eq!(CALLS.with(Cell::get), 0, "removed handler is not called");

    assert!(!UIElement::remove_handler(&element, token), "second removal is a no-op");
    drop(element);
    assert_eq!(RELEASES.with(Cell::get), 1, "release never runs twice");
}

#[test]
fn unloaded_pending_after_leave_keeps_element_until_pump_then_frees() {
    let queue = queue();
    let baseline = live_objects();
    let root = Canvas::create();
    UIElement::add_handler(&root, FrameworkElement::UNLOADED, count_call, std::ptr::null_mut(), Some(count_release), false);
    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(root.clone())).unwrap();
    queue.pump(0).unwrap();
    content_root.set_root_visual(None).unwrap();
    drop(root);
    // A Canvas is two objects: the element and its Children collection.
    assert_eq!(live_objects(), baseline + 2, "the queued Unloaded raise holds the element");
    queue.pump(0).unwrap();
    assert_eq!(CALLS.with(Cell::get), 1);
    assert_eq!(live_objects(), baseline);
    assert_eq!(RELEASES.with(Cell::get), 1, "release ran when the element was freed");
}
