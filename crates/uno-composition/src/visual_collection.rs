//! `VisualCollection`: the ordered bottom-to-top child list of a `ContainerVisual`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/VisualCollection.cs
//! Implements: Microsoft.UI.Composition.VisualCollection
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_VisualCollection.cs

use std::fmt;

use uno_base::Strong;

use crate::composition_object::{CompositionObject, KindData};
use crate::visual::Visual;

/// Errors from `VisualCollection` sibling-relative inserts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualCollectionError {
    /// The sibling passed to `InsertAbove`/`InsertBelow` is not in this collection
    /// (Uno's `ArgumentException("The sibling is not in this collection.")`).
    SiblingNotInCollection,
}

impl fmt::Display for VisualCollectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VisualCollectionError::SiblingNotInCollection => {
                write!(f, "the sibling is not in this collection")
            }
        }
    }
}

impl std::error::Error for VisualCollectionError {}

/// Handle onto a container visual's children. Cheap to clone (clones the owner reference).
#[derive(Clone)]
pub struct VisualCollection {
    pub(crate) owner: Strong<CompositionObject>,
}

impl VisualCollection {
    fn with_owner<R>(&self, f: impl FnOnce(&crate::visual::VisualData) -> R) -> R {
        let data = self.owner.data.borrow();
        match &*data {
            KindData::Visual(visual) => f(visual),
            _ => unreachable!("a VisualCollection always belongs to a visual"),
        }
    }

    fn with_owner_mut<R>(&self, f: impl FnOnce(&mut crate::visual::VisualData) -> R) -> R {
        let mut data = self.owner.data.borrow_mut();
        match &mut *data {
            KindData::Visual(visual) => f(visual),
            _ => unreachable!("a VisualCollection always belongs to a visual"),
        }
    }

    pub fn count(&self) -> usize {
        self.with_owner(|v| v.children.len())
    }

    pub fn at(&self, index: usize) -> Option<Visual> {
        self.with_owner(|v| v.children.get(index).map(|c| Visual::from_object(c.clone())))
    }

    pub fn to_vec(&self) -> Vec<Visual> {
        self.with_owner(|v| {
            v.children
                .iter()
                .map(|c| Visual::from_object(c.clone()))
                .collect()
        })
    }

    fn index_of(&self, child: &Visual) -> Option<usize> {
        self.with_owner(|v| v.children.iter().position(|c| c.ptr_eq(&child.object)))
    }

    fn attach(&self, child: &Visual) {
        let parent = self.owner.downgrade();
        child.with_data_mut(|v| {
            v.parent = Some(parent);
            v.dirty_transform = true;
        });
    }

    /// Inserts at the top of the list (rendered last, above every sibling).
    pub fn insert_at_top(&self, child: &Visual) {
        let index = self.count();
        self.insert_at(index, child);
    }

    /// Inserts at the bottom of the list (rendered first, below every sibling).
    pub fn insert_at_bottom(&self, child: &Visual) {
        self.insert_at(0, child);
    }

    /// Inserts directly above `sibling` (later in the list, rendered after it).
    pub fn insert_above(&self, new_child: &Visual, sibling: &Visual) -> Result<(), VisualCollectionError> {
        let index = self
            .index_of(sibling)
            .ok_or(VisualCollectionError::SiblingNotInCollection)?;
        self.insert_at(index + 1, new_child);
        Ok(())
    }

    /// Inserts directly below `sibling` (earlier in the list, rendered before it).
    pub fn insert_below(&self, new_child: &Visual, sibling: &Visual) -> Result<(), VisualCollectionError> {
        let index = self
            .index_of(sibling)
            .ok_or(VisualCollectionError::SiblingNotInCollection)?;
        self.insert_at(index, new_child);
        Ok(())
    }

    fn insert_at(&self, index: usize, child: &Visual) {
        self.with_owner_mut(|v| {
            v.children.insert(index, child.object.clone());
            v.children_order_dirty = true;
            v.dirty_transform = true;
        });
        self.attach(child);
    }

    /// Removes `child`; returns true when it was in this collection.
    pub fn remove(&self, child: &Visual) -> bool {
        let removed = self.with_owner_mut(|v| {
            if let Some(index) = v.children.iter().position(|c| c.ptr_eq(&child.object)) {
                let strong = v.children.remove(index);
                v.children_order_dirty = true;
                v.dirty_transform = true;
                Some(strong)
            } else {
                None
            }
        });
        let Some(removed) = removed else {
            return false;
        };
        child.with_data_mut(|v| {
            v.parent = None;
            v.dirty_transform = true;
        });
        // Dropped outside the owner borrow: releasing a subtree must never run under a borrow.
        drop(removed);
        true
    }

    /// Detaches every child. Dropped outside the owner borrow (iterative release).
    pub fn remove_all(&self) {
        let removed = self.with_owner_mut(|v| {
            if v.children.is_empty() {
                return Vec::new();
            }
            v.children_order_dirty = true;
            v.dirty_transform = true;
            std::mem::take(&mut v.children)
        });
        for child in &removed {
            let visual = Visual::from_object(child.clone());
            visual.with_data_mut(|v| {
                v.parent = None;
                v.dirty_transform = true;
            });
        }
        drop(removed);
    }
}
