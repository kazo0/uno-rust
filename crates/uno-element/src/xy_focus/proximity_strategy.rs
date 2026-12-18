//! Proximity strategy scoring for XY focus (`NavigationDirectionDistance` and
//! `RectilinearDistance`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/ProximityStrategy.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.ProximityStrategy.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Input/Focus/Given_XYFocusProximityStrategy.cs

use uno_types::Rect;

use super::algorithm_helper::{
    bottom, calculate_percent_in_shadow, calculate_primary_axis_distance,
    calculate_secondary_axis_distance, is_left, is_right, left, right, top,
};
use crate::focus_events::FocusNavigationDirection;

/// `ProximityStrategy::GetScore` (`ProximityStrategy.cpp:10-54`).
///
/// `consider_secondary_axis` is `RectilinearDistance` (true) versus `NavigationDirectionDistance`
/// (false). A candidate not in the navigation direction scores `0`.
pub(crate) fn get_score(
    direction: FocusNavigationDirection,
    bounds: Rect,
    candidate_bounds: Rect,
    max_distance: f64,
    consider_secondary_axis: bool,
) -> f64 {
    let mut score = 0.0;

    let primary_axis_distance =
        calculate_primary_axis_distance(direction, bounds, candidate_bounds);
    let mut secondary_axis_distance =
        calculate_secondary_axis_distance(direction, bounds, candidate_bounds);

    if primary_axis_distance >= 0.0 {
        // We do not want to use the secondary axis if the candidate is within the shadow of the
        // element.
        let (reference, potential) = if is_left(direction) || is_right(direction) {
            (
                (top(bounds), bottom(bounds)),
                (top(candidate_bounds), bottom(candidate_bounds)),
            )
        } else {
            (
                (left(bounds), right(bounds)),
                (left(candidate_bounds), right(candidate_bounds)),
            )
        };

        if !consider_secondary_axis || calculate_percent_in_shadow(reference, potential) != 0.0 {
            secondary_axis_distance = 0.0;
        }

        score = max_distance - (primary_axis_distance + secondary_axis_distance);
    }

    score
}

#[cfg(test)]
mod tests {
    use super::get_score;
    use crate::focus_events::FocusNavigationDirection;
    use uno_types::Rect;

    /// `new Rect(new Point(left, top), new Point(right, bottom))`.
    fn rect(left: f64, top: f64, right: f64, bottom: f64) -> Rect {
        Rect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }

    #[test]
    fn verify_proximity_strategy_closest_to_axis() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element_a = rect(250.0, 200.0, 300.0, 300.0);
        let candidate_element_b = rect(100.0, 310.0, 200.0, 410.0);
        const MAX_DISTANCE: f64 = 600.0;

        let score_a = get_score(
            FocusNavigationDirection::Down,
            focused_element,
            candidate_element_a,
            MAX_DISTANCE,
            false,
        );
        let score_b = get_score(
            FocusNavigationDirection::Down,
            focused_element,
            candidate_element_b,
            MAX_DISTANCE,
            false,
        );
        assert!(score_a > score_b);
    }

    #[test]
    fn verify_proximity_strategy_closest_to_axis_with_extreme_distance() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element_a = rect(2000.0, 200.0, 2200.0, 300.0);
        let candidate_element_b = rect(100.0, 315.0, 200.0, 415.0);
        const MAX_DISTANCE: f64 = 3000.0;

        let score_a = get_score(
            FocusNavigationDirection::Down,
            focused_element,
            candidate_element_a,
            MAX_DISTANCE,
            false,
        );
        let score_b = get_score(
            FocusNavigationDirection::Down,
            focused_element,
            candidate_element_b,
            MAX_DISTANCE,
            false,
        );
        assert!(score_a > score_b);
    }

    #[test]
    fn verify_proximity_strategy_nearness() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element_a = rect(1000.0, 110.0, 1200.0, 160.0);
        let candidate_element_b = rect(100.0, 300.0, 200.0, 400.0);
        const MAX_DISTANCE: f64 = 600.0;

        let score_a = get_score(
            FocusNavigationDirection::Down,
            focused_element,
            candidate_element_a,
            MAX_DISTANCE,
            true,
        );
        let score_b = get_score(
            FocusNavigationDirection::Down,
            focused_element,
            candidate_element_b,
            MAX_DISTANCE,
            true,
        );
        assert!(score_b > score_a);
    }

    #[test]
    fn verify_nearness_measures_shadow() {
        let a = rect(0.0, 100.0, 50.0, 200.0);
        let b = rect(75.0, 50.0, 125.0, 140.0);
        let c = rect(75.0, 150.0, 125.0, 200.0);
        const MAX_DISTANCE: f64 = 600.0;

        let score_a = get_score(
            FocusNavigationDirection::Down,
            a,
            b,
            MAX_DISTANCE,
            true,
        );
        let score_b = get_score(
            FocusNavigationDirection::Down,
            a,
            c,
            MAX_DISTANCE,
            true,
        );
        assert_eq!(score_b, score_a);
    }
}
