//! `Microsoft.UI.Xaml.Controls.LinedFlowLayoutItemCollectionTransitionProvider`: the default
//! item transition provider `LinedFlowLayout` returns from
//! `CreateDefaultItemTransitionProvider` (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayoutItemCollectionTransitionProvider.cpp
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayoutItemCollectionTransitionProvider.h
//! Implements: Microsoft.UI.Xaml.Controls.LinedFlowLayoutItemCollectionTransitionProvider
//!
//! `ShouldAnimateCore` returns true for every transition. `StartTransitions` partitions the
//! batch into Add, Remove and Move transitions and starts them in that order
//! (`StartAddTransitions`, `StartRemoveTransitions`, `StartMoveTransitions`), keeping WinUI's
//! skip rules: a Remove with `CollectionChangeReset` is skipped when the batch has Add
//! transitions (the add animation brings the item back), and a Move with `LayoutTransition` is
//! skipped (an element shifting into its initial position). A skipped transition is not started,
//! so the base provider raises `TransitionCompleted` for it in `OnRendering`.
//!
//! Per owner decision D-24 (option B) the animation body is not ported yet: WinUI's
//! `CompositionAnimationGroup`/`ScalarKeyFrameAnimation`/`Vector3KeyFrameAnimation`/
//! `CubicBezierEasingFunction`/`ScopedBatch` are ANIM-05 (v2) and absent from `uno-composition`.
//! Each started transition completes immediately through
//! `ItemCollectionTransitionProgress::Complete`, so the final layout is identical with no
//! motion. The deviation and the ANIM-05 revisit condition are recorded in
//! `tracking/deviations/07-39-lined-flow-transition-animation.md`.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LINEDFLOWLAYOUTITEMCOLLECTIONTRANSITIONPROVIDER;
use uno_props::{ClassVTable, DependencyObject};

use crate::repeater::item_collection_transition::{
    ItemCollectionTransition, TRANSITION_OPERATION_ADD, TRANSITION_OPERATION_REMOVE,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET, TRANSITION_TRIGGER_LAYOUT_TRANSITION,
};
use crate::repeater::item_collection_transition_progress::ItemCollectionTransitionProgress;
use crate::repeater::item_collection_transition_provider::{
    ItemCollectionTransitionProvider, ItemCollectionTransitionProviderOverrides,
};

static LINED_FLOW_TRANSITION_PROVIDER_OVERRIDES: ItemCollectionTransitionProviderOverrides =
    ItemCollectionTransitionProviderOverrides {
        should_animate_core: Some(should_animate_core),
        start_transitions: Some(start_transitions),
    };

static LINED_FLOW_TRANSITION_PROVIDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINEDFLOWLAYOUTITEMCOLLECTIONTRANSITIONPROVIDER),
    base: Some(ItemCollectionTransitionProvider::class_vtable()),
    create: Some(create_provider),
    overrides: Some(&LINED_FLOW_TRANSITION_PROVIDER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_provider(type_index: TypeIndex) -> Strong<DependencyObject> {
    ItemCollectionTransitionProvider::create_derived(
        type_index,
        &LINED_FLOW_TRANSITION_PROVIDER_VTABLE,
        None,
    )
}

/// `ShouldAnimateCore(transition)` (`LinedFlowLayoutItemCollectionTransitionProvider.cpp:45-48`).
fn should_animate_core(
    _provider: &DependencyObject,
    _transition: &Strong<DependencyObject>,
) -> bool {
    true
}

/// `StartTransitions(transitions)` (`:11-43`): partition Add / Remove / Move, then start each
/// group in that order.
fn start_transitions(
    _provider: &DependencyObject,
    transitions: &[Strong<DependencyObject>],
) {
    let mut add_transitions: Vec<Strong<DependencyObject>> = Vec::new();
    let mut remove_transitions: Vec<Strong<DependencyObject>> = Vec::new();
    let mut move_transitions: Vec<Strong<DependencyObject>> = Vec::new();
    for transition in transitions {
        match ItemCollectionTransition::operation(transition) {
            TRANSITION_OPERATION_ADD => add_transitions.push(transition.clone()),
            TRANSITION_OPERATION_REMOVE => remove_transitions.push(transition.clone()),
            // `MUX_ASSERT(operation == Move)`: every other operation is a Move.
            _ => move_transitions.push(transition.clone()),
        }
    }
    let has_add_transitions = !add_transitions.is_empty();
    let has_remove_transitions = !remove_transitions.is_empty();
    let has_move_transitions = !move_transitions.is_empty();
    start_add_transitions(&add_transitions, has_remove_transitions, has_move_transitions);
    start_remove_transitions(&remove_transitions, has_add_transitions);
    start_move_transitions(&move_transitions, has_remove_transitions);
}

/// `StartAddTransitions` (`:50-116`), animation body replaced by D-24 option B.
fn start_add_transitions(
    transitions: &[Strong<DependencyObject>],
    _has_remove_transitions: bool,
    _has_move_transitions: bool,
) {
    // WinUI chooses between the initial slide-in (no CollectionChangeAdd trigger) and the
    // delayed scale-in (with it) here; with no animation both complete immediately.
    for transition in transitions {
        complete_immediately(transition);
    }
}

/// `StartRemoveTransitions` (`:118-164`), animation body replaced by D-24 option B.
fn start_remove_transitions(transitions: &[Strong<DependencyObject>], has_add_animations: bool) {
    for transition in transitions {
        // On a reset with add animations the delete animation is skipped: the add animation
        // brings the elements back.
        if ItemCollectionTransition::triggers(transition)
            & TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET
            != 0
            && has_add_animations
        {
            continue;
        }
        complete_immediately(transition);
    }
}

/// `StartMoveTransitions` (`:166-278`), animation body replaced by D-24 option B.
fn start_move_transitions(
    transitions: &[Strong<DependencyObject>],
    _has_remove_transitions: bool,
) {
    for transition in transitions {
        // A Move during the initial add animations (LayoutTransition) is not animated.
        if ItemCollectionTransition::triggers(transition) & TRANSITION_TRIGGER_LAYOUT_TRANSITION
            != 0
        {
            continue;
        }
        complete_immediately(transition);
    }
}

/// D-24 option B: start the transition and complete it at once (no motion).
fn complete_immediately(transition: &Strong<DependencyObject>) {
    let progress = ItemCollectionTransition::start(transition);
    ItemCollectionTransitionProgress::complete(&progress);
}

/// Entry points for
/// `Microsoft.UI.Xaml.Controls.LinedFlowLayoutItemCollectionTransitionProvider`.
pub struct LinedFlowLayoutItemCollectionTransitionProvider;

impl LinedFlowLayoutItemCollectionTransitionProvider {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINED_FLOW_TRANSITION_PROVIDER_VTABLE
    }

    /// `LinedFlowLayoutItemCollectionTransitionProvider()`.
    pub fn create() -> Strong<DependencyObject> {
        create_provider(TypeIndex(TYPE_LINEDFLOWLAYOUTITEMCOLLECTIONTRANSITIONPROVIDER))
    }
}
