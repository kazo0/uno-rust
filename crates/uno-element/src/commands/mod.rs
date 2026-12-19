//! Commands family vtables (Phase 8 plan 08-13): `CommandBar` and the `AppBarButton` family (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here. Owner-bound automation peers are not registered either (07-10 rule).
//!
//! `ICommandBarElement` (`IsCompact`, `IsInOverflow`, `DynamicOverflowOrder`) and the internal
//! `ICommandBarOverflowElement.UseOverflowStyle` / `ICommandBarLabeledElement` members are
//! dispatched here over the three element types this port has (`AppBarButton`,
//! `AppBarToggleButton`, `AppBarSeparator`). The API model declares the `ICommandBarElement`
//! properties on the interface only (an object's property must be declared on its type chain),
//! so the element state lives in each element's class data and is read and written through
//! these functions (`tracking/deviations/08-13-command-bar.md`). `AppBarElementContainer` is not
//! ported.

pub mod app_bar;
pub mod app_bar_automation_peer;
pub mod app_bar_button;
pub mod app_bar_button_automation_peer;
pub(crate) mod app_bar_button_helpers;
pub mod app_bar_button_template_settings;
pub mod app_bar_template_settings;
pub mod app_bar_separator;
pub mod app_bar_toggle_button;
pub mod app_bar_toggle_button_automation_peer;
pub mod command_bar;
pub mod command_bar_overflow_presenter;

pub use app_bar::AppBar;
pub use app_bar_button::AppBarButton;
pub use app_bar_button_template_settings::{AppBarButtonTemplateSettings, AppBarToggleButtonTemplateSettings};
pub use app_bar_separator::AppBarSeparator;
pub use app_bar_template_settings::{AppBarTemplateSettings, CommandBarTemplateSettings};
pub use command_bar::{CommandBar, DynamicOverflowItemsChangingEventArgs};
pub use command_bar_overflow_presenter::CommandBarOverflowPresenter;
pub use app_bar_toggle_button::AppBarToggleButton;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_APPBARBUTTON, TYPE_APPBARSEPARATOR, TYPE_APPBARTOGGLEBUTTON};
use uno_props::{ClassVTable, DependencyObject};

/// Sorted by `TypeIndex`.
static COMMAND_VTABLES: &[&ClassVTable] = &[
    AppBar::class_vtable(),                              // 203 TYPE_APPBAR
    AppBarButton::class_vtable(),                        // 204 TYPE_APPBARBUTTON
    AppBarSeparator::class_vtable(),                     // 207 TYPE_APPBARSEPARATOR
    AppBarToggleButton::class_vtable(),                  // 208 TYPE_APPBARTOGGLEBUTTON
    CommandBar::class_vtable(),                          // 240 TYPE_COMMANDBAR
    CommandBarOverflowPresenter::class_vtable(),         // 245 TYPE_COMMANDBAROVERFLOWPRESENTER
    AppBarButtonTemplateSettings::class_vtable(),        // 357 TYPE_APPBARBUTTONTEMPLATESETTINGS
    AppBarTemplateSettings::class_vtable(),              // 358 TYPE_APPBARTEMPLATESETTINGS
    AppBarToggleButtonTemplateSettings::class_vtable(),  // 359 TYPE_APPBARTOGGLEBUTTONTEMPLATESETTINGS
    CommandBarTemplateSettings::class_vtable(),          // 364 TYPE_COMMANDBARTEMPLATESETTINGS
];

/// Every class vtable owned by the commands family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    COMMAND_VTABLES
}

/// The command-bar element kinds this port has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ElementKind {
    Button,
    ToggleButton,
    Separator,
}

/// The `ICommandBarElement` kind of `element`, if it is one.
pub(crate) fn element_kind(element: &DependencyObject) -> Option<ElementKind> {
    let ty = element.type_index();
    if is_assignable_from(TypeIndex(TYPE_APPBARTOGGLEBUTTON), ty) {
        Some(ElementKind::ToggleButton)
    } else if is_assignable_from(TypeIndex(TYPE_APPBARBUTTON), ty) {
        Some(ElementKind::Button)
    } else if is_assignable_from(TypeIndex(TYPE_APPBARSEPARATOR), ty) {
        Some(ElementKind::Separator)
    } else {
        None
    }
}

/// Whether `element` is an `ICommandBarElement` of this port.
pub fn is_command_bar_element(element: &DependencyObject) -> bool {
    element_kind(element).is_some()
}

/// `ICommandBarElement.IsCompact`.
pub fn is_compact(element: &DependencyObject) -> bool {
    match element_kind(element) {
        Some(ElementKind::Separator) => app_bar_separator::is_compact(element),
        Some(_) => app_bar_button_helpers::with_data(element, |data| data.is_compact).unwrap_or(false),
        None => false,
    }
}

/// `put_IsCompact`: the element re-evaluates its internal styles and visual state.
pub fn set_is_compact(element: &Strong<DependencyObject>, value: bool) {
    match element_kind(element) {
        Some(ElementKind::Separator) => app_bar_separator::set_is_compact(element, value),
        Some(_) => app_bar_button_helpers::set_is_compact(element, value),
        None => {}
    }
}

/// `ICommandBarElement.DynamicOverflowOrder` (0 when unset).
pub fn dynamic_overflow_order(element: &DependencyObject) -> i32 {
    match element_kind(element) {
        Some(ElementKind::Separator) => app_bar_separator::dynamic_overflow_order(element),
        Some(_) => app_bar_button_helpers::with_data(element, |data| data.dynamic_overflow_order).unwrap_or(0),
        None => 0,
    }
}

/// Sets `ICommandBarElement.DynamicOverflowOrder`.
pub fn set_dynamic_overflow_order(element: &DependencyObject, value: i32) {
    match element_kind(element) {
        Some(ElementKind::Separator) => app_bar_separator::set_dynamic_overflow_order(element, value),
        Some(_) => {
            app_bar_button_helpers::with_data(element, |data| data.dynamic_overflow_order = value);
        }
        None => {}
    }
}

/// `ICommandBarElement.IsInOverflow` (`CommandBar::IsCommandBarElementInOverflow`).
pub fn is_in_overflow(element: &Strong<DependencyObject>) -> bool {
    command_bar::is_command_bar_element_in_overflow(element)
}

/// The internal `ICommandBarOverflowElement.UseOverflowStyle`.
pub(crate) fn use_overflow_style(element: &DependencyObject) -> bool {
    match element_kind(element) {
        Some(ElementKind::Separator) => app_bar_separator::use_overflow_style(element),
        Some(_) => app_bar_button_helpers::with_data(element, |data| data.use_overflow_style).unwrap_or(false),
        None => false,
    }
}

/// `CommandBar::SetOverflowStyleUsage` (CommandBar_Partial.cpp:1522-1534). Internal in WinUI;
/// public here for hosts that render their own overflow presenter and for tests.
pub fn set_use_overflow_style(element: &Strong<DependencyObject>, value: bool) {
    match element_kind(element) {
        Some(ElementKind::Separator) => app_bar_separator::set_use_overflow_style(element, value),
        Some(_) => app_bar_button_helpers::set_use_overflow_style(element, value),
        None => {}
    }
}
