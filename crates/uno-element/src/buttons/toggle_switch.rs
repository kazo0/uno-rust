//! `Microsoft.UI.Xaml.Controls.ToggleSwitch`: an on/off switch toggled by tap, drag or keyboard,
//! with on/off content and a header (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleSwitch_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/controls/KeyDownUp/inc/ToggleSwitchKeyProcess.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToggleSwitch/ToggleSwitch.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.ToggleSwitch
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToggleSwitch.cs
//!
//! Ported: `ChangeVisualState` (CommonStates by dragging/pointer-over, the focus group,
//! `Dragging` or `On`/`Off` plus `OnContent`/`OffContent`, then `TopHeader`/`LeftHeader`, :49-124),
//! `OnApplyTemplate` (the `SwitchCurtain`/`SwitchCurtainBounds`/`SwitchCurtainClip`/`SwitchKnob`/
//! `SwitchKnobBounds`/`SwitchThumb` parts, their `TranslateTransform` render transforms, the
//! Thumb drag/tap and part SizeChanged handlers, :127-284), `PrepareState` (a fresh
//! `ToggleSwitchTemplateSettings`, :287-297), `GetDefaultValue2` (OnContent "On", OffContent "Off",
//! the en-US TEXT_TOGGLESWITCH_ON/OFF strings, :300-336), `OnPropertyChanged2` (:339-418),
//! `GetTranslations`/`SetTranslations`/`ClearTranslations` (:421-509), `Toggle` (:512-523),
//! `AutomationToggleSwitchOnToggle`/`AutomationGetClickablePoint` (:526-551),
//! `OnCreateAutomationPeer` (:554-575, `toggle_switch_automation_peer.rs`),
//! `MoveDelta`/`MoveCompleted` (:578-618), `OnToggledImpl` (:621-640), the focus, pointer and
//! key overrides (:664-800, keys through `KeyPress::ToggleSwitch`: only Space and GamepadA toggle),
//! the drag/tap handlers (:803-891), `SizeChangedHandler` (the curtain clip and the knob/curtain
//! translation ranges into the TemplateSettings, :894-998), `HandlesKey` (:1001-1007),
//! `OnIsEnabledChanged`/`OnVisibilityChanged` (:1010-1047) and `UpdateHeaderPresenterVisibility`
//! (:1050-1064). The invoke sound and the `On*ChangedImpl` no-op virtuals are not carried.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_THUMB_DRAGCOMPLETED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGSTARTED, EVENT_TOGGLESWITCH_TOGGLED,
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP, EVENT_UIELEMENT_LOSTFOCUS,
    EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_TAPPED, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_RECTANGLEGEOMETRY_RECT, PROP_TOGGLESWITCH_HEADER, PROP_TOGGLESWITCH_HEADERPLACEMENT,
    PROP_TOGGLESWITCH_HEADERTEMPLATE, PROP_TOGGLESWITCH_ISON, PROP_TOGGLESWITCH_OFFCONTENT,
    PROP_TOGGLESWITCH_ONCONTENT, PROP_TOGGLESWITCH_TEMPLATESETTINGS, PROP_TRANSLATETRANSFORM_X, PROP_UIELEMENT_CLIP,
    PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_VISIBILITY, TYPE_TOGGLESWITCH, TYPE_TRANSLATETRANSFORM,
};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, StructValue, Value};
use uno_types::Rect;

use super::toggle_switch_automation_peer;
use super::toggle_switch_template_settings::{
    CURTAIN_CURRENT_TO_OFF_OFFSET, CURTAIN_CURRENT_TO_ON_OFFSET, CURTAIN_OFF_TO_ON_OFFSET, CURTAIN_ON_TO_OFF_OFFSET,
    KNOB_CURRENT_TO_OFF_OFFSET, KNOB_CURRENT_TO_ON_OFFSET, KNOB_OFF_TO_ON_OFFSET, KNOB_ON_TO_OFF_OFFSET,
    ToggleSwitchTemplateSettings,
};
use crate::button::{VIRTUAL_KEY_GAMEPAD_A, VIRTUAL_KEY_SPACE, go_to_focus_state, template_has_state};
use crate::control::{CONTROL_VTABLE, Control, ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::focus_events::FocusState;
use crate::framework_element::FrameworkElement;
use crate::keyboard::KeyRoutedEventArgs;
use crate::rectangle_geometry::RectangleGeometry;
use crate::routed_event::{EventIndex, HandlerToken, RoutedEventHandlerFn};
use crate::scrolling::thumb::{DragCompletedEventArgs, DragDeltaEventArgs};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `Windows.System.VirtualKey` values `KeyPress::ToggleSwitch::KeyUp` reads.
const VIRTUAL_KEY_END: u32 = 35;
const VIRTUAL_KEY_HOME: u32 = 36;
const VIRTUAL_KEY_LEFT: u32 = 37;
const VIRTUAL_KEY_UP: u32 = 38;
const VIRTUAL_KEY_RIGHT: u32 = 39;
const VIRTUAL_KEY_DOWN: u32 = 40;

/// `FlowDirection.RightToLeft`.
const FLOW_DIRECTION_RIGHT_TO_LEFT: i64 = 1;
/// `ControlHeaderPlacement.Left`.
const HEADER_PLACEMENT_LEFT: i64 = 1;

pub(crate) static TOGGLE_SWITCH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLESWITCH),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_toggle_switch),
    on_property_changed: Some(toggle_switch_property_changed),
    default_value: Some(toggle_switch_default_value),
    drain_class_data: Some(toggle_switch_drain_class_data),
    on_apply_template: Some(toggle_switch_on_apply_template),
    on_create_automation_peer: Some(toggle_switch_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// The ToggleSwitch members (ToggleSwitch_Partial.h), in `ControlData::extra`.
#[derive(Default)]
struct ToggleSwitchData {
    is_pointer_over: bool,
    is_dragging: bool,
    was_dragged: bool,
    handled_key_down: bool,
    curtain_translation: f64,
    knob_translation: f64,
    max_curtain_translation: f64,
    max_knob_translation: f64,
    min_curtain_translation: f64,
    min_knob_translation: f64,
    curtain_bounds: Option<Weak<DependencyObject>>,
    curtain_clip: Option<Weak<DependencyObject>>,
    curtain_transform: Option<Weak<DependencyObject>>,
    knob: Option<Weak<DependencyObject>>,
    knob_bounds: Option<Weak<DependencyObject>>,
    knob_transform: Option<Weak<DependencyObject>>,
    thumb: Option<Weak<DependencyObject>>,
    /// Handlers attached to template parts (part, token), detached on re-template.
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
}

fn with_data<R>(switch: &DependencyObject, f: impl FnOnce(&mut ToggleSwitchData) -> R) -> Option<R> {
    switch
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<ToggleSwitchData>()).map(f)
        })
        .flatten()
}

fn data<R>(switch: &DependencyObject, f: impl FnOnce(&ToggleSwitchData) -> R) -> R
where
    R: Default,
{
    with_data(switch, |data| f(data)).unwrap_or_default()
}

fn create_toggle_switch(type_index: TypeIndex) -> Strong<DependencyObject> {
    let switch = create_control_with(type_index, &TOGGLE_SWITCH_VTABLE);
    switch.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(ToggleSwitchData::default())));
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_focus_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_focus_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYUP, on_key_up as RoutedEventHandlerFn),
    ] {
        add_handler_record(&switch, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    // `PrepareState` (ToggleSwitch_Partial.cpp:287-297). TemplateSettings is read-only for apps.
    let _ = switch.set_value_internal(
        PropertyIndex(PROP_TOGGLESWITCH_TEMPLATESETTINGS),
        Value::Object(ToggleSwitchTemplateSettings::create()),
    );
    switch
}

fn toggle_switch_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    detach_part_handlers(object);
    control_drain_class_data(object, out);
}

/// `GetDefaultValue2` (ToggleSwitch_Partial.cpp:300-336).
fn toggle_switch_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_TOGGLESWITCH_ONCONTENT => Some(Value::Str("On".into())),
        PROP_TOGGLESWITCH_OFFCONTENT => Some(Value::Str("Off".into())),
        _ => CONTROL_VTABLE.default_value.and_then(|base| base(object, property)),
    }
}

fn is_on(switch: &DependencyObject) -> bool {
    matches!(switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_ISON)), Value::Bool(true))
}

fn is_enabled(switch: &DependencyObject) -> bool {
    !matches!(switch.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
}

fn upgrade(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(object).upgrade()
}

fn update_visual_state(switch: &Strong<DependencyObject>, use_transitions: bool) {
    change_visual_state(switch, use_transitions);
}

/// `ChangeVisualState` (ToggleSwitch_Partial.cpp:49-124).
fn change_visual_state(switch: &Strong<DependencyObject>, use_transitions: bool) {
    let (dragging, pointer_over) = data(switch, |data| (data.is_dragging, data.is_pointer_over));
    let common = if !is_enabled(switch) {
        "Disabled"
    } else if dragging {
        "Pressed"
    } else if pointer_over {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(switch, common, use_transitions);
    go_to_focus_state(switch, use_transitions);
    if dragging {
        VisualStateManager::go_to_state(switch, "Dragging", use_transitions);
    } else {
        let on = is_on(switch);
        VisualStateManager::go_to_state(switch, if on { "On" } else { "Off" }, use_transitions);
        VisualStateManager::go_to_state(switch, if on { "OnContent" } else { "OffContent" }, use_transitions);
    }
    // HeaderStates (Feature_HeaderPlacement); the pinned Fluent template defines none, so the
    // request is skipped rather than recording a missing state.
    let header = match switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_HEADERPLACEMENT)) {
        Value::Enum(HEADER_PLACEMENT_LEFT) => "LeftHeader",
        _ => "TopHeader",
    };
    if template_has_state(switch, header) {
        VisualStateManager::go_to_state(switch, header, use_transitions);
    }
}

/// `OnPropertyChanged2` (ToggleSwitch_Partial.cpp:339-418) and `OnIsEnabledChanged`/
/// `OnVisibilityChanged` (:1010-1047).
fn toggle_switch_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(switch) = upgrade(object) else { return };
    match change.property.0 {
        PROP_TOGGLESWITCH_ISON => {
            on_toggled(&switch);
            toggle_switch_automation_peer::raise_toggle_state_changed(&switch, &change.old_value, &change.new_value);
        }
        PROP_TOGGLESWITCH_HEADER | PROP_TOGGLESWITCH_HEADERTEMPLATE => update_header_presenter_visibility(&switch),
        PROP_TOGGLESWITCH_HEADERPLACEMENT => update_visual_state(&switch, true),
        PROP_CONTROL_ISENABLED | PROP_UIELEMENT_VISIBILITY => {
            let hidden = change.property.0 == PROP_UIELEMENT_VISIBILITY && !matches!(change.new_value, Value::Enum(0));
            if hidden || !is_enabled(&switch) {
                with_data(&switch, |data| {
                    data.is_dragging = false;
                    data.is_pointer_over = false;
                });
            }
            update_visual_state(&switch, true);
        }
        _ => {}
    }
}

/// `OnToggledImpl` (ToggleSwitch_Partial.cpp:621-640): raise `Toggled`, then (unless dragging)
/// update the visual state. No borrow is held across the handlers (ADR 0003).
fn on_toggled(switch: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(switch.clone()));
    raise_direct_event(switch, EventIndex(EVENT_TOGGLESWITCH_TOGGLED), &mut args);
    if !data(switch, |data| data.is_dragging) {
        update_visual_state(switch, true);
    }
}

/// `Toggle` (ToggleSwitch_Partial.cpp:512-523).
fn toggle(switch: &Strong<DependencyObject>) {
    let on = is_on(switch);
    // IsOn is a plain bool property; the set cannot fail validation.
    let _ = switch.set_value(PropertyIndex(PROP_TOGGLESWITCH_ISON), Value::Bool(!on));
}

fn detach_part_handlers(switch: &DependencyObject) {
    let handlers = with_data(switch, |data| std::mem::take(&mut data.part_handlers)).unwrap_or_default();
    for (part, token) in handlers {
        if let Some(part) = part.upgrade() {
            remove_handler_record(&part, token);
        }
    }
}

fn translate_transform_of(part: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match part.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        Value::Object(transform) if transform.type_index() == TypeIndex(TYPE_TRANSLATETRANSFORM) => Some(transform),
        _ => None,
    }
}

/// `OnApplyTemplate` (ToggleSwitch_Partial.cpp:127-284).
fn toggle_switch_on_apply_template(switch: &Strong<DependencyObject>) {
    detach_part_handlers(switch);
    let part = |name| Control::get_template_child(switch, name);
    let curtain = part("SwitchCurtain");
    let curtain_bounds = part("SwitchCurtainBounds");
    let curtain_clip = part("SwitchCurtainClip");
    let knob = part("SwitchKnob");
    let knob_bounds = part("SwitchKnobBounds");
    let thumb = part("SwitchThumb");
    let curtain_transform = curtain.as_deref().and_then(translate_transform_of);
    let knob_transform = knob.as_deref().and_then(translate_transform_of);
    let mut handlers = Vec::new();
    if let Some(thumb) = &thumb {
        for (event, handler) in [
            (EVENT_THUMB_DRAGSTARTED, on_drag_started as RoutedEventHandlerFn),
            (EVENT_THUMB_DRAGDELTA, on_drag_delta as RoutedEventHandlerFn),
            (EVENT_THUMB_DRAGCOMPLETED, on_drag_completed as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_TAPPED, on_tapped as RoutedEventHandlerFn),
        ] {
            let token = add_handler_record(thumb, EventIndex(event), handler, std::ptr::null_mut(), None, false);
            handlers.push((thumb.downgrade(), token));
        }
    }
    for sized in [&knob, &knob_bounds].into_iter().flatten() {
        let token = add_handler_record(sized, FrameworkElement::SIZE_CHANGED, on_size_changed, std::ptr::null_mut(), None, false);
        handlers.push((sized.downgrade(), token));
    }
    let weak = |part: &Option<Strong<DependencyObject>>| part.as_ref().map(Strong::downgrade);
    with_data(switch, |data| {
        data.curtain_bounds = weak(&curtain_bounds);
        data.curtain_clip = weak(&curtain_clip);
        data.curtain_transform = weak(&curtain_transform);
        data.knob = weak(&knob);
        data.knob_bounds = weak(&knob_bounds);
        data.knob_transform = weak(&knob_transform);
        data.thumb = weak(&thumb);
        data.part_handlers = handlers;
    });
    update_header_presenter_visibility(switch);
    update_visual_state(switch, false);
}

/// `UpdateHeaderPresenterVisibility` (ToggleSwitch_Partial.cpp:1050-1064): the
/// `HeaderContentPresenter` part is visible only with a `Header` or `HeaderTemplate`.
fn update_header_presenter_visibility(switch: &Strong<DependencyObject>) {
    let has_header = !matches!(switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_HEADER)), Value::Null)
        || !matches!(switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_HEADERTEMPLATE)), Value::Null);
    if let Some(presenter) = Control::get_template_child(switch, "HeaderContentPresenter") {
        let _ = presenter.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(if has_header { 0 } else { 1 }));
    }
}

fn x_of(transform: &DependencyObject) -> f64 {
    match transform.get_value(PropertyIndex(PROP_TRANSLATETRANSFORM_X)) {
        Value::F64(x) => x,
        _ => 0.0,
    }
}

fn part_of(slot: &Option<Weak<DependencyObject>>) -> Option<Strong<DependencyObject>> {
    slot.as_ref().and_then(Weak::upgrade)
}

/// `GetTranslations` (ToggleSwitch_Partial.cpp:421-438).
fn get_translations(switch: &DependencyObject) {
    let (knob, curtain) = data(switch, |data| (part_of(&data.knob_transform), part_of(&data.curtain_transform)));
    let knob = knob.map(|t| x_of(&t));
    let curtain = curtain.map(|t| x_of(&t));
    with_data(switch, |data| {
        if let Some(x) = knob {
            data.knob_translation = x;
        }
        if let Some(x) = curtain {
            data.curtain_translation = x;
        }
    });
}

fn settings_of(switch: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match switch.get_value(PropertyIndex(PROP_TOGGLESWITCH_TEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

/// `SetTranslations` (ToggleSwitch_Partial.cpp:440-485): clamp each translation to its range,
/// write it to the part transform and the "current" offsets to the TemplateSettings.
fn set_translations(switch: &DependencyObject) {
    let Some(state) = with_data(switch, |data| {
        (
            part_of(&data.knob_transform),
            data.knob_translation.min(data.max_knob_translation).max(data.min_knob_translation),
            data.min_knob_translation,
            data.max_knob_translation,
            part_of(&data.curtain_transform),
            data.curtain_translation.min(data.max_curtain_translation).max(data.min_curtain_translation),
            data.min_curtain_translation,
            data.max_curtain_translation,
        )
    }) else {
        return;
    };
    let (knob, knob_x, knob_min, knob_max, curtain, curtain_x, curtain_min, curtain_max) = state;
    let settings = settings_of(switch);
    if let Some(knob) = knob {
        let _ = knob.set_value(PropertyIndex(PROP_TRANSLATETRANSFORM_X), Value::F64(knob_x));
        if let Some(settings) = &settings {
            let _ = ToggleSwitchTemplateSettings::set_offset(settings, KNOB_CURRENT_TO_OFF_OFFSET, knob_x - knob_min);
            let _ = ToggleSwitchTemplateSettings::set_offset(settings, KNOB_CURRENT_TO_ON_OFFSET, knob_x - knob_max);
        }
    }
    if let Some(curtain) = curtain {
        let _ = curtain.set_value(PropertyIndex(PROP_TRANSLATETRANSFORM_X), Value::F64(curtain_x));
        if let Some(settings) = &settings {
            let _ = ToggleSwitchTemplateSettings::set_offset(settings, CURTAIN_CURRENT_TO_OFF_OFFSET, curtain_x - curtain_min);
            let _ = ToggleSwitchTemplateSettings::set_offset(settings, CURTAIN_CURRENT_TO_ON_OFFSET, curtain_x - curtain_max);
        }
    }
}

/// `ClearTranslations` (ToggleSwitch_Partial.cpp:487-509).
fn clear_translations(switch: &DependencyObject) {
    let (knob, curtain) = data(switch, |data| (part_of(&data.knob_transform), part_of(&data.curtain_transform)));
    for transform in [knob, curtain].into_iter().flatten() {
        let _ = transform.clear_value(PropertyIndex(PROP_TRANSLATETRANSFORM_X));
    }
}

/// `MoveDelta` (ToggleSwitch_Partial.cpp:578-589).
fn move_delta(switch: &DependencyObject, delta: f64) {
    with_data(switch, |data| {
        data.curtain_translation += delta;
        data.knob_translation += delta;
    });
    set_translations(switch);
}

/// `MoveCompleted` (ToggleSwitch_Partial.cpp:592-618): past half the knob range the drag toggles.
fn move_completed(switch: &Strong<DependencyObject>, was_moved: bool) {
    let toggled = was_moved
        && data(switch, |data| {
            let half = (data.max_knob_translation - data.min_knob_translation) / 2.0;
            if is_on(switch) { data.knob_translation <= half } else { data.knob_translation >= half }
        });
    clear_translations(switch);
    if toggled {
        toggle(switch);
    } else {
        update_visual_state(switch, true);
    }
}

fn owner_of(part: &DependencyObject) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::templated_parent(part).filter(|owner| owner.type_index() == TypeIndex(TYPE_TOGGLESWITCH)
        || uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_TOGGLESWITCH), owner.type_index()))
}

/// `DragStartedHandler` (ToggleSwitch_Partial.cpp:803-821).
extern "C" fn on_drag_started(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(switch) = owner_of(sender) else { return };
    with_data(&switch, |data| {
        data.is_dragging = true;
        data.was_dragged = false;
    });
    UIElement::focus(&switch, FocusState::Pointer);
    get_translations(&switch);
    update_visual_state(&switch, true);
    set_translations(&switch);
}

/// `DragDeltaHandler` (ToggleSwitch_Partial.cpp:823-842).
extern "C" fn on_drag_delta(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(switch) = owner_of(sender) else { return };
    let Some(delta) = args.payload::<DragDeltaEventArgs>().map(|delta| delta.horizontal_change) else { return };
    // Vertical movement is allowed (it prevents scrolling) but does not move the knob.
    if delta != 0.0 {
        with_data(&switch, |data| data.was_dragged = true);
        move_delta(&switch, delta);
    }
}

/// `DragCompletedHandler` (ToggleSwitch_Partial.cpp:844-867).
extern "C" fn on_drag_completed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(switch) = owner_of(sender) else { return };
    if args.payload::<DragCompletedEventArgs>().is_none_or(|completed| completed.canceled) {
        return;
    }
    let was_dragged = with_data(&switch, |data| {
        data.is_dragging = false;
        data.was_dragged
    })
    .unwrap_or(false);
    move_completed(&switch, was_dragged);
}

/// `TapHandler` (ToggleSwitch_Partial.cpp:869-891).
extern "C" fn on_tapped(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(switch) = owner_of(sender) else { return };
    if args.handled() || data(&switch, |data| data.is_dragging) {
        return;
    }
    toggle(&switch);
    args.set_handled(true);
}

fn width_of(element: &DependencyObject) -> f64 {
    f64::from(UIElement::render_size(element).width)
}

/// `SizeChangedHandler` (ToggleSwitch_Partial.cpp:894-998).
extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(switch) = owner_of(sender) {
        update_translation_ranges(&switch);
    }
}

fn update_translation_ranges(switch: &Strong<DependencyObject>) {
    let (curtain_bounds, curtain_clip, curtain_transform, knob, knob_bounds, knob_transform) = data(switch, |data| {
        (
            part_of(&data.curtain_bounds),
            part_of(&data.curtain_clip),
            part_of(&data.curtain_transform),
            part_of(&data.knob),
            part_of(&data.knob_bounds),
            part_of(&data.knob_transform),
        )
    });
    let mut curtain_bounds_width = 0.0;
    if let Some(bounds) = &curtain_bounds {
        curtain_bounds_width = width_of(bounds);
        if let Some(clip_target) = &curtain_clip {
            let clip = RectangleGeometry::create();
            let height = f64::from(UIElement::render_size(bounds).height);
            let rect = Rect { x: 0.0, y: 0.0, width: curtain_bounds_width, height };
            let _ = clip.set_value(PropertyIndex(PROP_RECTANGLEGEOMETRY_RECT), Value::Struct(StructValue::Rect(rect)));
            let _ = clip_target.set_value(PropertyIndex(PROP_UIELEMENT_CLIP), Value::Object(clip));
        }
    }
    let on = is_on(switch);
    let knob_range = match (&knob, &knob_bounds, &knob_transform) {
        (Some(knob), Some(bounds), Some(transform)) => {
            let translation = x_of(transform);
            let (bounds_width, knob_width) = (width_of(bounds), width_of(knob));
            let (min, mut max) = if on {
                (translation - bounds_width + knob_width, translation)
            } else {
                (translation, translation + bounds_width - knob_width)
            };
            // The negative margin effects of the phone template.
            if let Value::Struct(StructValue::Thickness(margin)) = knob.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
                if margin.left < 0.0 {
                    max -= margin.left;
                }
                if margin.right < 0.0 {
                    max -= margin.right;
                }
            }
            Some((min, max))
        }
        _ => None,
    };
    let curtain_range = match (&curtain_bounds, &curtain_transform) {
        (Some(_), Some(transform)) => {
            let translation = x_of(transform);
            Some(if on { (translation - curtain_bounds_width, translation) } else { (translation, translation + curtain_bounds_width) })
        }
        _ => None,
    };
    let ranges = with_data(switch, |data| {
        if let Some((min, max)) = knob_range {
            data.min_knob_translation = min;
            data.max_knob_translation = max;
        }
        if let Some((min, max)) = curtain_range {
            data.min_curtain_translation = min;
            data.max_curtain_translation = max;
        }
        (data.min_knob_translation, data.max_knob_translation, data.min_curtain_translation, data.max_curtain_translation)
    });
    if let (Some(settings), Some((knob_min, knob_max, curtain_min, curtain_max))) = (settings_of(switch), ranges) {
        let _ = ToggleSwitchTemplateSettings::set_offset(&settings, KNOB_OFF_TO_ON_OFFSET, knob_min - knob_max);
        let _ = ToggleSwitchTemplateSettings::set_offset(&settings, KNOB_ON_TO_OFF_OFFSET, knob_max - knob_min);
        let _ = ToggleSwitchTemplateSettings::set_offset(&settings, CURTAIN_OFF_TO_ON_OFFSET, curtain_min - curtain_max);
        let _ = ToggleSwitchTemplateSettings::set_offset(&settings, CURTAIN_ON_TO_OFF_OFFSET, curtain_max - curtain_min);
    }
}

/// `OnGotFocus`/`OnLostFocus` -> `FocusChanged` (ToggleSwitch_Partial.cpp:664-699).
extern "C" fn on_focus_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(switch) = upgrade(sender) {
        update_visual_state(&switch, true);
    }
}

/// `OnPointerEntered` (ToggleSwitch_Partial.cpp:701-714).
extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(switch) = upgrade(sender) else { return };
    with_data(&switch, |data| data.is_pointer_over = true);
    update_visual_state(&switch, true);
}

/// `OnPointerExited` (ToggleSwitch_Partial.cpp:716-730).
extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(switch) = upgrade(sender) else { return };
    with_data(&switch, |data| data.is_pointer_over = false);
    update_visual_state(&switch, true);
}

/// `OnPointerCaptureLost` (ToggleSwitch_Partial.cpp:733-753).
extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(switch) = upgrade(sender) else { return };
    with_data(&switch, |data| {
        if !data.is_dragging {
            data.is_pointer_over = false;
        }
    });
    update_visual_state(&switch, true);
}

/// `HandlesKey` (ToggleSwitch_Partial.cpp:1001-1007).
fn handles_key(key: u32) -> bool {
    key == VIRTUAL_KEY_SPACE || key == VIRTUAL_KEY_GAMEPAD_A
}

fn original_key(args: &RoutedEventArgs) -> Option<u32> {
    args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::original_key)
}

/// `OnKeyDown` -> `KeyPress::ToggleSwitch::KeyDown` (ToggleSwitch_Partial.cpp:756-780): the key
/// that will toggle on key up is handled now so it does not scroll a parent.
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(switch) = upgrade(sender) else { return };
    if args.handled() || data(&switch, |data| data.is_dragging) {
        return;
    }
    let Some(key) = original_key(args) else { return };
    let handled = handles_key(key);
    args.set_handled(handled);
    with_data(&switch, |data| data.handled_key_down = handled);
}

/// `OnKeyUp` -> `KeyPress::ToggleSwitch::KeyUp` (ToggleSwitch_Partial.cpp:783-800,
/// ToggleSwitchKeyProcess.h:22-82).
extern "C" fn on_key_up(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(switch) = upgrade(sender) else { return };
    let Some(key) = original_key(args) else { return };
    let mut handled = args.handled();
    let handles = handles_key(key);
    let handled_key_down =
        handles && with_data(&switch, |data| std::mem::take(&mut data.handled_key_down)).unwrap_or(false);
    if key == VIRTUAL_KEY_GAMEPAD_A {
        toggle(&switch);
        handled = true;
    }
    if handles && handled_key_down && !handled && !data(&switch, |data| data.is_dragging) {
        let ltr = !matches!(
            switch.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(FLOW_DIRECTION_RIGHT_TO_LEFT)
        );
        let toggle_off = (key == VIRTUAL_KEY_LEFT && ltr)
            || (key == VIRTUAL_KEY_RIGHT && !ltr)
            || key == VIRTUAL_KEY_DOWN
            || key == VIRTUAL_KEY_HOME;
        let toggle_on = !toggle_off
            && ((key == VIRTUAL_KEY_RIGHT && ltr)
                || (key == VIRTUAL_KEY_LEFT && !ltr)
                || key == VIRTUAL_KEY_UP
                || key == VIRTUAL_KEY_END);
        let on = is_on(&switch);
        if (!on && toggle_on) || (on && toggle_off) || key == VIRTUAL_KEY_SPACE {
            toggle(&switch);
            handled = true;
        }
    }
    args.set_handled(handled);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ToggleSwitch`.
pub struct ToggleSwitch;

impl ToggleSwitch {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TOGGLE_SWITCH_VTABLE
    }

    /// Creates a ToggleSwitch (`new ToggleSwitch()`).
    pub fn create() -> Strong<DependencyObject> {
        create_toggle_switch(TypeIndex(TYPE_TOGGLESWITCH))
    }

    /// `IsOn`.
    pub fn is_on(switch: &DependencyObject) -> bool {
        is_on(switch)
    }

    /// `TemplateSettings`.
    pub fn template_settings(switch: &DependencyObject) -> Option<Strong<DependencyObject>> {
        settings_of(switch)
    }

    /// `AutomationToggleSwitchOnToggle` (ToggleSwitch_Partial.cpp:526-535).
    pub fn automation_on_toggle(switch: &Strong<DependencyObject>) {
        toggle(switch);
    }

    /// The `SwitchThumb` part `AutomationGetClickablePoint` (:537-551) clicks, else the switch.
    pub(crate) fn clickable_element(switch: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        data(switch, |data| part_of(&data.thumb)).unwrap_or_else(|| switch.clone())
    }

    /// `(m_minKnobTranslation, m_maxKnobTranslation)`, computed by `SizeChangedHandler`.
    pub fn knob_translation_range(switch: &DependencyObject) -> (f64, f64) {
        data(switch, |data| (data.min_knob_translation, data.max_knob_translation))
    }

    /// Whether the knob is being dragged (`m_isDragging`).
    pub fn is_dragging(switch: &DependencyObject) -> bool {
        data(switch, |data| data.is_dragging)
    }
}
