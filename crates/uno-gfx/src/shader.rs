//! Opaque, backend-created shader handle (gradients, image/tile shaders, ...).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IShader.cs

use std::any::Any;

/// Passed to drawing verbs and produced by the factory. Opaque above the backend.
pub trait Shader: Any {
    fn as_any(&self) -> &dyn Any;
}
