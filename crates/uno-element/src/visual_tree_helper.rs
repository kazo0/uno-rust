//! `Microsoft.UI.Xaml.Media.VisualTreeHelper`: parent and child walks over the element tree
//! (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VisualTreeHelper.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/VisualTreeHelper.cs
//! Implements: Microsoft.UI.Xaml.Media.VisualTreeHelper
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs
//!
//! `GetChildrenCount`/`GetChild` walk a Panel's `Children` collection (WinUI
//! `GetRelative(reference, RelativeKindChild)` returns the element's visual child vector), or a
//! single-child host's child (`Border.Child`, a `ContentPresenter`'s hosted child, `Viewbox`).
//! A `ContentControl` has no visual children before a template is applied, so its content is
//! reachable through `GetParent` but not `GetChild`; once a template is applied the template
//! root is the control's one visual child (plan 04-10). A `UserControl`'s `Content` is its
//! first and only visual child (`CUserControl::SetContent`, Control.cpp:1215-1235). A `Popup`'s
//! `Child` is hosted by the popup root, not by the popup.
//!
//! `ElementStub` children (x:Load placeholders, TMPL-06) are skipped, as in Uno's `GetChild`
//! and `GetChildrenCount`: a placeholder never shows up in a child walk, and a materialized stub
//! is already replaced by its real element in the parent.
//!
//! Out-of-range indices: WinUI `GetChildStatic` (`VisualTreeHelper.cpp:352`) calls
//! `IVector::GetAt`, which returns an error (`E_BOUNDS`) for an index outside the vector; Uno
//! returns `null` (`ElementAtOrDefault`); here `get_child` returns `None`. Negative indices
//! also return `None`. `get_parent` of a root is `None`.

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_CONTENTCONTROL;
use uno_props::{DependencyObject, Value};
use uno_types::{Point, RectF};

use crate::element_stub::ElementStub;
use crate::panel::Panel;
use crate::ui_element_collection::UIElementCollection;

/// Entry points for `Microsoft.UI.Xaml.Media.VisualTreeHelper`.
pub struct VisualTreeHelper;

impl VisualTreeHelper {
    /// The element's parent (WinUI `VisualTreeHelper::GetParent`), or `None` for a root.
    pub fn get_parent(reference: &DependencyObject) -> Option<Strong<DependencyObject>> {
        reference.parent()
    }

    /// Number of visual children of `reference` (WinUI `GetChildrenCount`): the Panel
    /// `Children` count, or 0 for an element without visual children (including a
    /// ContentControl/UserControl before templates).
    pub fn get_children_count(reference: &DependencyObject) -> u32 {
        if crate::control::template_child(reference).is_some() {
            return 1;
        }
        visible_children(reference).count() as u32
    }

    /// The visual child at `child_index` (WinUI `GetChild`), or `None` when the index is
    /// negative or out of range.
    pub fn get_child(
        reference: &DependencyObject,
        child_index: i32,
    ) -> Option<Strong<DependencyObject>> {
        if child_index < 0 {
            return None;
        }
        if let Some(root) = crate::control::template_child(reference) {
            return (child_index == 0).then_some(root);
        }
        visible_children(reference).nth(child_index as usize)
    }

    /// `VisualTreeHelper.FindElementsInHostCoordinates(Point, UIElement)` and its
    /// `includeAllElements` overload (VisualTreeHelper.cpp:37-47, 210-243): the elements under
    /// `point` in host coordinates, top-most first followed by their ancestors, restricted to
    /// `subtree` and its descendants. `include_all_elements` is WinUI's
    /// `InvisibleHitTestMode` (invisible elements test their bounds too).
    pub fn find_elements_in_host_coordinates_point(
        point: Point,
        subtree: &Strong<DependencyObject>,
        include_all_elements: bool,
    ) -> Vec<Strong<DependencyObject>> {
        let root = top_most_ancestor(subtree);
        let mut results =
            crate::hit_test::hit_test_element_point(&root, point, include_all_elements);
        results.retain(|element| is_self_or_descendant(element, subtree));
        results
    }

    /// `VisualTreeHelper.FindElementsInHostCoordinates(Rect, UIElement)` and its
    /// `includeAllElements` overload (VisualTreeHelper.cpp:53-63, 250-302).
    pub fn find_elements_in_host_coordinates_rect(
        rect: RectF,
        subtree: &Strong<DependencyObject>,
        include_all_elements: bool,
    ) -> Vec<Strong<DependencyObject>> {
        let root = top_most_ancestor(subtree);
        let mut results = crate::hit_test::hit_test_element_rect(&root, rect, include_all_elements);
        results.retain(|element| is_self_or_descendant(element, subtree));
        results
    }

    /// `VisualTreeHelper.GetOpenPopups(Window)` (`VisualTreeHelper.cpp:168-187`,
    /// `GetOpenPopupsStatic` :658-693): the open popups of the root's popup root, most recently
    /// opened first. WinUI takes a `Window`; the port has no `Window` type yet, so the content
    /// root (the window's one visual tree) is the argument.
    pub fn get_open_popups(root: &crate::content_root::ContentRoot) -> Vec<Strong<DependencyObject>> {
        open_popups_topmost_first(root.state())
    }

    /// `VisualTreeHelper.GetOpenPopupsForXamlRoot(XamlRoot)` (`VisualTreeHelper.cpp:191-207`):
    /// the open popups of `xaml_root`'s popup root, most recently opened first.
    pub fn get_open_popups_for_xaml_root(
        xaml_root: &crate::xaml_root::XamlRoot,
    ) -> Vec<Strong<DependencyObject>> {
        open_popups_topmost_first(xaml_root.state())
    }
}

/// `CPopupRoot::GetOpenPopups` (Popup.cpp) returns `m_pOpenPopups` most recent first
/// (`VisualTreeHelper.cpp:681-691` appends them in that order); the popup root's open list is
/// kept in opening order (oldest first), so it is reversed here.
fn open_popups_topmost_first(
    state: &crate::content_root::ContentRootState,
) -> Vec<Strong<DependencyObject>> {
    let mut popups = crate::popup_root::open_popups(state);
    popups.reverse();
    popups
}

/// A Panel's `Children`, or a single-child host's child, without `ElementStub` placeholders
/// (Uno `When_ElementStub_Not_Counted`: an unloaded `x:Load="False"` Page content is no child).
// ponytail: `get_child` scans from index 0 (O(n) per call); keep a per-panel stub count like
// Uno's `_elementStubChildrenCount` fast path if wide-panel walks show up in a profile.
fn visible_children(reference: &DependencyObject) -> impl Iterator<Item = Strong<DependencyObject>> {
    let children = Panel::children(reference);
    // Single-child hosts enumerate through their `for_each_child` hook; a ContentControl's
    // untemplated content and a Popup's child are not visual children.
    let mut single = Vec::new();
    if children.is_none()
        && !is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), reference.type_index())
        && !crate::popup::is_popup(reference)
        && let Some(for_each_child) = reference.class().for_each_child
    {
        for_each_child(reference, &mut |child| {
            if !ElementStub::is_element_stub(child) {
                single.push(child.clone());
            }
        });
    }
    let size = children.as_ref().map_or(0, |children| UIElementCollection::size(children));
    (0..size)
        .filter_map(move |index| match UIElementCollection::get_at(children.as_ref()?, index) {
            Ok(Value::Object(child)) if !ElementStub::is_element_stub(&child) => Some(child),
            _ => None,
        })
        .chain(single)
}

/// The top of `element`'s parent chain: the visual root the host coordinates are relative to.
fn top_most_ancestor(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let mut current = element.clone();
    while let Some(parent) = current.parent() {
        current = parent;
    }
    current
}

/// Whether `element` is `ancestor` itself or one of its descendants.
fn is_self_or_descendant(
    element: &Strong<DependencyObject>,
    ancestor: &Strong<DependencyObject>,
) -> bool {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if node.ptr_eq(ancestor) {
            return true;
        }
        current = node.parent();
    }
    false
}
