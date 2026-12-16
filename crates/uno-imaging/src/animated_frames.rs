//! Animated image frame stepping from caller-supplied time (LAYT-09, D-18).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/AnimatedImageFrameProvider.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs
//!
//! The core reads no clock (D-18): the host passes the elapsed time (in nanoseconds) and
//! [`AnimatedFrames::frame_at`] maps it to a frame index from the durations `sk_codec`
//! reported. Zero-duration frames use the 100 ms minimum Uno and browsers apply
//! (`SkiaImageDecoder.cs:94`: `durations[i] = duration > 0 ? duration : 100`). `loop_count` is
//! `None` for an infinite animation, or `Some(n)` for `n` repeats after the first play
//! (`Some(0)` plays once); after the last allowed play the final frame stays.

use uno_gfx::ImageFrames;

/// Minimum frame duration in milliseconds for a zero-duration frame (Uno
/// `SkiaImageDecoder.cs:94`; the GIF/browser minimum).
pub const MIN_FRAME_DURATION_MS: u32 = 100;

/// Frame durations and loop count for an animated image; pure time -> frame index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimatedFrames {
    durations_ns: Vec<u64>,
    loop_count: Option<u32>,
}

impl AnimatedFrames {
    /// Builds the timing from per-frame durations in milliseconds (as `sk_codec` reports them)
    /// and the animation loop count (`None` = infinite, `Some(0)` = play once, `Some(n)` = `n`
    /// repeats). A zero duration becomes [`MIN_FRAME_DURATION_MS`].
    pub fn new(durations_ms: &[u32], loop_count: Option<u32>) -> Self {
        let durations_ns = durations_ms
            .iter()
            .map(|&ms| {
                let ms = if ms == 0 { MIN_FRAME_DURATION_MS } else { ms };
                u64::from(ms) * 1_000_000
            })
            .collect();
        Self {
            durations_ns,
            loop_count,
        }
    }

    /// Builds the timing from a decoded [`ImageFrames`].
    pub fn from_image_frames(frames: &ImageFrames) -> Self {
        Self::new(frames.durations_ms(), frames.loop_count())
    }

    /// Per-frame durations in nanoseconds (after the zero-duration minimum is applied).
    pub fn durations_ns(&self) -> &[u64] {
        &self.durations_ns
    }

    /// The loop count: `None` = infinite, `Some(0)` = play once, `Some(n)` = `n` repeats.
    pub fn loop_count(&self) -> Option<u32> {
        self.loop_count
    }

    /// The number of frames.
    pub fn len(&self) -> usize {
        self.durations_ns.len()
    }

    /// Whether there are no frames.
    pub fn is_empty(&self) -> bool {
        self.durations_ns.is_empty()
    }

    /// The frame displayed at `elapsed_ns` since the animation started.
    ///
    /// A frame's interval is half-open: at the exact sum of the earlier durations the next
    /// frame is shown. After the last frame the animation loops per the loop count; once a
    /// finite loop count is exhausted the last frame stays.
    pub fn frame_at(&self, elapsed_ns: u64) -> usize {
        let count = self.durations_ns.len();
        if count <= 1 {
            return 0;
        }
        let total: u128 = self.durations_ns.iter().map(|&d| u128::from(d)).sum();
        if total == 0 {
            return 0;
        }
        let elapsed = u128::from(elapsed_ns);
        let looped = match self.loop_count {
            None => elapsed % total,
            Some(0) => {
                if elapsed >= total {
                    return count - 1;
                }
                elapsed
            }
            Some(repeats) => {
                let plays = u128::from(repeats) + 1;
                if elapsed >= total * plays {
                    return count - 1;
                }
                elapsed % total
            }
        };
        let mut remaining = looped;
        for (index, &duration) in self.durations_ns.iter().enumerate() {
            let duration = u128::from(duration);
            if remaining < duration {
                return index;
            }
            remaining -= duration;
        }
        count - 1
    }
}
