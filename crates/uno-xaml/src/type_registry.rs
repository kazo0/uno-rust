//! Schema resolution over `uno-meta`: element names to `TypeIndex`, member names to
//! `PropertyIndex`, content properties, and the string converter a property's value takes.
//! Unknown names return `None`, never an error, so the parser can retain them.
//!
//! Types resolve against both the generated static tables and the dynamic registry
//! (`uno_meta::dynamic_metadata`), so host types registered at runtime (ABI-04) resolve by
//! name in `using:` namespaces and in `{x:Type}` exactly like built-in ones.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlSchemaContext.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/icon.cpp (`CIconElement::Create`: a string
//!     makes a `SymbolIcon`, `CSymbolIcon::Create` parses the `Symbol` name)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlTypeResolver.cs

use uno_binding::default_value_converter;
use uno_element::{DoubleCollection, FontFamily, PathGeometry, PointCollection, SymbolIcon};
use uno_imaging::{BitmapImage, ImageSource};
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex, TypeRef};
use uno_meta::tables::{
    PROP_SYMBOLICON_SYMBOL, TYPE_BRUSH, TYPE_DEPENDENCYOBJECT, TYPE_DOUBLECOLLECTION, TYPE_FONTFAMILY, TYPE_GEOMETRY, TYPE_ICONELEMENT,
    TYPE_IMAGESOURCE, TYPE_KEYSPLINE, TYPE_POINTCOLLECTION, TYPE_SYMBOL, TYPE_URI, VALUE_KIND_ENUM, VALUE_KIND_F32, VALUE_KIND_F64, VALUE_KIND_OBJECT,
    VALUE_KIND_STRING, EventInfo,
};
use uno_props::{SolidColorBrush, Value};
use uno_types::Uri;

use crate::namespace::XamlNamespace;

/// CLR namespaces the presentation `xmlns` maps to (WinUI's default XAML namespace list,
/// including the WinRT struct namespaces: `<Color>`, `<Point>`, `<FontWeight>` elements).
const PRESENTATION_CLR_NAMESPACES: [&str; 17] = [
    "Microsoft.UI.Xaml.Controls",
    "Microsoft.UI.Xaml",
    "Microsoft.UI.Xaml.Controls.Primitives",
    "Microsoft.UI.Xaml.Media",
    "Microsoft.UI.Xaml.Media.Animation",
    "Microsoft.UI.Xaml.Media.Imaging",
    "Microsoft.UI.Xaml.Shapes",
    "Microsoft.UI.Xaml.Documents",
    "Microsoft.UI.Xaml.Data",
    "Microsoft.UI.Xaml.Input",
    "Microsoft.UI.Xaml.Markup",
    "Microsoft.UI.Xaml.Navigation",
    "Microsoft.UI.Xaml.Automation",
    "Microsoft.UI.Xaml.Automation.Peers",
    "Windows.UI",
    "Windows.Foundation",
    "Windows.UI.Text",
];

/// A full type name (`Microsoft.UI.Xaml.Controls.Border`, `MyApp.Controls.Fancy`): the static
/// tables first, then the types registered at runtime through
/// `uno_meta::dynamic_metadata::register_type` (`metadata_api::type_by_name` falls through to
/// that registry).
pub fn resolve_full_name(name: &str) -> Option<TypeIndex> {
    metadata_api::type_by_name(name)
}

/// Resolves an element's local name in its namespace to a type.
pub fn resolve_element(ns: XamlNamespace<'_>, local: &str) -> Option<TypeIndex> {
    match ns {
        XamlNamespace::Presentation => PRESENTATION_CLR_NAMESPACES
            .iter()
            .find_map(|clr| resolve_full_name(&format!("{clr}.{local}"))),
        XamlNamespace::Using(clr) => resolve_full_name(&format!("{clr}.{local}")),
        XamlNamespace::Xaml | XamlNamespace::Unresolved | XamlNamespace::Other(_) => None,
    }
}

/// Resolves a member name on a type or any of its bases.
pub fn resolve_property(owner: TypeIndex, name: &str) -> Option<PropertyIndex> {
    metadata_api::property_by_name(owner, name)
}

/// Resolves a member as written on an element of type `owner`: a plain name, or the attached /
/// qualified form `Owner.Property` (optionally parenthesised, `(Grid.Row)`) whose owner type
/// resolves in `ns`.
pub fn resolve_member(ns: XamlNamespace<'_>, owner: Option<TypeIndex>, name: &str) -> Option<PropertyIndex> {
    let name = name.trim().trim_start_matches('(').trim_end_matches(')');
    match name.rsplit_once('.') {
        Some((owner_name, member)) => resolve_element(ns, owner_name)
            .or_else(|| resolve_full_name(owner_name))
            .and_then(|ty| resolve_property(ty, member)),
        None => owner.and_then(|ty| resolve_property(ty, name)),
    }
}

/// Resolves an event name on a type or any of its bases.
pub fn resolve_event(owner: TypeIndex, name: &str) -> Option<&'static EventInfo> {
    std::iter::once(owner).chain(metadata_api::bases(owner)).find_map(|ty| match metadata_api::type_info(ty)? {
        TypeRef::Static(info) => info.events.iter().find(|event| event.name == name),
        _ => None,
    })
}

/// The content property of a type, declared on it or inherited (`[ContentProperty]`).
pub fn content_property(ty: TypeIndex) -> Option<PropertyIndex> {
    std::iter::once(ty)
        .chain(metadata_api::bases(ty))
        .find_map(|t| uno_meta::tables::content_property(t).map(|name| (t, name)))
        .and_then(|(t, name)| metadata_api::property_by_name(t, name))
}

/// Whether a property's value is a collection (or dictionary): objects inside it are adds.
pub fn is_collection_property(prop: PropertyIndex) -> bool {
    metadata_api::property_info(prop)
        .is_some_and(|p| p.flags() & uno_meta::tables::PROP_FLAG_COLLECTION != 0)
}

/// Whether a type is itself a collection or dictionary, so bare children are its items.
pub fn is_collection_type(ty: TypeIndex) -> bool {
    std::iter::once(ty)
        .chain(metadata_api::bases(ty))
        .filter_map(metadata_api::type_info)
        .any(|t| {
            let short = t.name().rsplit('.').next().unwrap_or_default();
            short.ends_with("Collection") || short == "ResourceDictionary"
        })
}

/// Whether an element of type `ty` legitimately holds text or a single element without a content
/// property: a struct or enum written as text (`<Thickness>8</Thickness>`), `FontFamily` and
/// `ImageSource` text, and a template's content. The object writer builds all of these.
pub fn takes_initialization_content(ty: TypeIndex) -> bool {
    use uno_meta::tables::{TYPE_CONTROLTEMPLATE, TYPE_DATATEMPLATE, TYPE_ITEMSPANELTEMPLATE};
    let kind = metadata_api::type_info(ty).map(|info| info.kind());
    matches!(kind, Some(uno_meta::tables::TypeKind::Struct | uno_meta::tables::TypeKind::Enum))
        || matches!(
            ty.0,
            TYPE_FONTFAMILY | TYPE_IMAGESOURCE | TYPE_CONTROLTEMPLATE | TYPE_DATATEMPLATE | TYPE_ITEMSPANELTEMPLATE
        )
}

/// The collection types that WinUI also takes as one text: `0,0 10,10` and `2,1`.
pub fn takes_collection_text(ty: TypeIndex) -> bool {
    matches!(ty.0, TYPE_POINTCOLLECTION | TYPE_DOUBLECOLLECTION)
}

/// XAML intrinsic types written as elements (`<x:Double>`) that the object writer builds.
pub fn is_intrinsic_element(local: &str) -> bool {
    matches!(local, "String" | "Double" | "Single" | "Int32" | "Int64" | "Boolean")
}

/// The string converter a property's value takes (WinUI `ConvertStringToTypedCValue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Converter {
    /// `String` properties: the text itself.
    String,
    /// `System.Object` and non-DependencyObject object types (`Content`, `Tag`): the text.
    Object,
    /// `Double`/`Single`: a number, or `Auto` (NaN).
    Number,
    /// Numbers, booleans, enums and structs through `DefaultValueConverter`'s core path.
    Core { kind: i32, value_type: u32 },
    /// Any `Brush`: a color name or `#AARRGGBB` makes a `SolidColorBrush`.
    Brush,
    /// `FontFamily` from its source string.
    FontFamily,
    /// `Geometry` from path markup.
    Geometry,
    /// `ImageSource` from a URI string: a `BitmapImage` (relative paths are `ms-appx:///`).
    ImageSource,
    /// `IconElement` from a `Symbol` name: a `SymbolIcon` (`CIconElement::Create`).
    IconElement,
    /// `KeySpline` from its four control-point numbers (`CKeySpline::Create`).
    KeySpline,
    /// A collection from its text ([`takes_collection_text`]).
    Collection { value_type: u32 },
    /// `Windows.Foundation.Uri` from an absolute URI string. The value is the canonical text;
    /// the object writer stores the parsed `Uri` in the owner's class data.
    Uri,
    /// An object type with no string form: reported as an unknown converter.
    Unknown { value_type: u32 },
}

/// Selects the converter for `prop` from its value kind and type.
pub fn converter_for(prop: PropertyIndex) -> Option<Converter> {
    let info = metadata_api::property_info(prop)?;
    let (kind, value_type) = (info.value_kind(), info.value_type());
    let is = |base: u32| value_type != 0 && metadata_api::is_assignable_from(TypeIndex(base), TypeIndex(value_type));
    Some(match kind {
        VALUE_KIND_STRING => Converter::String,
        VALUE_KIND_F64 | VALUE_KIND_F32 => Converter::Number,
        VALUE_KIND_OBJECT if value_type == TYPE_URI => Converter::Uri,
        VALUE_KIND_OBJECT if value_type == 0 || !is(TYPE_DEPENDENCYOBJECT) => Converter::Object,
        VALUE_KIND_OBJECT if is(TYPE_BRUSH) => Converter::Brush,
        VALUE_KIND_OBJECT if is(TYPE_FONTFAMILY) => Converter::FontFamily,
        VALUE_KIND_OBJECT if is(TYPE_GEOMETRY) => Converter::Geometry,
        VALUE_KIND_OBJECT if is(TYPE_IMAGESOURCE) => Converter::ImageSource,
        VALUE_KIND_OBJECT if is(TYPE_ICONELEMENT) => Converter::IconElement,
        VALUE_KIND_OBJECT if value_type == TYPE_KEYSPLINE => Converter::KeySpline,
        VALUE_KIND_OBJECT if takes_collection_text(TypeIndex(value_type)) => Converter::Collection { value_type },
        VALUE_KIND_OBJECT => Converter::Unknown { value_type },
        _ => Converter::Core { kind, value_type },
    })
}

/// Converts attribute text to the value `prop` takes.
pub fn convert_string(prop: PropertyIndex, text: &str) -> Result<Value, String> {
    let converter = converter_for(prop).ok_or("unknown property")?;
    let name = metadata_api::property_info(prop).map(|p| p.name().to_owned()).unwrap_or_default();
    let bad = || format!("'{text}' is not a valid value for {name}");
    let core = |kind, value_type| {
        default_value_converter::convert(&Value::Str(text.into()), kind, value_type).map_err(|_| bad())
    };
    match converter {
        Converter::String | Converter::Object => Ok(Value::Str(text.into())),
        Converter::Number if text.trim().eq_ignore_ascii_case("auto") => Ok(Value::F64(f64::NAN)),
        Converter::Number => core(VALUE_KIND_F64, 0),
        Converter::Core { kind, value_type } => core(kind, value_type),
        Converter::Brush => SolidColorBrush::from_string(text).map(Value::Object).map_err(|_| bad()),
        Converter::FontFamily => Ok(Value::Object(FontFamily::create(text))),
        Converter::Geometry => PathGeometry::parse(text).map(Value::Object).map_err(|_| bad()),
        Converter::ImageSource => convert_image_source(text),
        Converter::IconElement => convert_icon_element(text),
        Converter::KeySpline => uno_anim::KeySpline::from_string(text).map(Value::Object),
        Converter::Collection { value_type } => convert_string_to_object(text, value_type).ok_or_else(bad),
        Converter::Uri => convert_uri(text).map(|uri| Value::Str(uri.to_string().into())),
        Converter::Unknown { value_type } => Err(format!(
            "{name}: no string converter for '{}'",
            metadata_api::type_info(TypeIndex(value_type)).map(|t| t.name().to_owned()).unwrap_or_default()
        )),
    }
}

/// WinUI's `ImageSource` type converter: `TryCreateUriFromString`, then a `BitmapImage`.
pub fn convert_image_source(text: &str) -> Result<Value, String> {
    ImageSource::try_create_uri_from_string(text)
        .ok_or_else(|| format!("'{text}' is not a valid image URI"))?;
    let image = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&image, Some(text));
    Ok(Value::Object(image))
}

/// `CIconElement::Create` (icon.cpp:21-36) then `CSymbolIcon::Create` (icon.cpp:258-290): a
/// string makes a `SymbolIcon` whose `Symbol` is the named enum value. An unknown name fails.
pub fn convert_icon_element(text: &str) -> Result<Value, String> {
    let symbol = default_value_converter::convert(&Value::Str(text.into()), VALUE_KIND_ENUM, TYPE_SYMBOL)
        .map_err(|_| format!("'{text}' is not a valid Symbol"))?;
    let icon = SymbolIcon::create();
    icon.set_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL), symbol).map_err(|e| format!("Symbol: {e:?}"))?;
    Ok(Value::Object(icon))
}

/// A `Windows.Foundation.Uri` from XAML text (WinURI `CWinUriImpl::Create`). The loader has no
/// base URI for these properties, so a relative reference is an error, not a guess.
pub fn convert_uri(text: &str) -> Result<Uri, String> {
    match Uri::parse(text.trim()) {
        Ok(uri) if !uri.scheme().is_empty() => Ok(uri),
        _ => Err(format!("'{text}' is not a valid absolute URI")),
    }
}

/// The XAML string form of an object type (`ImageSource`, `Brush`, `FontFamily`, `Geometry`, a collection),
/// for the binding's string-to-object conversion.
pub fn convert_string_to_object(text: &str, value_type: u32) -> Option<Value> {
    let is = |base: u32| metadata_api::is_assignable_from(TypeIndex(base), TypeIndex(value_type));
    if is(TYPE_IMAGESOURCE) {
        convert_image_source(text).ok()
    } else if is(TYPE_BRUSH) {
        SolidColorBrush::from_string(text).ok().map(Value::Object)
    } else if is(TYPE_FONTFAMILY) {
        Some(Value::Object(FontFamily::create(text)))
    } else if is(TYPE_GEOMETRY) {
        PathGeometry::parse(text).ok().map(Value::Object)
    } else if is(TYPE_ICONELEMENT) {
        convert_icon_element(text).ok()
    } else if value_type == TYPE_POINTCOLLECTION {
        PointCollection::from_string(text).ok().map(Value::Object)
    } else if value_type == TYPE_DOUBLECOLLECTION {
        DoubleCollection::from_string(text).ok().map(Value::Object)
    } else {
        None
    }
}
