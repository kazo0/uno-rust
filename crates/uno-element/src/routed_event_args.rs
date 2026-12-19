//! `Microsoft.UI.Xaml.RoutedEventArgs`: the payload a routed event carries along its route
//! (TREE-03).
//!
//! `RoutedEventArgs` and `SizeChangedEventArgs` moved to `uno_props::events` in Phase 4 plan
//! 04-01 (F-7); re-exported here so `uno_element::routed_event_args` and the crate-root
//! exports keep the same paths. Event-specific payloads defined here ride in
//! [`RoutedEventArgs::payload`].

pub use uno_props::events::{RoutedEventArgs, SizeChangedEventArgs};
use uno_base::Strong;
use uno_props::DependencyObject;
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

/// `Microsoft.UI.Xaml.BringIntoViewOptions` (`BringIntoViewOptions_Partial.cpp`): the options of
/// `UIElement::start_bring_into_view_with_options`. The defaults are WinUI's: animation on,
/// alignment ratios unset (NaN), offsets 0, and no target rect (the element's render bounds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BringIntoViewOptions {
    /// `AnimationDesired`.
    pub animation_desired: bool,
    /// `HorizontalAlignmentRatio`: NaN (unset) or clamped to `[0, 1]`.
    pub horizontal_alignment_ratio: f64,
    /// `VerticalAlignmentRatio`: NaN (unset) or clamped to `[0, 1]`.
    pub vertical_alignment_ratio: f64,
    /// `HorizontalOffset`: must be finite (`put_HorizontalOffsetImpl` returns `E_INVALIDARG`).
    pub horizontal_offset: f64,
    /// `VerticalOffset`: must be finite.
    pub vertical_offset: f64,
    /// `TargetRect`, in the element's space; `None` brings the whole element into view.
    pub target_rect: Option<Rect>,
}

impl Default for BringIntoViewOptions {
    fn default() -> Self {
        BringIntoViewOptions {
            animation_desired: true,
            horizontal_alignment_ratio: f64::NAN,
            vertical_alignment_ratio: f64::NAN,
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            target_rect: None,
        }
    }
}

/// `Microsoft.UI.Xaml.BringIntoViewRequestedEventArgs` (`BringIntoViewRequestedEventArgs.cpp`):
/// the payload of `UIElement.BringIntoViewRequested`, carried in [`RoutedEventArgs::payload`].
/// `Handled` is the routed args' own flag. A scroller on the route retargets the request to
/// itself, so above it `target_element` is the scroller and `target_rect` is in its space.
#[derive(Clone)]
pub struct BringIntoViewRequestedEventArgs {
    /// `TargetElement`: the element whose `target_rect` should be brought into view.
    pub target_element: Strong<DependencyObject>,
    /// `TargetRect`, in `target_element`'s space.
    pub target_rect: Rect,
    /// `AnimationDesired`.
    pub animation_desired: bool,
    /// `HorizontalAlignmentRatio` (NaN when unset).
    pub horizontal_alignment_ratio: f64,
    /// `VerticalAlignmentRatio` (NaN when unset).
    pub vertical_alignment_ratio: f64,
    /// `HorizontalOffset`.
    pub horizontal_offset: f64,
    /// `VerticalOffset`.
    pub vertical_offset: f64,
    /// Whether the request came from a focus change (`InputManager.NotifyFocusChanged`); a
    /// ScrollViewer's `BringIntoViewOnFocusChange` can suppress those. Not a public WinUI
    /// member: WinUI carries the same distinction on the core args as `ForceIntoView`/the
    /// focus bring-into-view handler.
    pub from_focus: bool,
}
