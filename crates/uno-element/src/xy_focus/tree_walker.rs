//! The XY focus tree walker: collects the focusable candidates under a search root with their
//! bounds in root coordinates.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/TreeWalker.cpp
//!   winui@14364e6c src/dxaml/xcp/components/focus/inc/Focusability.h (IsValidCandidate)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.TreeWalker.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.Focusability.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_XYFocusTreeWalker.cs
//!
//! **Not in this phase.** Scrolling participation/occlusion (`IsOccluded`,
//! `IsCandidateParticipatingInScroll`) needs the ScrollViewer (phase 7): there is no scroller and
//! no occlusion testing yet, so every focusable candidate is visible. Focus engagement and
//! `SkipFocusSubtree` are not tracked in this phase either.

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION;
use uno_props::{DependencyObject, Value};
use uno_types::Rect;

use super::XY_FOCUS_KEYBOARD_NAVIGATION_DISABLED;
use super::XyFocusParams;
use crate::focus_properties;
use crate::live_tree::children_of;
use crate::ui_element::is_ui_element;

/// `XYFocusFocusability::IsValidCandidate` (Focusability.h): focusable, a gamepad focus
/// candidate (always true in this port — the Uno-internal CLR flag is not modelled) and a
/// potential tab stop.
pub(crate) fn is_valid_candidate(element: &DependencyObject) -> bool {
    focus_properties::is_focusable(element) && focus_properties::is_potential_tab_stop(element)
}

/// `XYFocusPrivate::FindElements` (`TreeWalker.cpp:15-82`): pre-order walk of `start_root`'s
/// subtree, collecting every valid candidate except `current_element`.
pub fn find_elements(
    start_root: &Strong<DependencyObject>,
    current_element: Option<&Strong<DependencyObject>>,
    should_consider_xy_focus_keyboard_navigation: bool,
) -> Vec<XyFocusParams> {
    let mut focus_list = Vec::new();
    for child in children_of(start_root) {
        let is_current = current_element.is_some_and(|current| child.ptr_eq(current));
        // This is an element that can be focused.
        if !is_current && is_valid_candidate(&child) {
            let bounds = get_bounds_for_ranking(&child);
            // T-05-39: a candidate with non-finite geometry is never scored.
            if bounds_are_finite(bounds) {
                focus_list.push(XyFocusParams {
                    element: child.clone(),
                    bounds,
                    score: 0.0,
                });
            }
        }

        if is_valid_focus_subtree(&child, should_consider_xy_focus_keyboard_navigation) {
            let mut sub = find_elements(
                &child,
                current_element,
                should_consider_xy_focus_keyboard_navigation,
            );
            focus_list.append(&mut sub);
        }
    }
    focus_list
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
