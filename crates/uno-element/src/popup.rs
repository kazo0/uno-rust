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
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_HVAlign_UITest.cs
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
//!
//! **Automation.** `OnCreateAutomationPeer` returns a `PopupAutomationPeer`
//! (`popup_automation_peer`), which carries the UIA Window pattern for a light-dismiss popup.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    ENUM_LIGHTDISMISSOVERLAYMODE_ON, EVENT_POPUP_ACTUALPLACEMENTCHANGED, EVENT_POPUP_CLOSED,
    EVENT_POPUP_OPENED, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_POPUP_ACTUALPLACEMENT,
    PROP_POPUP_CHILD, PROP_POPUP_DESIREDPLACEMENT, PROP_POPUP_HORIZONTALOFFSET,
    PROP_POPUP_ISCONSTRAINEDTOROOTBOUNDS, PROP_POPUP_ISLIGHTDISMISSENABLED, PROP_POPUP_ISOPEN,
    PROP_POPUP_LIGHTDISMISSOVERLAYMODE, PROP_POPUP_PLACEMENTTARGET,
    PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS, PROP_POPUP_VERTICALOFFSET, TYPE_POPUP,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{BaseSource, ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{PointF, RectF, SizeF};

use crate::content_control::validate_content;
use crate::content_root::{ContentRootState, most_recent_root_state, root_state_for_element};
use crate::event_manager::raise_direct_event;
use crate::focus_events::{FocusNavigationDirection, FocusState};
use crate::focus_manager::{FocusMovement, clear_focus, set_focused_element};
use crate::focus_properties;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::live_tree;
use crate::ui_element::{UIElement, is_self_or_ancestor, is_ui_element};

mod popup_automation_peer;

pub(crate) static POPUP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_POPUP),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_popup),
    validate_set: Some(popup_validate_set),
    on_property_changed: Some(popup_property_changed),
    for_each_child: Some(popup_for_each_child),
    measure_override: Some(popup_measure),
    arrange_override: Some(popup_arrange),
    on_create_automation_peer: Some(popup_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// Per-popup state (`CPopup` fields, Popup.h:480-650).
#[derive(Default)]
pub(crate) struct PopupState {
    /// The content root this popup is open on, held weakly: the popup root owns the open popup,
    /// the popup must not keep the content root alive.
    open_root: Option<std::rc::Weak<ContentRootState>>,
    /// `CPopup::SetVisualTree`: the visual tree (content root) this popup belongs to, held
    /// weakly like `open_root`. WinUI's `FlyoutBase::Open` gives the popup the placement
    /// target's visual tree before opening it (FlyoutBase_partial.cpp:1329-1337); it is kept
    /// until the next `SetVisualTree`, not cleared on close.
    visual_tree_root: Option<std::rc::Weak<ContentRootState>>,
    /// `m_fIsLightDismiss`: set at open when `IsLightDismissEnabled` was true, cleared on close.
    is_light_dismiss: bool,
    /// `m_pPreviousFocusWeakRef` and `m_savedFocusState`.
    saved_focus: Option<Weak<DependencyObject>>,
    saved_focus_state: FocusState,
    /// `m_focusStateAfterClosing`: set by the light-dismiss path (pointer / Escape) before close.
    focus_state_after_closing: FocusState,
    /// `m_isClosing`: re-entrancy guard for `CPopup::Close`.
    closing: bool,
    /// `Closed` is raised. The close is not complete before that.
    raising_closed: bool,
    /// App code set `IsOpen` to true while the popup closed: it opens when the close is complete.
    reopen: bool,
    /// The popup opens because of `reopen`.
    reopening: bool,
    /// Tree-leave / root-reset close: no `Closed` event and no focus restore.
    suppress_events: bool,
    /// `m_placementAndJustificationCalculated` with `m_calculatedMajorPlacement` and
    /// `m_calculatedJustification`: the placement chosen on the first pass is reused until
    /// `DesiredPlacement`/`PlacementTarget` change or the popup closes (Popup_Partial.cpp:
    /// 1062-1067, 1163-1166, 189-191).
    calculated_placement: Option<(MajorPlacement, PreferredJustification)>,
    /// `m_associatedFlyoutWeakRef` (`CPopup::AssociatedFlyout`, Popup.cpp:3803): the flyout
    /// this popup belongs to, held weakly so the popup does not keep the flyout alive.
    associated_flyout: Option<Weak<DependencyObject>>,
    /// The `ToolTip` whose internal popup this is (`CPopup::m_toolTipOwnerWeakRef`'s sibling
    /// link), held weakly; a popup closed outside `ToolTip.IsOpen` syncs the tooltip.
    associated_tool_tip: Option<Weak<DependencyObject>>,
    /// The control whose template holds this popup (ComboBox, AutoSuggestBox). The popup is placed
    /// against it when it has no `PlacementTarget`; that property holds its value strongly, and the
    /// control holds the popup. WinUI sets no target there either, but computes the offsets in the
    /// control. Its `Popup` has such a weak field (`m_wrOwner`, Popup_Partial.cpp:933-943), which
    /// only `ToolTip` sets.
    owner: Option<Weak<DependencyObject>>,
    /// `SetShouldTakeFocus` (`CoreImports::Popup_SetShouldTakeFocus`, FlyoutBase_partial.cpp:
    /// 1319): whether a light-dismiss popup moves focus to itself on open (default true).
    should_take_focus: bool,
    /// `CPopup::OverlayInputPassThroughElement`: input over this element passes through the
    /// light-dismiss layer (`GetOverlayInputPassThroughElementNoRef`, Popup.cpp:3849-3880).
    overlay_input_pass_through_element: Option<Strong<DependencyObject>>,
    /// `m_fIsContentDialog` (`Popup.IsContentDialog`, Popup.h:198): the popup hosts a
    /// `ContentDialog` (set by `ContentDialog::PreparePopup`).
    is_content_dialog: bool,
}

/// `Popup::MajorPlacementMode` (Popup_Partial.h:18-25).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MajorPlacement {
    Top,
    Bottom,
    Left,
    Right,
}

/// `Popup::PreferredJustification` (Popup_Partial.h:27-35).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreferredJustification {
    HorizontalCenter,
    VerticalCenter,
    Top,
    Bottom,
    Left,
    Right,
}

fn create_popup(type_index: TypeIndex) -> Strong<DependencyObject> {
    let popup = DependencyObject::with_type(type_index, &POPUP_VTABLE);
    popup.set_class_data(PopupState {
        should_take_focus: true,
        ..PopupState::default()
    });
    // D-10: every popup is in-window and constrained to the root bounds. WinUI's
    // `Popup::get_IsConstrainedToRootBoundsImpl` (Popup_Partial.cpp:951-970) reports false only
    // for a windowed popup; the deviation is tracking/deviations/05-19-popups-in-window-only.md.
    let _ = popup.set_value_internal(
        PropertyIndex(PROP_POPUP_ISCONSTRAINEDTOROOTBOUNDS),
        Value::Bool(true),
    );
    popup
}

/// Whether `element` is a `Popup`.
pub(crate) fn is_popup(element: &DependencyObject) -> bool {
    element.type_index() == TypeIndex(TYPE_POPUP)
}

/// `CPopup::AssociatedFlyout` (Popup.cpp:3803): links the popup to the flyout that owns it.
pub(crate) fn set_associated_flyout(
    popup: &DependencyObject,
    flyout: Option<&Strong<DependencyObject>>,
) {
    popup.class_data_mut::<PopupState, _>(|state| {
        state.associated_flyout = flyout.map(|flyout| flyout.downgrade());
    });
}

/// `CPopup::SetVisualTree`: gives the popup the placement target's visual tree so it opens on
/// that content root (WinUI `FlyoutBase::Open`, FlyoutBase_partial.cpp:1329-1337).
pub(crate) fn set_visual_tree_root(popup: &DependencyObject, root_state: &Rc<ContentRootState>) {
    popup.class_data_mut::<PopupState, _>(|state| {
        state.visual_tree_root = Some(Rc::downgrade(root_state));
    });
}

/// The flyout associated with `popup`, if it is still alive.
pub(crate) fn associated_flyout(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
    popup
        .class_data::<PopupState, _>(|state| {
            state.associated_flyout.as_ref().and_then(Weak::upgrade)
        })
        .flatten()
}

/// Links the popup to the `ToolTip` that owns it.
pub(crate) fn set_associated_tool_tip(
    popup: &DependencyObject,
    tooltip: Option<&Strong<DependencyObject>>,
) {
    popup.class_data_mut::<PopupState, _>(|state| {
        state.associated_tool_tip = tooltip.map(Strong::downgrade);
    });
}

/// The tooltip associated with `popup`, if it is still alive.
pub(crate) fn associated_tool_tip(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
    popup
        .class_data::<PopupState, _>(|state| {
            state.associated_tool_tip.as_ref().and_then(Weak::upgrade)
        })
        .flatten()
}

/// The `RequestedTheme` of the nearest element at or above `element` that has one, else
/// `Default` (0). The parent of a popup's child is the popup, whose parent is the element it was
/// put on, so the walk goes on where the popup is declared (FlyoutBase_partial.cpp:1556-1579).
fn nearest_requested_theme(element: Option<Strong<DependencyObject>>) -> i64 {
    std::iter::successors(element, |element| element.parent())
        .map(|element| requested_theme(&element))
        .find(|theme| *theme != 0)
        .unwrap_or(0)
}

fn requested_theme(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME)) {
        Value::Enum(theme) => theme,
        _ => 0,
    }
}

/// Gives `child`, a flyout presenter or a tooltip, and its popup the theme of `owner`
/// (`FlyoutBase::ForwardThemeToPresenter`, FlyoutBase_partial.cpp:1535-1593, and
/// `ToolTip::ForwardOwnerThemePropertyToToolTip`, ToolTip_Partial.cpp:2510-2584). A theme that
/// the app set on `child`, also through a style, stays. `overridden` says that the value on
/// `child` comes from here; the result is its new value. An owner without a requested theme
/// clears the value (WinUI sets `Default`), so that a style set since then applies.
pub(crate) fn forward_requested_theme(
    owner: Option<Strong<DependencyObject>>,
    child: &DependencyObject,
    popup: Option<&Strong<DependencyObject>>,
    mut overridden: bool,
) -> bool {
    let property = PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);
    if !overridden && child.base_value_source(property) != BaseSource::Default {
        return false;
    }
    let theme = nearest_requested_theme(owner);
    if theme != requested_theme(child) {
        overridden = theme != 0;
        let _ = if overridden {
            child.set_value(property, Value::Enum(theme))
        } else {
            child.clear_value(property)
        };
    }
    if let Some(popup) = popup {
        let _ = popup.set_value(property, Value::Enum(theme));
    }
    overridden
}

/// `Popup.SetShouldTakeFocus`: whether the popup moves focus to itself when a light-dismiss
/// popup opens. A flyout sets it from `m_shouldTakeFocus` (`UpdateStateToShowMode`).
pub(crate) fn set_should_take_focus(popup: &DependencyObject, take: bool) {
    popup.class_data_mut::<PopupState, _>(|state| state.should_take_focus = take);
}

/// `Popup.IsContentDialog` (`put_IsContentDialog`, ContentDialog_Partial.cpp:982).
pub(crate) fn set_is_content_dialog(popup: &DependencyObject, value: bool) {
    popup.class_data_mut::<PopupState, _>(|state| state.is_content_dialog = value);
}

/// `CPopup::IsContentDialog` (Popup.h:198).
pub(crate) fn is_content_dialog(popup: &DependencyObject) -> bool {
    popup
        .class_data::<PopupState, _>(|state| state.is_content_dialog)
        .unwrap_or(false)
}

/// The shape of `Popup::SetOwner` (Popup_Partial.cpp:933-943); see [`PopupState`].
pub(crate) fn set_owner(popup: &DependencyObject, owner: &Strong<DependencyObject>) {
    popup.class_data_mut::<PopupState, _>(|state| state.owner = Some(owner.downgrade()));
}

/// The control that [`set_owner`] gave this popup, while it lives.
pub(crate) fn owner(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
    popup.class_data::<PopupState, _>(|state| state.owner.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `CPopup::OverlayInputPassThroughElement` (`GetOverlayInputPassThroughElementNoRef`,
/// Popup.cpp:3849-3880): the element whose input passes through the light-dismiss layer.
pub(crate) fn set_overlay_input_pass_through_element(
    popup: &DependencyObject,
    element: Option<&Strong<DependencyObject>>,
) {
    popup.class_data_mut::<PopupState, _>(|state| {
        state.overlay_input_pass_through_element = element.cloned();
    });
}

/// The popup's `OverlayInputPassThroughElement`, if set.
pub(crate) fn overlay_input_pass_through_element(
    popup: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    popup
        .class_data::<PopupState, _>(|state| state.overlay_input_pass_through_element.clone())
        .flatten()
}

/// `CPopup::OnClosing` (Popup.cpp:3579-3591): gives an associated flyout a chance to cancel the
/// close. Returns whether the close was cancelled.
pub(crate) fn on_closing(popup: &DependencyObject) -> bool {
    associated_flyout(popup).is_some_and(|flyout| crate::flyout_base::on_popup_closing(&flyout))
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

/// Whether the popup's child is leaving the tree now (`m_isClosing`), or `Closed` is raised. `IsOpen`
/// may be true already.
pub(crate) fn is_closing(popup: &DependencyObject) -> bool {
    popup
        .class_data::<PopupState, _>(|state| state.closing || state.raising_closed)
        .unwrap_or(false)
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

/// `set_open(popup, true)` that does not wait for the end of the popup's `Closed` event. For the
/// ComboBox: it uses the list right after the call, and it limits the reopens itself.
pub(crate) fn open_at_once(popup: &Strong<DependencyObject>) {
    popup.class_data_mut::<PopupState, _>(|state| state.raising_closed = false);
    set_open(popup, true);
}

pub(crate) fn set_focus_state_after_closing(popup: &DependencyObject, state: FocusState) {
    popup.class_data_mut::<PopupState, _>(|s| s.focus_state_after_closing = state);
}

/// How the popup was closed: `Pointer` or `Keyboard` after a light dismiss, else `Unfocused`. It
/// stays readable for `Closed` handlers until the popup opens again.
pub(crate) fn focus_state_after_closing(popup: &DependencyObject) -> FocusState {
    popup
        .class_data::<PopupState, _>(|state| state.focus_state_after_closing)
        .unwrap_or_default()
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
    validate_content(object, property, PropertyIndex(PROP_POPUP_CHILD), value)?;
    // `CPopup::Open` (Popup.cpp:396-419): a popup with no parent and no XamlRoot has no popup
    // root to open on; WinUI fails with `ERROR_POPUP_XAMLROOT_NOT_SET` and IsOpen stays false.
    if property == PropertyIndex(PROP_POPUP_ISOPEN)
        && matches!(value, Value::Bool(true))
        && !is_open(object)
        && opening_root_state_for(object).is_none()
    {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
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
            // The child's edits are committed while it leaves, and WinUI raises their events after
            // the close. So what a handler does with `IsOpen` waits for the end of the close, also in
            // `Closed`, which WinUI raises later too: handlers of `Closed` and `Opened` that open and
            // close the popup in turn would nest without an end.
            let waits = object
                .class_data_mut::<PopupState, _>(|state| {
                    let waits = state.closing || state.raising_closed || state.reopen;
                    if waits {
                        state.reopen = new_open;
                    }
                    waits
                })
                .unwrap_or(false);
            if waits {
                return;
            }
            if new_open {
                finish_open(&popup, suppress);
            } else {
                close_popup(&popup, suppress);
                if let Some(flyout) = associated_flyout(&popup) {
                    crate::flyout_base::on_popup_closed(&flyout, suppress);
                }
                if let Some(tooltip) = associated_tool_tip(&popup) {
                    crate::tool_tip::on_popup_closed(&tooltip);
                }
                reopen_after_close(&popup, suppress);
            }
        }
        PROP_POPUP_CHILD => popup_child_changed(&popup, change),
        PROP_POPUP_HORIZONTALOFFSET | PROP_POPUP_VERTICALOFFSET if is_open(&popup) => {
            invalidate_popup_layout(&popup);
        }
        // `Popup::OnPropertyChanged2` (Popup_Partial.cpp:190-262): either property invalidates
        // the cached placement and re-runs placement.
        PROP_POPUP_DESIREDPLACEMENT | PROP_POPUP_PLACEMENTTARGET => {
            popup.class_data_mut::<PopupState, _>(|state| state.calculated_placement = None);
            if is_open(&popup) {
                invalidate_popup_layout(&popup);
            }
        }
        // D-10: `ShouldConstrainToRootBounds` is accepted and has no effect;
        // `IsConstrainedToRootBounds` stays true (deviation 05-19-popups-in-window-only).
        PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS => {}
        _ => {}
    }
}

/// Opens the popup after `IsOpen` became true.
fn finish_open(popup: &Strong<DependencyObject>, suppress: bool) {
    open_popup(popup);
    if !is_open(popup) {
        return;
    }
    if !suppress {
        raise_popup_event(popup, EVENT_POPUP_OPENED);
    }
    // A handler may have closed the popup, and the flyout heard that already.
    if is_open(popup)
        && let Some(flyout) = associated_flyout(popup)
    {
        crate::flyout_base::on_popup_opened(&flyout);
    }
}

/// Opens the popup when app code asked for it during the close that is complete now. `IsOpen` goes
/// back to false when the popup left with its tree (`silent`), and when it closed while it opened
/// for this reason, because handlers that open and close it in turn would never end.
fn reopen_after_close(popup: &Strong<DependencyObject>, silent: bool) {
    let (reopen, reopening) = popup
        .class_data::<PopupState, _>(|state| (state.reopen, state.reopening))
        .unwrap_or_default();
    if !reopen {
        return;
    }
    if silent || reopening || opening_root_state(popup).is_none() {
        // `reopen` is still set, so this only clears it.
        let _ = popup.set_value_internal(PropertyIndex(PROP_POPUP_ISOPEN), Value::Bool(false));
        return;
    }
    popup.class_data_mut::<PopupState, _>(|state| {
        state.reopen = false;
        state.reopening = true;
    });
    finish_open(popup, false);
    popup.class_data_mut::<PopupState, _>(|state| state.reopening = false);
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
        // App code that ran while it left may have set it again.
        if popup_child(popup).is_none_or(|child| !child.ptr_eq(old)) {
            old.set_parent(None);
        }
    }
    // App code may have set another child since, which has its place already.
    if popup.get_value(change.property) != change.new_value {
        return;
    }
    if let Some(new) = &new
        && new.parent().is_none_or(|parent| parent.ptr_eq(popup))
    {
        new.set_parent(Some(popup));
    }
    // While it closes, `IsOpen` may be true for the time after the close.
    let closed = popup
        .class_data::<PopupState, _>(|state| state.closing || state.reopen)
        .unwrap_or(false);
    if is_open(popup) && !closed {
        if let Some(new) = &new
            && !live_tree::is_live(new)
        {
            live_tree::enter(new);
            let _ = crate::event_manager::request_raise_loaded_on_next_tick();
        }
        // The popup root enumerates the open popups' children, and is not the child's parent.
        if let Some(popup_root) = open_root_state(popup).and_then(|state| state.popup_root()) {
            uno_props::visual_sync::mark_self(&popup_root);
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

/// The content root a popup opening now belongs to: its live tree's root, then the visual tree
/// `SetVisualTree` assigned (WinUI `FlyoutBase::Open`), else the most recent content root
/// (Uno's `Unsafe_IslandsIncompatible_CoreWindowContentRoot` fallback, `Popup.Base.cs`
/// `OnIsOpenChangedPartial`, kept for parentless standalone popups).
fn opening_root_state_for(popup: &DependencyObject) -> Option<Rc<ContentRootState>> {
    root_state_for_element(popup)
        .or_else(|| {
            popup
                .class_data::<PopupState, _>(|state| {
                    state.visual_tree_root.as_ref().and_then(std::rc::Weak::upgrade)
                })
                .flatten()
        })
        .or_else(most_recent_root_state)
}

fn opening_root_state(popup: &Strong<DependencyObject>) -> Option<Rc<ContentRootState>> {
    opening_root_state_for(popup)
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
        state.calculated_placement = None;
    });

    crate::popup_root::add_popup(&root_state, popup);
    // A handler of its theme walk may have closed the popup.
    if !is_open(popup) {
        return;
    }

    if light_dismiss_enabled {
        if let Some(focused) = &focused {
            popup.class_data_mut::<PopupState, _>(|state| {
                state.saved_focus = Some(focused.downgrade());
                state.saved_focus_state = saved_focus_state;
            });
        }
        // `CoreImports::Popup_SetShouldTakeFocus`: a flyout in Transient mode opens without
        // taking focus.
        let should_take_focus = popup
            .class_data::<PopupState, _>(|state| state.should_take_focus)
            .unwrap_or(true);
        // `FocusSelection::ShouldUpdateFocus(m_pChild, m_savedFocusState)` (FocusSelection.h:18):
        // a pointer focus request is refused when the child's AllowFocusOnInteraction is false.
        let allow = should_take_focus
            && (saved_focus_state != FocusState::Pointer
                || focus_properties::allow_focus_on_interaction(&child));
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
        state.saved_focus = None;
        state.saved_focus_state = FocusState::Unfocused;
        state.closing = false;
        state.should_take_focus = true;
        state.overlay_input_pass_through_element = None;
        // `Popup::OnPropertyChanged2` (Popup_Partial.cpp:189-191): closing invalidates the
        // calculated placement and justification.
        state.calculated_placement = None;
    });

    if !silent {
        popup.class_data_mut::<PopupState, _>(|state| state.raising_closed = true);
        raise_popup_event(popup, EVENT_POPUP_CLOSED);
        popup.class_data_mut::<PopupState, _>(|state| state.raising_closed = false);
    }
}

/// Whether `element` is in a popup that is closing and gives the focus back itself. WinUI leaves
/// the focus inside such a popup while its child leaves the tree, because the next focusable
/// element is found in the popup too (focusmgr.cpp:2820-2825), so that `CPopup::Close` can still
/// see that the focus was in the popup.
pub(crate) fn gives_focus_back(element: &DependencyObject) -> bool {
    std::iter::successors(element.parent(), |element| element.parent()).any(|element| {
        element
            .class_data::<PopupState, _>(|state| {
                state.closing && state.is_light_dismiss && !state.suppress_events
            })
            .unwrap_or(false)
    })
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

    /// `PopupPlacementMode.Auto` (0).
    pub const PLACEMENT_AUTO: i64 = 0;
    /// `PopupPlacementMode.Top` (1).
    pub const PLACEMENT_TOP: i64 = 1;
    /// `PopupPlacementMode.Bottom` (2).
    pub const PLACEMENT_BOTTOM: i64 = 2;
    /// `PopupPlacementMode.Left` (3).
    pub const PLACEMENT_LEFT: i64 = 3;
    /// `PopupPlacementMode.Right` (4).
    pub const PLACEMENT_RIGHT: i64 = 4;
    /// `PopupPlacementMode.TopEdgeAlignedLeft` (5).
    pub const PLACEMENT_TOP_EDGE_ALIGNED_LEFT: i64 = 5;
    /// `PopupPlacementMode.TopEdgeAlignedRight` (6).
    pub const PLACEMENT_TOP_EDGE_ALIGNED_RIGHT: i64 = 6;
    /// `PopupPlacementMode.BottomEdgeAlignedLeft` (7).
    pub const PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT: i64 = 7;
    /// `PopupPlacementMode.BottomEdgeAlignedRight` (8).
    pub const PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT: i64 = 8;
    /// `PopupPlacementMode.LeftEdgeAlignedTop` (9).
    pub const PLACEMENT_LEFT_EDGE_ALIGNED_TOP: i64 = 9;
    /// `PopupPlacementMode.LeftEdgeAlignedBottom` (10).
    pub const PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM: i64 = 10;
    /// `PopupPlacementMode.RightEdgeAlignedTop` (11).
    pub const PLACEMENT_RIGHT_EDGE_ALIGNED_TOP: i64 = 11;
    /// `PopupPlacementMode.RightEdgeAlignedBottom` (12).
    pub const PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM: i64 = 12;

    /// `Popup.PlacementTarget`.
    pub fn placement_target(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match popup.get_value(PropertyIndex(PROP_POPUP_PLACEMENTTARGET)) {
            Value::Object(target) if is_ui_element(&target) => Some(target),
            _ => None,
        }
    }

    /// Sets `Popup.PlacementTarget`.
    pub fn set_placement_target(
        popup: &DependencyObject,
        target: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match target {
            Some(target) => Value::Object(target.clone()),
            None => Value::Null,
        };
        popup.set_value(PropertyIndex(PROP_POPUP_PLACEMENTTARGET), value)
    }

    /// `Popup.DesiredPlacement` (`PopupPlacementMode`, default `Auto` = 0).
    pub fn desired_placement(popup: &DependencyObject) -> i64 {
        match popup.get_value(PropertyIndex(PROP_POPUP_DESIREDPLACEMENT)) {
            Value::Enum(value) => value,
            _ => Self::PLACEMENT_AUTO,
        }
    }

    /// Sets `Popup.DesiredPlacement`.
    pub fn set_desired_placement(
        popup: &DependencyObject,
        placement: i64,
    ) -> Result<(), PropertyError> {
        popup.set_value(
            PropertyIndex(PROP_POPUP_DESIREDPLACEMENT),
            Value::Enum(placement),
        )
    }

    /// `Popup.ActualPlacement` (read-only; written by the placement pass).
    pub fn actual_placement(popup: &DependencyObject) -> i64 {
        match popup.get_value(PropertyIndex(PROP_POPUP_ACTUALPLACEMENT)) {
            Value::Enum(value) => value,
            _ => Self::PLACEMENT_AUTO,
        }
    }

    /// `Popup.ShouldConstrainToRootBounds` (default true; D-10: accepted, no effect).
    pub fn should_constrain_to_root_bounds(popup: &DependencyObject) -> bool {
        prop_bool(popup, PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS)
    }

    /// Sets `Popup.ShouldConstrainToRootBounds`.
    pub fn set_should_constrain_to_root_bounds(
        popup: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        popup.set_value(
            PropertyIndex(PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS),
            Value::Bool(value),
        )
    }

    /// `Popup.IsConstrainedToRootBounds` (D-10: always true in this port).
    pub fn is_constrained_to_root_bounds(popup: &DependencyObject) -> bool {
        prop_bool(popup, PROP_POPUP_ISCONSTRAINEDTOROOTBOUNDS)
    }
}

/// `CPopup::OnKeyDown` -> `ClosePopupOnKeyEventIfNecessary` (Popup.cpp:3435-3445, 3558-3578):
/// Escape raised on the popup is handled and closes it. `CPopup::OnClosing`'s flyout cancel
/// hook (Popup.cpp:3579-3595) arrives with FlyoutBase (plan 05-20).
pub(crate) fn handle_escape_key_down(popup: &Strong<DependencyObject>) -> bool {
    if !is_popup(popup) {
        return false;
    }
    if is_open(popup) {
        // `CPopup::ClosePopupOnKeyEventIfNecessary` (Popup.cpp:3558-3577): Escape is handled
        // even when an associated flyout cancels the close.
        if on_closing(popup) {
            return true;
        }
        set_focus_state_after_closing(popup, FocusState::Keyboard);
        set_open(popup, false);
    }
    true
}

/// The result of one placement pass (`Popup::SetPositionFromPlacement`,
/// Popup_Partial.cpp:975-1310).
pub(crate) struct PlacementOutcome {
    /// The child's root-space position (before `HorizontalOffset`/`VerticalOffset`) when the
    /// popup is placed against its `PlacementTarget`; `None` when the popup places from its own
    /// location plus its offsets (`DesiredPlacement` Auto, no target, or the child has no size).
    pub(crate) position: Option<PointF>,
    /// `ActualPlacement` after the pass: the calculated placement, or `DesiredPlacement` when no
    /// placement was computed.
    pub(crate) actual_placement: i64,
}

fn placement_target(popup: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match popup.get_value(PropertyIndex(PROP_POPUP_PLACEMENTTARGET)) {
        Value::Object(target) if is_ui_element(&target) => Some(target),
        _ => owner(popup),
    }
}

fn flow_direction_rtl(popup: &DependencyObject) -> bool {
    matches!(
        popup.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    )
}

/// The target's root-space bounds (`CFrameworkElement::GetGlobalBoundsLogical` with
/// `ignoreClipping = TRUE`, Popup_Partial.cpp:1035-1049): the axis-aligned box of the target's
/// rendered size transformed to the tree root.
fn element_root_bounds(element: &Strong<DependencyObject>) -> RectF {
    let render = UIElement::render_size(element);
    let desired = UIElement::desired_size(element);
    let width = if render.width > 0.0 {
        render.width
    } else {
        desired.width
    };
    let height = if render.height > 0.0 {
        render.height
    } else {
        desired.height
    };
    let matrix = UIElement::transform_to_visual(element, None);
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in [
        (0.0, 0.0),
        (f64::from(width), 0.0),
        (0.0, f64::from(height)),
        (f64::from(width), f64::from(height)),
    ] {
        let x = matrix.m11 * px + matrix.m21 * py + matrix.offset_x;
        let y = matrix.m12 * px + matrix.m22 * py + matrix.offset_y;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    RectF {
        x: min_x as f32,
        y: min_y as f32,
        width: (max_x - min_x) as f32,
        height: (max_y - min_y) as f32,
    }
}

/// `Popup::GetMajorPlacementFromPlacement` (Popup_Partial.cpp:1465-1505). `None` for an
/// unsupported value (`Auto` or outside the enum).
fn major_placement_from(placement: i64, rtl: bool) -> Option<MajorPlacement> {
    match placement {
        Popup::PLACEMENT_TOP
        | Popup::PLACEMENT_TOP_EDGE_ALIGNED_LEFT
        | Popup::PLACEMENT_TOP_EDGE_ALIGNED_RIGHT => Some(MajorPlacement::Top),
        Popup::PLACEMENT_BOTTOM
        | Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT
        | Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT => Some(MajorPlacement::Bottom),
        Popup::PLACEMENT_LEFT
        | Popup::PLACEMENT_LEFT_EDGE_ALIGNED_TOP
        | Popup::PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM => Some(if rtl {
            MajorPlacement::Right
        } else {
            MajorPlacement::Left
        }),
        Popup::PLACEMENT_RIGHT
        | Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_TOP
        | Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM => Some(if rtl {
            MajorPlacement::Left
        } else {
            MajorPlacement::Right
        }),
        _ => None,
    }
}

/// `Popup::GetJustificationFromPlacement` (Popup_Partial.cpp:1507-1549).
fn justification_from(placement: i64, rtl: bool) -> Option<PreferredJustification> {
    match placement {
        Popup::PLACEMENT_TOP | Popup::PLACEMENT_BOTTOM => {
            Some(PreferredJustification::HorizontalCenter)
        }
        Popup::PLACEMENT_LEFT | Popup::PLACEMENT_RIGHT => {
            Some(PreferredJustification::VerticalCenter)
        }
        Popup::PLACEMENT_TOP_EDGE_ALIGNED_LEFT | Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT => {
            Some(if rtl {
                PreferredJustification::Right
            } else {
                PreferredJustification::Left
            })
        }
        Popup::PLACEMENT_TOP_EDGE_ALIGNED_RIGHT | Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT => {
            Some(if rtl {
                PreferredJustification::Left
            } else {
                PreferredJustification::Right
            })
        }
        Popup::PLACEMENT_LEFT_EDGE_ALIGNED_TOP | Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_TOP => {
            Some(PreferredJustification::Top)
        }
        Popup::PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM
        | Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM => Some(PreferredJustification::Bottom),
        _ => None,
    }
}

/// `Popup::SetPositionFromMajorPlacementAndJustification` (Popup_Partial.cpp:1334-1386).
fn position_from_placement(
    child_size: SizeF,
    target_bounds: RectF,
    rtl: bool,
    major: MajorPlacement,
    justification: PreferredJustification,
) -> PointF {
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    match major {
        MajorPlacement::Top => y = target_bounds.y - child_size.height,
        MajorPlacement::Bottom => y = target_bounds.y + target_bounds.height,
        MajorPlacement::Left => x = target_bounds.x - child_size.width,
        MajorPlacement::Right => x = target_bounds.x + target_bounds.width,
    }
    match justification {
        PreferredJustification::HorizontalCenter => {
            x = target_bounds.x + target_bounds.width / 2.0 - child_size.width / 2.0;
        }
        PreferredJustification::Left => x = target_bounds.x,
        PreferredJustification::Right => {
            x = target_bounds.x + target_bounds.width - child_size.width;
        }
        PreferredJustification::VerticalCenter => {
            y = target_bounds.y + target_bounds.height / 2.0 - child_size.height / 2.0;
        }
        PreferredJustification::Top => y = target_bounds.y,
        PreferredJustification::Bottom => {
            y = target_bounds.y + target_bounds.height - child_size.height;
        }
    }
    // RTL positions the top-right corner of the popup (Popup_Partial.cpp:1380-1384).
    if rtl {
        x += child_size.width;
    }
    PointF { x, y }
}

/// `Popup::FlipMajorPlacementAndJustificationIfOutOfBounds` (Popup_Partial.cpp:1388-1463).
fn flip_if_out_of_bounds(
    major: &mut MajorPlacement,
    justification: &mut PreferredJustification,
    position: PointF,
    child_size: SizeF,
    available: RectF,
) -> bool {
    let mut changed = false;
    if position.x + child_size.width > available.x + available.width {
        if *major == MajorPlacement::Right {
            *major = MajorPlacement::Left;
            changed = true;
        }
        if *justification == PreferredJustification::Left {
            *justification = PreferredJustification::Right;
            changed = true;
        }
    } else if position.x < available.x {
        if *major == MajorPlacement::Left {
            *major = MajorPlacement::Right;
            changed = true;
        }
        if *justification == PreferredJustification::Right {
            *justification = PreferredJustification::Left;
            changed = true;
        }
    }
    if position.y < available.y {
        if *major == MajorPlacement::Top {
            *major = MajorPlacement::Bottom;
            changed = true;
        }
        if *justification == PreferredJustification::Bottom {
            *justification = PreferredJustification::Top;
            changed = true;
        }
    } else if position.y + child_size.height > available.y + available.height {
        if *major == MajorPlacement::Bottom {
            *major = MajorPlacement::Top;
            changed = true;
        }
        if *justification == PreferredJustification::Top {
            *justification = PreferredJustification::Bottom;
            changed = true;
        }
    }
    changed
}

/// `Popup::GetPlacementFromMajorPlacementAndJustification` (Popup_Partial.cpp:1551-1679).
fn placement_from(
    major: MajorPlacement,
    justification: PreferredJustification,
    rtl: bool,
) -> i64 {
    match major {
        MajorPlacement::Top => match justification {
            PreferredJustification::HorizontalCenter => Popup::PLACEMENT_TOP,
            PreferredJustification::Left => {
                if rtl {
                    Popup::PLACEMENT_TOP_EDGE_ALIGNED_RIGHT
                } else {
                    Popup::PLACEMENT_TOP_EDGE_ALIGNED_LEFT
                }
            }
            PreferredJustification::Right => {
                if rtl {
                    Popup::PLACEMENT_TOP_EDGE_ALIGNED_LEFT
                } else {
                    Popup::PLACEMENT_TOP_EDGE_ALIGNED_RIGHT
                }
            }
            _ => Popup::PLACEMENT_AUTO,
        },
        MajorPlacement::Bottom => match justification {
            PreferredJustification::HorizontalCenter => Popup::PLACEMENT_BOTTOM,
            PreferredJustification::Left => {
                if rtl {
                    Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT
                } else {
                    Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT
                }
            }
            PreferredJustification::Right => {
                if rtl {
                    Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT
                } else {
                    Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT
                }
            }
            _ => Popup::PLACEMENT_AUTO,
        },
        MajorPlacement::Left => {
            let edge_aligned_top = if rtl {
                Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_TOP
            } else {
                Popup::PLACEMENT_LEFT_EDGE_ALIGNED_TOP
            };
            let edge_aligned_bottom = if rtl {
                Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM
            } else {
                Popup::PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM
            };
            let centered = if rtl {
                Popup::PLACEMENT_RIGHT
            } else {
                Popup::PLACEMENT_LEFT
            };
            match justification {
                PreferredJustification::VerticalCenter => centered,
                PreferredJustification::Top => edge_aligned_top,
                PreferredJustification::Bottom => edge_aligned_bottom,
                _ => Popup::PLACEMENT_AUTO,
            }
        }
        MajorPlacement::Right => {
            let edge_aligned_top = if rtl {
                Popup::PLACEMENT_LEFT_EDGE_ALIGNED_TOP
            } else {
                Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_TOP
            };
            let edge_aligned_bottom = if rtl {
                Popup::PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM
            } else {
                Popup::PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM
            };
            let centered = if rtl {
                Popup::PLACEMENT_LEFT
            } else {
                Popup::PLACEMENT_RIGHT
            };
            match justification {
                PreferredJustification::VerticalCenter => centered,
                PreferredJustification::Top => edge_aligned_top,
                PreferredJustification::Bottom => edge_aligned_bottom,
                _ => Popup::PLACEMENT_AUTO,
            }
        }
    }
}

/// `Popup::SetPositionFromPlacement` (Popup_Partial.cpp:975-1310): computes the child's
/// root-space position from `PlacementTarget` and `DesiredPlacement`, flips when the preferred
/// side does not fit in the root bounds (`FlyoutBase::CalculateAvailableWindowRect` with the
/// in-window content bounds: `(0, 0, root size)`), and returns the `ActualPlacement`.
pub(crate) fn calculate_placement(
    popup: &DependencyObject,
    child_size: SizeF,
    root_size: SizeF,
) -> PlacementOutcome {
    let desired = match popup.get_value(PropertyIndex(PROP_POPUP_DESIREDPLACEMENT)) {
        Value::Enum(value) => value,
        _ => Popup::PLACEMENT_AUTO,
    };
    let mut actual = desired;
    let mut position = None;

    let inputs_finite = child_size.width.is_finite()
        && child_size.height.is_finite()
        && root_size.width.is_finite()
        && root_size.height.is_finite()
        && root_size.width > 0.0
        && root_size.height > 0.0;

    if is_open(popup)
        && inputs_finite
        && child_size.width > 0.0
        && child_size.height > 0.0
        && desired != Popup::PLACEMENT_AUTO
        && let Some(target) = placement_target(popup)
    {
        let rtl = flow_direction_rtl(popup);
        let target_bounds = element_root_bounds(&target);
        let target_finite = target_bounds.x.is_finite()
            && target_bounds.y.is_finite()
            && target_bounds.width.is_finite()
            && target_bounds.height.is_finite();
        let derived = major_placement_from(desired, rtl)
            .zip(justification_from(desired, rtl));
        if target_finite && let Some((derived_major, derived_justification)) = derived {
            let available = RectF {
                x: 0.0,
                y: 0.0,
                width: root_size.width,
                height: root_size.height,
            };
            let cached = popup
                .class_data::<PopupState, _>(|state| state.calculated_placement)
                .flatten();
            let (major, justification, pos) = match cached {
                Some((major, justification)) => {
                    // `m_placementAndJustificationCalculated`: the chosen placement is reused
                    // and only checked for bounds; the flip does not change the reported
                    // placement (Popup_Partial.cpp:1062-1096).
                    let pos =
                        position_from_placement(child_size, target_bounds, rtl, major, justification);
                    let (mut dummy_major, mut dummy_justification) = (major, justification);
                    flip_if_out_of_bounds(
                        &mut dummy_major,
                        &mut dummy_justification,
                        pos,
                        child_size,
                        available,
                    );
                    (major, justification, pos)
                }
                None => {
                    let (mut major, mut justification) = (derived_major, derived_justification);
                    let mut pos = position_from_placement(
                        child_size,
                        target_bounds,
                        rtl,
                        major,
                        justification,
                    );
                    let changed = flip_if_out_of_bounds(
                        &mut major,
                        &mut justification,
                        pos,
                        child_size,
                        available,
                    );
                    if changed {
                        pos = position_from_placement(
                            child_size,
                            target_bounds,
                            rtl,
                            major,
                            justification,
                        );
                        // WinUI re-checks bounds after flipping and may move a placement target
                        // that is itself in an absolute popup (Popup_Partial.cpp:1141-1245); the
                        // parent-popup adjustment is not ported. The position is not recomputed
                        // after this second flip, as in Popup_Partial.cpp:1148-1160.
                        flip_if_out_of_bounds(
                            &mut major,
                            &mut justification,
                            pos,
                            child_size,
                            available,
                        );
                    }
                    popup.class_data_mut::<PopupState, _>(|state| {
                        state.calculated_placement = Some((major, justification));
                    });
                    (major, justification, pos)
                }
            };
            actual = placement_from(major, justification, rtl);
            if pos.x.is_finite() && pos.y.is_finite() {
                position = Some(pos);
            }
        }
    }

    PlacementOutcome {
        position,
        actual_placement: actual,
    }
}

/// Updates `Popup.ActualPlacement` and raises `ActualPlacementChanged` when it changed
/// (Popup_Partial.cpp:1286-1305). Runs after the placement pass; no borrow is held.
pub(crate) fn apply_actual_placement(popup: &Strong<DependencyObject>, actual: i64) {
    let current = match popup.get_value(PropertyIndex(PROP_POPUP_ACTUALPLACEMENT)) {
        Value::Enum(value) => value,
        _ => Popup::PLACEMENT_AUTO,
    };
    if current == actual {
        return;
    }
    let _ = popup.set_value_internal(
        PropertyIndex(PROP_POPUP_ACTUALPLACEMENT),
        Value::Enum(actual),
    );
    if is_open(popup) {
        raise_popup_event(popup, EVENT_POPUP_ACTUALPLACEMENTCHANGED);
    }
}
