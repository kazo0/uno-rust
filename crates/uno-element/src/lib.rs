//! Elements and trees (TREE-01/02/03, OBJM-07): observable collections, UIElement..UserControl,
//! logical/visual trees, enter/leave, deferred Loaded, name scopes, routed events, activation.
//!
//! Filled by plans 02-11, 02-12, 02-13, 02-15 and 02-16. Plan 02-11 lands the observable
//! collections: the non-generic `ObservableVector` over `Value`, `DependencyObjectCollection`
//! and `ItemCollection`.

#![forbid(unsafe_code)]

pub mod dependency_object_collection;
pub mod item_collection;
pub mod observable_vector;

pub use dependency_object_collection::DependencyObjectCollection;
pub use item_collection::ItemCollection;
pub use observable_vector::{CollectionChange, CollectionError, ObservableVector, VectorChangedFn};
