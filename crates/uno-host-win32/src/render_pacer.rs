//! Display-driven frame pacing for the software context: `DwmFlush` after present, degrading to
//! a timer after repeated failures (port of Uno's `Win32RenderPacer`).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32RenderPacer.cs

use std::time::Duration;

/// After this many consecutive `DwmFlush` failures the pacer stops calling it and paces with a
/// timer instead (Uno `DwmFlushFailureThreshold = 3`).
pub const DWM_FLUSH_FAILURE_THRESHOLD: u32 = 3;

/// Timer fallback interval: 60 Hz (Uno's default `FrameRate`).
const FALLBACK_INTERVAL: Duration = Duration::from_nanos(16_666_667);

/// Paces the render thread to the DWM compositor's vsync, degrading permanently to a timer
/// after [`DWM_FLUSH_FAILURE_THRESHOLD`] consecutive failures.
pub struct RenderPacer {
    follow_refresh_rate: bool,
    consecutive_failures: u32,
    degraded: bool,
}

impl RenderPacer {
    pub fn new(follow_refresh_rate: bool) -> Self {
        Self {
            follow_refresh_rate,
            consecutive_failures: 0,
            degraded: false,
        }
    }

    /// True once the pacer has degraded to the timer.
    pub fn is_degraded(&self) -> bool {
        self.degraded
    }

    /// Blocks until the next frame is due: the compositor's next vsync when following the
    /// refresh rate, otherwise the timer deadline.
    pub fn wait_for_next_frame(&mut self) {
        if self.follow_refresh_rate && !self.degraded {
            // SAFETY: DwmFlush takes no arguments and is safe to call from any thread.
            let ok = unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() >= 0 };
            self.note_flush(ok);
            if ok {
                return;
            }
        }
        std::thread::sleep(FALLBACK_INTERVAL);
    }

    /// Records one `DwmFlush` outcome; returns true when the flush succeeded.
    pub fn note_flush(&mut self, ok: bool) -> bool {
        if ok {
            self.consecutive_failures = 0;
        } else {
            self.consecutive_failures = self.consecutive_failures.saturating_add(1);
            if self.consecutive_failures >= DWM_FLUSH_FAILURE_THRESHOLD {
                self.degraded = true;
            }
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrades_after_three_consecutive_failures_and_resets_on_success() {
        let mut pacer = RenderPacer::new(true);
        assert!(!pacer.note_flush(false));
        assert!(!pacer.is_degraded());
        pacer.note_flush(false);
        assert!(!pacer.is_degraded());
        pacer.note_flush(true);
        assert!(!pacer.is_degraded(), "a success resets the consecutive count");
        pacer.note_flush(false);
        pacer.note_flush(false);
        assert!(!pacer.is_degraded());
        pacer.note_flush(false);
        assert!(
            pacer.is_degraded(),
            "the third consecutive failure degrades to the timer"
        );
    }
}
