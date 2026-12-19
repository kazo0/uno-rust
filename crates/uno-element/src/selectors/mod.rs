//! Selectors family vtables (Phase 8 plans 08-07, 08-08): `ListBox`, `ListView`, `GridView`,
//! `FlipView` and their items (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.
//!
//! `Selector` (401) is the Phase 7 vtable in `crate::selector` (registered in the shared
//! `VTABLES`); `selectors/selector.rs` ports its selection model behind that vtable.

pub mod list_box;
pub mod list_box_automation_peer;
pub mod list_box_item;
pub mod selector;
pub mod selector_automation_peer;
pub mod selector_item;

use uno_props::ClassVTable;

use self::list_box::ListBox;
use self::list_box_item::ListBoxItem;

/// Sorted by `TypeIndex`.
static SELECTOR_VTABLES: &[&ClassVTable] = &[
    ListBox::class_vtable(),     // 329 TYPE_LISTBOX
    ListBoxItem::class_vtable(), // 330 TYPE_LISTBOXITEM
];

/// Every class vtable owned by the selectors family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    SELECTOR_VTABLES
}
