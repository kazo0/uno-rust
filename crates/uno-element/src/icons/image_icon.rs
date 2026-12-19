//! `Microsoft.UI.Xaml.Controls.ImageIcon`: an icon drawn from an `ImageSource` (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ImageIcon/ImageIcon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ImageIcon/ImageIcon.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ImageIcon/ImageIcon.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ImageIcon/ImageIcon.Uno.cs
//! Implements: Microsoft.UI.Xaml.Controls.ImageIcon
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ImageIcon/ImageIconTests.mux.cs
//!
//! WinUI's `ImageIcon` derives from `BitmapIcon` natively (`DeriveFromBitmapIconHelper_base`), so
//! `CBitmapIcon::ApplyTemplate` creates its `Image`; `OnApplyTemplate` (ImageIcon.cpp:15-28) sets
//! the image's `Source` and `OnSourcePropertyChanged` (:30-35) updates it. Uno's `ImageIcon`
//! derives from `IconElement` and creates the `Image` in `ApplyTemplate` (`ImageIcon.Uno.cs:7-19`),
//! which the port follows. The `Image` child decodes through `uno-imaging` under the Phase 3/6
//! limits; a failed decode leaves the icon empty with `ImageFailed` semantics (T-07-27).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_IMAGEICON_SOURCE, PROP_IMAGE_SOURCE, TYPE_IMAGEICON};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, init_icon_element_data, set_child_element,
};
use crate::image::Image;

pub(crate) static IMAGE_ICON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGEICON),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_image_icon),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(image_icon_property_changed),
    on_apply_template: Some(image_icon_apply_template),
    ..ClassVTable::EMPTY
};

fn create_image_icon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &IMAGE_ICON_VTABLE);
    init_icon_element_data(&icon);
    icon
}

fn push_source_to_child(icon: &DependencyObject, source: Value) {
    if let Some(child) = icon_element_child(icon) {
        let _ = child.set_value(PropertyIndex(PROP_IMAGE_SOURCE), source);
    }
}

/// Uno `ImageIcon.Uno.cs:7-19` / WinUI `CBitmapIcon::ApplyTemplate`: create the internal `Image`
/// and set its `Source`.
fn image_icon_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_some() {
        return;
    }
    let image = Image::create();
    let source = icon.get_value(PropertyIndex(PROP_IMAGEICON_SOURCE));
    let _ = image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), source);
    set_child_element(icon, image);
}

fn image_icon_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = IMAGE_ICON_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property.0 == PROP_IMAGEICON_SOURCE {
        push_source_to_child(object, change.new_value.clone());
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ImageIcon`.
pub struct ImageIcon;

impl ImageIcon {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &IMAGE_ICON_VTABLE
    }

    /// Creates an empty `ImageIcon`.
    pub fn create() -> Strong<DependencyObject> {
        create_image_icon(TypeIndex(TYPE_IMAGEICON))
    }

    /// Sets `ImageIcon.Source` to an `ImageSource` (`None` clears it).
    pub fn set_source(
        icon: &DependencyObject,
        source: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match source {
            Some(source) => Value::Object(source.clone()),
            None => Value::Null,
        };
        icon.set_value(PropertyIndex(PROP_IMAGEICON_SOURCE), value)
    }
}
