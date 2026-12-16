//! `Microsoft.UI.Xaml.RoutedEventArgs`: the payload a routed event carries along its route
//! (TREE-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RoutedEventArgs_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/RoutedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.RoutedEventArgs
//!
//! WinUI keeps `OriginalSource` on the core `CRoutedEventArgs` and `Handled` on the derived
//! args types that expose it; Uno puts `CanBubbleNatively` and an internal `Handled` on the
//! base. Here one struct carries both: `original_source` (the element the event was raised
//! on, set by the first raise when absent) and `handled`, which stops ordinary handlers
//! further along the route (`handledEventsToo` handlers still run).

use uno_base::Strong;
use uno_props::DependencyObject;

/// Arguments passed to every handler on a route. Shared by reference across the route, so a
/// handler that sets `handled` affects every later handler.
#[derive(Default)]
pub struct RoutedEventArgs {
    original_source: Option<Strong<DependencyObject>>,
    handled: bool,
}

impl RoutedEventArgs {
    /// Fresh args with no source and `handled == false`.
    pub fn new() -> RoutedEventArgs {
        RoutedEventArgs::default()
    }

    /// The element the event was first raised on (`RoutedEventArgs.OriginalSource`). Stays the
    /// same on every element of the route while `sender` changes. `None` for Loaded/Unloaded,
    /// which WinUI raises with no source.
    pub fn original_source(&self) -> Option<&Strong<DependencyObject>> {
        self.original_source.as_ref()
    }

    /// Sets `OriginalSource` (framework-internal: `raise_routed_event` sets it when absent).
    pub fn set_original_source(&mut self, source: Option<Strong<DependencyObject>>) {
        self.original_source = source;
    }

    /// Whether a handler marked the event handled.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Marks the event handled (or not). Ordinary handlers later on the route are skipped
    /// while it is set.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}
