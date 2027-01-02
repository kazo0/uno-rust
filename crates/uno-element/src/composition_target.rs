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
//! and drawing), and drives the pass. A storyboard that begins later in the frame is ticked after
//! the last layout, so the frame already shows its first value (xcpcore.cpp:6247-6270). Elements
//! that are render-dirty re-record their own content through the class `record` slot into their
//! visual's `content` record; the `Compositor` then records only visuals whose content or
//! transform changed and flattens the tree into a `Send` snapshot.
//!
//! The visual sync and the record walk visit only the elements marked since the last frame and
//! their ancestors (`uno_props::visual_sync` owns the marks and says who sets them), so a frame
//! that changes nothing visits no element. What cannot be marked is pinned instead: synchronised
//! on every frame. A debug build compares every visual with its element after each sync
//! (`sync_check`) and panics on one that was missed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uno_base::Strong;
use uno_composition::{CompositionObject, Compositor, ContainerVisual, FrameSnapshot, Visual};
use uno_gfx::{DrawingFactory, RectF};
use uno_props::DependencyObject;
use uno_props::visual_sync::{
    FORCE, RECORD, RENDER_PATH, SELF, SYNC, clear_frame_request, frame_requested, mark_render_path,
    mark_self, peek, request_frame, take,
};

use crate::content_root::{ContentRoot, ContentRootState};
use crate::layout_manager::{LayoutError, layout_pass};
use crate::live_tree::{children_of, is_live};
use crate::ui_element::{UIElement, container_children};

/// A `CompositionTarget.Rendering` handler (event 3849): `(ctx, rendering_time_ns)`.
pub type RenderingHandler = fn(ctx: usize, rendering_time_ns: u64);

/// Identifies a registered `CompositionTarget.Rendering` handler; ids are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderingToken(u64);

thread_local! {
    /// `Compositor.GetSharedCompositor()` (Uno): one lean compositor per UI thread.
    // Thread end: it counts visuals and has none.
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
    // Also from the drop of an element at the end of a thread, when the table can be gone.
    let _ = RENDERING_HANDLERS.try_with(|h| h.borrow_mut().retain(|(id, ..)| *id != token.0));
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

/// Removes the Rendering handlers and the phased work of an app that ends.
pub(crate) fn clear_callbacks() {
    RENDERING_HANDLERS.with_borrow_mut(Vec::clear);
    PHASED_WORK.with_borrow_mut(Vec::clear);
    crate::repeater::build_tree_scheduler::reset();
}

/// The thread's shared `Compositor` (Uno `Compositor.GetSharedCompositor`).
pub(crate) fn shared_compositor() -> Compositor {
    SHARED_COMPOSITOR.with(Clone::clone)
}

/// Runs the tick, layout and composition-tree sync part of a frame on `root`: time manager
/// tick -> Unloaded -> layout -> Loaded -> layout -> Rendering -> layout -> phased work -> layout
/// -> first tick of the new timelines -> visual sync. Each layout after the first one runs only if
/// a handler or phased work ran before it.
///
/// Returns whether another frame is needed, now or later ([`frame_status`] says which): an
/// animation that is running or waits for a later time (`next_tick_ns`; not one that is paused,
/// holds its end value or is suspended off the live tree), a running brush transition, layout or
/// visual sync left over, a key tip change, a throttled pointer replay or a visual it changed, a
/// Rendering subscriber or remaining phased work.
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
    crate::simple_transitions::tick_background_transitions(now_ns);
    // WinUI's `Tick` runs the event queue, which holds Unloaded and IsEnabledChanged, before `NWDrawTree`. A host may
    // draw before it pumps, and a moved element gets Unloaded before Loaded.
    crate::event_manager::raise_queued_events();
    crate::layout_manager::first_layout_pass(root.state())?;
    // Loaded after layout, "so any templates will have been applied", and before rendering, "to
    // prevent flashing if the Loaded handlers modify the tree"; then lay out again
    // (xcpcore.cpp:6166-6177). A layout error above leaves the entries for a later frame.
    if crate::event_manager::raise_loaded_events(&mut |owner| Rc::ptr_eq(owner, root.state())) {
        layout_pass(root.state())?;
    }
    // Rendering runs after layout with the time manager's last tick time (`GetLastTickTime`,
    // which `tick` just set to `now_ns`). "User could have changed layout in the callback":
    // lay out again when a handler ran.
    if raise_rendering(now_ns) {
        layout_pass(root.state())?;
    }
    // Uno `CoreServices`: the undisplayed images now due are released once the pass is laid out.
    uno_imaging::pending_image_releases::on_layout_pass_completed();
    // Phased work (ItemsRepeater's BuildTreeScheduler) runs after the second pass; "user or
    // framework could have changed layout in the callback", so lay out again when any ran.
    let (phased_ran, phased_work_remains) = perform_phased_work(now_ns);
    if phased_ran {
        layout_pass(root.state())?;
    }
    // The caret of the focused text box, on the screen and for the IME, needs the final layout.
    crate::text_input::update_caret(root.state())?;
    // KeyTip popups are created and positioned after layout (plan 05-23).
    let key_tips_changed = crate::key_tip_manager::update_key_tips(root);
    // The focus-visual overlay is rebuilt from the focused element after layout (plan 05-15)
    // and attached above the content visual.
    let focus_overlay = crate::focus_rect::update_overlay(root);
    // "Tick only the newly added storyboards - this is necessary for animated values to get set in
    // this frame" (xcpcore.cpp:6247-6270). No layout follows it, so an animated layout property
    // is laid out in the next frame.
    uno_anim::time_manager::tick_new_timelines();
    let container = root.composition_root();
    let popup_root = root.state().popup_root();
    let (counts, sync_remains) = if let Some(content) = root.root_visual() {
        // Leaving elements held by transition targets render on top of the live tree (WinUI's
        // TransitionRoot, D-07).
        let transition_targets = crate::transition_target::TransitionTarget::active_elements();
        sync_visual_tree(
            &content,
            &container,
            &transition_targets,
            popup_root.as_ref(),
            focus_overlay.as_ref(),
        )
    } else if let Some(popup_root) = &popup_root {
        sync_visual_tree(popup_root, &container, &[], None, None)
    } else {
        container.children().remove_all();
        Default::default()
    };
    root.set_visual_sync_counts(counts);
    // This frame shows every mark made so far, by the tick, layout or the sync itself.
    clear_frame_request();
    // The end of the tick replays the previous pointer message when a scroll asked for it
    // (xcpcore.cpp:6567-6585); a throttled replay asks for another frame.
    let replay_pending = crate::input_manager::replay_previous_pointer_update_after_tick(root, now_ns);
    if replay_pending || sync_remains || key_tips_changed || phased_work_remains {
        request_frame();
    }
    let status = frame_status(root, now_ns);
    Ok(status.again || status.wake_at_ns.is_some())
}

/// Runs one frame of the `CompositionTarget` pipeline on `root`:
/// [`prepare_frame`] -> record render-dirty elements -> `Compositor::commit`.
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
        let (visited, recorded) = record_dirty_elements(&roots, factory);
        root.set_recorded_element_count(recorded);
        root.set_visual_sync_counts(VisualSyncCounts {
            record_visited: visited,
            ..root.visual_sync_counts()
        });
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
    crate::image::on_frame_drawn(root);
    Ok(snapshot)
}

/// A host calls this when it no longer draws the window, for example because the window is minimized,
/// while it goes on to pump. An `Image` that plays then stops at its next frame. The next [`frame`]
/// ends this.
pub fn window_hidden() {
    crate::image::on_window_hidden();
}

/// When a host has to call [`frame`] again if no new input arrives. Both fields empty: the tree is
/// at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameStatus {
    /// A frame is needed now.
    pub again: bool,
    /// The host time (after the `now_ns` asked about) at which a waiting animation needs a frame.
    /// It is set beside `again` too.
    pub wake_at_ns: Option<u64>,
}

/// When `root` needs its next frame, seen from the host time `now_ns`. Reads state and changes
/// nothing. A host asks after [`frame`], because recording and committing can ask for more.
pub fn frame_status(root: &ContentRoot, now_ns: u64) -> FrameStatus {
    let next_tick_ns = uno_anim::time_manager::next_tick_ns();
    // A visual changed or the last frame left work over; a Rendering subscriber keeps frames
    // flowing (`RequestAdditionalFrame(PerFrameCallback)`).
    let again = frame_requested()
        || root.state().viewport_changes.pending()
        || has_rendering_handlers()
        || !layout_is_clean(root)
        || next_tick_ns.is_some_and(|deadline| deadline <= now_ns)
        || crate::simple_transitions::has_active_brush_transitions();
    FrameStatus { again, wake_at_ns: next_tick_ns.filter(|&deadline| deadline > now_ns) }
}

/// Whether the content root's tree has no pending layout work (`CLayoutManager::UpdateLayout`
/// would return without laying out).
pub fn layout_is_clean(root: &ContentRoot) -> bool {
    state_layout_is_clean(root.state())
}

/// [`layout_is_clean`] on the shared state (a temporary `ContentRoot` would tear its tree down).
pub(crate) fn state_layout_is_clean(state: &ContentRootState) -> bool {
    state
        .root_visual()
        .is_none_or(|content| !UIElement::requires_layout(&content))
        && !crate::popup_root::popups_require_layout(state)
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
) -> (VisualSyncCounts, bool) {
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
    sync_roots(&roots, true)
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

/// How many elements the last frame looked at and synchronised.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisualSyncCounts {
    /// Elements the sync walk visited, counting those it only passed through.
    pub sync_visited: u64,
    /// Elements whose visual the sync walk wrote.
    pub synced: u64,
    /// Elements the record walk visited, counting those it only passed through.
    pub record_visited: u64,
}

/// One pass of the visual sync over the walk roots.
#[derive(Default)]
struct SyncPass {
    counts: VisualSyncCounts,
    /// Where this pass started to synchronise a whole subtree.
    forced: Vec<Strong<DependencyObject>>,
    /// Elements to visit on every frame (`UIElement::is_sync_pinned`).
    pinned: Vec<Strong<DependencyObject>>,
    /// `(element, child)` where the element enumerates a child whose `parent()` is another
    /// object: the marks that climb from the child never reach the element.
    foreign: Vec<(Strong<DependencyObject>, Strong<DependencyObject>)>,
    /// Foreign children and secondary roots that were walked without force. An object above
    /// them may still be forced later in the pass.
    unforced: Vec<Strong<DependencyObject>>,
}

impl SyncPass {
    /// Visits the marked elements below `root` in pre-order. With `force`, all of them.
    ///
    /// A popup's child is attached under the popup root's visual (`sync_visual_tree`), never
    /// under the popup's own visual, so a popup element's children are not walked here.
    fn walk(&mut self, root: &Strong<DependencyObject>, force: bool) {
        if force {
            self.forced.push(root.clone());
        }
        let mut stack = vec![(root.clone(), force)];
        while let Some((element, inherited_force)) = stack.pop() {
            // Taken first: a mark made while the element is processed is for the next pass.
            let flags = take(&element, SYNC);
            if flags == 0 && !inherited_force {
                continue;
            }
            self.counts.sync_visited += 1;
            if !inherited_force && flags & (SELF | FORCE) == 0 {
                if !crate::popup::is_popup(&element) {
                    let children = children_of(&element);
                    stack.extend(children.into_iter().rev().map(|child| (child, false)));
                }
                continue;
            }
            self.counts.synced += 1;
            let force = UIElement::sync_visual(&element) || inherited_force || flags & FORCE != 0;
            if force && !inherited_force {
                self.forced.push(element.clone());
            }
            if UIElement::is_sync_pinned(&element) {
                self.pinned.push(element.clone());
            }
            if !crate::popup::is_popup(&element) {
                self.sync_children(&element, force, &mut stack);
            }
        }
    }

    /// Makes the element's visual show its children and pushes them for the walk.
    fn sync_children(
        &mut self,
        element: &Strong<DependencyObject>,
        force: bool,
        stack: &mut Vec<(Strong<DependencyObject>, bool)>,
    ) {
        let children = children_in_render_order(element);
        let mut desired: Vec<Visual> =
            children.iter().map(|child| UIElement::element_visual(child)).collect();
        if let Some(border) = crate::selectors::list_view_item_presenter::selection_border_visual(element) {
            desired.push(border);
        }
        // A child the element did not show before may have missed a change above it (it was
        // not enumerated then), so its whole subtree is synchronised.
        let shown_before = reconcile_children(&UIElement::element_visual(element), &desired);
        let first = stack.len();
        for (child, visual) in children.into_iter().zip(&desired) {
            let appears = shown_before
                .as_ref()
                .is_some_and(|before| before.binary_search(&visual_address(visual)).is_err());
            if appears && peek(&child) & RECORD != 0 {
                mark_render_path(element);
            }
            let is_foreign = !child.parent().is_some_and(|parent| parent.ptr_eq(element));
            if is_foreign {
                self.foreign.push((element.clone(), child.clone()));
            }
            let starts = !force
                && (appears || (is_foreign && is_forced_by_an_ancestor(&child, &self.forced)));
            if starts {
                self.forced.push(child.clone());
            } else if is_foreign && !force {
                self.unforced.push(child.clone());
            }
            stack.push((child, force || starts));
        }
        stack[first..].reverse();
    }

    fn run(roots: &[Strong<DependencyObject>]) -> SyncPass {
        let mut pass = SyncPass::default();
        for root in roots {
            let force = is_forced_by_an_ancestor(root, &pass.forced);
            if !force {
                pass.unforced.push(root.clone());
            }
            pass.walk(root, force);
        }
        // Something above an element that was walked without force was forced afterwards. Each
        // leaves the list when it is walked again, so this ends.
        while let Some(index) = pass
            .unforced
            .iter()
            .position(|element| is_forced_by_an_ancestor(element, &pass.forced))
        {
            let element = pass.unforced.swap_remove(index);
            pass.walk(&element, true);
        }
        // A mark made behind the walk climbs from a foreign child to its parent, which is not
        // the element that leads to it.
        for (element, child) in &pass.foreign {
            if peek(child) & SYNC != 0 {
                mark_self(element);
            }
        }
        pass
    }
}

/// Synchronises the marked elements below `roots` with layout. `whole_tree` says that `roots`
/// are all the walk roots of a content root. Returns the counts and whether marks made during
/// the sync are left for the next frame.
fn sync_roots(roots: &[Strong<DependencyObject>], whole_tree: bool) -> (VisualSyncCounts, bool) {
    let marked = || roots.iter().any(|root| peek(root) & SYNC != 0);
    let mut pass = SyncPass::run(roots);
    if whole_tree {
        // No walk visits an object outside the live tree, such as the parentless Popup of a
        // flyout. Its force has reached the child it applies to, so it is spent.
        let foreign_children = pass.foreign.iter().map(|(_, child)| child);
        for element in roots.iter().chain(foreign_children) {
            let mut current = element.parent();
            while let Some(ancestor) = current {
                if !is_live(&ancestor) {
                    take(&ancestor, FORCE);
                }
                current = ancestor.parent();
            }
        }
    }
    // Connecting a brush, for example, can invalidate an element the walk already left. One more
    // pass picks that up in the same frame; whatever that one leaves waits for the next frame.
    if marked() {
        let first = std::mem::replace(&mut pass, SyncPass::run(roots));
        pass.counts.sync_visited += first.counts.sync_visited;
        pass.counts.synced += first.counts.synced;
        pass.pinned.extend(first.pinned);
        pass.foreign.extend(first.foreign);
    }
    let remains = marked();
    #[cfg(debug_assertions)]
    crate::sync_check::check_visuals(roots);
    // Only now, so that the check does not take a pin for a mark that was missed.
    for element in &pass.pinned {
        mark_self(element);
    }
    for (element, _) in &pass.foreign {
        mark_self(element);
        mark_render_path(element);
    }
    (pass.counts, remains)
}

/// Makes `parent`'s visual children equal `desired`, in order (insertion order is render order,
/// bottom to top, matching Uno's `Visual.Children`). When that changed the list, returns the
/// sorted addresses of the visuals it held before.
fn reconcile_children(parent: &Visual, desired: &[Visual]) -> Option<Vec<usize>> {
    let collection = container_children(parent)?;
    let current = collection.to_vec();
    let same = current.len() == desired.len()
        && current
            .iter()
            .zip(desired)
            .all(|(current, desired)| current.same_object(desired));
    if same {
        return None;
    }
    collection.remove_all();
    for child in desired {
        let inserted = collection.insert_at_top(child).or_else(|_| {
            detach_moved(child, parent);
            collection.insert_at_top(child)
        });
        // A release build leaves the child out.
        debug_assert!(
            inserted.is_ok(),
            "visual {:#x} into {:#x}: {inserted:?}",
            visual_address(child),
            visual_address(parent),
        );
    }
    let mut before: Vec<usize> = current.iter().map(visual_address).collect();
    before.sort_unstable();
    Some(before)
}

/// Cuts the links of the last frame that keep `parent` from showing `child`: an element that moved
/// may hang on its old parent until that one is synchronised, and it may still show an ancestor
/// of its new parent. A link that is still wanted comes back: the child is new in `parent`, so
/// the walk synchronises its whole subtree.
fn detach_moved(child: &Visual, parent: &Visual) {
    let container = |visual: &Visual| ContainerVisual::try_from_object(&visual.composition_object());
    let Some(child) = container(child) else {
        return;
    };
    // Twice in the list of one parent is not a move.
    if let Some(old) = child.parent().filter(|old| !old.same_object(parent)) {
        old.children().remove(&child);
    }
    let mut below = container(parent);
    while let Some(visual) = below {
        let above = visual.parent();
        if above.as_ref().is_some_and(|above| above.same_object(&child)) {
            child.children().remove(&visual);
            return;
        }
        below = above;
    }
}

fn visual_address(visual: &Visual) -> usize {
    std::ptr::from_ref::<CompositionObject>(visual) as usize
}

/// Prepare only the requested subtree, without ticking the window or including popup roots.
pub(crate) fn snapshot_subtree(
    root: &Strong<DependencyObject>,
    factory: &dyn DrawingFactory,
    size_px: (u32, u32),
) -> FrameSnapshot {
    let roots = std::slice::from_ref(root);
    sync_roots(roots, false);
    record_dirty_elements(roots, factory);
    shared_compositor().snapshot_subtree(&UIElement::element_visual(root), factory, size_px)
}

/// Re-records every render-dirty element below `roots` whose class has a `record` hook. Returns
/// how many elements the walk visited and how many it recorded.
///
/// Each root is walked in pre-order and an element's flags are read when the walk gets to it, so
/// a record hook that invalidates a later element still has it recorded in the same frame. A
/// popup's child is walked as a root of its own (`open_popup_children`), not through the popup
/// element, so an open popup in the tree is not recorded twice.
fn record_dirty_elements(
    roots: &[Strong<DependencyObject>],
    factory: &dyn DrawingFactory,
) -> (u64, u64) {
    #[cfg(debug_assertions)]
    let mut check = crate::sync_check::RecordCheck::new(roots);
    let mut visited = 0;
    let mut recorded = 0;
    for root in roots {
        let mut stack = vec![root.clone()];
        while let Some(element) = stack.pop() {
            let flags = take(&element, RECORD);
            if flags == 0 {
                continue;
            }
            visited += 1;
            #[cfg(debug_assertions)]
            check.visited(&element);
            if record_element(&element, factory) {
                recorded += 1;
            }
            // The hook may have invalidated a descendant.
            let flags = flags | take(&element, RENDER_PATH);
            if flags & RENDER_PATH != 0 && !crate::popup::is_popup(&element) {
                stack.extend(children_of(&element).into_iter().rev());
            }
        }
    }
    #[cfg(debug_assertions)]
    check.finish();
    (visited, recorded)
}

/// Re-records the element's content if it is render-dirty; returns whether it was recorded.
fn record_element(element: &Strong<DependencyObject>, factory: &dyn DrawingFactory) -> bool {
    if !UIElement::take_render_dirty(element) {
        return false;
    }
    let Some(record) = element.class().find_record() else {
        return false;
    };
    let Some(visual) = UIElement::existing_visual(element) else {
        return false;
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
        return false;
    }
    let Ok(mut recorder) = factory.create_recording(&bounds) else {
        return false;
    };
    record(element, recorder.as_mut(), factory);
    visual.set_content(Some(recorder.finish()));
    true
}
