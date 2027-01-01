//! `Microsoft.UI.Xaml.Controls.ToolTipService`: attached properties, owner tracking and the
//! automatic show/hide timers (TREE-08, D-09, D-10, D-11).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTipService_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTipService_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToolTip/ToolTipService.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToolTip/ToolTipService.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToolTip/ToolTipService.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.ToolTipService
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs
//!
//! `ToolTipService.ToolTip` converts the value to a `ToolTip` (`ConvertToToolTip`,
//! ToolTipService_Partial.cpp:535-579): a `ToolTip` is used as is, a UIElement whose parent is a
//! `ToolTip` uses that tooltip, any other value becomes a new `ToolTip` holding it (a string is
//! shown through a code-built `TextBlock`, D-11). Registering an owner hooks `PointerEntered`,
//! `PointerExited`, `PointerCaptureLost`, `PointerCanceled`, `GotFocus` and `LostFocus` on it
//! (`RegisterToolTip`, :110-221) and observes its `Visibility`/`IsEnabled` so a collapsed or
//! disabled owner closes its tooltip. Every change of the property comes here through
//! FrameworkElement's property-changed hook ([`on_tool_tip_changed`]), whoever set it: the XAML
//! loader, a style, a binding or a C host.
//!
//! **Timing (`GetInitialShowDelay`, :1731-1787).** The hover time comes from
//! `HostServices::hover_time_ms()` (WinUI reads `SPI_GETMOUSEHOVERTIME`, 400 ms fallback — the
//! deviation is recorded in `tracking/deviations/05-21-tooltip-hover-time-source.md`). Normal
//! delay is 1x for touch, 2x for mouse and keyboard; a reshow within `BETWEEN_SHOW_DELAY_MS`
//! (200 ms) of the previous tooltip closing is 0x for touch and 1.5x for mouse. All timers are
//! `DispatcherTimer`s on the dispatcher clock (D-18): nothing here reads a wall clock or the OS.
//!
//! **Close triggers.** Pointer leave, a pointer press, any key down, `LostFocus`, window
//! deactivation (root-level notifications from `input_manager.rs`), the owner leaving the live
//! tree and the owner being collapsed/disabled all cancel a pending show timer and close the
//! open tooltip. An automatic tooltip closes after the show duration (WinUI
//! `DEFAULT_SHOW_DURATION_SECONDS` = 5 s, ToolTipService_Partial.h:20).
//!
//! **Lifetime (T-05-46, T-11-06).** WinUI keeps the actual tooltip on the owner as a second
//! attached value (`ToolTipObject`). Here it is in a table by owner address, and the release
//! callback of the owner's first handler removes the entry, so the registration ends with the
//! owner. It also ends when the property is cleared or replaced, but not when the owner leaves the
//! tree. Timers are dropped when cancelled.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherTimer};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCANCELED,
    EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_TOOLTIPSERVICE_PLACEMENT, PROP_TOOLTIPSERVICE_PLACEMENTTARGET,
    PROP_TOOLTIPSERVICE_TOOLTIP, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::events::{EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn};
use uno_props::{DependencyObject, PropertyChange, PropertyChangedCallbackFn, PropertyError, Value};
use uno_types::{Point, PointF};

use crate::content_control::ContentControl;
use crate::content_root::{ContentRootState, root_state_for_element};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::focus_events::FocusState;
use crate::hit_test::{hit_test_element_point, is_hit_test_visible};
use crate::live_tree;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::text_block::TextBlock;
use crate::tool_tip::{self, InputMode, ToolTip};
use crate::ui_element::{is_self_or_ancestor, is_ui_element};

/// `BETWEEN_SHOW_DELAY_MS` (ToolTipService_Partial.h:17): the window after a tooltip closes in
/// which the next tooltip uses the shortened reshow delay.
const BETWEEN_SHOW_DELAY_MS: u64 = 200;
/// `DEFAULT_SHOW_DURATION_SECONDS` (ToolTipService_Partial.h:19): how long an automatic tooltip
/// stays open with no further input (`SPI_GETMESSAGEDURATION`'s fallback, ToolTipService_Partial.cpp:449-459).
const SHOW_DURATION_MS: u64 = 5 * 1000;
/// Clamp range for a host-supplied hover time (T-05-46, recorded in
/// `tracking/deviations/05-21-tooltip-hover-time-source.md`).
const MIN_HOVER_TIME_MS: u64 = 1;
/// Upper clamp for a host-supplied hover time.
const MAX_HOVER_TIME_MS: u64 = 10_000;

/// One `TimeSpan` tick is 100 ns.
const TICKS_PER_MILLISECOND: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimerKind {
    Open,
    Close,
}

/// Per-thread service state (`ToolTipServiceMetadata`, ToolTipService_Partial.h:36-100).
#[derive(Default)]
struct ServiceState {
    /// Every content root that has registered a tooltip on this thread (weak: the service never
    /// keeps a root alive). Pruned on each registration and used to reset thread-local state
    /// only when no previously registered root is still alive (WR-04).
    seen_roots: Vec<std::rc::Weak<ContentRootState>>,
    /// `m_tpOwner` (weak: the service never keeps an owner alive).
    owner: Option<Weak<DependencyObject>>,
    /// `m_tpContainer`.
    container: Option<Weak<DependencyObject>>,
    /// `m_tpCurrentToolTip`: the automatic tooltip the service opened.
    current_tooltip: Option<Strong<DependencyObject>>,
    /// `m_tpOpenTimer`.
    open_timer: Option<DispatcherTimer>,
    /// `m_tpCloseTimer`.
    close_timer: Option<DispatcherTimer>,
    /// `m_nestedOwners`: owners entered by the pointer, innermost first.
    nested_owners: Vec<Weak<DependencyObject>>,
    /// `m_tpLastEnterSource`.
    last_enter_source: Option<Weak<DependencyObject>>,
    /// `s_lastToolTipOpenedTime` in host milliseconds (dispatcher clock).
    last_tooltip_opened_time_ms: Option<u64>,
    /// `s_lastEnterInputMode`.
    last_enter_input_mode: InputMode,
    /// The last pointer position seen (window coordinates), used by mouse placement.
    last_pointer_point: Option<PointF>,
    /// Root visuals that already carry the service's `PointerMoved` handler.
    root_elements_with_handlers: Vec<Weak<DependencyObject>>,
    /// `s_bOpeningAutomaticToolTip`.
    opening_automatic: bool,
    /// Every open tooltip (single-open rule).
    open_tooltips: Vec<Weak<DependencyObject>>,
}

/// One registered owner: its event handler tokens and property observers.
struct Registration {
    owner: Weak<DependencyObject>,
    /// `ToolTipObject`: keeps an implicit wrapper alive while the attached property is set.
    tooltip: Strong<DependencyObject>,
    tokens: [HandlerToken; 6],
    callbacks: [(PropertyIndex, u64); 2],
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static SERVICE: ManuallyDrop<RefCell<ServiceState>> = ManuallyDrop::new(RefCell::new(ServiceState::default()));
    /// By owner address: the entry is removed before the owner's memory is freed.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static REGISTRATIONS: ManuallyDrop<RefCell<BTreeMap<usize, Registration>>> = const { ManuallyDrop::new(RefCell::new(BTreeMap::new())) };
}

/// The owner's key in [`REGISTRATIONS`], and the context of its handlers.
fn key_of(owner: &DependencyObject) -> usize {
    std::ptr::from_ref(owner).addr()
}

/// The current host time in milliseconds from the dispatcher clock (D-18), never a wall clock.
fn now_ms() -> u64 {
    DispatcherQueue::get_for_current_thread()
        .and_then(|queue| queue.now_ns())
        .map(|ns| ns / 1_000_000)
        .unwrap_or(0)
}

/// Lets go of the open tooltip and of the timers, which stop as they drop ([`HostDriver::end`]).
///
/// [`HostDriver::end`]: crate::host_driver::HostDriver::end
pub(crate) fn reset() {
    drop(SERVICE.with(|it| it.take()));
}

fn stop_timer(kind: TimerKind) {
    let timer = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        match kind {
            TimerKind::Open => state.open_timer.take(),
            TimerKind::Close => state.close_timer.take(),
        }
    });
    if let Some(timer) = timer {
        let _ = timer.stop();
    }
}

fn start_timer(kind: TimerKind, interval_ms: u64, tick: extern "C" fn(*mut c_void)) {
    stop_timer(kind);
    let timer = DispatcherTimer::new();
    timer.add_tick(tick, std::ptr::null_mut());
    let ticks = interval_ms
        .saturating_mul(TICKS_PER_MILLISECOND)
        .min(i64::MAX as u64) as i64;
    let _ = timer.set_interval(ticks);
    let _ = timer.start();
    SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        match kind {
            TimerKind::Open => state.open_timer = Some(timer),
            TimerKind::Close => state.close_timer = Some(timer),
        }
    });
}

fn start_open_timer(interval_ms: u64) {
    start_timer(TimerKind::Open, interval_ms, on_open_timer_tick);
}

fn start_close_timer() {
    start_timer(TimerKind::Close, SHOW_DURATION_MS, on_close_timer_tick);
}

/// `ToolTipService::GetInitialShowDelay` (ToolTipService_Partial.cpp:1731-1787).
fn initial_show_delay_ms(mode: InputMode, is_reshow: bool) -> u64 {
    let hover = u64::from(uno_host::services::hover_time_ms()).clamp(MIN_HOVER_TIME_MS, MAX_HOVER_TIME_MS);
    match mode {
        InputMode::Touch => {
            if is_reshow {
                0
            } else {
                hover
            }
        }
        InputMode::Mouse => {
            if is_reshow {
                hover.saturating_mul(3) / 2
            } else {
                hover.saturating_mul(2)
            }
        }
        InputMode::Keyboard => hover.saturating_mul(2),
        InputMode::None => hover,
    }
}

fn actual_tool_tip(owner: &DependencyObject) -> Option<Strong<DependencyObject>> {
    REGISTRATIONS.with(|registrations| {
        let registrations = registrations.borrow();
        registrations
            .get(&key_of(owner))
            .map(|registration| registration.tooltip.clone())
    })
}

/// The owner and tooltip behind the context of a property observer.
fn registration_of(ctx: *mut c_void) -> Option<(Strong<DependencyObject>, Strong<DependencyObject>)> {
    REGISTRATIONS.with(|registrations| {
        let registrations = registrations.borrow();
        let registration = registrations.get(&ctx.addr())?;
        Some((registration.owner.upgrade()?, registration.tooltip.clone()))
    })
}

/// The owner's handlers are released: it is being freed. (`unregister_for_owner` takes the entry
/// before it removes them.)
extern "C" fn release_registration(ctx: *mut c_void) {
    // At thread exit the table may already be gone. The entry drops after the borrow ends.
    let _entry = REGISTRATIONS.try_with(|registrations| registrations.borrow_mut().remove(&ctx.addr()));
}

/// Connects the service to the owner's content root (`EnsureHandlersAttachedToRootElement`). WinUI
/// does this when a tooltip opens (ToolTip_Partial.cpp:612), not when the owner registers, since
/// the owner can be off the tree then or move to another root later. Mouse placement and nested
/// owners need the pointer position already while the tooltip waits to open.
fn attach_to_root(owner: &Strong<DependencyObject>) {
    if let Some(root_state) = root_state_for_element(owner) {
        reset_if_new_root(&root_state);
        ensure_root_handlers(&root_state);
    }
}

fn set_last_opened_time(time_ms: u64) {
    SERVICE.with(|service| {
        service.borrow_mut().last_tooltip_opened_time_ms = Some(time_ms);
    });
}

fn remove_from_nested_owners(owner: &DependencyObject) {
    SERVICE.with(|service| {
        service.borrow_mut().nested_owners.retain(|entry| {
            entry
                .upgrade()
                .is_some_and(|current| !std::ptr::eq(&*current, owner))
        });
    });
}

fn add_to_nested_owners(owner: &Strong<DependencyObject>) {
    SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.nested_owners.retain(|entry| entry.upgrade().is_some());
        if state
            .nested_owners
            .iter()
            .any(|entry| entry.upgrade().is_some_and(|current| current.ptr_eq(owner)))
        {
            return;
        }
        // Sorted by ancestry, the highest ancestor last (ToolTipService_Partial.cpp:1021-1047).
        let mut insertion = state.nested_owners.len();
        for (index, entry) in state.nested_owners.iter().enumerate() {
            if let Some(current) = entry.upgrade()
                && is_self_or_ancestor(owner, &current)
            {
                insertion = index;
                break;
            }
        }
        state.nested_owners.insert(insertion, owner.downgrade());
    });
}

fn cleanup_owner() {
    let owner = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.container = None;
        state.last_enter_source = None;
        state.owner.take().and_then(|owner| owner.upgrade())
    });
    if let Some(owner) = owner {
        remove_from_nested_owners(&owner);
    }
}

/// `ToolTipService::CancelAutomaticToolTip` (ToolTipService_Partial.cpp:699-742).
fn cancel_automatic_tool_tip() {
    let has_current = SERVICE.with(|service| service.borrow().current_tooltip.is_some());
    if has_current {
        close_automatic_tool_tip();
    } else {
        stop_timer(TimerKind::Open);
    }
    cleanup_owner();
}

/// `ToolTipService::CloseAutomaticToolTip` (ToolTipService_Partial.cpp:494-533).
fn close_automatic_tool_tip() {
    stop_timer(TimerKind::Close);
    let current = SERVICE.with(|service| service.borrow_mut().current_tooltip.take());
    if let Some(tooltip) = current {
        let _ = ToolTip::set_is_open(&tooltip, false);
        set_last_opened_time(now_ms());
    }
}

/// Whether `tooltip`'s open popup belongs to `state` (WR-04).
fn tooltip_belongs_to_root(tooltip: &DependencyObject, state: &Rc<ContentRootState>) -> bool {
    tool_tip::root_state(tooltip).is_some_and(|root| Rc::ptr_eq(&root, state))
}

/// Closes the automatic tooltip (and its timers) and every other open tooltip that belongs to
/// `state`; input in one window never dismisses another window's tooltip (root-level dismiss
/// triggers, WR-04).
fn close_tooltips_for_root(state: &Rc<ContentRootState>) {
    let current_belongs = SERVICE.with(|service| {
        service
            .borrow()
            .current_tooltip
            .as_ref()
            .is_some_and(|tooltip| tooltip_belongs_to_root(tooltip, state))
    });
    let owner_belongs = SERVICE.with(|service| {
        service
            .borrow()
            .owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|owner| {
                root_state_for_element(&owner).is_some_and(|root| Rc::ptr_eq(&root, state))
            })
    });
    if current_belongs || owner_belongs {
        cancel_automatic_tool_tip();
    }
    let others: Vec<Strong<DependencyObject>> = SERVICE.with(|service| {
        let mut state_ref = service.borrow_mut();
        state_ref.open_tooltips.retain(|entry| entry.upgrade().is_some());
        state_ref
            .open_tooltips
            .iter()
            .filter_map(Weak::upgrade)
            .collect()
    });
    for tooltip in others {
        if tooltip_belongs_to_root(&tooltip, state) && tool_tip::is_open(&tooltip) {
            let _ = ToolTip::set_is_open(&tooltip, false);
        }
    }
}

/// `ToolTipService::OpenAutomaticToolTip` (ToolTipService_Partial.cpp:421-492) as the open
/// timer's Tick.
fn open_automatic_tool_tip() {
    stop_timer(TimerKind::Open);
    let (owner, container, mode) = SERVICE.with(|service| {
        let state = service.borrow();
        (
            state.owner.as_ref().and_then(Weak::upgrade),
            state.container.as_ref().and_then(Weak::upgrade),
            state.last_enter_input_mode,
        )
    });
    let (Some(owner), Some(container)) = (owner, container) else {
        cleanup_owner();
        return;
    };
    if !live_tree::is_live(&container) {
        cleanup_owner();
        return;
    }
    let Some(tooltip) = actual_tool_tip(&owner) else {
        cleanup_owner();
        return;
    };
    // The app opened the tooltip during the show delay: the service does not take it over.
    if tool_tip::is_open(&tooltip) {
        cleanup_owner();
        return;
    }
    tool_tip::set_input_mode(&tooltip, mode);
    SERVICE.with(|service| service.borrow_mut().opening_automatic = true);
    let _ = ToolTip::set_is_open(&tooltip, true);
    SERVICE.with(|service| service.borrow_mut().opening_automatic = false);
    if tool_tip::is_open(&tooltip) {
        SERVICE.with(|service| {
            service.borrow_mut().current_tooltip = Some(tooltip.clone());
        });
        start_close_timer();
    } else {
        cleanup_owner();
    }
}

extern "C" fn on_open_timer_tick(_ctx: *mut c_void) {
    open_automatic_tool_tip();
}

extern "C" fn on_close_timer_tick(_ctx: *mut c_void) {
    stop_timer(TimerKind::Close);
    let current = SERVICE.with(|service| service.borrow_mut().current_tooltip.take());
    if let Some(tooltip) = current {
        let _ = ToolTip::set_is_open(&tooltip, false);
        set_last_opened_time(now_ms());
    }
    cleanup_owner();
}

/// `ToolTipService::OnOwnerEnterInternal` (ToolTipService_Partial.cpp:581-665).
fn on_owner_enter_internal(
    owner: &Strong<DependencyObject>,
    source: &Strong<DependencyObject>,
    mode: InputMode,
) {
    let same_source = SERVICE.with(|service| {
        service
            .borrow()
            .last_enter_source
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|last| last.ptr_eq(source))
    });
    if same_source {
        return;
    }
    let current = SERVICE.with(|service| service.borrow().current_tooltip.clone());
    if let Some(current) = current {
        let tooltip = actual_tool_tip(owner);
        if tooltip.as_ref().is_none_or(|tooltip| !tooltip.ptr_eq(&current)) {
            close_automatic_tool_tip();
        } else {
            return;
        }
    }
    SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.owner = Some(owner.downgrade());
        state.container = Some(owner.downgrade());
        state.last_enter_source = Some(source.downgrade());
        state.last_enter_input_mode = mode;
    });
    let is_reshow = SERVICE.with(|service| service.borrow().last_tooltip_opened_time_ms)
        .is_some_and(|opened| now_ms().saturating_sub(opened) < BETWEEN_SHOW_DELAY_MS);
    let delay = initial_show_delay_ms(mode, is_reshow);
    start_open_timer(delay);
}

/// `ToolTipService::OnOwnerLeaveInternal` (ToolTipService_Partial.cpp:667-697).
fn on_owner_leave_internal(owner: &Strong<DependencyObject>) {
    let is_owner = SERVICE.with(|service| {
        service
            .borrow()
            .owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|current| current.ptr_eq(owner))
    });
    if is_owner {
        cancel_automatic_tool_tip();
    } else {
        remove_from_nested_owners(owner);
    }
    if let Some(tooltip) = actual_tool_tip(owner)
        && tool_tip::is_open(&tooltip)
    {
        let _ = ToolTip::set_is_open(&tooltip, false);
    }
}

extern "C" fn on_owner_pointer_entered(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(owner) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(tooltip) = actual_tool_tip(&owner) else {
        return;
    };
    if tool_tip::is_open(&tooltip) {
        return;
    }
    attach_to_root(&owner);
    let (device, position) = match args.payload::<PointerRoutedEventArgs>() {
        Some(pointer) => (
            pointer.pointer().device_type,
            pointer.current_point().position,
        ),
        None => (
            PointerDeviceType::Mouse,
            Point { x: 0.0, y: 0.0 },
        ),
    };
    let mode = if device == PointerDeviceType::Touch {
        InputMode::Touch
    } else {
        InputMode::Mouse
    };
    let position = PointF {
        x: position.x as f32,
        y: position.y as f32,
    };
    SERVICE.with(|service| {
        service.borrow_mut().last_pointer_point = Some(position);
    });
    // Nested owners: the innermost owner's tooltip is the one shown (Uno's frame-id drop;
    // WinUI's `lastEnterSource`). Enter events are raised leaf-first, so the inner owner is
    // already current when the ancestor's event arrives.
    let current_owner = SERVICE.with(|service| {
        service.borrow().owner.as_ref().and_then(Weak::upgrade)
    });
    if let Some(current_owner) = current_owner {
        if current_owner.ptr_eq(&owner) {
            return;
        }
        if is_self_or_ancestor(&current_owner, &owner) {
            return;
        }
    }
    add_to_nested_owners(&owner);
    on_owner_enter_internal(&owner, &owner, mode);
}

extern "C" fn on_owner_pointer_exited(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(owner) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    on_owner_leave_internal(&owner);
}

extern "C" fn on_owner_got_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(owner) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(tooltip) = actual_tool_tip(&owner) else {
        return;
    };
    if tool_tip::is_open(&tooltip) {
        return;
    }
    let focus_state = root_state_for_element(&owner)
        .map(|state| state.focus_state().borrow().real_focus_state())
        .unwrap_or(FocusState::Unfocused);
    // WinUI also shows the tooltip for a UIA-originated programmatic focus; this phase tracks
    // no UIA focus source, so only keyboard focus opens it.
    if focus_state != FocusState::Keyboard {
        return;
    }
    attach_to_root(&owner);
    on_owner_enter_internal(&owner, &owner, InputMode::Keyboard);
}

extern "C" fn on_owner_lost_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(owner) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    on_owner_leave_internal(&owner);
}

/// `FrameworkElement::NotifyOfDataContextChange` (FrameworkElement_partial.cpp:497-512): after an
/// unhandled `DataContextChanged`, the owner's `DataContext` is written to its registered tooltip,
/// over a local value or binding.
pub(crate) fn on_owner_data_context_changed(owner: &DependencyObject) {
    let Some(tooltip) = actual_tool_tip(owner) else {
        return;
    };
    let data_context = owner.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
    let _ = tooltip.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
}

/// Owner `Visibility` / `IsEnabled` changed: a collapsed or disabled owner closes its tooltip
/// and cancels a pending show (Uno `OnOwnerVisibilityChanged`, ToolTipService.cs:255-264).
extern "C" fn on_owner_property_changed(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let Some((owner, tooltip)) = registration_of(ctx) else {
        return;
    };
    let collapsed = matches!(
        owner.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1)
    );
    let disabled = crate::control::is_control(&owner)
        && matches!(
            owner.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
            Value::Bool(false)
        );
    if collapsed || disabled {
        let is_owner = SERVICE.with(|service| {
            service
                .borrow()
                .owner
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|current| current.ptr_eq(&owner))
        });
        if is_owner {
            cancel_automatic_tool_tip();
        }
        if tool_tip::is_open(&tooltip) {
            let _ = ToolTip::set_is_open(&tooltip, false);
        }
    }
}

/// `ToolTipService::OnRootVisualPointerMoved` (ToolTipService_Partial.cpp:1483-1587): tracks
/// the pointer position for mouse placement and re-enters a nested owner when the pointer
/// comes back to an ancestor after leaving a nested descendant.
extern "C" fn on_root_pointer_moved(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let (device, position) = match args.payload::<PointerRoutedEventArgs>() {
        Some(pointer) => (
            pointer.pointer().device_type,
            pointer.current_point().position,
        ),
        None => return,
    };
    let position = PointF {
        x: position.x as f32,
        y: position.y as f32,
    };
    SERVICE.with(|service| {
        service.borrow_mut().last_pointer_point = Some(position);
    });
    let owner_present = SERVICE.with(|service| {
        service
            .borrow()
            .owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some()
    });
    if owner_present {
        return;
    }
    let nested: Vec<Strong<DependencyObject>> = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.nested_owners.retain(|entry| entry.upgrade().is_some());
        state.nested_owners.iter().filter_map(Weak::upgrade).collect()
    });
    if nested.is_empty() {
        return;
    }
    for owner in &nested {
        if !live_tree::is_live(owner) || !is_hit_test_visible(owner) {
            remove_from_nested_owners(owner);
        }
    }
    let Some(root) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let hits = hit_test_element_point(
        &root,
        Point {
            x: position.x as f64,
            y: position.y as f64,
        },
        false,
    );
    for owner in nested {
        if hits.iter().any(|hit| hit.ptr_eq(&owner)) {
            let mode = if device == PointerDeviceType::Touch {
                InputMode::Touch
            } else {
                InputMode::Mouse
            };
            on_owner_enter_internal(&owner, &owner, mode);
            break;
        }
    }
}

fn ensure_root_handlers(root_state: &Rc<ContentRootState>) {
    let Some(root_visual) = root_state.root_visual() else {
        return;
    };
    let already = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state
            .root_elements_with_handlers
            .retain(|entry| entry.upgrade().is_some());
        state
            .root_elements_with_handlers
            .iter()
            .any(|entry| entry.upgrade().is_some_and(|root| root.ptr_eq(&root_visual)))
    });
    if already {
        return;
    }
    add_handler_record(
        &root_visual,
        EventIndex(EVENT_UIELEMENT_POINTERMOVED),
        on_root_pointer_moved,
        std::ptr::null_mut(),
        None,
        false,
    );
    SERVICE.with(|service| {
        service
            .borrow_mut()
            .root_elements_with_handlers
            .push(root_visual.downgrade());
    });
}

/// A content root connects to the service: drop state left by an earlier root (test threads reuse
/// the thread-local service) only when no previously registered content root is still alive. A
/// second live root keeps its own registrations and open tooltips (WR-04); dead intermediate
/// roots are pruned so they cannot discard a live root's state. The stale timers belong to the
/// previous root's dispatcher and are dropped before a reset root creates any timer, so their
/// ids cannot collide.
fn reset_if_new_root(root_state: &Rc<ContentRootState>) {
    let (is_new, other_live) = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.seen_roots.retain(|weak| weak.upgrade().is_some());
        let is_new = !state
            .seen_roots
            .iter()
            .any(|weak| weak.upgrade().is_some_and(|root| Rc::ptr_eq(&root, root_state)));
        let other_live = state
            .seen_roots
            .iter()
            .any(|weak| weak.upgrade().is_some_and(|root| !Rc::ptr_eq(&root, root_state)));
        (is_new, other_live)
    });
    if is_new && !other_live {
        SERVICE.with(|service| {
            let mut state = service.borrow_mut();
            state.open_timer.take();
            state.close_timer.take();
            state.owner = None;
            state.container = None;
            state.current_tooltip = None;
            state.nested_owners.clear();
            state.last_enter_source = None;
            state.last_tooltip_opened_time_ms = None;
            state.last_enter_input_mode = InputMode::None;
            state.last_pointer_point = None;
            state.root_elements_with_handlers.clear();
            state.opening_automatic = false;
            // The app may have opened a tooltip in this root before its first hover.
            state
                .open_tooltips
                .retain(|open| open.upgrade().is_some_and(|open| tooltip_belongs_to_root(&open, root_state)));
            state.seen_roots.clear();
        });
    }
    if is_new {
        SERVICE.with(|service| {
            service
                .borrow_mut()
                .seen_roots
                .push(Rc::downgrade(root_state));
        });
    }
}

fn convert_to_tool_tip(value: &Value) -> Strong<DependencyObject> {
    match value {
        Value::Object(object) if tool_tip::is_tool_tip(object) => object.clone(),
        Value::Object(object) if is_ui_element(object) => {
            // `ConvertToToolTip` (ToolTipService_Partial.cpp:554-567): an element parented by a
            // ToolTip uses that ToolTip.
            if let Some(parent) = object.parent()
                && tool_tip::is_tool_tip(&parent)
            {
                return parent;
            }
            let tooltip = ToolTip::create();
            let _ = ContentControl::set_content(&tooltip, value.clone());
            tooltip
        }
        // A string is shown through a code-built TextBlock (D-11: no default style/template).
        Value::Str(text) => {
            let tooltip = ToolTip::create();
            let block = TextBlock::create();
            let _ = TextBlock::set_text(&block, Value::Str(text.clone()));
            let _ = ContentControl::set_content(&tooltip, Value::Object(block));
            tooltip
        }
        other => {
            let tooltip = ToolTip::create();
            let _ = ContentControl::set_content(&tooltip, other.clone());
            tooltip
        }
    }
}

/// `RegisterToolTip` (ToolTipService_Partial.cpp:110-221) for an owner that has no registration.
fn register_tool_tip(owner: &Strong<DependencyObject>, tooltip: &Strong<DependencyObject>) {
    let key = key_of(owner);
    let ctx = std::ptr::without_provenance_mut::<c_void>(key);
    let tokens = [
        (EVENT_UIELEMENT_POINTERENTERED, on_owner_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_owner_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_owner_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCANCELED, on_owner_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_owner_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_owner_lost_focus as RoutedEventHandlerFn),
    ]
    .map(|(event, handler)| {
        // One record carries the release that ends the registration with its owner.
        let release = (event == EVENT_UIELEMENT_POINTERENTERED).then_some(release_registration as ReleaseFn);
        add_handler_record(owner, EventIndex(event), handler, ctx, release, false)
    });
    let callbacks = [
        (PROP_UIELEMENT_VISIBILITY, on_owner_property_changed as PropertyChangedCallbackFn),
        (PROP_CONTROL_ISENABLED, on_owner_property_changed as PropertyChangedCallbackFn),
    ]
    .map(|(property, callback)| {
        let index = PropertyIndex(property);
        (index, owner.register_property_changed_callback(index, callback, ctx))
    });
    let registration = Registration {
        owner: owner.downgrade(),
        tooltip: tooltip.clone(),
        tokens,
        callbacks,
    };
    let previous = REGISTRATIONS.with(|registrations| registrations.borrow_mut().insert(key, registration));
    debug_assert!(previous.is_none(), "one registration per owner");
    tool_tip::set_owner(tooltip, Some(owner));
    // Last: it writes the DataContext, so a binding in the tooltip can run app code that changes
    // the property again.
    tool_tip::set_container(tooltip, Some(owner));
}

/// Stops a pending open of `owner`'s tooltip and closes the tooltip if it is open.
fn close_for_owner(owner: &DependencyObject, tooltip: &Strong<DependencyObject>) {
    let is_owner = SERVICE.with(|service| {
        let service = service.borrow();
        service
            .owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|current| std::ptr::eq(&*current, owner))
    });
    if is_owner {
        cancel_automatic_tool_tip();
    }
    remove_from_nested_owners(owner);
    if tool_tip::is_open(tooltip) {
        let _ = ToolTip::set_is_open(tooltip, false);
    }
}

/// `UnregisterToolTip` (ToolTipService_Partial.cpp:251-300).
fn unregister_for_owner(owner: &DependencyObject) {
    let removed = REGISTRATIONS.with(|registrations| registrations.borrow_mut().remove(&key_of(owner)));
    let Some(registration) = removed else {
        return;
    };
    for token in registration.tokens {
        let _ = remove_handler_record(owner, token);
    }
    for (property, token) in registration.callbacks {
        owner.unregister_property_changed_callback(property, token);
    }
    tool_tip::set_owner(&registration.tooltip, None);
    tool_tip::set_container(&registration.tooltip, None);
    close_for_owner(owner, &registration.tooltip);
}

/// `ToolTipService::OnToolTipChanged` (ToolTipService_Partial.cpp:1608-1630): the owner's
/// `ToolTipService.ToolTip` changed from `old` to `new`. FrameworkElement's property-changed hook
/// calls it, so other objects keep the value without a registration.
pub(crate) fn on_tool_tip_changed(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    if !matches!(old, Value::Null) {
        unregister_for_owner(owner);
    }
    // A Closed handler of the old tooltip (or other app code that runs in here) may have changed
    // the value: the change that runs last wins, and it has registered its own tooltip.
    let superseded = || actual_tool_tip(owner).is_some() || get_tool_tip(owner) != *new;
    if matches!(new, Value::Null) || superseded() {
        return;
    }
    let tooltip = convert_to_tool_tip(new);
    if !superseded() {
        register_tool_tip(owner, &tooltip);
    }
}

/// `ToolTipService.SetToolTip` attached property. The change registers the owner
/// ([`on_tool_tip_changed`]).
pub fn set_tool_tip(element: &Strong<DependencyObject>, value: Value) -> Result<(), PropertyError> {
    element.set_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP), value)
}

/// `ToolTipService.GetToolTip` attached property: the value set on `element` (the original
/// string, element or `ToolTip`, `Value::Null` when unset).
pub fn get_tool_tip(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP))
}

/// The `ToolTip` registered for `element` (`ToolTipService::GetActualToolTipObjectStatic`,
/// ToolTipService_Partial.cpp:302-320; Uno's internal `GetActualToolTipObject`): the explicit
/// `ToolTip`, or the wrapper created for a string or UIElement value.
pub fn get_actual_tool_tip(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    actual_tool_tip(element)
}

/// `ToolTipService.SetPlacement` attached property.
pub fn set_placement(element: &DependencyObject, placement: i64) -> Result<(), PropertyError> {
    element.set_value(
        PropertyIndex(PROP_TOOLTIPSERVICE_PLACEMENT),
        Value::Enum(placement),
    )
}

/// `ToolTipService.GetPlacement` attached property (default `Top`).
pub fn get_placement(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_TOOLTIPSERVICE_PLACEMENT)) {
        Value::Enum(value) => value,
        _ => tool_tip::PLACEMENT_TOP,
    }
}

/// `ToolTipService.SetPlacementTarget` attached property.
pub fn set_placement_target(
    element: &DependencyObject,
    target: Option<&Strong<DependencyObject>>,
) -> Result<(), PropertyError> {
    match target {
        Some(target) => element.set_value(
            PropertyIndex(PROP_TOOLTIPSERVICE_PLACEMENTTARGET),
            Value::Object(target.clone()),
        ),
        None => element.clear_value(PropertyIndex(PROP_TOOLTIPSERVICE_PLACEMENTTARGET)),
    }
}

/// `ToolTipService.GetPlacementTarget` attached property.
pub fn get_placement_target(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_TOOLTIPSERVICE_PLACEMENTTARGET)) {
        Value::Object(target) if is_ui_element(&target) => Some(target),
        _ => None,
    }
}

/// Whether an automatic tooltip is being opened right now (`s_bOpeningAutomaticToolTip`).
pub(crate) fn is_opening_automatic() -> bool {
    SERVICE.with(|service| service.borrow().opening_automatic)
}

/// The container of the pending/open automatic tooltip (the element the tooltip is set on).
pub(crate) fn current_container() -> Option<Strong<DependencyObject>> {
    SERVICE.with(|service| {
        service.borrow().container.as_ref().and_then(Weak::upgrade)
    })
}

/// The last pointer position seen, in window coordinates.
pub(crate) fn last_pointer_point() -> Option<PointF> {
    SERVICE.with(|service| service.borrow().last_pointer_point)
}

/// Called before a tooltip opens: at most one tooltip is open at a time, so every other open
/// tooltip closes first.
pub(crate) fn before_tool_tip_opened(tooltip: &Strong<DependencyObject>) {
    let others: Vec<Strong<DependencyObject>> = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.open_tooltips.retain(|entry| entry.upgrade().is_some());
        state
            .open_tooltips
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|open| !open.ptr_eq(tooltip))
            .collect()
    });
    for other in others {
        if tool_tip::is_open(&other) {
            let _ = ToolTip::set_is_open(&other, false);
        }
    }
}

/// Records an open tooltip for the single-open rule.
pub(crate) fn on_tool_tip_opened(tooltip: &Strong<DependencyObject>, _automatic: bool) {
    SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        state.open_tooltips.retain(|entry| {
            entry
                .upgrade()
                .is_some_and(|open| !open.ptr_eq(tooltip))
        });
        state.open_tooltips.push(tooltip.downgrade());
    });
}

/// Removes a closed tooltip from the open list.
pub(crate) fn on_tool_tip_closed(tooltip: &DependencyObject) {
    SERVICE.with(|service| {
        service.borrow_mut().open_tooltips.retain(|entry| {
            entry
                .upgrade()
                .is_some_and(|open| !std::ptr::eq(&*open, tooltip))
        });
    });
}

/// The service opened `tooltip` automatically and the tooltip closed (whichever path): let go
/// of it and its timers (WinUI `ToolTip::OnIsOpenChanged` clearing `m_tpCurrentToolTip`).
pub(crate) fn on_automatic_tool_tip_closed(tooltip: &Strong<DependencyObject>) {
    let was_current = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        let was_current = state
            .current_tooltip
            .as_ref()
            .is_some_and(|current| current.ptr_eq(tooltip));
        if was_current {
            state.current_tooltip = None;
        }
        was_current
    });
    if was_current {
        stop_timer(TimerKind::Close);
        stop_timer(TimerKind::Open);
        cleanup_owner();
    }
}

/// `RemoveAutomaticStatusFromOpenToolTip`'s service side (ToolTip_Partial.cpp:2168-2186): stops
/// the close timer and forgets `tooltip` as the current automatic tooltip and its container.
pub(crate) fn release_automatic_tool_tip(tooltip: &Strong<DependencyObject>) {
    let was_current = SERVICE.with(|service| {
        let mut state = service.borrow_mut();
        let was_current = state.current_tooltip.as_ref().is_some_and(|current| current.ptr_eq(tooltip));
        if was_current {
            state.current_tooltip = None;
            state.container = None;
            state.last_enter_source = None;
        }
        was_current
    });
    if was_current {
        stop_timer(TimerKind::Close);
    }
}

/// Root-level pointer press notification (`input_manager.rs`): closes this root's open tooltip
/// and cancels its pending show timer.
pub(crate) fn on_root_pointer_pressed(state: &Rc<ContentRootState>) {
    close_tooltips_for_root(state);
}

/// Root-level key down notification (`input_manager.rs`): closes this root's open tooltip and
/// cancels its pending show timer.
pub(crate) fn on_root_key_down(state: &Rc<ContentRootState>) {
    close_tooltips_for_root(state);
}

/// Window deactivated: closes this root's open tooltip and cancels its pending show timer.
pub(crate) fn on_root_deactivated(state: &Rc<ContentRootState>) {
    close_tooltips_for_root(state);
}

/// An element left the live tree (`live_tree::leave` calls this for every element of the leaving
/// subtree): a tooltip owner stops its timer and closes its tooltip (Uno `OnOwnerUnloaded`,
/// ToolTipService.cs:289-309). The registration stays for the owner's next stay in the tree: only
/// `OnToolTipChanged` ends it in WinUI.
pub(crate) fn on_element_leaving(leaving: &DependencyObject) {
    if let Some(tooltip) = actual_tool_tip(leaving) {
        close_for_owner(leaving, &tooltip);
    }
}
