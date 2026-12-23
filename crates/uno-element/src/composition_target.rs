//! The frame pipeline: update layout, synchronise element visuals, re-record render-dirty
//! elements and commit the visual tree into a frozen `FrameSnapshot` (APP-04, REND-01, D-13,
//! D-18).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositionTarget.RenderScheduling.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/CoreServices.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CompositionTarget.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp (`CallPerFrameCallback`, the
//!     Rendering and phased-work slots of `CCoreServices::Tick`)
//!
//! `frame` is synchronous and reads no clock: the host supplies `now_ns`, which ticks the
//! animation time manager first (`CCoreServices::Tick` ticks the time manager before layout
//! and drawing), and drives the pass. Elements that are render-dirty re-record their own
//! content through the class `record` slot into their visual's `content` record; the
//! `Compositor` then records only visuals whose content or transform changed and flattens the
//! tree into a `Send` snapshot.

use std::cell::{Cell, RefCell};

use uno_base::Strong;
use uno_composition::{Compositor, ContainerVisual, FrameSnapshot, Visual};
use uno_gfx::{DrawingFactory, RectF};
use uno_props::DependencyObject;
use uno_props::visual_sync::{FORCE, RECORD, SYNC, mark_render_path, mark_self, peek, take};

use crate::content_root::ContentRoot;
use crate::layout_manager::{LayoutError, update_layout};
use crate::live_tree::children_of;
use crate::ui_element::{UIElement, container_children};

/// A `CompositionTarget.Rendering` handler (event 3849): `(ctx, rendering_time_ns)`.
pub type RenderingHandler = fn(ctx: usize, rendering_time_ns: u64);

/// Identifies a registered `CompositionTarget.Rendering` handler; ids are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderingToken(u64);

thread_local! {
    /// `Compositor.GetSharedCompositor()` (Uno): one lean compositor per UI thread.
    static SHARED_COMPOSITOR: Compositor = Compositor::new();
    /// `CompositionTarget.Rendering` subscribers, in registration order.
    static RENDERING_HANDLERS: RefCell<Vec<(u64, RenderingHandler, usize)>> =
        const { RefCell::new(Vec::new()) };
    /// Phased-work callbacks (`PhasedWorkDistributor` workers), in registration order.
    static PHASED_WORK: RefCell<Vec<(u64, PhasedWork, usize)>> = const { RefCell::new(Vec::new()) };
    /// The next registration id (shared by Rendering and phased-work tokens).
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

fn next_id() -> u64 {
    NEXT_ID.with(|id| {
        let value = id.get();
        id.set(value + 1);
        value
    })
}

/// Subscribes `handler` to `CompositionTarget.Rendering`. A handler added while Rendering is
/// being raised first runs on the next frame.
pub fn add_rendering_handler(handler: RenderingHandler, ctx: usize) -> RenderingToken {
    let id = next_id();
    RENDERING_HANDLERS.with(|h| h.borrow_mut().push((id, handler, ctx)));
    RenderingToken(id)
}

/// Unsubscribes the handler `token` names; an unknown or already removed token is ignored.
pub fn remove_rendering_handler(token: RenderingToken) {
    RENDERING_HANDLERS.with(|h| h.borrow_mut().retain(|(id, ..)| *id != token.0));
}

/// Whether any `CompositionTarget.Rendering` handler is registered
/// (`FxCallbacks::CompositionTarget_HasHandlers`).
pub fn has_rendering_handlers() -> bool {
    RENDERING_HANDLERS.with(|h| !h.borrow().is_empty())
}

/// `CCoreServices::CallPerFrameCallback`: raises Rendering to a snapshot of the handlers (no
/// borrow is held across the callouts, ADR 0003). Returns whether any handler ran.
fn raise_rendering(rendering_time_ns: u64) -> bool {
    let snapshot: Vec<(RenderingHandler, usize)> = RENDERING_HANDLERS
        .with(|h| h.borrow().iter().map(|(_, f, ctx)| (*f, *ctx)).collect());
    for (handler, ctx) in &snapshot {
        handler(*ctx, rendering_time_ns);
    }
    !snapshot.is_empty()
}

/// A phased-work callback: `(ctx, now_ns, budget_ns) -> work remains`.
pub type PhasedWork = fn(ctx: usize, now_ns: u64, budget_ns: u64) -> bool;

/// Identifies a registered phased-work callback; ids are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhasedWorkToken(u64);

/// The per-frame phased-work budget: BuildTreeScheduler's `m_budgetInMs = 40.0`
/// (winui@14364e6c src/controls/dev/Repeater/BuildTreeScheduler.cpp). Measured against pump
/// time only; the core reads no clock.
const PHASED_WORK_BUDGET_NS: u64 = 40_000_000;

/// Registers `work`, called every frame after the second layout pass until unregistered. A
/// callback registered while phased work runs is first called on the next frame.
pub fn register_phased_work(work: PhasedWork, ctx: usize) -> PhasedWorkToken {
    let id = next_id();
    PHASED_WORK.with(|w| w.borrow_mut().push((id, work, ctx)));
    PhasedWorkToken(id)
}

/// Unregisters the callback `token` names; an unknown or already removed token is ignored.
pub fn unregister_phased_work(token: PhasedWorkToken) {
    PHASED_WORK.with(|w| w.borrow_mut().retain(|(id, ..)| *id != token.0));
}

/// `FrameworkCallbacks_PhasedWorkDistributor_PerformWork`: runs a snapshot of the callbacks.
/// Returns `(any ran, work remains)`.
fn perform_phased_work(now_ns: u64) -> (bool, bool) {
    let snapshot: Vec<(PhasedWork, usize)> =
        PHASED_WORK.with(|w| w.borrow().iter().map(|(_, f, ctx)| (*f, *ctx)).collect());
    let mut remains = false;
    for (work, ctx) in &snapshot {
        remains |= work(*ctx, now_ns, PHASED_WORK_BUDGET_NS);
    }
    (!snapshot.is_empty(), remains)
}

/// The thread's shared `Compositor` (Uno `Compositor.GetSharedCompositor`).
pub(crate) fn shared_compositor() -> Compositor {
    SHARED_COMPOSITOR.with(Clone::clone)
}

/// Runs the tick, layout and composition-tree sync part of a frame on `root`:
/// time manager tick -> `update_layout` -> visual sync.
///
/// Returns whether another frame is needed: an active timeline or layout that is not clean.
/// `frame` calls this before recording render-dirty elements and committing; the C ABI's
/// `uno_window_frame` calls it directly (ABI-05, tick/layout/sync only, no drawing).
///
/// `now_ns` is the host-supplied time; the pipeline reads no clock (D-18). Returns
/// [`LayoutError::Cycle`] when the layout pass cannot settle.
pub fn prepare_frame(root: &ContentRoot, now_ns: u64) -> Result<bool, LayoutError> {
    uno_imaging::pending_image_releases::on_layout_pass_starting();
    // Animations write their values before layout reads them (xcpcore.cpp Tick order).
    uno_anim::time_manager::tick(now_ns);
    // Background brush transitions advance with the frame (WinUI WUC brush animations).
    let brush_transitions_running = crate::simple_transitions::tick_background_transitions(now_ns);
    update_layout(root)?;
    // Rendering runs after layout with the time manager's last tick time (`GetLastTickTime`,
    // which `tick` just set to `now_ns`). "User could have changed layout in the callback":
    // lay out again when a handler ran.
    if raise_rendering(now_ns) {
        update_layout(root)?;
    }
    // Uno `CoreServices`: the undisplayed images now due are released once the pass is laid out.
    uno_imaging::pending_image_releases::on_layout_pass_completed();
    // Phased work (ItemsRepeater's BuildTreeScheduler) runs after the second pass; "user or
    // framework could have changed layout in the callback", so lay out again when any ran.
    let (phased_ran, phased_work_remains) = perform_phased_work(now_ns);
    if phased_ran {
        update_layout(root)?;
    }
    // KeyTip popups are created and positioned after layout (plan 05-23).
    let key_tips_changed = crate::key_tip_manager::update_key_tips(root);
    // The focus-visual overlay is rebuilt from the focused element after layout (plan 05-15)
    // and attached above the content visual.
    let focus_overlay = crate::focus_rect::update_overlay(root);
    let container = root.composition_root();
    let popup_root = root.state().popup_root();
    if let Some(content) = root.root_visual() {
        // Leaving elements held by transition targets render on top of the live tree (WinUI's
        // TransitionRoot, D-07).
        let transition_targets = crate::transition_target::TransitionTarget::active_elements();
        sync_visual_tree(
            &content,
            &container,
            &transition_targets,
            popup_root.as_ref(),
            focus_overlay.as_ref(),
        );
    } else if let Some(popup_root) = &popup_root {
        sync_visual_tree(popup_root, &container, &[], None, None);
    } else {
        container.children().remove_all();
    }
    // The end of the tick replays the previous pointer message when a scroll asked for it
    // (xcpcore.cpp:6567-6585); a throttled replay asks for another frame.
    let replay_pending = crate::input_manager::replay_previous_pointer_update_after_tick(root, now_ns);
    // A Rendering subscriber keeps frames flowing (`RequestAdditionalFrame(PerFrameCallback)`).
    Ok(replay_pending
        || brush_transitions_running
        || uno_anim::time_manager::has_active_timelines()
        || !layout_is_clean(root)
        || key_tips_changed
        || has_rendering_handlers()
        || phased_work_remains)
}

/// Runs one frame of the `CompositionTarget` pipeline on `root`:
/// time manager tick -> `update_layout` -> visual sync -> record render-dirty elements ->
/// `Compositor::commit`.
///
/// `now_ns` is the host-supplied time; the pipeline reads no clock (D-18). Returns
/// [`LayoutError::Cycle`] when the layout pass cannot settle.
pub fn frame(
    root: &ContentRoot,
    factory: &dyn DrawingFactory,
    now_ns: u64,
) -> Result<FrameSnapshot, LayoutError> {
    prepare_frame(root, now_ns)?;
    root.reset_recorded_element_count();
    let container = root.composition_root();
    if let Some(content) = root.root_visual() {
        let transition_targets = crate::transition_target::TransitionTarget::active_elements();
        let mut roots = vec![content];
        roots.extend(transition_targets);
        roots.extend(crate::popup_root::open_popup_children(root));
        #[cfg(debug_assertions)]
        crate::sync_check::check_render_marks(&roots);
        let mut elements = Vec::new();
        for root in &roots {
            collect_elements(root, &mut elements);
        }
        let recorded = record_dirty_elements(&elements, factory);
        root.set_recorded_element_count(recorded);
    }
    let size = root.size();
    let scale = root.rasterization_scale();
    let size_px = (
        (f64::from(size.width) * f64::from(scale)).round().max(0.0) as u32,
        (f64::from(size.height) * f64::from(scale)).round().max(0.0) as u32,
    );
    let compositor = shared_compositor();
    compositor.reset_recorded_visual_count();
    let snapshot = compositor.commit(container.as_visual(), factory, size_px, scale);
    root.set_recorded_visual_count(compositor.recorded_visual_count());
    Ok(snapshot)
}

/// Whether the content root's tree has no pending layout work (`CLayoutManager::UpdateLayout`
/// would return without laying out).
pub fn layout_is_clean(root: &ContentRoot) -> bool {
    root.root_visual()
        .is_none_or(|content| !UIElement::requires_layout(&content))
        && !crate::popup_root::popups_require_layout(root)
}

/// Collects the element tree in pre-order (iterative: a 10,000-deep tree must not overflow).
/// A popup's child is collected through the popup root (`open_popup_children`), not through the
/// popup element, so an open popup in the tree is not collected twice.
fn collect_elements(root: &Strong<DependencyObject>, out: &mut Vec<Strong<DependencyObject>>) {
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        take(&element, RECORD);
        out.push(element.clone());
        if crate::popup::is_popup(&element) {
            continue;
        }
        for child in children_of(&element).into_iter().rev() {
            stack.push(child);
        }
    }
}

/// Synchronises every element's visual with layout and makes each container visual's children
/// mirror the live tree order. Transition-target elements (leaving elements mid-animation) are
/// appended to the root container above the live tree.
fn sync_visual_tree(
    root: &Strong<DependencyObject>,
    root_container: &ContainerVisual,
    transition_targets: &[Strong<DependencyObject>],
    popup_root: Option<&Strong<DependencyObject>>,
    focus_overlay: Option<&ContainerVisual>,
) {
    // The popup layer renders above the main content and its leaving transition targets, below
    // the focus-visual overlay (plan 05-19).
    let mut roots = vec![root.clone()];
    roots.extend(transition_targets.iter().cloned());
    roots.extend(popup_root.cloned());
    let mut desired: Vec<Visual> = roots.iter().map(|root| UIElement::element_visual(root)).collect();
    if let Some(overlay) = focus_overlay {
        desired.push(overlay.as_visual().clone());
    }
    reconcile_children(root_container.as_visual(), &desired);
    sync_roots(&roots);
}

/// Whether an ancestor of `element` on its `parent()` chain forces its subtree: it is still
/// marked so, or it is one of `forced`, the objects this sync pass already took the mark from.
/// The sync carries force down the tree it walks; this is for an element the walk reaches from
/// somewhere else than its parent (a popup's child, a leaving element).
pub(crate) fn is_forced_by_an_ancestor(
    element: &DependencyObject,
    forced: &[Strong<DependencyObject>],
) -> bool {
    let mut current = element.parent();
    while let Some(ancestor) = current {
        if peek(&ancestor) & FORCE != 0 || forced.iter().any(|other| other.ptr_eq(&ancestor)) {
            return true;
        }
        current = ancestor.parent();
    }
    false
}

/// `CUIElement::GetChildrenInRenderOrder`: children paint bottom-to-top by `Canvas.ZIndex`
/// (stable, so equal indices keep collection order), matching the hit-test walk.
pub(crate) fn children_in_render_order(
    element: &DependencyObject,
) -> Vec<Strong<DependencyObject>> {
    let mut children = children_of(element);
    if children.len() > 1 {
        children.sort_by_key(|child| crate::hit_test::canvas_z_index(child));
    }
    children
}

/// Synchronises the elements below `roots` with layout, each root's subtree in pre-order. A
/// popup's child is attached under the popup root's visual (`sync_visual_tree`), never under the
/// popup's own visual, so a popup element's children are not reconciled here.
fn sync_roots(roots: &[Strong<DependencyObject>]) {
    #[cfg(debug_assertions)]
    crate::sync_check::check_visuals(roots, "before the sync");
    let mut pinned = Vec::new();
    let mut foreign_parents = Vec::new();
    let mut stack: Vec<Strong<DependencyObject>> = roots.iter().rev().cloned().collect();
    while let Some(element) = stack.pop() {
        take(&element, SYNC);
        UIElement::sync_visual(&element);
        if UIElement::is_sync_pinned(&element) {
            pinned.push(element.clone());
        }
        if crate::popup::is_popup(&element) {
            continue;
        }
        let visual = UIElement::element_visual(&element);
        let children = children_in_render_order(&element);
        if children
            .iter()
            .any(|child| !child.parent().is_some_and(|parent| parent.ptr_eq(&element)))
        {
            foreign_parents.push(element.clone());
        }
        let mut desired: Vec<Visual> =
            children.iter().map(|child| UIElement::element_visual(child)).collect();
        if let Some(border) = crate::selectors::list_view_item_presenter::selection_border_visual(&element) {
            desired.push(border);
        }
        reconcile_children(&visual, &desired);
        stack.extend(children.into_iter().rev());
    }
    #[cfg(debug_assertions)]
    crate::sync_check::check_visuals(roots, "after the sync");
    for element in &pinned {
        mark_self(element);
    }
    for element in &foreign_parents {
        mark_self(element);
        mark_render_path(element);
    }
}

/// Makes `parent`'s visual children equal `desired`, in order (insertion order is render order,
/// bottom to top, matching Uno's `Visual.Children`).
pub(crate) fn reconcile_children(parent: &Visual, desired: &[Visual]) {
    let Some(collection) = container_children(parent) else {
        return;
    };
    let current = collection.to_vec();
    let same = current.len() == desired.len()
        && current
            .iter()
            .zip(desired)
            .all(|(current, desired)| current.same_object(desired));
    if same {
        return;
    }
    collection.remove_all();
    for child in desired {
        collection.insert_at_top(child);
    }
}

/// Prepare only the requested subtree, without ticking the window or including popup roots.
pub(crate) fn snapshot_subtree(
    root: &Strong<DependencyObject>,
    factory: &dyn DrawingFactory,
    size_px: (u32, u32),
) -> FrameSnapshot {
    sync_roots(std::slice::from_ref(root));
    #[cfg(debug_assertions)]
    crate::sync_check::check_render_marks(std::slice::from_ref(root));
    let mut elements = Vec::new();
    collect_elements(root, &mut elements);
    record_dirty_elements(&elements, factory);
    shared_compositor().snapshot_subtree(&UIElement::element_visual(root), factory, size_px)
}

/// Re-records every render-dirty element whose class has a `record` hook and returns how many
/// were recorded.
fn record_dirty_elements(
    elements: &[Strong<DependencyObject>],
    factory: &dyn DrawingFactory,
) -> u64 {
    let mut recorded = 0;
    for element in elements {
        if !UIElement::take_render_dirty(element) {
            continue;
        }
        let Some(record) = element.class().find_record() else {
            continue;
        };
        let Some(visual) = UIElement::existing_visual(element) else {
            continue;
        };
        let size = UIElement::render_size(element);
        let bounds = RectF {
            x: 0.0,
            y: 0.0,
            width: size.width.max(0.0),
            height: size.height.max(0.0),
        };
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            visual.set_content(None);
            continue;
        }
        let Ok(mut recorder) = factory.create_recording(&bounds) else {
            continue;
        };
        record(element, recorder.as_mut(), factory);
        visual.set_content(Some(recorder.finish()));
        recorded += 1;
    }
    recorded
}
