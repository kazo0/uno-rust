//! The type-erased observable-collection seam used by binding indexers (BIND-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Collection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/DOCollection.cpp
//!
//! A binding path indexer (`Items[0]`) reads through the collection's indexer and listens for
//! `VectorChanged`. `uno-binding` sits below `uno-element`, so it cannot name the concrete
//! `ObservableVector` stored in a collection object's `class_data`; the collection class's
//! vtable exposes it through [`crate::class_vtable::ClassVTable::collection`] as a
//! `Rc<dyn CollectionSource>`. The callback and change kinds are the WinRT
//! `Windows.Foundation.Collections` vocabulary shared with `uno-element`'s observable vector.

use std::ffi::c_void;

use crate::value::Value;

/// The kind of change a vector mutation raises, numbered as WinRT
/// `Windows.Foundation.Collections.CollectionChange`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum CollectionChange {
    Reset = 0,
    ItemInserted = 1,
    ItemRemoved = 2,
    ItemChanged = 3,
}

/// `VectorChanged` observer: a C-ABI callback plus its context pointer.
///
/// `change` and `index` describe the mutation that just happened; `index` is 0 for `Reset`.
pub type VectorChangedFn = extern "C" fn(ctx: *mut c_void, change: CollectionChange, index: u32);

/// A collection a binding indexer can read and observe (WinRT `IObservableVector<object>`).
///
/// Implemented by `uno-element`'s `ObservableVector`; stored type-erased so a `ClassVTable`
/// hook can hand it to the binding engine without an upward dependency.
pub trait CollectionSource {
    /// Number of items (`IObservableVector.Size`).
    fn size(&self) -> u32;
    /// The item at `index`, cloned out; `None` when out of range.
    fn get_at(&self, index: u32) -> Option<Value>;
    /// Replaces the item at `index`; returns whether the write was accepted.
    fn set_at(&self, index: u32, value: Value) -> bool;
    /// Registers a `VectorChanged` observer and returns its token.
    fn add_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64;
    /// Registers a binding or control that must still see changes during loop recovery.
    #[doc(hidden)]
    fn add_framework_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        self.add_vector_changed(callback, ctx)
    }
    /// Removes the observer registered under `token`.
    fn remove_vector_changed(&self, token: u64);
}
