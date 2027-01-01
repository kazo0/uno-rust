//! `Microsoft.UI.Xaml.Shapes.Shape`: fill, stroke styles, stretch, and the shared measure/arrange
//! and painting of every shape (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/shape.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Shape.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Shape.layout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Shape.layout.crossruntime.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionSpriteShape.skia.cs
//! Implements: Microsoft.UI.Xaml.Shapes.Shape
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_ShapesMeasure_UITest.cs
//!
//! Layout follows Uno's Skia shape layout (the pixel and oracle reference), which mirrors WinUI's
//! rules: `MeasureRelativeShape`/`ArrangeRelativeShape` for Rectangle and Ellipse (the outline
//! inset by half the stroke, square for UniformToFill as `CRectangle::MeasureOverride`), and
//! `MeasureAbsoluteShape`/`ArrangeAbsoluteShape` + `GetStretchMetrics` for Line, Polyline,
//! Polygon and Path (stretch scales the geometry, never the stroke).
//!
//! Arrange stores what to draw (the outline, the stretch scale and the layout-rounded offset,
//! Uno `Shape.Render`); the record hook paints it as `CompositionSpriteShape.Paint` does: the fill
//! fills the outline (a solid colour draws the path, any other brush clips to it and fills its
//! bounds), then the stroke fills the outline's stroke geometry (`GetStrokeFillGeometry` with the
//! `StrokeStyle`: caps, join, miter limit, dashes in multiples of `StrokeThickness`). The stroke
//! is drawn `LayoutRound(StrokeThickness)` wide and only when `Stroke` is set
//! (`ActualStrokeThickness`; WinUI `CShape::GetStrokeThickness`). Fill and Stroke are brush
//! properties, so a brush change repaints the shape live (`brush_paint`).
//!
//! Automation: WinUI gives shapes no peer. Neither `Shape` (winui@14364e6c
//! src/dxaml/xcp/dxaml/lib/Shape_Partial.cpp, which has only `GetAlphaMask`) nor any subclass
//! overrides `OnCreateAutomationPeer`, so `UIElement::OnCreateAutomationPeerImpl` returns
//! `S_FALSE` (UIElement_Partial.cpp:1641-1644) and the `on_create_automation_peer` slot stays
//! empty; the peer walk descends past shapes. Shapes have no Fluent template either, so no
//! template contract applies.

use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_gfx::{
    ClipOp, DrawingFactory, DrawingSession, Geometry as GfxGeometry, PathCommand, PathData,
    PointF, StrokeCap, StrokeJoin, StrokeStyle,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SHAPE_FILL, PROP_SHAPE_STRETCH, PROP_SHAPE_STROKE,
    PROP_SHAPE_STROKEDASHARRAY, PROP_SHAPE_STROKEDASHCAP, PROP_SHAPE_STROKEDASHOFFSET,
    PROP_SHAPE_STROKEENDLINECAP, PROP_SHAPE_STROKELINEJOIN, PROP_SHAPE_STROKEMITERLIMIT,
    PROP_SHAPE_STROKESTARTLINECAP, PROP_SHAPE_STROKETHICKNESS, PROP_PATH_DATA,
    PROP_POLYGON_POINTS, PROP_POLYLINE_POINTS, TYPE_ELLIPSE, TYPE_RECTANGLE, TYPE_SHAPE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::{RectF, SizeF};

use crate::brush_paint::{Paint, property_paint};
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::ui_element::UIElement;

/// `Microsoft.UI.Xaml.Media.Stretch`.
pub(crate) const STRETCH_NONE: i64 = 0;
pub(crate) const STRETCH_FILL: i64 = 1;
pub(crate) const STRETCH_UNIFORM: i64 = 2;
pub(crate) const STRETCH_UNIFORM_TO_FILL: i64 = 3;

pub(crate) static SHAPE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SHAPE),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    default_value: Some(shape_default_value),
    on_property_changed: Some(shape_property_changed),
    record: Some(shape_record),
    hit_test_local: Some(shape_hit_test_local),
    ..ClassVTable::EMPTY
};

/// `CShape::HitTestLocalInternalImpl` (shape.cpp:1447-1513): the fill geometry is tested only
/// when `Fill` is set, then the stroke when `Stroke` is set and `StrokeThickness` is positive.
/// The geometry is the same stretched and offset outline `shape_record` paints.
fn shape_hit_test_local(element: &DependencyObject, point: PointF) -> bool {
    let Some(render) = element.class_data::<ShapeData, _>(|data| data.render.clone()).flatten()
    else {
        return false;
    };
    let has_fill = matches!(
        element.get_value(PropertyIndex(PROP_SHAPE_FILL)),
        Value::Object(_)
    );
    if has_fill
        && let Some(path) = fill_path_in_local(&render)
        && path.fill_contains(point, path.fill_rule)
    {
        return true;
    }
    let has_stroke = matches!(
        element.get_value(PropertyIndex(PROP_SHAPE_STROKE)),
        Value::Object(_)
    );
    let thickness = actual_stroke_thickness(element);
    if has_stroke
        && thickness > 0.0
        && let Some(path) = outline_path_in_local(&render)
        && path.stroke_contains(point, thickness)
    {
        return true;
    }
    false
}

/// Applies the render's stretch scale and layout-rounded offset to a path in shape-local space
/// (`shape_record`'s `scaled` plus `session.translate`).
fn local_path(mut path: PathData, render: &ShapeRender) -> PathData {
    if let Some((sx, sy)) = render.scale
        && (sx, sy) != (1.0, 1.0)
    {
        path = path.transform(&[sx, 0.0, 0.0, sy, 0.0, 0.0]);
    }
    if render.offset.x != 0.0 || render.offset.y != 0.0 {
        path = path.transform(&[1.0, 0.0, 0.0, 1.0, render.offset.x, render.offset.y]);
    }
    path
}

/// The outline the shape draws, as plain path data in shape-local coordinates.
fn outline_path_in_local(render: &ShapeRender) -> Option<PathData> {
    let path = match &render.outline {
        Outline::Path(path) => path.clone(),
        Outline::Ellipse {
            center,
            radius_x,
            radius_y,
        } => crate::ellipse_geometry::ellipse_cubics(*center, *radius_x, *radius_y, 1),
    };
    Some(local_path(path, render))
}

/// The fill-only path (`Path.Data`'s filled geometry) when it differs, else the outline.
fn fill_path_in_local(render: &ShapeRender) -> Option<PathData> {
    match &render.fill_outline {
        Some(path) => Some(local_path(path.clone(), render)),
        None => outline_path_in_local(render),
    }
}

/// The outline a shape draws, in shape coordinates before the stretch scale.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Outline {
    Path(PathData),
    /// `IPrimitiveGeometryBuilder.AddEllipse` (Uno `Ellipse.GetGeometry`).
    Ellipse { center: PointF, radius_x: f32, radius_y: f32 },
}

/// What arrange decided to draw (Uno `Shape.Render(path, scaleX, scaleY, originX, originY)`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShapeRender {
    pub(crate) outline: Outline,
    /// The fill-only outline (`Path.Data.GetTransformedFilledGeometry`), when it differs.
    pub(crate) fill_outline: Option<PathData>,
    /// The stretch scale baked into the geometry only (`SetGeometryTransform`).
    pub(crate) scale: Option<(f32, f32)>,
    /// `LayoutRound(renderOrigin)` (`CompositionShape.Offset`).
    pub(crate) offset: PointF,
}

/// Class data of every shape.
pub(crate) struct ShapeData {
    pub(crate) self_weak: Weak<DependencyObject>,
    pub(crate) render: Option<ShapeRender>,
    /// The drawn line width for `render`. Another display scale can change it alone.
    stroke: f32,
}

/// Allocates a shape with its [`ShapeData`].
pub(crate) fn create_shape(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(ShapeData {
        self_weak: object.downgrade(),
        render: None,
        stroke: 0.0,
    });
    object
}

/// Every concrete shape vtable names this hook (the property system consults only the object's
/// own class). `Shape.Stretch` defaults to `Fill` for Rectangle and Ellipse and `None` otherwise (Uno
/// `DependencyProperty.GetDefaultValue`, WinUI `CRectangle`/`CEllipse` constructors).
pub(crate) fn shape_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_SHAPE_STRETCH) {
        let type_index = object.type_index();
        let fill = is_assignable_from(TypeIndex(TYPE_RECTANGLE), type_index)
            || is_assignable_from(TypeIndex(TYPE_ELLIPSE), type_index);
        return Some(Value::Enum(if fill { STRETCH_FILL } else { STRETCH_NONE }));
    }
    SHAPE_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// Every stroke/fill property repaints the shape; the layout-affecting ones (Stretch, Stroke,
/// StrokeThickness and the subclass geometry properties) re-measure through their metadata.
fn shape_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SHAPE_VTABLE.base.and_then(|base| base.find_property_changed()) {
        base(object, change);
    }
    // `Path.Data`, `Polygon/Polyline.Points` and `StrokeDashArray` link back to the shape so
    // a change inside them re-lays out the shape (Uno `OnDataChanged` + `GeometryChanged`,
    // `PointCollection.RegisterChangedListener(InvalidateMeasure)`).
    if matches!(
        change.property.0,
        PROP_PATH_DATA | PROP_POLYGON_POINTS | PROP_POLYLINE_POINTS | PROP_SHAPE_STROKEDASHARRAY
    ) && let Some(weak) = object.class_data::<ShapeData, _>(|data| data.self_weak.clone())
    {
        crate::geometry::relink(object, weak, change);
    }
    if matches!(
        change.property.0,
        PROP_SHAPE_FILL
            | PROP_SHAPE_STROKE
            | PROP_SHAPE_STROKETHICKNESS
            | PROP_SHAPE_STROKEDASHARRAY
            | PROP_SHAPE_STROKEDASHCAP
            | PROP_SHAPE_STROKEDASHOFFSET
            | PROP_SHAPE_STROKEENDLINECAP
            | PROP_SHAPE_STROKESTARTLINECAP
            | PROP_SHAPE_STROKELINEJOIN
            | PROP_SHAPE_STROKEMITERLIMIT
            | PROP_SHAPE_STRETCH
    ) {
        UIElement::invalidate_render(object);
    }
}

pub(crate) fn f32_of(object: &DependencyObject, property: u32) -> f32 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

fn enum_of(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

pub(crate) fn stretch(shape: &DependencyObject) -> i64 {
    enum_of(shape, PROP_SHAPE_STRETCH)
}

fn has_stroke(shape: &DependencyObject) -> bool {
    matches!(shape.get_value(PropertyIndex(PROP_SHAPE_STROKE)), Value::Object(_))
}

/// The layout stroke thickness: `StrokeThickness` when `Stroke` is set, else 0 (Uno
/// `stroke is null ? DefaultStrokeThicknessWhenNoStrokeDefined : StrokeThickness`).
pub(crate) fn layout_stroke_thickness(shape: &DependencyObject) -> f32 {
    if has_stroke(shape) {
        f32_of(shape, PROP_SHAPE_STROKETHICKNESS)
    } else {
        0.0
    }
}

/// `ActualStrokeThickness`: the drawn width, `LayoutRound(StrokeThickness)` when `Stroke` is set.
fn actual_stroke_thickness(shape: &DependencyObject) -> f32 {
    if has_stroke(shape) {
        UIElement::layout_round(shape, f32_of(shape, PROP_SHAPE_STROKETHICKNESS))
    } else {
        0.0
    }
}

/// Stores what to draw and repaints the shape (Uno `Shape.Render`).
pub(crate) fn set_render(shape: &DependencyObject, render: Option<ShapeRender>) {
    let stroke = actual_stroke_thickness(shape);
    let changed = shape
        .class_data_mut::<ShapeData, _>(|data| {
            let changed = data.render != render || data.stroke != stroke;
            data.render = render;
            data.stroke = stroke;
            changed
        })
        .unwrap_or(false);
    if changed {
        UIElement::invalidate_render(shape);
    }
}

/// `Shape.MeasureRelativeShape` (Rectangle, Ellipse): `Width`/`Height` (or `MinWidth`/
/// `MinHeight` when unset); UniformToFill is square at the larger finite available side
/// (`CRectangle::MeasureOverride`, rectangle.cpp:250-288).
pub(crate) fn measure_relative(shape: &DependencyObject, available: SizeF) -> SizeF {
    let fe_width = match f32_of(shape, PROP_FRAMEWORKELEMENT_WIDTH) {
        w if w.is_nan() => f32_of(shape, PROP_FRAMEWORKELEMENT_MINWIDTH),
        w => w,
    };
    let fe_height = match f32_of(shape, PROP_FRAMEWORKELEMENT_HEIGHT) {
        h if h.is_nan() => f32_of(shape, PROP_FRAMEWORKELEMENT_MINHEIGHT),
        h => h,
    };
    if stretch(shape) == STRETCH_UNIFORM_TO_FILL {
        let mut width = available.width;
        let height = available.height;
        if width.is_infinite() && height.is_infinite() {
            return SizeF {
                width: fe_width,
                height: fe_height,
            };
        } else if width.is_infinite() || height.is_infinite() {
            width = width.min(height);
        } else {
            width = width.max(height);
        }
        return SizeF {
            width,
            height: width,
        };
    }
    SizeF {
        width: fe_width,
        height: fe_height,
    }
}

/// `Shape.ArrangeRelativeShape`: the rendering area inside `final_size`, inset by half the
/// stroke and made square for Uniform/UniformToFill (empty for `Stretch.None`).
pub(crate) fn arrange_relative(shape: &DependencyObject, final_size: SizeF) -> RectF {
    let stroke_thickness = layout_stroke_thickness(shape);
    let half = stroke_thickness / 2.0;
    let mut area = RectF {
        x: half,
        y: half,
        width: (final_size.width - stroke_thickness).max(0.0),
        height: (final_size.height - stroke_thickness).max(0.0),
    };
    if area.width == 0.0 || area.height == 0.0 {
        // Both sides are adjusted when either is zero.
        area = RectF {
            x: 0.0,
            y: 0.0,
            width: final_size.width,
            height: final_size.height,
        };
    }
    match stretch(shape) {
        STRETCH_NONE => {
            area.width = 0.0;
            area.height = 0.0;
        }
        STRETCH_UNIFORM => {
            if area.width > area.height {
                area.width = area.height;
            } else {
                area.height = area.width;
            }
        }
        STRETCH_UNIFORM_TO_FILL => {
            if area.width < area.height {
                area.width = area.height;
            } else {
                area.height = area.width;
            }
        }
        _ => {}
    }
    area
}

/// `Shape.MeasureAbsoluteShape` (Line, Polyline, Polygon, Path): the desired size from the
/// path's tight bounds, the stroke and `Stretch` (Shape.layout.cs:71-205). `None` path or
/// infinite bounds measure to 0x0. The stretch arithmetic runs in `f64` as Uno's does (the path
/// bounds are `f32`), so the results match the oracle to the bit; the element boundary stays
/// `f32` (D-01).
pub(crate) fn measure_absolute(shape: &DependencyObject, available: SizeF, path: Option<&PathData>) -> SizeF {
    let Some(path) = path else {
        return SizeF::default();
    };
    let stroke = f64::from(layout_stroke_thickness(shape));
    let bounds = crate::geometry::tight_bounds(path);
    let (left, top) = (f64::from(bounds.x), f64::from(bounds.y));
    let (path_width, path_height) = (f64::from(bounds.width), f64::from(bounds.height));
    let (right, bottom) = (left + path_width, top + path_height);
    if right.is_infinite() || bottom.is_infinite() {
        return SizeF::default();
    }
    let aspect = path_width / path_height;
    // "Workaround. This should be happening by FrameworkElement": the available size is at
    // least `GetMinMax().min`.
    let (min_width, _, min_height, _) = crate::framework_element::get_min_max(
        shape,
        crate::content_root::rasterization_scale_for(shape),
    );
    let available_width = f64::from(available.width).max(f64::from(min_width));
    let available_height = f64::from(available.height).max(f64::from(min_height));
    let inf = f64::INFINITY;
    let (width, height) = match stretch(shape) {
        STRETCH_FILL => (
            if available_width == inf { path_width + stroke } else { available_width.max(stroke) },
            if available_height == inf { path_height + stroke } else { available_height.max(stroke) },
        ),
        STRETCH_UNIFORM => {
            if available_width == inf && available_height == inf {
                (path_width + stroke, path_height + stroke)
            } else if available_width <= stroke || available_height <= stroke {
                (stroke, stroke)
            } else if path_width / (available_width - stroke) > path_height / (available_height - stroke) {
                (available_width, (available_width - stroke) / aspect + stroke)
            } else {
                ((available_height - stroke) * aspect + stroke, available_height)
            }
        }
        STRETCH_UNIFORM_TO_FILL => {
            if available_width == inf && available_height == inf {
                (path_width + stroke, path_height + stroke)
            } else if available_width <= stroke && available_height <= stroke {
                (stroke, stroke)
            } else {
                let without_width = (available_width - stroke).max(0.0);
                let without_height = (available_height - stroke).max(0.0);
                if available_height == inf
                    || (available_height == 0.0 && available_width != inf)
                    || (available_width != inf && path_width / without_width <= path_height / without_height)
                {
                    let height = without_width / aspect + stroke;
                    (available_width.max(stroke), height.max(stroke))
                } else {
                    let width = without_height * aspect + stroke;
                    (width.max(stroke), available_height.max(stroke))
                }
            }
        }
        // Stretch.None keeps the path origin and includes half the stroke (as WinUI does).
        _ => (right + stroke / 2.0, bottom + stroke / 2.0),
    };
    SizeF {
        width: width as f32,
        height: height as f32,
    }
}

/// `Shape.ArrangeAbsoluteShape` + `GetStretchMetrics` (Shape.layout.crossruntime.cs:22-165):
/// stores the path with its stretch scale and layout-rounded offset and returns the stretched
/// size (`f64` arithmetic as in Uno). `fill_path` is `Path.Data`'s fill-only path.
pub(crate) fn arrange_absolute(
    shape: &DependencyObject,
    final_size: SizeF,
    path: Option<PathData>,
    fill_path: Option<PathData>,
) -> SizeF {
    let Some(path) = path else {
        set_render(shape, None);
        return SizeF::default();
    };
    let stroke = f64::from(layout_stroke_thickness(shape));
    let bounds = crate::geometry::tight_bounds(&path);
    let (left, top) = (f64::from(bounds.x), f64::from(bounds.y));
    let (path_width, path_height) = (f64::from(bounds.width), f64::from(bounds.height));
    if (left + path_width).is_infinite() || (top + path_height).is_infinite() {
        return SizeF::default();
    }
    let mode = stretch(shape);
    let (scale, offset, size) = if mode == STRETCH_NONE {
        ((1.0, 1.0), (0.0, 0.0), final_size)
    } else {
        // `Rect.IsEmpty` is only `Rect.Empty`, never a path's bounds: even a zero-area path
        // takes this branch.
        let margin = stroke / 2.0;
        let mut x_scale = (f64::from(final_size.width) - stroke).max(0.0);
        let mut y_scale = (f64::from(final_size.height) - stroke).max(0.0);
        // `geometryBounds.Width > xScale * Double.Epsilon`: C#'s `Double.Epsilon` is the smallest
        // denormal, so this is a positive-width test.
        x_scale = if path_width > 0.0 { x_scale / path_width } else { 1.0 };
        y_scale = if path_height > 0.0 { y_scale / path_height } else { 1.0 };
        if mode == STRETCH_UNIFORM {
            let uniform = x_scale.min(y_scale);
            (x_scale, y_scale) = (uniform, uniform);
        } else if mode == STRETCH_UNIFORM_TO_FILL {
            let uniform = x_scale.max(y_scale);
            (x_scale, y_scale) = (uniform, uniform);
        }
        (
            (x_scale as f32, y_scale as f32),
            (margin - left * x_scale, margin - top * y_scale),
            SizeF {
                width: (path_width * x_scale + stroke) as f32,
                height: (path_height * y_scale + stroke) as f32,
            },
        )
    };
    let offset = PointF {
        x: UIElement::layout_round(shape, offset.0 as f32),
        y: UIElement::layout_round(shape, offset.1 as f32),
    };
    set_render(
        shape,
        Some(ShapeRender {
            outline: Outline::Path(path),
            fill_outline: fill_path,
            scale: Some(scale),
            offset,
        }),
    );
    size
}

/// Builds backend geometry for `outline` (the path builder for paths, the primitive builder for
/// an ellipse), or `None` when the backend cannot.
pub(crate) fn build_geometry(outline: &Outline, factory: &dyn DrawingFactory) -> Option<Arc<dyn GfxGeometry>> {
    match outline {
        Outline::Path(path) => build_path(path, factory),
        Outline::Ellipse {
            center,
            radius_x,
            radius_y,
        } => {
            let mut builder = factory.geometry_factory().create_primitive_geometry_builder().ok()?;
            builder.add_ellipse(*center, *radius_x, *radius_y);
            Some(builder.build())
        }
    }
}

/// Builds backend geometry from plain path data.
pub(crate) fn build_path(path: &PathData, factory: &dyn DrawingFactory) -> Option<Arc<dyn GfxGeometry>> {
    let mut builder = factory.geometry_factory().create_path_builder().ok()?;
    builder.set_fill_rule(path.fill_rule);
    for command in &path.commands {
        match *command {
            PathCommand::MoveTo(p) => builder.move_to(p),
            PathCommand::LineTo(p) => builder.line_to(p),
            PathCommand::CubicTo {
                control1,
                control2,
                end,
            } => builder.cubic_to(control1, control2, end),
            PathCommand::QuadraticTo { control, end } => builder.quadratic_to(control, end),
            PathCommand::ArcTo {
                radius,
                rotation_angle,
                is_large_arc,
                clockwise,
                end,
            } => builder.arc_to(radius, rotation_angle, is_large_arc, clockwise, end),
            PathCommand::Close => builder.close(),
        }
    }
    Some(builder.build())
}

/// `PenLineCap` -> `StrokeCap` (Flat, Square, Round, Triangle).
fn stroke_cap(value: i64) -> StrokeCap {
    match value {
        1 => StrokeCap::Square,
        2 => StrokeCap::Round,
        3 => StrokeCap::Triangle,
        _ => StrokeCap::Butt,
    }
}

/// `PenLineJoin` -> `StrokeJoin` (Miter, Bevel, Round).
fn stroke_join(value: i64) -> StrokeJoin {
    match value {
        1 => StrokeJoin::Bevel,
        2 => StrokeJoin::Round,
        _ => StrokeJoin::Miter,
    }
}

/// The dash intervals in absolute units: `StrokeDashArray` items times the declared
/// `StrokeThickness` (Uno `UpdateStrokeDashArray`). An empty, negative or all-zero array strokes
/// solid (T-03-47: D2D rejects such patterns and Skia would loop on them).
fn dash_array(shape: &DependencyObject) -> Vec<f32> {
    let Value::Object(collection) = shape.get_value(PropertyIndex(PROP_SHAPE_STROKEDASHARRAY)) else {
        return Vec::new();
    };
    let thickness = f64::from(f32_of(shape, PROP_SHAPE_STROKETHICKNESS));
    let values = crate::shapes::shape::dash_values(&collection);
    if values.iter().any(|v| *v < 0.0) || values.iter().all(|v| *v == 0.0) {
        return Vec::new();
    }
    values.iter().map(|v| (v * thickness) as f32).collect()
}

/// The dash values of a `DoubleCollection`.
pub(crate) fn dash_values(collection: &DependencyObject) -> Vec<f64> {
    crate::double_collection::DoubleCollection::values(collection)
}

/// The `StrokeStyle` the stroke is built with (Uno `CompositionSpriteShape.GetStrokeStyle`).
fn stroke_style(shape: &DependencyObject, thickness: f32) -> StrokeStyle {
    StrokeStyle {
        thickness,
        start_cap: stroke_cap(enum_of(shape, PROP_SHAPE_STROKESTARTLINECAP)),
        end_cap: stroke_cap(enum_of(shape, PROP_SHAPE_STROKEENDLINECAP)),
        dash_cap: stroke_cap(enum_of(shape, PROP_SHAPE_STROKEDASHCAP)),
        line_join: stroke_join(enum_of(shape, PROP_SHAPE_STROKELINEJOIN)),
        miter_limit: f32_of(shape, PROP_SHAPE_STROKEMITERLIMIT),
        dash_array: dash_array(shape),
        dash_offset: f32_of(shape, PROP_SHAPE_STROKEDASHOFFSET) * f32_of(shape, PROP_SHAPE_STROKETHICKNESS),
        trim_start: 0.0,
        trim_end: 0.0,
    }
}

/// Fills `geometry` with `paint`: a solid colour draws the path, any other paint clips to it and
/// fills its bounds (`CompositionSpriteShape.Paint`).
fn fill_geometry(
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
    geometry: &dyn GfxGeometry,
    paint: &Paint,
) {
    match paint {
        Paint::Color(color) => session.draw_path(geometry, *color),
        Paint::Shader(_) | Paint::Image(_) | Paint::Composition(_) => {
            session.save();
            session.clip_path(geometry, ClipOp::Intersect);
            crate::brush_paint::fill_bounds(session, factory, &geometry.bounds(), paint);
            session.restore();
        }
    }
}

fn scaled(geometry: Arc<dyn GfxGeometry>, scale: Option<(f32, f32)>) -> Arc<dyn GfxGeometry> {
    match scale {
        Some((x, y)) if (x, y) != (1.0, 1.0) => geometry.transform(&[x, 0.0, 0.0, y, 0.0, 0.0]),
        _ => geometry,
    }
}

/// The shape's record hook (`CompositionShape.Render` + `CompositionSpriteShape.Paint`).
fn shape_record(element: &DependencyObject, session: &mut dyn DrawingSession, factory: &dyn DrawingFactory) {
    let Some(render) = element.class_data::<ShapeData, _>(|data| data.render.clone()).flatten() else {
        return;
    };
    let Some(geometry) = build_geometry(&render.outline, factory) else {
        return;
    };
    let geometry = scaled(geometry, render.scale);
    let fill = match &render.fill_outline {
        Some(path) => build_path(path, factory).map(|g| scaled(g, render.scale)),
        None => Some(geometry.clone()),
    };

    session.save();
    session.translate(render.offset.x, render.offset.y);
    if let Some(fill) = &fill
        && let Some(paint) = property_paint(element, PROP_SHAPE_FILL, fill.bounds(), factory)
    {
        fill_geometry(session, factory, fill.as_ref(), &paint);
    }
    let thickness = actual_stroke_thickness(element);
    if thickness > 0.0 {
        let stroke = geometry.get_stroke_fill_geometry(&stroke_style(element, thickness));
        if let Some(paint) = property_paint(element, PROP_SHAPE_STROKE, stroke.bounds(), factory) {
            fill_geometry(session, factory, stroke.as_ref(), &paint);
        }
    }
    session.restore();
}

/// Entry points for `Microsoft.UI.Xaml.Shapes.Shape`.
pub struct Shape;

impl Shape {
    /// The class vtable, for base chaining (Shape is abstract; activation refuses it).
    pub const fn class_vtable() -> &'static ClassVTable {
        &SHAPE_VTABLE
    }

    /// Whether `object` is a `Shape` or a subclass.
    pub fn is_shape(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_SHAPE), object.type_index())
    }
}
