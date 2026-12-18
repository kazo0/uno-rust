//! The XY focus projection heuristic: candidate scores, the vision cone and the travel-band
//! (manifold) update.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/XYFocusAlgorithms.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocusAlgorithms.cs
//!
//! Every constant, weight and tie-break is WinUI's: `INSHADOWTHRESHOLD = 0.25`,
//! `INSHADOWTHRESHOLD_FORSECONDARYAXIS = 0.02`, `CONE_ANGLE = pi/4` (:10-12); weights
//! `primaryAxisDistanceWeight = 15`, `secondaryAxisDistanceWeight = 1`,
//! `percentInManifoldShadowWeight = 10000`, `percentInShadowWeight = 50` (:14-20).

use uno_types::Rect;

use super::algorithm_helper::{
    self, Manifold, bottom, calculate_percent_in_shadow, calculate_primary_axis_distance,
    calculate_secondary_axis_distance, is_down, is_left, is_right, is_up, left, right, top,
};
use crate::focus_events::FocusNavigationDirection;

const IN_SHADOW_THRESHOLD: f64 = 0.25;
const IN_SHADOW_THRESHOLD_FOR_SECONDARY_AXIS: f64 = 0.02;
const CONE_ANGLE: f64 = std::f64::consts::FRAC_PI_4;

/// `XYFocusAlgorithms` (`XYFocusAlgorithms.cpp:14-20`): the weights and score calculation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct XyFocusAlgorithms {
    primary_axis_distance_weight: f64,
    secondary_axis_distance_weight: f64,
    percent_in_manifold_shadow_weight: f64,
    percent_in_shadow_weight: f64,
}

impl Default for XyFocusAlgorithms {
    fn default() -> Self {
        XyFocusAlgorithms {
            primary_axis_distance_weight: 15.0,
            secondary_axis_distance_weight: 1.0,
            percent_in_manifold_shadow_weight: 10000.0,
            percent_in_shadow_weight: 50.0,
        }
    }
}

impl XyFocusAlgorithms {
    /// `XYFocusAlgorithms::GetScore` (`XYFocusAlgorithms.cpp:22-89`).
    pub(crate) fn get_score(
        &self,
        direction: FocusNavigationDirection,
        bounds: Rect,
        candidate_bounds: Rect,
        h_manifold: Manifold,
        v_manifold: Manifold,
        max_distance: f64,
    ) -> f64 {
        let mut score = 0.0;

        let (reference, current_manifold, potential) =
            if is_left(direction) || is_right(direction) {
                (
                    (top(bounds), bottom(bounds)),
                    h_manifold,
                    (top(candidate_bounds), bottom(candidate_bounds)),
                )
            } else {
                (
                    (left(bounds), right(bounds)),
                    v_manifold,
                    (left(candidate_bounds), right(candidate_bounds)),
                )
            };

        let mut primary_axis_distance =
            calculate_primary_axis_distance(direction, bounds, candidate_bounds);
        let mut secondary_axis_distance =
            calculate_secondary_axis_distance(direction, bounds, candidate_bounds);

        if primary_axis_distance >= 0.0 {
            let mut percent_in_shadow = calculate_percent_in_shadow(reference, potential);
            let mut percent_in_manifold_shadow = 0.0;

            if percent_in_shadow >= IN_SHADOW_THRESHOLD_FOR_SECONDARY_AXIS {
                percent_in_manifold_shadow = calculate_percent_in_shadow(current_manifold, potential);
                secondary_axis_distance = max_distance;
            }

            // The score needs to be a positive number so we make these distances positive numbers.
            primary_axis_distance = max_distance - primary_axis_distance;
            secondary_axis_distance = max_distance - secondary_axis_distance;

            if percent_in_shadow >= IN_SHADOW_THRESHOLD {
                percent_in_shadow = 1.0;
                primary_axis_distance *= 2.0;
            }

            // Potential elements in the shadow get a multiplier to their final score.
            score = self.calculate_score(
                percent_in_shadow,
                primary_axis_distance,
                secondary_axis_distance,
                percent_in_manifold_shadow,
            );
        }

        score
    }

    /// `XYFocusAlgorithms::CalculateScore` (`XYFocusAlgorithms.cpp:140-152`).
    fn calculate_score(
        &self,
        percent_in_shadow: f64,
        primary_axis_distance: f64,
        secondary_axis_distance: f64,
        percent_in_manifold_shadow: f64,
    ) -> f64 {
        (percent_in_shadow * self.percent_in_shadow_weight)
            + (primary_axis_distance * self.primary_axis_distance_weight)
            + (secondary_axis_distance * self.secondary_axis_distance_weight)
            + (percent_in_manifold_shadow * self.percent_in_manifold_shadow_weight)
    }
}

/// `XYFocusAlgorithms::UpdateManifolds` (`XYFocusAlgorithms.cpp:91-138`): narrows the remembered
/// travel band to the overlap of the old and new focus, and sets the perpendicular band to the
/// new element.
pub(crate) fn update_manifolds(
    direction: FocusNavigationDirection,
    bounds: Rect,
    new_focus_bounds: Rect,
    h_manifold: &mut Manifold,
    v_manifold: &mut Manifold,
) {
    if v_manifold.1 < 0.0 {
        *v_manifold = (left(bounds), right(bounds));
    }

    if h_manifold.1 < 0.0 {
        *h_manifold = (top(bounds), bottom(bounds));
    }

    if is_left(direction) || is_right(direction) {
        h_manifold.0 = new_focus_bounds
            .y
            .max(top(bounds))
            .max(h_manifold.0);
        h_manifold.1 = bottom(new_focus_bounds)
            .min(bottom(bounds))
            .min(h_manifold.1);

        // It's possible to get into a situation where the newFocusedElement to the right / left
        // has no overlap with the current edge.
        if h_manifold.1 <= h_manifold.0 {
            h_manifold.0 = top(new_focus_bounds);
            h_manifold.1 = bottom(new_focus_bounds);
        }

        v_manifold.0 = left(new_focus_bounds);
        v_manifold.1 = right(new_focus_bounds);
    } else if is_up(direction) || is_down(direction) {
        v_manifold.0 = left(new_focus_bounds)
            .max(left(bounds))
            .max(v_manifold.0);
        v_manifold.1 = right(new_focus_bounds)
            .min(right(bounds))
            .min(v_manifold.1);

        // It's possible to get into a situation where the newFocusedElement to the right / left
        // has no overlap with the current edge.
        if v_manifold.1 <= v_manifold.0 {
            v_manifold.0 = left(new_focus_bounds);
            v_manifold.1 = right(new_focus_bounds);
        }

        h_manifold.0 = top(new_focus_bounds);
        h_manifold.1 = bottom(new_focus_bounds);
    }
}

/// `XYFocusAlgorithms::ShouldCandidateBeConsideredForRanking` (`XYFocusAlgorithms.cpp:154-244`):
/// rejects empty, self-containing and excluded candidates, then (for horizontal navigation) tests
/// the candidate against the vision cone.
pub(crate) fn should_candidate_be_considered_for_ranking(
    bounds: Rect,
    candidate_bounds: Rect,
    max_distance: f64,
    direction: FocusNavigationDirection,
    exclusion_rect: Rect,
    ignore_cone: bool,
) -> bool {
    // Consider a candidate only if:
    // 1. It doesn't have an empty rect as it's bounds
    // 2. It doesn't contain currently focused element
    // 3. It's bounds don't intersect with the rect we were asked to avoid looking into (Exclusion Rect)
    // 4. It's bounds aren't contained in the rect we were asked to avoid looking into (Exclusion Rect)
    if algorithm_helper::is_empty_rect(candidate_bounds)
        || algorithm_helper::does_rect_contain_rect(candidate_bounds, bounds)
        || algorithm_helper::do_rects_intersect(exclusion_rect, candidate_bounds)
        || algorithm_helper::does_rect_contain_rect(exclusion_rect, candidate_bounds)
    {
        return false;
    }

    // We've decided to disable the use of the cone for vertical navigation.
    if ignore_cone || is_down(direction) || is_up(direction) {
        return true;
    }

    let mut origin_top = algorithm_helper::Point {
        x: 0.0,
        y: top(bounds),
    };
    let mut origin_bottom = algorithm_helper::Point {
        x: 0.0,
        y: bottom(bounds),
    };

    let candidate_as_points = algorithm_helper::rect_to_points(candidate_bounds);

    // We make the maxDistance twice the normal distance to ensure that all the elements are
    // encapsulated inside the cone. This also aids in scenarios where the original max distance
    // is still less than one of the points (due to the angles).
    let max_distance = max_distance * 2.0;

    let cone;
    // Note: our y axis is inverted.
    if is_left(direction) {
        // We want to start the origin one pixel to the left to cover overlapping scenarios where
        // the end of a candidate element could be overlapping with the origin (before the shift).
        origin_top.x = left(bounds) - 1.0;
        origin_bottom.x = left(bounds) - 1.0;

        // We have two angles. Find a point (for each angle) on the line and rotate based on the
        // direction.
        let rotation = std::f64::consts::PI; // 180 degrees
        let side0 = algorithm_helper::Point {
            x: ((origin_top.x + max_distance * (rotation + CONE_ANGLE).cos()) as f32) as f64,
            y: ((origin_top.y + max_distance * (rotation + CONE_ANGLE).sin()) as f32) as f64,
        };
        let side1 = algorithm_helper::Point {
            x: ((origin_bottom.x + max_distance * (rotation - CONE_ANGLE).cos()) as f32) as f64,
            y: ((origin_bottom.y + max_distance * (rotation - CONE_ANGLE).sin()) as f32) as f64,
        };

        // Order points in counter clockwise direction.
        cone = [origin_top, side0, side1, origin_bottom];
    } else if is_right(direction) {
        // We want to start the origin one pixel to the right to cover overlapping scenarios where
        // the end of a candidate element could be overlapping with the origin (before the shift).
        origin_top.x = right(bounds) + 1.0;
        origin_bottom.x = right(bounds) + 1.0;

        // We have two angles. Find a point (for each angle) on the line and rotate based on the
        // direction.
        let rotation = 0.0;
        let side0 = algorithm_helper::Point {
            x: ((origin_top.x + max_distance * (rotation + CONE_ANGLE).cos()) as f32) as f64,
            y: ((origin_top.y + max_distance * (rotation + CONE_ANGLE).sin()) as f32) as f64,
        };
        let side1 = algorithm_helper::Point {
            x: ((origin_bottom.x + max_distance * (rotation - CONE_ANGLE).cos()) as f32) as f64,
            y: ((origin_bottom.y + max_distance * (rotation - CONE_ANGLE).sin()) as f32) as f64,
        };

        // Order points in counter clockwise direction.
        cone = [origin_bottom, side0, side1, origin_top];
    } else {
        return true;
    }

    // Three scenarios allow a candidate to be considered:
    // 1) The candidate element and the vision cone intersect
    // 2) The candidate element is completely inside the vision cone
    // 3) The vision cone is completely inside the bounds of the candidate element (unlikely)
    algorithm_helper::do_polygons_intersect(&cone, &candidate_as_points)
        || algorithm_helper::is_entirely_contained(&candidate_as_points, &cone)
        || algorithm_helper::is_entirely_contained(&cone, &candidate_as_points)
}
