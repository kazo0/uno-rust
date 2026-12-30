//! `ImageFrames`: the decoded frames of an image (or wrapped pixels), their per-frame durations
//! and the animation loop count (LAYT-09, REND-02). An animated image also has a decoder for one
//! frame at a time and the rule of each frame (LAYT-14).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs

use std::sync::Arc;

use crate::GfxError;
use crate::image::Image;

/// Decodes one frame of an opened animated image.
pub trait FrameDecoder {
    /// The finished picture of frame `index`, drawn onto `base`: an earlier frame of the same image
    /// with its index. A frame that needs none ignores it. One call decodes one frame, so a base that
    /// is missing or that the frame cannot be drawn onto is an error.
    fn decode_frame(&self, index: u32, base: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError>;
}

/// What has to be there before a frame can be decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRule {
    /// The oldest frame that can be the base; `None` for a frame that needs none.
    pub required: Option<u32>,
    /// The frame is taken away again after it was shown, so it is never the base of another one.
    pub restore_previous: bool,
}

/// One or more decoded frames in display order. A still image has one frame; an animated
/// GIF/APNG/WebP has several. The type owns its frames.
pub struct ImageFrames {
    frames: Vec<Arc<dyn Image>>,
    durations_ms: Vec<u32>,
    loop_count: Option<u32>,
    rules: Vec<FrameRule>,
    decoder: Option<Box<dyn FrameDecoder>>,
}

impl ImageFrames {
    /// `frames` must be non-empty and `durations_ms` the same length. `loop_count` is `None` for an
    /// infinite animation, or `Some(n)` for a finite repetition count (0 = play once).
    pub fn new(frames: Vec<Arc<dyn Image>>, durations_ms: Vec<u32>, loop_count: Option<u32>) -> Self {
        assert!(!frames.is_empty(), "Image frames must contain at least one frame.");
        assert_eq!(
            durations_ms.len(),
            frames.len(),
            "Durations must be the same length as frames."
        );
        Self {
            frames,
            durations_ms,
            loop_count,
            rules: Vec::new(),
            decoder: None,
        }
    }

    /// Adds the decoder for one frame at a time. The rules come from a file: there has to be one for
    /// each frame, and a frame can only need an earlier one that stays.
    pub fn with_decoder(
        self,
        rules: Vec<FrameRule>,
        decoder: Box<dyn FrameDecoder>,
    ) -> Result<Self, GfxError> {
        let valid = rules.len() == self.len()
            && rules.iter().enumerate().all(|(index, rule)| {
                rule.required.is_none_or(|required| {
                    let required = required as usize;
                    required < index && !rules[required].restore_previous
                })
            });
        if !valid {
            return Err(GfxError::Decode);
        }
        Ok(Self {
            rules,
            decoder: Some(decoder),
            ..self
        })
    }

    /// The rule of frame `index`; `None` past the last frame and without a decoder.
    pub fn rule(&self, index: u32) -> Option<FrameRule> {
        self.rules.get(index as usize).copied()
    }

    /// Decodes frame `index` onto `base` (see [`FrameDecoder::decode_frame`]).
    pub fn decode_frame(&self, index: u32, base: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError> {
        self.decoder.as_ref().ok_or(GfxError::Decode)?.decode_frame(index, base)
    }

    /// The picture of a still image, or the first frame of an animated one.
    pub fn first_picture(&self) -> Result<Arc<dyn Image>, GfxError> {
        self.frames.first().cloned().ok_or(GfxError::Decode)
    }

    /// The decoded frames, in display order. Never empty.
    pub fn frames(&self) -> &[Arc<dyn Image>] {
        &self.frames
    }

    /// Per-frame display duration in milliseconds; same length as `frames`.
    pub fn durations_ms(&self) -> &[u32] {
        &self.durations_ms
    }

    /// The animation loop count: `None` = infinite, `Some(n)` = repeat n times (0 = play once).
    pub fn loop_count(&self) -> Option<u32> {
        self.loop_count
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}
