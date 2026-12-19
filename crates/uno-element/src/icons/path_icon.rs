//! `Microsoft.UI.Xaml.Controls.PathIcon`: an icon drawn from a `Geometry` in a `Path` child
//! (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/PathIcon.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/PathIcon.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/PathIcon.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.PathIcon
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_PathIcon.cs
//!
//! `CPathIcon::ApplyTemplate` (icon.cpp:925-958) creates a `Path` child stretched both ways,
//! copies `Foreground` into `Shape.Fill` and `Data` into `Path.Data`. `OnPropertyChanged`
//! (icon.cpp:970-993) re-copies `Foreground` and `Data` when they change. A theme change
//! re-resolves the icon's default `Foreground` and re-copies it to `Fill` (Uno's
//! `OnForegroundChanged` / `UpdateThemeBindings`).

use std::ptr;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_ICONELEMENT_FOREGROUND, PROP_PATH_DATA, PROP_PATHICON_DATA, PROP_SHAPE_FILL,
    TYPE_PATHICON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Theme, Value};

use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, init_icon_element_data, set_child_element,
};

/// `HorizontalAlignment.Stretch` / `VerticalAlignment.Stretch`.
const ALIGNMENT_STRETCH: i64 = 3;

pub(crate) static PATH_ICON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHICON),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_path_icon),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(path_icon_property_changed),
    on_apply_template: Some(path_icon_apply_template),
    ..ClassVTable::EMPTY
};

fn create_path_icon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &PATH_ICON_VTABLE);
    init_icon_element_data(&icon);
    uno_props::theming::register_theme_changed_listener(
        &icon,
        path_icon_theme_changed,
        ptr::null_mut(),
    );
    icon
}

fn path_icon_theme_changed(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    old_theme: Theme,
    new_theme: Theme,
) {
    if old_theme != new_theme {
        push_foreground_to_child(sender);
    }
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    let _ = element.set_value(PropertyIndex(property), Value::Enum(value));
}

fn push_foreground_to_child(icon: &DependencyObject) {
    if let Some(child) = icon_element_child(icon) {
        let foreground = icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND));
        let _ = child.set_value(PropertyIndex(PROP_SHAPE_FILL), foreground);
    }
}

/// `CPathIcon::ApplyTemplate` (icon.cpp:925-958).
fn path_icon_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_some() {
        return;
    }
    let path = crate::shapes::Path::create();
    set_enum(&path, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, ALIGNMENT_STRETCH);
    set_enum(&path, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, ALIGNMENT_STRETCH);
    let _ = path.set_value(
        PropertyIndex(PROP_SHAPE_FILL),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
    );
    let _ = path.set_value(
        PropertyIndex(PROP_PATH_DATA),
        icon.get_value(PropertyIndex(PROP_PATHICON_DATA)),
    );
    set_child_element(icon, path);
}

fn path_icon_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = PATH_ICON_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    match change.property.0 {
        PROP_ICONELEMENT_FOREGROUND => push_foreground_to_child(object),
        PROP_PATHICON_DATA => {
            if let Some(child) = icon_element_child(object) {
                let _ = child.set_value(PropertyIndex(PROP_PATH_DATA), change.new_value.clone());
            }
        }
        _ => {}
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.PathIcon`.
pub struct PathIcon;

impl PathIcon {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PATH_ICON_VTABLE
    }

    /// Creates an empty `PathIcon`.
    pub fn create() -> Strong<DependencyObject> {
        create_path_icon(TypeIndex(TYPE_PATHICON))
    }

    /// Sets `PathIcon.Data` to a geometry.
    pub fn set_data(
        icon: &DependencyObject,
        geometry: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match geometry {
            Some(geometry) => Value::Object(geometry.clone()),
            None => Value::Null,
        };
        icon.set_value(PropertyIndex(PROP_PATHICON_DATA), value)
    }
}
