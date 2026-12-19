//! Layout controls family vtables (Phase 8 plan 08-14): `SplitView`, `Expander` and `InfoBar` (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.

use uno_props::ClassVTable;

pub mod expander;
pub mod expander_automation_peer;
pub mod expander_template_settings;
pub mod split_view;
pub mod split_view_light_dismiss_automation_peer;

pub use expander::{ExpandDirection, Expander};
pub use expander_automation_peer::ExpanderAutomationPeer;
pub use expander_template_settings::ExpanderTemplateSettings;
pub use split_view::{
    SplitView, SplitViewDisplayMode, SplitViewPaneClosingEventArgs, SplitViewPanePlacement,
    SplitViewTemplateSettings,
};
pub use split_view_light_dismiss_automation_peer::SplitViewLightDismissAutomationPeer;

/// Sorted by `TypeIndex`: SplitViewTemplateSettings 405, SplitView 440, Expander 1066,
/// ExpanderTemplateSettings 1069.
static LAYOUT_CONTROL_VTABLES: &[&ClassVTable] = &[
    SplitViewTemplateSettings::class_vtable(), // 405 TYPE_SPLITVIEWTEMPLATESETTINGS
    SplitView::class_vtable(),                  // 440 TYPE_SPLITVIEW
    Expander::class_vtable(),                   // 1066 TYPE_EXPANDER
    ExpanderTemplateSettings::class_vtable(),   // 1069 TYPE_EXPANDERTEMPLATESETTINGS
];

/// Every class vtable owned by the layout controls family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    LAYOUT_CONTROL_VTABLES
}
