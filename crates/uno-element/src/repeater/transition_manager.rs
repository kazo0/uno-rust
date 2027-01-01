//! `TransitionManager`: the `ItemsRepeater`'s item-transition bookkeeping (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/TransitionManager.cpp
//!   winui@14364e6c src/controls/dev/Repeater/TransitionManager.h
//!
//! The manager infers the animation context from heuristics recorded since the last arrange:
//! a collection Add/Remove/Reset (from `ItemsSourceView.CollectionChanged`) and a layout change
//! (`OnLayoutChanging`). `OnElementPrepared` queues an Add transition for a newly realised
//! element, `ClearElement` asks the provider whether a cleared element should animate out and
//! queues a Remove transition, and `OnElementBoundsChanged` queues a Move transition. When a
//! Remove transition completes the element goes back to the element factory; `OnOwnerArranged`
//! clears the recorded context for the next pass.
//!
//! No repeater class-data borrow is held across `ShouldAnimate`, `QueueTransition` or the
//! `TransitionCompleted` handler (ADR 0003, T-07-53).

use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::tables::EVENT_ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED;
use uno_props::events::{EventIndex, HandlerToken, RoutedEventArgs, add_framework_handler_record};
use uno_props::DependencyObject;
use uno_types::RectF;

use crate::repeater::item_collection_transition::{
    ItemCollectionTransition, TRANSITION_OPERATION_ADD, TRANSITION_OPERATION_REMOVE,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD, TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET, TRANSITION_TRIGGER_LAYOUT_TRANSITION,
};
use crate::repeater::item_collection_transition_completed_event_args::ItemCollectionTransitionCompletedEventArgs;
use crate::repeater::item_collection_transition_provider::ItemCollectionTransitionProvider;
use crate::repeater::items_repeater::{self, with_repeater_data};
use crate::repeater::items_source_view::{NotifyCollectionChangedAction, NotifyCollectionChangedArgs};
use crate::repeater::view_manager;
use crate::ui_element::UIElement;

/// `m_transitionProvider`, the recorded context flags and the `TransitionCompleted` token.
#[derive(Default)]
pub(crate) struct TransitionManager {
    provider: Option<Strong<DependencyObject>>,
    has_recorded_adds: bool,
    has_recorded_removes: bool,
    has_recorded_resets: bool,
    has_recorded_layout_transitions: bool,
    transition_completed: Option<HandlerToken>,
}

/// `OnTransitionProviderChanged(newTransitionProvider)` (TransitionManager.cpp:18-34): unsubscribes
/// the old provider's `TransitionCompleted` and subscribes the new provider's.
pub(crate) fn on_transition_provider_changed(
    repeater: &Strong<DependencyObject>,
    new_provider: Option<Strong<DependencyObject>>,
) {
    let (old_provider, old_token) = with_repeater_data(repeater, |data| {
        let old_provider = data.transition.provider.take();
        let old_token = data.transition.transition_completed.take();
        data.transition.provider = new_provider.clone();
        (old_provider, old_token)
    })
    .unwrap_or((None, None));
    if let (Some(old_provider), Some(token)) = (old_provider, old_token) {
        ItemCollectionTransitionProvider::remove_transition_completed(&old_provider, token);
    }
    if let Some(provider) = new_provider {
        let link = with_repeater_data(repeater, |data| data.link).unwrap_or(0);
        let token = add_framework_handler_record(
            &provider,
            EventIndex(EVENT_ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED),
            on_transition_provider_transition_completed,
            items_repeater::link_ctx(link),
            None,
            false,
        );
        with_repeater_data(repeater, |data| {
            data.transition.transition_completed = Some(token);
        });
    }
}

/// `OnLayoutChanging()` (`:36-39`).
pub(crate) fn on_layout_changing(repeater: &DependencyObject) {
    with_repeater_data(repeater, |data| {
        data.transition.has_recorded_layout_transitions = true;
    });
}

/// `OnItemsSourceChanged(sender, args)` (`:41-63`): records the collection change that the next
/// arrange should treat as a transition context.
pub(crate) fn on_items_source_changed(
    repeater: &DependencyObject,
    args: &NotifyCollectionChangedArgs,
) {
    with_repeater_data(repeater, |data| {
        let transition = &mut data.transition;
        match args.action {
            NotifyCollectionChangedAction::Add => transition.has_recorded_adds = true,
            NotifyCollectionChangedAction::Remove => transition.has_recorded_removes = true,
            NotifyCollectionChangedAction::Replace => {
                transition.has_recorded_adds = true;
                transition.has_recorded_removes = true;
            }
            NotifyCollectionChangedAction::Reset => transition.has_recorded_resets = true,
            NotifyCollectionChangedAction::Move => {}
        }
    });
}

/// The provider and the Add triggers recorded since the last arrange.
fn add_context(
    repeater: &DependencyObject,
) -> (Option<Strong<DependencyObject>>, i64) {
    with_repeater_data(repeater, |data| {
        let transition = &data.transition;
        let mut triggers = 0;
        if transition.has_recorded_adds {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD;
        }
        if transition.has_recorded_resets {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET;
        }
        if transition.has_recorded_layout_transitions {
            triggers |= TRANSITION_TRIGGER_LAYOUT_TRANSITION;
        }
        (transition.provider.clone(), triggers)
    })
    .unwrap_or((None, 0))
}

/// `OnElementPrepared(element)` (`:65-86`): queues an Add transition when a transition context
/// was recorded since the last arrange.
pub(crate) fn on_element_prepared(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
) {
    let (provider, triggers) = add_context(repeater);
    let Some(provider) = provider else {
        return;
    };
    if triggers == 0 {
        return;
    }
    let transition =
        ItemCollectionTransition::create(&provider, element, TRANSITION_OPERATION_ADD, triggers);
    ItemCollectionTransitionProvider::queue_transition(&provider, &transition);
}

/// `ClearElement(element)` (`:88-112`): whether the element should animate out instead of being
/// cleared immediately; when it should, a Remove transition is queued.
pub(crate) fn clear_element(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
) -> bool {
    let (provider, triggers) = with_repeater_data(repeater, |data| {
        let transition = &data.transition;
        let mut triggers = 0;
        if transition.has_recorded_removes {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE;
        }
        if transition.has_recorded_resets {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET;
        }
        (transition.provider.clone(), triggers)
    })
    .unwrap_or((None, 0));
    let Some(provider) = provider else {
        return false;
    };
    if triggers == 0 {
        return false;
    }
    let transition = ItemCollectionTransition::create(
        &provider,
        element,
        TRANSITION_OPERATION_REMOVE,
        triggers,
    );
    if !ItemCollectionTransitionProvider::should_animate(&provider, &transition) {
        return false;
    }
    ItemCollectionTransitionProvider::queue_transition(&provider, &transition);
    true
}

/// `OnElementBoundsChanged(element, oldBounds, newBounds)` (`:114-140`): queues a Move
/// transition; a bounds change with no recorded context is a layout transition.
pub(crate) fn on_element_bounds_changed(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
    old_bounds: RectF,
    new_bounds: RectF,
) {
    let (provider, mut triggers) = with_repeater_data(repeater, |data| {
        let transition = &data.transition;
        let mut triggers = 0;
        if transition.has_recorded_adds {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD;
        }
        if transition.has_recorded_removes {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE;
        }
        if transition.has_recorded_resets {
            triggers |= TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET;
        }
        if transition.has_recorded_layout_transitions {
            triggers |= TRANSITION_TRIGGER_LAYOUT_TRANSITION;
        }
        (transition.provider.clone(), triggers)
    })
    .unwrap_or((None, 0));
    let Some(provider) = provider else {
        return;
    };
    if triggers == 0 {
        triggers = TRANSITION_TRIGGER_LAYOUT_TRANSITION;
    }
    let transition =
        ItemCollectionTransition::create_move(&provider, element, triggers, old_bounds, new_bounds);
    ItemCollectionTransitionProvider::queue_transition(&provider, &transition);
}

/// `OnOwnerArranged()` (`:142-148`): clears the recorded context for the next arrange.
pub(crate) fn on_owner_arranged(repeater: &DependencyObject) {
    with_repeater_data(repeater, |data| {
        let transition = &mut data.transition;
        transition.has_recorded_adds = false;
        transition.has_recorded_removes = false;
        transition.has_recorded_resets = false;
        transition.has_recorded_layout_transitions = false;
    });
}

/// `OnTransitionProviderTransitionCompleted(sender, args)` (`:150-162`): a Remove transition
/// that completed releases the element to the element factory and invalidates arrange.
extern "C" fn on_transition_provider_transition_completed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(repeater) = items_repeater::repeater_for(ctx) else {
        return;
    };
    let Some(args) = args.payload::<Strong<DependencyObject>>() else {
        return;
    };
    let Some(transition) = ItemCollectionTransitionCompletedEventArgs::transition(args) else {
        return;
    };
    if ItemCollectionTransition::operation(&transition) != TRANSITION_OPERATION_REMOVE {
        return;
    }
    let Some(element) = ItemCollectionTransitionCompletedEventArgs::element(args) else {
        return;
    };
    if !element.parent().is_some_and(|parent| parent.ptr_eq(&repeater)) {
        return;
    }
    view_manager::clear_element_to_element_factory(&repeater, &element);
    // Invalidate arrange so that repeater can arrange this element off-screen.
    UIElement::invalidate_arrange(&repeater);
}

/// Detaches the repeater from its provider (the repeater's `drain_class_data`): unsubscribes the
/// `TransitionCompleted` handler and returns the provider so the caller releases it outside the
/// class-data borrow.
pub(crate) fn detach(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let (provider, token) = with_repeater_data(repeater, |data| {
        let provider = data.transition.provider.take();
        let token = data.transition.transition_completed.take();
        data.transition.has_recorded_adds = false;
        data.transition.has_recorded_removes = false;
        data.transition.has_recorded_resets = false;
        data.transition.has_recorded_layout_transitions = false;
        (provider, token)
    })
    .unwrap_or((None, None));
    if let (Some(provider), Some(token)) = (&provider, token) {
        ItemCollectionTransitionProvider::remove_transition_completed(provider, token);
    }
    provider
}
