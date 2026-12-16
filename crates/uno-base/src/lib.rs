//! Object storage primitives (OBJM-09, ADR 0003): intrusive single-thread refcount, weak refs,
//! object header and live counters. The only crate besides `uno-capi` that may contain `unsafe`,
//! confined to the refcount module and checked under Miri.
//!
//! Filled by plan 02-04.
