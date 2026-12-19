//! Buttons family vtables (Phase 8 plan 08-02): `Button`, `HyperlinkButton`, `ToggleButton`, `CheckBox`, `RadioButton` and `ToggleSwitch` (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here. `Button` itself stays in the shared `VTABLES` (06-09).

pub mod button_automation_peer;
pub mod hyperlink_button;
pub mod hyperlink_button_automation_peer;
pub mod toggle_button;
pub mod toggle_button_automation_peer;

pub use crate::button::{ICommand, ICommandFns};
pub use hyperlink_button::HyperlinkButton;
pub use toggle_button::ToggleButton;

use uno_props::ClassVTable;

/// Sorted by `TypeIndex`.
static BUTTON_VTABLES: &[&ClassVTable] = &[
    HyperlinkButton::class_vtable(), // 293 TYPE_HYPERLINKBUTTON
    ToggleButton::class_vtable(),    // 409 TYPE_TOGGLEBUTTON
];

/// Every class vtable owned by the buttons family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    BUTTON_VTABLES
}
