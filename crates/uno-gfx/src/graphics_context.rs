//! `IGraphicsContext` / `IGLDeviceContext` / `IGLRenderTarget`: the backend-neutral GL device
//! seam between a host swapchain and the drawing backend (APP-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IGraphicsContext.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IGLDeviceContext.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IGLRenderTarget.cs

use std::ffi::{c_char, c_void};

use crate::drawing_session::DrawingSession;
use crate::GfxError;

/// Host GL proc-address loader (`IGLDeviceContext.GetProcAddress`): `fn(name, ctx)`.
pub type GetProcAddressFn = extern "C" fn(*const c_char, *mut c_void) -> *const c_void;

/// Which graphics backend a host context provides (`GraphicsContextKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsContextKind {
    Software,
    OpenGl,
    OpenGlEs,
    WebGl,
}

/// Backend-neutral GPU device handle (`IGraphicsContext`).
pub trait GraphicsContext {
    fn kind(&self) -> GraphicsContextKind;
}

/// GL device context: the proc-address loader a backend uses to build its GL state
/// (`IGLDeviceContext`).
pub trait GlDeviceContext: GraphicsContext {
    fn get_proc_address(&self) -> (GetProcAddressFn, *mut c_void);
}

/// An OpenGL color target: the per-frame framebuffer plus its sample/stencil counts
/// (`IGLRenderTarget`).
pub trait GlRenderTarget {
    /// Binds the framebuffer for a frame and returns the drawing session that renders into it.
    fn begin(
        &mut self,
        width: u32,
        height: u32,
        framebuffer: u32,
        samples: i32,
        stencil_bits: i32,
    ) -> Result<&mut dyn DrawingSession, GfxError>;
    /// Flushes and submits the frame's GPU work.
    fn flush(&mut self);
}
