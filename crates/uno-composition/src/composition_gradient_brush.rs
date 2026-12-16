//! `CompositionGradientBrush`, `CompositionLinearGradientBrush` and
//! `CompositionRadialGradientBrush`: stops, mapping mode, extend mode and the 2D brush transform,
//! emitted as a `uno-gfx` shader at record time.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGradientBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGradientBrush.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionLinearGradientBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionLinearGradientBrush.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionRadialGradientBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionRadialGradientBrush.skia.cs
//! Implements: Microsoft.UI.Composition.CompositionGradientBrush, Microsoft.UI.Composition.CompositionLinearGradientBrush, Microsoft.UI.Composition.CompositionRadialGradientBrush, Microsoft.UI.Composition.CompositionColorGradientStop
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/CompositionTests/Given_CompositionGradientBrush.cs

use std::ops::Deref;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{DrawingFactory, GradientTileMode, PointF, RectF, Shader, IDENTITY_3X2};

use crate::composition_brush::{BrushData, CompositionBrush};
use crate::composition_object::{CompositionKind, CompositionObject, KindData};
use crate::visual::{mat3x2_mul, mat3x2_rotation, mat3x2_scale, mat3x2_translation};

/// `CompositionMappingMode`: whether brush coordinates are relative to the painted bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompositionMappingMode {
    #[default]
    Relative,
    Absolute,
}

/// `CompositionGradientExtendMode`: how the gradient extends past its last stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompositionGradientExtendMode {
    #[default]
    Clamp,
    Wrap,
    Mirror,
}

/// One colour stop of a gradient brush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: u32,
}

#[derive(Clone)]
pub(crate) struct GradientBrushData {
    pub(crate) linear: bool,
    pub(crate) mapping_mode: CompositionMappingMode,
    pub(crate) extend_mode: CompositionGradientExtendMode,
    pub(crate) transform_matrix: [f32; 6],
    pub(crate) scale: [f32; 2],
    pub(crate) rotation_angle: f32,
    pub(crate) offset: [f32; 2],
    pub(crate) center_point: [f32; 2],
    pub(crate) color_stops: Vec<GradientStop>,
    // Linear
    pub(crate) start_point: [f32; 2],
    pub(crate) end_point: [f32; 2],
    // Radial
    pub(crate) gradient_origin_offset: [f32; 2],
    pub(crate) ellipse_radius: [f32; 2],
    pub(crate) ellipse_center: [f32; 2],
}

impl GradientBrushData {
    fn new(linear: bool) -> Self {
        Self {
            linear,
            mapping_mode: CompositionMappingMode::Relative,
            extend_mode: CompositionGradientExtendMode::Clamp,
            transform_matrix: IDENTITY_3X2,
            scale: [1.0, 1.0],
            rotation_angle: 0.0,
            offset: [0.0, 0.0],
            center_point: [0.0, 0.0],
            color_stops: Vec::new(),
            start_point: [0.0, 0.0],
            end_point: [1.0, 0.0],
            gradient_origin_offset: [0.0, 0.0],
            ellipse_radius: [0.5, 0.5],
            ellipse_center: [0.5, 0.5],
        }
    }
}

/// `CompositionGradientBrush`: the shared base of linear and radial gradient brushes.
#[derive(Clone)]
pub struct CompositionGradientBrush {
    pub(crate) brush: CompositionBrush,
}

impl CompositionGradientBrush {
    fn new_gradient(linear: bool) -> Self {
        let kind = if linear {
            CompositionKind::CompositionLinearGradientBrush
        } else {
            CompositionKind::CompositionRadialGradientBrush
        };
        Self {
            brush: CompositionBrush::from_object(CompositionObject::new(
                kind,
                KindData::Brush(BrushData::Gradient(GradientBrushData::new(linear))),
            )),
        }
    }

    pub(crate) fn with_gradient<R>(&self, f: impl FnOnce(&GradientBrushData) -> R) -> R {
        self.brush.with_data(|data| match data {
            BrushData::Gradient(gradient) => f(gradient),
            _ => unreachable!("a gradient brush holds gradient data"),
        })
    }

    /// Wraps an existing composition object when it is a linear or radial gradient brush.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        matches!(
            object.kind(),
            CompositionKind::CompositionLinearGradientBrush
                | CompositionKind::CompositionRadialGradientBrush
        )
        .then(|| Self {
            brush: CompositionBrush::from_object(object.clone()),
        })
    }

    fn with_gradient_mut<R>(&self, f: impl FnOnce(&mut GradientBrushData) -> R) -> R {
        let mut data = self.brush.object.data.borrow_mut();
        match &mut *data {
            KindData::Brush(BrushData::Gradient(gradient)) => f(gradient),
            _ => unreachable!("a gradient brush holds gradient data"),
        }
    }

    fn changed(&self) {
        self.brush.object.notify_dependents();
    }

    pub fn as_brush(&self) -> CompositionBrush {
        self.brush.clone()
    }

    pub fn mapping_mode(&self) -> CompositionMappingMode {
        self.with_gradient(|g| g.mapping_mode)
    }

    pub fn set_mapping_mode(&self, mode: CompositionMappingMode) {
        let changed = self.with_gradient_mut(|g| {
            if g.mapping_mode != mode {
                g.mapping_mode = mode;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn extend_mode(&self) -> CompositionGradientExtendMode {
        self.with_gradient(|g| g.extend_mode)
    }

    pub fn set_extend_mode(&self, mode: CompositionGradientExtendMode) {
        let changed = self.with_gradient_mut(|g| {
            if g.extend_mode != mode {
                g.extend_mode = mode;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn transform_matrix(&self) -> [f32; 6] {
        self.with_gradient(|g| g.transform_matrix)
    }

    pub fn set_transform_matrix(&self, matrix: &[f32; 6]) {
        let changed = self.with_gradient_mut(|g| {
            if g.transform_matrix != *matrix {
                g.transform_matrix = *matrix;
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
        self.with_gradient(|g| g.scale)
    }

    pub fn set_scale(&self, x: f32, y: f32) {
        let changed = self.with_gradient_mut(|g| {
            if g.scale != [x, y] {
                g.scale = [x, y];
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
        self.with_gradient(|g| g.rotation_angle)
    }

    pub fn set_rotation_angle(&self, radians: f32) {
        let changed = self.with_gradient_mut(|g| {
            if g.rotation_angle != radians {
                g.rotation_angle = radians;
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
        self.with_gradient(|g| g.offset)
    }

    pub fn set_offset(&self, x: f32, y: f32) {
        let changed = self.with_gradient_mut(|g| {
            if g.offset != [x, y] {
                g.offset = [x, y];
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
        self.with_gradient(|g| g.center_point)
    }

    pub fn set_center_point(&self, x: f32, y: f32) {
        let changed = self.with_gradient_mut(|g| {
            if g.center_point != [x, y] {
                g.center_point = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn color_stops(&self) -> Vec<GradientStop> {
        self.with_gradient(|g| g.color_stops.clone())
    }

    pub fn add_color_stop(&self, offset: f32, color: u32) {
        self.with_gradient_mut(|g| g.color_stops.push(GradientStop { offset, color }));
        self.changed();
    }

    pub fn clear_color_stops(&self) {
        let changed = self.with_gradient_mut(|g| {
            let had = !g.color_stops.is_empty();
            g.color_stops.clear();
            had
        });
        if changed {
            self.changed();
        }
    }

    /// `CompositionGradientBrush.CreateTransformMatrix` (row-vector order).
    fn create_transform_matrix(&self, data: &GradientBrushData, bounds: RectF) -> [f32; 6] {
        let mut transform = IDENTITY_3X2;
        if data.center_point != [0.0, 0.0] {
            transform = mat3x2_translation(-data.center_point[0], -data.center_point[1]);
        }
        if data.scale != [1.0, 1.0] {
            transform = mat3x2_mul(&transform, &mat3x2_scale(data.scale[0], data.scale[1]));
        }
        if data.rotation_angle != 0.0 {
            transform = mat3x2_mul(&transform, &mat3x2_rotation(data.rotation_angle));
        }
        if data.offset != [0.0, 0.0] {
            transform = mat3x2_mul(
                &transform,
                &mat3x2_translation(data.offset[0], data.offset[1]),
            );
        }
        if data.center_point != [0.0, 0.0] {
            transform = mat3x2_mul(
                &transform,
                &mat3x2_translation(data.center_point[0], data.center_point[1]),
            );
        }
        if data.transform_matrix != IDENTITY_3X2 {
            transform = mat3x2_mul(&transform, &data.transform_matrix);
        }
        let _ = bounds;
        transform
    }
}

impl Deref for CompositionGradientBrush {
    type Target = CompositionBrush;

    fn deref(&self) -> &CompositionBrush {
        &self.brush
    }
}

/// `CompositionLinearGradientBrush`.
#[derive(Clone)]
pub struct CompositionLinearGradientBrush {
    pub(crate) gradient: CompositionGradientBrush,
}

impl CompositionLinearGradientBrush {
    pub(crate) fn new() -> Self {
        Self {
            gradient: CompositionGradientBrush::new_gradient(true),
        }
    }

    /// Wraps an existing composition object when it is a `CompositionLinearGradientBrush`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionLinearGradientBrush).then(|| Self {
            gradient: CompositionGradientBrush {
                brush: CompositionBrush::from_object(object.clone()),
            },
        })
    }

    pub fn as_gradient(&self) -> CompositionGradientBrush {
        self.gradient.clone()
    }

    pub fn start_point(&self) -> [f32; 2] {
        self.gradient.with_gradient(|g| g.start_point)
    }

    pub fn set_start_point(&self, x: f32, y: f32) {
        let changed = self.gradient.with_gradient_mut(|g| {
            if g.start_point != [x, y] {
                g.start_point = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.gradient.changed();
        }
    }

    pub fn end_point(&self) -> [f32; 2] {
        self.gradient.with_gradient(|g| g.end_point)
    }

    pub fn set_end_point(&self, x: f32, y: f32) {
        let changed = self.gradient.with_gradient_mut(|g| {
            if g.end_point != [x, y] {
                g.end_point = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.gradient.changed();
        }
    }
}

impl Deref for CompositionLinearGradientBrush {
    type Target = CompositionGradientBrush;

    fn deref(&self) -> &CompositionGradientBrush {
        &self.gradient
    }
}

/// `CompositionRadialGradientBrush`.
#[derive(Clone)]
pub struct CompositionRadialGradientBrush {
    pub(crate) gradient: CompositionGradientBrush,
}

impl CompositionRadialGradientBrush {
    pub(crate) fn new() -> Self {
        Self {
            gradient: CompositionGradientBrush::new_gradient(false),
        }
    }

    /// Wraps an existing composition object when it is a `CompositionRadialGradientBrush`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionRadialGradientBrush).then(|| Self {
            gradient: CompositionGradientBrush {
                brush: CompositionBrush::from_object(object.clone()),
            },
        })
    }

    pub fn as_gradient(&self) -> CompositionGradientBrush {
        self.gradient.clone()
    }

    pub fn gradient_origin_offset(&self) -> [f32; 2] {
        self.gradient.with_gradient(|g| g.gradient_origin_offset)
    }

    pub fn set_gradient_origin_offset(&self, x: f32, y: f32) {
        let changed = self.gradient.with_gradient_mut(|g| {
            if g.gradient_origin_offset != [x, y] {
                g.gradient_origin_offset = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.gradient.changed();
        }
    }

    pub fn ellipse_radius(&self) -> [f32; 2] {
        self.gradient.with_gradient(|g| g.ellipse_radius)
    }

    pub fn set_ellipse_radius(&self, x: f32, y: f32) {
        let changed = self.gradient.with_gradient_mut(|g| {
            if g.ellipse_radius != [x, y] {
                g.ellipse_radius = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.gradient.changed();
        }
    }

    pub fn ellipse_center(&self) -> [f32; 2] {
        self.gradient.with_gradient(|g| g.ellipse_center)
    }

    pub fn set_ellipse_center(&self, x: f32, y: f32) {
        let changed = self.gradient.with_gradient_mut(|g| {
            if g.ellipse_center != [x, y] {
                g.ellipse_center = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.gradient.changed();
        }
    }
}

impl Deref for CompositionRadialGradientBrush {
    type Target = CompositionGradientBrush;

    fn deref(&self) -> &CompositionGradientBrush {
        &self.gradient
    }
}

/// Builds the `uno-gfx` shader for a gradient brush over `bounds`, with `opacity` folded into
/// the stop alphas (Uno's `TryBuildShader` + `GetNeutralColors`).
pub(crate) fn build_gradient_shader(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    bounds: RectF,
    opacity: f32,
) -> Option<Arc<dyn Shader>> {
    let (data, matrix) = {
        let borrowed = brush_object.data.borrow();
        let KindData::Brush(BrushData::Gradient(gradient)) = &*borrowed else {
            return None;
        };
        let brush = CompositionGradientBrush {
            brush: CompositionBrush::from_object(brush_object.clone()),
        };
        (
            gradient.clone(),
            brush.create_transform_matrix(gradient, bounds),
        )
    };
    if data.color_stops.is_empty() {
        return None;
    }
    let colors: Vec<u32> = data
        .color_stops
        .iter()
        .map(|stop| {
            let color = stop.color;
            if opacity >= 1.0 {
                color
            } else {
                let alpha = ((color >> 24) as f32 * opacity.clamp(0.0, 1.0)) as u32;
                (alpha << 24) | (color & 0x00FF_FFFF)
            }
        })
        .collect();
    let positions: Vec<f32> = data.color_stops.iter().map(|stop| stop.offset).collect();
    let tile_mode = match data.extend_mode {
        CompositionGradientExtendMode::Clamp => GradientTileMode::Clamp,
        CompositionGradientExtendMode::Wrap => GradientTileMode::Repeat,
        CompositionGradientExtendMode::Mirror => GradientTileMode::Mirror,
    };
    let relative = data.mapping_mode == CompositionMappingMode::Relative;
    let width = bounds.width;
    let height = bounds.height;

    if data.linear {
        let (mut sx, mut sy) = (data.start_point[0], data.start_point[1]);
        let (mut ex, mut ey) = (data.end_point[0], data.end_point[1]);
        if relative {
            sx *= width;
            sy *= height;
            ex *= width;
            ey *= height;
        }
        sx += bounds.x;
        sy += bounds.y;
        ex += bounds.x;
        ey += bounds.y;
        factory
            .create_linear_gradient_shader(
                PointF { x: sx, y: sy },
                PointF { x: ex, y: ey },
                &colors,
                &positions,
                tile_mode,
                &matrix,
            )
            .ok()
    } else {
        let (mut cx, mut cy) = (data.ellipse_center[0], data.ellipse_center[1]);
        let (mut ox, mut oy) = (
            data.gradient_origin_offset[0],
            data.gradient_origin_offset[1],
        );
        let (mut rx, mut ry) = (data.ellipse_radius[0], data.ellipse_radius[1]);
        if relative {
            cx *= width;
            cy *= height;
            ox *= width;
            oy *= height;
            rx *= width;
            ry *= height;
        }
        cx += bounds.x;
        cy += bounds.y;
        ox += bounds.x;
        oy += bounds.y;
        factory
            .create_radial_gradient_shader(
                PointF { x: cx, y: cy },
                PointF { x: ox, y: oy },
                rx,
                ry,
                &colors,
                &positions,
                tile_mode,
                &matrix,
            )
            .ok()
    }
}
