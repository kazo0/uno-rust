//! `Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenterTemplateSettings`: the
//! icon widths the NavigationViewItemPresenter's template binds to (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemPresenterTemplateSettings.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemPresenterTemplateSettings.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenterTemplateSettings
//!
//! `IconWidth` and `SmallerIconWidth` are read-only (`PropertyError::ReadOnly` for app code);
//! the owning presenter writes them through `set_value_internal`
//! (`NavigationViewItemPresenter::UpdateCompactPaneLength`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS_ICONWIDTH,
    PROP_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS_SMALLERICONWIDTH,
    TYPE_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static NAVIGATION_VIEW_ITEM_PRESENTER_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// Entry points for
/// `Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenterTemplateSettings`; instances
/// are `Strong<DependencyObject>`.
pub struct NavigationViewItemPresenterTemplateSettings;

impl NavigationViewItemPresenterTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_ITEM_PRESENTER_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with both icon widths at 0.
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&NAVIGATION_VIEW_ITEM_PRESENTER_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `IconWidth`.
    pub fn icon_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS_ICONWIDTH)
    }

    /// `SmallerIconWidth`.
    pub fn smaller_icon_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS_SMALLERICONWIDTH)
    }

    /// The owning presenter's write of `IconWidth` (read-only for app code).
    pub fn set_icon_width(settings: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS_ICONWIDTH),
            Value::F64(value),
        )
    }

    /// The owning presenter's write of `SmallerIconWidth` (read-only for app code).
    pub fn set_smaller_icon_width(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS_SMALLERICONWIDTH),
            Value::F64(value),
        )
    }
}
