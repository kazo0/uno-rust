//! `IDrawingFactory`: entry point for a pluggable 2D drawing backend.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IDrawingFactory.cs

use std::sync::Arc;

use uno_types::{PointF, RectF};

use crate::color_filter::ColorFilter;
use crate::command_recorder::CommandRecorder;
use crate::drawing_enums::GradientTileMode;
use crate::drawing_session::{Color, Matrix3x2};
use crate::effect_filter::{EffectFilter, EffectNode};
use crate::geometry::GeometryFactory;
use crate::image_encoder_decoder::ImageEncoderDecoder;
use crate::shader::Shader;
use crate::software_render_target::SoftwareRenderTarget;
use crate::GfxError;

pub trait DrawingFactory {
    /// Begins a recording — the session the render cycle records into.
    fn create_recording(&self, bounds: &RectF) -> Result<Box<dyn CommandRecorder>, GfxError>;

    /// Creates a CPU raster target that can be drawn into and read back.
    fn create_software_target(
        &self,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn SoftwareRenderTarget>, GfxError>;

    /// Creates a linear-gradient shader in the current coordinate space.
    ///
    /// `color_positions` has one position for each colour, or is empty for evenly spaced colours.
    /// Any other number of positions, or no colours, is `GfxError::InvalidGradient`.
    fn create_linear_gradient_shader(
        &self,
        start: PointF,
        end: PointF,
        colors: &[Color],
        color_positions: &[f32],
        tile_mode: GradientTileMode,
        local_matrix: &Matrix3x2,
    ) -> Result<Arc<dyn Shader>, GfxError>;

    /// Creates a radial-gradient shader with per-axis radius and a possibly-offset origin. The rule
    /// for `colors` and `color_positions` is that of `create_linear_gradient_shader`.
    #[allow(clippy::too_many_arguments)]
    fn create_radial_gradient_shader(
        &self,
        center: PointF,
        gradient_origin: PointF,
        radius_x: f32,
        radius_y: f32,
        colors: &[Color],
        color_positions: &[f32],
        tile_mode: GradientTileMode,
        local_matrix: &Matrix3x2,
    ) -> Result<Arc<dyn Shader>, GfxError>;

    /// Creates the backend's geometry factory.
    fn geometry_factory(&self) -> Box<dyn GeometryFactory>;

    /// Creates the backend's image codec (`IImageEncoderDecoder`), bound to the same native library.
    fn create_image_decoder(&self) -> Box<dyn ImageEncoderDecoder>;

    /// Creates a color filter that recolors the source to `color` keeping its coverage (`SrcIn`).
    fn create_tint_color_filter(&self, color: Color) -> Result<Arc<dyn ColorFilter>, GfxError>;

    /// Creates a color filter from a 4x5 row-major color matrix.
    fn create_color_matrix_color_filter(
        &self,
        matrix: &[f32; 20],
    ) -> Result<Arc<dyn ColorFilter>, GfxError>;

    /// Fuses a neutral `EffectNode` tree into one backend effect filter. `None` when the backend
    /// cannot realize the tree (Uno's `CreateEffectFilter` returns null for the same graphs).
    fn create_effect_filter(
        &self,
        tree: &EffectNode,
        bounds: &RectF,
    ) -> Option<Arc<dyn EffectFilter>>;

    /// Creates a drop-shadow filter (offset + blur + colour) used via `save_layer_effect`.
    fn create_drop_shadow_filter(
        &self,
        dx: f32,
        dy: f32,
        sigma_x: f32,
        sigma_y: f32,
        color: Color,
    ) -> Result<Arc<dyn EffectFilter>, GfxError>;
}
