//! Dirty flags of the element -> visual synchronisation: which objects changed since the frame
//! pipeline last looked at them, and where in the tree they are.
//!
//! Not a port of one file; the shape is WinUI's `CUIElement::NWSetSubgraphDirty`. A change sets
//! a flag on the object and a "something below you changed" flag on every ancestor, stopping at
//! the first ancestor that has it, so the walk can skip clean subtrees. The sync and the record
//! walk run separately (the C ABI's `uno_window_frame` syncs without recording), so each has its
//! own ancestor flag.
//!
//! The invariant that makes the early stop safe: the `parent()` of a marked object has the
//! matching path flag, until a walk visits that parent. A walk that clears a parent's flags also
//! visits the children it enumerates; a child it does not enumerate keeps its own flags and is
//! found when its parent enumerates it again.
//!
//! Every mark also requests a frame ([`frame_requested`]), for a host that draws only when asked.
//! The flags themselves cannot say that: some elements are marked again after every sync.
//!
//! Framework-internal: nothing here is part of the projected API.

use std::cell::Cell;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_CANVAS_ZINDEX, TYPE_UIELEMENT};

use crate::dependency_object::DependencyObject;
use crate::dependency_property::PropertyChange;
use crate::inherited_properties::property_inherits;
use crate::text_formatting::family_of;

/// This object's visual must be synchronised.
pub const SELF: u8 = 1;
/// This object's visual and those of its whole subtree must be synchronised.
pub const FORCE: u8 = 2;
/// A descendant has [`SELF`] or [`FORCE`].
pub const SYNC_PATH: u8 = 4;
/// The record walk must visit this object.
pub const RENDER: u8 = 8;
/// A descendant has [`RENDER`].
pub const RENDER_PATH: u8 = 16;

/// The flags of the sync walk.
pub const SYNC: u8 = SELF | FORCE | SYNC_PATH;
/// The flags of the record walk.
pub const RECORD: u8 = RENDER | RENDER_PATH;

/// A new object is dirty for both walks.
pub(crate) const ALL: u8 = SYNC | RECORD;

thread_local! {
    // ponytail: one flag per thread, not per window; move it to the content root if one thread
    // ever hosts two windows.
    static FRAME_REQUESTED: Cell<bool> = const { Cell::new(false) };
}

/// Asks for a frame.
pub fn request_frame() {
    FRAME_REQUESTED.set(true);
}

/// Whether anything was marked, or a frame was asked for, since [`clear_frame_request`].
pub fn frame_requested() -> bool {
    FRAME_REQUESTED.get()
}

/// Forgets the request. The frame pipeline calls it once the frame it prepares has every mark.
pub fn clear_frame_request() {
    FRAME_REQUESTED.set(false);
}

/// The object's flags, unchanged.
pub fn peek(object: &DependencyObject) -> u8 {
    object.visual_dirty.get()
}

/// Clears the flags in `mask` and returns the ones that were set.
pub fn take(object: &DependencyObject, mask: u8) -> u8 {
    let flags = object.visual_dirty.get();
    object.visual_dirty.set(flags & !mask);
    flags & mask
}

fn set(object: &DependencyObject, flags: u8) {
    object.visual_dirty.set(object.visual_dirty.get() | flags);
    request_frame();
}

/// Sets `path` on the ancestors of `object`, up to the first that has all of it. The object's own
/// flags never stop the climb: a walk may have cleared the parent without visiting the object.
fn mark_ancestors(object: &DependencyObject, path: u8) {
    let mut current = object.parent();
    while let Some(ancestor) = current {
        if peek(&ancestor) & path == path {
            break;
        }
        set(&ancestor, path);
        current = ancestor.parent();
    }
}

/// The object's own visual is out of date.
pub fn mark_self(object: &DependencyObject) {
    set(object, SELF);
    mark_ancestors(object, SYNC_PATH);
}

/// The visuals of the object and of everything below it may be out of date.
pub fn mark_force(object: &DependencyObject) {
    set(object, SELF | FORCE);
    mark_ancestors(object, SYNC_PATH);
}

/// The object's content must be recorded again.
pub fn mark_render(object: &DependencyObject) {
    set(object, RENDER);
    mark_ancestors(object, RENDER_PATH);
}

/// The record walk must look at the object's children.
pub fn mark_render_path(object: &DependencyObject) {
    set(object, RENDER_PATH);
    mark_ancestors(object, RENDER_PATH);
}

/// An effective value of `object` changed. Runs before any callback of the change, so a class
/// hook that does not chain to its base cannot lose the mark.
///
/// An inherited property marks the subtree: a child with a local value gets no change of its own,
/// but its flow-direction mirror compares itself with its parent.
pub(crate) fn on_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if property_inherits(change.property) || family_of(change.property).is_some() {
        mark_force(object);
    } else {
        mark_self(object);
    }
    // `Canvas.ZIndex` orders the parent's children.
    if change.property.0 == PROP_CANVAS_ZINDEX
        && let Some(parent) = object.parent()
    {
        mark_self(&parent);
    }
}

/// The parent link of `child` changed from `old` to `new`. Only elements take part: the sync
/// itself parents a `RenderTransform` to its element.
pub(crate) fn on_parent_changed(
    child: &DependencyObject,
    old: Option<&Strong<DependencyObject>>,
    new: Option<&Strong<DependencyObject>>,
) {
    if !is_assignable_from(TypeIndex(TYPE_UIELEMENT), child.type_index()) {
        return;
    }
    // Climbs from the child, so a detached subtree that was marked while it had no parent gives
    // its new ancestors the path whatever flags it already carries.
    mark_force(child);
    mark_ancestors(child, RENDER_PATH);
    for parent in [old, new].into_iter().flatten() {
        mark_self(parent);
    }
}
