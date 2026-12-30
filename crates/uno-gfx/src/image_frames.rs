//! `ImageFrames`: the picture of a still image (or wrapped pixels), or an opened animated image with
//! its per-frame durations and loop count (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs
//!
//! Uno keeps every decoded frame. Here an animated image has a decoder for one frame at a time and
//! the rule of each frame, as WinUI decodes them, so its memory does not grow with its length
//! (LAYT-14).

use std::cell::RefCell;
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

/// A still image, which has one picture, or an animated GIF/WebP, whose frames are decoded when they
/// are shown.
pub struct ImageFrames {
    /// The picture of a still image; the first frame of an animated one until somebody takes it.
    first: RefCell<Option<Arc<dyn Image>>>,
    durations_ms: Vec<u32>,
    loop_count: Option<u32>,
    rules: Vec<FrameRule>,
    /// `None` for a still image.
    decoder: Option<Box<dyn FrameDecoder>>,
}

impl ImageFrames {
    /// A still image.
    pub fn still(picture: Arc<dyn Image>) -> Self {
        Self {
            first: RefCell::new(Some(picture)),
            durations_ms: vec![0], // Uno SingleFrameDurations
            loop_count: Some(0),
            rules: Vec::new(),
            decoder: None,
        }
    }

    /// An animated image whose first frame is decoded. `loop_count` is `None` for an infinite
    /// animation, or `Some(n)` for a finite repetition count (0 = play once). The rules come from a
    /// file: there has to be one for each duration, and a frame can only need an earlier one that
    /// stays.
    pub fn animated(
        first: Arc<dyn Image>,
        durations_ms: Vec<u32>,
        loop_count: Option<u32>,
        rules: Vec<FrameRule>,
        decoder: Box<dyn FrameDecoder>,
    ) -> Result<Self, GfxError> {
        let valid = rules.len() > 1
            && rules.len() == durations_ms.len()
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
            first: RefCell::new(Some(first)),
            durations_ms,
            loop_count,
            rules,
            decoder: Some(decoder),
        })
    }

    /// The rule of frame `index`; `None` past the last frame and for a still image.
    pub fn rule(&self, index: u32) -> Option<FrameRule> {
        self.rules.get(index as usize).copied()
    }

    /// Decodes frame `index` onto `base` (see [`FrameDecoder::decode_frame`]).
    pub fn decode_frame(&self, index: u32, base: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError> {
        self.decoder.as_ref().ok_or(GfxError::Decode)?.decode_frame(index, base)
    }

    /// The picture of a still image, or the first frame of an animated one. That is decoded again when
    /// it was taken, and not kept: who needs it more than once keeps it.
    pub fn first_picture(&self) -> Result<Arc<dyn Image>, GfxError> {
        let first = self.first.borrow().clone();
        first.map_or_else(|| self.decode_frame(0, None), Ok)
    }

    /// As [`first_picture`](Self::first_picture), but an animated image does not hold it any longer. A
    /// still image keeps its picture.
    pub fn take_first_picture(&self) -> Result<Arc<dyn Image>, GfxError> {
        if self.decoder.is_none() {
            return self.first_picture();
        }
        let first = self.first.borrow_mut().take();
        first.map_or_else(|| self.decode_frame(0, None), Ok)
    }

    /// Per-frame display duration in milliseconds, one for each frame.
    pub fn durations_ms(&self) -> &[u32] {
        &self.durations_ms
    }

    /// The animation loop count: `None` = infinite, `Some(n)` = repeat n times (0 = play once).
    pub fn loop_count(&self) -> Option<u32> {
        self.loop_count
    }

    /// The number of frames; more than one means that the image is animated.
    pub fn len(&self) -> usize {
        self.durations_ms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.durations_ms.is_empty()
    }
}
