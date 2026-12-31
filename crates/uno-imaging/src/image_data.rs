//! The data an image source delivers to its subscribers (Uno `ImageData`) and the decoded surface
//! it carries, whose frames can be released while the surface object stays (Uno
//! `CompositionImageSurface.ReleaseFrames`).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageData.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionImageSurface.skia.cs
//!
//! A surface is compared by identity (`Rc::ptr_eq`), as Uno compares `ICompositionSurface`
//! references. Releasing it drops its frames; the pixel size stays, so an `Image` drawing a
//! released surface keeps its layout and draws nothing.
//!
//! The surface of an animated image has the opened file and the size its pictures are drawn at. An
//! `Image` that plays it has the pictures (`WicAnimatedGifDecoder`); the surface keeps at most the
//! first one, for who shows only that (LAYT-14).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use uno_gfx::{GfxError, Image, ImageFrames};

use crate::animated_frames::AnimatedFrames;
use crate::bitmap_image::scale_image;

/// A decoded image (Uno `CompositionImageSurface`): its frames until released, and its pixel size.
pub struct ImageSurface {
    frames: RefCell<Option<Rc<ImageFrames>>>,
    /// The size to scale the pictures of an animated image to (`DecodePixelWidth`,
    /// `DecodePixelHeight`); a still image is scaled at load.
    target: Option<(u32, u32)>,
    /// The first picture at the drawn size, once somebody asked for it.
    first_picture: RefCell<Option<Arc<dyn Image>>>,
    width: u32,
    height: u32,
    /// The pixels of the larger one of the picture in the file and the drawn one.
    largest_picture: u64,
    byte_count: u64,
}

impl ImageSurface {
    /// Wraps a decoded image from a file of `file_len` bytes, whose pictures are drawn at the size
    /// `target`, or at their own size.
    pub(crate) fn new(
        frames: ImageFrames,
        target: Option<(u32, u32)>,
        file_len: usize,
    ) -> Result<Rc<ImageSurface>, GfxError> {
        let first = frames.first_picture()?;
        let (width, height) = target.unwrap_or((first.width(), first.height()));
        let pixels = |width, height| u64::from(width) * u64::from(height);
        let largest_picture = pixels(first.width(), first.height()).max(pixels(width, height));
        // An animated image keeps its file to decode the other frames.
        let file = if frames.len() > 1 { file_len as u64 } else { 0 };
        Ok(Rc::new(ImageSurface {
            frames: RefCell::new(Some(Rc::new(frames))),
            target,
            first_picture: RefCell::new(None),
            width,
            height,
            largest_picture,
            byte_count: largest_picture * 4 + file,
        }))
    }

    /// The decoded frames, or `None` once released (Uno `CompositionImageSurface.Image is null`).
    pub fn frames(&self) -> Option<Rc<ImageFrames>> {
        self.frames.borrow().clone()
    }

    /// The size to scale the pictures of an animated image to; `None` for their own size.
    pub fn target(&self) -> Option<(u32, u32)> {
        self.target
    }

    /// How long each frame is shown. A change of the frame costs the time for the whole picture, in the
    /// file and as it is drawn, so the larger one of them says how short a frame can be. `None` once
    /// released.
    pub fn timing(&self) -> Option<AnimatedFrames> {
        Some(AnimatedFrames::from_image_frames(&*self.frames()?).for_pixels(self.largest_picture))
    }

    /// The first picture at the drawn size, kept for later calls: what a brush paints, and an `Image`
    /// that does not play. `None` once released, and when it cannot be decoded.
    pub fn first_picture(&self) -> Option<Arc<dyn Image>> {
        let frames = self.frames()?;
        if let Some(picture) = &*self.first_picture.borrow() {
            return Some(Arc::clone(picture));
        }
        let mut picture = frames.take_first_picture().ok()?;
        if let Some((width, height)) = self.target {
            picture = Arc::new(scale_image(picture.as_ref(), width, height));
        }
        *self.first_picture.borrow_mut() = Some(Arc::clone(&picture));
        Some(picture)
    }

    /// Whether the frames were released.
    pub fn is_released(&self) -> bool {
        self.frames.borrow().is_none()
    }

    /// The pixel size the image is drawn at (kept after a release, Uno `Size`).
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Uno `DecodedByteCount`: 4 bytes per pixel of one picture (the port draws the pictures
    /// themselves, so there is no separate texture to count), and the file of an animated image. That one
    /// holds the picture of the load at the size of the file or the drawn one, so the larger one counts.
    pub fn decoded_byte_count(&self) -> u64 {
        self.byte_count
    }

    /// Uno `ReleaseFrames`: drops the decoded frames, with the opened file of an animated image.
    pub(crate) fn release_frames(&self) {
        let released = (self.frames.borrow_mut().take(), self.first_picture.borrow_mut().take());
        drop(released);
    }
}

/// What an opened image source holds (Uno `ImageData`): nothing, an error, or a decoded surface.
#[derive(Clone, Default)]
pub enum ImageData {
    /// Uno `ImageData.Empty`.
    #[default]
    Empty,
    /// Uno `ImageData.FromError`, with the error message.
    Error(Rc<str>),
    /// Uno `ImageData.FromCompositionSurface`; `shared` is Uno `IsShared` (the bitmap cache's,
    /// which no single source releases).
    Surface {
        surface: Rc<ImageSurface>,
        shared: bool,
    },
}

impl ImageData {
    /// Uno `HasData`.
    pub fn has_data(&self) -> bool {
        matches!(self, ImageData::Surface { .. })
    }

    /// Whether this is an error.
    pub fn is_error(&self) -> bool {
        matches!(self, ImageData::Error(_))
    }

    /// The surface, if any.
    pub fn surface(&self) -> Option<&Rc<ImageSurface>> {
        match self {
            ImageData::Surface { surface, .. } => Some(surface),
            _ => None,
        }
    }

    /// The error message of an error.
    pub fn error_message(&self) -> Option<&str> {
        match self {
            ImageData::Error(message) => Some(message),
            _ => None,
        }
    }

    /// Uno `IsReleasable`: a surface this source owns (not shared through the cache).
    pub(crate) fn is_releasable(&self) -> bool {
        matches!(self, ImageData::Surface { shared: false, .. })
    }

    /// Whether both carry the same surface (`ReferenceEquals` on `CompositionSurface`).
    pub(crate) fn same_surface(&self, surface: Option<&Rc<ImageSurface>>) -> bool {
        match (self.surface(), surface) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Uno `GetByteCount`: the decoded bytes of a releasable surface, else 0.
    pub(crate) fn byte_count(&self) -> u64 {
        if self.is_releasable() {
            self.surface().map_or(0, |surface| surface.decoded_byte_count())
        } else {
            0
        }
    }

    /// Uno `ImageSource.ReleaseSurface`: releases the frames of a surface this source owns.
    pub(crate) fn release_surface(&self) {
        if self.is_releasable()
            && let Some(surface) = self.surface()
        {
            surface.release_frames();
        }
    }
}
