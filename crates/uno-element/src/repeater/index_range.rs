//! `IndexRange`: an inclusive `[begin, end]` range of selected indices in a `SelectionNode`
//! (LAYT-04, D-08a). Internal.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/IndexRange.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/IndexRange.cs

/// Inclusive range `[begin, end]`; the default is `[-1, -1]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IndexRange {
    begin: i32,
    end: i32,
}

impl Default for IndexRange {
    fn default() -> Self {
        IndexRange { begin: -1, end: -1 }
    }
}

impl IndexRange {
    /// `IndexRange(begin, end)`: out-of-order pairs are swapped.
    pub(crate) fn new(begin: i32, end: i32) -> Self {
        IndexRange {
            begin: begin.min(end),
            end: begin.max(end),
        }
    }

    pub(crate) fn begin(&self) -> i32 {
        self.begin
    }

    pub(crate) fn end(&self) -> i32 {
        self.end
    }

    pub(crate) fn contains(&self, index: i32) -> bool {
        index >= self.begin && index <= self.end
    }

    /// `Split(splitIndex, before, after)`: `before` is `[begin, split]`; `after` is
    /// `[split + 1, end]` when non-empty (the returned flag), else the default range.
    pub(crate) fn split(&self, split_index: i32) -> (IndexRange, Option<IndexRange>) {
        debug_assert!(self.contains(split_index));
        let before = IndexRange::new(self.begin, split_index);
        let after = (split_index < self.end).then(|| IndexRange::new(split_index + 1, self.end));
        (before, after)
    }

    pub(crate) fn intersects(&self, other: &IndexRange) -> bool {
        self.begin <= other.end && self.end >= other.begin
    }
}
