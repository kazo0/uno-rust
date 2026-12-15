//! Header guarantees for SPIKE-07. Each test runs on its own thread, so each
//! sees its own object table; the tracker hook and release queue are global,
//! so every test installs the same recording hook and only one test uses the queue.

use std::cell::RefCell;

use s07_lifetime::*;

thread_local! {
    static HOOK_CALLS: RefCell<Vec<(usize, i32)>> = const { RefCell::new(Vec::new()) };
    static RELEASED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_hook(ud: usize, rooted: i32) {
    HOOK_CALLS.with_borrow_mut(|v| v.push((ud, rooted)));
}

extern "C" fn record_release(ud: usize) {
    RELEASED.with_borrow_mut(|v| v.push(ud));
}

fn new_obj() -> u64 {
    let mut h = 0;
    assert_eq!(unsafe { uno_obj_new(&mut h) }, OK);
    h
}

fn sweep_calls() -> Vec<(usize, i32)> {
    uno_set_tracker_hook(Some(record_hook));
    HOOK_CALLS.with_borrow_mut(Vec::clear);
    assert_eq!(uno_tracker_sweep(), OK);
    HOOK_CALLS.with_borrow(Clone::clone)
}

#[test]
fn weak_keeps_slot_not_object() {
    let h = new_obj();
    uno_obj_set_foreign(h, 7, Some(record_release));
    assert_eq!(uno_obj_add_weak(h), OK);
    assert_eq!(uno_obj_release(h), OK); // strong 1 -> 0, weak 1
    assert_eq!(uno_live_count(), 0);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![7]); // foreign released once
    assert_eq!(uno_obj_upgrade(h), STALE_HANDLE);
    assert_eq!(uno_obj_release_weak(h), OK); // the header was still there
    assert_eq!(uno_obj_release_weak(h), STALE_HANDLE); // now the slot is gone
}

#[test]
fn upgrade_succeeds_while_alive() {
    let h = new_obj();
    assert_eq!(uno_obj_add_weak(h), OK);
    assert_eq!(uno_obj_upgrade(h), OK); // strong 2
    assert_eq!(uno_obj_release(h), OK);
    assert_eq!(uno_live_count(), 1);
    assert_eq!(uno_obj_release(h), OK);
    assert_eq!(uno_live_count(), 0);
}

#[test]
fn sweep_reports_only_unrooted_objects_as_unrooted() {
    let free = new_obj();
    let rooted = new_obj();
    let pegged = new_obj();
    let in_tree = new_obj();
    let no_foreign = new_obj();
    for (h, ud) in [(free, 1), (rooted, 2), (pegged, 3), (in_tree, 4)] {
        uno_obj_set_foreign(h, ud, Some(record_release));
    }
    uno_obj_set_flags(rooted, EXTERNALLY_ROOTED);
    uno_obj_set_flags(pegged, PEGGED);
    uno_obj_set_flags(in_tree, IN_LIVE_TREE);
    let _ = no_foreign;

    let mut calls = sweep_calls();
    calls.sort();
    assert_eq!(calls, vec![(1, 0), (2, 1), (3, 1), (4, 1)]);

    // Unpeg: the next sweep reports it as unrooted.
    uno_obj_set_flags(pegged, 0);
    assert!(sweep_calls().contains(&(3, 0)));
    // The sweep never frees anything by itself.
    assert_eq!(uno_live_count(), 5);
}

#[test]
fn stale_handle_from_every_export() {
    let h = new_obj();
    assert_eq!(uno_obj_release(h), OK);
    let h2 = new_obj(); // likely reuses the slot with a new generation
    assert_ne!(h, h2);

    assert_eq!(uno_obj_add_ref(h), STALE_HANDLE);
    assert_eq!(uno_obj_release(h), STALE_HANDLE);
    assert_eq!(uno_obj_add_weak(h), STALE_HANDLE);
    assert_eq!(uno_obj_upgrade(h), STALE_HANDLE);
    assert_eq!(uno_obj_release_weak(h), STALE_HANDLE);
    assert_eq!(uno_obj_set_foreign(h, 1, Some(record_release)), STALE_HANDLE);
    assert_eq!(uno_obj_set_flags(h, PEGGED), STALE_HANDLE);
    assert_eq!(uno_obj_add_ref(u64::MAX), STALE_HANDLE); // never-issued handle
    assert_eq!(uno_obj_release(0), STALE_HANDLE);

    // The live object in the reused slot was not touched.
    assert_eq!(uno_live_count(), 1);
    assert_eq!(uno_obj_release(h2), OK);
}

#[test]
fn panic_in_export_returns_status_and_process_continues() {
    let st = unsafe { uno_obj_new(std::ptr::null_mut()) };
    assert_eq!(st, PANIC);
    // Same thread, same table: still usable after the caught panic.
    let h = new_obj();
    assert_eq!(uno_live_count(), 1);
    assert_eq!(uno_obj_release(h), OK);
}

#[test]
fn post_release_from_other_thread_frees_on_pump() {
    let h = new_obj();
    uno_obj_set_foreign(h, 9, Some(record_release));
    std::thread::spawn(move || assert_eq!(uno_post_release(h), OK))
        .join()
        .unwrap();
    // Posting does not free; the UI thread still owns the object.
    assert_eq!(uno_live_count(), 1);
    assert!(RELEASED.with_borrow(Vec::is_empty));
    assert_eq!(uno_pump(), OK);
    assert_eq!(uno_live_count(), 0);
    assert_eq!(RELEASED.with_borrow(Clone::clone), vec![9]);
    // A stale queued release is a no-op.
    uno_post_release(h);
    assert_eq!(uno_pump(), OK);
}
