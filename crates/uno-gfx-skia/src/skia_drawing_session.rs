//! `SkiaDrawingSession`: a `DrawingSession` over one `sk_canvas_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaDrawingSession.cs

use std::any::Any;
use std::ptr::{null, null_mut};
use std::sync::Arc;

use uno_gfx::{
    ClipOp, Color, ColorFilter, DrawingSession, EdgeExtend, EffectFilter, Font, Geometry, Image,
    ImageSampling, Matrix4x4, PathCommand, PathData, PathInstance, PointF, RectF, RoundRect,
    Shader, StrokeJoin,
};
use uno_skia_sys as sys;
use uno_skia_sys::SkiaSharp;

use crate::skia_color_filter::SkiaColorFilter;
use crate::skia_effect_filter::SkiaEffectFilter;
use crate::skia_font::SkiaFont;
use crate::skia_geometry_factory::skia_geometry;
use crate::skia_handles::{
    fill_paint, image_paint, layer_alpha_paint, layer_color_filter_paint, layer_effect_paint,
    mask_layer_paint, shader_paint, sk_clip_op, sk_edge_extend, sk_fill_rule, sk_matrix, sk_rect,
    sk_rect_ltrb, sk_sampling, sk_stroke_join, stroke_paint, translate_matrix, SkPath,
    SkPathBuilder, SkPaint, SkRRect, SkTextBlobBuilder, SkiaLibrary,
};
use crate::skia_image::SkiaImage;
use crate::skia_shader::skia_shader;

/// The Skia image to draw for `image`: the decoder's own `SkiaImage`, or an in-process image
/// (`uno-imaging`'s EXIF-oriented or decode-size-scaled frames) uploaded from its pixels into
/// `uploaded`. The `Image` contract gives every image its BGRA8888 premultiplied pixels, so none
/// is skipped.
// ponytail: an in-process image is uploaded on every draw; cache the upload per image if
// repaints of such images show up in a profile.
fn skia_image<'a>(
    lib: &Arc<SkiaLibrary>,
    image: &'a dyn Image,
    uploaded: &'a mut Option<SkiaImage>,
) -> Option<&'a SkiaImage> {
    if let Some(skia) = image.as_any().downcast_ref::<SkiaImage>() {
        return Some(skia);
    }
    let width = i32::try_from(image.width()).ok()?;
    let height = i32::try_from(image.height()).ok()?;
    *uploaded = Some(SkiaImage::from_pixels(lib, &image.read_pixels(), width, height).ok()?);
    uploaded.as_ref()
}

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

    fn save_layer_color_filter(&mut self, filter: &dyn ColorFilter) {
        let Some(filter) = filter.as_any().downcast_ref::<SkiaColorFilter>() else {
            return;
        };
        let Ok(paint) = layer_color_filter_paint(&self.lib, filter.raw()) else {
            return;
        };
        // SAFETY: canvas and paint are live; the paint refs the color filter.
        unsafe {
            self.sk()
                .sk_canvas_save_layer(self.canvas, null(), paint.raw())
        };
    }

    fn save_layer_effect(&mut self, filter: &dyn EffectFilter) {
        let Some(filter) = filter.as_any().downcast_ref::<SkiaEffectFilter>() else {
            return;
        };
        let Ok(paint) = layer_effect_paint(&self.lib, filter.raw()) else {
            return;
        };
        // SAFETY: canvas and paint are live; the paint refs the image filter.
        unsafe {
            self.sk()
                .sk_canvas_save_layer(self.canvas, null(), paint.raw())
        };
    }

    fn draw_effect_backdrop(&mut self, filter: &dyn EffectFilter, opacity: f32) {
        let Some(filter) = filter.as_any().downcast_ref::<SkiaEffectFilter>() else {
            return;
        };
        // Uno: `SKCanvasSaveLayerRec { Backdrop = filter }` with a white paint carrying the opacity
        // when it is below 1, then an immediate restore.
        let paint = if opacity < 1.0 {
            match layer_alpha_paint(&self.lib, opacity) {
                Ok(paint) => Some(paint),
                Err(_) => return,
            }
        } else {
            None
        };
        let rec = sys::sk_canvas_savelayerrec_t {
            fBounds: null_mut(),
            fPaint: paint.as_ref().map_or(null_mut(), |paint| paint.raw()),
            fBackdrop: filter.raw(),
            fFlags: 0,
        };
        // SAFETY: canvas, filter and the optional paint are live for the call; Skia refs the
        // backdrop filter while the layer exists and the restore ends it before they drop.
        unsafe {
            self.sk().sk_canvas_save_layer_rec(self.canvas, &rec);
            self.sk().sk_canvas_restore(self.canvas);
        }
    }

    fn save_layer_mask(&mut self) {
        let Ok(paint) = mask_layer_paint(&self.lib) else {
            return;
        };
        // SAFETY: canvas and paint are live; paint carries the DstIn blend mode.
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

    fn draw_shadow(
        &mut self,
        silhouette: &dyn Geometry,
        color: Color,
        sigma_x: f32,
        sigma_y: f32,
        additive: bool,
    ) {
        let Some(g) = skia_geometry(silhouette) else {
            return;
        };
        let path = g.path().raw();
        if path.is_null() {
            return;
        }
        let Ok(paint) = SkPaint::new(&self.lib) else {
            return;
        };
        // SAFETY: canvas, paint and path are live for the call; every mask/image filter created
        // here is unref'd after the draw that used it.
        unsafe {
            let sk = self.sk();
            sk.sk_paint_reset(paint.raw());
            sk.sk_paint_set_style(paint.raw(), sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
            sk.sk_paint_set_color(paint.raw(), color);
            sk.sk_paint_set_antialias(paint.raw(), true);
            sk.sk_paint_set_blendmode(
                paint.raw(),
                if additive {
                    sys::sk_blendmode_t_PLUS_SK_BLENDMODE
                } else {
                    sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE
                },
            );

            let blur = |sigma: f32| {
                sk.sk_maskfilter_new_blur(sys::sk_blurstyle_t_NORMAL_SK_BLUR_STYLE, sigma)
            };
            if sigma_x == sigma_y || (sigma_x <= 0.0 && sigma_y <= 0.0) {
                let mask = if sigma_x > 0.0 {
                    blur(sigma_x)
                } else {
                    null_mut()
                };
                sk.sk_paint_set_maskfilter(paint.raw(), mask);
                sk.sk_canvas_draw_path(self.canvas, path, paint.raw());
                if !mask.is_null() {
                    sk.sk_maskfilter_unref(mask);
                }
            } else if sigma_x <= 0.0 || sigma_y <= 0.0 {
                // The CTM trick below cannot express a zero sigma on one axis, so use an image
                // filter, whose sigmas are independent.
                let filter = sk.sk_imagefilter_new_blur(
                    sigma_x.max(0.0),
                    sigma_y.max(0.0),
                    sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE,
                    null(),
                    null(),
                );
                sk.sk_paint_set_imagefilter(paint.raw(), filter);
                sk.sk_canvas_draw_path(self.canvas, path, paint.raw());
                sk.sk_paint_set_imagefilter(paint.raw(), null_mut());
                if !filter.is_null() {
                    sk.sk_imagefilter_unref(filter);
                }
            } else {
                // Anisotropic blur via respectCTM: the mask blur (isotropic, sigma = sigmaX) is
                // scaled by the CTM per axis; pre-scaling the path Y by the inverse cancels the
                // visual stretch.
                let mask = blur(sigma_x);
                sk.sk_paint_set_maskfilter(paint.raw(), mask);
                let ratio = sigma_y / sigma_x;
                sk.sk_canvas_save(self.canvas);
                sk.sk_canvas_scale(self.canvas, 1.0, ratio);
                let scaled = sk.sk_path_new();
                let matrix = sk_matrix(&[1.0, 0.0, 0.0, 1.0 / ratio, 0.0, 0.0]);
                sk.sk_path_transform_to_dest(path, &matrix, scaled);
                sk.sk_canvas_draw_path(self.canvas, scaled, paint.raw());
                sk.sk_path_delete(scaled);
                sk.sk_canvas_restore(self.canvas);
                if !mask.is_null() {
                    sk.sk_maskfilter_unref(mask);
                }
            }
        }
    }

    fn draw_glyph_run(
        &mut self,
        font: &dyn Font,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        color: Color,
    ) {
        // Uno falls back to GlyphRunRenderer (outlines) for non-Skia fonts; this seam only carries
        // Skia fonts, so a foreign backend's font draws nothing here.
        let Some(skia_font) = font.as_any().downcast_ref::<SkiaFont>() else {
            return;
        };
        let Ok(paint) = fill_paint(&self.lib, color) else {
            return;
        };
        self.draw_text_blob(skia_font, glyphs, positions, baseline_y, paint.raw());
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
        let Some(skia_font) = font.as_any().downcast_ref::<SkiaFont>() else {
            return;
        };
        let Ok(paint) = stroke_paint(&self.lib, color, stroke_width) else {
            return;
        };
        self.draw_text_blob(skia_font, glyphs, positions, baseline_y, paint.raw());
    }

    fn draw_image(
        &mut self,
        image: &dyn Image,
        src: RectF,
        dst: RectF,
        sampling: ImageSampling,
        opacity: f32,
    ) {
        let mut uploaded = None;
        let Some(skia) = skia_image(&self.lib, image, &mut uploaded) else {
            return;
        };
        let Ok(paint) = image_paint(&self.lib, opacity) else {
            return;
        };
        let src = sk_rect(&src);
        let dst = sk_rect(&dst);
        let sampling = sk_sampling(sampling);
        // SAFETY: canvas, image, paint and rects are live for the call.
        unsafe {
            self.sk().sk_canvas_draw_image_rect(
                self.canvas,
                skia.raw(),
                &src,
                &dst,
                &sampling,
                paint.raw(),
            );
        }
    }

    fn draw_image_tiled(
        &mut self,
        image: &dyn Image,
        dst: RectF,
        extend_x: EdgeExtend,
        extend_y: EdgeExtend,
        opacity: f32,
    ) {
        let mut uploaded = None;
        let Some(skia) = skia_image(&self.lib, image, &mut uploaded) else {
            return;
        };
        // Anchored at the destination origin so the repeat unit lands on whole texels.
        let local = translate_matrix(dst.x, dst.y);
        let sampling = sk_sampling(ImageSampling::Linear);
        // SAFETY: image is live; local matrix and sampling options are valid.
        let shader = unsafe {
            self.sk().sk_image_make_shader(
                skia.raw(),
                sk_edge_extend(extend_x),
                sk_edge_extend(extend_y),
                &sampling,
                &local,
            )
        };
        if shader.is_null() {
            return;
        }
        let Ok(paint) = image_paint(&self.lib, opacity) else {
            // SAFETY: shader is a live reference we own.
            unsafe { self.sk().sk_shader_unref(shader) };
            return;
        };
        let dst_rect = sk_rect(&dst);
        // SAFETY: canvas, paint, shader and rect are live; the paint refs the shader and we unref
        // our own reference once.
        unsafe {
            let sk = self.sk();
            sk.sk_paint_set_shader(paint.raw(), shader);
            sk.sk_canvas_draw_rect(self.canvas, &dst_rect, paint.raw());
            sk.sk_shader_unref(shader);
        }
    }

    fn draw_image_nine_slice(
        &mut self,
        image: &dyn Image,
        center: RectF,
        dst: RectF,
        center_hollow: bool,
    ) {
        let mut uploaded = None;
        let Some(skia) = skia_image(&self.lib, image, &mut uploaded) else {
            return;
        };
        let Ok(paint) = image_paint(&self.lib, 1.0) else {
            return;
        };
        let center = sys::sk_irect_t {
            left: center.x as i32,
            top: center.y as i32,
            right: (center.x + center.width) as i32,
            bottom: (center.y + center.height) as i32,
        };
        let dst_rect = sk_rect(&dst);
        // SKCanvas.DrawImageNinePatch's filter mode (SPIKE-01 scene cell 30; Uno passes the same
        // center slice and destination rects).
        let mode = sys::sk_filter_mode_t_NEAREST_SK_FILTER_MODE;
        // SAFETY: canvas, image and paint are live; the save/restore pair is balanced.
        unsafe {
            let sk = self.sk();
            if center_hollow {
                sk.sk_canvas_save(self.canvas);
                // Uno clips the center slice rect (image pixels) in canvas space, as written
                // (Phase 1 Uno-as-written finding, SCENE.md cells 11/40/30).
                let clip = sk_rect_ltrb(
                    center.left as f32,
                    center.top as f32,
                    center.right as f32,
                    center.bottom as f32,
                );
                sk.sk_canvas_clip_rect_with_operation(
                    self.canvas,
                    &clip,
                    sys::sk_clipop_t_DIFFERENCE_SK_CLIPOP,
                    true,
                );
                sk.sk_canvas_draw_image_nine(
                    self.canvas,
                    skia.raw(),
                    &center,
                    &dst_rect,
                    mode,
                    paint.raw(),
                );
                sk.sk_canvas_restore(self.canvas);
            } else {
                sk.sk_canvas_draw_image_nine(
                    self.canvas,
                    skia.raw(),
                    &center,
                    &dst_rect,
                    mode,
                    paint.raw(),
                );
            }
        }
    }
}

impl SkiaDrawingSession {
    /// Uno's `DrawTextBlob`: one positioned text-blob run drawn at `(0, baseline_y)`.
    fn draw_text_blob(
        &self,
        font: &SkiaFont,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        paint: *const sys::sk_paint_t,
    ) {
        if glyphs.is_empty() || glyphs.len() != positions.len() {
            return;
        }
        let Ok(builder) = SkTextBlobBuilder::new(&self.lib) else {
            return;
        };
        let blob = builder.build_positioned_run(font.raw_font(), glyphs, positions);
        if !blob.is_null() {
            // SAFETY: canvas, blob and paint are live for the call; the blob is unref'd once.
            unsafe {
                let sk = self.sk();
                sk.sk_canvas_draw_text_blob(self.canvas, blob, 0.0, baseline_y, paint);
                sk.sk_textblob_unref(blob);
            }
        }
    }
}
