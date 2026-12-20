//! Selectors family vtables (Phase 8 plans 08-07, 08-08, 08-33): `ListBox`, `ListView`,
//! `GridView`, `FlipView`, their items and the group header items (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.
//!
//! `Selector` (401) is the Phase 7 vtable in `crate::selector` (registered in the shared
//! `VTABLES`); `selectors/selector.rs` ports its selection model behind that vtable. The
//! abstract bases `SelectorItem` and `ListViewBase` are base-only (never activated by name).

pub mod collection_view_source;
pub mod flip_view;
pub mod flip_view_automation_peer;
pub mod flip_view_item;
pub mod grid_view;
pub mod grid_view_automation_peer;
pub mod grid_view_header_item;
pub mod grid_view_header_item_automation_peer;
pub mod grid_view_item;
pub mod list_box;
pub mod list_box_automation_peer;
pub mod list_box_item;
pub mod list_view;
pub mod list_view_automation_peer;
pub mod list_view_base;
pub mod list_view_base_automation_peer;
pub mod list_view_base_header_item;
pub mod list_view_base_header_item_automation_peer;
pub mod list_view_header_item;
pub mod list_view_header_item_automation_peer;
pub mod list_view_item;
pub mod list_view_item_presenter;
pub mod selector;
pub mod selector_automation_peer;
pub mod selector_item;

use uno_props::ClassVTable;

use self::collection_view_source::CollectionViewSource;
use self::flip_view::FlipView;
use self::flip_view_item::FlipViewItem;
use self::grid_view::GridView;
use self::grid_view_header_item::GridViewHeaderItem;
use self::grid_view_item::{GridViewItem, GridViewItemTemplateSettings};
use self::list_box::ListBox;
use self::list_box_item::ListBoxItem;
use self::list_view::ListView;
use self::list_view_base::ListViewBase;
use self::list_view_base_header_item::ListViewBaseHeaderItem;
use self::list_view_header_item::ListViewHeaderItem;
use self::list_view_item::{ListViewItem, ListViewItemTemplateSettings};
use self::list_view_item_presenter::ListViewItemPresenter;

/// Sorted by `TypeIndex`.
static SELECTOR_VTABLES: &[&ClassVTable] = &[
    FlipView::class_vtable(),                      // 273 TYPE_FLIPVIEW
    FlipViewItem::class_vtable(),                  // 274 TYPE_FLIPVIEWITEM
    GridView::class_vtable(),                      // 282 TYPE_GRIDVIEW
    GridViewHeaderItem::class_vtable(),            // 283 TYPE_GRIDVIEWHEADERITEM
    GridViewItem::class_vtable(),                  // 284 TYPE_GRIDVIEWITEM
    ListBox::class_vtable(),                       // 329 TYPE_LISTBOX
    ListBoxItem::class_vtable(),                   // 330 TYPE_LISTBOXITEM
    ListView::class_vtable(),                      // 331 TYPE_LISTVIEW
    ListViewBase::class_vtable(),                  // 332 TYPE_LISTVIEWBASE (abstract)
    ListViewBaseHeaderItem::class_vtable(),        // 333 TYPE_LISTVIEWBASEHEADERITEM (abstract)
    ListViewHeaderItem::class_vtable(),            // 334 TYPE_LISTVIEWHEADERITEM
    ListViewItem::class_vtable(),                  // 335 TYPE_LISTVIEWITEM
    GridViewItemTemplateSettings::class_vtable(),  // 379 TYPE_GRIDVIEWITEMTEMPLATESETTINGS
    ListViewItemPresenter::class_vtable(),         // 384 TYPE_LISTVIEWITEMPRESENTER
    ListViewItemTemplateSettings::class_vtable(),  // 387 TYPE_LISTVIEWITEMTEMPLATESETTINGS
    CollectionViewSource::class_vtable(),          // 484 TYPE_COLLECTIONVIEWSOURCE (grouped data for the list family)
];

/// Every class vtable owned by the selectors family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    SELECTOR_VTABLES
}
