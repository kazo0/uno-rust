//! ScrollBar (CTRL-01, CTRL-04, LAYT-05): template parts, thumb dragging, track clicks, small-change
//! buttons, indicator modes and conscious states, driven through `window_input` and the pump
//! clock, with the ported Uno `Given_ScrollBar` rows.
//!
//! The ScrollBar template here is a code-built copy of the Fluent one (the part names, the
//! row/column layout, the RepeatButton intervals and the state groups of
//! `ScrollBar_themeresources.xaml`): uno-element cannot load the Fluent corpus. The real Fluent
//! style is exercised by `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollBar_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_ScrollBar.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::{RangeBase, RepeatButton, ScrollBar, ScrollEventArgs, ScrollEventType, Thumb};
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, Control, ControlTemplate, EventIndex, Grid, RoutedEventArgs,
    RowDefinition, RowDefinitionCollection, TemplateContext, TemplateFactory, UIElement, VisualState, VisualStateGroup,
    VisualStateManager, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_SCROLLBAR_SCROLL, PROP_BORDER_BACKGROUND, PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_BACKGROUND,
    PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN, PROP_GRID_ROW, PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_SMALLCHANGE,
    PROP_REPEATBUTTON_INTERVAL, PROP_ROWDEFINITION_HEIGHT, PROP_SCROLLBAR_INDICATORMODE, PROP_SCROLLBAR_ORIENTATION,
    PROP_SCROLLBAR_VIEWPORTSIZE, PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_VISIBILITY,
    TYPE_REPEATBUTTON, TYPE_SCROLLBAR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, SizeF};

const TS: u64 = 1_000_000;
/// `ScrollBarSize` (ScrollBar_themeresources.xaml:181).
const SCROLL_BAR_SIZE: f64 = 12.0;
/// `ScrollBarVerticalThumbMinHeight` / `ScrollBarHorizontalThumbMinWidth` (:182, :184).
const THUMB_MIN_LENGTH: f64 = 30.0;
/// `ScrollingIndicatorMode.MouseIndicator`.
const MOUSE_INDICATOR: i64 = 2;

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags)
}

fn touch(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 7, PointerDeviceKind::Touch, x, y, TS).with_flags(flags)
}

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

fn brush(color: &str) -> Value {
    Value::Object(SolidColorBrush::from_string(color).expect("brush"))
}

// ---------------------------------------------------------------------------------------------
// The code-built copy of the Fluent ScrollBar template.

fn state_setter(target: &str, value: Value) -> Strong<DependencyObject> {
    let setter = uno_styling::Setter::create();
    uno_styling::Setter::set_target(&setter, Some(Value::Str(target.into()))).expect("Target");
    uno_styling::Setter::set_value(&setter, value).expect("Value");
    setter
}

fn group(name: &str, states: &[(&str, Vec<Strong<DependencyObject>>)]) -> Strong<DependencyObject> {
    let group = VisualStateGroup::create_named(name);
    for (state_name, setters) in states {
        let state = VisualState::create_named(state_name);
        for setter in setters {
            VisualState::add_setter(&state, setter).expect("state setter");
        }
        VisualStateGroup::add_state(&group, &state).expect(state_name);
    }
    group
}

/// The `RepeatButtonTemplate` / `*IncrementTemplate` of the Fluent style: a hit-testable root.
fn repeat_button_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    root.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), brush("#01000000")).expect("Background");
    VisualStateManager::set_visual_state_groups(&root, &[group("CommonStates", &[("Normal", vec![])])])
        .expect("groups");
    root
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn length(value: f64, unit: GridUnitType) -> Value {
    Value::Struct(StructValue::GridLength(GridLength { value, unit }))
}

/// One `Horizontal*`/`Vertical*` root with its five cells (ScrollBar_themeresources.xaml:673-716).
fn axis_root(cx: &mut TemplateContext, prefix: &str, horizontal: bool) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = Grid::create();
    cx.register_name(&format!("{prefix}Root"), &root).expect("register root");
    set(&root, PROP_UIELEMENT_ISHITTESTVISIBLE, Value::Bool(false));
    for unit in [GridUnitType::Auto, GridUnitType::Auto, GridUnitType::Auto, GridUnitType::Star, GridUnitType::Auto] {
        if horizontal {
            let column = ColumnDefinition::create();
            set(&column, PROP_COLUMNDEFINITION_WIDTH, length(1.0, unit));
            ColumnDefinitionCollection::append(&Grid::column_definitions(&root), Value::Object(column)).expect("column");
        } else {
            let row = RowDefinition::create();
            set(&row, PROP_ROWDEFINITION_HEIGHT, length(1.0, unit));
            RowDefinitionCollection::append(&Grid::row_definitions(&root), Value::Object(row)).expect("row");
        }
    }
    let cell = if horizontal { PROP_GRID_COLUMN } else { PROP_GRID_ROW };
    let (along, across) = if horizontal {
        (PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_MINHEIGHT)
    } else {
        (PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH)
    };
    let button_template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_REPEATBUTTON),
        TemplateFactory::new(repeat_button_template),
    );
    for (index, name) in ["SmallDecrease", "LargeDecrease", "Thumb", "LargeIncrease", "SmallIncrease"].into_iter().enumerate() {
        let element = if name == "Thumb" {
            let element = Thumb::create();
            // The Fluent thumb background is `ScrollBarPanningThumbBackground`; a local brush
            // keeps it hit-testable here.
            set(&element, PROP_CONTROL_BACKGROUND, brush("#FF808080"));
            set(
                &element,
                if horizontal { PROP_FRAMEWORKELEMENT_MINWIDTH } else { PROP_FRAMEWORKELEMENT_MINHEIGHT },
                Value::F64(THUMB_MIN_LENGTH),
            );
            element
        } else {
            let element = RepeatButton::create();
            Control::set_template(&element, Some(&button_template)).expect("Template");
            set(&element, PROP_REPEATBUTTON_INTERVAL, Value::I32(50));
            match name {
                "SmallDecrease" | "SmallIncrease" => {
                    set(&element, along, Value::F64(SCROLL_BAR_SIZE));
                    set(&element, across, Value::F64(SCROLL_BAR_SIZE));
                }
                "LargeDecrease" => set(&element, along, Value::F64(0.0)),
                _ => {}
            }
            element
        };
        set(&element, cell, Value::I32(index as i32));
        cx.register_name(&format!("{prefix}{name}"), &element).expect("register part");
        support::append_child(&root, &element);
    }

    let panning_root = Grid::create();
    cx.register_name(&format!("{prefix}PanningRoot"), &panning_root).expect("register panning root");
    set(&panning_root, PROP_UIELEMENT_VISIBILITY, Value::Enum(1));
    set(&panning_root, PROP_UIELEMENT_OPACITY, Value::F64(0.0));
    let panning_thumb = Border::create();
    cx.register_name(&format!("{prefix}PanningThumb"), &panning_thumb).expect("register panning thumb");
    set(&panning_thumb, PROP_BORDER_BACKGROUND, brush("#FF808080"));
    if horizontal {
        set(&panning_thumb, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
        set(&panning_thumb, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(2.0));
        set(&panning_thumb, PROP_FRAMEWORKELEMENT_MINWIDTH, Value::F64(32.0));
    } else {
        set(&panning_thumb, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
        set(&panning_thumb, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(2.0));
        set(&panning_thumb, PROP_FRAMEWORKELEMENT_MINHEIGHT, Value::F64(32.0));
    }
    support::append_child(&panning_root, &panning_thumb);
    (root, panning_root)
}

/// The ScrollBar `ControlTemplate` (ScrollBar_themeresources.xaml:211-718), without brushes and
/// storyboards: the state groups keep their names and their setters on the parts' visibility,
/// hit-testability and opacity.
fn scroll_bar_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("Root", &root).expect("register Root");
    let common = group(
        "CommonStates",
        &[("Normal", vec![]), ("Disabled", vec![state_setter("Root.Opacity", Value::F64(0.5))])],
    );
    let indicators = group(
        "ScrollingIndicatorStates",
        &[
            (
                "TouchIndicator",
                vec![
                    state_setter("HorizontalRoot.Visibility", Value::Enum(1)),
                    state_setter("VerticalRoot.Visibility", Value::Enum(1)),
                    state_setter("HorizontalPanningRoot.Opacity", Value::F64(1.0)),
                    state_setter("VerticalPanningRoot.Opacity", Value::F64(1.0)),
                ],
            ),
            (
                "MouseIndicator",
                vec![
                    state_setter("HorizontalPanningRoot.Visibility", Value::Enum(1)),
                    state_setter("VerticalPanningRoot.Visibility", Value::Enum(1)),
                    state_setter("HorizontalRoot.IsHitTestVisible", Value::Bool(true)),
                    state_setter("VerticalRoot.IsHitTestVisible", Value::Bool(true)),
                ],
            ),
            ("NoIndicator", vec![]),
        ],
    );
    let conscious = group(
        "ConsciousStates",
        &[("Collapsed", vec![]), ("Expanded", vec![]), ("ExpandedWithoutAnimation", vec![]), ("CollapsedWithoutAnimation", vec![])],
    );
    VisualStateManager::set_visual_state_groups(&root, &[common, indicators, conscious]).expect("groups");
    for (prefix, horizontal) in [("Horizontal", true), ("Vertical", false)] {
        let (axis, panning) = axis_root(cx, prefix, horizontal);
        support::append_child(&root, &axis);
        support::append_child(&root, &panning);
    }
    root
}

/// A ScrollBar 0..100 with ViewportSize 10, `IndicatorMode=MouseIndicator`, laid out in a
/// 300x300 root at the origin: vertical 24x200, horizontal 200x24.
fn laid_out(horizontal: bool) -> (support::TestRoot, Strong<DependencyObject>) {
    let scroll_bar = ScrollBar::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLBAR), TemplateFactory::new(scroll_bar_template));
    Control::set_template(&scroll_bar, Some(&template)).expect("Template");
    set(&scroll_bar, PROP_SCROLLBAR_ORIENTATION, Value::Enum(i64::from(horizontal)));
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(MOUSE_INDICATOR));
    set(&scroll_bar, PROP_RANGEBASE_MAXIMUM, Value::F64(100.0));
    set(&scroll_bar, PROP_SCROLLBAR_VIEWPORTSIZE, Value::F64(10.0));
    let (width, height) = if horizontal { (200.0, 24.0) } else { (24.0, 200.0) };
    support::set_f64(&scroll_bar, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&scroll_bar, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&scroll_bar, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&scroll_bar, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let root = support::TestRoot::new(SizeF { width: 300.0, height: 300.0 }, 1.0);
    let host = Grid::create();
    support::append_child(&host, &scroll_bar);
    root.set_content(&host);
    root.layout().expect("layout");
    UIElement::add_handler(&scroll_bar, EventIndex(EVENT_SCROLLBAR_SCROLL), record_scroll, std::ptr::null_mut(), None, false);
    take_scrolls();
    (root, scroll_bar)
}

thread_local! {
    static SCROLLS: RefCell<Vec<ScrollEventArgs>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_scroll(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(scroll) = args.payload::<ScrollEventArgs>() {
        SCROLLS.with(|scrolls| scrolls.borrow_mut().push(*scroll));
    }
}

fn take_scrolls() -> Vec<ScrollEventArgs> {
    SCROLLS.with(|scrolls| std::mem::take(&mut *scrolls.borrow_mut()))
}

fn scroll_types() -> Vec<ScrollEventType> {
    take_scrolls().into_iter().map(|scroll| scroll.scroll_event_type).collect()
}

fn template_part(scroll_bar: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(scroll_bar, name).unwrap_or_else(|| panic!("{name} part"))
}

fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(control)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

fn actual_height(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALHEIGHT)) {
        Value::F64(value) => value,
        _ => f64::NAN,
    }
}

/// The vertical track minus the two 12 px small-change buttons.
const VERTICAL_TRACK: f64 = 200.0 - 2.0 * SCROLL_BAR_SIZE;

// ---------------------------------------------------------------------------------------------
// Parts and thumb dragging

#[test]
fn tracer_dragging_the_vertical_thumb_changes_value_and_raises_thumb_track() {
    let (root, scroll_bar) = laid_out(false);
    let thumb = template_part(&scroll_bar, "VerticalThumb");
    // ConvertViewportSizeToDisplayUnits: 176 * 10 / 110 = 16, below the thumb's MinHeight 30.
    assert_eq!(actual_height(&thumb), THUMB_MIN_LENGTH, "the thumb is sized from ViewportSize and MinHeight");
    assert_eq!(current_state(&scroll_bar, "ScrollingIndicatorStates").as_deref(), Some("MouseIndicator"));

    // The thumb sits below the 12 px small-decrease button: drag it down 50 px.
    send(&root, mouse(InputKind::PointerMove, 12.0, 27.0, false));
    send(&root, mouse(InputKind::PointerDown, 12.0, 27.0, true));
    assert!(ScrollBar::is_dragging(&scroll_bar), "the press started a thumb drag");
    send(&root, mouse(InputKind::PointerMove, 12.0, 77.0, true));
    let expected = 50.0 / (VERTICAL_TRACK - THUMB_MIN_LENGTH) * 100.0;
    assert!((RangeBase::value(&scroll_bar) - expected).abs() < 1e-9, "Value {} != {expected}", RangeBase::value(&scroll_bar));
    send(&root, mouse(InputKind::PointerUp, 12.0, 77.0, false));
    assert!(!ScrollBar::is_dragging(&scroll_bar));

    let scrolls = take_scrolls();
    assert_eq!(
        scrolls.iter().map(|scroll| scroll.scroll_event_type).collect::<Vec<_>>(),
        [ScrollEventType::ThumbTrack, ScrollEventType::EndScroll]
    );
    assert!((scrolls[0].new_value - expected).abs() < 1e-9, "Scroll.NewValue is the new Value");

    // UpdateTrackLayout moved the thumb: LargeDecrease grew to multiplier * (176 - 30).
    root.layout().expect("layout");
    let large_decrease = template_part(&scroll_bar, "VerticalLargeDecrease");
    assert!((actual_height(&large_decrease) - (expected / 100.0 * (VERTICAL_TRACK - THUMB_MIN_LENGTH)).round()).abs() <= 1.0);
}

#[test]
fn horizontal_orientation_swaps_the_roots_and_drags_along_x() {
    let (root, scroll_bar) = laid_out(true);
    let visibility = |name: &str| template_part(&scroll_bar, name).get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY));
    assert_eq!(visibility("HorizontalRoot"), Value::Enum(0));
    assert_eq!(visibility("VerticalRoot"), Value::Enum(1));
    send(&root, mouse(InputKind::PointerDown, 27.0, 12.0, true));
    send(&root, mouse(InputKind::PointerMove, 57.0, 40.0, true));
    send(&root, mouse(InputKind::PointerUp, 57.0, 40.0, false));
    let expected = 30.0 / (VERTICAL_TRACK - THUMB_MIN_LENGTH) * 100.0;
    assert!((RangeBase::value(&scroll_bar) - expected).abs() < 1e-9, "only the horizontal change counts");
    assert_eq!(scroll_types(), [ScrollEventType::ThumbTrack, ScrollEventType::EndScroll]);

    // Switching back shows the vertical root.
    set(&scroll_bar, PROP_SCROLLBAR_ORIENTATION, Value::Enum(0));
    assert_eq!(visibility("HorizontalRoot"), Value::Enum(1));
    assert_eq!(visibility("VerticalRoot"), Value::Enum(0));
}

#[test]
fn viewport_size_sizes_the_thumb_and_an_oversized_thumb_is_collapsed() {
    let (root, scroll_bar) = laid_out(false);
    let thumb = template_part(&scroll_bar, "VerticalThumb");
    // ScrollBar_Partial.cpp has no ViewportSize case in OnPropertyChanged2: the new size applies
    // on the next UpdateTrackLayout (a Value, range, orientation or size change).
    set(&scroll_bar, PROP_SCROLLBAR_VIEWPORTSIZE, Value::F64(100.0));
    root.layout().expect("layout");
    assert_eq!(actual_height(&thumb), THUMB_MIN_LENGTH, "a ViewportSize change alone relayouts nothing");
    // 176 * 100 / 200 = 88 px.
    RangeBase::set_value(&scroll_bar, 10.0).expect("Value");
    root.layout().expect("layout");
    assert_eq!(actual_height(&thumb), 88.0);
    // Minimum == Maximum: nothing to scroll, every thumb collapses.
    set(&scroll_bar, PROP_RANGEBASE_MAXIMUM, Value::F64(0.0));
    root.layout().expect("layout");
    assert_eq!(thumb.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1));
    assert_eq!(
        template_part(&scroll_bar, "VerticalPanningThumb").get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1)
    );
}

#[test]
fn a_template_without_parts_degrades_without_panicking() {
    // T-07-23: an app template with none of the parts disables the features.
    let scroll_bar = ScrollBar::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLBAR), TemplateFactory::new(|_cx| Grid::create()));
    Control::set_template(&scroll_bar, Some(&template)).expect("Template");
    support::set_f64(&scroll_bar, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let root = support::TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    root.set_content(&scroll_bar);
    root.layout().expect("layout");
    set(&scroll_bar, PROP_RANGEBASE_MAXIMUM, Value::F64(10.0));
    RangeBase::set_value(&scroll_bar, 5.0).expect("Value");
    assert_eq!(RangeBase::value(&scroll_bar), 5.0);
    assert!(!ScrollBar::is_dragging(&scroll_bar));
    assert!(ScrollBar::element_vertical_template(&scroll_bar).is_none());
}

/// `When_Touch_Drags_Thumb_Without_OptIn_Then_Value_Is_Unchanged`: WinUI has the ScrollBar parts
/// ignore touch (`put_IgnoreTouchInput(TRUE)`, :365-465), so a finger drag on the thumb does not
/// move the ScrollBar.
#[test]
fn when_touch_drags_thumb_without_opt_in_then_value_is_unchanged() {
    let (root, scroll_bar) = laid_out(false);
    send(&root, touch(InputKind::PointerDown, 12.0, 27.0, true));
    send(&root, touch(InputKind::PointerMove, 12.0, 77.0, true));
    send(&root, touch(InputKind::PointerUp, 12.0, 77.0, false));
    assert_eq!(RangeBase::value(&scroll_bar), 0.0);
    assert!(take_scrolls().is_empty());
}

// ---------------------------------------------------------------------------------------------
// Track clicks, small-change buttons, indicator modes and conscious states

const MS: u64 = 1_000_000;

#[test]
fn small_change_buttons_step_value_and_repeat_on_pump_time() {
    let (root, scroll_bar) = laid_out(false);
    set(&scroll_bar, PROP_RANGEBASE_SMALLCHANGE, Value::F64(1.0));
    root.pump_at(0);
    // SmallDecrease at the Minimum changes nothing and raises nothing (:1133-1138).
    send(&root, mouse(InputKind::PointerDown, 12.0, 6.0, true));
    send(&root, mouse(InputKind::PointerUp, 12.0, 6.0, false));
    assert_eq!(RangeBase::value(&scroll_bar), 0.0);
    assert!(take_scrolls().is_empty());

    // SmallIncrease (the 12 px button at the bottom): ClickMode.Press clicks on the press, then
    // RepeatButton repeats after Delay (500 ms) every Interval (50 ms, the Fluent template's).
    send(&root, mouse(InputKind::PointerMove, 12.0, 194.0, false));
    send(&root, mouse(InputKind::PointerDown, 12.0, 194.0, true));
    assert_eq!(RangeBase::value(&scroll_bar), 1.0);
    for ms in 1..=600 {
        root.pump_at(ms * MS);
    }
    send(&root, mouse(InputKind::PointerUp, 12.0, 194.0, false));
    // Repeats at 500, 550 and 600 ms.
    assert_eq!(RangeBase::value(&scroll_bar), 4.0);
    assert_eq!(scroll_types(), [ScrollEventType::SmallIncrement; 4]);
    let scrolls_new_value = RangeBase::value(&scroll_bar);

    send(&root, mouse(InputKind::PointerDown, 12.0, 6.0, true));
    send(&root, mouse(InputKind::PointerUp, 12.0, 6.0, false));
    assert_eq!(RangeBase::value(&scroll_bar), scrolls_new_value - 1.0);
    let scrolls = take_scrolls();
    assert_eq!(scrolls.len(), 1);
    assert_eq!(scrolls[0], ScrollEventArgs { scroll_event_type: ScrollEventType::SmallDecrement, new_value: 3.0 });
}

#[test]
fn track_clicks_page_by_large_change_and_clamp_at_the_range() {
    let (root, scroll_bar) = laid_out(false);
    set(&scroll_bar, uno_meta::tables::PROP_RANGEBASE_LARGECHANGE, Value::F64(40.0));
    // Below the thumb (y 12..42) is VerticalLargeIncrease.
    send(&root, mouse(InputKind::PointerDown, 12.0, 150.0, true));
    send(&root, mouse(InputKind::PointerUp, 12.0, 150.0, false));
    assert_eq!(RangeBase::value(&scroll_bar), 40.0);
    root.layout().expect("layout");
    // The thumb moved: above it is now VerticalLargeDecrease (12 + 0.4 * 146 = 70.4).
    send(&root, mouse(InputKind::PointerDown, 12.0, 30.0, true));
    send(&root, mouse(InputKind::PointerUp, 12.0, 30.0, false));
    assert_eq!(RangeBase::value(&scroll_bar), 0.0);
    RangeBase::set_value(&scroll_bar, 80.0).expect("Value");
    root.layout().expect("layout");
    send(&root, mouse(InputKind::PointerDown, 12.0, 185.0, true));
    send(&root, mouse(InputKind::PointerUp, 12.0, 185.0, false));
    assert_eq!(RangeBase::value(&scroll_bar), 100.0, "LargeIncrement clamps at Maximum (:1211)");
    assert_eq!(
        scroll_types(),
        [ScrollEventType::LargeIncrement, ScrollEventType::LargeDecrement, ScrollEventType::LargeIncrement]
    );
}

#[test]
fn indicator_mode_selects_the_scrolling_indicator_state() {
    let (_root, scroll_bar) = laid_out(false);
    let indicator = || current_state(&scroll_bar, "ScrollingIndicatorStates");
    assert_eq!(indicator().as_deref(), Some("MouseIndicator"));
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(1));
    assert_eq!(indicator().as_deref(), Some("TouchIndicator"));
    assert_eq!(
        template_part(&scroll_bar, "VerticalRoot").get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1),
        "the TouchIndicator setters collapse the mouse root"
    );
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(0));
    assert_eq!(indicator().as_deref(), Some("NoIndicator"));

    // Without auto-hiding scrollbars the mouse indicator always shows (:722).
    ScrollBar::set_auto_hide_scroll_bars(false);
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(1));
    assert_eq!(indicator().as_deref(), Some("MouseIndicator"));
    ScrollBar::set_auto_hide_scroll_bars(true);

    // BlockIndicatorFromShowing forces NoIndicator until the next state change after the reset.
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(MOUSE_INDICATOR));
    ScrollBar::block_indicator_from_showing(&scroll_bar);
    assert_eq!(indicator().as_deref(), Some("NoIndicator"));
    ScrollBar::reset_block_indicator_from_showing(&scroll_bar);
    assert_eq!(indicator().as_deref(), Some("NoIndicator"), "the reset does not change the state");
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(1));
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(MOUSE_INDICATOR));
    assert_eq!(indicator().as_deref(), Some("MouseIndicator"));
}

#[test]
fn pointer_over_expands_and_disabling_collapses() {
    let (root, scroll_bar) = laid_out(false);
    let conscious = || current_state(&scroll_bar, "ConsciousStates");
    assert_eq!(conscious().as_deref(), Some("Collapsed"));
    send(&root, mouse(InputKind::PointerMove, 12.0, 150.0, false));
    assert_eq!(conscious().as_deref(), Some("Expanded"));
    assert_eq!(current_state(&scroll_bar, "CommonStates").as_deref(), Some("Normal"), "no PointerOver state: Normal");
    send(&root, mouse(InputKind::PointerMove, 200.0, 150.0, false));
    assert_eq!(conscious().as_deref(), Some("Collapsed"));

    // With animations off, the *WithoutAnimation states (:756-777).
    ScrollBar::set_animations_enabled(false);
    send(&root, mouse(InputKind::PointerMove, 12.0, 150.0, false));
    assert_eq!(conscious().as_deref(), Some("ExpandedWithoutAnimation"));
    send(&root, mouse(InputKind::PointerMove, 200.0, 150.0, false));
    assert_eq!(conscious().as_deref(), Some("CollapsedWithoutAnimation"));
    ScrollBar::set_animations_enabled(true);

    // Not auto-hiding: Expanded while enabled, Collapsed when disabled (:746-749).
    ScrollBar::set_auto_hide_scroll_bars(false);
    set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(0));
    assert_eq!(conscious().as_deref(), Some("Expanded"));
    set(&scroll_bar, uno_meta::tables::PROP_CONTROL_ISENABLED, Value::Bool(false));
    assert_eq!(current_state(&scroll_bar, "CommonStates").as_deref(), Some("Disabled"));
    assert_eq!(conscious().as_deref(), Some("Collapsed"));
    ScrollBar::set_auto_hide_scroll_bars(true);
}

#[test]
fn leaving_during_a_thumb_drag_keeps_the_expanded_state() {
    let (root, scroll_bar) = laid_out(false);
    send(&root, mouse(InputKind::PointerMove, 12.0, 27.0, false));
    send(&root, mouse(InputKind::PointerDown, 12.0, 27.0, true));
    assert_eq!(current_state(&scroll_bar, "ConsciousStates").as_deref(), Some("Expanded"));
    // The thumb holds the capture; an exit while dragging does not update the states (:557).
    send(&root, mouse(InputKind::PointerMove, 200.0, 60.0, true));
    assert_eq!(current_state(&scroll_bar, "ConsciousStates").as_deref(), Some("Expanded"));
    send(&root, mouse(InputKind::PointerUp, 200.0, 60.0, false));
    assert!(RangeBase::value(&scroll_bar) > 0.0);
}

// ---------------------------------------------------------------------------------------------
// ScrollBarAutomationPeer and the ported Given_ScrollBar rows

use uno_element::automation::uia_pattern_provider::{self as patterns, PATTERN_INVOKE, PATTERN_RANGE_VALUE};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::scrolling::{RangeBaseAutomationPeer, RangeBaseValueChangedEventArgs};

fn peer_of(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_peer_for_element(element).expect("the control creates its peer")
}

#[test]
fn scroll_bar_automation_peer_reports_scroll_bar_and_orientation() {
    let (_root, scroll_bar) = laid_out(false);
    let peer = peer_of(&scroll_bar);
    assert!(RangeBaseAutomationPeer::is_range_base_peer(&peer), "ScrollBarAutomationPeer derives from RangeBaseAutomationPeer");
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("ScrollBar".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(14), "AutomationControlType.ScrollBar");
    assert_eq!(AutomationPeer::get_orientation(&peer), Ok(2), "AutomationOrientation.Vertical");
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Vertical".to_owned()), "UIA_SCROLLBAR_VERTICAL");
    assert_eq!(AutomationPeer::is_content_element(&peer), Ok(false));
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(true));
    let point = AutomationPeer::get_clickable_point(&peer).expect("GetClickablePoint");
    assert!(point.x.is_nan() && point.y.is_nan());
    let range = AutomationPeer::get_pattern(&peer, PATTERN_RANGE_VALUE).expect("GetPattern").expect("RangeValue");
    patterns::range_value::set_value(&range, 25.0).expect("SetValue");
    assert_eq!(RangeBase::value(&scroll_bar), 25.0);

    set(&scroll_bar, PROP_SCROLLBAR_ORIENTATION, Value::Enum(1));
    assert_eq!(AutomationPeer::get_orientation(&peer), Ok(1), "AutomationOrientation.Horizontal");
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Horizontal".to_owned()));

    // The parts get the UIA_SCROLLBAR_* names; the walk reaches the visible root's buttons only.
    assert_eq!(
        AutomationPeer::get_name(&peer_of(&template_part(&scroll_bar, "VerticalSmallIncrease"))),
        Ok("Vertical Small Increase".to_owned())
    );
    let names: Vec<String> = AutomationPeer::get_children(&peer)
        .expect("children")
        .iter()
        .map(|child| AutomationPeer::get_name(child).expect("name"))
        .collect();
    assert!(names.contains(&"Horizontal Large Increase".to_owned()), "{names:?}");
    assert!(!names.iter().any(|name| name.starts_with("Vertical")), "the collapsed VerticalRoot is skipped: {names:?}");
}

thread_local! {
    static VALUE_CHANGES: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_value_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(change) = args.payload::<RangeBaseValueChangedEventArgs>() {
        VALUE_CHANGES.with(|changes| changes.borrow_mut().push(change.new_value));
    }
}

#[test]
fn when_value_changed() {
    let scroll_bar = ScrollBar::create();
    set(&scroll_bar, PROP_RANGEBASE_MAXIMUM, Value::F64(30.0));
    UIElement::add_handler(
        &scroll_bar,
        EventIndex(uno_meta::tables::EVENT_RANGEBASE_VALUECHANGED),
        record_value_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    RangeBase::set_value(&scroll_bar, 22.0).expect("Value");
    assert_eq!(VALUE_CHANGES.with(|changes| changes.take()), [22.0], "ValueChanged once with NewValue 22");
}

/// `When_Track_Shorter_Than_Panning_Thumb_MinSize_Then_Layout_Settles`: the mouse thumb fits but
/// the panning thumb does not, so UpdateIndicatorLengths shows the mouse thumb and then hides
/// every thumb again; an auto-sized bar must settle instead of resizing on every pass.
#[test]
fn when_track_shorter_than_panning_thumb_min_size_then_layout_settles() {
    for horizontal in [false, true] {
        let scroll_bar = ScrollBar::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLBAR), TemplateFactory::new(scroll_bar_template));
        Control::set_template(&scroll_bar, Some(&template)).expect("Template");
        set(&scroll_bar, PROP_SCROLLBAR_ORIENTATION, Value::Enum(i64::from(horizontal)));
        set(&scroll_bar, PROP_SCROLLBAR_INDICATORMODE, Value::Enum(MOUSE_INDICATOR));
        set(&scroll_bar, PROP_RANGEBASE_MAXIMUM, Value::F64(100.0));
        set(&scroll_bar, PROP_SCROLLBAR_VIEWPORTSIZE, Value::F64(10.0));
        let host = uno_element::StackPanel::create();
        set(&host, uno_meta::tables::PROP_STACKPANEL_ORIENTATION, Value::Enum(i64::from(!horizontal)));
        support::append_child(&host, &scroll_bar);
        let root = support::TestRoot::new(SizeF { width: 300.0, height: 300.0 }, 1.0);
        root.set_content(&host);
        root.layout().expect("layout");

        let (name, min_property) = if horizontal {
            ("HorizontalPanningThumb", PROP_FRAMEWORKELEMENT_MINWIDTH)
        } else {
            ("VerticalPanningThumb", PROP_FRAMEWORKELEMENT_MINHEIGHT)
        };
        let panning_thumb = template_part(&scroll_bar, name);
        set(&panning_thumb, min_property, Value::F64(10000.0));
        UIElement::add_handler(&scroll_bar, EventIndex(uno_meta::tables::EVENT_FRAMEWORKELEMENT_SIZECHANGED), count_size_changed, std::ptr::null_mut(), None, false);
        SIZE_CHANGES.with(|count| count.set(0));

        RangeBase::set_value(&scroll_bar, 50.0).expect("Value");
        root.layout().expect("layout");
        let settled = SIZE_CHANGES.with(std::cell::Cell::get);
        for _ in 0..5 {
            root.layout().expect("layout");
        }
        assert_eq!(SIZE_CHANGES.with(std::cell::Cell::get), settled, "the ScrollBar settles (horizontal: {horizontal})");
        let thumb = template_part(&scroll_bar, if horizontal { "HorizontalThumb" } else { "VerticalThumb" });
        assert_eq!(thumb.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1), "every thumb is hidden");
        assert_eq!(panning_thumb.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1), "every thumb is hidden");
    }
}

thread_local! {
    static SIZE_CHANGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn count_size_changed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    SIZE_CHANGES.with(|count| count.set(count.get() + 1));
}

/// `When_Reloaded_Then_SmallIncrease_Raises_Scroll_Once`: after an unload and reload, one Invoke
/// of the small-increase button moves the Value by one SmallChange and raises one Scroll.
#[test]
fn when_reloaded_then_small_increase_raises_scroll_once() {
    let (root, scroll_bar) = laid_out(false);
    set(&scroll_bar, PROP_RANGEBASE_SMALLCHANGE, Value::F64(1.0));
    let host = uno_element::VisualTreeHelper::get_parent(&scroll_bar).expect("host");
    root.content_root().set_root_visual(None).expect("unload");
    root.pump();
    root.set_content(&host);
    root.layout().expect("reload");
    root.pump();

    let small_increase = template_part(&scroll_bar, "VerticalSmallIncrease");
    let provider = AutomationPeer::get_pattern(&peer_of(&small_increase), PATTERN_INVOKE)
        .expect("GetPattern")
        .expect("Invoke");
    patterns::invoke::invoke(&provider).expect("Invoke");
    assert_eq!(RangeBase::value(&scroll_bar), 1.0, "one click moves the Value by one SmallChange");
    assert_eq!(scroll_types(), [ScrollEventType::SmallIncrement], "one click raises exactly one Scroll");
}
