//! Tree walking for access keys (`AKTreeAnalyzer`) plus the property and tree adapters it reads
//! (`AKVisualTreeFinder`, `AKCommon.h`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/TreeAnalyzer.h
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/VisualTreeAdapter.h
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/AKCommon.h
//!
//! The C++ analyzer is templated over a visual-tree adapter so its unit tests can supply
//! fakes; this port reads the element tree directly, so the adapter helpers
//! (`GetChildren`, `GetParent`, `GetScopeOwner`, `GetAllVisibleRootsNoRef`) and the shared
//! helpers of `AKCommon.h` (`GetAccessKey`, `DismissOnInvoked`, `IsAccessKeyScope`,
//! `IsValidAKOwnerType`) live in this file.
//!
//! **Validity.** `IsValidAKElement` is `IsAccessKey && IsVisible && AreAllAncestorsVisible &&
//! IsEnabled` (TreeAnalyzer.h:182-186). WinUI's `IsEnabled` is the coerced value, so a disabled
//! ancestor disables its subtree; this port coerces nothing, so the enabled walk checks the
//! element and every ancestor. An element outside the live tree is also rejected (T-05-48).
//!
//! **MenuFlyoutPresenter / MenuFlyoutSubItem.** `VisualTreeAdapter::GetScopeOwner` gives every
//! `MenuFlyoutPresenter` its flyout as scope owner and reads `MenuFlyoutSubItem.Items` as
//! children. Neither type exists in this phase's element set (MenuFlyout content is plan
//! 05-26), so those two arms are not ported here; `get_children` covers `UIElement`, `TextBlock`
//! inlines and `Span` inlines, which are the element kinds this phase builds.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_SPAN_INLINES, PROP_TEXTELEMENT_ACCESSKEY, PROP_TEXTELEMENT_ACCESSKEYSCOPEOWNER,
    PROP_TEXTELEMENT_EXITDISPLAYMODEONACCESSKEYINVOKED, PROP_TEXTELEMENT_ISACCESSKEYSCOPE,
    PROP_TEXTBLOCK_INLINES, PROP_UIELEMENT_ACCESSKEY, PROP_UIELEMENT_ACCESSKEYSCOPEOWNER,
    PROP_UIELEMENT_EXITDISPLAYMODEONACCESSKEYINVOKED, PROP_UIELEMENT_ISACCESSKEYSCOPE,
    TYPE_FLYOUTBASE, TYPE_SPAN, TYPE_TEXTELEMENT, TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, Value};

use crate::content_root::ContentRootState;
use crate::focus_properties;
use crate::live_tree::{children_of, is_live_object};
use crate::ui_element::is_ui_element;

/// `MaxDepth` (TreeAnalyzer.h:220): bounds the walk and the scope-parent climb against cycles.
const MAX_DEPTH: usize = 200;

/// `AKCommon::IsAccessKeyScope` (AKCommon.h:86-105): every `FlyoutBase` owns a scope; other
/// elements read `IsAccessKeyScope` (UIElement or TextElement).
pub(crate) fn is_access_key_scope(element: &DependencyObject) -> bool {
    if is_assignable_from(TypeIndex(TYPE_FLYOUTBASE), element.type_index()) {
        return true;
    }
    if is_ui_element(element) {
        return matches!(
            element.get_value(PropertyIndex(PROP_UIELEMENT_ISACCESSKEYSCOPE)),
            Value::Bool(true)
        );
    }
    if is_text_element(element) {
        return matches!(
            element.get_value(PropertyIndex(PROP_TEXTELEMENT_ISACCESSKEYSCOPE)),
            Value::Bool(true)
        );
    }
    false
}

/// `AKCommon::IsValidAKOwnerType` (AKCommon.h:79-83).
pub(crate) fn is_valid_ak_owner_type(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FLYOUTBASE), element.type_index())
        || is_ui_element(element)
        || is_text_element(element)
}

/// Whether `element` is a `TextElement` (Run, Span, Paragraph, ...).
pub(crate) fn is_text_element(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_TEXTELEMENT), element.type_index())
}

/// `AKCommon::GetAccessKey` (AKCommon.h:23-43): the element's `AccessKey` string, or empty.
pub(crate) fn get_access_key(element: &DependencyObject) -> String {
    let property = if is_ui_element(element) {
        PROP_UIELEMENT_ACCESSKEY
    } else if is_text_element(element) {
        PROP_TEXTELEMENT_ACCESSKEY
    } else {
        return String::new();
    };
    match element.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

/// `AKCommon::DismissOnInvoked` (AKCommon.h:55-75): `ExitDisplayModeOnAccessKeyInvoked`.
pub(crate) fn dismiss_on_invoked(element: &DependencyObject) -> bool {
    let property = if is_ui_element(element) {
        PROP_UIELEMENT_EXITDISPLAYMODEONACCESSKEYINVOKED
    } else if is_text_element(element) {
        PROP_TEXTELEMENT_EXITDISPLAYMODEONACCESSKEYINVOKED
    } else {
        return false;
    };
    matches!(element.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// `AKTreeAnalyzer::IsAccessKey` (TreeAnalyzer.h:188-191).
pub(crate) fn is_access_key(element: &DependencyObject) -> bool {
    !get_access_key(element).is_empty()
}

/// `AKTreeAnalyzer::IsScopeOwner` / `AKVisualTreeFinder::IsScope`.
pub(crate) fn is_scope_owner(element: &DependencyObject) -> bool {
    is_access_key_scope(element)
}

/// `AKVisualTreeFinder::GetChildren` (VisualTreeAdapter.h:26-60): the element's child
/// collection. A `UIElement`'s tree children are the live tree's children; a `TextBlock` or
/// `Span` contributes its inlines. `MenuFlyoutSubItem`, `RichTextBlock` and `Paragraph` are not
/// instantiated in this phase (see the module docs).
pub(crate) fn get_children(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    if is_ui_element(element) {
        return children_of(element);
    }
    if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), element.type_index()) {
        return property_collection_children(element, PROP_TEXTBLOCK_INLINES);
    }
    if is_assignable_from(TypeIndex(TYPE_SPAN), element.type_index()) {
        return property_collection_children(element, PROP_SPAN_INLINES);
    }
    // Not instantiated in this phase: MenuFlyoutSubItem_Items, RichTextBlock_Blocks,
    // Paragraph_Inlines (see the module docs).
    Vec::new()
}

fn property_collection_children(element: &DependencyObject, property: u32) -> Vec<Strong<DependencyObject>> {
    let Value::Object(collection) = element.get_value(PropertyIndex(property)) else {
        return Vec::new();
    };
    let mut children = Vec::new();
    for index in 0..crate::inline_collection::InlineCollection::size(&collection) {
        if let Ok(Value::Object(child)) =
            crate::inline_collection::InlineCollection::get_at(&collection, index)
        {
            children.push(child);
        }
    }
    children
}

/// `AKVisualTreeFinder::GetScopeOwner` (VisualTreeAdapter.h:93-114): the element's
/// `AccessKeyScopeOwner` property (the MenuFlyoutPresenter arm is not instantiated in this
/// phase).
pub(crate) fn get_scope_owner(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let property = if is_ui_element(element) {
        PROP_UIELEMENT_ACCESSKEYSCOPEOWNER
    } else if is_text_element(element) {
        PROP_TEXTELEMENT_ACCESSKEYSCOPEOWNER
    } else {
        return None;
    };
    match element.get_value(PropertyIndex(property)) {
        Value::Object(owner) => Some(owner),
        _ => None,
    }
}

/// `AKTreeAnalyzer::IsValidAKElement` (TreeAnalyzer.h:182-186) plus the live-tree requirement
/// (T-05-48): a detached element is never shown or invoked.
pub(crate) fn is_valid_ak_element(element: &DependencyObject) -> bool {
    is_access_key(element)
        && focus_properties::is_visible(element)
        && focus_properties::are_all_ancestors_visible(element)
        && is_enabled_with_ancestors(element)
        && is_live_object(element)
}

/// `FocusProperties::IsEnabled` over the ancestor chain: WinUI's `IsEnabled` is coerced down
/// from a disabled parent, so a disabled `Control` hides its subtree here too.
fn is_enabled_with_ancestors(element: &DependencyObject) -> bool {
    let mut current = Weak::from_ref(element).upgrade();
    while let Some(node) = current {
        if !focus_properties::is_enabled(&node) {
            return false;
        }
        current = node.parent();
    }
    true
}

/// `AKVisualTreeFinder::GetAllVisibleRootsNoRef` (VisualTreeAdapter.h:116-119): the content
/// root's main visual and its popup layer (the port's `CPopupRoot`).
pub(crate) fn get_all_visible_roots(root_state: &Rc<ContentRootState>) -> Vec<Strong<DependencyObject>> {
    let mut roots = Vec::new();
    if let Some(root) = root_state.root_visual() {
        roots.push(root);
    }
    if let Some(popup_root) = root_state.popup_root() {
        roots.push(popup_root);
    }
    roots
}

/// `AKTreeAnalyzer::GetScope` (TreeAnalyzer.h:193-217): the nearest scope at or above `element`
/// (through `AccessKeyScopeOwner` links first, then parents); `None` is the root scope.
pub(crate) fn get_scope(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let mut current = Some(element.clone());
    for _ in 0..MAX_DEPTH {
        let Some(node) = current else {
            // Walked up through the root of the tree: the root scope.
            return None;
        };
        if is_access_key_scope(&node) {
            return Some(node);
        }
        current = match get_scope_owner(&node) {
            Some(owner) => Some(owner),
            None => node.parent(),
        };
    }
    None
}

/// `AKTreeAnalyzer::GetScopeOwner` (TreeAnalyzer.h:46-59): the scope owner of an element that
/// is not itself a scope. A scope's own scope owner is its parent's scope.
pub(crate) fn scope_owner_of(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let mut e = element.clone();
    if is_access_key_scope(&e) {
        match e.parent() {
            Some(parent) => e = parent,
            None => return None,
        }
    }
    get_scope(&e)
}

/// `AKTreeAnalyzer::DoesTreeContainAKElement` (TreeAnalyzer.h:39-47).
pub(crate) fn does_tree_contain_ak_element(root_state: &Rc<ContentRootState>) -> bool {
    !find_elements_for_ak(root_state, None, true).is_empty()
}

/// `AKTreeAnalyzer::FindElementsForAK` (TreeAnalyzer.h:23-37): the valid access-key elements of
/// `scope_owner`'s scope (or of the root scope when `scope_owner` is `None`), in walk order.
pub(crate) fn find_elements_for_ak(
    root_state: &Rc<ContentRootState>,
    scope_owner: Option<&Strong<DependencyObject>>,
    return_on_first_hit: bool,
) -> Vec<Strong<DependencyObject>> {
    if let Some(owner) = scope_owner
        && !is_access_key_scope(owner)
    {
        // `ValidateScopeOwner` (TreeAnalyzer.h:237-245): an owner must be a scope.
        return Vec::new();
    }

    let mut scope_owner_map: Vec<(Strong<DependencyObject>, Strong<DependencyObject>)> = Vec::new();
    let roots = get_all_visible_roots(root_state);
    for root in &roots {
        build_scope_owner_map_impl(root, &mut scope_owner_map);
    }

    let mut elements = Vec::new();
    match scope_owner {
        // The root scope: walk every visible root.
        None => {
            for root in &roots {
                walk_tree_and_find_elements(
                    root,
                    root,
                    &scope_owner_map,
                    &mut elements,
                    return_on_first_hit,
                    MAX_DEPTH,
                );
                if return_on_first_hit && !elements.is_empty() {
                    break;
                }
            }
        }
        Some(owner) => walk_tree_and_find_elements(
            owner,
            owner,
            &scope_owner_map,
            &mut elements,
            return_on_first_hit,
            MAX_DEPTH,
        ),
    }
    elements
}

/// `BuildScopeOwnerMapImpl` (TreeAnalyzer.h:68-97): every element whose `AccessKeyScopeOwner`
/// names a scope, paired with that scope.
fn build_scope_owner_map_impl(
    current: &Strong<DependencyObject>,
    scope_owner_map: &mut Vec<(Strong<DependencyObject>, Strong<DependencyObject>)>,
) {
    if let Some(scope_owner) = get_scope_owner(current)
        && is_access_key_scope(&scope_owner)
    {
        scope_owner_map.push((scope_owner, current.clone()));
    }
    for child in get_children(current) {
        build_scope_owner_map_impl(&child, scope_owner_map);
    }
}

/// `WalkTreeAndFindElements` (TreeAnalyzer.h:99-177). `start_root` is the scope being built
/// (its own `AccessKey` belongs to its parent scope, so it is skipped); a nested scope is added
/// if it has an access key but its children are not walked.
fn walk_tree_and_find_elements(
    start_root: &Strong<DependencyObject>,
    current: &Strong<DependencyObject>,
    scope_owner_map: &[(Strong<DependencyObject>, Strong<DependencyObject>)],
    elements: &mut Vec<Strong<DependencyObject>>,
    return_on_first_hit: bool,
    depth: usize,
) {
    if depth == 0 {
        // Possible cycle (TreeAnalyzer.h:111-115); stop the walk instead of failing.
        return;
    }

    let is_start_root = start_root.ptr_eq(current);
    if !is_start_root && is_valid_ak_element(current) {
        elements.push(current.clone());
        if return_on_first_hit {
            return;
        }
    }

    // A new scope root is the edge of the current scope: do not walk its children.
    let is_new_scope = !is_start_root && is_access_key_scope(current);
    if is_new_scope {
        return;
    }

    for child in get_children(current) {
        // A child naming a specific scope owner is reached from that owner below.
        if get_scope_owner(&child).is_none() {
            walk_tree_and_find_elements(
                start_root,
                &child,
                scope_owner_map,
                elements,
                return_on_first_hit,
                depth - 1,
            );
        }
    }

    // Children explicitly grafted to this scope through `AccessKeyScopeOwner`.
    for (owner, grafted) in scope_owner_map {
        if owner.ptr_eq(current) {
            walk_tree_and_find_elements(
                start_root,
                grafted,
                scope_owner_map,
                elements,
                return_on_first_hit,
                depth - 1,
            );
        }
    }
}
