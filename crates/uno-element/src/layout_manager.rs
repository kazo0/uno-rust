//! The layout manager: the `CLayoutManager::UpdateLayout` loop with its 250-iteration cycle
//! guard, the SizeChanged queue and LayoutUpdated (LAYT-01, LAYT-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/layout/LayoutManager.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/LayoutManager.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContentRoot.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/EventManager.uno.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_Layouter_MeasureException.cs
//!
//! `CLayoutManager::UpdateLayout` (LayoutManager.cpp:226-488) runs one pass per iteration:
//! measure the root when it requires measure, else arrange it when it requires arrange, else
//! run the effective-viewport pass (LAYT-05, Phase 7 — an empty slot here), else raise the
//! queued `SizeChanged` events and `continue` when that re-dirtied layout, raise
//! `LayoutUpdated`, and break once the tree is clean. The budget is WinUI's
//! `MaxLayoutIterations` (LayoutManager.h:151); exhausting it reports `AG_E_LAYOUT_CYCLE`
//! (`LayoutError::Cycle`) after clearing the SizeChanged queue instead of hanging.
//!
//! `RaiseSizeChangedEvents` (LayoutManager.cpp:571-605) drains the queue in batches: handlers
//! may enqueue more requests while they run, so the queue is moved out first and no borrow is
//! held across a handler call (ADR 0003). WinUI raises the batch in reverse queue order.

use std::cell::RefCell;
use std::fmt;

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;
use uno_types::{RectF, Size, SizeF};

use crate::content_root::ContentRoot;
use crate::event_manager::{has_handler, raise_direct_event};
use crate::framework_element::FrameworkElement;
use crate::layout_storage::LayoutStorage;
use crate::routed_event_args::{RoutedEventArgs, SizeChangedEventArgs};
use crate::ui_element::UIElement;

/// `CLayoutManager::MaxLayoutIterations` (`LayoutManager.h:151`): the per-`UpdateLayout`
/// iteration budget. Underflowing it reports a layout cycle instead of hanging.
pub const MAX_LAYOUT_ITERATIONS: u32 = 250;

/// `CLayoutManager::WarningLayoutIterations` (`LayoutManager.h:154`): the last iterations
/// before the budget underflows, where WinUI records layout-cycle warning contexts for the
/// crash dump. Kept as WinUI's constant; the dump recording is host diagnostic tooling.
pub const WARNING_LAYOUT_ITERATIONS: u32 = 8;

/// Failure of a layout pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// Layout re-dirtied itself past [`MAX_LAYOUT_ITERATIONS`] (`AG_E_LAYOUT_CYCLE`).
    Cycle,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::Cycle => f.write_str("layout cycle exceeded the iteration budget"),
        }
    }
}

impl std::error::Error for LayoutError {}

/// One queued `SizeChanged` raise (`CLayoutManager::SizeChangedQueueItem`).
struct SizeChangedQueueItem {
    element: Strong<DependencyObject>,
    old_size: SizeF,
}

/// Per-UI-thread layout manager state (the single-threaded core drives one tree per thread).
#[derive(Default)]
struct LayoutState {
    /// `m_sizeChangedQueue`: elements whose render size changed during arrange.
    size_changed_queue: Vec<SizeChangedQueueItem>,
    /// Elements with at least one `LayoutUpdated` handler (Uno's
    /// `_layoutUpdatedSubscribers`, EventManager.uno.cs:15). Weak so a dropped element leaves
    /// no reference behind.
    layout_updated_subscribers: Vec<Weak<DependencyObject>>,
}

thread_local! {
    static LAYOUT: RefCell<LayoutState> = RefCell::new(LayoutState::default());
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn size_f64(size: SizeF) -> Size {
    Size {
        width: f64::from(size.width),
        height: f64::from(size.height),
    }
}

/// Registers `element` as a `LayoutUpdated` subscriber (`EventManager.AddLayoutUpdatedEventHandler`,
/// EventManager.uno.cs:56).
pub(crate) fn add_layout_updated_subscriber(element: &Strong<DependencyObject>) {
    let ptr = address(element);
    LAYOUT.with(|layout| {
        let mut state = layout.borrow_mut();
        state
            .layout_updated_subscribers
            .retain(|weak| weak.upgrade().is_some_and(|e| address(&e) != ptr));
        state.layout_updated_subscribers.push(element.downgrade());
    });
}

/// Drops `element` from the `LayoutUpdated` subscribers
/// (`EventManager.RemoveLayoutUpdatedEventHandler`, EventManager.uno.cs:61).
pub(crate) fn remove_layout_updated_subscriber(element: &DependencyObject) {
    let ptr = address(element);
    LAYOUT.with(|layout| {
        layout
            .borrow_mut()
            .layout_updated_subscribers
            .retain(|weak| weak.upgrade().is_some_and(|e| address(&e) != ptr));
    });
}

/// Queues `element` for `SizeChanged` with the render size it had before this arrange
/// (`CLayoutManager::EnqueueForSizeChanged`, LayoutManager.cpp:537-562): only elements that
/// listen for the event (`WantsSizeChanged`) and are not already queued (`LF_SIZE_CHANGED`).
pub(crate) fn enqueue_for_size_changed(element: &Strong<DependencyObject>, old_size: SizeF) {
    if !has_handler(element, FrameworkElement::SIZE_CHANGED) {
        return;
    }
    let already_queued =
        element.with_layout_storage::<LayoutStorage, _>(|state| state.size_changed);
    if already_queued {
        return;
    }
    element.with_layout_storage::<LayoutStorage, _>(|state| state.size_changed = true);
    LAYOUT.with(|layout| {
        layout.borrow_mut().size_changed_queue.push(SizeChangedQueueItem {
            element: element.clone(),
            old_size,
        });
    });
}

/// The number of pending `SizeChanged` raises (diagnostics for tests; WinUI exposes no
/// equivalent).
pub fn size_changed_queue_len() -> usize {
    LAYOUT.with(|layout| layout.borrow().size_changed_queue.len())
}

/// `CLayoutManager::RaiseSizeChangedEvents` (LayoutManager.cpp:571-605): drains the queue in
/// batches, raising each batch in reverse queue order. Handlers may queue more requests while
/// they run, so the queue is moved out before any handler is invoked (ADR 0003).
fn raise_size_changed_events() {
    loop {
        let batch = LAYOUT.with(|layout| std::mem::take(&mut layout.borrow_mut().size_changed_queue));
        if batch.is_empty() {
            break;
        }
        for item in batch.into_iter().rev() {
            item.element.with_layout_storage::<LayoutStorage, _>(|state| {
                state.size_changed = false;
            });
            let new_size = UIElement::render_size(&item.element);
            let mut args = RoutedEventArgs::new();
            args.set_size_changed(Some(SizeChangedEventArgs {
                previous_size: size_f64(item.old_size),
                new_size: size_f64(new_size),
            }));
            raise_direct_event(&item.element, FrameworkElement::SIZE_CHANGED, &mut args);
        }
    }
}

/// Raises `LayoutUpdated` on every subscribed element (`EventManager.RaiseLayoutUpdated`,
/// EventManager.uno.cs:66). The subscriber list is snapshotted first so elements added by a
/// handler are not visited in the same pass, as in WinUI.
fn raise_layout_updated() {
    let subscribers: Vec<Strong<DependencyObject>> = LAYOUT.with(|layout| {
        let mut state = layout.borrow_mut();
        state
            .layout_updated_subscribers
            .retain(|weak| weak.upgrade().is_some());
        state
            .layout_updated_subscribers
            .iter()
            .filter_map(Weak::upgrade)
            .collect()
    });
    for element in subscribers {
        let mut args = RoutedEventArgs::new();
        raise_direct_event(&element, FrameworkElement::LAYOUT_UPDATED, &mut args);
    }
}

/// `CLayoutManager::UpdateLayout`'s cleanup: the SizeChanged queue is emptied and its
/// `LF_SIZE_CHANGED` flags cleared.
fn clear_size_changed_queue() {
    let drained = LAYOUT.with(|layout| std::mem::take(&mut layout.borrow_mut().size_changed_queue));
    for item in drained {
        item.element.with_layout_storage::<LayoutStorage, _>(|state| state.size_changed = false);
    }
}

/// Lays out the content root's tree against the root's window size: WinUI's
/// `CLayoutManager::UpdateLayout` loop (LayoutManager.cpp:226-488).
///
/// Returns [`LayoutError::Cycle`] when layout is still dirty after [`MAX_LAYOUT_ITERATIONS`]
/// iterations, with the SizeChanged queue cleared.
pub fn update_layout(root: &ContentRoot) -> Result<(), LayoutError> {
    let Some(content) = root.root_visual() else {
        return Ok(());
    };
    let size: SizeF = root.size();
    let arrange_rect = RectF {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };

    // Anything to do? (LayoutManager.cpp:254-262): a window-size change or a dirty root.
    let mut plugin_size_changed = root.previous_layout_size() != Some(size);
    if !plugin_size_changed && !UIElement::requires_layout(&content) {
        return Ok(());
    }

    let mut remaining = MAX_LAYOUT_ITERATIONS;
    let mut completed = false;
    while remaining > 0 {
        remaining -= 1;
        if plugin_size_changed || UIElement::requires_measure(&content) {
            UIElement::measure(&content, size);
            plugin_size_changed = false;
            root.set_previous_layout_size(size);
        } else if UIElement::requires_arrange(&content) {
            UIElement::arrange(&content, arrange_rect);
        } else {
            // Effective-viewport pass: LAYT-05, Phase 7 (no-op slot; WinUI calls
            // EffectiveViewportWalk here).
            raise_size_changed_events();
            if UIElement::requires_layout(&content) {
                continue;
            }
            raise_layout_updated();
            if !UIElement::requires_layout(&content) {
                completed = true;
                break;
            }
        }
    }

    clear_size_changed_queue();
    if completed {
        Ok(())
    } else {
        Err(LayoutError::Cycle)
    }
}
