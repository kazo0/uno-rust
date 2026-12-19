//! `ScrollViewer`'s internal members used by WinUI-ported controls (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.MuxInternal.cs
//!
//! Ported: `IsInManipulation` (:31, the managed presenter's `IsInMotion`; Uno's constant-velocity
//! pan is 07-25's), and `TemplatedParentHandlesScrolling`
//! (:54, which stops keyboard scrolling). The pointer-press focus handling, the
//! DirectManipulation state-change handler, `BringIntoViewport` and the automation peer factory
//! belong to 07-18 (focus, BringIntoView, peer) and the selector controls that use them.

use uno_props::DependencyObject;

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
