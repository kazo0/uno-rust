//! `SkiaCommandRecorder`: a `CommandRecorder` drawing into an `sk_picture_recorder_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaCommandRecorder.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::{
    ClipOp, Color, ColorFilter, CommandRecorder, DrawingSession, EdgeExtend, EffectFilter, Font,
    Geometry, Image, ImageSampling, Matrix4x4, PathData, PathInstance, RenderRecord, RoundRect,
    Shader, StrokeJoin,
};
use uno_skia_sys as sys;
use uno_gfx::{PointF, RectF};

use crate::skia_drawing_session::SkiaDrawingSession;
use crate::skia_handles::{SkPicture, SkPictureRecorder, SkiaLibrary};
use crate::skia_render_record::SkiaRenderRecord;

pub(crate) struct SkiaCommandRecorder {
    session: SkiaDrawingSession,
    recorder: SkPictureRecorder,
    bounds: RectF,
}

impl SkiaCommandRecorder {
    pub(crate) fn new(
        lib: Arc<SkiaLibrary>,
        recorder: SkPictureRecorder,
        canvas: *mut sys::sk_canvas_t,
        bounds: RectF,
    ) -> Self {
        Self {
            session: SkiaDrawingSession::new(lib, canvas),
            recorder,
            bounds,
        }
    }

    pub(crate) fn session(&self) -> &SkiaDrawingSession {
        &self.session
    }
}

impl DrawingSession for SkiaCommandRecorder {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn total_matrix(&self) -> Matrix4x4 {
        self.session.total_matrix()
    }

    fn set_matrix(&mut self, matrix: &Matrix4x4) {
        self.session.set_matrix(matrix);
    }

    fn concat(&mut self, matrix: &Matrix4x4) {
        self.session.concat(matrix);
    }

    fn translate(&mut self, dx: f32, dy: f32) {
        self.session.translate(dx, dy);
    }

    fn scale(&mut self, sx: f32, sy: f32) {
        self.session.scale(sx, sy);
    }

    fn save(&mut self) -> i32 {
        self.session.save()
    }

    fn save_count(&self) -> i32 {
        self.session.save_count()
    }

    fn restore(&mut self) {
        self.session.restore();
    }

    fn restore_to_count(&mut self, count: i32) {
        self.session.restore_to_count(count);
    }

    fn save_layer(&mut self) {
        self.session.save_layer();
    }

    fn save_layer_alpha(&mut self, alpha: f32) {
        self.session.save_layer_alpha(alpha);
    }

    fn save_layer_color_filter(&mut self, filter: &dyn ColorFilter) {
        self.session.save_layer_color_filter(filter);
    }

    fn save_layer_effect(&mut self, filter: &dyn EffectFilter) {
        self.session.save_layer_effect(filter);
    }

    fn save_layer_mask(&mut self) {
        self.session.save_layer_mask();
    }

    fn draw_effect_backdrop(&mut self, filter: &dyn EffectFilter, opacity: f32) {
        self.session.draw_effect_backdrop(filter, opacity);
    }

    fn clip_rect(&mut self, rect: &RectF, operation: ClipOp) {
        self.session.clip_rect(rect, operation);
    }

    fn clip_round_rect(&mut self, round_rect: &RoundRect, operation: ClipOp) {
        self.session.clip_round_rect(round_rect, operation);
    }

    fn clip_path(&mut self, geometry: &dyn Geometry, operation: ClipOp) {
        self.session.clip_path(geometry, operation);
    }

    fn clip_path_data(&mut self, path: &PathData, operation: ClipOp) -> bool {
        self.session.clip_path_data(path, operation)
    }

    fn clear(&mut self, color: Color) {
        self.session.clear(color);
    }

    fn draw_rect_color(&mut self, rect: &RectF, color: Color) {
        self.session.draw_rect_color(rect, color);
    }

    fn draw_rect_shader(&mut self, rect: &RectF, shader: &dyn Shader) {
        self.session.draw_rect_shader(rect, shader);
    }

    fn draw_rounded_rect(&mut self, round_rect: &RoundRect, color: Color) {
        self.session.draw_rounded_rect(round_rect, color);
    }

    fn draw_rounded_rect_border(&mut self, outer: &RoundRect, inner: &RoundRect, color: Color) {
        self.session.draw_rounded_rect_border(outer, inner, color);
    }

    fn draw_path(&mut self, geometry: &dyn Geometry, color: Color) {
        self.session.draw_path(geometry, color);
    }

    fn draw_paths(&mut self, instances: &[PathInstance], color: Color) {
        self.session.draw_paths(instances, color);
    }

    fn stroke_path(
        &mut self,
        geometry: &dyn Geometry,
        color: Color,
        stroke_width: f32,
        join: StrokeJoin,
    ) {
        self.session.stroke_path(geometry, color, stroke_width, join);
    }

    fn draw_line(&mut self, p0: PointF, p1: PointF, color: Color, stroke_width: f32) {
        self.session.draw_line(p0, p1, color, stroke_width);
    }

    fn draw_shadow(
        &mut self,
        silhouette: &dyn Geometry,
        color: Color,
        sigma_x: f32,
        sigma_y: f32,
        additive: bool,
    ) {
        self.session
            .draw_shadow(silhouette, color, sigma_x, sigma_y, additive);
    }

    fn draw_glyph_run(
        &mut self,
        font: &dyn Font,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        color: Color,
    ) {
        self.session
            .draw_glyph_run(font, glyphs, positions, baseline_y, color);
    }

    fn stroke_glyph_run(
        &mut self,
        font: &dyn Font,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        color: Color,
        stroke_width: f32,
    ) {
        self.session
            .stroke_glyph_run(font, glyphs, positions, baseline_y, color, stroke_width);
    }

    fn draw_image(
        &mut self,
        image: &dyn Image,
        src: RectF,
        dst: RectF,
        sampling: ImageSampling,
        opacity: f32,
    ) {
        self.session.draw_image(image, src, dst, sampling, opacity);
    }

    fn draw_image_tiled(
        &mut self,
        image: &dyn Image,
        dst: RectF,
        extend_x: EdgeExtend,
        extend_y: EdgeExtend,
        opacity: f32,
    ) {
        self.session
            .draw_image_tiled(image, dst, extend_x, extend_y, opacity);
    }

    fn draw_image_nine_slice(
        &mut self,
        image: &dyn Image,
        center: RectF,
        dst: RectF,
        center_hollow: bool,
    ) {
        self.session
            .draw_image_nine_slice(image, center, dst, center_hollow);
    }
}

impl CommandRecorder for SkiaCommandRecorder {
    fn finish(self: Box<Self>) -> Arc<dyn RenderRecord> {
        let SkiaCommandRecorder {
            session,
            recorder,
            bounds,
        } = *self;
        let raw = recorder.end();
        let picture = SkPicture::from_raw(&session.lib, raw);
        drop(recorder);
        Arc::new(SkiaRenderRecord::new(picture, bounds))
    }
}
