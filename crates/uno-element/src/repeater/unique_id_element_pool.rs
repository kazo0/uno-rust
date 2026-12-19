//! `UniqueIdElementPool`: the elements an `ItemsRepeater` set aside during a Reset of a source
//! with a key-index mapping, keyed by unique id so the next layout pass reuses them (LAYT-04,
//! D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/UniqueIdElementPool.cpp
//!   winui@14364e6c src/controls/dev/Repeater/UniqueIdElementPool.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/UniqueIdElementPool.cs
//!
//! WinUI's pool reads the element's `VirtualizationInfo::UniqueId` in `Add` and calls
//! `ItemsSourceView::KeyFromIndex` in `Remove(index)`. The pool lives in the repeater's class
//! data here, so `ViewManager` resolves both keys before it borrows that data and passes them
//! in: no app code (`KeyFromIndex` is an app override) runs while the pool is borrowed
//! (ADR 0003). The map is ordered by key, as WinUI's `std::map`, so the end-of-pass clear walks
//! the leftovers in the same order. A duplicate unique id is refused (`Add` returns `false`)
//! where WinUI throws `E_FAIL` ("The unique id provided (...) is not unique.").

use std::collections::BTreeMap;

use uno_base::Strong;
use uno_props::DependencyObject;

/// Elements kept across a unique-id reset, keyed by unique id.
#[derive(Default)]
pub(crate) struct UniqueIdElementPool {
    element_map: BTreeMap<String, Strong<DependencyObject>>,
}

impl UniqueIdElementPool {
    /// `Add(element)` (UniqueIdElementPool.cpp:13-27): `false` when `unique_id` is already in
    /// the pool.
    pub(crate) fn add(&mut self, unique_id: &str, element: &Strong<DependencyObject>) -> bool {
        if self.element_map.contains_key(unique_id) {
            return false;
        }
        self.element_map.insert(unique_id.to_owned(), element.clone());
        true
    }

    /// `Remove(index)` (UniqueIdElementPool.cpp:29-44), with `key = KeyFromIndex(index)`.
    pub(crate) fn remove(&mut self, key: &str) -> Option<Strong<DependencyObject>> {
        self.element_map.remove(key)
    }

    /// `Clear()` (UniqueIdElementPool.cpp:46-50), handing back the elements in key order.
    pub(crate) fn drain(&mut self) -> Vec<Strong<DependencyObject>> {
        std::mem::take(&mut self.element_map).into_values().collect()
    }

    /// `IsEmpty()`.
    pub(crate) fn is_empty(&self) -> bool {
        self.element_map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_reuses_by_key_refuses_duplicates_and_drains_in_key_order() {
        let a = crate::Border::create();
        let b = crate::Border::create();
        let mut pool = UniqueIdElementPool::default();
        assert!(pool.add("b", &b));
        assert!(pool.add("a", &a));
        assert!(!pool.add("a", &b), "a unique id is accepted once");
        assert!(pool.remove("missing").is_none());
        let drained = pool.drain();
        assert!(drained[0].ptr_eq(&a) && drained[1].ptr_eq(&b));
        assert!(pool.is_empty());
    }
}
