//! `IColorFilter`: opaque, backend-created color-filter handle (tint, color matrix, ...) passed
//! to layer draw verbs and produced by the factory (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IColorFilter.cs

use std::any::Any;

pub trait ColorFilter: Any {
    fn as_any(&self) -> &dyn Any;
}
