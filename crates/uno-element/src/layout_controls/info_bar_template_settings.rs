//! `Microsoft.UI.Xaml.Controls.InfoBarTemplateSettings`: the icon element the InfoBar computes
//! for its template (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBarTemplateSettings.h
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBar.cpp (UpdateIcon)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/InfoBar/InfoBar.cs (UpdateIcon)
//! Implements: Microsoft.UI.Xaml.Controls.InfoBarTemplateSettings
//!
//! `IconElement` is the icon made from the InfoBar's `IconSource` (`SharedHelpers::
//! MakeIconElementFrom`, InfoBar.cpp:235-246); the template binds the `UserIconBox` Viewbox's
//! child to it. Created by the owning InfoBar; app code can also read and set the property
//! (it is not read-only at the pin).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_INFOBARTEMPLATESETTINGS_ICONELEMENT, TYPE_INFOBARTEMPLATESETTINGS};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static INFO_BAR_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INFOBARTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Entry points for `InfoBarTemplateSettings`; instances are `Strong<DependencyObject>`.
pub struct InfoBarTemplateSettings;

impl InfoBarTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &INFO_BAR_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with no icon element (created by the owning InfoBar).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&INFO_BAR_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `IconElement`.
    pub fn icon_element(settings: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match settings.get_value(PropertyIndex(PROP_INFOBARTEMPLATESETTINGS_ICONELEMENT)) {
            Value::Object(icon) => Some(icon),
            _ => None,
        }
    }

    /// Sets `IconElement`.
    pub fn set_icon_element(
        settings: &DependencyObject,
        icon: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        settings.set_value(
            PropertyIndex(PROP_INFOBARTEMPLATESETTINGS_ICONELEMENT),
            icon.map_or(Value::Null, |icon| Value::Object(icon.clone())),
        )
    }
}
