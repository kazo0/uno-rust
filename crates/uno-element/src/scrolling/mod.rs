//! Scrolling family vtables (Phase 7 plans 07-16, 07-17, 07-06, 07-39, 07-18, 07-25, 07-19):
//! `ScrollViewer`, `ScrollContentPresenter`, `ScrollBar`, `Thumb`, `RepeatButton`, `RangeBase`
//! and snap points (LAYT-05).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

pub mod thumb;

pub use thumb::{DragCompletedEventArgs, DragDeltaEventArgs, DragStartedEventArgs, Thumb};

use uno_props::ClassVTable;

static VTABLES: [&ClassVTable; 1] = [Thumb::class_vtable()];

/// Every class vtable owned by the scrolling family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
