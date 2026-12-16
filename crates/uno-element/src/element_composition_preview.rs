//! `Microsoft.UI.Xaml.Hosting.ElementCompositionPreview`: access to the composition visual that
//! backs a XAML element (D-13, REND-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ElementCompositionPreview.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Hosting/ElementCompositionPreview.cs
//! Implements: Microsoft.UI.Xaml.Hosting.ElementCompositionPreview
//!
//! On Uno's Skia backend `GetElementVisual(element)` returns `element.Visual`; the Rust port
//! returns the same lazily created, element-owned `ContainerVisual` (`UIElement::visual`). The
//! other ElementCompositionPreview members (child visuals, implicit animations, translation)
//! arrive with the phases that need them.

use uno_base::Strong;
use uno_composition::Visual;
use uno_props::DependencyObject;

use crate::ui_element::UIElement;

/// Entry points for `Microsoft.UI.Xaml.Hosting.ElementCompositionPreview` (a static class).
pub struct ElementCompositionPreview;

impl ElementCompositionPreview {
    /// `ElementCompositionPreview.GetElementVisual`: the composition visual that backs
    /// `element` in the XAML composition tree (`element.Visual` in Uno's Skia backend).
    pub fn get_element_visual(element: &Strong<DependencyObject>) -> Visual {
        UIElement::visual(element)
    }
}
