//! `SkiaImageDecoder`: image decode through libSkiaSharp's `sk_codec` with header-first size and
//! frame-count caps (LAYT-09, T-03-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoderBackend.cs

use std::ffi::OsStr;
use std::ptr::null;
use std::sync::Arc;

use uno_gfx::{
    check_image_caps, FrameDecoder, FrameRule, GfxError, Image, ImageEncoderDecoder, ImageFrames,
};
use uno_skia_sys as sys;

use crate::skia_handles::{encode_pixmap_to_png, SkCodec, SkPixmap, SkiaLibrary};
use crate::skia_image::{bgra_premul_info, SkiaImage};

/// The libSkiaSharp-backed `ImageEncoderDecoder`.
pub struct SkiaImageDecoder {
    lib: Arc<SkiaLibrary>,
}

impl SkiaImageDecoder {
    pub(crate) fn new(lib: Arc<SkiaLibrary>) -> Self {
        Self { lib }
    }

    /// Loads libSkiaSharp from `path` and builds a decoder over it.
    pub fn load(path: impl AsRef<OsStr>) -> Result<Self, GfxError> {
        Ok(Self {
            lib: SkiaLibrary::load(path)?,
        })
    }

    fn open_codec(&self, bytes: &[u8]) -> Result<SkCodec, GfxError> {
        SkCodec::from_bytes(&self.lib, bytes).ok_or(GfxError::Decode)
    }

    /// Reads and validates the header, returning `(width, height, frame_count)`.
    fn read_header(&self, codec: &SkCodec) -> Result<(u32, u32, u32), GfxError> {
        let (width, height) = codec.info_size();
        if width <= 0 || height <= 0 {
            return Err(GfxError::Decode);
        }
        // FrameInfo can be zero for single-frame images; a valid codec always has at least one frame.
        let frames = codec.frame_count().max(1) as u32;
        check_image_caps(width as u32, height as u32, frames)?;
        Ok((width as u32, height as u32, frames))
    }
}

/// The rule Skia reports for a frame.
fn frame_rule(info: &sys::sk_codec_frameinfo_t) -> Result<FrameRule, GfxError> {
    Ok(FrameRule {
        required: match info.fRequiredFrame {
            -1 => None, // SkCodec::kNoFrame
            frame => Some(u32::try_from(frame).map_err(|_| GfxError::Decode)?),
        },
        restore_previous: info.fDisposalMethod
            == sys::sk_codecanimation_disposalmethod_t_RESTORE_PREVIOUS_SK_CODEC_ANIMATION_DISPOSAL_METHOD,
    })
}

/// Decodes one frame of an opened animated image. It keeps no picture: the caller gives the base.
struct SkiaFrameDecoder {
    lib: Arc<SkiaLibrary>,
    codec: SkCodec,
    width: u32,
    height: u32,
    rules: Vec<FrameRule>,
}

impl SkiaFrameDecoder {
    /// The base that Skia may use for frame `index`, or `None` for a frame that needs none. Skia is
    /// not asked: without a base it decodes all earlier frames itself, one inside the other, and for
    /// an index past the end it reports an incomplete file, which is accepted.
    fn check_base<'a>(
        &self,
        index: u32,
        base: Option<(u32, &'a dyn Image)>,
    ) -> Result<Option<(u32, &'a dyn Image)>, GfxError> {
        let rule = self.rules.get(index as usize).ok_or(GfxError::Decode)?;
        let Some(required) = rule.required else {
            return Ok(None);
        };
        let (frame, picture) = base.ok_or(GfxError::Decode)?;
        let usable = (required..index).contains(&frame)
            && self.rules.get(frame as usize).is_some_and(|rule| !rule.restore_previous)
            && (picture.width(), picture.height()) == (self.width, self.height);
        if usable { Ok(Some((frame, picture))) } else { Err(GfxError::Decode) }
    }
}

impl FrameDecoder for SkiaFrameDecoder {
    fn decode_frame(&self, index: u32, base: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError> {
        let base = self.check_base(index, base)?;
        let (width, height) = (self.width as i32, self.height as i32);
        let info = bgra_premul_info(width, height);
        let row_bytes = self.width as usize * 4;
        let mut buffer = vec![0u8; row_bytes * self.height as usize];
        if let Some((_, picture)) = base {
            picture.copy_pixels(&mut buffer);
        }
        let options = sys::sk_codec_options_t {
            fZeroInitialized: sys::sk_codec_zero_initialized_t_NO_SK_CODEC_ZERO_INITIALIZED,
            fSubset: std::ptr::null_mut(),
            fFrameIndex: index as i32,
            fPriorFrame: base.map_or(-1, |(frame, _)| frame as i32),
            fMaxDecodeMemory: 0,
        };
        // SAFETY: codec, info, buffer and options are live for the call, and the buffer has the size
        // that the codec reports.
        let result = unsafe {
            self.lib.sk.sk_codec_get_pixels(
                self.codec.raw(),
                &info,
                buffer.as_mut_ptr().cast(),
                row_bytes,
                &options,
            )
        };
        if result != sys::sk_codec_result_t_SUCCESS_SK_CODEC_RESULT
            && result != sys::sk_codec_result_t_INCOMPLETE_INPUT_SK_CODEC_RESULT
        {
            return Err(GfxError::Decode);
        }
        Ok(Arc::new(SkiaImage::from_pixels(&self.lib, &buffer, width, height)?))
    }
}

impl ImageEncoderDecoder for SkiaImageDecoder {
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError> {
        let codec = self.open_codec(bytes)?;
        let (width, height, frames) = self.read_header(&codec)?;
        let info = bgra_premul_info(width as i32, height as i32);
        let row_bytes = width as usize * 4;
        let loop_count = {
            let repetition = codec.repetition_count();
            (repetition >= 0).then_some(repetition as u32)
        };

        if frames < 2 {
            // FrameInfo can be zero for single-frame images: one plain GetPixels.
            let mut pixels = vec![0u8; row_bytes * height as usize];
            // SAFETY: codec and pixels are live; a null options pointer decodes frame 0 at native size.
            let result = unsafe {
                self.lib.sk.sk_codec_get_pixels(
                    codec.raw(),
                    &info,
                    pixels.as_mut_ptr().cast(),
                    row_bytes,
                    null(),
                )
            };
            if result != sys::sk_codec_result_t_SUCCESS_SK_CODEC_RESULT
                && result != sys::sk_codec_result_t_INCOMPLETE_INPUT_SK_CODEC_RESULT
            {
                return Err(GfxError::Decode);
            }
            let image = SkiaImage::from_pixels(&self.lib, &pixels, width as i32, height as i32)?;
            return Ok(ImageFrames::new(
                vec![Arc::new(image)],
                vec![0], // Uno SingleFrameDurations
                loop_count,
            ));
        }

        // Animated: decode each frame into one reused buffer, restoring the required reference frame
        // when it is not the immediately preceding one (Uno SkiaImageDecoder.cs:60-113).
        let mut buffer = vec![0u8; row_bytes * height as usize];
        let mut images: Vec<SkiaImage> = Vec::with_capacity(frames as usize);
        let mut durations = Vec::with_capacity(frames as usize);
        let mut rules = Vec::with_capacity(frames as usize);
        for index in 0..frames as i32 {
            let frame_info = codec.frame_info(index).ok_or(GfxError::Decode)?;
            let required_frame = frame_info.fRequiredFrame;
            if required_frame == -1 {
                buffer.fill(0);
            } else if required_frame != index - 1 {
                // The required frame is not the immediately preceding one: restore its pixels.
                buffer.fill(0);
                let previous = images
                    .get(required_frame as usize)
                    .ok_or(GfxError::Decode)?;
                previous.read_pixels_into(&mut buffer);
            }

            let options = sys::sk_codec_options_t {
                fZeroInitialized: sys::sk_codec_zero_initialized_t_NO_SK_CODEC_ZERO_INITIALIZED,
                fSubset: std::ptr::null_mut(),
                fFrameIndex: index,
                fPriorFrame: required_frame,
                fMaxDecodeMemory: 0,
            };
            // SAFETY: codec, info, buffer and options are live for the call.
            let result = unsafe {
                self.lib.sk.sk_codec_get_pixels(
                    codec.raw(),
                    &info,
                    buffer.as_mut_ptr().cast(),
                    row_bytes,
                    &options,
                )
            };
            if result != sys::sk_codec_result_t_SUCCESS_SK_CODEC_RESULT
                && result != sys::sk_codec_result_t_INCOMPLETE_INPUT_SK_CODEC_RESULT
            {
                return Err(GfxError::Decode);
            }

            let image = SkiaImage::from_pixels(&self.lib, &buffer, width as i32, height as i32)?;
            images.push(image);

            // Clamp zero-duration frames to 100 ms (Uno SkiaImageDecoder.cs:94).
            let duration = frame_info.fDuration;
            durations.push(if duration > 0 { duration as u32 } else { 100 });
            rules.push(frame_rule(&frame_info)?);
        }

        let decoder = SkiaFrameDecoder {
            lib: Arc::clone(&self.lib),
            codec,
            width,
            height,
            rules: rules.clone(),
        };
        ImageFrames::new(
            images
                .into_iter()
                .map(|image| Arc::new(image) as Arc<dyn Image>)
                .collect(),
            durations,
            loop_count,
        )
        .with_decoder(rules, Box::new(decoder))
    }

    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError> {
        let codec = self.open_codec(bytes)?;
        self.read_header(&codec)
    }

    fn encode_png(&self, image: &dyn Image) -> Result<Vec<u8>, GfxError> {
        let Some(skia_image) = image.as_any().downcast_ref::<SkiaImage>() else {
            return Err(GfxError::PngEncode);
        };
        let pixmap = SkPixmap::new(&self.lib)?;
        // SAFETY: image and pixmap are live; peek fills the pixmap with the raster image's pixels.
        let peeked = unsafe {
            self.lib
                .sk
                .sk_image_peek_pixels(skia_image.raw(), pixmap.raw())
        };
        if !peeked {
            return Err(GfxError::PngEncode);
        }
        encode_pixmap_to_png(&self.lib, &pixmap)
    }
}
