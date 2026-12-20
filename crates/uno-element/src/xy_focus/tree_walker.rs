//! The XY focus tree walker: collects the focusable candidates under a search root with their
//! bounds in root coordinates.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/TreeWalker.cpp
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/inc/Focusability.h (IsValidCandidate)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.TreeWalker.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.Focusability.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_XYFocusTreeWalker.cs
//!
//! Scroll participation (`IsCandidateParticipatingInScroll`, `IsCandidateChildOfAncestorScroller`)
//! and occlusion (`IsOccluded`) are ported: a ScrollViewer (or any element with the
//! `scroller_viewport` hook) is a scroll container, and when the focused element sits in an
//! active scroller, candidates that are scrolled out of view are kept if they participate in that
//! scroller or an ancestor scroller. Focus engagement and `SkipFocusSubtree` are not tracked in
//! this phase either.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION, TYPE_SCROLLVIEWER};
use uno_props::{DependencyObject, Value};
use uno_types::Rect;

use super::XY_FOCUS_KEYBOARD_NAVIGATION_DISABLED;
use super::XyFocusParams;
use crate::focus_properties;
use crate::live_tree::children_of;
use crate::ui_element::{is_self_or_ancestor, is_ui_element};

/// `XYFocusFocusability::IsValidCandidate` (Focusability.h): focusable, a gamepad focus
/// candidate (always true in this port — the Uno-internal CLR flag is not modelled) and a
/// potential tab stop.
pub(crate) fn is_valid_candidate(element: &DependencyObject) -> bool {
    focus_properties::is_focusable(element) && focus_properties::is_potential_tab_stop(element)
}

/// `UIElement.IsScroller`: a ScrollViewer or an element whose class exposes the
/// `scroller_viewport` hook (the ScrollContentPresenter).
pub(crate) fn is_scroller(element: &DependencyObject) -> bool {
    element.class().find_scroller_viewport().is_some()
        || is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), element.type_index())
}

/// `FocusProperties.GetActiveScroller`: the nearest scroll container above `element`.
pub(crate) fn active_scroller(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = element.parent();
    while let Some(candidate) = current {
        if is_scroller(&candidate) {
            return Some(candidate);
        }
        current = candidate.parent();
    }
    None
}

/// `XYFocusPrivate::FindElements` (`TreeWalker.cpp:15-82`; Uno `XYFocus.TreeWalker.cs`):
/// pre-order walk of `start_root`'s subtree, collecting every valid candidate except
/// `current_element`. With an `active_scroller`, candidates scrolled out of view are kept only
/// when they participate in that scroller or an ancestor scroller.
pub fn find_elements(
    start_root: &Strong<DependencyObject>,
    current_element: Option<&Strong<DependencyObject>>,
    should_consider_xy_focus_keyboard_navigation: bool,
) -> Vec<XyFocusParams> {
    find_elements_in(
        start_root,
        current_element,
        None,
        should_consider_xy_focus_keyboard_navigation,
    )
}

/// [`find_elements`] with an active scrolling surface (`activeScroller`).
pub fn find_elements_in(
    start_root: &Strong<DependencyObject>,
    current_element: Option<&Strong<DependencyObject>>,
    active_scroller: Option<&Strong<DependencyObject>>,
    should_consider_xy_focus_keyboard_navigation: bool,
) -> Vec<XyFocusParams> {
    let mut focus_list = Vec::new();
    for child in children_of(start_root) {
        let is_current = current_element.is_some_and(|current| child.ptr_eq(current));
        // This is an element that can be focused.
        if !is_current && is_valid_candidate(&child) {
            let bounds = get_bounds_for_ranking(&child);
            let include = if active_scroller.is_some() {
                is_candidate_participating_in_scroll(&child, active_scroller)
                    || !is_occluded(&child, bounds)
                    || is_candidate_child_of_ancestor_scroller(&child, active_scroller)
            } else {
                true
            };
            // T-05-39: a candidate with non-finite geometry is never scored.
            if include && bounds_are_finite(bounds) {
                focus_list.push(XyFocusParams {
                    element: child.clone(),
                    bounds,
                    score: 0.0,
                });
            }
        }

        if is_valid_focus_subtree(&child, should_consider_xy_focus_keyboard_navigation) {
            let mut sub = find_elements_in(
                &child,
                current_element,
                active_scroller,
                should_consider_xy_focus_keyboard_navigation,
            );
            focus_list.append(&mut sub);
        }
    }
    focus_list
}

/// `XYFocusPrivate::IsCandidateParticipatingInScroll` (TreeWalker.cs:89-109): the nearest
/// scroller above `candidate` is `active_scroller`.
fn is_candidate_participating_in_scroll(
    candidate: &Strong<DependencyObject>,
    active_scroller: Option<&Strong<DependencyObject>>,
) -> bool {
    let Some(active) = active_scroller else {
        return false;
    };
    let mut current = Some(candidate.clone());
    while let Some(element) = current {
        if is_scroller(&element) {
            return element.ptr_eq(active);
        }
        current = element.parent();
    }
    false
}

/// `XYFocusPrivate::IsCandidateChildOfAncestorScroller` (TreeWalker.cs:111-135): an ancestor
/// scroller of `active_scroller` contains `candidate`.
fn is_candidate_child_of_ancestor_scroller(
    candidate: &Strong<DependencyObject>,
    active_scroller: Option<&Strong<DependencyObject>>,
) -> bool {
    let Some(active) = active_scroller else {
        return false;
    };
    let mut current = active.parent();
    while let Some(element) = current {
        if is_scroller(&element) && is_self_or_ancestor(candidate, &element) {
            return true;
        }
        current = element.parent();
    }
    false
}

/// `XYFocusTreeWalker.IsOccluded` (TreeWalker.cs:137-153): the element's clip-aware global
/// bounds are empty (nothing of it is visible through its ancestors' clips).
fn is_occluded(element: &DependencyObject, bounds: Rect) -> bool {
    if !is_ui_element(element) || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return true;
    }
    let clipped = crate::focus_rect::global_bounds_with_clipping(element);
    clipped.width <= 0.0 || clipped.height <= 0.0
}

/// `XYFocusPrivate::IsValidFocusSubtree` (`TreeWalker.cpp:86-98`): whether the subtree under
/// `element` can contain focusable items. `FocusProperties::ShouldSkipFocusSubTree` is an
/// Uno-internal CLR flag not modelled here.
fn is_valid_focus_subtree(
    element: &DependencyObject,
    should_consider_xy_focus_keyboard_navigation: bool,
) -> bool {
    let is_directional_region = should_consider_xy_focus_keyboard_navigation
        && is_ui_element(element)
        && is_directional_region(element);

    focus_properties::is_visible(element)
        && focus_properties::is_enabled(element)
        && (!should_consider_xy_focus_keyboard_navigation || is_directional_region)
}

/// `XYFocusPrivate::IsDirectionalRegion` (`TreeWalker.cpp:151-163`): a `UIElement` whose
/// `XYFocusKeyboardNavigation` is not `Disabled` (`Auto` counts as a directional region).
fn is_directional_region(element: &DependencyObject) -> bool {
    if !is_ui_element(element) {
        return false;
    }
    match element.get_value(PropertyIndex(PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION)) {
        Value::Enum(mode) => mode != XY_FOCUS_KEYBOARD_NAVIGATION_DISABLED,
        _ => false,
    }
}

/// `XYFocusPrivate::GetBoundsForRanking` (`TreeWalker.cpp:165-179`): the element's bounds in
/// root coordinates (`GetGlobalBoundsLogical`; clipping is not modelled, as `ignoreClipping`
/// defaults to true). Hyperlinks (not ported in this phase) map to their containing element.
pub(crate) fn get_bounds_for_ranking(element: &DependencyObject) -> Rect {
    if !is_ui_element(element) {
        return Rect::default();
    }
    crate::focus_rect::global_bounds(element).to_f64()
}

/// T-05-39: finite geometry guard for candidate bounds.
fn bounds_are_finite(rect: Rect) -> bool {
    rect.x.is_finite() && rect.y.is_finite() && rect.width.is_finite() && rect.height.is_finite()
}
