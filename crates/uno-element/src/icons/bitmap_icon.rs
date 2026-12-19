//! `Microsoft.UI.Xaml.Controls.BitmapIcon`: an icon drawn from a bitmap URI, optionally tinted
//! with the foreground colour (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/BitmapIcon.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/BitmapIcon.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/BitmapIcon.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Icons/BitmapIcon.Uno.cs
//! Implements: Microsoft.UI.Xaml.Controls.BitmapIcon
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_BitmapIcon.cs
//!
//! `CBitmapIcon::ApplyTemplate` (icon.cpp:1008-1048) creates an `Image` child and loads
//! `UriSource` into it; `ReloadSourceImage` (icon.cpp:1116-1155) creates a new `BitmapImage` for
//! the URI, and `ApplyForegroundColorToImage` (icon.cpp:1353-1397) tints the image with the
//! foreground colour when `ShowAsMonochrome` is true (white when the brush is not a
//! `SolidColorBrush`). WinUI bakes a tinted `WriteableBitmap`; Uno shows the bitmap directly and
//! tints it with `Image.MonochromeColor` (`BitmapIcon.mux.cs:34-53`), which the port reproduces
//! through the internal `Image::set_monochrome_color` tint filter. A failed decode leaves the
//! icon blank with `ImageFailed` semantics (T-07-27): the child `Image` raises it and no panic
//! is possible.
//!
//! A theme change re-resolves the icon's default `Foreground` and re-applies the tint
//! (`IconElement.Uno.cs` `UpdateThemeBindings`).

use std::ptr;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BITMAPICON_SHOWASMONOCHROME, PROP_BITMAPICON_URISOURCE, PROP_ICONELEMENT_FOREGROUND,
    PROP_IMAGE_SOURCE, PROP_UIELEMENT_OPACITY, TYPE_BITMAPICON, TYPE_SOLIDCOLORBRUSH,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, SolidColorBrush, Theme, Value};
use uno_types::Uri;

use uno_imaging::BitmapImage;

use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, icon_uri_source, init_icon_element_data, set_child_element,
    set_icon_uri_source,
};
use crate::image::Image;

pub(crate) static BITMAP_ICON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BITMAPICON),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_bitmap_icon),
    default_value: Some(bitmap_icon_default_value),
    drain_class_data: Some(icon_element_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(bitmap_icon_property_changed),
    on_apply_template: Some(bitmap_icon_apply_template),
    ..ClassVTable::EMPTY
};

fn create_bitmap_icon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &BITMAP_ICON_VTABLE);
    init_icon_element_data(&icon);
    uno_props::theming::register_theme_changed_listener(
        &icon,
        bitmap_icon_theme_changed,
        ptr::null_mut(),
    );
    icon
}

/// Uno `BitmapIcon.Properties.cs:25-31` / WinUI `m_showAsMonochrome(true)`: `ShowAsMonochrome`
/// defaults to true.
fn bitmap_icon_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_BITMAPICON_SHOWASMONOCHROME) {
        return Some(Value::Bool(true));
    }
    None
}

fn show_as_monochrome(icon: &DependencyObject) -> bool {
    matches!(
        icon.get_value(PropertyIndex(PROP_BITMAPICON_SHOWASMONOCHROME)),
        Value::Bool(true)
    )
}

fn bitmap_icon_theme_changed(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    old_theme: Theme,
    new_theme: Theme,
) {
    if old_theme != new_theme {
        apply_foreground_color_to_image(sender);
    }
}

/// `CBitmapIcon::ApplyTemplate` (icon.cpp:1008-1048).
fn bitmap_icon_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_some() {
        return;
    }
    let image = Image::create();
    set_child_element(icon, image);
    reload_source_image(icon);
    apply_foreground_color_to_image(icon);
}

/// `CBitmapIcon::ReloadSourceImage` (icon.cpp:1116-1155, Uno `BitmapIcon.mux.cs:44-53`): a new
/// `BitmapImage` for `UriSource`, or no source when it is unset.
fn reload_source_image(icon: &DependencyObject) {
    let Some(child) = icon_element_child(icon) else {
        return;
    };
    let source = match icon_uri_source(icon) {
        Some(uri) => {
            let bitmap = BitmapImage::create();
            BitmapImage::set_uri_source(&bitmap, Some(uri));
            Value::Object(bitmap)
        }
        None => Value::Null,
    };
    let _ = child.set_value(PropertyIndex(PROP_IMAGE_SOURCE), source);
}

/// The tint colour: a `SolidColorBrush`'s colour, else white (`CBitmapIcon::
/// ApplyForegroundColorToImage`, icon.cpp:1353-1397).
fn foreground_tint_color(icon: &DependencyObject) -> u32 {
    match icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)) {
        Value::Object(brush)
            if is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), brush.type_index()) =>
        {
            let color = SolidColorBrush::color(&brush).unwrap_or(uno_types::Color {
                a: 0xFF,
                r: 0xFF,
                g: 0xFF,
                b: 0xFF,
            });
            (u32::from(color.a) << 24)
                | (u32::from(color.r) << 16)
                | (u32::from(color.g) << 8)
                | u32::from(color.b)
        }
        _ => 0xFFFF_FFFF,
    }
}

/// `CBitmapIcon::ApplyForegroundColorToImage` (icon.cpp:1353-1397, Uno `BitmapIcon.mux.cs:55-72`):
/// tint the child image when `ShowAsMonochrome` is true and clear the tint when it is false.
fn apply_foreground_color_to_image(icon: &DependencyObject) {
    let Some(child) = icon_element_child(icon) else {
        return;
    };
    let monochrome = show_as_monochrome(icon);
    if monochrome {
        let tint = foreground_tint_color(icon);
        Image::set_monochrome_color(&child, Some(tint));
        let _ = child.set_value(
            PropertyIndex(PROP_UIELEMENT_OPACITY),
            Value::F64(f64::from(tint >> 24) / 255.0),
        );
    } else {
        Image::set_monochrome_color(&child, None);
        let _ = child.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(1.0));
    }
}

fn bitmap_icon_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = BITMAP_ICON_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    match change.property.0 {
        PROP_ICONELEMENT_FOREGROUND | PROP_BITMAPICON_SHOWASMONOCHROME => {
            apply_foreground_color_to_image(object);
        }
        PROP_BITMAPICON_URISOURCE => reload_source_image(object),
        _ => {}
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.BitmapIcon`.
pub struct BitmapIcon;

impl BitmapIcon {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BITMAP_ICON_VTABLE
    }

    /// Creates an empty `BitmapIcon`.
    pub fn create() -> Strong<DependencyObject> {
        create_bitmap_icon(TypeIndex(TYPE_BITMAPICON))
    }

    /// `BitmapIcon.UriSource` (a `Windows.Foundation.Uri`, stored in the icon's class data).
    pub fn uri_source(icon: &DependencyObject) -> Option<Uri> {
        icon_uri_source(icon)
    }

    /// Sets `BitmapIcon.UriSource`; `None` clears it (the icon becomes blank).
    pub fn set_uri_source(icon: &DependencyObject, uri: Option<Uri>) {
        if set_icon_uri_source(icon, uri) {
            reload_source_image(icon);
        }
    }

    /// Sets `BitmapIcon.UriSource` from a source string (`ImageSource.TryCreateUriFromString`).
    pub fn set_uri_source_from_string(icon: &DependencyObject, url: Option<&str>) {
        let uri = url.and_then(uno_imaging::ImageSource::try_create_uri_from_string);
        Self::set_uri_source(icon, uri);
    }

    /// `BitmapIcon.ShowAsMonochrome` (defaults to true).
    pub fn show_as_monochrome(icon: &DependencyObject) -> bool {
        show_as_monochrome(icon)
    }

    /// Sets `BitmapIcon.ShowAsMonochrome`.
    pub fn set_show_as_monochrome(icon: &DependencyObject, value: bool) {
        let _ = icon.set_value(
            PropertyIndex(PROP_BITMAPICON_SHOWASMONOCHROME),
            Value::Bool(value),
        );
    }
}
