//! Focus management (TREE-06): the per-root focused element, focusability, focus changes and
//! the `FocusManager` surface.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/focusmgr.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FocusManager.cpp
//!   winui@14364e6c src/dxaml/xcp/components/focus/inc/FocusSelection.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/FocusManager.mux.cs
//! Implements: Microsoft.UI.Xaml.Input.FocusManager
//!
//! **One manager per content root** (`CFocusManager` is owned by `CContentRoot`): the focused
//! element is held weakly (T-05-29), so a removed element is never kept alive, and the real
//! focus state is remembered alongside it. `update_focus` is the port of
//! `CFocusManager::UpdateFocus` (focusmgr.cpp:1830): set the old element's `FocusState` to
//! `Unfocused`, publish the new focused element, set the new element's `FocusState`, then raise
//! `LostFocus` on the old element and `GotFocus` on the new one, each as a bubbling routed
//! event with the old element as `OriginalSource`. The focused element is also published to the
//! root's input state as the keyboard target (`RootInputState::keyboard_target`, read by plan
//! 05-13).
//!
//! `UIElement::focus(FocusState)` (`CUIElement::Focus`, uielement.cpp:6282) goes through
//! `SetFocusedElement` (focusmgr.cpp:112): a target that is not focusable is replaced by its
//! first focusable descendant (`GetFirstFocusableElement`), and a target with no focusable
//! descendant fails without changing anything. `FocusState::Unfocused` is never a valid focus
//! request (WinUI throws; here `focus` returns false).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, PROP_UIELEMENT_FOCUSSTATE,
};
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_props::{DependencyObject, Value};

use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::event_manager::raise_routed_event;
use crate::focus_events::{
    FocusMovementResult, FocusNavigationDirection, FocusState,
};
use crate::focus_properties;
use crate::live_tree::is_live_object;
use crate::xaml_root::XamlRoot;

/// Per-root focus state (`CFocusManager` members, focusmgr.h): the focused element, the real
/// focus state and the focus lock.
pub(crate) struct FocusRootState {
    /// `m_pFocusedElement`, held weakly so a removed element is not kept alive (T-05-29).
    focused: Option<Weak<DependencyObject>>,
    /// `m_realFocusStateForFocusedElement`: the state the focused element was given before any
    /// coercion.
    real_focus_state: FocusState,
    /// `m_focusLocked`: set while focus-change events are being raised.
    focus_locked: bool,
    /// `m_ignoreFocusLock`: set during window activation/deactivation so focus can still move.
    ignore_focus_lock: bool,
    /// `m_currentFocusOperationCancellable`: false once a non-cancellable change (window
    /// activation) starts.
    current_operation_cancellable: bool,
}

impl Default for FocusRootState {
    fn default() -> Self {
        FocusRootState {
            focused: None,
            real_focus_state: FocusState::Unfocused,
            focus_locked: false,
            ignore_focus_lock: false,
            current_operation_cancellable: true,
        }
    }
}

impl FocusRootState {
    fn focused_element(&self) -> Option<Strong<DependencyObject>> {
        self.focused.as_ref().and_then(Weak::upgrade)
    }
}

thread_local! {
    /// `Focus::CreateCorrelationId`: one id per focus change, shared by the LosingFocus,
    /// GettingFocus, LostFocus and GotFocus args of that change.
    static NEXT_CORRELATION_ID: Cell<u64> = const { Cell::new(1) };
}

/// Allocates the correlation id for one focus change.
pub(crate) fn next_correlation_id() -> u64 {
    NEXT_CORRELATION_ID.with(|cell| {
        let id = cell.get();
        cell.set(id.wrapping_add(1));
        id
    })
}

/// One focus change request (`Focus::FocusMovement`, FocusMovement.h).
#[derive(Clone)]
pub struct FocusMovement {
    /// `GetTarget()`: the element to focus (`None` clears focus).
    pub target: Option<Strong<DependencyObject>>,
    /// `GetDirection()`.
    pub direction: FocusNavigationDirection,
    /// `GetFocusState()`.
    pub focus_state: FocusState,
    /// `canCancel`: whether a handler may cancel or redirect the change.
    pub can_cancel: bool,
    /// `raiseGettingLosingEvents`: whether LosingFocus/GettingFocus are raised.
    pub raise_getting_losing_events: bool,
    /// `GetCorrelationId()`.
    pub correlation_id: u64,
}

impl FocusMovement {
    /// `FocusMovement(target, direction, focusState)` (FocusMovement.h:30).
    pub fn new(
        target: Option<Strong<DependencyObject>>,
        direction: FocusNavigationDirection,
        focus_state: FocusState,
    ) -> Self {
        FocusMovement {
            target,
            direction,
            focus_state,
            can_cancel: true,
            raise_getting_losing_events: true,
            correlation_id: next_correlation_id(),
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Input.FocusManager`.
pub struct FocusManager;

impl FocusManager {
    /// `FocusManager.GetFocusedElement(XamlRoot)`: the root's focused element, or `None`.
    pub fn get_focused_element(xaml_root: &XamlRoot) -> Option<Strong<DependencyObject>> {
        xaml_root.state().focus_state().borrow().focused_element()
    }

    /// `FocusManager.FindFirstFocusableElement(searchRoot)`.
    pub fn find_first_focusable_element(
        search_root: &Strong<DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        focus_properties::first_focusable_element(search_root)
    }

    /// `FocusManager.FindLastFocusableElement(searchRoot)`.
    pub fn find_last_focusable_element(
        search_root: &Strong<DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        focus_properties::last_focusable_element(search_root)
    }
}

/// `CUIElement::Focus(FocusState)` (uielement.cpp:6282): moves focus to `element` with `state`.
/// Returns false, changing nothing, when the element is not in a live tree, is not focusable
/// and has no focusable descendant, or when `state` is `FocusState::Unfocused`.
pub fn focus_element(element: &Strong<DependencyObject>, state: FocusState) -> bool {
    if state == FocusState::Unfocused {
        return false;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return false;
    };
    let movement = FocusMovement::new(
        Some(element.clone()),
        FocusNavigationDirection::None,
        state,
    );
    set_focused_element(&root_state, movement).was_moved
}

/// `UIElement.FocusState`: the element's current `FocusState` property (`Unfocused` when unset).
pub fn focus_state_of(element: &DependencyObject) -> FocusState {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_FOCUSSTATE)) {
        Value::Enum(value) => FocusState::from_enum_value(value),
        _ => FocusState::Unfocused,
    }
}

fn set_focus_state(element: &DependencyObject, state: FocusState) {
    // `UIElement.FocusState` is a read-only dependency property in the model (WinUI's
    // `UpdateFocusState` sets it through the property system, not the public setter).
    let _ = element.set_value_internal(
        PropertyIndex(PROP_UIELEMENT_FOCUSSTATE),
        Value::Enum(state.as_enum_value()),
    );
}

/// `CFocusManager::SetFocusedElement` (focusmgr.cpp:112): validates the target (falling back
/// to its first focusable descendant) and runs `UpdateFocus`.
pub(crate) fn set_focused_element(
    root_state: &Rc<ContentRootState>,
    movement: FocusMovement,
) -> FocusMovementResult {
    let Some(mut target) = movement.target.clone() else {
        return FocusMovementResult::default();
    };
    if !focus_properties::is_focusable(&target) {
        let Some(candidate) = focus_properties::first_focusable_element(&target) else {
            return FocusMovementResult::default();
        };
        if !focus_properties::is_focusable(&candidate) {
            return FocusMovementResult::default();
        }
        target = candidate;
    }
    let mut movement = movement;
    movement.target = Some(target);
    update_focus(root_state, &movement)
}

/// `CFocusManager::UpdateFocus` (focusmgr.cpp:1830). In this task: the uncancelled path —
/// validate, update both `FocusState` values, publish the keyboard target and raise
/// `LostFocus` then `GotFocus`.
pub fn update_focus(root_state: &Rc<ContentRootState>, movement: &FocusMovement) -> FocusMovementResult {
    let new_focus = movement.target.clone();
    let old_focused = root_state.focus_state().borrow().focused_element();

    if let Some(old) = &old_focused {
        set_focus_state(old, FocusState::Unfocused);
    }
    {
        let mut state = root_state.focus_state().borrow_mut();
        state.focused = new_focus.as_ref().map(Strong::downgrade);
        state.real_focus_state = movement.focus_state;
    }
    root_state.input_state().borrow_mut().keyboard_target =
        new_focus.as_ref().map(Strong::downgrade);
    if let Some(new) = &new_focus {
        set_focus_state(new, movement.focus_state);
    }

    if let Some(old) = &old_focused {
        if is_live_object(old) {
            let mut args = RoutedEventArgs::new();
            raise_routed_event(old, EventIndex(EVENT_UIELEMENT_LOSTFOCUS), &mut args);
        }
    }
    if let Some(new) = &new_focus {
        let mut args = RoutedEventArgs::new();
        raise_routed_event(new, EventIndex(EVENT_UIELEMENT_GOTFOCUS), &mut args);
    }
    FocusMovementResult::moved()
}

/// Convenience wrapper for tests and hosts: runs `update_focus` against a content root.
pub fn update_focus_for_root(
    root: &ContentRoot,
    movement: &FocusMovement,
) -> FocusMovementResult {
    update_focus(root.state(), movement)
}
