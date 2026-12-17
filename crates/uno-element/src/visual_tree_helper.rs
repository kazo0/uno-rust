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
//! `GetRelative(reference, RelativeKindChild)` returns the element's visual child vector). A
//! `ContentControl` or `UserControl` has no visual children before a template is applied, so its
//! content is reachable through `GetParent` but not `GetChild`; once a template is applied the
//! template root is the control's one visual child (plan 04-10).
//!
//! Out-of-range indices: WinUI `GetChildStatic` (`VisualTreeHelper.cpp:352`) calls
//! `IVector::GetAt`, which returns an error (`E_BOUNDS`) for an index outside the vector; Uno
//! returns `null` (`ElementAtOrDefault`); here `get_child` returns `None`. Negative indices
//! also return `None`. `get_parent` of a root is `None`.

use uno_base::Strong;
use uno_props::{DependencyObject, Value};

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
        Panel::children(reference).map_or(0, |children| UIElementCollection::size(&children))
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
        let children = Panel::children(reference)?;
        match UIElementCollection::get_at(&children, child_index as u32) {
            Ok(Value::Object(child)) => Some(child),
            _ => None,
        }
    }
}
