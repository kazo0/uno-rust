//! `Microsoft.UI.Xaml.Controls.AnimatedIcon`: static v1 — the `FallbackIconSource` icon and the
//! attached `State` with ancestor propagation (CTRL-02, CTRL-03).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/AnimatedIcon/AnimatedIcon.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AnimatedIcon/AnimatedIcon.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AnimatedIcon/AnimatedIcon.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.AnimatedIcon
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/AnimatedIcon/AnimatedIconTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AnimatedIcon.cs
//!
//! Static v1 (quick task 261219-oaa, owner decision 2026-12-19): there is no `Source` /
//! `IAnimatedVisualSource2`, no Lottie visual and no `AnimatedVisualPlayer` (REND-05, v2). So
//! `SetRootPanelChildToFallbackIcon` (AnimatedIcon.cpp:575-591) always shows the fallback: the
//! child is the element `IconSource::create_icon_element` builds for `FallbackIconSource`,
//! replaced on every `FallbackIconSource` change, on template apply and on load (upstream defers
//! the load call to `OnLoaded` so bound source properties are set, :70-107).
//!
//! `OnApplyTemplate`'s Path collapse and Composition visual steps (:30-68) have nothing to act
//! on without a visual and are not stubbed. `MirroredWhenRightToLeft` is stored only:
//! `UpdateMirrorTransform` (:483-503) mirrors only while the animated visual is displayed
//! (`m_canDisplayPrimaryContent`), which never happens without `Source`.
//!
//! `OnLoaded` (:70-107) copies the nearest ancestor's non-empty `State` when the icon has none
//! and subscribes to that ancestor's `State` changes (:199-204); the subscription is revoked on
//! unload so a long-lived ancestor does not root the icon
//! (Given_AnimatedIcon When_Unloaded_From_Ancestor_With_State_Then_Not_Rooted_By_Ancestor).
//! Transition state tracking, `PlaySegment`, markers, the test hooks and `Source` handling are
//! not ported (REND-05, v2).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_ANIMATEDICON_FALLBACKICONSOURCE, PROP_ANIMATEDICON_STATE, TYPE_ANIMATEDICON, TYPE_ICONSOURCE,
};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};

use crate::event_manager::add_handler_record;
use crate::framework_element::FrameworkElement;
use crate::icons::icon_element::{
    ICON_ELEMENT_VTABLE, icon_element_child, icon_element_drain_class_data,
    icon_element_for_each_child, init_icon_element_data, remove_child_element, set_child_element,
};
use crate::icons::icon_source::IconSource;
use crate::live_tree::is_live_object;

pub(crate) static ANIMATED_ICON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ANIMATEDICON),
    base: Some(&ICON_ELEMENT_VTABLE),
    create: Some(create_animated_icon),
    default_value: Some(animated_icon_default_value),
    drain_class_data: Some(animated_icon_drain_class_data),
    for_each_child: Some(icon_element_for_each_child),
    on_property_changed: Some(animated_icon_property_changed),
    on_apply_template: Some(animated_icon_apply_template),
    ..ClassVTable::EMPTY
};

fn create_animated_icon(type_index: TypeIndex) -> Strong<DependencyObject> {
    let icon = DependencyObject::with_type(type_index, &ANIMATED_ICON_VTABLE);
    init_icon_element_data(&icon);
    add_handler_record(
        &icon,
        FrameworkElement::LOADED,
        on_loaded,
        std::ptr::null_mut(),
        None,
        false,
    );
    add_handler_record(
        &icon,
        FrameworkElement::UNLOADED,
        on_unloaded,
        std::ptr::null_mut(),
        None,
        false,
    );
    icon
}

/// `State` defaults to the empty string (AnimatedIcon.Properties.cs:53-59).
fn animated_icon_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property.0 == PROP_ANIMATEDICON_STATE {
        return Some(Value::Str(Rc::from("")));
    }
    None
}

fn fallback_icon_source_of(icon: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match icon.get_value(PropertyIndex(PROP_ANIMATEDICON_FALLBACKICONSOURCE)) {
        Value::Object(source)
            if is_assignable_from(TypeIndex(TYPE_ICONSOURCE), source.type_index()) =>
        {
            Some(source)
        }
        _ => None,
    }
}

/// `SetRootPanelChildToFallbackIcon` (AnimatedIcon.cpp:575-591): show the element the current
/// `FallbackIconSource` creates; a cleared source removes the child.
fn set_root_panel_child_to_fallback_icon(icon: &Strong<DependencyObject>) {
    remove_child_element(icon);
    let Some(source) = fallback_icon_source_of(icon) else {
        return;
    };
    if let Some(element) = IconSource::create_icon_element(&source) {
        set_child_element(icon, element);
    }
}

fn animated_icon_apply_template(icon: &Strong<DependencyObject>) {
    if icon_element_child(icon).is_none() && fallback_icon_source_of(icon).is_some() {
        set_root_panel_child_to_fallback_icon(icon);
    }
}

fn animated_icon_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ANIMATED_ICON_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property.0 == PROP_ANIMATEDICON_FALLBACKICONSOURCE
        && let Some(icon) = Weak::from_ref(object).upgrade()
    {
        set_root_panel_child_to_fallback_icon(&icon);
    }
}

/// `AnimatedIcon.State` as a string; an unset value reads as the empty string.
fn state_string(object: &DependencyObject) -> String {
    match object.get_value(PropertyIndex(PROP_ANIMATEDICON_STATE)) {
        Value::Str(state) => state.to_string(),
        _ => String::new(),
    }
}

/// `OnLoaded` (AnimatedIcon.cpp:70-107): copy the nearest ancestor's non-empty `State` when the
/// icon has none, follow that ancestor's later changes, and apply the fallback icon.
extern "C" fn on_loaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(icon) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    unsubscribe_ancestor_state(&icon);
    let mut ancestor_with_state = None;
    let mut ancestor = sender.parent();
    while let Some(current) = ancestor {
        let state = state_string(&current);
        if !state.is_empty() {
            ancestor_with_state = Some((current, state));
            break;
        }
        ancestor = current.parent();
    }
    if state_string(sender).is_empty()
        && let Some((_, state)) = &ancestor_with_state
    {
        let _ = sender.set_value(
            PropertyIndex(PROP_ANIMATEDICON_STATE),
            Value::Str(Rc::from(state.as_str())),
        );
    }
    if let Some((ancestor, _)) = &ancestor_with_state {
        subscribe_ancestor_state(&icon, ancestor);
    }
    set_root_panel_child_to_fallback_icon(&icon);
}

/// AnimatedIcon.cpp has no Unloaded handler; this one ends the subscription of an icon that left
/// the tree. An icon that came back by now has its new subscription from `on_loaded`: Unloaded is
/// queued, so it can arrive after the Loaded of the same pass.
extern "C" fn on_unloaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if !is_live_object(sender) {
        unsubscribe_ancestor_state(sender);
    }
}

fn animated_icon_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    unsubscribe_ancestor_state(object);
    icon_element_drain_class_data(object, out);
}

/// Weak links from an `AnimatedIcon` to the ancestor whose `State` it follows. The link keeps
/// both ends weak (the observer `ctx` is only an id), so a long-lived ancestor never roots the
/// icon.
struct AncestorStateLink {
    id: u64,
    icon: Weak<DependencyObject>,
    ancestor: Weak<DependencyObject>,
    token: u64,
}

thread_local! {
    static ANCESTOR_LINKS: RefCell<Vec<AncestorStateLink>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK_ID: Cell<u64> = const { Cell::new(1) };
}

fn prune_ancestor_links() {
    let dead: Vec<AncestorStateLink> = ANCESTOR_LINKS.with(|links| {
        let mut links = links.borrow_mut();
        let mut dead = Vec::new();
        let mut index = 0;
        while index < links.len() {
            if links[index].icon.upgrade().is_none() || links[index].ancestor.upgrade().is_none() {
                dead.push(links.remove(index));
            } else {
                index += 1;
            }
        }
        dead
    });
    for link in dead {
        if let Some(ancestor) = link.ancestor.upgrade() {
            ancestor.unregister_property_changed_callback(
                PropertyIndex(PROP_ANIMATEDICON_STATE),
                link.token,
            );
        }
    }
}

fn subscribe_ancestor_state(icon: &Strong<DependencyObject>, ancestor: &Strong<DependencyObject>) {
    prune_ancestor_links();
    let id = NEXT_LINK_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    let ctx = std::ptr::without_provenance_mut::<c_void>(id as usize);
    let token = ancestor.register_property_changed_callback(
        PropertyIndex(PROP_ANIMATEDICON_STATE),
        on_ancestor_state_changed,
        ctx,
    );
    ANCESTOR_LINKS.with(|links| {
        links.borrow_mut().push(AncestorStateLink {
            id,
            icon: icon.downgrade(),
            ancestor: ancestor.downgrade(),
            token,
        });
    });
}

fn unsubscribe_ancestor_state(icon: &DependencyObject) {
    let mut removed: Vec<AncestorStateLink> = Vec::new();
    // At thread exit the table may already be destroyed: nothing is left to remove then.
    let _ = ANCESTOR_LINKS.try_with(|links| {
        let mut links = links.borrow_mut();
        let mut index = 0;
        while index < links.len() {
            let matches = links[index]
                .icon
                .upgrade()
                .is_some_and(|linked| std::ptr::eq(&*linked, icon));
            if matches || links[index].icon.upgrade().is_none() {
                removed.push(links.remove(index));
            } else {
                index += 1;
            }
        }
    });
    for link in removed {
        if let Some(ancestor) = link.ancestor.upgrade() {
            ancestor.unregister_property_changed_callback(
                PropertyIndex(PROP_ANIMATEDICON_STATE),
                link.token,
            );
        }
    }
}

/// `OnAncestorAnimatedIconStatePropertyChanged` (AnimatedIcon.cpp:199-204): copy the ancestor's
/// new `State` onto the icon.
extern "C" fn on_ancestor_state_changed(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let id = ctx.addr() as u64;
    let pair = ANCESTOR_LINKS.with(|links| {
        links.borrow().iter().find(|link| link.id == id).and_then(|link| {
            Some((link.icon.upgrade()?, link.ancestor.upgrade()?))
        })
    });
    let Some((icon, ancestor)) = pair else {
        return;
    };
    let value = ancestor.get_value(PropertyIndex(PROP_ANIMATEDICON_STATE));
    let _ = icon.set_value(PropertyIndex(PROP_ANIMATEDICON_STATE), value);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.AnimatedIcon`.
pub struct AnimatedIcon;

impl AnimatedIcon {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ANIMATED_ICON_VTABLE
    }

    /// Creates an empty `AnimatedIcon`.
    pub fn create() -> Strong<DependencyObject> {
        create_animated_icon(TypeIndex(TYPE_ANIMATEDICON))
    }

    /// Sets `AnimatedIcon.FallbackIconSource` (`None` clears it).
    pub fn set_fallback_icon_source(
        element: &DependencyObject,
        source: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match source {
            Some(source) => Value::Object(source.clone()),
            None => Value::Null,
        };
        element.set_value(PropertyIndex(PROP_ANIMATEDICON_FALLBACKICONSOURCE), value)
    }

    /// `AnimatedIcon.GetState`: the attached `State` string (empty when unset).
    pub fn get_state(object: &DependencyObject) -> String {
        state_string(object)
    }

    /// `AnimatedIcon.SetState`: sets the attached `State` string on any `DependencyObject`.
    pub fn set_state(object: &DependencyObject, state: &str) -> Result<(), PropertyError> {
        object.set_value(
            PropertyIndex(PROP_ANIMATEDICON_STATE),
            Value::Str(Rc::from(state)),
        )
    }
}
