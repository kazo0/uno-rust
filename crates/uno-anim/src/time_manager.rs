//! The time manager: the active top-level timelines, the per-tick walk driven by the host's
//! `now_ns`, the one-animation-per-(object, property) registry and frame scheduling (ANIM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/timemgr.cpp
//!   winui@14364e6c src/dxaml/xcp/components/animation/TimeManager.cpp
//!
//! `CCoreServices::Tick` ticks the time manager before layout and drawing; here
//! `composition_target::frame` calls [`tick`] first. After the last layout it calls
//! [`tick_new_timelines`], "necessary for animated values to get set in this frame"
//! (xcpcore.cpp:6247-6270). The core reads no clock: `now_ns` is the host pump's time. Instead of
//! a frame scheduler, the timelines' `RequestAdditionalFrame` calls fold into [`next_tick_ns`],
//! which the host pump reads like `Dispatcher::next_wake` to decide when to run the next frame;
//! nothing in the core loops or sleeps (T-04-08).
//!
//! Unlike WinUI, a timeline that never ends is suspended while none of its element targets is on
//! the live tree (tracking/deviations/261223-iv2-off-tree-endless-storyboards.md).

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;

use uno_base::{ObjFlags, Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_UIELEMENT;
use uno_props::DependencyObject;

use crate::timeline::{self, ComputeStateParams, TimelineKind, with_state};
use crate::{animation, parallel_timeline};

/// One (object, property) -> animation entry (`m_hashTable`): the target is weak, the
/// animation strong, keyed by the target's address while the target lives.
struct PropertyAnimation {
    address: usize,
    target: Weak<DependencyObject>,
    property: PropertyIndex,
    animation: Strong<DependencyObject>,
}

thread_local! {
    /// Active top-level timelines, oldest first (`m_pTimelineListHead`, walked newest first).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static TIMELINES: ManuallyDrop<RefCell<Vec<Strong<DependencyObject>>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static ANIMATIONS: ManuallyDrop<RefCell<Vec<PropertyAnimation>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    /// The host time of the last tick (`m_rLastTickTime`, in ns).
    static LAST_TICK_NS: Cell<u64> = const { Cell::new(0) };
    /// The earliest frame requested since the last tick: `Some(0)` for "as soon as possible",
    /// `Some(t)` for an absolute host time, `None` for no request.
    static NEXT_FRAME_NS: Cell<Option<u64>> = const { Cell::new(None) };
}

fn address(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

/// `CTimeManager::Tick`: computes the state of every active timeline at `now_ns` (host time),
/// drops the ones that are no longer active, then raises the Completed events due this tick.
pub fn tick(now_ns: u64) {
    LAST_TICK_NS.with(|t| t.set(now_ns));
    NEXT_FRAME_NS.with(|n| n.set(None));
    compute_timelines(false);
    timeline::raise_pending_completed();
}

/// `CTimeManager::Tick(newTimelinesOnly = TRUE)`: the first tick of the timelines that were added
/// since the last one, at that tick's time (timemgr.cpp:256-261). It keeps the frame requests of
/// the running animations, and a Completed event that is due waits for the next [`tick`]: WinUI
/// queues it (Timeline.cpp:1134-1156) and runs no app code after this point of the frame.
pub fn tick_new_timelines() {
    compute_timelines(true);
}

/// The walk of `CTimeManager::Tick` over the active timelines, or over the new ones only.
fn compute_timelines(new_only: bool) {
    let parent = ComputeStateParams::root(LAST_TICK_NS.with(Cell::get) as f64 / 1e9);
    // Snapshot: Begin/Stop from a value-change callback must not re-enter the list borrow. A
    // timeline added during the walk stays new (timemgr.cpp:504-505).
    let snapshot: Vec<_> = TIMELINES.with(|t| {
        let timelines = t.borrow();
        let newest_first = timelines.iter().rev();
        newest_first
            .filter(|timeline| !new_only || with_state(timeline, |s| s.is_new))
            .cloned()
            .collect()
    });
    for timeline in snapshot {
        if !with_state(&timeline, |s| s.in_time_manager) {
            continue;
        }
        let suspended = timeline::never_ends(&timeline) && !has_target_on_live_tree(&timeline);
        with_state(&timeline, |s| {
            s.suspended = suspended;
            s.is_new = false;
        });
        if suspended {
            // It stays in the list while a target is alive: its clock follows the host time again
            // when that target returns. Once every target died nothing can bring it back, as when
            // WinUI drops a timeline nothing else references (timemgr.cpp:350-357).
            if !any_target(&timeline, |_| true) {
                remove_timeline(&timeline);
            }
            continue;
        }
        timeline::compute_state(&timeline, &parent);
        let is_paused = with_state(&timeline, |s| {
            s.kind == TimelineKind::Storyboard && s.storyboard.is_paused
        });
        if !timeline::is_in_active_state(&timeline) && !is_paused {
            remove_timeline(&timeline);
        }
    }
    ANIMATIONS.with(|a| a.borrow_mut().retain(|e| e.target.upgrade().is_some()));
}

/// Whether an animation in `timeline`'s timing tree has a target that is alive and passes `test`.
fn any_target(timeline: &DependencyObject, test: fn(Strong<DependencyObject>) -> bool) -> bool {
    if timeline::kind(timeline).is_group() {
        return parallel_timeline::children(timeline).iter().any(|child| any_target(child, test));
    }
    // Between a theme change and the next tick the owner stands for its replaced brush copy.
    animation::target(timeline)
        .or_else(|| animation::brush_owner(timeline))
        .is_some_and(|(target, _)| test(target))
}

/// Whether an animation in `timeline`'s timing tree has a target on the live tree.
fn has_target_on_live_tree(timeline: &DependencyObject) -> bool {
    any_target(timeline, is_on_live_tree)
}

/// Whether the first UIElement on `target`'s `parent()` chain, starting with `target` itself, is
/// live. A chain without a UIElement (a resource brush, a plain object) cannot be placed and
/// counts as on the tree.
fn is_on_live_tree(target: Strong<DependencyObject>) -> bool {
    let mut current = Some(target);
    while let Some(object) = current {
        if is_assignable_from(TypeIndex(TYPE_UIELEMENT), object.type_index()) {
            return object.header().flags().contains(ObjFlags::IN_LIVE_TREE);
        }
        current = object.parent();
    }
    true
}

/// Whether a target of a suspended timeline has returned to the live tree since the last tick.
fn suspended_timeline_returned() -> bool {
    let snapshot = TIMELINES.with(|t| t.borrow().clone());
    snapshot
        .iter()
        .any(|timeline| with_state(timeline, |s| s.suspended) && has_target_on_live_tree(timeline))
}

/// Whether any timeline is in the time manager (`CTimeManager::HasActiveTimelines`).
pub fn has_active_timelines() -> bool {
    TIMELINES.with(|t| !t.borrow().is_empty())
}

/// The host time at which the next tick is needed: `Some(0)` for the next frame, an absolute
/// time for a later deadline (a BeginTime, the next key time), or `None` when nothing is
/// scheduled. A paused, filling or suspended storyboard requests nothing, so an idle tree stays
/// idle; a suspended one asks for the next frame once a target is on the live tree again.
pub fn next_tick_ns() -> Option<u64> {
    if timeline::has_pending_completed() || suspended_timeline_returned() {
        return Some(0);
    }
    NEXT_FRAME_NS.with(Cell::get)
}

/// `ITickableFrameScheduler::RequestAdditionalFrame(delay_ms)`: folds a frame request into
/// [`next_tick_ns`]. A zero (or negative) delay means the next frame.
pub(crate) fn request_additional_frame(delay_ms: f64) {
    let request = if delay_ms <= 0.0 {
        0
    } else {
        LAST_TICK_NS
            .with(Cell::get)
            .saturating_add((delay_ms * 1e6) as u64)
    };
    NEXT_FRAME_NS.with(|n| {
        n.set(Some(
            n.get().map_or(request, |current| current.min(request)),
        ));
    });
}

/// `CTimeManager::AddTimeline`: enrolls a top-level timeline (once).
pub(crate) fn add_timeline(timeline: &Strong<DependencyObject>) {
    let added = with_state(timeline, |s| {
        let added = !std::mem::replace(&mut s.in_time_manager, true);
        s.is_new |= added;
        added
    });
    if added {
        TIMELINES.with(|t| t.borrow_mut().push(timeline.clone()));
    }
}

/// `CTimeManager::RemoveTimeline`.
pub(crate) fn remove_timeline(timeline: &Strong<DependencyObject>) {
    with_state(timeline, |s| s.in_time_manager = false);
    TIMELINES.with(|t| t.borrow_mut().retain(|x| !x.ptr_eq(timeline)));
}

/// Forgets the timelines and animations of an app that ends. None of them raises Completed.
pub fn reset() {
    let timelines = TIMELINES.with(|it| it.take());
    for timeline in &timelines {
        with_state(timeline, |s| s.in_time_manager = false);
    }
    // Dropped without a borrow, and before the clock: a drop can ask for a frame.
    drop((timelines, ANIMATIONS.with(|it| it.take()), timeline::take_pending_completed()));
    LAST_TICK_NS.with(|t| t.set(0));
    NEXT_FRAME_NS.with(|t| t.set(None));
}

/// `CTimeManager::GetAnimationOnProperty`.
pub(crate) fn animation_on_property(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Strong<DependencyObject>> {
    let key = address(object);
    ANIMATIONS.with(|a| {
        a.borrow()
            .iter()
            .find(|e| e.address == key && e.property == property && e.target.upgrade().is_some())
            .map(|e| e.animation.clone())
    })
}

/// `CTimeManager::SetAnimationOnProperty`: inserts or replaces the property's animation.
pub(crate) fn set_animation_on_property(
    object: &Strong<DependencyObject>,
    property: PropertyIndex,
    animation: &Strong<DependencyObject>,
) {
    clear_animation_on_property(object, property);
    ANIMATIONS.with(|a| {
        a.borrow_mut().push(PropertyAnimation {
            address: address(object),
            target: object.downgrade(),
            property,
            animation: animation.clone(),
        });
    });
}

/// `CTimeManager::ClearAnimationOnProperty`.
pub(crate) fn clear_animation_on_property(object: &DependencyObject, property: PropertyIndex) {
    let key = address(object);
    ANIMATIONS.with(|a| {
        a.borrow_mut()
            .retain(|e| !(e.address == key && e.property == property));
    });
}

/// Drops `animation`'s entry for a target that has died (`CAnimation::UpdateAnimation`'s
/// expired-target branch).
pub(crate) fn clear_animation_for_dead_target(
    property: PropertyIndex,
    animation: &Strong<DependencyObject>,
) {
    ANIMATIONS.with(|a| {
        a.borrow_mut()
            .retain(|e| !(e.property == property && e.animation.ptr_eq(animation)));
    });
}
