//! Two-UI-thread handle ownership tests for the C ABI (ABI-01, REVIEW CR-02).
//!
//! Own test binary so no other test shares these threads. Each spawned thread calls
//! `uno_init` first, making it a UI thread with its own dispatcher queue and handle table.

use std::sync::mpsc;

use uno_capi::*;
use uno_meta::metadata_api::{TypeIndex, property_by_name};
use uno_meta::tables::TYPE_CANVAS;

fn prop(type_id: u32, name: &str) -> u32 {
    property_by_name(TypeIndex(type_id), name)
        .unwrap_or_else(|| panic!("property {name} not found on type {type_id}"))
        .0
}

fn init() {
    assert_eq!(uno_init(None, None, std::ptr::null_mut()), UNO_OK);
}

fn create_canvas() -> u64 {
    let mut handle = 0u64;
    // SAFETY: `handle` is a valid out pointer.
    let status = unsafe { uno_create(TYPE_CANVAS, &mut handle) };
    assert_eq!(status, UNO_OK);
    assert_ne!(handle, 0);
    handle
}

fn read_opacity(handle: u64, opacity: u32) -> i32 {
    let mut value = 0.0;
    // SAFETY: `value` is a valid out pointer.
    unsafe { uno_get_f64(handle, opacity, &mut value) }
}

#[test]
fn handles_are_unique_across_ui_threads() {
    let a = std::thread::spawn(|| {
        init();
        create_canvas()
    });
    let b = std::thread::spawn(|| {
        init();
        create_canvas()
    });
    let handle_a = a.join().unwrap();
    let handle_b = b.join().unwrap();
    assert_ne!(
        handle_a, handle_b,
        "handles minted on two UI threads must be distinct"
    );
}

#[test]
fn a_handle_from_another_ui_thread_is_stale() {
    let opacity = prop(TYPE_CANVAS, "Opacity");
    let (a_ready_tx, a_ready_rx) = mpsc::channel();
    let (a_done_tx, a_done_rx) = mpsc::channel::<()>();

    let thread_a = std::thread::spawn(move || {
        init();
        let handle_a = create_canvas();
        a_ready_tx.send(handle_a).unwrap();
        // Keep A's handle alive until B has probed it.
        a_done_rx.recv().unwrap();
        assert_eq!(uno_release(handle_a), UNO_OK);
    });

    let handle_a = a_ready_rx.recv().unwrap();
    let thread_b = std::thread::spawn(move || {
        init();
        // Create B's own object first: at HEAD both threads issue the same first key,
        // so B's table would resolve A's handle to B's object.
        let _handle_b = create_canvas();
        read_opacity(handle_a, opacity)
    });
    let status = thread_b.join().unwrap();
    a_done_tx.send(()).unwrap();
    thread_a.join().unwrap();

    assert_eq!(
        status, UNO_ERR_STALE_HANDLE,
        "a handle minted on UI thread A must be stale on UI thread B"
    );
}

#[test]
fn posted_release_is_applied_only_by_the_owning_thread() {
    let opacity = prop(TYPE_CANVAS, "Opacity");
    let (a_ready_tx, a_ready_rx) = mpsc::channel();
    let (a_go_tx, a_go_rx) = mpsc::channel::<()>();
    let (a_result_tx, a_result_rx) = mpsc::channel();

    let thread_a = std::thread::spawn(move || {
        init();
        let handle_a = create_canvas();
        a_ready_tx.send(handle_a).unwrap();
        a_go_rx.recv().unwrap();
        let before = read_opacity(handle_a, opacity);
        // SAFETY: null out pointer is allowed.
        let pump = unsafe { uno_pump(0, std::ptr::null_mut()) };
        let after = read_opacity(handle_a, opacity);
        a_result_tx.send((before, pump, after)).unwrap();
    });

    let handle_a = a_ready_rx.recv().unwrap();

    let (b_ready_tx, b_ready_rx) = mpsc::channel();
    let (b_go_tx, b_go_rx) = mpsc::channel::<()>();
    let (b_result_tx, b_result_rx) = mpsc::channel();

    let thread_b = std::thread::spawn(move || {
        init();
        let handle_b = create_canvas();
        b_ready_tx.send(handle_b).unwrap();
        b_go_rx.recv().unwrap();
        // SAFETY: null out pointer is allowed.
        let pump = unsafe { uno_pump(0, std::ptr::null_mut()) };
        let alive = read_opacity(handle_b, opacity);
        b_result_tx.send((pump, alive)).unwrap();
    });

    let _handle_b = b_ready_rx.recv().unwrap();

    // A third thread posts the release for A's handle.
    let post = std::thread::spawn(move || uno_post_release(handle_a))
        .join()
        .unwrap();
    assert_eq!(post, UNO_OK);

    b_go_tx.send(()).unwrap();
    let (b_pump, b_alive) = b_result_rx.recv().unwrap();
    assert_eq!(b_pump, UNO_OK);
    assert_eq!(b_alive, UNO_OK, "B's pump must not release A's handle");

    a_go_tx.send(()).unwrap();
    let (a_before, a_pump, a_after) = a_result_rx.recv().unwrap();
    assert_eq!(a_before, UNO_OK, "A's object stays alive until A pumps");
    assert_eq!(a_pump, UNO_OK);
    assert_eq!(a_after, UNO_ERR_STALE_HANDLE, "A's pump applies the release");

    thread_a.join().unwrap();
    thread_b.join().unwrap();
}

#[test]
fn posting_a_released_handle_is_a_no_op() {
    init();
    let canvas = create_canvas();
    assert_eq!(uno_release(canvas), UNO_OK);
    assert_eq!(uno_post_release(canvas), UNO_OK);
    // SAFETY: null out pointer is allowed.
    assert_eq!(unsafe { uno_pump(0, std::ptr::null_mut()) }, UNO_OK);
    let fresh = create_canvas();
    assert_eq!(
        read_opacity(fresh, prop(TYPE_CANVAS, "Opacity")),
        UNO_OK,
        "a posted release of an already-freed handle must not touch another object"
    );
    assert_eq!(uno_release(fresh), UNO_OK);
}
