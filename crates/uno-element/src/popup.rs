//! `Microsoft.UI.Xaml.Controls.Primitives.Popup`: an in-window popup layer (TREE-08, D-09,
//! D-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Popup.cpp (CPopup)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Popup_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Popup/Popup.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Popup/Popup.Base.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Popup/Popup.WithPopupRoot.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Popup/Popup.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.Popup
//!
//! `IsOpen` changes open or close the popup and raise `Opened` / `Closed` synchronously
//! (`CPopup::SetValue`, Popup.cpp:176-207, `RaisePopupEvent`, Popup.cpp:2987-2995). Opening
//! registers the popup with its content root's `PopupRoot`, enters the `Child` into the live
//! tree and raises `Opened`; closing removes it, leaves the child and raises `Closed`. The
//! popup measures to zero size (Uno `Popup.MeasureOverride`); its child is measured and
//! arranged by `PopupRoot`.
//!
//! **Logical parent.** `Child` keeps the popup as its parent so `DataContext`, inherited
//! properties and `XamlRoot` reach it; while open the child is live and resolves the content
//! root through the popup's open registration (`content_root::root_state_for`).
//!
//! **Light dismiss.** A popup opened with `IsLightDismissEnabled` sets `m_fIsLightDismiss` for
//! the duration of the open (`CPopup::Open`, Popup.cpp:525-570): it saves the focused element
//! and its `FocusState`, and takes focus programmatically when the child allows focus on
//! interaction (`FocusSelection::ShouldUpdateFocus`). Closing restores focus to the saved
//! element, else the first focusable element, else clears it (`CPopup::Close`, Popup.cpp:
//! 782-870). A popup opened without light dismiss takes and restores no focus.
//!
//! **Tree lifetime.** A popup that leaves the live tree closes (`CPopup::LeaveImpl`, Popup.cpp:
//! 2758-2809) and a content root going away closes its popups (`CPopupRoot::
//! CloseAllPopupsForTreeReset`); both close silently, with no `Closed` raised on an element that
//! is no longer live.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    ENUM_LIGHTDISMISSOVERLAYMODE_ON, EVENT_POPUP_CLOSED, EVENT_POPUP_OPENED,
    PROP_POPUP_CHILD, PROP_POPUP_HORIZONTALOFFSET, PROP_POPUP_ISLIGHTDISMISSENABLED,
    PROP_POPUP_ISOPEN, PROP_POPUP_LIGHTDISMISSOVERLAYMODE, PROP_POPUP_VERTICALOFFSET, TYPE_POPUP,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::SizeF;

use crate::content_control::validate_content;
use crate::content_root::{ContentRootState, most_recent_root_state, root_state_for_element};
use crate::event_manager::raise_direct_event;
use crate::focus_events::{FocusNavigationDirection, FocusState};
use crate::focus_manager::{FocusMovement, clear_focus, set_focused_element};
use crate::focus_properties;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::live_tree;
use crate::ui_element::{UIElement, is_self_or_ancestor, is_ui_element};

pub(crate) static POPUP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POPUP),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_popup),
    validate_set: Some(popup_validate_set),
    on_property_changed: Some(popup_property_changed),
    for_each_child: Some(popup_for_each_child),
    measure_override: Some(popup_measure),
    arrange_override: Some(popup_arrange),
    ..ClassVTable::EMPTY
};

/// Per-popup state (`CPopup` fields, Popup.h:480-650).
#[derive(Default)]
pub(crate) struct PopupState {
    /// The content root this popup is open on, held weakly: the popup root owns the open popup,
    /// the popup must not keep the content root alive.
    open_root: Option<std::rc::Weak<ContentRootState>>,
    /// `m_fIsLightDismiss`: set at open when `IsLightDismissEnabled` was true, cleared on close.
    is_light_dismiss: bool,
    /// `m_pPreviousFocusWeakRef` and `m_savedFocusState`.
    saved_focus: Option<Weak<DependencyObject>>,
    saved_focus_state: FocusState,
    /// `m_focusStateAfterClosing`: set by the light-dismiss path (pointer / Escape) before close.
    focus_state_after_closing: FocusState,
    /// `m_isClosing`: re-entrancy guard for `CPopup::Close`.
    closing: bool,
    /// Tree-leave / root-reset close: no `Closed` event and no focus restore.
    suppress_events: bool,
}

fn create_popup(type_index: TypeIndex) -> Strong<DependencyObject> {
    let popup = DependencyObject::with_type(type_index, &POPUP_VTABLE);
    popup.set_class_data(PopupState::default());
    popup
}

/// Whether `element` is a `Popup`.
pub(crate) fn is_popup(element: &DependencyObject) -> bool {
    element.type_index() == TypeIndex(TYPE_POPUP)
}

fn open_root_state(popup: &DependencyObject) -> Option<Rc<ContentRootState>> {
    popup.class_data::<PopupState, _>(|state| {
        state.open_root.as_ref().and_then(std::rc::Weak::upgrade)
    })?
}

/// The content root an open popup (or its child) resolves to, for `content_root::root_state_for`.
pub(crate) fn registered_root_state(popup: &DependencyObject) -> Option<Rc<ContentRootState>> {
    open_root_state(popup)
}

/// The popup's `Child` when it is a `UIElement`.
pub(crate) fn popup_child(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match popup.get_value(PropertyIndex(PROP_POPUP_CHILD)) {
        Value::Object(child) if is_ui_element(&child) => Some(child),
        _ => None,
    }
}

fn prop_bool(popup: &DependencyObject, property: u32) -> bool {
    matches!(popup.get_value(PropertyIndex(property)), Value::Bool(true))
}

pub(crate) fn is_open(popup: &DependencyObject) -> bool {
    prop_bool(popup, PROP_POPUP_ISOPEN)
}

pub(crate) fn is_light_dismiss(popup: &DependencyObject) -> bool {
    popup
        .class_data::<PopupState, _>(|state| state.is_light_dismiss)
        .unwrap_or(false)
}

pub(crate) fn is_light_dismiss_enabled(popup: &DependencyObject) -> bool {
    prop_bool(popup, PROP_POPUP_ISLIGHTDISMISSENABLED)
}

pub(crate) fn set_open(popup: &Strong<DependencyObject>, open: bool) {
    let _ = popup.set_value(PropertyIndex(PROP_POPUP_ISOPEN), Value::Bool(open));
}

pub(crate) fn set_focus_state_after_closing(popup: &DependencyObject, state: FocusState) {
    popup.class_data_mut::<PopupState, _>(|s| s.focus_state_after_closing = state);
}

/// `CPopup::IsFocusable` (Popup.h:229-239): a light-dismiss popup is focusable without being in
/// the live tree, so a parentless popup can take focus when it opens.
pub(crate) fn is_focusable_popup(popup: &DependencyObject) -> bool {
    is_light_dismiss(popup)
        && focus_properties::is_visible(popup)
        && focus_properties::is_enabled(popup)
        && focus_properties::are_all_ancestors_visible(popup)
}

/// `Popup::GetTabStop` (Popup_Partial.cpp:503-579): Tab while a light-dismiss popup itself is
/// focused moves to the first/last focusable element of its child (cycling inside the popup).
pub(crate) fn popup_tab_stop(
    popup: &Strong<DependencyObject>,
    forward: bool,
) -> Option<Strong<DependencyObject>> {
    if !is_light_dismiss(popup) {
        return None;
    }
    let child = popup_child(popup)?;
    if focus_properties::can_have_focusable_children(&child) {
        if forward {
            focus_properties::first_focusable_element(&child)
        } else {
            focus_properties::last_focusable_element(&child)
        }
    } else if focus_properties::is_focusable(&child) {
        Some(child)
    } else {
        None
    }
}

fn popup_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(object, property, PropertyIndex(PROP_POPUP_CHILD), value)
}

fn popup_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    // Uno `Popup.MeasureOverride`: the child is not part of the popup's visual tree and is
    // measured by the popup root; the popup itself measures to zero.
    SizeF::default()
}

fn popup_arrange(_element: &DependencyObject, final_size: uno_types::RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// While open the popup's `Child` is a tree child for theme/DataContext walks and focus search;
/// when closed the child is not live. (The child's visual is attached under the popup root, not
/// under the popup's own visual; the layout and visual walks skip popup children.)
fn popup_for_each_child(object: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
    if is_open(object)
        && let Some(child) = popup_child(object)
    {
        f(&child);
    }
}

fn popup_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = POPUP_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(popup) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_POPUP_ISOPEN => {
            let old_open = matches!(change.old_value, Value::Bool(true));
            let new_open = matches!(change.new_value, Value::Bool(true));
            if old_open == new_open {
                return;
            }
            let suppress = object
                .class_data::<PopupState, _>(|state| state.suppress_events)
                .unwrap_or(false);
            if new_open {
                open_popup(&popup);
                if !suppress {
                    raise_popup_event(&popup, EVENT_POPUP_OPENED);
                }
            } else {
                close_popup(&popup, suppress);
            }
        }
        PROP_POPUP_CHILD => popup_child_changed(&popup, change),
        PROP_POPUP_HORIZONTALOFFSET | PROP_POPUP_VERTICALOFFSET if is_open(&popup) => {
            invalidate_popup_layout(&popup);
        }
        _ => {}
    }
}

fn raise_popup_event(popup: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    raise_direct_event(popup, crate::routed_event::EventIndex(event), &mut args);
}

/// `CPopup::SetChild` / `RemoveChild` (Popup.cpp:2370-2620): the child's parent is the popup;
/// while open the old child leaves and the new child enters the live tree.
fn popup_child_changed(popup: &Strong<DependencyObject>, change: &PropertyChange) {
    let old = match &change.old_value {
        Value::Object(child) if is_ui_element(child) => Some(child.clone()),
        _ => None,
    };
    let new = match &change.new_value {
        Value::Object(child) if is_ui_element(child) => Some(child.clone()),
        _ => None,
    };
    if let Some(old) = &old
        && old.parent().is_some_and(|parent| parent.ptr_eq(popup))
    {
        if live_tree::is_live(old) {
            live_tree::leave(old);
        }
        old.set_parent(None);
    }
    if let Some(new) = &new
        && new.parent().is_none_or(|parent| parent.ptr_eq(popup))
    {
        new.set_parent(Some(popup));
    }
    if is_open(popup) {
        if let Some(new) = &new
            && !live_tree::is_live(new)
        {
            live_tree::enter(new);
            let _ = crate::event_manager::request_raise_loaded_on_next_tick();
        }
        invalidate_popup_layout(popup);
    }
}

fn invalidate_popup_layout(popup: &DependencyObject) {
    let Some(state) = open_root_state(popup) else {
        return;
    };
    if let Some(child) = popup_child(popup) {
        UIElement::invalidate_measure(&child);
    }
    if let Some(content) = state.root_visual() {
        UIElement::invalidate_measure(&content);
    }
}

/// The content root a popup opening now belongs to: its live tree's root, else the most recent
/// content root (Uno's `Unsafe_IslandsIncompatible_CoreWindowContentRoot` fallback,
/// `Popup.Base.cs` `OnIsOpenChangedPartial`).
fn opening_root_state(popup: &Strong<DependencyObject>) -> Option<Rc<ContentRootState>> {
    root_state_for_element(popup).or_else(most_recent_root_state)
}

/// `CPopup::Open` (Popup.cpp:396-590).
fn open_popup(popup: &Strong<DependencyObject>) {
    let Some(child) = popup_child(popup) else {
        return;
    };
    let Some(root_state) = opening_root_state(popup) else {
        return;
    };
    let light_dismiss_enabled = is_light_dismiss_enabled(popup);
    let (focused, saved_focus_state) = {
        let focus = root_state.focus_state().borrow();
        (focus.focused_element(), focus.real_focus_state())
    };

    popup.class_data_mut::<PopupState, _>(|state| {
        state.open_root = Some(Rc::downgrade(&root_state));
        state.is_light_dismiss = light_dismiss_enabled;
        state.focus_state_after_closing = FocusState::Unfocused;
        state.saved_focus = None;
        state.saved_focus_state = FocusState::Unfocused;
    });

    crate::popup_root::add_popup(&root_state, popup);

    if light_dismiss_enabled {
        if let Some(focused) = &focused {
            popup.class_data_mut::<PopupState, _>(|state| {
                state.saved_focus = Some(focused.downgrade());
                state.saved_focus_state = saved_focus_state;
            });
        }
        // `FocusSelection::ShouldUpdateFocus(m_pChild, m_savedFocusState)` (FocusSelection.h:18):
        // a pointer focus request is refused when the child's AllowFocusOnInteraction is false.
        let allow = saved_focus_state != FocusState::Pointer
            || focus_properties::allow_focus_on_interaction(&child);
        if allow {
            let movement = FocusMovement::new(
                Some(popup.clone()),
                FocusNavigationDirection::None,
                FocusState::Programmatic,
            );
            let _ = set_focused_element(&root_state, movement);
        }
    }

    if let Some(content) = root_state.root_visual() {
        UIElement::invalidate_measure(&content);
    }
}

/// `CPopup::Close` (Popup.cpp:638-895). `silent` is the tree-leave / root-reset close: no
/// `Closed` event and no focus restore.
fn close_popup(popup: &Strong<DependencyObject>, silent: bool) {
    let closing = popup
        .class_data::<PopupState, _>(|state| state.closing)
        .unwrap_or(false);
    if closing {
        return;
    }
    popup.class_data_mut::<PopupState, _>(|state| state.closing = true);

    let root_state = open_root_state(popup);
    let child = popup_child(popup);
    let (is_light_dismiss, saved_focus, saved_focus_state, focus_state_after_closing) = popup
        .class_data::<PopupState, _>(|state| {
            (
                state.is_light_dismiss,
                state.saved_focus.as_ref().and_then(Weak::upgrade),
                state.saved_focus_state,
                state.focus_state_after_closing,
            )
        })
        .unwrap_or((false, None, FocusState::Unfocused, FocusState::Unfocused));

    if let Some(state) = &root_state {
        crate::popup_root::remove_popup(state, popup);
    }
    if let Some(child) = &child
        && live_tree::is_live(child)
    {
        live_tree::leave(child);
    }
    popup.class_data_mut::<PopupState, _>(|state| {
        state.open_root = None;
        state.is_light_dismiss = false;
    });

    if !silent && is_light_dismiss
        && let Some(state) = &root_state
    {
        restore_focus_after_close(
            state,
            popup,
            child.as_ref(),
            saved_focus.as_ref(),
            saved_focus_state,
            focus_state_after_closing,
        );
    }

    popup.class_data_mut::<PopupState, _>(|state| {
        state.focus_state_after_closing = FocusState::Unfocused;
        state.saved_focus = None;
        state.saved_focus_state = FocusState::Unfocused;
        state.closing = false;
    });

    if !silent {
        raise_popup_event(popup, EVENT_POPUP_CLOSED);
    }
}

/// The focus-restore half of `CPopup::Close` (Popup.cpp:782-870).
fn restore_focus_after_close(
    root_state: &Rc<ContentRootState>,
    popup: &Strong<DependencyObject>,
    child: Option<&Strong<DependencyObject>>,
    saved_focus: Option<&Strong<DependencyObject>>,
    saved_focus_state: FocusState,
    focus_state_after_closing: FocusState,
) {
    let focused = root_state.focus_state().borrow().focused_element();
    let should_restore = match &focused {
        None => true,
        Some(focused) => {
            focused.ptr_eq(popup)
                || child.is_some_and(|child| is_self_or_ancestor(focused, child))
        }
    };
    if !should_restore {
        return;
    }
    let mut focus_state = focus_state_after_closing;
    if focus_state == FocusState::Unfocused {
        focus_state = saved_focus_state;
        if focus_state == FocusState::Unfocused {
            focus_state = FocusState::Programmatic;
        }
    }
    let mut was_focused = false;
    // #1. Try the previously focused element.
    if let Some(previous) = saved_focus
        && focus_properties::is_focusable(previous)
    {
        let movement = FocusMovement::new(
            Some(previous.clone()),
            FocusNavigationDirection::None,
            focus_state,
        );
        was_focused = set_focused_element(root_state, movement).was_moved;
    }
    // #2. Try the first focusable element of the root.
    if !was_focused
        && let Some(root_visual) = root_state.root_visual()
        && let Some(first) = focus_properties::first_focusable_element(&root_visual)
    {
        let movement = FocusMovement::new(
            Some(first),
            FocusNavigationDirection::None,
            focus_state,
        );
        was_focused = set_focused_element(root_state, movement).was_moved;
    }
    // #3. Clear focus.
    if !was_focused {
        clear_focus(root_state);
    }
}

/// Closes an open popup without raising `Closed` or restoring focus (tree leave, root reset).
pub(crate) fn force_close_silent(popup: &Strong<DependencyObject>) {
    if !is_open(popup) {
        return;
    }
    popup.class_data_mut::<PopupState, _>(|state| state.suppress_events = true);
    let _ = popup.set_value_internal(PropertyIndex(PROP_POPUP_ISOPEN), Value::Bool(false));
    popup.class_data_mut::<PopupState, _>(|state| state.suppress_events = false);
}

/// A popup leaving the live tree closes (`CPopup::LeaveImpl`, Popup.cpp:2758-2809). Called by
/// `live_tree::leave` after the element's live flag is cleared, so the close is silent (no event
/// on a dead element).
pub(crate) fn on_element_leaving(element: &DependencyObject) {
    if !is_popup(element) {
        return;
    }
    let Some(popup) = Weak::from_ref(element).upgrade() else {
        return;
    };
    if is_open(&popup) {
        force_close_silent(&popup);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.Popup`.
pub struct Popup;

impl Popup {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &POPUP_VTABLE
    }

    /// Creates a closed popup with no child.
    pub fn create() -> Strong<DependencyObject> {
        create_popup(TypeIndex(TYPE_POPUP))
    }

    /// `Popup.Child` when it is a `UIElement`.
    pub fn child(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
        popup_child(popup)
    }

    /// Sets `Popup.Child`.
    pub fn set_child(
        popup: &DependencyObject,
        child: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match child {
            Some(child) => Value::Object(child.clone()),
            None => Value::Null,
        };
        popup.set_value(PropertyIndex(PROP_POPUP_CHILD), value)
    }

    /// `Popup.IsOpen`.
    pub fn is_open(popup: &DependencyObject) -> bool {
        is_open(popup)
    }

    /// Sets `Popup.IsOpen`.
    pub fn set_is_open(popup: &DependencyObject, open: bool) -> Result<(), PropertyError> {
        popup.set_value(PropertyIndex(PROP_POPUP_ISOPEN), Value::Bool(open))
    }

    /// `Popup.HorizontalOffset`.
    pub fn horizontal_offset(popup: &DependencyObject) -> f64 {
        match popup.get_value(PropertyIndex(PROP_POPUP_HORIZONTALOFFSET)) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }

    /// Sets `Popup.HorizontalOffset`.
    pub fn set_horizontal_offset(
        popup: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        popup.set_value(PropertyIndex(PROP_POPUP_HORIZONTALOFFSET), Value::F64(value))
    }

    /// `Popup.VerticalOffset`.
    pub fn vertical_offset(popup: &DependencyObject) -> f64 {
        match popup.get_value(PropertyIndex(PROP_POPUP_VERTICALOFFSET)) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }

    /// Sets `Popup.VerticalOffset`.
    pub fn set_vertical_offset(popup: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        popup.set_value(PropertyIndex(PROP_POPUP_VERTICALOFFSET), Value::F64(value))
    }

    /// `Popup.IsLightDismissEnabled`.
    pub fn is_light_dismiss_enabled(popup: &DependencyObject) -> bool {
        is_light_dismiss_enabled(popup)
    }

    /// Sets `Popup.IsLightDismissEnabled`.
    pub fn set_is_light_dismiss_enabled(
        popup: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        popup.set_value(
            PropertyIndex(PROP_POPUP_ISLIGHTDISMISSENABLED),
            Value::Bool(enabled),
        )
    }

    /// `Popup.LightDismissOverlayMode` (`Auto = 0`, `On = 1`, `Off = 2`).
    pub fn light_dismiss_overlay_mode(popup: &DependencyObject) -> i64 {
        match popup.get_value(PropertyIndex(PROP_POPUP_LIGHTDISMISSOVERLAYMODE)) {
            Value::Enum(value) => value,
            _ => 0,
        }
    }

    /// Sets `Popup.LightDismissOverlayMode`.
    pub fn set_light_dismiss_overlay_mode(
        popup: &DependencyObject,
        mode: i64,
    ) -> Result<(), PropertyError> {
        popup.set_value(
            PropertyIndex(PROP_POPUP_LIGHTDISMISSOVERLAYMODE),
            Value::Enum(mode),
        )
    }

    /// Whether the popup currently wants the light-dismiss overlay (`LightDismissOverlayMode`
    /// `On`, a child set and light dismiss enabled); the fill is not drawn (deviation).
    pub fn is_overlay_visible(popup: &DependencyObject) -> bool {
        crate::popup_root::is_overlay_visible(popup)
    }

    /// `LightDismissOverlayMode.On`.
    pub const LIGHT_DISMISS_OVERLAY_ON: i64 = ENUM_LIGHTDISMISSOVERLAYMODE_ON as i64;
}
