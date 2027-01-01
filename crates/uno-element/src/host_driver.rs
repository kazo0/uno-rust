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

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use uno_appmodel::{Clipboard, DisplayInformation};
use uno_base::Weak;
use uno_composition::FrameSnapshot;
use uno_dispatch::{DispatchError, DispatcherQueue};
use uno_gfx::DrawingFactory;
use uno_host::input_event::{InputEvent, InputKind};
use uno_imaging::{asset_loader, pending_image_releases};
use uno_props::DependencyObject;
use uno_styling::Application;
use uno_types::SizeF;

use crate::automation::framework_element_automation_peer;
use crate::composition_target::{self, frame_status, layout_is_clean};
use crate::content_root::ContentRoot;
use crate::dropdowns::{auto_suggest_box, combo_box};
use crate::input_manager::{InputError, InputResult, window_input};
use crate::layout_manager::LayoutError;
use crate::repeater::recycle_pool_factory;
use crate::selectors::{collection_view_source, selector};
use crate::text_editing::text_command_bar_flyout;
use crate::transition_target::TransitionTarget;
use crate::{
    access_key_manager, data_template, flyout_base, focus_manager, image, key_tip_manager, live_tree, popup,
    popup_root, simple_transitions, tool_tip_service,
};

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

/// The earlier of two times. `u64::MAX` is the time of a timer that never fires, so it is no wake:
/// a host would add it to its clock.
fn earlier(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.into_iter().chain(b).filter(|&at| at != u64::MAX).min()
}

/// How often [`HostDriver::end`] pumps for the work that an ending app posts, and how often
/// `clear_lists` goes over the tables.
const END_ROUNDS: u32 = 8;

thread_local! {
    /// A [`drop_dead`] of this thread runs.
    static DROPPING: Cell<bool> = const { Cell::new(false) };
}

/// Takes the entries whose owner is gone out of `table`, and drops each one after the borrow: that can
/// run code of the app. Says whether there was one. Each type of entry makes a copy of this
/// function, so it does nothing else. One entry at a time is smaller than a list of them. It takes
/// no more entries than there are now: the drop of one can add the next one without end. Inside of such a
/// drop it does nothing, for any table: each drop could begin the next one until the stack is used up. What
/// is dead then goes with the next call, and a reader finds only entries whose owner lives.
pub(crate) fn drop_dead<T>(table: &RefCell<Vec<T>>, owner: fn(&T) -> &Weak<DependencyObject>) -> bool {
    if DROPPING.replace(true) {
        return false;
    }
    let mut gone = false;
    let entries = table.borrow().len(); // not in the head of the loop, which would keep the borrow
    for _ in 0..entries {
        let dead = {
            let mut table = table.borrow_mut();
            table.iter().position(|entry| owner(entry).upgrade().is_none()).map(|index| table.remove(index))
        };
        if dead.is_none() {
            break;
        }
        gone = true;
    }
    DROPPING.set(false);
    gone
}

/// One round over the tables that hold something for an owner they do not hold. Says whether
/// something went.
fn drop_dead_owners() -> bool {
    framework_element_automation_peer::drop_dead_peers()
        | combo_box::drop_dead_data()
        | auto_suggest_box::drop_dead_data()
        | collection_view_source::drop_dead_sources()
        | selector::drop_dead_selectors()
        | text_command_bar_flyout::drop_dead_flyouts()
        | text_command_bar_flyout::drop_dead_menus()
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
    /// [`HostDriver::end`] was called.
    ended: Cell<bool>,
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
            ended: Cell::new(false),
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
    ///
    /// The queue takes over the time first, also in [`HostDriver::frame`]: a timer that a handler
    /// starts counts from now and not from the last pump, which can be long ago.
    pub fn input(&self, event: &InputEvent<'_>, now_ns: u64) -> Result<InputResult, InputError> {
        if self.ended.get() {
            return Ok(InputResult::default());
        }
        let _ = self.queue.advance(now_ns);
        let result = window_input(&self.root, event)?;
        if !matches!(event.kind, InputKind::Activated | InputKind::Deactivated) {
            self.owe_frame();
        }
        Ok(result)
    }

    /// The window has this size in DIPs and this scale now ([`ContentRoot::set_metrics`]). The host
    /// calls it for both at once, and updates what its display service answers and the scale of the
    /// images before. Values that are the ones of before, or not valid, do nothing.
    pub fn set_metrics(&self, size: SizeF, scale: f32, now_ns: u64) {
        if self.ended.get() {
            return;
        }
        let metrics = || (self.root.size(), self.root.rasterization_scale());
        let before = metrics();
        let _ = self.queue.advance(now_ns);
        self.root.set_metrics(size, scale);
        if metrics() != before {
            self.owe_frame();
        }
    }

    /// Runs posted work and due timers once, without drawing.
    pub fn drain(&self, now_ns: u64) -> Result<Next, DispatchError> {
        if self.ended.get() {
            return Ok(Next::default());
        }
        self.drains.set(self.drains.get() + 1);
        if self.queue.pump(now_ns)?.needs_frame {
            self.owe_frame();
        }
        Ok(self.next(now_ns))
    }

    /// What the host does next, seen from `now_ns`. Reads state and changes nothing.
    pub fn next(&self, now_ns: u64) -> Next {
        if self.ended.get() {
            return Next::default();
        }
        let now = self.time(now_ns);
        let wake = self.queue.next_wake();
        if self.in_flight.get() || !self.visible.get() {
            return Next { draw: false, wake_at_ns: earlier(wake, None) };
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
        if self.ended.get() {
            return;
        }
        self.owed.set(false);
        self.retry_at_ns.set(None);
        self.in_flight.set(true);
        self.frames.set(self.frames.get() + 1);
    }

    /// Makes the picture: one commit, then at most `settle` rounds of pump and commit while work is
    /// due or the layout is dirty. Nothing is pumped before the first commit: `Loaded` handlers
    /// would see the size that the window had before. After [`HostDriver::end`] it is empty.
    pub fn frame(
        &self,
        now_ns: u64,
        factory: &dyn DrawingFactory,
        settle: u32,
    ) -> Result<FrameSnapshot, DriverError> {
        if self.ended.get() {
            let (size_px, scale) = ((0, 0), self.root.rasterization_scale());
            return Ok(FrameSnapshot { items: Vec::new(), damage: Vec::new(), size_px, scale });
        }
        let now = self.time(now_ns);
        let _ = self.queue.advance(now);
        let mut snapshot = composition_target::frame(&self.root, factory, now)?;
        for _ in 0..settle {
            if self.queue.next_wake() != Some(0) && layout_is_clean(&self.root) {
                break;
            }
            self.queue.pump(now)?;
            snapshot = composition_target::frame(&self.root, factory, now)?;
        }
        if !self.visible.get() && !self.ended.get() {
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
                // `begin_frame` has cleared `owed`, so a frame that is owed here was asked for in this one.
                if self.shown.get() && !self.owed.get() && !frame_status(&self.root, self.time(now_ns)).again {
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
        if self.ended.get() || self.visible.replace(visible) == visible {
            return;
        }
        if visible {
            self.owe_frame();
        } else {
            composition_target::window_hidden();
        }
    }

    /// Ends the app, so that the next one can start on this thread with a new queue and a new driver.
    /// The app hears `Window.Closed`, the `Closed` of its flyouts and dialogs, and `Unloaded`; it
    /// cannot refuse. After it [`HostDriver::next`] is empty and the other calls do nothing. Call it
    /// from the loop of the host and while the queue lives: without one the app hears nothing.
    pub fn end(&self, now_ns: u64) {
        if self.ended.get() {
            return;
        }
        self.set_visible(false);
        // From here on, so that a handler that comes back here does not begin once more.
        self.ended.set(true);
        let now = self.time(now_ns);
        let _ = self.queue.advance(now);
        Application::exit();
        self.leave(now);
        // Twice, because a release function can add a handler. A drop can post work, and left there it
        // would leave an "is scheduled" mark for the next app.
        for _ in 0..2 {
            self.clear_lists();
            self.leave(now);
        }
        // No timer and no pass of the next app would end these waits.
        pending_image_releases::release_waiting();
        uno_props::visual_sync::clear_frame_request();
    }

    /// Empties the lists of this thread, and the one of the root, that would call the app that ends,
    /// ask for frames or change what the next app does. Each list is taken out before it is dropped,
    /// because a release function can come back into it.
    fn clear_lists(&self) {
        TransitionTarget::release_all(); // it stops storyboards, so it comes before the time manager
        uno_anim::time_manager::reset();
        Application::reset();
        DisplayInformation::clear_handlers();
        Clipboard::clear_handlers();
        focus_manager::clear_static_handlers();
        access_key_manager::reset();
        composition_target::clear_callbacks();
        simple_transitions::clear_background_transitions();
        live_tree::clear_waiting();
        image::on_window_gone();
        self.root.state().changed_handlers().take();
        // What holds elements and images of the app. It comes last, when its owners are gone.
        tool_tip_service::reset();
        #[cfg(feature = "sample-edit")]
        crate::sample_edit::clear();
        data_template::clear_pools();
        recycle_pool_factory::clear();
        asset_loader::drop_image_requests();
        // An entry can hold the owner of another one. What a release function adds without end stays;
        // the next use of its table drops it.
        for _ in 0..END_ROUNDS {
            if !drop_dead_owners() {
                break;
            }
        }
        uno_props::text_formatting::drop_dead_foregrounds();
    }

    /// Takes the content out and runs what that posts, a few times at most: work can post itself.
    fn leave(&self, now: u64) {
        self.take_content_out();
        for _ in 0..END_ROUNDS {
            if self.queue.next_wake() != Some(0) || self.queue.pump(now).is_err() {
                break;
            }
            self.take_content_out(); // a handler can have opened something again
        }
    }

    /// Closes what is open, then lets the content leave. WinUI closes the popups of a window that
    /// goes without an event (`CPopupRoot::CloseAllPopupsForTreeReset`), but its flyouts and dialogs
    /// hear that their target or popup went, and raise `Closed` (`FlyoutBase`,
    /// ContentDialog_Partial.cpp, `OnPopupChildUnloaded`).
    fn take_content_out(&self) {
        let root = self.root.state();
        for popup in popup_root::open_popups(root) {
            if !popup::is_open(&popup) {
                continue;
            }
            if let Some(flyout) = popup::associated_flyout(&popup) {
                flyout_base::hide(&flyout);
            } else if popup::is_content_dialog(&popup) {
                popup::set_open(&popup, false);
            }
        }
        key_tip_manager::on_access_key_mode_changed(root);
        // Also a flyout whose `Closing` was cancelled.
        if let Some(popups) = root.popup_root() {
            popup_root::close_all_silently(&popups);
        }
        // An empty root would only post work for `Loaded` once more.
        if self.root.root_visual().is_some() {
            let _ = self.root.set_root_visual(None); // only content that comes in can be refused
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
