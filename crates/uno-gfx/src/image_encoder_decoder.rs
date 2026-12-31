//! `IImageEncoderDecoder`: the CPU-only, render-backend-independent image codec seam, plus the
//! decompression-bomb cap every backend enforces before allocating pixels (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IImageEncoderDecoder.cs

use crate::image::Image;
use crate::image_frames::ImageFrames;
use crate::GfxError;

/// Largest image accepted before any pixel allocation (T-03-09). WinUI decodes to target size via
/// `ImageDecodeBoundsFinder`; this cap guards the pre-target-size path (Claude's-discretion value).
pub const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;

/// Largest picture of an animated image: 4096 x 4096, which is 64 MB. Each `Image` that plays it needs
/// up to five of them while it changes the frame (`tracking/deviations/12.1-animation-size-limit.md`).
pub const MAX_ANIMATED_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;

/// Rejects zero-dimension headers and decompression bombs from the header size alone, before the
/// backend allocates any pixel buffer (T-03-09). It is the size of one picture: the frames of an
/// animated image are decoded one at a time, so their number has no limit (LAYT-14).
pub fn check_image_caps(width: u32, height: u32, animated: bool) -> Result<(), GfxError> {
    if width == 0 || height == 0 {
        return Err(GfxError::Decode);
    }
    let max = if animated { MAX_ANIMATED_IMAGE_PIXELS } else { MAX_IMAGE_PIXELS };
    if u64::from(width) * u64::from(height) > max {
        return Err(GfxError::TooLarge);
    }
    Ok(())
}

pub trait ImageEncoderDecoder {
    /// Decodes encoded bytes (PNG/JPEG/WebP/GIF/...) into one or more frames. Returns
    /// `GfxError::Decode` when the bytes cannot be decoded and `GfxError::TooLarge` when the size in
    /// the header exceeds `MAX_IMAGE_PIXELS`, or `MAX_ANIMATED_IMAGE_PIXELS` for more than one frame.
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError>;

    /// Reads the header only: `(width, height, frame_count)`, applying the same caps as `decode`.
    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError>;

    /// Encodes `image` (BGRA8888 premultiplied) as PNG bytes.
    fn encode_png(&self, image: &dyn Image) -> Result<Vec<u8>, GfxError>;
}
