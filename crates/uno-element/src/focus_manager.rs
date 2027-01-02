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
//!    `FocusState`, then queue `LostFocus` on the old element and `GotFocus` on the new one
//!    (each bubbling, element event then the `FocusManager` static event, focusmgr.cpp:2094-2149).
//!    WinUI raises these asynchronously (`fRaiseSync == false`, focusmgr.cpp:2222, 2353) and Uno
//!    posts them to the dispatcher, so they run on the next dispatcher pass, in order
//!    (`Given_FocusManager.GotLostFocus`).
//! 5. Complete the root's pending `TryFocusAsync`/`TryMoveFocusAsync` operation with the result
//!    (`CancelCurrentAsyncOperation`, focusmgr.cpp:2160; plan 08-27).
//!
//! **Re-entrancy (T-05-28).** `CFocusManager::m_focusLocked` is set while the changing-focus
//! events run (focusmgr.cpp:2899-2903); a focus request made from inside a focus handler is
//! rejected with `E_FOCUS_CHANGE_NOT_ALLOWED_DURING_FOCUS_CHANGING` (focusmgr.cpp:1867). This
//! port holds the lock for the whole `update_focus` operation, so a request from any
//! changing-focus handler returns false and changes nothing, and a handler that ping-pongs
//! focus terminates. `LostFocus`/`GotFocus` handlers run later from the dispatcher, outside the
//! lock, as in WinUI. Window activation bypasses the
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
    EVENT_UIELEMENT_LOSINGFOCUS, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_NOFOCUSCANDIDATEFOUND,
    PROP_UIELEMENT_FOCUSSTATE, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::events::{EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs};
use uno_props::{DependencyObject, PropertyChange, Value};
use uno_types::Rect;

use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::event_manager::raise_routed_event;
use crate::focus_async_operation::FocusAsyncOperation;
use crate::focus_events::{
    FocusInputDeviceKind, FocusManagerGotFocusEventArgs, FocusManagerLostFocusEventArgs,
    FocusMovementResult, FocusNavigationDirection, FocusState, GettingFocusEventArgs,
    LosingFocusEventArgs,
};
use crate::focus_properties;
use crate::live_tree::{children_of, is_live_object};
use crate::ui_element::{is_self_or_ancestor, is_ui_element};
use crate::xaml_root::XamlRoot;
use crate::xy_focus::{XyFocus, XyFocusOptions, XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE};

const LOST_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSTFOCUS);
const GOT_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GOTFOCUS);
const LOSING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSINGFOCUS);
const GETTING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GETTINGFOCUS);
const FM_LOST_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSTFOCUS);
const FM_GOT_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GOTFOCUS);
const FM_LOSING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSINGFOCUS);
const FM_GETTING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS);
const NO_FOCUS_CANDIDATE_FOUND: EventIndex = EventIndex(EVENT_UIELEMENT_NOFOCUSCANDIDATEFOUND);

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
    /// `m_xyFocus` (`focusmgr.h`): the XY heuristic and remembered travel band of this root's
    /// focus manager (plan 05-17).
    xy_focus: XyFocus,
    /// `m_asyncOperation` (focusmgr.h:326): the `TryFocusAsync`/`TryMoveFocusAsync` operation the
    /// running focus change completes.
    async_operation: Option<FocusAsyncOperation>,
}

impl Default for FocusRootState {
    fn default() -> Self {
        FocusRootState {
            focused: None,
            real_focus_state: FocusState::Unfocused,
            focus_locked: false,
            ignore_focus_lock: false,
            current_operation_cancellable: true,
            xy_focus: XyFocus::default(),
            async_operation: None,
        }
    }
}

impl FocusRootState {
    pub(crate) fn focused_element(&self) -> Option<Strong<DependencyObject>> {
        self.focused.as_ref().and_then(Weak::upgrade)
    }

    /// `CFocusManager::GetRealFocusStateForFocusedElement`.
    pub(crate) fn real_focus_state(&self) -> FocusState {
        self.real_focus_state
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
    /// `ForceBringIntoView`: bring the target into view even when the focus state is not Keyboard.
    pub force_bring_into_view: bool,
    /// `AnimateIfBringIntoView`: animation desired for the focus-driven bring-into-view.
    pub animate_if_bring_into_view: bool,
    /// `GetCorrelationId()`.
    pub correlation_id: u64,
    /// `shouldCompleteAsyncOperation`: this change belongs to the root's pending async operation.
    pub should_complete_async_operation: bool,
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
            force_bring_into_view: false,
            animate_if_bring_into_view: false,
            correlation_id: next_correlation_id(),
            should_complete_async_operation: false,
        }
    }
}

/// `Microsoft.UI.Xaml.Input.FindNextElementOptions`: options for `FindNextElement` and
/// `TryMoveFocus` (`FocusManager.cpp:990-1077`). `SearchRoot` was added in plan 05-15; the
/// XY-focus fields (`ExclusionRect`, `HintRect`, `XYFocusNavigationStrategyOverride`) are plan
/// 05-17.
#[derive(Clone, Default)]
pub struct FindNextElementOptions {
    /// `SearchRoot`: the element whose subtree is searched; `None` searches the root.
    pub search_root: Option<Strong<DependencyObject>>,
    /// `ExclusionRect`: candidates intersecting or inside this rect are never ranked.
    pub exclusion_rect: Option<Rect>,
    /// `HintRect`: replaces the focused element's bounds as the search origin.
    pub hint_rect: Option<Rect>,
    /// `XYFocusNavigationStrategyOverride`: an `XYFocusNavigationStrategyOverride` value
    /// (0 = `None`, the default).
    pub xy_focus_navigation_strategy_override: i64,
}

impl FindNextElementOptions {
    /// Empty options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Options whose search is confined to `search_root`'s subtree.
    pub fn with_search_root(search_root: Strong<DependencyObject>) -> Self {
        FindNextElementOptions {
            search_root: Some(search_root),
            ..FindNextElementOptions::default()
        }
    }

    /// Options with an `ExclusionRect`.
    pub fn with_exclusion_rect(mut self, exclusion_rect: Rect) -> Self {
        self.exclusion_rect = Some(exclusion_rect);
        self
    }

    /// Options with a `HintRect`.
    pub fn with_hint_rect(mut self, hint_rect: Rect) -> Self {
        self.hint_rect = Some(hint_rect);
        self
    }

    /// Options with an `XYFocusNavigationStrategyOverride` (an
    /// `XYFocusNavigationStrategyOverride` value).
    pub fn with_strategy_override(mut self, strategy_override: i64) -> Self {
        self.xy_focus_navigation_strategy_override = strategy_override;
        self
    }
}

/// `Microsoft.UI.Xaml.Input.NoFocusCandidateFoundEventArgs`: the `UIElement.NoFocusCandidateFound`
/// payload (`RaiseNoFocusCandidateFoundEvent`, focusmgr.cpp:3090).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoFocusCandidateFoundEventArgs {
    direction: FocusNavigationDirection,
    input_device: FocusInputDeviceKind,
    handled: bool,
}

impl NoFocusCandidateFoundEventArgs {
    /// Builds the args for one failed navigation direction.
    pub fn new(direction: FocusNavigationDirection, input_device: FocusInputDeviceKind) -> Self {
        NoFocusCandidateFoundEventArgs {
            direction,
            input_device,
            handled: false,
        }
    }

    /// `NoFocusCandidateFoundEventArgs.Direction`.
    pub fn direction(&self) -> FocusNavigationDirection {
        self.direction
    }

    /// `NoFocusCandidateFoundEventArgs.InputDevice`.
    pub fn input_device(&self) -> FocusInputDeviceKind {
        self.input_device
    }

    /// `NoFocusCandidateFoundEventArgs.Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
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

    /// `FocusManager.TryMoveFocus(direction)` (FocusManager.cpp:192, focusmgr.cpp:2522): moves
    /// focus in `direction` with `focus_state` and returns whether focus moved. `Next` and
    /// `Previous` move to the next/previous tab stop; `Up`, `Down`, `Left` and `Right` run the
    /// XY focus search (plan 05-17).
    pub fn try_move_focus(direction: FocusNavigationDirection, focus_state: FocusState) -> bool {
        try_move_focus_for_direction(direction, focus_state, None, false).was_moved
    }

    /// `FocusManager.TryMoveFocus(direction, options)`: as [`Self::try_move_focus`] with
    /// `FindNextElementOptions` (a `SearchRoot` confines the search).
    pub fn try_move_focus_with_options(
        direction: FocusNavigationDirection,
        focus_state: FocusState,
        options: &FindNextElementOptions,
    ) -> bool {
        try_move_focus_for_direction(direction, focus_state, Some(options), false).was_moved
    }

    /// `FocusManager.FindNextElement(direction[, options])` (`FocusManager.cpp:968-1077`,
    /// focusmgr.cpp:2580): the element navigation in `direction` would focus, without moving
    /// focus.
    pub fn find_next_element(
        direction: FocusNavigationDirection,
        options: Option<&FindNextElementOptions>,
    ) -> Option<Strong<DependencyObject>> {
        if direction == FocusNavigationDirection::Next
            || direction == FocusNavigationDirection::Previous
        {
            let (root_state, scope) = navigation_root_state(options)?;
            let root_visual = root_state.root_visual()?;
            let focused = root_state.focus_state().borrow().focused_element();
            return get_tab_stop_candidate_element(
                &root_visual,
                scope.as_ref(),
                focused.as_ref(),
                direction == FocusNavigationDirection::Previous,
                true,
            );
        }
        if !is_directional(direction) {
            return None;
        }
        let (root_state, scope) = navigation_root_state(options)?;
        let root_visual = root_state.root_visual()?;
        let focused = root_state.focus_state().borrow().focused_element()?;
        let focused_bounds = crate::xy_focus::tree_walker::get_bounds_for_ranking(&focused);
        let mut xy_options = xy_focus_options(options, focused_bounds, false);
        xy_options.search_root = scope;
        let mut state = root_state.focus_state().borrow_mut();
        state
            .xy_focus
            .get_next_focusable_element(direction, Some(&focused), &root_visual, false, &xy_options)
    }

    /// `FocusManager.FindFirstFocusableElement(searchScope)`; `None` searches the root
    /// (`FocusManager.cpp:581`).
    pub fn find_first_focusable_element_in(
        search_scope: Option<&Strong<DependencyObject>>,
    ) -> Option<Strong<DependencyObject>> {
        match search_scope {
            Some(scope) => focus_properties::first_focusable_element(scope),
            None => {
                let root_state = crate::content_root::most_recent_root_state()?;
                let root_visual = root_state.root_visual()?;
                focus_properties::first_focusable_element(&root_visual)
            }
        }
    }

    /// `FocusManager.FindLastFocusableElement(searchScope)`; `None` searches the root
    /// (`FocusManager.cpp:625`).
    pub fn find_last_focusable_element_in(
        search_scope: Option<&Strong<DependencyObject>>,
    ) -> Option<Strong<DependencyObject>> {
        match search_scope {
            Some(scope) => focus_properties::last_focusable_element(scope),
            None => {
                let root_state = crate::content_root::most_recent_root_state()?;
                let root_visual = root_state.root_visual()?;
                focus_properties::last_focusable_element(&root_visual)
            }
        }
    }

    /// `FocusManager.TryFocusAsync(element, focusState)` (FocusManager.cpp:387): focuses
    /// `element` and returns the operation reporting the result. The focus change runs before
    /// this returns, so on the UI thread the operation is already `Completed`
    /// (`VerifyAsyncTaskCompletesSynchronouslyOnSameThread`). A non-focusable element, or one
    /// outside a live tree, completes with `Succeeded == false` without moving focus.
    pub fn try_focus_async(
        element: &Strong<DependencyObject>,
        focus_state: FocusState,
    ) -> FocusAsyncOperation {
        let mut movement = FocusMovement::new(
            Some(element.clone()),
            FocusNavigationDirection::None,
            focus_state,
        );
        let operation = FocusAsyncOperation::create(movement.correlation_id);
        // `IFCEXPECT_RETURN(focusManager)`: no focus manager (detached element) is a failure,
        // reported through the operation (Uno throws InvalidOperationException).
        let Some(root_state) = root_state_for_element(element) else {
            operation.complete(FocusMovementResult::default());
            return operation;
        };
        if !focus_properties::is_focusable(element) {
            // "We need to start and complete the async operation since this is a no-op".
            operation.complete(FocusMovementResult::default());
            return operation;
        }
        movement.should_complete_async_operation = try_set_async_operation(&root_state, &operation);
        // `CFocusManager::UpdateFocus` completes the operation and propagates the result.
        let result = set_focused_element(&root_state, movement);
        complete_async_operation(&root_state, &operation, result);
        operation
    }

    /// `FocusManager.TryMoveFocusAsync(direction)` (FocusManager.cpp:346): moves focus in
    /// `direction` as [`Self::try_move_focus`] does and returns the operation reporting the
    /// result. `Succeeded` is false when a handler cancels the change or when there is no
    /// candidate.
    pub fn try_move_focus_async(direction: FocusNavigationDirection) -> FocusAsyncOperation {
        try_move_focus_static_async(direction, None)
    }

    /// `FocusManager.TryMoveFocusAsync(direction, options)` (FocusManager.cpp:357).
    pub fn try_move_focus_with_options_async(
        direction: FocusNavigationDirection,
        options: &FindNextElementOptions,
    ) -> FocusAsyncOperation {
        try_move_focus_static_async(direction, Some(options))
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

/// `TryMoveFocusStatic` with an async operation (FocusManager.cpp:192-343). The static API's
/// `FocusMovement(xyFocusOptions, direction, nullptr)` (FocusMovement.cpp:28) uses
/// `FocusState::Keyboard` for the XY directions and `FocusState::Programmatic` otherwise.
fn try_move_focus_static_async(
    direction: FocusNavigationDirection,
    options: Option<&FindNextElementOptions>,
) -> FocusAsyncOperation {
    let focus_state = if is_directional(direction) {
        FocusState::Keyboard
    } else {
        FocusState::Programmatic
    };
    let operation = FocusAsyncOperation::create(next_correlation_id());
    let Some((root_state, _)) = navigation_root_state(options) else {
        operation.complete(FocusMovementResult::default());
        return operation;
    };
    let should_complete = try_set_async_operation(&root_state, &operation);
    let result = try_move_focus_for_direction(direction, focus_state, options, should_complete);
    // No candidate never reaches `UpdateFocus`; WinUI would leave the operation pending. Uno
    // completes it with the `FindAndSetNextFocus` result (`FocusManager.mux.static.cs:289`).
    complete_async_operation(&root_state, &operation, result);
    operation
}

/// `CFocusManager::TrySetAsyncOperation` (focusmgr.cpp:3184): the root holds at most one
/// pending operation.
fn try_set_async_operation(root_state: &Rc<ContentRootState>, operation: &FocusAsyncOperation) -> bool {
    let mut state = root_state.focus_state().borrow_mut();
    if state.async_operation.is_some() {
        return false;
    }
    state.async_operation = Some(operation.clone());
    true
}

/// `CFocusManager::CancelCurrentAsyncOperation` (focusmgr.cpp:3192): completes and releases the
/// root's pending operation. The slot is cleared before the completed handler runs.
fn cancel_current_async_operation(root_state: &Rc<ContentRootState>, result: FocusMovementResult) {
    let operation = root_state.focus_state().borrow_mut().async_operation.take();
    if let Some(operation) = operation {
        operation.complete(result);
    }
}

/// Completes `operation` with `result` when the focus change did not (no candidate, or another
/// operation already pending), releasing it from the root if it is still held there.
fn complete_async_operation(
    root_state: &Rc<ContentRootState>,
    operation: &FocusAsyncOperation,
    result: FocusMovementResult,
) {
    let held = root_state
        .focus_state()
        .borrow()
        .async_operation
        .as_ref()
        .is_some_and(|held| held.ptr_eq(operation));
    if held {
        cancel_current_async_operation(root_state, result);
    }
    operation.complete(result);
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

/// `DependencyObject::GetFocusedElement`: the focused element of `element`'s content root.
pub(crate) fn focused_element_for(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    root_state_for_element(element)?.focus_state().borrow().focused_element()
}

/// `UIElement.FocusState`: the element's current `FocusState` property (`Unfocused` when unset).
pub fn focus_state_of(element: &DependencyObject) -> FocusState {
    match element.get_value(focus_state_property(element)) {
        Value::Enum(value) => FocusState::from_enum_value(value),
        _ => FocusState::Unfocused,
    }
}

fn set_focus_state(element: &DependencyObject, state: FocusState) {
    // `UIElement.FocusState` is a read-only dependency property in the model (WinUI's
    // `UpdateFocusState` sets it through the property system, not the public setter).
    let _ = element.set_value_internal(
        focus_state_property(element),
        Value::Enum(state.as_enum_value()),
    );
}

/// `IFocusable::GetFocusStatePropertyIndex` (focusmgr.cpp:1919): a `Hyperlink` keeps its own
/// `FocusState`.
fn focus_state_property(element: &DependencyObject) -> PropertyIndex {
    if crate::text_editing::hyperlink::is_hyperlink(element) {
        PropertyIndex(uno_meta::tables::PROP_HYPERLINK_FOCUSSTATE)
    } else {
        PropertyIndex(PROP_UIELEMENT_FOCUSSTATE)
    }
}

/// `CFocusManager::RaiseLostFocusEvent`/`RaiseGotFocusEvent` (focusmgr.cpp:2242, 2374): an
/// `IFocusable` (`Hyperlink`) gets its own `LostFocus`/`GotFocus` before the routed
/// `UIElement` event.
fn raise_focusable_event(element: &Strong<DependencyObject>, got: bool) {
    if !crate::text_editing::hyperlink::is_hyperlink(element) {
        return;
    }
    let event = if got {
        uno_meta::tables::EVENT_HYPERLINK_GOTFOCUS
    } else {
        uno_meta::tables::EVENT_HYPERLINK_LOSTFOCUS
    };
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(element.clone()));
    crate::event_manager::raise_direct_event(element, EventIndex(event), &mut args);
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

/// `CoerceFocusState` (focusmgr.cpp:3204, FocusManager.mux.cs:2947). Only the
/// element's displayed state is coerced. Events and focus policy use the request.
fn coerce_focus_state(state: FocusState, device: FocusInputDeviceKind) -> FocusState {
    if state != FocusState::Programmatic {
        return state;
    }
    match device {
        FocusInputDeviceKind::Keyboard | FocusInputDeviceKind::GameController => FocusState::Keyboard,
        _ => FocusState::Pointer,
    }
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
    let result = update_focus_guarded(root_state, movement);
    // `Cleanup:` (focusmgr.cpp:2160): the pending async operation completes with this result.
    cancel_current_async_operation(root_state, result);
    result
}

fn update_focus_guarded(
    root_state: &Rc<ContentRootState>,
    movement: &FocusMovement,
) -> FocusMovementResult {
    {
        let state = root_state.focus_state().borrow();
        if state.async_operation.is_some() && !movement.should_complete_async_operation {
            // `E_FOCUS_ASYNCOP_INPROGRESS` (focusmgr.cpp:1858).
            return FocusMovementResult::default();
        }
    }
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
    let coerced_focus_state = coerce_focus_state(
        non_coerced_focus_state,
        root_state.input_state().borrow().last_input_device,
    );
    // focusmgr.cpp:1849: a change run for an async operation reports the operation's id.
    let correlation_id = root_state
        .focus_state()
        .borrow()
        .async_operation
        .as_ref()
        .map_or(movement.correlation_id, FocusAsyncOperation::correlation_id);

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
    {
        let mut input = root_state.input_state().borrow_mut();
        input.keyboard_target = new_focus.as_ref().map(Strong::downgrade);
        // Uno `InputManager.Pointers.NotifyFocusChanged` (FocusManager.mux.cs:1887): a focus
        // change after a press cancels the empty-space unfocus on its release.
        input.can_unfocus_on_next_left_pointer_release = false;
    }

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
    // `focusmgr.cpp:2110-2135`: bring the newly focused element into view when focus moved by
    // keyboard (or `ForceBringIntoView`), through `InputManager.NotifyFocusChanged`.
    let should_bring_into_view = new_focus.is_some()
        && (non_coerced_focus_state == FocusState::Keyboard || movement.force_bring_into_view);
    if should_bring_into_view && let Some(new_focus) = &new_focus {
        crate::scrolling::scroll_viewer_focus::bring_focused_element_into_view(
            new_focus,
            movement.animate_if_bring_into_view,
        );
    }
    // `focusmgr.cpp:2138`: a focus change rebuilds the access-key scope while display mode is on.
    crate::access_keys::update_scope(root_state);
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
    // `GetLastFocusInputDeviceKind()` (focusmgr.cpp:2908).
    let input_device = root_state.input_state().borrow().last_input_device;

    let mut args = RoutedEventArgs::new();
    // A handler may take the payload away. Then the focus goes where it was asked for.
    let unchanged = || (false, new_focus.cloned());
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
            args.payload::<LosingFocusEventArgs>()
                .map_or_else(unchanged, |payload| (payload.cancel(), payload.new_focused_element().cloned()))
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
            args.payload::<GettingFocusEventArgs>()
                .map_or_else(unchanged, |payload| (payload.cancel(), payload.new_focused_element().cloned()))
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

/// Removes every `FocusManager` static handler, for an app that ends. A release function may add
/// one again, so no borrow is held.
pub(crate) fn clear_static_handlers() {
    for record in STATIC_HANDLERS.take() {
        if let Some(release) = record.release {
            release(record.ctx);
        }
    }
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
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of FocusManager keep calling each other."),
            handler as usize,
            ctx.addr(),
            None,
            Listener::App,
        ) {
            handler(ctx, args);
        }
    }
}

/// One `LostFocus`/`GotFocus` raise queued for a later dispatcher pass. WinUI raises them
/// asynchronously (`CEventManager::Raise`/`RaiseRoutedEvent` with `fRaiseSync == false`,
/// focusmgr.cpp:2222-2265, 2353-2397); Uno posts each to `CoreDispatcher.Main.RunAsync` at
/// `Normal` priority (FocusManager.mux.cs:2060-2100, 2187-2230). Each entry is one of those
/// posts, so the queue keeps their order. Elements are held weakly so a queued event never
/// keeps a removed element alive (T-05-29): an element that is gone or has left the tree by
/// the time the event runs gets no routed event, and a `FocusManager` event reports it as null.
enum QueuedFocusEvent {
    /// The element's `IFocusable` event (Hyperlink) then its `UIElement.LostFocus`/`GotFocus`
    /// routed event.
    Element { element: Weak<DependencyObject>, got: bool },
    /// `FocusManager.LostFocus` / `FocusManager.GotFocus`.
    Manager {
        element: Option<Weak<DependencyObject>>,
        got: bool,
        correlation_id: u64,
    },
}

thread_local! {
    static QUEUED_FOCUS_EVENTS: RefCell<HashMap<usize, QueuedFocusEvent>> =
        RefCell::new(HashMap::new());
    static NEXT_QUEUED_FOCUS_EVENT: Cell<usize> = const { Cell::new(1) };
}

/// Clearing focus on root removal uses both static handlers and pending focus events.
pub(crate) fn can_leave_tree() -> bool {
    STATIC_HANDLERS.try_with(|_| ()).is_ok() && QUEUED_FOCUS_EVENTS.try_with(|_| ()).is_ok()
}

/// Posts `event` to the current thread's dispatcher; raises it at once when there is none.
fn queue_focus_event(event: QueuedFocusEvent) {
    let Some(queue) = DispatcherQueue::get_for_current_thread() else {
        raise_queued_focus_event(event);
        return;
    };
    let id = NEXT_QUEUED_FOCUS_EVENT.with(|cell| {
        let id = cell.get();
        cell.set(id.wrapping_add(1).max(1));
        id
    });
    QUEUED_FOCUS_EVENTS.with(|events| events.borrow_mut().insert(id, event));
    if !queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        run_queued_focus_event,
        id as *mut c_void,
    ) && let Some(event) = QUEUED_FOCUS_EVENTS.with(|events| events.borrow_mut().remove(&id))
    {
        raise_queued_focus_event(event);
    }
}

extern "C" fn run_queued_focus_event(ctx: *mut c_void) {
    let id = ctx as usize;
    if let Some(event) = QUEUED_FOCUS_EVENTS.with(|events| events.borrow_mut().remove(&id)) {
        raise_queued_focus_event(event);
    }
}

fn raise_queued_focus_event(event: QueuedFocusEvent) {
    match event {
        QueuedFocusEvent::Element { element, got } => {
            if let Some(element) = element.upgrade()
                && is_live_object(&element)
            {
                raise_focusable_event(&element, got);
                let mut args = RoutedEventArgs::new();
                raise_routed_event(&element, if got { GOT_FOCUS } else { LOST_FOCUS }, &mut args);
            }
        }
        QueuedFocusEvent::Manager {
            element,
            got,
            correlation_id,
        } => {
            let element = element.as_ref().and_then(Weak::upgrade);
            let mut args = RoutedEventArgs::new();
            if got {
                args.set_payload(FocusManagerGotFocusEventArgs::new(element, correlation_id));
                raise_static_handlers(FM_GOT_FOCUS, &mut args);
            } else {
                args.set_payload(FocusManagerLostFocusEventArgs::new(element, correlation_id));
                raise_static_handlers(FM_LOST_FOCUS, &mut args);
            }
        }
    }
}

fn raise_focus_manager_lost_focus(
    old_focused_element: Option<&Strong<DependencyObject>>,
    correlation_id: u64,
) {
    queue_focus_event(QueuedFocusEvent::Manager {
        element: old_focused_element.map(Strong::downgrade),
        got: false,
        correlation_id,
    });
}

fn raise_focus_manager_got_focus(
    new_focused_element: Option<&Strong<DependencyObject>>,
    correlation_id: u64,
) {
    queue_focus_event(QueuedFocusEvent::Manager {
        element: new_focused_element.map(Strong::downgrade),
        got: true,
        correlation_id,
    });
}

/// `CFocusManager::RaiseLostFocusEvent` (focusmgr.cpp:2222): queues the element `LostFocus`
/// routed event then `FocusManager.LostFocus`.
fn raise_lost_focus_event(
    _root_state: &Rc<ContentRootState>,
    lost_focus_element: &Strong<DependencyObject>,
    correlation_id: u64,
) {
    queue_focus_event(QueuedFocusEvent::Element {
        element: Strong::downgrade(lost_focus_element),
        got: false,
    });
    raise_focus_manager_lost_focus(Some(lost_focus_element), correlation_id);
}

/// `CFocusManager::RaiseGotFocusEvent` (focusmgr.cpp:2353): queues the element `GotFocus`
/// routed event then `FocusManager.GotFocus`.
fn raise_got_focus_event(
    _root_state: &Rc<ContentRootState>,
    got_focus_element: &Strong<DependencyObject>,
    correlation_id: u64,
) {
    queue_focus_event(QueuedFocusEvent::Element {
        element: Strong::downgrade(got_focus_element),
        got: true,
    });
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
pub(crate) fn set_focus_on_next_focusable_element(root_state: &Rc<ContentRootState>, focus_state: FocusState) {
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
pub(crate) fn has_focused_element_in(element: &DependencyObject, focused: &DependencyObject) -> bool {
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
    // A focused `Hyperlink` leaves with the TextBlock that owns it (uno#23750).
    let focused_inline_left = !std::ptr::eq(&*focused, element)
        && crate::text_editing::hyperlink::is_hyperlink(&focused)
        && !is_live_object(&focused);
    if !std::ptr::eq(&*focused, element) && !focused_inline_left {
        return;
    }
    if crate::popup::gives_focus_back(&focused) {
        return;
    }
    let focus_state = root_state.focus_state().borrow().real_focus_state;
    set_focus_on_next_focusable_element(&root_state, focus_state);
}

/// An inline was removed from (or replaced in) an `InlineCollection` owned by `owner`: a
/// focused `Hyperlink` that is no longer in a live TextBlock hands focus on, like an element
/// leaving the tree (uno#23750, `When_Focused_Hyperlink_Is_Removed_From_InlineCollection`).
pub(crate) fn on_inline_detached(owner: &DependencyObject) {
    let Some(root_state) = root_state_for_element(owner) else {
        return;
    };
    let focused = root_state.focus_state().borrow().focused_element();
    let Some(focused) = focused else {
        return;
    };
    if !crate::text_editing::hyperlink::is_hyperlink(&focused) || is_live_object(&focused) {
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
            queue_focus_event(QueuedFocusEvent::Element {
                element: Strong::downgrade(&target),
                got: true,
            });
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
        queue_focus_event(QueuedFocusEvent::Element {
            element: Strong::downgrade(&focused_element),
            got: false,
        });
        raise_focus_manager_lost_focus(Some(&focused_element), correlation_id);
        raise_focus_manager_got_focus(None, correlation_id);
    }
}

// ---------------------------------------------------------------------------------------------
// Tab navigation (TREE-06)
//
// Port of:
//   winui@14364e6c src/dxaml/xcp/core/dll/focusmgr.cpp (GetNextTabStop :800,
//     GetNextTabStopInternal :963, GetPreviousTabStop :1080, GetPreviousTabStopInternal :1252,
//     GetTabStopCandidateElement :524, ProcessTabStopInternal :601, ProcessTabStop :663,
//     GetTabIndex :1591, CompareTabIndex :1358, GetTabNavigation :1675,
//     RaiseNoFocusCandidateFoundEvent :3090)
//   winui@14364e6c src/dxaml/xcp/components/focus/FocusProperties/FocusProperties.cpp
//     (GetFocusChildrenInTabOrderIterator :333)
//   winui@14364e6c src/dxaml/xcp/dxaml/lib/FocusManager.cpp (TryMoveFocus :192,
//     FindNextElement :968, FindFirstFocusableElement :581, FindLastFocusableElement :625)
//   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/FocusManager.mux.cs (the same functions)
//
// **Termination (T-05-34).** The search walks up the focus-parent chain (never sideways for
// ever) and recurses into children once per level. Every search additionally runs under a
// visited bound derived from the live element count (`element_count * 8 + 64`), so a hostile
// tree of nested `Cycle` scopes with no focusable element cannot loop without bound; a search
// that exhausts the bound stops and reports no candidate.
// ---------------------------------------------------------------------------------------------

thread_local! {
    /// Elements visited by the most recent tab-navigation search (T-05-34 diagnostics).
    static SEARCH_VISITS: Cell<usize> = const { Cell::new(0) };
}

/// The number of elements the most recent tab-navigation search visited (diagnostics for the
/// T-05-34 visited bound; reset at the start of each search).
pub fn last_search_visit_count() -> usize {
    SEARCH_VISITS.with(Cell::get)
}

/// Counts the elements in `root`'s subtree (the live element count the visited bound is
/// derived from).
fn count_subtree(root: &Strong<DependencyObject>) -> usize {
    let mut count = 0;
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        count += 1;
        stack.extend(children_of(&element));
    }
    count
}

/// Starts a search under `search_root`: resets the visit counter and returns the visited bound.
fn begin_search(search_root: &Strong<DependencyObject>) -> usize {
    SEARCH_VISITS.with(|visits| visits.set(0));
    count_subtree(search_root)
        .saturating_mul(8)
        .saturating_add(64)
}

/// Records one visit; false once the visited bound is exhausted.
fn visit(budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    SEARCH_VISITS.with(|visits| visits.set(visits.get() + 1));
    true
}

/// `CFocusManager::GetTabIndex` (focusmgr.cpp:1591): `UIElement.TabIndex`, default `i32::MAX`.
fn tab_index(element: &DependencyObject) -> i32 {
    focus_properties::tab_index(element)
}

/// `CFocusManager::CompareTabIndex` (focusmgr.cpp:1358).
fn compare_tab_index(a: &DependencyObject, b: &DependencyObject) -> i32 {
    let (a, b) = (tab_index(a), tab_index(b));
    if a > b {
        1
    } else if a < b {
        -1
    } else {
        0
    }
}

/// `CFocusManager::GetFocusParent` (focusmgr.cpp:1536): the tab-focus parent. WinUI's hidden
/// `RootVisual` sits above the active root visual and is never searched, so the search root
/// itself has no focus parent.
fn focus_parent(
    element: &Strong<DependencyObject>,
    search_root: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    if element.ptr_eq(search_root) {
        None
    } else {
        element.parent()
    }
}

/// `CFocusManager::GetParentElement` (focusmgr.cpp:1465): the nearest ancestor that is a valid
/// tab-stop search candidate and a `UIElement`.
fn parent_element(
    element: &Strong<DependencyObject>,
    search_root: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    if crate::popup::is_popup(element) {
        return None;
    }
    let mut parent = focus_parent(element, search_root);
    while let Some(current) = parent {
        // A popup is WinUI's parentless `PopupRoot` boundary (focusmgr.cpp:873/1142): stop the
        // search so the caller's popup-subtree cycling branch runs.
        if crate::popup::is_popup(&current) {
            return None;
        }
        if focus_properties::is_valid_tab_stop_search_candidate(&current) && is_ui_element(&current)
        {
            return Some(current);
        }
        parent = focus_parent(&current, search_root);
    }
    None
}

/// `CUIElement::GetRootOfPopupSubTree` (uielement.cpp:6569-6589): the immediate child of the
/// popup subtree that contains `element` (the popup's `Child`), or `None` when `element` is not
/// under a popup.
fn popup_subtree_root(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let mut child = element.clone();
    let mut parent = child.parent();
    while let Some(current) = parent {
        if crate::popup::is_popup(&current) {
            return Some(child);
        }
        child = current.clone();
        parent = current.parent();
    }
    None
}

/// `FocusProperties::GetFocusChildrenInTabOrderIterator` (FocusProperties.cpp:333), honouring
/// the `GetChildrenInTabFocusOrder` override (`ItemsRepeater` sorts by data index).
fn children_in_tab_order(parent: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    focus_properties::children_in_tab_order(parent)
}

/// `CFocusManager::CanHaveChildren` (focusmgr.cpp:1621): a `UIElement` can have children.
fn can_have_children(element: &DependencyObject) -> bool {
    is_ui_element(element)
}

/// `CFocusManager::GetNextTabStopInternal` (focusmgr.cpp:963): the next tab stop among
/// `parent`'s children, comparing `TabIndex` against the focused element and picking the lowest
/// qualifying index. `current_passed` / `current_compare` are shared across the recursion.
fn next_tab_stop_internal(
    parent: Option<&Strong<DependencyObject>>,
    current: Option<&Strong<DependencyObject>>,
    candidate: Option<Strong<DependencyObject>>,
    current_passed: &mut bool,
    current_compare: &mut Strong<DependencyObject>,
    budget: &mut usize,
) -> Option<Strong<DependencyObject>> {
    let mut new_tab_stop = candidate;
    if let Some(current) = current
        && focus_properties::is_valid_tab_stop_search_candidate(current)
    {
        *current_compare = current.clone();
    }
    let Some(parent) = parent else {
        return new_tab_stop;
    };
    let mut found_current = false;
    for child in children_in_tab_order(parent) {
        if !visit(budget) {
            break;
        }
        let mut child_stop: Option<Strong<DependencyObject>> = None;
        if let Some(current) = current
            && child.ptr_eq(current)
        {
            found_current = true;
            *current_passed = true;
            continue;
        }
        if focus_properties::is_visible(&child) {
            if focus_properties::is_valid_tab_stop_search_candidate(&child) {
                if !focus_properties::is_potential_tab_stop(&child) {
                    child_stop = next_tab_stop_internal(
                        Some(&child),
                        current,
                        new_tab_stop.clone(),
                        current_passed,
                        current_compare,
                        budget,
                    );
                } else {
                    child_stop = Some(child.clone());
                }
            } else if focus_properties::can_have_focusable_children(&child) {
                child_stop = next_tab_stop_internal(
                    Some(&child),
                    current,
                    new_tab_stop.clone(),
                    current_passed,
                    current_compare,
                    budget,
                );
            }
            // Handling of WinUI 21H2 bug 32260809 (focusmgr.cpp:1025-1041): `current` left the
            // tree, so it is not among its parent's children; treat the parent it left as passed
            // when the child is (or contains) that parent.
            if !*current_passed
                && let Some(current) = current
                && let Some(current_parent) = current.parent()
                && (current_parent.ptr_eq(&child) || is_self_or_ancestor(&current_parent, &child))
            {
                *current_passed = true;
            }
        }
        if let Some(stop) = &child_stop
            && (focus_properties::is_focusable(stop)
                || focus_properties::can_have_focusable_children(stop))
        {
            let compare_index_result = compare_tab_index(stop, current_compare);
            if compare_index_result > 0
                || ((found_current || *current_passed) && compare_index_result == 0)
            {
                if let Some(existing) = &new_tab_stop {
                    if compare_tab_index(stop, existing) < 0 {
                        new_tab_stop = Some(stop.clone());
                    }
                } else {
                    new_tab_stop = Some(stop.clone());
                }
            }
        }
    }
    new_tab_stop
}

/// `CFocusManager::GetPreviousTabStopInternal` (focusmgr.cpp:1252): the previous tab stop
/// among `parent`'s children, picking the highest qualifying `TabIndex` below the focused one.
fn previous_tab_stop_internal(
    parent: Option<&Strong<DependencyObject>>,
    current: Option<&Strong<DependencyObject>>,
    candidate: Option<Strong<DependencyObject>>,
    current_passed: &mut bool,
    current_compare: &mut Strong<DependencyObject>,
    budget: &mut usize,
) -> Option<Strong<DependencyObject>> {
    let mut new_tab_stop = candidate;
    if let Some(current) = current
        && focus_properties::is_valid_tab_stop_search_candidate(current)
    {
        *current_compare = current.clone();
    }
    let Some(parent) = parent else {
        return new_tab_stop;
    };
    let mut found_current = false;
    for child in children_in_tab_order(parent) {
        if !visit(budget) {
            break;
        }
        let mut child_compare = false;
        let mut child_stop: Option<Strong<DependencyObject>> = None;
        if let Some(current) = current
            && child.ptr_eq(current)
        {
            found_current = true;
            *current_passed = true;
            continue;
        }
        if focus_properties::is_visible(&child) {
            if focus_properties::is_valid_tab_stop_search_candidate(&child) {
                if !focus_properties::is_potential_tab_stop(&child) {
                    child_stop = previous_tab_stop_internal(
                        Some(&child),
                        current,
                        new_tab_stop.clone(),
                        current_passed,
                        current_compare,
                        budget,
                    );
                    child_compare = true;
                } else {
                    child_stop = Some(child.clone());
                }
            } else if focus_properties::can_have_focusable_children(&child) {
                child_stop = previous_tab_stop_internal(
                    Some(&child),
                    current,
                    new_tab_stop.clone(),
                    current_passed,
                    current_compare,
                    budget,
                );
                child_compare = true;
            }
        }
        if let Some(stop) = &child_stop
            && (focus_properties::is_focusable(stop)
                || focus_properties::can_have_focusable_children(stop))
        {
            let compare_index_result = compare_tab_index(stop, current_compare);
            if compare_index_result < 0
                || (((!found_current && !*current_passed) || child_compare)
                    && compare_index_result == 0)
            {
                if let Some(existing) = &new_tab_stop {
                    if compare_tab_index(stop, existing) >= 0 {
                        new_tab_stop = Some(stop.clone());
                    }
                } else {
                    new_tab_stop = Some(stop.clone());
                }
            }
        }
    }
    new_tab_stop
}

/// `CFocusManager::GetNextTabStop(element)` / `GetPreviousTabStop(element)` from an arbitrary
/// element of a live root, for controls that walk tab stops themselves (RadioButton's arrow-key
/// group navigation, RadioButton_Partial.cpp:602-692).
pub(crate) fn tab_stop_from(element: &Strong<DependencyObject>, reverse: bool) -> Option<Strong<DependencyObject>> {
    let root_state = crate::content_root::root_state_for_element(element)?;
    let root_visual = root_state.root_visual()?;
    let mut budget = begin_search(&root_visual);
    if reverse {
        previous_tab_stop(&root_visual, element, None, &mut budget)
    } else {
        next_tab_stop(&root_visual, element, None, false, &mut budget)
    }
}

/// `CFocusManager::GetNextTabStop` (focusmgr.cpp:800), including the `Local` / `Cycle` /
/// `Once` navigation-mode handling and the root-level `Cycle` workaround (focusmgr.cpp:536-550;
/// `canTabOutOfPlugin` is false in this port so `internalCycleWorkaround` is always false).
fn next_tab_stop(
    search_root: &Strong<DependencyObject>,
    focused: &Strong<DependencyObject>,
    current_tab_stop: Option<&Strong<DependencyObject>>,
    ignore_current_tab_stop_scope: bool,
    budget: &mut usize,
) -> Option<Strong<DependencyObject>> {
    let p_focused = current_tab_stop.unwrap_or(focused);
    let mut current_compare = p_focused.clone();
    let mut new_tab_stop: Option<Strong<DependencyObject>> = None;

    // #0. `Popup.GetNextTabStopOverride` (Popup_Partial.cpp:503-579): a focused light-dismiss
    // popup hands Tab to the first focusable element of its child.
    if crate::popup::is_popup(p_focused) {
        return crate::popup::popup_tab_stop(p_focused, true);
    }

    // #1. Search a tab stop among the focused element's own children.
    if !ignore_current_tab_stop_scope
        && focus_properties::is_visible(p_focused)
        && (can_have_children(p_focused)
            || focus_properties::can_have_focusable_children(p_focused))
    {
        new_tab_stop = focus_properties::first_focusable_element(p_focused);
    }

    // #2. Search a tab stop from the siblings of each ancestor.
    if new_tab_stop.is_none() {
        let mut current_passed = false;
        let mut current = p_focused.clone();
        let mut parent = focus_parent(p_focused, search_root);
        while let Some(parent_ref) = parent.clone() {
            if !visit(budget) {
                break;
            }
            // The focus cycles under a Cycle scope's children when the current element is the
            // Cycle scope itself.
            if focus_properties::is_valid_tab_stop_search_candidate(&current)
                && focus_properties::tab_navigation(&current)
                    == focus_properties::KEYBOARD_NAVIGATION_CYCLE
            {
                let focused_parent = parent_element(p_focused, search_root);
                if focused_parent
                    .as_ref()
                    .is_some_and(|parent| parent.ptr_eq(&current))
                {
                    new_tab_stop = focus_properties::first_focusable_element(&current);
                } else {
                    new_tab_stop = focus_properties::first_focusable_element_from(
                        &current,
                        Some(current.clone()),
                    );
                }
                break;
            }

            if focus_properties::is_valid_tab_stop_search_candidate(&parent_ref)
                && focus_properties::tab_navigation(&parent_ref)
                    == focus_properties::KEYBOARD_NAVIGATION_ONCE
            {
                current = parent_ref.clone();
                parent = focus_parent(&parent_ref, search_root);
                if parent.is_none() {
                    break;
                }
            } else if !focus_properties::is_valid_tab_stop_search_candidate(&parent_ref) {
                let parent_element_ref = parent_element(&parent_ref, search_root);
                if parent_element_ref.is_none() {
                    // Popup-subtree cycling (focusmgr.cpp:871-891): focus under a popup cycles
                    // within the popup's child subtree; with no popup ancestor, fall back to the
                    // active root visual as WinUI does when there is no popup root.
                    if let Some(popup_child) = popup_subtree_root(&current) {
                        let mut candidate = next_tab_stop_internal(
                            Some(&popup_child),
                            Some(&current),
                            new_tab_stop.clone(),
                            &mut current_passed,
                            &mut current_compare,
                            budget,
                        );
                        if let Some(stop) = &candidate
                            && !focus_properties::is_focusable(stop)
                        {
                            candidate = focus_properties::first_focusable_element(stop);
                        }
                        if candidate.is_none() {
                            candidate = focus_properties::first_focusable_element(&popup_child);
                        }
                        new_tab_stop = candidate;
                        break;
                    }
                    parent = Some(search_root.clone());
                } else if let Some(pe) = &parent_element_ref
                    && focus_properties::tab_navigation(pe)
                        == focus_properties::KEYBOARD_NAVIGATION_ONCE
                {
                    // Leave the Once scope: reset the current and parent to search the next
                    // available focusable element outside it.
                    current = pe.clone();
                    parent = focus_parent(pe, search_root);
                    if parent.is_none() {
                        break;
                    }
                } else {
                    parent = parent_element_ref;
                }
            }

            new_tab_stop = next_tab_stop_internal(
                parent.as_ref(),
                Some(&current),
                new_tab_stop,
                &mut current_passed,
                &mut current_compare,
                budget,
            );
            if let Some(stop) = &new_tab_stop
                && !focus_properties::is_focusable(stop)
                && focus_properties::can_have_focusable_children(stop)
            {
                new_tab_stop = focus_properties::first_focusable_element(stop);
            }
            if new_tab_stop.is_some() {
                break;
            }
            if let Some(parent_now) = &parent
                && focus_properties::is_valid_tab_stop_search_candidate(parent_now)
            {
                current = parent_now.clone();
            }
            parent = parent.as_ref().and_then(|p| focus_parent(p, search_root));
            current_passed = false;
        }
    }
    new_tab_stop
}

/// `CFocusManager::GetPreviousTabStop` (focusmgr.cpp:1080), including the `Local` / `Cycle` /
/// `Once` navigation-mode handling.
fn previous_tab_stop(
    search_root: &Strong<DependencyObject>,
    focused: &Strong<DependencyObject>,
    current_tab_stop: Option<&Strong<DependencyObject>>,
    budget: &mut usize,
) -> Option<Strong<DependencyObject>> {
    let p_focused = current_tab_stop.unwrap_or(focused);
    let mut current_compare = p_focused.clone();
    let mut new_tab_stop: Option<Strong<DependencyObject>> = None;
    // #0. `Popup.GetPreviousTabStopOverride` (Popup_Partial.cpp:503-579): a focused
    // light-dismiss popup hands Shift+Tab to the last focusable element of its child.
    if crate::popup::is_popup(p_focused) {
        return crate::popup::popup_tab_stop(p_focused, false);
    }
    let mut current_passed = false;
    let mut current = p_focused.clone();
    let mut parent = focus_parent(p_focused, search_root);
    while let Some(parent_ref) = parent.clone() {
        if !visit(budget) {
            break;
        }
        if focus_properties::is_valid_tab_stop_search_candidate(&current)
            && focus_properties::tab_navigation(&current)
                == focus_properties::KEYBOARD_NAVIGATION_CYCLE
        {
            new_tab_stop =
                focus_properties::last_focusable_element_from(&current, Some(current.clone()));
            break;
        }

        if focus_properties::is_valid_tab_stop_search_candidate(&parent_ref)
            && focus_properties::tab_navigation(&parent_ref)
                == focus_properties::KEYBOARD_NAVIGATION_ONCE
        {
            // Set focus on the parent if it is a focusable control; otherwise keep searching up.
            if focus_properties::is_focusable(&parent_ref) {
                new_tab_stop = Some(parent_ref.clone());
                break;
            }
            current = parent_ref.clone();
            parent = focus_parent(&parent_ref, search_root);
            if parent.is_none() {
                break;
            }
        } else if !focus_properties::is_valid_tab_stop_search_candidate(&parent_ref) {
            let parent_element_ref = parent_element(&parent_ref, search_root);
            match &parent_element_ref {
                None => {
                    // Popup-subtree cycling (focusmgr.cpp:1140-1160): focus under a popup cycles
                    // within the popup's child subtree.
                    if let Some(popup_child) = popup_subtree_root(&current) {
                        let mut candidate = previous_tab_stop_internal(
                            Some(&popup_child),
                            Some(&current),
                            new_tab_stop.clone(),
                            &mut current_passed,
                            &mut current_compare,
                            budget,
                        );
                        if let Some(stop) = &candidate
                            && !focus_properties::is_focusable(stop)
                        {
                            candidate = focus_properties::last_focusable_element(stop);
                        }
                        if candidate.is_none() {
                            candidate = focus_properties::last_focusable_element(&popup_child);
                        }
                        new_tab_stop = candidate;
                        break;
                    }
                    parent = Some(search_root.clone());
                }
                Some(pe) if focus_properties::tab_navigation(pe) == focus_properties::KEYBOARD_NAVIGATION_ONCE => {
                    if focus_properties::is_focusable(pe) {
                        new_tab_stop = Some(pe.clone());
                        break;
                    }
                    current = pe.clone();
                    parent = focus_parent(pe, search_root);
                    if parent.is_none() {
                        break;
                    }
                }
                Some(_) => parent = parent_element_ref,
            }
        }

        new_tab_stop = previous_tab_stop_internal(
            parent.as_ref(),
            Some(&current),
            new_tab_stop,
            &mut current_passed,
            &mut current_compare,
            budget,
        );
        if new_tab_stop.is_none()
            && let Some(parent_now) = &parent
            && focus_properties::is_potential_tab_stop(parent_now)
            && focus_properties::is_focusable(parent_now)
        {
            if focus_properties::tab_navigation(parent_now)
                == focus_properties::KEYBOARD_NAVIGATION_CYCLE
            {
                new_tab_stop = focus_properties::last_focusable_element(parent_now);
            } else {
                new_tab_stop = Some(parent_now.clone());
            }
        } else if let Some(stop) = &new_tab_stop
            && focus_properties::can_have_focusable_children(stop)
        {
            new_tab_stop = focus_properties::last_focusable_element(stop);
        }

        if new_tab_stop.is_some() {
            break;
        }
        if let Some(parent_now) = &parent
            && focus_properties::is_valid_tab_stop_search_candidate(parent_now)
        {
            current = parent_now.clone();
        }
        parent = parent.as_ref().and_then(|p| focus_parent(p, search_root));
        current_passed = false;
    }
    new_tab_stop
}

/// `CFocusManager::GetTabStopCandidateElement` (focusmgr.cpp:524): the next/previous tab stop
/// candidate for the root, wrapping at the search root's ends. `canTabOutOfPlugin` is false in
/// this port (there is no host island to depart focus to), so the search always wraps.
/// `scope` confines the search to a `SearchRoot` subtree (`FindNextElementOptions.SearchRoot`).
fn get_tab_stop_candidate_element(
    root_visual: &Strong<DependencyObject>,
    scope: Option<&Strong<DependencyObject>>,
    focused: Option<&Strong<DependencyObject>>,
    is_reverse: bool,
    query_only: bool,
) -> Option<Strong<DependencyObject>> {
    let search_root = scope.unwrap_or(root_visual);
    let focused = focused.filter(|element| {
        scope.is_none_or(|scope| is_self_or_ancestor(element, scope))
    });
    let Some(focused) = focused else {
        return if is_reverse {
            focus_properties::last_focusable_element(search_root)
        } else {
            focus_properties::first_focusable_element(search_root)
        };
    };
    let mut budget = begin_search(search_root);
    let _ = query_only;
    if !is_reverse {
        let candidate = next_tab_stop(search_root, focused, None, false, &mut budget);
        candidate.or_else(|| focus_properties::first_focusable_element(search_root))
    } else {
        let candidate = previous_tab_stop(search_root, focused, None, &mut budget);
        candidate.or_else(|| focus_properties::last_focusable_element(search_root))
    }
}

/// `CFocusManager::ProcessTabStopInternal` (focusmgr.cpp:601): the candidate next/previous tab
/// stop. The `UIElement.ProcessTabStop` override callbacks (AppBar, ComboBox) are control-phase
/// work and not ported.
fn process_tab_stop_internal(
    root_state: &Rc<ContentRootState>,
    scope: Option<&Strong<DependencyObject>>,
    is_reverse: bool,
    query_only: bool,
) -> Option<Strong<DependencyObject>> {
    let root_visual = root_state.root_visual()?;
    let focused = root_state.focus_state().borrow().focused_element();
    get_tab_stop_candidate_element(
        &root_visual,
        scope,
        focused.as_ref(),
        is_reverse,
        query_only,
    )
}

/// `CFocusManager::RaiseNoFocusCandidateFoundEvent` (focusmgr.cpp:3090): raised from the
/// focused element when no navigation candidate exists; focus stays where it was. The input
/// device is `Keyboard` because this phase tracks no last input device kind.
fn raise_no_focus_candidate_found(
    root_state: &Rc<ContentRootState>,
    direction: FocusNavigationDirection,
) {
    let Some(focused) = root_state.focus_state().borrow().focused_element() else {
        return;
    };
    if !is_live_object(&focused) {
        return;
    }
    let mut args = RoutedEventArgs::new();
    args.set_payload(NoFocusCandidateFoundEventArgs::new(
        direction,
        FocusInputDeviceKind::Keyboard,
    ));
    raise_routed_event(&focused, NO_FOCUS_CANDIDATE_FOUND, &mut args);
}

/// The content root that owns the focused element, or the most recently registered root when
/// nothing is focused (WinUI's CoreWindow content-root fallback).
fn focused_root_state() -> Option<Rc<ContentRootState>> {
    let recent = crate::content_root::most_recent_root_state()?;
    if let Some(focused) = recent.focus_state().borrow().focused_element()
        && let Some(owner) = root_state_for_element(&focused)
    {
        return Some(owner);
    }
    Some(recent)
}

/// The root state a `FocusManager` navigation call operates on: the search root's content root
/// when options name one, else the focused element's root, else the most recent root.
fn navigation_root_state(
    options: Option<&FindNextElementOptions>,
) -> Option<(Rc<ContentRootState>, Option<Strong<DependencyObject>>)> {
    if let Some(scope) = options.and_then(|options| options.search_root.clone()) {
        let root_state = root_state_for_element(&scope)?;
        return Some((root_state, Some(scope)));
    }
    Some((focused_root_state()?, None))
}

/// `FocusManager.TryMoveFocus(direction)` for `Next` and `Previous` (FocusManager.cpp:192,
/// focusmgr.cpp:2522): find the tab stop candidate and move focus to it with `focus_state`.
/// `Up`/`Down`/`Left`/`Right` run the XY focus search (`focusmgr.cpp:2522-2568`).
fn try_move_focus_for_direction(
    direction: FocusNavigationDirection,
    focus_state: FocusState,
    options: Option<&FindNextElementOptions>,
    should_complete_async_operation: bool,
) -> FocusMovementResult {
    if direction == FocusNavigationDirection::Next
        || direction == FocusNavigationDirection::Previous
    {
        let Some((root_state, scope)) = navigation_root_state(options) else {
            return FocusMovementResult::default();
        };
        return try_move_focus_for_root_state(
            &root_state,
            scope.as_ref(),
            direction,
            focus_state,
            should_complete_async_operation,
        );
    }
    if !is_directional(direction) {
        return FocusMovementResult::default();
    }
    let Some((root_state, scope)) = navigation_root_state(options) else {
        return FocusMovementResult::default();
    };
    let Some(focused) = root_state.focus_state().borrow().focused_element() else {
        raise_no_focus_candidate_found(&root_state, direction);
        return FocusMovementResult::default();
    };
    let focused_bounds = crate::xy_focus::tree_walker::get_bounds_for_ranking(&focused);
    let mut xy_options = xy_focus_options(options, focused_bounds, false);
    xy_options.search_root = scope;
    try_move_focus_directional(
        &root_state,
        direction,
        focus_state,
        &xy_options,
        should_complete_async_operation,
    )
}

/// Whether `direction` is one of the XY focus directions.
fn is_directional(direction: FocusNavigationDirection) -> bool {
    matches!(
        direction,
        FocusNavigationDirection::Up
            | FocusNavigationDirection::Down
            | FocusNavigationDirection::Left
            | FocusNavigationDirection::Right
    )
}

/// Builds the XY options for one navigation call from the public options and the focused
/// element's bounds (`FocusManager.cpp:1002-1071`, `focusmgr.cpp:2655-2660`).
fn xy_focus_options(
    options: Option<&FindNextElementOptions>,
    focused_element_bounds: Rect,
    should_consider_xy_focus_keyboard_navigation: bool,
) -> XyFocusOptions {
    XyFocusOptions {
        search_root: options.and_then(|options| options.search_root.clone()),
        exclusion_rect: options.and_then(|options| options.exclusion_rect),
        focus_hint_rectangle: options.and_then(|options| options.hint_rect),
        focused_element_bounds,
        should_consider_xy_focus_keyboard_navigation,
        update_manifold: true,
        navigation_strategy_override: options.map_or(
            XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE,
            |options| options.xy_focus_navigation_strategy_override,
        ),
    }
}

/// `CFocusManager::FindNextFocus` directional branch (`focusmgr.cpp:2629-2678`): finds the XY
/// candidate for `direction` without moving focus.
fn find_directional_candidate(
    root_state: &Rc<ContentRootState>,
    direction: FocusNavigationDirection,
    options: &XyFocusOptions,
    update_manifolds: bool,
) -> Option<Strong<DependencyObject>> {
    let root_visual = root_state.root_visual()?;
    let focused = root_state.focus_state().borrow().focused_element()?;
    let mut state = root_state.focus_state().borrow_mut();
    state.xy_focus.get_next_focusable_element(
        direction,
        Some(&focused),
        &root_visual,
        update_manifolds,
        options,
    )
}

/// `CFocusManager::FindAndSetNextFocus` (`focusmgr.cpp:2522-2568`) for a directional move:
/// find the XY candidate, focus it, update the root's manifolds on success, and raise
/// `NoFocusCandidateFound` when there is none.
fn try_move_focus_directional(
    root_state: &Rc<ContentRootState>,
    direction: FocusNavigationDirection,
    focus_state: FocusState,
    options: &XyFocusOptions,
    should_complete_async_operation: bool,
) -> FocusMovementResult {
    {
        let state = root_state.focus_state().borrow();
        if state.focus_locked && !state.ignore_focus_lock {
            // `E_FOCUS_CHANGE_NOT_ALLOWED_DURING_FOCUS_CHANGING` (focusmgr.cpp:2537).
            return FocusMovementResult::default();
        }
    }
    if let Some(candidate) = find_directional_candidate(root_state, direction, options, false) {
        let mut movement = FocusMovement::new(Some(candidate.clone()), direction, focus_state);
        movement.should_complete_async_operation = should_complete_async_operation;
        let result = set_focused_element(root_state, movement);
        if result.was_moved && !result.was_canceled {
            let bounds = options
                .focus_hint_rectangle
                .unwrap_or(options.focused_element_bounds);
            let mut state = root_state.focus_state().borrow_mut();
            state.xy_focus.update_manifolds(direction, bounds, &candidate);
        }
        return result;
    }
    raise_no_focus_candidate_found(root_state, direction);
    FocusMovementResult::default()
}

/// Arrow-key directional focus (`FocusSelection.h:61-90`, `eventmgr.cpp:1389-1396`,
/// `UnoFocusInputHandler.TryHandleDirectionalFocus`): searches inside `search_root` (the
/// `XYFocusKeyboardNavigation == Enabled` scope) for a candidate in `direction` and moves focus
/// with `FocusState::Keyboard`.
pub(crate) fn try_directional_focus_in_root(
    root: &ContentRoot,
    direction: FocusNavigationDirection,
    search_root: &Strong<DependencyObject>,
) -> bool {
    let root_state = root.state();
    let Some(focused) = root_state.focus_state().borrow().focused_element() else {
        return false;
    };
    let focused_bounds = crate::xy_focus::tree_walker::get_bounds_for_ranking(&focused);
    let options = XyFocusOptions {
        search_root: Some(search_root.clone()),
        focused_element_bounds: focused_bounds,
        should_consider_xy_focus_keyboard_navigation: true,
        update_manifold: true,
        navigation_strategy_override: XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE,
        ..XyFocusOptions::new()
    };
    try_move_focus_directional(root_state, direction, FocusState::Keyboard, &options, false).was_moved
}

/// [`FocusManager::try_move_focus`] against `root` (keyboard Tab processing, plan 05-15).
pub(crate) fn try_move_focus_in_root(
    root: &ContentRoot,
    direction: FocusNavigationDirection,
    focus_state: FocusState,
) -> bool {
    if direction != FocusNavigationDirection::Next
        && direction != FocusNavigationDirection::Previous
    {
        return false;
    }
    try_move_focus_for_root_state(root.state(), None, direction, focus_state, false).was_moved
}

fn try_move_focus_for_root_state(
    root_state: &Rc<ContentRootState>,
    scope: Option<&Strong<DependencyObject>>,
    direction: FocusNavigationDirection,
    focus_state: FocusState,
    should_complete_async_operation: bool,
) -> FocusMovementResult {
    {
        let state = root_state.focus_state().borrow();
        if state.focus_locked && !state.ignore_focus_lock {
            // `E_FOCUS_CHANGE_NOT_ALLOWED_DURING_FOCUS_CHANGING` (focusmgr.cpp:2537).
            return FocusMovementResult::default();
        }
    }
    let is_reverse = direction == FocusNavigationDirection::Previous;
    if let Some(candidate) = process_tab_stop_internal(root_state, scope, is_reverse, true) {
        let mut movement = FocusMovement::new(Some(candidate), direction, focus_state);
        movement.should_complete_async_operation = should_complete_async_operation;
        return set_focused_element(root_state, movement);
    }
    raise_no_focus_candidate_found(root_state, direction);
    FocusMovementResult::default()
}
