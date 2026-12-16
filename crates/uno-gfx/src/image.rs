//! `IImage`: opaque backend-created bitmap handle, plus the neutral image sampling and edge
//! extend enums its draw verbs take (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IImage.cs

use std::any::Any;

/// Opaque, backend-created bitmap/image handle. Lifetime is owned by whatever produced it (an
/// `ImageFrames`), so this handle is not itself disposable.
pub trait Image: Any {
    fn as_any(&self) -> &dyn Any;

    fn width(&self) -> u32;
    fn height(&self) -> u32;

    /// Copies the image's pixels into `destination` as BGRA8888 premultiplied, tightly packed
    /// (`width` x `height` x 4 bytes) — the neutral readback a backend uses to upload the image to
    /// its own texture.
    fn copy_pixels(&self, destination: &mut [u8]);

    /// Convenience: a fresh tightly packed BGRA8888 premultiplied buffer.
    fn read_pixels(&self) -> Vec<u8> {
        let mut buffer = vec![0u8; (self.width() as usize) * (self.height() as usize) * 4];
        self.copy_pixels(&mut buffer);
        buffer
    }
}

/// How an image is sampled when drawn at a different size (`SKSamplingOptions` filter mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ImageSampling {
    #[default]
    Linear,
    Nearest,
}

/// How a tiled image extends past its own rectangle (`EdgeExtend` in Uno's drawing seam).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EdgeExtend {
    #[default]
    Clamp,
    Wrap,
    Mirror,
    /// Transparent outside the image (Skia's decal mode).
    None,
}
