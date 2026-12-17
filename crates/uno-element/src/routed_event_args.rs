//! `Microsoft.UI.Xaml.RoutedEventArgs`: the payload a routed event carries along its route
//! (TREE-03).
//!
//! `RoutedEventArgs` and `SizeChangedEventArgs` moved to `uno_props::events` in Phase 4 plan
//! 04-01 (F-7); re-exported here so `uno_element::routed_event_args` and the crate-root
//! exports keep the same paths.

pub use uno_props::events::{RoutedEventArgs, SizeChangedEventArgs};
