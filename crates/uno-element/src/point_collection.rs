//! `Microsoft.UI.Xaml.Media.PointCollection`: the points of a `Polyline`, `Polygon` or poly
//! segment (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/Collection/PointCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/Inc/pointcollection.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PointCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.PointCollection
//!
//! A vector of `Point` values (`CPointCollection` keeps an `xvector<XPOINTF>`); items are read and
//! mutated through [`crate::geometry::GeometryCollections`], and every change re-measures the
//! shapes using the collection (Uno `RegisterChangedListener(InvalidateMeasure)`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_POINTCOLLECTION;
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::{ConvertError, Point, points_from_string};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::geometry::{GeometryCollections, create_node, drain_node, node_property_changed};

pub(crate) static POINT_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POINTCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_point_collection),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

fn create_point_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &POINT_COLLECTION_VTABLE, true)
}

/// Entry points for `Microsoft.UI.Xaml.Media.PointCollection`.
pub struct PointCollection;

impl PointCollection {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &POINT_COLLECTION_VTABLE
    }

    /// Creates an empty collection.
    pub fn create() -> Strong<DependencyObject> {
        create_point_collection(TypeIndex(TYPE_POINTCOLLECTION))
    }

    /// Creates a collection holding `points` (non-finite points are skipped, T-03-46).
    pub fn from_points(points: &[(f64, f64)]) -> Strong<DependencyObject> {
        let collection = Self::create();
        for &(x, y) in points {
            let _ = GeometryCollections::append(
                &collection,
                Value::Struct(StructValue::Point(Point { x, y })),
            );
        }
        collection
    }

    /// Creates a collection from its XAML text, such as `0,0 10,10` (`CPointCollection::Create`).
    pub fn from_string(text: &str) -> Result<Strong<DependencyObject>, ConvertError> {
        let points: Vec<_> = points_from_string(text)?.into_iter().map(|point| (point.x, point.y)).collect();
        Ok(Self::from_points(&points))
    }
}
