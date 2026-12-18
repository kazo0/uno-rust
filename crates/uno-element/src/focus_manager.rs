//! Focus management (TREE-06): the per-root focused element, focusability, cancellable focus
//! changes, loss of the focused element and the `FocusManager` static surface.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/focusmgr.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FocusManager.cpp
//!   winui@14364e6c src/dxaml/xcp/components/focus/inc/FocusSelection.h
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/PointerInputProcessor.cpp (focus on press)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/FocusManager.mux.cs
//! Implements: Microsoft.UI.Xaml.Input.FocusManager
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs
//!
//! **One manager per content root** (`CFocusManager` is owned by `CContentRoot`): the focused
//! element is held weakly (T-05-29), so a removed element is never kept alive, and the real
//! focus state is remembered alongside it. `update_focus` is the port of
//! `CFocusManager::UpdateFocus` (focusmgr.cpp:1830):
//!
//! 1. `ShouldUpdateFocus` (FocusSelection.h:18): a `FocusState::Pointer` request is refused
//!    when the target's inherited `AllowFocusOnInteraction` is false.
//! 2. Focusing the already-focused element with a different state raises `GotFocus` and
//!    updates `FocusState`; no changing-focus pair and no `LostFocus` (focusmgr.cpp:1906-1929).
//! 3. `RaiseAndProcessGettingAndLosingFocusEvents` (focusmgr.cpp:2992): `LosingFocus` on the
//!    old element (and `FocusManager.LosingFocus`), then `GettingFocus` on the new one (and
//!    `FocusManager.GettingFocus`), both carrying one correlation id. A handler may
//!    `try_cancel()` the change or redirect it with `try_set_new_focused_element`; a
//!    redirected change re-raises the pair for the final target (focusmgr.cpp:3041-3088). A
//!    redirect to a non-focusable element falls back to its first focusable child, else
//!    cancels; a cancelled change leaves focus and `FocusState` untouched.
//! 4. Set the old element's `FocusState` to `Unfocused`, publish the new focused element (and
//!    the root's keyboard target, `RootInputState::keyboard_target`), set the new element's
//!    `FocusState`, then raise `LostFocus` on the old element and `GotFocus` on the new one
//!    (each bubbling, element event then the `FocusManager` static event, focusmgr.cpp:2094-2149).
//!
//! **Re-entrancy (T-05-28).** `CFocusManager::m_focusLocked` is set while the changing-focus
//! events run (focusmgr.cpp:2899-2903); a focus request made from inside a focus handler is
//! rejected with `E_FOCUS_CHANGE_NOT_ALLOWED_DURING_FOCUS_CHANGING` (focusmgr.cpp:1867). This
//! port holds the lock for the whole `update_focus` operation — through the `LostFocus`/
//! `GotFocus` raise as well — so a request from any focus handler returns false and changes
//! nothing, and a handler that ping-pongs focus terminates. Window activation bypasses the
//! lock with `ignore_focus_lock` (`m_ignoreFocusLock`, focusmgr.h:317).
//!
//! **Loss of the focused element.** A focused element that leaves the live tree
//! (`CControl::LeaveImpl`, Control.cpp:367), is collapsed (`CUIElement::Visibility`, uielement.cpp:6481)
//! or is disabled (`CControl::IsEnabled`, Control.cpp:1503) hands focus to the next focusable
//! element after it in tree order, or the first focusable element from the root, or clears
//! focus when there is none (`SetFocusOnNextFocusableElement`, focusmgr.cpp:2429). No event
//! is raised on an element that has left the tree.
//!
//! **Pointer press.** WinUI has no generic focus-on-press rule in the input processor:
//! `PointerInputProcessor.cpp:746` only focuses the XAML island for a DesktopWindowXamlSource,
//! and controls call `Focus(FocusState::Pointer)` themselves (`ButtonBase.mux.cs:575`,
//! `SelectorItem.cs:505`, `ComboBox.partial.mux.cs:2320`). Nothing generic is implemented in
//! `pointer_input.rs`; the generic part is `ShouldUpdateFocus` honouring
//! `AllowFocusOnInteraction`.
//!
//! **Activation.** `InputEvent::Deactivated` / `Activated` run `SetWindowFocus`
//! (focusmgr.cpp:3253): deactivation raises `LosingFocus`/`LostFocus` without changing the
//! focused element or its `FocusState`; activation re-raises `GettingFocus`/`GotFocus` on the
//! remembered element (or focuses the first focusable element when none is remembered).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_FOCUSMANAGER_GETTINGFOCUS, EVENT_FOCUSMANAGER_GOTFOCUS, EVENT_FOCUSMANAGER_LOSINGFOCUS,
    EVENT_FOCUSMANAGER_LOSTFOCUS, EVENT_UIELEMENT_GETTINGFOCUS, EVENT_UIELEMENT_GOTFOCUS,
    EVENT_UIELEMENT_LOSINGFOCUS, EVENT_UIELEMENT_LOSTFOCUS, PROP_UIELEMENT_FOCUSSTATE,
    PROP_UIELEMENT_VISIBILITY,
};
use uno_props::events::{EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs};
use uno_props::{DependencyObject, PropertyChange, Value};

use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::event_manager::raise_routed_event;
use crate::focus_events::{
    FocusInputDeviceKind, FocusManagerGotFocusEventArgs, FocusManagerLostFocusEventArgs,
    FocusMovementResult, FocusNavigationDirection, FocusState, GettingFocusEventArgs,
    LosingFocusEventArgs,
};
use crate::focus_properties;
use crate::live_tree::{children_of, is_live_object};
use crate::xaml_root::XamlRoot;

const LOST_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSTFOCUS);
const GOT_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GOTFOCUS);
const LOSING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSINGFOCUS);
const GETTING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GETTINGFOCUS);
const FM_LOST_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSTFOCUS);
const FM_GOT_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GOTFOCUS);
const FM_LOSING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSINGFOCUS);
const FM_GETTING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS);

/// Per-root focus state (`CFocusManager` members, focusmgr.h): the focused element, the real
/// focus state and the focus lock.
pub(crate) struct FocusRootState {
    /// `m_pFocusedElement`, held weakly so a removed element is not kept alive (T-05-29).
    focused: Option<Weak<DependencyObject>>,
    /// `m_realFocusStateForFocusedElement`: the state the focused element was given before any
    /// coercion.
    real_focus_state: FocusState,
    /// `m_focusLocked`: set while a focus change is being processed.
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
    pub(crate) fn focused_element(&self) -> Option<Strong<DependencyObject>> {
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

/// Handler for a `FocusManager` static event. The args carry the event-specific payload
/// (`GettingFocusEventArgs`, `LosingFocusEventArgs`, `FocusManagerGotFocusEventArgs` or
/// `FocusManagerLostFocusEventArgs`); there is no sender element.
pub type FocusManagerHandlerFn = extern "C" fn(ctx: *mut c_void, args: &mut RoutedEventArgs);

struct StaticHandlerRecord {
    token: HandlerToken,
    event: EventIndex,
    handler: FocusManagerHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
}

thread_local! {
    static STATIC_HANDLERS: RefCell<Vec<StaticHandlerRecord>> = const { RefCell::new(Vec::new()) };
    static NEXT_STATIC_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// Callback invoked when a queued `try_focus_async` completes on a later pump.
pub type FocusAsyncCallbackFn = extern "C" fn(ctx: *mut c_void, result: FocusMovementResult);

struct PendingFocusAsync {
    element: Strong<DependencyObject>,
    focus_state: FocusState,
    callback: FocusAsyncCallbackFn,
    ctx: *mut c_void,
}

thread_local! {
    static PENDING_ASYNC: RefCell<HashMap<usize, PendingFocusAsync>> =
        RefCell::new(HashMap::new());
    static NEXT_ASYNC_ID: Cell<usize> = const { Cell::new(1) };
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

    /// `FocusManager.TryFocusAsync(element, focusState)`: queues a focus request that completes
    /// on a later pump through `callback(ctx, result)`. Returns whether the request was queued.
    /// A non-focusable element completes with a failed result without moving focus
    /// (`FocusManager.cpp:387-418`: `TryFocusAsyncImpl` checks `IsFocusable` before
    /// `SetFocusedElement`).
    pub fn try_focus_async(
        element: &Strong<DependencyObject>,
        focus_state: FocusState,
        callback: FocusAsyncCallbackFn,
        ctx: *mut c_void,
    ) -> bool {
        let Some(queue) = DispatcherQueue::get_for_current_thread() else {
            callback(ctx, FocusMovementResult::default());
            return false;
        };
        let id = NEXT_ASYNC_ID.with(|cell| {
            let id = cell.get();
            cell.set(id.wrapping_add(1));
            id
        });
        PENDING_ASYNC.with(|pending| {
            pending.borrow_mut().insert(
                id,
                PendingFocusAsync {
                    element: element.clone(),
                    focus_state,
                    callback,
                    ctx,
                },
            );
        });
        if !queue.try_enqueue(
            DispatcherQueuePriority::Normal,
            run_focus_async,
            id as *mut c_void,
        ) {
            PENDING_ASYNC.with(|pending| pending.borrow_mut().remove(&id));
            callback(ctx, FocusMovementResult::default());
            return false;
        }
        true
    }

    /// Registers a handler for a `FocusManager` static event (`EVENT_FOCUSMANAGER_*`).
    /// Handlers run in registration order. `release`, when given, is called once with `ctx`
    /// when the handler is removed.
    pub fn add_handler(
        event: EventIndex,
        handler: FocusManagerHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        let token = HandlerToken(NEXT_STATIC_TOKEN.with(|cell| {
            let token = cell.get();
            cell.set(token.wrapping_add(1));
            token
        }));
        STATIC_HANDLERS.with(|handlers| {
            handlers.borrow_mut().push(StaticHandlerRecord {
                token,
                event,
                handler,
                ctx,
                release,
            });
        });
        token
    }

    /// Removes the handler registered under `token`, running its `release` once.
    pub fn remove_handler(token: HandlerToken) -> bool {
        let removed = STATIC_HANDLERS.with(|handlers| {
            let mut handlers = handlers.borrow_mut();
            let index = handlers.iter().position(|record| record.token == token)?;
            Some(handlers.remove(index))
        });
        match removed {
            Some(record) => {
                if let Some(release) = record.release {
                    release(record.ctx);
                }
                true
            }
            None => false,
        }
    }
}

extern "C" fn run_focus_async(ctx: *mut c_void) {
    let id = ctx as usize;
    let Some(pending) = PENDING_ASYNC.with(|pending| pending.borrow_mut().remove(&id)) else {
        return;
    };
    let result = match root_state_for_element(&pending.element) {
        Some(root_state) if focus_properties::is_focusable(&pending.element) => {
            let movement = FocusMovement::new(
                Some(pending.element.clone()),
                FocusNavigationDirection::None,
                pending.focus_state,
            );
            set_focused_element(&root_state, movement)
        }
        _ => FocusMovementResult::default(),
    };
    (pending.callback)(pending.ctx, result);
}

/// `CUIElement::Focus(FocusState)` (uielement.cpp:6282): moves focus to `element` with `state`.
/// Returns false, changing nothing, when the element is not in a live tree, is not focusable
/// and has no focusable descendant, when a handler cancels the change, or when `state` is
/// `FocusState::Unfocused`.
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
    set_focused_element(&root_state, movement).succeeded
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
    update_focus_for_root_state(root_state, &movement)
}

/// `CoerceFocusState` (focusmgr.cpp:3204): WinUI coerces a `Programmatic` request to
/// `Keyboard` or `Pointer` from the last input device. This phase tracks no input device
/// (plan 05-13 adds it), so the requested state is kept as-is (plan 05-12 must-have: the new
/// element receives the requested `FocusState`).
fn coerce_focus_state(state: FocusState) -> FocusState {
    state
}

/// `Focus::FocusSelection::ShouldUpdateFocus` (FocusSelection.h:18): pointer focus is refused
/// for an element whose inherited `AllowFocusOnInteraction` is false.
fn should_update_focus(target: Option<&Strong<DependencyObject>>, focus_state: FocusState) -> bool {
    if focus_state == FocusState::Pointer
        && let Some(element) = target
        && !focus_properties::allow_focus_on_interaction(element)
    {
        return false;
    }
    true
}

/// `CFocusManager::UpdateFocus` (focusmgr.cpp:1830) for a content root.
pub fn update_focus(root: &ContentRoot, movement: &FocusMovement) -> FocusMovementResult {
    update_focus_for_root_state(root.state(), movement)
}

/// [`update_focus`] against the root's shared state.
fn update_focus_for_root_state(
    root_state: &Rc<ContentRootState>,
    movement: &FocusMovement,
) -> FocusMovementResult {
    let previous_lock = {
        let state = root_state.focus_state().borrow();
        if state.focus_locked && !state.ignore_focus_lock {
            // `E_FOCUS_CHANGE_NOT_ALLOWED_DURING_FOCUS_CHANGING` (focusmgr.cpp:1867): a
            // re-entrant request changes nothing.
            return FocusMovementResult::default();
        }
        state.focus_locked
    };
    root_state.focus_state().borrow_mut().focus_locked = true;
    let result = update_focus_locked(root_state, movement);
    let mut state = root_state.focus_state().borrow_mut();
    state.focus_locked = previous_lock;
    state.current_operation_cancellable = true;
    result
}

fn update_focus_locked(
    root_state: &Rc<ContentRootState>,
    movement: &FocusMovement,
) -> FocusMovementResult {
    let non_coerced_focus_state = movement.focus_state;
    let coerced_focus_state = coerce_focus_state(non_coerced_focus_state);
    let correlation_id = movement.correlation_id;

    if !should_update_focus(movement.target.as_ref(), non_coerced_focus_state) {
        return FocusMovementResult::default();
    }

    let old_focused_element = root_state.focus_state().borrow().focused_element();

    // `pNewFocus == m_pFocusedElement` (focusmgr.cpp:1906): the same element, a new state.
    if let (Some(new_focus), Some(old_focus)) = (&movement.target, &old_focused_element)
        && new_focus.ptr_eq(old_focus)
    {
        if focus_state_of(new_focus) != coerced_focus_state {
            // We do not raise GettingFocus here since the OldFocusedElement and
            // NewFocusedElement would be the same element.
            raise_got_focus_event(root_state, new_focus, correlation_id);
            set_focus_state(new_focus, coerced_focus_state);
            root_state.focus_state().borrow_mut().real_focus_state = non_coerced_focus_state;
        }
        return FocusMovementResult::moved();
    }

    let mut new_focus = movement.target.clone();
    if movement.raise_getting_losing_events
        && raise_and_process_getting_and_losing_focus_events(
            root_state,
            old_focused_element.as_ref(),
            &mut new_focus,
            non_coerced_focus_state,
            movement.direction,
            movement.can_cancel,
            correlation_id,
        )
    {
        return FocusMovementResult::canceled();
    }

    // Update the previous focused control.
    if let Some(old_focus) = &old_focused_element {
        set_focus_state(old_focus, FocusState::Unfocused);
    }

    // Update the focused control.
    {
        let mut state = root_state.focus_state().borrow_mut();
        state.focused = new_focus.as_ref().map(Strong::downgrade);
        state.real_focus_state = non_coerced_focus_state;
    }
    root_state.input_state().borrow_mut().keyboard_target =
        new_focus.as_ref().map(Strong::downgrade);

    if let Some(new_focus) = &new_focus {
        set_focus_state(new_focus, coerced_focus_state);
    }

    // Raise LostFocus on the old element (or FocusManager.LostFocus with no element), then
    // GotFocus on the new one (or FocusManager.GotFocus with no element).
    if let Some(old_focus) = &old_focused_element {
        raise_lost_focus_event(root_state, old_focus, correlation_id);
    } else {
        raise_focus_manager_lost_focus(None, correlation_id);
    }
    if let Some(new_focus) = &new_focus {
        raise_got_focus_event(root_state, new_focus, correlation_id);
    } else {
        raise_focus_manager_got_focus(None, correlation_id);
    }
    // Plan 05-14: the completed focus change turns the IME on for the new element's text-input
    // client (with its caret rectangle and input scope) or off when there is none.
    crate::text_input::on_focus_changed(root_state, old_focused_element.as_ref(), new_focus.as_ref());
    FocusMovementResult::moved()
}

fn same_element(
    a: Option<&Strong<DependencyObject>>,
    b: Option<&Strong<DependencyObject>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.ptr_eq(b),
        _ => false,
    }
}

/// `CFocusManager::RaiseAndProcessGettingAndLosingFocusEvents` (focusmgr.cpp:2992): returns
/// true when the change is cancelled.
#[allow(clippy::too_many_arguments)]
fn raise_and_process_getting_and_losing_focus_events(
    root_state: &Rc<ContentRootState>,
    old_focus: Option<&Strong<DependencyObject>>,
    focus_target: &mut Option<Strong<DependencyObject>>,
    focus_state: FocusState,
    focus_navigation_direction: FocusNavigationDirection,
    focus_change_cancellable: bool,
    correlation_id: u64,
) -> bool {
    let new_focus = focus_target.clone();
    {
        let mut state = root_state.focus_state().borrow_mut();
        state.current_operation_cancellable &= focus_change_cancellable;
    }
    let mut focus_redirected = false;

    let (cancelled, final_new) = raise_changing_focus_event(
        root_state,
        old_focus,
        new_focus.as_ref(),
        focus_state,
        focus_navigation_direction,
        correlation_id,
        ChangingFocusKind::Losing,
    );
    if cancelled {
        return true;
    }
    if !same_element(new_focus.as_ref(), final_new.as_ref()) {
        focus_redirected = true;
    }

    let mut final_new = final_new;
    if !focus_redirected {
        let (cancelled, redirected) = raise_changing_focus_event(
            root_state,
            old_focus,
            new_focus.as_ref(),
            focus_state,
            focus_navigation_direction,
            correlation_id,
            ChangingFocusKind::Getting,
        );
        if cancelled {
            return true;
        }
        final_new = redirected;
        if !same_element(new_focus.as_ref(), final_new.as_ref()) {
            focus_redirected = true;
        }
    }

    if focus_redirected {
        if !should_update_focus(final_new.as_ref(), focus_state) {
            return true;
        }
        if raise_and_process_getting_and_losing_focus_events(
            root_state,
            old_focus,
            &mut final_new,
            focus_state,
            focus_navigation_direction,
            focus_change_cancellable,
            correlation_id,
        ) {
            return true;
        }
        *focus_target = final_new;
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChangingFocusKind {
    Losing,
    Getting,
}

/// `CFocusManager::RaiseChangingFocusEvent` (focusmgr.cpp:2888): raises the element-level
/// routed event on the losing/getting element, then the `FocusManager` static event, then
/// validates a redirect. Returns `(cancelled, final_new_focused_element)`.
#[allow(clippy::too_many_arguments)]
fn raise_changing_focus_event(
    root_state: &Rc<ContentRootState>,
    old_focus: Option<&Strong<DependencyObject>>,
    new_focus: Option<&Strong<DependencyObject>>,
    focus_state: FocusState,
    focus_navigation_direction: FocusNavigationDirection,
    correlation_id: u64,
    kind: ChangingFocusKind,
) -> (bool, Option<Strong<DependencyObject>>) {
    // Locking focus to prevent focus changes in Getting/Losing focus handlers.
    let previous_lock = root_state.focus_state().borrow().focus_locked;
    root_state.focus_state().borrow_mut().focus_locked = true;
    let can_cancel = root_state.focus_state().borrow().current_operation_cancellable;
    let input_device = FocusInputDeviceKind::None;

    let mut args = RoutedEventArgs::new();
    let (cancel, final_new) = match kind {
        ChangingFocusKind::Losing => {
            args.set_payload(LosingFocusEventArgs::new(
                old_focus.cloned(),
                new_focus.cloned(),
                focus_state,
                focus_navigation_direction,
                input_device,
                can_cancel,
                correlation_id,
            ));
            if let Some(target) = old_focus
                && is_live_object(target)
            {
                raise_routed_event(target, LOSING_FOCUS, &mut args);
            }
            raise_static_handlers(FM_LOSING_FOCUS, &mut args);
            let payload = args
                .payload::<LosingFocusEventArgs>()
                .expect("LosingFocusEventArgs payload");
            (
                payload.cancel(),
                payload.new_focused_element().cloned(),
            )
        }
        ChangingFocusKind::Getting => {
            args.set_payload(GettingFocusEventArgs::new(
                old_focus.cloned(),
                new_focus.cloned(),
                focus_state,
                focus_navigation_direction,
                input_device,
                can_cancel,
                correlation_id,
            ));
            if let Some(target) = new_focus
                && is_live_object(target)
            {
                raise_routed_event(target, GETTING_FOCUS, &mut args);
            }
            raise_static_handlers(FM_GETTING_FOCUS, &mut args);
            let payload = args
                .payload::<GettingFocusEventArgs>()
                .expect("GettingFocusEventArgs payload");
            (
                payload.cancel(),
                payload.new_focused_element().cloned(),
            )
        }
    };

    // If the element to which we are redirecting focus is not focusable, look for its
    // focusable child (first or last by navigation direction). If there is none, cancel.
    let mut final_new = final_new;
    if !same_element(final_new.as_ref(), new_focus)
        && let Some(candidate) = &final_new
        && !focus_properties::is_focusable(candidate)
    {
        final_new = if focus_navigation_direction == FocusNavigationDirection::Previous {
            focus_properties::last_focusable_element(candidate)
        } else {
            focus_properties::first_focusable_element(candidate)
        };
    }

    // Cancel when the Cancel flag is set, the target is the old focused element, or the
    // redirect ended at null (when there was a getting element).
    let cancelled = cancel
        || same_element(final_new.as_ref(), old_focus)
        || (new_focus.is_some() && final_new.is_none());

    root_state.focus_state().borrow_mut().focus_locked = previous_lock;
    (cancelled, final_new)
}

/// Runs the `FocusManager` static handlers registered for `event`, in registration order, with
/// no handler-list borrow held (ADR 0003).
fn raise_static_handlers(event: EventIndex, args: &mut RoutedEventArgs) {
    let snapshot: Vec<(FocusManagerHandlerFn, *mut c_void)> = STATIC_HANDLERS.with(|handlers| {
        handlers
            .borrow()
            .iter()
            .filter(|record| record.event == event)
            .map(|record| (record.handler, record.ctx))
            .collect()
    });
    for (handler, ctx) in snapshot {
        handler(ctx, args);
    }
}

fn raise_focus_manager_lost_focus(
    old_focused_element: Option<&Strong<DependencyObject>>,
    correlation_id: u64,
) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(FocusManagerLostFocusEventArgs::new(
        old_focused_element.cloned(),
        correlation_id,
    ));
    raise_static_handlers(FM_LOST_FOCUS, &mut args);
}

fn raise_focus_manager_got_focus(
    new_focused_element: Option<&Strong<DependencyObject>>,
    correlation_id: u64,
) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(FocusManagerGotFocusEventArgs::new(
        new_focused_element.cloned(),
        correlation_id,
    ));
    raise_static_handlers(FM_GOT_FOCUS, &mut args);
}

/// `CFocusManager::RaiseLostFocusEvent` (focusmgr.cpp:2222): the element `LostFocus` routed
/// event then `FocusManager.LostFocus`. No routed event is raised on an element that has left
/// the tree (T-05-29).
fn raise_lost_focus_event(
    _root_state: &Rc<ContentRootState>,
    lost_focus_element: &Strong<DependencyObject>,
    correlation_id: u64,
) {
    if is_live_object(lost_focus_element) {
        let mut args = RoutedEventArgs::new();
        raise_routed_event(lost_focus_element, LOST_FOCUS, &mut args);
    }
    raise_focus_manager_lost_focus(Some(lost_focus_element), correlation_id);
}

/// `CFocusManager::RaiseGotFocusEvent` (focusmgr.cpp:2353): the element `GotFocus` routed
/// event then `FocusManager.GotFocus`.
fn raise_got_focus_event(
    _root_state: &Rc<ContentRootState>,
    got_focus_element: &Strong<DependencyObject>,
    correlation_id: u64,
) {
    if is_live_object(got_focus_element) {
        let mut args = RoutedEventArgs::new();
        raise_routed_event(got_focus_element, GOT_FOCUS, &mut args);
    }
    raise_focus_manager_got_focus(Some(got_focus_element), correlation_id);
}

/// Pre-order element list of a subtree.
fn preorder(root: &Strong<DependencyObject>, out: &mut Vec<Strong<DependencyObject>>) {
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        let children = children_of(&element);
        stack.extend(children.into_iter().rev());
        out.push(element);
    }
}

/// `GetNextFocusableElement` (focusmgr.cpp:766), simplified to tree order (tab navigation
/// with `TabNavigation` scopes is plan 05-15): the next focusable element after `focused` in
/// pre-order, else the first focusable element from the root.
fn next_focusable_after(
    root_visual: &Strong<DependencyObject>,
    focused: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    let mut order = Vec::new();
    preorder(root_visual, &mut order);
    let mut after_focused = false;
    for element in &order {
        if !after_focused {
            if std::ptr::eq(&**element, focused) {
                after_focused = true;
            }
            continue;
        }
        if focus_properties::is_focusable(element)
            && focus_properties::is_potential_tab_stop(element)
        {
            return Some(element.clone());
        }
    }
    focus_properties::first_focusable_element(root_visual)
}

/// `CFocusManager::ClearFocus` (focusmgr.cpp:145).
pub(crate) fn clear_focus(root_state: &Rc<ContentRootState>) {
    let movement = FocusMovement::new(None, FocusNavigationDirection::None, FocusState::Unfocused);
    let _ = update_focus_for_root_state(root_state, &movement);
}

/// `CFocusManager::SetFocusOnNextFocusableElement` (focusmgr.cpp:2429): move focus to the
/// next focusable element (or the first from the root), or clear it when none exists.
fn set_focus_on_next_focusable_element(root_state: &Rc<ContentRootState>, focus_state: FocusState) {
    {
        let state = root_state.focus_state().borrow();
        if state.focus_locked && !state.ignore_focus_lock {
            return;
        }
    }
    let focused = root_state.focus_state().borrow().focused_element();
    let root_visual = root_state.root_visual();
    let candidate = match (root_visual.as_ref(), focused.as_ref()) {
        (Some(root_visual), Some(focused)) => next_focusable_after(root_visual, focused),
        (Some(root_visual), None) => focus_properties::first_focusable_element(root_visual),
        (None, _) => None,
    };
    let focus_state = if focus_state == FocusState::Unfocused {
        FocusState::Programmatic
    } else {
        focus_state
    };
    if let Some(candidate) = candidate
        && focus_properties::is_focusable(&candidate)
    {
        let movement = FocusMovement::new(
            Some(candidate),
            FocusNavigationDirection::Next,
            focus_state,
        );
        if set_focused_element(root_state, movement).was_moved {
            return;
        }
    }
    clear_focus(root_state);
}

/// Whether `focused` is `element` or a descendant of it (`FocusProperties::HasFocusedElement`,
/// FocusProperties.cpp:301).
fn has_focused_element_in(element: &DependencyObject, focused: &DependencyObject) -> bool {
    let mut current = Some(Weak::from_ref(focused).upgrade());
    while let Some(Some(object)) = current {
        if std::ptr::eq(&*object, element) {
            return true;
        }
        current = object.parent().map(Some);
    }
    false
}

/// A focused element left the live tree (`CControl::LeaveImpl`, Control.cpp:367): hand focus
/// to the next focusable element. Called by `live_tree::leave` after the element's live flag
/// is cleared, so the leaving element is no longer focusable and no event is raised on it.
pub(crate) fn on_element_leaving(element: &DependencyObject) {
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    let focused = root_state.focus_state().borrow().focused_element();
    let Some(focused) = focused else {
        return;
    };
    if !std::ptr::eq(&*focused, element) {
        return;
    }
    let focus_state = root_state.focus_state().borrow().real_focus_state;
    set_focus_on_next_focusable_element(&root_state, focus_state);
}

/// The content root's root visual is being replaced: release any focus in the old tree
/// (`CFocusManager::ClearFocus`, focusmgr.cpp:145) before the root unregisters.
pub(crate) fn on_root_visual_leaving(root_state: &Rc<ContentRootState>) {
    if root_state.focus_state().borrow().focused_element().is_none() {
        return;
    }
    clear_focus(root_state);
}

/// A property change that makes the focused element (or a focused descendant) unfocusable:
/// collapsed (`CUIElement::Visibility`, uielement.cpp:6481) or disabled
/// (`CControl::IsEnabled`, Control.cpp:1503) hands focus to the next focusable element.
pub(crate) fn on_element_property_changed(element: &DependencyObject, change: &PropertyChange) {
    let collapsed = change.property == PropertyIndex(PROP_UIELEMENT_VISIBILITY)
        && matches!(change.new_value, Value::Enum(1));
    let disabled = change.property == PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED)
        && matches!(change.new_value, Value::Bool(false));
    if !collapsed && !disabled {
        return;
    }
    if disabled && focus_properties::allow_focus_when_disabled(element) {
        return;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    let Some(focused) = root_state.focus_state().borrow().focused_element() else {
        return;
    };
    if !has_focused_element_in(element, &focused) {
        return;
    }
    let focus_state = root_state.focus_state().borrow().real_focus_state;
    set_focus_on_next_focusable_element(&root_state, focus_state);
}

/// `CFocusManager::SetWindowFocus` (focusmgr.cpp:3253): window activation/deactivation.
/// Deactivation raises `LosingFocus`/`LostFocus` while remembering the focused element and its
/// `FocusState`; activation re-raises `GettingFocus`/`GotFocus` on the remembered element, or
/// focuses the first focusable element when none is remembered. Activation changes are not
/// cancellable and ignore the focus lock (`m_ignoreFocusLock`, focusmgr.h:317).
pub(crate) fn set_window_focus(root: &ContentRoot, is_focused: bool) {
    let root_state = root.state();
    root.input_state().borrow_mut().activated = is_focused;
    let previous_ignore = root_state.focus_state().borrow().ignore_focus_lock;
    root_state.focus_state().borrow_mut().ignore_focus_lock = true;
    set_window_focus_inner(root_state, is_focused);
    root_state.focus_state().borrow_mut().ignore_focus_lock = previous_ignore;
}

fn set_window_focus_inner(root_state: &Rc<ContentRootState>, is_focused: bool) {
    let correlation_id = next_correlation_id();
    let focused_element = root_state.focus_state().borrow().focused_element();

    if focused_element.is_none() && is_focused {
        // Find the first focusable element from the root and set it as the new focused
        // element.
        let Some(root_visual) = root_state.root_visual() else {
            return;
        };
        if let Some(candidate) = focus_properties::first_focusable_element(&root_visual) {
            let movement = FocusMovement::new(
                Some(candidate),
                FocusNavigationDirection::None,
                FocusState::Programmatic,
            );
            let _ = set_focused_element(root_state, movement);
        }
        return;
    }

    let Some(focused_element) = focused_element else {
        return;
    };

    if is_focused {
        let mut target = Some(focused_element.clone());
        let real_focus_state = root_state.focus_state().borrow().real_focus_state;
        let _ = raise_and_process_getting_and_losing_focus_events(
            root_state,
            None,
            &mut target,
            real_focus_state,
            FocusNavigationDirection::None,
            false,
            correlation_id,
        );
        root_state.focus_state().borrow_mut().current_operation_cancellable = true;
        let currently_focused = root_state.focus_state().borrow().focused_element();
        let focus_changed_during_events = !currently_focused
            .as_ref()
            .is_some_and(|current| current.ptr_eq(&focused_element));
        if !focus_changed_during_events {
            let target = target.unwrap_or(focused_element);
            if is_live_object(&target) {
                let mut args = RoutedEventArgs::new();
                raise_routed_event(&target, GOT_FOCUS, &mut args);
            }
            raise_focus_manager_lost_focus(None, correlation_id);
            raise_focus_manager_got_focus(Some(&target), correlation_id);
        }
    } else {
        let mut target: Option<Strong<DependencyObject>> = None;
        let _ = raise_and_process_getting_and_losing_focus_events(
            root_state,
            Some(&focused_element),
            &mut target,
            FocusState::Unfocused,
            FocusNavigationDirection::None,
            false,
            correlation_id,
        );
        root_state.focus_state().borrow_mut().current_operation_cancellable = true;
        // The focused element and its FocusState stay as they were; only LostFocus is raised.
        if is_live_object(&focused_element) {
            let mut args = RoutedEventArgs::new();
            raise_routed_event(&focused_element, LOST_FOCUS, &mut args);
        }
        raise_focus_manager_lost_focus(Some(&focused_element), correlation_id);
        raise_focus_manager_got_focus(None, correlation_id);
    }
}
