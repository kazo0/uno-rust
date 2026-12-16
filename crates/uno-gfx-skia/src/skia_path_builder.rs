//! `SkiaPathBuilder`: accumulates a geometry into an `sk_pathbuilder_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaPathBuilder.cs

use std::sync::Arc;

use uno_gfx::{
    Geometry, GeometryFillRule, GfxError, PathBuilder, PrimitiveGeometryBuilder, RoundRect,
};
use uno_skia_sys as sys;
use uno_gfx::{PointF, RectF};

use crate::skia_geometry_factory::{skia_geometry, SkiaGeometry};
use crate::skia_handles::{
    sk_fill_rule, sk_rect, SkPath, SkPathBuilder as SkPathBuilderHandle, SkRRect, SkiaLibrary,
};

pub(crate) struct SkiaPathBuilder {
    lib: Arc<SkiaLibrary>,
    builder: SkPathBuilderHandle,
    fill_rule: GeometryFillRule,
}

impl SkiaPathBuilder {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        Ok(Self {
            lib: Arc::clone(lib),
            builder: SkPathBuilderHandle::new(lib)?,
            fill_rule: GeometryFillRule::NonZero,
        })
    }

    fn build_impl(&mut self) -> Arc<dyn Geometry> {
        let detached = self.builder.detach();
        self.builder.reset();
        self.fill_rule = GeometryFillRule::NonZero;
        // SAFETY: builder is live; reset returns it to an empty winding path.
        unsafe {
            self.lib
                .sk
                .sk_pathbuilder_set_filltype(self.builder.raw(), sk_fill_rule(self.fill_rule));
        }
        match SkPath::from_raw(&self.lib, detached) {
            Some(path) => Arc::new(SkiaGeometry::new(Arc::clone(&self.lib), path)),
            None => Arc::new(SkiaGeometry::empty(&self.lib)),
        }
    }

    fn set_rule_impl(&mut self, rule: GeometryFillRule) {
        self.fill_rule = rule;
        // SAFETY: builder is live.
        unsafe {
            self.lib
                .sk
                .sk_pathbuilder_set_filltype(self.builder.raw(), sk_fill_rule(rule));
        }
    }
}

impl PathBuilder for SkiaPathBuilder {
    fn move_to(&mut self, point: PointF) {
        // SAFETY: builder is live.
        unsafe {
            self.lib
                .sk
                .sk_pathbuilder_move_to(self.builder.raw(), point.x, point.y)
        };
    }

    fn line_to(&mut self, point: PointF) {
        // SAFETY: builder is live.
        unsafe {
            self.lib
                .sk
                .sk_pathbuilder_line_to(self.builder.raw(), point.x, point.y)
        };
    }

    fn cubic_to(&mut self, control1: PointF, control2: PointF, end: PointF) {
        // SAFETY: builder is live.
        unsafe {
            self.lib.sk.sk_pathbuilder_cubic_to(
                self.builder.raw(),
                control1.x,
                control1.y,
                control2.x,
                control2.y,
                end.x,
                end.y,
            )
        };
    }

    fn quadratic_to(&mut self, control: PointF, end: PointF) {
        // SAFETY: builder is live.
        unsafe {
            self.lib.sk.sk_pathbuilder_quad_to(
                self.builder.raw(),
                control.x,
                control.y,
                end.x,
                end.y,
            )
        };
    }

    fn arc_to(
        &mut self,
        radius: PointF,
        rotation_angle: f32,
        is_large_arc: bool,
        clockwise: bool,
        end: PointF,
    ) {
        let large_arc = if is_large_arc {
            sys::sk_path_arc_size_t_LARGE_SK_PATH_ARC_SIZE
        } else {
            sys::sk_path_arc_size_t_SMALL_SK_PATH_ARC_SIZE
        };
        let sweep = if clockwise {
            sys::sk_path_direction_t_CW_SK_PATH_DIRECTION
        } else {
            sys::sk_path_direction_t_CCW_SK_PATH_DIRECTION
        };
        // SAFETY: builder is live.
        unsafe {
            self.lib.sk.sk_pathbuilder_arc_to(
                self.builder.raw(),
                radius.x,
                radius.y,
                rotation_angle,
                large_arc,
                sweep,
                end.x,
                end.y,
            )
        };
    }

    fn close(&mut self) {
        // SAFETY: builder is live.
        unsafe { self.lib.sk.sk_pathbuilder_close(self.builder.raw()) };
    }

    fn fill_rule(&self) -> GeometryFillRule {
        self.fill_rule
    }

    fn set_fill_rule(&mut self, rule: GeometryFillRule) {
        self.set_rule_impl(rule);
    }

    fn build(&mut self) -> Arc<dyn Geometry> {
        self.build_impl()
    }
}

impl PrimitiveGeometryBuilder for SkiaPathBuilder {
    fn add_rectangle(&mut self, rect: RectF) {
        let r = sk_rect(&rect);
        // SAFETY: builder is live; r is valid for the call.
        unsafe {
            self.lib.sk.sk_pathbuilder_add_rect(
                self.builder.raw(),
                &r,
                sys::sk_path_direction_t_CW_SK_PATH_DIRECTION,
            )
        };
    }

    fn add_rounded_rectangle(&mut self, rect: RectF, radius_x: f32, radius_y: f32) {
        let radius = PointF {
            x: radius_x,
            y: radius_y,
        };
        self.add_rounded_rectangle_corners(rect, radius, radius, radius, radius);
    }

    fn add_rounded_rectangle_corners(
        &mut self,
        rect: RectF,
        top_left: PointF,
        top_right: PointF,
        bottom_right: PointF,
        bottom_left: PointF,
    ) {
        let round_rect = RoundRect {
            rect,
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        };
        let Ok(rr) = SkRRect::from_round_rect(&self.lib, &round_rect) else {
            return;
        };
        // SAFETY: builder and rrect are live.
        unsafe {
            self.lib.sk.sk_pathbuilder_add_rrect(
                self.builder.raw(),
                rr.raw(),
                sys::sk_path_direction_t_CW_SK_PATH_DIRECTION,
            )
        };
    }

    fn add_ellipse(&mut self, center: PointF, radius_x: f32, radius_y: f32) {
        let r = sk_rect(&RectF {
            x: center.x - radius_x,
            y: center.y - radius_y,
            width: radius_x * 2.0,
            height: radius_y * 2.0,
        });
        // SAFETY: builder is live; r is valid for the call.
        unsafe {
            self.lib.sk.sk_pathbuilder_add_oval(
                self.builder.raw(),
                &r,
                sys::sk_path_direction_t_CW_SK_PATH_DIRECTION,
            )
        };
    }

    fn add_geometry(&mut self, geometry: &dyn Geometry) {
        let Some(g) = skia_geometry(geometry) else {
            return;
        };
        let path = g.path().raw();
        if path.is_null() {
            return;
        }
        // SAFETY: builder and source path are live.
        unsafe {
            self.lib.sk.sk_pathbuilder_add_path(
                self.builder.raw(),
                path,
                sys::sk_path_add_mode_t_APPEND_SK_PATH_ADD_MODE,
            )
        };
    }

    fn fill_rule(&self) -> GeometryFillRule {
        self.fill_rule
    }

    fn set_fill_rule(&mut self, rule: GeometryFillRule) {
        self.set_rule_impl(rule);
    }

    fn build(&mut self) -> Arc<dyn Geometry> {
        self.build_impl()
    }
}
