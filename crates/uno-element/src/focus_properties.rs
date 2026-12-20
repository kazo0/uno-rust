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
//! `UserControl`, `CControl.h:212/352`, reported by Control's `default_value` hook) and every
//! ancestor is visible. Focus engagement (`IsFocusableForFocusEngagement`) needs
//! gamepad input, which is not tracked in this phase, so it contributes nothing.
//!
//! `first_focusable_element` / `last_focusable_element` are `GetFirstFocusableElement` /
//! `GetLastFocusableElement` (focusmgr.cpp:236/335): the search skips invisible children,
//! picks the lowest/highest `TabIndex` among potential tab stops (default `i32::MAX`), and
//! descends into a container that is not itself focusable but has focusable children.

use std::cell::Cell;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTROL_ISENABLED, PROP_CONTROL_TABNAVIGATION, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION,
    PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_TABFOCUSNAVIGATION, PROP_UIELEMENT_TABINDEX, PROP_UIELEMENT_VISIBILITY,
    TYPE_CONTROL, TYPE_FRAMEWORKELEMENT,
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
/// hides the whole subtree. Uno also treats the content a `Frame` is navigating away from as
/// hidden (`UIElement.IsLeavingFrame`, UIElement.mux.cs:120-130), its stand-in for WinUI's
/// leaving-tree state, so focus handed on during navigation never lands back inside that page.
pub fn are_all_ancestors_visible(element: &DependencyObject) -> bool {
    let leaving = LEAVING_FRAME_CONTENT.with(Cell::get);
    let mut current = element.parent();
    while let Some(parent) = current {
        if !is_visible(&parent) || (leaving != 0 && std::ptr::eq(&*parent, leaving as *const DependencyObject)) {
            return false;
        }
        current = parent.parent();
    }
    true
}

thread_local! {
    /// Address of the content whose `IsLeavingFrame` is set, or 0 (Uno `UIElement.IsLeavingFrame`,
    /// UIElement.cs:326). Only an address is kept, never a reference.
    static LEAVING_FRAME_CONTENT: Cell<usize> = const { Cell::new(0) };
}

/// Runs `f` with `content` marked as leaving its `Frame` (Uno `Frame.MoveFocusFromCurrentContent`
/// sets `IsLeavingFrame` around the focus move, Frame.cs:138-166).
pub(crate) fn with_leaving_frame_content<R>(content: &DependencyObject, f: impl FnOnce() -> R) -> R {
    let previous = LEAVING_FRAME_CONTENT.with(|cell| cell.replace(content as *const DependencyObject as usize));
    let result = f();
    LEAVING_FRAME_CONTENT.with(|cell| cell.set(previous));
    result
}

/// Whether `element` is a `Control` (or derived).
fn is_control(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_CONTROL), element.type_index())
}

/// `FocusProperties::IsEnabled`: a `Control` reads `Control.IsEnabled` (default true);
/// everything else is enabled.
pub(crate) fn is_enabled(element: &DependencyObject) -> bool {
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

/// `UIElement.IsTabStop`; the `Control`/`UserControl` defaults (CControl.h:212/352) come from
/// Control's `default_value` hook (control.rs).
fn is_tab_stop(element: &DependencyObject) -> bool {
    matches!(element.get_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP)), Value::Bool(true))
}

/// `CUIElement::IsFocusable` (uielement.cpp:6305). Focus engagement is never available in this
/// phase (no gamepad input tracking), so the `IsTabStop || IsFocusableForFocusEngagement` term
/// reduces to `IsTabStop`.
pub fn is_focusable(element: &DependencyObject) -> bool {
    // `CPopup::IsFocusable` (Popup.h:229-239): a light-dismiss popup is focusable without being
    // in the live tree, so a parentless popup can take focus when it opens.
    if crate::popup::is_popup(element) {
        return crate::popup::is_focusable_popup(element);
    }
    // `CHyperlink` is an `IFocusable` that is not a `UIElement` (`CFocusableHelper`).
    if crate::text_editing::hyperlink::is_hyperlink(element) {
        return crate::text_editing::hyperlink::is_focusable(element);
    }
    is_ui_element(element)
        && is_live_object(element)
        && is_visible(element)
        && (is_enabled(element) || allow_focus_when_disabled(element))
        && (is_tab_stop(element) || is_selectable_text_block(element))
        && are_all_ancestors_visible(element)
}

/// `CTextBlock::IsFocusable` (Uno `TextBlock.IsFocusable`): a TextBlock with
/// `IsTextSelectionEnabled` takes focus (pointer, programmatic) without being a tab stop.
fn is_selectable_text_block(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(uno_meta::tables::TYPE_TEXTBLOCK), element.type_index())
        && crate::text_editing::text_selection::is_text_selection_enabled(element)
}

/// `FocusProperties::IsPotentialTabStop` (FocusProperties.cpp:147): a `Control` is always a
/// potential tab stop (even when disabled); any other element only when `IsTabStop` is true.
pub fn is_potential_tab_stop(element: &DependencyObject) -> bool {
    if crate::text_editing::hyperlink::is_hyperlink(element) {
        return crate::text_editing::hyperlink::is_tab_stop(element);
    }
    is_control(element) || is_tab_stop(element)
}

/// `FocusProperties::CanHaveFocusableChildren` (FocusProperties.cpp:175): whether any visible
/// descendant is focusable.
pub fn can_have_focusable_children(parent: &DependencyObject) -> bool {
    for child in children_in_tab_order(parent) {
        if !is_visible(&child) {
            continue;
        }
        if is_focusable(&child) || can_have_focusable_children(&child) {
            return true;
        }
    }
    false
}

/// `FocusProperties::GetFocusChildrenInTabOrderIterator` (FocusProperties.cpp:333): the focus
/// children of `parent`. A class that overrides `UIElement.GetChildrenInTabFocusOrder` (the
/// `children_in_tab_focus_order` vtable slot; `ItemsRepeater` sorts by data index) replaces
/// the default child order.
pub(crate) fn children_in_tab_order(parent: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    if let Some(hook) = parent.class().find_children_in_tab_focus_order() {
        return hook(parent);
    }
    children_of(parent)
}

/// Whether `element` has a focusable descendant (the focusable-child query used by
/// `SetFocusedElement`'s fallback, `FocusProperties.cpp:175`).
pub fn has_focusable_child(element: &DependencyObject) -> bool {
    can_have_focusable_children(element)
}

/// `CFocusManager::GetTabIndex` (focusmgr.cpp:1591): `UIElement.TabIndex`, default `i32::MAX`.
pub(crate) fn tab_index(element: &DependencyObject) -> i32 {
    if crate::text_editing::hyperlink::is_hyperlink(element) {
        return crate::text_editing::hyperlink::tab_index(element);
    }
    match element.get_value(PropertyIndex(PROP_UIELEMENT_TABINDEX)) {
        Value::I32(value) => value,
        _ => i32::MAX,
    }
}

/// `KeyboardNavigationMode.Local` (0).
pub const KEYBOARD_NAVIGATION_LOCAL: i64 = 0;
/// `KeyboardNavigationMode.Cycle` (1).
pub const KEYBOARD_NAVIGATION_CYCLE: i64 = 1;
/// `KeyboardNavigationMode.Once` (2).
pub const KEYBOARD_NAVIGATION_ONCE: i64 = 2;

/// `CFocusManager::GetTabNavigation` (focusmgr.cpp:1675): `UIElement.TabFocusNavigation`, with
/// `Control.TabNavigation` as the same setting (Uno aliases `Control.TabNavigation` to
/// `UIElement.TabFocusNavigation`, Control.cs:751-759). The API model's default for both is the
/// unset sentinel `3`, which reads as `Local` (WinUI's default). A locally set
/// `TabFocusNavigation` wins over a locally set `Control.TabNavigation`.
pub fn tab_navigation(element: &DependencyObject) -> i64 {
    if !is_ui_element(element) {
        return KEYBOARD_NAVIGATION_LOCAL;
    }
    let focus_navigation = PropertyIndex(PROP_UIELEMENT_TABFOCUSNAVIGATION);
    let value = if element.base_value_source(focus_navigation) != BaseSource::Default {
        element.get_value(focus_navigation)
    } else if is_control(element) {
        let navigation = PropertyIndex(PROP_CONTROL_TABNAVIGATION);
        if element.base_value_source(navigation) != BaseSource::Default {
            element.get_value(navigation)
        } else {
            Value::Enum(KEYBOARD_NAVIGATION_LOCAL)
        }
    } else {
        Value::Enum(KEYBOARD_NAVIGATION_LOCAL)
    };
    match value {
        Value::Enum(mode) if mode == KEYBOARD_NAVIGATION_CYCLE || mode == KEYBOARD_NAVIGATION_ONCE => mode,
        _ => KEYBOARD_NAVIGATION_LOCAL,
    }
}

/// `CUIElement::IsTabNavigationSet` (focusmgr.cpp:3073): the element has a local
/// `TabFocusNavigation` (or, on a `Control`, a local `TabNavigation`).
pub(crate) fn is_tab_navigation_set(element: &DependencyObject) -> bool {
    if !is_ui_element(element) {
        return false;
    }
    if element.base_value_source(PropertyIndex(PROP_UIELEMENT_TABFOCUSNAVIGATION)) != BaseSource::Default {
        return true;
    }
    is_control(element)
        && element.base_value_source(PropertyIndex(PROP_CONTROL_TABNAVIGATION)) != BaseSource::Default
}

/// `CFocusManager::IsValidTabStopSearchCandidate` (focusmgr.cpp:3073): a potential tab stop,
/// or a `UIElement` that has `TabFocusNavigation` set (so a non-focusable panel can still be a
/// scope boundary).
pub(crate) fn is_valid_tab_stop_search_candidate(element: &DependencyObject) -> bool {
    is_potential_tab_stop(element) || is_tab_navigation_set(element)
}

/// `GetFirstFocusableElementInternal` (focusmgr.cpp:265): the lowest `TabIndex` candidate
/// among `search_start`'s children; recurses into containers that have focusable children.
fn first_focusable_element_internal(
    search_start: &DependencyObject,
    first: Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    let mut first = first;
    for child in children_in_tab_order(search_start) {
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

/// `CFocusManager::GetFirstFocusableElement(searchStart, firstFocus)` (focusmgr.cpp:236): the
/// first focusable element under `search_start`, comparing against an optional initial
/// candidate `first` (`GetFirstFocusableElement(pCurrent, pCurrent)`).
pub(crate) fn first_focusable_element_from(
    search_start: &DependencyObject,
    first: Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    let first = first_focusable_element_internal(search_start, first)?;
    if !is_focusable(&first) && can_have_focusable_children(&first) {
        return first_focusable_element(&first);
    }
    Some(first)
}

/// `CFocusManager::GetFirstFocusableElement(searchStart)` (focusmgr.cpp:236).
pub fn first_focusable_element(
    search_start: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    first_focusable_element_from(search_start, None)
}

/// `GetLastFocusableElementInternal` (focusmgr.cpp:361).
fn last_focusable_element_internal(
    search_start: &DependencyObject,
    last: Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    let mut last = last;
    for child in children_in_tab_order(search_start) {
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

/// `CFocusManager::GetLastFocusableElement(searchStart, lastFocus)` (focusmgr.cpp:335): the
/// last focusable element under `search_start`, comparing against an optional initial
/// candidate `last` (`GetLastFocusableElement(pCurrent, pCurrent)`).
pub(crate) fn last_focusable_element_from(
    search_start: &DependencyObject,
    last: Option<Strong<DependencyObject>>,
) -> Option<Strong<DependencyObject>> {
    let last = last_focusable_element_internal(search_start, last)?;
    if can_have_focusable_children(&last) {
        return last_focusable_element(&last);
    }
    Some(last)
}

/// `CFocusManager::GetLastFocusableElement(searchStart)` (focusmgr.cpp:335).
pub fn last_focusable_element(
    search_start: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    last_focusable_element_from(search_start, None)
}
