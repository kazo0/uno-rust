//! `WicAnimatedGifDecoder`: the playing state of one animated image. It holds the current picture
//! and at most one saved picture, and decodes the frames that are needed to show another one
//! (LAYT-14).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/imaging/WicAnimatedGifDecoder.cpp
//!
//! WinUI reads the disposal of each frame and draws it onto one bitmap itself. Here the codec does
//! that for a given base, and [`ImageFrames::rule`] says which frame can be the base. So a jump
//! decodes only the frames that the wanted one needs, where WinUI decodes every frame in between, or
//! from the first frame after a step back.
//!
//! The player does not own the [`ImageFrames`]: releasing them frees the codec.

use std::sync::Arc;

use uno_gfx::{GfxError, Image, ImageFrames};

use crate::bitmap_image::scale_image;

/// Shows the frames of one animated image, in any order.
pub struct WicAnimatedGifDecoder {
    /// The size to scale the pictures to (`DecodePixelWidth`, `DecodePixelHeight`).
    target: Option<(u32, u32)>,
    /// The picture of the frame that was decoded last, not scaled (`m_spCurrentBitmap`).
    current: Option<(u32, Arc<dyn Image>)>,
    /// The scaled copy of `current`.
    scaled: Option<Arc<dyn Image>>,
    /// The picture below a current frame that is "restore previous" (`m_spSavedBitmap`).
    saved: Option<(u32, Arc<dyn Image>)>,
}

impl WicAnimatedGifDecoder {
    /// A player that has no picture yet. `target` scales each picture to this size.
    pub fn new(target: Option<(u32, u32)>) -> Self {
        Self {
            target,
            current: None,
            scaled: None,
            saved: None,
        }
    }

    /// The picture of frame `index`. After an error the player goes on with the pictures it has.
    pub fn decode_frame(&mut self, frames: &ImageFrames, index: u32) -> Result<Arc<dyn Image>, GfxError> {
        if !holds(&self.current, index) {
            if !stays(frames, index) {
                // The next frames are drawn onto the picture before this one, so that is saved.
                let below = (0..index).rev().find(|&below| stays(frames, below));
                if let Some(below) = below
                    && !holds(&self.current, below)
                    && !holds(&self.saved, below)
                {
                    self.decode(frames, below)?;
                }
            }
            self.decode(frames, index)?;
        }
        let (_, current) = self.current.as_ref().ok_or(GfxError::Decode)?;
        let Some((width, height)) = self.target else {
            return Ok(Arc::clone(current));
        };
        let scaled = self
            .scaled
            .get_or_insert_with(|| Arc::new(scale_image(current.as_ref(), width, height)));
        Ok(Arc::clone(scaled))
    }

    /// Decodes frame `index` and the frames it needs, back to a held picture or to a frame that needs
    /// none. A loop, because the chain is as long as the file wants it.
    fn decode(&mut self, frames: &ImageFrames, index: u32) -> Result<(), GfxError> {
        let mut missing = vec![index];
        let mut first = index;
        while let Some(required) = frames.rule(first).ok_or(GfxError::Decode)?.required
            && self.base(frames, first).is_none()
        {
            missing.push(required);
            first = required;
        }
        while let Some(next) = missing.pop() {
            let picture = match next {
                0 => frames.take_first_picture()?, // the one of the load, if it is still there
                _ => frames.decode_frame(next, self.base(frames, next))?,
            };
            self.keep(frames, next, picture);
        }
        Ok(())
    }

    /// The held picture onto which frame `index` can be drawn.
    fn base(&self, frames: &ImageFrames, index: u32) -> Option<(u32, &dyn Image)> {
        let required = frames.rule(index)?.required?;
        [&self.current, &self.saved]
            .into_iter()
            .flatten()
            .find(|(held, _)| (required..index).contains(held) && stays(frames, *held))
            .map(|(held, picture)| (*held, picture.as_ref()))
    }

    /// Makes `picture` the current one, and saves the picture below it if it does not stay.
    fn keep(&mut self, frames: &ImageFrames, index: u32, picture: Arc<dyn Image>) {
        let before = self.current.replace((index, picture));
        self.scaled = None;
        self.saved = if stays(frames, index) {
            None
        } else {
            self.saved
                .take()
                .or(before)
                .filter(|(held, _)| *held < index && stays(frames, *held))
        };
    }
}

fn holds(picture: &Option<(u32, Arc<dyn Image>)>, index: u32) -> bool {
    picture.as_ref().is_some_and(|(held, _)| *held == index)
}

/// Whether frame `index` is there and later frames can be drawn onto it: it is not "restore previous".
fn stays(frames: &ImageFrames, index: u32) -> bool {
    frames.rule(index).is_some_and(|rule| !rule.restore_previous)
}
