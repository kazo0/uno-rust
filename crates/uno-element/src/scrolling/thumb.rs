//! `Microsoft.UI.Xaml.Controls.Primitives.Thumb`: the draggable part of `ScrollBar` and
//! `Slider` (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Thumb_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/Thumb.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.Thumb
//!
//! Ported (Thumb_Partial.cpp): `CancelDrag` (:29-42), `OnPropertyChanged2` for `IsDragging` and
//! `Visibility` (:48-104), `OnIsEnabledChanged` (:107-130), `OnGotFocus`/`OnLostFocus`
//! (:133-167), `put_IgnoreTouchInput`/`ShouldIgnoreInput` (:170-202), the pointer handlers
//! `OnPointerEntered`/`Exited`/`Moved`/`Pressed`/`Released`/`CaptureLost` (:205-501), the three
//! `RaiseDrag*` helpers (:575-634), `UpdateVisualState` (:637-681) and `OnApplyTemplate`
//! (:684-695). The handlers are registered as the thumb's first instance handlers when it is
//! created (the `button.rs` pattern), so they run before handlers the app adds. A press records
//! the inverse of the parent's transform to the root (`m_tpTransformToOriginal`) and every
//! position is mapped through that same matrix until the drag ends.
//!
//! The `ScrollBar` branch of `OnPointerPressed` (:375-386) is ported: a thumb whose templated
//! parent is a ScrollBar that ignores user input starts no drag, and a pen press caches and
//! clears the `System` manipulation mode (`CacheAndReplacePrePenDragManipulationMode`,
//! :535-551), restored on release, capture loss and cancel
//! (`RestorePrePenDragManipulationMode`, :553-573, `OnPointerCanceled`, :503-510).
//!
//! The `Slider` branch of `OnPointerPressed` (:353-373) is ported: a press on a Slider's thumb
//! opens its disambiguation ToolTip and sets the Slider pressed (`range/slider.rs`, 08-03).
//!
//! Default style: the Fluent corpus has no Thumb style; WinUI's comes from generic.xaml
//! (:7401-7468, Uno `Generic.xaml`:7402). [`ensure_default_style`] registers a code-built port
//! of it in the framework generic dictionary, as `content_control.rs` does for ContentControl.
//! Its `Thumb*` theme brushes live in generic.xaml's theme dictionaries, which are not vendored,
//! so they stay unresolved (`tracking/deviations/07-16-thumb-generic-style.md`).
//!
//! Automation: `OnCreateAutomationPeer` (:513-532) returns a `ThumbAutomationPeer`
//! (`thumb_automation_peer.rs`).

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_THUMB_DRAGCOMPLETED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGSTARTED,
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCANCELED,
    EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_BORDER_BACKGROUND,
    PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CORNERRADIUS,
    PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERBRUSH, PROP_CONTROL_BORDERTHICKNESS,
    PROP_CONTROL_CORNERRADIUS, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE,
    PROP_DOUBLEANIMATION_TO, PROP_THUMB_ISDRAGGING, PROP_TIMELINE_DURATION,
    PROP_UIELEMENT_ISTABSTOP, PROP_UIELEMENT_MANIPULATIONMODE, PROP_UIELEMENT_OPACITY,
    PROP_UIELEMENT_VISIBILITY, TYPE_SCROLLBAR, TYPE_SLIDER, TYPE_THUMB,
};
use uno_props::events::raise_direct_event;
use uno_props::{BaseSource, ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, StructValue, Value};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::{Duration, Matrix, Point, Thickness};

use crate::border::Border;
use crate::control::{CONTROL_VTABLE, ControlData, control_drain_class_data, create_control_with};
use crate::control_template::ControlTemplate;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::grid::Grid;
use crate::panel::Panel;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs, invert_matrix};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::visual_state::VisualState;
use crate::visual_state_group::VisualStateGroup;
use crate::visual_state_manager::VisualStateManager;
use crate::visual_tree_helper::VisualTreeHelper;

pub(crate) static THUMB_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_THUMB),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_thumb),
    on_property_changed: Some(thumb_property_changed),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(thumb_on_apply_template),
    on_create_automation_peer: Some(super::thumb_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `DragStartedEventArgs`, carried in the `RoutedEventArgs` payload of `DragStarted`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DragStartedEventArgs {
    /// `HorizontalOffset`: the press point in the parent's coordinates.
    pub horizontal_offset: f64,
    /// `VerticalOffset`.
    pub vertical_offset: f64,
}

/// `DragDeltaEventArgs`, carried in the `RoutedEventArgs` payload of `DragDelta`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DragDeltaEventArgs {
    /// `HorizontalChange` since the previous `DragDelta` (or `DragStarted`).
    pub horizontal_change: f64,
    /// `VerticalChange`.
    pub vertical_change: f64,
}

/// `DragCompletedEventArgs`, carried in the `RoutedEventArgs` payload of `DragCompleted`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DragCompletedEventArgs {
    /// `HorizontalChange` over the whole drag.
    pub horizontal_change: f64,
    /// `VerticalChange` over the whole drag.
    pub vertical_change: f64,
    /// `Canceled`: the drag ended through `CancelDrag`.
    pub canceled: bool,
}

/// Per-thumb state (`Thumb` members, Thumb_Partial.h), stored in `ControlData::extra`.
#[derive(Default)]
struct ThumbData {
    /// `IsPointerOver` (WinUI keeps it on the control; it is not a public Thumb property).
    is_pointer_over: bool,
    /// `m_ignoreTouchInput`.
    ignore_touch_input: bool,
    /// `m_origin`: the press point in the parent's coordinates.
    origin: Point,
    /// `m_previousPosition`.
    previous_position: Point,
    /// `m_tpTransformToOriginal`: window -> parent coordinates, fixed at the press.
    transform_to_original: Option<Matrix>,
    /// `m_prePenDragManipulationMode` (`ManipulationModes`, 0 = None).
    pre_pen_drag_manipulation_mode: i64,
}

/// `ManipulationModes.System`.
const MANIPULATION_MODES_SYSTEM: i64 = 0x10000;

fn with_data<R>(thumb: &DependencyObject, f: impl FnOnce(&mut ThumbData) -> R) -> Option<R> {
    thumb
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<ThumbData>())
                .map(f)
        })
        .flatten()
}

fn create_thumb(type_index: TypeIndex) -> Strong<DependencyObject> {
    ensure_default_style();
    let thumb = create_control_with(type_index, &THUMB_VTABLE);
    thumb.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ThumbData::default()));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCANCELED, on_pointer_canceled as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_focus_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_focus_changed as RoutedEventHandlerFn),
    ] {
        add_handler_record(&thumb, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    thumb
}

fn is_enabled(thumb: &DependencyObject) -> bool {
    !matches!(thumb.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
}

fn is_dragging(thumb: &DependencyObject) -> bool {
    matches!(thumb.get_value(PropertyIndex(PROP_THUMB_ISDRAGGING)), Value::Bool(true))
}

fn set_is_dragging(thumb: &DependencyObject, value: bool) {
    // A plain bool property of Thumb; the set cannot fail validation.
    let _ = thumb.set_value(PropertyIndex(PROP_THUMB_ISDRAGGING), Value::Bool(value));
}

fn is_pointer_over(thumb: &DependencyObject) -> bool {
    with_data(thumb, |data| data.is_pointer_over).unwrap_or(false)
}

fn set_is_pointer_over(thumb: &DependencyObject, value: bool) {
    with_data(thumb, |data| data.is_pointer_over = value);
}

fn upgrade(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(object).upgrade()
}

/// `OnPropertyChanged2` (Thumb_Partial.cpp:48-76) and `OnIsEnabledChanged` (:107-130).
fn thumb_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(thumb) = upgrade(object) else { return };
    match change.property.0 {
        // `OnDraggingChanged`.
        PROP_THUMB_ISDRAGGING => update_visual_state(&thumb, true),
        // `OnVisibilityChanged`: a hidden thumb is not under the pointer.
        PROP_UIELEMENT_VISIBILITY => {
            if !matches!(change.new_value, Value::Enum(0)) {
                set_is_pointer_over(&thumb, false);
            }
            update_visual_state(&thumb, true);
        }
        PROP_CONTROL_ISENABLED => {
            if !is_enabled(&thumb) {
                set_is_pointer_over(&thumb, false);
                if is_dragging(&thumb) {
                    set_is_dragging(&thumb, false);
                    raise_drag_completed(&thumb, false);
                }
            }
            update_visual_state(&thumb, true);
        }
        _ => {}
    }
}

/// `OnApplyTemplate` (Thumb_Partial.cpp:684-695): sync the visual state, no transitions.
fn thumb_on_apply_template(thumb: &Strong<DependencyObject>) {
    update_visual_state(thumb, false);
}

/// `UpdateVisualState` (Thumb_Partial.cpp:637-681).
fn update_visual_state(thumb: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = is_enabled(thumb);
    let common = if !enabled {
        "Disabled"
    } else if is_dragging(thumb) {
        "Pressed"
    } else if is_pointer_over(thumb) {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(thumb, common, use_transitions);
    let focus = if UIElement::focus_state(thumb) != FocusState::Unfocused && enabled {
        "Focused"
    } else {
        "Unfocused"
    };
    VisualStateManager::go_to_state(thumb, focus, use_transitions);
}

/// `ShouldIgnoreInput` (Thumb_Partial.cpp:177-202): touch input while `IgnoreTouchInput` is set.
fn should_ignore_input(thumb: &DependencyObject, args: &RoutedEventArgs) -> bool {
    with_data(thumb, |data| data.ignore_touch_input).unwrap_or(false)
        && args
            .payload::<PointerRoutedEventArgs>()
            .is_some_and(|pointer| pointer.current_point().device_type == PointerDeviceType::Touch)
}

fn transform(matrix: &Matrix, point: Point) -> Point {
    Point {
        x: point.x * matrix.m11 + point.y * matrix.m21 + matrix.offset_x,
        y: point.x * matrix.m12 + point.y * matrix.m22 + matrix.offset_y,
    }
}

extern "C" fn on_focus_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // `OnGotFocus`/`OnLostFocus` -> `FocusChanged` (Thumb_Partial.cpp:133-167).
    if let Some(thumb) = upgrade(sender) {
        update_visual_state(&thumb, true);
    }
}

extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(thumb) = upgrade(sender) else { return };
    if should_ignore_input(&thumb, args) || !is_enabled(&thumb) {
        return;
    }
    set_is_pointer_over(&thumb, true);
    update_visual_state(&thumb, true);
}

extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(thumb) = upgrade(sender) else { return };
    if should_ignore_input(&thumb, args) || !is_enabled(&thumb) {
        return;
    }
    set_is_pointer_over(&thumb, false);
    update_visual_state(&thumb, true);
}

extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(thumb) = upgrade(sender) else { return };
    if should_ignore_input(&thumb, args) || !is_dragging(&thumb) {
        return;
    }
    let Some(position) = args.payload::<PointerRoutedEventArgs>().map(|p| p.current_point().position) else {
        return;
    };
    let Some((transformed, previous)) = with_data(&thumb, |data| {
        let matrix = data.transform_to_original.unwrap_or(Matrix::IDENTITY);
        (transform(&matrix, position), data.previous_position)
    }) else {
        return;
    };
    if transformed != previous {
        raise_drag_delta(&thumb, transformed.x - previous.x, transformed.y - previous.y);
        with_data(&thumb, |data| data.previous_position = transformed);
    }
}

extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(thumb) = upgrade(sender) else { return };
    if should_ignore_input(&thumb, args) {
        return;
    }
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else { return };
    let point = pointer_args.current_point();
    let pointer = pointer_args.pointer();
    if !point.properties.is_left_button_pressed || is_dragging(&thumb) || !is_enabled(&thumb) {
        return;
    }
    let Some(parent) = VisualTreeHelper::get_parent(&thumb) else { return };
    let templated_parent = uno_props::namescope::templated_parent(&thumb);
    if let Some(slider) = templated_parent
        .as_ref()
        .filter(|parent| is_assignable_from(TypeIndex(TYPE_SLIDER), parent.type_index()))
    {
        // The thumb handles the press, so the Slider never sees it: report it here.
        crate::range::slider::on_thumb_pointer_pressed(slider, point.device_type);
    }
    if let Some(scroll_bar) = uno_props::namescope::templated_parent(&thumb)
        .filter(|parent| is_assignable_from(TypeIndex(TYPE_SCROLLBAR), parent.type_index()))
    {
        // Do not start a thumb drag when the owning ScrollBar was told to ignore user input.
        if crate::scrolling::ScrollBar::is_ignoring_user_input(&scroll_bar) {
            return;
        }
        cache_and_replace_pre_pen_drag_manipulation_mode(&thumb, point.device_type);
    }
    args.set_handled(true);
    UIElement::capture_pointer(&thumb, &pointer);
    set_is_dragging(&thumb, true);
    // `m_tpTransformToOriginal`: the inverse of the parent's transform to the root.
    let matrix = invert_matrix(&UIElement::transform_to_visual(&parent, None));
    let origin = transform(&matrix, point.position);
    with_data(&thumb, |data| {
        data.transform_to_original = Some(matrix);
        data.origin = origin;
        data.previous_position = origin;
    });
    raise_drag_started(&thumb);
}

extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    end_drag(sender, args);
}

extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    end_drag(sender, args);
}

extern "C" fn on_pointer_canceled(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    // `OnPointerCanceled` (Thumb_Partial.cpp:503-510).
    restore_pre_pen_drag_manipulation_mode(sender, args);
}

/// `CacheAndReplacePrePenDragManipulationMode` (Thumb_Partial.cpp:535-551): a pen drag clears
/// the `System` manipulation mode so the pen drives the thumb, not a pan.
fn cache_and_replace_pre_pen_drag_manipulation_mode(thumb: &DependencyObject, device: PointerDeviceType) {
    if device != PointerDeviceType::Pen {
        return;
    }
    let Value::Enum(mode) = thumb.get_value(PropertyIndex(PROP_UIELEMENT_MANIPULATIONMODE)) else { return };
    if mode & MANIPULATION_MODES_SYSTEM == MANIPULATION_MODES_SYSTEM {
        let _ = thumb.set_value(PropertyIndex(PROP_UIELEMENT_MANIPULATIONMODE), Value::Enum(mode & !MANIPULATION_MODES_SYSTEM));
        with_data(thumb, |data| data.pre_pen_drag_manipulation_mode = mode);
    }
}

/// `RestorePrePenDragManipulationMode` (Thumb_Partial.cpp:553-573).
fn restore_pre_pen_drag_manipulation_mode(thumb: &DependencyObject, args: &RoutedEventArgs) {
    let cached = with_data(thumb, |data| data.pre_pen_drag_manipulation_mode).unwrap_or(0);
    let is_pen = args
        .payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.current_point().device_type == PointerDeviceType::Pen);
    if cached != 0 && is_pen {
        with_data(thumb, |data| data.pre_pen_drag_manipulation_mode = 0);
        let _ = thumb.set_value(PropertyIndex(PROP_UIELEMENT_MANIPULATIONMODE), Value::Enum(cached));
    }
}

/// `OnPointerReleased`/`OnPointerCaptureLost` (Thumb_Partial.cpp:436-501).
fn end_drag(sender: &DependencyObject, args: &RoutedEventArgs) {
    let Some(thumb) = upgrade(sender) else { return };
    restore_pre_pen_drag_manipulation_mode(&thumb, args);
    if should_ignore_input(&thumb, args) {
        return;
    }
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>().map(PointerRoutedEventArgs::pointer) else { return };
    if is_dragging(&thumb) && is_enabled(&thumb) {
        set_is_dragging(&thumb, false);
        UIElement::release_pointer_capture(&thumb, &pointer);
        raise_drag_completed(&thumb, false);
    }
}

fn raise(thumb: &Strong<DependencyObject>, event: u32, payload: impl std::any::Any) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(payload);
    raise_direct_event(thumb, EventIndex(event), &mut args);
}

/// `RaiseDragStarted` (Thumb_Partial.cpp:575-593).
fn raise_drag_started(thumb: &Strong<DependencyObject>) {
    let Some(origin) = with_data(thumb, |data| data.origin) else { return };
    raise(
        thumb,
        EVENT_THUMB_DRAGSTARTED,
        DragStartedEventArgs { horizontal_offset: origin.x, vertical_offset: origin.y },
    );
}

/// `RaiseDragDelta` (Thumb_Partial.cpp:595-613).
fn raise_drag_delta(thumb: &Strong<DependencyObject>, dx: f64, dy: f64) {
    raise(
        thumb,
        EVENT_THUMB_DRAGDELTA,
        DragDeltaEventArgs { horizontal_change: dx, vertical_change: dy },
    );
}

/// `RaiseDragCompleted` (Thumb_Partial.cpp:615-634).
fn raise_drag_completed(thumb: &Strong<DependencyObject>, canceled: bool) {
    let Some((origin, previous)) = with_data(thumb, |data| (data.origin, data.previous_position)) else {
        return;
    };
    raise(
        thumb,
        EVENT_THUMB_DRAGCOMPLETED,
        DragCompletedEventArgs {
            horizontal_change: previous.x - origin.x,
            vertical_change: previous.y - origin.y,
            canceled,
        },
    );
}

// ---------------------------------------------------------------------------------------------
// The generic.xaml default style (:7401-7468).

/// One `<DoubleAnimation Duration="0" To=".." Storyboard.TargetName=".." TargetProperty="Opacity"/>`.
fn opacity_to(target: &str, to: f64) -> Strong<DependencyObject> {
    let animation = uno_anim::DoubleAnimation::create();
    let _ = animation.set_value(PropertyIndex(PROP_DOUBLEANIMATION_TO), Value::F64(to));
    let _ = animation.set_value(
        PropertyIndex(PROP_TIMELINE_DURATION),
        Value::Struct(StructValue::Duration(Duration::TimeSpan(0))),
    );
    let _ = uno_anim::Storyboard::set_target_name(&animation, target);
    let _ = uno_anim::Storyboard::set_target_property(&animation, "Opacity");
    animation
}

/// The `PointerOver`/`Pressed` storyboard: `shown` to opacity 1, `Background` to 0.
fn show_layer(shown: &str) -> Strong<DependencyObject> {
    let storyboard = uno_anim::Storyboard::create();
    let _ = uno_anim::Storyboard::add_child(&storyboard, &opacity_to(shown, 1.0));
    let _ = uno_anim::Storyboard::add_child(&storyboard, &opacity_to("Background", 0.0));
    storyboard
}

/// The Thumb `ControlTemplate` (generic.xaml:7408-7464).
fn thumb_default_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let group = VisualStateGroup::create_named("CommonStates");
    for (name, storyboard) in [
        ("Normal", None),
        ("PointerOver", Some(show_layer("BackgroundPointerOver"))),
        ("Pressed", Some(show_layer("BackgroundPressed"))),
        ("Disabled", None),
    ] {
        let state = VisualState::create_named(name);
        if let Some(storyboard) = storyboard {
            let _ = VisualState::set_storyboard(&state, Some(&storyboard));
        }
        let _ = VisualStateGroup::add_state(&group, &state);
    }
    let _ = VisualStateManager::set_visual_state_groups(&root, &[group]);

    let children = Panel::children(&root).expect("Grid has Children");
    for (name, brushes) in [
        ("Background", None),
        ("BackgroundPointerOver", Some(("ThumbBackgroundPointerOver", "ThumbBorderBrushPointerOver"))),
        ("BackgroundPressed", Some(("ThumbBackgroundPressed", "ThumbBorderBrushPressed"))),
    ] {
        let border = Border::create();
        let _ = cx.register_name(name, &border);
        cx.template_bind(&border, PropertyIndex(PROP_BORDER_BORDERTHICKNESS), PropertyIndex(PROP_CONTROL_BORDERTHICKNESS));
        cx.template_bind(&border, PropertyIndex(PROP_BORDER_CORNERRADIUS), PropertyIndex(PROP_CONTROL_CORNERRADIUS));
        match brushes {
            None => {
                cx.template_bind(&border, PropertyIndex(PROP_BORDER_BACKGROUND), PropertyIndex(PROP_CONTROL_BACKGROUND));
                cx.template_bind(&border, PropertyIndex(PROP_BORDER_BORDERBRUSH), PropertyIndex(PROP_CONTROL_BORDERBRUSH));
            }
            Some((background, border_brush)) => {
                cx.set_theme_resource(&border, PropertyIndex(PROP_BORDER_BACKGROUND), ResourceKey::string(background), BaseSource::Local);
                cx.set_theme_resource(&border, PropertyIndex(PROP_BORDER_BORDERBRUSH), ResourceKey::string(border_brush), BaseSource::Local);
                let _ = border.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(0.0));
            }
        }
        let _ = UIElementCollection::append(&children, Value::Object(border));
    }
    root
}

thread_local! {
    static DEFAULT_STYLE_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

/// Registers the generic.xaml Thumb default style (:7401-7468) in the framework generic
/// dictionary, once per thread.
pub fn ensure_default_style() {
    if DEFAULT_STYLE_REGISTERED.with(|flag| flag.replace(true)) {
        return;
    }
    let style = Style::create_for_target(TypeIndex(TYPE_THUMB));
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_THUMB), TemplateFactory::new(thumb_default_template));
    let setters = Style::setters(&style);
    for (property, value) in [
        (PROP_CONTROL_BACKGROUND, uno_styling::theme_resource_value(ResourceKey::string("ThumbBackground"))),
        (
            PROP_CONTROL_BORDERTHICKNESS,
            Value::Struct(StructValue::Thickness(Thickness { left: 1.0, top: 1.0, right: 1.0, bottom: 1.0 })),
        ),
        (PROP_UIELEMENT_ISTABSTOP, Value::Bool(false)),
        (PROP_CONTROL_BORDERBRUSH, uno_styling::theme_resource_value(ResourceKey::string("ThumbBorderBrush"))),
        (PROP_CONTROL_TEMPLATE, Value::Object(template)),
    ] {
        let setter = Setter::create_with(PropertyIndex(property), value);
        let _ = SetterBaseCollection::add(&setters, &setter);
    }
    ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(TypeIndex(TYPE_THUMB)),
        Value::Object(style),
    );
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.Thumb`.
pub struct Thumb;

impl Thumb {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &THUMB_VTABLE
    }

    /// Creates a Thumb (`new Thumb()`).
    pub fn create() -> Strong<DependencyObject> {
        create_thumb(TypeIndex(TYPE_THUMB))
    }

    /// `IsDragging`.
    pub fn is_dragging(thumb: &DependencyObject) -> bool {
        is_dragging(thumb)
    }

    /// Whether the pointer is over the thumb (WinUI's control-level `IsPointerOver`).
    pub fn is_pointer_over(thumb: &DependencyObject) -> bool {
        is_pointer_over(thumb)
    }

    /// `CancelDrag` (Thumb_Partial.cpp:29-42): ends a drag in progress with
    /// `DragCompleted(Canceled = true)`. The pointer capture is kept, as in WinUI.
    pub fn cancel_drag(thumb: &Strong<DependencyObject>) {
        if is_dragging(thumb) {
            set_is_dragging(thumb, false);
            raise_drag_completed(thumb, true);
        }
    }

    /// `put_IgnoreTouchInput` (Thumb_Partial.cpp:170-175): the internal switch ScrollBar sets so
    /// its thumbs ignore touch (panning drives the ScrollViewer instead).
    pub fn set_ignore_touch_input(thumb: &DependencyObject, value: bool) {
        with_data(thumb, |data| data.ignore_touch_input = value);
    }
}
