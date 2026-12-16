//! `ImageFrames`: the decoded frames of an image (or wrapped pixels), their per-frame durations
//! and the animation loop count (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs

use std::sync::Arc;

use crate::image::Image;

/// One or more decoded frames in display order. A still image has one frame; an animated
/// GIF/APNG/WebP has several. The type owns its frames.
pub struct ImageFrames {
    frames: Vec<Arc<dyn Image>>,
    durations_ms: Vec<u32>,
    loop_count: Option<u32>,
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
        }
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
