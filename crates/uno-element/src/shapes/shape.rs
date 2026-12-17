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

use std::sync::Arc;

use uno_base::Strong;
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
    PROP_SHAPE_STROKESTARTLINECAP, PROP_SHAPE_STROKETHICKNESS, TYPE_ELLIPSE, TYPE_RECTANGLE,
    TYPE_SHAPE,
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
    ..ClassVTable::EMPTY
};

/// The outline a shape draws, in shape coordinates before the stretch scale.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Outline {
    Path(PathData),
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
    pub(crate) render: Option<ShapeRender>,
}

/// Allocates a shape with its [`ShapeData`].
pub(crate) fn create_shape(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(ShapeData {
        render: None,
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
    let changed = shape
        .class_data_mut::<ShapeData, _>(|data| {
            let changed = data.render != render;
            data.render = render;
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

/// Builds backend geometry for `outline` (the path builder for paths, the primitive builder for
/// an ellipse), or `None` when the backend cannot.
pub(crate) fn build_geometry(outline: &Outline, factory: &dyn DrawingFactory) -> Option<Arc<dyn GfxGeometry>> {
    match outline {
        Outline::Path(path) => build_path(path, factory),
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

/// The dash values of a `DoubleCollection` (empty until plan 03-21 task 2 lands the collection).
pub(crate) fn dash_values(_collection: &DependencyObject) -> Vec<f64> {
    Vec::new()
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
fn fill_geometry(session: &mut dyn DrawingSession, geometry: &dyn GfxGeometry, paint: &Paint) {
    match paint {
        Paint::Color(color) => session.draw_path(geometry, *color),
        Paint::Shader(shader) => {
            session.save();
            session.clip_path(geometry, ClipOp::Intersect);
            session.draw_rect_shader(&geometry.bounds(), shader.as_ref());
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
        fill_geometry(session, fill.as_ref(), &paint);
    }
    let thickness = actual_stroke_thickness(element);
    if thickness > 0.0 {
        let stroke = geometry.get_stroke_fill_geometry(&stroke_style(element, thickness));
        if let Some(paint) = property_paint(element, PROP_SHAPE_STROKE, stroke.bounds(), factory) {
            fill_geometry(session, stroke.as_ref(), &paint);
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
