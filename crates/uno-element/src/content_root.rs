//! `ContentRoot`: owns a root visual and makes its tree live (TREE-01, LAYT-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContentRoot.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/VisualTree.cpp
//!   winui@14364e6c src/dxaml/xcp/components/scaling/RootScale.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContentRoot.cs
//!
//! Only the root-visual ownership slice of WinUI's `CContentRoot`/`VisualTree` is ported:
//! setting the root visual leaves the old tree, enters the new one and requests the Loaded
//! raise on the next tick (`VisualTree::SetPublicRootVisual` -> `RaisePendingLoadedRequests`,
//! VisualTree.cpp:499). The root's rasterization scale (`RootScale::GetRasterizationScaleForElement`)
//! and the window size feed layout rounding and `update_layout` (LAYT-10); Focus, input and
//! XamlRoot are later phases.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::SizeF;

use crate::event_manager::{has_dispatcher, request_raise_loaded_on_next_tick};
use crate::live_tree::{self, LiveTreeError};
use crate::ui_element::is_ui_element;

struct ContentRootState {
    root_visual: RefCell<Option<Strong<DependencyObject>>>,
    rasterization_scale: Cell<f32>,
    size: Cell<SizeF>,
    /// The window size the last `update_layout` pass ran with (`m_previousPluginWidth`/
    /// `m_previousPluginHeight` in `CLayoutManager`); a change forces a measure pass
    /// (LayoutManager.cpp:254-262).
    previous_layout_size: Cell<Option<SizeF>>,
}

thread_local! {
    /// Root element address -> the content root that owns it, so an element can find its
    /// rasterization scale by walking parents to the root (`RootScale::GetRasterizationScaleForElement`).
    static ROOT_REGISTRY: RefCell<Vec<(usize, Weak<ContentRootState>)>> = const { RefCell::new(Vec::new()) };
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn unregister_root(root: &DependencyObject) {
    let ptr = address(root);
    ROOT_REGISTRY.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|(p, _)| *p != ptr);
    });
}

fn register_root(root: &Strong<DependencyObject>, state: &Rc<ContentRootState>) {
    let ptr = address(root);
    ROOT_REGISTRY.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|(_, weak)| weak.strong_count() > 0);
        roots.retain(|(p, _)| *p != ptr);
        roots.push((ptr, Rc::downgrade(state)));
    });
}

/// A content root: the owner of one live element tree.
pub struct ContentRoot {
    state: Rc<ContentRootState>,
}

impl Default for ContentRoot {
    fn default() -> Self {
        ContentRoot::new()
    }
}

impl ContentRoot {
    /// An empty content root with rasterization scale 1.0 and a zero window size.
    pub fn new() -> ContentRoot {
        ContentRoot {
            state: Rc::new(ContentRootState {
                root_visual: RefCell::new(None),
                rasterization_scale: Cell::new(1.0),
                size: Cell::new(SizeF::default()),
                previous_layout_size: Cell::new(None),
            }),
        }
    }

    /// The current root visual.
    pub fn root_visual(&self) -> Option<Strong<DependencyObject>> {
        self.state.root_visual.borrow().clone()
    }

    /// The root's rasterization scale (`XamlRoot.RasterizationScale`), default 1.0.
    pub fn rasterization_scale(&self) -> f32 {
        self.state.rasterization_scale.get()
    }

    /// Sets the rasterization scale used by layout rounding for the tree (D-03).
    pub fn set_rasterization_scale(&self, scale: f32) {
        self.state.rasterization_scale.set(scale);
    }

    /// The logical window size the content is laid out against.
    pub fn size(&self) -> SizeF {
        self.state.size.get()
    }

    /// Sets the logical window size used by `update_layout`.
    pub fn set_size(&self, size: SizeF) {
        self.state.size.set(size);
    }

    /// The window size the last `update_layout` pass ran with, or `None` before the first pass.
    pub(crate) fn previous_layout_size(&self) -> Option<SizeF> {
        self.state.previous_layout_size.get()
    }

    /// Records the window size of the layout pass that just ran.
    pub(crate) fn set_previous_layout_size(&self, size: SizeF) {
        self.state.previous_layout_size.set(Some(size));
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
        let old = self.state.root_visual.replace(root.clone());
        if let Some(old) = &old {
            unregister_root(old);
            live_tree::leave(old);
        }
        if let Some(root) = &root {
            register_root(root, &self.state);
            live_tree::enter(root);
        }
        request_raise_loaded_on_next_tick()
    }
}

/// The rasterization scale layout rounding uses for `element`
/// (`RootScale::GetRasterizationScaleForElement`): the owning content root's scale, or 1.0 when
/// the element is not in a live tree. A non-positive or non-finite scale is treated as 1.0
/// (edge-probe assumption recorded in the plan SUMMARY).
pub(crate) fn rasterization_scale_for(element: &DependencyObject) -> f32 {
    let mut root_ptr = address(element);
    let mut parent = element.parent();
    while let Some(current) = parent {
        root_ptr = address(&current);
        parent = current.parent();
    }
    let scale = ROOT_REGISTRY.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|(_, weak)| weak.strong_count() > 0);
        roots
            .iter()
            .find(|(ptr, _)| *ptr == root_ptr)
            .and_then(|(_, weak)| weak.upgrade())
            .map(|state| state.rasterization_scale.get())
            .unwrap_or(1.0)
    });
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}
