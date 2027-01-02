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
//! run the effective-viewport pass (LAYT-05) and `continue` when its handlers re-dirtied layout,
//! else raise the queued `SizeChanged` events and `continue` when that re-dirtied layout, raise
//! `LayoutUpdated`, and break once the tree is clean. The budget is WinUI's
//! `MaxLayoutIterations` (LayoutManager.h:151); exhausting it reports `AG_E_LAYOUT_CYCLE`
//! (`LayoutError::Cycle`) after clearing the SizeChanged queue instead of hanging.
//!
//! `RaiseSizeChangedEvents` (LayoutManager.cpp:571-605) drains the queue in batches: handlers
//! may enqueue more requests while they run, so the queue is moved out first and no borrow is
//! held across a handler call (ADR 0003). WinUI raises the batch in reverse queue order.
//!
//! The effective-viewport pass (LayoutManager.cpp:346-388, 619-666) runs only while at least one
//! element listens for `EffectiveViewportChanged`: the walk (`ui_element::effective_viewport_walk`)
//! queues the listeners whose values changed, and the queue is moved out before any handler runs.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;
use uno_types::{RectF, Size, SizeF};

use crate::content_root::{ContentRoot, ContentRootState};
use crate::event_manager::{has_handler, raise_direct_event};
use crate::framework_element::FrameworkElement;
use crate::layout_storage::LayoutStorage;
use crate::routed_event_args::{
    EffectiveViewportChangedEventArgs, RoutedEventArgs, SizeChangedEventArgs,
};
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
    /// RelativePanel `AG_E_RELATIVEPANEL_CIRCULAR_DEP` (`RPGraph.cpp:1107-1117`): a child's
    /// constraints form a cycle.
    RelativePanelCircularDependency,
    /// RelativePanel `AG_E_RELATIVEPANEL_NAME_NOT_FOUND` (`RPGraph.cpp:291-297`): a constraint
    /// names no child of the panel.
    RelativePanelNameNotFound,
    /// RelativePanel `AG_E_RELATIVEPANEL_REF_NOT_FOUND` (`RPGraph.cpp:315-319`): a constraint
    /// references an element that is not a child of the panel.
    RelativePanelReferenceNotFound,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::Cycle => f.write_str("layout cycle exceeded the iteration budget"),
            LayoutError::RelativePanelCircularDependency => {
                f.write_str("RelativePanel constraint graph has a circular dependency")
            }
            LayoutError::RelativePanelNameNotFound => {
                f.write_str("RelativePanel constraint names no child")
            }
            LayoutError::RelativePanelReferenceNotFound => {
                f.write_str("RelativePanel constraint references an element outside the panel")
            }
        }
    }
}

// A layout error raised during a measure/arrange callout (`MeasureOverride` in WinUI returns
// `E_FAIL` with an `AG_E_*` code; Rust overrides have no `Result` return, so the error is
// parked here and reported by `update_layout`).
thread_local! {
    static PENDING_LAYOUT_ERROR: Cell<Option<LayoutError>> = const { Cell::new(None) };
}

/// Records a layout error raised during a measure or arrange callout. The first error of the
/// pass wins, matching WinUI's fail-fast `IFC` propagation.
pub(crate) fn record_layout_error(error: LayoutError) {
    PENDING_LAYOUT_ERROR.with(|slot| {
        if slot.get().is_none() {
            slot.set(Some(error));
        }
    });
}

/// Takes and clears the layout error recorded during the last measure/arrange callout.
pub fn take_layout_error() -> Option<LayoutError> {
    PENDING_LAYOUT_ERROR.with(Cell::take)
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
    /// `m_isInUpdateLayout`: an `UpdateLayout` pass is running on this thread.
    in_update_layout: bool,
    /// `m_cMeasuresOnStack`: measure callouts currently running (`CLayoutManager::EnterMeasure`,
    /// LayoutManager.cpp:170-180).
    measures_on_stack: u32,
    /// `m_cArrangesOnStack`: arrange callouts currently running (`EnterArrange`).
    arranges_on_stack: u32,
    /// `m_sizeChangedQueue`: elements whose render size changed during arrange.
    size_changed_queue: Vec<SizeChangedQueueItem>,
    /// Elements with at least one `LayoutUpdated` handler (Uno's
    /// `_layoutUpdatedSubscribers`, EventManager.uno.cs:15). Weak so a dropped element leaves
    /// no reference behind.
    layout_updated_subscribers: Vec<Weak<DependencyObject>>,
    /// Elements with at least one `EffectiveViewportChanged` handler (WinUI's
    /// `SetWantsViewport(TRUE)`, uielement.cpp:1889-1893). The pass is skipped while empty.
    effective_viewport_listeners: Vec<Weak<DependencyObject>>,
    /// `m_effectiveViewportChangedQueue` (LayoutManager.h:253).
    effective_viewport_changed_queue: Vec<(Strong<DependencyObject>, EffectiveViewportChangedEventArgs)>,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static LAYOUT: ManuallyDrop<RefCell<LayoutState>> = ManuallyDrop::new(RefCell::new(LayoutState::default()));
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

/// `CLayoutManager::EnterMeasure`: counts an active measure callout so a re-entrant
/// `UpdateLayout` returns early (`m_cMeasuresOnStack`, LayoutManager.cpp:170-180).
pub(crate) fn enter_measure() {
    LAYOUT.with(|layout| layout.borrow_mut().measures_on_stack += 1);
}

/// `CLayoutManager::ExitMeasure` (LayoutManager.cpp:188-194).
pub(crate) fn exit_measure() {
    LAYOUT.with(|layout| {
        let mut state = layout.borrow_mut();
        state.measures_on_stack = state.measures_on_stack.saturating_sub(1);
    });
}

/// `CLayoutManager::EnterArrange` (LayoutManager.cpp:196-206).
pub(crate) fn enter_arrange() {
    LAYOUT.with(|layout| layout.borrow_mut().arranges_on_stack += 1);
}

/// `CLayoutManager::ExitArrange` (LayoutManager.cpp:208-214).
pub(crate) fn exit_arrange() {
    LAYOUT.with(|layout| {
        let mut state = layout.borrow_mut();
        state.arranges_on_stack = state.arranges_on_stack.saturating_sub(1);
    });
}

/// Whether an `UpdateLayout` pass or a measure or arrange callout runs on this thread.
pub(crate) fn is_in_layout() -> bool {
    LAYOUT.with(|layout| {
        let state = layout.borrow();
        state.in_update_layout || state.measures_on_stack != 0 || state.arranges_on_stack != 0
    })
}

/// Clears `m_isInUpdateLayout` when the pass returns or unwinds.
struct UpdateLayoutGuard;

impl Drop for UpdateLayoutGuard {
    fn drop(&mut self) {
        LAYOUT.with(|layout| layout.borrow_mut().in_update_layout = false);
    }
}

fn size_f64(size: SizeF) -> Size {
    Size {
        width: f64::from(size.width),
        height: f64::from(size.height),
    }
}

/// Adds `element` to a weak subscriber list once, pruning dead entries.
fn add_subscriber(list: &mut Vec<Weak<DependencyObject>>, element: &Strong<DependencyObject>) {
    let ptr = address(element);
    list.retain(|weak| weak.upgrade().is_some_and(|e| address(&e) != ptr));
    list.push(element.downgrade());
}

/// Drops `element` (and dead entries) from a weak subscriber list.
fn remove_subscriber(list: &mut Vec<Weak<DependencyObject>>, element: &DependencyObject) {
    let ptr = address(element);
    list.retain(|weak| weak.upgrade().is_some_and(|e| address(&e) != ptr));
}

/// The live members of a weak subscriber list, pruning dead entries.
fn live_subscribers(list: &mut Vec<Weak<DependencyObject>>) -> Vec<Strong<DependencyObject>> {
    list.retain(|weak| weak.upgrade().is_some());
    list.iter().filter_map(Weak::upgrade).collect()
}

/// Registers `element` as a `LayoutUpdated` subscriber (`EventManager.AddLayoutUpdatedEventHandler`,
/// EventManager.uno.cs:56).
pub(crate) fn add_layout_updated_subscriber(element: &Strong<DependencyObject>) {
    LAYOUT.with(|layout| add_subscriber(&mut layout.borrow_mut().layout_updated_subscribers, element));
}

/// Drops `element` from the `LayoutUpdated` subscribers
/// (`EventManager.RemoveLayoutUpdatedEventHandler`, EventManager.uno.cs:61).
pub(crate) fn remove_layout_updated_subscriber(element: &DependencyObject) {
    LAYOUT.with(|layout| {
        remove_subscriber(&mut layout.borrow_mut().layout_updated_subscribers, element);
    });
}

/// Registers `element` as an `EffectiveViewportChanged` listener (`SetWantsViewport(TRUE)`).
pub(crate) fn add_effective_viewport_listener(element: &Strong<DependencyObject>) {
    LAYOUT.with(|layout| {
        add_subscriber(&mut layout.borrow_mut().effective_viewport_listeners, element);
    });
}

/// Drops `element` from the `EffectiveViewportChanged` listeners (`SetWantsViewport(FALSE)`).
pub(crate) fn remove_effective_viewport_listener(element: &DependencyObject) {
    LAYOUT.with(|layout| {
        remove_subscriber(&mut layout.borrow_mut().effective_viewport_listeners, element);
    });
}

/// `CLayoutManager::EnqueueForEffectiveViewportChanged` (LayoutManager.cpp:619-636).
pub(crate) fn enqueue_for_effective_viewport_changed(
    element: &Strong<DependencyObject>,
    args: EffectiveViewportChangedEventArgs,
) {
    LAYOUT.with(|layout| {
        layout
            .borrow_mut()
            .effective_viewport_changed_queue
            .push((element.clone(), args));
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

/// Routes a child removed from a live container through a [`TransitionTarget`] when the
/// container (or the child) declares an `AddDeleteThemeTransition` (ANIM-03, D-07). The target
/// keeps the child alive and renders its fade-out until the storyboard completes, then runs the
/// normal leave sequence. Returns `true` when the target owns the leave sequence; `false` means
/// the caller must leave the child immediately.
///
/// [`TransitionTarget`]: crate::transition_target::TransitionTarget
pub(crate) fn begin_delete_transition(
    owner: &Strong<DependencyObject>,
    child: &Strong<DependencyObject>,
) -> bool {
    crate::transition_target::TransitionTarget::begin_leave(owner, child)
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
    let subscribers =
        LAYOUT.with(|layout| live_subscribers(&mut layout.borrow_mut().layout_updated_subscribers));
    for element in subscribers {
        let mut args = RoutedEventArgs::new();
        raise_direct_event(&element, FrameworkElement::LAYOUT_UPDATED, &mut args);
    }
}

/// The effective-viewport pass (LayoutManager.cpp:346-388): when any element listens, walk the
/// listeners against the root's arrange rect, then raise the queued changes in queue order
/// (`RaiseEffectiveViewportChangedEvents`, :638-666). The queue is moved out before any handler
/// runs and no `LAYOUT` borrow is held across a handler (ADR 0003). Returns whether any event
/// was raised.
fn run_effective_viewport_pass(root: &ContentRootState, arrange_rect: RectF) -> bool {
    let listeners =
        LAYOUT.with(|layout| live_subscribers(&mut layout.borrow_mut().effective_viewport_listeners));
    if listeners.is_empty() {
        return false;
    }
    crate::ui_element::effective_viewport_walk(root, arrange_rect, &listeners);
    let queue =
        LAYOUT.with(|layout| std::mem::take(&mut layout.borrow_mut().effective_viewport_changed_queue));
    let raised = !queue.is_empty();
    for (element, payload) in queue {
        // `ShouldRaiseEvent`: a handler removed by an earlier one in this batch is not raised.
        if !has_handler(&element, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED) {
            continue;
        }
        let mut args = RoutedEventArgs::new();
        args.set_payload(payload);
        raise_direct_event(&element, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, &mut args);
    }
    raised
}

/// `CLayoutManager::UpdateLayout`'s cleanup: the SizeChanged queue is emptied and its
/// `LF_SIZE_CHANGED` flags cleared.
fn clear_size_changed_queue() {
    let (drained, _viewport_queue) = LAYOUT.with(|layout| {
        let mut state = layout.borrow_mut();
        (
            std::mem::take(&mut state.size_changed_queue),
            std::mem::take(&mut state.effective_viewport_changed_queue),
        )
    });
    for item in drained {
        item.element.with_layout_storage::<LayoutStorage, _>(|state| state.size_changed = false);
    }
}

/// Lays out the content root's tree against the root's window size: WinUI's
/// `CLayoutManager::UpdateLayout` loop (LayoutManager.cpp:226-488).
///
/// Returns [`LayoutError::Cycle`] when layout is still dirty after [`MAX_LAYOUT_ITERATIONS`]
/// iterations, with the SizeChanged queue cleared.
///
/// Loaded events that wait for this layout are raised by the next frame or pump.
pub fn update_layout(root: &ContentRoot) -> Result<(), LayoutError> {
    update_layout_of_root(root.state())
}

fn update_layout_of_root(root: &ContentRootState) -> Result<(), LayoutError> {
    layout_pass(root)?;
    if !is_in_layout() {
        crate::event_manager::schedule_waiting_loaded();
    }
    Ok(())
}

/// `UIElement.UpdateLayout`: [`update_layout`] for the content root of `element`. Nothing happens
/// outside of a live tree or while a layout is running.
pub(crate) fn update_layout_of(element: &DependencyObject) {
    if let Some(root) = crate::content_root::root_state_for_element(element) {
        // A layout cycle is reported by the next frame, which runs the same pass.
        let _ = update_layout_of_root(&root);
    }
}

/// [`update_layout`] for the frame, which raises Loaded itself and needs no work item for it.
pub(crate) fn layout_pass(root: &ContentRootState) -> Result<(), LayoutError> {
    let Some(content) = root.root_visual() else {
        // A root with no content still lays out open popups (a parentless popup opens against
        // its XamlRoot's origin).
        crate::popup_root::layout(root);
        crate::popup_root::on_popups_placed(root);
        return Ok(());
    };
    let size: SizeF = root.size();
    let arrange_rect = RectF {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };

    // Anything to do? (LayoutManager.cpp:254-262): a window-size change, a dirty root or a
    // dirty popup child.
    let mut plugin_size_changed = root.previous_layout_size() != Some(size);
    if !plugin_size_changed
        && !UIElement::requires_layout(&content)
        && !crate::popup_root::popups_require_layout(root)
    {
        return Ok(());
    }

    // Prevent re-entrancy (LayoutManager.cpp:265-267): a pass already running on this thread,
    // or any measure/arrange callout on the stack, makes this call a no-op.
    if is_in_layout() {
        return Ok(());
    }
    LAYOUT.with(|layout| layout.borrow_mut().in_update_layout = true);
    let _guard = UpdateLayoutGuard;
    // Discard any error left over from a detached measure/arrange call before this pass.
    let _ = take_layout_error();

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
            // Popup layer layout (`CPopupRoot::MeasureOverride`/`ArrangeOverride`, Popup.cpp:
            // 4043-4179): measures and arranges each open popup's child at the popup's offsets.
            crate::popup_root::layout(root);
            if UIElement::requires_layout(&content) || crate::popup_root::popups_require_layout(root)
            {
                continue;
            }
            // Effective-viewport pass (LayoutManager.cpp:346-388): after arrange, before
            // SizeChanged. A handler that re-dirtied layout sends the loop round again, so a
            // handler that always does is stopped by the iteration budget.
            if run_effective_viewport_pass(root, arrange_rect) && UIElement::requires_layout(&content) {
                continue;
            }
            raise_size_changed_events();
            if UIElement::requires_layout(&content) {
                continue;
            }
            // The popups have their last size now. A ComboBox starts the animation of its list,
            // whose first values are still in this frame.
            crate::popup_root::on_popups_placed(root);
            if UIElement::requires_layout(&content) {
                continue;
            }
            raise_layout_updated();
            if !UIElement::requires_layout(&content) {
                completed = true;
                break;
            }
        }
        // A measure/arrange override recorded a layout error (RelativePanel's AG_E_* codes):
        // stop the pass and report it instead of looping on a failed graph.
        if let Some(error) = take_layout_error() {
            clear_size_changed_queue();
            return Err(error);
        }
    }

    clear_size_changed_queue();
    if completed {
        // `CLayoutManager::UpdateLayout`'s transition phase: after the tree settles, start the
        // layout-pass transitions for elements that entered or whose slots moved (Pitfall 7).
        crate::layout_transition::finish_layout_pass(&content);
        Ok(())
    } else {
        Err(LayoutError::Cycle)
    }
}
