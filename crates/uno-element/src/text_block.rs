//! `Microsoft.UI.Xaml.Controls.TextBlock`: the text element (TREE-01 object model only).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/TextBlock.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBlock_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs
//! Implements: Microsoft.UI.Xaml.Controls.TextBlock
//!
//! **Object model only.** Phase 2 lands the class vtable chained to FrameworkElement, its
//! generated property storage (`Text`, `FontSize`, ... through the 02-09 store) and its tree
//! position as a child of a Panel. Text layout, shaping, measuring, trimming and rendering are
//! Phase 3 and are not implemented here.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_TEXTBLOCK_TEXT, TYPE_TEXTBLOCK};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;

pub(crate) static TEXT_BLOCK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTBLOCK),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_text_block),
    validate_set: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
    for_each_child: None,
};

fn create_text_block(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &TEXT_BLOCK_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.TextBlock`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct TextBlock;

impl TextBlock {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_BLOCK_VTABLE
    }

    /// Creates an empty TextBlock.
    pub fn create() -> Strong<DependencyObject> {
        create_text_block(TypeIndex(TYPE_TEXTBLOCK))
    }

    /// The `Text` property (default null).
    pub fn text(block: &DependencyObject) -> Value {
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT))
    }

    /// Sets `Text` (`SetValue(TextProperty, value)`).
    pub fn set_text(block: &DependencyObject, text: Value) -> Result<(), PropertyError> {
        block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), text)
    }
}
