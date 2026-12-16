//! `ContentRoot`: owns a root visual and makes its tree live (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContentRoot.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/VisualTree.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContentRoot.cs
//!
//! Only the root-visual ownership slice of WinUI's `CContentRoot`/`VisualTree` is ported:
//! setting the root visual leaves the old tree, enters the new one and requests the Loaded
//! raise on the next tick (`VisualTree::SetPublicRootVisual` -> `RaisePendingLoadedRequests`,
//! VisualTree.cpp:499). Focus, input, XamlRoot and layout are later phases.

use std::cell::RefCell;

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::event_manager::{has_dispatcher, request_raise_loaded_on_next_tick};
use crate::live_tree::{self, LiveTreeError};
use crate::ui_element::is_ui_element;

/// A content root: the owner of one live element tree.
#[derive(Default)]
pub struct ContentRoot {
    root_visual: RefCell<Option<Strong<DependencyObject>>>,
}

impl ContentRoot {
    /// An empty content root.
    pub fn new() -> ContentRoot {
        ContentRoot::default()
    }

    /// The current root visual.
    pub fn root_visual(&self) -> Option<Strong<DependencyObject>> {
        self.root_visual.borrow().clone()
    }

    /// Replaces the root visual. The old tree leaves (Unloaded queued parent first), the new
    /// tree enters synchronously, and Loaded is raised on the next `DispatcherQueue::pump`.
    ///
    /// Fails without changing anything when there is no dispatcher queue on this thread, when
    /// `root` is not a `UIElement`, or when it already has a parent.
    pub fn set_root_visual(&self, root: Option<Strong<DependencyObject>>) -> Result<(), LiveTreeError> {
        if !has_dispatcher() {
            return Err(LiveTreeError::NoDispatcherQueue);
        }
        if let Some(root) = &root {
            if !is_ui_element(root) {
                return Err(LiveTreeError::NotUIElement);
            }
            if root.parent().is_some() {
                return Err(LiveTreeError::AlreadyParented);
            }
        }
        let old = self.root_visual.replace(root.clone());
        if let Some(old) = &old {
            live_tree::leave(old);
        }
        if let Some(root) = &root {
            live_tree::enter(root);
        }
        request_raise_loaded_on_next_tick()
    }
}
