//! XY focus bubbling: explicit `XYFocus*` direction overrides and navigation-strategy resolution
//! up the tree.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/Bubbling.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.Bubbling.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_XYFocusBubbling.cs

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_UIELEMENT_XYFOCUSDOWN,
    PROP_UIELEMENT_XYFOCUSDOWNNAVIGATIONSTRATEGY, PROP_UIELEMENT_XYFOCUSLEFT,
    PROP_UIELEMENT_XYFOCUSLEFTNAVIGATIONSTRATEGY, PROP_UIELEMENT_XYFOCUSRIGHT,
    PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, PROP_UIELEMENT_XYFOCUSUP,
    PROP_UIELEMENT_XYFOCUSUPNAVIGATIONSTRATEGY,
};
use uno_props::{DependencyObject, Value};

use super::{
    XY_FOCUS_NAVIGATION_STRATEGY_AUTO, XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE,
    XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO, XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE,
    XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
};
use crate::focus_events::FocusNavigationDirection;
use crate::ui_element::is_ui_element;

/// `element.IsRightToLeft()`: `FrameworkElement.FlowDirection == RightToLeft` (enum 1).
pub(crate) fn is_right_to_left(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    )
}

/// `DependencyObjectExtensions.IsAncestorOf`: strict ancestor (a node is not its own ancestor).
fn is_ancestor_of(ancestor: &Strong<DependencyObject>, descendant: &Strong<DependencyObject>) -> bool {
    let mut current = descendant.parent();
    while let Some(node) = current {
        if node.ptr_eq(ancestor) {
            return true;
        }
        current = node.parent();
    }
    false
}

/// The direction after swapping Left/Right for right-to-left flow (`Bubbling.cpp:131-141`).
fn direction_for_flow(
    element: &DependencyObject,
    direction: FocusNavigationDirection,
) -> FocusNavigationDirection {
    if is_right_to_left(element) {
        match direction {
            FocusNavigationDirection::Left => FocusNavigationDirection::Right,
            FocusNavigationDirection::Right => FocusNavigationDirection::Left,
            other => other,
        }
    } else {
        direction
    }
}

/// `XYFocusPrivate::GetXYFocusPropertyIndex` (`Bubbling.cpp:131-165`). The `IFocusable`
/// (Hyperlink/TextElement) property mapping is not ported in this phase.
fn xy_focus_property_index(
    element: &DependencyObject,
    direction: FocusNavigationDirection,
) -> Option<u32> {
    if !is_ui_element(element) {
        return None;
    }
    match direction_for_flow(element, direction) {
        FocusNavigationDirection::Left => Some(PROP_UIELEMENT_XYFOCUSLEFT),
        FocusNavigationDirection::Right => Some(PROP_UIELEMENT_XYFOCUSRIGHT),
        FocusNavigationDirection::Up => Some(PROP_UIELEMENT_XYFOCUSUP),
        FocusNavigationDirection::Down => Some(PROP_UIELEMENT_XYFOCUSDOWN),
        _ => None,
    }
}

/// `XYFocusPrivate::GetXYFocusNavigationStrategyPropertyIndex` (`Bubbling.cpp:167-200`).
fn xy_focus_navigation_strategy_property_index(
    element: &DependencyObject,
    direction: FocusNavigationDirection,
) -> Option<u32> {
    if !is_ui_element(element) {
        return None;
    }
    match direction_for_flow(element, direction) {
        FocusNavigationDirection::Left => Some(PROP_UIELEMENT_XYFOCUSLEFTNAVIGATIONSTRATEGY),
        FocusNavigationDirection::Right => Some(PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY),
        FocusNavigationDirection::Up => Some(PROP_UIELEMENT_XYFOCUSUPNAVIGATIONSTRATEGY),
        FocusNavigationDirection::Down => Some(PROP_UIELEMENT_XYFOCUSDOWNNAVIGATIONSTRATEGY),
        _ => None,
    }
}

/// `XYFocusPrivate::GetDirectionOverride` (`Bubbling.cpp:19-44`): the explicit `XYFocus*`
/// target for `direction`, validated as focusable (unless `ignore_focusability`) and inside
/// `search_root` when one is given.
pub fn get_direction_override(
    element: &DependencyObject,
    search_root: Option<&Strong<DependencyObject>>,
    direction: FocusNavigationDirection,
    ignore_focusability: bool,
) -> Option<Strong<DependencyObject>> {
    let property = xy_focus_property_index(element, direction)?;
    let Value::Object(override_element) = element.get_value(PropertyIndex(property)) else {
        return None;
    };
    if !ignore_focusability && !super::tree_walker::is_valid_candidate(&override_element) {
        return None;
    }
    // If an override was specified, but it is located outside the searchRoot, don't use it as
    // the candidate.
    if let Some(search_root) = search_root
        && !is_ancestor_of(search_root, &override_element)
    {
        return None;
    }
    Some(override_element)
}

/// `XYFocusPrivate::GetDirectionOverrideRoot` (`Bubbling.cpp:71-84`): the focused element or
/// its nearest ancestor that has a valid direction override.
fn get_direction_override_root(
    element: Option<&Strong<DependencyObject>>,
    search_root: Option<&Strong<DependencyObject>>,
    direction: FocusNavigationDirection,
) -> Option<Strong<DependencyObject>> {
    let mut root = element.cloned();
    while let Some(current) = root {
        if get_direction_override(&current, search_root, direction, false).is_some() {
            return Some(current);
        }
        root = current.parent();
    }
    None
}

/// `XYFocusPrivate::TryXYFocusBubble` (`Bubbling.cpp:46-69`): when an ancestor of the focused
/// element sets an override for `direction` and the algorithm's candidate is outside that
/// ancestor, the ancestor's override wins.
pub fn try_xy_focus_bubble(
    element: Option<&Strong<DependencyObject>>,
    candidate: Option<Strong<DependencyObject>>,
    search_root: Option<&Strong<DependencyObject>>,
    direction: FocusNavigationDirection,
) -> Option<Strong<DependencyObject>> {
    let candidate = candidate?;
    let mut next_focusable_element = candidate.clone();

    if let Some(root) = get_direction_override_root(element, search_root, direction) {
        let is_ancestor = is_ancestor_of(&root, &candidate);
        if let Some(root_override) = get_direction_override(&root, search_root, direction, false)
            && !is_ancestor
        {
            next_focusable_element = root_override;
        }
    }

    Some(next_focusable_element)
}

/// `XYFocusPrivate::GetStrategy` (`Bubbling.cpp:86-129`): the navigation strategy for
/// `direction`, honouring the options override and walking up the tree for an explicit
/// non-`Auto` strategy. Falls back to `Projection`.
pub fn get_strategy(
    element: &DependencyObject,
    direction: FocusNavigationDirection,
    navigation_strategy_override: i64,
) -> i64 {
    let is_auto_override =
        navigation_strategy_override == XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO;
    let is_navigation_strategy_specified = navigation_strategy_override
        != XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NONE
        && !is_auto_override;

    let mut current: Option<Strong<DependencyObject>> = Weak::from_ref(element).upgrade();

    if is_navigation_strategy_specified {
        // The override enum offsets the strategy enum by one (static_assert, Bubbling.cpp:91-94).
        let strategy = navigation_strategy_override - 1;
        debug_assert!(matches!(
            strategy,
            XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION
                | XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE
                | XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE
        ));
        return strategy;
    } else if is_auto_override {
        // Skip the element if we have an auto override and look at its parent's strategy.
        current = current.and_then(|element| element.parent());
    }

    let Some(first) = current else {
        return XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION;
    };
    if !is_ui_element(&first) {
        return XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION;
    }
    let Some(property) = xy_focus_navigation_strategy_property_index(&first, direction) else {
        return XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION;
    };

    // Even though this is an inherited property, WinUI still walks up the tree itself to check
    // whether a strategy was set (Bubbling.cpp:115-125).
    let mut node = Some(first);
    while let Some(ui_element) = node {
        if !is_ui_element(&ui_element) {
            break;
        }
        let mode = match ui_element.get_value(PropertyIndex(property)) {
            Value::Enum(mode) => mode,
            _ => XY_FOCUS_NAVIGATION_STRATEGY_AUTO,
        };
        if mode != XY_FOCUS_NAVIGATION_STRATEGY_AUTO {
            return mode;
        }
        node = ui_element.parent();
    }

    // If we fall through here, return the default strategy mode.
    XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION
}

#[cfg(test)]
mod tests {
    use super::super::{
        XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE,
        XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
        XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO,
        XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NAVIGATION_DIRECTION_DISTANCE,
    };
    use super::get_strategy;
    use crate::content_control::ContentControl;
    use crate::focus_events::FocusNavigationDirection;
    use crate::panel::Panel;
    use crate::stack_panel::StackPanel;
    use crate::ui_element_collection::UIElementCollection;
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY;
    use uno_props::{DependencyObject, Value};

    fn set_strategy(element: &DependencyObject, property: u32, value: i64) {
        element
            .set_value(PropertyIndex(property), Value::Enum(value))
            .expect("enum property");
    }

    fn append(parent: &uno_base::Strong<DependencyObject>, child: &uno_base::Strong<DependencyObject>) {
        let children = Panel::children(parent).expect("panel children");
        UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
    }

    #[test]
    fn strategy_on_ancestor_inherits_and_explicit_descendant_wins() {
        let root = StackPanel::create();
        let panel = StackPanel::create();
        let control = ContentControl::create();
        append(&panel, &control);
        append(&root, &panel);

        // Nothing set: Projection.
        assert_eq!(
            get_strategy(&control, FocusNavigationDirection::Right, 0),
            XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION
        );

        // Strategy on the ancestor is inherited by the Auto descendant.
        set_strategy(
            &panel,
            PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY,
            XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE,
        );
        assert_eq!(
            get_strategy(&control, FocusNavigationDirection::Right, 0),
            XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE
        );

        // The descendant's explicit value wins.
        set_strategy(
            &control,
            PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY,
            XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION,
        );
        assert_eq!(
            get_strategy(&control, FocusNavigationDirection::Right, 0),
            XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION
        );

        // An Auto override skips the element and reads the parent's strategy.
        set_strategy(
            &panel,
            PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY,
            XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
        );
        assert_eq!(
            get_strategy(
                &control,
                FocusNavigationDirection::Right,
                XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO,
            ),
            XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE
        );

        // An explicit override replaces the element's own strategy.
        assert_eq!(
            get_strategy(
                &control,
                FocusNavigationDirection::Right,
                XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NAVIGATION_DIRECTION_DISTANCE,
            ),
            XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE
        );
    }
}
