//! `Microsoft.UI.Xaml.RoutedEvent`: event identity and handler records (TREE-03).
//!
//! The event types and the per-element handler list moved to `uno_props::events` in Phase 4
//! plan 04-01 (F-7) so lower crates can raise direct XAML events; re-exported here so
//! `uno_element::routed_event` and the crate-root exports keep the same paths.

pub use uno_props::events::{EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
