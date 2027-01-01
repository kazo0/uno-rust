//! `SkiaDrawingFactory`: the libSkiaSharp-backed `DrawingFactory`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaDrawingFactory.cs

use std::ffi::OsStr;
use std::ptr::null;
use std::sync::Arc;

use uno_gfx::{
    Color, ColorFilter, CommandRecorder, DrawingFactory, EffectFilter, EffectNode, GeometryFactory,
    GfxError, GradientTileMode, ImageEncoderDecoder, Matrix3x2, Shader, SoftwareRenderTarget,
};
use uno_skia_sys as sys;
use uno_gfx::{PointF, RectF};

use crate::skia_color_filter::SkiaColorFilter;
use crate::skia_command_recorder::SkiaCommandRecorder;
use crate::skia_effect_filter::{SkiaEffectFilter, SkiaEffectFuser};
use crate::skia_geometry_factory::SkiaGeometryFactory;
use crate::skia_image_decoder::SkiaImageDecoder;
use crate::skia_handles::{
    invert_matrix3x2, mul_matrix3x2, sk_matrix, sk_point, sk_rect, sk_tile_mode,
    SkPictureRecorder, SkShader, SkiaLibrary,
};
use crate::skia_shader::SkiaShader;
use crate::skia_software_target::SkiaSoftwareTarget;

/// Largest software target dimension accepted before touching Skia (T-03-06).
const MAX_TARGET_DIMENSION: u32 = 16384;

/// The default `DrawingFactory`, backed by libSkiaSharp's C API.
pub struct SkiaDrawingFactory {
    lib: Arc<SkiaLibrary>,
}

impl SkiaDrawingFactory {
    /// Loads libSkiaSharp from `path` and builds a factory over it.
    pub fn load(path: impl AsRef<OsStr>) -> Result<Self, GfxError> {
        Ok(Self {
            lib: SkiaLibrary::load(path)?,
        })
    }

    /// Creates a Ganesh GL target over the current GL context. Call from the thread that owns
    /// the GL context: the returned target is `!Send` and must stay there (PITFALLS 11).
    pub fn create_gl_target(
        &self,
        get_proc: uno_gfx::GetProcAddressFn,
        ctx: *mut std::ffi::c_void,
    ) -> Result<crate::SkiaGlTarget, GfxError> {
        crate::SkiaGlTarget::new(Arc::clone(&self.lib), get_proc, ctx)
    }

    /// `create_effect_filter` with the reason when there is no filter, for example the message of
    /// the compiler (Uno logs it).
    pub fn try_create_effect_filter(
        &self,
        tree: &EffectNode,
        bounds: &RectF,
    ) -> Result<Arc<dyn EffectFilter>, String> {
        let mut fuser = SkiaEffectFuser::new(Arc::clone(&self.lib));
        let raw = fuser.fuse_graph(tree, bounds);
        match SkiaEffectFilter::from_raw(&self.lib, raw) {
            Some(filter) => Ok(Arc::new(filter)),
            None => Err(fuser.failure_reason().unwrap_or_default().to_owned()),
        }
    }
}

impl DrawingFactory for SkiaDrawingFactory {
    fn create_recording(&self, bounds: &RectF) -> Result<Box<dyn CommandRecorder>, GfxError> {
        let recorder = SkPictureRecorder::new(&self.lib)?;
        let rect = sk_rect(bounds);
        let canvas = recorder.begin(&rect)?;
        Ok(Box::new(SkiaCommandRecorder::new(
            Arc::clone(&self.lib),
            recorder,
            canvas,
            *bounds,
        )))
    }

    fn create_software_target(
        &self,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn SoftwareRenderTarget>, GfxError> {
        if width == 0 || height == 0 || width > MAX_TARGET_DIMENSION || height > MAX_TARGET_DIMENSION
        {
            return Err(GfxError::InvalidTargetSize { width, height });
        }
        Ok(Box::new(SkiaSoftwareTarget::new(
            Arc::clone(&self.lib),
            width,
            height,
        )?))
    }

    fn create_linear_gradient_shader(
        &self,
        start: PointF,
        end: PointF,
        colors: &[Color],
        color_positions: &[f32],
        tile_mode: GradientTileMode,
        local_matrix: &Matrix3x2,
    ) -> Result<Arc<dyn Shader>, GfxError> {
        check_gradient(colors, color_positions)?;
        let points = [sk_point(start.x, start.y), sk_point(end.x, end.y)];
        let positions = if color_positions.is_empty() {
            null()
        } else {
            color_positions.as_ptr()
        };
        let matrix = sk_matrix(local_matrix);
        // SAFETY: points, colors, positions and matrix are live for the call; Skia copies the stops.
        let raw = unsafe {
            self.lib.sk.sk_shader_new_linear_gradient(
                points.as_ptr(),
                colors.as_ptr(),
                positions,
                colors.len() as i32,
                sk_tile_mode(tile_mode),
                &matrix,
            )
        };
        Ok(Arc::new(SkiaShader::new(&self.lib, raw)?))
    }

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
    ) -> Result<Arc<dyn Shader>, GfxError> {
        check_gradient(colors, color_positions)?;
        let raw = radial_gradient(
            &self.lib,
            center,
            gradient_origin,
            radius_x,
            radius_y,
            colors,
            color_positions,
            tile_mode,
            local_matrix,
        );
        Ok(Arc::new(SkiaShader::new(&self.lib, raw)?))
    }

    fn geometry_factory(&self) -> Box<dyn GeometryFactory> {
        Box::new(SkiaGeometryFactory {
            lib: Arc::clone(&self.lib),
        })
    }

    fn create_image_decoder(&self) -> Box<dyn ImageEncoderDecoder> {
        Box::new(SkiaImageDecoder::new(Arc::clone(&self.lib)))
    }

    fn create_tint_color_filter(&self, color: Color) -> Result<Arc<dyn ColorFilter>, GfxError> {
        // Uno SkiaDrawingFactory.CreateTintColorFilter: SrcIn blend mode over the tint colour.
        // SAFETY: creates a fresh color filter.
        let raw = unsafe {
            self.lib
                .sk
                .sk_colorfilter_new_mode(color, sys::sk_blendmode_t_SRCIN_SK_BLENDMODE)
        };
        let filter = SkiaColorFilter::from_raw(&self.lib, raw)
            .ok_or(GfxError::NullHandle("sk_colorfilter_new_mode"))?;
        Ok(Arc::new(filter))
    }

    fn create_color_matrix_color_filter(
        &self,
        matrix: &[f32; 20],
    ) -> Result<Arc<dyn ColorFilter>, GfxError> {
        // SAFETY: matrix is 20 contiguous floats; Skia copies them.
        let raw = unsafe {
            self.lib
                .sk
                .sk_colorfilter_new_color_matrix(matrix.as_ptr())
        };
        let filter = SkiaColorFilter::from_raw(&self.lib, raw)
            .ok_or(GfxError::NullHandle("sk_colorfilter_new_color_matrix"))?;
        Ok(Arc::new(filter))
    }

    fn create_effect_filter(
        &self,
        tree: &EffectNode,
        bounds: &RectF,
    ) -> Option<Arc<dyn EffectFilter>> {
        self.try_create_effect_filter(tree, bounds).ok()
    }

    fn create_drop_shadow_filter(
        &self,
        dx: f32,
        dy: f32,
        sigma_x: f32,
        sigma_y: f32,
        color: Color,
    ) -> Result<Arc<dyn EffectFilter>, GfxError> {
        // Uno SkiaDrawingFactory.CreateDropShadowFilter: offset(compose(blur, modulate tint)).
        // Skia filters are refcounted and each parent takes its own reference, so every interior
        // wrapper is released as soon as the root is built.
        // SAFETY: every handle is live and released in order; null results propagate as errors.
        unsafe {
            let sk = &self.lib.sk;
            let tint = sk.sk_colorfilter_new_mode(color, sys::sk_blendmode_t_MODULATE_SK_BLENDMODE);
            if tint.is_null() {
                return Err(GfxError::NullHandle("sk_colorfilter_new_mode"));
            }
            let tint_filter = sk.sk_imagefilter_new_color_filter(tint, null(), null());
            sk.sk_colorfilter_unref(tint);
            if tint_filter.is_null() {
                return Err(GfxError::NullHandle("sk_imagefilter_new_color_filter"));
            }
            let blur = sk.sk_imagefilter_new_blur(
                sigma_x,
                sigma_y,
                sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE,
                null(),
                null(),
            );
            if blur.is_null() {
                sk.sk_imagefilter_unref(tint_filter);
                return Err(GfxError::NullHandle("sk_imagefilter_new_blur"));
            }
            let composed = sk.sk_imagefilter_new_compose(blur, tint_filter);
            sk.sk_imagefilter_unref(blur);
            sk.sk_imagefilter_unref(tint_filter);
            if composed.is_null() {
                return Err(GfxError::NullHandle("sk_imagefilter_new_compose"));
            }
            let root = sk.sk_imagefilter_new_offset(dx, dy, composed, null());
            sk.sk_imagefilter_unref(composed);
            let filter = SkiaEffectFilter::from_raw(&self.lib, root)
                .ok_or(GfxError::NullHandle("sk_imagefilter_new_offset"))?;
            Ok(Arc::new(filter))
        }
    }
}

/// Skia takes one count for both lists, so a shorter list of positions would be read past its end.
fn check_gradient(colors: &[Color], color_positions: &[f32]) -> Result<(), GfxError> {
    if colors.is_empty() || !(color_positions.is_empty() || color_positions.len() == colors.len()) {
        return Err(GfxError::InvalidGradient);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn radial_gradient(
    lib: &Arc<SkiaLibrary>,
    center: PointF,
    origin: PointF,
    radius_x: f32,
    radius_y: f32,
    colors: &[Color],
    color_positions: &[f32],
    tile_mode: GradientTileMode,
    local_matrix: &Matrix3x2,
) -> *mut sys::sk_shader_t {
    let last = colors.last().copied().unwrap_or(0);
    // ComputeRadiusAndScale (Uno's SkiaDrawingFactory).
    let (radius, squash): (f32, Matrix3x2) = if radius_x == 0.0 || radius_y == 0.0 {
        (0.0, uno_gfx::IDENTITY_3X2)
    } else if radius_x >= radius_y {
        let k = radius_y / radius_x;
        (radius_x, [1.0, 0.0, 0.0, k, 0.0, center.y - k * center.y])
    } else {
        let k = radius_x / radius_y;
        (radius_y, [k, 0.0, 0.0, 1.0, center.x - k * center.x, 0.0])
    };
    if radius <= 0.0 {
        // SAFETY: creates a solid-colour shader.
        return unsafe { lib.sk.sk_shader_new_color(last) };
    }

    let total = mul_matrix3x2(&squash, local_matrix);
    let sk_total = sk_matrix(&total);
    let positions = if color_positions.is_empty() {
        null()
    } else {
        color_positions.as_ptr()
    };
    let count = colors.len() as i32;
    let tile = sk_tile_mode(tile_mode);

    if center.x == origin.x && center.y == origin.y {
        let c = sk_point(center.x, center.y);
        // SAFETY: c, colors, positions and sk_total are live for the call.
        return unsafe {
            lib.sk.sk_shader_new_radial_gradient(
                &c,
                radius,
                colors.as_ptr(),
                positions,
                count,
                tile,
                &sk_total,
            )
        };
    }

    // Offset origin: approximate with a two-point conical gradient (reversed stops) composed over
    // the last colour, which fills the region the conical leaves uncovered.
    let reversed_colors: Vec<Color> = colors.iter().rev().copied().collect();
    let reversed_positions: Vec<f32> = color_positions
        .iter()
        .map(|&p| if p > 0.0 && p < 1.0 { (1.0 - p).abs() } else { p })
        .collect();
    let inverse = invert_matrix3x2(&total);
    let o = PointF {
        x: origin.x * inverse[0] + origin.y * inverse[2] + inverse[4],
        y: origin.x * inverse[1] + origin.y * inverse[3] + inverse[5],
    };
    let start = sk_point(center.x, center.y);
    let end = sk_point(o.x, o.y);
    let rev_positions = if reversed_positions.is_empty() {
        null()
    } else {
        reversed_positions.as_ptr()
    };
    // SAFETY: all pointers reference live local buffers for the duration of the call.
    let conical_raw = unsafe {
        lib.sk.sk_shader_new_two_point_conical_gradient(
            &start,
            radius,
            &end,
            0.0,
            reversed_colors.as_ptr(),
            rev_positions,
            count,
            tile,
            &sk_total,
        )
    };
    let conical = SkShader::from_raw(lib, conical_raw);
    // SAFETY: creates the fallback solid-colour shader.
    let fallback_raw = unsafe { lib.sk.sk_shader_new_color(last) };
    let fallback = SkShader::from_raw(lib, fallback_raw);
    let (Some(conical), Some(fallback)) = (conical, fallback) else {
        return std::ptr::null_mut();
    };
    // SAFETY: both shaders are live; CreateCompose == blend SrcOver(fallback, conical).
    let composed = unsafe {
        lib.sk.sk_shader_new_blend(
            sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE,
            fallback.raw(),
            conical.raw(),
        )
    };
    // `fallback` and `conical` drop here, releasing our references; the blend keeps its own.
    composed
}
