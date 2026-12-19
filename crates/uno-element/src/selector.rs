//! `Microsoft.UI.Xaml.Controls.Primitives.Selector`: the class vtable that makes `Selector` a
//! subclassable base (ABI-02); the selection model is ported in `selectors/selector.rs`
//! (Phase 8 plan 08-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Selector_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/Selector.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.Selector
//!
//! `Selector` is abstract in the API model, so it is never activated itself; `ListBox` and
//! `ListViewBase` chain to this vtable. The shared `activation::VTABLES` slice keeps its entry
//! at `TypeIndex(401)` through the re-export below, so no shared file changed when the model
//! moved into the `selectors/` family.

pub use crate::selectors::selector::Selector;
