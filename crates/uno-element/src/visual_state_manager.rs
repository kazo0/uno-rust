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
//!
//! `go_to_state(control, name, use_transitions)` follows `CVisualStateManager2::GoToStateOptimizedImpl`:
//! the groups come from the control's template root (its first visual child,
//! `GetFirstChildNoAddRef`), the state name compares as an exact, case-sensitive string
//! (`StandardVisualStateManagerDataSource.cpp:154`) and a missing state returns `false` with
//! nothing raised (a `VisualStateMissing` record in strict mode, D-06). Going to the state the
//! group is already in does nothing with transitions; without transitions it snaps the active
//! storyboards to their end and re-applies the state's setters. Otherwise the actuator's
//! `ChangeVisualState` runs: the new state's setters resolve (`Target = "Name.Property"`
//! through the template namescope) and apply at animation precedence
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
//! raised (`FinishVisualTransition`). A state change during a transition drops it without the
//! Changed event. A `CustomVisualStateManager` attached on the template root receives every
//! `GoToState` through its class's `go_to_state_core` slot; without one the template root's
//! `go_to_element_state_core` slot (`FrameworkElement.GoToElementStateCore`) runs, whose default
//! is the standard flow above.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_anim::{ClockState, Storyboard, register_completed_callback, unregister_completed_callback};
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};
use uno_meta::tables::{
    PROP_VISUALSTATEMANAGER_CUSTOMVISUALSTATEMANAGER, PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS,
    TYPE_VISUALSTATEMANAGER,
};
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value, namescope};
use uno_styling::{Setter, SetterBaseCollection};

use crate::control::Control;
use crate::dependency_object_collection::{DEPENDENCY_OBJECT_VTABLE, DependencyObjectCollection};
use crate::visual_state::VisualState;
use crate::dynamic_transition_storyboard_generator;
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
        // `get_ImplementationRoot`: no applied template, no state change.
        let Some(root) = Control::template_root(control) else {
            return false;
        };
        if let Some(vsm) = Self::custom_visual_state_manager(&root) {
            let (group, state) = find_state(&root, state_name).unzip();
            let core = vsm
                .class()
                .find_go_to_state_core()
                .unwrap_or(Self::go_to_state_core_default);
            return core(&vsm, control, &root, state_name, group.as_ref(), state.as_ref(), use_transitions);
        }
        match root.class().find_go_to_element_state_core() {
            Some(core) => core(&root, control, state_name, use_transitions),
            None => Self::go_to_element_state_core_default(&root, control, state_name, use_transitions),
        }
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
fn find_state(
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
pub(crate) fn go_to_state_private(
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
    if !zero_duration {
        let token = next_token();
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

    if let Some(storyboard) = &transition_storyboard {
        start_storyboard(storyboard, root);
    }
    if zero_duration {
        apply_setters(&destination_setters);
        if let Some(storyboard) = &destination_storyboard {
            start_storyboard(storyboard, root);
        }
    }
    if let Some(storyboard) = &dynamic {
        start_storyboard(storyboard, root);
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
    let token = ctx as usize as u64;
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
    apply_setters(&pending.setters);
    if let (Some(storyboard), Some(root)) = (&pending.storyboard, pending.root.upgrade()) {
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
    for setter in &setters {
        if let Some(target) = setter.target.upgrade()
            && !uno_anim::has_animation_on_property(&target, setter.property)
        {
            let _ = target.set_animated_value(setter.property, setter.value.clone());
        }
    }
    with_data(group, |data| data.active_setters = setters);
}

/// `VisualStateSetterHelper::ResolveSetterTarget` for every setter of `state`. A setter's
/// `Target` is either `"Name.Property"` (the name resolves from `root` through the template
/// namescope, the property by name on the target's type) or a target object with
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
            Ok((object, property)) => resolved.push(ResolvedSetter {
                target: object.downgrade(),
                property,
                value: Setter::value(&setter),
            }),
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

/// `TargetPropertyPath`: `"Name.Property"`.
fn resolve_target_path(
    root: &Strong<DependencyObject>,
    path: &str,
) -> Option<(Strong<DependencyObject>, PropertyIndex)> {
    let (name, property) = path.split_once('.')?;
    let target = namescope::find_name(root, name)?;
    let property = property_by_name(target.type_index(), property)?;
    Some((target, property))
}

/// `PerformAnimatedValueOperation(Set)`: the animation on the property gives it up, then the
/// setter's value goes in at animation precedence.
pub(crate) fn apply_setters(setters: &[ResolvedSetter]) {
    for setter in setters {
        if let Some(target) = setter.target.upgrade() {
            uno_anim::release_animation_on_property(&target, setter.property);
            let _ = target.set_animated_value(setter.property, setter.value.clone());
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
        if let Some(target) = setter.target.upgrade()
            && !uno_anim::has_animation_on_property(&target, setter.property)
        {
            let _ = target.clear_animated_value(setter.property);
        }
    }
}

/// `AttemptStartStoryboard`: the storyboard's timelines resolve `TargetName` through the
/// template namescope of `root`'s templated parent, then it begins with its first frame applied.
pub(crate) fn start_storyboard(storyboard: &Strong<DependencyObject>, root: &Strong<DependencyObject>) {
    if let Some(owner) = namescope::templated_parent(root) {
        let mut stack = vec![storyboard.clone()];
        while let Some(timeline) = stack.pop() {
            if namescope::templated_parent(&timeline).is_none() {
                namescope::set_templated_parent(&timeline, &owner);
            }
            stack.extend(Storyboard::children(&timeline));
        }
    }
    let _ = Storyboard::begin_with_first_frame(storyboard);
}
