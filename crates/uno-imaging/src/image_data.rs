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

use std::cell::RefCell;
use std::rc::Rc;

use uno_gfx::ImageFrames;

/// A decoded image (Uno `CompositionImageSurface`): its frames until released, and its pixel size.
pub struct ImageSurface {
    frames: RefCell<Option<Rc<ImageFrames>>>,
    width: u32,
    height: u32,
    byte_count: u64,
}

impl ImageSurface {
    /// Wraps decoded frames. `frames` has at least one frame (the decoder contract).
    pub fn new(frames: Rc<ImageFrames>) -> Rc<ImageSurface> {
        let first = &frames.frames()[0];
        let (width, height) = (first.width(), first.height());
        let byte_count = frames
            .frames()
            .iter()
            .map(|frame| u64::from(frame.width()) * u64::from(frame.height()) * 4)
            .sum();
        Rc::new(ImageSurface {
            frames: RefCell::new(Some(frames)),
            width,
            height,
            byte_count,
        })
    }

    /// The decoded frames, or `None` once released (Uno `CompositionImageSurface.Image is null`).
    pub fn frames(&self) -> Option<Rc<ImageFrames>> {
        self.frames.borrow().clone()
    }

    /// Whether the frames were released.
    pub fn is_released(&self) -> bool {
        self.frames.borrow().is_none()
    }

    /// The pixel size of the first frame (kept after a release, Uno `Size`).
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Uno `DecodedByteCount`: 4 bytes per pixel of the decoded frames (the port draws the frames
    /// themselves, so there is no separate texture to count).
    pub fn decoded_byte_count(&self) -> u64 {
        self.byte_count
    }

    /// Uno `ReleaseFrames`: drops the decoded frames.
    pub(crate) fn release_frames(&self) {
        let frames = self.frames.borrow_mut().take();
        drop(frames);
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
