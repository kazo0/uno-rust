//! Composition shapes and geometries: `CompositionShape`, `CompositionSpriteShape`,
//! `CompositionGeometry` and the path/rectangle/ellipse/rounded-rectangle geometry types, plus
//! their geometry building and painting.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionShape.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionShape.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionSpriteShape.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionSpriteShape.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGeometry.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGeometry.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionPathGeometry.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionPathGeometry.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionRectangleGeometry.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionEllipseGeometry.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionRoundedRectangleGeometry.cs
//! Implements: Microsoft.UI.Composition.CompositionShape, Microsoft.UI.Composition.CompositionSpriteShape, Microsoft.UI.Composition.CompositionGeometry, Microsoft.UI.Composition.CompositionPathGeometry, Microsoft.UI.Composition.CompositionRectangleGeometry, Microsoft.UI.Composition.CompositionEllipseGeometry, Microsoft.UI.Composition.CompositionRoundedRectangleGeometry

use std::ops::Deref;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{
    ClipOp, DrawingFactory, DrawingSession, Geometry, GeometryCombineMode, GeometryFillRule,
    PathCommand, PathData, PointF, RectF, StrokeCap, StrokeJoin, StrokeStyle, IDENTITY_3X2,
};

use crate::composition_brush::{
    brush_can_paint, color_brush_color, CompositionBrush,
};
use crate::composition_gradient_brush::build_gradient_shader;
use crate::composition_object::{
    CompositionError, CompositionKind, CompositionObject, KindData,
};
use crate::visual::{
    mat3x2_mul, mat3x2_rotation_about, mat3x2_scale_about, mat3x2_translation, mat4x4_from_3x2,
    transform_rect,
};

/// `CompositionStrokeCap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompositionStrokeCap {
    #[default]
    Flat,
    Square,
    Round,
    Triangle,
}

/// `CompositionStrokeLineJoin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompositionStrokeLineJoin {
    #[default]
    Miter,
    Bevel,
    Round,
    MiterOrBevel,
}

fn to_stroke_cap(cap: CompositionStrokeCap) -> StrokeCap {
    match cap {
        CompositionStrokeCap::Square => StrokeCap::Square,
        CompositionStrokeCap::Round => StrokeCap::Round,
        CompositionStrokeCap::Triangle => StrokeCap::Triangle,
        CompositionStrokeCap::Flat => StrokeCap::Butt,
    }
}

fn to_stroke_join(join: CompositionStrokeLineJoin) -> StrokeJoin {
    match join {
        CompositionStrokeLineJoin::Bevel => StrokeJoin::Bevel,
        CompositionStrokeLineJoin::Round => StrokeJoin::Round,
        CompositionStrokeLineJoin::MiterOrBevel => StrokeJoin::MiterOrBevel,
        CompositionStrokeLineJoin::Miter => StrokeJoin::Miter,
    }
}

/// The geometry-specific part of a `CompositionGeometry`.
#[derive(Clone)]
pub(crate) enum GeometryKindData {
    Path(Option<PathData>),
    Rectangle {
        offset: [f32; 2],
        size: [f32; 2],
    },
    Ellipse {
        center: [f32; 2],
        radius: [f32; 2],
    },
    RoundedRectangle {
        offset: [f32; 2],
        size: [f32; 2],
        corner_radius: [f32; 2],
    },
}

#[derive(Clone)]
pub(crate) struct GeometryData {
    pub(crate) kind: GeometryKindData,
    pub(crate) trim_start: f32,
    pub(crate) trim_offset: f32,
    pub(crate) trim_end: f32,
}

impl GeometryData {
    fn new(kind: GeometryKindData) -> Self {
        Self {
            kind,
            trim_start: 0.0,
            trim_offset: 0.0,
            trim_end: 1.0,
        }
    }

    /// The outline as plain path data, ignoring trim (Uno's `BuildGeometry` outline).
    pub(crate) fn to_path_data(&self) -> Option<PathData> {
        match &self.kind {
            GeometryKindData::Path(path) => path.clone(),
            GeometryKindData::Rectangle { offset, size } => Some(rectangle_path(*offset, *size)),
            GeometryKindData::Ellipse { center, radius } => Some(ellipse_path(*center, *radius)),
            GeometryKindData::RoundedRectangle {
                offset,
                size,
                corner_radius,
            } => Some(rounded_rectangle_path(*offset, *size, *corner_radius)),
        }
    }
}

const CIRCLE_BEZIER_KAPPA: f32 = 0.552_284_8;

fn rectangle_path(offset: [f32; 2], size: [f32; 2]) -> PathData {
    PathData {
        commands: vec![
            PathCommand::MoveTo(PointF {
                x: offset[0],
                y: offset[1],
            }),
            PathCommand::LineTo(PointF {
                x: offset[0] + size[0],
                y: offset[1],
            }),
            PathCommand::LineTo(PointF {
                x: offset[0] + size[0],
                y: offset[1] + size[1],
            }),
            PathCommand::LineTo(PointF {
                x: offset[0],
                y: offset[1] + size[1],
            }),
            PathCommand::Close,
        ],
        fill_rule: GeometryFillRule::NonZero,
    }
}

pub(crate) fn rounded_rectangle_path(
    offset: [f32; 2],
    size: [f32; 2],
    corner_radius: [f32; 2],
) -> PathData {
    let radius_x = corner_radius[0].abs().min(size[0] * 0.5);
    let radius_y = corner_radius[1].abs().min(size[1] * 0.5);
    let bezier_x = (1.0 - CIRCLE_BEZIER_KAPPA) * radius_x;
    let bezier_y = (1.0 - CIRCLE_BEZIER_KAPPA) * radius_y;

    let mut commands = Vec::new();
    let mut last = [offset[0] + radius_x, offset[1]];
    commands.push(PathCommand::MoveTo(PointF {
        x: last[0],
        y: last[1],
    }));

    let line = |from: [f32; 2], dx: f32, dy: f32| -> (PathCommand, [f32; 2]) {
        (
            PathCommand::LineTo(PointF {
                x: from[0] + dx,
                y: from[1] + dy,
            }),
            [from[0] + dx, from[1] + dy],
        )
    };

    // Top line
    let (cmd, next) = line(last, size[0] - 2.0 * radius_x, 0.0);
    commands.push(cmd);
    last = next;
    // Top-right arc
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last[0] + radius_x - bezier_x,
            y: last[1],
        },
        control2: PointF {
            x: last[0] + radius_x,
            y: last[1] + bezier_y,
        },
        end: PointF {
            x: last[0] + radius_x,
            y: last[1] + radius_y,
        },
    });
    last = [last[0] + radius_x, last[1] + radius_y];

    // Right line
    let (cmd, next) = line(last, 0.0, size[1] - 2.0 * radius_y);
    commands.push(cmd);
    last = next;
    // Bottom-right arc
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last[0],
            y: last[1] + bezier_y,
        },
        control2: PointF {
            x: last[0] - bezier_x,
            y: last[1] + radius_y,
        },
        end: PointF {
            x: last[0] - radius_x,
            y: last[1] + radius_y,
        },
    });
    last = [last[0] - radius_x, last[1] + radius_y];

    // Bottom line
    let (cmd, next) = line(last, -(size[0] - 2.0 * radius_x), 0.0);
    commands.push(cmd);
    last = next;
    // Bottom-left arc
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last[0] - radius_x + bezier_x,
            y: last[1],
        },
        control2: PointF {
            x: last[0] - radius_x,
            y: last[1] - bezier_y,
        },
        end: PointF {
            x: last[0] - radius_x,
            y: last[1] - radius_y,
        },
    });
    last = [last[0] - radius_x, last[1] - radius_y];

    // Left line
    let (cmd, _next) = line(last, 0.0, -(size[1] - 2.0 * radius_y));
    commands.push(cmd);
    // Top-left arc closes the contour back to the start point.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: offset[0],
            y: offset[1] + bezier_y,
        },
        control2: PointF {
            x: offset[0] + bezier_x,
            y: offset[1],
        },
        end: PointF {
            x: offset[0] + radius_x,
            y: offset[1],
        },
    });
    commands.push(PathCommand::Close);

    PathData {
        commands,
        fill_rule: GeometryFillRule::NonZero,
    }
}

fn ellipse_path(center: [f32; 2], radius: [f32; 2]) -> PathData {
    let kx = CIRCLE_BEZIER_KAPPA * radius[0];
    let ky = CIRCLE_BEZIER_KAPPA * radius[1];
    let anchors = [
        PointF {
            x: center[0],
            y: center[1] - radius[1],
        },
        PointF {
            x: center[0] + radius[0],
            y: center[1],
        },
        PointF {
            x: center[0],
            y: center[1] + radius[1],
        },
        PointF {
            x: center[0] - radius[0],
            y: center[1],
        },
    ];
    let tangents = [
        PointF { x: kx, y: 0.0 },
        PointF { x: 0.0, y: ky },
        PointF { x: -kx, y: 0.0 },
        PointF { x: 0.0, y: -ky },
    ];
    let mut commands = vec![PathCommand::MoveTo(anchors[0])];
    for i in 0..4 {
        let from = i;
        let to = (i + 1) % 4;
        commands.push(PathCommand::CubicTo {
            control1: PointF {
                x: anchors[from].x + tangents[from].x,
                y: anchors[from].y + tangents[from].y,
            },
            control2: PointF {
                x: anchors[to].x - tangents[to].x,
                y: anchors[to].y - tangents[to].y,
            },
            end: anchors[to],
        });
    }
    commands.push(PathCommand::Close);
    PathData {
        commands,
        fill_rule: GeometryFillRule::NonZero,
    }
}

pub(crate) fn read_geometry_data(object: &Strong<CompositionObject>) -> Option<GeometryData> {
    let data = object.data.borrow();
    match &*data {
        KindData::Geometry(geometry) => Some(geometry.clone()),
        _ => None,
    }
}

/// Builds backend geometry for `data` through the factory's geometry factory.
pub(crate) fn build_geometry(
    data: &GeometryData,
    factory: &dyn DrawingFactory,
) -> Option<Arc<dyn Geometry>> {
    let geometry_factory = factory.geometry_factory();
    match &data.kind {
        GeometryKindData::Path(path) => {
            let path = path.as_ref()?;
            let mut builder = geometry_factory.create_path_builder().ok()?;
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
        GeometryKindData::Rectangle { offset, size } => {
            let mut builder = geometry_factory.create_primitive_geometry_builder().ok()?;
            builder.add_rectangle(RectF {
                x: offset[0],
                y: offset[1],
                width: size[0].max(0.0),
                height: size[1].max(0.0),
            });
            Some(builder.build())
        }
        GeometryKindData::Ellipse { center, radius } => {
            let mut builder = geometry_factory.create_primitive_geometry_builder().ok()?;
            builder.add_ellipse(
                PointF {
                    x: center[0],
                    y: center[1],
                },
                radius[0].max(0.0),
                radius[1].max(0.0),
            );
            Some(builder.build())
        }
        GeometryKindData::RoundedRectangle {
            offset,
            size,
            corner_radius,
        } => {
            let width = size[0].max(0.0);
            let height = size[1].max(0.0);
            let radius = PointF {
                x: corner_radius[0].abs().min(width * 0.5),
                y: corner_radius[1].abs().min(height * 0.5),
            };
            let mut builder = geometry_factory.create_primitive_geometry_builder().ok()?;
            builder.add_rounded_rectangle_corners(
                RectF {
                    x: offset[0],
                    y: offset[1],
                    width,
                    height,
                },
                radius,
                radius,
                radius,
                radius,
            );
            Some(builder.build())
        }
    }
}

/// The bounds of a geometry object, or `None` when it is missing or empty.
pub(crate) fn geometry_bounds(
    geometry_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
) -> Option<RectF> {
    let data = read_geometry_data(geometry_object)?;
    let geometry = build_geometry(&data, factory)?;
    if geometry.is_empty() {
        return None;
    }
    let bounds = geometry.bounds();
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        None
    } else {
        Some(bounds)
    }
}

/// The state of a `CompositionSpriteShape`.
pub(crate) struct SpriteShapeData {
    pub(crate) transform_matrix: [f32; 6],
    pub(crate) scale: [f32; 2],
    pub(crate) rotation_angle: f32,
    pub(crate) offset: [f32; 2],
    pub(crate) center_point: [f32; 2],
    pub(crate) geometry: Option<Strong<CompositionObject>>,
    pub(crate) fill_brush: Option<Strong<CompositionObject>>,
    pub(crate) stroke_brush: Option<Strong<CompositionObject>>,
    pub(crate) stroke_thickness: f32,
    pub(crate) stroke_start_cap: CompositionStrokeCap,
    pub(crate) stroke_end_cap: CompositionStrokeCap,
    pub(crate) stroke_dash_cap: CompositionStrokeCap,
    pub(crate) stroke_line_join: CompositionStrokeLineJoin,
    pub(crate) stroke_miter_limit: f32,
    pub(crate) stroke_dash_offset: f32,
    pub(crate) stroke_dash_array: Vec<f32>,
}

impl SpriteShapeData {
    fn new() -> Self {
        Self {
            transform_matrix: IDENTITY_3X2,
            scale: [1.0, 1.0],
            rotation_angle: 0.0,
            offset: [0.0, 0.0],
            center_point: [0.0, 0.0],
            geometry: None,
            fill_brush: None,
            stroke_brush: None,
            // WinUI's default: a sprite shape with a stroke brush and no explicit thickness
            // draws a 1px stroke (Uno CompositionSpriteShape.cs:14).
            stroke_thickness: 1.0,
            stroke_start_cap: CompositionStrokeCap::Flat,
            stroke_end_cap: CompositionStrokeCap::Flat,
            stroke_dash_cap: CompositionStrokeCap::Flat,
            stroke_line_join: CompositionStrokeLineJoin::Miter,
            stroke_miter_limit: 1.0,
            stroke_dash_offset: 0.0,
            stroke_dash_array: Vec::new(),
        }
    }

    pub(crate) fn drain_owned(&mut self, out: &mut Vec<Strong<CompositionObject>>) {
        if let Some(geometry) = self.geometry.take() {
            out.push(geometry);
        }
        if let Some(brush) = self.fill_brush.take() {
            out.push(brush);
        }
        if let Some(brush) = self.stroke_brush.take() {
            out.push(brush);
        }
    }

    /// Uno's `CombinedTransformMatrix`: scale about center, then rotate about center, then
    /// `TransformMatrix` (applied last so scale/rotation act in the shape's own space).
    fn combined_transform_matrix(&self) -> [f32; 6] {
        let mut transform = IDENTITY_3X2;
        if self.scale != [1.0, 1.0] {
            transform = mat3x2_mul(
                &transform,
                &mat3x2_scale_about(self.scale, self.center_point),
            );
        }
        if self.rotation_angle != 0.0 {
            transform = mat3x2_mul(
                &transform,
                &mat3x2_rotation_about(self.rotation_angle, self.center_point),
            );
        }
        mat3x2_mul(&transform, &self.transform_matrix)
    }

    /// `CompositionSpriteShape.GetRenderTransform`: combined transform followed by the offset
    /// (matching `CompositionShape.Render`'s Translate then Concat).
    fn render_transform(&self) -> [f32; 6] {
        mat3x2_mul(
            &self.combined_transform_matrix(),
            &mat3x2_translation(self.offset[0], self.offset[1]),
        )
    }
}

/// `CompositionShape`: the shared base of composition shapes.
#[derive(Clone)]
pub struct CompositionShape {
    pub(crate) object: Strong<CompositionObject>,
}

impl CompositionShape {
    /// Wraps an existing composition object when it is a composition shape.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionSpriteShape).then(|| Self {
            object: object.clone(),
        })
    }

    /// The underlying composition object (the C ABI handle table owns one strong reference).
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
    }

    pub(crate) fn with_shape<R>(&self, f: impl FnOnce(&SpriteShapeData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::SpriteShape(shape) => f(shape),
            _ => unreachable!("a CompositionShape wrapper holds a shape object"),
        }
    }

    fn with_shape_mut<R>(&self, f: impl FnOnce(&mut SpriteShapeData) -> R) -> R {
        let mut data = self.object.data.borrow_mut();
        match &mut *data {
            KindData::SpriteShape(shape) => f(shape),
            _ => unreachable!("a CompositionShape wrapper holds a shape object"),
        }
    }

    fn changed(&self) {
        self.object.notify_dependents();
    }

    pub fn as_object(&self) -> &CompositionObject {
        &self.object
    }

    pub fn transform_matrix(&self) -> [f32; 6] {
        self.with_shape(|s| s.transform_matrix)
    }

    pub fn set_transform_matrix(&self, matrix: &[f32; 6]) {
        let changed = self.with_shape_mut(|s| {
            if s.transform_matrix != *matrix {
                s.transform_matrix = *matrix;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn scale(&self) -> [f32; 2] {
        self.with_shape(|s| s.scale)
    }

    pub fn set_scale(&self, x: f32, y: f32) {
        let changed = self.with_shape_mut(|s| {
            if s.scale != [x, y] {
                s.scale = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn rotation_angle(&self) -> f32 {
        self.with_shape(|s| s.rotation_angle)
    }

    pub fn set_rotation_angle(&self, radians: f32) {
        let changed = self.with_shape_mut(|s| {
            if s.rotation_angle != radians {
                s.rotation_angle = radians;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn set_rotation_angle_in_degrees(&self, degrees: f32) {
        self.set_rotation_angle(degrees.to_radians());
    }

    pub fn offset(&self) -> [f32; 2] {
        self.with_shape(|s| s.offset)
    }

    pub fn set_offset(&self, x: f32, y: f32) {
        let changed = self.with_shape_mut(|s| {
            if s.offset != [x, y] {
                s.offset = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn center_point(&self) -> [f32; 2] {
        self.with_shape(|s| s.center_point)
    }

    pub fn set_center_point(&self, x: f32, y: f32) {
        let changed = self.with_shape_mut(|s| {
            if s.center_point != [x, y] {
                s.center_point = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn combined_transform_matrix(&self) -> [f32; 6] {
        self.with_shape(|s| s.combined_transform_matrix())
    }
}

impl Deref for CompositionShape {
    type Target = CompositionObject;

    fn deref(&self) -> &CompositionObject {
        &self.object
    }
}

/// `CompositionSpriteShape`: a shape with geometry, fill brush and stroke properties.
#[derive(Clone)]
pub struct CompositionSpriteShape {
    pub(crate) shape: CompositionShape,
}

impl CompositionSpriteShape {
    pub(crate) fn new() -> Self {
        Self {
            shape: CompositionShape {
                object: CompositionObject::new(
                    CompositionKind::CompositionSpriteShape,
                    KindData::SpriteShape(SpriteShapeData::new()),
                ),
            },
        }
    }

    pub fn as_shape(&self) -> CompositionShape {
        self.shape.clone()
    }

    /// Wraps an existing composition object when it is a `CompositionSpriteShape`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionSpriteShape).then(|| Self {
            shape: CompositionShape {
                object: object.clone(),
            },
        })
    }

    pub fn geometry(&self) -> Option<CompositionGeometry> {
        self.shape.with_shape(|s| {
            s.geometry
                .as_ref()
                .map(|object| CompositionGeometry::from_object(object.clone()))
        })
    }

    pub fn set_geometry(&self, geometry: Option<&CompositionGeometry>) {
        let new_object = geometry.map(|g| g.object.clone());
        let (changed, old) = self.shape.with_shape_mut(|s| {
            let same = match (&s.geometry, &new_object) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            };
            if same {
                return (false, None);
            }
            let old = std::mem::replace(&mut s.geometry, new_object.clone());
            (true, Some(old))
        });
        CompositionObject::release_dependent(old.flatten(), None, &self.shape.object);
        if changed {
            if let Some(geometry) = geometry {
                geometry.object.add_dependent(&self.shape.object);
            }
            self.shape.changed();
        }
    }

    pub fn fill_brush(&self) -> Option<CompositionBrush> {
        self.shape.with_shape(|s| {
            s.fill_brush
                .as_ref()
                .map(|object| CompositionBrush::from_object(object.clone()))
        })
    }

    pub fn set_fill_brush(&self, brush: Option<&CompositionBrush>) {
        let new_object = brush.map(|b| b.object.clone());
        let (changed, old) = self.shape.with_shape_mut(|s| {
            let same = match (&s.fill_brush, &new_object) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            };
            if same {
                return (false, None);
            }
            let old = std::mem::replace(&mut s.fill_brush, new_object.clone());
            (true, Some(old))
        });
        CompositionObject::release_dependent(old.flatten(), self.stroke_brush().map(|b| b.object), &self.shape.object);
        if changed {
            if let Some(brush) = brush {
                brush.object.add_dependent(&self.shape.object);
            }
            self.shape.changed();
        }
    }

    pub fn stroke_brush(&self) -> Option<CompositionBrush> {
        self.shape.with_shape(|s| {
            s.stroke_brush
                .as_ref()
                .map(|object| CompositionBrush::from_object(object.clone()))
        })
    }

    pub fn set_stroke_brush(&self, brush: Option<&CompositionBrush>) {
        let new_object = brush.map(|b| b.object.clone());
        let (changed, old) = self.shape.with_shape_mut(|s| {
            let same = match (&s.stroke_brush, &new_object) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            };
            if same {
                return (false, None);
            }
            let old = std::mem::replace(&mut s.stroke_brush, new_object.clone());
            (true, Some(old))
        });
        CompositionObject::release_dependent(old.flatten(), self.fill_brush().map(|b| b.object), &self.shape.object);
        if changed {
            if let Some(brush) = brush {
                brush.object.add_dependent(&self.shape.object);
            }
            self.shape.changed();
        }
    }

    pub fn stroke_thickness(&self) -> f32 {
        self.shape.with_shape(|s| s.stroke_thickness)
    }

    pub fn set_stroke_thickness(&self, thickness: f32) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_thickness != thickness {
                s.stroke_thickness = thickness;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_start_cap(&self) -> CompositionStrokeCap {
        self.shape.with_shape(|s| s.stroke_start_cap)
    }

    pub fn set_stroke_start_cap(&self, cap: CompositionStrokeCap) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_start_cap != cap {
                s.stroke_start_cap = cap;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_end_cap(&self) -> CompositionStrokeCap {
        self.shape.with_shape(|s| s.stroke_end_cap)
    }

    pub fn set_stroke_end_cap(&self, cap: CompositionStrokeCap) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_end_cap != cap {
                s.stroke_end_cap = cap;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_dash_cap(&self) -> CompositionStrokeCap {
        self.shape.with_shape(|s| s.stroke_dash_cap)
    }

    pub fn set_stroke_dash_cap(&self, cap: CompositionStrokeCap) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_dash_cap != cap {
                s.stroke_dash_cap = cap;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_line_join(&self) -> CompositionStrokeLineJoin {
        self.shape.with_shape(|s| s.stroke_line_join)
    }

    pub fn set_stroke_line_join(&self, join: CompositionStrokeLineJoin) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_line_join != join {
                s.stroke_line_join = join;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_miter_limit(&self) -> f32 {
        self.shape.with_shape(|s| s.stroke_miter_limit)
    }

    pub fn set_stroke_miter_limit(&self, limit: f32) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_miter_limit != limit {
                s.stroke_miter_limit = limit;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_dash_offset(&self) -> f32 {
        self.shape.with_shape(|s| s.stroke_dash_offset)
    }

    pub fn set_stroke_dash_offset(&self, offset: f32) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_dash_offset != offset {
                s.stroke_dash_offset = offset;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }

    pub fn stroke_dash_array(&self) -> Vec<f32> {
        self.shape.with_shape(|s| s.stroke_dash_array.clone())
    }

    pub fn set_stroke_dash_array(&self, dashes: Vec<f32>) {
        let changed = self.shape.with_shape_mut(|s| {
            if s.stroke_dash_array != dashes {
                s.stroke_dash_array = dashes;
                true
            } else {
                false
            }
        });
        if changed {
            self.shape.changed();
        }
    }
}

impl Deref for CompositionSpriteShape {
    type Target = CompositionShape;

    fn deref(&self) -> &CompositionShape {
        &self.shape
    }
}

/// `CompositionGeometry`: the shared base of all composition geometries.
#[derive(Clone)]
pub struct CompositionGeometry {
    pub(crate) object: Strong<CompositionObject>,
}

impl CompositionGeometry {
    pub(crate) fn new(kind: CompositionKind, kind_data: GeometryKindData) -> Self {
        Self {
            object: CompositionObject::new(kind, KindData::Geometry(GeometryData::new(kind_data))),
        }
    }

    pub(crate) fn from_object(object: Strong<CompositionObject>) -> Self {
        Self { object }
    }

    /// Wraps an existing composition object when it is a composition geometry.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        matches!(
            object.kind(),
            CompositionKind::CompositionPathGeometry
                | CompositionKind::CompositionRectangleGeometry
                | CompositionKind::CompositionEllipseGeometry
                | CompositionKind::CompositionRoundedRectangleGeometry
        )
        .then(|| Self {
            object: object.clone(),
        })
    }

    /// The underlying composition object (the C ABI handle table owns one strong reference).
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
    }

    pub(crate) fn with_geometry<R>(&self, f: impl FnOnce(&GeometryData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::Geometry(geometry) => f(geometry),
            _ => unreachable!("a CompositionGeometry wrapper holds a geometry object"),
        }
    }

    fn with_geometry_mut<R>(&self, f: impl FnOnce(&mut GeometryData) -> R) -> R {
        let mut data = self.object.data.borrow_mut();
        match &mut *data {
            KindData::Geometry(geometry) => f(geometry),
            _ => unreachable!("a CompositionGeometry wrapper holds a geometry object"),
        }
    }

    fn changed(&self) {
        self.object.notify_dependents();
    }

    pub fn as_object(&self) -> &CompositionObject {
        &self.object
    }

    pub fn trim_start(&self) -> f32 {
        self.with_geometry(|g| g.trim_start)
    }

    pub fn set_trim_start(&self, value: f32) -> Result<(), CompositionError> {
        if !(0.0..=1.0).contains(&value) {
            return Err(CompositionError::InvalidTrimValue("TrimStart"));
        }
        let changed = self.with_geometry_mut(|g| {
            if g.trim_start != value {
                g.trim_start = value;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
        Ok(())
    }

    pub fn trim_offset(&self) -> f32 {
        self.with_geometry(|g| g.trim_offset)
    }

    pub fn set_trim_offset(&self, value: f32) {
        let changed = self.with_geometry_mut(|g| {
            if g.trim_offset != value {
                g.trim_offset = value;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn trim_end(&self) -> f32 {
        self.with_geometry(|g| g.trim_end)
    }

    pub fn set_trim_end(&self, value: f32) -> Result<(), CompositionError> {
        if !(0.0..=1.0).contains(&value) {
            return Err(CompositionError::InvalidTrimValue("TrimEnd"));
        }
        let changed = self.with_geometry_mut(|g| {
            if g.trim_end != value {
                g.trim_end = value;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
        Ok(())
    }
}

impl Deref for CompositionGeometry {
    type Target = CompositionObject;

    fn deref(&self) -> &CompositionObject {
        &self.object
    }
}

/// `CompositionPathGeometry`.
#[derive(Clone)]
pub struct CompositionPathGeometry {
    pub(crate) geometry: CompositionGeometry,
}

impl CompositionPathGeometry {
    pub(crate) fn new() -> Self {
        Self {
            geometry: CompositionGeometry::new(
                CompositionKind::CompositionPathGeometry,
                GeometryKindData::Path(None),
            ),
        }
    }

    pub fn as_geometry(&self) -> CompositionGeometry {
        self.geometry.clone()
    }

    /// Wraps an existing composition object when it is a `CompositionPathGeometry`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionPathGeometry).then(|| Self {
            geometry: CompositionGeometry::from_object(object.clone()),
        })
    }

    pub fn path(&self) -> Option<PathData> {
        self.geometry.with_geometry(|g| match &g.kind {
            GeometryKindData::Path(path) => path.clone(),
            _ => None,
        })
    }

    pub fn set_path(&self, path: PathData) {
        let changed = self.geometry.with_geometry_mut(|g| {
            g.kind = GeometryKindData::Path(Some(path));
            true
        });
        if changed {
            self.geometry.changed();
        }
    }
}

impl Deref for CompositionPathGeometry {
    type Target = CompositionGeometry;

    fn deref(&self) -> &CompositionGeometry {
        &self.geometry
    }
}

/// `CompositionRectangleGeometry`.
#[derive(Clone)]
pub struct CompositionRectangleGeometry {
    pub(crate) geometry: CompositionGeometry,
}

impl CompositionRectangleGeometry {
    pub(crate) fn new() -> Self {
        Self {
            geometry: CompositionGeometry::new(
                CompositionKind::CompositionRectangleGeometry,
                GeometryKindData::Rectangle {
                    offset: [0.0, 0.0],
                    size: [0.0, 0.0],
                },
            ),
        }
    }

    pub fn as_geometry(&self) -> CompositionGeometry {
        self.geometry.clone()
    }

    /// Wraps an existing composition object when it is a `CompositionRectangleGeometry`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionRectangleGeometry).then(|| Self {
            geometry: CompositionGeometry::from_object(object.clone()),
        })
    }

    pub fn size(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::Rectangle { size, .. } => size,
            _ => unreachable!(),
        })
    }

    pub fn set_size(&self, width: f32, height: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::Rectangle { size, .. } => {
                if *size != [width, height] {
                    *size = [width, height];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }

    pub fn offset(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::Rectangle { offset, .. } => offset,
            _ => unreachable!(),
        })
    }

    pub fn set_offset(&self, x: f32, y: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::Rectangle { offset, .. } => {
                if *offset != [x, y] {
                    *offset = [x, y];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }
}

impl Deref for CompositionRectangleGeometry {
    type Target = CompositionGeometry;

    fn deref(&self) -> &CompositionGeometry {
        &self.geometry
    }
}

/// `CompositionEllipseGeometry`.
#[derive(Clone)]
pub struct CompositionEllipseGeometry {
    pub(crate) geometry: CompositionGeometry,
}

impl CompositionEllipseGeometry {
    pub(crate) fn new() -> Self {
        Self {
            geometry: CompositionGeometry::new(
                CompositionKind::CompositionEllipseGeometry,
                GeometryKindData::Ellipse {
                    center: [0.0, 0.0],
                    radius: [0.0, 0.0],
                },
            ),
        }
    }

    pub fn as_geometry(&self) -> CompositionGeometry {
        self.geometry.clone()
    }

    /// Wraps an existing composition object when it is a `CompositionEllipseGeometry`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionEllipseGeometry).then(|| Self {
            geometry: CompositionGeometry::from_object(object.clone()),
        })
    }

    pub fn radius(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::Ellipse { radius, .. } => radius,
            _ => unreachable!(),
        })
    }

    pub fn set_radius(&self, x: f32, y: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::Ellipse { radius, .. } => {
                if *radius != [x, y] {
                    *radius = [x, y];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }

    pub fn center(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::Ellipse { center, .. } => center,
            _ => unreachable!(),
        })
    }

    pub fn set_center(&self, x: f32, y: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::Ellipse { center, .. } => {
                if *center != [x, y] {
                    *center = [x, y];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }
}

impl Deref for CompositionEllipseGeometry {
    type Target = CompositionGeometry;

    fn deref(&self) -> &CompositionGeometry {
        &self.geometry
    }
}

/// `CompositionRoundedRectangleGeometry`.
#[derive(Clone)]
pub struct CompositionRoundedRectangleGeometry {
    pub(crate) geometry: CompositionGeometry,
}

impl CompositionRoundedRectangleGeometry {
    pub(crate) fn new() -> Self {
        Self {
            geometry: CompositionGeometry::new(
                CompositionKind::CompositionRoundedRectangleGeometry,
                GeometryKindData::RoundedRectangle {
                    offset: [0.0, 0.0],
                    size: [0.0, 0.0],
                    corner_radius: [0.0, 0.0],
                },
            ),
        }
    }

    pub fn as_geometry(&self) -> CompositionGeometry {
        self.geometry.clone()
    }

    /// Wraps an existing composition object when it is a `CompositionRoundedRectangleGeometry`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionRoundedRectangleGeometry).then(|| Self {
            geometry: CompositionGeometry::from_object(object.clone()),
        })
    }

    pub fn size(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::RoundedRectangle { size, .. } => size,
            _ => unreachable!(),
        })
    }

    pub fn set_size(&self, width: f32, height: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::RoundedRectangle { size, .. } => {
                if *size != [width, height] {
                    *size = [width, height];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }

    pub fn offset(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::RoundedRectangle { offset, .. } => offset,
            _ => unreachable!(),
        })
    }

    pub fn set_offset(&self, x: f32, y: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::RoundedRectangle { offset, .. } => {
                if *offset != [x, y] {
                    *offset = [x, y];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }

    pub fn corner_radius(&self) -> [f32; 2] {
        self.geometry.with_geometry(|g| match g.kind {
            GeometryKindData::RoundedRectangle { corner_radius, .. } => corner_radius,
            _ => unreachable!(),
        })
    }

    pub fn set_corner_radius(&self, x: f32, y: f32) {
        let changed = self.geometry.with_geometry_mut(|g| match &mut g.kind {
            GeometryKindData::RoundedRectangle { corner_radius, .. } => {
                if *corner_radius != [x, y] {
                    *corner_radius = [x, y];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.geometry.changed();
        }
    }
}

impl Deref for CompositionRoundedRectangleGeometry {
    type Target = CompositionGeometry;

    fn deref(&self) -> &CompositionGeometry {
        &self.geometry
    }
}

fn wrap01(value: f32) -> f32 {
    let mut value = value % 1.0;
    if value < 0.0 {
        value += 1.0;
    }
    value
}

/// Uno's `CompositionSpriteShape.TryResolveTrim`.
fn resolve_trim(data: &GeometryData) -> Option<(f32, f32, Option<f32>)> {
    if data.trim_end - data.trim_start >= 1.0 {
        return None;
    }
    let start = wrap01(data.trim_start + data.trim_offset);
    let mut end = wrap01(data.trim_end + data.trim_offset);
    let mut wrap_end = None;
    if start > end {
        wrap_end = Some(end);
        end = 1.0;
    }
    Some((start, end, wrap_end))
}

fn is_empty_trim(start: f32, end: f32, wrap_end: Option<f32>) -> bool {
    match wrap_end {
        Some(wrapped) => wrapped <= 0.0 && start >= 1.0,
        None => end <= start,
    }
}

fn trimmed_filled(geometry: &Arc<dyn Geometry>, data: &GeometryData) -> Option<Arc<dyn Geometry>> {
    let Some((start, end, wrap_end)) = resolve_trim(data) else {
        return Some(geometry.get_filled_geometry(0.0, 0.0));
    };
    if is_empty_trim(start, end, wrap_end) {
        return None;
    }
    let base = geometry.get_filled_geometry(start, end);
    match wrap_end {
        Some(wrapped) if wrapped > 0.0 => {
            let head = geometry.get_filled_geometry(0.0, wrapped);
            Some(base.combine(head.as_ref(), GeometryCombineMode::Union))
        }
        _ => Some(base),
    }
}

fn trimmed_stroke(
    geometry: &Arc<dyn Geometry>,
    data: &GeometryData,
    base_style: &StrokeStyle,
) -> Option<Arc<dyn Geometry>> {
    let Some((start, end, wrap_end)) = resolve_trim(data) else {
        let mut style = base_style.clone();
        style.trim_start = 0.0;
        style.trim_end = 0.0;
        return Some(geometry.get_stroke_fill_geometry(&style));
    };
    if is_empty_trim(start, end, wrap_end) {
        return None;
    }
    let mut style = base_style.clone();
    style.trim_start = start;
    style.trim_end = end;
    let base = geometry.get_stroke_fill_geometry(&style);
    match wrap_end {
        Some(wrapped) if wrapped > 0.0 => {
            let mut head_style = base_style.clone();
            head_style.trim_start = 0.0;
            head_style.trim_end = wrapped;
            let head = geometry.get_stroke_fill_geometry(&head_style);
            Some(base.combine(head.as_ref(), GeometryCombineMode::Union))
        }
        _ => Some(base),
    }
}

struct ShapePaintState {
    geometry: Option<Strong<CompositionObject>>,
    fill_brush: Option<Strong<CompositionObject>>,
    stroke_brush: Option<Strong<CompositionObject>>,
    render_transform: [f32; 6],
    stroke_style: StrokeStyle,
}

fn read_shape_paint_state(object: &Strong<CompositionObject>) -> Option<ShapePaintState> {
    let data = object.data.borrow();
    let KindData::SpriteShape(shape) = &*data else {
        return None;
    };
    let stroke_style = StrokeStyle {
        thickness: shape.stroke_thickness,
        start_cap: to_stroke_cap(shape.stroke_start_cap),
        end_cap: to_stroke_cap(shape.stroke_end_cap),
        dash_cap: to_stroke_cap(shape.stroke_dash_cap),
        line_join: to_stroke_join(shape.stroke_line_join),
        miter_limit: shape.stroke_miter_limit,
        dash_array: shape.stroke_dash_array.clone(),
        dash_offset: shape.stroke_dash_offset,
        trim_start: 0.0,
        trim_end: 0.0,
    };
    Some(ShapePaintState {
        geometry: shape.geometry.clone(),
        fill_brush: shape.fill_brush.clone(),
        stroke_brush: shape.stroke_brush.clone(),
        render_transform: shape.render_transform(),
        stroke_style,
    })
}

/// The bounds a sprite shape paints in the owning visual's local space, or `None` when it
/// paints nothing.
pub(crate) fn shape_bounds(
    shape_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
) -> Option<RectF> {
    let state = read_shape_paint_state(shape_object)?;
    let geometry_object = state.geometry.as_ref()?;
    let bounds = geometry_bounds(geometry_object, factory)?;
    let matrix = mat4x4_from_3x2(&state.render_transform);
    transform_rect(&matrix, bounds)
}

fn paint_brush_on_geometry(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    geometry: &Arc<dyn Geometry>,
) {
    if let Some(color) = color_brush_color(brush_object) {
        if (color >> 24) != 0 {
            session.draw_path(geometry.as_ref(), color);
        }
    } else if brush_can_paint(brush_object) {
        let bounds = geometry.bounds();
        if let Some(shader) = build_gradient_shader(brush_object, factory, bounds, 1.0) {
            session.save();
            session.clip_path(geometry.as_ref(), ClipOp::Intersect);
            session.draw_rect_shader(&bounds, shader.as_ref());
            session.restore();
        }
    }
}

/// Paints one `CompositionSpriteShape` into `session` (Uno `CompositionSpriteShape.Paint`).
pub(crate) fn paint_shape(
    shape_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
) {
    let Some(state) = read_shape_paint_state(shape_object) else {
        return;
    };
    let Some(geometry_object) = &state.geometry else {
        return;
    };
    let Some(geometry_data) = read_geometry_data(geometry_object) else {
        return;
    };
    let Some(geometry) = build_geometry(&geometry_data, factory) else {
        return;
    };
    if geometry.is_empty() {
        return;
    }

    // `render_transform` already folds `Offset` into the combined transform (see
    // `SpriteShapeData::render_transform`), so it is applied once, not as a separate translate.
    let has_transform = state.render_transform != IDENTITY_3X2;
    if has_transform {
        session.save();
        session.concat(&mat4x4_from_3x2(&state.render_transform));
    }

    if let Some(fill_brush) = &state.fill_brush
        && brush_can_paint(fill_brush)
        && let Some(fill_geometry) = trimmed_filled(&geometry, &geometry_data)
    {
        paint_brush_on_geometry(fill_brush, factory, session, &fill_geometry);
    }

    if let Some(stroke_brush) = &state.stroke_brush
        && state.stroke_style.thickness > 0.0
        && brush_can_paint(stroke_brush)
        && let Some(stroke_geometry) =
            trimmed_stroke(&geometry, &geometry_data, &state.stroke_style)
    {
        paint_brush_on_geometry(stroke_brush, factory, session, &stroke_geometry);
    }

    if has_transform {
        session.restore();
    }
}
