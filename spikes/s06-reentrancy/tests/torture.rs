//! SPIKE-06: both storage designs must reproduce one hand-written callback
//! order, with zero "already borrowed" panics and zero UB (Miri).

use std::path::Path;

use s06_reentrancy::arena::ArenaStore;
use s06_reentrancy::rc::RcStore;
use s06_reentrancy::script::{EXPECTED_ORDER, Handle, Store, handle_survives, run_torture};

#[test]
fn arena_matches_expected_order() {
    let log = run_torture::<ArenaStore>();
    assert_eq!(
        log, EXPECTED_ORDER,
        "arena callback order diverged from the hand-written expectation"
    );
    write_evidence(&log, None);
}

#[test]
fn arena_handle_taken_before_the_run_survives() {
    assert!(
        handle_survives::<ArenaStore>(),
        "a handle created before the torture run no longer resolves afterwards"
    );
}

#[test]
fn stale_arena_handle_returns_none() {
    // T-01-16: arena handles are generational, so a removed object's handle
    // must not resolve to whatever takes its slot.
    let mut store = ArenaStore::default();
    let parent: Handle = store.raw_create();
    let child: Handle = store.raw_create();
    store.raw_add_child(parent, child);
    assert_eq!(store.parent(child), Some(parent));
    assert!(store.destroy(child));
    assert_eq!(store.parent(child), None, "stale handle resolved");
}

#[test]
fn rc_matches_expected_order() {
    let log = run_torture::<RcStore>();
    assert_eq!(
        log, EXPECTED_ORDER,
        "rc callback order diverged from the hand-written expectation"
    );
}

#[test]
fn rc_handle_taken_before_the_run_survives() {
    assert!(
        handle_survives::<RcStore>(),
        "a handle created before the torture run no longer resolves afterwards"
    );
}

#[test]
fn both_designs_produce_identical_logs() {
    let arena = run_torture::<ArenaStore>();
    let rc = run_torture::<RcStore>();
    assert_eq!(arena, rc, "the two storage designs logged different orders");
    write_evidence(&arena, Some(&rc));
}

/// Writes `evidence/torture.log`. Miri has no useful filesystem, so the
/// evidence file is only produced by a native `cargo test`.
fn write_evidence(arena_log: &[String], rc_log: Option<&[String]>) {
    if cfg!(miri) {
        return;
    }
    let mut out = String::from("# SPIKE-06 torture log\n\n");
    out.push_str("Reproduce: `cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml`\n\n");
    out.push_str("## Design (a): arena + generational handles (slotmap)\n\n");
    for event in arena_log {
        out.push_str(event);
        out.push('\n');
    }
    if let Some(rc_log) = rc_log {
        out.push_str("\n## Design (b): intrusive refcount + Cell/UnsafeCell\n\n");
        for event in rc_log {
            out.push_str(event);
            out.push('\n');
        }
        out.push_str("\nBoth designs equal the hand-written EXPECTED_ORDER.\n");
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("evidence");
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    std::fs::write(dir.join("torture.log"), out).expect("write torture.log");
}
