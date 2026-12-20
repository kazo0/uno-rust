//! `Microsoft.UI.Xaml.Controls.TabViewItemTemplateSettings`: the calculated values a
//! `TabViewItem` template binds to (CTRL-03).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/TabView/TabViewItemTemplateSettings.h
//!   winui@14364e6c src/controls/dev/Generated/TabViewItemTemplateSettings.properties.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabViewItemTemplateSettings.cs
//! Implements: Microsoft.UI.Xaml.Controls.TabViewItemTemplateSettings
//!
//! `IconElement` (from the item's `IconSource`, TabViewItem.cpp:607-619) and `TabGeometry` (the
//! selected-tab background path, :100-122) are read-only to app code and written by the owning
//! `TabViewItem` through `set_value_internal` (F-6), so the template's bindings follow.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_TABVIEWITEMTEMPLATESETTINGS_ICONELEMENT, PROP_TABVIEWITEMTEMPLATESETTINGS_TABGEOMETRY,
    TYPE_TABVIEWITEMTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static TAB_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TABVIEWITEMTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Entry points for `TabViewItemTemplateSettings`; instances are `Strong<DependencyObject>`.
pub struct TabViewItemTemplateSettings;

impl TabViewItemTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TAB_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with both values unset (created by the owning `TabViewItem`).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&TAB_VIEW_ITEM_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `IconElement`.
    pub fn icon_element(settings: &DependencyObject) -> Value {
        settings.get_value(PropertyIndex(PROP_TABVIEWITEMTEMPLATESETTINGS_ICONELEMENT))
    }

    /// `TabGeometry`.
    pub fn tab_geometry(settings: &DependencyObject) -> Value {
        settings.get_value(PropertyIndex(PROP_TABVIEWITEMTEMPLATESETTINGS_TABGEOMETRY))
    }

    /// The owning `TabViewItem`'s write of `IconElement`.
    pub fn set_icon_element(
        settings: &DependencyObject,
        value: Value,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_TABVIEWITEMTEMPLATESETTINGS_ICONELEMENT),
            value,
        )
    }

    /// The owning `TabViewItem`'s write of `TabGeometry`.
    pub fn set_tab_geometry(
        settings: &DependencyObject,
        value: Value,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_TABVIEWITEMTEMPLATESETTINGS_TABGEOMETRY),
            value,
        )
    }
}
