//! `IDrawingFactory`: entry point for a pluggable 2D drawing backend.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IDrawingFactory.cs

use std::sync::Arc;

use uno_types::{PointF, RectF};

use crate::command_recorder::CommandRecorder;
use crate::drawing_enums::GradientTileMode;
use crate::drawing_session::{Color, Matrix3x2};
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
    fn create_linear_gradient_shader(
        &self,
        start: PointF,
        end: PointF,
        colors: &[Color],
        color_positions: &[f32],
        tile_mode: GradientTileMode,
        local_matrix: &Matrix3x2,
    ) -> Result<Arc<dyn Shader>, GfxError>;

    /// Creates a radial-gradient shader with per-axis radius and a possibly-offset origin.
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
}
