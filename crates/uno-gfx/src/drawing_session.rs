//! `IDrawingSession`: immediate-mode, stateful drawing surface.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IDrawingSession.cs

use std::any::Any;
use std::sync::Arc;

use uno_types::{PointF, RectF};

use crate::color_filter::ColorFilter;
use crate::drawing_enums::{ClipOp, StrokeJoin};
use crate::effect_filter::EffectFilter;
use crate::font::Font;
use crate::geometry::Geometry;
use crate::image::{EdgeExtend, Image, ImageSampling};
use crate::path_data::PathData;
use crate::round_rectangle::RoundRect;
use crate::shader::Shader;

/// `#AARRGGBB`, Skia's `sk_color_t` (and Uno's `Windows.UI.Color` on the wire).
pub type Color = u32;

/// `System.Numerics.Matrix3x2`: `[M11, M12, M21, M22, M31, M32]`.
pub type Matrix3x2 = [f32; 6];

/// `System.Numerics.Matrix4x4` memory order (row-vector convention, translation in M41/M42).
pub type Matrix4x4 = [f32; 16];

pub const IDENTITY_3X2: Matrix3x2 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub const IDENTITY_4X4: Matrix4x4 = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// One placed instance of a shared geometry: the outline plus where to draw it.
#[derive(Clone)]
pub struct PathInstance {
    pub geometry: Arc<dyn Geometry>,
    pub offset: PointF,
}

pub trait DrawingSession: Any {
    fn as_any(&self) -> &dyn Any;

    /// The current total transform, from the drawing origin to the current coordinate space.
    fn total_matrix(&self) -> Matrix4x4;
    fn set_matrix(&mut self, matrix: &Matrix4x4);
    fn concat(&mut self, matrix: &Matrix4x4);
    fn translate(&mut self, dx: f32, dy: f32);
    fn scale(&mut self, sx: f32, sy: f32);

    /// Pushes the current state and returns the count to restore back to.
    fn save(&mut self) -> i32;
    fn save_count(&self) -> i32;
    fn restore(&mut self);
    fn restore_to_count(&mut self, count: i32);

    /// Begins a plain offscreen layer.
    fn save_layer(&mut self);
    /// Begins an offscreen layer whose content is modulated by `alpha` on restore.
    fn save_layer_alpha(&mut self, alpha: f32);
    /// Begins an offscreen layer composited through `filter` (Uno `SaveLayer(IColorFilter)`).
    fn save_layer_color_filter(&mut self, filter: &dyn ColorFilter);
    /// Begins an offscreen layer whose content is filtered by `effect` (Uno `SaveLayer(IEffectFilter)`).
    fn save_layer_effect(&mut self, filter: &dyn EffectFilter);
    /// Begins an offscreen layer composited with `DstIn` (Uno `SaveLayerMask`).
    fn save_layer_mask(&mut self);

    fn clip_rect(&mut self, rect: &RectF, operation: ClipOp);
    fn clip_round_rect(&mut self, round_rect: &RoundRect, operation: ClipOp);
    fn clip_path(&mut self, geometry: &dyn Geometry, operation: ClipOp);
    /// Applies a clip from backend-neutral plain path data (a frame snapshot's clip path).
    /// Returns true when the session applied the clip; backends that cannot rebuild paths from
    /// data return false.
    fn clip_path_data(&mut self, path: &PathData, operation: ClipOp) -> bool {
        let _ = (path, operation);
        false
    }

    fn clear(&mut self, color: Color);

    /// Fills `rect` with a solid `color` (bake any opacity into its alpha).
    fn draw_rect_color(&mut self, rect: &RectF, color: Color);
    /// Fills `rect` with `shader` (which carries its own alpha).
    fn draw_rect_shader(&mut self, rect: &RectF, shader: &dyn Shader);
    fn draw_rounded_rect(&mut self, round_rect: &RoundRect, color: Color);
    fn draw_rounded_rect_border(&mut self, outer: &RoundRect, inner: &RoundRect, color: Color);
    fn draw_path(&mut self, geometry: &dyn Geometry, color: Color);
    /// Fills a whole run of placed geometries in one call, all in `color`.
    fn draw_paths(&mut self, instances: &[PathInstance], color: Color);
    fn stroke_path(
        &mut self,
        geometry: &dyn Geometry,
        color: Color,
        stroke_width: f32,
        join: StrokeJoin,
    );
    fn draw_line(&mut self, p0: PointF, p1: PointF, color: Color, stroke_width: f32);

    /// Draws `silhouette` filled with `color` and blurred by the per-axis sigmas; `additive`
    /// selects `Plus` over `SrcOver` blending (Uno `DrawShadow`).
    fn draw_shadow(
        &mut self,
        silhouette: &dyn Geometry,
        color: Color,
        sigma_x: f32,
        sigma_y: f32,
        additive: bool,
    );

    /// Fills a positioned glyph run with `color`; `baseline_y` is the run's baseline.
    fn draw_glyph_run(
        &mut self,
        font: &dyn Font,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        color: Color,
    );
    /// Strokes a positioned glyph run with `stroke_width` and `color`.
    fn stroke_glyph_run(
        &mut self,
        font: &dyn Font,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        color: Color,
        stroke_width: f32,
    );

    /// Draws the `src` region of `image` into `dst`, sampled per `sampling`, modulated by `opacity`.
    fn draw_image(
        &mut self,
        image: &dyn Image,
        src: RectF,
        dst: RectF,
        sampling: ImageSampling,
        opacity: f32,
    );
    /// Tiles `image` across `dst`, extending past its own rect per `extend_x`/`extend_y`.
    fn draw_image_tiled(
        &mut self,
        image: &dyn Image,
        dst: RectF,
        extend_x: EdgeExtend,
        extend_y: EdgeExtend,
        opacity: f32,
    );
    /// Draws `image` as a nine-slice with `center` (image pixels) stretched across `dst`'s centre;
    /// `center_hollow` clips the centre slice out (Uno's `DrawImageNineSlice` flag semantics).
    fn draw_image_nine_slice(
        &mut self,
        image: &dyn Image,
        center: RectF,
        dst: RectF,
        center_hollow: bool,
    );

    /// Applies `filter` to the current surface content as an effect-brush backdrop, modulated by
    /// `opacity` (Uno `DrawEffectBackdrop`: a backdrop save layer restored at once).
    fn draw_effect_backdrop(&mut self, filter: &dyn EffectFilter, opacity: f32);
}
