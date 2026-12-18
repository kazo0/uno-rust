//! `Microsoft.UI.Xaml.Controls.MenuFlyout`: the menu flyout's open/close/placement members
//! (TREE-08, D-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyout_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/MenuFlyout.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyout.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyout.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.MenuFlyout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//!
//! `MenuFlyout` is a `FlyoutBase` subtype: its lifecycle, show modes, light dismiss and
//! placement fallbacks are the base's (`flyout_base.rs`). What it adds here:
//!
//! - `ShowAt(target, point)` (`MenuFlyout::ShowAtImpl`, MenuFlyout_Partial.cpp:377-403) creates
//!   `FlyoutShowOptions` with `Position = point` and calls `ShowAtWithOptions`. Because the
//!   flyout is a `MenuFlyout`, `UpdateTargetPosition` ignores the placement property and treats
//!   the point as the presenter's top-left corner (`FlyoutBase_partial.cpp:3247-3283`), still
//!   clamped inside the root bounds (D-10, T-05-54).
//! - `MenuFlyoutPresenterStyle` (`CreatePresenter` / `OnPropertyChanged2`,
//!   MenuFlyout_Partial.cpp:109-130, 62-72) is applied to the presenter's `Style`.
//!
//! **D-09 deviation (`tracking/deviations/05-20-menu-flyout-presenter.md`).** The menu item
//! types (`MenuFlyoutItem`, `MenuFlyoutSubItem`, `ToggleMenuFlyoutItem`,
//! `RadioMenuFlyoutItem`, `MenuFlyoutSeparator`), `MenuFlyoutPresenter` (an `ItemsControl`
//! subclass), `Items`, the presenter default style and TemplateSettings and the automation
//! peers are control-phase work (Phase 8, plan 08-06) and are not stubbed here. The presenter
//! is a plain code-built `ContentControl` holding an empty vertical `StackPanel`, so the menu
//! opens, places and dismisses with the flyout lifecycle without a template or theme
//! transition (D-11).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE, TYPE_MENUFLYOUT};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::PointF;

use crate::content_control::ContentControl;
use crate::flyout::apply_presenter_style;
use crate::flyout_base::{
    FLYOUT_BASE_VTABLE, create_flyout_base_with, flyout_base_drain_class_data,
};
use crate::flyout_show_options::FlyoutShowOptions;
use crate::stack_panel::StackPanel;

pub(crate) static MENU_FLYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUT),
    base: Some(&FLYOUT_BASE_VTABLE),
    create: Some(create_menu_flyout),
    on_property_changed: Some(menu_flyout_property_changed),
    drain_class_data: Some(flyout_base_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_menu_flyout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_flyout_base_with(type_index, &MENU_FLYOUT_VTABLE)
}

/// `MenuFlyout::OnPropertyChanged2` (MenuFlyout_Partial.cpp:62-72): a `MenuFlyoutPresenterStyle`
/// change re-applies the style to an existing presenter.
fn menu_flyout_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = MENU_FLYOUT_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property != PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE) {
        return;
    }
    let Some(flyout) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if let Some(presenter) = crate::flyout_base::presenter(&flyout) {
        apply_presenter_style(&presenter, &change.new_value);
    }
}

/// `MenuFlyout::CreatePresenter` (MenuFlyout_Partial.cpp:109-130): a code-built `ContentControl`
/// holding an empty vertical `StackPanel` with `MenuFlyoutPresenterStyle` on its `Style`
/// (D-09: `MenuFlyoutPresenter` and the menu items await plan 08-06).
pub(crate) fn create_presenter(flyout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let presenter = ContentControl::create();
    let panel = StackPanel::create();
    let _ = ContentControl::set_content(&presenter, Value::Object(panel));
    let style = flyout.get_value(PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE));
    apply_presenter_style(&presenter, &style);
    presenter
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyout`.
pub struct MenuFlyout;

impl MenuFlyout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_VTABLE
    }

    /// Creates an empty menu flyout.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout(TypeIndex(TYPE_MENUFLYOUT))
    }

    /// Whether `object` is a `MenuFlyout` (or derived).
    pub fn is_menu_flyout(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_MENUFLYOUT), object.type_index())
    }

    /// `MenuFlyout.ShowAt(target, point)` (`MenuFlyout::ShowAtImpl`, MenuFlyout_Partial.cpp:
    /// 377-403): shows the flyout at `point` relative to `target` with the base options path.
    /// Non-finite coordinates are rejected before any state change (T-05-54).
    pub fn show_at_point(
        flyout: &Strong<DependencyObject>,
        target: &Strong<DependencyObject>,
        point: PointF,
    ) -> Result<(), PropertyError> {
        let options = FlyoutShowOptions::create();
        FlyoutShowOptions::set_position(&options, Some(point))?;
        crate::flyout_base::show_at_with_options(flyout, Some(target), Some(&options))
    }

    /// `MenuFlyout.MenuFlyoutPresenterStyle`.
    pub fn menu_flyout_presenter_style(flyout: &DependencyObject) -> Value {
        flyout.get_value(PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE))
    }

    /// Sets `MenuFlyout.MenuFlyoutPresenterStyle`.
    pub fn set_menu_flyout_presenter_style(
        flyout: &DependencyObject,
        style: Value,
    ) -> Result<(), PropertyError> {
        flyout.set_value(
            PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE),
            style,
        )
    }
}
