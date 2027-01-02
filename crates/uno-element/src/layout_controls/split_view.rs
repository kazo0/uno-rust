//! `Microsoft.UI.Xaml.Controls.SplitView`: the pane, display modes, light dismiss and events of
//! WinUI's split view control (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitView_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/SplitView.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/SplitView/SplitView.cs
//! Implements: Microsoft.UI.Xaml.Controls.SplitView
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_SplitView.cs
//!
//! **Properties and template.** `SplitView` is a `Control` (not a `ContentControl`): `Pane` and
//! `Content` are its own properties, each validated and parented like `ContentControl.Content`
//! (ContentControl.cpp `AddLogicalChild`), and the Fluent template hosts them through the
//! `PaneRoot`/`ContentRoot` Grids' `Border.Child` TemplateBindings. `TemplateSettings`
//! (`SplitViewTemplateSettings`) is created with the control and refreshed from `OpenPaneLength`,
//! `CompactPaneLength` and the measured pane width (`UpdateTemplateSettings`,
//! SplitView.cpp:434-478) on construction, `MeasureOverride` (:170-188) and the length-property
//! changes (:88-102). `ArrangeOverride` (:190-203) sets `PaneClipRectangle.Rect` to
//! `(0, 0, openPaneLength, height)`.
//!
//! **Display modes.** `ChangeVisualState` (SplitView_Partial.cpp:449-468) looks up the
//! `[DisplayMode][PanePlacement][IsPaneOpen]` cell of `g_visualStateTable` (:34-59) and goes to
//! that `DisplayModeStates` state, then goes to `OverlayVisible`/`OverlayNotVisible` in
//! `OverlayVisibilityStates` (`LightDismissOverlayHelper::ResolveIsOverlayVisibleForControl`:
//! `Auto` is off on desktop, `On` is on, `Off` is off). `OnIsPaneOpenChanged` (:490-526) updates
//! the state, raises `PaneOpening`/`PaneClosed` through the `DisplayModeStates`
//! `CurrentStateChanged` handler (:240-253) or directly when the group is absent, and raises
//! `PaneClosing`/`PaneOpened` (:458-488).
//!
//! **Light dismiss.** `CanLightDismiss` (SplitView.cpp:239-245) is true for an open
//! `Overlay`/`CompactOverlay` pane not already closing by light dismiss. A pointer release on
//! the template's `LightDismissLayer` (SplitView.cpp:528-540) or Escape/Gamepad B on the control
//! (:483-511) runs `TryCloseLightDismissiblePane` (SplitView.cpp:262-289): `PaneClosing` is
//! raised, and a handler that sets `Cancel` keeps the pane open; otherwise `IsPaneOpen` goes
//! false. WinUI's *outer* dismiss layer (the four polygonal paths in a popup around a
//! non-full-screen SplitView, SplitView_Partial.cpp:534-792) is not ported — Uno's SplitView.cs
//! does not port it either (:324-326, :450-452).
//!
//! **Focus and keyboard.** `OnPaneOpening` focuses `PaneRoot` and records the previously focused
//! element, and `RestoreSavedFocusElement` restores it when the pane closes (:556-642). Gamepad
//! XY-focus trapping and tab-stop overrides (SplitView.cpp:300-470) are deferred.
//!
//! `SplitViewLightDismissAutomationPeer` (`split_view_light_dismiss_automation_peer.rs`) is the
//! internal peer WinUI assigns to `LightDismissLayer` by factory index; this port exposes its
//! `Invoke` pattern and constructor, and `on_apply_template` exposes the layer part.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_SPLITVIEW_PANECLOSED, EVENT_SPLITVIEW_PANECLOSING, EVENT_SPLITVIEW_PANEOPENED,
    EVENT_SPLITVIEW_PANEOPENING, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERRELEASED,
    EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED,
    PROP_RECTANGLEGEOMETRY_RECT, PROP_SPLITVIEWTEMPLATESETTINGS_COMPACTPANEGRIDLENGTH,
    PROP_SPLITVIEWTEMPLATESETTINGS_NEGATIVEOPENPANELENGTH,
    PROP_SPLITVIEWTEMPLATESETTINGS_NEGATIVEOPENPANELENGTHMINUSCOMPACTLENGTH,
    PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANEGRIDLENGTH,
    PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANELENGTH,
    PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANELENGTHMINUSCOMPACTLENGTH,
    PROP_SPLITVIEW_COMPACTPANELENGTH, PROP_SPLITVIEW_CONTENT, PROP_SPLITVIEW_DISPLAYMODE,
    PROP_SPLITVIEW_ISPANEOPEN, PROP_SPLITVIEW_LIGHTDISMISSOVERLAYMODE, PROP_SPLITVIEW_OPENPANELENGTH,
    PROP_SPLITVIEW_PANE, PROP_SPLITVIEW_PANEBACKGROUND, PROP_SPLITVIEW_PANEPLACEMENT,
    PROP_SPLITVIEW_TEMPLATESETTINGS, TYPE_RECTANGLEGEOMETRY, TYPE_SPLITVIEW,
    TYPE_SPLITVIEWTEMPLATESETTINGS,
};
use uno_props::events::{
    self, EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn,
};
use uno_props::namescope;
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value,
};
use uno_types::{GridLength, GridUnitType, Rect, RectF, SizeF};

use crate::content_control::{content_for_each_child, sync_content_parent, validate_content};
use crate::content_root::root_state_for_element;
use crate::control::{
    CONTROL_VTABLE, Control, ControlData, control_drain_class_data, create_control_with,
    implementation_root,
};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::focus_events::{FocusNavigationDirection, FocusState};
use crate::focus_manager::{self, FocusMovement};
use crate::focus_properties;
use crate::framework_element::FrameworkElement;
use crate::keyboard::KeyRoutedEventArgs;
use crate::rectangle_geometry::RectangleGeometry;
use crate::ui_element::{UIElement, is_ui_element};
use crate::visual_state_group::VisualStateGroup;
use crate::visual_state_manager::VisualStateManager;

/// `SplitViewDisplayMode` (API-model values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitViewDisplayMode {
    Overlay = 0,
    Inline = 1,
    CompactOverlay = 2,
    CompactInline = 3,
}

impl SplitViewDisplayMode {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Inline,
            2 => Self::CompactOverlay,
            3 => Self::CompactInline,
            _ => Self::Overlay,
        }
    }
}

/// `SplitViewPanePlacement` (API-model values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitViewPanePlacement {
    Left = 0,
    Right = 1,
}

impl SplitViewPanePlacement {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Right,
            _ => Self::Left,
        }
    }
}

/// `LightDismissOverlayMode.On` (API-model value; `Auto` is off on desktop).
const OVERLAY_MODE_ON: i64 = 1;

/// `VirtualKey.Escape`.
const VK_ESCAPE: u32 = 27;
/// `VirtualKey.GamepadB`.
const VK_GAMEPAD_B: u32 = 196;

/// `g_visualStateTable` (SplitView_Partial.cpp:34-59): `[DisplayMode][Placement][IsPaneOpen]`.
const VISUAL_STATE_TABLE: [[[&str; 2]; 2]; 4] = [
    // Overlay
    [["Closed", "OpenOverlayLeft"], ["Closed", "OpenOverlayRight"]],
    // Inline
    [["Closed", "OpenInlineLeft"], ["Closed", "OpenInlineRight"]],
    // CompactOverlay
    [
        ["ClosedCompactLeft", "OpenCompactOverlayLeft"],
        ["ClosedCompactRight", "OpenCompactOverlayRight"],
    ],
    // CompactInline
    [
        ["ClosedCompactLeft", "OpenInlineLeft"],
        ["ClosedCompactRight", "OpenInlineRight"],
    ],
];

pub(crate) static SPLITVIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SPLITVIEW),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_split_view),
    validate_set: Some(split_view_validate_set),
    on_property_changed: Some(split_view_property_changed),
    for_each_child: Some(split_view_for_each_child),
    measure_override: Some(split_view_measure),
    arrange_override: Some(split_view_arrange),
    drain_class_data: Some(split_view_drain_class_data),
    on_apply_template: Some(split_view_on_apply_template),
    default_value: Some(split_view_default_value),
    ..ClassVTable::EMPTY
};

pub(crate) static SPLITVIEW_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SPLITVIEWTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Per-`SplitView` state (the `CSplitView`/`SplitView` fields).
#[derive(Default)]
struct SplitViewData {
    pane_clip_rectangle: Option<Strong<DependencyObject>>,
    content_root: Option<Strong<DependencyObject>>,
    pane_root: Option<Strong<DependencyObject>>,
    light_dismiss_layer: Option<Strong<DependencyObject>>,
    display_mode_states: Option<Strong<DependencyObject>>,
    key_down_token: Option<HandlerToken>,
    light_dismiss_token: Option<HandlerToken>,
    display_mode_listener: Option<u64>,
    display_mode_token: Option<HandlerToken>,
    pane_measured_length: f64,
    is_pane_closing_by_light_dismiss: bool,
    is_pane_opening_or_closing: bool,
    previous_focused_element: Option<Weak<DependencyObject>>,
    previous_focus_state: FocusState,
}

fn with_data<R>(split_view: &DependencyObject, f: impl FnOnce(&SplitViewData) -> R) -> Option<R> {
    split_view
        .class_data::<ControlData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<SplitViewData>())
                .map(f)
        })
        .flatten()
}

fn with_data_mut<R>(
    split_view: &DependencyObject,
    f: impl FnOnce(&mut SplitViewData) -> R,
) -> Option<R> {
    split_view
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<SplitViewData>())
                .map(f)
        })
        .flatten()
}

fn prop_f64(split_view: &DependencyObject, property: u32, default: f64) -> f64 {
    match split_view.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => default,
    }
}

fn prop_bool(split_view: &DependencyObject, property: u32) -> bool {
    matches!(split_view.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn prop_enum(split_view: &DependencyObject, property: u32) -> i64 {
    match split_view.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

pub(crate) fn is_split_view(object: &DependencyObject) -> bool {
    object.type_index() == TypeIndex(TYPE_SPLITVIEW)
}

fn create_split_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, &SPLITVIEW_VTABLE);
    object.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(SplitViewData::default())));
    let settings = SplitViewTemplateSettings::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_SPLITVIEW_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    // `PrepareState` (SplitView_Partial.cpp:69-79): SizeChanged closes a light-dismissible pane
    // when the SplitView resizes after its initial layout.
    crate::event_manager::add_handler_record(
        &object,
        FrameworkElement::SIZE_CHANGED,
        on_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    // `CSplitView::RegisterEventHandlers` (SplitView.cpp:359-376): the class KeyDown handler.
    let token = crate::event_manager::add_handler_record(
        &object,
        EventIndex(EVENT_UIELEMENT_KEYDOWN),
        on_split_view_key_down,
        std::ptr::null_mut(),
        None,
        false,
    );
    with_data_mut(&object, |data| data.key_down_token = Some(token));
    update_template_settings(&object);
    object
}

/// Defaults from the `SplitView` metadata (Uno SplitView.cs:83-245).
fn split_view_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_SPLITVIEW_COMPACTPANELENGTH => Some(Value::F64(48.0)),
        PROP_SPLITVIEW_OPENPANELENGTH => Some(Value::F64(320.0)),
        PROP_SPLITVIEW_ISPANEOPEN => Some(Value::Bool(false)),
        PROP_SPLITVIEW_DISPLAYMODE
        | PROP_SPLITVIEW_PANEPLACEMENT
        | PROP_SPLITVIEW_LIGHTDISMISSOVERLAYMODE => Some(Value::Enum(0)),
        _ => None,
    }
}

fn split_view_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(object, property, PropertyIndex(PROP_SPLITVIEW_PANE), value)?;
    validate_content(object, property, PropertyIndex(PROP_SPLITVIEW_CONTENT), value)
}

fn split_view_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(child) = crate::control::template_child(object) {
        f(&child);
        return;
    }
    content_for_each_child(object, PropertyIndex(PROP_SPLITVIEW_PANE), f);
    content_for_each_child(object, PropertyIndex(PROP_SPLITVIEW_CONTENT), f);
}

fn split_view_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let extra = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    let Some(Ok(data)) = extra.map(|extra| extra.downcast::<SplitViewData>()) else {
        return;
    };
    for part in [
        data.pane_clip_rectangle,
        data.content_root,
        data.pane_root,
        data.light_dismiss_layer,
        data.display_mode_states,
    ]
    .into_iter()
    .flatten()
    {
        out.push(part);
    }
}

fn split_view_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SPLITVIEW_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(object, change, PropertyIndex(PROP_SPLITVIEW_PANE));
    sync_content_parent(object, change, PropertyIndex(PROP_SPLITVIEW_CONTENT));
    let Some(split_view) = Weak::from_ref(object).upgrade() else {
        return;
    };
    // `CSplitView::OnPropertyChanged` (SplitView.cpp:64-104).
    match change.property.0 {
        PROP_SPLITVIEW_DISPLAYMODE => {
            restore_saved_focus_element(&split_view);
            update_visual_state(&split_view, true);
        }
        PROP_SPLITVIEW_PANEPLACEMENT | PROP_SPLITVIEW_LIGHTDISMISSOVERLAYMODE => {
            update_visual_state(&split_view, true);
        }
        PROP_SPLITVIEW_OPENPANELENGTH | PROP_SPLITVIEW_COMPACTPANELENGTH => {
            update_template_settings(&split_view);
            // Refresh the state bindings without transitions (SplitView.cpp:96-102).
            update_visual_state(&split_view, false);
        }
        _ => {}
    }
    // `SplitView::OnPropertyChanged2` (SplitView_Partial.cpp:439-452).
    match change.property.0 {
        PROP_SPLITVIEW_ISPANEOPEN => {
            let is_open = prop_bool(&split_view, PROP_SPLITVIEW_ISPANEOPEN);
            on_is_pane_open_changed(&split_view, is_open);
        }
        PROP_SPLITVIEW_DISPLAYMODE => on_display_mode_changed(&split_view),
        _ => {}
    }
}

fn split_view_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    if let Value::Object(pane) = element.get_value(PropertyIndex(PROP_SPLITVIEW_PANE))
        && is_ui_element(&pane)
    {
        UIElement::measure(&pane, available);
        let width = UIElement::desired_size(&pane).width as f64;
        with_data_mut(element, |data| data.pane_measured_length = width);
    }
    let desired = match implementation_root(element) {
        Some(child) => {
            UIElement::measure(&child, available);
            UIElement::desired_size(&child)
        }
        None => SizeF::default(),
    };
    update_template_settings(element);
    desired
}

fn split_view_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let new_final_size = match implementation_root(element) {
        Some(child) => {
            UIElement::arrange(
                &child,
                RectF {
                    x: 0.0,
                    y: 0.0,
                    width: final_size.width,
                    height: final_size.height,
                },
            );
            SizeF {
                width: final_size.width,
                height: final_size.height,
            }
        }
        None => SizeF::default(),
    };
    if let Some(clip) = with_data(element, |data| data.pane_clip_rectangle.clone()).flatten() {
        let _ = RectangleGeometry::set_rect(
            &clip,
            Rect {
                x: 0.0,
                y: 0.0,
                width: get_open_pane_length(element),
                height: new_final_size.height as f64,
            },
        );
    }
    new_final_size
}

fn split_view_on_apply_template(control: &Strong<DependencyObject>) {
    // `CSplitView::OnApplyTemplate` (SplitView.cpp:106-139): clear the previous template's parts
    // and handlers first.
    unregister_template_handlers(control);
    with_data_mut(control, |data| {
        data.pane_clip_rectangle = None;
        data.content_root = None;
        data.pane_root = None;
        data.light_dismiss_layer = None;
        data.display_mode_states = None;
    });

    let pane_clip = Control::get_template_child(control, "PaneClipRectangle")
        .filter(|part| part.type_index() == TypeIndex(TYPE_RECTANGLEGEOMETRY));
    let content_root = Control::get_template_child(control, "ContentRoot");
    let pane_root = Control::get_template_child(control, "PaneRoot");
    let light_dismiss = Control::get_template_child(control, "LightDismissLayer");
    let display_mode_states = Control::get_template_child(control, "DisplayModeStates")
        .filter(|part| VisualStateGroup::is_visual_state_group(part));

    let mut light_dismiss_token = None;
    if let Some(layer) = &light_dismiss {
        light_dismiss_token = Some(crate::event_manager::add_handler_record(
            layer,
            EventIndex(EVENT_UIELEMENT_POINTERRELEASED),
            on_light_dismiss_layer_pointer_released,
            std::ptr::null_mut(),
            None,
            false,
        ));
    }
    with_data_mut(control, |data| {
        data.pane_clip_rectangle = pane_clip;
        data.content_root = content_root;
        data.pane_root = pane_root;
        data.light_dismiss_layer = light_dismiss;
        data.display_mode_states = display_mode_states;
        data.light_dismiss_token = light_dismiss_token;
    });

    register_for_display_mode_states_changed(control);
    update_template_settings(control);
    update_visual_state(control, true);
}

fn unregister_template_handlers(control: &DependencyObject) {
    let (layer, light_token, group, group_token, listener) = with_data_mut(control, |data| {
        (
            data.light_dismiss_layer.clone(),
            data.light_dismiss_token.take(),
            data.display_mode_states.clone(),
            data.display_mode_token.take(),
            data.display_mode_listener.take(),
        )
    })
    .unwrap_or((None, None, None, None, None));
    if let (Some(layer), Some(token)) = (layer, light_token) {
        crate::event_manager::remove_handler_record(&layer, token);
    }
    if let (Some(group), Some(token)) = (group, group_token) {
        VisualStateGroup::remove_handler(&group, token);
    }
    if let Some(id) = listener {
        release_display_mode_listener(listener_ctx(id));
    }
}

fn register_for_display_mode_states_changed(control: &Strong<DependencyObject>) {
    let already = with_data(control, |data| data.display_mode_listener.is_some()).unwrap_or(false);
    if already {
        return;
    }
    let Some(group) = with_data(control, |data| data.display_mode_states.clone()).flatten() else {
        return;
    };
    let id = next_listener_id();
    DISPLAY_MODE_LISTENERS.with(|listeners| {
        listeners.borrow_mut().push((id, control.downgrade()));
    });
    let token = crate::event_manager::add_handler_record(
        &group,
        EventIndex(EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED),
        on_display_mode_state_changed,
        listener_ctx(id),
        Some(release_display_mode_listener),
        false,
    );
    with_data_mut(control, |data| {
        data.display_mode_listener = Some(id);
        data.display_mode_token = Some(token);
    });
}

thread_local! {
    static DISPLAY_MODE_LISTENERS: RefCell<Vec<(u64, Weak<DependencyObject>)>> =
        const { RefCell::new(Vec::new()) };
    static NEXT_LISTENER: Cell<u64> = const { Cell::new(1) };
}

fn next_listener_id() -> u64 {
    NEXT_LISTENER.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

fn listener_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

extern "C" fn release_display_mode_listener(ctx: *mut c_void) {
    let id = ctx.addr() as u64;
    let _ = DISPLAY_MODE_LISTENERS.try_with(|listeners| {
        listeners.borrow_mut().retain(|(listener, _)| *listener != id);
    });
}

extern "C" fn on_display_mode_state_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let id = ctx.addr() as u64;
    let split_view = DISPLAY_MODE_LISTENERS.with(|listeners| {
        listeners
            .borrow()
            .iter()
            .find(|(listener, _)| *listener == id)
            .and_then(|(_, split_view)| split_view.upgrade())
    });
    let Some(split_view) = split_view else {
        return;
    };
    // `SplitView::OnDisplayModeStateChanged` (SplitView_Partial.cpp:240-253).
    let opening_or_closing = with_data_mut(&split_view, |data| {
        std::mem::replace(&mut data.is_pane_opening_or_closing, false)
    })
    .unwrap_or(false);
    if opening_or_closing {
        let is_open = prop_bool(&split_view, PROP_SPLITVIEW_ISPANEOPEN);
        on_pane_opened_or_closed(&split_view, is_open);
    }
}

extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(split_view) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let previous = args.size_changed().map(|size| size.previous_size);
    // `SplitView::OnSizeChanged` (SplitView_Partial.cpp:189-202): light dismiss only after the
    // initial layout pass.
    if let Some(previous) = previous
        && (previous.width != 0.0 || previous.height != 0.0)
        && can_light_dismiss(&split_view)
    {
        try_close_light_dismissible_pane(&split_view);
    }
}

extern "C" fn on_split_view_key_down(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(split_view) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !can_light_dismiss(&split_view) {
        return;
    }
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(|key| key.original_key()) else {
        return;
    };
    // `CSplitView::OnKeyDown` (SplitView.cpp:483-511): Escape and Gamepad B close the pane.
    if key == VK_ESCAPE || key == VK_GAMEPAD_B {
        args.set_handled(true);
        try_close_light_dismissible_pane(&split_view);
    }
}

extern "C" fn on_light_dismiss_layer_pointer_released(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    // `CSplitView::OnLightDismissLayerPointerReleased` (SplitView.cpp:528-540): the sender is
    // the templated layer; its templated parent is the SplitView.
    let Some(split_view) = namescope::templated_parent(sender).filter(|parent| is_split_view(parent)) else {
        return;
    };
    if can_light_dismiss(&split_view) {
        try_close_light_dismissible_pane(&split_view);
        args.set_handled(true);
    }
}

fn on_is_pane_open_changed(split_view: &Strong<DependencyObject>, is_open: bool) {
    register_for_display_mode_states_changed(split_view);
    with_data_mut(split_view, |data| data.is_pane_opening_or_closing = true);
    update_visual_state(split_view, true);
    if is_open {
        raise_split_view_event(split_view, EVENT_SPLITVIEW_PANEOPENING);
        on_pane_opening(split_view);
    } else {
        on_pane_closing(split_view);
    }
    let has_states_group =
        with_data(split_view, |data| data.display_mode_states.is_some()).unwrap_or(false);
    if !has_states_group {
        on_pane_opened_or_closed(split_view, is_open);
    }
}

fn on_display_mode_changed(_split_view: &Strong<DependencyObject>) {
    // `SplitView::OnDisplayModeChanged` (SplitView_Partial.cpp:518-531) sets up or tears down
    // WinUI's outer dismiss-layer popup. That layer is not ported (see the module docs), so
    // there is nothing to do here beyond the visual state change `OnPropertyChanged` already
    // ran.
}

fn on_pane_opened_or_closed(split_view: &Strong<DependencyObject>, is_open: bool) {
    if is_open {
        raise_split_view_event(split_view, EVENT_SPLITVIEW_PANEOPENED);
    } else {
        on_pane_closed(split_view);
    }
}

fn on_pane_opening(split_view: &Strong<DependencyObject>) {
    if is_light_dismissible(split_view)
        && with_data(split_view, |data| data.pane_root.is_some()).unwrap_or(false)
    {
        set_focus_to_pane(split_view);
    }
}

fn on_pane_closing(split_view: &Strong<DependencyObject>) {
    // `CSplitView::OnPaneClosing` (SplitView.cpp:418-445): a close the app requested directly
    // raises PaneClosing here; a light-dismiss close already raised it.
    let by_light_dismiss =
        with_data(split_view, |data| data.is_pane_closing_by_light_dismiss).unwrap_or(false);
    if !by_light_dismiss {
        let mut args = RoutedEventArgs::new();
        args.set_original_source(Some(split_view.clone()));
        args.set_payload(SplitViewPaneClosingEventArgs::new());
        events::raise_direct_event(split_view, EventIndex(EVENT_SPLITVIEW_PANECLOSING), &mut args);
    }
    if is_light_dismissible(split_view) {
        restore_saved_focus_element(split_view);
    }
}

fn on_pane_closed(split_view: &Strong<DependencyObject>) {
    with_data_mut(split_view, |data| data.is_pane_closing_by_light_dismiss = false);
    raise_split_view_event(split_view, EVENT_SPLITVIEW_PANECLOSED);
}

fn is_light_dismissible(split_view: &DependencyObject) -> bool {
    let mode = SplitViewDisplayMode::from_i64(prop_enum(split_view, PROP_SPLITVIEW_DISPLAYMODE));
    mode != SplitViewDisplayMode::Inline && mode != SplitViewDisplayMode::CompactInline
}

pub(crate) fn can_light_dismiss(split_view: &DependencyObject) -> bool {
    prop_bool(split_view, PROP_SPLITVIEW_ISPANEOPEN)
        && !with_data(split_view, |data| data.is_pane_closing_by_light_dismiss).unwrap_or(false)
        && is_light_dismissible(split_view)
}

/// `CSplitView::TryCloseLightDismissiblePane` (SplitView.cpp:262-289): raise `PaneClosing`
/// with a cancelable payload; a handler's `Cancel` keeps the pane open, else close it. WinUI
/// raises the event asynchronously and queues the close; here the raise and the check run
/// synchronously.
pub(crate) fn try_close_light_dismissible_pane(split_view: &Strong<DependencyObject>) {
    if !can_light_dismiss(split_view) {
        return;
    }
    with_data_mut(split_view, |data| data.is_pane_closing_by_light_dismiss = true);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(split_view.clone()));
    args.set_payload(SplitViewPaneClosingEventArgs::new());
    events::raise_direct_event(split_view, EventIndex(EVENT_SPLITVIEW_PANECLOSING), &mut args);
    let cancelled = args
        .payload::<SplitViewPaneClosingEventArgs>()
        .is_some_and(SplitViewPaneClosingEventArgs::cancel);
    if cancelled {
        // `OnCancelClosing` (SplitView.cpp:291-294): a canceled light dismiss must not block
        // the next one.
        with_data_mut(split_view, |data| data.is_pane_closing_by_light_dismiss = false);
    } else {
        let _ = split_view.set_value(PropertyIndex(PROP_SPLITVIEW_ISPANEOPEN), Value::Bool(false));
    }
}

fn set_focus_to_pane(split_view: &Strong<DependencyObject>) {
    // `CSplitView::SetFocusToPane` (SplitView.cpp:447-481).
    let mut focus_state = FocusState::Unfocused;
    if let Some(root_state) = root_state_for_element(split_view) {
        let (focused, real_state) = {
            let state = root_state.focus_state().borrow();
            (state.focused_element(), state.real_focus_state())
        };
        if let Some(previous) = focused {
            focus_state = real_state;
            with_data_mut(split_view, |data| {
                data.previous_focused_element = Some(previous.downgrade());
                data.previous_focus_state = focus_state;
            });
        }
    }
    if focus_state == FocusState::Unfocused {
        focus_state = FocusState::Programmatic;
        with_data_mut(split_view, |data| data.previous_focus_state = focus_state);
    }
    if let Some(pane_root) = with_data(split_view, |data| data.pane_root.clone()).flatten() {
        let _ = UIElement::focus(&pane_root, focus_state);
    }
}

fn restore_saved_focus_element(split_view: &Strong<DependencyObject>) {
    // `CSplitView::RestoreSavedFocusElement` (SplitView.cpp:483-520).
    let (previous, state) = with_data_mut(split_view, |data| {
        (
            data.previous_focused_element.take().and_then(|weak| weak.upgrade()),
            data.previous_focus_state,
        )
    })
    .unwrap_or((None, FocusState::Unfocused));
    let Some(previous) = previous else {
        return;
    };
    let mut restored = false;
    if focus_properties::is_focusable(&previous)
        && let Some(root_state) = root_state_for_element(&previous)
    {
        let movement = FocusMovement::new(
            Some(previous.clone()),
            FocusNavigationDirection::None,
            state,
        );
        restored = focus_manager::set_focused_element(&root_state, movement).was_moved;
    }
    if !restored
        && let Some(content_root) = with_data(split_view, |data| data.content_root.clone()).flatten()
    {
        let _ = UIElement::focus(&content_root, state);
    }
    with_data_mut(split_view, |data| data.previous_focus_state = FocusState::Unfocused);
}

fn get_open_pane_length(split_view: &DependencyObject) -> f64 {
    let open = prop_f64(split_view, PROP_SPLITVIEW_OPENPANELENGTH, 320.0);
    if open.is_nan() {
        with_data(split_view, |data| data.pane_measured_length).unwrap_or(0.0)
    } else {
        open
    }
}

/// `CSplitView::UpdateTemplateSettings` (SplitView.cpp:434-478).
fn update_template_settings(split_view: &DependencyObject) {
    let Value::Object(settings) =
        split_view.get_value(PropertyIndex(PROP_SPLITVIEW_TEMPLATESETTINGS))
    else {
        return;
    };
    let open = get_open_pane_length(split_view);
    let compact = prop_f64(split_view, PROP_SPLITVIEW_COMPACTPANELENGTH, 48.0);
    let pixel = |value: f64| {
        Value::Struct(StructValue::GridLength(GridLength {
            value: value.max(0.0),
            unit: GridUnitType::Pixel,
        }))
    };
    let _ = SplitViewTemplateSettings::set_open_pane_length(&settings, open);
    let _ = SplitViewTemplateSettings::set_negative_open_pane_length(&settings, -open);
    let _ = SplitViewTemplateSettings::set_open_pane_length_minus_compact_length(&settings, open - compact);
    let _ = SplitViewTemplateSettings::set_negative_open_pane_length_minus_compact_length(&settings, compact - open);
    let _ = settings.set_value_internal(
        PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANEGRIDLENGTH),
        pixel(open),
    );
    let _ = settings.set_value_internal(
        PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_COMPACTPANEGRIDLENGTH),
        pixel(compact),
    );
}

fn resolve_is_overlay_visible(split_view: &DependencyObject) -> bool {
    prop_enum(split_view, PROP_SPLITVIEW_LIGHTDISMISSOVERLAYMODE) == OVERLAY_MODE_ON
}

/// `SplitView::ChangeVisualState` (SplitView_Partial.cpp:449-468).
fn update_visual_state(split_view: &Strong<DependencyObject>, use_transitions: bool) {
    let display_mode = prop_enum(split_view, PROP_SPLITVIEW_DISPLAYMODE).clamp(0, 3) as usize;
    let placement =
        SplitViewPanePlacement::from_i64(prop_enum(split_view, PROP_SPLITVIEW_PANEPLACEMENT)) as usize;
    let is_open = usize::from(prop_bool(split_view, PROP_SPLITVIEW_ISPANEOPEN));
    let state = VISUAL_STATE_TABLE[display_mode][placement][is_open];
    VisualStateManager::go_to_state(split_view, state, use_transitions);
    let overlay = resolve_is_overlay_visible(split_view);
    VisualStateManager::go_to_state(
        split_view,
        if overlay { "OverlayVisible" } else { "OverlayNotVisible" },
        use_transitions,
    );
}

fn raise_split_view_event(split_view: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(split_view.clone()));
    events::raise_direct_event(split_view, EventIndex(event), &mut args);
}

/// `SplitViewPaneClosingEventArgs`: the payload of `PaneClosing` (`Cancel` is writable).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitViewPaneClosingEventArgs {
    cancel: bool,
}

impl SplitViewPaneClosingEventArgs {
    /// Fresh args with `Cancel` false.
    pub fn new() -> Self {
        Self::default()
    }

    /// `SplitViewPaneClosingEventArgs.Cancel`.
    pub fn cancel(&self) -> bool {
        self.cancel
    }

    /// Sets `SplitViewPaneClosingEventArgs.Cancel`; `true` keeps the pane open.
    pub fn set_cancel(&mut self, cancel: bool) {
        self.cancel = cancel;
    }
}

fn add_event_handler(
    split_view: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(split_view, EventIndex(event), handler, ctx, release, false)
}

/// `SplitView.PaneOpening += handler`.
pub fn add_pane_opening_handler(
    split_view: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(split_view, EVENT_SPLITVIEW_PANEOPENING, handler, ctx, release)
}

/// `SplitView.PaneOpened += handler`.
pub fn add_pane_opened_handler(
    split_view: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(split_view, EVENT_SPLITVIEW_PANEOPENED, handler, ctx, release)
}

/// `SplitView.PaneClosing += handler`.
pub fn add_pane_closing_handler(
    split_view: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(split_view, EVENT_SPLITVIEW_PANECLOSING, handler, ctx, release)
}

/// `SplitView.PaneClosed += handler`.
pub fn add_pane_closed_handler(
    split_view: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(split_view, EVENT_SPLITVIEW_PANECLOSED, handler, ctx, release)
}

/// Removes a handler added by one of the `add_*_handler` functions.
pub fn remove_handler(split_view: &DependencyObject, token: HandlerToken) -> bool {
    events::remove_handler_record(split_view, token).is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SplitView`.
pub struct SplitView;

impl SplitView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SPLITVIEW_VTABLE
    }

    /// Creates a closed `SplitView` with no pane or content.
    pub fn create() -> Strong<DependencyObject> {
        create_split_view(TypeIndex(TYPE_SPLITVIEW))
    }

    /// `SplitView.CompactPaneLength` (default 48).
    pub fn compact_pane_length(split_view: &DependencyObject) -> f64 {
        prop_f64(split_view, PROP_SPLITVIEW_COMPACTPANELENGTH, 48.0)
    }

    /// Sets `SplitView.CompactPaneLength`.
    pub fn set_compact_pane_length(
        split_view: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        split_view.set_value(PropertyIndex(PROP_SPLITVIEW_COMPACTPANELENGTH), Value::F64(value))
    }

    /// `SplitView.OpenPaneLength` (default 320; NaN sizes to the pane content).
    pub fn open_pane_length(split_view: &DependencyObject) -> f64 {
        prop_f64(split_view, PROP_SPLITVIEW_OPENPANELENGTH, 320.0)
    }

    /// Sets `SplitView.OpenPaneLength`.
    pub fn set_open_pane_length(
        split_view: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        split_view.set_value(PropertyIndex(PROP_SPLITVIEW_OPENPANELENGTH), Value::F64(value))
    }

    /// `SplitView.DisplayMode` (default `Overlay`).
    pub fn display_mode(split_view: &DependencyObject) -> SplitViewDisplayMode {
        SplitViewDisplayMode::from_i64(prop_enum(split_view, PROP_SPLITVIEW_DISPLAYMODE))
    }

    /// Sets `SplitView.DisplayMode`.
    pub fn set_display_mode(
        split_view: &DependencyObject,
        mode: SplitViewDisplayMode,
    ) -> Result<(), PropertyError> {
        split_view.set_value(PropertyIndex(PROP_SPLITVIEW_DISPLAYMODE), Value::Enum(mode as i64))
    }

    /// `SplitView.PanePlacement` (default `Left`).
    pub fn pane_placement(split_view: &DependencyObject) -> SplitViewPanePlacement {
        SplitViewPanePlacement::from_i64(prop_enum(split_view, PROP_SPLITVIEW_PANEPLACEMENT))
    }

    /// Sets `SplitView.PanePlacement`.
    pub fn set_pane_placement(
        split_view: &DependencyObject,
        placement: SplitViewPanePlacement,
    ) -> Result<(), PropertyError> {
        split_view.set_value(
            PropertyIndex(PROP_SPLITVIEW_PANEPLACEMENT),
            Value::Enum(placement as i64),
        )
    }

    /// `SplitView.IsPaneOpen` (default false).
    pub fn is_pane_open(split_view: &DependencyObject) -> bool {
        prop_bool(split_view, PROP_SPLITVIEW_ISPANEOPEN)
    }

    /// Sets `SplitView.IsPaneOpen`.
    pub fn set_is_pane_open(
        split_view: &DependencyObject,
        open: bool,
    ) -> Result<(), PropertyError> {
        split_view.set_value(PropertyIndex(PROP_SPLITVIEW_ISPANEOPEN), Value::Bool(open))
    }

    /// `SplitView.LightDismissOverlayMode` (enum value; `Auto` = 0).
    pub fn light_dismiss_overlay_mode(split_view: &DependencyObject) -> i64 {
        prop_enum(split_view, PROP_SPLITVIEW_LIGHTDISMISSOVERLAYMODE)
    }

    /// Sets `SplitView.LightDismissOverlayMode`.
    pub fn set_light_dismiss_overlay_mode(
        split_view: &DependencyObject,
        mode: i64,
    ) -> Result<(), PropertyError> {
        split_view.set_value(
            PropertyIndex(PROP_SPLITVIEW_LIGHTDISMISSOVERLAYMODE),
            Value::Enum(mode),
        )
    }

    /// Sets `SplitView.Pane`.
    pub fn set_pane(
        split_view: &DependencyObject,
        pane: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        split_view.set_value(
            PropertyIndex(PROP_SPLITVIEW_PANE),
            pane.map_or(Value::Null, |pane| Value::Object(pane.clone())),
        )
    }

    /// `SplitView.Pane`.
    pub fn pane(split_view: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match split_view.get_value(PropertyIndex(PROP_SPLITVIEW_PANE)) {
            Value::Object(pane) => Some(pane),
            _ => None,
        }
    }

    /// Sets `SplitView.Content`.
    pub fn set_content(
        split_view: &DependencyObject,
        content: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        split_view.set_value(
            PropertyIndex(PROP_SPLITVIEW_CONTENT),
            content.map_or(Value::Null, |content| Value::Object(content.clone())),
        )
    }

    /// `SplitView.Content`.
    pub fn content(split_view: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match split_view.get_value(PropertyIndex(PROP_SPLITVIEW_CONTENT)) {
            Value::Object(content) => Some(content),
            _ => None,
        }
    }

    /// `SplitView.PaneBackground`.
    pub fn pane_background(split_view: &DependencyObject) -> Value {
        split_view.get_value(PropertyIndex(PROP_SPLITVIEW_PANEBACKGROUND))
    }

    /// Sets `SplitView.PaneBackground`.
    pub fn set_pane_background(
        split_view: &DependencyObject,
        brush: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        split_view.set_value(
            PropertyIndex(PROP_SPLITVIEW_PANEBACKGROUND),
            brush.map_or(Value::Null, |brush| Value::Object(brush.clone())),
        )
    }

    /// `SplitView.TemplateSettings`: the `SplitViewTemplateSettings` created with the control.
    pub fn template_settings(split_view: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match split_view.get_value(PropertyIndex(PROP_SPLITVIEW_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }

    /// `SplitView.PaneClipRectangle.Rect` after the last arrange, when the template has one.
    pub fn pane_clip_rect(split_view: &DependencyObject) -> Option<Rect> {
        let clip = with_data(split_view, |data| data.pane_clip_rectangle.clone()).flatten()?;
        match clip.get_value(PropertyIndex(PROP_RECTANGLEGEOMETRY_RECT)) {
            Value::Struct(StructValue::Rect(rect)) => Some(rect),
            _ => None,
        }
    }

    /// `SplitView.CanLightDismiss`: an open, light-dismissible pane not already closing.
    pub fn can_light_dismiss(split_view: &DependencyObject) -> bool {
        can_light_dismiss(split_view)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.SplitViewTemplateSettings`.
pub struct SplitViewTemplateSettings;

impl SplitViewTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SPLITVIEW_TEMPLATE_SETTINGS_VTABLE
    }

    /// Creates a settings object with all lengths 0 (the owning SplitView refreshes them).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&SPLITVIEW_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `OpenPaneLength`.
    pub fn open_pane_length(settings: &DependencyObject) -> f64 {
        prop_f64(settings, PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANELENGTH, 0.0)
    }

    /// The owning SplitView's write of `OpenPaneLength`.
    pub fn set_open_pane_length(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANELENGTH),
            Value::F64(value),
        )
    }

    /// `NegativeOpenPaneLength`.
    pub fn negative_open_pane_length(settings: &DependencyObject) -> f64 {
        prop_f64(settings, PROP_SPLITVIEWTEMPLATESETTINGS_NEGATIVEOPENPANELENGTH, 0.0)
    }

    /// The owning SplitView's write of `NegativeOpenPaneLength`.
    pub fn set_negative_open_pane_length(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_NEGATIVEOPENPANELENGTH),
            Value::F64(value),
        )
    }

    /// `OpenPaneLengthMinusCompactLength`.
    pub fn open_pane_length_minus_compact_length(settings: &DependencyObject) -> f64 {
        prop_f64(
            settings,
            PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANELENGTHMINUSCOMPACTLENGTH,
            0.0,
        )
    }

    /// The owning SplitView's write of `OpenPaneLengthMinusCompactLength`.
    pub fn set_open_pane_length_minus_compact_length(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANELENGTHMINUSCOMPACTLENGTH),
            Value::F64(value),
        )
    }

    /// `NegativeOpenPaneLengthMinusCompactLength`.
    pub fn negative_open_pane_length_minus_compact_length(settings: &DependencyObject) -> f64 {
        prop_f64(
            settings,
            PROP_SPLITVIEWTEMPLATESETTINGS_NEGATIVEOPENPANELENGTHMINUSCOMPACTLENGTH,
            0.0,
        )
    }

    /// The owning SplitView's write of `NegativeOpenPaneLengthMinusCompactLength`.
    pub fn set_negative_open_pane_length_minus_compact_length(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_NEGATIVEOPENPANELENGTHMINUSCOMPACTLENGTH),
            Value::F64(value),
        )
    }

    /// `OpenPaneGridLength`.
    pub fn open_pane_grid_length(settings: &DependencyObject) -> GridLength {
        match settings.get_value(PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_OPENPANEGRIDLENGTH)) {
            Value::Struct(StructValue::GridLength(length)) => length,
            _ => GridLength::default(),
        }
    }

    /// `CompactPaneGridLength`.
    pub fn compact_pane_grid_length(settings: &DependencyObject) -> GridLength {
        match settings.get_value(PropertyIndex(PROP_SPLITVIEWTEMPLATESETTINGS_COMPACTPANEGRIDLENGTH)) {
            Value::Struct(StructValue::GridLength(length)) => length,
            _ => GridLength::default(),
        }
    }
}
