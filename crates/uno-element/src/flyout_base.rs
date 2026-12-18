//! `Microsoft.UI.Xaml.Controls.Primitives.FlyoutBase`: the flyout lifecycle state machine
//! (TREE-08, D-09, D-10, D-11).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/FlyoutBase.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.Placement.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.MajorPlacementMode.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.PreferredJustification.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.FlyoutBase
//!
//! `FlyoutBase` is a `DependencyObject` with its properties, the four lifecycle events
//! (`Opening`, `Opened`, `Closing`, `Closed`), and an internal `Popup` created on first show
//! whose `Child` is the presenter (`EnsurePopupAndPresenter`, FlyoutBase_partial.cpp:1352-1425).
//! `ShowAt` validates the target and placement, raises `Opening` (which may cancel the open),
//! places the presenter against the target inside the root bounds, then opens the popup;
//! `Opened` follows the popup open. `Hide` raises `Closing` (which may cancel the close),
//! closes the popup, and `Closed` follows the popup close. The popup's own light-dismiss and
//! Escape closes run the same `Closing` gate (`CPopup::OnClosing` -> `FlyoutBase::OnClosing`,
//! Popup.cpp:3579-3591).
//!
//! **Placement.** The presenter rectangle is computed by [`flyout_base_placement`] and written
//! to the popup's `HorizontalOffset`/`VerticalOffset` in root coordinates; the available
//! rectangle is always the root bounds (in-window only, D-10). The presenter is measured
//! unconstrained before placement so the first layout pass already arranges it at its final
//! position.
//!
//! **Re-entrancy (T-05-44).** Handlers run with no `class_data` borrow held: state is
//! snapshotted, the event is raised, and the state is read again afterwards. `Hide` inside
//! `Opening` cancels the open; `ShowAt` inside `Closed` opens a fresh popup.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_CLOSING, EVENT_FLYOUTBASE_OPENED,
    EVENT_FLYOUTBASE_OPENING, PROP_FLYOUTBASE_ALLOWFOCUSONINTERACTION,
    PROP_FLYOUTBASE_ISCONSTRAINEDTOROOTBOUNDS,
    PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FLYOUTBASE_LIGHTDISMISSOVERLAYMODE, PROP_FLYOUTBASE_OVERLAYINPUTPASSTHROUGHELEMENT,
    PROP_FLYOUTBASE_PLACEMENT, PROP_FLYOUTBASE_SHOULDCONSTRAINTOROOTBOUNDS,
    PROP_FLYOUTBASE_SHOWMODE, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_MAXWIDTH,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FLYOUT,
    TYPE_FLYOUTBASE, TYPE_FRAMEWORKELEMENT,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};
use uno_types::{RectF, SizeF};

use crate::content_root::{ContentRootState, root_state_for_element};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::flyout_base_placement::{self, MajorPlacementMode, PreferredJustification};
use crate::live_tree;
use crate::popup::{self, Popup};
use crate::ui_element::{UIElement, is_ui_element};

/// Creates the presenter for a flyout type (`FlyoutBase::CreatePresenterImpl` -> the derived
/// class's `CreatePresenter`, FlyoutBase_partial.cpp:890-899).
pub(crate) type PresenterCreator = fn(&Strong<DependencyObject>) -> Strong<DependencyObject>;

/// Presenter creation per flyout type: the function-pointer registry that replaces WinUI's
/// virtual `CreatePresenter` dispatch (no `ClassVTable` slot is added). `MenuFlyout` appends
/// its row in plan 05-26.
static PRESENTER_CREATORS: &[(u32, PresenterCreator)] = &[
    (TYPE_FLYOUT, crate::flyout::create_presenter),
];

pub(crate) static FLYOUT_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLYOUTBASE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_flyout_base),
    default_value: Some(flyout_base_default_value),
    on_property_changed: Some(flyout_base_property_changed),
    drain_class_data: Some(flyout_base_drain_class_data),
    ..ClassVTable::EMPTY
};

/// Per-flyout state (`FlyoutBase` fields, FlyoutBase_partial.h).
pub(crate) struct FlyoutBaseState {
    popup: Option<Strong<DependencyObject>>,
    presenter: Option<Strong<DependencyObject>>,
    /// `m_tpPlacementTarget`, held weakly so the flyout does not keep its target alive.
    target: Option<Weak<DependencyObject>>,
    /// `m_majorPlacementMode` and `m_preferredJustification`.
    pub(crate) major_placement: MajorPlacementMode,
    pub(crate) preferred_justification: PreferredJustification,
    /// `m_placementTargetBounds`: the target's root-space bounds captured at show time.
    placement_target_bounds: RectF,
    /// `m_allowPlacementFallbacks`.
    pub(crate) allow_placement_fallbacks: bool,
    /// `m_isPositionedAtPoint`, `m_isTargetPositionSet` and `m_targetPoint`.
    pub(crate) is_positioned_at_point: bool,
    pub(crate) is_target_position_set: bool,
    /// `m_exclusionRect`.
    /// `m_hasPlacementOverride` and `m_placementOverride`.
    has_placement_override: bool,
    placement_override: i64,
    /// `m_shouldTakeFocus`, `m_shouldHideIfPointerMovesAway`, `m_shouldOverlayPassThroughAllInput`.
    /// `m_ownsOverlayInputPassThroughElement`.
    owns_overlay_pass_through_element: bool,
    /// `m_openingCanceled`.
    opening_canceled: bool,
    /// `m_allowPresenterResizing`.
    pub(crate) allow_presenter_resizing: bool,
    /// `m_inputDeviceTypeUsedToOpen`.
    is_open: bool,
}

impl Default for FlyoutBaseState {
    fn default() -> Self {
        FlyoutBaseState {
            popup: None,
            presenter: None,
            target: None,
            major_placement: MajorPlacementMode::default(),
            preferred_justification: PreferredJustification::default(),
            placement_target_bounds: RectF::default(),
            allow_placement_fallbacks: false,
            is_positioned_at_point: false,
            is_target_position_set: false,
            has_placement_override: false,
            placement_override: 0,
            owns_overlay_pass_through_element: false,
            opening_canceled: false,
            allow_presenter_resizing: true,
            is_open: false,
        }
    }
}

fn create_flyout_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_flyout_base_with(type_index, &FLYOUT_BASE_VTABLE)
}

/// Allocates a flyout-shaped object with `vtable` (derived flyouts chain their vtable here).
pub(crate) fn create_flyout_base_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(FlyoutBaseState::default());
    object
}

/// `FlyoutBase.ShouldConstrainToRootBounds` (default true) and the read-only
/// `IsConstrainedToRootBounds` (D-10: always true in this port).
fn flyout_base_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_FLYOUTBASE_SHOULDCONSTRAINTOROOTBOUNDS | PROP_FLYOUTBASE_ISCONSTRAINEDTOROOTBOUNDS => {
            Some(Value::Bool(true))
        }
        _ => None,
    }
}

fn flyout_base_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let (popup, presenter) = object
        .class_data_mut::<FlyoutBaseState, _>(|state| {
            (state.popup.take(), state.presenter.take())
        })
        .unwrap_or((None, None));
    if let Some(popup) = popup {
        out.push(popup);
    }
    if let Some(presenter) = presenter {
        out.push(presenter);
    }
}

fn flyout_base_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = FLYOUT_BASE_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(flyout) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_FLYOUTBASE_LIGHTDISMISSOVERLAYMODE => {
            if is_open(&flyout) {
                configure_popup_overlay(&flyout);
            }
        }
        PROP_FLYOUTBASE_OVERLAYINPUTPASSTHROUGHELEMENT => {
            state_mut(&flyout, |state| {
                state.owns_overlay_pass_through_element = false;
            });
        }
        PROP_FLYOUTBASE_SHOWMODE => {
            let mode = show_mode(&flyout);
            update_state_to_show_mode(&flyout, mode);
        }
        PROP_FLYOUTBASE_SHOULDCONSTRAINTOROOTBOUNDS => {
            if let Some(popup) = state(&flyout, |state| state.popup.clone()).flatten() {
                let constrain = should_constrain_to_root_bounds(&flyout);
                let _ = Popup::set_should_constrain_to_root_bounds(&popup, constrain);
            }
        }
        _ => {}
    }
}

fn prop_bool(object: &DependencyObject, property: u32, default: bool) -> bool {
    match object.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn prop_enum(object: &DependencyObject, property: u32, default: i64) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => default,
    }
}

fn prop_f64(object: &DependencyObject, property: u32, default: f64) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => default,
    }
}

fn state<T>(flyout: &DependencyObject, f: impl FnOnce(&FlyoutBaseState) -> T) -> Option<T> {
    flyout.class_data::<FlyoutBaseState, _>(f)
}

fn state_mut<T>(flyout: &DependencyObject, f: impl FnOnce(&mut FlyoutBaseState) -> T) -> Option<T> {
    flyout.class_data_mut::<FlyoutBaseState, _>(f)
}

fn effective_placement(flyout: &DependencyObject) -> i64 {
    let (has_override, override_placement) = state(flyout, |state| {
        (state.has_placement_override, state.placement_override)
    })
    .unwrap_or((false, 0));
    if has_override {
        override_placement
    } else {
        prop_enum(flyout, PROP_FLYOUTBASE_PLACEMENT, flyout_base_placement::PLACEMENT_TOP)
    }
}

fn show_mode(flyout: &DependencyObject) -> i64 {
    prop_enum(flyout, PROP_FLYOUTBASE_SHOWMODE, 1)
}

/// `FlyoutBase::UpdateStateToShowMode` (FlyoutBase_partial.cpp:3903-3957).
fn update_state_to_show_mode(flyout: &DependencyObject, mode: i64) {
    let mode = if mode == 0 { 1 } else { mode };
    let _ = flyout.set_value_internal(PropertyIndex(PROP_FLYOUTBASE_SHOWMODE), Value::Enum(mode));
}

fn is_valid_target(target: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), target.type_index())
        && is_ui_element(target)
}

/// `CFrameworkElement::GetGlobalBoundsLogical(ignoreClipping = TRUE)`: the target's bounds
/// transformed to the tree root.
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

/// `FlyoutBase::EnsurePopupAndPresenter` (FlyoutBase_partial.cpp:1352-1425): creates the popup
/// and the code-built presenter once; the presenter becomes the popup's `Child`.
fn ensure_popup_and_presenter(flyout: &Strong<DependencyObject>) -> Result<(), PropertyError> {
    if state(flyout, |state| state.popup.is_some() && state.presenter.is_some()).unwrap_or(false) {
        return Ok(());
    }
    let creator = PRESENTER_CREATORS
        .iter()
        .find(|(type_index, _)| *type_index == flyout.type_index().0)
        .map(|(_, creator)| *creator)
        .ok_or(PropertyError::NotOnType)?;
    let popup = Popup::create();
    let presenter = creator(flyout);
    Popup::set_child(&popup, Some(&presenter))?;
    popup::set_associated_flyout(&popup, Some(flyout));
    let constrain = should_constrain_to_root_bounds(flyout);
    let _ = Popup::set_should_constrain_to_root_bounds(&popup, constrain);
    state_mut(flyout, |state| {
        state.presenter = Some(presenter);
        state.popup = Some(popup);
    });
    Ok(())
}

/// `FlyoutBase::ForwardTargetPropertiesToPresenter` (FlyoutBase_partial.cpp:1459-1533) and
/// `ForwardPopupFlowDirection` (:3139-3153): DataContext, FlowDirection and
/// AllowFocusOnInteraction reach the presenter and popup.
fn forward_target_properties_to_presenter(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) {
    let (popup, presenter) = state(flyout, |state| (state.popup.clone(), state.presenter.clone()))
        .unwrap_or((None, None));
    let flow_direction = target.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION));
    if let Some(presenter) = &presenter {
        let data_context = target.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
        let _ = presenter.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION),
            flow_direction.clone(),
        );
        let allow = allow_focus_on_interaction(flyout)
            && prop_bool(target, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION, true);
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION),
            Value::Bool(allow),
        );
    }
    if let Some(popup) = &popup {
        let _ = popup.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION),
            flow_direction,
        );
    }
}

/// `FlyoutBase::ConfigurePopupOverlay` (FlyoutBase_partial.cpp:3814-3876): the light-dismiss
/// overlay is configured from `LightDismissOverlayMode`; the overlay fill itself is not drawn
/// (deviation 05-19-light-dismiss-overlay-fill).
fn configure_popup_overlay(flyout: &DependencyObject) {
    let Some(popup) = state(flyout, |state| state.popup.clone()).flatten() else {
        return;
    };
    let mode = prop_enum(flyout, PROP_FLYOUTBASE_LIGHTDISMISSOVERLAYMODE, 0);
    let _ = Popup::set_light_dismiss_overlay_mode(
        &popup,
        if mode == 1 {
            Popup::LIGHT_DISMISS_OVERLAY_ON
        } else {
            2
        },
    );
}

fn min_size_of(element: &DependencyObject) -> SizeF {
    SizeF {
        width: prop_f64(element, PROP_FRAMEWORKELEMENT_MINWIDTH, 0.0) as f32,
        height: prop_f64(element, PROP_FRAMEWORKELEMENT_MINHEIGHT, 0.0) as f32,
    }
}

fn max_size_of(element: &DependencyObject) -> SizeF {
    SizeF {
        width: prop_f64(element, PROP_FRAMEWORKELEMENT_MAXWIDTH, f64::NAN) as f32,
        height: prop_f64(element, PROP_FRAMEWORKELEMENT_MAXHEIGHT, f64::NAN) as f32,
    }
}

/// `FlyoutBase::PerformPlacement` (FlyoutBase_partial.cpp:1754-1905): places the presenter
/// against the target inside the root bounds and writes the popup offsets.
fn perform_placement(
    flyout: &Strong<DependencyObject>,
    presenter_size: SizeF,
    available: RectF,
) -> RectF {
    let (mut major, justification, target_bounds, allow_fallbacks, allow_resizing) =
        state(flyout, |state| {
            (
                state.major_placement,
                state.preferred_justification,
                state.placement_target_bounds,
                state.allow_placement_fallbacks,
                state.allow_presenter_resizing,
            )
        })
        .unwrap_or((
            MajorPlacementMode::Top,
            PreferredJustification::Center,
            RectF::default(),
            false,
            true,
        ));
    let presenter = state(flyout, |state| state.presenter.clone()).flatten();
    let min_size = presenter.as_deref().map(min_size_of).unwrap_or_default();
    let max_size = presenter
        .as_deref()
        .map(max_size_of)
        .unwrap_or(SizeF {
            width: f32::NAN,
            height: f32::NAN,
        });
    let rect = flyout_base_placement::calculate_placement(
        &mut major,
        justification,
        allow_fallbacks,
        allow_resizing,
        target_bounds,
        presenter_size,
        min_size,
        max_size,
        available,
        false,
    );
    state_mut(flyout, |state| state.major_placement = major);
    rect
}

fn raise_flyout_event(flyout: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(flyout.clone()));
    events::raise_direct_event(flyout, EventIndex(event), &mut args);
}

/// `FlyoutBase::ShowAtImpl` / `ShowAtCore` / `Open` (FlyoutBase_partial.cpp:925-949,
/// 1125-1191, 1240-1350).
pub fn show_at(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) -> Result<(), PropertyError> {
    let placement = effective_placement(flyout);
    if !flyout_base_placement::is_valid_placement(placement) {
        return Err(PropertyError::InvalidValue);
    }
    if !is_valid_target(target) {
        return Err(PropertyError::InvalidValue);
    }
    let Some(root_state) = root_state_for_element(target) else {
        return Ok(());
    };
    // `ValidateAndSetParameters` (FlyoutBase_partial.cpp:1651-1689): a target that is not in
    // the live tree silently does not open the flyout.
    if !live_tree::is_live(target) {
        return Ok(());
    }
    let major = flyout_base_placement::major_placement_from(placement);
    let justification = flyout_base_placement::justification_from(placement);
    let target_bounds = element_root_bounds(target);
    state_mut(flyout, |state| {
        state.target = Some(target.downgrade());
        state.major_placement = major;
        state.preferred_justification = justification;
        state.placement_target_bounds = target_bounds;
        state.allow_placement_fallbacks = true;
    });

    // `CheckAndHandleOpenFlyout` (FlyoutBase_partial.cpp:1691-1752): the same flyout already
    // open on the same target ignores the call; on another target it closes first.
    if is_open(flyout) {
        let same_target = state(flyout, |state| {
            state
                .target
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|current| current.ptr_eq(target))
        })
        .unwrap_or(false);
        if same_target {
            return Ok(());
        }
        hide_internal(flyout, false);
        if is_open(flyout) {
            return Ok(());
        }
    }

    ensure_popup_and_presenter(flyout)?;
    open_flyout(flyout, target, &root_state)
}

fn open_flyout(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    root_state: &Rc<ContentRootState>,
) -> Result<(), PropertyError> {
    forward_target_properties_to_presenter(flyout, target);
    let (popup, presenter) = state(flyout, |state| (state.popup.clone(), state.presenter.clone()))
        .unwrap_or((None, None));
    let (Some(popup), Some(presenter)) = (popup, presenter) else {
        return Ok(());
    };

    // `SetPopupLightDismissBehavior` (FlyoutBase_partial.cpp:1427-1457).
    let _ = Popup::set_is_light_dismiss_enabled(&popup, true);
    configure_popup_overlay(flyout);

    // `Open` -> `OnOpening` (FlyoutBase_partial.cpp:1305-1310, 2144-2183).
    state_mut(flyout, |state| state.opening_canceled = false);
    raise_flyout_event(flyout, EVENT_FLYOUTBASE_OPENING);
    if state(flyout, |state| state.opening_canceled).unwrap_or(false) {
        return Ok(());
    }

    // `PerformPlacement`: measure the presenter unconstrained, compute the presenter rect
    // against the root bounds (in-window only, D-10), write the popup offsets.
    let root_size = root_state.size();
    let available = RectF {
        x: 0.0,
        y: 0.0,
        width: root_size.width,
        height: root_size.height,
    };
    UIElement::measure(
        &presenter,
        SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        },
    );
    let presenter_size = UIElement::desired_size(&presenter);
    let presenter_rect = perform_placement(flyout, presenter_size, available);
    if presenter_rect.width != presenter_size.width {
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH),
            Value::F64(f64::from(presenter_rect.width)),
        );
    }
    if presenter_rect.height != presenter_size.height {
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT),
            Value::F64(f64::from(presenter_rect.height)),
        );
    }
    let _ = Popup::set_horizontal_offset(&popup, f64::from(presenter_rect.x));
    let _ = Popup::set_vertical_offset(&popup, f64::from(presenter_rect.y));

    state_mut(flyout, |state| state.is_open = true);
    Popup::set_is_open(&popup, true)?;
    Ok(())
}

/// `FlyoutBase::HideImpl` (FlyoutBase_partial.cpp:1193-1236): raises `Closing` first, then
/// closes the popup (whose close raises `Closed`). `can_cancel` is false for the
/// re-show-on-another-target close (`Hide(canCancel: false)`).
fn hide_internal(flyout: &Strong<DependencyObject>, can_cancel: bool) -> bool {
    if can_cancel && raise_closing_event(flyout) {
        return true;
    }
    if !can_cancel {
        raise_flyout_event(flyout, EVENT_FLYOUTBASE_CLOSING);
    }
    state_mut(flyout, |state| state.opening_canceled = true);
    let popup = state(flyout, |state| state.popup.clone()).flatten();
    if let Some(popup) = popup
        && popup::is_open(&popup)
    {
        popup::set_open(&popup, false);
    }
    false
}

/// `FlyoutBase::Hide` — the public entry point.
pub fn hide(flyout: &Strong<DependencyObject>) {
    hide_internal(flyout, true);
}

/// `FlyoutBase::OnClosing` (FlyoutBase_partial.cpp:2081-2106): raises `Closing` and returns
/// whether a handler cancelled the close. Completed with `FlyoutBaseClosingEventArgs` in Task 2.
fn raise_closing_event(flyout: &Strong<DependencyObject>) -> bool {
    raise_flyout_event(flyout, EVENT_FLYOUTBASE_CLOSING);
    false
}

/// `FlyoutBase::OnPresenterLoaded` (FlyoutBase_partial.cpp:2206-2294): called after the popup
/// opened; raises `Opened`.
pub(crate) fn on_popup_opened(flyout: &Strong<DependencyObject>) {
    state_mut(flyout, |state| state.is_open = true);
    raise_flyout_event(flyout, EVENT_FLYOUTBASE_OPENED);
}

/// `FlyoutBase::OnPresenterUnloaded` / `OnClosed` (FlyoutBase_partial.cpp:2108-2126,
/// 2297-2350): called after the popup closed; resets state, then raises `Closed`.
pub(crate) fn on_popup_closed(flyout: &Strong<DependencyObject>, silent: bool) {
    let was_open = state(flyout, |state| state.is_open).unwrap_or(false);
    state_mut(flyout, |state| {
        state.is_open = false;
        state.is_target_position_set = false;
        state.is_positioned_at_point = false;
        state.has_placement_override = false;
        state.owns_overlay_pass_through_element = false;
        state.target = None;
        state.opening_canceled = false;
    });
    if !silent && was_open {
        raise_flyout_event(flyout, EVENT_FLYOUTBASE_CLOSED);
    }
}

/// The flyout's presenter, if it has been created.
pub(crate) fn presenter(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
    state(flyout, |state| state.presenter.clone()).flatten()
}

/// Whether `object` is a `FlyoutBase` (or derived).
pub fn is_flyout_base(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FLYOUTBASE), object.type_index())
}

/// `FlyoutBase.IsOpen` (read-only): true between the popup opening and closing.
pub fn is_open(flyout: &DependencyObject) -> bool {
    state(flyout, |state| state.is_open).unwrap_or(false)
}

/// `FlyoutBase.Target`: the element the flyout is shown against, while open.
pub fn target(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
    state(flyout, |state| {
        state.target.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
}

/// `FlyoutBase.Placement` (`FlyoutPlacementMode`; default `Top` = 0).
pub fn placement(flyout: &DependencyObject) -> i64 {
    prop_enum(flyout, PROP_FLYOUTBASE_PLACEMENT, flyout_base_placement::PLACEMENT_TOP)
}

/// Sets `FlyoutBase.Placement`.
pub fn set_placement(flyout: &DependencyObject, placement: i64) -> Result<(), PropertyError> {
    flyout.set_value(PropertyIndex(PROP_FLYOUTBASE_PLACEMENT), Value::Enum(placement))
}

/// `FlyoutBase.ShowMode` (default `Standard` = 1).
pub fn get_show_mode(flyout: &DependencyObject) -> i64 {
    show_mode(flyout)
}

/// Sets `FlyoutBase.ShowMode`.
pub fn set_show_mode(flyout: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
    flyout.set_value(PropertyIndex(PROP_FLYOUTBASE_SHOWMODE), Value::Enum(mode))
}

/// Sets `FlyoutBase.LightDismissOverlayMode`.
pub fn set_light_dismiss_overlay_mode(
    flyout: &DependencyObject,
    mode: i64,
) -> Result<(), PropertyError> {
    flyout.set_value(
        PropertyIndex(PROP_FLYOUTBASE_LIGHTDISMISSOVERLAYMODE),
        Value::Enum(mode),
    )
}

/// Sets `FlyoutBase.OverlayInputPassThroughElement`.
pub fn set_overlay_input_pass_through_element(
    flyout: &DependencyObject,
    element: Option<&Strong<DependencyObject>>,
) -> Result<(), PropertyError> {
    let value = match element {
        Some(element) => Value::Object(element.clone()),
        None => Value::Null,
    };
    flyout.set_value(PropertyIndex(PROP_FLYOUTBASE_OVERLAYINPUTPASSTHROUGHELEMENT), value)
}

/// `FlyoutBase.OverlayInputPassThroughElement`.
pub fn overlay_input_pass_through_element(
    flyout: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    match flyout.get_value(PropertyIndex(PROP_FLYOUTBASE_OVERLAYINPUTPASSTHROUGHELEMENT)) {
        Value::Object(element) => Some(element),
        _ => None,
    }
}

/// `FlyoutBase.AllowFocusOnInteraction` (default true).
pub fn allow_focus_on_interaction(flyout: &DependencyObject) -> bool {
    prop_bool(flyout, PROP_FLYOUTBASE_ALLOWFOCUSONINTERACTION, true)
}

/// Sets `FlyoutBase.AllowFocusOnInteraction`.
pub fn set_allow_focus_on_interaction(
    flyout: &DependencyObject,
    value: bool,
) -> Result<(), PropertyError> {
    flyout.set_value(
        PropertyIndex(PROP_FLYOUTBASE_ALLOWFOCUSONINTERACTION),
        Value::Bool(value),
    )
}

/// `FlyoutBase.ShouldConstrainToRootBounds` (default true; D-10: stored, no effect).
pub fn should_constrain_to_root_bounds(flyout: &DependencyObject) -> bool {
    prop_bool(flyout, PROP_FLYOUTBASE_SHOULDCONSTRAINTOROOTBOUNDS, true)
}

/// Sets `FlyoutBase.ShouldConstrainToRootBounds`.
pub fn set_should_constrain_to_root_bounds(
    flyout: &DependencyObject,
    value: bool,
) -> Result<(), PropertyError> {
    flyout.set_value(
        PropertyIndex(PROP_FLYOUTBASE_SHOULDCONSTRAINTOROOTBOUNDS),
        Value::Bool(value),
    )
}

/// `FlyoutBase.IsConstrainedToRootBounds` (D-10: always true in this port).
pub fn is_constrained_to_root_bounds(flyout: &DependencyObject) -> bool {
    prop_bool(flyout, PROP_FLYOUTBASE_ISCONSTRAINEDTOROOTBOUNDS, true)
}

fn add_event_handler(
    flyout: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(
        flyout,
        EventIndex(event),
        handler,
        ctx,
        release,
        false,
    )
}

/// `FlyoutBase.Opening += handler`.
pub fn add_opening_handler(
    flyout: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(flyout, EVENT_FLYOUTBASE_OPENING, handler, ctx, release)
}

/// `FlyoutBase.Opened += handler`.
pub fn add_opened_handler(
    flyout: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(flyout, EVENT_FLYOUTBASE_OPENED, handler, ctx, release)
}

/// `FlyoutBase.Closing += handler`.
pub fn add_closing_handler(
    flyout: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(flyout, EVENT_FLYOUTBASE_CLOSING, handler, ctx, release)
}

/// `FlyoutBase.Closed += handler`.
pub fn add_closed_handler(
    flyout: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(flyout, EVENT_FLYOUTBASE_CLOSED, handler, ctx, release)
}

/// Removes a handler added by one of the `add_*_handler` functions.
pub fn remove_handler(flyout: &DependencyObject, token: HandlerToken) -> bool {
    events::remove_handler_record(flyout, token).is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.FlyoutBase`.
pub struct FlyoutBase;

impl FlyoutBase {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLYOUT_BASE_VTABLE
    }

    /// `FlyoutBase.ShowAt(FrameworkElement)`.
    pub fn show_at(
        flyout: &Strong<DependencyObject>,
        target: &Strong<DependencyObject>,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::show_at(flyout, target)
    }

    /// `FlyoutBase.Hide()`.
    pub fn hide(flyout: &Strong<DependencyObject>) {
        crate::flyout_base::hide(flyout);
    }

    /// `FlyoutBase.IsOpen`.
    pub fn is_open(flyout: &DependencyObject) -> bool {
        crate::flyout_base::is_open(flyout)
    }

    /// `FlyoutBase.Target`.
    pub fn target(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
        crate::flyout_base::target(flyout)
    }

    /// Whether `object` is a `FlyoutBase` (or derived).
    pub fn is_flyout_base(object: &DependencyObject) -> bool {
        crate::flyout_base::is_flyout_base(object)
    }

    /// `FlyoutBase.Placement`.
    pub fn placement(flyout: &DependencyObject) -> i64 {
        crate::flyout_base::placement(flyout)
    }

    /// Sets `FlyoutBase.Placement`.
    pub fn set_placement(flyout: &DependencyObject, placement: i64) -> Result<(), PropertyError> {
        crate::flyout_base::set_placement(flyout, placement)
    }

    /// `FlyoutBase.ShowMode`.
    pub fn show_mode(flyout: &DependencyObject) -> i64 {
        crate::flyout_base::get_show_mode(flyout)
    }

    /// Sets `FlyoutBase.ShowMode`.
    pub fn set_show_mode(flyout: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        crate::flyout_base::set_show_mode(flyout, mode)
    }

    /// Sets `FlyoutBase.LightDismissOverlayMode`.
    pub fn set_light_dismiss_overlay_mode(
        flyout: &DependencyObject,
        mode: i64,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::set_light_dismiss_overlay_mode(flyout, mode)
    }

    /// Sets `FlyoutBase.OverlayInputPassThroughElement`.
    pub fn set_overlay_input_pass_through_element(
        flyout: &DependencyObject,
        element: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::set_overlay_input_pass_through_element(flyout, element)
    }

    /// `FlyoutBase.OverlayInputPassThroughElement`.
    pub fn overlay_input_pass_through_element(
        flyout: &DependencyObject,
    ) -> Option<Strong<DependencyObject>> {
        crate::flyout_base::overlay_input_pass_through_element(flyout)
    }

    /// `FlyoutBase.AllowFocusOnInteraction`.
    pub fn allow_focus_on_interaction(flyout: &DependencyObject) -> bool {
        crate::flyout_base::allow_focus_on_interaction(flyout)
    }

    /// Sets `FlyoutBase.AllowFocusOnInteraction`.
    pub fn set_allow_focus_on_interaction(
        flyout: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::set_allow_focus_on_interaction(flyout, value)
    }

    /// `FlyoutBase.ShouldConstrainToRootBounds`.
    pub fn should_constrain_to_root_bounds(flyout: &DependencyObject) -> bool {
        crate::flyout_base::should_constrain_to_root_bounds(flyout)
    }

    /// Sets `FlyoutBase.ShouldConstrainToRootBounds`.
    pub fn set_should_constrain_to_root_bounds(
        flyout: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::set_should_constrain_to_root_bounds(flyout, value)
    }

    /// `FlyoutBase.IsConstrainedToRootBounds`.
    pub fn is_constrained_to_root_bounds(flyout: &DependencyObject) -> bool {
        crate::flyout_base::is_constrained_to_root_bounds(flyout)
    }

    /// `FlyoutBase.Opening += handler`.
    pub fn add_opening_handler(
        flyout: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        crate::flyout_base::add_opening_handler(flyout, handler, ctx, release)
    }

    /// `FlyoutBase.Opened += handler`.
    pub fn add_opened_handler(
        flyout: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        crate::flyout_base::add_opened_handler(flyout, handler, ctx, release)
    }

    /// `FlyoutBase.Closing += handler`.
    pub fn add_closing_handler(
        flyout: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        crate::flyout_base::add_closing_handler(flyout, handler, ctx, release)
    }

    /// `FlyoutBase.Closed += handler`.
    pub fn add_closed_handler(
        flyout: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        crate::flyout_base::add_closed_handler(flyout, handler, ctx, release)
    }

    /// Removes a handler added by one of the `add_*_handler` functions.
    pub fn remove_handler(flyout: &DependencyObject, token: HandlerToken) -> bool {
        crate::flyout_base::remove_handler(flyout, token)
    }
}

