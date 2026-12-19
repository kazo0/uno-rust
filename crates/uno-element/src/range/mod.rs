//! Range family vtables (Phase 8 plan 08-03): `ProgressBar`, `ProgressRing`, `Slider` and
//! its `TickBar` (CTRL-02). `RangeBase`, `Thumb` and `RepeatButton` stay in `scrolling/` (07-16).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.

use uno_props::ClassVTable;

pub mod progress_bar;
pub mod progress_bar_automation_peer;
pub mod progress_bar_template_settings;
pub mod progress_ring;
pub mod progress_ring_automation_peer;
pub mod progress_ring_template_settings;
pub mod slider;
pub mod slider_automation_peer;
pub mod tick_bar;

pub use progress_bar::ProgressBar;
pub use progress_bar_template_settings::ProgressBarTemplateSettings;
pub use progress_ring::ProgressRing;
pub use progress_ring_template_settings::ProgressRingTemplateSettings;
pub use slider::Slider;
pub use tick_bar::TickBar;

/// Sorted by `TypeIndex`: TickBar 407, Slider 438, ProgressBar 1054, ProgressRing 1103.
static RANGE_VTABLES: &[&ClassVTable] = &[
    TickBar::class_vtable(),      // 407 TYPE_TICKBAR
    Slider::class_vtable(),       // 438 TYPE_SLIDER
    ProgressBar::class_vtable(),  // 1054 TYPE_PROGRESSBAR
    ProgressRing::class_vtable(), // 1103 TYPE_PROGRESSRING
];

/// Every class vtable owned by the range family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    RANGE_VTABLES
}
