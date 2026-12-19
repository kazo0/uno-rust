//! Tabs family (Phase 8 plan 08-17): `TabView`, `TabViewItem`, `TabViewItemTemplateSettings`
//! and `TabViewListView` (CTRL-03, CTRL-04).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here. Automation peers need an owner and are not activated by name (07-10
//! rule), so they are not listed.

pub mod tab_view;
pub mod tab_view_automation_peer;
pub mod tab_view_item;
pub mod tab_view_item_automation_peer;
pub mod tab_view_item_template_settings;
pub mod tab_view_list_view;

pub use tab_view::{
    TabView, TabViewAddTabButtonClickEventArgs, TabViewExternalTornOutTabsDroppedEventArgs,
    TabViewExternalTornOutTabsDroppingEventArgs, TabViewSelectionChangedEventArgs,
    TabViewTabCloseRequestedEventArgs, TabViewTabDragCompletedEventArgs,
    TabViewTabDragStartingEventArgs, TabViewTabDroppedOutsideEventArgs,
    TabViewTabItemsChangedEventArgs, TabViewTabTearOutRequestedEventArgs,
    TabViewTabTearOutWindowRequestedEventArgs,
};
pub use tab_view_item::TabViewItem;
pub use tab_view_item_template_settings::TabViewItemTemplateSettings;
pub use tab_view_list_view::TabViewListView;

use uno_props::ClassVTable;

/// Sorted by `TypeIndex`: TabViewListView 1102, TabView 1106, TabViewItem 1110,
/// TabViewItemTemplateSettings 1111.
static TAB_VTABLES: &[&ClassVTable] = &[
    TabViewListView::class_vtable(),               // 1102 TYPE_TABVIEWLISTVIEW
    TabView::class_vtable(),                       // 1106 TYPE_TABVIEW
    TabViewItem::class_vtable(),                   // 1110 TYPE_TABVIEWITEM
    TabViewItemTemplateSettings::class_vtable(),   // 1111 TYPE_TABVIEWITEMTEMPLATESETTINGS
];

/// Every class vtable owned by the tabs family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    TAB_VTABLES
}
