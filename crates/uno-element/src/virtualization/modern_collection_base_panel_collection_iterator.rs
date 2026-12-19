//! `ModernCollectionBasePanel::CollectionIterator`: walks the panel's elements in layout order,
//! one item container at a time (LAYT-03). `Generate` advances it forward or backward from its
//! anchor.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_CollectionIterator_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_Partial.h (`CollectionIterator`, `ElementInfo`)
//!
//! Ported in 07-41: the constructors (`:10-25`), `Init` (`:27-70`), `MoveNext` (`:72-118`) and
//! `MovePrevious` (`:120-169`) for a non-grouped collection, which is "one big group" whose
//! backward walk stops at the first container. The cache manager is the total item count
//! the strategy already snapshots. The group-header branches (`isHeader()`,
//! `UpdateCurrentGroupInformation`, `:171-179`) need the cache manager's group information and
//! land with grouping in 08-04 (`tracking/deviations/07-26-mcbp-listview-only-files.md`).

/// `CollectionIterator::ElementInfo` for an item container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ElementInfo {
    pub(crate) group_index: i32,
    pub(crate) item_index: i32,
    pub(crate) start_item_index: i32,
    pub(crate) item_count_in_group: i32,
}

impl ElementInfo {
    /// `IndexInGroup`.
    pub(crate) fn index_in_group(&self) -> i32 {
        self.item_index - self.start_item_index
    }
}

/// `ModernCollectionBasePanel::CollectionIterator` over a non-grouped collection.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CollectionIterator {
    current: ElementInfo,
}

impl CollectionIterator {
    /// `CollectionIterator(cache, index, type)` (`:18-25`) for an item container. Do not use it
    /// to iterate over an empty collection.
    pub(crate) fn new(total_item_count: i32, index: i32) -> Self {
        let mut iterator = CollectionIterator {
            current: ElementInfo {
                group_index: 0,
                item_index: 0,
                start_item_index: 0,
                item_count_in_group: 0,
            },
        };
        iterator.init(total_item_count, index);
        iterator
    }

    /// `Init` (`:27-70`): non-grouped collections are treated as one big group.
    pub(crate) fn init(&mut self, total_item_count: i32, index: i32) {
        debug_assert!(index >= 0 && index < total_item_count);
        self.current = ElementInfo {
            group_index: 0,
            item_index: index,
            start_item_index: 0,
            item_count_in_group: total_item_count,
        };
    }

    /// `GetCurrent`.
    pub(crate) fn current(&self) -> ElementInfo {
        self.current
    }

    /// `MoveNext` (`:72-118`): the next container while the group has more items; there is no
    /// next group when not grouping.
    pub(crate) fn move_next(&mut self) -> bool {
        if self.current.index_in_group() < self.current.item_count_in_group - 1 {
            self.current.item_index += 1;
            true
        } else {
            false
        }
    }

    /// `MovePrevious` (`:120-169`): the previous container unless this is the first one of
    /// the (only) group.
    pub(crate) fn move_previous(&mut self) -> bool {
        if self.current.index_in_group() > 0 {
            self.current.item_index -= 1;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_a_non_grouped_collection_between_its_ends() {
        let mut iterator = CollectionIterator::new(3, 1);
        assert_eq!(iterator.current().item_index, 1);
        assert!(iterator.move_next());
        assert_eq!(iterator.current().item_index, 2);
        assert!(!iterator.move_next(), "the last container has no next element");
        assert_eq!(iterator.current().item_index, 2);
        assert!(iterator.move_previous());
        assert!(iterator.move_previous());
        assert_eq!(iterator.current().index_in_group(), 0);
        assert!(!iterator.move_previous(), "backward iteration stops at the first container");
        assert_eq!(iterator.current().item_count_in_group, 3);
    }
}
