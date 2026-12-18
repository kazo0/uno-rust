//! Focusability queries (TREE-06): visibility, enabled/tab-stop rules and the first/last
//! focusable element search.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/FocusProperties/FocusProperties.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp (CUIElement::IsFocusable :6305)
//!   winui@14364e6c src/dxaml/xcp/core/inc/CControl.h (CControl m_isTabStop = true :212, CUserControl :352)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/FocusProperties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.FocusMixins.cs
//! Implements: Microsoft.UI.Xaml.Input.FocusManager
//!
//! `is_focusable` is `CUIElement::IsFocusable` (uielement.cpp:6305): the element is live
//! (`IsActive()`), visible, enabled (or its `FrameworkElement.AllowFocusWhenDisabled` is set),
//! a tab stop (`IsTabStop`; true by default on `Control`, false on `UIElement` and
//! `UserControl`, `CControl.h:212/352` — the metadata's `IsTabStop` default is `Computed`, so
//! the Control default is applied here while the property still reports `BaseSource::Default`)
//! and every ancestor is visible. Focus engagement (`IsFocusableForFocusEngagement`) needs
//! gamepad input, which is not tracked in this phase, so it contributes nothing.
//!
//! `first_focusable_element` / `last_focusable_element` are `GetFirstFocusableElement` /
//! `GetLastFocusableElement` (focusmgr.cpp:236/335): the search skips invisible children,
//! picks the lowest/highest `TabIndex` among potential tab stops (default `i32::MAX`), and
//! descends into a container that is not itself focusable but has focusable children.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION,
    PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_TABINDEX, PROP_UIELEMENT_VISIBILITY, TYPE_CONTROL, TYPE_FRAMEWORKELEMENT,
    TYPE_USERCONTROL,
};
use uno_props::{BaseSource, DependencyObject, Value};

use crate::live_tree::{children_of, is_live_object};
use crate::ui_element::is_ui_element;

/// `FocusProperties::IsVisible` / `CUIElement::IsVisible`: `Visibility == Visible`.
pub fn is_visible(element: &DependencyObject) -> bool {
    !matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1)
    )
}

/// `FocusProperties::AreAllAncestorsVisible`: walks the parent chain; a collapsed ancestor
/// hides the whole subtree.
pub fn are_all_ancestors_visible(element: &DependencyObject) -> bool {
    let mut current = element.parent();
    while let Some(parent) = current {
        if !is_visible(&parent) {
            return false;
        }
        current = parent.parent();
    }
    true
}

/// Whether `element` is a `Control` (or derived).
fn is_control(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_CONTROL), element.type_index())
}

/// `FocusProperties::IsEnabled`: a `Control` reads `Control.IsEnabled` (default true);
/// everything else is enabled.
fn is_enabled(element: &DependencyObject) -> bool {
    if is_control(element) {
        matches!(
            element.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
            Value::Bool(true)
        )
    } else {
        true
    }
}

/// `FrameworkElement.AllowFocusWhenDisabled` (default false).
pub(crate) fn allow_focus_when_disabled(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), element.type_index())
        && matches!(
            element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED)),
            Value::Bool(true)
        )
}

/// `Focus::FocusSelection::GetAllowFocusOnInteraction` (FocusSelection.h:24): inherited
/// `FrameworkElement.AllowFocusOnInteraction`, default true.
pub(crate) fn allow_focus_on_interaction(element: &DependencyObject) -> bool {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION)) {
        Value::Bool(value) => value,
        _ => true,
    }
}

/// `UIElement.IsTabStop` with the `Control`/`UserControl` defaults (CControl.h:212/352).
fn is_tab_stop(element: &DependencyObject) -> bool {
    let property = PropertyIndex(PROP_UIELEMENT_ISTABSTOP);
    if element.base_value_source(property) == BaseSource::Default
        && is_control(element)
        && !is_assignable_from(TypeIndex(TYPE_USERCONTROL), element.type_index())
    {
        return true;
    }
    matches!(element.get_value(property), Value::Bool(true))
}

/// `CUIElement::IsFocusable` (uielement.cpp:6305). Focus engagement is never available in this
/// phase (no gamepad input tracking), so the `IsTabStop || IsFocusableForFocusEngagement` term
/// reduces to `IsTabStop`.
pub fn is_focusable(element: &DependencyObject) -> bool {
    is_ui_element(element)
        && is_live_object(element)
        && is_visible(element)
        && (is_enabled(element) || allow_focus_when_disabled(element))
        && is_tab_stop(element)
        && are_all_ancestors_visible(element)
}

/// `FocusProperties::IsPotentialTabStop` (FocusProperties.cpp:147): a `Control` is always a
/// potential tab stop (even when disabled); any other element only when `IsTabStop` is true.
pub fn is_potential_tab_stop(element: &DependencyObject) -> bool {
    is_control(element) || is_tab_stop(element)
}

/// `FocusProperties::CanHaveFocusableChildren` (FocusProperties.cpp:175): whether any visible
/// descendant is focusable.
pub fn can_have_focusable_children(parent: &DependencyObject) -> bool {
    for child in children_of(parent) {
        if !is_visible(&child) {
            continue;
        }
        if is_focusable(&child) || can_have_focusable_children(&child) {
            return true;
        }
    }
    false
}

/// Whether `element` has a focusable descendant (the focusable-child query used by
/// `SetFocusedElement`'s fallback, `FocusProperties.cpp:175`).
pub fn has_focusable_child(element: &DependencyObject) -> bool {
    can_have_focusable_children(element)
}

/// `CFocusManager::GetTabIndex` (focusmgr.cpp:1591): `UIElement.TabIndex`, default `i32::MAX`.
fn tab_index(element: &DependencyObject) -> i32 {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_TABINDEX)) {
        Value::I32(value) => value,
        _ => i32::MAX,
    }
}

/// `GetFirstFocusableElementInternal` (focusmgr.cpp:265): the lowest `TabIndex` candidate
/// among `search_start`'s children; recurses into containers that have focusable children.
fn first_focusable_element_internal(
    search_start: &DependencyObject,
    first: Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    let mut first = first;
    for child in children_of(search_start) {
        if !is_visible(&child) {
            continue;
        }
        let has_focusable_child = can_have_focusable_children(&child);
        if is_potential_tab_stop(&child) {
            let candidate = is_focusable(&child) || has_focusable_child;
            if candidate {
                let replace = match &first {
                    None => true,
                    Some(current) => tab_index(&child) < tab_index(current),
                };
                if replace {
                    first = Some(child);
                }
            }
        } else if has_focusable_child {
            first = first_focusable_element_internal(&child, first);
        }
    }
    first
}

/// `CFocusManager::GetFirstFocusableElement(searchStart)` (focusmgr.cpp:236).
pub fn first_focusable_element(
    search_start: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let first = first_focusable_element_internal(search_start, None)?;
    if !is_focusable(&first) && can_have_focusable_children(&first) {
        return first_focusable_element(&first);
    }
    Some(first)
}

/// `GetLastFocusableElementInternal` (focusmgr.cpp:361).
fn last_focusable_element_internal(
    search_start: &DependencyObject,
    last: Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    let mut last = last;
    for child in children_of(search_start) {
        if !is_visible(&child) {
            continue;
        }
        let has_focusable_child = can_have_focusable_children(&child);
        if is_potential_tab_stop(&child) {
            let candidate = is_focusable(&child) || has_focusable_child;
            if candidate {
                let replace = match &last {
                    None => true,
                    Some(current) => tab_index(&child) >= tab_index(current),
                };
                if replace {
                    last = Some(child);
                }
            }
        } else if has_focusable_child {
            last = last_focusable_element_internal(&child, last);
        }
    }
    last
}

/// `CFocusManager::GetLastFocusableElement(searchStart)` (focusmgr.cpp:335).
pub fn last_focusable_element(
    search_start: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let last = last_focusable_element_internal(search_start, None)?;
    if can_have_focusable_children(&last) {
        return last_focusable_element(&last);
    }
    Some(last)
}
