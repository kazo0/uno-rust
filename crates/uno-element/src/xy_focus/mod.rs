//! XY focus navigation (TREE-06): directional candidate search for the arrow keys and the
//! directional `FocusManager` API.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/XYFocus.cpp
//!   winui@14364e6c src/dxaml/xcp/components/focus/inc/XYFocus.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocusOptions.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FocusManagerDirection_UITest.cs
//!
//! One file per upstream file: `algorithms` (XYFocusAlgorithms.cpp), `algorithm_helper`
//! (AlgorithmHelper.cpp), `proximity_strategy` (ProximityStrategy.cpp), `tree_walker`
//! (TreeWalker.cpp) and `bubbling` (Bubbling.cpp).
//!
//! **Per-focus-manager state.** WinUI keeps one `XYFocus` (the heuristic weights and the
//! remembered travel band — the h/v manifolds) on the content root's `CFocusManager`; the port
//! stores the same `XyFocus` on `FocusRootState` (`focus_manager.rs`).
//!
//! **Explored-list cache not ported.** WinUI's `m_exploredList` caches "no candidate" lookups
//! keyed by a hash that includes raw element pointers; in a long-lived process a reused address
//! would hit a stale entry. It is a pure optimisation, so it is omitted; results are identical.

use std::cmp::Ordering;

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::Rect;

use crate::focus_events::FocusNavigationDirection;

pub mod algorithm_helper;
pub mod algorithms;
pub mod bubbling;
pub mod proximity_strategy;
pub mod tree_walker;

/// `XYFocusKeyboardNavigationMode.Auto` (0).
pub const XY_FOCUS_KEYBOARD_NAVIGATION_AUTO: i64 = 0;
/// `XYFocusKeyboardNavigationMode.Enabled` (1).
pub const XY_FOCUS_KEYBOARD_NAVIGATION_ENABLED: i64 = 1;
/// `XYFocusKeyboardNavigationMode.Disabled` (2).
pub const XY_FOCUS_KEYBOARD_NAVIGATION_DISABLED: i64 = 2;

/// `XYFocusNavigationStrategy.Auto` (0).
pub const XY_FOCUS_NAVIGATION_STRATEGY_AUTO: i64 = 0;
/// `XYFocusNavigationStrategy.Projection` (1).
pub const XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION: i64 = 1;
/// `XYFocusNavigationStrategy.NavigationDirectionDistance` (2).
pub const XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE: i64 = 2;
/// `XYFocusNavigationStrategy.RectilinearDistance` (3).
pub const XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE: i64 = 3;

/// `XYFocusNavigationStrategyOverride.None` (0).
pub const XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE: i64 = 0;
/// `XYFocusNavigationStrategyOverride.Auto` (1).
pub const XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO: i64 = 1;
/// `XYFocusNavigationStrategyOverride.Projection` (2).
pub const XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_PROJECTION: i64 = 2;
/// `XYFocusNavigationStrategyOverride.NavigationDirectionDistance` (3).
pub const XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NAVIGATION_DIRECTION_DISTANCE: i64 = 3;
/// `XYFocusNavigationStrategyOverride.RectilinearDistance` (4).
pub const XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_RECTILINEAR_DISTANCE: i64 = 4;

/// `XYFocus::XYFocusParams` (`XYFocus.h:85-92`): one candidate and its ranked score.
#[derive(Clone)]
pub struct XyFocusParams {
    /// The candidate element.
    pub element: Strong<DependencyObject>,
    /// Its bounds in root coordinates (`GetBoundsForRanking`).
    pub bounds: Rect,
    /// The score computed by `RankElements` (0 when not considered).
    pub score: f64,
}

/// `XYFocus::Manifolds` (`XYFocus.h:94-109`): the remembered travel band. The horizontal manifold
/// is the `(top, bottom)` interval; the vertical manifold is the `(left, right)` interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manifolds {
    /// `hManifold`: `(top, bottom)`.
    pub h_manifold: algorithm_helper::Manifold,
    /// `vManifold`: `(left, right)`.
    pub v_manifold: algorithm_helper::Manifold,
}

impl Default for Manifolds {
    fn default() -> Self {
        Manifolds {
            h_manifold: (-1.0, -1.0),
            v_manifold: (-1.0, -1.0),
        }
    }
}

/// `Focus::XYFocusOptions` (`XYFocus.h:19-79`), the subset the ported paths use.
#[derive(Clone)]
pub struct XyFocusOptions {
    /// `searchRoot`: confines the tree walk to this subtree.
    pub search_root: Option<Strong<DependencyObject>>,
    /// `exclusionRect`: candidates intersecting or inside this rect are never ranked.
    pub exclusion_rect: Option<Rect>,
    /// `focusHintRectangle`: replaces the focused element's bounds as the search origin.
    pub focus_hint_rectangle: Option<Rect>,
    /// `focusedElementBounds`: the origin of the search in root coordinates.
    pub focused_element_bounds: Rect,
    /// `shouldConsiderXYFocusKeyboardNavigation`: the arrow-key path restricts the walk to
    /// directional regions (`XYFocusKeyboardNavigation != Disabled`).
    pub should_consider_xy_focus_keyboard_navigation: bool,
    /// `updateManifold`: defaults to true like WinUI's `XYFocusOptions`.
    pub update_manifold: bool,
    /// `navigationStrategyOverride`: an `XYFocusNavigationStrategyOverride` value.
    pub navigation_strategy_override: i64,
}

impl Default for XyFocusOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl XyFocusOptions {
    /// `XYFocusOptions` defaults (`XYFocus.h:19-33`): manifold update on, override `None`.
    pub fn new() -> Self {
        XyFocusOptions {
            search_root: None,
            exclusion_rect: None,
            focus_hint_rectangle: None,
            focused_element_bounds: Rect::default(),
            should_consider_xy_focus_keyboard_navigation: false,
            update_manifold: true,
            navigation_strategy_override: XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE,
        }
    }
}

/// `Focus::XYFocus` (`XYFocus.h:81-194`): the heuristic and manifolds of one focus manager.
#[derive(Default)]
pub struct XyFocus {
    heuristic: algorithms::XyFocusAlgorithms,
    manifolds: Manifolds,
}

impl XyFocus {
    /// `XYFocus::ResetManifolds` (`XYFocus.cpp:29-35`): returns the old manifolds and resets
    /// them to the empty `(-1, -1)` band.
    pub fn reset_manifolds(&mut self) -> Manifolds {
        let manifolds = self.manifolds;
        self.manifolds = Manifolds::default();
        manifolds
    }

    /// `XYFocus::SetManifolds` (`XYFocus.cpp:37-41`).
    pub fn set_manifolds(&mut self, manifolds: Manifolds) {
        self.manifolds = manifolds;
    }

    /// `XYFocus::GetNextFocusableElement` (`XYFocus.cpp:48-147`): the element the XY algorithm
    /// picks in `direction` from `element`, or `None`.
    ///
    /// `engagedControl` and `activeScroller` are not passed: focus engagement and scrollers are
    /// later phases. `update_manifolds` is false for `FindNextElement` (a query) and true when
    /// the caller has already moved focus (the manifolds are then updated here, as
    /// `XYFocus.cpp:200-204` does).
    pub fn get_next_focusable_element(
        &mut self,
        direction: FocusNavigationDirection,
        element: Option<&Strong<DependencyObject>>,
        root_visual: &Strong<DependencyObject>,
        update_manifolds: bool,
        options: &XyFocusOptions,
    ) -> Option<Strong<DependencyObject>> {
        let element = element?;
        let is_right_to_left = bubbling::is_right_to_left(element);
        let mode = bubbling::get_strategy(
            element,
            direction,
            options.navigation_strategy_override,
        );
        let mut focused_element_bounds = options.focused_element_bounds;
        let mut current_element: Option<&Strong<DependencyObject>> = Some(element);

        // Plan truth: an explicit override wins only when its target is focusable; WinUI's top
        // call (`XYFocus.cpp:77`) passes ignoreFocusability=true and relies on SetFocusedElement
        // to reject it. Validating here makes a collapsed/disabled override fall back to the
        // algorithm as the plan requires.
        if let Some(next_focusable_element) =
            bubbling::get_direction_override(element, options.search_root.as_ref(), direction, false)
        {
            return Some(next_focusable_element);
        }

        if let Some(focus_hint_rectangle) = options.focus_hint_rectangle {
            // Because we have a focus hint rectangle, we should not have the focused element
            // have any role in what elements are chosen as a candidate (`XYFocus.cpp:87-92`).
            focused_element_bounds = focus_hint_rectangle;
            current_element = None;
        }

        let root_bounds = match &options.search_root {
            Some(search_root) => tree_walker::get_bounds_for_ranking(search_root),
            None => tree_walker::get_bounds_for_ranking(root_visual),
        };

        let mut candidate_list = self.get_all_valid_focusable_children(
            root_visual,
            current_element,
            options.search_root.as_ref(),
            options.should_consider_xy_focus_keyboard_navigation,
        );

        let mut next_focusable_element = None;
        if !candidate_list.is_empty() {
            let mut max_root_bounds_distance = root_bounds.width.max(root_bounds.height);
            max_root_bounds_distance = max_root_bounds_distance.max(
                get_max_root_bounds_distance(&candidate_list, focused_element_bounds, direction),
            );

            self.rank_elements(
                &mut candidate_list,
                direction,
                focused_element_bounds,
                max_root_bounds_distance,
                mode,
                options.exclusion_rect.unwrap_or_default(),
            );

            next_focusable_element = self.choose_best_focusable_element_from_list(
                candidate_list,
                direction,
                focused_element_bounds,
                is_right_to_left,
                options.update_manifold && update_manifolds,
            );
            next_focusable_element = bubbling::try_xy_focus_bubble(
                current_element,
                next_focusable_element,
                options.search_root.as_ref(),
                direction,
            );
        }

        next_focusable_element
    }

    /// `XYFocus::ChooseBestFocusableElementFromList` (`XYFocus.cpp:149-211`): stable-sorts by
    /// score descending, breaking ties towards the top or left, and picks the first scoring
    /// candidate.
    fn choose_best_focusable_element_from_list(
        &mut self,
        mut score_list: Vec<XyFocusParams>,
        direction: FocusNavigationDirection,
        bounds: Rect,
        is_right_to_left: bool,
        update_manifolds: bool,
    ) -> Option<Strong<DependencyObject>> {
        score_list.sort_by(|element_a, element_b| {
            if element_a.score == element_b.score {
                // In the case of a tie, we want to choose the element furthest top or left
                // (depending on FocusNavigation and FlowDirection).
                if direction == FocusNavigationDirection::Up
                    || direction == FocusNavigationDirection::Down
                {
                    if is_right_to_left {
                        element_b
                            .bounds
                            .x
                            .partial_cmp(&element_a.bounds.x)
                            .unwrap_or(Ordering::Equal)
                    } else {
                        element_a
                            .bounds
                            .x
                            .partial_cmp(&element_b.bounds.x)
                            .unwrap_or(Ordering::Equal)
                    }
                } else {
                    element_a
                        .bounds
                        .y
                        .partial_cmp(&element_b.bounds.y)
                        .unwrap_or(Ordering::Equal)
                }
            } else {
                element_b
                    .score
                    .partial_cmp(&element_a.score)
                    .unwrap_or(Ordering::Equal)
            }
        });

        // Occlusivity testing is not modelled in this phase (no ScrollViewer/visual tree
        // occlusion); the first candidate with a positive score wins.
        let param = score_list.into_iter().next()?;
        if param.score.is_nan() || param.score <= 0.0 {
            return None;
        }
        if update_manifolds {
            // Update the manifolds with the newly selected focus.
            algorithms::update_manifolds(
                direction,
                bounds,
                param.bounds,
                &mut self.manifolds.h_manifold,
                &mut self.manifolds.v_manifold,
            );
        }
        Some(param.element)
    }

    /// `XYFocus::UpdateManifolds` (`XYFocus.cpp:213-221`): updates the remembered travel band
    /// after focus moved from `element_bounds` to `candidate`.
    pub fn update_manifolds(
        &mut self,
        direction: FocusNavigationDirection,
        element_bounds: Rect,
        candidate: &DependencyObject,
    ) {
        let candidate_bounds = tree_walker::get_bounds_for_ranking(candidate);
        algorithms::update_manifolds(
            direction,
            element_bounds,
            candidate_bounds,
            &mut self.manifolds.h_manifold,
            &mut self.manifolds.v_manifold,
        );
    }

    /// `XYFocus::GetAllValidFocusableChildren` (`XYFocus.cpp:223-276`): walks the search scope
    /// (or the root visual) for candidates. Focus engagement is a later phase; the active
    /// scroller is the nearest scroll container above the currently focused element.
    fn get_all_valid_focusable_children(
        &self,
        root_visual: &Strong<DependencyObject>,
        current_element: Option<&Strong<DependencyObject>>,
        search_scope: Option<&Strong<DependencyObject>>,
        should_consider_xy_focus_keyboard_navigation: bool,
    ) -> Vec<XyFocusParams> {
        // If asked to scope the search within the given container, honor it without exceptions.
        let root_for_tree_walk = search_scope.unwrap_or(root_visual);
        let active = current_element.and_then(|element| tree_walker::active_scroller(element));
        tree_walker::find_elements_in(
            root_for_tree_walk,
            current_element,
            active.as_ref(),
            should_consider_xy_focus_keyboard_navigation,
        )
    }

    /// `XYFocus::RankElements` (`XYFocus.cpp:278-313`): assigns each candidate its score.
    fn rank_elements(
        &self,
        candidate_list: &mut [XyFocusParams],
        direction: FocusNavigationDirection,
        bounds: Rect,
        max_root_bounds_distance: f64,
        mode: i64,
        exclusion_bounds: Rect,
    ) {
        for candidate in candidate_list.iter_mut() {
            let candidate_bounds = candidate.bounds;

            if !(algorithm_helper::do_rects_intersect(exclusion_bounds, candidate_bounds)
                || algorithm_helper::does_rect_contain_rect(exclusion_bounds, candidate_bounds))
            {
                if mode == XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION
                    && algorithms::should_candidate_be_considered_for_ranking(
                        bounds,
                        candidate_bounds,
                        max_root_bounds_distance,
                        direction,
                        exclusion_bounds,
                        false,
                    )
                {
                    candidate.score = self.heuristic.get_score(
                        direction,
                        bounds,
                        candidate_bounds,
                        self.manifolds.h_manifold,
                        self.manifolds.v_manifold,
                        max_root_bounds_distance,
                    );
                } else if mode == XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE
                    || mode == XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE
                {
                    candidate.score = proximity_strategy::get_score(
                        direction,
                        bounds,
                        candidate_bounds,
                        max_root_bounds_distance,
                        mode == XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
                    );
                }
            }
        }
    }
}

/// `XYFocus::GetMaxRootBoundsDistance` (`XYFocus.cpp:315-342`): the distance from the focused
/// element to the furthest candidate in `direction`.
fn get_max_root_bounds_distance(
    list: &[XyFocusParams],
    bounds: Rect,
    direction: FocusNavigationDirection,
) -> f64 {
    let Some(first) = list.first() else {
        return 0.0;
    };
    let mut max_bounds = first.bounds;
    for param in &list[1..] {
        let candidate = param.bounds;
        // Mirrors `std::max_element` with XYFocus.cpp:321-332's comparator: the greatest element
        // under that ordering is the largest left / smallest right / largest top / smallest
        // bottom.
        let replace = match direction {
            FocusNavigationDirection::Left => candidate.x > max_bounds.x,
            FocusNavigationDirection::Right => {
                candidate.x + candidate.width < max_bounds.x + max_bounds.width
            }
            FocusNavigationDirection::Up => candidate.y > max_bounds.y,
            FocusNavigationDirection::Down => {
                candidate.y + candidate.height < max_bounds.y + max_bounds.height
            }
            _ => false,
        };
        if replace {
            max_bounds = candidate;
        }
    }

    match direction {
        FocusNavigationDirection::Left => (max_bounds.x + max_bounds.width - bounds.x).abs(),
        FocusNavigationDirection::Right => (bounds.x + bounds.width - max_bounds.x).abs(),
        FocusNavigationDirection::Up => (bounds.y + bounds.height - max_bounds.y).abs(),
        FocusNavigationDirection::Down => (max_bounds.y + max_bounds.height - bounds.y).abs(),
        _ => 0.0,
    }
}
