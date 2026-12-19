//! Dialogs family vtables (Phase 8 plan 08-12): `ContentDialog` (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, sorted by
//! `TypeIndex`.

pub mod content_dialog;

use uno_props::ClassVTable;

use self::content_dialog::ContentDialog;

/// Sorted by `TypeIndex`.
static DIALOG_VTABLES: &[&ClassVTable] = &[
    ContentDialog::class_vtable(), // 249 TYPE_CONTENTDIALOG
];

/// Every class vtable owned by the dialogs family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    DIALOG_VTABLES
}
