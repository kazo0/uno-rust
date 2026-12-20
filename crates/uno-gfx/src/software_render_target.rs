//! `ISoftwareRenderTarget`: a CPU framebuffer a drawing session renders into.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ISoftwareRenderTarget.cs

use crate::drawing_session::DrawingSession;
use crate::GfxError;

pub trait SoftwareRenderTarget {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    /// The drawing session that renders into this target.
    fn session(&mut self) -> &mut dyn DrawingSession;
    /// Reads the framebuffer back as RGBA8, unpremultiplied, tightly packed.
    fn read_pixels(&self) -> Vec<u8>;
    /// Reads tightly packed premultiplied BGRA8 for RenderTargetBitmap.
    fn read_pixels_bgra_premul(&self) -> Vec<u8>;
    /// Encodes the framebuffer as PNG bytes.
    fn encode_png(&self) -> Result<Vec<u8>, GfxError>;
}
