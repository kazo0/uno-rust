//! Elements and trees (TREE-01/02/03, OBJM-07): observable collections, UIElement..UserControl,
//! logical/visual trees, enter/leave, deferred Loaded, name scopes, routed events, activation.
//!
//! Filled by plans 02-11, 02-12, 02-13, 02-15 and 02-16. Plan 02-11 lands the observable
//! collections: the non-generic `ObservableVector` over `Value`, `DependencyObjectCollection`
//! and `ItemCollection`. Plan 02-12 lands the Phase 2 element object model, the
//! `UIElementCollection` with parent management, `VisualTreeHelper` and activation by name.

#![forbid(unsafe_code)]

pub mod activation;
pub mod canvas;
pub mod dependency_object_collection;
pub mod framework_element;
pub mod item_collection;
pub mod observable_vector;
pub mod panel;
pub mod ui_element;
pub mod ui_element_collection;
pub mod visual_tree_helper;

pub use activation::{ActivationError, VTABLES, activate, activate_type};
pub use canvas::Canvas;
pub use dependency_object_collection::DependencyObjectCollection;
pub use framework_element::FrameworkElement;
pub use item_collection::ItemCollection;
pub use observable_vector::{CollectionChange, CollectionError, ObservableVector, VectorChangedFn};
pub use panel::Panel;
pub use ui_element::UIElement;
pub use ui_element_collection::UIElementCollection;
pub use visual_tree_helper::VisualTreeHelper;
