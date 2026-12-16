//! `SkiaShader`: a `Shader` handle wrapping an `sk_shader_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaShader.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::{GfxError, Shader};
use uno_skia_sys as sys;

use crate::skia_handles::{nn, SkShader, SkiaLibrary};

pub(crate) struct SkiaShader {
    shader: SkShader,
}

impl SkiaShader {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_shader_t) -> Result<Self, GfxError> {
        let raw = nn(raw, "sk_shader")?;
        let shader = SkShader::from_raw(lib, raw).ok_or(GfxError::NullHandle("sk_shader"))?;
        Ok(Self { shader })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_shader_t {
        self.shader.raw()
    }
}

impl Shader for SkiaShader {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Borrows the backend `SkiaShader` behind a neutral handle, if it is one.
pub(crate) fn skia_shader(shader: &dyn Shader) -> Option<&SkiaShader> {
    shader.as_any().downcast_ref::<SkiaShader>()
}
