//! Buttons family vtables (Phase 8 plan 08-02): `Button`, `HyperlinkButton`, `ToggleButton`, `CheckBox`, `RadioButton` and `ToggleSwitch` (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here. `Button` itself stays in the shared `VTABLES` (06-09).

pub mod button_automation_peer;
pub mod check_box;
pub mod check_box_automation_peer;
pub mod hyperlink_button;
pub mod hyperlink_button_automation_peer;
pub mod radio_button;
pub mod radio_button_automation_peer;
pub mod toggle_button;
pub mod toggle_button_automation_peer;
pub mod toggle_switch;
pub mod toggle_switch_automation_peer;
pub mod toggle_switch_template_settings;

pub use crate::button::{ICommand, ICommandFns};
pub use check_box::CheckBox;
pub use hyperlink_button::HyperlinkButton;
pub use radio_button::RadioButton;
pub use toggle_button::ToggleButton;
pub use toggle_switch::ToggleSwitch;
pub use toggle_switch_template_settings::ToggleSwitchTemplateSettings;

use uno_props::ClassVTable;

/// Sorted by `TypeIndex`.
static BUTTON_VTABLES: &[&ClassVTable] = &[
    CheckBox::class_vtable(),                     // 229 TYPE_CHECKBOX
    HyperlinkButton::class_vtable(),              // 293 TYPE_HYPERLINKBUTTON
    ToggleButton::class_vtable(),                 // 409 TYPE_TOGGLEBUTTON
    ToggleSwitchTemplateSettings::class_vtable(), // 410 TYPE_TOGGLESWITCHTEMPLATESETTINGS
    RadioButton::class_vtable(),                  // 412 TYPE_RADIOBUTTON
    ToggleSwitch::class_vtable(),                 // 466 TYPE_TOGGLESWITCH
];

/// Every class vtable owned by the buttons family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    BUTTON_VTABLES
}
