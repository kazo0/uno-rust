//! Backend-neutral drawing seam: drawing session, command recorder, render record, shaders,
//! geometry and software render targets every renderer implements (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/
//!
//! No Skia type appears above this crate.

#![forbid(unsafe_code)]

use std::fmt;

pub mod color_filter;
pub mod command_recorder;
pub mod drawing_enums;
pub mod effect_filter;
pub mod drawing_factory;
pub mod drawing_session;
pub mod font;
pub mod font_file;
pub mod font_provider;
pub mod geometry;
pub mod graphics_context;
pub mod image;
pub mod image_encoder_decoder;
pub mod image_frames;
pub mod path_builder;
pub mod path_data;
pub mod render_record;
pub mod round_rectangle;
pub mod shader;
pub mod software_render_target;
pub mod stroke_style;

pub use color_filter::ColorFilter;
pub use command_recorder::CommandRecorder;
pub use effect_filter::{EffectFilter, EffectNode};
pub use drawing_enums::{
    BlendMode, ClipOp, GeometryCombineMode, GeometryFillRule, GradientTileMode, StrokeCap,
    StrokeJoin,
};
pub use drawing_factory::DrawingFactory;
pub use drawing_session::{
    Color, DrawingSession, IDENTITY_3X2, IDENTITY_4X4, Matrix3x2, Matrix4x4, PathInstance,
};
pub use font::{Font, FontFace, FontStretch, FontStyle, FontWeight};
pub use font_file::{ByteArrayFontFile, FontFile};
pub use font_provider::FontProvider;
pub use geometry::{Geometry, GeometryFactory};
pub use graphics_context::{
    GetProcAddressFn, GlDeviceContext, GlRenderTarget, GraphicsContext, GraphicsContextKind,
};
pub use image::{EdgeExtend, Image, ImageSampling};
pub use image_encoder_decoder::{
    ImageEncoderDecoder, MAX_ANIMATED_IMAGE_PIXELS, MAX_IMAGE_PIXELS, check_image_caps,
};
pub use image_frames::{FrameDecoder, FrameRule, ImageFrames};
pub use path_builder::{PathBuilder, PrimitiveGeometryBuilder};
pub use path_data::{PathCommand, PathData};
pub use render_record::RenderRecord;
pub use round_rectangle::RoundRect;
pub use shader::Shader;
pub use software_render_target::SoftwareRenderTarget;
pub use stroke_style::StrokeStyle;
pub use uno_types::{PointF, RectF, SizeF};

/// Errors produced at the drawing seam.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GfxError {
    /// A required native handle came back null.
    NullHandle(&'static str),
    /// A software render target size was zero or above the maximum.
    InvalidTargetSize { width: u32, height: u32 },
    /// The native library could not be loaded.
    LibraryLoad(String),
    /// PNG encoding failed.
    PngEncode,
    /// Image bytes could not be decoded (malformed, empty or zero-dimension).
    Decode,
    /// The size in the image header, or the size it is scaled to, exceeds `MAX_IMAGE_PIXELS`, or
    /// `MAX_ANIMATED_IMAGE_PIXELS` for an animated image (T-03-09).
    TooLarge,
    /// A gradient has no colours, or its number of positions is neither zero nor its number of colours.
    InvalidGradient,
}

impl fmt::Display for GfxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GfxError::NullHandle(what) => write!(f, "{what} returned null"),
            GfxError::InvalidTargetSize { width, height } => {
                write!(f, "invalid software render target size {width}x{height}")
            }
            GfxError::LibraryLoad(message) => write!(f, "cannot load libSkiaSharp: {message}"),
            GfxError::PngEncode => write!(f, "sk_pngencoder_encode failed"),
            GfxError::Decode => write!(f, "image could not be decoded"),
            GfxError::TooLarge => write!(f, "image header exceeds the decode caps"),
            GfxError::InvalidGradient => {
                write!(f, "a gradient needs colours, and one position for each colour or none at all")
            }
        }
    }
}

impl std::error::Error for GfxError {}
