//! `Microsoft.UI.Xaml.Media.GeometryGroup` and `GeometryCollection` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/geometry.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/GeometryGroupSink.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/GeometryGroup.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/GeometryCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.GeometryGroup, Microsoft.UI.Xaml.Media.GeometryCollection
//!
//! The group combines every child's transformed path into one path filled with the group's
//! `FillRule` (default `EvenOdd`), as `CGeometryGroupSink` streams each child and Uno's
//! `GetGeometry` adds each `GetTransformedGeometry` to one builder.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_GEOMETRYGROUP_CHILDREN, PROP_GEOMETRYGROUP_FILLRULE, TYPE_GEOMETRYCOLLECTION,
    TYPE_GEOMETRYGROUP,
};
use uno_gfx::PathData;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::geometry::{
    GEOMETRY_VTABLE, Geometry, GeometryCollections, create_node, drain_node,
    node_property_changed, node_validate_set, object_property,
};
use crate::path_geometry::fill_rule;

pub(crate) static GEOMETRY_GROUP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GEOMETRYGROUP),
    base: Some(&GEOMETRY_VTABLE),
    create: Some(create_geometry_group),
    validate_set: Some(node_validate_set),
    ..ClassVTable::EMPTY
};

pub(crate) static GEOMETRY_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GEOMETRYCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_geometry_collection),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

fn create_geometry_group(type_index: TypeIndex) -> Strong<DependencyObject> {
    let group = create_node(type_index, &GEOMETRY_GROUP_VTABLE, false);
    // A fresh group accepts its own child collection.
    let _ = group.set_value(
        PropertyIndex(PROP_GEOMETRYGROUP_CHILDREN),
        Value::Object(create_geometry_collection(TypeIndex(TYPE_GEOMETRYCOLLECTION))),
    );
    group
}

fn create_geometry_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &GEOMETRY_COLLECTION_VTABLE, true)
}

/// The group's own path (without its `Transform`): every child's transformed path, one after
/// the other, with the group's fill rule.
pub(crate) fn path(group: &DependencyObject) -> PathData {
    let mut commands = Vec::new();
    if let Some(children) = object_property(group, PROP_GEOMETRYGROUP_CHILDREN) {
        for child in GeometryCollections::objects(&children) {
            if let Some(child_path) = Geometry::path(&child) {
                commands.extend(child_path.commands);
            }
        }
    }
    PathData {
        commands,
        fill_rule: fill_rule(group, PROP_GEOMETRYGROUP_FILLRULE),
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.GeometryGroup` and `GeometryCollection`.
pub struct GeometryGroup;

impl GeometryGroup {
    /// The group class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GEOMETRY_GROUP_VTABLE
    }

    /// The collection class vtable, for activation by name.
    pub const fn collection_class_vtable() -> &'static ClassVTable {
        &GEOMETRY_COLLECTION_VTABLE
    }

    /// Creates an empty group (`FillRule` EvenOdd).
    pub fn create() -> Strong<DependencyObject> {
        create_geometry_group(TypeIndex(TYPE_GEOMETRYGROUP))
    }

    /// The group's `Children` collection.
    pub fn children(group: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object_property(group, PROP_GEOMETRYGROUP_CHILDREN)
    }
}
