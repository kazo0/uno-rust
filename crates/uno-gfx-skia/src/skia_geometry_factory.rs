//! Skia-backed `Geometry` and `GeometryFactory` over `sk_path_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaGeometryFactory.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::{
    Geometry, GeometryCombineMode, GeometryFactory, GeometryFillRule, GfxError, PathBuilder,
    PrimitiveGeometryBuilder, StrokeStyle,
};
use uno_skia_sys as sys;
use uno_gfx::{PointF, RectF};

use crate::skia_handles::{
    fill_paint, identity_matrix, rect_from_sk, sk_matrix, sk_rect_ltrb, sk_stroke_cap,
    sk_stroke_join, stroke_paint, SkPath, SkPathBuilder, SkPathEffect, SkiaLibrary, SAFE_EDGE,
};
use crate::skia_path_builder::SkiaPathBuilder;

pub(crate) struct SkiaGeometry {
    lib: Arc<SkiaLibrary>,
    path: SkPath,
}

impl SkiaGeometry {
    pub(crate) fn new(lib: Arc<SkiaLibrary>, path: SkPath) -> Self {
        Self { lib, path }
    }

    pub(crate) fn empty(lib: &Arc<SkiaLibrary>) -> Self {
        Self {
            lib: Arc::clone(lib),
            path: SkPath::new(lib),
        }
    }

    pub(crate) fn path(&self) -> &SkPath {
        &self.path
    }

    fn is_null(&self) -> bool {
        self.path.raw().is_null()
    }
}

/// Borrows the backend `SkiaGeometry` behind a neutral handle, if it is one.
pub(crate) fn skia_geometry(geometry: &dyn Geometry) -> Option<&SkiaGeometry> {
    geometry.as_any().downcast_ref::<SkiaGeometry>()
}

impl Geometry for SkiaGeometry {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn bounds(&self) -> RectF {
        if self.is_null() {
            return RectF::default();
        }
        let mut rect = sk_rect_ltrb(0.0, 0.0, 0.0, 0.0);
        // SAFETY: path is live; rect is a valid out-parameter.
        unsafe {
            self.lib
                .sk
                .sk_path_compute_tight_bounds(self.path.raw(), &mut rect)
        };
        rect_from_sk(rect)
    }

    fn fill_rule(&self) -> GeometryFillRule {
        if self.is_null() {
            return GeometryFillRule::NonZero;
        }
        // SAFETY: path is live.
        let fill_type = unsafe { self.lib.sk.sk_path_get_filltype(self.path.raw()) };
        if fill_type == sys::sk_path_filltype_t_EVENODD_SK_PATH_FILLTYPE {
            GeometryFillRule::EvenOdd
        } else {
            GeometryFillRule::NonZero
        }
    }

    fn is_empty(&self) -> bool {
        self.segment_count() == 0
    }

    fn segment_count(&self) -> i32 {
        if self.is_null() {
            return 0;
        }
        // SAFETY: path is live.
        unsafe { self.lib.sk.sk_path_count_verbs(self.path.raw()) }
    }

    fn fill_contains(&self, point: PointF) -> bool {
        if self.is_null() {
            return false;
        }
        // SAFETY: path is live.
        unsafe {
            self.lib
                .sk
                .sk_path_contains(self.path.raw(), point.x, point.y)
        }
    }

    fn transform(&self, matrix: &[f32; 6]) -> Arc<dyn Geometry> {
        if self.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let dest = SkPath::new(&self.lib);
        if !dest.raw().is_null() {
            let sk_matrix = sk_matrix(matrix);
            // SAFETY: source, destination and matrix are live for the call.
            unsafe {
                self.lib
                    .sk
                    .sk_path_transform_to_dest(self.path.raw(), &sk_matrix, dest.raw());
            }
        }
        Arc::new(SkiaGeometry::new(Arc::clone(&self.lib), dest))
    }

    fn combine(&self, other: &dyn Geometry, mode: GeometryCombineMode) -> Arc<dyn Geometry> {
        let Some(other) = skia_geometry(other) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        if self.is_null() || other.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let dest = SkPath::new(&self.lib);
        if !dest.raw().is_null() {
            let op = match mode {
                GeometryCombineMode::Union => sys::sk_pathop_t_UNION_SK_PATHOP,
                GeometryCombineMode::Intersect => sys::sk_pathop_t_INTERSECT_SK_PATHOP,
                GeometryCombineMode::Difference => sys::sk_pathop_t_DIFFERENCE_SK_PATHOP,
                GeometryCombineMode::Xor => sys::sk_pathop_t_XOR_SK_PATHOP,
            };
            // SAFETY: both source paths and the destination are live for the call.
            unsafe {
                self.lib
                    .sk
                    .sk_pathop_op(self.path.raw(), other.path.raw(), op, dest.raw());
            }
        }
        Arc::new(SkiaGeometry::new(Arc::clone(&self.lib), dest))
    }

    fn get_filled_geometry(&self, trim_start: f32, trim_end: f32) -> Arc<dyn Geometry> {
        if self.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let Ok(paint) = fill_paint(&self.lib, 0xFFFF_FFFF) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        let trim = if trim_start != 0.0 || trim_end != 0.0 {
            // SAFETY: creates a trim path effect.
            let raw = unsafe {
                self.lib.sk.sk_path_effect_create_trim(
                    trim_start,
                    trim_end,
                    sys::sk_path_effect_trim_mode_t_NORMAL_SK_PATH_EFFECT_TRIM_MODE,
                )
            };
            SkPathEffect::from_raw(&self.lib, raw)
        } else {
            None
        };
        if let Some(effect) = &trim {
            // SAFETY: paint and effect are live.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_path_effect(paint.raw(), effect.raw())
            };
        }
        fill_path(&self.lib, paint.raw(), self.path.raw())
    }

    fn get_stroke_fill_geometry(&self, style: &StrokeStyle) -> Arc<dyn Geometry> {
        if self.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let Ok(paint) = stroke_paint(&self.lib, 0xFFFF_FFFF, style.thickness) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        // SAFETY: paint is live; setters configure it.
        unsafe {
            let sk = &self.lib.sk;
            sk.sk_paint_set_stroke_join(paint.raw(), sk_stroke_join(style.line_join));
            sk.sk_paint_set_stroke_miter(paint.raw(), style.miter_limit);
        }

        let mut dash: Option<SkPathEffect> = None;
        if !style.dash_array.is_empty() {
            // SAFETY: paint is live; dash caps apply to each dash.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_stroke_cap(paint.raw(), sk_stroke_cap(style.dash_cap));
            }
            // Skia needs an even count; an odd list repeats, as in SVG.
            let mut intervals: Vec<f32> = style.dash_array.iter().map(|v| v.max(0.0)).collect();
            if intervals.len() % 2 == 1 {
                let original = intervals.clone();
                intervals.extend_from_slice(&original);
            }
            // SAFETY: intervals lives for the call; the effect copies the values.
            let raw = unsafe {
                self.lib.sk.sk_path_effect_create_dash(
                    intervals.as_ptr(),
                    intervals.len() as i32,
                    style.dash_offset,
                )
            };
            dash = SkPathEffect::from_raw(&self.lib, raw);
        } else {
            // SAFETY: paint is live.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_stroke_cap(paint.raw(), sk_stroke_cap(style.end_cap));
            }
        }

        let trim = if style.trim_start != 0.0 || style.trim_end != 0.0 {
            // SAFETY: creates a trim path effect.
            let raw = unsafe {
                self.lib.sk.sk_path_effect_create_trim(
                    style.trim_start,
                    style.trim_end,
                    sys::sk_path_effect_trim_mode_t_NORMAL_SK_PATH_EFFECT_TRIM_MODE,
                )
            };
            SkPathEffect::from_raw(&self.lib, raw)
        } else {
            None
        };

        // Trim first, then dash the trimmed path (Uno's compose order).
        let mut composed: Option<SkPathEffect> = None;
        if let (Some(dash), Some(trim)) = (&dash, &trim) {
            // SAFETY: both effects are live; the composed effect takes its own references.
            let raw = unsafe {
                self.lib
                    .sk
                    .sk_path_effect_create_compose(dash.raw(), trim.raw())
            };
            composed = SkPathEffect::from_raw(&self.lib, raw);
        }
        let active = composed
            .as_ref()
            .or(dash.as_ref())
            .or(trim.as_ref());
        if let Some(effect) = active {
            // SAFETY: paint and effect are live.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_path_effect(paint.raw(), effect.raw())
            };
        }

        fill_path(&self.lib, paint.raw(), self.path.raw())
    }
}

fn fill_path(lib: &Arc<SkiaLibrary>, paint: *mut sys::sk_paint_t, src: *mut sys::sk_path_t) -> Arc<dyn Geometry> {
    let Ok(builder) = SkPathBuilder::new(lib) else {
        return Arc::new(SkiaGeometry::empty(lib));
    };
    let cull = sk_rect_ltrb(-SAFE_EDGE, -SAFE_EDGE, SAFE_EDGE, SAFE_EDGE);
    let matrix = identity_matrix();
    // SAFETY: paint, source path, builder, cull rect and matrix are live for the call.
    unsafe {
        lib.sk
            .sk_paint_get_fill_path(paint, src, builder.raw(), &cull, &matrix);
    }
    let detached = builder.detach();
    match SkPath::from_raw(lib, detached) {
        Some(path) => Arc::new(SkiaGeometry::new(Arc::clone(lib), path)),
        None => Arc::new(SkiaGeometry::empty(lib)),
    }
}

pub(crate) struct SkiaGeometryFactory {
    pub(crate) lib: Arc<SkiaLibrary>,
}

impl GeometryFactory for SkiaGeometryFactory {
    fn create_path_builder(&self) -> Result<Box<dyn PathBuilder>, GfxError> {
        Ok(Box::new(SkiaPathBuilder::new(&self.lib)?))
    }

    fn create_primitive_geometry_builder(
        &self,
    ) -> Result<Box<dyn PrimitiveGeometryBuilder>, GfxError> {
        Ok(Box::new(SkiaPathBuilder::new(&self.lib)?))
    }
}
