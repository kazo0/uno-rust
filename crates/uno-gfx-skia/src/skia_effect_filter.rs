//! `SkiaEffectFilter` and `SkiaEffectFuser`: fuse a neutral `EffectNode` graph into one
//! `sk_imagefilter_t` DAG (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaEffectFilter.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaEffectFuser.cs
//!
//! The SkSL strings for Contrast, LinearTransfer, GammaTransfer and CrossFade are Uno's
//! pre-m88 SkSL verbatim. On Skia m158/m159 that SkSL fails to compile (SPIKE-01 finding 4), so
//! `fuse_graph` returns `None` — the same null-effect behaviour Uno has on the same Skia.

use std::any::Any;
use std::ptr::{null, null_mut};
use std::sync::Arc;

use uno_gfx::{BlendMode, EffectFilter, EffectNode, RectF};
use uno_skia_sys as sys;

use crate::skia_handles::{sk_matrix, SkiaLibrary};

pub(crate) struct SkiaEffectFilter {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_imagefilter_t,
}

impl SkiaEffectFilter {
    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_imagefilter_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_imagefilter_t {
        self.raw
    }
}

impl EffectFilter for SkiaEffectFilter {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Drop for SkiaEffectFilter {
    fn drop(&mut self) {
        // SAFETY: raw is an owned image-filter reference; unref once on drop.
        unsafe { self.lib.sk.sk_imagefilter_unref(self.raw) };
    }
}

/// Fuses `EffectNode` trees into a single `sk_imagefilter_t` DAG (Uno's `SkiaEffectFuser`).
pub(crate) struct SkiaEffectFuser {
    lib: Arc<SkiaLibrary>,
    /// Set when the current subtree resolved to the implicit source leaf (a null child filter that
    /// means "the deferred source", not "failed to build").
    is_source: bool,
    failure_reason: Option<String>,
}

impl SkiaEffectFuser {
    pub(crate) fn new(lib: Arc<SkiaLibrary>) -> Self {
        Self {
            lib,
            is_source: false,
            failure_reason: None,
        }
    }

    pub(crate) fn failure_reason(&self) -> Option<&str> {
        self.failure_reason.as_deref()
    }

    fn fail(&mut self, reason: impl Into<String>) -> *mut sys::sk_imagefilter_t {
        if self.failure_reason.is_none() {
            self.failure_reason = Some(reason.into());
        }
        null_mut()
    }

    fn unref_filter(&self, filter: *mut sys::sk_imagefilter_t) {
        if !filter.is_null() {
            // SAFETY: filter is an owned reference created by this fuser.
            unsafe { self.lib.sk.sk_imagefilter_unref(filter) };
        }
    }

    fn unref_color_filter(&self, filter: *mut sys::sk_colorfilter_t) {
        if !filter.is_null() {
            // SAFETY: filter is an owned reference created by this fuser.
            unsafe { self.lib.sk.sk_colorfilter_unref(filter) };
        }
    }

    /// Fuses `node` into a single filter DAG; null means the graph cannot be realized.
    pub(crate) fn fuse_graph(
        &mut self,
        node: &EffectNode,
        bounds: &RectF,
    ) -> *mut sys::sk_imagefilter_t {
        self.is_source = false;
        self.failure_reason = None;
        let sk_bounds = sys::sk_rect_t {
            left: bounds.x,
            top: bounds.y,
            right: bounds.x + bounds.width,
            bottom: bounds.y + bounds.height,
        };
        let root = self.fuse(node, &sk_bounds);
        if root.is_null() && self.failure_reason.is_none() {
            self.failure_reason = Some(if self.is_source {
                "the graph is a bare backdrop source with no operation applied".to_string()
            } else {
                format!("{node:?} produced no filter")
            });
        }
        root
    }

    fn fuse(
        &mut self,
        node: &EffectNode,
        bounds: &sys::sk_rect_t,
    ) -> *mut sys::sk_imagefilter_t {
        match node {
            EffectNode::SourceInput => {
                self.is_source = true;
                null_mut()
            }
            EffectNode::ColorInput(color) => {
                // ColorSource fills bounds; no input. Does not clear the backdrop flag (matches
                // Uno's fuser).
                // SAFETY: colour is a value; Skia creates a fresh color filter.
                let cf = unsafe {
                    self.lib
                        .sk
                        .sk_colorfilter_new_mode(*color, sys::sk_blendmode_t_SRC_SK_BLENDMODE)
                };
                // SAFETY: cf is live; the image filter refs it.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, null(), bounds)
                };
                self.unref_color_filter(cf);
                filter
            }
            EffectNode::ColorMatrix { source, matrix } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                // SAFETY: matrix is 20 contiguous floats; Skia copies them.
                let cf = unsafe {
                    self.lib
                        .sk
                        .sk_colorfilter_new_color_matrix(matrix.as_ptr())
                };
                // SAFETY: cf and source_filter are live; the new filter refs both.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, source_filter, bounds)
                };
                self.unref_color_filter(cf);
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::Modulate { source, color } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                // Tint: per-channel multiply by the colour, clamped to [0,1] (Modulate blend).
                // SAFETY: creates a fresh color filter.
                let cf = unsafe {
                    self.lib
                        .sk
                        .sk_colorfilter_new_mode(*color, sys::sk_blendmode_t_MODULATE_SK_BLENDMODE)
                };
                // SAFETY: cf and source_filter are live; the new filter refs both.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, source_filter, bounds)
                };
                self.unref_color_filter(cf);
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::LuminanceToAlpha { source } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                // SAFETY: creates a fresh luma color filter.
                let cf = unsafe { self.lib.sk.sk_colorfilter_new_luma_color() };
                // SAFETY: cf and source_filter are live; the new filter refs both.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, source_filter, bounds)
                };
                self.unref_color_filter(cf);
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::Blur {
                source,
                sigma,
                clamp_edge,
            } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                let tile_mode = if *clamp_edge {
                    sys::sk_shader_tilemode_t_CLAMP_SK_SHADER_TILEMODE
                } else {
                    sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE
                };
                // SAFETY: source_filter is live; the new filter refs it.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_blur(*sigma, *sigma, tile_mode, source_filter, bounds)
                };
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::Transform2D { source, matrix } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                let sampling = sys::sk_sampling_options_t {
                    fMaxAniso: 0,
                    fUseCubic: true,
                    fCubic: sys::sk_cubic_resampler_t {
                        fB: 0.0,
                        fC: 0.5, // CatmullRom
                    },
                    fFilter: sys::sk_filter_mode_t_LINEAR_SK_FILTER_MODE,
                    fMipmap: sys::sk_mipmap_mode_t_NONE_SK_MIPMAP_MODE,
                };
                let sk_matrix = sk_matrix(matrix);
                // SAFETY: matrix, sampling and source_filter are live.
                let transformed = unsafe {
                    self.lib.sk.sk_imagefilter_new_matrix_transform(
                        &sk_matrix,
                        &sampling,
                        source_filter,
                    )
                };
                self.unref_filter(source_filter);
                let mut filters = [transformed as *const sys::sk_imagefilter_t];
                // SAFETY: filters is a one-element array; Skia refs each entry.
                let merged = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_merge(filters.as_mut_ptr(), 1, bounds)
                };
                self.unref_filter(transformed);
                merged
            }
            EffectNode::Contrast {
                source,
                contrast,
                clamp,
            } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                let sksl = sksl_contrast(*clamp);
                let Ok(effect) = self.compile_runtime_effect(&sksl) else {
                    self.unref_filter(source_filter);
                    return null_mut();
                };
                let mut uniforms = Vec::with_capacity(4);
                push_half(&mut uniforms, *contrast);
                let cf = self.make_runtime_color_filter(effect, &uniforms);
                if cf.is_null() {
                    self.unref_filter(source_filter);
                    return self.fail("the contrast shader produced no color filter");
                }
                // SAFETY: cf and source_filter are live; the new filter refs both.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, source_filter, bounds)
                };
                self.unref_color_filter(cf);
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::LinearTransfer {
                source,
                offsets,
                slopes,
                disable,
                clamp,
            } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                let sksl = sksl_linear_transfer(disable, *clamp);
                let Ok(effect) = self.compile_runtime_effect(&sksl) else {
                    self.unref_filter(source_filter);
                    return null_mut();
                };
                let mut uniforms = Vec::with_capacity(32);
                for i in 0..4 {
                    push_half(&mut uniforms, offsets[i]);
                    push_half(&mut uniforms, slopes[i]);
                }
                let cf = self.make_runtime_color_filter(effect, &uniforms);
                if cf.is_null() {
                    self.unref_filter(source_filter);
                    return self.fail("the linear-transfer shader produced no color filter");
                }
                // SAFETY: cf and source_filter are live; the new filter refs both.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, source_filter, bounds)
                };
                self.unref_color_filter(cf);
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::GammaTransfer {
                source,
                amplitudes,
                exponents,
                offsets,
                disable,
                clamp,
            } => {
                let source_filter = self.fuse(source, bounds);
                if source_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                self.is_source = false;
                let sksl = sksl_gamma_transfer(disable, *clamp);
                let Ok(effect) = self.compile_runtime_effect(&sksl) else {
                    self.unref_filter(source_filter);
                    return null_mut();
                };
                let mut uniforms = Vec::with_capacity(48);
                for i in 0..4 {
                    push_half(&mut uniforms, amplitudes[i]);
                    push_half(&mut uniforms, exponents[i]);
                    push_half(&mut uniforms, offsets[i]);
                }
                let cf = self.make_runtime_color_filter(effect, &uniforms);
                if cf.is_null() {
                    self.unref_filter(source_filter);
                    return self.fail("the gamma-transfer shader produced no color filter");
                }
                // SAFETY: cf and source_filter are live; the new filter refs both.
                let filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, source_filter, bounds)
                };
                self.unref_color_filter(cf);
                self.unref_filter(source_filter);
                filter
            }
            EffectNode::Blend {
                background,
                foreground,
                mode,
            } => {
                let background_filter = self.fuse(background, bounds);
                if background_filter.is_null() && !self.is_source {
                    return null_mut();
                }
                let foreground_filter = self.fuse(foreground, bounds);
                if foreground_filter.is_null() && !self.is_source {
                    self.unref_filter(background_filter);
                    return null_mut();
                }
                self.is_source = false;
                // SAFETY: both inputs are live (or null = the source); the blend refs them.
                let filter = unsafe {
                    self.lib.sk.sk_imagefilter_new_blend(
                        sk_blend_mode(*mode),
                        background_filter,
                        foreground_filter,
                        bounds,
                    )
                };
                self.unref_filter(background_filter);
                self.unref_filter(foreground_filter);
                filter
            }
            EffectNode::CrossFade {
                source_a,
                source_b,
                weight,
            } => {
                let filter1 = self.fuse(source_b, bounds);
                if filter1.is_null() && !self.is_source {
                    return null_mut();
                }
                let filter2 = self.fuse(source_a, bounds);
                if filter2.is_null() && !self.is_source {
                    self.unref_filter(filter1);
                    return null_mut();
                }
                self.is_source = false;
                let weight = *weight;
                if weight <= 0.0 {
                    self.unref_filter(filter2);
                    return filter1;
                }
                if weight >= 1.0 {
                    self.unref_filter(filter1);
                    return filter2;
                }
                let matrix: [f32; 20] = [
                    weight, 0.0, 0.0, 0.0, 0.0, //
                    0.0, weight, 0.0, 0.0, 0.0, //
                    0.0, 0.0, weight, 0.0, 0.0, //
                    0.0, 0.0, 0.0, weight, 0.0,
                ];
                // SAFETY: matrix is 20 floats; creates a fresh color filter.
                let fb_cf = unsafe {
                    self.lib
                        .sk
                        .sk_colorfilter_new_color_matrix(matrix.as_ptr())
                };
                // SAFETY: fb_cf and filter2 are live; the new filter refs both.
                let fb_filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(fb_cf, filter2, null())
                };
                self.unref_color_filter(fb_cf);
                self.unref_filter(filter2);

                let Ok(effect) = self.compile_runtime_effect(CROSSFADE_SKSL) else {
                    self.unref_filter(fb_filter);
                    self.unref_filter(filter1);
                    return null_mut();
                };
                let mut uniforms = Vec::with_capacity(4);
                push_half(&mut uniforms, weight);
                let cf = self.make_runtime_color_filter(effect, &uniforms);
                if cf.is_null() {
                    self.unref_filter(fb_filter);
                    self.unref_filter(filter1);
                    return self.fail("the cross-fade shader produced no color filter");
                }
                // SAFETY: cf and filter1 are live; the new filter refs both.
                let amaf_filter = unsafe {
                    self.lib
                        .sk
                        .sk_imagefilter_new_color_filter(cf, filter1, null())
                };
                self.unref_color_filter(cf);
                self.unref_filter(filter1);
                // SAFETY: both inputs are live; the blend refs them.
                let root = unsafe {
                    self.lib.sk.sk_imagefilter_new_blend(
                        sys::sk_blendmode_t_PLUS_SK_BLENDMODE,
                        fb_filter,
                        amaf_filter,
                        bounds,
                    )
                };
                self.unref_filter(fb_filter);
                self.unref_filter(amaf_filter);
                root
            }
            EffectNode::Unsupported { effect_name, source } => match source {
                None => self.fail(format!("unsupported effect '{effect_name}'")),
                Some(source) => self.fuse(source, bounds),
            },
        }
    }

    /// Compiles an SkSL runtime effect (`SKRuntimeEffect.CreateShader`); records the compiler
    /// message in `failure_reason` on rejection.
    fn compile_runtime_effect(
        &mut self,
        sksl: &str,
    ) -> Result<*mut sys::sk_runtimeeffect_t, ()> {
        // SAFETY: strings and the effect are created and released in this block.
        unsafe {
            let sk = &self.lib.sk;
            let source = sk.sk_string_new_with_copy(sksl.as_ptr().cast(), sksl.len());
            if source.is_null() {
                self.fail("sk_string_new_with_copy failed");
                return Err(());
            }
            let error = sk.sk_string_new_empty();
            let effect = sk.sk_runtimeeffect_make_for_shader(source, error);
            let message = if effect.is_null() && !error.is_null() {
                let ptr = sk.sk_string_get_c_str(error);
                if ptr.is_null() {
                    String::new()
                } else {
                    std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
                }
            } else {
                String::new()
            };
            if !error.is_null() {
                sk.sk_string_destructor(error);
            }
            sk.sk_string_destructor(source);
            if effect.is_null() {
                self.fail(format!(
                    "an effect shader failed to compile: {}",
                    message.trim()
                ));
                Err(())
            } else {
                Ok(effect)
            }
        }
    }

    /// Wraps a compiled runtime effect into a color filter with `uniforms` and the implicit source
    /// child (`children.Add("input", null)`). Consumes the effect reference.
    fn make_runtime_color_filter(
        &mut self,
        effect: *mut sys::sk_runtimeeffect_t,
        uniforms: &[u8],
    ) -> *mut sys::sk_colorfilter_t {
        // SAFETY: effect is live until its one reference is released; uniforms is copied into
        // sk_data; children array is valid.
        unsafe {
            let sk = &self.lib.sk;
            let expected = sk.sk_runtimeeffect_get_uniform_byte_size(effect);
            if uniforms.len() != expected {
                sk.sk_runtimeeffect_unref(effect);
                self.fail(format!(
                    "an effect shader reads {expected} bytes of numbers, but got {}",
                    uniforms.len()
                ));
                return null_mut();
            }
            let data = sk.sk_data_new_with_copy(uniforms.as_ptr().cast(), uniforms.len());
            let mut children: [*mut sys::sk_flattenable_t; 1] = [null_mut()];
            let cf = sk.sk_runtimeeffect_make_color_filter(effect, data, children.as_mut_ptr(), 1);
            sk.sk_data_unref(data);
            sk.sk_runtimeeffect_unref(effect);
            cf
        }
    }
}

/// `SkiaDrawingSession.ToSKBlendMode`.
pub(crate) fn sk_blend_mode(mode: BlendMode) -> sys::sk_blendmode_t {
    match mode {
        BlendMode::SrcOver => sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE,
        BlendMode::Src => sys::sk_blendmode_t_SRC_SK_BLENDMODE,
        BlendMode::Plus => sys::sk_blendmode_t_PLUS_SK_BLENDMODE,
        BlendMode::Multiply => sys::sk_blendmode_t_MULTIPLY_SK_BLENDMODE,
        BlendMode::DstIn => sys::sk_blendmode_t_DSTIN_SK_BLENDMODE,
        BlendMode::DstOut => sys::sk_blendmode_t_DSTOUT_SK_BLENDMODE,
        BlendMode::SrcIn => sys::sk_blendmode_t_SRCIN_SK_BLENDMODE,
        BlendMode::DstOver => sys::sk_blendmode_t_DSTOVER_SK_BLENDMODE,
        BlendMode::SrcOut => sys::sk_blendmode_t_SRCOUT_SK_BLENDMODE,
        BlendMode::SrcATop => sys::sk_blendmode_t_SRCATOP_SK_BLENDMODE,
        BlendMode::DstATop => sys::sk_blendmode_t_DSTATOP_SK_BLENDMODE,
        BlendMode::Xor => sys::sk_blendmode_t_XOR_SK_BLENDMODE,
        BlendMode::Screen => sys::sk_blendmode_t_SCREEN_SK_BLENDMODE,
        BlendMode::Darken => sys::sk_blendmode_t_DARKEN_SK_BLENDMODE,
        BlendMode::Lighten => sys::sk_blendmode_t_LIGHTEN_SK_BLENDMODE,
        BlendMode::ColorBurn => sys::sk_blendmode_t_COLORBURN_SK_BLENDMODE,
        BlendMode::ColorDodge => sys::sk_blendmode_t_COLORDODGE_SK_BLENDMODE,
        BlendMode::Overlay => sys::sk_blendmode_t_OVERLAY_SK_BLENDMODE,
        BlendMode::SoftLight => sys::sk_blendmode_t_SOFTLIGHT_SK_BLENDMODE,
        BlendMode::HardLight => sys::sk_blendmode_t_HARDLIGHT_SK_BLENDMODE,
        BlendMode::Difference => sys::sk_blendmode_t_DIFFERENCE_SK_BLENDMODE,
        BlendMode::Exclusion => sys::sk_blendmode_t_EXCLUSION_SK_BLENDMODE,
        BlendMode::Hue => sys::sk_blendmode_t_HUE_SK_BLENDMODE,
        BlendMode::Saturation => sys::sk_blendmode_t_SATURATION_SK_BLENDMODE,
        BlendMode::Color => sys::sk_blendmode_t_COLOR_SK_BLENDMODE,
        BlendMode::Luminosity => sys::sk_blendmode_t_LUMINOSITY_SK_BLENDMODE,
    }
}

/// Appends one number of a `uniform half`, `half2` or `half4`. Skia keeps each as an `f32`.
fn push_half(buffer: &mut Vec<u8>, value: f32) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

const CROSSFADE_TEMPLATE: &str = r#"uniform shader input;
uniform half crossfade;

half4 main()
{
	half4 inputColor = sample(input);
	return inputColor - (inputColor * crossfade);
}
"#;

/// Uno's cross-fade SkSL (SkiaEffectFuser.cs:541-551).
const CROSSFADE_SKSL: &str = CROSSFADE_TEMPLATE;

fn sksl_contrast(clamp: bool) -> String {
    const TEMPLATE: &str = r#"uniform shader input;
uniform half contrastValue;

half4 Premultiply(half4 color)
{
	color.rgb *= color.a;
	return color;
}

half4 UnPremultiply(half4 color)
{
	color.rgb = (color.a == 0) ? half3(0, 0, 0) : (color.rgb / color.a);
	return color;
}

half4 Contrast(half4 color, half contrast)
{
	color = UnPremultiply(color);

	half s = 1 - (3.0 / 4.0) * contrast;
	half c2 = s - 1;
	half b2 = 4 - 3 * s;
	half a2 = 2 * c2;
	half b1 = s;
	half a1 = -a2;

	half3 lowResult = color.rgb * (color.rgb * a1 + b1);
	half3 highResult = color.rgb * (color.rgb * a2 + b2) + c2;

	half3 comparisonResult = half3(0.0);
	comparisonResult.r = (color.rgb.r < 0.5) ? 1.0 : 0.0;
	comparisonResult.g = (color.rgb.g < 0.5) ? 1.0 : 0.0;
	comparisonResult.b = (color.rgb.b < 0.5) ? 1.0 : 0.0;

	color.rgb = mix(lowResult, highResult, comparisonResult);

	return Premultiply(color);
}

half4 main()
{
	return Contrast(__SAMPLE__, contrastValue);
}
"#;
    let sample = if clamp {
        "clamp(sample(input), 0.0, 1.0)"
    } else {
        "sample(input)"
    };
    TEMPLATE.replace("__SAMPLE__", sample)
}

fn sksl_linear_transfer(disable: &[bool; 4], clamp: bool) -> String {
    const TEMPLATE: &str = r#"uniform shader input;

uniform half redOffset;
uniform half redSlope;

uniform half greenOffset;
uniform half greenSlope;

uniform half blueOffset;
uniform half blueSlope;

uniform half alphaOffset;
uniform half alphaSlope;

half4 Premultiply(half4 color)
{
	color.rgb *= color.a;
	return color;
}

half4 UnPremultiply(half4 color)
{
	color.rgb = (color.a == 0) ? half3(0, 0, 0) : (color.rgb / color.a);
	return color;
}

half4 main()
{
	half4 color = UnPremultiply(sample(input));
	color = half4(
		__R__,
		__G__,
		__B__,
		__A__
	);

	return __CLAMP_OPEN__Premultiply(color)__CLAMP_CLOSE__;
}
"#;
    channel_sk_sl(TEMPLATE, disable, clamp, |index, channel| {
        let name = CHANNEL_NAMES[index];
        if disable[index] {
            format!("color.{channel}")
        } else {
            format!("{name}Offset + color.{channel} * {name}Slope")
        }
    })
}

fn sksl_gamma_transfer(disable: &[bool; 4], clamp: bool) -> String {
    const TEMPLATE: &str = r#"uniform shader input;

uniform half redAmplitude;
uniform half redExponent;
uniform half redOffset;

uniform half greenAmplitude;
uniform half greenExponent;
uniform half greenOffset;

uniform half blueAmplitude;
uniform half blueExponent;
uniform half blueOffset;

uniform half alphaAmplitude;
uniform half alphaExponent;
uniform half alphaOffset;

half4 Premultiply(half4 color)
{
	color.rgb *= color.a;
	return color;
}

half4 UnPremultiply(half4 color)
{
	color.rgb = (color.a == 0) ? half3(0, 0, 0) : (color.rgb / color.a);
	return color;
}

half4 main()
{
	half4 color = UnPremultiply(sample(input));
	color = half4(
		__R__,
		__G__,
		__B__,
		__A__
	);

	return __CLAMP_OPEN__Premultiply(color)__CLAMP_CLOSE__;
}
"#;
    channel_sk_sl(TEMPLATE, disable, clamp, |index, channel| {
        let name = CHANNEL_NAMES[index];
        if disable[index] {
            format!("color.{channel}")
        } else {
            format!(
                "{name}Amplitude * pow(abs(color.{channel}), {name}Exponent) + {name}Offset"
            )
        }
    })
}

const CHANNEL_NAMES: [&str; 4] = ["red", "green", "blue", "alpha"];

fn channel_sk_sl(
    template: &str,
    _disable: &[bool; 4],
    clamp: bool,
    expression: impl Fn(usize, &str) -> String,
) -> String {
    let mut out = template.to_string();
    for (index, channel) in ["r", "g", "b", "a"].into_iter().enumerate() {
        let placeholder = format!("__{}__", channel.to_ascii_uppercase());
        out = out.replace(&placeholder, &expression(index, channel));
    }
    out = out.replace("__CLAMP_OPEN__", if clamp { "clamp(" } else { "" });
    out = out.replace("__CLAMP_CLOSE__", if clamp { ", 0.0, 1.0)" } else { "" });
    out
}

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use std::ptr::null_mut;
    use std::sync::Arc;

    use uno_gfx::{DrawingFactory, RectF};

    use super::{push_half, SkiaEffectFuser};
    use crate::skia_handles::SkiaLibrary;
    use crate::skia_shader::SkiaShader;
    use crate::SkiaDrawingFactory;

    /// A program that compiles, with one uniform of each size. It draws (b.x, b.y, c.z, a).
    const PROGRAM: &str = "uniform shader source;
uniform half a;
uniform half2 b;
uniform half4 c;
half4 main(float2 p) { return half4(b.x, b.y, c.z, a); }
";

    fn fuser() -> SkiaEffectFuser {
        let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
        SkiaEffectFuser::new(SkiaLibrary::load(path).expect("libSkiaSharp loads"))
    }

    fn uniforms() -> Vec<u8> {
        let mut buffer = Vec::new();
        for value in [1.0, 0.2, 0.4, 0.0, 0.0, 0.6, 0.0] {
            push_half(&mut buffer, value);
        }
        buffer
    }

    #[test]
    fn the_numbers_of_an_effect_have_the_size_that_skia_reads() {
        let mut fuser = fuser();
        let effect = fuser.compile_runtime_effect(PROGRAM).expect("the program compiles");
        let sk = &fuser.lib.sk;
        // SAFETY: effect is live until the unref.
        let size = unsafe { sk.sk_runtimeeffect_get_uniform_byte_size(effect) };
        // SAFETY: the one reference is released once.
        unsafe { sk.sk_runtimeeffect_unref(effect) };
        assert_eq!(uniforms().len(), size, "bytes written, and bytes that Skia reads");
    }

    #[test]
    fn an_effect_draws_the_colour_it_is_given() {
        let mut fuser = fuser();
        let effect = fuser.compile_runtime_effect(PROGRAM).expect("the program compiles");
        let bytes = uniforms();
        let lib = Arc::clone(&fuser.lib);
        // SAFETY: Skia copies the bytes; the effect and the data are released once, after their use.
        let shader = unsafe {
            let data = lib.sk.sk_data_new_with_copy(bytes.as_ptr().cast(), bytes.len());
            let mut children = [null_mut()];
            let shader = lib.sk.sk_runtimeeffect_make_shader(
                effect,
                data,
                children.as_mut_ptr(),
                1,
                std::ptr::null(),
            );
            lib.sk.sk_data_unref(data);
            lib.sk.sk_runtimeeffect_unref(effect);
            SkiaShader::new(&lib, shader).expect("Skia takes the numbers")
        };
        let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
        let factory = SkiaDrawingFactory::load(path).expect("libSkiaSharp loads");
        let mut target = factory.create_software_target(4, 4).expect("target");
        let area = RectF { x: 0.0, y: 0.0, width: 4.0, height: 4.0 };
        target.session().draw_rect_shader(&area, &shader);
        let pixels = target.read_pixels();
        for (channel, expected) in pixels[..4].iter().zip([51, 102, 153, 255]) {
            assert!(channel.abs_diff(expected) <= 1, "got {:?}", &pixels[..4]);
        }
    }

    #[test]
    fn a_program_that_does_not_compile_says_why() {
        let mut fuser = fuser();
        assert!(fuser.compile_runtime_effect("half4 main(float2 p) { return nothing; }").is_err());
        let reason = fuser.failure_reason().unwrap_or_default();
        assert!(reason.contains("nothing"), "the message names the fault: {reason:?}");
    }

    #[test]
    fn numbers_of_the_wrong_size_make_no_filter() {
        let mut fuser = fuser();
        let effect = fuser.compile_runtime_effect(PROGRAM).expect("the program compiles");
        assert!(fuser.make_runtime_color_filter(effect, &uniforms()[..14]).is_null());
        let reason = fuser.failure_reason().unwrap_or_default();
        assert!(reason.contains("14") && reason.contains("28"), "both sizes are named: {reason:?}");
    }
}
