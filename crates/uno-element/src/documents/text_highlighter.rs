//! `Microsoft.UI.Xaml.Documents.TextHighlighter`: a `TextBlock` highlight range with optional
//! foreground and background brushes (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/text/TextHighlighter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextHighlighter_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextHighlighter.cs
//! Implements: Microsoft.UI.Xaml.Documents.TextHighlighter
//!
//! `CTextHighlighter` (`TextHighlighter.cpp:18-88`): `Background` and `Foreground` are brushes
//! (WinUI restricts them to a `SolidColorBrush`, `CTextHighlighter::SetValue`), and `Ranges`
//! is a read-only collection of `TextRange { StartIndex, Length }`. Uno's `TextHighlighter.cs`
//! backs `Ranges` with a plain list; the internal `TextRangeCollection`
//! (`TextRangeCollection.cpp`) is a small `Vec<TextRange>` here. A property or range change
//! notifies the owning collection, which invalidates the `TextBlock`'s render
//! (`CTextHighlighter::InvalidateTextRanges`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_TEXTHIGHLIGHTER_BACKGROUND, PROP_TEXTHIGHLIGHTER_FOREGROUND,
    PROP_TEXTHIGHLIGHTER_RANGES, TYPE_TEXTHIGHLIGHTER, TYPE_TEXTHIGHLIGHTERBASE,
    TYPE_TEXTRANGECOLLECTION, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::CollectionError;
use crate::ui_element::UIElement;

/// `Microsoft.UI.Xaml.Documents.TextRange` (`TextRange.cpp`): a `[StartIndex, StartIndex+Length)`
/// range in UTF-16 code units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextRange {
    /// Start offset in UTF-16 code units.
    pub start_index: i32,
    /// Number of UTF-16 code units.
    pub length: i32,
}

struct TextRangeCollectionData {
    items: Vec<TextRange>,
}

static TEXT_RANGE_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTRANGECOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_text_range_collection),
    drain_class_data: Some(drain_text_range_collection),
    ..ClassVTable::EMPTY
};

fn create_text_range_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TEXT_RANGE_COLLECTION_VTABLE);
    object.set_class_data(TextRangeCollectionData { items: Vec::new() });
    object
}

fn drain_text_range_collection(
    object: &DependencyObject,
    _out: &mut Vec<Strong<DependencyObject>>,
) {
    object.class_data_mut::<TextRangeCollectionData, _>(|data| data.items.clear());
}

/// `TextHighlighterBase`: the abstract base of `TextHighlighter`.
pub(crate) static TEXT_HIGHLIGHTER_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTHIGHLIGHTERBASE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

pub(crate) static TEXT_HIGHLIGHTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTHIGHLIGHTER),
    base: Some(&TEXT_HIGHLIGHTER_BASE_VTABLE),
    create: Some(create_text_highlighter),
    on_property_changed: Some(text_highlighter_property_changed),
    ..ClassVTable::EMPTY
};

fn create_text_highlighter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TEXT_HIGHLIGHTER_VTABLE);
    let ranges = create_text_range_collection(TypeIndex(TYPE_TEXTRANGECOLLECTION));
    ranges.set_parent(Some(&object));
    let _ = object.set_value_internal(
        PropertyIndex(PROP_TEXTHIGHLIGHTER_RANGES),
        Value::Object(ranges),
    );
    object
}

/// `CTextHighlighter::InvalidateTextRanges`: a brush or range change repaints the owning
/// `TextBlock`.
fn notify_owner_changed(object: &DependencyObject) {
    let mut current = object.parent();
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), node.type_index()) {
            UIElement::invalidate_render(&node);
            return;
        }
        current = node.parent();
    }
}

fn text_highlighter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = TEXT_HIGHLIGHTER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_TEXTHIGHLIGHTER_BACKGROUND)
        || change.property == PropertyIndex(PROP_TEXTHIGHLIGHTER_FOREGROUND)
    {
        notify_owner_changed(object);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.TextHighlighter`.
pub struct TextHighlighter;

impl TextHighlighter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_HIGHLIGHTER_VTABLE
    }

    /// Creates an empty highlighter.
    pub fn create() -> Strong<DependencyObject> {
        create_text_highlighter(TypeIndex(TYPE_TEXTHIGHLIGHTER))
    }

    /// Whether `object` is a `TextHighlighter`.
    pub fn is_text_highlighter(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_TEXTHIGHLIGHTER), object.type_index())
    }

    /// `TextHighlighter.Background` as a brush object, or `None` when unset.
    pub fn background(highlighter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match highlighter.get_value(PropertyIndex(PROP_TEXTHIGHLIGHTER_BACKGROUND)) {
            Value::Object(brush) => Some(brush),
            _ => None,
        }
    }

    /// Sets `TextHighlighter.Background`.
    pub fn set_background(
        highlighter: &DependencyObject,
        brush: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        highlighter.set_value(
            PropertyIndex(PROP_TEXTHIGHLIGHTER_BACKGROUND),
            brush.map_or(Value::Null, |brush| Value::Object(brush.clone())),
        )
    }

    /// `TextHighlighter.Foreground` as a brush object, or `None` when unset.
    pub fn foreground(highlighter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match highlighter.get_value(PropertyIndex(PROP_TEXTHIGHLIGHTER_FOREGROUND)) {
            Value::Object(brush) => Some(brush),
            _ => None,
        }
    }

    /// Sets `TextHighlighter.Foreground`.
    pub fn set_foreground(
        highlighter: &DependencyObject,
        brush: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        highlighter.set_value(
            PropertyIndex(PROP_TEXTHIGHLIGHTER_FOREGROUND),
            brush.map_or(Value::Null, |brush| Value::Object(brush.clone())),
        )
    }

    /// The `Ranges` collection (`TextRangeCollection`).
    pub fn ranges(highlighter: &DependencyObject) -> Strong<DependencyObject> {
        match highlighter.get_value(PropertyIndex(PROP_TEXTHIGHLIGHTER_RANGES)) {
            Value::Object(ranges) => ranges,
            _ => panic!("a TextHighlighter always carries its Ranges collection"),
        }
    }

    /// Adds `[start_index, start_index + length)` to `Ranges`.
    pub fn add_range(
        highlighter: &DependencyObject,
        start_index: i32,
        length: i32,
    ) -> Result<u32, CollectionError> {
        let ranges = Self::ranges(highlighter);
        let index = ranges
            .class_data_mut::<TextRangeCollectionData, _>(|data| {
                data.items.push(TextRange {
                    start_index,
                    length,
                });
                data.items.len() as u32 - 1
            })
            .ok_or(CollectionError::Detached)?;
        notify_owner_changed(&ranges);
        Ok(index)
    }

    /// A copy of the highlighter's ranges in insertion order.
    pub fn ranges_of(highlighter: &DependencyObject) -> Vec<TextRange> {
        let ranges = Self::ranges(highlighter);
        ranges
            .class_data::<TextRangeCollectionData, _>(|data| data.items.clone())
            .unwrap_or_default()
    }

    /// Clears `Ranges`.
    pub fn clear_ranges(highlighter: &DependencyObject) {
        let ranges = Self::ranges(highlighter);
        ranges.class_data_mut::<TextRangeCollectionData, _>(|data| data.items.clear());
        notify_owner_changed(&ranges);
    }
}
