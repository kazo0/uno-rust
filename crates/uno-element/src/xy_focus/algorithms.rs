//! The XY focus projection heuristic: candidate scores, the vision cone and the travel-band
//! (manifold) update.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/XYFocusAlgorithms.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocusAlgorithms.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Input/Focus/Given_XYFocusAlgorithms.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Input/Focus/Given_XYFocusBasicAlgorithm.cs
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

    // Note: our y axis is inverted.
    let cone = if is_left(direction) {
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
        [origin_top, side0, side1, origin_bottom]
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
        [origin_bottom, side0, side1, origin_top]
    } else {
        return true;
    };

    // Three scenarios allow a candidate to be considered:
    // 1) The candidate element and the vision cone intersect
    // 2) The candidate element is completely inside the vision cone
    // 3) The vision cone is completely inside the bounds of the candidate element (unlikely)
    algorithm_helper::do_polygons_intersect(&cone, &candidate_as_points)
        || algorithm_helper::is_entirely_contained(&candidate_as_points, &cone)
        || algorithm_helper::is_entirely_contained(&cone, &candidate_as_points)
}

#[cfg(test)]
mod tests {
    use super::super::algorithm_helper::{
        Manifold, calculate_percent_in_shadow, calculate_primary_axis_distance,
        calculate_secondary_axis_distance,
    };
    use super::super::proximity_strategy;
    use super::super::{
        XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE,
        XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
    };
    use super::{XyFocusAlgorithms, should_candidate_be_considered_for_ranking, update_manifolds};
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

    fn consider(
        bounds: Rect,
        candidate_bounds: Rect,
        max_distance: f64,
        direction: FocusNavigationDirection,
        exclusion_rect: Rect,
    ) -> bool {
        should_candidate_be_considered_for_ranking(
            bounds,
            candidate_bounds,
            max_distance,
            direction,
            exclusion_rect,
            false,
        )
    }

    // ---- Given_XYFocusAlgorithms (8) ----

    #[test]
    fn element_completely_inside_vision_code_detected() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element = rect(430.0, 0.0, 500.0, 300.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            Rect::default()
        ));

        let candidate_element = rect(50.0, 100.0, 100.0, 150.0);
        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Left,
            Rect::default()
        ));
    }

    #[test]
    fn element_completely_outside_vision_code_detected() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element = rect(0.0, 0.0, 50.0, 50.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(!consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            Rect::default()
        ));

        let candidate_element = rect(0.0, 500.0, 50.0, 550.0);
        assert!(!consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Left,
            Rect::default()
        ));
    }

    #[test]
    fn element_intersects_vision_code_detected() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element = rect(300.0, 30.0, 350.0, 80.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            Rect::default()
        ));

        let candidate_element = rect(50.0, 50.0, 80.0, 80.0);
        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Up,
            Rect::default()
        ));
    }

    #[test]
    fn verify_candidate_up_against_cone() {
        let focused_element = rect(100.0, 100.0, 120.0, 600.0);
        let candidate_element = rect(120.0, 100.0, 150.0, 150.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            Rect::default()
        ));

        let candidate_element = rect(50.0, 100.0, 100.0, 150.0);
        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Left,
            Rect::default()
        ));
    }

    #[test]
    fn intersection_detected_at_edge() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);

        let left = ((focused_element.x + 50.0 * 0.0f64.cos()) as f32) as f64;
        let top = ((focused_element.y + 50.0 * 0.0f64.sin()) as f32) as f64;
        let candidate_element = Rect {
            x: left,
            y: top,
            width: 350.0,
            height: 180.0,
        };
        const MAX_DISTANCE: f64 = 600.0;

        assert!(consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            Rect::default()
        ));
    }

    #[test]
    fn verify_exclusion_rects_container() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let exclusion_rect = rect(200.0, 200.0, 400.0, 400.0);
        let candidate_element = rect(300.0, 300.0, 350.0, 350.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(!consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            exclusion_rect
        ));
    }

    #[test]
    fn verify_exclusion_rects_intersection() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let exclusion_rect = rect(200.0, 200.0, 400.0, 400.0);
        let candidate_element = rect(350.0, 350.0, 450.0, 450.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(!consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Right,
            exclusion_rect
        ));
    }

    #[test]
    fn verify_empty_rects_are_ignored_as_candidates() {
        let focused_element = rect(100.0, 100.0, 200.0, 200.0);
        let candidate_element = rect(100.0, 10.0, 100.0, 10.0);
        const MAX_DISTANCE: f64 = 600.0;

        assert!(!consider(
            focused_element,
            candidate_element,
            MAX_DISTANCE,
            FocusNavigationDirection::Up,
            Rect::default()
        ));
    }

    // ---- Given_XYFocusBasicAlgorithm (15) ----

    fn best_element(
        rect_list: &[Rect],
        bounds: Rect,
        direction: FocusNavigationDirection,
        mode: i64,
        h_manifold: Manifold,
        v_manifold: Manifold,
    ) -> Rect {
        let mut best_rect = Rect::default();
        let mut best_score = 0.0;

        let projection = XyFocusAlgorithms::default();
        const DISTANCE: f64 = 10000.0;

        for &candidate in rect_list {
            let score = if mode == XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION {
                projection.get_score(
                    direction, bounds, candidate, h_manifold, v_manifold, DISTANCE,
                )
            } else if mode == XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE
                || mode == XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE
            {
                proximity_strategy::get_score(
                    direction,
                    bounds,
                    candidate,
                    DISTANCE,
                    mode == XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
                )
            } else {
                0.0
            };

            if score > best_score {
                best_rect = candidate;
                best_score = score;
            }
        }

        best_rect
    }

    struct Scenario {
        element_main: Rect,
        element_a: Rect,
        element_b: Rect,
        element_c: Rect,
        element_d: Rect,
        element_e: Rect,
        element_f: Rect,
        element_g: Rect,
        element_h: Rect,
        element_i: Rect,
        element_j: Rect,
        element_k: Rect,
        element_l: Rect,
    }

    impl Scenario {
        fn new() -> Self {
            Scenario {
                element_main: rect(120.0, 20.0, 240.0, 260.0),
                element_a: rect(280.0, 200.0, 360.0, 260.0),
                element_b: rect(20.0, 120.0, 100.0, 180.0),
                element_c: rect(280.0, 20.0, 360.0, 80.0),
                element_d: rect(280.0, 120.0, 360.0, 180.0),
                element_e: rect(20.0, 200.0, 100.0, 260.0),
                element_f: rect(20.0, 20.0, 100.0, 80.0),
                element_g: rect(440.0, 20.0, 520.0, 80.0),
                element_h: rect(440.0, 120.0, 520.0, 180.0),
                element_i: rect(440.0, 200.0, 520.0, 260.0),
                element_j: rect(500.0, 20.0, 580.0, 80.0),
                element_k: rect(500.0, 120.0, 580.0, 180.0),
                element_l: rect(500.0, 200.0, 580.0, 260.0),
            }
        }

        fn list(&self) -> Vec<Rect> {
            vec![
                self.element_f,
                self.element_b,
                self.element_e,
                self.element_main,
                self.element_c,
                self.element_d,
                self.element_a,
                self.element_g,
                self.element_h,
                self.element_i,
                self.element_j,
                self.element_k,
                self.element_l,
            ]
        }
    }

    const MODES: [i64; 3] = [
        XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION,
        XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE,
        XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
    ];

    #[test]
    fn do_not_calculate_primary_distance_from_self() {
        let current = rect(0.0, 0.0, 100.0, 100.0);
        let candidate = rect(0.0, 0.0, 100.0, 100.0);

        let distance =
            calculate_primary_axis_distance(FocusNavigationDirection::Left, current, candidate);
        assert_eq!(distance, -1.0);
    }

    #[test]
    fn verify_primary_axis_distance() {
        let current = rect(0.0, 0.0, 100.0, 100.0);
        let candidate_a = rect(125.0, 0.0, 225.0, 100.0);
        let candidate_b = rect(235.0, 0.0, 335.0, 100.0);

        let distance_a =
            calculate_primary_axis_distance(FocusNavigationDirection::Right, current, candidate_a);
        let distance_b =
            calculate_primary_axis_distance(FocusNavigationDirection::Right, current, candidate_b);
        assert!(distance_a < distance_b);
    }

    #[test]
    fn verify_secondary_axis_distance() {
        let current = rect(0.0, 0.0, 100.0, 100.0);
        let candidate_a = rect(150.0, 125.0, 225.0, 225.0);
        let candidate_b = rect(110.0, 175.0, 220.0, 225.0);

        let distance_a = calculate_secondary_axis_distance(
            FocusNavigationDirection::Right,
            current,
            candidate_a,
        );
        let distance_b = calculate_secondary_axis_distance(
            FocusNavigationDirection::Right,
            current,
            candidate_b,
        );
        assert!(distance_a < distance_b);

        // We can have situations where the secondary distance is shorter although the primary
        // distance is longer.
        let distance_a =
            calculate_primary_axis_distance(FocusNavigationDirection::Right, current, candidate_a);
        let distance_b =
            calculate_primary_axis_distance(FocusNavigationDirection::Right, current, candidate_b);
        assert!(distance_a > distance_b);
    }

    #[test]
    fn verify_shadow() {
        let current = rect(0.0, 100.0, 100.0, 200.0);
        let candidate_a = rect(125.0, 100.0, 225.0, 200.0);
        let candidate_b = rect(0.0, 0.0, 100.0, 100.0);

        let potential_vertical = (candidate_b.x, candidate_b.x + candidate_b.width);
        let reference_vertical = (current.x, current.x + current.width);

        let potential_horizontal = (candidate_a.y, candidate_a.y + candidate_a.height);
        let reference_horizontal = (current.y, current.y + current.height);

        assert!(calculate_percent_in_shadow(potential_vertical, reference_vertical) > 0.0);
        assert!(calculate_percent_in_shadow(reference_vertical, potential_vertical) > 0.0);
        assert!(calculate_percent_in_shadow(reference_horizontal, potential_horizontal) > 0.0);
        assert!(calculate_percent_in_shadow(potential_horizontal, reference_horizontal) > 0.0);
    }

    #[test]
    fn verify_left() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_main;
        let direction = FocusNavigationDirection::Left;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        for mode in MODES {
            let candidate =
                best_element(&list, bounds, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, scenario.element_f);
        }
    }

    #[test]
    fn verify_right() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_e;
        let direction = FocusNavigationDirection::Right;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        for mode in MODES {
            let candidate =
                best_element(&list, bounds, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, scenario.element_main);
        }
    }

    #[test]
    fn verify_up() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_e;
        let direction = FocusNavigationDirection::Up;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        for mode in MODES {
            let candidate =
                best_element(&list, bounds, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, scenario.element_b);
        }
    }

    #[test]
    fn verify_down() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_f;
        let direction = FocusNavigationDirection::Down;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        for mode in MODES {
            let candidate =
                best_element(&list, bounds, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, scenario.element_b);
        }
    }

    #[test]
    fn verify_no_candidates() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_e;
        let direction = FocusNavigationDirection::Down;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        for mode in MODES {
            let candidate =
                best_element(&list, bounds, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, Rect::default());
        }
    }

    #[test]
    fn verify_manifold_aids_in_decision() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_main;
        let direction = FocusNavigationDirection::Right;

        let mut v_manifold = (-1.0, -1.0);
        let mut h_manifold = (-1.0, -1.0);
        update_manifolds(
            FocusNavigationDirection::Right,
            scenario.element_e,
            scenario.element_main,
            &mut h_manifold,
            &mut v_manifold,
        );

        let candidate = best_element(
            &list,
            bounds,
            direction,
            XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION,
            h_manifold,
            v_manifold,
        );
        assert_eq!(candidate, scenario.element_a);
    }

    #[test]
    fn validate_overlapping_element_to_right() {
        let scenario = Scenario::new();
        let list = scenario.list();
        let bounds = scenario.element_g;
        let direction = FocusNavigationDirection::Right;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        for mode in MODES {
            let candidate =
                best_element(&list, bounds, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, scenario.element_j);
        }
    }

    #[test]
    fn element_with_negative_bounds_ranked_correctly() {
        let start = rect(120.0, 20.0, 240.0, 260.0);
        let a = rect(440.0, -80.0, 520.0, -20.0);
        let direction = FocusNavigationDirection::Right;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        let scenario = vec![start, a];
        for mode in MODES {
            let candidate =
                best_element(&scenario, start, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, a);
        }
    }

    #[test]
    fn focused_element_with_negative_bounds_produces_valid_candidates_that_is_on_sreen() {
        let a = rect(120.0, 20.0, 240.0, 260.0);
        let start = rect(440.0, -80.0, 520.0, -20.0);
        let direction = FocusNavigationDirection::Left;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        let scenario = vec![start, a];
        for mode in MODES {
            let candidate =
                best_element(&scenario, start, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, a);
        }
    }

    #[test]
    fn focused_element_with_negative_selects_candidate_that_is_off_screen() {
        let start = rect(120.0, -140.0, 240.0, -10.0);
        let a = rect(280.0, -140.0, 360.0, -80.0);
        let direction = FocusNavigationDirection::Right;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        let scenario = vec![start, a];
        for mode in MODES {
            let candidate =
                best_element(&scenario, start, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, a);
        }
    }

    #[test]
    fn element_scrolled_extremley_out_of_view_should_still_be_selected() {
        let start = rect(120.0, 20.0, 240.0, 260.0);
        let a = rect(10000.0, 120.0, 10080.0, 200.0);
        let direction = FocusNavigationDirection::Right;
        let h_manifold = (-1.0, -1.0);
        let v_manifold = (-1.0, -1.0);

        let scenario = vec![start, a];
        for mode in MODES {
            let candidate =
                best_element(&scenario, start, direction, mode, h_manifold, v_manifold);
            assert_eq!(candidate, a);
        }
    }
}
