//! `Microsoft.UI.Xaml.Controls.Primitives.ScrollBar`: the range control `ScrollViewer` hosts
//! one of per axis (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollBar_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollBar/ScrollBar.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ScrollBar
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_ScrollBar.cs
//!
//! - `OnApplyTemplate` (:106-478) detaches the previous parts' handlers, then resolves every
//!   WinUI part through `GetTemplateChild`: `HorizontalRoot`/`VerticalRoot`, the
//!   `{Horizontal,Vertical}{Small,Large}{Increase,Decrease}` RepeatButtons, the
//!   `HorizontalThumb`/`VerticalThumb` Thumbs and `HorizontalPanningRoot`/
//!   `HorizontalPanningThumb`/`VerticalPanningRoot`/`VerticalPanningThumb`. A missing part (or one
//!   of the wrong type, where WinUI's `CopyTo` would fail) leaves its feature off and records
//!   `TemplatePartMissing` in strict mode (T-07-23); nothing panics. The thumbs get
//!   `DragStarted`/`DragDelta`/`DragCompleted` handlers, the buttons `Click` handlers, and every
//!   part `IgnoreTouchInput`. The handlers find their ScrollBar as the part's templated parent.
//!   A RepeatButton or Thumb part with no `AutomationProperties.Name` gets the en-US
//!   `UIA_SCROLLBAR_*` resource ("Vertical Small Increase", ..., Microsoft.UI.Xaml.Common.rc:181-190).
//! - `OnCreateAutomationPeer` (:661-680) returns a `ScrollBarAutomationPeer`
//!   (`scroll_bar_automation_peer.rs`).
//! - `OnThumbDragStarted`/`OnThumbDragDelta`/`OnThumbDragCompleted` (:1005-1103): the drag value
//!   starts at `Value`, each delta adds `change / (track - repeat buttons - thumb) * (max - min)`,
//!   and a clamped change of `Value` raises `Scroll(ThumbTrack)`; the end raises
//!   `Scroll(EndScroll)`.
//! - `UpdateTrackLayout`/`UpdateIndicatorLengths`/`ConvertViewportSizeToDisplayUnits`
//!   (:1324-1621): the thumb length is `track * viewport / max(1, viewport + max - min)`, layout
//!   rounded, at least the thumb's `MinHeight`/`MinWidth`; every thumb is collapsed when one does
//!   not fit. The large-decrease button and the panning root's margin place the thumbs. These run
//!   on `Value`/`Minimum`/`Maximum`/orientation changes and on `SizeChanged`.
//! - `SmallDecrement`/`SmallIncrement`/`LargeDecrement`/`LargeIncrement` (:1119-1220): a part's
//!   `Click` (repeating through RepeatButton's pump-driven timer) moves `Value` by
//!   `SmallChange`/`LargeChange`, clamped, and raises the matching `Scroll` type when it moved.
//! - The pointer overrides (:528-657): Entered/Exited track `m_isPointerOver` (and update the
//!   states unless a thumb drag is in progress), an unhandled left press is handled and captures
//!   the pointer, an unhandled release is handled, capture loss updates the states, and
//!   Tapped/DoubleTapped are handled. `OnIsEnabledChanged`/`OnVisibilityChanged` (:86-103,
//!   :507-525) clear `m_isPointerOver` and update the states.
//! - `OnOrientationChanged` (:1251-1295) shows the roots of the current orientation.
//! - `ChangeVisualState` (:683-782): CommonStates, then the indicator group (`MouseIndicator`
//!   when scrollbars are not auto-hiding or `IndicatorMode` is `MouseIndicator`, else
//!   `TouchIndicator`/`NoIndicator`), then the conscious group (`Expanded`/`Collapsed`, or the
//!   `*WithoutAnimation` states when animations are off).
//!
//! WinUI reads the auto-hide setting from `DXamlCore::ShouldUseDynamicScrollbars` (UISettings
//! `AutoHideScrollBars`) and the animation setting from `DXamlCore::IsAnimationEnabled`; the host
//! sets both here ([`ScrollBar::set_auto_hide_scroll_bars`], [`ScrollBar::set_animations_enabled`],
//! both default true as on a stock Windows install).

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_SCROLLBAR_SCROLL, EVENT_UIELEMENT_DOUBLETAPPED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_TAPPED, PROP_CONTROL_ISENABLED, EVENT_THUMB_DRAGCOMPLETED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGSTARTED,
    PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLBAR_INDICATORMODE, PROP_SCROLLBAR_ORIENTATION,
    PROP_SCROLLBAR_VIEWPORTSIZE, PROP_UIELEMENT_USELAYOUTROUNDING, PROP_UIELEMENT_VISIBILITY, TYPE_FRAMEWORKELEMENT,
    TYPE_REPEATBUTTON, TYPE_SCROLLBAR, TYPE_THUMB,
};
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::events::{HandlerToken, raise_direct_event};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, StructValue, Value};
use uno_types::Thickness;

use crate::automation::automation_properties;
use crate::control::{CONTROL_VTABLE, Control, control_drain_class_data};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::framework_element::FrameworkElement;
use crate::layout_storage::LayoutStorage;
use crate::pointer::PointerRoutedEventArgs;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::scrolling::range_base::{RangeBase, RangeBaseOverrides, with_subclass_data};
use crate::scrolling::repeat_button::RepeatButton;
use crate::scrolling::thumb::{DragDeltaEventArgs, Thumb};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

static SCROLL_BAR_OVERRIDES: RangeBaseOverrides = RangeBaseOverrides {
    on_minimum_changed: Some(on_minimum_changed),
    on_maximum_changed: Some(on_maximum_changed),
    on_value_changed: Some(on_value_changed),
};

pub(crate) static SCROLL_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLBAR),
    base: Some(RangeBase::class_vtable()),
    create: Some(create_scroll_bar),
    on_property_changed: Some(scroll_bar_property_changed),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(scroll_bar_on_apply_template),
    on_create_automation_peer: Some(super::scroll_bar_automation_peer::on_create_automation_peer),
    overrides: Some(&SCROLL_BAR_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `ScrollEventType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ScrollEventType {
    SmallDecrement = 0,
    SmallIncrement = 1,
    LargeDecrement = 2,
    LargeIncrement = 3,
    ThumbPosition = 4,
    ThumbTrack = 5,
    First = 6,
    Last = 7,
    EndScroll = 8,
}

/// `ScrollEventArgs`, carried in the `RoutedEventArgs` payload of `Scroll`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollEventArgs {
    /// `ScrollEventType`.
    pub scroll_event_type: ScrollEventType,
    /// `NewValue`: `Value` when the event is raised.
    pub new_value: f64,
}

/// `Orientation.Horizontal` (`Vertical` is 0, the ScrollBar default).
const HORIZONTAL: i64 = 1;
/// `ScrollingIndicatorMode.TouchIndicator` / `MouseIndicator`.
const TOUCH_INDICATOR: i64 = 1;
pub(crate) const MOUSE_INDICATOR: i64 = 2;
/// `Visibility.Visible` / `Collapsed`.
const VISIBLE: i64 = 0;
const COLLAPSED: i64 = 1;

/// The template parts (`m_tpElement*`), held weakly: they live in the ScrollBar's template.
#[derive(Default)]
struct Parts {
    horizontal_root: Option<Weak<DependencyObject>>,
    horizontal_large_increase: Option<Weak<DependencyObject>>,
    horizontal_large_decrease: Option<Weak<DependencyObject>>,
    horizontal_small_increase: Option<Weak<DependencyObject>>,
    horizontal_small_decrease: Option<Weak<DependencyObject>>,
    horizontal_thumb: Option<Weak<DependencyObject>>,
    vertical_root: Option<Weak<DependencyObject>>,
    vertical_large_increase: Option<Weak<DependencyObject>>,
    vertical_large_decrease: Option<Weak<DependencyObject>>,
    vertical_small_increase: Option<Weak<DependencyObject>>,
    vertical_small_decrease: Option<Weak<DependencyObject>>,
    vertical_thumb: Option<Weak<DependencyObject>>,
    horizontal_panning_root: Option<Weak<DependencyObject>>,
    horizontal_panning_thumb: Option<Weak<DependencyObject>>,
    vertical_panning_root: Option<Weak<DependencyObject>>,
    vertical_panning_thumb: Option<Weak<DependencyObject>>,
}

/// Per-ScrollBar state (`ScrollBar` members, ScrollBar_Partial.h:20-77).
#[derive(Default)]
struct ScrollBarData {
    /// `m_isIgnoringUserInput`.
    is_ignoring_user_input: bool,
    /// `m_isPointerOver`.
    is_pointer_over: bool,
    /// `m_suspendVisualStateUpdates`.
    suspend_visual_state_updates: bool,
    /// `m_dragValue`.
    drag_value: f64,
    /// `m_blockIndicators`.
    block_indicators: bool,
    /// `m_isUsingActualSizeAsExtent`.
    is_using_actual_size_as_extent: bool,
    parts: Parts,
    /// The `m_Element*Token`s: every handler attached to a part, removed on re-template.
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
}

thread_local! {
    /// `DXamlCore::ShouldUseDynamicScrollbars` (UISettings `AutoHideScrollBars`).
    static AUTO_HIDE_SCROLL_BARS: Cell<bool> = const { Cell::new(true) };
    /// `DXamlCore::IsAnimationEnabled`.
    static ANIMATIONS_ENABLED: Cell<bool> = const { Cell::new(true) };
}

/// `DXamlCore::IsAnimationEnabled`: the host's animation setting, read by the repeater's
/// `ItemCollectionTransitionProvider` (`SharedHelpers::IsAnimationsEnabled`).
pub(crate) fn animations_enabled() -> bool {
    ANIMATIONS_ENABLED.try_with(Cell::get).unwrap_or(true)
}

fn with_data<R>(scroll_bar: &DependencyObject, f: impl FnOnce(&mut ScrollBarData) -> R) -> Option<R> {
    with_subclass_data::<ScrollBarData, R>(scroll_bar, f)
}

fn part(scroll_bar: &DependencyObject, pick: fn(&Parts) -> &Option<Weak<DependencyObject>>) -> Option<Strong<DependencyObject>> {
    with_data(scroll_bar, |data| pick(&data.parts).as_ref().and_then(Weak::upgrade)).flatten()
}

fn create_scroll_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    let scroll_bar =
        RangeBase::create_with_subclass_data(type_index, &SCROLL_BAR_VTABLE, Some(Box::new(ScrollBarData::default())));
    // `Initialize` (:33-54): the ScrollBar listens to its own SizeChanged. The pointer and
    // gesture overrides (:528-657) are its first instance handlers (the `thumb.rs` pattern); they
    // see handled events too and check `Handled` themselves, as the virtuals do.
    add_handler_record(&scroll_bar, FrameworkElement::SIZE_CHANGED, on_size_changed, std::ptr::null_mut(), None, false);
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_TAPPED, on_tapped as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_DOUBLETAPPED, on_tapped as RoutedEventHandlerFn),
    ] {
        add_handler_record(&scroll_bar, EventIndex(event), handler, std::ptr::null_mut(), None, true);
    }
    scroll_bar
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn set_f64(object: &DependencyObject, property: u32, value: f64) {
    // Plain double layout properties; NaN never reaches them from here.
    let _ = object.set_value(PropertyIndex(property), Value::F64(value));
}

fn set_visibility(object: &DependencyObject, visible: bool) {
    let _ = object.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(if visible { VISIBLE } else { COLLAPSED }));
}

fn get_enum(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn is_horizontal(scroll_bar: &DependencyObject) -> bool {
    get_enum(scroll_bar, PROP_SCROLLBAR_ORIENTATION) == HORIZONTAL
}

fn upgrade(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(object).upgrade()
}

/// The ScrollBar a template part belongs to (its templated parent).
fn owner_of(part: &DependencyObject) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::templated_parent(part)
        .filter(|owner| is_assignable_from(TypeIndex(TYPE_SCROLLBAR), owner.type_index()))
}

/// `OnPropertyChanged2` (:64-84).
fn scroll_bar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = RangeBase::class_vtable().find_property_changed() {
        base(object, change);
    }
    let Some(scroll_bar) = upgrade(object) else { return };
    match change.property.0 {
        PROP_SCROLLBAR_ORIENTATION => on_orientation_changed(&scroll_bar),
        PROP_SCROLLBAR_INDICATORMODE => refresh_track_layout(&scroll_bar),
        // `OnVisibilityChanged` (:87-103) and `OnIsEnabledChanged` (:507-525).
        PROP_UIELEMENT_VISIBILITY | PROP_CONTROL_ISENABLED => {
            let hidden = get_enum(&scroll_bar, PROP_UIELEMENT_VISIBILITY) != VISIBLE;
            if hidden || !crate::focus_properties::is_enabled(&scroll_bar) {
                with_data(&scroll_bar, |data| data.is_pointer_over = false);
            }
            change_visual_state(&scroll_bar, true);
        }
        _ => {}
    }
}

/// `GetTemplateChildHelper` (:480-503): the named part when it has the expected type.
fn template_part(scroll_bar: &DependencyObject, name: &str, expected: u32) -> Option<Weak<DependencyObject>> {
    let found = Control::get_template_child(scroll_bar, name)?;
    if is_assignable_from(TypeIndex(expected), found.type_index()) {
        Some(found.downgrade())
    } else {
        record(
            DiagnosticKind::TemplatePartMissing,
            scroll_bar,
            None,
            name,
            "the ScrollBar template part has the wrong type; its feature is disabled",
        );
        None
    }
}

/// `OnApplyTemplate` (:106-478).
fn scroll_bar_on_apply_template(scroll_bar: &Strong<DependencyObject>) {
    // Cleanup any existing template parts.
    let old = with_data(scroll_bar, |data| {
        data.suspend_visual_state_updates = true;
        data.parts = Parts::default();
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
        horizontal_root: template_part(scroll_bar, "HorizontalRoot", fe),
        horizontal_large_increase: template_part(scroll_bar, "HorizontalLargeIncrease", TYPE_REPEATBUTTON),
        horizontal_small_increase: template_part(scroll_bar, "HorizontalSmallIncrease", TYPE_REPEATBUTTON),
        horizontal_large_decrease: template_part(scroll_bar, "HorizontalLargeDecrease", TYPE_REPEATBUTTON),
        horizontal_small_decrease: template_part(scroll_bar, "HorizontalSmallDecrease", TYPE_REPEATBUTTON),
        horizontal_thumb: template_part(scroll_bar, "HorizontalThumb", TYPE_THUMB),
        vertical_root: template_part(scroll_bar, "VerticalRoot", fe),
        vertical_large_increase: template_part(scroll_bar, "VerticalLargeIncrease", TYPE_REPEATBUTTON),
        vertical_small_increase: template_part(scroll_bar, "VerticalSmallIncrease", TYPE_REPEATBUTTON),
        vertical_large_decrease: template_part(scroll_bar, "VerticalLargeDecrease", TYPE_REPEATBUTTON),
        vertical_small_decrease: template_part(scroll_bar, "VerticalSmallDecrease", TYPE_REPEATBUTTON),
        vertical_thumb: template_part(scroll_bar, "VerticalThumb", TYPE_THUMB),
        horizontal_panning_root: template_part(scroll_bar, "HorizontalPanningRoot", fe),
        horizontal_panning_thumb: template_part(scroll_bar, "HorizontalPanningThumb", fe),
        vertical_panning_root: template_part(scroll_bar, "VerticalPanningRoot", fe),
        vertical_panning_thumb: template_part(scroll_bar, "VerticalPanningThumb", fe),
    };

    // The automation names (:211-322).
    for (element, name) in [
        (&parts.horizontal_large_increase, "Horizontal Large Increase"),
        (&parts.horizontal_small_increase, "Horizontal Small Increase"),
        (&parts.horizontal_large_decrease, "Horizontal Large Decrease"),
        (&parts.horizontal_small_decrease, "Horizontal Small Decrease"),
        (&parts.horizontal_thumb, "Horizontal Thumb"),
        (&parts.vertical_large_increase, "Vertical Large Increase"),
        (&parts.vertical_small_increase, "Vertical Small Increase"),
        (&parts.vertical_large_decrease, "Vertical Large Decrease"),
        (&parts.vertical_small_decrease, "Vertical Small Decrease"),
        (&parts.vertical_thumb, "Vertical Thumb"),
    ] {
        if let Some(element) = element.as_ref().and_then(Weak::upgrade)
            && automation_properties::get_name(&element).is_empty()
        {
            // A string attached property; the write cannot fail validation.
            let _ = automation_properties::set_name(&element, name);
        }
    }

    // Attach the event handlers (:333-466); every part ignores touch input.
    let mut handlers = Vec::new();
    let mut attach = |part: &Option<Weak<DependencyObject>>, event: u32, handler: RoutedEventHandlerFn| {
        if let Some(element) = part.as_ref().and_then(Weak::upgrade) {
            let token = add_handler_record(&element, EventIndex(event), handler, std::ptr::null_mut(), None, false);
            handlers.push((element.downgrade(), token));
        }
    };
    for thumb in [&parts.horizontal_thumb, &parts.vertical_thumb] {
        attach(thumb, EVENT_THUMB_DRAGSTARTED, on_thumb_drag_started);
        attach(thumb, EVENT_THUMB_DRAGDELTA, on_thumb_drag_delta);
        attach(thumb, EVENT_THUMB_DRAGCOMPLETED, on_thumb_drag_completed);
        if let Some(thumb) = thumb.as_ref().and_then(Weak::upgrade) {
            Thumb::set_ignore_touch_input(&thumb, true);
        }
    }
    for (button, handler) in [
        (&parts.horizontal_large_decrease, large_decrement as RoutedEventHandlerFn),
        (&parts.vertical_large_decrease, large_decrement as RoutedEventHandlerFn),
        (&parts.horizontal_large_increase, large_increment as RoutedEventHandlerFn),
        (&parts.vertical_large_increase, large_increment as RoutedEventHandlerFn),
        (&parts.horizontal_small_decrease, small_decrement as RoutedEventHandlerFn),
        (&parts.vertical_small_decrease, small_decrement as RoutedEventHandlerFn),
        (&parts.horizontal_small_increase, small_increment as RoutedEventHandlerFn),
        (&parts.vertical_small_increase, small_increment as RoutedEventHandlerFn),
    ] {
        attach(button, EVENT_BUTTONBASE_CLICK, handler);
        if let Some(button) = button.as_ref().and_then(Weak::upgrade) {
            RepeatButton::set_ignore_touch_input(&button, true);
        }
    }
    with_data(scroll_bar, |data| {
        data.parts = parts;
        data.part_handlers = handlers;
    });

    // Updating states for parts whose properties were set before the template was loaded.
    update_scroll_bar_visibility(scroll_bar);
    with_data(scroll_bar, |data| data.suspend_visual_state_updates = false);
    change_visual_state(scroll_bar, false);
}

/// `ChangeVisualState` (:683-782).
fn change_visual_state(scroll_bar: &Strong<DependencyObject>, use_transitions: bool) {
    let Some((suspended, pointer_over, block)) =
        with_data(scroll_bar, |data| (data.suspend_visual_state_updates, data.is_pointer_over, data.block_indicators))
    else {
        return;
    };
    if suspended {
        return;
    }
    let indicator = get_enum(scroll_bar, PROP_SCROLLBAR_INDICATORMODE);
    let enabled = crate::focus_properties::is_enabled(scroll_bar);
    let go = |state: &str| VisualStateManager::go_to_state(scroll_bar, state, use_transitions);

    if !enabled {
        go("Disabled");
    } else if pointer_over {
        // Default to Normal if PointerOver state isn't available.
        if !go("PointerOver") {
            go("Normal");
        }
    } else {
        go("Normal");
    }

    let conscious = is_conscious();
    if !block && (!conscious || indicator == MOUSE_INDICATOR) {
        go("MouseIndicator");
    } else if !block && indicator == TOUCH_INDICATOR {
        // Default to MouseIndicator if the panning state isn't available.
        if !go("TouchIndicator") {
            go("MouseIndicator");
        }
    } else {
        go("NoIndicator");
    }

    // UseTransitions is always true here: the template's transitions carry the delays.
    let go_animated = |state: &str| VisualStateManager::go_to_state(scroll_bar, state, true);
    if !conscious {
        go_animated(if enabled { "Expanded" } else { "Collapsed" });
    } else {
        let animate = ANIMATIONS_ENABLED.with(Cell::get);
        let (without_animation, animated) = if enabled && pointer_over {
            ("ExpandedWithoutAnimation", "Expanded")
        } else {
            ("CollapsedWithoutAnimation", "Collapsed")
        };
        if animate || !go_animated(without_animation) {
            go_animated(animated);
        }
    }
}

/// `IsConscious` (ScrollBar_Partial.h:79-82).
pub(crate) fn is_conscious() -> bool {
    AUTO_HIDE_SCROLL_BARS.with(Cell::get)
}

/// `GetTrackLength` (:785-837).
fn get_track_length(scroll_bar: &DependencyObject) -> f64 {
    let length =
        get_f64(scroll_bar, if is_horizontal(scroll_bar) { PROP_FRAMEWORKELEMENT_ACTUALWIDTH } else { PROP_FRAMEWORKELEMENT_ACTUALHEIGHT });
    // While the actual size is the extent and layout is dirty, a length past the viewport is a
    // stale value: report the collapsed track to avoid a layout cycle.
    if with_data(scroll_bar, |data| data.is_using_actual_size_as_extent).unwrap_or(false) {
        let dirty = scroll_bar
            .layout_storage::<LayoutStorage, _>(|state| {
                state.measure_dirty || state.measure_dirty_path || state.arrange_dirty || state.arrange_dirty_path
            })
            .unwrap_or(false);
        let viewport = get_f64(scroll_bar, PROP_SCROLLBAR_VIEWPORTSIZE);
        if dirty && !viewport.is_nan() && !length.is_nan() && length != 0.0 && length > viewport {
            return 0.0;
        }
    }
    if length.is_nan() { 0.0 } else { length }
}

fn margin(element: &DependencyObject) -> Thickness {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        _ => Thickness::default(),
    }
}

/// `GetRepeatButtonsLength` (:840-890).
fn get_repeat_buttons_length(scroll_bar: &DependencyObject) -> f64 {
    let horizontal = is_horizontal(scroll_bar);
    let (decrease, increase) = if horizontal {
        (part(scroll_bar, |p| &p.horizontal_small_decrease), part(scroll_bar, |p| &p.horizontal_small_increase))
    } else {
        (part(scroll_bar, |p| &p.vertical_small_decrease), part(scroll_bar, |p| &p.vertical_small_increase))
    };
    let along = |button: &DependencyObject| {
        let m = margin(button);
        if horizontal {
            get_f64(button, PROP_FRAMEWORKELEMENT_ACTUALWIDTH) + m.left + m.right
        } else {
            get_f64(button, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT) + m.top + m.bottom
        }
    };
    decrease.as_deref().map_or(0.0, along) + increase.as_deref().map_or(0.0, along)
}

fn on_value_changed(range: &Strong<DependencyObject>, old: f64, new: f64) {
    RangeBase::on_value_changed_base(range, old, new);
    update_track_layout(range);
}

fn on_minimum_changed(range: &Strong<DependencyObject>, _old: f64, _new: f64) {
    update_track_layout(range);
}

fn on_maximum_changed(range: &Strong<DependencyObject>, _old: f64, _new: f64) {
    update_track_layout(range);
}

extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // `OnSizeChanged` (:1106-1116).
    if let Some(scroll_bar) = upgrade(sender) {
        update_track_layout(&scroll_bar);
    }
}

/// `OnThumbDragStarted` (:1006-1020): the drag starts from the current `Value`.
extern "C" fn on_thumb_drag_started(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(scroll_bar) = owner_of(sender) {
        let value = RangeBase::value(&scroll_bar);
        with_data(&scroll_bar, |data| data.drag_value = value);
    }
}

/// `OnThumbDragDelta` (:1024-1086).
extern "C" fn on_thumb_drag_delta(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(scroll_bar) = owner_of(sender) else { return };
    let Some(delta) = args.payload::<DragDeltaEventArgs>().copied() else { return };
    let (maximum, minimum) = (RangeBase::maximum(&scroll_bar), RangeBase::minimum(&scroll_bar));
    let horizontal = is_horizontal(&scroll_bar);
    let thumb = if horizontal {
        part(&scroll_bar, |p| &p.horizontal_thumb)
    } else {
        part(&scroll_bar, |p| &p.vertical_thumb)
    };
    let Some(thumb) = thumb else { return };
    let (change, thumb_size) = if horizontal {
        (delta.horizontal_change, get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALWIDTH))
    } else {
        (delta.vertical_change, get_f64(&thumb, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT))
    };
    let track_length = get_track_length(&scroll_bar) - get_repeat_buttons_length(&scroll_bar);
    let offset = change / (track_length - thumb_size) * (maximum - minimum);
    if !offset.is_finite() {
        return;
    }
    let Some(drag_value) = with_data(&scroll_bar, |data| {
        data.drag_value += offset;
        data.drag_value
    }) else {
        return;
    };
    let new_value = maximum.min(minimum.max(drag_value));
    if new_value != RangeBase::value(&scroll_bar) {
        let _ = RangeBase::set_value(&scroll_bar, new_value);
        raise_scroll_event(&scroll_bar, ScrollEventType::ThumbTrack);
    }
}

/// `OnThumbDragCompleted` (:1089-1103).
extern "C" fn on_thumb_drag_completed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(scroll_bar) = owner_of(sender) {
        raise_scroll_event(&scroll_bar, ScrollEventType::EndScroll);
    }
}

/// `SmallDecrement`/`SmallIncrement`/`LargeDecrement`/`LargeIncrement` (:1119-1220): `Value`
/// moves by `change` toward `edge` and the `Scroll` event is raised when it moved.
fn step(sender: &DependencyObject, change: fn(&DependencyObject) -> f64, increase: bool, scroll_event_type: ScrollEventType) {
    let Some(scroll_bar) = owner_of(sender) else { return };
    let value = RangeBase::value(&scroll_bar);
    let new_value = if increase {
        (value + change(&scroll_bar)).min(RangeBase::maximum(&scroll_bar))
    } else {
        (value - change(&scroll_bar)).max(RangeBase::minimum(&scroll_bar))
    };
    if new_value != value {
        let _ = RangeBase::set_value(&scroll_bar, new_value);
        raise_scroll_event(&scroll_bar, scroll_event_type);
    }
}

extern "C" fn small_decrement(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    step(sender, RangeBase::small_change, false, ScrollEventType::SmallDecrement);
}

extern "C" fn small_increment(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    step(sender, RangeBase::small_change, true, ScrollEventType::SmallIncrement);
}

extern "C" fn large_decrement(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    step(sender, RangeBase::large_change, false, ScrollEventType::LargeDecrement);
}

extern "C" fn large_increment(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    step(sender, RangeBase::large_change, true, ScrollEventType::LargeIncrement);
}

/// `OnPointerEntered`/`OnPointerExited` (:528-565).
fn set_pointer_over(sender: &DependencyObject, value: bool) {
    let Some(scroll_bar) = upgrade(sender) else { return };
    with_data(&scroll_bar, |data| data.is_pointer_over = value);
    if !ScrollBar::is_dragging(&scroll_bar) {
        change_visual_state(&scroll_bar, true);
    }
}

extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    set_pointer_over(sender, true);
}

extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    set_pointer_over(sender, false);
}

/// `OnPointerPressed` (:568-601): an unhandled left press is handled and captured.
extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(scroll_bar) = upgrade(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else { return };
    if pointer_args.current_point().properties.is_left_button_pressed && !args.handled() {
        let pointer = pointer_args.pointer();
        args.set_handled(true);
        UIElement::capture_pointer(&scroll_bar, &pointer);
    }
}

/// `OnPointerReleased` (:604-620).
extern "C" fn on_pointer_released(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if !args.handled() {
        args.set_handled(true);
    }
}

/// `OnPointerCaptureLost` (:623-633).
extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(scroll_bar) = upgrade(sender) {
        change_visual_state(&scroll_bar, true);
    }
}

/// `OnTapped`/`OnDoubleTapped` (:635-657).
extern "C" fn on_tapped(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    args.set_handled(true);
}

/// `RaiseScrollEvent` (:1224-1247).
fn raise_scroll_event(scroll_bar: &Strong<DependencyObject>, scroll_event_type: ScrollEventType) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(ScrollEventArgs { scroll_event_type, new_value: RangeBase::value(scroll_bar) });
    raise_direct_event(scroll_bar, EventIndex(EVENT_SCROLLBAR_SCROLL), &mut args);
}

/// `OnOrientationChanged` (:1251-1295).
fn on_orientation_changed(scroll_bar: &Strong<DependencyObject>) {
    let horizontal = is_horizontal(scroll_bar);
    for (pick, visible) in [
        ((|p: &Parts| &p.vertical_root) as fn(&Parts) -> &Option<Weak<DependencyObject>>, !horizontal),
        (|p: &Parts| &p.vertical_panning_root, !horizontal),
        (|p: &Parts| &p.horizontal_root, horizontal),
        (|p: &Parts| &p.horizontal_panning_root, horizontal),
    ] {
        if let Some(element) = part(scroll_bar, pick) {
            set_visibility(&element, visible);
        }
    }
    update_track_layout(scroll_bar);
}

/// `RefreshTrackLayout` (:1298-1307).
fn refresh_track_layout(scroll_bar: &Strong<DependencyObject>) {
    update_track_layout(scroll_bar);
    change_visual_state(scroll_bar, true);
}

/// `UpdateScrollBarVisibility` (:1311-1319).
fn update_scroll_bar_visibility(scroll_bar: &Strong<DependencyObject>) {
    on_orientation_changed(scroll_bar);
    refresh_track_layout(scroll_bar);
}

/// `UpdateTrackLayout` (:1324-1388).
fn update_track_layout(scroll_bar: &Strong<DependencyObject>) {
    let (maximum, minimum, value) = (RangeBase::maximum(scroll_bar), RangeBase::minimum(scroll_bar), RangeBase::value(scroll_bar));
    let horizontal = is_horizontal(scroll_bar);
    let track_length = get_track_length(scroll_bar);
    let (mouse_indicator_length, touch_indicator_length) = update_indicator_lengths(scroll_bar, track_length);
    let difference = maximum - minimum;
    let multiplier = if difference == 0.0 { 0.0 } else { (value - minimum) / difference };
    let repeat_buttons_length = get_repeat_buttons_length(scroll_bar);
    let large_decrease_new_size = 0.0_f64.max(multiplier * (track_length - repeat_buttons_length - mouse_indicator_length));
    let indicator_offset = 0.0_f64.max(multiplier * (track_length - touch_indicator_length));

    if horizontal {
        if let (Some(button), Some(_)) =
            (part(scroll_bar, |p| &p.horizontal_large_decrease), part(scroll_bar, |p| &p.horizontal_thumb))
        {
            set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, large_decrease_new_size);
        }
        if let Some(root) = part(scroll_bar, |p| &p.horizontal_panning_root) {
            let mut m = margin(&root);
            m.left = indicator_offset;
            let _ = root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN), Value::Struct(StructValue::Thickness(m)));
        }
    } else {
        if let (Some(button), Some(_)) =
            (part(scroll_bar, |p| &p.vertical_large_decrease), part(scroll_bar, |p| &p.vertical_thumb))
        {
            set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, large_decrease_new_size);
        }
        if let Some(root) = part(scroll_bar, |p| &p.vertical_panning_root) {
            let mut m = margin(&root);
            m.top = indicator_offset;
            let _ = root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN), Value::Struct(StructValue::Thickness(m)));
        }
    }
}

/// `RoundWithLayoutRound` (:1670-1687): layout-rounds `value` when `UseLayoutRounding` is on.
fn round_with_layout_round(scroll_bar: &DependencyObject, value: &mut f64) -> bool {
    let round = !matches!(scroll_bar.get_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING)), Value::Bool(false));
    if round {
        *value = f64::from(UIElement::layout_round(scroll_bar, *value as f32));
    }
    round
}

/// `ConvertViewportSizeToDisplayUnits` (:1392-1432).
fn convert_viewport_size_to_display_units(scroll_bar: &DependencyObject, track_length: f64) -> f64 {
    let (maximum, minimum) = (RangeBase::maximum(scroll_bar), RangeBase::minimum(scroll_bar));
    let viewport = get_f64(scroll_bar, PROP_SCROLLBAR_VIEWPORTSIZE);
    let mut thumb_size = track_length * viewport / 1.0_f64.max(viewport + maximum - minimum);
    if !round_with_layout_round(scroll_bar, &mut thumb_size) {
        // Whole pixels, so a .5 thumb does not nudge the increase button by one pixel.
        thumb_size = thumb_size.round();
    }
    thumb_size
}

/// `UpdateIndicatorLengths` (:1437-1621): sizes the mouse and panning thumbs; returns their
/// lengths (0 when a thumb was not set).
fn update_indicator_lengths(scroll_bar: &Strong<DependencyObject>, track_length: f64) -> (f64, f64) {
    let mut hide_thumb = track_length <= 0.0 || is_close(track_length, 0.0);
    let mut mouse_length = 0.0;
    let mut touch_length = 0.0;
    let horizontal = is_horizontal(scroll_bar);
    let (min_size_property, size_property, actual_property) = if horizontal {
        (PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_ACTUALWIDTH)
    } else {
        (PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT)
    };
    let (thumb, panning_thumb) = if horizontal {
        (part(scroll_bar, |p| &p.horizontal_thumb), part(scroll_bar, |p| &p.horizontal_panning_thumb))
    } else {
        (part(scroll_bar, |p| &p.vertical_thumb), part(scroll_bar, |p| &p.vertical_panning_thumb))
    };

    if !hide_thumb {
        let (maximum, minimum) = (RangeBase::maximum(scroll_bar), RangeBase::minimum(scroll_bar));
        let repeat_buttons_length = get_repeat_buttons_length(scroll_bar);
        let track_minus_buttons = track_length - repeat_buttons_length;
        let mouse_indicator_size = convert_viewport_size_to_display_units(scroll_bar, track_minus_buttons);
        let mut result = f64::NAN;

        if let Some(thumb) = &thumb {
            let mut mouse_min_size = 0.0;
            if maximum - minimum != 0.0 {
                mouse_min_size = get_f64(thumb, min_size_property);
                round_with_layout_round(scroll_bar, &mut mouse_min_size);
                result = mouse_min_size.max(mouse_indicator_size);
            }
            // Hide the thumb if too big.
            let actual_minus_buttons = get_f64(scroll_bar, actual_property) - repeat_buttons_length;
            if maximum - minimum == 0.0 || result > actual_minus_buttons || track_minus_buttons <= mouse_min_size {
                hide_thumb = true;
            } else {
                set_visibility(thumb, true);
                set_f64(thumb, size_property, result);
                mouse_length = if result.is_nan() { 0.0 } else { result };
            }
        }

        let touch_indicator_size = convert_viewport_size_to_display_units(scroll_bar, track_length);
        if let Some(panning_thumb) = &panning_thumb {
            let mut touch_min_size = 0.0;
            if maximum - minimum != 0.0 {
                touch_min_size = get_f64(panning_thumb, min_size_property);
                round_with_layout_round(scroll_bar, &mut touch_min_size);
                result = touch_min_size.max(touch_indicator_size);
            }
            let actual_size = get_f64(scroll_bar, actual_property);
            if maximum - minimum == 0.0 || result > actual_size || track_length <= touch_min_size {
                hide_thumb = true;
            } else {
                set_visibility(panning_thumb, true);
                set_f64(panning_thumb, size_property, result);
                touch_length = if result.is_nan() { 0.0 } else { result };
            }
        }
    }

    if hide_thumb {
        for pick in [
            (|p: &Parts| &p.horizontal_thumb) as fn(&Parts) -> &Option<Weak<DependencyObject>>,
            |p: &Parts| &p.vertical_thumb,
            |p: &Parts| &p.horizontal_panning_thumb,
            |p: &Parts| &p.vertical_panning_thumb,
        ] {
            if let Some(element) = part(scroll_bar, pick) {
                set_visibility(&element, false);
            }
        }
    }
    (mouse_length, touch_length)
}

/// `DoubleUtil::AreClose` for `LessThanOrClose` (DoubleUtil.h: 10 * DBL_EPSILON, relative).
fn is_close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let eps = (a.abs() + b.abs() + 10.0) * f64::EPSILON;
    (a - b).abs() < eps
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.ScrollBar`.
pub struct ScrollBar;

impl ScrollBar {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SCROLL_BAR_VTABLE
    }

    /// Creates a ScrollBar (`new ScrollBar()`).
    pub fn create() -> Strong<DependencyObject> {
        create_scroll_bar(TypeIndex(TYPE_SCROLLBAR))
    }

    /// `Orientation` (`Orientation` enum: 0 Vertical, 1 Horizontal).
    pub fn orientation(scroll_bar: &DependencyObject) -> i64 {
        get_enum(scroll_bar, PROP_SCROLLBAR_ORIENTATION)
    }

    /// `ViewportSize`.
    pub fn viewport_size(scroll_bar: &DependencyObject) -> f64 {
        get_f64(scroll_bar, PROP_SCROLLBAR_VIEWPORTSIZE)
    }

    /// `IndicatorMode` (`ScrollingIndicatorMode`: 0 None, 1 TouchIndicator, 2 MouseIndicator).
    pub fn indicator_mode(scroll_bar: &DependencyObject) -> i64 {
        get_enum(scroll_bar, PROP_SCROLLBAR_INDICATORMODE)
    }

    /// `get_IsDragging` (:935-959): whether the thumb of the current orientation is dragging.
    pub fn is_dragging(scroll_bar: &DependencyObject) -> bool {
        let thumb = if is_horizontal(scroll_bar) {
            part(scroll_bar, |p| &p.horizontal_thumb)
        } else {
            part(scroll_bar, |p| &p.vertical_thumb)
        };
        thumb.is_some_and(|thumb| Thumb::is_dragging(&thumb))
    }

    /// `get_IsIgnoringUserInput` (:962-967).
    pub fn is_ignoring_user_input(scroll_bar: &DependencyObject) -> bool {
        with_data(scroll_bar, |data| data.is_ignoring_user_input).unwrap_or(false)
    }

    /// `put_IsIgnoringUserInput` (:970-975): the internal switch `ScrollViewer` sets so a thumb
    /// drag does not start while it manipulates.
    pub fn set_is_ignoring_user_input(scroll_bar: &DependencyObject, value: bool) {
        with_data(scroll_bar, |data| data.is_ignoring_user_input = value);
    }

    /// `get_ElementHorizontalTemplate` (:978-989): the `HorizontalRoot` part.
    pub fn element_horizontal_template(scroll_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        part(scroll_bar, |p| &p.horizontal_root)
    }

    /// `get_ElementVerticalTemplate` (:992-1003): the `VerticalRoot` part.
    pub fn element_vertical_template(scroll_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        part(scroll_bar, |p| &p.vertical_root)
    }

    /// `AdjustDragValue` (:1653-1666): shifts the drag value when a programmatic scroll lands
    /// mid-drag.
    pub fn adjust_drag_value(scroll_bar: &DependencyObject, delta: f64) {
        with_data(scroll_bar, |data| data.drag_value += delta);
    }

    /// `BlockIndicatorFromShowing` (:1626-1638): SemanticZoom hides the indicators during a view
    /// change without touching `IndicatorMode`.
    pub fn block_indicator_from_showing(scroll_bar: &Strong<DependencyObject>) {
        if with_data(scroll_bar, |data| !std::mem::replace(&mut data.block_indicators, true)).unwrap_or(false) {
            change_visual_state(scroll_bar, false);
        }
    }

    /// `ResetBlockIndicatorFromShowing` (:1641-1650): stays in `NoIndicator`; the next
    /// `ScrollViewer` indicator update drives the state.
    pub fn reset_block_indicator_from_showing(scroll_bar: &DependencyObject) {
        with_data(scroll_bar, |data| data.block_indicators = false);
    }

    /// `StartUseOfActualSizeAsExtent` (ScrollBar_Partial.h:188-191).
    pub fn start_use_of_actual_size_as_extent(scroll_bar: &DependencyObject) {
        with_data(scroll_bar, |data| data.is_using_actual_size_as_extent = true);
    }

    /// `StopUseOfActualSizeAsExtent` (ScrollBar_Partial.h:195-198).
    pub fn stop_use_of_actual_size_as_extent(scroll_bar: &DependencyObject) {
        with_data(scroll_bar, |data| data.is_using_actual_size_as_extent = false);
    }

    /// Sets the host's `AutoHideScrollBars` setting (`DXamlCore::ShouldUseDynamicScrollbars`).
    /// Existing ScrollBars pick it up on their next visual state change.
    pub fn set_auto_hide_scroll_bars(value: bool) {
        AUTO_HIDE_SCROLL_BARS.with(|flag| flag.set(value));
    }

    /// Sets the host's animation setting (`DXamlCore::IsAnimationEnabled`).
    pub fn set_animations_enabled(value: bool) {
        ANIMATIONS_ENABLED.with(|flag| flag.set(value));
    }
}
