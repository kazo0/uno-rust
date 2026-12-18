//! `PopupRoot`: the per-content-root layer that hosts open popups above the main content
//! (TREE-08, D-09, D-10). Internal: not an API-model type, never exposed publicly.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Popup.cpp (CPopupRoot)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PopupRoot_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Popup/PopupRoot.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Popup/PopupRoot.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs
//!
//! WinUI's `CPopupRoot` keeps a list of open popups in opening order (`m_pOpenPopups`, most
//! recent at the head), measures and arranges each popup's child at the popup's offsets,
//! hit-tests the open popups most-recent-first, and acts as the light-dismiss layer: while a
//! light-dismiss popup is open the popup root itself is hit across the root, and a press whose
//! original source is the popup root closes the topmost light-dismiss popup and is marked
//! handled (`CPopupRoot::OnPointerPressed`, Popup.cpp:5139-5152; `HitTestLocalInternalImpl`,
//! Popup.cpp:4958-4985). In this port the popup root is an internal element owned by each
//! `ContentRoot`; its visual sits between the main content visual and the focus overlay
//! (`composition_target.rs`), and its open list holds strong references to the popups (WinUI's
//! AddRef on open) while the popup holds only a weak reference to its content root, so a
//! dropped root frees its popups.
//!
//! **Light-dismiss overlay fill (D-11).** `LightDismissOverlayMode` is stored and its input
//! behaviour applies; the overlay rectangle's themed fill is not drawn until theme-resource
//! lookup is available to Phase 5 code — see
//! `tracking/deviations/05-19-light-dismiss-overlay-fill.md`.

use uno_base::{ObjFlags, Strong};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_POPUP_HORIZONTALOFFSET, PROP_POPUP_VERTICALOFFSET, TYPE_UIELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{PointF, RectF, SizeF};

use crate::content_root::{ContentRoot, ContentRootState};
use crate::focus_events::FocusState;
use crate::live_tree;
use crate::popup;
use crate::content_root::rasterization_scale_for;
use crate::ui_element::{
    UI_ELEMENT_VTABLE, UIElement, layout_round_value, use_layout_rounding,
};

/// The popup root's class vtable (internal; typed as `UIElement` so the hit-test and visual
/// machinery treats it as an element, but not registered for activation).
pub(crate) static POPUP_ROOT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    base: Some(&UI_ELEMENT_VTABLE),
    create: Some(create_popup_root),
    for_each_child: Some(popup_root_for_each_child),
    ..ClassVTable::EMPTY
};

/// Per-root popup-root state: the open popups in opening order (last = most recent, matching
/// WinUI's most-recent-at-head list read in reverse).
#[derive(Default)]
pub(crate) struct PopupRootState {
    open_popups: Vec<Strong<DependencyObject>>,
}

fn create_popup_root(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &POPUP_ROOT_VTABLE)
}

/// The popup root's tree children: each open popup's `Child`, in opening order (oldest first).
/// Used by the visual sync and the render-recording walk; the live tree never walks the popup
/// root itself.
fn popup_root_for_each_child(element: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
    let children: Vec<Strong<DependencyObject>> = element
        .class_data::<PopupRootState, _>(|state| {
            state
                .open_popups
                .iter()
                .filter_map(|popup| popup::popup_child(popup))
                .collect()
        })
        .unwrap_or_default();
    for child in &children {
        f(child);
    }
}

/// Whether `element` is a popup root.
pub(crate) fn is_popup_root(element: &DependencyObject) -> bool {
    element.class_data::<PopupRootState, _>(|_| ()).is_some()
}

/// Returns the content root's popup root, creating it on first use.
pub(crate) fn ensure_popup_root(state: &ContentRootState) -> Strong<DependencyObject> {
    if let Some(existing) = state.popup_root() {
        return existing;
    }
    let root = create_popup_root(TypeIndex(TYPE_UIELEMENT));
    root.set_class_data(PopupRootState::default());
    // The popup root is a root of the tree (WinUI's PopupRoot is a sibling of the root
    // visual), so it has no parent; mark it live so pointer routing accepts it as a target.
    root.header().set_flag(ObjFlags::IN_LIVE_TREE);
    state.set_popup_root(root.clone());
    root
}

/// The open popups of `state`, in opening order (oldest first; the last is the topmost).
pub(crate) fn open_popups(state: &ContentRootState) -> Vec<Strong<DependencyObject>> {
    let Some(root) = state.popup_root() else {
        return Vec::new();
    };
    root.class_data::<PopupRootState, _>(|s| s.open_popups.clone())
        .unwrap_or_default()
}

/// Registers `popup` as open on its content root's popup root: moves it to the top of the open
/// list (re-opening a popup moves it to the top, Popup.cpp:4181-4210) and enters its child into
/// the live tree (WinUI's `CPopupRoot::AddChild` of the popup's child, Popup.cpp:478-490).
pub(crate) fn add_popup(state: &ContentRootState, popup: &Strong<DependencyObject>) {
    let root = ensure_popup_root(state);
    root.class_data_mut::<PopupRootState, _>(|s| {
        s.open_popups.retain(|open| !open.ptr_eq(popup));
        s.open_popups.push(popup.clone());
    });
    if let Some(child) = popup::popup_child(popup) {
        if !live_tree::is_live(&child) {
            live_tree::enter(&child);
            let _ = crate::event_manager::request_raise_loaded_on_next_tick();
        }
        UIElement::invalidate_measure(&child);
    }
}

/// Removes `popup` from the open list (`CPopupRoot::RemoveFromOpenPopupList`, Popup.cpp:4332).
pub(crate) fn remove_popup(state: &ContentRootState, popup: &Strong<DependencyObject>) {
    let Some(root) = state.popup_root() else {
        return;
    };
    root.class_data_mut::<PopupRootState, _>(|s| {
        s.open_popups.retain(|open| !open.ptr_eq(popup));
    });
}

/// The most recently opened popup that is light-dismiss enabled (`CPopupRoot::GetTopmostPopup`
/// with `LightDismissOnly`, Popup.cpp:5170-5192).
pub(crate) fn topmost_light_dismiss(state: &ContentRootState) -> Option<Strong<DependencyObject>> {
    open_popups(state)
        .into_iter()
        .rev()
        .find(|popup| popup::is_light_dismiss(popup) && popup::is_open(popup))
}

/// `CPopupRoot::CloseTopmostPopup` (Popup.cpp:5112-5138): closes the topmost light-dismiss popup
/// with the focus state to apply after closing. Returns whether a popup was closed.
///
/// `CPopup::OnClosing` (Popup.cpp:3579-3595) gives an associated flyout a chance to cancel;
/// flyouts arrive in plan 05-20, so there is no cancel hook yet.
pub(crate) fn close_topmost_light_dismiss(
    state: &ContentRootState,
    focus_state_after_closing: FocusState,
) -> bool {
    let Some(popup) = topmost_light_dismiss(state) else {
        return false;
    };
    popup::set_focus_state_after_closing(&popup, focus_state_after_closing);
    popup::set_open(&popup, false);
    true
}

/// `CPopupRoot::OnPointerPressed` (Popup.cpp:5139-5152): a press whose original source is the
/// popup root (the light-dismiss layer) closes the topmost light-dismiss popup; the press is
/// handled when a popup closed, so it never reaches the content beneath.
pub(crate) fn handle_pointer_pressed(state: &ContentRootState) -> bool {
    close_topmost_light_dismiss(state, FocusState::Pointer)
}

/// `CPopupRoot::OnKeyDown` (Popup.cpp:5155-5169): Escape closes the topmost light-dismiss popup
/// and is handled when one closed.
pub(crate) fn handle_escape_key(state: &ContentRootState) -> bool {
    close_topmost_light_dismiss(state, FocusState::Keyboard)
}

/// Window deactivation (`Popup::OnWindowActivated` -> `OnXamlLostFocus`, Popup_Partial.cpp:
/// 424-469): every open popup whose `IsLightDismissEnabled` is true and that has a child closes
/// (a popup without a child stays open, Win8 compatibility). Popups registered their handler at
/// open, so the oldest opened closes first.
pub(crate) fn on_window_deactivated(state: &ContentRootState) {
    for popup in open_popups(state) {
        if popup::is_open(&popup)
            && popup::is_light_dismiss_enabled(&popup)
            && popup::popup_child(&popup).is_some()
        {
            popup::set_open(&popup, false);
        }
    }
}

/// `Popup::OnXamlRootChanged` (Popup_Partial.cpp:622-655): a change of the root's size closes
/// every open popup whose `IsLightDismissEnabled` is true (the caller only invokes this when the
/// size actually changed).
pub(crate) fn on_window_size_changed(state: &ContentRootState) {
    for popup in open_popups(state) {
        if popup::is_open(&popup) && popup::is_light_dismiss_enabled(&popup) {
            popup::set_open(&popup, false);
        }
    }
}

/// `CPopupRoot::CloseAllPopupsForTreeReset` (Popup.cpp:3987-4024): closes every open popup of a
/// content root that is going away. WinUI's `ForceCloseForTreeReset` clears the open state
/// without raising `Closed`; the popups and their children leave the tree quietly.
pub(crate) fn close_all_silently(root: &Strong<DependencyObject>) {
    let popups = root
        .class_data::<PopupRootState, _>(|s| s.open_popups.clone())
        .unwrap_or_default();
    for popup in &popups {
        popup::force_close_silent(popup);
    }
    root.class_data_mut::<PopupRootState, _>(|s| s.open_popups.clear());
}

/// Whether any open popup's child still needs layout.
pub(crate) fn popups_require_layout(root: &ContentRoot) -> bool {
    open_popups(root.state())
        .into_iter()
        .filter_map(|popup| popup::popup_child(&popup))
        .any(|child| UIElement::requires_layout(&child))
}

/// The child's position in root coordinates: `CPopupRoot::ArrangeOverride` arranges at the
/// popup's offsets (Popup.cpp:4116-4179); for a popup in the tree the popup's own transform to
/// the root maps those offsets, and a popup with no parent opens against its XamlRoot's origin
/// (0, 0).
fn child_position(popup: &Strong<DependencyObject>, h_offset: f32, v_offset: f32) -> PointF {
    if live_tree::is_live(popup) {
        let matrix = UIElement::transform_to_visual(popup, None);
        PointF {
            x: (matrix.m11 * f64::from(h_offset)
                + matrix.m21 * f64::from(v_offset)
                + matrix.offset_x) as f32,
            y: (matrix.m12 * f64::from(h_offset)
                + matrix.m22 * f64::from(v_offset)
                + matrix.offset_y) as f32,
        }
    } else {
        PointF {
            x: h_offset,
            y: v_offset,
        }
    }
}

fn offset_f64(popup: &DependencyObject, property: u32) -> f32 {
    match popup.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// A popup offset with non-finite values treated as zero (T-05-53: a non-finite offset must not
/// produce a NaN position).
fn finite_offset(popup: &DependencyObject, property: u32) -> f32 {
    let value = offset_f64(popup, property);
    if value.is_finite() { value } else { 0.0 }
}

/// `CPopupRoot::MeasureOverride` / `ArrangeOverride` (Popup.cpp:4043-4179): measures each open
/// popup's child unconstrained, positions it against its `PlacementTarget` when
/// `DesiredPlacement` is set (Popup_Partial.cpp:975-1310) or at the popup's transform applied to
/// its offsets, and arranges it at its desired size. Updates `ActualPlacement` and raises
/// `ActualPlacementChanged` when it changed.
pub(crate) fn layout(root: &ContentRoot) {
    let root_size = root.size();
    for popup in open_popups(root.state()) {
        if !popup::is_open(&popup) {
            continue;
        }
        let Some(child) = popup::popup_child(&popup) else {
            continue;
        };
        UIElement::measure(
            &child,
            SizeF {
                width: f32::INFINITY,
                height: f32::INFINITY,
            },
        );
        let desired = UIElement::desired_size(&child);
        let outcome = popup::calculate_placement(&popup, desired, root_size);
        let h_offset = finite_offset(&popup, PROP_POPUP_HORIZONTALOFFSET);
        let v_offset = finite_offset(&popup, PROP_POPUP_VERTICALOFFSET);
        let position = match outcome.position {
            // The placement position is in root coordinates; HorizontalOffset/VerticalOffset
            // shift it (Popup_Partial.cpp:1258-1268 adds them to the calculated offset).
            Some(position) => PointF {
                x: position.x + h_offset,
                y: position.y + v_offset,
            },
            None => child_position(&popup, h_offset, v_offset),
        };
        popup::apply_actual_placement(&popup, outcome.actual_placement);
        let mut rect = RectF {
            x: position.x,
            y: position.y,
            width: desired.width,
            height: desired.height,
        };
        // `UIElement::arrange` rounds its slot when UseLayoutRounding is set; round the same way
        // here so the early-out `stored == Some(rect)` comparison sees the same rect next pass.
        if use_layout_rounding(&child) {
            let scale = rasterization_scale_for(&child);
            rect.x = layout_round_value(rect.x, scale);
            rect.y = layout_round_value(rect.y, scale);
            rect.width = layout_round_value(rect.width, scale);
            rect.height = layout_round_value(rect.height, scale);
        }
        UIElement::arrange(&child, rect);
    }
}

/// The child subtrees of the open popups (for render recording in `frame`).
pub(crate) fn open_popup_children(root: &ContentRoot) -> Vec<Strong<DependencyObject>> {
    open_popups(root.state())
        .into_iter()
        .filter(|popup| popup::is_open(popup))
        .filter_map(|popup| popup::popup_child(&popup))
        .collect()
}

/// Whether `popup` currently wants a light-dismiss overlay (`ReevaluateIsOverlayVisible`,
/// Popup.cpp:3621-3652): `LightDismissOverlayMode == On` (Auto is only on for Xbox), a child is
/// set and `IsLightDismissEnabled` is true. The overlay's themed fill is not drawn (deviation
/// 05-19-light-dismiss-overlay-fill); the input behaviour lives in the popup-root hit layer.
pub(crate) fn is_overlay_visible(popup: &DependencyObject) -> bool {
    let mode = match popup.get_value(PropertyIndex(uno_meta::tables::PROP_POPUP_LIGHTDISMISSOVERLAYMODE))
    {
        Value::Enum(value) => value,
        _ => 0,
    };
    mode == uno_meta::tables::ENUM_LIGHTDISMISSOVERLAYMODE_ON as i64
        && popup::popup_child(popup).is_some()
        && popup::is_light_dismiss_enabled(popup)
}
