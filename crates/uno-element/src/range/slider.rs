//! `Microsoft.UI.Xaml.Controls.Slider`: the value-on-a-track control over `RangeBase`, edited by
//! thumb drag, track press and the keyboard (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Slider_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/controls/KeyDownUp/inc/SliderKeyProcess.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Slider/Slider.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Slider
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Slider.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Slider.ThumbAtMaximum_12401.cs
//!
//! - `GetDefaultValue2` (:72-96): `Maximum` 100, `SmallChange` 1, `LargeChange` 10
//!   (Slider_Partial.h:13-15). `Minimum`/`Maximum`/`Value` validation (non-finite values are
//!   rejected) and clamping are `RangeBase`'s.
//! - `OnPropertyChanged2` (:101-155), `OnIsEnabledChanged` (:183-201), `OnVisibilityChanged`
//!   (:204-221), `OnFocusEngaged`/`OnFocusDisengaged` (:158-180), `OnGotFocus`/`OnLostFocus`
//!   (:224-268), `OnKeyDown` (:271-315) with `KeyPress::Slider::KeyDown` (SliderKeyProcess.h:
//!   11-74: Left/Right/Up/Down step by `SmallChange` honouring `FlowDirection` and
//!   `IsDirectionReversed`, Home/End go to `Minimum`/`Maximum`; WinUI handles no PageUp/
//!   PageDown), `OnPreviewKeyDown`/`OnPreviewKeyUp` (:318-381), `OnPointerEntered`/`Exited`
//!   (:384-476), the container's `OnPointerPressed`/`Moved`/`Released`/`CaptureLost`
//!   (:479-687), `PerformPointerUpAction` (:645-659), `GetPlainText` (:733-746, the `Header`
//!   string, in the element peer's `plain_text`), `ChangeVisualState` (:749-830).
//! - `OnApplyTemplate` (:833-1082): every part by its literal name (`HorizontalTemplate`,
//!   `VerticalTemplate`, the six TickBars, `HorizontalDecreaseRect`/`VerticalDecreaseRect`,
//!   `HorizontalThumb`/`VerticalThumb`, `SliderContainer`), thumb drag and size handlers, the
//!   default disambiguation ToolTip on a thumb that has none (`SetDefaultThumbToolTip`,
//!   :2042-2118, with `DefaultDisambiguationUIConverter`, :1859-1936), and the pointer handlers
//!   on `SliderContainer` (or the Slider). A part of the wrong type is treated as missing.
//! - `OnValueChanged`/`OnMinimumChanged`/`OnMaximumChanged` (:1085-1127), the thumb drag
//!   (:1130-1257), `UpdateTrackLayout` (:1314-1572), `GetThumbLength` (:1633-1663),
//!   `InvalidateTickBarsArrange` (:1667-1711), `Step` (:1716-1783), `GetClosestStep`
//!   (:1787-1819), `UpdateThumbToolTipVisibility` (:1822-1845), `MoveThumbToPoint`
//!   (:1942-2035), `OnIsThumbToolTipEnabledChanged`/`OnThumbToolTipValueConverterChanged`
//!   (:2123-2172), `SetIsPressed` (:2176-2190), `OnTickPlacementChanged` (:2249-2303),
//!   `UpdateHeaderPresenterVisibility` (:2306-2321), `OnIsFocusEngagedChanged` (:2323-2333),
//!   `LayoutRoundedDimension`/`RoundingStep` (:2335-2354).
//! - `OnCreateAutomationPeer` (:690-724) returns a `SliderAutomationPeer`
//!   (`slider_automation_peer.rs`); the `SeekSliderAutomationPeer` branch is
//!   MediaTransportControls-only and is not ported (no `SetIsSeekSlider` caller).
//!
//! Deviations (`tracking/deviations/08-03-slider-thumb-tooltip.md`): `UpdateTrackLayout` does not
//! hand the open thumb ToolTip its predicted dock rect (`PerformPlacement(&rcDockTo)`,
//! :1446-1477); an open thumb ToolTip is re-placed on the thumb's arranged bounds instead. The
//! `GestureFollowing == RightTapped` early return of `OnPointerReleased` (:590-596) and
//! `OnRightTappedUnhandled` (:625-641) both end in `PerformPointerUpAction`; the port has no
//! gesture-following flag on pointer args, so every release performs it. The focus-visual
//! stroke rounding of `FocusVisualWhite*`/`FocusVisualBlack*` (:1053-1078) is not ported: the
//! pinned Fluent template has no such parts.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_CONTROL_FOCUSDISENGAGED, EVENT_CONTROL_FOCUSENGAGED, EVENT_THUMB_DRAGCOMPLETED, EVENT_THUMB_DRAGDELTA,
    EVENT_THUMB_DRAGSTARTED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_LOSTFOCUS,
    EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    EVENT_UIELEMENT_PREVIEWKEYDOWN, EVENT_UIELEMENT_PREVIEWKEYUP, PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_ISENABLED,
    PROP_CONTROL_ISFOCUSENGAGED, PROP_CONTROL_ISFOCUSENGAGEMENTENABLED, PROP_CONTROL_PADDING,
    PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN, PROP_GRID_ROW,
    PROP_ROWDEFINITION_HEIGHT, PROP_SLIDER_HEADER, PROP_SLIDER_HEADERTEMPLATE, PROP_SLIDER_INTERMEDIATEVALUE,
    PROP_SLIDER_ISDIRECTIONREVERSED, PROP_SLIDER_ISTHUMBTOOLTIPENABLED, PROP_SLIDER_ORIENTATION,
    PROP_SLIDER_SNAPSTO, PROP_SLIDER_STEPFREQUENCY, PROP_SLIDER_THUMBTOOLTIPVALUECONVERTER,
    PROP_SLIDER_TICKFREQUENCY, PROP_SLIDER_TICKPLACEMENT, PROP_RANGEBASE_LARGECHANGE, PROP_RANGEBASE_MAXIMUM,
    PROP_RANGEBASE_SMALLCHANGE, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FONTWEIGHT, PROP_TEXTBLOCK_TEXT,
    PROP_UIELEMENT_USELAYOUTROUNDING, PROP_UIELEMENT_VISIBILITY, TYPE_FRAMEWORKELEMENT, TYPE_GRID, TYPE_RECTANGLE,
    TYPE_SLIDER, TYPE_THUMB, TYPE_TICKBAR,
};
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::events::HandlerToken;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, StructValue, Value};
use uno_types::{FontWeight, GridLength, GridUnitType, Matrix, Point, Thickness};

use crate::control::{CONTROL_VTABLE, Control, control_drain_class_data};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::focus_events::FocusState;
use crate::framework_element::FrameworkElement;
use crate::grid_definitions::{ColumnDefinitionCollection, RowDefinitionCollection};
use crate::grid::Grid;
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs, invert_matrix};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::scrolling::range_base::{RangeBase, RangeBaseOverrides, with_subclass_data};
use crate::scrolling::thumb::{DragDeltaEventArgs, Thumb};
use crate::text_block::TextBlock;
use crate::tool_tip::{self, InputMode, PLACEMENT_LEFT, PLACEMENT_TOP, ToolTip};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

static SLIDER_OVERRIDES: RangeBaseOverrides = RangeBaseOverrides {
    on_minimum_changed: Some(on_minimum_changed),
    on_maximum_changed: Some(on_maximum_changed),
    on_value_changed: Some(on_value_changed),
};

static SLIDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SLIDER),
    base: Some(RangeBase::class_vtable()),
    create: Some(create_slider),
    on_property_changed: Some(slider_property_changed),
    default_value: Some(slider_default_value),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(slider_on_apply_template),
    on_create_automation_peer: Some(super::slider_automation_peer::on_create_automation_peer),
    overrides: Some(&SLIDER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `SLIDER_DEFAULT_MAXIMUM`/`SMALL_CHANGE`/`LARGE_CHANGE` (Slider_Partial.h:13-15).
const SLIDER_DEFAULT_MAXIMUM: f64 = 100.0;
const SLIDER_DEFAULT_SMALL_CHANGE: f64 = 1.0;
const SLIDER_DEFAULT_LARGE_CHANGE: f64 = 10.0;
/// `SLIDER_TOOLTIP_DEFAULT_FONT_SIZE`/`SLIDER_TOOLTIP_PADDING_*` (Slider_Partial.h:16-20).
const SLIDER_TOOLTIP_DEFAULT_FONT_SIZE: f64 = 15.0;
const SLIDER_TOOLTIP_PADDING: Thickness = Thickness { left: 8.0, top: 3.0, right: 8.0, bottom: 5.0 };

/// `Orientation.Horizontal` (`Vertical` is 0).
const HORIZONTAL: i64 = 1;
/// `SliderSnapsTo.Ticks` (`StepValues` is 0).
const SNAPS_TO_TICKS: i64 = 1;
/// `TickPlacement`: None 0, TopLeft 1, BottomRight 2, Outside 3, Inline 4.
const TICK_PLACEMENT_TOP_LEFT: i64 = 1;
const TICK_PLACEMENT_BOTTOM_RIGHT: i64 = 2;
const TICK_PLACEMENT_OUTSIDE: i64 = 3;
const TICK_PLACEMENT_INLINE: i64 = 4;
/// `FlowDirection.RightToLeft`.
const RIGHT_TO_LEFT: i64 = 1;
/// `Visibility.Visible` / `Collapsed`.
const VISIBLE: i64 = 0;
const COLLAPSED: i64 = 1;
/// `FontWeights.Normal`.
const FONT_WEIGHT_NORMAL: u16 = 400;

/// `Windows.System.VirtualKey` values `KeyPress::Slider::KeyDown` reacts to.
mod vk {
    pub const END: u32 = 35;
    pub const HOME: u32 = 36;
    pub const LEFT: u32 = 37;
    pub const UP: u32 = 38;
    pub const RIGHT: u32 = 39;
    pub const DOWN: u32 = 40;
    pub const GAMEPAD_A: u32 = 195;
    pub const GAMEPAD_B: u32 = 196;
    pub const GAMEPAD_RIGHT_SHOULDER: u32 = 199;
    pub const GAMEPAD_LEFT_SHOULDER: u32 = 200;
    pub const GAMEPAD_DPAD_UP: u32 = 203;
    pub const GAMEPAD_DPAD_DOWN: u32 = 204;
    pub const GAMEPAD_DPAD_LEFT: u32 = 205;
    pub const GAMEPAD_DPAD_RIGHT: u32 = 206;
    pub const GAMEPAD_LEFT_THUMBSTICK_UP: u32 = 211;
    pub const GAMEPAD_LEFT_THUMBSTICK_DOWN: u32 = 212;
    pub const GAMEPAD_LEFT_THUMBSTICK_RIGHT: u32 = 213;
    pub const GAMEPAD_LEFT_THUMBSTICK_LEFT: u32 = 214;
}

type PartRef = Option<Weak<DependencyObject>>;

/// The template parts (`m_tpElement*`, `m_tpSliderContainer`, `m_tpHeaderPresenter`), held
/// weakly: they live in the Slider's template.
#[derive(Default)]
struct Parts {
    horizontal_template: PartRef,
    top_tick_bar: PartRef,
    horizontal_inline_tick_bar: PartRef,
    bottom_tick_bar: PartRef,
    left_tick_bar: PartRef,
    vertical_inline_tick_bar: PartRef,
    right_tick_bar: PartRef,
    horizontal_decrease_rect: PartRef,
    horizontal_thumb: PartRef,
    vertical_template: PartRef,
    vertical_decrease_rect: PartRef,
    vertical_thumb: PartRef,
    slider_container: PartRef,
}

/// Per-Slider state (`Slider` members, Slider_Partial.h).
#[derive(Default)]
struct SliderData {
    /// `m_IsPointerOver`.
    is_pointer_over: bool,
    /// `m_bProcessingInputEvent`.
    processing_input_event: bool,
    /// `m_isPressed`.
    is_pressed: bool,
    /// `m_DragValue`.
    drag_value: f64,
    /// `m_bUsingDefaultToolTipForHorizontalThumb` / `...VerticalThumb`.
    using_default_tool_tip_horizontal: bool,
    using_default_tool_tip_vertical: bool,
    /// `m_capturedPointerId` (0: none).
    captured_pointer_id: i32,
    /// `m_preEngagementValue`.
    pre_engagement_value: f64,
    /// `m_disengagedWithA`.
    disengaged_with_a: bool,
    parts: Parts,
    /// Every handler attached to a part (the `m_Element*Token`s and `m_epSliderContainer*`),
    /// removed on re-template.
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
}

fn with_data<R>(slider: &DependencyObject, f: impl FnOnce(&mut SliderData) -> R) -> Option<R> {
    with_subclass_data::<SliderData, R>(slider, f)
}

fn part(slider: &DependencyObject, pick: fn(&Parts) -> &PartRef) -> Option<Strong<DependencyObject>> {
    with_data(slider, |data| pick(&data.parts).as_ref().and_then(Weak::upgrade)).flatten()
}

fn upgrade(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(object).upgrade()
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn get_enum(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn get_bool(object: &DependencyObject, property: u32) -> bool {
    matches!(object.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn is_horizontal(slider: &DependencyObject) -> bool {
    get_enum(slider, PROP_SLIDER_ORIENTATION) == HORIZONTAL
}

fn set_visibility(element: &DependencyObject, visible: bool) {
    let _ = element.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(if visible { VISIBLE } else { COLLAPSED }));
}

fn create_slider(type_index: TypeIndex) -> Strong<DependencyObject> {
    let data = SliderData { pre_engagement_value: 0.0, ..SliderData::default() };
    let slider = RangeBase::create_with_subclass_data(type_index, &SLIDER_VTABLE, Some(Box::new(data)));
    // `PrepareState` (:59-70) and the `OnGotFocus`/`OnLostFocus`/`OnKeyDown`/`OnPreviewKey*`/
    // `OnPointerEntered`/`OnPointerExited` overrides: the Slider's first instance handlers (the
    // `thumb.rs` pattern); each checks `Handled` itself as the virtuals do.
    for (event, handler) in [
        (EVENT_CONTROL_FOCUSENGAGED, on_focus_engaged as RoutedEventHandlerFn),
        (EVENT_CONTROL_FOCUSDISENGAGED, on_focus_disengaged as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_PREVIEWKEYDOWN, on_preview_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_PREVIEWKEYUP, on_preview_key_up as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
    ] {
        add_handler_record(&slider, EventIndex(event), handler, std::ptr::null_mut(), None, true);
    }
    slider
}

/// `GetDefaultValue2` (:72-96).
fn slider_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_RANGEBASE_MAXIMUM => Some(Value::F64(SLIDER_DEFAULT_MAXIMUM)),
        PROP_RANGEBASE_LARGECHANGE => Some(Value::F64(SLIDER_DEFAULT_LARGE_CHANGE)),
        PROP_RANGEBASE_SMALLCHANGE => Some(Value::F64(SLIDER_DEFAULT_SMALL_CHANGE)),
        _ => None,
    }
}

/// `OnPropertyChanged2` (:101-155), `OnIsEnabledChanged` (:183-201) and `OnVisibilityChanged`
/// (:204-221).
fn slider_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = RangeBase::class_vtable().find_property_changed() {
        base(object, change);
    }
    let Some(slider) = upgrade(object) else { return };
    match change.property.0 {
        PROP_SLIDER_ORIENTATION => {
            on_orientation_changed(&slider);
            change_visual_state(&slider, true);
        }
        PROP_SLIDER_ISDIRECTIONREVERSED | PROP_SLIDER_INTERMEDIATEVALUE => update_track_layout(&slider),
        PROP_SLIDER_TICKPLACEMENT => on_tick_placement_changed(&slider),
        PROP_SLIDER_ISTHUMBTOOLTIPENABLED => on_is_thumb_tool_tip_enabled_changed(&slider),
        PROP_SLIDER_THUMBTOOLTIPVALUECONVERTER => on_thumb_tool_tip_value_converter_changed(&slider),
        PROP_SLIDER_TICKFREQUENCY => invalidate_tick_bars_arrange(&slider),
        PROP_SLIDER_HEADER | PROP_SLIDER_HEADERTEMPLATE => update_header_presenter_visibility(&slider),
        PROP_CONTROL_ISFOCUSENGAGED => on_is_focus_engaged_changed(&slider),
        PROP_UIELEMENT_VISIBILITY | PROP_CONTROL_ISENABLED => {
            let hidden = get_enum(&slider, PROP_UIELEMENT_VISIBILITY) != VISIBLE;
            if hidden || !crate::focus_properties::is_enabled(&slider) {
                with_data(&slider, |data| {
                    data.is_pointer_over = false;
                    data.is_pressed = false;
                });
            }
            change_visual_state(&slider, true);
        }
        _ => {}
    }
}

/// `GetTemplateChild` + `SetPtrValueWithQIOrNull`: the named part when it has the expected type.
fn template_part(slider: &DependencyObject, name: &str, expected: u32) -> PartRef {
    let found = Control::get_template_child(slider, name)?;
    if is_assignable_from(TypeIndex(expected), found.type_index()) {
        Some(found.downgrade())
    } else {
        record(DiagnosticKind::TemplatePartMissing, slider, None, name, "the Slider template part has the wrong type");
        None
    }
}

/// `OnApplyTemplate` (:833-1082).
fn slider_on_apply_template(slider: &Strong<DependencyObject>) {
    // Cleanup any existing template parts.
    let old = with_data(slider, |data| {
        data.parts = Parts::default();
        data.using_default_tool_tip_horizontal = false;
        data.using_default_tool_tip_vertical = false;
        std::mem::take(&mut data.part_handlers)
    })
    .unwrap_or_default();
    for (element, token) in old {
        if let Some(element) = element.upgrade() {
            remove_handler_record(&element, token);
        }
    }

    let fe = TYPE_FRAMEWORKELEMENT;
    let parts = Parts {
        horizontal_template: template_part(slider, "HorizontalTemplate", fe),
        top_tick_bar: template_part(slider, "TopTickBar", TYPE_TICKBAR),
        horizontal_inline_tick_bar: template_part(slider, "HorizontalInlineTickBar", TYPE_TICKBAR),
        bottom_tick_bar: template_part(slider, "BottomTickBar", TYPE_TICKBAR),
        left_tick_bar: template_part(slider, "LeftTickBar", TYPE_TICKBAR),
        vertical_inline_tick_bar: template_part(slider, "VerticalInlineTickBar", TYPE_TICKBAR),
        right_tick_bar: template_part(slider, "RightTickBar", TYPE_TICKBAR),
        horizontal_decrease_rect: template_part(slider, "HorizontalDecreaseRect", TYPE_RECTANGLE),
        horizontal_thumb: template_part(slider, "HorizontalThumb", TYPE_THUMB),
        vertical_template: template_part(slider, "VerticalTemplate", fe),
        vertical_decrease_rect: template_part(slider, "VerticalDecreaseRect", TYPE_RECTANGLE),
        vertical_thumb: template_part(slider, "VerticalThumb", TYPE_THUMB),
        slider_container: template_part(slider, "SliderContainer", fe),
    };

    let mut handlers = Vec::new();
    let mut attach = |element: &Strong<DependencyObject>, event: EventIndex, handler: RoutedEventHandlerFn| {
        let token = add_handler_record(element, event, handler, std::ptr::null_mut(), None, false);
        handlers.push((element.downgrade(), token));
    };
    let thumbs = [(parts.horizontal_thumb.clone(), true), (parts.vertical_thumb.clone(), false)];
    let thumb_tool_tip_enabled = get_bool(slider, PROP_SLIDER_ISTHUMBTOOLTIPENABLED);
    let mut default_tool_tips = Vec::new();
    for (thumb, horizontal) in &thumbs {
        let Some(thumb) = thumb.as_ref().and_then(Weak::upgrade) else { continue };
        attach(&thumb, EventIndex(EVENT_THUMB_DRAGSTARTED), on_thumb_drag_started);
        attach(&thumb, EventIndex(EVENT_THUMB_DRAGDELTA), on_thumb_drag_delta);
        attach(&thumb, EventIndex(EVENT_THUMB_DRAGCOMPLETED), on_thumb_drag_completed);
        attach(&thumb, FrameworkElement::SIZE_CHANGED, on_thumb_size_changed);
        // If no disambiguation UI ToolTip exists for the Thumb, the Slider creates one.
        match crate::tool_tip_service::get_actual_tool_tip(&thumb) {
            Some(existing) => {
                let _ = existing.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(thumb_tool_tip_enabled));
                tool_tip::set_is_slider_thumb_tool_tip(&existing, true);
            }
            None => default_tool_tips.push(*horizontal),
        }
    }
    // Attach to pointer events on the container, or the Slider itself.
    let container = parts.slider_container.as_ref().and_then(Weak::upgrade).unwrap_or_else(|| slider.clone());
    for (event, handler) in [
        (EventIndex(EVENT_UIELEMENT_POINTERPRESSED), on_container_pointer_pressed as RoutedEventHandlerFn),
        (EventIndex(EVENT_UIELEMENT_POINTERRELEASED), on_container_pointer_released as RoutedEventHandlerFn),
        (EventIndex(EVENT_UIELEMENT_POINTERMOVED), on_container_pointer_moved as RoutedEventHandlerFn),
        (EventIndex(EVENT_UIELEMENT_POINTERCAPTURELOST), on_container_pointer_capture_lost as RoutedEventHandlerFn),
        (FrameworkElement::SIZE_CHANGED, on_container_size_changed as RoutedEventHandlerFn),
    ] {
        attach(&container, event, handler);
    }
    with_data(slider, |data| {
        data.parts = parts;
        data.part_handlers = handlers;
    });
    for horizontal in default_tool_tips {
        set_default_thumb_tool_tip(slider, horizontal);
        with_data(slider, |data| {
            if horizontal {
                data.using_default_tool_tip_horizontal = true;
            } else {
                data.using_default_tool_tip_vertical = true;
            }
        });
    }

    // Updating states for parts whose properties were set before the template was loaded.
    on_orientation_changed(slider);
    on_tick_placement_changed(slider);
    change_visual_state(slider, false);
    update_header_presenter_visibility(slider);
}

/// `ChangeVisualState` (:749-830). The `HeaderStates` group is behind `Feature_HeaderPlacement`,
/// which the pinned Fluent template does not use.
fn change_visual_state(slider: &Strong<DependencyObject>, use_transitions: bool) {
    let Some((pressed, pointer_over)) = with_data(slider, |data| (data.is_pressed, data.is_pointer_over)) else { return };
    let enabled = crate::focus_properties::is_enabled(slider);
    let go = |state: &str| VisualStateManager::go_to_state(slider, state, use_transitions);
    go(if !enabled {
        "Disabled"
    } else if pressed {
        "Pressed"
    } else if pointer_over {
        "PointerOver"
    } else {
        "Normal"
    });
    go(if UIElement::focus_state(slider) == FocusState::Keyboard && enabled { "Focused" } else { "Unfocused" });
    go(if get_bool(slider, PROP_CONTROL_ISFOCUSENGAGED) {
        if is_horizontal(slider) { "FocusEngagedHorizontal" } else { "FocusEngagedVertical" }
    } else {
        "FocusDisengaged"
    });
}

fn on_value_changed(range: &Strong<DependencyObject>, old: f64, new: f64) {
    RangeBase::on_value_changed_base(range, old, new);
    // `OnValueChanged` (:1085-1099): input moves IntermediateValue itself.
    if !with_data(range, |data| data.processing_input_event).unwrap_or(false) {
        let _ = Slider::set_intermediate_value(range, new);
    }
}

fn on_minimum_changed(range: &Strong<DependencyObject>, _old: f64, _new: f64) {
    update_track_layout(range);
}

fn on_maximum_changed(range: &Strong<DependencyObject>, _old: f64, _new: f64) {
    update_track_layout(range);
}

/// The Slider a template part belongs to (its templated parent).
fn owner_of(part: &DependencyObject) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::templated_parent(part).filter(|owner| is_assignable_from(TypeIndex(TYPE_SLIDER), owner.type_index()))
}

/// A container handler's Slider: the sender itself, or the sender's templated parent.
fn slider_of(sender: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if is_assignable_from(TypeIndex(TYPE_SLIDER), sender.type_index()) { upgrade(sender) } else { owner_of(sender) }
}

/// Sets `m_bProcessingInputEvent` for the guard's lifetime, restored on unwind.
struct ProcessingInput(Strong<DependencyObject>);

impl ProcessingInput {
    fn enter(slider: &Strong<DependencyObject>) -> Self {
        with_data(slider, |data| data.processing_input_event = true);
        ProcessingInput(slider.clone())
    }
}

impl Drop for ProcessingInput {
    fn drop(&mut self) {
        with_data(&self.0, |data| data.processing_input_event = false);
    }
}

/// `OnFocusEngaged` (:158-165).
extern "C" fn on_focus_engaged(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let value = RangeBase::value(sender);
    with_data(sender, |data| data.pre_engagement_value = value);
}

/// `OnFocusDisengaged` (:168-180): reverts the value.
extern "C" fn on_focus_disengaged(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(value) = with_data(sender, |data| data.pre_engagement_value) else { return };
    if value >= 0.0 {
        let _ = RangeBase::set_value(sender, value);
        with_data(sender, |data| data.pre_engagement_value = -1.0);
    }
}

/// `OnGotFocus` (:224-254). The port tracks no gamepad/remote input device, so a keyboard focus
/// shows the thumb ToolTip whenever it is enabled and engagement does not hold it back.
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(slider) = upgrade(sender) else { return };
    change_visual_state(&slider, true);
    if UIElement::focus_state(&slider) == FocusState::Keyboard && get_bool(&slider, PROP_SLIDER_ISTHUMBTOOLTIPENABLED) {
        update_thumb_tool_tip_visibility(&slider, true, InputMode::Keyboard);
    }
}

/// `OnLostFocus` (:257-268).
extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(slider) = upgrade(sender) else { return };
    change_visual_state(&slider, true);
    update_thumb_tool_tip_visibility(&slider, false, InputMode::None);
}

fn original_key(args: &RoutedEventArgs) -> Option<u32> {
    args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::original_key)
}

/// `OnKeyDown` (:271-315).
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(slider) = upgrade(sender) else { return };
    if !crate::focus_properties::is_enabled(&slider) {
        return;
    }
    let Some(key) = original_key(args) else { return };
    if key_press_slider_key_down(&slider, key) {
        if UIElement::focus_state(&slider) != FocusState::Keyboard {
            UIElement::focus(&slider, FocusState::Keyboard);
            change_visual_state(&slider, true);
            update_thumb_tool_tip_visibility(&slider, true, InputMode::Keyboard);
        }
        args.set_handled(true);
    }
}

/// `KeyPress::Slider::KeyDown` (SliderKeyProcess.h:11-74): whether `key` was handled.
fn key_press_slider_key_down(slider: &Strong<DependencyObject>, key: u32) -> bool {
    let horizontal = is_horizontal(slider);
    let reverse = get_bool(slider, PROP_SLIDER_ISDIRECTIONREVERSED);
    let invert = (get_enum(slider, PROP_FRAMEWORKELEMENT_FLOWDIRECTION) == RIGHT_TO_LEFT) ^ reverse;
    if key == vk::LEFT || (horizontal && matches!(key, vk::GAMEPAD_DPAD_LEFT | vk::GAMEPAD_LEFT_THUMBSTICK_LEFT)) {
        step(slider, true, invert);
    } else if key == vk::RIGHT || (horizontal && matches!(key, vk::GAMEPAD_DPAD_RIGHT | vk::GAMEPAD_LEFT_THUMBSTICK_RIGHT)) {
        step(slider, true, !invert);
    } else if key == vk::UP || (!horizontal && matches!(key, vk::GAMEPAD_DPAD_UP | vk::GAMEPAD_LEFT_THUMBSTICK_UP)) {
        step(slider, true, !reverse);
    } else if key == vk::DOWN || (!horizontal && matches!(key, vk::GAMEPAD_DPAD_DOWN | vk::GAMEPAD_LEFT_THUMBSTICK_DOWN)) {
        step(slider, true, reverse);
    } else if key == vk::HOME || key == vk::GAMEPAD_LEFT_SHOULDER {
        let _ = RangeBase::set_value(slider, RangeBase::minimum(slider));
    } else if key == vk::END || key == vk::GAMEPAD_RIGHT_SHOULDER {
        let _ = RangeBase::set_value(slider, RangeBase::maximum(slider));
    } else {
        return false;
    }
    true
}

/// `RemoveFocusEngagement`: clears `IsFocusEngaged`.
fn remove_focus_engagement(slider: &DependencyObject) {
    let _ = slider.set_value(PropertyIndex(PROP_CONTROL_ISFOCUSENGAGED), Value::Bool(false));
}

/// `OnPreviewKeyDownImpl` (:318-355): gamepad A commits and B reverts an engaged value.
extern "C" fn on_preview_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(key) = original_key(args) else { return };
    let engaged = get_bool(sender, PROP_CONTROL_ISFOCUSENGAGEMENTENABLED) && get_bool(sender, PROP_CONTROL_ISFOCUSENGAGED);
    if !engaged || args.handled() {
        return;
    }
    if key == vk::GAMEPAD_A {
        with_data(sender, |data| data.pre_engagement_value = -1.0);
        remove_focus_engagement(sender);
        args.set_handled(true);
        with_data(sender, |data| data.disengaged_with_a = true);
    } else if key == vk::GAMEPAD_B {
        let value = with_data(sender, |data| data.pre_engagement_value).unwrap_or(-1.0);
        let _ = RangeBase::set_value(sender, value);
        with_data(sender, |data| data.pre_engagement_value = -1.0);
        remove_focus_engagement(sender);
        args.set_handled(true);
    }
}

/// `OnPreviewKeyUpImpl` (:358-381): blocks the re-engagement after an A disengage.
extern "C" fn on_preview_key_up(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(key) = original_key(args) else { return };
    if get_bool(sender, PROP_CONTROL_ISFOCUSENGAGEMENTENABLED)
        && key == vk::GAMEPAD_A
        && with_data(sender, |data| std::mem::replace(&mut data.disengaged_with_a, false)).unwrap_or(false)
    {
        args.set_handled(true);
    }
}

fn device_type(args: &RoutedEventArgs) -> Option<PointerDeviceType> {
    args.payload::<PointerRoutedEventArgs>().map(|pointer| pointer.current_point().device_type)
}

fn current_thumb_is_dragging(slider: &DependencyObject) -> Option<bool> {
    Slider::thumb(slider).map(|thumb| Thumb::is_dragging(&thumb))
}

/// `OnPointerEntered`/`OnPointerExited` (:384-476).
fn pointer_entered_or_exited(sender: &DependencyObject, args: &RoutedEventArgs, entered: bool) {
    let Some(slider) = upgrade(sender) else { return };
    let Some(device) = device_type(args) else { return };
    let touch = device == PointerDeviceType::Touch;
    // No PointerOver state for touch input.
    with_data(&slider, |data| data.is_pointer_over = entered && !touch);
    let dragging = current_thumb_is_dragging(&slider);
    if dragging == Some(false) {
        change_visual_state(&slider, true);
    }
    // The thumb ToolTip stays visible while the Slider or its Thumb is pressed.
    let pressed = with_data(&slider, |data| data.is_pressed).unwrap_or(false);
    if !pressed && dragging != Some(true) && UIElement::focus_state(&slider) != FocusState::Keyboard && touch {
        update_thumb_tool_tip_visibility(&slider, entered, InputMode::Touch);
    }
}

extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    pointer_entered_or_exited(sender, args, true);
}

extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    pointer_entered_or_exited(sender, args, false);
}

/// `OnPointerPressed` (:479-543).
extern "C" fn on_container_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(slider) = slider_of(sender) else { return };
    let Some(sender) = upgrade(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else { return };
    let point = pointer_args.current_point();
    let pointer = pointer_args.pointer();
    if !point.properties.is_left_button_pressed {
        return;
    }
    args.set_handled(true);
    let mode = if point.device_type == PointerDeviceType::Touch { InputMode::Touch } else { InputMode::Mouse };
    update_thumb_tool_tip_visibility(&slider, true, mode);
    UIElement::focus(&slider, FocusState::Pointer);
    if with_data(&slider, |data| data.captured_pointer_id).unwrap_or(0) == 0 && UIElement::capture_pointer(&sender, &pointer) {
        with_data(&slider, |data| data.captured_pointer_id = pointer.pointer_id);
    }
    move_thumb_to_point(&slider, point.position);
    set_is_pressed(&slider, true);
}

/// `OnPointerMoved` (:546-578).
extern "C" fn on_container_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(slider) = slider_of(sender) else { return };
    let Some(dragging) = current_thumb_is_dragging(&slider) else { return };
    let pressed = with_data(&slider, |data| data.is_pressed).unwrap_or(false);
    if pressed && !dragging {
        let Some(position) = args.payload::<PointerRoutedEventArgs>().map(|p| p.current_point().position) else { return };
        args.set_handled(true);
        move_thumb_to_point(&slider, position);
    }
}

/// `OnPointerReleased` (:581-623).
extern "C" fn on_container_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(slider) = slider_of(sender) else { return };
    let Some(sender) = upgrade(sender) else { return };
    set_is_pressed(&slider, false);
    args.set_handled(true);
    perform_pointer_up_action(&slider);
    let captured = with_data(&slider, |data| data.captured_pointer_id).unwrap_or(0);
    if captured != 0
        && let Some(pointer) = args.payload::<PointerRoutedEventArgs>().map(PointerRoutedEventArgs::pointer)
        && pointer.pointer_id == captured
    {
        UIElement::release_pointer_capture(&sender, &pointer);
        with_data(&slider, |data| data.captured_pointer_id = 0);
    }
}

/// `PerformPointerUpAction` (:645-659).
fn perform_pointer_up_action(slider: &Strong<DependencyObject>) {
    let _ = Slider::set_intermediate_value(slider, RangeBase::value(slider));
    update_thumb_tool_tip_visibility(slider, false, InputMode::None);
}

/// `OnPointerCaptureLost` (:663-687).
extern "C" fn on_container_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(slider) = slider_of(sender) else { return };
    let changed = with_data(&slider, |data| {
        let changed = data.is_pressed || data.is_pointer_over;
        data.is_pressed = false;
        // The pointer may have left without a PointerExited: leave PointerOver here.
        data.is_pointer_over = false;
        changed
    })
    .unwrap_or(false);
    update_thumb_tool_tip_visibility(&slider, false, InputMode::None);
    if changed {
        change_visual_state(&slider, true);
    }
    with_data(&slider, |data| data.captured_pointer_id = 0);
}

extern "C" fn on_container_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // `OnSizeChanged` (:1275-1280).
    if let Some(slider) = slider_of(sender) {
        update_track_layout(&slider);
    }
}

/// `OnThumbDragStarted` (:1130-1143).
extern "C" fn on_thumb_drag_started(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(slider) = owner_of(sender) else { return };
    UIElement::focus(&slider, FocusState::Pointer);
    change_visual_state(&slider, true);
    let value = RangeBase::value(&slider);
    with_data(&slider, |data| data.drag_value = value);
}

/// `OnThumbDragDelta` (:1147-1237).
extern "C" fn on_thumb_drag_delta(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(slider) = owner_of(sender) else { return };
    let Some(delta) = args.payload::<DragDeltaEventArgs>().copied() else { return };
    let _input = ProcessingInput::enter(&slider);
    let Some(root_grid) = root_grid(&slider) else { return };
    let (maximum, minimum) = (RangeBase::maximum(&slider), RangeBase::minimum(&slider));
    let zoom = 1.0;
    let mut offset = 0.0;
    if is_horizontal(&slider) {
        if let Some(thumb) = part(&slider, |p| &p.horizontal_thumb) {
            let actual = get_f64(&root_grid, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
            let thumb_size = get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
            offset = (zoom * delta.horizontal_change) * (maximum - minimum) / 1.0_f64.max(actual - thumb_size);
        }
    } else if let Some(thumb) = part(&slider, |p| &p.vertical_thumb) {
        let actual = get_f64(&root_grid, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT);
        let thumb_size = get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT);
        offset = (zoom * -delta.vertical_change) * (maximum - minimum) / 1.0_f64.max(actual - thumb_size);
    }
    if !offset.is_finite() {
        return;
    }
    let reversed = get_bool(&slider, PROP_SLIDER_ISDIRECTIONREVERSED);
    let Some(drag_value) = with_data(&slider, |data| {
        data.drag_value += if reversed { -offset } else { offset };
        data.drag_value
    }) else {
        return;
    };
    let new_value = maximum.min(minimum.max(drag_value));
    let _ = Slider::set_intermediate_value(&slider, new_value);
    // Set Value to the closest multiple of StepFrequency (or TickFrequency).
    let closest = get_closest_step(&slider, snap_frequency(&slider), new_value);
    if !are_close(RangeBase::value(&slider), closest) {
        let _ = RangeBase::set_value(&slider, closest);
    }
}

/// `OnThumbDragCompleted` (:1241-1257).
extern "C" fn on_thumb_drag_completed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(slider) = owner_of(sender) {
        let _ = Slider::set_intermediate_value(&slider, RangeBase::value(&slider));
    }
}

/// `OnThumbSizeChanged` (:1260-1272).
extern "C" fn on_thumb_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(slider) = owner_of(sender) {
        update_track_layout(&slider);
    }
}

/// `OnOrientationChanged` (:1284-1311).
fn on_orientation_changed(slider: &Strong<DependencyObject>) {
    let horizontal = is_horizontal(slider);
    if let Some(template) = part(slider, |p| &p.horizontal_template) {
        set_visibility(&template, horizontal);
    }
    if let Some(template) = part(slider, |p| &p.vertical_template) {
        set_visibility(&template, !horizontal);
    }
    update_track_layout(slider);
}

/// `LayoutRoundedDimension` (:2335-2347).
fn layout_rounded_dimension(slider: &DependencyObject, dimension: f64) -> f64 {
    if matches!(slider.get_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING)), Value::Bool(false)) {
        dimension
    } else {
        f64::from(UIElement::layout_round(slider, dimension as f32))
    }
}

/// `RoundingStep` (:2349-2354).
fn rounding_step(slider: &DependencyObject) -> f64 {
    f64::from(1.0 / crate::content_root::rasterization_scale_for(slider))
}

/// `UpdateTrackLayout()` (:1314-1341).
fn update_track_layout(slider: &Strong<DependencyObject>) {
    let sized = part(slider, |p| &p.slider_container).unwrap_or_else(|| slider.clone());
    let width = layout_rounded_dimension(slider, get_f64(&sized, PROP_FRAMEWORKELEMENT_ACTUALWIDTH));
    let height = layout_rounded_dimension(slider, get_f64(&sized, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT));
    update_track_layout_with(slider, width, height);
}

fn grid_length(unit: GridUnitType) -> Value {
    Value::Struct(StructValue::GridLength(GridLength { value: 1.0, unit }))
}

/// `UpdateTrackLayout(actualWidth, actualHeight)` (:1344-1572).
fn update_track_layout_with(slider: &Strong<DependencyObject>, actual_width: f64, actual_height: f64) {
    // Extract padding from the actual size (the win8 template without SliderContainer).
    let padding = if part(slider, |p| &p.slider_container).is_none() {
        match slider.get_value(PropertyIndex(PROP_CONTROL_PADDING)) {
            Value::Struct(StructValue::Thickness(padding)) => padding,
            _ => Thickness::default(),
        }
    } else {
        Thickness::default()
    };
    let actual_width = (actual_width - padding.left - padding.right).max(0.0);
    let actual_height = (actual_height - padding.top - padding.bottom).max(0.0);
    let (maximum, minimum) = (RangeBase::maximum(slider), RangeBase::minimum(slider));
    let current = get_f64(slider, PROP_SLIDER_INTERMEDIATEVALUE);
    let reversed = get_bool(slider, PROP_SLIDER_ISDIRECTIONREVERSED);
    let range = maximum - minimum;
    let multiplier = if range <= 0.0 { 0.0 } else { 1.0 - (maximum - current) / range };

    if let Some(root) = root_grid(slider) {
        let (star, auto) = (grid_length(GridUnitType::Star), grid_length(GridUnitType::Auto));
        if is_horizontal(slider) {
            let thumb_width = part(slider, |p| &p.horizontal_thumb)
                .map_or(0.0, |thumb| get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALWIDTH));
            let columns = Grid::column_definitions(&root);
            let count = ColumnDefinitionCollection::size(&columns);
            if count == 3 || count == 4 {
                if let (Some(first), Some(last)) =
                    (ColumnDefinitionCollection::get(&columns, 0), ColumnDefinitionCollection::get(&columns, count - 1))
                {
                    let _ = first.set_value(PropertyIndex(PROP_COLUMNDEFINITION_WIDTH), if reversed { star.clone() } else { auto.clone() });
                    let _ = last.set_value(PropertyIndex(PROP_COLUMNDEFINITION_WIDTH), if reversed { auto } else { star });
                }
                if let Some(rect) = part(slider, |p| &p.horizontal_decrease_rect) {
                    let _ = rect.set_value(PropertyIndex(PROP_GRID_COLUMN), Value::I32(if reversed { count as i32 - 1 } else { 0 }));
                    let new_length = layout_rounded_dimension(slider, 0.0_f64.max(multiplier * (actual_width - thumb_width)));
                    set_decrease_length(slider, &rect, PROP_FRAMEWORKELEMENT_WIDTH, new_length);
                }
            }
        } else {
            let thumb_height = part(slider, |p| &p.vertical_thumb)
                .map_or(0.0, |thumb| get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT));
            let rows = Grid::row_definitions(&root);
            if RowDefinitionCollection::size(&rows) == 3 {
                if let (Some(first), Some(last)) = (RowDefinitionCollection::get(&rows, 0), RowDefinitionCollection::get(&rows, 2)) {
                    let _ = first.set_value(PropertyIndex(PROP_ROWDEFINITION_HEIGHT), if reversed { auto.clone() } else { star.clone() });
                    let _ = last.set_value(PropertyIndex(PROP_ROWDEFINITION_HEIGHT), if reversed { star } else { auto });
                }
                if let Some(rect) = part(slider, |p| &p.vertical_decrease_rect) {
                    let _ = rect.set_value(PropertyIndex(PROP_GRID_ROW), Value::I32(if reversed { 0 } else { 2 }));
                    let new_length = layout_rounded_dimension(slider, 0.0_f64.max(multiplier * (actual_height - thumb_height)));
                    set_decrease_length(slider, &rect, PROP_FRAMEWORKELEMENT_HEIGHT, new_length);
                }
            }
        }
        // An open thumb ToolTip follows the thumb (see the module deviation note).
        if get_bool(slider, PROP_SLIDER_ISTHUMBTOOLTIPENABLED)
            && let Some(tooltip) = current_thumb_tool_tip(slider)
            && tool_tip::is_open(&tooltip)
        {
            tool_tip::perform_placement_internal(&tooltip);
        }
    }
    invalidate_tick_bars_arrange(slider);
}

/// The decrease rect's length write (:1429-1441): skipped when it moved by less than a rounding
/// step.
fn set_decrease_length(slider: &DependencyObject, rect: &DependencyObject, property: u32, new_length: f64) {
    let old_length = get_f64(rect, property);
    if old_length.is_nan() || greater_than_or_close((old_length - new_length).abs(), rounding_step(slider)) {
        let _ = rect.set_value(PropertyIndex(property), Value::F64(new_length));
    }
}

/// `GetRootGrid` (:2194-2220): the template root of the current orientation, when it is a Grid.
fn root_grid(slider: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let root = if is_horizontal(slider) {
        part(slider, |p| &p.horizontal_template)
    } else {
        part(slider, |p| &p.vertical_template)
    }?;
    is_assignable_from(TypeIndex(TYPE_GRID), root.type_index()).then_some(root)
}

/// `GetThumbLength` (:1633-1663).
pub(crate) fn thumb_length(slider: &DependencyObject) -> f64 {
    if is_horizontal(slider) {
        part(slider, |p| &p.horizontal_thumb).map_or(0.0, |thumb| get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALWIDTH))
    } else {
        part(slider, |p| &p.vertical_thumb).map_or(0.0, |thumb| get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT))
    }
}

/// `InvalidateTickBarsArrange` (:1667-1711).
fn invalidate_tick_bars_arrange(slider: &DependencyObject) {
    let picks: [fn(&Parts) -> &PartRef; 3] = if is_horizontal(slider) {
        [|p| &p.top_tick_bar, |p| &p.horizontal_inline_tick_bar, |p| &p.bottom_tick_bar]
    } else {
        [|p| &p.left_tick_bar, |p| &p.vertical_inline_tick_bar, |p| &p.right_tick_bar]
    };
    for pick in picks {
        if let Some(tick_bar) = part(slider, pick) {
            UIElement::invalidate_arrange(&tick_bar);
        }
    }
}

/// The step `Value` snaps to: `TickFrequency` for `SnapsTo=Ticks`, else `StepFrequency`.
fn snap_frequency(slider: &DependencyObject) -> f64 {
    if get_enum(slider, PROP_SLIDER_SNAPSTO) == SNAPS_TO_TICKS {
        get_f64(slider, PROP_SLIDER_TICKFREQUENCY)
    } else {
        get_f64(slider, PROP_SLIDER_STEPFREQUENCY)
    }
}

/// `Step` (:1716-1783).
fn step(slider: &Strong<DependencyObject>, use_small_change: bool, forward: bool) {
    let step_delta = if get_enum(slider, PROP_SLIDER_SNAPSTO) == SNAPS_TO_TICKS {
        let tick_frequency = get_f64(slider, PROP_SLIDER_TICKFREQUENCY);
        if use_small_change {
            tick_frequency
        } else {
            // LargeChange rounded to the nearest multiple of TickFrequency.
            (RangeBase::large_change(slider) / tick_frequency + 0.5).floor() * tick_frequency
        }
    } else if use_small_change {
        RangeBase::small_change(slider)
    } else {
        RangeBase::large_change(slider)
    };
    let value = RangeBase::value(slider);
    let max = RangeBase::maximum(slider);
    // At the max end, step to the last stepDelta multiple instead of skipping it.
    let closest = if !forward && are_close(value, max) && !are_close((value / step_delta).fract(), 0.0) {
        (value / step_delta).floor() * step_delta
    } else {
        get_closest_step(slider, step_delta, if forward { value + step_delta } else { value - step_delta })
    };
    // A degenerate step (zero frequency: NaN) is rejected by RangeBase validation.
    let _ = RangeBase::set_value(slider, closest);
}

/// `GetClosestStep` (:1787-1819).
fn get_closest_step(slider: &DependencyObject, step_delta: f64, from_value: f64) -> f64 {
    let (min, max) = (RangeBase::minimum(slider), RangeBase::maximum(slider));
    let steps = from_value / step_delta;
    let next = max.min(steps.ceil() * step_delta);
    let prev = min.max(steps.floor() * step_delta);
    if less_than(next - from_value, from_value - prev) { next } else { prev }
}

/// `MoveThumbToPoint` (:1942-2035): `point` is in window coordinates.
fn move_thumb_to_point(slider: &Strong<DependencyObject>, point: Point) {
    let _input = ProcessingInput::enter(slider);
    let Some(root_grid) = root_grid(slider) else { return };
    let horizontal = is_horizontal(slider);
    let track_length =
        get_f64(&root_grid, if horizontal { PROP_FRAMEWORKELEMENT_ACTUALWIDTH } else { PROP_FRAMEWORKELEMENT_ACTUALHEIGHT });
    let thumb = thumb_length(slider);
    // The thumb's midpoint is thumbLength/2 in at either end of the track.
    let clickable = (track_length - thumb).max(1.0);
    let from_root = invert_matrix(&UIElement::transform_to_visual(&root_grid, None));
    let transformed = transform(&from_root, point);
    let click_delta = if horizontal { transformed.x } else { track_length - transformed.y };
    let mut percentage = ((click_delta - thumb / 2.0) / clickable).clamp(0.0, 1.0);
    if get_bool(slider, PROP_SLIDER_ISDIRECTIONREVERSED) {
        percentage = 1.0 - percentage;
    }
    let (max, min) = (RangeBase::maximum(slider), RangeBase::minimum(slider));
    let intermediate = min + percentage * (max - min);
    let _ = Slider::set_intermediate_value(slider, intermediate);
    let closest = get_closest_step(slider, snap_frequency(slider), intermediate);
    if !are_close(RangeBase::value(slider), closest) {
        let _ = RangeBase::set_value(slider, closest);
    }
}

fn transform(matrix: &Matrix, point: Point) -> Point {
    Point {
        x: point.x * matrix.m11 + point.y * matrix.m21 + matrix.offset_x,
        y: point.x * matrix.m12 + point.y * matrix.m22 + matrix.offset_y,
    }
}

/// `DefaultDisambiguationUIConverter::Convert` (:1859-1936): the value with as many decimals as
/// `StepFrequency` has (at most 4), rounded.
struct DefaultDisambiguationUiConverter {
    /// The `ValueWeakReference` ConverterParameter, held by the converter itself.
    slider: Weak<DependencyObject>,
}

/// The `Convert` formatting, also used by tests.
pub fn format_disambiguation_value(value: f64, step_frequency: Option<f64>) -> String {
    let epsilon = 0.00001;
    let mut places = 0usize;
    if let Some(mut step) = step_frequency {
        while step.fract() > epsilon || step.fract() < -epsilon {
            places += 1;
            if places == 4 {
                break;
            }
            step *= 10.0;
        }
    }
    // `DoubleUtil::Round(value, places)` then `%.<places>f`.
    let scale = 10f64.powi(places as i32);
    let rounded = (value * scale).round() / scale;
    format!("{rounded:.places$}")
}

impl uno_binding::ValueConverter for DefaultDisambiguationUiConverter {
    fn convert(&self, value: &Value, _target: TypeIndex, _parameter: &Value, _language: &str) -> Result<Option<Value>, String> {
        let value = match value {
            Value::F64(value) => *value,
            other => return Err(format!("not a double: {other:?}")),
        };
        let step = self.slider.upgrade().map(|slider| get_f64(&slider, PROP_SLIDER_STEPFREQUENCY));
        Ok(Some(Value::Str(format_disambiguation_value(value, step).into())))
    }

    fn convert_back(&self, _value: &Value, _target: TypeIndex, _parameter: &Value, _language: &str) -> Result<Option<Value>, String> {
        Err("DefaultDisambiguationUIConverter::ConvertBack is not implemented".to_owned())
    }
}

/// `SetDefaultThumbToolTip` (:2042-2118).
fn set_default_thumb_tool_tip(slider: &Strong<DependencyObject>, horizontal: bool) {
    let thumb = if horizontal { part(slider, |p| &p.horizontal_thumb) } else { part(slider, |p| &p.vertical_thumb) };
    let Some(thumb) = thumb else { return };
    // `Slider.ThumbToolTipValueConverter` when set, else a DefaultDisambiguationUIConverter.
    let converter: Rc<dyn uno_binding::ValueConverter> = match slider.get_value(PropertyIndex(PROP_SLIDER_THUMBTOOLTIPVALUECONVERTER)) {
        Value::Object(object) => match uno_binding::ValueConverterObject::converter(&object) {
            Some(converter) => converter,
            None => Rc::new(DefaultDisambiguationUiConverter { slider: slider.downgrade() }),
        },
        _ => Rc::new(DefaultDisambiguationUiConverter { slider: slider.downgrade() }),
    };
    let text_block = TextBlock::create();
    let _ = text_block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FONTWEIGHT),
        Value::Struct(StructValue::FontWeight(FontWeight { weight: FONT_WEIGHT_NORMAL })),
    );
    let _ = text_block.set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(SLIDER_TOOLTIP_DEFAULT_FONT_SIZE));
    // A OneWay binding of the TextBlock's DataContext (the thumb's `{TemplateBinding Value}`).
    let binding = uno_binding::Binding::with_path("");
    let _ = uno_binding::Binding::set_mode(&binding, uno_binding::BindingMode::OneWay);
    let _ = uno_binding::Binding::set_converter(&binding, converter);
    uno_binding::set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);

    let tooltip = ToolTip::create();
    let _ = tooltip.set_value(PropertyIndex(PROP_CONTROL_PADDING), Value::Struct(StructValue::Thickness(SLIDER_TOOLTIP_PADDING)));
    let _ = crate::ContentControl::set_content(&tooltip, Value::Object(text_block));
    // Horizontal: Top. Vertical: the side opposite the user's handedness (right-handed: Left).
    let _ = ToolTip::set_placement(&tooltip, if horizontal { PLACEMENT_TOP } else { PLACEMENT_LEFT });
    let _ = tooltip.set_value(
        PropertyIndex(PROP_CONTROL_ISENABLED),
        Value::Bool(get_bool(slider, PROP_SLIDER_ISTHUMBTOOLTIPENABLED)),
    );
    tool_tip::set_is_slider_thumb_tool_tip(&tooltip, true);
    let _ = crate::tool_tip_service::set_tool_tip(&thumb, Value::Object(tooltip));
}

/// `GetCurrentThumbToolTip` (:2223-2246).
fn current_thumb_tool_tip(slider: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Slider::thumb(slider).and_then(|thumb| crate::tool_tip_service::get_actual_tool_tip(&thumb))
}

/// `UpdateThumbToolTipVisibility` (:1822-1845).
fn update_thumb_tool_tip_visibility(slider: &Strong<DependencyObject>, visible: bool, mode: InputMode) {
    if let Some(tooltip) = current_thumb_tool_tip(slider) {
        tool_tip::remove_automatic_status_from_open_tool_tip(&tooltip);
        if visible {
            tool_tip::set_input_mode(&tooltip, mode);
        }
        let _ = ToolTip::set_is_open(&tooltip, visible);
    }
}

/// `OnIsThumbToolTipEnabledChanged` (:2123-2155).
fn on_is_thumb_tool_tip_enabled_changed(slider: &Strong<DependencyObject>) {
    let enabled = get_bool(slider, PROP_SLIDER_ISTHUMBTOOLTIPENABLED);
    for pick in [(|p: &Parts| &p.horizontal_thumb) as fn(&Parts) -> &PartRef, |p| &p.vertical_thumb] {
        if let Some(tooltip) = part(slider, pick).and_then(|thumb| crate::tool_tip_service::get_actual_tool_tip(&thumb)) {
            let _ = tooltip.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(enabled));
        }
    }
}

/// `OnThumbToolTipValueConverterChanged` (:2159-2172).
fn on_thumb_tool_tip_value_converter_changed(slider: &Strong<DependencyObject>) {
    let (horizontal, vertical) = with_data(slider, |data| (data.using_default_tool_tip_horizontal, data.using_default_tool_tip_vertical))
        .unwrap_or((false, false));
    if horizontal {
        set_default_thumb_tool_tip(slider, true);
    }
    if vertical {
        set_default_thumb_tool_tip(slider, false);
    }
}

/// `SetIsPressed` (:2176-2190).
fn set_is_pressed(slider: &Strong<DependencyObject>, pressed: bool) {
    if with_data(slider, |data| std::mem::replace(&mut data.is_pressed, pressed) != pressed).unwrap_or(false) {
        change_visual_state(slider, true);
    }
}

/// `OnTickPlacementChanged` (:2249-2303).
fn on_tick_placement_changed(slider: &DependencyObject) {
    let placement = get_enum(slider, PROP_SLIDER_TICKPLACEMENT);
    let top_left = matches!(placement, TICK_PLACEMENT_TOP_LEFT | TICK_PLACEMENT_OUTSIDE);
    let bottom_right = matches!(placement, TICK_PLACEMENT_BOTTOM_RIGHT | TICK_PLACEMENT_OUTSIDE);
    let inline = placement == TICK_PLACEMENT_INLINE;
    for (pick, visible) in [
        ((|p: &Parts| &p.top_tick_bar) as fn(&Parts) -> &PartRef, top_left),
        (|p| &p.horizontal_inline_tick_bar, inline),
        (|p| &p.bottom_tick_bar, bottom_right),
        (|p| &p.left_tick_bar, top_left),
        (|p| &p.vertical_inline_tick_bar, inline),
        (|p| &p.right_tick_bar, bottom_right),
    ] {
        if let Some(tick_bar) = part(slider, pick) {
            set_visibility(&tick_bar, visible);
        }
    }
}

/// `UpdateHeaderPresenterVisibility` (:2306-2321): `HeaderContentPresenter` is visible when
/// `Header` or `HeaderTemplate` is set (`ConditionallyGetTemplatePartAndUpdateVisibility`).
fn update_header_presenter_visibility(slider: &DependencyObject) {
    let visible = !matches!(slider.get_value(PropertyIndex(PROP_SLIDER_HEADER)), Value::Null)
        || !matches!(slider.get_value(PropertyIndex(PROP_SLIDER_HEADERTEMPLATE)), Value::Null);
    if Control::template_root(slider).is_none() {
        return;
    }
    // A hidden header must not record a missing-part diagnostic for an unrealized presenter.
    let presenter = if visible {
        Control::get_template_child(slider, "HeaderContentPresenter")
    } else {
        uno_props::namescope::find_template_name(slider, "HeaderContentPresenter")
    };
    if let Some(presenter) = presenter {
        set_visibility(&presenter, visible);
    }
}

/// `OnIsFocusEngagedChanged` (:2323-2333).
fn on_is_focus_engaged_changed(slider: &Strong<DependencyObject>) {
    change_visual_state(slider, true);
    let engaged = get_bool(slider, PROP_CONTROL_ISFOCUSENGAGED);
    update_thumb_tool_tip_visibility(slider, engaged, InputMode::Keyboard);
}

/// `DoubleUtil::AreClose` (DoubleUtil.h: relative, 10 * DBL_EPSILON).
fn are_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let eps = (a.abs() + b.abs() + 10.0) * f64::EPSILON;
    let delta = a - b;
    -eps < delta && eps > delta
}

/// `DoubleUtil::LessThan`.
fn less_than(a: f64, b: f64) -> bool {
    a < b && !are_close(a, b)
}

/// `DoubleUtil::GreaterThanOrClose`.
fn greater_than_or_close(a: f64, b: f64) -> bool {
    a > b || are_close(a, b)
}

/// Thumb_Partial.cpp:353-373: a press on a Slider's thumb opens the disambiguation ToolTip and
/// sets the Slider pressed, since the thumb handles the press before the Slider sees it.
pub(crate) fn on_thumb_pointer_pressed(slider: &Strong<DependencyObject>, device: PointerDeviceType) {
    let mode = if device == PointerDeviceType::Touch { InputMode::Touch } else { InputMode::Mouse };
    update_thumb_tool_tip_visibility(slider, true, mode);
    set_is_pressed(slider, true);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Slider`.
pub struct Slider;

impl Slider {
    /// The class vtable (`TYPE_SLIDER`, base `RangeBase`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &SLIDER_VTABLE
    }

    /// `Slider()`.
    pub fn create() -> Strong<DependencyObject> {
        create_slider(TypeIndex(TYPE_SLIDER))
    }

    /// `Orientation` (`Orientation`: 0 Vertical, 1 Horizontal).
    pub fn orientation(slider: &DependencyObject) -> i64 {
        get_enum(slider, PROP_SLIDER_ORIENTATION)
    }

    /// `put_Orientation`.
    pub fn set_orientation(slider: &DependencyObject, orientation: i64) -> Result<(), PropertyError> {
        slider.set_value(PropertyIndex(PROP_SLIDER_ORIENTATION), Value::Enum(orientation))
    }

    /// `IntermediateValue`.
    pub fn intermediate_value(slider: &DependencyObject) -> f64 {
        get_f64(slider, PROP_SLIDER_INTERMEDIATEVALUE)
    }

    /// `put_IntermediateValue`.
    pub fn set_intermediate_value(slider: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        slider.set_value(PropertyIndex(PROP_SLIDER_INTERMEDIATEVALUE), Value::F64(value))
    }

    /// `StepFrequency`.
    pub fn step_frequency(slider: &DependencyObject) -> f64 {
        get_f64(slider, PROP_SLIDER_STEPFREQUENCY)
    }

    /// `put_StepFrequency`.
    pub fn set_step_frequency(slider: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        slider.set_value(PropertyIndex(PROP_SLIDER_STEPFREQUENCY), Value::F64(value))
    }

    /// `TickFrequency`.
    pub fn tick_frequency(slider: &DependencyObject) -> f64 {
        get_f64(slider, PROP_SLIDER_TICKFREQUENCY)
    }

    /// `SnapsTo` (`SliderSnapsTo`: 0 StepValues, 1 Ticks).
    pub fn snaps_to(slider: &DependencyObject) -> i64 {
        get_enum(slider, PROP_SLIDER_SNAPSTO)
    }

    /// `TickPlacement` (`TickPlacement`: 0 None, 1 TopLeft, 2 BottomRight, 3 Outside, 4 Inline).
    pub fn tick_placement(slider: &DependencyObject) -> i64 {
        get_enum(slider, PROP_SLIDER_TICKPLACEMENT)
    }

    /// `IsDirectionReversed`.
    pub fn is_direction_reversed(slider: &DependencyObject) -> bool {
        get_bool(slider, PROP_SLIDER_ISDIRECTIONREVERSED)
    }

    /// `IsThumbToolTipEnabled`.
    pub fn is_thumb_tool_tip_enabled(slider: &DependencyObject) -> bool {
        get_bool(slider, PROP_SLIDER_ISTHUMBTOOLTIPENABLED)
    }

    /// `get_Thumb` (:1575-1600): the thumb of the current orientation.
    pub fn thumb(slider: &DependencyObject) -> Option<Strong<DependencyObject>> {
        if is_horizontal(slider) { part(slider, |p| &p.horizontal_thumb) } else { part(slider, |p| &p.vertical_thumb) }
    }

    /// `get_ElementHorizontalTemplate` (:1603-1614).
    pub fn element_horizontal_template(slider: &DependencyObject) -> Option<Strong<DependencyObject>> {
        part(slider, |p| &p.horizontal_template)
    }

    /// `get_ElementVerticalTemplate` (:1617-1628).
    pub fn element_vertical_template(slider: &DependencyObject) -> Option<Strong<DependencyObject>> {
        part(slider, |p| &p.vertical_template)
    }

    /// Whether the Slider is pressed (`m_isPressed`, which drives the `Pressed` state).
    pub fn is_pressed(slider: &DependencyObject) -> bool {
        with_data(slider, |data| data.is_pressed).unwrap_or(false)
    }
}
