#![deny(unsafe_op_in_unsafe_fn)]
//! Object storage primitives (OBJM-09, ADR 0003): intrusive single-thread refcount, weak refs,
//! object header and live counters. All raw-pointer code is confined to the `refcount` module
//! and checked under Miri in CI.

mod refcount;

pub use refcount::{
    live_objects, ObjFlags, ObjHeader, Owner, Strong, Weak,
};
