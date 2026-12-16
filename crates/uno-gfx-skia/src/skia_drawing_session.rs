//! `SkiaDrawingSession`: a `DrawingSession` over one `sk_canvas_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaDrawingSession.cs

use std::any::Any;
use std::ptr::null;
use std::sync::Arc;

use uno_gfx::{
    ClipOp, Color, DrawingSession, Geometry, Matrix4x4, PathCommand, PathData, PathInstance,
    PointF, RectF, RoundRect, Shader, StrokeJoin,
};
use uno_skia_sys as sys;
use uno_skia_sys::SkiaSharp;

use crate::skia_geometry_factory::skia_geometry;
use crate::skia_handles::{
    fill_paint, layer_alpha_paint, shader_paint, sk_clip_op, sk_fill_rule, sk_rect,
    sk_stroke_join, stroke_paint, translate_matrix, SkPath, SkPathBuilder, SkRRect, SkiaLibrary,
};
use crate::skia_shader::skia_shader;

pub(crate) struct SkiaDrawingSession {
    pub(crate) lib: Arc<SkiaLibrary>,
    canvas: *mut sys::sk_canvas_t,
}

impl SkiaDrawingSession {
    pub(crate) fn new(lib: Arc<SkiaLibrary>, canvas: *mut sys::sk_canvas_t) -> Self {
        Self { lib, canvas }
    }

    fn sk(&self) -> &SkiaSharp {
        &self.lib.sk
    }

    /// Draws a finished picture onto this session's canvas (SkiaRenderRecord::Replay).
    pub(crate) fn replay_picture(&self, picture: *mut sys::sk_picture_t) {
        if picture.is_null() {
            return;
        }
        // SAFETY: canvas and picture are live; a null matrix/paint means "use identity/default".
        unsafe {
            self.sk()
                .sk_canvas_draw_picture(self.canvas, picture, null(), null());
        }
    }
}

impl DrawingSession for SkiaDrawingSession {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn total_matrix(&self) -> Matrix4x4 {
        let mut m = [0f32; 16];
        // SAFETY: canvas is live; m is a 16-float buffer with sk_matrix44_t's layout.
        unsafe {
            self.sk()
                .sk_canvas_get_matrix(self.canvas, m.as_mut_ptr().cast());
        }
        m
    }

    fn set_matrix(&mut self, matrix: &Matrix4x4) {
        // SAFETY: canvas is live; matrix is 16 contiguous f32 matching sk_matrix44_t.
        unsafe {
            self.sk()
                .sk_canvas_set_matrix(self.canvas, matrix.as_ptr().cast());
        }
    }

    fn concat(&mut self, matrix: &Matrix4x4) {
        // SAFETY: canvas is live; matrix is 16 contiguous f32 matching sk_matrix44_t.
        unsafe {
            self.sk()
                .sk_canvas_concat(self.canvas, matrix.as_ptr().cast());
        }
    }

    fn translate(&mut self, dx: f32, dy: f32) {
        // SAFETY: canvas is live.
        unsafe { self.sk().sk_canvas_translate(self.canvas, dx, dy) };
    }

    fn scale(&mut self, sx: f32, sy: f32) {
        // SAFETY: canvas is live.
        unsafe { self.sk().sk_canvas_scale(self.canvas, sx, sy) };
    }

    fn save(&mut self) -> i32 {
        // SAFETY: canvas is live.
        unsafe { self.sk().sk_canvas_save(self.canvas) }
    }

    fn save_count(&self) -> i32 {
        // SAFETY: canvas is live.
        unsafe { self.sk().sk_canvas_get_save_count(self.canvas) }
    }

    fn restore(&mut self) {
        // SAFETY: canvas is live.
        unsafe { self.sk().sk_canvas_restore(self.canvas) };
    }

    fn restore_to_count(&mut self, count: i32) {
        // SAFETY: canvas is live; count is a save count previously returned by this canvas.
        unsafe { self.sk().sk_canvas_restore_to_count(self.canvas, count) };
    }

    fn save_layer(&mut self) {
        // SAFETY: canvas is live; null bounds and paint mean a full-canvas plain layer.
        unsafe { self.sk().sk_canvas_save_layer(self.canvas, null(), null()) };
    }

    fn save_layer_alpha(&mut self, alpha: f32) {
        let Ok(paint) = layer_alpha_paint(&self.lib, alpha) else {
            return;
        };
        // SAFETY: canvas and paint are live; paint carries the layer opacity.
        unsafe {
            self.sk()
                .sk_canvas_save_layer(self.canvas, null(), paint.raw())
        };
    }

    fn clip_rect(&mut self, rect: &RectF, operation: ClipOp) {
        let r = sk_rect(rect);
        // SAFETY: canvas is live; r is a valid rect for the call.
        unsafe {
            self.sk().sk_canvas_clip_rect_with_operation(
                self.canvas,
                &r,
                sk_clip_op(operation),
                true,
            )
        };
    }

    fn clip_round_rect(&mut self, round_rect: &RoundRect, operation: ClipOp) {
        let Ok(rr) = SkRRect::from_round_rect(&self.lib, round_rect) else {
            return;
        };
        // SAFETY: canvas and rrect are live.
        unsafe {
            self.sk().sk_canvas_clip_rrect_with_operation(
                self.canvas,
                rr.raw(),
                sk_clip_op(operation),
                true,
            )
        };
    }

    fn clip_path(&mut self, geometry: &dyn Geometry, operation: ClipOp) {
        let Some(g) = skia_geometry(geometry) else {
            return;
        };
        let path = g.path().raw();
        if path.is_null() {
            return;
        }
        // SAFETY: canvas and path are live.
        unsafe {
            self.sk().sk_canvas_clip_path_with_operation(
                self.canvas,
                path,
                sk_clip_op(operation),
                true,
            )
        };
    }

    fn clip_path_data(&mut self, path: &PathData, operation: ClipOp) -> bool {
        let Ok(builder) = SkPathBuilder::new(&self.lib) else {
            return false;
        };
        // SAFETY: builder is live; the fill type and every verb call are valid on it.
        unsafe {
            let sk = self.sk();
            sk.sk_pathbuilder_set_filltype(builder.raw(), sk_fill_rule(path.fill_rule));
            for command in &path.commands {
                match *command {
                    PathCommand::MoveTo(p) => sk.sk_pathbuilder_move_to(builder.raw(), p.x, p.y),
                    PathCommand::LineTo(p) => sk.sk_pathbuilder_line_to(builder.raw(), p.x, p.y),
                    PathCommand::CubicTo {
                        control1,
                        control2,
                        end,
                    } => sk.sk_pathbuilder_cubic_to(
                        builder.raw(),
                        control1.x,
                        control1.y,
                        control2.x,
                        control2.y,
                        end.x,
                        end.y,
                    ),
                    PathCommand::QuadraticTo { control, end } => sk.sk_pathbuilder_quad_to(
                        builder.raw(),
                        control.x,
                        control.y,
                        end.x,
                        end.y,
                    ),
                    PathCommand::ArcTo {
                        radius,
                        rotation_angle,
                        is_large_arc,
                        clockwise,
                        end,
                    } => {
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
                        sk.sk_pathbuilder_arc_to(
                            builder.raw(),
                            radius.x,
                            radius.y,
                            rotation_angle,
                            large_arc,
                            sweep,
                            end.x,
                            end.y,
                        )
                    }
                    PathCommand::Close => sk.sk_pathbuilder_close(builder.raw()),
                }
            }
        }
        let Some(path) = SkPath::from_raw(&self.lib, builder.detach()) else {
            return false;
        };
        // SAFETY: canvas and path are live.
        unsafe {
            self.sk().sk_canvas_clip_path_with_operation(
                self.canvas,
                path.raw(),
                sk_clip_op(operation),
                true,
            )
        };
        true
    }

    fn clear(&mut self, color: Color) {
        // SAFETY: canvas is live.
        unsafe { self.sk().sk_canvas_clear(self.canvas, color) };
    }

    fn draw_rect_color(&mut self, rect: &RectF, color: Color) {
        let Ok(paint) = fill_paint(&self.lib, color) else {
            return;
        };
        let r = sk_rect(rect);
        // SAFETY: canvas, paint and rect are live for the call.
        unsafe {
            self.sk().sk_canvas_draw_rect(self.canvas, &r, paint.raw());
        }
    }

    fn draw_rect_shader(&mut self, rect: &RectF, shader: &dyn Shader) {
        let Some(shader) = skia_shader(shader) else {
            return;
        };
        let Ok(paint) = shader_paint(&self.lib, shader.raw()) else {
            return;
        };
        let r = sk_rect(rect);
        // SAFETY: canvas, paint and rect are live; the paint holds a reference to the shader.
        unsafe {
            self.sk().sk_canvas_draw_rect(self.canvas, &r, paint.raw());
        }
    }

    fn draw_rounded_rect(&mut self, round_rect: &RoundRect, color: Color) {
        let Ok(rr) = SkRRect::from_round_rect(&self.lib, round_rect) else {
            return;
        };
        let Ok(paint) = fill_paint(&self.lib, color) else {
            return;
        };
        // SAFETY: canvas, paint and rrect are live.
        unsafe {
            self.sk().sk_canvas_draw_rrect(self.canvas, rr.raw(), paint.raw());
        }
    }

    fn draw_rounded_rect_border(&mut self, outer: &RoundRect, inner: &RoundRect, color: Color) {
        let Ok(outer_rr) = SkRRect::from_round_rect(&self.lib, outer) else {
            return;
        };
        let Ok(inner_rr) = SkRRect::from_round_rect(&self.lib, inner) else {
            return;
        };
        let Ok(paint) = fill_paint(&self.lib, color) else {
            return;
        };
        // SAFETY: canvas, paint and both rrects are live; the save/restore pair is balanced.
        unsafe {
            let sk = self.sk();
            sk.sk_canvas_save(self.canvas);
            sk.sk_canvas_clip_rrect_with_operation(
                self.canvas,
                inner_rr.raw(),
                sys::sk_clipop_t_DIFFERENCE_SK_CLIPOP,
                true,
            );
            sk.sk_canvas_draw_rrect(self.canvas, outer_rr.raw(), paint.raw());
            sk.sk_canvas_restore(self.canvas);
        }
    }

    fn draw_path(&mut self, geometry: &dyn Geometry, color: Color) {
        let Some(g) = skia_geometry(geometry) else {
            return;
        };
        let path = g.path().raw();
        if path.is_null() {
            return;
        }
        let Ok(paint) = fill_paint(&self.lib, color) else {
            return;
        };
        // SAFETY: canvas, paint and path are live.
        unsafe {
            self.sk().sk_canvas_draw_path(self.canvas, path, paint.raw());
        }
    }

    fn draw_paths(&mut self, instances: &[PathInstance], color: Color) {
        if instances.is_empty() {
            return;
        }
        if instances.len() == 1 {
            let only = &instances[0];
            self.save();
            self.translate(only.offset.x, only.offset.y);
            self.draw_path(only.geometry.as_ref(), color);
            self.restore();
            return;
        }

        let fill_rule = instances[0].geometry.fill_rule();
        let uniform = instances[1..]
            .iter()
            .all(|instance| instance.geometry.fill_rule() == fill_rule);
        if !uniform {
            for instance in instances {
                self.save();
                self.translate(instance.offset.x, instance.offset.y);
                self.draw_path(instance.geometry.as_ref(), color);
                self.restore();
            }
            return;
        }

        let Ok(builder) = SkPathBuilder::new(&self.lib) else {
            return;
        };
        let Ok(paint) = fill_paint(&self.lib, color) else {
            return;
        };
        let merged = {
            // SAFETY: builder, paint and every geometry path are live for the block.
            unsafe {
                let sk = self.sk();
                sk.sk_pathbuilder_set_filltype(builder.raw(), sk_fill_rule(fill_rule));
                for instance in instances {
                    let Some(g) = skia_geometry(instance.geometry.as_ref()) else {
                        continue;
                    };
                    let path = g.path().raw();
                    if path.is_null() {
                        continue;
                    }
                    let mut matrix = translate_matrix(instance.offset.x, instance.offset.y);
                    sk.sk_pathbuilder_add_path_matrix(
                        builder.raw(),
                        path,
                        &mut matrix,
                        sys::sk_path_add_mode_t_APPEND_SK_PATH_ADD_MODE,
                    );
                }
                builder.detach()
            }
        };
        let Some(merged) = SkPath::from_raw(&self.lib, merged) else {
            return;
        };
        // SAFETY: canvas, paint and the merged path are live.
        unsafe {
            self.sk()
                .sk_canvas_draw_path(self.canvas, merged.raw(), paint.raw());
        }
    }

    fn stroke_path(
        &mut self,
        geometry: &dyn Geometry,
        color: Color,
        stroke_width: f32,
        join: StrokeJoin,
    ) {
        let Some(g) = skia_geometry(geometry) else {
            return;
        };
        let path = g.path().raw();
        if path.is_null() {
            return;
        }
        let Ok(paint) = stroke_paint(&self.lib, color, stroke_width) else {
            return;
        };
        // SAFETY: canvas, paint and path are live.
        unsafe {
            let sk = self.sk();
            sk.sk_paint_set_stroke_join(paint.raw(), sk_stroke_join(join));
            sk.sk_canvas_draw_path(self.canvas, path, paint.raw());
        }
    }

    fn draw_line(&mut self, p0: PointF, p1: PointF, color: Color, stroke_width: f32) {
        let Ok(paint) = stroke_paint(&self.lib, color, stroke_width) else {
            return;
        };
        // SAFETY: canvas and paint are live.
        unsafe {
            self.sk()
                .sk_canvas_draw_line(self.canvas, p0.x, p0.y, p1.x, p1.y, paint.raw());
        }
    }
}
