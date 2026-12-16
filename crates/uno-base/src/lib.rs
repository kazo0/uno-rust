#![deny(unsafe_op_in_unsafe_fn)]
//! Object storage primitives (OBJM-09, ADR 0003): intrusive single-thread refcount, weak refs,
//! object header, foreign holder slot and live counters. All raw-pointer code is confined to the
//! `refcount` module and checked under Miri in CI.

mod foreign;
mod refcount;

pub use foreign::{ForeignRef, ForeignSlot, ReleaseFn};
pub use refcount::{
    live_objects, set_tracker_hook, ObjFlags, ObjHeader, Owner, Strong, TrackerHookFn, Weak,
};
