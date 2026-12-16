//! `Microsoft.UI.Xaml.Media.FontFamily`: a font family name (TREE-01 object model; REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/common/FontFamily.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/FontFamily.cs
//! Implements: Microsoft.UI.Xaml.Media.FontFamily
//!
//! `Source` is the family name (or an `ms-appx:///` font URI) the text engine resolves through
//! `FontSource` (D-09, D-10).

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FONTFAMILY_SOURCE, TYPE_FONTFAMILY};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static FONT_FAMILY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FONTFAMILY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_font_family),
    ..ClassVTable::EMPTY
};

fn create_font_family(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &FONT_FAMILY_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Media.FontFamily`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct FontFamily;

impl FontFamily {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FONT_FAMILY_VTABLE
    }

    /// Creates a `FontFamily` with the given source name (`new FontFamily(source)`).
    pub fn create(source: &str) -> Strong<DependencyObject> {
        let family = create_font_family(TypeIndex(TYPE_FONTFAMILY));
        family
            .set_value(
                PropertyIndex(PROP_FONTFAMILY_SOURCE),
                Value::Str(Rc::from(source)),
            )
            .expect("FontFamily.Source");
        family
    }

    /// `FontFamily.Source`: the family name or font URI, or `None` when unset.
    pub fn source(family: &DependencyObject) -> Option<String> {
        match family.get_value(PropertyIndex(PROP_FONTFAMILY_SOURCE)) {
            Value::Str(source) => Some(source.to_string()),
            _ => None,
        }
    }
}
