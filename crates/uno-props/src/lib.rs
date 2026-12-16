//! Dependency property system (OBJM-02/03/04/05): non-generic `Value`, `DependencyProperty`,
//! `DependencyObject`, `ClassVTable`, sparse store, WinUI value precedence, inheritance resolution.
//!
//! Filled by plans 02-09, 02-10, 02-12, 02-13 and 02-15. Plan 02-09 lands the core: `Value`,
//! `ClassVTable`, `DependencyObject`, the sparse store with Local and Default resolution, the
//! change-callout pipeline with observers, host-defined custom DPs with `PropertyMetadata`
//! (default, `CreateDefaultValueCallback`, changed), `Foreign` values and `SolidColorBrush`.

#![forbid(unsafe_code)]

pub mod class_vtable;
pub mod dependency_object;
pub mod dependency_property;
pub mod property_system;
pub mod solid_color_brush;
pub mod value;

pub use class_vtable::ClassVTable;
pub use dependency_object::{DependencyObject, LocalValue, PropertyChangedCallbackFn};
pub use dependency_property::{
    ChangedFn, CreateDefaultFn, DependencyProperty, PropertyChange, PropertyError, PropertyMetadata,
};
pub use solid_color_brush::SolidColorBrush;
pub use value::{StructValue, Value};
