//! Animated image frame stepping from caller-supplied time (LAYT-09, D-18).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/AnimatedImageFrameProvider.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs
//!   winui@14364e6c src/dxaml/xcp/components/imaging/AsyncImageDecoder.cpp
//!
//! The core reads no clock (D-18): the host passes its time (in nanoseconds), and the durations
//! `sk_codec` reported say which frame is shown. Zero-duration frames use the 100 ms minimum Uno
//! and browsers apply (`SkiaImageDecoder.cs:94`: `durations[i] = duration > 0 ? duration : 100`).
//! `loop_count` is `None` for an infinite animation, or `Some(n)` for `n` repeats after the first
//! play (`Some(0)` plays once); after the last allowed play the final frame stays.
//!
//! [`FrameClock`] is the clock of an image that plays. As WinUI's `SharedState` it knows the frame,
//! when that ends and the plays that are left, so a step does not add up the durations of the file.

use uno_gfx::ImageFrames;

/// Minimum frame duration in milliseconds for a zero-duration frame (Uno
/// `SkiaImageDecoder.cs:94`; the GIF/browser minimum).
pub const MIN_FRAME_DURATION_MS: u32 = 100;

/// How long a frame is shown at least, for each pixel that a change has to touch. That is every pixel
/// of the picture, also when the frame is one pixel in a file of 2 KB: 0.8 to 2.8 ns for each on the PC
/// where it was measured. So such a file leaves the UI thread time for the app
/// (`tracking/deviations/12.1-large-frame-time.md`). For 1920 x 1080 it is 8.3 ms.
pub const MIN_NS_PER_PIXEL: u64 = 4;

/// How many missed frames a playing image catches up. After more of them, for example when the page
/// was in a background tab, it goes on with the next frame. Without a limit one tick would decode
/// everything that was missed, up to the whole file, and frames that take longer to decode than they are
/// shown would leave each tick more to catch up than the one before.
pub const MAX_MISSED_FRAMES: usize = 4;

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

    /// The timing of an image whose change of the frame touches `pixels` pixels: no frame is shorter
    /// than [`MIN_NS_PER_PIXEL`] for each of them.
    pub fn for_pixels(mut self, pixels: u64) -> Self {
        let shortest = pixels.saturating_mul(MIN_NS_PER_PIXEL);
        for duration in &mut self.durations_ns {
            *duration = shortest.max(*duration);
        }
        self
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

    /// The frame that belongs to `elapsed_ns` since the animation started. An `Image` has a
    /// [`FrameClock`], which differs after a long pause; this is what its tests compare it with.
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

/// Which frame of a playing image is shown, and until when (WinUI `m_currentFrame`, `m_currentLoop` and
/// `m_nextDesiredPresentTime`). The host passes its time to each step.
#[derive(Clone, Debug)]
pub struct FrameClock {
    timing: AnimatedFrames,
    position: Position,
}

#[derive(Clone, Copy, Debug)]
struct Position {
    frame: u32,
    /// The host time at which the frame ends.
    ends_ns: u64,
    /// The plays after this one; `None` for an endless animation.
    plays_left: Option<u32>,
}

impl FrameClock {
    /// Begins with the first frame at the host time `now_ns`.
    pub fn new(timing: AnimatedFrames, now_ns: u64) -> Self {
        let first = timing.durations_ns.first().copied().unwrap_or(0);
        let position = Position {
            frame: 0,
            ends_ns: now_ns.saturating_add(first),
            plays_left: timing.loop_count,
        };
        Self { timing, position }
    }

    /// Goes to the frame that is shown at `now_ns`. Returns it with the time until it ends, or with
    /// `None` when the animation is over and its last frame stays.
    ///
    /// Up to [`MAX_MISSED_FRAMES`] frame changes are caught up, and the ends of the frames stay as they
    /// were. After more of them the next frame begins now, also when the animation would be over.
    pub fn advance(&mut self, now_ns: u64) -> (u32, Option<u64>) {
        let mut position = self.position;
        for _ in 0..=MAX_MISSED_FRAMES {
            if now_ns < position.ends_ns {
                self.position = position;
                return (position.frame, Some(position.ends_ns - now_ns));
            }
            let Some(next) = self.after(position, position.ends_ns) else {
                self.position = position;
                return (position.frame, None);
            };
            position = next;
        }
        if let Some(next) = self.after(self.position, now_ns) {
            self.position = next;
        }
        (self.position.frame, Some(self.position.ends_ns.saturating_sub(now_ns)))
    }

    /// Goes on at `now_ns` after a stop, however long that was: a frame that has ended meanwhile ends
    /// now, so the next step shows the one after it. Returns the time until the end of the frame.
    pub fn resume(&mut self, now_ns: u64) -> u64 {
        self.position.ends_ns = self.position.ends_ns.max(now_ns);
        self.position.ends_ns - now_ns
    }

    /// The frame after `position`, shown from `starts_ns`; `None` after the last frame of the last play.
    fn after(&self, position: Position, starts_ns: u64) -> Option<Position> {
        let (frame, plays_left) = if position.frame as usize + 1 < self.timing.len() {
            (position.frame + 1, position.plays_left)
        } else {
            let plays_left = match position.plays_left {
                None => None,
                Some(left) => Some(left.checked_sub(1)?),
            };
            (0, plays_left)
        };
        let duration = *self.timing.durations_ns.get(frame as usize)?;
        Some(Position { frame, ends_ns: starts_ns.saturating_add(duration), plays_left })
    }
}
