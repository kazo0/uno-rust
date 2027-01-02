//! Raises `ContextRequested` for the pointer and the keyboard, and opens the `ContextFlyout` of
//! the element that hears it.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContextMenuProcessor.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp (OnContextRequested)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContextMenuProcessor.cs

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherTimer;
use uno_input::gesture_recognizer::HoldingState;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_CONTEXTCANCELED, EVENT_UIELEMENT_CONTEXTREQUESTED,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    PROP_UIELEMENT_CANDRAG, PROP_UIELEMENT_CONTEXTFLYOUT, TYPE_GRIDVIEWITEM, TYPE_LISTVIEWBASE,
    TYPE_LISTVIEWITEM, TYPE_SCROLLVIEWER, TYPE_TEXTBLOCK,
};
use uno_props::events::{EventIndex, RoutedEventArgs, invoke_handlers};
use uno_props::{BaseSource, DependencyObject, PropertyError, Value};
use uno_types::{Point, PointF};

use crate::content_root::ContentRootState;
use crate::event_manager::raise_routed_event;
use crate::flyout_base::FlyoutBase;
use crate::flyout_show_options::FlyoutShowOptions;
use crate::focus_events::FocusState;
use crate::gesture_events::ContextRequestedEventArgs;
use crate::hit_test::is_hit_test_visible;
use crate::items_control::ItemsControl;
use crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use crate::live_tree::{is_live, is_live_object};
use crate::selectors::list_view_base::ListViewBase;
use crate::selectors::selector_item;
use crate::text_editing::text_selection;
use crate::ui_element::is_ui_element;
use crate::{popup, popup_root};

/// `FlyoutShowMode.Standard`.
const SHOW_MODE_STANDARD: i64 = 1;
/// `CONTEXT_REQUEST_ON_HOLD_DELAY_MSEC` (500 ms), in 100 ns ticks.
const HOLD_DELAY_TICKS: i64 = 500 * 10_000;
const VIRTUAL_KEY_APPLICATION: u32 = 0x5D;
const VIRTUAL_KEY_F10: u32 = 0x79;
const VIRTUAL_KEY_GAMEPAD_MENU: u32 = 0xCF;

/// `ProcessContextRequestOnKeyboardInput` (ContextMenuProcessor.cpp:28-44): Shift+F10, the menu
/// key and the gamepad's menu button.
pub(crate) fn process_key_down(source: &Strong<DependencyObject>, key: u32, modifiers: u32) {
    if (key == VIRTUAL_KEY_F10 && modifiers & VIRTUAL_KEY_MODIFIER_SHIFT != 0)
        || key == VIRTUAL_KEY_APPLICATION
        || key == VIRTUAL_KEY_GAMEPAD_MENU
    {
        raise_context_requested(source, None, None);
    }
}

/// `RaiseContextRequestedEvent` (ContextMenuProcessor.cpp:46-76). `point` is the window position,
/// or `None` for WinUI's `(-1, -1)`. Returns whether the request was handled.
///
/// Each element on the route shows its `ContextFlyout` before its own handlers run, unless an
/// element below it handled the request. An element that cannot be hit is skipped
/// (`bIgnoreVisibility` is false, eventmgr.cpp:1361-1366). No borrow is held here: a handler may
/// change the tree.
pub(crate) fn raise_context_requested(
    source: &Strong<DependencyObject>,
    original_source: Option<Strong<DependencyObject>>,
    point: Option<Point>,
) -> bool {
    // An earlier handler of the same input may have removed the element.
    if !is_live_object(source) {
        return false;
    }
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(original_source.unwrap_or_else(|| source.clone())));
    args.set_payload(ContextRequestedEventArgs::new(point));
    let mut current = Some(source.clone());
    while let Some(element) = current {
        if is_ui_element(&element) && is_hit_test_visible(&element) {
            if !args.handled() {
                on_context_requested(&element, &mut args);
            }
            let event = EventIndex(EVENT_UIELEMENT_CONTEXTREQUESTED);
            invoke_handlers(&element, event, &mut args);
        }
        current = element.parent();
    }
    args.handled()
}

/// The request of a hold that waits, because the finger can still start a drag or a pan.
pub(crate) struct DelayedRequest {
    timer: DispatcherTimer,
    source: Weak<DependencyObject>,
    original_source: Weak<DependencyObject>,
    point: Point,
}

thread_local! {
    // ponytail: one hold per thread, not per window as in WinUI. Only fingers on two windows at
    // the same time see the difference; move both to `GestureRootState` if that matters.
    // Thread end: a timer and weak references go. A timer asks for its table with `try_with`.
    static DELAYED: RefCell<Option<DelayedRequest>> = const { RefCell::new(None) };
    /// `m_isContextMenuOnHolding`: the request of the current hold was handled.
    static ANSWERED: Cell<bool> = const { Cell::new(false) };
}

/// The live tree consults this table on leave, even for an element with no entry.
pub(crate) fn can_leave_tree() -> bool {
    DELAYED.try_with(|_| ()).is_ok()
}

/// The context request of a touch hold, after `Holding` was raised (InputServices.cpp:2433-2459).
/// `contact` is the element under the finger, unless an element has captured the finger.
pub(crate) fn on_holding(
    root_state: &ContentRootState,
    contact: Option<Strong<DependencyObject>>,
    source: &Strong<DependencyObject>,
    original_source: Option<Strong<DependencyObject>>,
    point: Point,
    state: HoldingState,
) {
    match state {
        HoldingState::Started => {
            // Uno ContextMenuProcessor.cs:116-118: a new hold replaces the delayed one.
            stop_delayed_request();
            ANSWERED.set(false);
            let original_source = original_source.unwrap_or_else(|| source.clone());
            if is_draggable_or_pannable(source) {
                delay_request(source, &original_source, point);
            } else {
                raise_on_holding(source, original_source, point);
            }
        }
        HoldingState::Completed => ANSWERED.set(false),
        // The finger moved on. WinUI and Uno stop the delayed request when a drag or a pan
        // starts (PointerInputProcessor.cpp:430-438, UIElement.Pointers.cs:974).
        HoldingState::Canceled => {
            stop_delayed_request();
            if ANSWERED.replace(false)
                && let Some(contact) = contact
            {
                cancel_context(root_state, &contact);
            }
        }
    }
}

/// The finger moved on after its hold was answered (PointerInputProcessor.cpp:471-509): this
/// closes the menu, or tells the app when there is none.
fn cancel_context(root_state: &ContentRootState, contact: &Strong<DependencyObject>) {
    let mut current = Some(contact.clone());
    while let Some(element) = current {
        if popup_root::is_popup_root(&element) || popup::is_popup(&element) {
            popup_root::close_topmost_light_dismiss(root_state, FocusState::Pointer);
            return;
        }
        current = element.parent();
    }
    let event = EventIndex(EVENT_UIELEMENT_CONTEXTCANCELED);
    raise_routed_event(contact, event, &mut RoutedEventArgs::new());
}

fn raise_on_holding(
    source: &Strong<DependencyObject>,
    original_source: Strong<DependencyObject>,
    point: Point,
) {
    if raise_context_requested(source, Some(original_source), Some(point)) {
        ANSWERED.set(true);
    }
}

/// `ProcessContextRequestOnHoldingGesture` (ContextMenuProcessor.cpp:78-113), the delayed branch.
fn delay_request(
    source: &Strong<DependencyObject>,
    original_source: &Strong<DependencyObject>,
    point: Point,
) {
    let timer = DispatcherTimer::new();
    timer.add_tick(on_delay_elapsed, std::ptr::null_mut());
    // An error means no dispatcher on this thread: the hold itself could not have started.
    let _ = timer.set_interval(HOLD_DELAY_TICKS);
    let _ = timer.start();
    let request = DelayedRequest {
        timer,
        source: source.downgrade(),
        original_source: original_source.downgrade(),
        point,
    };
    DELAYED.with(|delayed| delayed.replace(Some(request)));
}

/// `OnContextRequestOnHoldingTimeout` (ContextMenuProcessor.cpp:115-135).
extern "C" fn on_delay_elapsed(_ctx: *mut c_void) {
    let Some(request) = stop_delayed_request() else {
        return;
    };
    if let Some(source) = request.source.upgrade() {
        let original_source = request.original_source.upgrade();
        let original_source = original_source.unwrap_or_else(|| source.clone());
        raise_on_holding(&source, original_source, request.point);
    }
}

/// Uno `StopContextMenuTimer` (ContextMenuProcessor.cs:182-190): any press, release or cancel ends
/// the wait (PointerInputProcessor.cpp:430-438, 540-548, 618-626).
pub(crate) fn stop_delayed_request() -> Option<DelayedRequest> {
    let request = DELAYED.with(|delayed| delayed.borrow_mut().take())?;
    let _ = request.timer.stop();
    Some(request)
}

/// Stops the delayed request of an element that leaves the tree.
pub(crate) fn on_element_left_tree(element: &DependencyObject) {
    let is_source = DELAYED.with(|delayed| {
        let delayed = delayed.borrow();
        let source = delayed
            .as_ref()
            .and_then(|request| request.source.upgrade());
        source.is_some_and(|source| std::ptr::eq(&*source, element))
    });
    if is_source {
        stop_delayed_request();
    }
}

/// `UIElement::IsDraggableOrPannable` (UIElement_Partial.cpp:3028-3055).
fn is_draggable_or_pannable(element: &Strong<DependencyObject>) -> bool {
    let mut current = Some(element.clone());
    while let Some(element) = current {
        let answer = if is_a(&element, TYPE_SCROLLVIEWER) {
            can_pan(&element)
        } else if is_a(&element, TYPE_LISTVIEWBASE) {
            // `GetIsDragEnabled` (ListViewBase_Partial_Reorder.cpp:1600).
            ListViewBase::can_drag_items(&element)
                || (ListViewBase::can_reorder_items(&element)
                    && !ItemsControl::is_grouping(&element))
        } else {
            is_ui_element(&element)
                && element.get_value(PropertyIndex(PROP_UIELEMENT_CANDRAG)) == Value::Bool(true)
        };
        if answer {
            return true;
        }
        current = element.parent();
    }
    false
}

/// `ScrollViewer::IsDraggableOrPannableImpl` (ScrollViewer_Partial.cpp:16109-16121).
fn can_pan(viewer: &DependencyObject) -> bool {
    // `ScrollBarVisibility.Disabled` and `ScrollMode.Disabled` are both 0.
    let enabled = |property| viewer.get_value(PropertyIndex(property)) != Value::Enum(0);
    (enabled(PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY)
        && enabled(PROP_SCROLLVIEWER_VERTICALSCROLLMODE))
        || (enabled(PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY)
            && enabled(PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE))
}

/// `CUIElement::OnContextRequested` (uielement.cpp:12516-12522), the class handler.
fn on_context_requested(element: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    if is_a(element, TYPE_TEXTBLOCK) {
        if text_selection::is_text_selection_enabled(element) {
            return text_selection::on_context_requested(element, args);
        }
        // uielement.cpp:12564-12569: the default menu is only for text that can be selected.
        // The check comes first, because reading the default creates the menu.
        let property = PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT);
        if element.base_value_source(property) == BaseSource::Default {
            return;
        }
    }
    if is_a(element, TYPE_LISTVIEWITEM) || is_a(element, TYPE_GRIDVIEWITEM) {
        return selector_item::on_context_requested(element, args);
    }
    show_context_flyout(element, element, args);
}

/// `CUIElement::OnContextRequestedCore` (uielement.cpp:12527-12605): shows the `ContextFlyout`
/// of `flyout_owner` on `target` and marks the request handled.
pub(crate) fn show_context_flyout(
    target: &Strong<DependencyObject>,
    flyout_owner: &Strong<DependencyObject>,
    args: &mut RoutedEventArgs,
) {
    // A flyout does not open on an element that is not in the tree.
    if !is_live(target) {
        return;
    }
    let flyout = match flyout_owner.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) {
        Value::Object(flyout) if FlyoutBase::is_flyout_base(&flyout) => flyout,
        _ => return,
    };
    if show_for_request(&flyout, target, args).is_ok() {
        args.set_handled(true);
    }
}

/// Shows `flyout` on `target`, at the position of the context request. A request of the keyboard
/// has none: a text editor then gives the place of its caret (UIElement.ContextRequested.cs).
pub(crate) fn show_for_request(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    args: &RoutedEventArgs,
) -> Result<(), PropertyError> {
    let point = args
        .payload::<ContextRequestedEventArgs>()
        .and_then(|request| request.try_get_position(Some(target)))
        .map(|point| PointF { x: point.x as f32, y: point.y as f32 })
        .or_else(|| crate::text_editing::context_menu_show_position(target));
    match point {
        Some(position) => show_at_point(flyout, target, position),
        None => FlyoutBase::show_at(flyout, target),
    }
}

fn show_at_point(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    position: PointF,
) -> Result<(), PropertyError> {
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(position))?;
    FlyoutShowOptions::set_show_mode(&options, SHOW_MODE_STANDARD)?;
    FlyoutBase::show_at_with_options(flyout, Some(target), Some(&options))
}

fn is_a(element: &DependencyObject, ty: u32) -> bool {
    is_assignable_from(TypeIndex(ty), element.type_index())
}
