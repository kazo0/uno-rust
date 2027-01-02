//! Decoded images nothing displays, kept for [`release_delay_ns`] in case they are displayed again,
//! and released sooner, oldest first, while together they hold more than
//! [`max_undisplayed_image_bytes`] (Uno `PendingImageReleases`, `FeatureConfiguration.Image`).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/PendingImageReleases.cs
//!   uno@2644c82a6f src/Uno.UI/FeatureConfiguration.cs
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp (`CCoreServices::TrimMemoryOnSurfaceWrappers`)
//!
//! WinUI frees the surfaces of an image that left the tree once it has been off it for
//! `sc_imageSurfaceWrapperReleaseDelayMilliseconds` (1 s); Uno adds the byte limit. Times are the
//! host time of the current pump (`DispatcherQueue::now_ns`), never a clock (D-18), and the delay
//! runs on a `DispatcherQueueTimer`.
//!
//! A release runs at the end of a frame's layout pass (`on_layout_pass_completed`, called by the
//! frame pipeline) or from a posted check. Uno requests an additional frame for the check when a
//! window has bounds; the core cannot see windows from here, so the check is always posted to the
//! `DispatcherQueue` (Uno's no-window branch). An `Image` subscribes as it enters the live tree,
//! so one moved within a turn has subscribed again before any check runs.
//!
//! UI thread only. Each wait list is ordered by start (`BTreeMap` keyed by a sequence number), so
//! starting a wait is `O(log n)`, never a walk of the waits under way.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;

use uno_base::Weak;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherQueueTimer};
use uno_props::DependencyObject;

use crate::image_data::ImageData;

/// 1 `TimeSpan` tick is 100 ns.
const NS_PER_TICK: u64 = 100;

/// Uno `FeatureConfiguration.Image.MaxUndisplayedImageBytes` desktop default (128 MB).
const DEFAULT_MAX_UNDISPLAYED_IMAGE_BYTES: u64 = 128 * 1024 * 1024;

/// WinUI `sc_imageSurfaceWrapperReleaseDelayMilliseconds` (corep.h): 1 s.
const DEFAULT_RELEASE_DELAY_NS: u64 = 1_000_000_000;

/// What a wait releases when it ends.
pub(crate) enum ReleaseAction {
    /// What a source decoded while nothing subscribes to it (Uno `ReleaseUnused`).
    Unused(Weak<DependencyObject>),
    /// Data a source replaced and nothing holds anymore.
    Replaced(Weak<DependencyObject>, ImageData),
    /// A plain callback (`PendingImageReleases.Add(bytes, action)` for callers outside a source).
    Callback(fn(usize), usize),
}

/// A started wait (Uno `PendingImageReleases.Entry`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry(u64);

struct EntryData {
    bytes: u64,
    release: ReleaseAction,
    since_ns: u64,
    layout_pass: u64,
}

struct State {
    /// Waits of the release delay, in the order they started (the order they end in).
    waits: BTreeMap<u64, EntryData>,
    /// Data released after the layout pass, in the order it was let go.
    after_pass: BTreeMap<u64, EntryData>,
    pending_bytes: u64,
    layout_pass: u64,
    next_id: u64,
    timer: Option<DispatcherQueueTimer>,
    timer_due_at: u64,
    /// The id of the dispatcher queue that the timer was started on, 0 for none. The timer of a queue
    /// that is gone says that it runs, and never ticks.
    timer_queue: u64,
    /// The id of the dispatcher queue that holds the check, 0 for none. The check is lost with its
    /// queue, so it counts only while that is the queue of today.
    check_queue: u64,
}

thread_local! {
    // Thread end: the waits go without their release, so only pictures, weak references and the timer do.
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            waits: BTreeMap::new(),
            after_pass: BTreeMap::new(),
            pending_bytes: 0,
            layout_pass: 0,
            next_id: 1,
            timer: None,
            timer_due_at: 0,
            timer_queue: 0,
            check_queue: 0,
        })
    };
    static MAX_UNDISPLAYED_IMAGE_BYTES: Cell<u64> = const { Cell::new(DEFAULT_MAX_UNDISPLAYED_IMAGE_BYTES) };
    static RELEASE_DELAY_NS: Cell<u64> = const { Cell::new(DEFAULT_RELEASE_DELAY_NS) };
}

/// Uno `FeatureConfiguration.Image.MaxUndisplayedImageBytes`: the memory decoded images nothing
/// displays may keep; 0 releases each of them after the layout pass.
pub fn max_undisplayed_image_bytes() -> u64 {
    MAX_UNDISPLAYED_IMAGE_BYTES.with(Cell::get)
}

/// Sets [`max_undisplayed_image_bytes`].
pub fn set_max_undisplayed_image_bytes(bytes: u64) {
    MAX_UNDISPLAYED_IMAGE_BYTES.with(|value| value.set(bytes));
}

/// Uno `PendingImageReleases.ReleaseDelay` (WinUI's 1 s; tests override it, as WinUI's do with
/// `m_testOverrideImageSurfaceWrapperReleaseDelay`).
pub fn release_delay_ns() -> u64 {
    RELEASE_DELAY_NS.with(Cell::get)
}

/// Sets [`release_delay_ns`] and re-arms the timer for the first wait.
pub fn set_release_delay_ns(delay_ns: u64) {
    RELEASE_DELAY_NS.with(|value| value.set(delay_ns));
    start_timer();
}

fn now_ns() -> u64 {
    DispatcherQueue::get_for_current_thread()
        .and_then(|queue| queue.now_ns())
        .unwrap_or(0)
}

/// Starts a wait of `bytes` that runs `release(ctx)` when it ends (Uno `Add(bytes, action)`).
pub fn add_callback(bytes: u64, release: fn(usize), ctx: usize) -> Entry {
    add(bytes, ReleaseAction::Callback(release, ctx), false)
}

/// Uno `Add`: starts the wait of decoded data nothing displays, the release delay or, with
/// `after_pass`, until after the layout pass (data that was replaced, once its replacement is
/// drawn). Never releases anything before it returns. An image that goes while the thread ends can
/// come after the table: then nothing waits, and no pump comes for a check or a timer.
pub(crate) fn add(bytes: u64, release: ReleaseAction, after_pass: bool) -> Entry {
    let started = STATE.try_with(|state| {
        let mut state = state.borrow_mut();
        let id = state.next_id;
        state.next_id += 1;
        let data = EntryData {
            bytes,
            release,
            since_ns: now_ns(),
            layout_pass: state.layout_pass,
        };
        if after_pass {
            state.after_pass.insert(id, data);
        } else {
            state.waits.insert(id, data);
        }
        state.pending_bytes += bytes;
        (Entry(id), state.pending_bytes > max_undisplayed_image_bytes())
    });
    let Ok((entry, over_limit)) = started else {
        return Entry(0);
    };
    if after_pass || over_limit {
        request_check();
    } else {
        start_timer();
    }
    entry
}

/// Uno `Remove`: ends the wait without releasing (the data is displayed again).
pub fn remove(entry: Entry) {
    let removed = take(entry.0);
    drop(removed);
}

fn take(id: u64) -> Option<EntryData> {
    // A source dropped during thread-local teardown may end its waits after this table is gone.
    STATE
        .try_with(|state| {
            let mut state = state.borrow_mut();
            let data = state.waits.remove(&id).or_else(|| state.after_pass.remove(&id))?;
            state.pending_bytes -= data.bytes;
            Some(data)
        })
        .ok()
        .flatten()
}

/// Whether the wait has not ended (Uno `Entry.IsPending`).
pub fn is_pending(entry: Entry) -> bool {
    STATE.with(|state| {
        let state = state.borrow();
        state.waits.contains_key(&entry.0) || state.after_pass.contains_key(&entry.0)
    })
}

/// Uno `Resize`: updates the size of waiting data (a decode in flight that completed).
pub(crate) fn resize(entry: Entry, bytes: u64) {
    let over_limit = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let State {
            waits,
            after_pass,
            pending_bytes,
            ..
        } = &mut *state;
        let data = waits.get_mut(&entry.0).or_else(|| after_pass.get_mut(&entry.0))?;
        *pending_bytes = *pending_bytes + bytes - data.bytes;
        data.bytes = bytes;
        Some(*pending_bytes > max_undisplayed_image_bytes())
    });
    if over_limit == Some(true) {
        request_check();
    }
}

/// The bytes the waiting images hold.
pub fn pending_bytes() -> u64 {
    STATE.with(|state| state.borrow().pending_bytes)
}

/// Uno `OnLayoutPassStarting`, called by the frame pipeline before its layout.
pub fn on_layout_pass_starting() {
    STATE.with(|state| state.borrow_mut().layout_pass += 1);
}

/// Uno `OnLayoutPassCompleted`, called by the frame pipeline once the frame's layout (and the
/// Loaded it raises) is done: releases the undisplayed images now due.
pub fn on_layout_pass_completed() {
    let due = STATE.with(|state| {
        let state = state.borrow();
        !state.after_pass.is_empty() || is_over_limit(&state) || is_first_wait_due(&state)
    });
    if due {
        release_due(true);
    } else {
        start_timer();
    }
}

fn is_over_limit(state: &State) -> bool {
    state.pending_bytes > max_undisplayed_image_bytes()
}

fn due_at(entry: &EntryData) -> u64 {
    entry.since_ns.saturating_add(release_delay_ns())
}

fn is_first_wait_due(state: &State) -> bool {
    state
        .waits
        .first_key_value()
        .is_some_and(|(_, first)| now_ns() >= due_at(first))
}

/// At the end of a pass, only what was let go before it began: what was let go during it is at
/// the end of each queue.
fn is_from_this_pass(state: &State, entry: &EntryData, at_layout_pass_end: bool) -> bool {
    at_layout_pass_end && entry.layout_pass == state.layout_pass
}

fn run(release: ReleaseAction) {
    match release {
        ReleaseAction::Unused(source) => {
            if let Some(source) = source.upgrade() {
                crate::image_source::release_unused(&source);
            }
        }
        ReleaseAction::Replaced(source, data) => {
            if let Some(source) = source.upgrade() {
                crate::image_source::forget_held(&source, &data);
            }
            data.release_surface();
        }
        ReleaseAction::Callback(release, ctx) => release(ctx),
    }
}

/// Runs each release that waits now, for an app that ends. One that starts during this waits for
/// the next app.
pub fn release_waiting() {
    let end = STATE.with(|state| state.borrow().next_id);
    let next = || {
        STATE.with(|state| {
            let state = state.borrow();
            state.after_pass.keys().chain(state.waits.keys()).copied().find(|&id| id < end)
        })
    };
    while let Some(id) = next() {
        if let Some(entry) = take(id) {
            run(entry.release);
        }
    }
}

/// Uno `ReleaseDue`.
fn release_due(at_layout_pass_end: bool) {
    if !at_layout_pass_end {
        STATE.with(|state| state.borrow_mut().check_queue = 0);
    }
    let mut waits_for_next_pass = false;

    loop {
        let next = STATE.with(|state| {
            let state = state.borrow();
            state.after_pass.first_key_value().map(|(id, entry)| {
                (*id, is_from_this_pass(&state, entry, at_layout_pass_end))
            })
        });
        let Some((id, from_this_pass)) = next else {
            break;
        };
        if from_this_pass {
            waits_for_next_pass = true;
            break;
        }
        if let Some(entry) = take(id) {
            run(entry.release);
        }
    }

    // The waits end in order; over the limit, the oldest go first. An open still in flight (no
    // bytes yet) is skipped then, as releasing it early would not bring the total under the limit.
    let now = now_ns();
    let mut cursor = STATE.with(|state| state.borrow().waits.first_key_value().map(|(id, _)| *id));
    while let Some(id) = cursor {
        let step = STATE.with(|state| {
            let state = state.borrow();
            let entry = state.waits.get(&id)?;
            let next = state.waits.range(id + 1..).next().map(|(id, _)| *id);
            let over_limit = is_over_limit(&state);
            let due = now >= due_at(entry) || (over_limit && entry.bytes > 0);
            Some((next, over_limit, due, is_from_this_pass(&state, entry, at_layout_pass_end)))
        });
        let Some((mut next, over_limit, due, from_this_pass)) = step else {
            cursor = STATE.with(|state| state.borrow().waits.first_key_value().map(|(id, _)| *id));
            continue;
        };
        if from_this_pass {
            waits_for_next_pass |= due || over_limit;
            break;
        }
        if due {
            if let Some(entry) = take(id) {
                run(entry.release);
            }
            // A release can end other waits, the next one included; the walk then starts over.
            if let Some(next_id) = next
                && !STATE.with(|state| state.borrow().waits.contains_key(&next_id))
            {
                next = STATE.with(|state| state.borrow().waits.first_key_value().map(|(id, _)| *id));
            }
        } else if !over_limit {
            break;
        }
        cursor = next;
    }

    if waits_for_next_pass {
        request_check();
    } else {
        start_timer();
    }
}

/// Requests a check when the first wait ends, so it ends on an idle UI too.
fn start_timer() {
    let now = now_ns();
    let due = STATE.with(|state| {
        let state = state.borrow();
        state.waits.first_key_value().map(|(_, first)| due_at(first).max(now))
    });
    let Some(due) = due else {
        return;
    };
    let queue = DispatcherQueue::get_for_current_thread().map_or(0, |queue| queue.id());
    let running = STATE.with(|state| {
        let state = state.borrow();
        state
            .timer
            .as_ref()
            .is_some_and(|timer| timer.is_running() && state.timer_queue == queue && state.timer_due_at <= due)
    });
    if running {
        return;
    }
    let needs_timer = STATE.with(|state| state.borrow().timer.is_none());
    if needs_timer {
        let timer = DispatcherQueueTimer::new();
        timer.add_tick(on_timer_tick, std::ptr::null_mut());
        STATE.with(|state| state.borrow_mut().timer = Some(timer));
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.timer_due_at = due;
        state.timer_queue = queue;
        if let Some(timer) = &state.timer {
            let ticks = i64::try_from((due - now).div_ceil(NS_PER_TICK).max(1)).unwrap_or(i64::MAX);
            let _ = timer.set_interval(ticks);
            let _ = timer.start();
        }
    });
}

extern "C" fn on_timer_tick(_ctx: *mut c_void) {
    // One-shot (Uno `IsRepeating = false`).
    let pending = STATE.with(|state| {
        let state = state.borrow();
        if let Some(timer) = &state.timer {
            let _ = timer.stop();
        }
        !state.waits.is_empty()
    });
    if pending {
        request_check();
    }
}

fn request_check() {
    // No dispatcher to run the check: the data waits until one exists.
    let Some(queue) = DispatcherQueue::get_for_current_thread() else {
        return;
    };
    if STATE.with(|state| state.borrow().check_queue) != queue.id()
        && queue.try_enqueue(DispatcherQueuePriority::Normal, run_check, std::ptr::null_mut())
    {
        STATE.with(|state| state.borrow_mut().check_queue = queue.id());
    }
}

extern "C" fn run_check(_ctx: *mut c_void) {
    release_due(false);
}
