//! `Microsoft.UI.Xaml.Documents.Span` and its styled subclasses `Bold`, `Italic` and
//! `Underline` (REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Span_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Span.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Bold.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Italic.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Underline.cs
//! Implements: Microsoft.UI.Xaml.Documents.Span, Microsoft.UI.Xaml.Documents.Bold, Microsoft.UI.Xaml.Documents.Italic, Microsoft.UI.Xaml.Documents.Underline
//!
//! `Span` owns an `InlineCollection` (stored in its `Inlines` property) whose items inherit the
//! Span's formatting. `Bold`/`Italic`/`Underline` set their style property on construction
//! (`Bold.cs`: `FontWeight = Bold`; `Italic.cs`: `FontStyle = Italic`; `Underline.cs`:
//! `TextDecorations = Underline`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_SPAN_INLINES, PROP_TEXTELEMENT_FONTSTYLE, PROP_TEXTELEMENT_FONTWEIGHT,
    PROP_TEXTELEMENT_TEXTDECORATIONS, TYPE_BOLD, TYPE_ITALIC, TYPE_INLINECOLLECTION, TYPE_SPAN,
    TYPE_UNDERLINE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, StructValue, Value};
use uno_types::FontWeight as FontWeightValue;

use crate::inline::INLINE_VTABLE;
use crate::inline_collection::create_inline_collection_with_owner;

pub(crate) static SPAN_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SPAN),
    base: Some(&INLINE_VTABLE),
    create: Some(create_span),
    on_property_changed: Some(span_property_changed),
    ..ClassVTable::EMPTY
};

pub(crate) static BOLD_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BOLD),
    base: Some(&SPAN_VTABLE),
    create: Some(create_bold),
    ..ClassVTable::EMPTY
};

pub(crate) static ITALIC_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITALIC),
    base: Some(&SPAN_VTABLE),
    create: Some(create_italic),
    ..ClassVTable::EMPTY
};

pub(crate) static UNDERLINE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UNDERLINE),
    base: Some(&SPAN_VTABLE),
    create: Some(create_underline),
    ..ClassVTable::EMPTY
};

fn create_span(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_span_object(type_index, &SPAN_VTABLE)
}

/// Allocates a Span-shaped object (Span, Bold, Italic or Underline) with its `InlineCollection`
/// owned by the span.
pub(crate) fn create_span_object(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    let inlines =
        create_inline_collection_with_owner(TypeIndex(TYPE_INLINECOLLECTION), Some(&object));
    object
        .set_value(PropertyIndex(PROP_SPAN_INLINES), Value::Object(inlines))
        .expect("Span.Inlines");
    object
}

fn create_bold(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_span_object(type_index, &BOLD_VTABLE);
    object
        .set_value(
            PropertyIndex(PROP_TEXTELEMENT_FONTWEIGHT),
            Value::Struct(StructValue::FontWeight(FontWeightValue { weight: 700 })),
        )
        .expect("Bold.FontWeight");
    object
}

fn create_italic(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_span_object(type_index, &ITALIC_VTABLE);
    object
        .set_value(PropertyIndex(PROP_TEXTELEMENT_FONTSTYLE), Value::Enum(2))
        .expect("Italic.FontStyle");
    object
}

fn create_underline(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_span_object(type_index, &UNDERLINE_VTABLE);
    object
        .set_value(
            PropertyIndex(PROP_TEXTELEMENT_TEXTDECORATIONS),
            Value::Enum(1),
        )
        .expect("Underline.TextDecorations");
    object
}

fn span_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SPAN_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Span`.
pub struct Span;

impl Span {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SPAN_VTABLE
    }

    /// Creates an empty `Span`.
    pub fn create() -> Strong<DependencyObject> {
        create_span(TypeIndex(TYPE_SPAN))
    }

    /// Whether `object` is a `Span` (including `Bold`, `Italic` and `Underline`).
    pub fn is_span(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_SPAN), object.type_index())
    }

    /// The span's `InlineCollection`.
    pub fn inlines(span: &DependencyObject) -> Strong<DependencyObject> {
        match span.get_value(PropertyIndex(PROP_SPAN_INLINES)) {
            Value::Object(collection) => collection,
            _ => panic!("a Span always carries its InlineCollection"),
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Bold`.
pub struct Bold;

impl Bold {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BOLD_VTABLE
    }

    /// Creates a bold `Span` (`FontWeight = Bold`).
    pub fn create() -> Strong<DependencyObject> {
        create_bold(TypeIndex(TYPE_BOLD))
    }

    /// The bold span's `InlineCollection`.
    pub fn inlines(span: &DependencyObject) -> Strong<DependencyObject> {
        Span::inlines(span)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Italic`.
pub struct Italic;

impl Italic {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITALIC_VTABLE
    }

    /// Creates an italic `Span` (`FontStyle = Italic`).
    pub fn create() -> Strong<DependencyObject> {
        create_italic(TypeIndex(TYPE_ITALIC))
    }

    /// The italic span's `InlineCollection`.
    pub fn inlines(span: &DependencyObject) -> Strong<DependencyObject> {
        Span::inlines(span)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Underline`.
pub struct Underline;

impl Underline {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &UNDERLINE_VTABLE
    }

    /// Creates an underlined `Span` (`TextDecorations = Underline`).
    pub fn create() -> Strong<DependencyObject> {
        create_underline(TypeIndex(TYPE_UNDERLINE))
    }

    /// The underlined span's `InlineCollection`.
    pub fn inlines(span: &DependencyObject) -> Strong<DependencyObject> {
        Span::inlines(span)
    }
}
