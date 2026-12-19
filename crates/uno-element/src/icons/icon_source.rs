//! `Microsoft.UI.Xaml.Controls.IconSource` and its subclasses (`FontIconSource`,
//! `SymbolIconSource`, `PathIconSource`, `BitmapIconSource`, `ImageIconSource`): dependency
//! objects that create icon elements and stay live-linked to every element they created
//! (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/IconSource_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FontIconSource_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SymbolIconSource_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PathIconSource_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BitmapIconSource_Partial.cpp
//!   winui@14364e6c src/controls/dev/IconSource/ImageIconSource.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/IconSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/FontIconSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/SymbolIconSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/PathIconSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/BitmapIconSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/ImageIconSource.cs
//! Implements: Microsoft.UI.Xaml.Controls.IconSource, Microsoft.UI.Xaml.Controls.FontIconSource, Microsoft.UI.Xaml.Controls.SymbolIconSource, Microsoft.UI.Xaml.Controls.PathIconSource, Microsoft.UI.Xaml.Controls.BitmapIconSource, Microsoft.UI.Xaml.Controls.ImageIconSource
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/IconSource/IconSourceApiTests.mux.cs
//!
//! `IconSource::CreateIconElement` (IconSource_Partial.cpp:13-28) calls the virtual
//! `CreateIconElementCore`, copies a non-null `Foreground` onto the new element and records it
//! weakly in `m_createdIconElements`. `OnPropertyChanged2` (:66-90) maps the changed source
//! property through `GetIconElementPropertyCore` (:38-56) and writes the new value to every
//! live created element, dropping dead ones. Each subclass's `CreateIconElementCore` copies its
//! property values onto its icon element (`*IconSource_Partial.cpp`,
//! `ImageIconSource.cpp:10-22`), and its `GetIconElementPropertyCore` maps each source property
//! to the matching icon property.
//!
//! `BitmapIconSource.UriSource` holds a `Windows.Foundation.Uri` in the source's class data (a
//! `Uri` has no `Value` variant) and propagates through `BitmapIcon::set_uri_source`.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BITMAPICON_SHOWASMONOCHROME, PROP_BITMAPICON_URISOURCE,
    PROP_BITMAPICONSOURCE_SHOWASMONOCHROME, PROP_BITMAPICONSOURCE_URISOURCE,
    PROP_FONTICON_FONTFAMILY, PROP_FONTICON_FONTSIZE, PROP_FONTICON_FONTSTYLE,
    PROP_FONTICON_FONTWEIGHT, PROP_FONTICON_GLYPH, PROP_FONTICON_ISTEXTSCALEFACTORENABLED,
    PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT, PROP_FONTICONSOURCE_FONTFAMILY,
    PROP_FONTICONSOURCE_FONTSIZE, PROP_FONTICONSOURCE_FONTSTYLE, PROP_FONTICONSOURCE_FONTWEIGHT,
    PROP_FONTICONSOURCE_GLYPH, PROP_FONTICONSOURCE_ISTEXTSCALEFACTORENABLED,
    PROP_FONTICONSOURCE_MIRROREDWHENRIGHTTOLEFT, PROP_ICONELEMENT_FOREGROUND,
    PROP_ICONSOURCE_FOREGROUND, PROP_IMAGEICON_SOURCE, PROP_IMAGEICONSOURCE_IMAGESOURCE,
    PROP_PATHICON_DATA, PROP_PATHICONSOURCE_DATA, PROP_SYMBOLICON_SYMBOL,
    PROP_SYMBOLICONSOURCE_SYMBOL, TYPE_BITMAPICONSOURCE, TYPE_FONTICONSOURCE, TYPE_ICONSOURCE,
    TYPE_IMAGEICONSOURCE, TYPE_PATHICONSOURCE, TYPE_SYMBOLICONSOURCE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::Uri;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::icons::bitmap_icon::BitmapIcon;
use crate::icons::font_icon::{FontIcon, default_symbol_font_family};
use crate::icons::image_icon::ImageIcon;
use crate::icons::path_icon::PathIcon;
use crate::icons::symbol_icon::SymbolIcon;

/// Per-source state (`m_createdIconElements` and the `BitmapIconSource` URI).
#[derive(Default)]
struct IconSourceData {
    created: Vec<Weak<DependencyObject>>,
    uri_source: Option<Uri>,
}

pub(crate) static ICON_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ICONSOURCE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_icon_source),
    on_property_changed: Some(icon_source_property_changed),
    ..ClassVTable::EMPTY
};

pub(crate) static FONT_ICON_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FONTICONSOURCE),
    base: Some(&ICON_SOURCE_VTABLE),
    create: Some(create_font_icon_source),
    default_value: Some(font_icon_source_default_value),
    ..ClassVTable::EMPTY
};

pub(crate) static SYMBOL_ICON_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SYMBOLICONSOURCE),
    base: Some(&ICON_SOURCE_VTABLE),
    create: Some(create_symbol_icon_source),
    ..ClassVTable::EMPTY
};

pub(crate) static PATH_ICON_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHICONSOURCE),
    base: Some(&ICON_SOURCE_VTABLE),
    create: Some(create_path_icon_source),
    ..ClassVTable::EMPTY
};

pub(crate) static BITMAP_ICON_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BITMAPICONSOURCE),
    base: Some(&ICON_SOURCE_VTABLE),
    create: Some(create_bitmap_icon_source),
    ..ClassVTable::EMPTY
};

pub(crate) static IMAGE_ICON_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGEICONSOURCE),
    base: Some(&ICON_SOURCE_VTABLE),
    create: Some(create_image_icon_source),
    ..ClassVTable::EMPTY
};

fn create_icon_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    let source = DependencyObject::with_type(type_index, &ICON_SOURCE_VTABLE);
    source.set_class_data(IconSourceData::default());
    source
}

fn create_font_icon_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    let source = DependencyObject::with_type(type_index, &FONT_ICON_SOURCE_VTABLE);
    source.set_class_data(IconSourceData::default());
    source
}

fn create_symbol_icon_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    let source = DependencyObject::with_type(type_index, &SYMBOL_ICON_SOURCE_VTABLE);
    source.set_class_data(IconSourceData::default());
    source
}

fn create_path_icon_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    let source = DependencyObject::with_type(type_index, &PATH_ICON_SOURCE_VTABLE);
    source.set_class_data(IconSourceData::default());
    source
}

fn create_bitmap_icon_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    let source = DependencyObject::with_type(type_index, &BITMAP_ICON_SOURCE_VTABLE);
    source.set_class_data(IconSourceData::default());
    source
}

fn create_image_icon_source(type_index: TypeIndex) -> Strong<DependencyObject> {
    let source = DependencyObject::with_type(type_index, &IMAGE_ICON_SOURCE_VTABLE);
    source.set_class_data(IconSourceData::default());
    source
}

/// `FontIconSource`'s computed defaults: the symbols font family and the empty glyph
/// (`FontIconSource.cs:60-72`, matching `FontIcon`).
fn font_icon_source_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    match property.0 {
        PROP_FONTICONSOURCE_FONTFAMILY => {
            Some(Value::Object(default_symbol_font_family(object)))
        }
        PROP_FONTICONSOURCE_GLYPH => Some(Value::Str(Rc::from(""))),
        _ => None,
    }
}

fn icon_source_uri_source(source: &DependencyObject) -> Option<Uri> {
    source
        .class_data::<IconSourceData, _>(|data| data.uri_source.clone())
        .flatten()
}

fn set_icon_source_uri_source(source: &DependencyObject, uri: Option<Uri>) -> bool {
    source
        .class_data_mut::<IconSourceData, _>(|data| {
            let changed = data.uri_source != uri;
            data.uri_source = uri;
            changed
        })
        .unwrap_or(false)
}

/// `IconSource::GetIconElementPropertyCore` (IconSource_Partial.cpp:38-56 and the subclass
/// overrides): the icon-element property a source property feeds.
pub(crate) fn get_icon_element_property_core(
    source: &DependencyObject,
    property: PropertyIndex,
) -> Option<PropertyIndex> {
    if property == PropertyIndex(PROP_ICONSOURCE_FOREGROUND) {
        return Some(PropertyIndex(PROP_ICONELEMENT_FOREGROUND));
    }
    let ty = source.type_index();
    if is_assignable_from(TypeIndex(TYPE_FONTICONSOURCE), ty) {
        return match property.0 {
            PROP_FONTICONSOURCE_FONTFAMILY => Some(PropertyIndex(PROP_FONTICON_FONTFAMILY)),
            PROP_FONTICONSOURCE_FONTSIZE => Some(PropertyIndex(PROP_FONTICON_FONTSIZE)),
            PROP_FONTICONSOURCE_FONTSTYLE => Some(PropertyIndex(PROP_FONTICON_FONTSTYLE)),
            PROP_FONTICONSOURCE_FONTWEIGHT => Some(PropertyIndex(PROP_FONTICON_FONTWEIGHT)),
            PROP_FONTICONSOURCE_GLYPH => Some(PropertyIndex(PROP_FONTICON_GLYPH)),
            PROP_FONTICONSOURCE_ISTEXTSCALEFACTORENABLED => {
                Some(PropertyIndex(PROP_FONTICON_ISTEXTSCALEFACTORENABLED))
            }
            PROP_FONTICONSOURCE_MIRROREDWHENRIGHTTOLEFT => {
                Some(PropertyIndex(PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT))
            }
            _ => None,
        };
    }
    if is_assignable_from(TypeIndex(TYPE_SYMBOLICONSOURCE), ty) {
        return (property.0 == PROP_SYMBOLICONSOURCE_SYMBOL)
            .then_some(PropertyIndex(PROP_SYMBOLICON_SYMBOL));
    }
    if is_assignable_from(TypeIndex(TYPE_PATHICONSOURCE), ty) {
        return (property.0 == PROP_PATHICONSOURCE_DATA).then_some(PropertyIndex(PROP_PATHICON_DATA));
    }
    if is_assignable_from(TypeIndex(TYPE_BITMAPICONSOURCE), ty) {
        return match property.0 {
            PROP_BITMAPICONSOURCE_SHOWASMONOCHROME => {
                Some(PropertyIndex(PROP_BITMAPICON_SHOWASMONOCHROME))
            }
            PROP_BITMAPICONSOURCE_URISOURCE => Some(PropertyIndex(PROP_BITMAPICON_URISOURCE)),
            _ => None,
        };
    }
    if is_assignable_from(TypeIndex(TYPE_IMAGEICONSOURCE), ty) {
        return (property.0 == PROP_IMAGEICONSOURCE_IMAGESOURCE)
            .then_some(PropertyIndex(PROP_IMAGEICON_SOURCE));
    }
    None
}

/// `IconSource::CreateIconElementCore` overrides: the icon element for the source's current
/// property values.
fn create_icon_element_core(source: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let ty = source.type_index();
    if is_assignable_from(TypeIndex(TYPE_FONTICONSOURCE), ty) {
        let icon = FontIcon::create();
        for (source_property, icon_property) in [
            (PROP_FONTICONSOURCE_GLYPH, PROP_FONTICON_GLYPH),
            (PROP_FONTICONSOURCE_FONTSIZE, PROP_FONTICON_FONTSIZE),
            (PROP_FONTICONSOURCE_FONTSTYLE, PROP_FONTICON_FONTSTYLE),
            (PROP_FONTICONSOURCE_FONTWEIGHT, PROP_FONTICON_FONTWEIGHT),
            (
                PROP_FONTICONSOURCE_ISTEXTSCALEFACTORENABLED,
                PROP_FONTICON_ISTEXTSCALEFACTORENABLED,
            ),
            (
                PROP_FONTICONSOURCE_MIRROREDWHENRIGHTTOLEFT,
                PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT,
            ),
        ] {
            let _ = icon.set_value(
                PropertyIndex(icon_property),
                source.get_value(PropertyIndex(source_property)),
            );
        }
        if let Value::Object(family) =
            source.get_value(PropertyIndex(PROP_FONTICONSOURCE_FONTFAMILY))
        {
            let _ = icon.set_value(
                PropertyIndex(PROP_FONTICON_FONTFAMILY),
                Value::Object(family),
            );
        }
        return Some(icon);
    }
    if is_assignable_from(TypeIndex(TYPE_SYMBOLICONSOURCE), ty) {
        let icon = SymbolIcon::create();
        let _ = icon.set_value(
            PropertyIndex(PROP_SYMBOLICON_SYMBOL),
            source.get_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL)),
        );
        return Some(icon);
    }
    if is_assignable_from(TypeIndex(TYPE_PATHICONSOURCE), ty) {
        let icon = PathIcon::create();
        let _ = icon.set_value(
            PropertyIndex(PROP_PATHICON_DATA),
            source.get_value(PropertyIndex(PROP_PATHICONSOURCE_DATA)),
        );
        return Some(icon);
    }
    if is_assignable_from(TypeIndex(TYPE_BITMAPICONSOURCE), ty) {
        let icon = BitmapIcon::create();
        BitmapIcon::set_show_as_monochrome(
            &icon,
            matches!(
                source.get_value(PropertyIndex(PROP_BITMAPICONSOURCE_SHOWASMONOCHROME)),
                Value::Bool(true)
            ),
        );
        BitmapIcon::set_uri_source(&icon, icon_source_uri_source(source));
        return Some(icon);
    }
    if is_assignable_from(TypeIndex(TYPE_IMAGEICONSOURCE), ty) {
        let icon = ImageIcon::create();
        if let Value::Object(image_source) =
            source.get_value(PropertyIndex(PROP_IMAGEICONSOURCE_IMAGESOURCE))
        {
            let _ = icon.set_value(
                PropertyIndex(PROP_IMAGEICON_SOURCE),
                Value::Object(image_source),
            );
        }
        return Some(icon);
    }
    None
}

fn icon_source_property_changed(source: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ICON_SOURCE_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(source, change);
    }
    let Some(element_property) = get_icon_element_property_core(source, change.property) else {
        return;
    };
    // Collect the live created elements and drop dead weak references, then write outside any
    // borrow of the source's class data (ADR 0003).
    let elements: Vec<Strong<DependencyObject>> = source
        .class_data_mut::<IconSourceData, _>(|data| {
            data.created.retain(|weak| weak.upgrade().is_some());
            data.created.iter().filter_map(Weak::upgrade).collect()
        })
        .unwrap_or_default();
    if change.property.0 == PROP_BITMAPICONSOURCE_URISOURCE {
        let uri = icon_source_uri_source(source);
        for element in elements {
            BitmapIcon::set_uri_source(&element, uri.clone());
        }
        return;
    }
    for element in elements {
        let _ = element.set_value(
            PropertyIndex(element_property.0),
            change.new_value.clone(),
        );
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.IconSource` (abstract in the API model).
pub struct IconSource;

impl IconSource {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ICON_SOURCE_VTABLE
    }

    /// `IconSource.CreateIconElement` (IconSource_Partial.cpp:13-28): create the element, copy
    /// a non-null `Foreground` and record the element weakly for live updates.
    pub fn create_icon_element(source: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
        let element = create_icon_element_core(source)?;
        if let Value::Object(brush) = source.get_value(PropertyIndex(PROP_ICONSOURCE_FOREGROUND)) {
            let _ = element.set_value(
                PropertyIndex(PROP_ICONELEMENT_FOREGROUND),
                Value::Object(brush),
            );
        }
        let weak = element.downgrade();
        source.class_data_mut::<IconSourceData, _>(|data| data.created.push(weak));
        Some(element)
    }

    /// `IconSource.Foreground`, or `None` when unset.
    pub fn foreground(source: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match source.get_value(PropertyIndex(PROP_ICONSOURCE_FOREGROUND)) {
            Value::Object(brush) => Some(brush),
            _ => None,
        }
    }

    /// Sets `IconSource.Foreground` (`None` clears it).
    pub fn set_foreground(
        source: &DependencyObject,
        brush: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match brush {
            Some(brush) => Value::Object(brush.clone()),
            None => Value::Null,
        };
        source.set_value(PropertyIndex(PROP_ICONSOURCE_FOREGROUND), value)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.FontIconSource`.
pub struct FontIconSource;

impl FontIconSource {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FONT_ICON_SOURCE_VTABLE
    }

    /// Creates an empty `FontIconSource`.
    pub fn create() -> Strong<DependencyObject> {
        create_font_icon_source(TypeIndex(TYPE_FONTICONSOURCE))
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SymbolIconSource`.
pub struct SymbolIconSource;

impl SymbolIconSource {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SYMBOL_ICON_SOURCE_VTABLE
    }

    /// Creates an empty `SymbolIconSource`.
    pub fn create() -> Strong<DependencyObject> {
        create_symbol_icon_source(TypeIndex(TYPE_SYMBOLICONSOURCE))
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.PathIconSource`.
pub struct PathIconSource;

impl PathIconSource {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PATH_ICON_SOURCE_VTABLE
    }

    /// Creates an empty `PathIconSource`.
    pub fn create() -> Strong<DependencyObject> {
        create_path_icon_source(TypeIndex(TYPE_PATHICONSOURCE))
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.BitmapIconSource`.
pub struct BitmapIconSource;

impl BitmapIconSource {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BITMAP_ICON_SOURCE_VTABLE
    }

    /// Creates an empty `BitmapIconSource`.
    pub fn create() -> Strong<DependencyObject> {
        create_bitmap_icon_source(TypeIndex(TYPE_BITMAPICONSOURCE))
    }

    /// `BitmapIconSource.UriSource` (stored in the source's class data).
    pub fn uri_source(source: &DependencyObject) -> Option<Uri> {
        icon_source_uri_source(source)
    }

    /// Sets `BitmapIconSource.UriSource`; propagates to every created `BitmapIcon`.
    pub fn set_uri_source(source: &DependencyObject, uri: Option<Uri>) {
        if !set_icon_source_uri_source(source, uri.clone()) {
            return;
        }
        let elements: Vec<Strong<DependencyObject>> = source
            .class_data_mut::<IconSourceData, _>(|data| {
                data.created.retain(|weak| weak.upgrade().is_some());
                data.created.iter().filter_map(Weak::upgrade).collect()
            })
            .unwrap_or_default();
        for element in elements {
            BitmapIcon::set_uri_source(&element, uri.clone());
        }
    }

    /// Sets `BitmapIconSource.UriSource` from a source string.
    pub fn set_uri_source_from_string(source: &DependencyObject, url: Option<&str>) {
        let uri = url.and_then(uno_imaging::ImageSource::try_create_uri_from_string);
        Self::set_uri_source(source, uri);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ImageIconSource`.
pub struct ImageIconSource;

impl ImageIconSource {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &IMAGE_ICON_SOURCE_VTABLE
    }

    /// Creates an empty `ImageIconSource`.
    pub fn create() -> Strong<DependencyObject> {
        create_image_icon_source(TypeIndex(TYPE_IMAGEICONSOURCE))
    }
}
