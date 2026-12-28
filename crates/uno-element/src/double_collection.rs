//! `Microsoft.UI.Xaml.Media.DoubleCollection`: a list of doubles, used by
//! `Shape.StrokeDashArray` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/Collection/DoubleCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/Inc/doublecollection.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/DoubleCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.DoubleCollection
//!
//! A vector of `f64` values (`CDoubleCollection` keeps a `std::vector<float>`); mutated through
//! [`crate::geometry::GeometryCollections`]. A change re-lays out and repaints the shape whose
//! dash array it is.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_DOUBLECOLLECTION;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{ConvertError, doubles_from_string};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::geometry::{GeometryCollections, create_node, drain_node, node_property_changed};

pub(crate) static DOUBLE_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DOUBLECOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_double_collection),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

fn create_double_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &DOUBLE_COLLECTION_VTABLE, true)
}

/// Entry points for `Microsoft.UI.Xaml.Media.DoubleCollection`.
pub struct DoubleCollection;

impl DoubleCollection {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DOUBLE_COLLECTION_VTABLE
    }

    /// Creates an empty collection.
    pub fn create() -> Strong<DependencyObject> {
        create_double_collection(TypeIndex(TYPE_DOUBLECOLLECTION))
    }

    /// Creates a collection holding `values` (non-finite values are skipped).
    pub fn from_values(values: &[f64]) -> Strong<DependencyObject> {
        let collection = Self::create();
        for &value in values {
            let _ = GeometryCollections::append(&collection, Value::F64(value));
        }
        collection
    }

    /// Creates a collection from its XAML text, such as `2,1` (`CDoubleCollection::InitFromString`).
    pub fn from_string(text: &str) -> Result<Strong<DependencyObject>, ConvertError> {
        Ok(Self::from_values(&doubles_from_string(text)?))
    }

    /// The values, in order.
    pub fn values(collection: &DependencyObject) -> Vec<f64> {
        GeometryCollections::items(collection)
            .into_iter()
            .filter_map(|value| match value {
                Value::F64(v) => Some(v),
                _ => None,
            })
            .collect()
    }
}
