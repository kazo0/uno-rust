//! SPIKE-06: does an object store survive WinUI's re-entrant property and
//! layout callbacks without "already borrowed" panics?
//!
//! One torture script (`script.rs`) runs against two storage designs:
//!
//! - `arena`: `slotmap` arena plus generational `u64` handles. Every callout
//!   happens after the node borrow has ended.
//! - `rc`: intrusive refcounted nodes with per-field `Cell` and an
//!   `UnsafeCell` children list. No `&mut` to a node is ever held across a
//!   callout.
//!
//! The designs share the script, the callback order and the log, so the only
//! variable is the borrow discipline.

pub mod arena;
pub mod rc;
pub mod script;

pub use arena::ArenaStore;
pub use rc::RcStore;
pub use script::{EXPECTED_ORDER, Handle, Store, handle_survives, run_torture};
