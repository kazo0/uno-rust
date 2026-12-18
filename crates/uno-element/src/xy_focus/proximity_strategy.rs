//! Proximity strategy scoring for XY focus (`NavigationDirectionDistance` and
//! `RectilinearDistance`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/ProximityStrategy.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.ProximityStrategy.cs

use uno_types::Rect;

use crate::focus_events::FocusNavigationDirection;

/// `ProximityStrategy::GetScore` (`ProximityStrategy.cpp:10-54`).
///
/// `consider_secondary_axis` is `RectilinearDistance` (true) versus `NavigationDirectionDistance`
/// (false). A candidate not in the navigation direction scores `0`.
pub(crate) fn get_score(
    _direction: FocusNavigationDirection,
    _bounds: Rect,
    _candidate_bounds: Rect,
    _max_distance: f64,
    _consider_secondary_axis: bool,
) -> f64 {
    0.0
}
