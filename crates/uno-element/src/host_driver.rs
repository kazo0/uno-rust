//! `HostDriver`: what every host does around a frame (HOST-01, HOST-02). It holds the dispatcher
//! queue and the content root of a window, and after each call it says what the host does next: draw
//! now, wake at a time, or nothing.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositionTarget.RenderScheduling.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_CompositionTarget.cs
//!
//! Followed from Uno: a request while one is outstanding adds nothing, a request during a frame is
//! kept for the next one, and a frame that is owed stays owed until a host has shown it. Not taken
//! over: the call out to the host (`InvalidateRender`) and the lock, because here the host asks.
//! The pauses after a fault are a rule of this port.
//!
//! The driver has no loop, no thread and no clock (D-95): the host owns them and brings the time.
//! `drain` belongs to "work was posted", [`Next::draw`] to "ask the system for a frame" and
//! [`Next::wake_at_ns`] to one timer. A host without a surface calls `set_visible(false)`.
//!
//! A host keeps the driver in an `Rc` outside its own `RefCell`: handlers of the app run inside
//! `input`, `drain` and `frame`, and a call out of them comes back here. So all methods take
//! `&self`, and no borrow is open while code of the app runs.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use uno_composition::FrameSnapshot;
use uno_dispatch::{DispatchError, DispatcherQueue};
use uno_gfx::DrawingFactory;
use uno_host::input_event::{InputEvent, InputKind};

use crate::composition_target::{self, frame_status, layout_is_clean};
use crate::content_root::ContentRoot;
use crate::input_manager::{InputError, InputResult, window_input};
use crate::layout_manager::LayoutError;

/// What the host does next. The default, no draw and no wake, means: wait for an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Next {
    /// A frame is due now: `begin_frame`, `frame`, `finished`.
    pub draw: bool,
    /// The host time at which to call `drain`. 0, or any time that is over, means now: work is
    /// posted or a timer is due.
    pub wake_at_ns: Option<u64>,
}

/// What became of the frame that `begin_frame` started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOutcome {
    /// The picture is on the surface.
    Shown,
    /// Not shown, but the surface is good again: draw now.
    Again,
    /// Not shown, or the frame or its drawing gave an error: draw after a pause.
    Later,
    /// The app gave no picture. After a picture that was shown this means "nothing changed", unless
    /// the core still asks for a frame; else it counts as a fault.
    Empty,
}

/// Why `HostDriver::frame` gave no picture. The errors of the drawing are the host's: it owns the
/// surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverError {
    /// The dispatcher failed to pump.
    Dispatch(DispatchError),
    /// Layout did not settle.
    Layout(LayoutError),
}

impl fmt::Display for DriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DriverError::Dispatch(error) => write!(f, "pump: {error:?}"),
            DriverError::Layout(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for DriverError {}

impl From<DispatchError> for DriverError {
    fn from(error: DispatchError) -> DriverError {
        DriverError::Dispatch(error)
    }
}

impl From<LayoutError> for DriverError {
    fn from(error: LayoutError) -> DriverError {
        DriverError::Layout(error)
    }
}

const RETRY_FIRST_NS: u64 = 16_000_000;
const RETRY_MAX_NS: u64 = 1_000_000_000;

/// The pause before the next try after `failures` in a row (from 1): 16 ms, doubled each time, at
/// most 1 s. So a fault that stays does not keep a processor core busy or fill the log.
fn retry_delay(failures: u32) -> u64 {
    (RETRY_FIRST_NS << failures.saturating_sub(1).min(6)).min(RETRY_MAX_NS)
}

fn earlier(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.into_iter().chain(b).min()
}

/// The queue, the content root and the frame schedule of one window.
pub struct HostDriver {
    // Fields are dropped in this order: the root needs the queue when it goes.
    root: Rc<ContentRoot>,
    queue: DispatcherQueue,
    visible: Cell<bool>,
    in_flight: Cell<bool>,
    /// A frame has to be drawn whatever `frame_status` says.
    owed: Cell<bool>,
    /// A picture has reached the surface.
    shown: Cell<bool>,
    failures: Cell<u32>,
    /// The end of the pause after a fault.
    retry_at_ns: Cell<Option<u64>>,
    frames: Cell<u64>,
    drains: Cell<u64>,
}

impl HostDriver {
    /// Takes the queue that the host made on this thread and makes the content root. The first frame
    /// is owed.
    pub fn new(queue: DispatcherQueue) -> HostDriver {
        HostDriver {
            root: Rc::new(ContentRoot::new()),
            queue,
            visible: Cell::new(true),
            in_flight: Cell::new(false),
            owed: Cell::new(true),
            shown: Cell::new(false),
            failures: Cell::new(0),
            retry_at_ns: Cell::new(None),
            frames: Cell::new(0),
            drains: Cell::new(0),
        }
    }

    /// The content root of the window.
    pub fn content_root(&self) -> &Rc<ContentRoot> {
        &self.root
    }

    /// The dispatcher queue of the window.
    pub fn queue(&self) -> &DispatcherQueue {
        &self.queue
    }

    /// The host time, which never goes back behind the latest drain. A stale time from the system
    /// would start a pause again that is over.
    fn time(&self, now_ns: u64) -> u64 {
        now_ns.max(self.queue.now_ns().unwrap_or(0))
    }

    /// Delivers one event to the content root. It owes one frame, because an event can change what
    /// only a frame brings up to date, such as the focus rectangle. The activation of the window
    /// alone changes nothing visible that is not marked.
    pub fn input(&self, event: &InputEvent<'_>, _now_ns: u64) -> Result<InputResult, InputError> {
        let result = window_input(&self.root, event)?;
        if !matches!(event.kind, InputKind::Activated | InputKind::Deactivated) {
            self.owe_frame();
        }
        Ok(result)
    }

    /// Runs posted work and due timers once, without drawing.
    pub fn drain(&self, now_ns: u64) -> Result<Next, DispatchError> {
        self.drains.set(self.drains.get() + 1);
        if self.queue.pump(now_ns)?.needs_frame {
            self.owe_frame();
        }
        Ok(self.next(now_ns))
    }

    /// What the host does next, seen from `now_ns`. Reads state and changes nothing.
    pub fn next(&self, now_ns: u64) -> Next {
        let now = self.time(now_ns);
        let wake = self.queue.next_wake();
        if self.in_flight.get() || !self.visible.get() {
            return Next { draw: false, wake_at_ns: wake };
        }
        if let Some(end) = self.retry_at_ns.get().filter(|&end| end > now) {
            return Next { draw: false, wake_at_ns: earlier(wake, Some(end)) };
        }
        let status = frame_status(&self.root, now);
        Next { draw: self.owed.get() || status.again, wake_at_ns: earlier(wake, status.wake_at_ns) }
    }

    /// The host starts to make a frame: nothing is owed any more, and a pause is over. The host calls
    /// [`HostDriver::finished`] after it in every case, also after an error; else the frame stays in
    /// flight for good and nothing is drawn again.
    pub fn begin_frame(&self) {
        self.owed.set(false);
        self.retry_at_ns.set(None);
        self.in_flight.set(true);
        self.frames.set(self.frames.get() + 1);
    }

    /// Makes the picture: one commit, then at most `settle` rounds of pump and commit while work is
    /// due or the layout is dirty. Nothing is pumped before the first commit: `Loaded` handlers
    /// would see the size that the window had before.
    pub fn frame(
        &self,
        now_ns: u64,
        factory: &dyn DrawingFactory,
        settle: u32,
    ) -> Result<FrameSnapshot, DriverError> {
        let now = self.time(now_ns);
        let mut snapshot = composition_target::frame(&self.root, factory, now)?;
        for _ in 0..settle {
            if self.queue.next_wake() != Some(0) && layout_is_clean(&self.root) {
                break;
            }
            self.queue.pump(now)?;
            snapshot = composition_target::frame(&self.root, factory, now)?;
        }
        if !self.visible.get() {
            // The commit takes the window for visible again, also when a handler has just hidden it.
            composition_target::window_hidden();
        }
        Ok(snapshot)
    }

    /// The frame is no longer in flight.
    pub fn finished(&self, outcome: FrameOutcome, now_ns: u64) -> Next {
        self.in_flight.set(false);
        match outcome {
            FrameOutcome::Shown => {
                self.shown.set(true);
                self.failures.set(0);
            }
            FrameOutcome::Again => self.owe_frame(),
            FrameOutcome::Later => self.pause(now_ns),
            // A layout that fails leaves its marks, so the core asks for a frame for good. Without
            // the pause the host would draw without end.
            FrameOutcome::Empty => {
                if self.shown.get() && !frame_status(&self.root, self.time(now_ns)).again {
                    self.failures.set(0);
                } else {
                    self.pause(now_ns);
                }
            }
        }
        self.next(now_ns)
    }

    /// One more failure in a row: a frame is owed after the pause.
    fn pause(&self, now_ns: u64) {
        let failures = self.failures.get().saturating_add(1);
        self.failures.set(failures);
        self.retry_at_ns.set(Some(self.time(now_ns).saturating_add(retry_delay(failures))));
        self.owe_frame();
    }

    /// The system asks for a repaint, or the host needs a frame for a reason of its own.
    pub fn owe_frame(&self) {
        self.owed.set(true);
    }

    /// Whether the window can be seen. A hidden one draws nothing and none of the framework's own
    /// work wakes it; the timers of the app go on (D-06). When it is seen again, a frame is owed.
    /// A call that changes nothing does nothing.
    pub fn set_visible(&self, visible: bool) {
        if self.visible.replace(visible) == visible {
            return;
        }
        if visible {
            self.owe_frame();
        } else {
            composition_target::window_hidden();
        }
    }

    /// Whether the window can be seen.
    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }

    /// The failed frames in a row.
    pub fn failures(&self) -> u32 {
        self.failures.get()
    }

    /// The frames that were begun, shown or not.
    pub fn frames(&self) -> u64 {
        self.frames.get()
    }

    /// The calls of [`HostDriver::drain`].
    pub fn drains(&self) -> u64 {
        self.drains.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    #[test]
    fn retry_delay_doubles_from_16_ms() {
        let delays: Vec<u64> = (1..=7).map(|failures| retry_delay(failures) / MS).collect();
        assert_eq!(delays, [16, 32, 64, 128, 256, 512, 1000]);
    }

    #[test]
    fn retry_delay_is_never_above_a_second() {
        assert_eq!(retry_delay(1000), 1000 * MS);
        assert_eq!(retry_delay(u32::MAX), 1000 * MS);
    }

    #[test]
    fn retry_delay_gives_at_most_70_retries_in_60_s() {
        let mut at = 0;
        let retries = (1..).take_while(|&failures| {
            at += retry_delay(failures);
            at <= 60_000 * MS
        });
        assert!(retries.count() <= 70);
    }
}
