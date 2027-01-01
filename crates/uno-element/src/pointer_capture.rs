//! Pointer capture (TREE-04): the per-root registry of captured pointers, the capture and
//! release rules, and `PointerCaptureLost` raising.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/PointerInputProcessor.cpp
//!     (SetPointerCapture :1742, ReleasePointerCapture :1579, ReleaseAllPointerCaptures :1843)
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp
//!     (CleanPointerElementObject :371)
//!     (ProcessPointerInput :423-470, a pointer that is taken away)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/PointerCapture.cs
//! Implements: Microsoft.UI.Xaml.UIElement
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//!
//! **Rules (WinUI `SetPointerCapture`).** A pointer can be captured only while it is pressed
//! (`IsPointerDown`) and only when no other element holds it; asking for the same pointer again
//! from the owner returns true without a second host call, and asking from another element
//! returns false (T-05-14, no capture hijack). One explicit capture per pointer, held as a weak
//! reference so a removed element is never kept alive. The host is told through
//! `HostServices.set_pointer_capture` when a pointer gains its capture and when it loses it,
//! always in pairs (T-05-13, no stuck host capture).
//!
//! **Losing the capture** removes the entry first, then calls the host and raises
//! `PointerCaptureLost` once (bubbling from the former owner) — except for an element that
//! has left the live tree, where the event is suppressed (the element is dead; WinUI
//! `CleanPointerElementObject`). No borrow of the root's input state is held while the event
//! handler runs (ADR 0003).

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::tables::EVENT_UIELEMENT_POINTERCAPTURELOST;
use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_types::Point;

use crate::content_root::root_state_for_element;
use crate::event_manager::raise_routed_event;
use crate::input_manager::RootInputState;
use crate::live_tree::{children_of, is_live};
use crate::pointer::{Pointer, PointerPoint, PointerRoutedEventArgs};

/// The `UIElement.PointerCaptureLost` routed event.
pub(crate) const CAPTURE_LOST: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST);

/// One captured pointer: the pointer value at capture time and its (weak) owner.
struct CaptureEntry {
    pointer_id: u32,
    pointer: Pointer,
    owner: Weak<DependencyObject>,
}

/// The per-root capture registry: pointer id -> capturing element (weak reference).
#[derive(Default)]
pub(crate) struct PointerCaptureRegistry {
    entries: Vec<CaptureEntry>,
}

impl PointerCaptureRegistry {
    /// The element currently holding `pointer_id`, if any (dead owners read as none).
    pub(crate) fn captured_by(&self, pointer_id: u32) -> Option<Strong<DependencyObject>> {
        self.entries
            .iter()
            .find(|entry| entry.pointer_id == pointer_id)
            .and_then(|entry| entry.owner.upgrade())
    }

    /// The pointers `element` currently has captured.
    pub(crate) fn captures_of(&self, element: &DependencyObject) -> Vec<Pointer> {
        self.entries
            .iter()
            .filter(|entry| {
                entry
                    .owner
                    .upgrade()
                    .is_some_and(|owner| std::ptr::eq(&*owner, element))
            })
            .map(|entry| entry.pointer)
            .collect()
    }

    /// The pointer ids `element` currently has captured.
    pub(crate) fn ids_of(&self, element: &DependencyObject) -> Vec<u32> {
        self.entries
            .iter()
            .filter(|entry| {
                entry
                    .owner
                    .upgrade()
                    .is_some_and(|owner| std::ptr::eq(&*owner, element))
            })
            .map(|entry| entry.pointer_id)
            .collect()
    }

    /// Adds a capture entry, replacing any stale entry for the same pointer id.
    fn insert(&mut self, pointer: Pointer, owner: Weak<DependencyObject>) {
        let pointer_id = pointer.pointer_id as u32;
        self.entries.retain(|entry| {
            entry.pointer_id != pointer_id || entry.owner.upgrade().is_some()
        });
        self.entries.push(CaptureEntry {
            pointer_id,
            pointer,
            owner,
        });
    }

    /// Removes the entry for `pointer_id`; the owner is `None` when it was already dead.
    fn remove(&mut self, pointer_id: u32) -> Option<(Option<Strong<DependencyObject>>, Pointer)> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.pointer_id == pointer_id)?;
        let entry = self.entries.remove(index);
        Some((entry.owner.upgrade(), entry.pointer))
    }
}

/// The pointer point used for a capture-lost event when no last point was recorded.
fn default_point(pointer: Pointer) -> PointerPoint {
    PointerPoint {
        pointer_id: pointer.pointer_id,
        device_type: pointer.device_type,
        timestamp: 0,
        position: Point { x: 0.0, y: 0.0 },
        properties: Default::default(),
    }
}

/// Raises `PointerCaptureLost` bubbling from `owner` with the pointer at `point`.
fn raise_capture_lost(
    owner: &Strong<DependencyObject>,
    pointer: Pointer,
    point: PointerPoint,
) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(PointerRoutedEventArgs::new(
        pointer,
        0,
        point,
        vec![point],
    ));
    args.set_original_source(Some(owner.clone()));
    raise_routed_event(owner, CAPTURE_LOST, &mut args)
}

/// Tries to capture `pointer` for `element` in the root state `state` (T-05-14).
///
/// Fails when the pointer is not pressed, `pointer` is not in contact, the element is not
/// live, or another element holds the pointer. Re-capturing from the owner returns true
/// without a second host call. On a new capture the host is told once (`capture = 1`).
pub(crate) fn try_capture_in_root(
    state: &RefCell<RootInputState>,
    host_window: u64,
    element: &Strong<DependencyObject>,
    pointer: &Pointer,
) -> bool {
    if !is_live(element) || pointer.pointer_id < 0 {
        return false;
    }
    let pointer_id = pointer.pointer_id as u32;
    {
        let mut input = state.borrow_mut();
        let pressed = input
            .pointers
            .get(&pointer_id)
            .is_some_and(|state| state.pressed);
        if !pressed || !pointer.is_in_contact {
            return false;
        }
        match input.captures.captured_by(pointer_id) {
            Some(owner) if owner.ptr_eq(element) => return true,
            Some(_) => return false,
            None => {}
        }
        let over_capture = input.pointers.get(&pointer_id).is_some_and(|state| {
            state
                .over_chain
                .iter()
                .filter_map(Weak::upgrade)
                .any(|element_in_chain| element_in_chain.ptr_eq(element))
        });
        input.captures.insert(*pointer, element.downgrade());
        if let Some(pointer_state) = input.pointers.get_mut(&pointer_id) {
            pointer_state.capture_over = Some(over_capture);
        }
    }
    uno_host::services::set_pointer_capture(host_window, pointer_id, true);
    true
}

/// Releases `pointer_id` from the registry in `state`: removes the entry, clears the pointer
/// state's capture-over flag, tells the host (`capture = 0`) and, when `raise_event` is set and
/// the owner is still live, raises `PointerCaptureLost` once on the former owner.
///
/// Returns `None` when `pointer_id` was not captured; `Some(handled)` otherwise.
pub(crate) fn release_for_pointer(
    state: &RefCell<RootInputState>,
    host_window: u64,
    pointer_id: u32,
    point: Option<PointerPoint>,
    raise_event: bool,
) -> Option<bool> {
    let (owner, pointer, point) = {
        let mut input = state.borrow_mut();
        let (owner, pointer) = input.captures.remove(pointer_id)?;
        let last_point = point
            .or_else(|| input.pointers.get(&pointer_id).and_then(|state| state.last_point))
            .unwrap_or_else(|| default_point(pointer));
        if let Some(pointer_state) = input.pointers.get_mut(&pointer_id) {
            pointer_state.capture_over = None;
        }
        (owner, pointer, last_point)
    };
    uno_host::services::set_pointer_capture(host_window, pointer_id, false);
    let mut handled = false;
    if raise_event
        && let Some(owner) = owner
        && is_live(&owner)
    {
        handled = raise_capture_lost(&owner, pointer, point);
    }
    Some(handled)
}

/// Ends a pointer that is taken from the tree (a cancel, or a finger that starts a pan): drops
/// its state, releases its capture, and raises `PointerCaptureLost` once. When nothing held the
/// pointer, the innermost element it was over gets the event all the same: a list row never
/// captures, and no Released or Exited follows that would end its pressed look.
///
/// WinUI PointerInputProcessor.cpp:442-470 (`!bReleasedCapture`); Uno
/// UIElement.Pointers.cs:1343-1345 (`forceCaptureLostEvent`).
pub(crate) fn end_taken_pointer(
    state: &RefCell<RootInputState>,
    host_window: u64,
    pointer: Pointer,
    point: PointerPoint,
) -> bool {
    let pointer_id = pointer.pointer_id as u32;
    // The state goes first, so no handler can capture the pointer again (`pressed` is asked for).
    let over_chain = state
        .borrow_mut()
        .pointers
        .remove(&pointer_id)
        .map(|state| state.over_chain)
        .unwrap_or_default();
    release_for_pointer(state, host_window, pointer_id, Some(point), true).unwrap_or_else(|| {
        over_chain
            .iter()
            .filter_map(Weak::upgrade)
            .find(is_live)
            .is_some_and(|leaf| raise_capture_lost(&leaf, pointer, point))
    })
}

/// Captures `pointer` for `element` (the `UIElement::capture_pointer` backing function).
pub(crate) fn try_capture(element: &Strong<DependencyObject>, pointer: &Pointer) -> bool {
    let Some(root) = root_state_for_element(element) else {
        return false;
    };
    try_capture_in_root(root.input_state(), root.host_window(), element, pointer)
}

/// Releases `element`'s capture of `pointer`, raising `PointerCaptureLost` once when it held it.
pub(crate) fn release(element: &Strong<DependencyObject>, pointer: &Pointer) {
    if pointer.pointer_id < 0 {
        return;
    }
    let pointer_id = pointer.pointer_id as u32;
    let Some(root) = root_state_for_element(element) else {
        return;
    };
    let owned = root
        .input_state()
        .borrow()
        .captures
        .captured_by(pointer_id)
        .is_some_and(|owner| owner.ptr_eq(element));
    if owned {
        release_for_pointer(root.input_state(), root.host_window(), pointer_id, None, true);
    }
}

/// Releases every capture held by `element` (the `UIElement::release_pointer_captures` backing
/// function), raising `PointerCaptureLost` once per pointer.
pub(crate) fn release_all(element: &Strong<DependencyObject>) {
    let Some(root) = root_state_for_element(element) else {
        return;
    };
    let ids = root.input_state().borrow().captures.ids_of(element);
    for pointer_id in ids {
        release_for_pointer(root.input_state(), root.host_window(), pointer_id, None, true);
    }
}

/// The pointers `element` currently has captured (the `UIElement::pointer_captures` backing
/// function).
pub(crate) fn captures_of(element: &Strong<DependencyObject>) -> Vec<Pointer> {
    let Some(root) = root_state_for_element(element) else {
        return Vec::new();
    };
    root.input_state().borrow().captures.captures_of(element)
}

/// Releases every capture held by `element` when it is collapsed or disabled (it is still live,
/// so `PointerCaptureLost` is raised once per pointer and the host capture is cleared, T-05-13).
pub(crate) fn release_all_for(element: &DependencyObject) {
    if let Some(element) = Weak::from_ref(element).upgrade() {
        release_all(&element);
    }
}

/// Releases every capture held by `element` without raising `PointerCaptureLost` (the element
/// is leaving the live tree; the host capture is still cleared, T-05-13).
pub(crate) fn release_all_for_leaving(element: &Strong<DependencyObject>) {
    let Some(root) = root_state_for_element(element) else {
        return;
    };
    let ids = root.input_state().borrow().captures.ids_of(element);
    for pointer_id in ids {
        release_for_pointer(root.input_state(), root.host_window(), pointer_id, None, false);
    }
}

/// Releases every capture held by any element in `root`'s subtree without raising the event
/// (used when a content root's root visual is replaced and the root is unregistered first).
pub(crate) fn release_all_in_subtree(root: &Strong<DependencyObject>) {
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        release_all_for_leaving(&element);
        stack.extend(children_of(&element));
    }
}
