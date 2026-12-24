//! `Microsoft.UI.Xaml.VisualStateGroup`: a set of mutually exclusive states (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/VisualStateGroup.cpp
//!   winui@14364e6c src/dxaml/xcp/components/vsm/VisualStateGroupContext.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VisualStateGroup_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualStateGroup.cs
//! Implements: Microsoft.UI.Xaml.VisualStateGroup
//!
//! The group owns its `States` and `Transitions` (class data, in declaration order) and the
//! per-group context WinUI keeps in `VisualStateGroupContext`: the state the group is in or
//! transitioning to, the active storyboards, the applied property setters and a pending
//! transition. `CurrentState` is read-only in the model and is written internally (F-6) when a
//! transition to a state completes (`OnCompleteTransitionToState`). `CurrentStateChanging` and
//! `CurrentStateChanged` go through the object's event list and the uno-props direct-event
//! raise, which snapshots the handlers and re-checks each registration before calling it.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED, EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGING,
    PROP_VISUALSTATEGROUP_CURRENTSTATE, PROP_VISUALSTATEGROUP_NAME, TYPE_VISUALSTATEGROUP,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use uno_props::{ClassVTable, DependencyObject, PropertyError, RoutedEventArgs, Value};
use uno_styling::ResourceKey;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::visual_state::VisualState;

/// One resolved `Setter` of a state: `Target` resolved to an object and a property
/// (`VisualStateSetterHelper::ResolvedVisualStateSetter`).
#[derive(Clone)]
pub(crate) struct ResolvedSetter {
    pub(crate) target: Weak<DependencyObject>,
    pub(crate) property: PropertyIndex,
    pub(crate) value: Value,
    /// Set when the setter's `Value` is a `{ThemeResource Key}` markup object: the setter is
    /// applied as a live theme reference at animation precedence (04-14).
    pub(crate) theme_key: Option<ResourceKey>,
}

impl ResolvedSetter {
    pub(crate) fn same_slot(&self, other: &ResolvedSetter) -> bool {
        self.property == other.property
            && matches!(
                (self.target.upgrade(), other.target.upgrade()),
                (Some(a), Some(b)) if a.ptr_eq(&b)
            )
    }
}

/// A non-zero-duration transition in flight: the destination's setters and storyboard wait
/// for the transition's storyboards to complete (`VisualTransitionCompletedData`).
pub(crate) struct PendingTransition {
    /// The completion-link token the Completed handlers carry.
    pub(crate) token: u64,
    pub(crate) state: Strong<DependencyObject>,
    pub(crate) setters: Vec<ResolvedSetter>,
    pub(crate) storyboard: Option<Strong<DependencyObject>>,
    /// Completed callbacks still outstanding (`PendingStoryboardCompletionCallbackCounter`).
    pub(crate) remaining: u32,
    /// `(storyboard, token)` of every Completed subscription, removed when the transition ends.
    pub(crate) subscriptions: Vec<(Strong<DependencyObject>, HandlerToken)>,
    /// The template root the destination storyboard resolves its targets from.
    pub(crate) root: Weak<DependencyObject>,
    /// The event arguments `CurrentStateChanged` carries when the transition completes.
    pub(crate) change: VisualStateChangedEventArgs,
}

/// `VisualStateGroupContext` plus the group's collections.
#[derive(Default)]
pub(crate) struct GroupData {
    pub(crate) states: Vec<Strong<DependencyObject>>,
    pub(crate) transitions: Vec<Strong<DependencyObject>>,
    /// The state the group is in or transitioning to (`CurrentVisualStateIndex`).
    pub(crate) current: Option<Strong<DependencyObject>>,
    /// The transition chosen by the last state change, if any.
    pub(crate) applied_transition: Option<Strong<DependencyObject>>,
    pub(crate) active_storyboards: Vec<Strong<DependencyObject>>,
    pub(crate) active_setters: Vec<ResolvedSetter>,
    pub(crate) pending: Option<PendingTransition>,
    /// Arguments of the `CurrentStateChanging`/`CurrentStateChanged` being raised; `None`
    /// outside a raise ([`raise`]), because they hold the control.
    pub(crate) last_change: Option<VisualStateChangedEventArgs>,
    /// The state the trigger engine selected last (`VariantMap::m_selectedItem`); `None` before
    /// the first evaluation.
    pub(crate) trigger_selection: Option<Option<Strong<DependencyObject>>>,
}

/// `Microsoft.UI.Xaml.VisualStateChangedEventArgs`: the payload of both group events.
#[derive(Clone)]
pub struct VisualStateChangedEventArgs {
    pub old_state: Option<Strong<DependencyObject>>,
    pub new_state: Option<Strong<DependencyObject>>,
    pub control: Option<Strong<DependencyObject>>,
}

pub(crate) static VISUAL_STATE_GROUP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VISUALSTATEGROUP),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_visual_state_group),
    drain_class_data: Some(drain_visual_state_group),
    ..ClassVTable::EMPTY
};

fn create_visual_state_group(type_index: TypeIndex) -> Strong<DependencyObject> {
    let group = DependencyObject::with_type(type_index, &VISUAL_STATE_GROUP_VTABLE);
    group.set_class_data(GroupData::default());
    group
}

fn drain_visual_state_group(group: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    group.class_data_mut::<GroupData, _>(|data| {
        out.append(&mut data.states);
        out.append(&mut data.transitions);
        out.extend(data.current.take());
        out.extend(data.applied_transition.take());
        out.append(&mut data.active_storyboards);
        if let Some(pending) = data.pending.take() {
            out.push(pending.state);
            out.extend(pending.storyboard);
            out.extend(pending.subscriptions.into_iter().map(|(storyboard, _)| storyboard));
            out.extend(pending.change.old_state);
            out.extend(pending.change.new_state);
            out.extend(pending.change.control);
        }
        if let Some(change) = data.last_change.take() {
            out.extend(change.old_state);
            out.extend(change.new_state);
            out.extend(change.control);
        }
        if let Some(Some(state)) = data.trigger_selection.take() {
            out.push(state);
        }
    });
}

/// Runs `f` on the group's context; `None` when `group` is not a `VisualStateGroup`.
pub(crate) fn with_data<R>(group: &DependencyObject, f: impl FnOnce(&mut GroupData) -> R) -> Option<R> {
    group.class_data_mut::<GroupData, _>(f)
}

/// `OnBeginTransitionToState` / `OnCompleteTransitionToState`: raises one of the group events.
/// No group borrow is held while handlers run.
///
/// The arguments live for this raise only (VisualStateGroup.cpp:129-175): they hold the control,
/// which owns the group through its template. A raise nested in a handler puts the outer event's
/// arguments back when it ends.
pub(crate) fn raise(group: &DependencyObject, changed: bool, change: VisualStateChangedEventArgs) {
    let new_state = change.new_state.clone();
    let outer = with_data(group, |data| data.last_change.replace(change)).flatten();
    let event = if changed {
        EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED
    } else {
        EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGING
    };
    let mut args = RoutedEventArgs::new();
    args.set_original_source(new_state);
    events::raise_direct_event(group, EventIndex(event), &mut args);
    let raised = with_data(group, |data| std::mem::replace(&mut data.last_change, outer));
    // Outside the group borrow: this can free the control.
    drop(raised);
}

/// Writes the read-only `CurrentState` (`CVisualStateGroup::SetCurrentVisualState`).
pub(crate) fn set_current_state_property(group: &DependencyObject, state: Option<&Strong<DependencyObject>>) {
    let _ = group.set_value_internal(
        PropertyIndex(PROP_VISUALSTATEGROUP_CURRENTSTATE),
        state.map_or(Value::Null, |state| Value::Object(state.clone())),
    );
}

/// Entry points for `Microsoft.UI.Xaml.VisualStateGroup`; instances are
/// `Strong<DependencyObject>`.
pub struct VisualStateGroup;

impl VisualStateGroup {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VISUAL_STATE_GROUP_VTABLE
    }

    /// `new VisualStateGroup()`.
    pub fn create() -> Strong<DependencyObject> {
        create_visual_state_group(TypeIndex(TYPE_VISUALSTATEGROUP))
    }

    /// A group named `name` (`<VisualStateGroup x:Name="name"/>`).
    pub fn create_named(name: &str) -> Strong<DependencyObject> {
        let group = Self::create();
        let _ = group.set_value_internal(
            PropertyIndex(PROP_VISUALSTATEGROUP_NAME),
            Value::Str(name.into()),
        );
        group
    }

    /// Whether `object` is a `VisualStateGroup`.
    pub fn is_visual_state_group(object: &DependencyObject) -> bool {
        object.class_data::<GroupData, _>(|_| ()).is_some()
    }

    /// `VisualStateGroup.Name`.
    pub fn name(group: &DependencyObject) -> Option<String> {
        match group.get_value(PropertyIndex(PROP_VISUALSTATEGROUP_NAME)) {
            Value::Str(name) if !name.is_empty() => Some(name.to_string()),
            _ => None,
        }
    }

    /// `VisualStateGroup.States`, in declaration order.
    pub fn states(group: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        group
            .class_data::<GroupData, _>(|data| data.states.clone())
            .unwrap_or_default()
    }

    /// `VisualStateGroup.States.Add(state)`; anything but a `VisualState` is refused.
    pub fn add_state(
        group: &DependencyObject,
        state: &Strong<DependencyObject>,
    ) -> Result<(), PropertyError> {
        if !VisualState::is_visual_state(state) {
            return Err(PropertyError::TypeMismatch);
        }
        with_data(group, |data| data.states.push(state.clone())).ok_or(PropertyError::TypeMismatch)
    }

    /// `VisualStateGroup.Transitions`, in declaration order.
    pub fn transitions(group: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        group
            .class_data::<GroupData, _>(|data| data.transitions.clone())
            .unwrap_or_default()
    }

    /// `VisualStateGroup.Transitions.Add(transition)`.
    pub fn add_transition(
        group: &DependencyObject,
        transition: &Strong<DependencyObject>,
    ) -> Result<(), PropertyError> {
        with_data(group, |data| data.transitions.push(transition.clone()))
            .ok_or(PropertyError::TypeMismatch)
    }

    /// `VisualStateGroup.CurrentState`: the state the last completed transition reached.
    pub fn current_state(group: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match group.get_value(PropertyIndex(PROP_VISUALSTATEGROUP_CURRENTSTATE)) {
            Value::Object(state) => Some(state),
            _ => None,
        }
    }

    /// The `VisualTransition` the last state change chose (`None` when none matched or
    /// transitions were not used).
    pub fn applied_transition(group: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(group, |data| data.applied_transition.clone()).flatten()
    }

    /// The arguments of the group event being raised, for its handlers to read:
    /// `VisualStateChangedEventArgs.OldState/NewState/Control`. `None` once the raise is over.
    pub fn last_change(group: &DependencyObject) -> Option<VisualStateChangedEventArgs> {
        with_data(group, |data| data.last_change.clone()).flatten()
    }

    /// `CurrentStateChanging += handler`. The handler's `sender` is the group and
    /// `args.original_source()` the new state; [`VisualStateGroup::last_change`] has the rest.
    pub fn add_current_state_changing(
        group: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        events::add_handler_record(
            group,
            EventIndex(EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGING),
            handler,
            ctx,
            release,
            false,
        )
    }

    /// `CurrentStateChanged += handler` (see [`VisualStateGroup::add_current_state_changing`]).
    pub fn add_current_state_changed(
        group: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        events::add_handler_record(
            group,
            EventIndex(EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED),
            handler,
            ctx,
            release,
            false,
        )
    }

    /// Removes a handler added by either event's `add_*`.
    pub fn remove_handler(group: &DependencyObject, token: HandlerToken) {
        events::remove_handler_record(group, token);
    }
}
