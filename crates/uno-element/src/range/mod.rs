//! Range family vtables (Phase 8 plan 08-03): `ProgressBar`, `ProgressRing` and `Slider`
//! (CTRL-02). `RangeBase`, `Thumb` and `RepeatButton` stay in `scrolling/` (07-16).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.

use uno_props::ClassVTable;

pub mod progress_bar;
pub mod progress_bar_automation_peer;
pub mod progress_bar_template_settings;

pub use progress_bar::ProgressBar;
pub use progress_bar_template_settings::ProgressBarTemplateSettings;

/// Sorted by `TypeIndex`: ProgressBar 1054.
static RANGE_VTABLES: &[&ClassVTable] = &[
    ProgressBar::class_vtable(), // 1054 TYPE_PROGRESSBAR
];

/// Every class vtable owned by the range family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    RANGE_VTABLES
}
