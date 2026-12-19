//! `Microsoft.UI.Xaml.Controls.IndexPath`: an immutable path of indices into nested data
//! (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/IndexPath.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/IndexPath.cs
//! Implements: Microsoft.UI.Xaml.Controls.IndexPath
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/IndexPathTests.mux.cs
//!
//! The path lives in the object's class data (`m_path`). `GetAt` with an index outside the path
//! returns `None` where WinUI's `m_path.at(index)` throws `out_of_range` (T-07-46).

use std::cmp::Ordering;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_INDEXPATH;
use uno_props::{ClassVTable, DependencyObject};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

struct IndexPathData {
    path: Vec<i32>,
}

static INDEX_PATH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INDEXPATH),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_index_path),
    ..ClassVTable::EMPTY
};

fn create_index_path(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &INDEX_PATH_VTABLE);
    object.set_class_data(IndexPathData { path: Vec::new() });
    object
}

fn make(path: Vec<i32>) -> Strong<DependencyObject> {
    let object = create_index_path(TypeIndex(TYPE_INDEXPATH));
    object.class_data_mut::<IndexPathData, _>(|data| data.path = path);
    object
}

/// Entry points for `Microsoft.UI.Xaml.Controls.IndexPath`.
pub struct IndexPath;

impl IndexPath {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &INDEX_PATH_VTABLE
    }

    /// `CreateFrom(index)`: a one-level path.
    pub fn create_from(index: i32) -> Strong<DependencyObject> {
        make(vec![index])
    }

    /// `CreateFrom(groupIndex, itemIndex)`: a two-level path.
    pub fn create_from_group_and_item_index(
        group_index: i32,
        item_index: i32,
    ) -> Strong<DependencyObject> {
        make(vec![group_index, item_index])
    }

    /// `CreateFromIndices(indices)`: `None` (a null vector) makes the empty path.
    pub fn create_from_indices(indices: Option<&[i32]>) -> Strong<DependencyObject> {
        make(indices.map_or_else(Vec::new, <[i32]>::to_vec))
    }

    /// `GetSize()`.
    pub fn get_size(path: &DependencyObject) -> i32 {
        path.class_data::<IndexPathData, _>(|data| data.path.len() as i32)
            .unwrap_or(0)
    }

    /// `GetAt(index)`: `None` when `index` is outside the path (WinUI throws `out_of_range`).
    pub fn get_at(path: &DependencyObject, index: i32) -> Option<i32> {
        let index = usize::try_from(index).ok()?;
        path.class_data::<IndexPathData, _>(|data| data.path.get(index).copied())
            .flatten()
    }

    /// The indices, copied out.
    pub fn indices(path: &DependencyObject) -> Vec<i32> {
        path.class_data::<IndexPathData, _>(|data| data.path.clone())
            .unwrap_or_default()
    }

    /// `CompareTo(rhs)` (IndexPath.cpp:51-92): -1, 0 or 1. An empty path compares by size;
    /// otherwise element-wise up to the shorter length, then by size.
    pub fn compare_to(path: &DependencyObject, rhs: &DependencyObject) -> i32 {
        let lhs = Self::indices(path);
        let rhs = Self::indices(rhs);
        let ordering = if lhs.is_empty() || rhs.is_empty() {
            lhs.len().cmp(&rhs.len())
        } else {
            lhs.iter()
                .zip(&rhs)
                .map(|(l, r)| l.cmp(r))
                .find(|o| *o != Ordering::Equal)
                .unwrap_or_else(|| lhs.len().cmp(&rhs.len()))
        };
        ordering as i32
    }

    /// `ToString()` (IndexPath.cpp:98-108): `R` followed by `.index` per level.
    pub fn to_string(path: &DependencyObject) -> String {
        let mut result = String::from("R");
        for index in Self::indices(path) {
            result.push('.');
            result.push_str(&index.to_string());
        }
        result
    }

    /// `IsValid()`: every index is non-negative.
    pub fn is_valid(path: &DependencyObject) -> bool {
        path.class_data::<IndexPathData, _>(|data| data.path.iter().all(|&i| i >= 0))
            .unwrap_or(true)
    }

    /// `CloneWithChildIndex(childIndex)`: this path with `child_index` appended.
    pub fn clone_with_child_index(
        path: &DependencyObject,
        child_index: i32,
    ) -> Strong<DependencyObject> {
        let mut indices = Self::indices(path);
        indices.push(child_index);
        make(indices)
    }
}
