//! `Microsoft.UI.Xaml.Media.PathFigure` and `PathFigureCollection` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/figure.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PathFigure.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PathFigureCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.PathFigure, Microsoft.UI.Xaml.Media.PathFigureCollection
//!
//! A figure is `StartPoint`, a `Segments` collection (created with the figure, Uno
//! `PathFigure()`), `IsClosed` (default false) and `IsFilled` (default true).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_PATHFIGURE_ISCLOSED, PROP_PATHFIGURE_ISFILLED, PROP_PATHFIGURE_SEGMENTS,
    PROP_PATHFIGURE_STARTPOINT, TYPE_PATHFIGURE, TYPE_PATHFIGURECOLLECTION,
};
use uno_gfx::PathCommand;
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Point;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::geometry::{
    GeometryCollections, create_node, drain_node, node_property_changed, node_validate_set,
    object_property, point_f,
};
use crate::path_segments::{PathSegments, append_segment};

pub(crate) static PATH_FIGURE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHFIGURE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_path_figure),
    validate_set: Some(node_validate_set),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

pub(crate) static PATH_FIGURE_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHFIGURECOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_path_figure_collection),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

fn create_path_figure(type_index: TypeIndex) -> Strong<DependencyObject> {
    let figure = create_node(type_index, &PATH_FIGURE_VTABLE, false);
    // A fresh figure accepts its own segment collection.
    let _ = figure.set_value(
        PropertyIndex(PROP_PATHFIGURE_SEGMENTS),
        Value::Object(PathSegments::collection()),
    );
    figure
}

fn create_path_figure_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_node(type_index, &PATH_FIGURE_COLLECTION_VTABLE, true)
}

/// Whether the figure is filled (`IsFilled`, default true).
pub(crate) fn is_filled(figure: &DependencyObject) -> bool {
    !matches!(figure.get_value(PropertyIndex(PROP_PATHFIGURE_ISFILLED)), Value::Bool(false))
}

/// Appends the figure's verbs (Uno `PathGeometry.BuildGeometry` figure loop).
pub(crate) fn append_figure(figure: &DependencyObject, commands: &mut Vec<PathCommand>) {
    commands.push(PathCommand::MoveTo(point_f(figure, PROP_PATHFIGURE_STARTPOINT)));
    if let Some(segments) = object_property(figure, PROP_PATHFIGURE_SEGMENTS) {
        for segment in GeometryCollections::objects(&segments) {
            append_segment(&segment, commands);
        }
    }
    if matches!(figure.get_value(PropertyIndex(PROP_PATHFIGURE_ISCLOSED)), Value::Bool(true)) {
        commands.push(PathCommand::Close);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.PathFigure` and `PathFigureCollection`.
pub struct PathFigure;

impl PathFigure {
    /// The figure class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PATH_FIGURE_VTABLE
    }

    /// The collection class vtable, for activation by name.
    pub const fn collection_class_vtable() -> &'static ClassVTable {
        &PATH_FIGURE_COLLECTION_VTABLE
    }

    /// Creates a figure at `start` with the given flags and an empty segment collection.
    pub fn with(start: Point, is_closed: bool, is_filled: bool) -> Result<Strong<DependencyObject>, PropertyError> {
        let figure = create_path_figure(TypeIndex(TYPE_PATHFIGURE));
        figure.set_value(
            PropertyIndex(PROP_PATHFIGURE_STARTPOINT),
            Value::Struct(StructValue::Point(start)),
        )?;
        figure.set_value(PropertyIndex(PROP_PATHFIGURE_ISCLOSED), Value::Bool(is_closed))?;
        figure.set_value(PropertyIndex(PROP_PATHFIGURE_ISFILLED), Value::Bool(is_filled))?;
        Ok(figure)
    }

    /// The figure's `Segments` collection.
    pub fn segments(figure: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object_property(figure, PROP_PATHFIGURE_SEGMENTS)
    }

    /// An empty `PathFigureCollection`.
    pub fn collection() -> Strong<DependencyObject> {
        create_path_figure_collection(TypeIndex(TYPE_PATHFIGURECOLLECTION))
    }
}
