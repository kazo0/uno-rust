//! Layout-pass-driven theme transitions: `EntranceThemeTransition`,
//! `AddDeleteThemeTransition`, `RepositionThemeTransition` and `ReorderThemeTransition`
//! (ANIM-03 part 2, D-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/LayoutTransition.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/LayoutTransition_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/EntranceThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AddDeleteThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RepositionThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ReorderThemeTransition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (MeasureCore transition check :1474-1480)
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (ArrangeCore transition check :1728-1735)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/EntranceThemeTransition.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/RepositionThemeTransition.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs
//!
//! Pitfall 7: these transitions are a layout-manager feature, not a storyboard-engine feature.
//! The layout pass is the driver: [`finish_layout_pass`] runs at the end of
//! `CLayoutManager::UpdateLayout`, diffs each element's layout slot against the previous pass,
//! resolves the transition on the element or its container (`UIElement.Transitions`,
//! `Panel.ChildrenTransitions`, `ContentControl.ContentTransitions`, `Border.ChildTransitions`)
//! and starts the generated storyboard (04-09's `ThemeGenerator`) on the fake clock. While a
//! transition runs the element is the layout manager's "transitioning element":
//! `measure_core` returns its frozen desired size (and skips template application, WinUI
//! framework.cpp:1474-1480) and `arrange_core` restores its frozen slot (framework.cpp:1728).
//!
//! Leaving elements are not handled here: a delete transition routes the child through
//! `transition_target::TransitionTarget`, which keeps it alive and renders it until the
//! out-storyboard completes.
//!
//! Stagger (`IsStaggeringEnabled`) uses a 50 ms per-child begin-time step. WinUI reads the step
//! from the uxtheme PVL table (`StaggerFunctionBase`), which is not in the pinned sources; the
//! edge probe flags exact stagger timings for verify-work.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_anim::{
    Storyboard, register_completed_callback, unregister_completed_callback,
};
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BORDER_CHILDTRANSITIONS, PROP_CONTENTCONTROL_CONTENTTRANSITIONS,
    PROP_ITEMSCONTROL_ITEMCONTAINERTRANSITIONS, PROP_PANEL_CHILDRENTRANSITIONS,
    PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_TRANSITIONS,
    TYPE_ADDDELETETHEMETRANSITION, TYPE_ENTRANCETHEMETRANSITION, TYPE_REORDERTHEMETRANSITION,
    TYPE_REPOSITIONTHEMETRANSITION,
};
use uno_props::DependencyObject;
use uno_types::{PointF, RectF, SizeF};

use crate::layout_storage::LayoutStorage;
use crate::routed_event::HandlerToken;
use crate::simple_transitions::{TRIGGER_LAYOUT, TRIGGER_LOAD};
use crate::theme_animations::{
    EntranceThemeTransition, RepositionThemeTransition,
};
use crate::theme_generator::{
    TA_ADDTOGRID_ADDED, TA_ADDTOGRID_AFFECTED, TA_ENTERPAGE_TARGET, TA_REPOSITION_TARGET,
    TAS_ADDTOGRID, TAS_ENTERPAGE, TAS_REPOSITION, ThemeGenerator, ThemeGeneratorHelper,
};
use crate::transition_collection::TransitionCollection;
use crate::ui_element::UIElement;

/// `TransitionTrigger::Reparent` (the fourth value after Load/Layout/Unload).
pub const TRIGGER_REPARENT: i64 = 3;

/// Per-child stagger begin-time step in milliseconds (see the module note).
pub const STAGGER_DELAY_MS: i64 = 50;

/// Which layout transition a `Transition` object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionKind {
    Entrance,
    AddDelete,
    Reposition,
    Reorder,
}

/// The kind of a transition object, or `None` for a non-layout transition.
pub fn transition_kind(transition: &DependencyObject) -> Option<TransitionKind> {
    let type_index = transition.type_index();
    if is_assignable_from(TypeIndex(TYPE_ENTRANCETHEMETRANSITION), type_index) {
        Some(TransitionKind::Entrance)
    } else if is_assignable_from(TypeIndex(TYPE_ADDDELETETHEMETRANSITION), type_index) {
        Some(TransitionKind::AddDelete)
    } else if is_assignable_from(TypeIndex(TYPE_REPOSITIONTHEMETRANSITION), type_index) {
        Some(TransitionKind::Reposition)
    } else if is_assignable_from(TypeIndex(TYPE_REORDERTHEMETRANSITION), type_index) {
        Some(TransitionKind::Reorder)
    } else {
        None
    }
}

/// `ParticipatesInTransitionImpl` per transition type (`LayoutTransition_partial.cpp`):
/// Entrance only on Load; Reposition on Layout/Reparent; Reorder on Layout/Reparent; AddDelete
/// on every trigger (no fast-mutation context exists in this port).
pub fn participates(kind: TransitionKind, trigger: i64) -> bool {
    match kind {
        TransitionKind::Entrance => trigger == TRIGGER_LOAD,
        TransitionKind::AddDelete => true,
        TransitionKind::Reposition => trigger == TRIGGER_LAYOUT || trigger == TRIGGER_REPARENT,
        TransitionKind::Reorder => trigger == TRIGGER_LAYOUT || trigger == TRIGGER_REPARENT,
    }
}

fn address(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

/// The `Transition` objects in an element's `UIElement.Transitions` collection.
pub(crate) fn transitions_of(object: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    match object.get_value(PropertyIndex(PROP_UIELEMENT_TRANSITIONS)) {
        uno_props::Value::Object(collection) => TransitionCollection::items(&collection),
        _ => Vec::new(),
    }
}

/// The transition collections a container carries for its children
/// (`Panel.ChildrenTransitions`, `ContentControl.ContentTransitions`,
/// `Border.ChildTransitions`, `ItemsControl.ItemContainerTransitions`).
pub(crate) fn container_transitions(parent: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    for property in [
        PROP_PANEL_CHILDRENTRANSITIONS,
        PROP_CONTENTCONTROL_CONTENTTRANSITIONS,
        PROP_BORDER_CHILDTRANSITIONS,
        PROP_ITEMSCONTROL_ITEMCONTAINERTRANSITIONS,
    ] {
        if let uno_props::Value::Object(collection) = parent.get_value(PropertyIndex(property)) {
            let items = TransitionCollection::items(&collection);
            if !items.is_empty() {
                return items;
            }
        }
    }
    Vec::new()
}

/// `CTransition::AppendAllTransitionsNoAddRefs`: the transitions on the element, then those its
/// parent container declares for its children.
fn find_transition(
    element: &Strong<DependencyObject>,
    trigger: i64,
) -> Option<Strong<DependencyObject>> {
    let mut candidates = transitions_of(element);
    if let Some(parent) = element.parent() {
        candidates.extend(container_transitions(&parent));
    }
    candidates
        .into_iter()
        .find(|transition| transition_kind(transition).is_some_and(|kind| participates(kind, trigger)))
}

/// The `AddDeleteThemeTransition` that governs a child leaving `owner` (container transitions
/// first, then the child's own).
pub(crate) fn find_delete_transition(
    owner: &Strong<DependencyObject>,
    child: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    container_transitions(owner)
        .into_iter()
        .chain(transitions_of(child))
        .find(|transition| transition_kind(transition) == Some(TransitionKind::AddDelete))
}

fn is_staggering_enabled(transition: &Strong<DependencyObject>) -> bool {
    match transition_kind(transition) {
        Some(TransitionKind::Entrance) => EntranceThemeTransition::is_staggering_enabled(transition),
        Some(TransitionKind::Reposition) => {
            RepositionThemeTransition::is_staggering_enabled(transition)
        }
        Some(TransitionKind::Reorder) => true,
        _ => false,
    }
}

/// One element currently animating a layout transition. Its measure and arrange are frozen at
/// the transition target slot (`GetTransitioningElement()` in WinUI).
struct ActiveTransition {
    element: Strong<DependencyObject>,
    token: u64,
    handler: HandlerToken,
    storyboard: Strong<DependencyObject>,
    slot: RectF,
    render_size: SizeF,
    offset: PointF,
    desired: SizeF,
    /// The `RenderTransform` the element had before the generated storyboard installed its
    /// `CompositeTransform`; restored when the transition completes (Uno `PopRenderTransform`).
    previous_transform: Option<Strong<DependencyObject>>,
}

#[derive(Default)]
struct Engine {
    active: Vec<ActiveTransition>,
    /// Elements that entered the live tree with a Load transition, awaiting their first layout.
    pending_load: Vec<Strong<DependencyObject>>,
    /// The layout slot each element had at the end of the previous pass, for slot diffs.
    last_slots: Vec<(usize, Weak<DependencyObject>, RectF)>,
    next_token: u64,
}

thread_local! {
    static ENGINE: RefCell<Engine> = const {
        RefCell::new(Engine {
            active: Vec::new(),
            pending_load: Vec::new(),
            last_slots: Vec::new(),
            next_token: 1,
        })
    };
}

fn next_token() -> u64 {
    ENGINE.with(|engine| {
        let mut engine = engine.borrow_mut();
        let token = engine.next_token;
        engine.next_token += 1;
        token
    })
}

/// Called from the FrameworkElement enter hook: an element entering the live tree with a
/// Load-participating transition is recorded for the next layout pass, where its first slot is
/// known and the storyboard can be generated.
pub(crate) fn on_element_entered(element: &Strong<DependencyObject>) {
    if !crate::live_tree::is_live(element) {
        return;
    }
    if find_transition(element, TRIGGER_LOAD).is_none() {
        return;
    }
    ENGINE.with(|engine| {
        let mut engine = engine.borrow_mut();
        let ptr = address(element);
        if !engine
            .pending_load
            .iter()
            .any(|pending| address(pending) == ptr)
        {
            engine.pending_load.push(element.clone());
        }
    });
}

/// Drops the engine's bookkeeping for a subtree that left the live tree (so a later re-enter
/// is treated as a new element, not a slot move) and finishes any active transition inside it.
pub(crate) fn on_subtree_left(root: &Strong<DependencyObject>) {
    let elements = subtree_elements(root);
    let pointers: Vec<usize> = elements.iter().map(|element| address(element)).collect();
    let active_elements: Vec<Strong<DependencyObject>> = ENGINE.with(|engine| {
        engine
            .borrow()
            .active
            .iter()
            .filter(|active| pointers.contains(&address(&active.element)))
            .map(|active| active.element.clone())
            .collect()
    });
    for element in active_elements {
        finish_transition(&element);
    }
    ENGINE.with(|engine| {
        let mut engine = engine.borrow_mut();
        engine
            .pending_load
            .retain(|pending| !pointers.contains(&address(pending)));
        engine.last_slots.retain(|(ptr, _, _)| !pointers.contains(ptr));
    });
}

fn subtree_elements(root: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut elements = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        elements.push(element.clone());
        for child in crate::live_tree::children_of(&element).into_iter().rev() {
            stack.push(child);
        }
    }
    elements
}

/// The end-of-layout-pass driver (`CLayoutManager::UpdateLayout` transition phase): record the
/// new slots, start Load transitions for elements that just got their first slot, and start
/// Layout transitions for elements whose slot moved since the previous pass.
pub(crate) fn finish_layout_pass(root: &Strong<DependencyObject>) {
    let elements = subtree_elements(root);
    let pending_load = ENGINE.with(|engine| std::mem::take(&mut engine.borrow_mut().pending_load));

    // Slot diffs against the previous pass, skipping elements already transitioning (T-04-34:
    // a transitioning element's frozen slot does not re-trigger a transition).
    let mut moves: Vec<(Strong<DependencyObject>, RectF, RectF)> = Vec::new();
    ENGINE.with(|engine| {
        let engine = engine.borrow();
        for element in &elements {
            let Some(slot) = UIElement::layout_slot(element) else {
                continue;
            };
            let ptr = address(element);
            if engine.active.iter().any(|active| address(&active.element) == ptr) {
                continue;
            }
            let previous = engine
                .last_slots
                .iter()
                .find(|(candidate, _, _)| *candidate == ptr)
                .map(|(_, _, slot)| *slot);
            if let Some(previous) = previous
                && previous != slot
            {
                moves.push((element.clone(), previous, slot));
            }
        }
    });

    // Record this pass's slots.
    ENGINE.with(|engine| {
        let mut engine = engine.borrow_mut();
        engine
            .last_slots
            .retain(|(_, weak, _)| weak.upgrade().is_some());
        for element in &elements {
            let Some(slot) = UIElement::layout_slot(element) else {
                continue;
            };
            let ptr = address(element);
            match engine
                .last_slots
                .iter_mut()
                .find(|(candidate, _, _)| *candidate == ptr)
            {
                Some((_, _, previous)) => *previous = slot,
                None => engine
                    .last_slots
                    .push((ptr, element.downgrade(), slot)),
            }
        }
    });

    let mut stagger_counts: Vec<(usize, i64)> = Vec::new();

    // Load trigger: elements that entered the live tree with an Entrance (or AddDelete) and
    // now have a layout slot.
    for element in pending_load {
        if !crate::live_tree::is_live(&element) {
            continue;
        }
        let Some(slot) = UIElement::layout_slot(&element) else {
            continue;
        };
        let Some(transition) = find_transition(&element, TRIGGER_LOAD) else {
            continue;
        };
        let begin_ms = stagger_time(&transition, &mut stagger_counts);
        let start_offset = match transition_kind(&transition) {
            Some(TransitionKind::Entrance) => (
                EntranceThemeTransition::from_horizontal_offset(&transition) as f32,
                EntranceThemeTransition::from_vertical_offset(&transition) as f32,
            ),
            _ => (0.0, 0.0),
        };
        start_layout_transition(&element, transition, TRIGGER_LOAD, slot, start_offset, begin_ms);
    }

    // Layout trigger: elements whose arrange slot moved since the previous pass.
    for (element, old_slot, new_slot) in moves {
        if !crate::live_tree::is_live(&element) {
            continue;
        }
        let Some(transition) = find_transition(&element, TRIGGER_LAYOUT) else {
            continue;
        };
        let begin_ms = stagger_time(&transition, &mut stagger_counts);
        let start_offset = (old_slot.x - new_slot.x, old_slot.y - new_slot.y);
        start_layout_transition(&element, transition, TRIGGER_LAYOUT, new_slot, start_offset, begin_ms);
    }
}

/// Assigns a stagger begin time when the transition staggers (one 50 ms step per transitioning
/// child sharing the same transition object in this pass).
fn stagger_time(transition: &Strong<DependencyObject>, counts: &mut Vec<(usize, i64)>) -> i64 {
    if !is_staggering_enabled(transition) {
        return 0;
    }
    let ptr = address(transition);
    let index = match counts.iter_mut().find(|(candidate, _)| *candidate == ptr) {
        Some((_, count)) => {
            let index = *count;
            *count += 1;
            index
        }
        None => {
            counts.push((ptr, 1));
            0
        }
    };
    index * STAGGER_DELAY_MS
}

/// Generates and begins the storyboard for a layout transition on `element`. Returns whether a
/// non-zero-duration transition started; a zero-duration or ungeneratable storyboard leaves the
/// element untouched (it appears/moves immediately).
fn start_layout_transition(
    element: &Strong<DependencyObject>,
    transition: Strong<DependencyObject>,
    trigger: i64,
    slot: RectF,
    start_offset: (f32, f32),
    begin_ms: i64,
) -> bool {
    let Some(kind) = transition_kind(&transition) else {
        return false;
    };
    let (storyboard_id, target_id) = match (kind, trigger) {
        (TransitionKind::Entrance, TRIGGER_LOAD) => (TAS_ENTERPAGE, TA_ENTERPAGE_TARGET),
        (TransitionKind::AddDelete, TRIGGER_LOAD) => (TAS_ADDTOGRID, TA_ADDTOGRID_ADDED),
        (TransitionKind::AddDelete, _) => (TAS_ADDTOGRID, TA_ADDTOGRID_AFFECTED),
        (TransitionKind::Reposition, _) => (TAS_REPOSITION, TA_REPOSITION_TARGET),
        (TransitionKind::Reorder, _) => (TAS_ADDTOGRID, TA_ADDTOGRID_AFFECTED),
        _ => return false,
    };

    let storyboard = Storyboard::create();
    let mut helper = ThemeGeneratorHelper::new(
        start_offset,
        (0.0, 0.0),
        None,
        Some(element),
        false,
        &storyboard,
    );
    helper.initialize();
    if begin_ms > 0 {
        helper.set_additional_time(begin_ms);
    }
    ThemeGenerator::add_timelines(storyboard_id, target_id, &mut helper);

    let Some(duration) = Storyboard::duration_seconds(&storyboard) else {
        return false;
    };
    if duration <= 0.0 {
        return false;
    }

    let previous_transform = match element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        uno_props::Value::Object(transform) => Some(transform),
        _ => None,
    };
    let token = next_token();
    let ctx = std::ptr::without_provenance_mut::<c_void>(token as usize);
    let handler = register_completed_callback(&storyboard, on_transition_completed, ctx, None);
    if Storyboard::begin_with_first_frame(&storyboard).is_err() {
        unregister_completed_callback(&storyboard, handler);
        return false;
    }

    let active = ActiveTransition {
        element: element.clone(),
        token,
        handler,
        storyboard,
        slot,
        render_size: UIElement::render_size(element),
        offset: UIElement::layout_offset(element),
        desired: UIElement::desired_size(element),
        previous_transform,
    };
    ENGINE.with(|engine| engine.borrow_mut().active.push(active));
    true
}

/// `Timeline.Completed` for a layout transition: unfreeze the element's layout and restore its
/// previous `RenderTransform` (stopping the storyboard clears the animated values).
extern "C" fn on_transition_completed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
    let token = ctx as usize as u64;
    let element = ENGINE.with(|engine| {
        engine
            .borrow()
            .active
            .iter()
            .find(|active| active.token == token)
            .map(|active| active.element.clone())
    });
    if let Some(element) = element {
        finish_transition(&element);
    }
}

/// Ends `element`'s active layout transition, if any: unregisters the completion callback,
/// stops the storyboard (clearing its animated values) and restores the previous
/// `RenderTransform`.
pub(crate) fn finish_transition(element: &Strong<DependencyObject>) {
    let ptr = address(element);
    let entry = ENGINE.with(|engine| {
        let mut engine = engine.borrow_mut();
        let index = engine
            .active
            .iter()
            .position(|active| address(&active.element) == ptr)?;
        Some(engine.active.remove(index))
    });
    let Some(entry) = entry else {
        return;
    };
    unregister_completed_callback(&entry.storyboard, entry.handler);
    let _ = Storyboard::stop(&entry.storyboard);
    let _ = element.set_value(
        PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
        match &entry.previous_transform {
            Some(transform) => uno_props::Value::Object(transform.clone()),
            None => uno_props::Value::Null,
        },
    );
}

/// Whether `element` is the layout manager's transitioning element right now.
pub fn is_transitioning(element: &DependencyObject) -> bool {
    let ptr = address(element);
    ENGINE.with(|engine| {
        engine
            .borrow()
            .active
            .iter()
            .any(|active| address(&active.element) == ptr)
    })
}

/// The frozen desired size of a transitioning element (`MeasureInternal`'s
/// `transitioningConstraint`, uielement.cpp:4052-4058). `measure_core` returns it without
/// running the measure override or applying a template (framework.cpp:1474-1480).
pub(crate) fn frozen_measure(element: &DependencyObject) -> Option<SizeF> {
    let ptr = address(element);
    ENGINE.with(|engine| {
        engine
            .borrow()
            .active
            .iter()
            .find(|active| address(&active.element) == ptr)
            .map(|active| active.desired)
    })
}

/// The frozen `(layout slot, render size, offset)` of a transitioning element; `arrange_core`
/// restores them when the parent arranges the element at another slot during the animation.
pub(crate) fn frozen_arrangement(
    element: &DependencyObject,
) -> Option<(RectF, SizeF, PointF)> {
    let ptr = address(element);
    ENGINE.with(|engine| {
        engine
            .borrow()
            .active
            .iter()
            .find(|active| address(&active.element) == ptr)
            .map(|active| (active.slot, active.render_size, active.offset))
    })
}

/// The number of active layout transitions on this thread (test diagnostics).
pub fn active_transition_count() -> usize {
    ENGINE.with(|engine| engine.borrow().active.len())
}

/// The number of elements awaiting their first layout pass with a Load transition (diagnostics).
pub fn pending_load_count() -> usize {
    ENGINE.with(|engine| engine.borrow().pending_load.len())
}

/// `CUIElement::ArrangeInternal` helper: stores the frozen arrangement and returns the frozen
/// render size. Used by `arrange_core`.
pub(crate) fn apply_frozen_arrangement(
    element: &DependencyObject,
    slot: RectF,
    render_size: SizeF,
    offset: PointF,
) -> SizeF {
    element.with_layout_storage::<LayoutStorage, _>(|state| {
        state.final_rect = Some(slot);
        state.render_size = render_size;
        state.offset = offset;
    });
    render_size
}
