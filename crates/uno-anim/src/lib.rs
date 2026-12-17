//! Animation (ANIM-01..04): timelines, storyboards, key frames, easing and the pump-driven time
//! manager.
//!
//! Plan 04-03 lands the timing engine (`Timeline`, `Storyboard`, the time manager and the
//! animation core) with a minimal `DoubleAnimation`; plan 04-06 adds the remaining animation
//! types, key frames and easing. The engine reads no clock and spawns no thread: the host pump
//! passes `now_ns` to [`time_manager::tick`] through `composition_target::frame`.

#![forbid(unsafe_code)]

pub mod animation;
pub mod double_animation;
pub mod parallel_timeline;
pub mod storyboard;
pub mod time_manager;
pub mod timeline;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_TIMELINE;
use uno_props::{ClassVTable, DependencyObject};

pub use double_animation::DoubleAnimation;
pub use storyboard::{Storyboard, StoryboardError};
pub use timeline::{ClockState, register_completed_callback, unregister_completed_callback};

/// The abstract `Timeline` base every timeline class chains to.
pub(crate) static TIMELINE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TIMELINE),
    validate_set: Some(timeline::validate_set),
    ..ClassVTable::EMPTY
};

/// Moves a group's children into the release worklist when it is freed.
pub(crate) fn drain_timeline(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    object.class_data_mut::<timeline::TimelineState, _>(|s| out.append(&mut s.children));
}

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    static VTABLES: [&ClassVTable; 2] = [
        &double_animation::DOUBLE_ANIMATION_VTABLE,
        &storyboard::STORYBOARD_VTABLE,
    ];
    &VTABLES
}
