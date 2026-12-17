//! Name scopes (TREE-02): re-exported from `uno_props::namescope` (F-3).
//!
//! The namescope registry, tables and `find_name` moved to `uno-props` in Phase 4 plan 04-01 so
//! lower crates (templates, bindings, VSM) can use them without depending on `uno-element`.
//! `uno_element::namescope` and the crate-root re-exports keep the same paths.

pub use uno_props::namescope::*;
