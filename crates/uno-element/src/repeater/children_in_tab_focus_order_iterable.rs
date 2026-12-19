//! `ChildrenInTabFocusOrderIterable`: the `ItemsRepeater` children in tab focus order
//! (CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ChildrenInTabFocusOrderIterable.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ChildrenInTabFocusOrderIterable.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ChildrenInTabFocusOrderIterable.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterFocusTests.mux.cs
//!
//! `First()` snapshots the repeater's children, keeps the realized ones (`IsRealized`: held by
//! the layout or in the pinned pool) and sorts them by their virtualization index. The
//! iterator then yields them in that order. `ItemsRepeater` registers the iterable through the
//! `children_in_tab_focus_order` vtable slot (`UIElement.GetChildrenInTabFocusOrder`), which
//! `FocusProperties::GetFocusChildrenInTabOrderIterator` reads during tab-stop searches.

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

use crate::repeater::items_repeater::ItemsRepeater;
use crate::repeater::view_manager;

/// `ChildrenInTabFocusOrderIterable` (`ChildrenInTabFocusOrderIterable.h:9-22`).
pub struct ChildrenInTabFocusOrderIterable {
    repeater: Weak<DependencyObject>,
}

impl ChildrenInTabFocusOrderIterable {
    /// `ChildrenInTabFocusOrderIterable(repeater)`.
    pub fn new(repeater: &Strong<DependencyObject>) -> Self {
        Self {
            repeater: repeater.downgrade(),
        }
    }

    /// `First()`: the iterator over the realized children sorted by index.
    pub fn first(&self) -> ChildrenInTabFocusOrderIterator {
        ChildrenInTabFocusOrderIterator {
            children: self
                .repeater
                .upgrade()
                .map(|repeater| children_in_tab_focus_order(&repeater))
                .unwrap_or_default(),
            index: 0,
        }
    }
}

/// `ChildrenInTabFocusOrderIterator` (`ChildrenInTabFocusOrderIterable.h:24-39`).
pub struct ChildrenInTabFocusOrderIterator {
    children: Vec<Strong<DependencyObject>>,
    index: usize,
}

impl Iterator for ChildrenInTabFocusOrderIterator {
    type Item = Strong<DependencyObject>;

    fn next(&mut self) -> Option<Self::Item> {
        let child = self.children.get(self.index)?.clone();
        self.index += 1;
        Some(child)
    }
}

/// `UIElement.GetChildrenInTabFocusOrder` for `ItemsRepeater`: the realized children sorted by
/// virtualization index.
pub(crate) fn children_in_tab_focus_order(
    repeater: &DependencyObject,
) -> Vec<Strong<DependencyObject>> {
    let mut realized: Vec<(i32, Strong<DependencyObject>)> =
        view_manager::all_children(repeater)
            .into_iter()
            .filter_map(|element| {
                let info = ItemsRepeater::virtualization_info(repeater, &element)?;
                info.is_realized()
                    .then_some((info.index(), element))
            })
            .collect();
    realized.sort_by_key(|(index, _)| *index);
    realized.into_iter().map(|(_, element)| element).collect()
}
