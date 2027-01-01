//! Writes down the four events of a ScrollViewer in their order (13-07).

// Each test file uses only what it needs.
#![allow(dead_code)]

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::{
    ScrollViewer, ScrollViewerView, ScrollViewerViewChangedEventArgs, ScrollViewerViewChangingEventArgs,
};
use uno_element::{EventIndex, RoutedEventArgs, UIElement};
use uno_meta::tables::{
    EVENT_SCROLLVIEWER_DIRECTMANIPULATIONCOMPLETED, EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED,
    EVENT_SCROLLVIEWER_VIEWCHANGED, EVENT_SCROLLVIEWER_VIEWCHANGING,
};
use uno_props::DependencyObject;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewEvent {
    Started,
    /// The args, and the view that the ScrollViewer has in the handler.
    Changing(ScrollViewerViewChangingEventArgs, ScrollViewerView),
    /// The view that the ScrollViewer has in the handler, and `IsIntermediate`.
    Changed(ScrollViewerView, bool),
    Completed,
}

thread_local! {
    static EVENTS: RefCell<Vec<(usize, ViewEvent)>> = const { RefCell::new(Vec::new()) };
}

/// What the properties of the ScrollViewer say.
pub fn view(sv: &DependencyObject) -> ScrollViewerView {
    ScrollViewerView {
        horizontal_offset: ScrollViewer::horizontal_offset(sv),
        vertical_offset: ScrollViewer::vertical_offset(sv),
        zoom_factor: ScrollViewer::zoom_factor(sv),
    }
}

fn push(sender: &DependencyObject, event: ViewEvent) {
    EVENTS.with_borrow_mut(|events| events.push((std::ptr::from_ref(sender) as usize, event)));
}

extern "C" fn on_started(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    push(sender, ViewEvent::Started);
}

extern "C" fn on_changing(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let args = *args.payload::<ScrollViewerViewChangingEventArgs>().expect("ViewChanging args");
    push(sender, ViewEvent::Changing(args, view(sender)));
}

extern "C" fn on_changed(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let is_intermediate = args.payload::<ScrollViewerViewChangedEventArgs>().expect("ViewChanged args").is_intermediate;
    push(sender, ViewEvent::Changed(view(sender), is_intermediate));
}

extern "C" fn on_completed(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    push(sender, ViewEvent::Completed);
}

/// Writes the events of `sv` down from now on.
pub fn watch(sv: &Strong<DependencyObject>) {
    type Handler = extern "C" fn(*mut c_void, &DependencyObject, &mut RoutedEventArgs);
    EVENTS.take();
    for (event, handler) in [
        (EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED, on_started as Handler),
        (EVENT_SCROLLVIEWER_VIEWCHANGING, on_changing),
        (EVENT_SCROLLVIEWER_VIEWCHANGED, on_changed),
        (EVENT_SCROLLVIEWER_DIRECTMANIPULATIONCOMPLETED, on_completed),
    ] {
        UIElement::add_handler(sv, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
}

/// The events of `sv` since [`watch`] or the last call, as they came.
pub fn take_unchecked(sv: &Strong<DependencyObject>) -> Vec<ViewEvent> {
    let sender = std::ptr::from_ref::<DependencyObject>(sv) as usize;
    let (own, others): (Vec<_>, Vec<_>) = EVENTS.take().into_iter().partition(|(from, _)| *from == sender);
    EVENTS.set(others);
    own.into_iter().map(|(_, event)| event).collect()
}

/// [`take_unchecked`] with a look at the values. In ViewChanging the properties still have another
/// view than the next one, and in ViewChanged the one that ViewChanging named.
#[track_caller]
pub fn take(sv: &Strong<DependencyObject>) -> Vec<ViewEvent> {
    let own = take_unchecked(sv);
    let mut next = None;
    for event in &own {
        match event {
            ViewEvent::Changing(args, now) => {
                assert_ne!(*now, args.next_view, "ViewChanging comes too late: {own:?}");
                next = Some(args.next_view);
            }
            ViewEvent::Changed(now, _) => {
                assert!(next.is_none_or(|next| next == *now), "ViewChanging named another view: {own:?}");
            }
            _ => {}
        }
    }
    own
}

/// Undoes a [`take`].
pub fn put_back(sv: &Strong<DependencyObject>, events: &[ViewEvent]) {
    for event in events {
        push(sv, *event);
    }
}

/// The order in letters: `S`tarted, view is chan`g`ing, `i`ntermediate ViewChanged, `F`inal
/// ViewChanged, `C`ompleted.
pub fn order(events: &[ViewEvent]) -> String {
    events
        .iter()
        .map(|event| match event {
            ViewEvent::Started => 'S',
            ViewEvent::Changing(..) => 'g',
            ViewEvent::Changed(_, true) => 'i',
            ViewEvent::Changed(_, false) => 'F',
            ViewEvent::Completed => 'C',
        })
        .collect()
}

/// The args of each ViewChanging.
pub fn changing(events: &[ViewEvent]) -> Vec<ScrollViewerViewChangingEventArgs> {
    events
        .iter()
        .filter_map(|event| match event {
            ViewEvent::Changing(args, _) => Some(*args),
            _ => None,
        })
        .collect()
}

/// The order with one ViewChanging for each ViewChanged: movements without a frame between them share one
/// intermediate ViewChanged.
pub fn coalesced(order: &str) -> String {
    let mut order: Vec<char> = order.chars().collect();
    order.dedup_by(|now, last| *now == 'g' && *last == 'g');
    order.into_iter().collect()
}

/// Whether `order` is one gesture whose content moved, with a ViewChanged after each ViewChanging. The
/// last movement and the end may share theirs.
pub fn is_one_gesture(order: &str) -> bool {
    order
        .strip_prefix('S')
        .and_then(|rest| rest.strip_suffix("FC"))
        .map(|moves| moves.strip_suffix('g').unwrap_or(moves))
        .is_some_and(|moves| moves.replace("gi", "").is_empty())
}
