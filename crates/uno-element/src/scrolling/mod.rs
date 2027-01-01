//! Scrolling family vtables (Phase 7 plans 07-16, 07-17, 07-06, 07-39, 07-18, 07-25, 07-19):
//! `ScrollViewer`, `ScrollContentPresenter`, `ScrollBar`, `Thumb`, `RepeatButton`, `RangeBase`
//! and snap points (LAYT-05).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

pub mod range_base;
pub mod range_base_automation_peer;
pub mod repeat_button;
pub mod repeat_button_automation_peer;
pub mod scroll_bar;
pub mod scroll_bar_automation_peer;
pub(crate) mod scroll_content_presenter_managed;
pub(crate) mod scroll_fling_simulation;
pub(crate) mod scroll_velocity_tracker;
pub mod scroll_viewer;
pub mod scroll_viewer_anchoring;
pub mod scroll_viewer_scroll_chaining;
pub mod scroll_viewer_snap_points;
pub mod scroll_viewer_automation_peer;
pub(crate) mod scroll_viewer_focus;
pub(crate) mod scroll_viewer_managed;
pub(crate) mod scroll_viewer_mux_internal;
pub(crate) mod scroll_wheel_simulation;
pub mod thumb;
pub mod thumb_automation_peer;

pub use range_base::{RangeBase, RangeBaseOverrides, RangeBaseValueChangedEventArgs, RangeChangedFn};
pub use range_base_automation_peer::RangeBaseAutomationPeer;
pub use repeat_button::RepeatButton;
pub use scroll_bar::{ScrollBar, ScrollEventArgs, ScrollEventType};
pub use scroll_viewer::{
    ScrollViewer, ScrollViewerView, ScrollViewerViewChangedEventArgs, ScrollViewerViewChangingEventArgs,
};
pub use scroll_viewer_anchoring::{AnchorRequestedEventArgs, IScrollAnchorProvider};
pub use scroll_viewer_scroll_chaining::ChainedScroll;
pub use thumb::{DragCompletedEventArgs, DragDeltaEventArgs, DragStartedEventArgs, Thumb};

use uno_props::ClassVTable;

/// Sorted by `TypeIndex`: RangeBase 394, RepeatButton 396, ScrollBar 397, Thumb 406,
/// ScrollViewer 428.
static VTABLES: [&ClassVTable; 5] = [
    RangeBase::class_vtable(),
    RepeatButton::class_vtable(),
    ScrollBar::class_vtable(),
    Thumb::class_vtable(),
    ScrollViewer::class_vtable(),
];

/// Every class vtable owned by the scrolling family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
