//! `Microsoft.UI.Xaml.Media.PathGeometry`: figures of segments, or a path parsed from markup
//! (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/geometry.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PathGeometry.cs
//!   uno@2644c82a6f src/Uno.UI/Media/Parsers.cs
//! Implements: Microsoft.UI.Xaml.Media.PathGeometry
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_PathMarkupParser.cs
//!
//! `Figures` is created with the geometry (Uno `PathGeometry()`); `FillRule` defaults to
//! `EvenOdd`. A geometry created from a markup string keeps the path parsed by the one
//! mini-language parser, `uno_types::parse_geometry` (`CPathGeometry::ParseGeometry`; WinUI keeps
//! the parsed path data on the geometry rather than building figure objects), and takes its
//! fill rule from the markup's `F0`/`F1` prefix.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_PATHGEOMETRY_FIGURES, PROP_PATHGEOMETRY_FILLRULE, TYPE_PATHGEOMETRY};
use uno_gfx::{GeometryFillRule, PathCommand, PathData, PointF};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{ConvertError, FillRule, PathSegment, parse_geometry};

use crate::geometry::{
    GEOMETRY_VTABLE, GeometryCollections, GeometryNode, create_node, node_validate_set,
    object_property,
};
use crate::path_figure::{PathFigure, append_figure, is_filled};

pub(crate) static PATH_GEOMETRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATHGEOMETRY),
    base: Some(&GEOMETRY_VTABLE),
    create: Some(create_path_geometry),
    validate_set: Some(node_validate_set),
    ..ClassVTable::EMPTY
};

fn create_path_geometry(type_index: TypeIndex) -> Strong<DependencyObject> {
    let geometry = create_node(type_index, &PATH_GEOMETRY_VTABLE, false);
    // A fresh geometry accepts its own figure collection.
    let _ = geometry.set_value(
        PropertyIndex(PROP_PATHGEOMETRY_FIGURES),
        Value::Object(PathFigure::collection()),
    );
    geometry
}

/// `FillRule` as the `uno-gfx` fill rule (`EvenOdd` = 0, `Nonzero` = 1).
pub(crate) fn fill_rule(object: &DependencyObject, property: u32) -> GeometryFillRule {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(1) => GeometryFillRule::NonZero,
        _ => GeometryFillRule::EvenOdd,
    }
}

fn p(point: uno_types::Point) -> PointF {
    PointF {
        x: point.x as f32,
        y: point.y as f32,
    }
}

/// The parsed markup path as verbs.
fn markup_commands(markup: &uno_types::PathData, skip_unfilled: bool, commands: &mut Vec<PathCommand>) {
    for figure in &markup.figures {
        if skip_unfilled && !figure.is_filled {
            continue;
        }
        commands.push(PathCommand::MoveTo(p(figure.start)));
        for segment in &figure.segments {
            commands.push(match *segment {
                PathSegment::Line { to } => PathCommand::LineTo(p(to)),
                PathSegment::Bezier { control1, control2, to } => PathCommand::CubicTo {
                    control1: p(control1),
                    control2: p(control2),
                    end: p(to),
                },
                PathSegment::QuadraticBezier { control1, to } => PathCommand::QuadraticTo {
                    control: p(control1),
                    end: p(to),
                },
                PathSegment::Arc {
                    to,
                    size,
                    rotation_angle,
                    is_large_arc,
                    sweep_clockwise,
                } => PathCommand::ArcTo {
                    radius: PointF {
                        x: size.width as f32,
                        y: size.height as f32,
                    },
                    rotation_angle: rotation_angle as f32,
                    is_large_arc,
                    clockwise: sweep_clockwise,
                    end: p(to),
                },
            });
        }
        if figure.is_closed {
            commands.push(PathCommand::Close);
        }
    }
}

/// The geometry's own path (Uno `BuildGeometry(skipUnfilled)`), without `Geometry.Transform`.
pub(crate) fn path(geometry: &DependencyObject, skip_unfilled: bool) -> PathData {
    let mut commands = Vec::new();
    let markup = geometry
        .class_data::<GeometryNode, _>(|node| node.markup.clone())
        .flatten();
    if let Some(markup) = &markup {
        markup_commands(markup, skip_unfilled, &mut commands);
    }
    if let Some(figures) = object_property(geometry, PROP_PATHGEOMETRY_FIGURES) {
        for figure in GeometryCollections::objects(&figures) {
            if skip_unfilled && !is_filled(&figure) {
                continue;
            }
            append_figure(&figure, &mut commands);
        }
    }
    PathData {
        commands,
        fill_rule: fill_rule(geometry, PROP_PATHGEOMETRY_FILLRULE),
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.PathGeometry`.
pub struct PathGeometry;

impl PathGeometry {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PATH_GEOMETRY_VTABLE
    }

    /// Creates an empty geometry (an empty `Figures` collection, `FillRule` EvenOdd).
    pub fn create() -> Strong<DependencyObject> {
        create_path_geometry(TypeIndex(TYPE_PATHGEOMETRY))
    }

    /// Creates a geometry from path markup ("M0,0 L10,0 Z"), parsed by
    /// `uno_types::parse_geometry` (the string-to-`Geometry` conversion of `Path.Data`).
    pub fn parse(markup: &str) -> Result<Strong<DependencyObject>, ConvertError> {
        let parsed = parse_geometry(markup)?;
        let geometry = Self::create();
        let rule = match parsed.fill_rule {
            FillRule::EvenOdd => 0,
            FillRule::Nonzero => 1,
        };
        // The fill rule is a valid enum value.
        let _ = geometry.set_value(PropertyIndex(PROP_PATHGEOMETRY_FILLRULE), Value::Enum(rule));
        geometry.class_data_mut::<GeometryNode, _>(|node| node.markup = Some(parsed));
        Ok(geometry)
    }

    /// The geometry's `Figures` collection.
    pub fn figures(geometry: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object_property(geometry, PROP_PATHGEOMETRY_FIGURES)
    }
}
