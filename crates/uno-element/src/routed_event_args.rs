//! `Microsoft.UI.Xaml.RoutedEventArgs`: the payload a routed event carries along its route
//! (TREE-03).
//!
//! `RoutedEventArgs` and `SizeChangedEventArgs` moved to `uno_props::events` in Phase 4 plan
//! 04-01 (F-7); re-exported here so `uno_element::routed_event_args` and the crate-root
//! exports keep the same paths. Event-specific payloads defined here ride in
//! [`RoutedEventArgs::payload`].

pub use uno_props::events::{RoutedEventArgs, SizeChangedEventArgs};
use uno_types::Rect;

/// `Microsoft.UI.Xaml.EffectiveViewportChangedEventArgs` (`EffectiveViewportChangedEventArgs.h`):
/// the payload of `FrameworkElement.EffectiveViewportChanged`, carried in
/// [`RoutedEventArgs::payload`]. Rects are in the element's own coordinate space; an empty
/// effective viewport is `(inf, inf, -inf, -inf)`, as WinUI reports it.
///
/// The `Default` value (all zero) is WinUI's initial value of the element's internal
/// `EffectiveViewport`/`MaxViewport`/`BringIntoViewDistance*` properties, which the pass
/// compares against.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectiveViewportChangedEventArgs {
    /// `EffectiveViewport`: the visible part of the element's viewports, in element space.
    pub effective_viewport: Rect,
    /// `MaxViewport`: the largest rect the element could be shown in, in element space.
    pub max_viewport: Rect,
    /// `BringIntoViewDistanceX`: how far the element must move horizontally to be in view.
    pub bring_into_view_distance_x: f64,
    /// `BringIntoViewDistanceY`: how far the element must move vertically to be in view.
    pub bring_into_view_distance_y: f64,
}
