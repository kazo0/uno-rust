//! `ScrollViewer`'s internal members used by WinUI-ported controls (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.MuxInternal.cs
//!
//! Ported: `IsInManipulation` (:31, the managed presenter's `IsInMotion`; Uno's constant-velocity
//! pan is 07-25's), `TemplatedParentHandlesScrolling` (:54, which stops keyboard scrolling), and
//! the pointer focus of `OnPointerPressed`/`OnPointerReleased` (:97-180, WinUI
//! ScrollViewer_Partial.cpp:2466-2580): a left press and release the content did not handle
//! focus the ScrollViewer (`Focus(FocusState.Pointer)`), which for the non-tab-stop Fluent
//! ScrollViewer lands on its first focusable descendant, unless focus is already inside it.
//! `m_templatedParentHandlesMouseButton` (set only by CalendarView) and
//! `m_isFocusableOnFlyoutScrollViewer` (set only by FlyoutPresenter's template ScrollViewer) have
//! no setter here: this port has no CalendarView and its FlyoutPresenter has no template
//! ScrollViewer, so both stay false as they are for every other ScrollViewer. The
//! DirectManipulation state-change handler, `BringIntoViewport` and the automation peer factory
//! belong to the selector controls that use them.

use std::ffi::c_void;

use uno_base::Weak;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_UIELEMENT_ISTABSTOP;
use uno_props::{DependencyObject, RoutedEventArgs, Value};

use crate::focus_events::FocusState;
use crate::pointer::PointerRoutedEventArgs;

use crate::scrolling::scroll_content_presenter_managed;
use crate::scrolling::scroll_viewer::{ScrollViewer, with_scroll_viewer_data};

/// `IsInManipulation` (:31).
pub(crate) fn is_in_manipulation(scroll_viewer: &DependencyObject) -> bool {
    ScrollViewer::presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_in_motion(&p))
}

/// `TemplatedParentHandlesScrolling` (:54).
pub(crate) fn templated_parent_handles_scrolling(scroll_viewer: &DependencyObject) -> bool {
    with_scroll_viewer_data(scroll_viewer, |data| data.templated_parent_handles_scrolling).unwrap_or(false)
}

/// Sets `TemplatedParentHandlesScrolling` (Selector and CalendarView set it on their template's
/// ScrollViewer).
pub(crate) fn set_templated_parent_handles_scrolling(scroll_viewer: &DependencyObject, value: bool) {
    with_scroll_viewer_data(scroll_viewer, |data| data.templated_parent_handles_scrolling = value);
}

/// `OnPointerPressed` (:97-111): remembers whether the left button went down. The press is not
/// handled, so it keeps bubbling.
pub(crate) extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else { return };
    let left = pointer_args.current_point().properties.is_left_button_pressed;
    with_scroll_viewer_data(sender, |data| data.is_pointer_left_button_pressed = left);
}

/// `OnPointerReleased` (:113-180): after a left press, an unhandled release focuses the
/// ScrollViewer "to capture key input for scrolling" and handles the release when focus moved;
/// when the ScrollViewer is not a tab stop and focus is already inside it, focus is left alone
/// and the release is handled.
pub(crate) extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let was_pressed =
        with_scroll_viewer_data(sender, |data| std::mem::take(&mut data.is_pointer_left_button_pressed)).unwrap_or(false);
    if !was_pressed {
        return;
    }
    let is_tab_stop = matches!(sender.get_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP)), Value::Bool(true));
    let is_focus_ancestor = crate::focus_manager::focused_element_for(sender)
        .is_some_and(|focused| crate::focus_manager::has_focused_element_in(sender, &focused));
    if !is_tab_stop && is_focus_ancestor {
        args.set_handled(true);
    } else if let Some(scroll_viewer) = Weak::from_ref(sender).upgrade() {
        let focused = crate::focus_manager::focus_element(&scroll_viewer, FocusState::Pointer);
        args.set_handled(focused);
    }
}
