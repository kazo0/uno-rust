//! `Microsoft.UI.Xaml.Documents.LineBreak`: a hard line break inline (REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/LineBreak.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/LineBreak.cs
//! Implements: Microsoft.UI.Xaml.Documents.LineBreak

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_LINEBREAK;

use uno_props::{ClassVTable, DependencyObject};

use crate::inline::INLINE_VTABLE;

pub(crate) static LINE_BREAK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINEBREAK),
    base: Some(&INLINE_VTABLE),
    create: Some(create_line_break),
    ..ClassVTable::EMPTY
};

fn create_line_break(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &LINE_BREAK_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Documents.LineBreak`.
pub struct LineBreak;

impl LineBreak {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINE_BREAK_VTABLE
    }

    /// Creates a `LineBreak`.
    pub fn create() -> Strong<DependencyObject> {
        create_line_break(TypeIndex(TYPE_LINEBREAK))
    }

    /// Whether `object` is a `LineBreak`.
    pub fn is_line_break(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_LINEBREAK), object.type_index())
    }
}
