//! `IImageEncoderDecoder`: the CPU-only, render-backend-independent image codec seam, plus the
//! decompression-bomb caps every backend enforces before allocating pixels (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IImageEncoderDecoder.cs

use crate::image::Image;
use crate::image_frames::ImageFrames;
use crate::GfxError;

/// Largest image accepted before any pixel allocation (T-03-09). WinUI decodes to target size via
/// `ImageDecodeBoundsFinder`; this cap guards the pre-target-size path (Claude's-discretion value).
pub const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;

/// Largest frame count accepted for an animated image before any pixel allocation (T-03-09).
/// Applied to every multi-frame codec (GIF/APNG/WebP); named for GIF per the phase plan.
pub const MAX_GIF_FRAMES: u32 = 1024;

/// Largest number of pixels accepted for all frames of an animated image together: 512 MB at 4 bytes
/// per pixel (CO-78). It is twice `MAX_IMAGE_PIXELS`, so that a file of 800 x 600 with 140 frames plays.
// ponytail: all frames stay in memory; decode one at a time when real files are refused.
pub const MAX_ANIMATION_PIXELS: u64 = 128 * 1024 * 1024;

/// Rejects zero-dimension/zero-frame headers and decompression bombs from the header size alone,
/// before the backend allocates any pixel buffer (T-03-09).
pub fn check_image_caps(width: u32, height: u32, frames: u32) -> Result<(), GfxError> {
    if width == 0 || height == 0 || frames == 0 {
        return Err(GfxError::Decode);
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        return Err(GfxError::TooLarge);
    }
    if frames > MAX_GIF_FRAMES {
        return Err(GfxError::TooLarge);
    }
    // Cannot overflow: the tests above keep the product at 2^36 or less.
    if u64::from(width) * u64::from(height) * u64::from(frames) > MAX_ANIMATION_PIXELS {
        return Err(GfxError::TooLarge);
    }
    Ok(())
}

pub trait ImageEncoderDecoder {
    /// Decodes encoded bytes (PNG/JPEG/WebP/GIF/...) into one or more frames. Returns
    /// `GfxError::Decode` when the bytes cannot be decoded and `GfxError::TooLarge` when the header
    /// exceeds `MAX_IMAGE_PIXELS`, `MAX_GIF_FRAMES` or `MAX_ANIMATION_PIXELS`.
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError>;

    /// Reads the header only: `(width, height, frame_count)`, applying the same caps as `decode`.
    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError>;

    /// Encodes `image` (BGRA8888 premultiplied) as PNG bytes.
    fn encode_png(&self, image: &dyn Image) -> Result<Vec<u8>, GfxError>;
}
