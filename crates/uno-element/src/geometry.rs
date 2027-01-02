//! `Microsoft.UI.Xaml.Media.Geometry`: the base of every XAML geometry (LAYT-06, LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/geometry.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/geometry.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/BoundsGeometrySink.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Geometry.cs
//! Implements: Microsoft.UI.Xaml.Media.Geometry
//!
//! The base carries the `Transform` property, the read-only `Bounds` (the tight path bounds with
//! the transform applied, `ComputeBounds`), the static `Empty` geometry and
//! `StandardFlatteningTolerance` (0.25). `Geometry::path` turns a geometry into plain
//! `uno-gfx` `PathData` (the shared representation shapes and clips consume).
//!
//! Geometry change notification (Uno `Geometry.GeometryChanged`, WinUI `NWSetGeometryDirty`):
//! every geometry-family object (geometries, figures, segments, their collections and the
//! point/double collections) carries one [`GeometryNode`] class data holding weak links to the
//! objects that use it. Any property or collection change walks those links up to the `Shape`
//! using the geometry and invalidates its measure. One observer per class (`on_property_changed`)
//! and weak links, no closures (PROJECT.md binary-size rule); a shared geometry never keeps a
//! path alive.
//!
//! `tight_bounds` ports the bounds sink (`CBoundsGeometrySink`): lines and the on-curve extrema of
//! quadratic/cubic Beziers and elliptical arcs, never the control points (Uno's
//! `GetPathBoundingBox` reads Skia's tight bounds the same way).

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_GEOMETRY_BOUNDS, PROP_GEOMETRY_EMPTY, PROP_GEOMETRY_STANDARDFLATTENINGTOLERANCE,
    PROP_GEOMETRY_TRANSFORM, TYPE_DOUBLECOLLECTION, TYPE_ELLIPSEGEOMETRY, TYPE_GEOMETRY,
    TYPE_GEOMETRYCOLLECTION, TYPE_GEOMETRYGROUP, TYPE_LINEGEOMETRY, TYPE_PATHFIGURE,
    TYPE_PATHFIGURECOLLECTION, TYPE_PATHGEOMETRY, TYPE_PATHSEGMENT, TYPE_PATHSEGMENTCOLLECTION,
    TYPE_POINTCOLLECTION, TYPE_RECTANGLEGEOMETRY, TYPE_SHAPE,
};
use uno_gfx::{PathCommand, PathData, PointF};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::{Point, Rect, RectF};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::{CollectionError, ObservableVector};
use crate::transform::{
    IDENTITY_3X2, Transform, register_transform_owner, unregister_transform_owner,
};
use crate::ui_element::UIElement;

pub(crate) static GEOMETRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GEOMETRY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    default_value: Some(geometry_default_value),
    on_property_changed: Some(node_property_changed),
    drain_class_data: Some(drain_node),
    ..ClassVTable::EMPTY
};

/// `Geometry.Bounds` is read-only and computed on read (`ComputeBounds`).
fn geometry_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_GEOMETRY_BOUNDS) {
        let bounds = Geometry::bounds(object);
        return Some(Value::Struct(StructValue::Rect(Rect {
            x: f64::from(bounds.x),
            y: f64::from(bounds.y),
            width: f64::from(bounds.width),
            height: f64::from(bounds.height),
        })));
    }
    GEOMETRY_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// Entry points for `Microsoft.UI.Xaml.Media.Geometry`.
pub struct Geometry;

impl Geometry {
    /// The class vtable, for base chaining (Geometry is abstract; activation refuses it).
    pub const fn class_vtable() -> &'static ClassVTable {
        &GEOMETRY_VTABLE
    }

    /// Whether `object` is a `Geometry` or a subclass.
    pub fn is_geometry(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_GEOMETRY), object.type_index())
    }

    /// The geometry's `Transform` property, when set to a `Transform`.
    pub fn transform(geometry: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match geometry.get_value(PropertyIndex(PROP_GEOMETRY_TRANSFORM)) {
            Value::Object(transform) if Transform::is_transform(&transform) => Some(transform),
            _ => None,
        }
    }

    /// The geometry's `Transform` matrix in `f32`, or `None` when unset/identity.
    pub fn transform_matrix(geometry: &DependencyObject) -> Option<[f32; 6]> {
        let transform = Self::transform(geometry)?;
        let matrix = Transform::matrix(&transform);
        (matrix != IDENTITY_3X2).then_some(matrix)
    }

    /// The geometry's path in its own coordinates with `Transform` applied, as plain
    /// `uno-gfx` path data (`GetTransformedGeometry`). `None` for a geometry with no path.
    pub fn path(geometry: &DependencyObject) -> Option<PathData> {
        let mut path = raw_path(geometry)?;
        if let Some(matrix) = Self::transform_matrix(geometry) {
            path = path.transform(&matrix);
        }
        Some(path)
    }

    /// The fill-only path with `Transform` applied (`GetTransformedFilledGeometry`): a
    /// `PathGeometry` without its `IsFilled = false` figures; `None` for every other geometry
    /// (the whole path fills).
    pub fn filled_path(geometry: &DependencyObject) -> Option<PathData> {
        if !is_assignable_from(TypeIndex(TYPE_PATHGEOMETRY), geometry.type_index()) {
            return None;
        }
        let mut path = crate::path_geometry::path(geometry, true);
        if let Some(matrix) = Self::transform_matrix(geometry) {
            path = path.transform(&matrix);
        }
        Some(path)
    }

    /// `Geometry.Bounds` (`ComputeBounds`): the tight path bounds with the transform applied.
    pub fn bounds(geometry: &DependencyObject) -> RectF {
        Self::path(geometry)
            .map(|path| tight_bounds(&path))
            .unwrap_or_default()
    }

    /// `Geometry.StandardFlatteningTolerance` (static, 0.25).
    pub fn standard_flattening_tolerance() -> f64 {
        let _ = PROP_GEOMETRY_STANDARDFLATTENINGTOLERANCE;
        0.25
    }

    /// `Geometry.Empty` (static): an empty `PathGeometry` (WinUI and Uno).
    pub fn empty() -> Strong<DependencyObject> {
        let _ = PROP_GEOMETRY_EMPTY;
        crate::path_geometry::PathGeometry::create()
    }
}

/// The geometry's own path without its `Transform` applied.
pub(crate) fn raw_path(geometry: &DependencyObject) -> Option<PathData> {
    let type_index = geometry.type_index();
    if is_assignable_from(TypeIndex(TYPE_RECTANGLEGEOMETRY), type_index) {
        return Some(crate::rectangle_geometry::path(geometry));
    }
    if is_assignable_from(TypeIndex(TYPE_ELLIPSEGEOMETRY), type_index) {
        return Some(crate::ellipse_geometry::path(geometry));
    }
    if is_assignable_from(TypeIndex(TYPE_LINEGEOMETRY), type_index) {
        return Some(crate::line_geometry::path(geometry));
    }
    if is_assignable_from(TypeIndex(TYPE_PATHGEOMETRY), type_index) {
        return Some(crate::path_geometry::path(geometry, false));
    }
    if is_assignable_from(TypeIndex(TYPE_GEOMETRYGROUP), type_index) {
        return Some(crate::geometry_group::path(geometry));
    }
    None
}

/// Builds a rounded-rectangle `PathData` with separate x/y corner radii (`rx`, `ry`), each
/// clamped to half the rect side (Skia's `addRoundRect` rule). Cubic arcs use the circle
/// kappa `0.5522848`, matching Uno's `CompositionGeometry.BuildRoundedRectangleGeometry`.
pub(crate) fn rounded_rectangle_path(
    rect: RectF,
    radius_x: f32,
    radius_y: f32,
) -> PathData {
    use uno_gfx::{GeometryFillRule, PathCommand, PointF};

    let rx = radius_x.abs().min(rect.width * 0.5);
    let ry = radius_y.abs().min(rect.height * 0.5);
    if rx == 0.0 || ry == 0.0 {
        return rectangle_path(rect);
    }
    const KAPPA: f32 = 0.552_284_8;
    let bx = (1.0 - KAPPA) * rx;
    let by = (1.0 - KAPPA) * ry;

    let mut commands = Vec::new();
    let mut last = PointF {
        x: rect.x + rx,
        y: rect.y,
    };
    commands.push(PathCommand::MoveTo(last));

    // Top line.
    last.x += rect.width - 2.0 * rx;
    commands.push(PathCommand::LineTo(last));
    // Top-right arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x + bx,
            y: last.y,
        },
        control2: PointF {
            x: last.x + rx,
            y: last.y + by,
        },
        end: PointF {
            x: last.x + rx,
            y: last.y + ry,
        },
    });
    last.x += rx;
    last.y += ry;
    // Right line.
    last.y += rect.height - 2.0 * ry;
    commands.push(PathCommand::LineTo(last));
    // Bottom-right arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x,
            y: last.y + by,
        },
        control2: PointF {
            x: last.x - bx,
            y: last.y + ry,
        },
        end: PointF {
            x: last.x - rx,
            y: last.y + ry,
        },
    });
    last.x -= rx;
    last.y += ry;
    // Bottom line.
    last.x -= rect.width - 2.0 * rx;
    commands.push(PathCommand::LineTo(last));
    // Bottom-left arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x - bx,
            y: last.y,
        },
        control2: PointF {
            x: last.x - rx,
            y: last.y - by,
        },
        end: PointF {
            x: last.x - rx,
            y: last.y - ry,
        },
    });
    last.x -= rx;
    last.y -= ry;
    // Left line.
    last.y -= rect.height - 2.0 * ry;
    commands.push(PathCommand::LineTo(last));
    // Top-left arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x,
            y: last.y - by,
        },
        control2: PointF {
            x: last.x + bx,
            y: last.y - ry,
        },
        end: PointF {
            x: last.x + rx,
            y: last.y - ry,
        },
    });
    commands.push(PathCommand::Close);

    PathData {
        commands,
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// A plain rectangle path (`CompositionGeometry.BuildRectangleGeometry`).
pub(crate) fn rectangle_path(rect: RectF) -> PathData {
    use uno_gfx::{GeometryFillRule, PathCommand, PointF};

    PathData {
        commands: vec![
            PathCommand::MoveTo(PointF {
                x: rect.x,
                y: rect.y,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x + rect.width,
                y: rect.y,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x + rect.width,
                y: rect.y + rect.height,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x,
                y: rect.y + rect.height,
            }),
            PathCommand::Close,
        ],
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// Reads a `Rect` dependency property as `RectF` in `f32` (D-01).
pub(crate) fn rect_property(element: &DependencyObject, property: u32) -> RectF {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Rect(rect)) => RectF {
            x: rect.x as f32,
            y: rect.y as f32,
            width: rect.width as f32,
            height: rect.height as f32,
        },
        _ => RectF::default(),
    }
}

/// Reads a `Point` dependency property as `PointF`.
pub(crate) fn point_property(element: &DependencyObject, property: u32) -> Point {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Point(point)) => point,
        _ => Point::default(),
    }
}

/// Class data of every geometry-family object: a weak self reference (to link children back),
/// the objects using this one (weak), the items of a collection type, and the parsed path of a
/// `PathGeometry` created from markup (WinUI `CPathGeometry` keeps the parsed path data).
pub(crate) struct GeometryNode {
    pub(crate) self_weak: Weak<DependencyObject>,
    parents: Vec<Weak<DependencyObject>>,
    pub(crate) items: Option<Rc<ObservableVector>>,
    pub(crate) markup: Option<uno_types::PathData>,
}

/// Allocates a geometry-family object with its [`GeometryNode`]; `collection` gives it items.
pub(crate) fn create_node(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    collection: bool,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(GeometryNode {
        self_weak: object.downgrade(),
        parents: Vec::new(),
        items: collection.then(|| Rc::new(ObservableVector::new())),
        markup: None,
    });
    object
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn parents_of(object: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    object
        .class_data::<GeometryNode, _>(|node| node.parents.iter().filter_map(Weak::upgrade).collect())
        .unwrap_or_default()
}

/// Records that `parent` uses `child` (once per parent). `child` must be a geometry node.
pub(crate) fn attach(child: &DependencyObject, parent: Weak<DependencyObject>) {
    let Some(ptr) = parent.upgrade().map(|p| address(&p)) else {
        return;
    };
    child.class_data_mut::<GeometryNode, _>(|node| {
        node.parents.retain(|weak| weak.upgrade().is_some());
        if !node
            .parents
            .iter()
            .any(|weak| weak.upgrade().is_some_and(|p| address(&p) == ptr))
        {
            node.parents.push(parent);
        }
    });
}

/// Records that `parent` no longer uses `child`.
pub(crate) fn detach(child: &DependencyObject, parent: &DependencyObject) {
    let ptr = address(parent);
    child.class_data_mut::<GeometryNode, _>(|node| {
        node.parents
            .retain(|weak| weak.upgrade().is_some_and(|p| address(&p) != ptr));
    });
}

/// Moves the parent links of an object-valued property from `old` to `new` (geometry nodes, and
/// transforms through their own owner list).
pub(crate) fn relink(parent: &DependencyObject, parent_weak: Weak<DependencyObject>, change: &PropertyChange) {
    if let Value::Object(old) = &change.old_value {
        if Transform::is_transform(old) {
            unregister_transform_owner(old, parent);
        } else {
            detach(old, parent);
        }
    }
    if let Value::Object(new) = &change.new_value {
        if Transform::is_transform(new) {
            register_transform_owner(new, parent_weak);
        } else {
            attach(new, parent_weak);
        }
    }
}

/// `RaiseGeometryChanged` / `NWSetGeometryDirty`: walks the users of `node` up to every `Shape`
/// and invalidates its measure (Uno `Path.OnDataGeometryChanged` -> `InvalidateMeasure`; the
/// shape re-records after the new arrange). No borrow is held while invalidating.
pub(crate) fn notify_geometry_changed(node: &DependencyObject) {
    let mut visited = vec![address(node)];
    let mut stack = parents_of(node);
    while let Some(current) = stack.pop() {
        let ptr = address(&current);
        if visited.contains(&ptr) {
            continue;
        }
        visited.push(ptr);
        if is_assignable_from(TypeIndex(TYPE_SHAPE), current.type_index()) {
            UIElement::invalidate_measure(&current);
            UIElement::invalidate_render(&current);
        } else if crate::ui_element::is_ui_element(&current) {
            // Scrollers also register their Clip here. A changed viewport needs
            // another frame even though no measure or arrange is due.
            crate::layout_manager::note_viewport_change(&current);
            uno_props::visual_sync::mark_self(&current);
        } else {
            stack.extend(parents_of(&current));
        }
    }
}

/// The one `on_property_changed` hook of every geometry-family class: object values are relinked
/// to this node, then the change is raised to the node's users.
pub(crate) fn node_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(weak) = object.class_data::<GeometryNode, _>(|node| node.self_weak.clone()) {
        relink(object, weak, change);
    }
    notify_geometry_changed(object);
}

/// Rejects NaN/infinite coordinates before they reach a Skia path (T-03-46).
pub(crate) fn node_validate_set(
    _object: &DependencyObject,
    _property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if value_is_finite(value) {
        Ok(())
    } else {
        Err(PropertyError::InvalidValue)
    }
}

fn value_is_finite(value: &Value) -> bool {
    match value {
        Value::F64(v) => v.is_finite(),
        Value::Struct(StructValue::Point(p)) => p.x.is_finite() && p.y.is_finite(),
        Value::Struct(StructValue::Size(s)) => s.width.is_finite() && s.height.is_finite(),
        Value::Struct(StructValue::Rect(r)) => {
            r.x.is_finite() && r.y.is_finite() && r.width.is_finite() && r.height.is_finite()
        }
        _ => true,
    }
}

/// Releases a collection's object items with it.
pub(crate) fn drain_node(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let items = object.class_data::<GeometryNode, _>(|node| node.items.clone()).flatten();
    if let Some(items) = items {
        for value in items.drain_items() {
            if let Value::Object(inner) = value {
                out.push(inner);
            }
        }
    }
}

/// Reads an object-valued property.
pub(crate) fn object_property(object: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match object.get_value(PropertyIndex(property)) {
        Value::Object(value) => Some(value),
        _ => None,
    }
}

/// Reads an `f64` property in `f32` (D-01).
pub(crate) fn f32_property(object: &DependencyObject, property: u32) -> f32 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// Reads a `Point` property as `PointF`.
pub(crate) fn point_f(object: &DependencyObject, property: u32) -> PointF {
    let point = point_property(object, property);
    PointF {
        x: point.x as f32,
        y: point.y as f32,
    }
}

/// The items of the geometry collections: `PointCollection` (points), `DoubleCollection`
/// (doubles), `PathFigureCollection`, `PathSegmentCollection` and `GeometryCollection` (objects).
/// One non-generic implementation over `Value`; the accepted item kind follows the collection's
/// type, and every mutation links object items back to the collection and raises the change to
/// the shapes using it.
pub struct GeometryCollections;

impl GeometryCollections {
    fn vector(collection: &DependencyObject) -> Option<Rc<ObservableVector>> {
        collection
            .class_data::<GeometryNode, _>(|node| node.items.clone())
            .flatten()
    }

    fn accepts(collection: &DependencyObject, value: &Value) -> bool {
        let type_index = collection.type_index().0;
        let object_of = |base: u32| matches!(value, Value::Object(o) if is_assignable_from(TypeIndex(base), o.type_index()));
        match type_index {
            TYPE_POINTCOLLECTION => {
                matches!(value, Value::Struct(StructValue::Point(_))) && value_is_finite(value)
            }
            TYPE_DOUBLECOLLECTION => matches!(value, Value::F64(v) if v.is_finite()),
            TYPE_PATHFIGURECOLLECTION => object_of(TYPE_PATHFIGURE),
            TYPE_PATHSEGMENTCOLLECTION => object_of(TYPE_PATHSEGMENT),
            TYPE_GEOMETRYCOLLECTION => object_of(TYPE_GEOMETRY),
            _ => false,
        }
    }

    fn after_change(collection: &DependencyObject, added: &[Value], removed: &[Value]) {
        let this = collection.class_data::<GeometryNode, _>(|node| node.self_weak.clone());
        for value in removed {
            if let Value::Object(item) = value {
                detach(item, collection);
            }
        }
        if let Some(this) = this {
            for value in added {
                if let Value::Object(item) = value {
                    attach(item, this.clone());
                }
            }
        }
        notify_geometry_changed(collection);
    }

    /// Number of items (0 for an object that is not a geometry collection).
    pub fn size(collection: &DependencyObject) -> u32 {
        Self::vector(collection).map_or(0, |vector| vector.size())
    }

    /// The item at `index`.
    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        Self::vector(collection)
            .ok_or(CollectionError::TypeMismatch)?
            .get_at(index)
    }

    /// Every item, in order.
    pub fn items(collection: &DependencyObject) -> Vec<Value> {
        let Some(vector) = Self::vector(collection) else {
            return Vec::new();
        };
        (0..vector.size()).filter_map(|index| vector.get_at(index).ok()).collect()
    }

    /// The items of a `PointCollection` as points.
    pub fn points(collection: &DependencyObject) -> Vec<Point> {
        Self::items(collection)
            .into_iter()
            .filter_map(|value| match value {
                Value::Struct(StructValue::Point(point)) => Some(point),
                _ => None,
            })
            .collect()
    }

    /// The items of an object collection.
    pub fn objects(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        Self::items(collection)
            .into_iter()
            .filter_map(|value| match value {
                Value::Object(object) => Some(object),
                _ => None,
            })
            .collect()
    }

    /// Appends an item and returns its index.
    pub fn append(collection: &DependencyObject, value: Value) -> Result<u32, CollectionError> {
        if !Self::accepts(collection, &value) {
            return Err(CollectionError::TypeMismatch);
        }
        let vector = Self::vector(collection).ok_or(CollectionError::TypeMismatch)?;
        let index = vector.append(value.clone());
        Self::after_change(collection, &[value], &[]);
        Ok(index)
    }

    /// Inserts an item at `index`.
    pub fn insert_at(collection: &DependencyObject, index: u32, value: Value) -> Result<(), CollectionError> {
        if !Self::accepts(collection, &value) {
            return Err(CollectionError::TypeMismatch);
        }
        let vector = Self::vector(collection).ok_or(CollectionError::TypeMismatch)?;
        vector.insert_at(index, value.clone())?;
        Self::after_change(collection, &[value], &[]);
        Ok(())
    }

    /// Replaces the item at `index`.
    pub fn set_at(collection: &DependencyObject, index: u32, value: Value) -> Result<(), CollectionError> {
        if !Self::accepts(collection, &value) {
            return Err(CollectionError::TypeMismatch);
        }
        let vector = Self::vector(collection).ok_or(CollectionError::TypeMismatch)?;
        let old = vector.get_at(index)?;
        vector.set_at(index, value.clone())?;
        Self::after_change(collection, &[value], &[old]);
        Ok(())
    }

    /// Removes the item at `index`.
    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        let vector = Self::vector(collection).ok_or(CollectionError::TypeMismatch)?;
        let old = vector.get_at(index)?;
        vector.remove_at(index)?;
        Self::after_change(collection, &[], &[old]);
        Ok(())
    }

    /// Removes every item.
    pub fn clear(collection: &DependencyObject) {
        let removed = Self::items(collection);
        if let Some(vector) = Self::vector(collection) {
            vector.clear();
        }
        Self::after_change(collection, &[], &removed);
    }
}

/// Tight bounds of `path` (`CBoundsGeometrySink`): every on-curve point, including the extrema
/// of quadratic/cubic Beziers and elliptical arcs, never the control points.
pub fn tight_bounds(path: &PathData) -> RectF {
    let mut min = PointF {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut max = PointF {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
    let mut include = |p: PointF| {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    };
    let mut last = PointF { x: 0.0, y: 0.0 };
    let mut start = last;
    for command in &path.commands {
        match *command {
            PathCommand::MoveTo(p) => {
                include(p);
                last = p;
                start = p;
            }
            PathCommand::LineTo(p) => {
                include(p);
                last = p;
            }
            PathCommand::QuadraticTo { control, end } => {
                // B(t) = (1-t)^2 p0 + 2t(1-t) c + t^2 p1; extremum at t = (p0 - c) / (p0 - 2c + p1).
                for axis in 0..2 {
                    let (p0, c, p1) = (coord(last, axis), coord(control, axis), coord(end, axis));
                    let denominator = p0 - 2.0 * c + p1;
                    if denominator != 0.0 {
                        let t = (p0 - c) / denominator;
                        if t > 0.0 && t < 1.0 {
                            let u = 1.0 - t;
                            include(quad_point(last, control, end, t, u));
                        }
                    }
                }
                include(end);
                last = end;
            }
            PathCommand::CubicTo {
                control1,
                control2,
                end,
            } => {
                for axis in 0..2 {
                    let (p0, c1, c2, p1) = (
                        coord(last, axis),
                        coord(control1, axis),
                        coord(control2, axis),
                        coord(end, axis),
                    );
                    // dB/dt = 3[(c1-p0)(1-t)^2 + 2(c2-c1)t(1-t) + (p1-c2)t^2] = a t^2 + b t + c.
                    let a = -p0 + 3.0 * c1 - 3.0 * c2 + p1;
                    let b = 2.0 * (p0 - 2.0 * c1 + c2);
                    let c = c1 - p0;
                    for t in quadratic_roots(a, b, c) {
                        if t > 0.0 && t < 1.0 {
                            include(cubic_point(last, control1, control2, end, t));
                        }
                    }
                }
                include(end);
                last = end;
            }
            PathCommand::ArcTo {
                radius,
                rotation_angle,
                is_large_arc,
                clockwise,
                end,
            } => {
                for p in arc_extrema(last, radius, rotation_angle, is_large_arc, clockwise, end) {
                    include(p);
                }
                include(end);
                last = end;
            }
            PathCommand::Close => last = start,
        }
    }
    if min.x > max.x || min.y > max.y {
        RectF::default()
    } else {
        RectF {
            x: min.x,
            y: min.y,
            width: max.x - min.x,
            height: max.y - min.y,
        }
    }
}

fn coord(p: PointF, axis: usize) -> f32 {
    if axis == 0 { p.x } else { p.y }
}

fn quad_point(p0: PointF, c: PointF, p1: PointF, t: f32, u: f32) -> PointF {
    PointF {
        x: u * u * p0.x + 2.0 * t * u * c.x + t * t * p1.x,
        y: u * u * p0.y + 2.0 * t * u * c.y + t * t * p1.y,
    }
}

fn cubic_point(p0: PointF, c1: PointF, c2: PointF, p1: PointF, t: f32) -> PointF {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    PointF {
        x: a * p0.x + b * c1.x + c * c2.x + d * p1.x,
        y: a * p0.y + b * c1.y + c * c2.y + d * p1.y,
    }
}

fn quadratic_roots(a: f32, b: f32, c: f32) -> Vec<f32> {
    if a.abs() < 1e-12 {
        return if b != 0.0 { vec![-c / b] } else { Vec::new() };
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return Vec::new();
    }
    let root = discriminant.sqrt();
    vec![(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
}

/// The axis extrema of an SVG/D2D endpoint-parameterized elliptical arc that lie on the swept
/// part (endpoint to center parameterization, SVG 1.1 F.6.5, with out-of-range radii scaled up
/// as F.6.6 and `CGeometryBuilder::ArcTo` do).
fn arc_extrema(
    from: PointF,
    radius: PointF,
    rotation_degrees: f32,
    large_arc: bool,
    clockwise: bool,
    to: PointF,
) -> Vec<PointF> {
    let (mut rx, mut ry) = (f64::from(radius.x.abs()), f64::from(radius.y.abs()));
    let (x1, y1, x2, y2) = (
        f64::from(from.x),
        f64::from(from.y),
        f64::from(to.x),
        f64::from(to.y),
    );
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        return Vec::new();
    }
    let phi = f64::from(rotation_degrees).to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let numerator = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coefficient = if denominator == 0.0 {
        0.0
    } else {
        (numerator / denominator).max(0.0).sqrt()
    };
    if large_arc == clockwise {
        coefficient = -coefficient;
    }
    let cxp = coefficient * rx * y1p / ry;
    let cyp = -coefficient * ry * x1p / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) / 2.0;
    let angle = |ux: f64, uy: f64| uy.atan2(ux);
    let theta1 = angle((x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut sweep = angle((-x1p - cxp) / rx, (-y1p - cyp) / ry) - theta1;
    // In y-down coordinates a clockwise sweep increases the angle.
    let tau = std::f64::consts::TAU;
    if clockwise && sweep < 0.0 {
        sweep += tau;
    } else if !clockwise && sweep > 0.0 {
        sweep -= tau;
    }
    let point_at = |theta: f64| PointF {
        x: (cx + rx * cos_phi * theta.cos() - ry * sin_phi * theta.sin()) as f32,
        y: (cy + rx * sin_phi * theta.cos() + ry * cos_phi * theta.sin()) as f32,
    };
    // x'(theta) = 0 and y'(theta) = 0 give two angles each (and their opposites).
    let theta_x = (-ry * sin_phi).atan2(rx * cos_phi);
    let theta_y = (ry * cos_phi).atan2(rx * sin_phi);
    let mut extrema = Vec::new();
    for base in [theta_x, theta_y] {
        for k in -2..=2 {
            let theta = base + f64::from(k) * std::f64::consts::PI;
            let t = (theta - theta1) / sweep;
            if t > 0.0 && t < 1.0 {
                extrema.push(point_at(theta));
            }
        }
    }
    extrema
}
