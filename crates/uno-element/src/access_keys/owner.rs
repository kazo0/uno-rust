//! Access-key owners and the three `UIElement` access-key events (`AKOwner` and
//! `AKOwnerEvents`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/AccessKeysOwner.h
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/AccessKeysEvents.h
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/Export/AccessKeysEvents.Specializations.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp (RaiseAccessKeyInvoked
//!     :15005-15070)
//!
//! An owner is a weak reference to an element with a valid access key. `Invoke` raises
//! `AccessKeyInvoked` on the element while it is live (`IsActive`) and returns whether a
//! handler marked the event handled. If none did, `Invoke` runs the default action of the
//! element, `KeyboardAutomationInvoker::InvokeAutomationAction` (AccessKeysOwner.h:57-60): it
//! clicks a Button, toggles a CheckBox, selects a RadioButton and opens a ComboBox.
//! `ShowAccessKey` requires the element to be live and raises `AccessKeyDisplayRequested`
//! with the pressed keys; `HideAccessKey` raises `AccessKeyDisplayDismissed` on a live element
//! even after it has left the tree (its weak reference still upgrades while it is alive).
//!
//! KeyTip visuals: `RaiseAccessKeyShown` / `RaiseAccessKeyHidden` call the KeyTip manager
//! (`KeyTipManager::ShowAutoKeyTipForElement` / `HideAutoKeyTipForElement`, uielement.cpp:15030
//! / :15051) before raising the access-key event, as upstream does.

use uno_base::{Strong, Weak};
use uno_meta::tables::{
    EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED, EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED,
    EVENT_UIELEMENT_ACCESSKEYINVOKED,
};
use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs, raise_direct_event};

use super::access_key::AccessKey;
use crate::focus_properties::are_all_ancestors_visible;
use crate::keyboard_automation_invoker::invoke_automation_action;
use crate::live_tree::is_live;

/// `UIElement.AccessKeyInvoked` (`KnownEventIndex::UIElement_AccessKeyInvoked`).
pub(crate) const EVENT_ACCESS_KEY_INVOKED: EventIndex = EventIndex(EVENT_UIELEMENT_ACCESSKEYINVOKED);
/// `UIElement.AccessKeyDisplayRequested`.
pub(crate) const EVENT_ACCESS_KEY_DISPLAY_REQUESTED: EventIndex =
    EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED);
/// `UIElement.AccessKeyDisplayDismissed`.
pub(crate) const EVENT_ACCESS_KEY_DISPLAY_DISMISSED: EventIndex =
    EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED);

/// `Microsoft.UI.Xaml.Input.AccessKeyDisplayRequestedEventArgs`: carries the keys pressed so
/// far (`PressedKeys`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessKeyDisplayRequestedEventArgs {
    pressed_keys: String,
}

impl AccessKeyDisplayRequestedEventArgs {
    /// Builds the args with the pressed keys (`CAccessKeyDisplayRequestedEventArgs(strPressedKeys)`).
    pub fn new(pressed_keys: String) -> Self {
        AccessKeyDisplayRequestedEventArgs { pressed_keys }
    }

    /// `AccessKeyDisplayRequestedEventArgs.PressedKeys`: the keys pressed so far; empty on the
    /// initial show.
    pub fn pressed_keys(&self) -> &str {
        &self.pressed_keys
    }
}

/// `Microsoft.UI.Xaml.Input.AccessKeyDisplayDismissedEventArgs`: no members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessKeyDisplayDismissedEventArgs;

/// `Microsoft.UI.Xaml.Input.AccessKeyInvokedEventArgs`: a handler sets `Handled` to stop the
/// default invoke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessKeyInvokedEventArgs {
    handled: bool,
}

impl AccessKeyInvokedEventArgs {
    /// `AccessKeyInvokedEventArgs.Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `AccessKeyInvokedEventArgs.Handled`.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}

/// One access-key event to raise on an owner after the scope state borrow has been released
/// (ADR 0003): the scope tree snapshots these before raising anything.
#[derive(Clone)]
pub(crate) enum OwnerEvent {
    /// Raise `AccessKeyDisplayRequested` with the pressed keys.
    Show {
        element: Strong<DependencyObject>,
        pressed_keys: String,
    },
    /// Raise `AccessKeyDisplayDismissed`.
    Hide { element: Strong<DependencyObject> },
}

/// `AccessKeys::AKOwner` (AccessKeysOwner.h:31-104).
#[derive(Clone)]
pub(crate) struct AccessKeyOwner {
    access_key: AccessKey,
    element: Weak<DependencyObject>,
}

impl AccessKeyOwner {
    /// `AKOwner(element, accessKey)`.
    pub(crate) fn new(element: &Strong<DependencyObject>, access_key: AccessKey) -> Self {
        AccessKeyOwner {
            access_key,
            element: element.downgrade(),
        }
    }

    /// `GetAccessKey`.
    pub(crate) fn access_key(&self) -> &AccessKey {
        &self.access_key
    }

    /// `GetElement`: the owner element while it is alive.
    pub(crate) fn element(&self) -> Option<Strong<DependencyObject>> {
        self.element.upgrade()
    }

    /// Whether the owner still points at `element`.
    pub(crate) fn is_element(&self, element: &DependencyObject) -> bool {
        self.element
            .upgrade()
            .is_some_and(|owner| std::ptr::eq(&*owner, element))
    }

    /// `AKOwner::Invoke` (AccessKeysOwner.h:45-64): raises `AccessKeyInvoked` when the element
    /// is alive and live in the tree, then runs the default action unless a handler handled the
    /// event. Returns whether one of the two did something; if not, the scope tree gives the
    /// element the focus.
    pub(crate) fn invoke(&self) -> bool {
        let Some(element) = self.element() else {
            return false;
        };
        // The default action is outside the live check, as upstream (AccessKeysOwner.h:57-60).
        // WinUI does not look at the ancestors: a panel that is hidden while the keys are shown
        // stays in the scope. See tracking/deviations/14-07-access-key-in-hidden-panel.md.
        (is_live(&element) && raise_access_key_invoked(&element))
            || (are_all_ancestors_visible(&element) && invoke_automation_action(&element))
    }

    /// `AKOwner::ShowAccessKey` (AccessKeysOwner.h:66-80): a show event when the element is
    /// alive and live in the tree.
    pub(crate) fn show_event(&self, pressed_keys: &str) -> Option<OwnerEvent> {
        let element = self.element()?;
        if !is_live(&element) {
            return None;
        }
        Some(OwnerEvent::Show {
            element,
            pressed_keys: pressed_keys.to_owned(),
        })
    }

    /// `AKOwner::HideAccessKey` (AccessKeysOwner.h:82-96): a hide event while the element is
    /// alive (no live check: the element may already have left the tree).
    pub(crate) fn hide_event(&self) -> Option<OwnerEvent> {
        Some(OwnerEvent::Hide {
            element: self.element()?,
        })
    }
}

/// Raises one snapshot owner event (`AKOwnerEvents`, AccessKeysEvents.Specializations.h).
pub(crate) fn raise_owner_event(event: OwnerEvent) {
    match event {
        OwnerEvent::Show {
            element,
            pressed_keys,
        } => raise_access_key_shown(&element, &pressed_keys),
        OwnerEvent::Hide { element } => raise_access_key_hidden(&element),
    }
}

/// `CUIElement::RaiseAccessKeyInvoked` (uielement.cpp:15005-15026): a direct, synchronous
/// event; returns whether the handler marked `AccessKeyInvokedEventArgs.Handled`.
fn raise_access_key_invoked(element: &Strong<DependencyObject>) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(element.clone()));
    args.set_payload(AccessKeyInvokedEventArgs::default());
    raise_direct_event(element, EVENT_ACCESS_KEY_INVOKED, &mut args);
    args.payload::<AccessKeyInvokedEventArgs>()
        .is_some_and(|invoked| invoked.handled())
}

/// `CUIElement::RaiseAccessKeyShown` (uielement.cpp:15028-15047).
fn raise_access_key_shown(element: &Strong<DependencyObject>, pressed_keys: &str) {
    crate::key_tip_manager::show_auto_key_tip_for_element(element, pressed_keys);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(element.clone()));
    args.set_payload(AccessKeyDisplayRequestedEventArgs::new(
        pressed_keys.to_owned(),
    ));
    raise_direct_event(element, EVENT_ACCESS_KEY_DISPLAY_REQUESTED, &mut args);
}

/// `CUIElement::RaiseAccessKeyHidden` (uielement.cpp:15049-15068).
fn raise_access_key_hidden(element: &Strong<DependencyObject>) {
    crate::key_tip_manager::hide_auto_key_tip_for_element(element);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(element.clone()));
    args.set_payload(AccessKeyDisplayDismissedEventArgs);
    raise_direct_event(element, EVENT_ACCESS_KEY_DISPLAY_DISMISSED, &mut args);
}
