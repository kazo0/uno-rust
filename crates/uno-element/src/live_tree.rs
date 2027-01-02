//! The live tree: Enter and Leave walks (TREE-01 ordering).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/depends.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.cs
//!
//! `CDependencyObject::Enter` (depends.cpp:777) -> `CDependencyObject::EnterImpl` (:950)
//! marks the object live first; `CUIElement::EnterImpl` (uielement.cpp:1251-1418) then enters
//! the children and only afterwards hands the element's handlers to the event manager
//! (`AddRequestsInOrder`, which appends Loaded listeners to the Loaded list). So `IN_LIVE_TREE`
//! is set in pre-order and the Loaded list fills in post-order (children before parent).
//!
//! `CFrameworkElement::LeaveImpl` (framework.cpp:2404-2444) raises Unloaded asynchronously
//! before `CUIElement::LeaveImpl` leaves the children, so Unloaded is queued parent first
//! (pre-order); `CUIElement::LeaveImpl` (:1625-1838) removes the element's requests, which
//! drops it from a pending Loaded list.
//!
//! WinUI recurses through `Enter`/`Leave`; here both walks use an explicit stack in the same
//! order so a 10,000-deep tree does not overflow a small thread stack
//! (`tracking/deviations/02-13-iterative-enter-leave.md`). As in WinUI's
//! `IsProcessingEnterLeave` guard, a subtree already live is not entered twice, and only live
//! elements are left.
//!
//! `FrameworkElement::OnTreeParentUpdated` (FrameworkElement_partial.cpp:836-857) raises
//! `DataContextChanged` on the elements of a subtree that gets a live parent. Here the walk notes
//! the elements that listen, and the event is raised when the outermost walk has ended: the
//! bindings have their values by then, and a handler may change the tree.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::mem::ManuallyDrop;

use uno_base::{ObjFlags, Strong};
use uno_meta::dynamic_metadata::DYNAMIC_BASE;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_FRAMEWORKELEMENT};
use uno_props::{ClassVTable, DependencyObject};

use crate::event_manager;
use crate::ui_element::UIElement;

/// Error returned when a live-tree change cannot be scheduled or is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveTreeError {
    /// There is no `DispatcherQueue` on this thread to raise Loaded/Unloaded from.
    NoDispatcherQueue,
    /// The root visual must be a `UIElement`.
    NotUIElement,
    /// The root visual already has a parent.
    AlreadyParented,
    /// The root visual is already in a live tree, for example as another content root's root
    /// visual.
    AlreadyLive,
}

impl std::fmt::Display for LiveTreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LiveTreeError::NoDispatcherQueue => "no DispatcherQueue on the current thread",
            LiveTreeError::NotUIElement => "the root visual must be a UIElement",
            LiveTreeError::AlreadyParented => "element is already the child of another element",
            LiveTreeError::AlreadyLive => "element is already in a live tree",
        })
    }
}

impl std::error::Error for LiveTreeError {}

/// Diagnostics observer called synchronously as each element enters (`true`) or leaves
/// (`false`) the live tree, in walk order (WinUI's element added/removed trace events).
pub type LiveTreeObserverFn = fn(&DependencyObject, bool);

/// The id of a walk and an element that it entered.
type WaitingElement = (u64, Strong<DependencyObject>);

thread_local! {
    static OBSERVER: Cell<Option<LiveTreeObserverFn>> = const { Cell::new(None) };
    /// The roots whose [`enter`] walk runs now, by address, outermost first.
    static ENTERING: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// The id of the last outermost [`enter`] walk.
    static LAST_WALK: Cell<u64> = const { Cell::new(0) };
    /// Elements that wait for the `DataContextChanged` of their entry, parents first, with the id
    /// of the walk.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static DATA_CONTEXT_WAITING: ManuallyDrop<RefCell<VecDeque<WaitingElement>>> =
        const { ManuallyDrop::new(RefCell::new(VecDeque::new())) };
}

/// Takes the waiting elements that `matches` accepts out of the queue. At thread exit the queue
/// may be gone already.
fn stop_waiting(matches: impl Fn(&Strong<DependencyObject>) -> bool) {
    let mut removed = Vec::new();
    let _ = DATA_CONTEXT_WAITING.try_with(|waiting| {
        waiting.borrow_mut().retain(|(_, element)| {
            let remove = matches(element);
            if remove {
                removed.push(element.clone());
            }
            !remove
        });
    });
    // The references drop here, after the borrow.
}

/// No element waits any longer, for an app that ends.
pub(crate) fn clear_waiting() {
    DATA_CONTEXT_WAITING.with(|it| it.take());
}

/// `element` hears its current `DataContext` now, or leaves: its entry has nothing to add.
pub(crate) fn data_context_heard(element: &DependencyObject) {
    stop_waiting(|waiting| std::ptr::eq(&**waiting, element));
}

/// `element` handled its `DataContextChanged`: the elements below it do not hear their entry.
pub(crate) fn data_context_handled(element: &DependencyObject) {
    stop_waiting(|waiting| {
        std::iter::successors(waiting.parent(), |node| node.parent())
            .any(|ancestor| std::ptr::eq(&*ancestor, element))
    });
}

/// Raises `DataContextChanged` on the elements that `walk` noted. No borrow is held while a
/// handler runs.
fn raise_data_context_of_entry(walk: u64) {
    while let Some(element) = DATA_CONTEXT_WAITING.with(|waiting| {
        let mut waiting = waiting.borrow_mut();
        let index = waiting.iter().position(|(id, _)| *id == walk)?;
        waiting.remove(index).map(|(_, element)| element)
    }) {
        let value = element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
        let _ = crate::framework_element::raise_data_context_changed(&element, &value);
    }
}

/// Whether `element` is in a subtree whose [`enter`] walk has not ended. WinUI's event manager
/// takes the handlers of such an element at the end of its Enter (uielement.cpp:1418).
pub(crate) fn is_entering(element: &DependencyObject) -> bool {
    let entering = |node: &DependencyObject| {
        ENTERING.with_borrow(|roots| roots.contains(&std::ptr::from_ref(node).addr()))
    };
    if ENTERING.with_borrow(Vec::is_empty) {
        return false;
    }
    entering(element)
        || std::iter::successors(element.parent(), |node| node.parent()).any(|node| entering(&node))
}

/// Marks a root as entering while it lives.
struct Entering;

impl Entering {
    fn begin(root: &DependencyObject) -> Entering {
        ENTERING.with_borrow_mut(|roots| roots.push(std::ptr::from_ref(root).addr()));
        Entering
    }
}

impl Drop for Entering {
    fn drop(&mut self) {
        ENTERING.with_borrow_mut(Vec::pop);
    }
}

/// Installs (or clears) this thread's live-tree observer.
pub fn set_live_tree_observer(observer: Option<LiveTreeObserverFn>) {
    OBSERVER.with(|cell| cell.set(observer));
}

fn notify(element: &DependencyObject, entering: bool) {
    if let Some(observer) = OBSERVER.with(Cell::get) {
        observer(element, entering);
    }
}

/// Whether `element` is in a live tree (`CDependencyObject::IsActive`).
pub fn is_live(element: &Strong<DependencyObject>) -> bool {
    element.header().flags().contains(ObjFlags::IN_LIVE_TREE)
}

/// [`is_live`] for a borrowed element (`CUIElement::IsFocusable` checks `IsActive()` on the
/// raw pointer). The object is alive while borrowed, so upgrading a temporary weak reference
/// only reaches the header flag.
pub(crate) fn is_live_object(element: &DependencyObject) -> bool {
    uno_base::Weak::from_ref(element)
        .upgrade()
        .is_some_and(|strong| is_live(&strong))
        || is_live_text_element(element)
}

/// A `TextElement` (a `Hyperlink`, a `Run`) is active while the `TextBlock` owning its inline
/// tree is (`CTextElement` enters the live tree with its owner). The inline tree is not a
/// visual subtree here, so the state is derived from the owner instead of a flag.
fn is_live_text_element(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(uno_meta::tables::TYPE_TEXTELEMENT), element.type_index())
        && crate::inline::root_text_block(element).is_some_and(|block| is_live(&block))
}

/// The element's tree children: a templated control's template root (its only visual child,
/// WinUI `GetFirstChildNoAddRef`), else the class's `for_each_child` children.
pub(crate) fn children_of(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    children_as(element, element.class())
}

/// [`children_of`], as `class` answers it.
fn children_as(element: &DependencyObject, class: &ClassVTable) -> Vec<Strong<DependencyObject>> {
    if let Some(root) = crate::control::template_child(element) {
        return vec![root];
    }
    let mut children = Vec::new();
    if let Some(for_each_child) = class.for_each_child {
        for_each_child(element, &mut |child| children.push(child.clone()));
    }
    children
}

/// Enters `root` and its subtree into the live tree: `IN_LIVE_TREE` in pre-order, then each
/// element's handlers are handed to the event manager after its children (post-order).
pub(crate) fn enter(root: &Strong<DependencyObject>) {
    // The subtree may have been out of the tree while an ancestor or the scale changed.
    uno_props::visual_sync::mark_force(root);
    let nested = ENTERING.with_borrow(|roots| !roots.is_empty());
    if !nested {
        LAST_WALK.set(LAST_WALK.get() + 1);
    }
    let walk = LAST_WALK.get();
    let entering = Entering::begin(root);
    // (element, children done)
    let mut stack: Vec<(Strong<DependencyObject>, bool)> = vec![(root.clone(), false)];
    while let Some((element, children_done)) = stack.pop() {
        if children_done {
            event_manager::add_requests_in_order(&element);
            // `CUIElement::EnterImpl` (uielement.cpp:1421-1473): an entering element is measure
            // and arrange dirty, and its ancestors are on the dirty path. So one that was laid
            // out before runs MeasureCore again, and raises Loading, in its new stay.
            UIElement::invalidate_measure(&element);
            UIElement::invalidate_arrange(&element);
            // ResetLayoutInformation (uielement.cpp:1494, LayoutStorage.cpp:11-22).
            // The next arrange compares against zero, even at the same size. Keep
            // the layout stack, queued events, viewport and diagnostic flags intact.
            element.with_layout_storage::<crate::layout_storage::LayoutStorage, _>(|state| {
                state.previous_available_size = None;
                state.desired_size = Default::default();
                state.final_rect = None;
                state.offset = Default::default();
                state.unclipped_desired_size = Default::default();
                state.render_size = Default::default();
                state.needs_clip = false;
            });
            // `CUIElement::EnterImpl` (uielement.cpp:1485-1490): an entering element joins the
            // access-key scope while display mode is on.
            crate::access_keys::on_element_entering(&element);
            continue;
        }
        if is_live(&element) {
            continue;
        }
        element.header().set_flag(ObjFlags::IN_LIVE_TREE);
        notify(&element, true);
        // Its bindings and template below may enter children first, which hear the event later.
        let place = DATA_CONTEXT_WAITING.with(|waiting| waiting.borrow().len());
        // `EnterImpl`'s theme block (depends.cpp:1039-1048): an element entering a subtree
        // with an established theme takes that theme synchronously. A root visual with no
        // parent takes the application base theme (WinUI `RequestedThemeForSubTree`).
        uno_props::theming::apply_enter_theme(&element);
        if element.parent().is_none()
            && uno_props::theming::effective_theme(&element) == uno_props::Theme::None
        {
            uno_props::theming::notify_theme_changed(
                &element,
                uno_styling::framework_theming::effective_base_theme(),
            );
        }
        // Expression refresh (ThemeResource, TemplateBinding, Binding) and the class's
        // enter hook (built-in style/template application) run after the theme is applied.
        uno_props::expression::on_enter_all(&element);
        if let Some(on_enter_tree) = element.class().find_on_enter_tree() {
            on_enter_tree(&element);
        }
        // `CUIElement::EnterImpl` IsEnabled coercion from the parent (uielement.cpp:1286-1300).
        crate::ui_element::on_enter_coerce_is_enabled(&element);
        // Retained text re-entering after a live text-scale change re-resolves its size.
        crate::text_block::on_element_entering(&element);
        // An entering Image subscribes to its source (Uno `Image.OnLoaded`).
        crate::image::on_enter_live_tree(&element);
        // An entering ItemsRepeater runs `OnLoaded` (ItemsRepeater.cpp:494): a reload that
        // skipped an Unloaded resets its scrollers.
        crate::repeater::items_repeater::on_enter_live_tree(&element);
        // `CUIElement::EnterImpl` anchor registration: an element that can be a scroll anchor
        // registers with its nearest IScrollAnchorProvider ancestor.
        crate::repeater::viewport_manager_with_platform_features::on_element_entering_live_tree(&element);
        if crate::framework_element::hears_data_context(&element) {
            DATA_CONTEXT_WAITING.with(|waiting| {
                let mut waiting = waiting.borrow_mut();
                let place = place.min(waiting.len());
                waiting.insert(place, (walk, element.clone()));
            });
        }
        let children = children_of(&element);
        stack.push((element, true));
        stack.extend(children.into_iter().rev().map(|child| (child, false)));
    }
    drop(entering);
    if !nested {
        raise_data_context_of_entry(walk);
    }
}

/// Leaves `root` and its live subtree, in pre-order: Unloaded is queued (FrameworkElements
/// only), `IN_LIVE_TREE` cleared and the element dropped from the pending Loaded list.
///
/// An edit that is written here runs app code, which may change the tree. An element that it put
/// back into a live tree stays there, with everything below it.
pub(crate) fn leave(root: &Strong<DependencyObject>) {
    let mut stack: Vec<Strong<DependencyObject>> = vec![root.clone()];
    while let Some(element) = stack.pop() {
        if !is_live(&element) {
            continue;
        }
        // The parent left before its children, so a live one is in the tree again.
        if !element.ptr_eq(root) && element.parent().is_some_and(|parent| is_live(&parent)) {
            continue;
        }
        if is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), element.type_index()) {
            event_manager::queue_unloaded(&element);
        }
        // `CUIElement::LeaveImpl` IsEnabled coercion (uielement.cpp:1628-1650), which raises
        // IsEnabledChanged: the element's handlers are still known (:1838).
        crate::ui_element::on_leave_coerce_is_enabled(&element, root);
        // `CDependencyObject::LeaveImpl` (depends.cpp:1300-1307): a leaving element leaves the
        // access-key scope while display mode is on. Runs while the live flag is still set so
        // the scope-owner validity check (`IsValidAKElement`) sees the leaving element.
        crate::access_keys::on_element_leaving(&element);
        element.header().clear_flag(ObjFlags::IN_LIVE_TREE);
        // A number typed into a NumberBox goes to `Value` and a text typed into an editable
        // ComboBox to `SelectedItem`, before the bindings let go of their sources
        // (`on_leave_all`). This runs app code.
        crate::text_editing::number_box::on_element_leaving(&element);
        crate::dropdowns::combo_box::on_element_leaving(&element);
        if is_live(&element) {
            continue;
        }
        // A focused element that leaves the tree hands focus to the next focusable element
        // (`CControl::LeaveImpl`, Control.cpp:367); it is no longer live, so no event is
        // raised on it (T-05-29).
        crate::focus_manager::on_element_leaving(&element);
        // A popup leaving the live tree closes (`CPopup::LeaveImpl`, Popup.cpp:2758-2809); the
        // close is silent since the popup is no longer live (no event on a dead element).
        crate::popup::on_element_leaving(&element);
        // A flyout whose placement target leaves the live tree closes
        // (`FlyoutBase::SetPlacementTarget` Unloaded handler, FlyoutBase_partial.cpp:2986-2990).
        crate::flyout_base::on_element_leaving(&element);
        // A tooltip owner leaving the live tree cancels its timer and closes its tooltip (Uno
        // `OnOwnerUnloaded`, ToolTipService.cs:289-309). It stays registered (T-05-46).
        crate::tool_tip_service::on_element_leaving(&element);
        // A leaving element loses its pointer captures (T-05-13); no PointerCaptureLost is
        // raised on a dead element (WinUI CleanPointerElementObject, InputServices.cpp:371).
        crate::pointer_capture::release_all_for_leaving(&element);
        // A leaving element drops its gesture recogniser so timers and inertia stop (T-05-25).
        crate::gesture_input::on_element_left_tree(&element);
        data_context_heard(&element);
        uno_props::expression::on_leave_all(&element);
        if is_live(&element) {
            continue;
        }
        // `CFrameworkElement::LeaveImpl`: a leaving element unapplies the implicit style it
        // picked up from its parent (the explicit and built-in styles stay applied).
        uno_styling::Style::on_leave_tree(&element);
        event_manager::remove_requests(&element);
        // A leaving element stops owning its brushes (T-03-44).
        crate::brush_paint::release_owner(&element);
        // A leaving Image ends its source subscription (Uno `Image.OnUnloaded`).
        crate::image::on_leave_live_tree(&element);
        // A leaving ItemsRepeater runs `OnUnloaded` (ItemsRepeater.cpp:510): reset its scrollers.
        crate::repeater::items_repeater::on_leave_live_tree(&element);
        // `CUIElement::LeaveImpl` anchor unregistration.
        crate::repeater::viewport_manager_with_platform_features::on_element_leaving_live_tree(&element);
        notify(&element, false);
        let children = children_of(&element);
        stack.extend(children.into_iter().rev());
    }
    if is_live(root) {
        return;
    }
    // A subtree leaving the live tree releases any transition targets inside it (T-04-33: a
    // root teardown must never strand a leaving element) and drops layout-transition
    // bookkeeping so a later re-enter is treated as a new element.
    crate::transition_target::TransitionTarget::release_within(root);
    crate::layout_transition::on_subtree_left(root);
}

/// Takes `root` and everything below it out of the live tree without a word, for a root that goes
/// when the thread has no dispatcher queue: an element only stops being live and waiting for its
/// Loaded, so that it can enter another root.
///
/// "No queue" is also so when the thread ends. So this raises no event, writes no edit, and calls
/// no code of the app: a class that was registered at run time is asked for its children as its
/// nearest class of the port. Children that only such a class knows stay live.
pub(crate) fn leave_silently(root: &Strong<DependencyObject>) {
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        if !is_live(&element) {
            continue;
        }
        element.header().clear_flag(ObjFlags::IN_LIVE_TREE);
        event_manager::remove_requests(&element);
        let class = std::iter::successors(Some(element.class()), |class| class.base)
            .find(|class| class.type_index.0 < DYNAMIC_BASE);
        if let Some(class) = class {
            stack.extend(children_as(&element, class));
        }
    }
}
