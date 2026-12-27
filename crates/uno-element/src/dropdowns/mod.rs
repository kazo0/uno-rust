//! Dropdowns family vtables (Phase 8 plans 08-09, 08-10): `AutoSuggestBox`, `ComboBox`,
//! `ComboBoxItem`, `ComboBoxTemplateSettings` (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.

pub mod auto_suggest_box;
pub mod auto_suggest_box_automation_peer;
pub mod auto_suggest_box_event_args;
pub mod combo_box;
pub mod combo_box_automation_peer;
pub mod combo_box_event_args;
pub mod combo_box_item;

use uno_props::ClassVTable;

use self::auto_suggest_box::AutoSuggestBox;
use self::combo_box::{COMBO_BOX_TEMPLATE_SETTINGS_VTABLE, ComboBox};
use self::combo_box_item::ComboBoxItem;

/// Sorted by `TypeIndex`.
static DROPDOWN_VTABLES: &[&ClassVTable] = &[
    AutoSuggestBox::class_vtable(),                    // 209 TYPE_AUTOSUGGESTBOX
    ComboBox::class_vtable(),                          // 236 TYPE_COMBOBOX
    ComboBoxItem::class_vtable(),                      // 237 TYPE_COMBOBOXITEM
    &COMBO_BOX_TEMPLATE_SETTINGS_VTABLE,               // 363 TYPE_COMBOBOXTEMPLATESETTINGS
];

/// Every class vtable owned by the dropdowns family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    DROPDOWN_VTABLES
}
