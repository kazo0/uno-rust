//! `Microsoft.UI.Xaml.Controls.ToolTip`: the open/close/placement members of WinUI's tooltip
//! with a code-built presenter (TREE-08, D-09, D-10, D-11).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTipService_Partial.cpp (ToolTipPositioning)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToolTip/ToolTip.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToolTip/ToolTipPositioning.cs
//! Implements: Microsoft.UI.Xaml.Controls.ToolTip
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs
//!
//! `ToolTip` is a `ContentControl` shown with no `ControlTemplate` (D-11): its measure and
//! arrange host `Content` directly when no template is applied, like `FlyoutPresenter`.
//! `IsOpen` opens an internal, non-light-dismiss `Popup` (not hit-testable, so it never
//! intercepts pointer input meant for the content under it) whose `Child` is the tooltip itself
//! (`ToolTip::OpenPopup`, ToolTip_Partial.cpp:573-664), raises `Opened`, and closes it again with
//! `Closed` (`ToolTip::Close`, :666-694). A popup closed externally syncs `IsOpen` back to false.
//!
//! **Placement.** `PerformPlacementWithPopup` (:772-827) chooses mouse placement
//! (`PerformMousePlacementWithPopup`, :892-1063) for `PlacementMode.Mouse` opened by a
//! touch/mouse automatic tooltip, and the directional placement
//! (`PerformNonMousePlacementWithPopup`, :1066-1307) otherwise. The directional algorithm is the
//! `ToolTipPositioning::QueryRelativePosition` port (ToolTipService_Partial.cpp:2130-2311):
//! the preferred side is tried first, then the opposite side, the best axial side, the
//! remaining side, and finally the preferred side pushed into the constraint. Both paths stay
//! inside the root bounds (in-window only, D-10).
//!
//! **Control pass (07-09).** `PrepareState` (:237-249) gives every tooltip a
//! `ToolTipTemplateSettings`; WinUI no longer fills its offsets (the open animation is a fade,
//! :1297-1307), so they stay 0. `OnApplyTemplate` (:413-514) hooks the `Closed` state's
//! storyboard `Completed` to `ForceFinishClosing` and goes to `Opened`; the first placement of an
//! open goes to `Closed` then `Opened` with transitions (`PerformPlacement`, :723-770). Closing
//! goes to `Closed` with transitions and closes the popup at once when there is no `Closed`
//! state or the template is already in it, else when the storyboard completes
//! (`ChangeVisualState`, :2105-2158; `ForceFinishClosing`, :2057-2073); `Closed` is raised when the
//! popup closes. WinUI leaves the popup open for ever when that storyboard is missing or its begin
//! fails; here the close ends as soon as nothing is left that would end it (`will_not_complete`).
//! An owner's `DataContext` changes are written to its registered tooltip
//! (`FrameworkElement::NotifyOfDataContextChange`, FrameworkElement_partial.cpp:497-512, in
//! `tool_tip_service`). `OnCreateAutomationPeer` returns a `ToolTipAutomationPeer`
//! (`tool_tip_automation_peer`). The `LayoutRoot` elevation shadow (`OpenPopup`, :629-655) waits
//! for `ThemeShadow` and the `Translation` facade: `tracking/deviations/07-09-tooltip-layout-root-shadow.md`.

use std::ffi::c_void;
use std::rc::Rc;

use uno_anim::{ClockState, Storyboard};
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED, EVENT_FRAMEWORKELEMENT_SIZECHANGED,
    EVENT_TOOLTIP_CLOSED, EVENT_TOOLTIP_OPENED, EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_POPUP_ISLIGHTDISMISSENABLED,
    PROP_TOOLTIP_HORIZONTALOFFSET, PROP_TOOLTIP_ISOPEN, PROP_TOOLTIP_PLACEMENT,
    PROP_TOOLTIP_PLACEMENTRECT, PROP_TOOLTIP_PLACEMENTTARGET, PROP_TOOLTIP_TEMPLATESETTINGS,
    PROP_TOOLTIP_VERTICALOFFSET,
    PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_ISTABSTOP, TYPE_TOOLTIP,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, StructValue, Value,
};
use uno_types::{PointF, Rect, RectF, SizeF};

use crate::content_control::{
    CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child,
};
use crate::control::{
    ControlData, control_drain_class_data, create_control_with, template_child,
};
use crate::content_root::{ContentRootState, root_state_for_element};
use crate::focus_properties;
use crate::live_tree;
use crate::popup::{self, Popup};
use crate::tool_tip_template_settings::ToolTipTemplateSettings;
use crate::ui_element::{UIElement, is_ui_element};
use crate::visual_state::VisualState;
use crate::visual_state_group::{self, VisualStateGroup};
use crate::visual_state_manager::{VisualStateManager, find_state};

mod tool_tip_automation_peer;

/// `PlacementMode.Top` (API model enum value 10; `ToolTip::DefaultPlacementMode`).
pub const PLACEMENT_TOP: i64 = 10;
/// `PlacementMode.Bottom` (API model enum value 2).
pub const PLACEMENT_BOTTOM: i64 = 2;
/// `PlacementMode.Left` (API model enum value 9).
pub const PLACEMENT_LEFT: i64 = 9;
/// `PlacementMode.Right` (API model enum value 4).
pub const PLACEMENT_RIGHT: i64 = 4;
/// `PlacementMode.Mouse` (API model enum value 7).
pub const PLACEMENT_MOUSE: i64 = 7;

/// `TOOLTIP_TOLERANCE` (ToolTip_Partial.h:9).
const TOOLTIP_TOLERANCE: f64 = 2.0;
/// `DEFAULT_KEYBOARD_OFFSET` (ToolTip_Partial.h:10).
const DEFAULT_KEYBOARD_OFFSET: f64 = 12.0;
/// `DEFAULT_MOUSE_OFFSET` (ToolTip_Partial.h:11).
const DEFAULT_MOUSE_OFFSET: f64 = 20.0;
/// `DEFAULT_TOUCH_OFFSET` (ToolTip_Partial.h:13).
const DEFAULT_TOUCH_OFFSET: f64 = 44.0;
/// `CONTEXT_MENU_HINT_VERTICAL_OFFSET` (ToolTip_Partial.h:14).
const CONTEXT_MENU_HINT_VERTICAL_OFFSET: f32 = -5.0;
/// `ToolTip::m_mousePlacementVerticalOffset` (ToolTip_Partial.h:56).
const MOUSE_PLACEMENT_VERTICAL_OFFSET: f64 = 11.0;

/// `AutomaticToolTipInputMode` (ToolTip_Partial.h): the input that opened an automatic tooltip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InputMode {
    /// `None`: a programmatically opened tooltip.
    #[default]
    None,
    /// `Keyboard`.
    Keyboard,
    /// `Mouse`.
    Mouse,
    /// `Touch`.
    Touch,
}

pub(crate) static TOOL_TIP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOOLTIP),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_tool_tip),
    validate_set: Some(tool_tip_validate_set),
    on_property_changed: Some(tool_tip_property_changed),
    for_each_child: Some(content_control_for_each_child),
    measure_override: Some(tool_tip_measure),
    arrange_override: Some(tool_tip_arrange),
    drain_class_data: Some(tool_tip_drain_class_data),
    on_apply_template: Some(tool_tip_on_apply_template),
    on_create_automation_peer: Some(tool_tip_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// Per-tooltip state, stored in `ControlData::extra` (`ToolTip` members, ToolTip_Partial.h).
#[derive(Default)]
struct ToolTipData {
    /// The internal popup hosting the tooltip (`m_wrPopup`; kept strong while this object lives
    /// and drained on release).
    popup: Option<Strong<DependencyObject>>,
    /// `m_wrOwner`: the element the tooltip is anchored to (the ToolTipService owner).
    owner: Option<Weak<DependencyObject>>,
    /// `m_wrContainer`: the element the tooltip is set on.
    container: Option<Weak<DependencyObject>>,
    /// `m_inputMode`.
    input_mode: InputMode,
    /// `m_bIsOpenAsAutomaticToolTip`.
    is_open_as_automatic: bool,
    /// `m_pToolTipServicePlacementModeOverride`.
    placement_override: Option<i64>,
    /// `m_wrTargetOverride`.
    target_override: Option<Weak<DependencyObject>>,
    /// `m_bClosing`: going to the `Closed` state; the popup closes when it finishes
    /// (`ForceFinishClosing`).
    closing: bool,
    /// `close_tool_tip` is going to the `Closed` state and looks itself whether that ended the close.
    going_to_closed: bool,
    /// `m_bIsPopupPositioned`.
    popup_positioned: bool,
    /// The pointer when the tooltip opened. Later placements of this open use it too, so that a
    /// change of size does not move the tooltip after the pointer.
    pointer: Option<PointF>,
    /// Silent close (popup closed during tree reset): no `Closed` event on a dead element.
    suppress_events: bool,
    /// `m_isSliderThumbToolTip`.
    is_slider_thumb_tool_tip: bool,
    /// `m_isToolTipRequestedThemeOverridden`: the tooltip's theme was taken from its owner.
    requested_theme_overridden: bool,
    /// The owner whose theme the open tooltip follows, with the handler on it (Uno
    /// `_themeSource`).
    theme_source: Option<(Weak<DependencyObject>, HandlerToken)>,
}

fn with_data<R>(tooltip: &DependencyObject, f: impl FnOnce(&ToolTipData) -> R) -> Option<R> {
    tooltip
        .class_data::<ControlData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<ToolTipData>())
                .map(f)
        })
        .flatten()
}

fn with_data_mut<R>(
    tooltip: &DependencyObject,
    f: impl FnOnce(&mut ToolTipData) -> R,
) -> Option<R> {
    tooltip
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<ToolTipData>())
                .map(f)
        })
        .flatten()
}

fn create_tool_tip(type_index: TypeIndex) -> Strong<DependencyObject> {
    let tooltip = create_control_with(type_index, &TOOL_TIP_VTABLE);
    tooltip.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ToolTipData::default()));
    });
    // `ToolTip::PrepareState` (ToolTip_Partial.cpp:237-249).
    let _ = tooltip.set_value_internal(
        PropertyIndex(PROP_TOOLTIP_TEMPLATESETTINGS),
        Value::Object(ToolTipTemplateSettings::create()),
    );
    // `ToolTip::Initialize` (ToolTip_Partial.cpp:95-107).
    events::add_framework_handler_record(
        &tooltip,
        EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
        on_tool_tip_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    tooltip
}

/// `ToolTip::OnToolTipSizeChanged` (ToolTip_Partial.cpp:1899-1905): places an open tooltip again.
/// It uses the size of the event and measures nothing, so it cannot lead to another size change.
extern "C" fn on_tool_tip_size_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if let Some(size) = args.size_changed().map(|args| args.new_size)
        && let Some(tooltip) = Weak::from_ref(sender).upgrade()
    {
        let size = SizeF {
            width: size.width as f32,
            height: size.height as f32,
        };
        perform_placement(&tooltip, Some(size));
    }
}

/// The last handler id, and the tooltips whose template finishes their close.
type ClosedHooks = (usize, Vec<(usize, Weak<DependencyObject>)>);

thread_local! {
    /// The tooltips with a handler on the `Closed` storyboard of their template, or on the group of
    /// that state: (handler id, tooltip).
    static CLOSED_HOOKS: std::cell::RefCell<ClosedHooks> =
        const { std::cell::RefCell::new((0, Vec::new())) };
}

/// Context for a handler that finds `tooltip` with [`hooked_tool_tip`]; [`release_closed_hook`] ends it.
fn hook_tool_tip(tooltip: &Strong<DependencyObject>) -> *mut c_void {
    CLOSED_HOOKS.with(|hooks| {
        let mut hooks = hooks.borrow_mut();
        hooks.0 += 1;
        let id = hooks.0;
        hooks.1.push((id, tooltip.downgrade()));
        std::ptr::without_provenance_mut(id)
    })
}

fn hooked_tool_tip(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr();
    CLOSED_HOOKS.with(|hooks| {
        let hooks = hooks.borrow();
        hooks.1.iter().find(|(hook, _)| *hook == id).and_then(|(_, tooltip)| tooltip.upgrade())
    })
}

/// The `Closed` state of the template, with its group.
fn closed_state(
    tooltip: &DependencyObject,
) -> Option<(Strong<DependencyObject>, Strong<DependencyObject>)> {
    find_state(&*template_child(tooltip)?, "Closed")
}

/// `ToolTip::OnApplyTemplate` (ToolTip_Partial.cpp:413-514): the template root's `Closed` state
/// storyboard finishes closing when it completes; then the template goes to `Opened`. The group
/// tells when a transition to `Closed` is over, for a state without a storyboard that runs.
fn tool_tip_on_apply_template(tooltip: &Strong<DependencyObject>) {
    if let Some((group, state)) = closed_state(tooltip) {
        crate::event_manager::add_handler_record(
            &group,
            EventIndex(EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED),
            on_closed_group_changed,
            hook_tool_tip(tooltip),
            Some(release_closed_hook),
            false,
        );
        if let Some(storyboard) = VisualState::storyboard(&state) {
            uno_anim::register_completed_callback(
                &storyboard,
                on_closed_storyboard_completed,
                hook_tool_tip(tooltip),
                Some(release_closed_hook),
            );
        }
    }
    VisualStateManager::go_to_state(tooltip, "Opened", false);
}

extern "C" fn on_closed_storyboard_completed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(tooltip) = hooked_tool_tip(ctx) {
        force_finish_closing(&tooltip);
    }
}

/// Without a transition this event comes in the middle of the state change: a `Closed` handler that
/// opens the tooltip again from there would have its `Opened` storyboard stopped. So
/// `close_tool_tip` looks itself, after the state change.
extern "C" fn on_closed_group_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(tooltip) = hooked_tool_tip(ctx)
        && with_data(&tooltip, |data| data.closing && !data.going_to_closed).unwrap_or(false)
        && will_not_complete(&tooltip)
    {
        force_finish_closing(&tooltip);
    }
}

/// Whether the way to `Closed` is over, or will never say that it is: the app went to another state,
/// or a storyboard of the way does not run (its begin failed, say), so nothing is there to wait for.
fn will_not_complete(tooltip: &DependencyObject) -> bool {
    let Some((group, state)) = closed_state(tooltip) else {
        return true;
    };
    let (current, pending) = visual_state_group::with_data(&group, |data| {
        let pending = data.pending.as_ref().map(|pending| {
            let storyboards = pending.subscriptions.iter().map(|(storyboard, _)| storyboard.clone());
            storyboards.collect::<Vec<_>>()
        });
        (data.current.clone(), pending)
    })
    .unwrap_or_default();
    if !current.is_some_and(|current| current.ptr_eq(&state)) {
        return true;
    }
    let stopped = |storyboard: &Strong<DependencyObject>| {
        Storyboard::get_current_state(storyboard) == ClockState::Stopped
    };
    match pending {
        Some(storyboards) => storyboards.iter().any(stopped),
        None => VisualState::storyboard(&state).is_none_or(|storyboard| {
            // Without a length there is nothing to wait for: all its targets are unknown, say.
            stopped(&storyboard) || Storyboard::duration_seconds(&storyboard) == Some(0.0)
        }),
    }
}

extern "C" fn release_closed_hook(ctx: *mut c_void) {
    let id = ctx.addr();
    // At the end of the thread the list may be gone first.
    let _ = CLOSED_HOOKS.try_with(|hooks| hooks.borrow_mut().1.retain(|(hook, _)| *hook != id));
}

fn tool_tip_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let extra = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    let Some(Ok(data)) = extra.map(|extra| extra.downcast::<ToolTipData>()) else {
        return;
    };
    if let Some(popup) = data.popup {
        out.push(popup);
    }
}

fn tool_tip_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if let Some(validate) = CONTENT_CONTROL_VTABLE.validate_set {
        validate(object, property, value)?;
    }
    Ok(())
}

/// D-11: the presenter hosts `Content` directly when no template is applied (like
/// `FlyoutPresenter`).
fn hosted_child(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if let Some(child) = template_child(element) {
        return Some(child);
    }
    match ContentControl::content(element) {
        Value::Object(child) if is_ui_element(&child) => Some(child),
        _ => None,
    }
}

fn tool_tip_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let Some(child) = hosted_child(element) else {
        return SizeF::default();
    };
    UIElement::measure(&child, available);
    UIElement::desired_size(&child)
}

fn tool_tip_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = hosted_child(element) {
        UIElement::arrange(
            &child,
            RectF {
                x: 0.0,
                y: 0.0,
                width: final_size.width,
                height: final_size.height,
            },
        );
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn raise_tool_tip_event(tooltip: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(tooltip.clone()));
    events::raise_direct_event(tooltip, EventIndex(event), &mut args);
}

fn prop_bool(tooltip: &DependencyObject, property: u32, default: bool) -> bool {
    match tooltip.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn tool_tip_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = TOOL_TIP_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(tooltip) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_TOOLTIP_ISOPEN => {
            let old_open = matches!(change.old_value, Value::Bool(true));
            let new_open = matches!(change.new_value, Value::Bool(true));
            if old_open == new_open {
                return;
            }
            if new_open {
                open_tool_tip(&tooltip);
            } else {
                close_tool_tip(&tooltip);
            }
        }
        // What would end a close goes with the old template.
        PROP_CONTROL_TEMPLATE => force_finish_closing(&tooltip),
        // `ToolTip::OnPropertyChanged2` (ToolTip_Partial.cpp:212-234): placement criteria
        // changes re-run placement while open.
        PROP_TOOLTIP_HORIZONTALOFFSET
        | PROP_TOOLTIP_VERTICALOFFSET
        | PROP_TOOLTIP_PLACEMENTRECT
        | PROP_TOOLTIP_PLACEMENT
        | PROP_TOOLTIP_PLACEMENTTARGET
            if is_open(&tooltip) =>
        {
            perform_placement_internal(&tooltip);
        }
        _ => {}
    }
}

fn placement_prop(tooltip: &DependencyObject) -> i64 {
    match tooltip.get_value(PropertyIndex(PROP_TOOLTIP_PLACEMENT)) {
        Value::Enum(value) => value,
        _ => PLACEMENT_TOP,
    }
}

fn offset_prop(tooltip: &DependencyObject, property: u32) -> f64 {
    match tooltip.get_value(PropertyIndex(property)) {
        Value::F64(value) if value.is_finite() => value,
        _ => 0.0,
    }
}

fn has_local_value(element: &DependencyObject, property: u32) -> bool {
    matches!(
        element.read_local_value(PropertyIndex(property)),
        LocalValue::Value(_) | LocalValue::TemplateBound
    )
}

/// `ToolTip.PlacementRect`, or `None` when unset or empty.
fn placement_rect_prop(tooltip: &DependencyObject) -> Option<RectF> {
    match tooltip.get_value(PropertyIndex(PROP_TOOLTIP_PLACEMENTRECT)) {
        Value::Struct(StructValue::Rect(rect)) => {
            let rect = RectF {
                x: rect.x as f32,
                y: rect.y as f32,
                width: rect.width as f32,
                height: rect.height as f32,
            };
            (rect.x.is_finite()
                && rect.y.is_finite()
                && rect.width.is_finite()
                && rect.height.is_finite()
                && !rect_is_empty(rect))
            .then_some(rect)
        }
        _ => None,
    }
}

fn rect_is_empty(rect: RectF) -> bool {
    !(rect.width > 0.0 && rect.height > 0.0)
}

fn point_in_rect(point: PointF, rect: RectF) -> bool {
    point.x >= rect.x
        && point.x <= rect.x + rect.width
        && point.y >= rect.y
        && point.y <= rect.y + rect.height
}

/// `ToolTip::GetTarget` (ToolTip_Partial.cpp:696-716): the placement target override (the
/// ToolTipService owner or its attached `PlacementTarget`) first, else `ToolTip.PlacementTarget`.
fn get_target(tooltip: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if let Some(target) = with_data(tooltip, |data| {
        data.target_override.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
    {
        return Some(target);
    }
    match tooltip.get_value(PropertyIndex(PROP_TOOLTIP_PLACEMENTTARGET)) {
        Value::Object(target) if is_ui_element(&target) => Some(target),
        _ => None,
    }
}

/// `CFrameworkElement::GetGlobalBoundsLogical(ignoreClipping = TRUE)`: the element's bounds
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

/// `IGeneralTransform::TransformBounds` through the target's transform to the root.
fn transform_bounds(matrix: &uno_types::Matrix, rect: RectF) -> RectF {
    let corners = [
        (f64::from(rect.x), f64::from(rect.y)),
        (f64::from(rect.x + rect.width), f64::from(rect.y)),
        (f64::from(rect.x), f64::from(rect.y + rect.height)),
        (
            f64::from(rect.x + rect.width),
            f64::from(rect.y + rect.height),
        ),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (px, py) in corners {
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

/// `ToolTip::GetPlacementRectInWindowCoordinates` (ToolTip_Partial.cpp:1837-1862): the local
/// `PlacementRect` mapped to root coordinates through the target's transform.
fn placement_rect_in_window(
    tooltip: &DependencyObject,
    target: &Strong<DependencyObject>,
) -> Option<RectF> {
    let local = placement_rect_prop(tooltip)?;
    let matrix = UIElement::transform_to_visual(target, None);
    let bounds = transform_bounds(&matrix, local);
    (!rect_is_empty(bounds)).then_some(bounds)
}

fn target_flow_direction_rtl(target: &DependencyObject) -> bool {
    matches!(
        target.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1)
    )
}

/// `ToolTip::SetPlacementOverrides` (ToolTip_Partial.cpp:516-565): ToolTipService overrides the
/// tooltip's own `Placement` (only when the attached value differs from the default `Top`) and
/// `PlacementTarget` (the attached `PlacementTarget`, else the container).
fn set_placement_overrides(
    tooltip: &Strong<DependencyObject>,
    container: Option<&Strong<DependencyObject>>,
) {
    let mut target = container.cloned();
    let mut placement_override = None;
    if let Some(container) = container {
        if let Some(target_prop) = crate::tool_tip_service::get_placement_target(container) {
            target = Some(target_prop);
        }
        let placement = crate::tool_tip_service::get_placement(container);
        if placement != PLACEMENT_TOP {
            placement_override = Some(placement);
        }
    }
    with_data_mut(tooltip, |data| {
        data.target_override = target.as_ref().map(Strong::downgrade);
        data.placement_override = placement_override;
    });
}

/// `ToolTip::HookupParentPopup` (ToolTip_Partial.cpp:113-209): creates the internal popup once
/// and makes the tooltip its child. The popup is not hit-testable and never takes focus.
fn ensure_popup(tooltip: &Strong<DependencyObject>) {
    if with_data(tooltip, |data| data.popup.is_some()).unwrap_or(false) {
        return;
    }
    let popup = Popup::create();
    let _ = popup.set_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE), Value::Bool(false));
    let _ = popup.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(false));
    let _ = popup.set_value(
        PropertyIndex(PROP_POPUP_ISLIGHTDISMISSENABLED),
        Value::Bool(false),
    );
    let _ = tooltip.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(false));
    let _ = tooltip.set_value(
        PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE),
        Value::Bool(false),
    );
    popup::set_associated_tool_tip(&popup, Some(tooltip));
    with_data_mut(tooltip, |data| data.popup = Some(popup));
}

/// `ToolTip::ForwardOwnerThemePropertyToToolTip` (ToolTip_Partial.cpp:2510-2584): the tooltip
/// and its popup take the theme of the owner.
fn forward_owner_theme_to_tool_tip(tooltip: &DependencyObject) {
    let (owner, popup, overridden) = with_data(tooltip, |data| {
        let owner = data.owner.as_ref().and_then(Weak::upgrade);
        (owner, data.popup.clone(), data.requested_theme_overridden)
    })
    .unwrap_or_default();
    let overridden = popup::forward_requested_theme(owner, tooltip, popup.as_ref(), overridden);
    with_data_mut(tooltip, |data| data.requested_theme_overridden = overridden);
}

/// The owner's theme changed while its tooltip is open (Uno `ToolTip.OnOwnerActualThemeChanged`;
/// WinUI forwards only when the tooltip opens).
extern "C" fn on_owner_theme_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(tooltip) = crate::tool_tip_service::get_actual_tool_tip(sender) {
        forward_owner_theme_to_tool_tip(&tooltip);
    }
}

/// Follows the theme of the owner until the tooltip closes (Uno `SubscribeOwnerThemeChanged`).
fn follow_owner_theme(tooltip: &DependencyObject) {
    let owner = with_data(tooltip, |data| data.owner.as_ref().and_then(Weak::upgrade)).flatten();
    if let Some(owner) = owner {
        let event = EventIndex(EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED);
        let handler = on_owner_theme_changed;
        let token =
            events::add_framework_handler_record(&owner, event, handler, std::ptr::null_mut(), None, false);
        with_data_mut(tooltip, |data| data.theme_source = Some((owner.downgrade(), token)));
    }
}

fn stop_following_owner_theme(tooltip: &DependencyObject) {
    let source = with_data_mut(tooltip, |data| data.theme_source.take()).flatten();
    if let Some((owner, token)) = source
        && let Some(owner) = owner.upgrade()
    {
        events::remove_handler_record(&owner, token);
    }
}

/// `ToolTip::OnIsOpenChanged` open branch (ToolTip_Partial.cpp:273-377).
fn open_tool_tip(tooltip: &Strong<DependencyObject>) {
    let automatic = crate::tool_tip_service::is_opening_automatic();
    let container = if automatic {
        crate::tool_tip_service::current_container()
    } else {
        with_data(tooltip, |data| data.container.as_ref().and_then(Weak::upgrade)).flatten()
    };
    // `OnIsOpenChanged` (:330-334): finish a close still playing its `Closed` transition.
    force_finish_closing(tooltip);
    with_data_mut(tooltip, |data| {
        data.is_open_as_automatic = automatic;
        data.popup_positioned = false;
        data.pointer = crate::tool_tip_service::last_pointer_point();
        data.suppress_events = false;
    });
    set_placement_overrides(tooltip, container.as_ref());
    // At most one tooltip is open at a time: opening this one closes any other open tooltip.
    crate::tool_tip_service::before_tool_tip_opened(tooltip);
    ensure_popup(tooltip);
    let popup = with_data(tooltip, |data| data.popup.clone()).flatten();
    if let Some(popup) = &popup {
        let data_context = tooltip.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
        let _ = popup.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
        let _ = Popup::set_child(popup, Some(tooltip));
        forward_owner_theme_to_tool_tip(tooltip);
        // The `Closed` handler of the other tooltip, or a handler of the theme, may have closed this
        // one, or closed it and opened it again.
        if !is_open(tooltip) {
            let _ = Popup::set_child(popup, None);
            return;
        }
        if popup::is_open(popup) {
            return;
        }
        follow_owner_theme(tooltip);
        let _ = Popup::set_is_open(popup, true);
        // A handler that ran while the tooltip entered the tree may have closed it.
        if !is_open(tooltip) {
            return;
        }
    }
    perform_placement_internal(tooltip);
    // `PerformPlacement` (:750-764): the first placement of this open plays Closed -> Opened.
    let first = with_data_mut(tooltip, |data| !std::mem::replace(&mut data.popup_positioned, true))
        .unwrap_or(false);
    if first && is_open(tooltip) {
        VisualStateManager::go_to_state(tooltip, "Closed", false);
        VisualStateManager::go_to_state(tooltip, "Opened", true);
    }
    raise_tool_tip_event(tooltip, EVENT_TOOLTIP_OPENED);
    crate::tool_tip_service::on_tool_tip_opened(tooltip, automatic);
}

/// `ToolTip::OnIsOpenChanged` close branch (ToolTip_Partial.cpp:378-407) with
/// `ChangeVisualState` (:2105-2158): clears the placement overrides and automatic state, goes to
/// `Closed` with transitions and closes the popup now when that state is missing or already
/// current, or when nothing runs that would close it; otherwise the `Closed` storyboard's
/// `Completed` or the end of the transition closes it (`ForceFinishClosing`).
fn close_tool_tip(tooltip: &Strong<DependencyObject>) {
    stop_following_owner_theme(tooltip);
    let was_automatic = with_data(tooltip, |data| data.is_open_as_automatic).unwrap_or(false);
    with_data_mut(tooltip, |data| {
        data.input_mode = InputMode::None;
        data.is_open_as_automatic = false;
        data.placement_override = None;
        data.target_override = None;
    });
    let already_closed = closed_state(tooltip).is_some_and(|(group, state)| {
        VisualStateGroup::current_state(&group).is_some_and(|current| current.ptr_eq(&state))
    });
    with_data_mut(tooltip, |data| {
        data.closing = true;
        data.going_to_closed = true;
    });
    let went = VisualStateManager::go_to_state(tooltip, "Closed", true);
    with_data_mut(tooltip, |data| data.going_to_closed = false);
    if was_automatic {
        crate::tool_tip_service::on_automatic_tool_tip_closed(tooltip);
    }
    crate::tool_tip_service::on_tool_tip_closed(tooltip);
    // Last, because a `Closed` handler may open the tooltip again.
    if !went || already_closed || will_not_complete(tooltip) {
        force_finish_closing(tooltip);
    }
}

/// `ToolTip::ForceFinishClosing` (ToolTip_Partial.cpp:2057-2073): when a close is in progress,
/// `ToolTip::Close` (:666-694) clears the popup child and closes the popup, and the popup's
/// close raises `Closed` (`OnPopupClosed`, :1945-1969).
fn force_finish_closing(tooltip: &Strong<DependencyObject>) {
    let (closing, popup, suppress) = with_data(tooltip, |data| {
        (data.closing, data.popup.clone(), data.suppress_events)
    })
    .unwrap_or((false, None, false));
    if !closing {
        return;
    }
    if let Some(popup) = &popup {
        if popup::popup_child(popup).is_some_and(|child| child.ptr_eq(tooltip)) {
            let _ = Popup::set_child(popup, None);
        }
        if popup::is_open(popup) {
            popup::set_open(popup, false);
        }
    }
    with_data_mut(tooltip, |data| {
        data.popup_positioned = false;
        data.closing = false;
        data.suppress_events = false;
    });
    if !suppress {
        raise_tool_tip_event(tooltip, EVENT_TOOLTIP_CLOSED);
    }
}

/// The internal popup closed (possibly not through `ToolTip.IsOpen`, e.g. an external
/// `Popup.IsOpen = false` or a tree reset): sync `IsOpen` back to false (Uno
/// `_popup.Closed += (_, _) => IsOpen = false`; WinUI `ToolTip::OnPopupClosed`).
pub(crate) fn on_popup_closed(tooltip: &Strong<DependencyObject>) {
    if !is_open(tooltip) {
        return;
    }
    let closing = with_data(tooltip, |data| data.closing).unwrap_or(false);
    if closing {
        return;
    }
    if !live_tree::is_live(tooltip) {
        with_data_mut(tooltip, |data| data.suppress_events = true);
    }
    let _ = tooltip.set_value(PropertyIndex(PROP_TOOLTIP_ISOPEN), Value::Bool(false));
}

/// `ToolTip::PerformPlacementInternal` (ToolTip_Partial.cpp:1866-1896).
pub(crate) fn perform_placement_internal(tooltip: &Strong<DependencyObject>) {
    perform_placement(tooltip, None);
}

/// Places the open tooltip for `size`, or for its desired size.
fn perform_placement(tooltip: &Strong<DependencyObject>, size: Option<SizeF>) {
    let Some(popup) = with_data(tooltip, |data| data.popup.clone()).flatten() else {
        return;
    };
    if !is_open(tooltip) || !popup::is_open(&popup) {
        return;
    }
    if !focus_properties::is_enabled(tooltip) {
        return;
    }
    let Some(target) = get_target(tooltip) else {
        return;
    };
    if !live_tree::is_live(&target) {
        return;
    }
    let Some(root_state) = popup::registered_root_state(&popup)
        .or_else(|| root_state_for_element(tooltip))
    else {
        return;
    };
    let root_size = root_state.size();
    let desired = size.unwrap_or_else(|| {
        // Before the first layout, measure directly to get the size WinUI reads from
        // ActualWidth/ActualHeight.
        UIElement::measure(
            tooltip,
            SizeF {
                width: f32::INFINITY,
                height: f32::INFINITY,
            },
        );
        UIElement::desired_size(tooltip)
    });
    let tooltip_size = SizeF {
        width: desired.width.max(0.0),
        height: desired.height.max(0.0),
    };
    if !tooltip_size.width.is_finite() || !tooltip_size.height.is_finite() {
        return;
    }
    let (placement, input_mode, slider_thumb, opened_at) = with_data(tooltip, |data| {
        (
            data.placement_override
                .unwrap_or_else(|| placement_prop(tooltip)),
            data.input_mode,
            data.is_slider_thumb_tool_tip,
            data.pointer,
        )
    })
    .unwrap_or((placement_prop(tooltip), InputMode::None, false, None));
    let rtl = target_flow_direction_rtl(&target);
    let placement_rect = placement_rect_in_window(tooltip, &target);
    // A Slider thumb tooltip docks to its thumb, never to the pointer (:1169, :1667).
    let pointer = if slider_thumb { None } else { opened_at };
    let h_offset = offset_prop(tooltip, PROP_TOOLTIP_HORIZONTALOFFSET);
    let v_offset = offset_prop(tooltip, PROP_TOOLTIP_VERTICALOFFSET);
    let (popup_h, popup_v) = if placement == PLACEMENT_MOUSE
        && !slider_thumb
        && matches!(input_mode, InputMode::Touch | InputMode::Mouse)
    {
        let input = MousePlacement {
            pointer: pointer.unwrap_or_default(),
            placement,
            placement_rect,
            tooltip_size,
            horizontal_offset: h_offset,
            vertical_offset: v_offset,
            screen: SizeF {
                width: root_size.width,
                height: root_size.height,
            },
            rtl,
        };
        mouse_placement(&input)
    } else {
        let input = NonMousePlacement {
            placement,
            tooltip_size,
            constraint: RectF {
                x: 0.0,
                y: 0.0,
                width: root_size.width,
                height: root_size.height,
            },
            origin: PointF { x: 0.0, y: 0.0 },
            target_rect: element_root_bounds(&target),
            placement_rect,
            pointer,
            input_mode,
            horizontal_offset: has_local_value(tooltip, PROP_TOOLTIP_HORIZONTALOFFSET)
                .then_some(h_offset),
            vertical_offset: has_local_value(tooltip, PROP_TOOLTIP_VERTICALOFFSET)
                .then_some(v_offset),
            rtl,
        };
        non_mouse_placement(&input)
    };
    let _ = Popup::set_horizontal_offset(&popup, popup_h);
    let _ = Popup::set_vertical_offset(&popup, popup_v);
}

/// Inputs to the pure mouse placement (`PerformMousePlacementWithPopup`,
/// ToolTip_Partial.cpp:892-1063).
#[derive(Clone, Copy, Debug)]
pub(crate) struct MousePlacement {
    pub(crate) pointer: PointF,
    pub(crate) placement: i64,
    pub(crate) placement_rect: Option<RectF>,
    pub(crate) tooltip_size: SizeF,
    pub(crate) horizontal_offset: f64,
    pub(crate) vertical_offset: f64,
    pub(crate) screen: SizeF,
    pub(crate) rtl: bool,
}

/// `ToolTip::PerformMousePlacementWithPopup`: returns the popup's `(HorizontalOffset,
/// VerticalOffset)` in root coordinates.
pub(crate) fn mouse_placement(input: &MousePlacement) -> (f64, f64) {
    let screen_width = f64::from(input.screen.width);
    let screen_height = f64::from(input.screen.height);
    let mut left = f64::from(input.pointer.x);
    let mut top = f64::from(input.pointer.y);
    if input.rtl {
        left = screen_width - left;
    }
    // MovePointToPointerToolTipShowPosition (ToolTip_Partial.cpp:1791-1835): a pointer inside
    // the placement rect is moved to the rect edge selected by the placement.
    if let Some(rect) = input.placement_rect
        && !rect_is_empty(rect)
        && point_in_rect(input.pointer, rect)
    {
        match input.placement {
            PLACEMENT_LEFT => left = f64::from(rect.x),
            PLACEMENT_RIGHT => left = f64::from(rect.x + rect.width),
            PLACEMENT_TOP | PLACEMENT_MOUSE => top = f64::from(rect.y),
            PLACEMENT_BOTTOM => top = f64::from(rect.y + rect.height),
            _ => {}
        }
    }
    // Align the tooltip with the bottom left corner of the mouse bounding rectangle.
    top += MOUSE_PLACEMENT_VERTICAL_OFFSET + input.vertical_offset;
    left += input.horizontal_offset;
    top = top.max(TOOLTIP_TOLERANCE);
    left = left.max(TOOLTIP_TOLERANCE);
    let width = f64::from(input.tooltip_size.width);
    let height = f64::from(input.tooltip_size.height);
    let max_x = screen_width;
    let max_y = screen_height;
    // Intersection with the root bounds (RectUtil::Intersect, ToolTip_Partial.cpp:989-999).
    let intersect_x = left.max(0.0);
    let intersect_y = top.max(0.0);
    let intersect_width = ((left + width).min(max_x) - intersect_x).max(0.0);
    let intersect_height = ((top + height).min(max_y) - intersect_y).max(0.0);
    if (intersect_width - width).abs() < TOOLTIP_TOLERANCE
        && (intersect_height - height).abs() < TOOLTIP_TOLERANCE
    {
        if input.rtl {
            left = screen_width - left;
        }
        return (left, top);
    }
    if top + height > max_y {
        top = max_y - height - TOOLTIP_TOLERANCE;
    }
    if top < 0.0 {
        top = 0.0;
    }
    if left + width > max_x {
        left = max_x - width - TOOLTIP_TOLERANCE;
    }
    if left < 0.0 {
        left = 0.0;
    }
    if input.rtl {
        left = screen_width - left;
    }
    // WinUI adds the offsets a second time in the clamped branch (ToolTip_Partial.cpp:1058-1059).
    (left + input.horizontal_offset, top + input.vertical_offset)
}

/// Inputs to the pure directional placement (`PerformNonMousePlacementWithPopup`,
/// ToolTip_Partial.cpp:1066-1307).
#[derive(Clone, Copy, Debug)]
pub(crate) struct NonMousePlacement {
    pub(crate) placement: i64,
    pub(crate) tooltip_size: SizeF,
    pub(crate) constraint: RectF,
    pub(crate) origin: PointF,
    pub(crate) target_rect: RectF,
    pub(crate) placement_rect: Option<RectF>,
    pub(crate) pointer: Option<PointF>,
    pub(crate) input_mode: InputMode,
    pub(crate) horizontal_offset: Option<f64>,
    pub(crate) vertical_offset: Option<f64>,
    pub(crate) rtl: bool,
}

fn default_offset(mode: InputMode) -> f64 {
    match mode {
        InputMode::Keyboard => DEFAULT_KEYBOARD_OFFSET,
        InputMode::Mouse => DEFAULT_MOUSE_OFFSET,
        InputMode::Touch => DEFAULT_TOUCH_OFFSET,
        InputMode::None => 0.0,
    }
}

/// `ToolTip::PerformNonMousePlacementWithPopup`: returns the popup's `(HorizontalOffset,
/// VerticalOffset)` in root coordinates.
pub(crate) fn non_mouse_placement(input: &NonMousePlacement) -> (f64, f64) {
    let mut placement = input.placement;
    // For keyboard/touch-opened tooltips `PlacementMode.Mouse` makes no sense: fall back to Top.
    if placement == PLACEMENT_MOUSE {
        placement = PLACEMENT_TOP;
    }
    let pointer_mode = matches!(input.input_mode, InputMode::Touch | InputMode::Mouse);
    let mut dock = if let Some(rect) = input.placement_rect.filter(|rect| !rect_is_empty(*rect)) {
        rect
    } else if pointer_mode {
        match input.pointer {
            Some(point) => {
                let mut y = point.y;
                if input.input_mode == InputMode::Touch {
                    y += CONTEXT_MENU_HINT_VERTICAL_OFFSET;
                }
                RectF {
                    x: point.x,
                    y,
                    width: 0.0,
                    height: 0.0,
                }
            }
            None => input.target_rect,
        }
    } else {
        input.target_rect
    };
    let horizontal_offset = input
        .horizontal_offset
        .unwrap_or_else(|| default_offset(input.input_mode));
    let vertical_offset = input
        .vertical_offset
        .unwrap_or_else(|| default_offset(input.input_mode));
    if input.rtl {
        if placement == PLACEMENT_RIGHT {
            placement = PLACEMENT_LEFT;
        } else if placement == PLACEMENT_LEFT {
            placement = PLACEMENT_RIGHT;
        }
    }
    // InflateRect(&rcDockTo, horizontalOffset, verticalOffset).
    dock = RectF {
        x: dock.x - horizontal_offset as f32,
        y: dock.y - vertical_offset as f32,
        width: dock.width + 2.0 * horizontal_offset as f32,
        height: dock.height + 2.0 * vertical_offset as f32,
    };
    let (result, _side_chosen) =
        query_relative_position(input.constraint, input.tooltip_size, dock, placement);
    let vertical = f64::from(result.y) - f64::from(input.origin.y);
    let horizontal = if input.rtl {
        f64::from(result.x + result.width) - f64::from(input.origin.x)
    } else {
        f64::from(result.x) - f64::from(input.origin.x)
    };
    (horizontal, vertical)
}

fn constrain_size(size: SizeF, x_max: f32, y_max: f32) -> SizeF {
    SizeF {
        width: if size.width > x_max { x_max } else { size.width },
        height: if size.height > y_max {
            y_max
        } else {
            size.height
        },
    }
}

fn horizontally_center_rect(container: RectF, rect: RectF) -> RectF {
    let dx = ((f64::from(container.x) - f64::from(rect.x))
        + (f64::from(container.x + container.width)
            - f64::from(rect.x + rect.width)))
        / 2.0;
    RectF {
        x: (f64::from(rect.x) + dx) as f32,
        ..rect
    }
}

fn vertically_center_rect(container: RectF, rect: RectF) -> RectF {
    let dy = ((f64::from(container.y) - f64::from(rect.y))
        + (f64::from(container.y + container.height)
            - f64::from(rect.y + rect.height)))
        / 2.0;
    RectF {
        y: (f64::from(rect.y) + dy) as f32,
        ..rect
    }
}

fn move_near_rect(rc_window: RectF, dock: RectF, side: i64) -> RectF {
    let (dx, dy) = match side {
        PLACEMENT_LEFT => (
            f64::from(dock.x) - f64::from(rc_window.x + rc_window.width),
            0.0,
        ),
        PLACEMENT_RIGHT => (
            f64::from(dock.x + dock.width) - f64::from(rc_window.x),
            0.0,
        ),
        PLACEMENT_TOP => (
            0.0,
            f64::from(dock.y) - f64::from(rc_window.y + rc_window.height),
        ),
        PLACEMENT_BOTTOM => (
            0.0,
            f64::from(dock.y + dock.height) - f64::from(rc_window.y),
        ),
        _ => (0.0, 0.0),
    };
    RectF {
        x: (f64::from(rc_window.x) + dx) as f32,
        y: (f64::from(rc_window.y) + dy) as f32,
        width: rc_window.width,
        height: rc_window.height,
    }
}

fn is_contained_in_rect(container: RectF, rect: RectF) -> bool {
    if rect.x > rect.x + rect.width || rect.y > rect.y + rect.height {
        return false;
    }
    rect.x >= container.x
        && rect.x + rect.width <= container.x + container.width
        && rect.y >= container.y
        && rect.y + rect.height <= container.y + container.height
}

fn move_rect_to_point(rect: RectF, x: f32, y: f32) -> RectF {
    RectF {
        x,
        y,
        width: rect.width,
        height: rect.height,
    }
}

fn shift_rect_into_container(container: RectF, rect: RectF) -> RectF {
    let mut shifted = rect;
    if shifted.x < container.x {
        shifted = move_rect_to_point(shifted, container.x, shifted.y);
    } else if shifted.x + shifted.width > container.x + container.width {
        shifted = move_rect_to_point(
            shifted,
            container.x + container.width - shifted.width,
            shifted.y,
        );
    }
    if shifted.y < container.y {
        shifted = move_rect_to_point(shifted, shifted.x, container.y);
    } else if shifted.y + shifted.height > container.y + container.height {
        shifted = move_rect_to_point(
            shifted,
            shifted.x,
            container.y + container.height - shifted.height,
        );
    }
    shifted
}

fn can_position_relative_on_side(
    dock: RectF,
    rc_window: RectF,
    side: i64,
    constraint: RectF,
) -> bool {
    let (available_width, available_height) = match side {
        PLACEMENT_LEFT => (
            f64::from(dock.x) - f64::from(constraint.x),
            f64::from(constraint.height),
        ),
        PLACEMENT_TOP => (
            f64::from(constraint.width),
            f64::from(dock.y) - f64::from(constraint.y),
        ),
        PLACEMENT_RIGHT => (
            f64::from(constraint.x + constraint.width) - f64::from(dock.x + dock.width),
            f64::from(constraint.height),
        ),
        PLACEMENT_BOTTOM => (
            f64::from(constraint.width),
            f64::from(constraint.y + constraint.height) - f64::from(dock.y + dock.height),
        ),
        _ => (0.0, 0.0),
    };
    available_width >= f64::from(rc_window.width)
        && available_height >= f64::from(rc_window.height)
}

fn position_relative_on_side(
    dock: RectF,
    rc_window: RectF,
    side: i64,
    constraint: RectF,
) -> RectF {
    let adjusted = match side {
        PLACEMENT_LEFT | PLACEMENT_RIGHT => {
            vertically_center_rect(dock, move_near_rect(rc_window, dock, side))
        }
        PLACEMENT_TOP | PLACEMENT_BOTTOM => {
            horizontally_center_rect(dock, move_near_rect(rc_window, dock, side))
        }
        _ => rc_window,
    };
    if !is_contained_in_rect(constraint, adjusted) {
        shift_rect_into_container(constraint, adjusted)
    } else {
        adjusted
    }
}

/// `ToolTipPositioning::QueryRelativePosition` (ToolTipService_Partial.cpp:2130-2311): the
/// directional tooltip placement inside `constraint`, returning the chosen rect and side.
pub(crate) fn query_relative_position(
    constraint: RectF,
    size_flyout: SizeF,
    rc_dock_to: RectF,
    side_preferred: i64,
) -> (RectF, i64) {
    let typographic = constraint;
    let size_unit = constrain_size(size_flyout, typographic.width, typographic.height);
    let rc_flyout = RectF {
        x: 0.0,
        y: 0.0,
        width: size_unit.width,
        height: size_unit.height,
    };
    let dock = rc_dock_to;
    if can_position_relative_on_side(dock, rc_flyout, side_preferred, typographic) {
        return (
            position_relative_on_side(dock, rc_flyout, side_preferred, typographic),
            side_preferred,
        );
    }
    let mut tried_left = false;
    let mut tried_above = false;
    let mut tried_below = false;
    let side_opposite = match side_preferred {
        PLACEMENT_TOP => {
            tried_above = true;
            tried_below = true;
            PLACEMENT_BOTTOM
        }
        PLACEMENT_BOTTOM => {
            tried_above = true;
            tried_below = true;
            PLACEMENT_TOP
        }
        PLACEMENT_LEFT => {
            tried_left = true;
            PLACEMENT_RIGHT
        }
        PLACEMENT_RIGHT => {
            tried_left = true;
            PLACEMENT_LEFT
        }
        _ => PLACEMENT_TOP,
    };
    if can_position_relative_on_side(dock, rc_flyout, side_opposite, typographic) {
        return (
            position_relative_on_side(dock, rc_flyout, side_opposite, typographic),
            side_opposite,
        );
    }
    let side_axial_best = if side_preferred == PLACEMENT_LEFT || side_preferred == PLACEMENT_RIGHT {
        tried_above = true;
        PLACEMENT_TOP
    } else {
        // `IsLefthandedUser` (ToolTipService_Partial.cpp:1893-1911): the default SPI value is a
        // right-aligned menu, so the axial side tried is Right.
        PLACEMENT_RIGHT
    };
    if can_position_relative_on_side(dock, rc_flyout, side_axial_best, typographic) {
        return (
            position_relative_on_side(dock, rc_flyout, side_axial_best, typographic),
            side_axial_best,
        );
    }
    let side_remaining = if !tried_above {
        PLACEMENT_TOP
    } else if !tried_below {
        PLACEMENT_BOTTOM
    } else if !tried_left {
        PLACEMENT_LEFT
    } else {
        PLACEMENT_RIGHT
    };
    if can_position_relative_on_side(dock, rc_flyout, side_remaining, typographic) {
        return (
            position_relative_on_side(dock, rc_flyout, side_remaining, typographic),
            side_remaining,
        );
    }
    let adjusted = match side_preferred {
        PLACEMENT_LEFT => {
            let moved = move_rect_to_point(rc_flyout, typographic.x, rc_flyout.y);
            vertically_center_rect(dock, moved)
        }
        PLACEMENT_TOP => {
            let moved = move_rect_to_point(rc_flyout, rc_flyout.x, typographic.y);
            horizontally_center_rect(dock, moved)
        }
        PLACEMENT_RIGHT => {
            let moved = move_rect_to_point(
                rc_flyout,
                typographic.x + typographic.width - rc_flyout.width,
                rc_flyout.y,
            );
            vertically_center_rect(dock, moved)
        }
        PLACEMENT_BOTTOM => {
            let moved = move_rect_to_point(
                rc_flyout,
                rc_flyout.x,
                typographic.y + typographic.height - rc_flyout.height,
            );
            horizontally_center_rect(dock, moved)
        }
        _ => rc_flyout,
    };
    (
        shift_rect_into_container(typographic, adjusted),
        side_preferred,
    )
}

/// Whether `tooltip` is a `ToolTip`.
pub(crate) fn is_tool_tip(element: &DependencyObject) -> bool {
    element.type_index() == TypeIndex(TYPE_TOOLTIP)
}

/// `ToolTip::SetOwner`: the ToolTipService owner (anchor) of this tooltip.
pub(crate) fn set_owner(tooltip: &DependencyObject, owner: Option<&Strong<DependencyObject>>) {
    with_data_mut(tooltip, |data| {
        data.owner = owner.map(Strong::downgrade);
    });
}

/// `ToolTip::SetContainer`: the element the tooltip is set on. Copies the container's
/// `DataContext` onto the tooltip (ToolTip_Partial.cpp:72-89).
pub(crate) fn set_container(
    tooltip: &DependencyObject,
    container: Option<&Strong<DependencyObject>>,
) {
    with_data_mut(tooltip, |data| {
        data.container = container.map(Strong::downgrade);
    });
    let data_context = container
        .map(|container| {
            container.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT))
        })
        .unwrap_or(Value::Null);
    let _ = tooltip.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
}

/// The tooltip's `m_inputMode`, set by ToolTipService when an automatic tooltip opens.
pub(crate) fn set_input_mode(tooltip: &DependencyObject, mode: InputMode) {
    with_data_mut(tooltip, |data| data.input_mode = mode);
}

/// `m_isSliderThumbToolTip` (ToolTip_Partial.h:67): a Slider's disambiguation tooltip docks to
/// its thumb even when opened by mouse or touch (ToolTip_Partial.cpp:1169, :1667).
pub(crate) fn set_is_slider_thumb_tool_tip(tooltip: &DependencyObject, value: bool) {
    with_data_mut(tooltip, |data| data.is_slider_thumb_tool_tip = value);
}

/// `RemoveAutomaticStatusFromOpenToolTip` (ToolTip_Partial.cpp:2160-2191): an open automatic
/// tooltip becomes a plain open tooltip the ToolTipService no longer times or closes.
pub(crate) fn remove_automatic_status_from_open_tool_tip(tooltip: &Strong<DependencyObject>) {
    let automatic = is_open(tooltip) && with_data(tooltip, |data| data.is_open_as_automatic).unwrap_or(false);
    if automatic {
        with_data_mut(tooltip, |data| data.is_open_as_automatic = false);
        crate::tool_tip_service::release_automatic_tool_tip(tooltip);
    }
}

/// The tooltip's `IsOpen` value.
pub(crate) fn is_open(tooltip: &DependencyObject) -> bool {
    prop_bool(tooltip, PROP_TOOLTIP_ISOPEN, false)
}

/// `ToolTip.PlacementRect` (`None` clears it).
pub fn set_placement_rect(
    tooltip: &DependencyObject,
    rect: Option<RectF>,
) -> Result<(), PropertyError> {
    match rect {
        Some(rect) => tooltip.set_value(
            PropertyIndex(PROP_TOOLTIP_PLACEMENTRECT),
            Value::Struct(StructValue::Rect(Rect {
                x: f64::from(rect.x),
                y: f64::from(rect.y),
                width: f64::from(rect.width),
                height: f64::from(rect.height),
            })),
        ),
        None => tooltip.clear_value(PropertyIndex(PROP_TOOLTIP_PLACEMENTRECT)),
    }
}

/// `ToolTip.PlacementRect`, or `None` when unset or empty.
pub fn placement_rect(tooltip: &DependencyObject) -> Option<RectF> {
    placement_rect_prop(tooltip)
}

fn add_event_handler(
    tooltip: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(tooltip, EventIndex(event), handler, ctx, release, false)
}

/// `ToolTip.Opened += handler`.
pub fn add_opened_handler(
    tooltip: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(tooltip, EVENT_TOOLTIP_OPENED, handler, ctx, release)
}

/// `ToolTip.Closed += handler`.
pub fn add_closed_handler(
    tooltip: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut std::ffi::c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(tooltip, EVENT_TOOLTIP_CLOSED, handler, ctx, release)
}

/// Removes a handler added by one of the `add_*_handler` functions.
pub fn remove_handler(tooltip: &DependencyObject, token: HandlerToken) -> bool {
    events::remove_handler_record(tooltip, token).is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ToolTip`.
pub struct ToolTip;

impl ToolTip {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TOOL_TIP_VTABLE
    }

    /// Creates a closed `ToolTip` with no content.
    pub fn create() -> Strong<DependencyObject> {
        create_tool_tip(TypeIndex(TYPE_TOOLTIP))
    }

    /// Whether `object` is a `ToolTip`.
    pub fn is_tool_tip(object: &DependencyObject) -> bool {
        is_tool_tip(object)
    }

    /// `ToolTip.IsOpen`.
    pub fn is_open(tooltip: &DependencyObject) -> bool {
        is_open(tooltip)
    }

    /// Sets `ToolTip.IsOpen`: opens or closes the internal popup and raises `Opened`/`Closed`.
    pub fn set_is_open(tooltip: &DependencyObject, open: bool) -> Result<(), PropertyError> {
        tooltip.set_value(PropertyIndex(PROP_TOOLTIP_ISOPEN), Value::Bool(open))
    }

    /// `ToolTip.Placement` (`PlacementMode`; default `Top`).
    pub fn placement(tooltip: &DependencyObject) -> i64 {
        placement_prop(tooltip)
    }

    /// Sets `ToolTip.Placement`.
    pub fn set_placement(tooltip: &DependencyObject, placement: i64) -> Result<(), PropertyError> {
        tooltip.set_value(PropertyIndex(PROP_TOOLTIP_PLACEMENT), Value::Enum(placement))
    }

    /// `ToolTip.PlacementTarget`.
    pub fn placement_target(tooltip: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match tooltip.get_value(PropertyIndex(PROP_TOOLTIP_PLACEMENTTARGET)) {
            Value::Object(target) if is_ui_element(&target) => Some(target),
            _ => None,
        }
    }

    /// Sets `ToolTip.PlacementTarget`.
    pub fn set_placement_target(
        tooltip: &DependencyObject,
        target: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        match target {
            Some(target) => tooltip.set_value(
                PropertyIndex(PROP_TOOLTIP_PLACEMENTTARGET),
                Value::Object(target.clone()),
            ),
            None => tooltip.clear_value(PropertyIndex(PROP_TOOLTIP_PLACEMENTTARGET)),
        }
    }

    /// `ToolTip.PlacementRect`.
    pub fn placement_rect(tooltip: &DependencyObject) -> Option<RectF> {
        placement_rect(tooltip)
    }

    /// Sets `ToolTip.PlacementRect`.
    pub fn set_placement_rect(
        tooltip: &DependencyObject,
        rect: Option<RectF>,
    ) -> Result<(), PropertyError> {
        set_placement_rect(tooltip, rect)
    }

    /// `ToolTip.HorizontalOffset`.
    pub fn horizontal_offset(tooltip: &DependencyObject) -> f64 {
        offset_prop(tooltip, PROP_TOOLTIP_HORIZONTALOFFSET)
    }

    /// Sets `ToolTip.HorizontalOffset`.
    pub fn set_horizontal_offset(
        tooltip: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        tooltip_set_f64(tooltip, PROP_TOOLTIP_HORIZONTALOFFSET, value)
    }

    /// `ToolTip.VerticalOffset`.
    pub fn vertical_offset(tooltip: &DependencyObject) -> f64 {
        offset_prop(tooltip, PROP_TOOLTIP_VERTICALOFFSET)
    }

    /// Sets `ToolTip.VerticalOffset`.
    pub fn set_vertical_offset(
        tooltip: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        tooltip.set_value(PropertyIndex(PROP_TOOLTIP_VERTICALOFFSET), Value::F64(value))
    }

    /// `ToolTip.Opened += handler`.
    pub fn add_opened_handler(
        tooltip: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        add_opened_handler(tooltip, handler, ctx, release)
    }

    /// `ToolTip.Closed += handler`.
    pub fn add_closed_handler(
        tooltip: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut std::ffi::c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        add_closed_handler(tooltip, handler, ctx, release)
    }

    /// Removes a handler added by one of the `add_*_handler` functions.
    pub fn remove_handler(tooltip: &DependencyObject, token: HandlerToken) -> bool {
        remove_handler(tooltip, token)
    }
}

fn tooltip_set_f64(
    tooltip: &DependencyObject,
    property: u32,
    value: f64,
) -> Result<(), PropertyError> {
    tooltip.set_value(PropertyIndex(property), Value::F64(value))
}

/// The content root state hosting an open tooltip's popup, if any.
#[allow(dead_code)]
pub(crate) fn root_state(tooltip: &DependencyObject) -> Option<Rc<ContentRootState>> {
    with_data(tooltip, |data| data.popup.clone())
        .flatten()
        .and_then(|popup| popup::registered_root_state(&popup))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: f32, height: f32) -> SizeF {
        SizeF { width, height }
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
        RectF {
            x,
            y,
            width,
            height,
        }
    }

    fn point(x: f32, y: f32) -> PointF {
        PointF { x, y }
    }

    fn assert_near(actual: (f64, f64), expected: (f64, f64), label: &str) {
        assert!(
            (actual.0 - expected.0).abs() < 0.01 && (actual.1 - expected.1).abs() < 0.01,
            "{label}: expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn mouse_placement_offsets_from_pointer_by_mouse_vertical_offset() {
        let input = MousePlacement {
            pointer: point(100.0, 50.0),
            placement: PLACEMENT_MOUSE,
            placement_rect: None,
            tooltip_size: size(80.0, 30.0),
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            screen: size(400.0, 300.0),
            rtl: false,
        };
        // Aligned with the bottom-left corner of the mouse bounding rect: +11 vertical.
        assert_near(mouse_placement(&input), (100.0, 61.0), "mouse placement");
    }

    #[test]
    fn mouse_placement_moves_point_out_of_placement_rect() {
        let rect = rect(90.0, 40.0, 30.0, 30.0);
        let base = MousePlacement {
            pointer: point(100.0, 50.0),
            placement: PLACEMENT_MOUSE,
            placement_rect: Some(rect),
            tooltip_size: size(40.0, 20.0),
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            screen: size(400.0, 300.0),
            rtl: false,
        };
        // Mouse/Top move the point to the rect's top edge.
        assert_near(mouse_placement(&base), (100.0, 51.0), "top edge");
        // Left moves it to the rect's left edge.
        let left = MousePlacement {
            placement: PLACEMENT_LEFT,
            ..base
        };
        assert_near(mouse_placement(&left), (90.0, 61.0), "left edge");
        // Right moves it to the rect's right edge.
        let right = MousePlacement {
            placement: PLACEMENT_RIGHT,
            ..base
        };
        assert_near(mouse_placement(&right), (120.0, 61.0), "right edge");
        // Bottom moves it to the rect's bottom edge.
        let bottom = MousePlacement {
            placement: PLACEMENT_BOTTOM,
            ..base
        };
        assert_near(mouse_placement(&bottom), (100.0, 81.0), "bottom edge");
    }

    #[test]
    fn mouse_placement_clamps_inside_screen_at_edges() {
        // Near the bottom-right corner the tooltip is pulled back inside the root bounds.
        let input = MousePlacement {
            pointer: point(380.0, 280.0),
            placement: PLACEMENT_MOUSE,
            placement_rect: None,
            tooltip_size: size(80.0, 30.0),
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            screen: size(400.0, 300.0),
            rtl: false,
        };
        // top = 291 -> 291 + 30 > 300 -> top = 300 - 30 - 2 = 268; left = 380 -> 380 + 80 > 400
        // -> left = 400 - 80 - 2 = 318; then the offsets (0) are added again.
        assert_near(
            mouse_placement(&input),
            (318.0, 268.0),
            "clamped inside root",
        );
        // Near the top-left corner the tolerance keeps the tooltip 2px inside.
        let corner = MousePlacement {
            pointer: point(0.0, 0.0),
            ..input
        };
        // top = max(2, 0 + 11) = 11, left = max(2, 0) = 2; fits inside -> returned unchanged.
        assert_near(mouse_placement(&corner), (2.0, 11.0), "top-left tolerance");
    }

    #[test]
    fn non_mouse_placement_top_centers_above_target_with_keyboard_offset() {
        let input = NonMousePlacement {
            placement: PLACEMENT_TOP,
            tooltip_size: size(80.0, 30.0),
            constraint: rect(0.0, 0.0, 400.0, 300.0),
            origin: point(0.0, 0.0),
            target_rect: rect(100.0, 100.0, 100.0, 40.0),
            placement_rect: None,
            pointer: None,
            input_mode: InputMode::Keyboard,
            horizontal_offset: None,
            vertical_offset: None,
            rtl: false,
        };
        // Keyboard defaults inflate the dock by 12: dock = (88, 88, 124, 64).
        // Top: y = 88 - 30 = 58; horizontally centered on dock: x = 88 + 62 - 40 = 110.
        assert_near(
            non_mouse_placement(&input),
            (110.0, 58.0),
            "top above target",
        );
    }

    #[test]
    fn non_mouse_placement_bottom_left_right_with_offsets() {
        let base = NonMousePlacement {
            placement: PLACEMENT_BOTTOM,
            tooltip_size: size(80.0, 30.0),
            constraint: rect(0.0, 0.0, 400.0, 300.0),
            origin: point(0.0, 0.0),
            target_rect: rect(100.0, 100.0, 100.0, 40.0),
            placement_rect: None,
            pointer: None,
            input_mode: InputMode::Keyboard,
            horizontal_offset: Some(0.0),
            vertical_offset: Some(0.0),
            rtl: false,
        };
        // Bottom: y = dock.bottom = 140; centered x = 110.
        assert_near(
            non_mouse_placement(&base),
            (110.0, 140.0),
            "bottom",
        );
        // Right: x = dock.right = 200; vertically centered y = 100 + 20 - 15 = 105.
        let right = NonMousePlacement {
            placement: PLACEMENT_RIGHT,
            ..base
        };
        assert_near(non_mouse_placement(&right), (200.0, 105.0), "right");
        // Left: x = dock.left - width = 100 - 80 = 20; y = 105.
        let left = NonMousePlacement {
            placement: PLACEMENT_LEFT,
            ..base
        };
        assert_near(non_mouse_placement(&left), (20.0, 105.0), "left");
        // Explicit offsets inflate the dock by (5, 3): dock = (95, 97, 110, 46); Top:
        // y = 97 - 30 = 67; x = 95 + 55 - 40 = 110.
        let offset = NonMousePlacement {
            placement: PLACEMENT_TOP,
            horizontal_offset: Some(5.0),
            vertical_offset: Some(3.0),
            ..base
        };
        assert_near(non_mouse_placement(&offset), (110.0, 67.0), "offsets");
    }

    #[test]
    fn non_mouse_placement_uses_placement_rect_and_touch_offsets() {
        // A PlacementRect overrides the target dock rect.
        let with_rect = NonMousePlacement {
            placement: PLACEMENT_BOTTOM,
            tooltip_size: size(40.0, 20.0),
            constraint: rect(0.0, 0.0, 400.0, 300.0),
            origin: point(0.0, 0.0),
            target_rect: rect(0.0, 0.0, 10.0, 10.0),
            placement_rect: Some(rect(50.0, 60.0, 80.0, 20.0)),
            pointer: Some(point(10.0, 10.0)),
            input_mode: InputMode::Mouse,
            horizontal_offset: Some(0.0),
            vertical_offset: Some(0.0),
            rtl: false,
        };
        // Bottom: y = 80; centered x = 50 + 40 - 20 = 70.
        assert_near(
            non_mouse_placement(&with_rect),
            (70.0, 80.0),
            "placement rect",
        );
        // Touch docks at the pointer (shifted up by the context menu hint, -5) with 44px offsets.
        let touch = NonMousePlacement {
            placement: PLACEMENT_BOTTOM,
            tooltip_size: size(40.0, 20.0),
            constraint: rect(0.0, 0.0, 400.0, 300.0),
            origin: point(0.0, 0.0),
            target_rect: rect(0.0, 0.0, 10.0, 10.0),
            placement_rect: None,
            pointer: Some(point(200.0, 150.0)),
            input_mode: InputMode::Touch,
            horizontal_offset: None,
            vertical_offset: None,
            rtl: false,
        };
        // pointer dock = (200, 145, 0, 0), inflated by 44 -> (156, 101, 88, 88).
        // Bottom: y = 189; centered x = 156 + 44 - 20 = 180.
        assert_near(non_mouse_placement(&touch), (180.0, 189.0), "touch");
    }

    #[test]
    fn query_relative_position_flips_at_top_edge_and_stays_in_constraint() {
        // The target is near the top of the 400x300 root: Top does not fit (only 10px above
        // the dock), Bottom does.
        let (result, side) = query_relative_position(
            rect(0.0, 0.0, 400.0, 300.0),
            size(80.0, 30.0),
            rect(100.0, 10.0, 100.0, 20.0),
            PLACEMENT_TOP,
        );
        assert_eq!(side, PLACEMENT_BOTTOM, "flips to the opposite side");
        assert_eq!(result.y, 30.0, "placed below the dock at its bottom edge");
        assert_eq!(result.x, 110.0, "horizontally centered on the dock");

        // No side fits (tooltip larger than the root): the preferred side is pushed inside.
        let (result, side) = query_relative_position(
            rect(0.0, 0.0, 60.0, 50.0),
            size(80.0, 30.0),
            rect(20.0, 20.0, 20.0, 10.0),
            PLACEMENT_TOP,
        );
        assert_eq!(side, PLACEMENT_TOP, "preferred side reported");
        assert_eq!(result.x, 0.0, "shifted to the constraint's left edge");
        assert_eq!(result.y, 0.0, "shifted to the constraint's top edge");
        assert!(result.width <= 60.0 && result.height <= 50.0, "size constrained");
    }

    #[test]
    fn non_mouse_placement_rtl_mirrors_horizontal_position() {
        let input = NonMousePlacement {
            placement: PLACEMENT_TOP,
            tooltip_size: size(80.0, 30.0),
            constraint: rect(0.0, 0.0, 400.0, 300.0),
            origin: point(0.0, 0.0),
            target_rect: rect(100.0, 100.0, 100.0, 40.0),
            placement_rect: None,
            pointer: None,
            input_mode: InputMode::Keyboard,
            horizontal_offset: Some(0.0),
            vertical_offset: Some(0.0),
            rtl: true,
        };
        // RTL reports the rect's right edge as the popup's horizontal offset.
        let (horizontal, vertical) = non_mouse_placement(&input);
        assert_eq!(vertical, 70.0, "top above the target");
        assert_eq!(horizontal, 190.0, "right edge of the adjusted rect");
    }
}
