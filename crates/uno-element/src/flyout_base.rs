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
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout_PropertyPropagation.cs
//!
//! `FlyoutBase` is a `DependencyObject` with its properties, the four lifecycle events
//! (`Opening`, `Opened`, `Closing`, `Closed`), and an internal `Popup` created on first show
//! whose `Child` is the presenter (`EnsurePopupAndPresenter`, FlyoutBase_partial.cpp:1352-1425).
//! `ShowAt` validates the target and placement, raises `Opening` (which may cancel the open),
//! opens the popup, then places the presenter against the target inside the root bounds;
//! `Opened` follows the placement. `Hide` raises `Closing` (whose `FlyoutBaseClosingEventArgs`
//! may cancel the close), closes the popup, and `Closed` follows the popup close. The popup's
//! own light-dismiss, Escape and window-deactivation closes run the same `Closing` gate
//! (`CPopup::OnClosing` -> `FlyoutBase::OnClosing`, Popup.cpp:3579-3591).
//!
//! **Placement.** The presenter rectangle is computed by [`flyout_base_placement`] and written
//! to the popup's `HorizontalOffset`/`VerticalOffset` in root coordinates; the available
//! rectangle is always the root bounds (in-window only, D-10). The first SizeChanged after
//! each opening places the styled presenter before drawing. Later size changes place it again.
//!
//! **Show modes** (`UpdateStateToShowMode`, FlyoutBase_partial.cpp:3903-3957): `Standard` takes
//! focus into the presenter and light-dismisses on an outside press; `Transient` leaves focus
//! where it was and lets input pass through the light-dismiss layer; `TransientWithDismissOn
//! PointerMoveAway` additionally closes when the pointer moves more than 80px from the presenter
//! (`OnRootVisualPointerMoved`, FlyoutBase_partial.cpp:2428-2492).
//!
//! **Re-entrancy (T-05-44).** Handlers run with no `class_data` borrow held: state is
//! snapshotted, the event is raised, and the state is read again afterwards. `Hide` inside
//! `Opening` cancels the open; `ShowAt` inside `Closed` opens a fresh popup.

use std::cell::RefCell;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_CLOSING, EVENT_FLYOUTBASE_OPENED,
    EVENT_FLYOUTBASE_OPENING, EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED,
    EVENT_FRAMEWORKELEMENT_SIZECHANGED,
    PROP_FLYOUTBASE_ALLOWFOCUSONINTERACTION,
    PROP_FLYOUTBASE_ALLOWFOCUSWHENDISABLED,
    PROP_FLYOUTBASE_ATTACHEDFLYOUT, PROP_FLYOUTBASE_ISCONSTRAINEDTOROOTBOUNDS,
    PROP_FLYOUTBASE_LIGHTDISMISSOVERLAYMODE, PROP_FLYOUTBASE_OVERLAYINPUTPASSTHROUGHELEMENT,
    PROP_FLYOUTBASE_PLACEMENT, PROP_FLYOUTBASE_SHOULDCONSTRAINTOROOTBOUNDS,
    PROP_FLYOUTBASE_SHOWMODE, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION,
    PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_MAXWIDTH, PROP_FRAMEWORKELEMENT_MINHEIGHT,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FLYOUT, TYPE_FLYOUTBASE,
    TYPE_FRAMEWORKELEMENT, TYPE_MENUFLYOUT,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};
use uno_types::{PointF, RectF, SizeF};

use crate::content_root::{ContentRootState, most_recent_root_state, root_state_for_element};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::flyout_base_placement::{self, MajorPlacementMode, PreferredJustification};
use crate::focus_events::FocusState;
use crate::focus_manager::focus_element;
use crate::focus_properties;
use crate::live_tree;
use crate::popup::{self, Popup};
use crate::ui_element::{UIElement, is_self_or_ancestor, is_ui_element};

/// Creates the presenter for a flyout type (`FlyoutBase::CreatePresenterImpl` -> the derived
/// class's `CreatePresenter`, FlyoutBase_partial.cpp:890-899).
pub(crate) type PresenterCreator = fn(&Strong<DependencyObject>) -> Strong<DependencyObject>;

/// Presenter creation per flyout type: the function-pointer registry that replaces WinUI's
/// virtual `CreatePresenter` dispatch (no `ClassVTable` slot is added).
static PRESENTER_CREATORS: &[(u32, PresenterCreator)] = &[
    (TYPE_FLYOUT, crate::flyout::create_presenter),
    (TYPE_MENUFLYOUT, crate::menu_flyout::create_presenter),
    (
        uno_meta::tables::TYPE_COMMANDBARFLYOUT,
        crate::text_editing::command_bar_flyout::create_presenter,
    ),
    (
        uno_meta::tables::TYPE_TEXTCOMMANDBARFLYOUT,
        crate::text_editing::command_bar_flyout::create_presenter,
    ),
];

thread_local! {
    /// The open flyouts of this thread, held weakly: the popup owns the open state, this list
    /// serves the target-leave and pointer-move-away hooks (`FlyoutBase`'s open metadata).
    static OPEN_FLYOUTS: RefCell<Vec<Weak<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

/// The live tree consults this table on leave, even for an element with no entry.
pub(crate) fn can_leave_tree() -> bool {
    OPEN_FLYOUTS.try_with(|_| ()).is_ok()
}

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
    /// `m_majorPlacementMode` and `m_preferredJustification`: what the app asked for. The side
    /// a placement flips to is not stored, so the next placement starts from the request again.
    pub(crate) major_placement: MajorPlacementMode,
    pub(crate) preferred_justification: PreferredJustification,
    /// `m_placementTargetBounds`: the target's root-space bounds, read again by each placement
    /// while the target is live.
    placement_target_bounds: RectF,
    /// `m_allowPlacementFallbacks`.
    pub(crate) allow_placement_fallbacks: bool,
    /// `m_isPositionedAtPoint`, `m_isTargetPositionSet` and `m_targetPoint`.
    pub(crate) is_positioned_at_point: bool,
    pub(crate) is_target_position_set: bool,
    pub(crate) target_position: PointF,
    /// `m_exclusionRect`.
    pub(crate) exclusion_rect: RectF,
    /// `m_hasPlacementOverride` and `m_placementOverride`.
    has_placement_override: bool,
    placement_override: i64,
    /// `m_shouldTakeFocus`, `m_shouldHideIfPointerMovesAway`, `m_shouldOverlayPassThroughAllInput`.
    pub(crate) should_take_focus: bool,
    pub(crate) should_hide_if_pointer_moves_away: bool,
    pub(crate) should_overlay_pass_through_all_input: bool,
    /// `m_ownsOverlayInputPassThroughElement`.
    owns_overlay_pass_through_element: bool,
    /// `m_openingCanceled`.
    opening_canceled: bool,
    /// `m_allowPresenterResizing`.
    pub(crate) allow_presenter_resizing: bool,
    /// `m_presenterResized`: a placement of this open reduced the presenter, so the size change
    /// that follows is its own and places nothing.
    presenter_resized: bool,
    /// `m_isFlyoutPresenterRequestedThemeOverridden`: the flyout set the presenter's theme.
    presenter_theme_overridden: bool,
    /// `m_epPlacementTargetActualThemeChangedHandler`, on the target while the flyout is open.
    target_theme_token: Option<HandlerToken>,
    is_open: bool,
    /// The target and options of a `ShowAt` that came while the popup closed.
    show_after_close: Option<(Weak<DependencyObject>, ShowOptionsData)>,
    /// The flyout opens because of `show_after_close`.
    showing_after_close: bool,
    /// `Closed` is raised: a `ShowAt` waits for its end.
    raising_closed: bool,
    /// The flyout hides: `Closing` is raised, or its child flyouts are hidden.
    hiding: bool,
    /// `m_inputDeviceTypeUsedToOpen` (`MenuFlyout`): 0 None until a host records the device.
    pub(crate) input_device_type_used_to_open: i64,
    /// `FlyoutBase.XamlRoot`: set from the placement target on show (weak: the flyout must not
    /// keep the content root alive).
    xaml_root: Option<std::rc::Weak<crate::content_root::ContentRootState>>,
    /// The logical owner for a `Button.Flyout` (WinUI `LogicalChild` metadata), for `XamlRoot`
    /// resolution before the flyout is shown.
    attached_owner: Option<Weak<DependencyObject>>,
    /// `MenuFlyout.Items` (a `MenuFlyoutItemBaseCollection` the API model does not carry as a
    /// type): owned by the flyout and released with it.
    menu_items: Option<Strong<DependencyObject>>,
    /// `CommandBarFlyout.PrimaryCommands`/`SecondaryCommands` (`ICommandBarElement` vectors the
    /// API model does not carry as a type): owned by the flyout and released with it.
    command_collections: Option<[Strong<DependencyObject>; 2]>,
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
            target_position: PointF::default(),
            exclusion_rect: RectF::default(),
            has_placement_override: false,
            placement_override: 0,
            should_take_focus: true,
            should_hide_if_pointer_moves_away: false,
            should_overlay_pass_through_all_input: false,
            owns_overlay_pass_through_element: false,
            opening_canceled: false,
            allow_presenter_resizing: true,
            presenter_resized: false,
            presenter_theme_overridden: false,
            target_theme_token: None,
            is_open: false,
            show_after_close: None,
            showing_after_close: false,
            raising_closed: false,
            hiding: false,
            input_device_type_used_to_open: 0,
            xaml_root: None,
            attached_owner: None,
            menu_items: None,
            command_collections: None,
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

pub(crate) fn flyout_base_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let (popup, presenter, items, commands) = object
        .class_data_mut::<FlyoutBaseState, _>(|state| {
            (
                state.popup.take(),
                state.presenter.take(),
                state.menu_items.take(),
                state.command_collections.take(),
            )
        })
        .unwrap_or((None, None, None, None));
    out.extend(commands.into_iter().flatten());
    if let Some(popup) = popup {
        out.push(popup);
    }
    if let Some(presenter) = presenter {
        out.push(presenter);
    }
    if let Some(items) = items {
        out.push(items);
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
        PROP_FLYOUTBASE_ALLOWFOCUSONINTERACTION | PROP_FLYOUTBASE_ALLOWFOCUSWHENDISABLED => {
            propagate_focus_properties(&flyout);
        }
        _ => {}
    }
}

/// Live propagation of the flyout's `AllowFocusOnInteraction`/`AllowFocusWhenDisabled` to its
/// presenter (Uno `FlyoutBase` inherits these onto the presenter; the presenter's are inherited
/// properties, so the content follows).
fn propagate_focus_properties(flyout: &Strong<DependencyObject>) {
    let Some(presenter) = state(flyout, |state| state.presenter.clone()).flatten() else {
        return;
    };
    let target_allow = target(flyout)
        .map(|target| prop_bool(&target, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION, true))
        .unwrap_or(true);
    let allow_interaction = allow_focus_on_interaction(flyout) && target_allow;
    let _ = presenter.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION),
        Value::Bool(allow_interaction),
    );
    let _ = presenter.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED),
        Value::Bool(allow_focus_when_disabled(flyout)),
    );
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

fn state_mut<T>(
    flyout: &DependencyObject,
    f: impl FnOnce(&mut FlyoutBaseState) -> T,
) -> Option<T> {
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

/// `FlyoutBase::UpdateStateToShowMode` (FlyoutBase_partial.cpp:3903-3957): maps `Auto` to
/// `Standard`, stores `ShowMode`, and sets the focus / pointer-move-away / pass-through flags.
/// The write-back to `ShowMode` is intentional upstream behaviour: WinUI's
/// `UpdateStateToShowMode` calls `put_ShowMode` (FlyoutBase_partial.cpp:3915-3922).
fn update_state_to_show_mode(flyout: &DependencyObject, mode: i64) {
    let mode = if mode == 0 { 1 } else { mode };
    let _ = flyout.set_value_internal(PropertyIndex(PROP_FLYOUTBASE_SHOWMODE), Value::Enum(mode));
    match mode {
        1 => state_mut(flyout, |state| {
            state.should_take_focus = true;
            state.should_hide_if_pointer_moves_away = false;
            state.should_overlay_pass_through_all_input = false;
        }),
        2 => state_mut(flyout, |state| {
            state.should_take_focus = false;
            state.should_hide_if_pointer_moves_away = false;
            state.should_overlay_pass_through_all_input = true;
        }),
        3 => state_mut(flyout, |state| {
            state.should_take_focus = false;
            state.should_hide_if_pointer_moves_away = true;
            state.should_overlay_pass_through_all_input = true;
        }),
        _ => None,
    };
    if let Some(popup) = state(flyout, |state| state.popup.clone()).flatten()
        && popup::is_open(&popup)
    {
        let root_state = popup::registered_root_state(&popup)
            .or_else(|| target(flyout).and_then(|target| root_state_for_element(&target)));
        set_popup_light_dismiss_behavior(flyout, &popup, root_state.as_ref());
        configure_popup_overlay(flyout);
    }
}

fn is_valid_target(target: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), target.type_index()) && is_ui_element(target)
}

/// `CFrameworkElement::GetGlobalBoundsLogical(ignoreClipping = TRUE)`: the target's bounds
/// transformed to the tree root.
pub(crate) fn element_root_bounds(element: &Strong<DependencyObject>) -> RectF {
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
    // `PreparePresenter` (FlyoutBase_partial.cpp:1907-1920).
    events::add_framework_handler_record(
        &presenter,
        EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
        on_presenter_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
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
/// AllowFocusOnInteraction reach the presenter.
///
/// The target's FlowDirection is forwarded to the presenter but not to the popup: in WinUI the
/// presenter's visual parent is the LTR `PopupPanel` (not the popup), so the presenter is the
/// element whose direction differs from its parent and is mirrored (`GetFlowDirectionTransform`).
/// In this port the popup is the presenter's parent in the transform chain, so setting the same
/// direction on it would suppress the presenter's mirror (Uno `Given_FlowDirection`).
fn forward_target_properties_to_presenter(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) {
    let (_, presenter) = state(flyout, |state| (state.popup.clone(), state.presenter.clone()))
        .unwrap_or((None, None));
    let flow_direction = target.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION));
    if let Some(presenter) = &presenter {
        let data_context = target.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
        let _ = presenter.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION),
            flow_direction,
        );
        let allow = allow_focus_on_interaction(flyout)
            && prop_bool(target, PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION, true);
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION),
            Value::Bool(allow),
        );
        let _ = presenter.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED),
            Value::Bool(allow_focus_when_disabled(flyout)),
        );
    }
    forward_theme_to_presenter(flyout);
}

/// `FlyoutBase::ForwardThemeToPresenter` (FlyoutBase_partial.cpp:1535-1593): the presenter and
/// the popup take the theme of the placement target, and an open sub-menu that of its menu.
fn forward_theme_to_presenter(flyout: &Strong<DependencyObject>) {
    let Some((Some(presenter), popup, overridden)) = state(flyout, |state| {
        (state.presenter.clone(), state.popup.clone(), state.presenter_theme_overridden)
    }) else {
        return;
    };
    let overridden =
        popup::forward_requested_theme(target(flyout), &presenter, popup.as_ref(), overridden);
    state_mut(flyout, |state| state.presenter_theme_overridden = overridden);
    crate::menu_flyout_sub_item::forward_theme_to_sub_menu_of(&presenter);
}

/// The target's theme changed while its flyout is open (`FlyoutBase::SetPlacementTarget`,
/// FlyoutBase_partial.cpp:2992-2997).
extern "C" fn on_target_theme_changed(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    for flyout in snapshot_open_flyouts() {
        if target(&flyout).is_some_and(|target| std::ptr::eq(&*target, sender)) {
            forward_theme_to_presenter(&flyout);
        }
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

/// `FlyoutBase::SetPopupLightDismissBehavior` (FlyoutBase_partial.cpp:1427-1457): enables
/// light dismiss and, in the transient modes, makes input pass through the dismiss layer by
/// pointing the popup's `OverlayInputPassThroughElement` at the root visual. The root visual is
/// `m_wrRootVisual`: the placement target's root (`root_state`), never the most recently
/// registered root. The owned element is set only when `OverlayInputPassThroughElement` is
/// null (FlyoutBase_partial.cpp:1436-1449), so a user-set element is never replaced.
fn set_popup_light_dismiss_behavior(
    flyout: &DependencyObject,
    popup: &DependencyObject,
    root_state: Option<&Rc<ContentRootState>>,
) {
    let _ = Popup::set_is_light_dismiss_enabled(popup, true);
    let pass_through_all =
        state(flyout, |state| state.should_overlay_pass_through_all_input).unwrap_or(false);
    if pass_through_all {
        if overlay_input_pass_through_element(flyout).is_none()
            && let Some(root_visual) = root_state.and_then(|state| state.root_visual())
        {
            let _ = set_overlay_input_pass_through_element(flyout, Some(&root_visual));
            state_mut(flyout, |state| {
                state.owns_overlay_pass_through_element = true;
            });
        }
    } else if state(flyout, |state| state.owns_overlay_pass_through_element).unwrap_or(false) {
        let _ = set_overlay_input_pass_through_element(flyout, None);
        state_mut(flyout, |state| {
            state.owns_overlay_pass_through_element = false;
        });
    }
    let element = overlay_input_pass_through_element(flyout);
    popup::set_overlay_input_pass_through_element(popup, element.as_ref());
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

/// The size a presenter wants, without its margin: the `ActualWidth`/`ActualHeight` its next
/// layout gives it, measured now. The presenter must be live, because its style and template
/// apply when it enters the tree.
pub(crate) fn natural_presenter_size(presenter: &Strong<DependencyObject>) -> SizeF {
    UIElement::measure(
        presenter,
        SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        },
    );
    let desired = UIElement::desired_size(presenter);
    let (left, top, right, bottom) = crate::framework_element::margin(presenter);
    SizeF {
        width: (desired.width - left - right).max(0.0),
        height: (desired.height - top - bottom).max(0.0),
    }
}

/// `FlyoutBase::PerformPlacement` (FlyoutBase_partial.cpp:1754-1905): places the open flyout's
/// presenter against the target (or a show-options point) inside the root bounds, and reduces
/// it when it does not fit. No borrow of the state is held across a property change (D-08).
fn perform_placement(flyout: &Strong<DependencyObject>, presenter_size: SizeF) {
    let (popup, presenter) = state(flyout, |state| (state.popup.clone(), state.presenter.clone()))
        .unwrap_or((None, None));
    let (Some(popup), Some(presenter), Some(target)) = (popup, presenter, target(flyout)) else {
        return;
    };
    let Some(root_state) = popup::registered_root_state(&popup) else {
        return;
    };
    // The bounds of show time serve a target that has left the tree since (:1792-1800).
    if live_tree::is_live(&target) {
        let bounds = element_root_bounds(&target);
        state_mut(flyout, |state| state.placement_target_bounds = bounds);
    }
    let root_size = root_state.size();
    let available = RectF {
        x: 0.0,
        y: 0.0,
        width: root_size.width,
        height: root_size.height,
    };
    let is_target_position_set =
        state(flyout, |state| state.is_target_position_set).unwrap_or(false);
    let (rect, popup_offset) = if is_target_position_set {
        let placement = effective_placement(flyout);
        let rtl = prop_enum(&target, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 0) == 1;
        let is_menu_flyout = is_assignable_from(TypeIndex(TYPE_MENUFLYOUT), flyout.type_index());
        let (is_positioned_at_point, target_position, exclusion_rect) = state(flyout, |state| {
            (state.is_positioned_at_point, state.target_position, state.exclusion_rect)
        })
        .unwrap_or_default();
        let (offsets, rect) = flyout_base_placement::update_target_position(
            placement,
            rtl,
            is_positioned_at_point,
            target_position,
            presenter_size,
            exclusion_rect,
            available,
            is_menu_flyout,
        );
        // Right to left, WinUI's offset is the right edge, because its popup has the direction
        // of the target. The popup here is always left to right, so it takes the left edge
        // (tracking/deviations/05-26-flyout-flow-direction-mirror.md).
        (rect, PointF { x: rect.x, y: offsets.y })
    } else {
        let (mut effective, justification, target_bounds, allow_fallbacks, allow_resizing) =
            state(flyout, |state| {
                (
                    state.major_placement,
                    state.preferred_justification,
                    state.placement_target_bounds,
                    state.allow_placement_fallbacks,
                    state.allow_presenter_resizing,
                )
            })
            .unwrap_or_default();
        let rect = flyout_base_placement::calculate_placement(
            &mut effective,
            justification,
            allow_fallbacks,
            allow_resizing,
            target_bounds,
            presenter_size,
            min_size_of(&presenter),
            max_size_of(&presenter),
            available,
            false,
        );
        (rect, PointF { x: rect.x, y: rect.y })
    };
    let _ = Popup::set_horizontal_offset(&popup, f64::from(popup_offset.x));
    let _ = Popup::set_vertical_offset(&popup, f64::from(popup_offset.y));
    crate::menu_flyout_sub_item::place_sub_menu_of(&presenter);
    let resized = rect.width != presenter_size.width || rect.height != presenter_size.height;
    if !resized {
        return;
    }
    // Marked before the size is set, which can lead back here.
    state_mut(flyout, |state| state.presenter_resized = true);
    for (property, natural, reduced) in [
        (PROP_FRAMEWORKELEMENT_WIDTH, presenter_size.width, rect.width),
        (PROP_FRAMEWORKELEMENT_HEIGHT, presenter_size.height, rect.height),
    ] {
        if natural != reduced {
            let _ = presenter.set_value(PropertyIndex(property), Value::F64(f64::from(reduced)));
        }
    }
    // The popup has no parent, so the presenter's new size does not reach the content. The
    // layout that raised SizeChanged runs again only for dirty content.
    if let Some(content) = root_state.root_visual() {
        UIElement::invalidate_measure(&content);
    }
}

/// `FlyoutBase::OnPresenterSizeChanged` (FlyoutBase_partial.cpp:2185-2204): places the flyout
/// again, unless the placement itself resized the presenter. The presenter's parent is the
/// popup, which knows its flyout weakly: a flyout that is gone or closed does nothing.
extern "C" fn on_presenter_size_changed(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(size) = args.size_changed().map(|args| args.new_size) else {
        return;
    };
    let Some(flyout) = sender.parent().and_then(|popup| popup::associated_flyout(&popup)) else {
        return;
    };
    if is_open(&flyout) && !state(&flyout, |state| state.presenter_resized).unwrap_or(true) {
        perform_placement(
            &flyout,
            SizeF {
                width: size.width as f32,
                height: size.height as f32,
            },
        );
    }
}

fn raise_flyout_event(flyout: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(flyout.clone()));
    events::raise_direct_event(flyout, EventIndex(event), &mut args);
}

/// `FlyoutBase::OnClosing` (FlyoutBase_partial.cpp:2081-2106): raises `Closing` with a
/// `FlyoutBaseClosingEventArgs` payload and returns whether a handler cancelled the close.
fn raise_closing_event(flyout: &Strong<DependencyObject>) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(flyout.clone()));
    args.set_payload(FlyoutBaseClosingEventArgs::new());
    events::raise_direct_event(flyout, EventIndex(EVENT_FLYOUTBASE_CLOSING), &mut args);
    args.payload::<FlyoutBaseClosingEventArgs>()
        .is_some_and(FlyoutBaseClosingEventArgs::cancel)
}

/// `CPopup::OnClosing` -> `FlyoutBase::OnClosing` (Popup.cpp:3579-3591): called by the popup
/// layer before a light-dismiss, Escape or window-deactivation close.
pub(crate) fn on_popup_closing(flyout: &Strong<DependencyObject>) -> bool {
    raise_closing_event(flyout)
}

/// `FlyoutBase.ShowAtImpl` (FlyoutBase_partial.cpp:925-949): shows the flyout against `target`
/// with the flyout's `ShowMode` and no options.
pub fn show_at(
    flyout: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) -> Result<(), PropertyError> {
    show_at_impl(
        flyout,
        Some(target),
        ShowOptionsData {
            position: None,
            exclusion_rect: None,
            placement: flyout_base_placement::PLACEMENT_AUTO,
            show_mode: show_mode(flyout),
        },
    )
}

/// The options `ShowAtWithOptions` reads from a `FlyoutShowOptions` object.
#[derive(Clone, Copy, Default)]
struct ShowOptionsData {
    position: Option<PointF>,
    exclusion_rect: Option<RectF>,
    placement: i64,
    show_mode: i64,
}

/// `FlyoutBase.ShowAt(target, options)` (FlyoutBase_partial.cpp:951-1123).
pub fn show_at_with_options(
    flyout: &Strong<DependencyObject>,
    target: Option<&Strong<DependencyObject>>,
    options: Option<&Strong<DependencyObject>>,
) -> Result<(), PropertyError> {
    let mut data = ShowOptionsData {
        position: None,
        exclusion_rect: None,
        placement: flyout_base_placement::PLACEMENT_AUTO,
        show_mode: 0,
    };
    if let Some(options) = options {
        data.position = crate::flyout_show_options::FlyoutShowOptions::position(options);
        data.exclusion_rect = crate::flyout_show_options::FlyoutShowOptions::exclusion_rect(options);
        data.placement = crate::flyout_show_options::FlyoutShowOptions::placement(options);
        data.show_mode = crate::flyout_show_options::FlyoutShowOptions::show_mode(options);
    }
    show_at_impl(flyout, target, data)
}

fn show_at_impl(
    flyout: &Strong<DependencyObject>,
    target: Option<&Strong<DependencyObject>>,
    options: ShowOptionsData,
) -> Result<(), PropertyError> {
    // T-05-45: non-finite options are rejected before any state changes (E_INVALIDARG).
    if let Some(position) = options.position
        && (!position.x.is_finite() || !position.y.is_finite())
    {
        return Err(PropertyError::InvalidValue);
    }
    if let Some(rect) = options.exclusion_rect
        && (!rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
            || rect.width < 0.0
            || rect.height < 0.0)
    {
        return Err(PropertyError::InvalidValue);
    }

    // Resolve the placement target: a missing target with a `Position` uses the root visual
    // (`ShowAtWithOptionsImpl`, FlyoutBase_partial.cpp:1083-1093); missing both is E_INVALIDARG.
    let root_target;
    let target = match target {
        Some(target) => target,
        None => {
            if options.position.is_none() {
                return Err(PropertyError::InvalidValue);
            }
            let Some(root_visual) = most_recent_root_state().and_then(|state| state.root_visual())
            else {
                return Err(PropertyError::InvalidValue);
            };
            root_target = root_visual;
            &root_target
        }
    };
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
    // `XamlRoot = placementTarget?.XamlRoot` (Uno FlyoutBase.cs ShowAtCore), set before Opening.
    let target_xaml_root = UIElement::xaml_root(target);
    state_mut(flyout, |state| {
        state.xaml_root = target_xaml_root
            .as_ref()
            .map(|root| std::rc::Rc::downgrade(root.state()));
    });

    // `ShowAtWithOptionsImpl`: the placement override applies only to this show.
    let has_override = options.placement != flyout_base_placement::PLACEMENT_AUTO;
    let placement = if has_override {
        options.placement
    } else {
        prop_enum(flyout, PROP_FLYOUTBASE_PLACEMENT, flyout_base_placement::PLACEMENT_TOP)
    };
    if !flyout_base_placement::is_valid_placement(placement) {
        return Err(PropertyError::InvalidValue);
    }
    let major = flyout_base_placement::major_placement_from(placement);
    let justification = flyout_base_placement::justification_from(placement);
    let target_bounds = element_root_bounds(target);

    // Transform `Position` / `ExclusionRect` from target coordinates to root coordinates
    // (`placementTarget->TransformToVisual(nullptr)`, FlyoutBase_partial.cpp:1003-1069).
    let root_size = root_state.size();
    let matrix = UIElement::transform_to_visual(target, None);
    let transform_point = |point: PointF| PointF {
        x: (matrix.m11 * f64::from(point.x)
            + matrix.m21 * f64::from(point.y)
            + matrix.offset_x) as f32,
        y: (matrix.m12 * f64::from(point.x)
            + matrix.m22 * f64::from(point.y)
            + matrix.offset_y) as f32,
    };
    let position = options.position.map(|point| {
        let transformed = transform_point(point);
        // Clamp the target position inside the root bounds (FlyoutBase_partial.cpp:1045-1047).
        // `.max(0.0).min(hi)` keeps a negative root size from panicking (`clamp` requires
        // min <= max).
        PointF {
            x: transformed.x.max(0.0).min(root_size.width.max(0.0)),
            y: transformed.y.max(0.0).min(root_size.height.max(0.0)),
        }
    });
    let exclusion_rect = options.exclusion_rect.map(|rect| {
        let corners = [
            (rect.x, rect.y),
            (rect.x + rect.width, rect.y),
            (rect.x, rect.y + rect.height),
            (rect.x + rect.width, rect.y + rect.height),
        ];
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (x, y) in corners {
            let mapped = transform_point(PointF { x, y });
            min_x = min_x.min(mapped.x);
            min_y = min_y.min(mapped.y);
            max_x = max_x.max(mapped.x);
            max_y = max_y.max(mapped.y);
        }
        RectF {
            x: min_x,
            y: min_y,
            width: (max_x - min_x).max(0.0),
            height: (max_y - min_y).max(0.0),
        }
    });
    let is_positioned_at_point = position.is_some();

    // The content's edits are committed while it leaves, and WinUI raises their events after the
    // close. So a flyout that a handler shows there, or in `Popup.Closed` or `Closed`, opens when the
    // close is complete.
    let raising_closed = state(flyout, |state| state.raising_closed).unwrap_or(false);
    if raising_closed || popup_of(flyout).is_some_and(|popup| {
        popup::is_closing(&popup) || (is_open(flyout) && !popup::is_open(&popup))
    }) {
        state_mut(flyout, |state| state.show_after_close = Some((target.downgrade(), options)));
        return Ok(());
    }

    // `CheckAndHandleOpenFlyout` (FlyoutBase_partial.cpp:1691-1752): the same flyout open on
    // the same target and point ignores the call; otherwise it closes first (cancellable).
    if is_open(flyout) {
        let (same_target, same_position) = state(flyout, |state| {
            let same_target = state
                .target
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|current| current.ptr_eq(target));
            let same_position = is_positioned_at_point == state.is_target_position_set
                && (!is_positioned_at_point
                    || position.is_some_and(|position| {
                        position.x == state.target_position.x
                            && position.y == state.target_position.y
                    }));
            (same_target, same_position)
        })
        .unwrap_or((false, false));
        if same_target && same_position {
            return Ok(());
        }
        hide_internal(flyout);
        if is_open(flyout) {
            return Ok(());
        }
    }

    state_mut(flyout, |state| {
        state.target = Some(target.downgrade());
        state.major_placement = major;
        state.preferred_justification = justification;
        state.placement_target_bounds = target_bounds;
        state.allow_placement_fallbacks = true;
        state.has_placement_override = has_override;
        if has_override {
            state.placement_override = options.placement;
        }
        state.is_positioned_at_point = is_positioned_at_point;
        state.is_target_position_set = is_positioned_at_point;
        if let Some(position) = position {
            state.target_position = position;
        }
        state.exclusion_rect = exclusion_rect.unwrap_or_default();
    });

    update_state_to_show_mode(flyout, options.show_mode);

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

    set_popup_light_dismiss_behavior(flyout, &popup, Some(root_state));
    configure_popup_overlay(flyout);
    let should_take_focus = state(flyout, |state| state.should_take_focus).unwrap_or(true);
    popup::set_should_take_focus(&popup, should_take_focus);

    // `Open` (FlyoutBase_partial.cpp:1284-1303): undo the size an earlier placement forced. As
    // in Uno (`FlyoutBase.ResetPresenterSize`, FlyoutBase.cs:1114), the value is cleared and
    // not set to NaN, so the Width or Height of a presenter style still applies. `Full` is
    // sized by the placement, so its content is not measured without a limit first. Shown at a
    // point it is not, and keeps its own size (WinUI leaves it at 1x1 there, :3616-3621).
    let is_full = state(flyout, |state| {
        state.major_placement == MajorPlacementMode::Full && !state.is_target_position_set
    })
    .unwrap_or(false);
    for property in [PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_HEIGHT] {
        let property = PropertyIndex(property);
        let _ = if is_full {
            presenter.set_value(property, Value::F64(1.0))
        } else {
            presenter.clear_value(property)
        };
    }
    state_mut(flyout, |state| state.presenter_resized = false);

    // `Open` -> `OnOpening` (FlyoutBase_partial.cpp:1305-1310, 2144-2183).
    state_mut(flyout, |state| state.opening_canceled = false);
    raise_flyout_event(flyout, EVENT_FLYOUTBASE_OPENING);
    if state(flyout, |state| state.opening_canceled).unwrap_or(false) {
        return Ok(());
    }
    // FlyoutBase::ApplyTargetPosition seeds the popup with the requested point.
    // A zero-size presenter never raises SizeChanged to refine these offsets.
    if let Some(point) = state(flyout, |s| s.is_target_position_set.then_some(s.target_position)).flatten() {
        Popup::set_horizontal_offset(&popup, f64::from(point.x))?;
        Popup::set_vertical_offset(&popup, f64::from(point.y))?;
    }
    // WinUI follows the target from here on; an `Opening` handler may have changed its theme.
    forward_theme_to_presenter(flyout);

    // `Open` gives the popup the placement target's visual tree before `put_IsOpen`
    // (`CPopup::SetVisualTree`, FlyoutBase_partial.cpp:1329-1337).
    popup::set_visual_tree_root(&popup, root_state);
    // `is_open` is stored before the popup opens: an `Opened` handler that hides re-enters
    // through `on_popup_closed`, so storing it afterwards would overwrite that state. Roll it
    // back if the popup refuses to open.
    state_mut(flyout, |state| state.is_open = true);
    if let Err(error) = Popup::set_is_open(&popup, true) {
        state_mut(flyout, |state| state.is_open = false);
        return Err(error);
    }
    Ok(())
}

/// `FlyoutBase::HideImpl` (FlyoutBase_partial.cpp:1193-1236): raises `Closing` first (which
/// may cancel), then closes the popup (whose close raises `Closed`). Returns whether a
/// handler cancelled the close.
///
/// A call that comes from a `Closing` handler, or from a child flyout that this flyout is shown at,
/// does nothing: the running call hides the flyout. WinUI would call itself without an end there.
fn hide_internal(flyout: &Strong<DependencyObject>) -> bool {
    if state_mut(flyout, |state| std::mem::replace(&mut state.hiding, true)).unwrap_or(false) {
        return false;
    }
    if raise_closing_event(flyout) {
        state_mut(flyout, |state| state.hiding = false);
        return true;
    }
    if is_assignable_from(TypeIndex(TYPE_MENUFLYOUT), flyout.type_index()) {
        crate::menu_flyout::close_sub_menu(flyout);
    }
    state_mut(flyout, |state| {
        state.opening_canceled = true;
        state.show_after_close = None;
    });
    // "Hide any child flyouts above this instance" (:1207-1223), while its content is still in
    // the tree: a child flyout is one shown at an element of this flyout's presenter
    // (`FindParentFlyoutFromElement`, :3653-3730).
    if let Some(presenter) = presenter(flyout) {
        for child in snapshot_open_flyouts() {
            if !child.ptr_eq(flyout)
                && is_open(&child)
                && target(&child).is_some_and(|target| is_self_or_ancestor(&target, &presenter))
            {
                hide_internal(&child);
            }
        }
    }
    // A handler that runs from here on may have shown the flyout again, and can hide it.
    state_mut(flyout, |state| state.hiding = false);
    let popup = state(flyout, |state| state.popup.clone()).flatten();
    if let Some(popup) = popup
        && popup::is_open(&popup)
    {
        popup::set_open(&popup, false);
    }
    false
}

/// `FlyoutBase.Hide` — the public entry point.
pub fn hide(flyout: &Strong<DependencyObject>) {
    hide_internal(flyout);
}

/// `FlyoutBase.XamlRoot`: the root of the placement target the flyout is shown against (or the
/// logical owner for a `Button.Flyout` before it is shown).
pub fn xaml_root(flyout: &DependencyObject) -> Option<crate::xaml_root::XamlRoot> {
    let stored = state(flyout, |state| state.xaml_root.clone())
        .flatten()
        .and_then(|weak| weak.upgrade())
        .map(crate::xaml_root::XamlRoot::from_state);
    if stored.is_some() {
        return stored;
    }
    let owner = state(flyout, |state| state.attached_owner.clone())
        .flatten()
        .and_then(|owner| owner.upgrade());
    owner.and_then(|owner| UIElement::xaml_root(&owner))
}

/// Records the flyout's logical owner (`Button.Flyout`), for `XamlRoot` before the flyout opens.
pub(crate) fn set_attached_owner(
    flyout: &DependencyObject,
    owner: Option<&Strong<DependencyObject>>,
) {
    state_mut(flyout, |state| {
        state.attached_owner = owner.map(|owner| owner.downgrade());
    });
}

/// The flyout's logical owner (`Button.Flyout`), while it is alive.
pub(crate) fn attached_owner(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
    state(flyout, |state| state.attached_owner.clone()).flatten().and_then(|owner| owner.upgrade())
}

/// Sets `MenuFlyout.Items` (the flyout owns the collection).
pub(crate) fn set_menu_items(
    flyout: &DependencyObject,
    items: Option<Strong<DependencyObject>>,
) {
    state_mut(flyout, |state| state.menu_items = items);
}

/// `MenuFlyout.Items`, while the flyout is alive.
pub(crate) fn menu_items(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
    state(flyout, |state| state.menu_items.clone()).flatten()
}

/// Sets `CommandBarFlyout.PrimaryCommands`/`SecondaryCommands` (the flyout owns them).
pub(crate) fn set_command_collections(flyout: &DependencyObject, collections: [Strong<DependencyObject>; 2]) {
    state_mut(flyout, |state| state.command_collections = Some(collections));
}

/// `CommandBarFlyout.PrimaryCommands` (`index` 0) or `SecondaryCommands` (1).
pub(crate) fn command_collection(flyout: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
    state(flyout, |state| state.command_collections.as_ref().map(|all| all[index].clone())).flatten()
}

/// `MenuFlyout.InputDeviceTypeUsedToOpen` (0 = None; no device tracking yet).
pub(crate) fn input_device_type_used_to_open(flyout: &DependencyObject) -> i64 {
    state(flyout, |state| state.input_device_type_used_to_open).unwrap_or(0)
}

/// Sets `InputDeviceTypeUsedToOpen` (for hosts/tests that know the opening device).
pub fn set_input_device_type_used_to_open(
    flyout: &DependencyObject,
    device_type: i64,
) -> Result<(), PropertyError> {
    state_mut(flyout, |state| state.input_device_type_used_to_open = device_type);
    Ok(())
}

/// `FlyoutBase.AllowFocusWhenDisabled` (default false).
pub fn allow_focus_when_disabled(flyout: &DependencyObject) -> bool {
    prop_bool(flyout, PROP_FLYOUTBASE_ALLOWFOCUSWHENDISABLED, false)
}

/// Sets `FlyoutBase.AllowFocusWhenDisabled`.
pub fn set_allow_focus_when_disabled(
    flyout: &DependencyObject,
    value: bool,
) -> Result<(), PropertyError> {
    flyout.set_value(
        PropertyIndex(PROP_FLYOUTBASE_ALLOWFOCUSWHENDISABLED),
        Value::Bool(value),
    )
}

fn add_open_flyout(flyout: &Strong<DependencyObject>) {
    OPEN_FLYOUTS.with(|open| {
        let mut open = open.borrow_mut();
        open.retain(|entry| entry.upgrade().is_some());
        open.push(flyout.downgrade());
    });
}

fn remove_open_flyout(flyout: &DependencyObject) {
    OPEN_FLYOUTS.with(|open| {
        open.borrow_mut()
            .retain(|entry| entry.upgrade().is_some_and(|current| !std::ptr::eq(&*current, flyout)));
    });
}

fn snapshot_open_flyouts() -> Vec<Strong<DependencyObject>> {
    OPEN_FLYOUTS.with(|open| {
        let mut open = open.borrow_mut();
        open.retain(|entry| entry.upgrade().is_some());
        open.iter().filter_map(Weak::upgrade).collect()
    })
}

/// `FlyoutBase::OnPresenterLoaded` (FlyoutBase_partial.cpp:2206-2294): called after the popup
/// opened. Moves focus into the first focusable element in `Standard` mode, then raises `Opened`.
pub(crate) fn on_popup_opened(flyout: &Strong<DependencyObject>) {
    // A `Popup.Opened` handler closed the flyout and showed it again: this is the older call.
    if snapshot_open_flyouts().iter().any(|open| open.ptr_eq(flyout)) {
        return;
    }
    state_mut(flyout, |state| state.is_open = true);
    add_open_flyout(flyout);
    if let Some(target) = target(flyout) {
        let token = events::add_framework_handler_record(
            &target,
            EventIndex(EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED),
            on_target_theme_changed,
            std::ptr::null_mut(),
            None,
            false,
        );
        state_mut(flyout, |state| state.target_theme_token = Some(token));
    }
    let should_take_focus = state(flyout, |state| state.should_take_focus).unwrap_or(true);
    if should_take_focus
        && let Some(presenter) = state(flyout, |state| state.presenter.clone()).flatten()
    {
        // WinUI moves focus on Loaded, after the template has realized the menu items.
        // Popup.Opened runs earlier here, so realize the focus targets before the walk.
        UIElement::measure(&presenter, SizeF { width: f32::INFINITY, height: f32::INFINITY });
        let focus_target = focus_properties::first_focusable_element(&presenter).unwrap_or(presenter);
        let _ = focus_element(&focus_target, FocusState::Programmatic);
    }
    raise_flyout_event(flyout, EVENT_FLYOUTBASE_OPENED);
}

/// `FlyoutBase::OnPresenterUnloaded` / `OnClosed` (FlyoutBase_partial.cpp:2108-2126,
/// 2297-2350): called after the popup closed; resets state, then raises `Closed`.
pub(crate) fn on_popup_closed(flyout: &Strong<DependencyObject>, silent: bool) {
    let was_open = state(flyout, |state| state.is_open).unwrap_or(false);
    let token = state_mut(flyout, |state| state.target_theme_token.take()).flatten();
    if let (Some(target), Some(token)) = (target(flyout), token) {
        events::remove_handler_record(&target, token);
    }
    state_mut(flyout, |state| {
        state.is_open = false;
        state.is_target_position_set = false;
        state.is_positioned_at_point = false;
        state.has_placement_override = false;
        // `m_ownsOverlayInputPassThroughElement` is kept across close (WinUI never clears it
        // there): a later Standard show clears the owned element (FlyoutBase_partial.cpp:1455).
        state.target = None;
        state.opening_canceled = false;
    });
    remove_open_flyout(flyout);
    if !silent && was_open {
        state_mut(flyout, |state| state.raising_closed = true);
        raise_flyout_event(flyout, EVENT_FLYOUTBASE_CLOSED);
        state_mut(flyout, |state| state.raising_closed = false);
    }
    show_after_close(flyout, silent);
}

/// Shows the flyout when app code asked for it during the close that is complete now, unless its
/// content root goes away (`silent`). A flyout that closes while it opens for this reason stays
/// closed, because handlers that show and hide it in turn would never end.
fn show_after_close(flyout: &Strong<DependencyObject>, silent: bool) {
    let (request, again) = state_mut(flyout, |state| (state.show_after_close.take(), state.showing_after_close))
        .unwrap_or_default();
    if let Some((target, options)) = request
        && let Some(target) = target.upgrade()
        && !silent
        && !again
        && !is_open(flyout)
    {
        state_mut(flyout, |state| state.showing_after_close = true);
        // The call was checked when it was made.
        let _ = show_at_impl(flyout, Some(&target), options);
        state_mut(flyout, |state| state.showing_after_close = false);
    }
}

/// A placement target leaving the live tree hides the flyout (`FlyoutBase::SetPlacementTarget`
/// Unloaded handler, FlyoutBase_partial.cpp:2986-2990).
pub(crate) fn on_element_leaving(element: &DependencyObject) {
    let Some(leaving) = Weak::from_ref(element).upgrade() else {
        return;
    };
    for flyout in snapshot_open_flyouts() {
        if !is_open(&flyout) {
            continue;
        }
        let Some(target) = target(&flyout) else {
            continue;
        };
        // The target leaves, or an ancestor of the target leaves (so the target leaves with it).
        if is_self_or_ancestor(&target, &leaving) {
            hide_internal(&flyout);
        }
    }
}

/// `FlyoutBase::OnRootVisualPointerMoved` (FlyoutBase_partial.cpp:2428-2492): closes a flyout
/// in `TransientWithDismissOnPointerMoveAway` mode when the pointer is more than 80px away
/// from the presenter bounds. Only flyouts whose popup belongs to `root_state` are evaluated,
/// so a pointer move in one window does not dismiss a flyout in another (WR-05).
pub(crate) fn on_pointer_moved(root_state: &Rc<ContentRootState>, point: PointF) {
    if !point.x.is_finite() || !point.y.is_finite() {
        return;
    }
    for flyout in snapshot_open_flyouts() {
        if !is_open(&flyout) {
            continue;
        }
        if !state(&flyout, |state| state.should_hide_if_pointer_moves_away).unwrap_or(false) {
            continue;
        }
        let Some(presenter) = state(&flyout, |state| state.presenter.clone()).flatten() else {
            continue;
        };
        let popup_root = popup_of(&flyout)
            .and_then(|popup| popup::registered_root_state(&popup))
            .or_else(|| root_state_for_element(&presenter));
        if !popup_root.is_some_and(|root| Rc::ptr_eq(&root, root_state)) {
            continue;
        }
        let bounds = element_root_bounds(&presenter);
        let left = bounds.x;
        let top = bounds.y;
        let right = left + bounds.width;
        let bottom = top + bounds.height;
        let x_distance = if point.x < left {
            left - point.x
        } else if point.x > right {
            point.x - right
        } else {
            0.0
        };
        let y_distance = if point.y < top {
            top - point.y
        } else if point.y > bottom {
            point.y - bottom
        } else {
            0.0
        };
        if x_distance * x_distance + y_distance * y_distance > 6400.0 {
            hide_internal(&flyout);
        }
    }
}

/// The flyout's popup, if it has been created.
pub(crate) fn popup_of(flyout: &DependencyObject) -> Option<Strong<DependencyObject>> {
    state(flyout, |state| state.popup.clone()).flatten()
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
    events::add_handler_record(flyout, EventIndex(event), handler, ctx, release, false)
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

/// `FlyoutBaseClosingEventArgs`: the payload of `FlyoutBase.Closing`; `Cancel` stops the close
/// (`FlyoutBase::OnClosing`, FlyoutBase_partial.cpp:2081-2106).
#[derive(Clone, Copy, Debug, Default)]
pub struct FlyoutBaseClosingEventArgs {
    cancel: bool,
}

impl FlyoutBaseClosingEventArgs {
    /// Fresh args with `Cancel` false.
    pub fn new() -> Self {
        Self::default()
    }

    /// `FlyoutBaseClosingEventArgs.Cancel`.
    pub fn cancel(&self) -> bool {
        self.cancel
    }

    /// Sets `FlyoutBaseClosingEventArgs.Cancel`.
    pub fn set_cancel(&mut self, cancel: bool) {
        self.cancel = cancel;
    }
}

/// `FlyoutBase.GetAttachedFlyout` (`FlyoutBase_AttachedFlyout` attached property).
pub fn get_attached_flyout(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_FLYOUTBASE_ATTACHEDFLYOUT)) {
        Value::Object(flyout) if is_flyout_base(&flyout) => Some(flyout),
        _ => None,
    }
}

/// `FlyoutBase.SetAttachedFlyout` (`FlyoutBase_AttachedFlyout` attached property).
pub fn set_attached_flyout(
    element: &DependencyObject,
    flyout: Option<&Strong<DependencyObject>>,
) -> Result<(), PropertyError> {
    let value = match flyout {
        Some(flyout) => Value::Object(flyout.clone()),
        None => Value::Null,
    };
    element.set_value(PropertyIndex(PROP_FLYOUTBASE_ATTACHEDFLYOUT), value)
}

thread_local! {
    /// The flyouts whose `TryInvokeKeyboardAccelerator` is running on this thread.
    static TRY_INVOKE_IN_PROGRESS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// `FlyoutBase::TryInvokeKeyboardAcceleratorImpl` (FlyoutBase_partial.cpp:3878-3882): runs the
/// `OnProcessKeyboardAccelerators` virtual (`OnProcessKeyboardAcceleratorsImpl`, :3884: the base
/// does nothing; `Flyout` searches its content, `MenuFlyout` its items). Open or not: a closed
/// flyout's content is searched too, which is how `Button.Flyout` accelerators fire.
///
/// A flyout already being searched on this thread is skipped (T-08-50): a flyout whose content
/// holds an element that owns the same flyout would otherwise recurse without end. WinUI has no
/// such guard; the shape cannot arise from markup, only from code sharing one flyout.
pub fn try_invoke_keyboard_accelerator(
    flyout: &Strong<DependencyObject>,
    args: &mut crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs,
) {
    let key = &**flyout as *const DependencyObject as usize;
    let entered = TRY_INVOKE_IN_PROGRESS.with(|stack| {
        let mut stack = stack.borrow_mut();
        if stack.contains(&key) {
            return false;
        }
        stack.push(key);
        true
    });
    if !entered {
        return;
    }
    if is_assignable_from(TypeIndex(TYPE_MENUFLYOUT), flyout.type_index()) {
        crate::menu_flyout::on_process_keyboard_accelerators(flyout, args);
    } else if is_assignable_from(TypeIndex(TYPE_FLYOUT), flyout.type_index()) {
        crate::flyout::on_process_keyboard_accelerators(flyout, args);
    }
    TRY_INVOKE_IN_PROGRESS.with(|stack| {
        stack.borrow_mut().retain(|entry| *entry != key);
    });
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

    /// `FlyoutBase.ShowAt(target, options)`.
    pub fn show_at_with_options(
        flyout: &Strong<DependencyObject>,
        target: Option<&Strong<DependencyObject>>,
        options: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::show_at_with_options(flyout, target, options)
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

    /// `FlyoutBase.AllowFocusWhenDisabled`.
    pub fn allow_focus_when_disabled(flyout: &DependencyObject) -> bool {
        crate::flyout_base::allow_focus_when_disabled(flyout)
    }

    /// Sets `FlyoutBase.AllowFocusWhenDisabled`.
    pub fn set_allow_focus_when_disabled(
        flyout: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::set_allow_focus_when_disabled(flyout, value)
    }

    /// `FlyoutBase.XamlRoot`: the placement target's root (or the `Button.Flyout` owner's).
    pub fn xaml_root(flyout: &DependencyObject) -> Option<crate::xaml_root::XamlRoot> {
        crate::flyout_base::xaml_root(flyout)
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

    /// `FlyoutBase.GetAttachedFlyout(element)`.
    pub fn get_attached_flyout(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
        crate::flyout_base::get_attached_flyout(element)
    }

    /// `FlyoutBase.SetAttachedFlyout(element, flyout)`.
    pub fn set_attached_flyout(
        element: &DependencyObject,
        flyout: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        crate::flyout_base::set_attached_flyout(element, flyout)
    }

    /// `FlyoutBaseFactory::ShowAttachedFlyout` (FlyoutBase_partial.cpp:3118-3137): shows the
    /// element's attached flyout against it; a no-op when none is attached.
    pub fn show_attached_flyout(element: &Strong<DependencyObject>) {
        if let Some(flyout) = crate::flyout_base::get_attached_flyout(element) {
            let _ = crate::flyout_base::show_at(&flyout, element);
        }
    }

    /// `FlyoutBase.TryInvokeKeyboardAccelerator(args)`.
    pub fn try_invoke_keyboard_accelerator(
        flyout: &Strong<DependencyObject>,
        args: &mut crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs,
    ) {
        crate::flyout_base::try_invoke_keyboard_accelerator(flyout, args);
    }
}
