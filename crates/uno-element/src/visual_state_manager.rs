//! `Microsoft.UI.Xaml.VisualStateManager`: GoToState over the template root's visual state
//! groups (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualStateManagerActuator.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualStateSetterHelper.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/StandardVisualStateManagerDataSource.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VisualStateManager_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualStateManager.cs
//! Implements: Microsoft.UI.Xaml.VisualStateManager
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/VisualStateManagerTests/Given_VisualStateGroup_FindTransition.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/VisualStateManagerTests/Given_GoToStateCoreOverride.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.UnitTests.cs
//!
//! `go_to_state(control, name, use_transitions)` follows `CVisualStateManager2::GoToStateOptimizedImpl`:
//! the groups come from the control's template root (its first visual child,
//! `GetFirstChildNoAddRef`), the state name compares as an exact, case-sensitive string
//! (`StandardVisualStateManagerDataSource.cpp:154`) and a missing state returns `false` with
//! nothing raised (a `VisualStateMissing` record in strict mode, D-06). Going to the state the
//! group is already in does nothing with transitions; without transitions it snaps the active
//! storyboards to their end and re-applies the state's setters. Otherwise the actuator's
//! `ChangeVisualState` runs: the new state's setters resolve (`Target = "Name.Property"`
//! through the template namescope, realizing a deferred element) and apply at animation precedence
//! (`SetAnimatedValue`, VisualStateSetterHelper.cpp:186,192), the state storyboard starts with
//! its first frame applied synchronously (`AttemptStartStoryboard`), `CurrentStateChanging` is
//! raised (`OnBeginTransitionToState`), the transition completes (`CurrentState` set,
//! `CurrentStateChanged` raised), and finally the previous storyboards stop and the previous
//! setters that the new state does not set are cleared.
//!
//! A `VisualTransition` (chosen by `visual_transition::find_transition`) with a non-zero duration
//! defers the destination: its storyboard and a generated one
//! (`dynamic_transition_storyboard_generator`) run first, and when every one of them raised
//! Completed the destination's setters apply, its storyboard starts and `CurrentStateChanged` is
//! raised (`FinishVisualTransition`). Those two skip to their end when animations are off. A state
//! change during a transition drops it without the Changed event. A `CustomVisualStateManager`
//! attached on the template root receives every `GoToState` through its class's `go_to_state_core`
//! slot; without one the template root's `go_to_element_state_core` slot
//! (`FrameworkElement.GoToElementStateCore`) runs, whose default is the standard flow above.
//!
//! A theme animation in the storyboard of a state plays only when the state is entered with
//! transitions, without a `VisualTransition` and with animations on; else it is at its end at
//! once. In the storyboard of a `VisualTransition` it plays.
//!
//! An essential storyboard (`Storyboard::is_essential`) counts as one with animations on. The
//! property is internal in WinUI, so the API model does not have it. Only ScrollViewer and
//! SemanticZoom set it, and SemanticZoom is not ported.
//!
//! State triggers (`CVisualStateManager2::InitializeStateTriggers` + `VariantMap`) are set up
//! when a control enters the live tree (after its built-in style) and when its template is
//! applied while live. Each group selects the first qualified state by precedence (a
//! `StateTrigger` before any `AdaptiveTrigger`, then the larger `MinWindowWidth`, then the larger
//! `MinWindowHeight`, ties in declaration order; a state with several triggers is selected when
//! any of them qualifies). A trigger change or a window-size change re-evaluates; a new selection
//! goes to that state through the same path as `GoToState` (no transitions on the initial
//! evaluation), and no qualified state resets the group to no state.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_anim::{
    ClockState, DynamicTimeline, Storyboard, register_completed_callback, unregister_completed_callback,
};
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};
use uno_meta::tables::{
    PROP_STORYBOARD_TARGETNAME, PROP_STORYBOARD_TARGETPROPERTY,
    PROP_VISUALSTATEMANAGER_CUSTOMVISUALSTATEMANAGER, PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS,
    TYPE_VISUALSTATEMANAGER,
};
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value, namescope};
use uno_styling::{Setter, SetterBaseCollection};

use uno_types::SizeF;

use crate::adaptive_trigger::{AdaptiveTrigger, Qualifier};
use crate::content_root;
use crate::control::Control;
use crate::framework_element::FrameworkElement;
use crate::dependency_object_collection::{DEPENDENCY_OBJECT_VTABLE, DependencyObjectCollection};
use crate::visual_state::VisualState;
use crate::dynamic_transition_storyboard_generator;
use crate::scrolling::scroll_bar::animations_enabled;
use crate::state_trigger::StateTrigger;
use crate::theme_animation_base::target_names;
use crate::visual_state_group::{
    PendingTransition, ResolvedSetter, VisualStateChangedEventArgs, VisualStateGroup, raise,
    set_current_state_property, with_data,
};
use crate::visual_transition::{VisualTransition, find_transition};

pub(crate) static VISUAL_STATE_MANAGER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VISUALSTATEMANAGER),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    go_to_state_core: Some(VisualStateManager::go_to_state_core_default),
    ..ClassVTable::EMPTY
};

/// Entry points for `Microsoft.UI.Xaml.VisualStateManager`.
pub struct VisualStateManager;

impl VisualStateManager {
    /// Finish parsing a UserControl. A later tree entry forces a fresh evaluation
    /// against the actual window (VisualStateManagerActuator.cpp:619-645).
    #[doc(hidden)]
    pub fn initialize_state_triggers_after_load(control: &Strong<DependencyObject>) {
        if content_root::most_recent_root_state().is_some() {
            initialize_state_triggers(control, false);
        }
    }

    /// The class vtable, for activation by name and for custom-VSM subclasses to chain to.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VISUAL_STATE_MANAGER_VTABLE
    }

    /// `new VisualStateManager()`.
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::with_type(TypeIndex(TYPE_VISUALSTATEMANAGER), &VISUAL_STATE_MANAGER_VTABLE)
    }

    /// `VisualStateManager.SetVisualStateGroups(element, groups)`: stores the groups (in order)
    /// on `element`, normally a template root.
    pub fn set_visual_state_groups(
        element: &DependencyObject,
        groups: &[Strong<DependencyObject>],
    ) -> Result<(), PropertyError> {
        let collection = DependencyObjectCollection::create();
        for group in groups {
            if !VisualStateGroup::is_visual_state_group(group) {
                return Err(PropertyError::TypeMismatch);
            }
            let _ = DependencyObjectCollection::append(&collection, Value::Object(group.clone()));
        }
        write_groups(element, Value::Object(collection))
    }

    /// `VisualStateManager.GetVisualStateGroups(element)`, in order.
    pub fn visual_state_groups(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        let Value::Object(collection) =
            element.get_value(PropertyIndex(PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS))
        else {
            return Vec::new();
        };
        let size = DependencyObjectCollection::size(&collection);
        (0..size)
            .filter_map(|i| match DependencyObjectCollection::get_at(&collection, i) {
                Ok(Value::Object(group)) if VisualStateGroup::is_visual_state_group(&group) => {
                    Some(group)
                }
                _ => None,
            })
            .collect()
    }

    /// `VisualStateManager.GoToState(control, stateName, useTransitions)`
    /// (`VisualStateManager::GoToStateImpl`): `true` when the state change happened (including
    /// when the group is already in the state). A `CustomVisualStateManager` on the template root
    /// gets every call through its `GoToStateCore`, found or not; otherwise the template root's
    /// `GoToElementStateCore` runs, whose default is the standard VSM.
    pub fn go_to_state(
        control: &Strong<DependencyObject>,
        state_name: &str,
        use_transitions: bool,
    ) -> bool {
        // `get_ImplementationRoot`: no applied template (or UserControl content), no state change.
        let Some(root) = crate::control::implementation_root(control) else {
            return false;
        };
        if let Some(vsm) = Self::custom_visual_state_manager(&root) {
            let (group, state) = find_state(&root, state_name).unzip();
            return Self::go_to_state_core(
                &vsm,
                control,
                &root,
                state_name,
                group.as_ref(),
                state.as_ref(),
                use_transitions,
            );
        }
        match root.class().find_go_to_element_state_core() {
            Some(core) => core(&root, control, state_name, use_transitions),
            None => Self::go_to_element_state_core_default(&root, control, state_name, use_transitions),
        }
    }

    /// `VisualStateManager.GoToStateCore` (protected virtual): dispatches to `vsm`'s class
    /// override, or the base behaviour.
    pub fn go_to_state_core(
        vsm: &Strong<DependencyObject>,
        control: &Strong<DependencyObject>,
        template_root: &Strong<DependencyObject>,
        state_name: &str,
        group: Option<&Strong<DependencyObject>>,
        state: Option<&Strong<DependencyObject>>,
        use_transitions: bool,
    ) -> bool {
        let core = vsm
            .class()
            .find_go_to_state_core()
            .unwrap_or(Self::go_to_state_core_default);
        core(vsm, control, template_root, state_name, group, state, use_transitions)
    }

    /// The base `VisualStateManager.GoToStateCore` (`GoToStateCoreImpl` -> `GoToStatePrivate`):
    /// the standard state change for `group`/`state` (or `state_name` when they are `None`). A
    /// custom VSM's override calls this for the default behaviour.
    pub fn go_to_state_core_default(
        _vsm: &Strong<DependencyObject>,
        control: &Strong<DependencyObject>,
        template_root: &Strong<DependencyObject>,
        state_name: &str,
        group: Option<&Strong<DependencyObject>>,
        state: Option<&Strong<DependencyObject>>,
        use_transitions: bool,
    ) -> bool {
        let target = group.cloned().zip(state.cloned());
        go_to_state_private(Some(control), template_root, state_name, target, use_transitions)
    }

    /// The base `FrameworkElement.GoToElementStateCore` (`GoToStateWithDefaultVSM`): the
    /// standard VSM on `template_root`'s groups for `control`. An element override calls this for
    /// the default behaviour.
    pub fn go_to_element_state_core_default(
        template_root: &Strong<DependencyObject>,
        control: &Strong<DependencyObject>,
        state_name: &str,
        use_transitions: bool,
    ) -> bool {
        go_to_state_private(Some(control), template_root, state_name, None, use_transitions)
    }

    /// `VisualStateManager.GetCustomVisualStateManager(element)`.
    pub fn custom_visual_state_manager(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match element.get_value(PropertyIndex(PROP_VISUALSTATEMANAGER_CUSTOMVISUALSTATEMANAGER)) {
            Value::Object(vsm) => Some(vsm),
            _ => None,
        }
    }

    /// `VisualStateManager.SetCustomVisualStateManager(element, vsm)`.
    pub fn set_custom_visual_state_manager(
        element: &DependencyObject,
        vsm: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        element.set_value(
            PropertyIndex(PROP_VISUALSTATEMANAGER_CUSTOMVISUALSTATEMANAGER),
            vsm.map_or(Value::Null, |vsm| Value::Object(vsm.clone())),
        )
    }
}

/// Writes the `VisualStateGroups` attached property (read-only in the model).
pub(crate) fn write_groups(element: &DependencyObject, groups: Value) -> Result<(), PropertyError> {
    let property = PropertyIndex(PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS);
    match element.set_value(property, groups.clone()) {
        Err(PropertyError::ReadOnly) => element.set_value_internal(property, groups),
        other => other,
    }
}

/// `StandardVisualStateManagerDataSource::TryGetVisualState`: the first state whose name equals
/// `name` (ordinal, case-sensitive), searching the groups in order.
pub(crate) fn find_state(
    root: &DependencyObject,
    name: &str,
) -> Option<(Strong<DependencyObject>, Strong<DependencyObject>)> {
    if name.is_empty() {
        return None;
    }
    VisualStateManager::visual_state_groups(root)
        .into_iter()
        .find_map(|group| {
            VisualStateGroup::states(&group)
                .into_iter()
                .find(|state| VisualState::name(state).as_deref() == Some(name))
                .map(|state| (group, state))
        })
}

/// `CVisualStateManager::GoToState` / `GoToStateOptimizedImpl` on `root`'s groups. `target`
/// supplies an already-resolved `(group, state)` (state triggers select states by object).
///
/// Every GoToState path (`go_to_state`, the `*_core_default` entry points, state triggers)
/// lands here. The state name comes from code, not XAML, so in strict mode the state change runs
/// under the position of the template the root came from (XAML-07): `VisualStateMissing` and the
/// `StoryboardTargetUnresolved` a beginning storyboard records report that `file:line:column`.
pub(crate) fn go_to_state_private(
    control: Option<&Strong<DependencyObject>>,
    root: &Strong<DependencyObject>,
    state_name: &str,
    target: Option<(Strong<DependencyObject>, Strong<DependencyObject>)>,
    use_transitions: bool,
) -> bool {
    let origin = if uno_props::diagnostics::strict() {
        control
            .cloned()
            .or_else(|| namescope::templated_parent(root))
            .and_then(|control| Control::template(&control))
            .and_then(|template| crate::framework_template::FrameworkTemplate::origin(&template))
    } else {
        None
    };
    match origin {
        Some(origin) => uno_props::diagnostics::with_position(Some(origin), || {
            go_to_state_at(control, root, state_name, target, use_transitions)
        }),
        None => go_to_state_at(control, root, state_name, target, use_transitions),
    }
}

fn go_to_state_at(
    control: Option<&Strong<DependencyObject>>,
    root: &Strong<DependencyObject>,
    state_name: &str,
    target: Option<(Strong<DependencyObject>, Strong<DependencyObject>)>,
    use_transitions: bool,
) -> bool {
    let Some((group, state)) = target.or_else(|| find_state(root, state_name)) else {
        record(
            DiagnosticKind::VisualStateMissing,
            control.map_or(&**root, |control| &**control),
            None,
            state_name,
            "GoToState found no visual state with this name",
        );
        return false;
    };
    let current = with_data(&group, |data| data.current.clone()).flatten();
    if current.as_ref().is_some_and(|current| current.ptr_eq(&state)) {
        // Subtle (CVisualStateManager2.cpp:108-120): without transitions the storyboards snap
        // to their end even mid-transition, and the setters are re-applied.
        if !use_transitions {
            snap_to_end(&group);
            reevaluate_setters(root, &group, &state);
        }
        return true;
    }
    change_visual_state(control, root, &group, &state, use_transitions);
    true
}

/// `VisualStateManagerActuator::ChangeVisualState`.
fn change_visual_state(
    control: Option<&Strong<DependencyObject>>,
    root: &Strong<DependencyObject>,
    group: &Strong<DependencyObject>,
    state: &Strong<DependencyObject>,
    use_transitions: bool,
) {
    let destination_setters = resolve_setters(root, state);
    let destination_storyboard = VisualState::storyboard(state);

    // A transition still in flight never reaches its state: its completion data is dropped
    // (`ProcessCompletedDataIfExists`), so no CurrentStateChanged is raised for it.
    cancel_pending(group);
    let from = with_data(group, |data| data.current.clone()).flatten();
    let transition = if use_transitions {
        find_transition(group, from.as_deref(), state)
    } else {
        None
    };
    let (previous_storyboards, previous_setters) = with_data(group, |data| {
        data.applied_transition = transition.clone();
        data.current = Some(state.clone());
        (
            std::mem::take(&mut data.active_storyboards),
            std::mem::take(&mut data.active_setters),
        )
    })
    .unwrap_or_default();
    let previously_active: Vec<_> = previous_storyboards
        .iter()
        .filter(|storyboard| Storyboard::get_current_state(storyboard) != ClockState::Stopped)
        .cloned()
        .collect();
    let old_reached = VisualStateGroup::current_state(group);
    let change = VisualStateChangedEventArgs {
        old_state: old_reached,
        new_state: Some(state.clone()),
        control: control.cloned(),
    };

    let transition_storyboard = transition.as_ref().and_then(|t| VisualTransition::storyboard(t));
    // Before the generator looks up which properties the storyboards animate: WinUI has added them
    // to the tree by then (VisualStateManagerActuator.cpp:88-122). A target that does not resolve
    // here gets a generated animation too, and that one runs over the authored one.
    for storyboard in transition_storyboard.iter().chain(&destination_storyboard) {
        set_storyboard_scope(storyboard, root);
    }
    // `CalculateAndMarkDynamicTimelineSteadyState`: the theme animations of the state play only
    // when nothing else moves the control there. With a transition, that one plays them.
    let animations = animations_enabled();
    if let Some(storyboard) = &destination_storyboard {
        let plays = use_transitions
            && transition.is_none()
            && (animations || Storyboard::is_essential(storyboard));
        prepare_theme_animations(storyboard, root, !plays);
    }
    if let Some(storyboard) = &transition_storyboard {
        prepare_theme_animations(storyboard, root, false);
    }
    // A storyboard of theme animations has its length only now.
    let zero_duration = transition
        .as_ref()
        .is_none_or(|t| VisualTransition::is_zero_duration(t));
    // Non-zero transition: generate the storyboard that moves every other property, and hold
    // the destination's setters and storyboard until the transition completes.
    let dynamic = (!zero_duration).then(|| {
        dynamic_transition_storyboard_generator::generate(
            transition.as_ref().expect("non-zero transition"),
            &previously_active,
            destination_storyboard.as_ref(),
            &previous_setters,
            &destination_setters,
        )
    });
    let token = next_token();
    if !zero_duration {
        let mut subscriptions = Vec::new();
        for storyboard in dynamic.iter().chain(transition_storyboard.iter()) {
            let ctx = std::ptr::without_provenance_mut::<c_void>(token as usize);
            let handler = register_completed_callback(storyboard, on_transition_completed, ctx, None);
            subscriptions.push((storyboard.clone(), handler));
        }
        PENDING_LINKS.with(|links| links.borrow_mut().push((token, group.downgrade())));
        with_data(group, |data| {
            data.pending = Some(PendingTransition {
                token,
                state: state.clone(),
                setters: destination_setters.clone(),
                storyboard: destination_storyboard.clone(),
                remaining: subscriptions.len() as u32,
                subscriptions,
                root: root.downgrade(),
                change: change.clone(),
            });
        });
    }

    let mut failed = Vec::new();
    if let Some(storyboard) = &transition_storyboard
        && !start_transition_storyboard(storyboard, root, animations)
    {
        failed.push(storyboard);
    }
    if zero_duration {
        apply_setters(root, &destination_setters);
        if let Some(storyboard) = &destination_storyboard {
            start_storyboard(storyboard, root);
        }
    }
    if let Some(storyboard) = &dynamic
        && !start_transition_storyboard(storyboard, root, animations)
    {
        failed.push(storyboard);
    }

    let mut active: Vec<_> = transition_storyboard.iter().cloned().collect();
    if zero_duration {
        active.extend(destination_storyboard.iter().cloned());
    }
    active.extend(dynamic.iter().cloned());
    with_data(group, |data| {
        if zero_duration {
            data.active_setters = destination_setters.clone();
        }
        data.active_storyboards = active.clone();
    });

    // `BeginTransitionToState`, then (zero duration) `CompleteTransitionToState`.
    raise(group, false, change.clone());
    if zero_duration {
        set_current_state_property(group, Some(state));
        raise(group, true, change);
    }

    // Stop the previous storyboards (after the new ones started: smooth handoff), then clear
    // the previous setters the new state does not own.
    stop_storyboards(&previous_storyboards, &active);
    clear_setters(&previous_setters, &destination_setters);

    // A storyboard that cannot begin never completes, and the state would wait for it. WinUI does not
    // enter the state at all (`tracking/deviations/14-failed-transition-begin.md`).
    for storyboard in failed {
        storyboard_completed(token, Some(storyboard));
    }
}

fn stop_storyboards(storyboards: &[Strong<DependencyObject>], kept: &[Strong<DependencyObject>]) {
    for storyboard in storyboards {
        if !kept.iter().any(|kept| kept.ptr_eq(storyboard)) {
            let _ = Storyboard::stop(storyboard);
        }
    }
}

thread_local! {
    /// Live transition completion links: token -> group (weak), like the theme animations'
    /// completion links (the handler context is a token, never an owned pointer).
    static PENDING_LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
}

fn next_token() -> u64 {
    NEXT_TOKEN.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    })
}

/// Drops a pending transition's completion data and Completed subscriptions.
fn cancel_pending(group: &DependencyObject) {
    let Some(pending) = with_data(group, |data| data.pending.take()).flatten() else {
        return;
    };
    release_pending(&pending);
}

fn release_pending(pending: &PendingTransition) {
    PENDING_LINKS.with(|links| links.borrow_mut().retain(|(token, _)| *token != pending.token));
    for (storyboard, handler) in &pending.subscriptions {
        unregister_completed_callback(storyboard, *handler);
    }
}

/// `CVisualStateManager2::OnStoryboardCompleted` -> `FinishVisualTransition`: once every
/// transition storyboard completed, the destination's setters apply, its storyboard starts, the
/// transition storyboards stop and `CurrentStateChanged` is raised.
extern "C" fn on_transition_completed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
    storyboard_completed(ctx as usize as u64, None);
}

/// Counts one storyboard of the transition `token`, which is over already when a handler went on to
/// another state. `failed` did not begin: a later run of it says nothing about this transition.
fn storyboard_completed(token: u64, failed: Option<&Strong<DependencyObject>>) {
    let group = PENDING_LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(key, _)| *key == token)
            .and_then(|(_, group)| group.upgrade())
    });
    let Some(group) = group else {
        return;
    };
    if let Some(failed) = failed {
        let handler = with_data(&group, |data| {
            let pending = data.pending.as_ref().filter(|pending| pending.token == token)?;
            let mut subscriptions = pending.subscriptions.iter();
            subscriptions.find(|(storyboard, _)| storyboard.ptr_eq(failed)).map(|(_, handler)| *handler)
        });
        if let Some(handler) = handler.flatten() {
            unregister_completed_callback(failed, handler);
        }
    }
    let finished = with_data(&group, |data| {
        let pending = data.pending.as_mut().filter(|pending| pending.token == token)?;
        pending.remaining = pending.remaining.saturating_sub(1);
        if pending.remaining == 0 {
            data.pending.take()
        } else {
            None
        }
    })
    .flatten();
    if let Some(pending) = finished {
        finish_transition(&group, pending);
    }
}

fn finish_transition(group: &Strong<DependencyObject>, pending: PendingTransition) {
    release_pending(&pending);
    let root = pending.root.upgrade();
    if let Some(root) = &root {
        apply_setters(root, &pending.setters);
    }
    if let (Some(storyboard), Some(root)) = (&pending.storyboard, root) {
        start_storyboard(storyboard, &root);
    }
    let active: Vec<_> = pending.storyboard.iter().cloned().collect();
    let previous = with_data(group, |data| {
        data.active_setters = pending.setters.clone();
        std::mem::replace(&mut data.active_storyboards, active.clone())
    })
    .unwrap_or_default();
    stop_storyboards(&previous, &active);
    set_current_state_property(group, Some(&pending.state));
    raise(group, true, pending.change);
}

/// `VisualStateManagerActuator::SnapToEnd(groupIndex, false)`: completes every active
/// storyboard (an infinite one stops).
fn snap_to_end(group: &DependencyObject) {
    let storyboards = with_data(group, |data| data.active_storyboards.clone()).unwrap_or_default();
    for storyboard in storyboards {
        let _ = Storyboard::complete(&storyboard, true);
    }
}

/// `ReevaluateAppliedPropertySetters`: resolves and re-applies the state's setters. A property
/// a running animation owns keeps the animation (it has precedence over a setter on the same
/// property, Uno `When_GoToState_Current_State_Without_Transitions_Animation_Keeps_Precedence_Over_Setter`).
fn reevaluate_setters(
    root: &Strong<DependencyObject>,
    group: &DependencyObject,
    state: &DependencyObject,
) {
    let setters = resolve_setters(root, state);
    let scope = template_resource_scope(root);
    for setter in &setters {
        if let Some(target) = setter.target.upgrade()
            && !uno_anim::has_animation_on_property(&target, setter.property)
        {
            apply_setter(root, &target, setter, scope.as_ref());
        }
    }
    with_data(group, |data| data.active_setters = setters);
}

/// The theme walk through `root`'s visual state groups (`CVisualStateGroupCollection`,
/// `CVisualStateGroup` and `CVisualState::NotifyThemeChangedCore`, VisualState.cpp:90-100): the
/// states' and transitions' storyboards live in class data here, out of reach of the property
/// walk, so they are notified explicitly; each storyboard then forwards to its animations and
/// key frames. The generated storyboard of a transition is in the collection of the active
/// storyboards in WinUI (`AddActiveStoryboardImpl`, VisualStateManagerDataSource.cpp:366), so the
/// walk reaches it too. Called from the FrameworkElement pre-order theme listener.
pub(crate) fn notify_groups_theme_changed(root: &DependencyObject, theme: uno_props::Theme) {
    for group in VisualStateManager::visual_state_groups(root) {
        let (states, transitions, active) = with_data(&group, |data| {
            (data.states.clone(), data.transitions.clone(), data.active_storyboards.clone())
        })
        .unwrap_or_default();
        let mut storyboards: Vec<_> = states
            .iter()
            .filter_map(|state| VisualState::storyboard(state))
            .chain(transitions.iter().filter_map(|transition| VisualTransition::storyboard(transition)))
            .collect();
        for storyboard in active {
            if !storyboards.iter().any(|other| other.ptr_eq(&storyboard)) {
                storyboards.push(storyboard);
            }
        }
        for storyboard in storyboards {
            uno_props::theming::notify_theme_changed_force_refresh(&storyboard, theme);
        }
    }
}

/// `CVisualStateManager2::OnVisualStateGroupCollectionNotifyThemeChanged`
/// (CVisualStateManager2.cpp:433-446) -> `VisualStateManagerActuator::RefreshAllAppliedPropertySetters`
/// (VisualStateManagerActuator.cpp:366-387): after a theme walk re-resolved the template parts'
/// `ThemeResource` base values (a base write after the animated value takes precedence until
/// the animation writes again, ModifiedValue.cpp:255-282), every group whose state is applied
/// (a current state, no transition in flight) re-applies that state's setters. Called from the
/// FrameworkElement post-walk theme listener of the element holding the groups.
pub(crate) fn refresh_all_applied_property_setters(root: &DependencyObject) {
    let groups = VisualStateManager::visual_state_groups(root);
    if groups.is_empty() {
        return;
    }
    let Some(root) = Weak::from_ref(root).upgrade() else {
        return;
    };
    for group in groups {
        let applied = with_data(&group, |data| {
            data.pending.is_none().then(|| data.current.clone()).flatten()
        })
        .flatten();
        if let Some(state) = applied {
            reevaluate_setters(&root, &group, &state);
        }
    }
}

/// The template definition scope a template root's members resolve resources against: the
/// templated parent control's `Template` resource scope, when it has one.
fn template_resource_scope(root: &DependencyObject) -> Option<uno_styling::ResourceScope> {
    let control = namescope::templated_parent(root)?;
    let template = Control::template(&control)?;
    Some(crate::framework_template::FrameworkTemplate::resource_scope(&template))
}

/// One state setter at animation precedence. A `{ThemeResource}` setter attaches a live theme
/// binding so it re-resolves while the state is active, in the theme of `root`, the element
/// holding the groups; a plain setter clears any such binding on the property first and writes
/// the value.
fn apply_setter(
    root: &DependencyObject,
    target: &DependencyObject,
    setter: &ResolvedSetter,
    scope: Option<&uno_styling::ResourceScope>,
) {
    uno_anim::release_animation_on_property(target, setter.property);
    if let Some(key) = &setter.theme_key {
        uno_styling::set_theme_resource_animated(target, root, setter.property, key.clone(), scope);
    } else {
        uno_styling::clear_theme_resource_animated(target, setter.property);
        let _ = target.set_animated_value(setter.property, setter.value.clone());
    }
}

/// `VisualStateSetterHelper::ResolveSetterTarget` for every setter of `state`. A setter's
/// `Target` is either `"Name.Property"` (the name resolves from `root` through the template
/// namescope, realizing a deferred element, the property by name on the target's type) or a
/// target object with
/// `Setter.Property`. An unresolved target is skipped and recorded in strict mode.
pub(crate) fn resolve_setters(
    root: &Strong<DependencyObject>,
    state: &DependencyObject,
) -> Vec<ResolvedSetter> {
    let Some(setters) = VisualState::setters(state) else {
        return Vec::new();
    };
    let mut resolved = Vec::new();
    for setter in SetterBaseCollection::items(&setters) {
        if !Setter::is_setter(&setter) {
            continue;
        }
        let target = match Setter::target(&setter) {
            Some(Value::Str(path)) => resolve_target_path(root, &path).ok_or(path.to_string()),
            Some(Value::Object(object)) => match Setter::property(&setter) {
                Some(property) => Ok((object, property)),
                None => continue,
            },
            _ => continue,
        };
        match target {
            Ok((object, property)) => {
                let value = setter_value_for(property, setter_binding_value(root, &setter));
                let theme_key = uno_styling::theme_resource_key(&value);
                resolved.push(ResolvedSetter {
                    target: object.downgrade(),
                    property,
                    value,
                    theme_key,
                })
            }
            Err(path) => record(
                DiagnosticKind::VisualStateMissing,
                state,
                None,
                &path,
                "a VisualState setter Target did not resolve in the template namescope",
            ),
        }
    }
    resolved
}

/// `Setter.Value` as the setter applies it. WinUI backs `Setter.Value` with a dependency
/// property, so a `{Binding}` value (`Value="{Binding RelativeSource={RelativeSource
/// TemplatedParent}, Path=TemplateSettings.CompactPaneGridLength}"` in the Fluent SplitView
/// `ClosedCompactLeft` state) is a binding on the setter itself and the state applies its
/// evaluated value (Uno `Setter.ApplyValue` -> `RefreshBindingPath`). The binding attaches once
/// to the setter's `Value` property, with the template's control as the setter's templated
/// parent, and is re-read each time the state applies.
fn setter_binding_value(root: &Strong<DependencyObject>, setter: &Strong<DependencyObject>) -> Value {
    let value = Setter::value(setter);
    let Value::Object(binding) = &value else { return value };
    if binding.type_index() != TypeIndex(uno_meta::tables::TYPE_BINDING) {
        return value;
    }
    let property = PropertyIndex(uno_meta::tables::PROP_SETTER_VALUE);
    if !setter.has_expression(property) {
        if namescope::templated_parent(setter).is_none()
            && let Some(owner) = namescope::templated_parent(root)
        {
            namescope::set_templated_parent(setter, &owner);
        }
        uno_binding::binding_expression::set_binding(setter, property, binding);
    }
    setter.get_value(property)
}

/// A `Setter.Target` setter's XAML text converts against the resolved target property
/// (`CSetter::ResolveValueUsingProperty`): `Value="True"` on `IsHitTestVisible` is a bool.
/// Text that does not convert, or a string property, keeps the text.
fn setter_value_for(property: PropertyIndex, value: Value) -> Value {
    let Value::Str(_) = &value else { return value };
    let Some(info) = uno_meta::metadata_api::property_info(property) else { return value };
    if info.value_kind() == uno_meta::tables::VALUE_KIND_STRING {
        return value;
    }
    uno_binding::default_value_converter::convert(&value, info.value_kind(), info.value_type()).unwrap_or(value)
}

/// `TargetPropertyPath`: `"Name.Property"`, or `"Name.Owner.Property"` for an attached property
/// written with its owner qualifier (`ContentRoot.Grid.Column` in the Fluent SplitView template).
fn resolve_target_path(
    root: &Strong<DependencyObject>,
    path: &str,
) -> Option<(Strong<DependencyObject>, PropertyIndex)> {
    let (name, property) = path.split_once('.')?;
    let target = FrameworkElement::find_name(root, name)?;
    // Preserve the declaring owner even for a single attached property. For example,
    // SecondaryButton.(Grid.Column) is set on a Button but declared by Grid.
    // CTargetPropertyPath::ResolveTargetPropertyForVisualStateSetter calls ParsePropertyPath
    // for both single steps and chains (TargetPropertyPath.cpp:419-452).
    if property.starts_with('(') || property.contains(").") {
        return uno_anim::resolve_property_path(&target, property);
    }
    let property_name = property
        .rsplit('.')
        .next()
        .unwrap_or(property)
        .trim_start_matches('(')
        .trim_end_matches(')');
    let property = property_by_name(target.type_index(), property_name)?;
    Some((target, property))
}

/// `PerformAnimatedValueOperation(Set)`: the animation on the property gives it up, then the
/// setter's value goes in at animation precedence.
pub(crate) fn apply_setters(root: &DependencyObject, setters: &[ResolvedSetter]) {
    let scope = template_resource_scope(root);
    for setter in setters {
        if let Some(target) = setter.target.upgrade() {
            apply_setter(root, &target, setter, scope.as_ref());
        }
    }
}

/// `SelectExistingPropertySettersToRemove` + `StopAndRemovePropertySetters`: clears the previous
/// setters, except those the new state sets again or a running animation now owns.
pub(crate) fn clear_setters(previous: &[ResolvedSetter], kept: &[ResolvedSetter]) {
    for setter in previous {
        if kept.iter().any(|kept| kept.same_slot(setter)) {
            continue;
        }
        if let Some(target) = setter.target.upgrade() {
            // A theme-resource setter's binding is removed even while an animation owns the
            // property, so a later theme flip cannot overwrite that animation.
            if setter.theme_key.is_some() {
                uno_styling::clear_theme_resource_animated(&target, setter.property);
            }
            if !uno_anim::has_animation_on_property(&target, setter.property) {
                let _ = target.clear_animated_value(setter.property);
            }
        }
    }
}

/// Lets the timelines of `storyboard` resolve `TargetName` through the template namescope of
/// `root`'s templated parent.
fn set_storyboard_scope(storyboard: &Strong<DependencyObject>, root: &DependencyObject) {
    if let Some(owner) = namescope::templated_parent(root) {
        let mut stack = vec![storyboard.clone()];
        while let Some(timeline) = stack.pop() {
            if namescope::templated_parent(&timeline).is_none() {
                namescope::set_templated_parent(&timeline, &owner);
            }
            stack.extend(Storyboard::children(&timeline));
        }
    }
}

/// `AttemptStartStoryboard`: the storyboard begins with its first frame applied. Returns whether it
/// did begin.
pub(crate) fn start_storyboard(storyboard: &Strong<DependencyObject>, root: &Strong<DependencyObject>) -> bool {
    set_storyboard_scope(storyboard, root);
    // A deferred (`x:Load` / `x:DeferLoadStrategy="Lazy"`) target is realized while the
    // timelines resolve, so the animation runs on the real element. WinUI's storyboard ignores
    // a timeline whose target element or property still does not resolve in the template
    // namescope instead of failing the whole storyboard; drop those timelines before starting.
    prune_unresolved_timelines(storyboard, root);
    Storyboard::begin_with_first_frame(storyboard).is_ok()
}

/// `AttemptStartStoryboard` for the storyboard of a transition or a generated one: without
/// animations it goes on to its end (VisualStateManagerActuator.cpp:606-613), if it has one and
/// is not essential.
fn start_transition_storyboard(
    storyboard: &Strong<DependencyObject>,
    root: &Strong<DependencyObject>,
    animations: bool,
) -> bool {
    let begins = start_storyboard(storyboard, root);
    if begins && !animations && !Storyboard::is_essential(storyboard) {
        let _ = Storyboard::complete(storyboard, false);
    }
    begins
}

/// Makes the children of every theme animation in `storyboard`
/// (`TryGenerateDynamicChildrenStoryboardsForChildren`). One that names an unknown part goes, as
/// in [`prune_unresolved_timelines`], and a deferred part is realized: both before the transition
/// is generated, which looks at the children.
fn prepare_theme_animations(
    storyboard: &Strong<DependencyObject>,
    root: &Strong<DependencyObject>,
    end_state_only: bool,
) {
    for child in Storyboard::children(storyboard) {
        if !DynamicTimeline::is_dynamic_timeline(&child) {
            prepare_theme_animations(&child, root, end_state_only);
            continue;
        }
        let names = target_names(&child);
        let unknown = names.iter().find(|name| FrameworkElement::find_name(root, name).is_none());
        if let Some(name) = unknown {
            remove_unresolved(storyboard, &child, name);
        } else {
            // The begin reports what else can fail.
            let _ = DynamicTimeline::prepare(&child, end_state_only);
        }
    }
}

/// Drops `timeline`, whose target `name` is not there.
fn remove_unresolved(
    parent: &Strong<DependencyObject>,
    timeline: &Strong<DependencyObject>,
    name: &str,
) {
    record(
        DiagnosticKind::StoryboardTargetUnresolved,
        timeline,
        None,
        name,
        "Storyboard.TargetName did not resolve in the namescope",
    );
    let _ = Storyboard::remove_child(parent, timeline);
}

/// Realizes every deferred element a timeline of `storyboard` names (`FrameworkElement::find_name`
/// materializes an `ElementStub`, as WinUI realizes a `CDeferredElement` on name lookup), then
/// removes every timeline whose `Storyboard.TargetName`/`TargetProperty` cannot resolve on the
/// template namescope, recording the same strict-mode diagnostic the animation begin would have.
fn prune_unresolved_timelines(storyboard: &Strong<DependencyObject>, root: &Strong<DependencyObject>) {
    let mut stack = vec![storyboard.clone()];
    while let Some(parent) = stack.pop() {
        for child in Storyboard::children(&parent) {
            if let Some((name, path)) = storyboard_target_parts(&child) {
                match FrameworkElement::find_name(root, &name) {
                    None => {
                        remove_unresolved(&parent, &child, &name);
                        continue;
                    }
                    Some(target) => {
                        // The animation's own resolver (`ParsePropertyPath`), so an attached
                        // `(Grid.Row)` step resolves on its owner type, as it does at begin.
                        if uno_anim::resolve_property_path(&target, &path).is_none() {
                            record(
                                DiagnosticKind::StoryboardTargetUnresolved,
                                &child,
                                None,
                                &path,
                                "Storyboard.TargetProperty did not resolve on the target",
                            );
                            let _ = Storyboard::remove_child(&parent, &child);
                            continue;
                        }
                    }
                }
            }
            stack.push(child);
        }
    }
}

/// The timeline's `(TargetName, TargetProperty)` when it names a target through the template
/// namescope (`None` for a timeline that uses an object target or inherits nothing).
fn storyboard_target_parts(timeline: &DependencyObject) -> Option<(String, String)> {
    let name = match timeline.get_value(PropertyIndex(PROP_STORYBOARD_TARGETNAME)) {
        Value::Str(name) if !name.is_empty() => name.to_string(),
        _ => return None,
    };
    let property = match timeline.get_value(PropertyIndex(PROP_STORYBOARD_TARGETPROPERTY)) {
        Value::Str(property) if !property.is_empty() => property.to_string(),
        _ => return None,
    };
    Some((name, property))
}

// ---- State triggers -------------------------------------------------------------------------

thread_local! {
    /// Controls whose template-root groups carry state triggers (WinUI keeps the variant maps on
    /// the group collection and registers them with the visual tree's qualifier context).
    static TRIGGER_HOSTS: RefCell<Vec<Weak<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

/// The template root whose groups carry the triggers: a control's implementation root (its
/// template child or a UserControl's content), or the DataTemplate root a ContentPresenter
/// realised (`CFrameworkElement::ApplyTemplate`).
fn trigger_root(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
    crate::control::implementation_root(host)
        .or_else(|| crate::content_presenter::realised_template_root(host))
}

fn has_triggers(groups: &[Strong<DependencyObject>]) -> bool {
    groups.iter().any(|group| {
        VisualStateGroup::states(group)
            .iter()
            .any(|state| !VisualState::state_triggers(state).is_empty())
    })
}

/// `CVisualStateManager2::InitializeStateTriggers(control, forceUpdate)`: builds the trigger
/// selection of every group of `control`'s template root and performs the initial evaluation
/// (no transitions). Without `force`, a control whose triggers are initialized is left alone.
pub(crate) fn initialize_state_triggers(control: &Strong<DependencyObject>, force: bool) {
    let Some(root) = trigger_root(control) else {
        return;
    };
    let groups = VisualStateManager::visual_state_groups(&root);
    if !has_triggers(&groups) {
        return;
    }
    let initialized = groups
        .iter()
        .any(|group| with_data(group, |data| data.trigger_selection.is_some()).unwrap_or(false));
    if initialized && !force {
        return;
    }
    for group in &groups {
        with_data(group, |data| data.trigger_selection = None);
    }
    TRIGGER_HOSTS.with(|hosts| {
        let mut hosts = hosts.borrow_mut();
        hosts.retain(|host| host.upgrade().is_some());
        if !hosts
            .iter()
            .any(|host| host.upgrade().is_some_and(|host| host.ptr_eq(control)))
        {
            hosts.push(control.downgrade());
        }
    });
    evaluate_state_triggers(control, &root);
}

/// `VariantMap::OnQualifierContextChanged` / a trigger's owning variant maps: re-evaluates every
/// trigger host. Same-state selections are no-ops, so re-evaluation is idempotent (T-04-31).
fn reevaluate_all_hosts() {
    let hosts: Vec<_> = TRIGGER_HOSTS.with(|hosts| {
        let mut hosts = hosts.borrow_mut();
        hosts.retain(|host| host.upgrade().is_some());
        hosts.iter().filter_map(Weak::upgrade).collect()
    });
    for control in hosts {
        if let Some(root) = trigger_root(&control) {
            evaluate_state_triggers(&control, &root);
        }
    }
}

/// A `StateTrigger.IsActive` or `AdaptiveTrigger.MinWindow*` change.
pub(crate) fn on_trigger_changed() {
    reevaluate_all_hosts();
}

/// The content root's window size changed (the qualifier context's width/height).
pub(crate) fn on_window_size_changed() {
    reevaluate_all_hosts();
}

/// A trigger's qualifier against `window` (`QualifierFactory`): a `StateTrigger` is an
/// extensible qualifier, an `AdaptiveTrigger` a width/height qualifier.
fn qualifier_of(trigger: &DependencyObject, window: SizeF) -> Option<Qualifier> {
    if StateTrigger::is_state_trigger(trigger) {
        Some(Qualifier {
            extensible: 1,
            width: -1,
            height: -1,
            qualified: StateTrigger::is_active(trigger),
        })
    } else if AdaptiveTrigger::is_adaptive_trigger(trigger) {
        Some(AdaptiveTrigger::qualifier(trigger, window))
    } else {
        None
    }
}

/// `VariantMap::Evaluate` for every group of `root`: items sort by precedence (extensible, then
/// width, then height, highest first; declaration order breaks ties) and the first qualified
/// item's state is selected. A changed selection goes through the custom VSM when there is one,
/// else to the state (transitions after the initial evaluation), or resets the group to the
/// null state when nothing qualifies (`AssignStateTriggerChangedCallback`).
fn evaluate_state_triggers(control: &Strong<DependencyObject>, root: &Strong<DependencyObject>) {
    let window = content_root::window_size_for(control);
    for group in VisualStateManager::visual_state_groups(root) {
        let mut items: Vec<(Strong<DependencyObject>, Qualifier)> = Vec::new();
        for state in VisualStateGroup::states(&group) {
            for trigger in VisualState::state_triggers(&state) {
                if let Some(qualifier) = qualifier_of(&trigger, window) {
                    items.push((state.clone(), qualifier));
                }
            }
        }
        if items.is_empty() {
            continue;
        }
        items.sort_by_key(|(_, q)| {
            (
                std::cmp::Reverse(q.extensible),
                std::cmp::Reverse(q.width),
                std::cmp::Reverse(q.height),
            )
        });
        let selected = items
            .iter()
            .find(|(_, qualifier)| qualifier.qualified)
            .map(|(state, _)| state.clone());
        let previous = with_data(&group, |data| {
            data.trigger_selection.replace(selected.clone())
        })
        .flatten();
        let initial = previous.is_none();
        let changed = match (&selected, previous.flatten()) {
            (Some(selected), Some(previous)) => !selected.ptr_eq(&previous),
            (None, None) => false,
            _ => true,
        };
        if changed {
            apply_trigger_selection(control, root, &group, selected, !initial);
        }
    }
}

fn apply_trigger_selection(
    control: &Strong<DependencyObject>,
    root: &Strong<DependencyObject>,
    group: &Strong<DependencyObject>,
    selected: Option<Strong<DependencyObject>>,
    use_transitions: bool,
) {
    let name = selected.as_deref().and_then(VisualState::name).unwrap_or_default();
    if let Some(vsm) = VisualStateManager::custom_visual_state_manager(root) {
        VisualStateManager::go_to_state_core(
            &vsm,
            control,
            root,
            &name,
            Some(group),
            selected.as_ref(),
            use_transitions,
        );
        return;
    }
    match selected {
        Some(state) => {
            go_to_state_private(Some(control), root, &name, Some((group.clone(), state)), use_transitions);
        }
        None => reset_to_null_state(group),
    }
}

/// `CVisualStateManager2::ResetVisualStateGroupToNullState`: stops the group's storyboards,
/// removes its setters and leaves it in no state (no events).
fn reset_to_null_state(group: &DependencyObject) {
    cancel_pending(group);
    let (storyboards, setters) = with_data(group, |data| {
        data.current = None;
        (
            std::mem::take(&mut data.active_storyboards),
            std::mem::take(&mut data.active_setters),
        )
    })
    .unwrap_or_default();
    stop_storyboards(&storyboards, &[]);
    clear_setters(&setters, &[]);
    set_current_state_property(group, None);
}
