//! Range family under the real Fluent styles (CTRL-02): the ported Uno rows that load a
//! ProgressBar or Slider with its default template from the embedded corpus.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressBar/ProgressBar.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Slider_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TickBar_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Slider.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Slider.ThumbAtMaximum_12401.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::range::{ProgressBar, Slider};
use uno_element::scrolling::RangeBase;
use uno_element::{ContentRoot, Control, Grid, VisualStateManager, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTROL_BACKGROUND, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_FRAMEWORKELEMENT_ACTUALWIDTH,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SLIDER_TICKFREQUENCY,
    PROP_SLIDER_TICKPLACEMENT, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::SizeF;

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources, as in
/// every WinUI 3 app's `App.xaml`.
struct Window {
    _queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl Window {
    fn new(width: f32, height: f32) -> Window {
        let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
        let resources = Application::resources();
        if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
            ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
        }
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(SizeF { width, height });
        root.set_rasterization_scale(1.0);
        Window { _queue: queue, root }
    }

    /// `WindowContent = content`, then layout until idle.
    fn load(&self, content: &Strong<DependencyObject>) {
        self.root.set_root_visual(Some(content.clone())).expect("root visual");
        self.idle();
    }

    fn idle(&self) {
        for _ in 0..3 {
            update_layout(&self.root).expect("layout");
            self._queue.pump(0).expect("pump");
        }
    }
}

fn fluent_style(key: &str) -> Value {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    ResourceDictionary::lookup(&dictionary, &ResourceKey::string(key), Theme::Light, false)
        .unwrap_or_else(|| panic!("no {key}"))
}

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

/// Uno `When_DefaultProgressBarStyle_Then_Default_Template_Applies`: WinUI's keyed
/// `DefaultProgressBarStyle` is empty, so the implicit Fluent template still applies and a
/// half-full 200 px bar sizes its determinate indicator to 100 px.
#[test]
fn when_default_progress_bar_style_then_default_template_applies() {
    let window = Window::new(400.0, 400.0);
    let bar = ProgressBar::create();
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    RangeBase::set_maximum(&bar, 100.0).expect("Maximum");
    RangeBase::set_value(&bar, 50.0).expect("Value");
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), fluent_style("DefaultProgressBarStyle")).expect("Style");
    window.load(&host(&bar, None, None));

    let indicator = Control::get_template_child(&bar, "DeterminateProgressBarIndicator").expect("indicator");
    assert!((f64_of(&indicator, PROP_FRAMEWORKELEMENT_WIDTH) - 100.0).abs() < 0.01);
}

// ---- Slider -----------------------------------------------------------------------------------

fn host(child: &Strong<DependencyObject>, width: Option<f64>, height: Option<f64>) -> Strong<DependencyObject> {
    let grid = Grid::create();
    for (property, value) in [(PROP_FRAMEWORKELEMENT_WIDTH, width), (PROP_FRAMEWORKELEMENT_HEIGHT, height)] {
        if let Some(value) = value {
            grid.set_value(PropertyIndex(property), Value::F64(value)).expect("size");
        }
    }
    uno_element::Panel::children(&grid)
        .map(|children| uno_element::UIElementCollection::append(&children, Value::Object(child.clone())))
        .expect("Children")
        .expect("append");
    grid
}

fn part(control: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("{name}"))
}

/// Uno `When_Value_At_Maximum`: at `Value == Maximum` the Fluent thumb still has a size.
#[test]
fn when_value_at_maximum() {
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    RangeBase::set_value(&slider, 100.0).expect("Value");
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(320.0)).expect("Width");
    window.load(&host(&slider, None, None));
    let thumb = Slider::thumb(&slider).expect("thumb");
    assert!(f64_of(&thumb, PROP_FRAMEWORKELEMENT_ACTUALWIDTH) > 0.0);
    assert!(f64_of(&thumb, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT) > 0.0);
}

/// Uno `When_Slider_Constrained_Horizontal`: a zero-width container gives a zero-width decrease
/// rect.
#[test]
fn when_slider_constrained_horizontal() {
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    window.load(&host(&slider, Some(0.0), Some(80.0)));
    assert_eq!(f64_of(&slider, PROP_FRAMEWORKELEMENT_ACTUALWIDTH), 0.0);
    let decrease = part(&slider, "HorizontalDecreaseRect");
    assert_eq!(f64_of(&decrease, PROP_FRAMEWORKELEMENT_WIDTH), 0.0);
    assert_eq!(f64_of(&decrease, PROP_FRAMEWORKELEMENT_ACTUALWIDTH), 0.0);
}

/// Uno `When_Slider_Constrained_Vertical`.
#[test]
fn when_slider_constrained_vertical() {
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    Slider::set_orientation(&slider, 0).expect("Orientation");
    window.load(&host(&slider, Some(80.0), Some(0.0)));
    assert_eq!(f64_of(&slider, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT), 0.0);
    let decrease = part(&slider, "VerticalDecreaseRect");
    assert_eq!(f64_of(&decrease, PROP_FRAMEWORKELEMENT_HEIGHT), 0.0);
    assert_eq!(f64_of(&decrease, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT), 0.0);
}

/// Uno `When_Value_At_Maximum_One_Thumb_Reaches_End_12401`: with a fractional range at its
/// maximum, the decrease rect spans the whole trackable length.
#[test]
fn when_value_at_maximum_one_thumb_reaches_end_12401() {
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    RangeBase::set_maximum(&slider, 1.0).expect("Maximum");
    RangeBase::set_value(&slider, 1.0).expect("Value");
    Slider::set_step_frequency(&slider, 0.01).expect("StepFrequency");
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(320.0)).expect("Width");
    window.load(&host(&slider, None, None));
    let thumb = part(&slider, "HorizontalThumb");
    let decrease = part(&slider, "HorizontalDecreaseRect");
    let expected = f64_of(&slider, PROP_FRAMEWORKELEMENT_ACTUALWIDTH) - f64_of(&thumb, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    assert!(expected > 0.0, "slider wider than its thumb");
    let actual = f64_of(&decrease, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    assert!((actual - expected).abs() <= 1.0, "decrease rect {actual}, expected {expected}");
}

/// The Fluent `CommonStates` and the TickBars under a host's system settings (accent colours
/// resolve): pointer-over changes the thumb's accent background, Disabled the track, and an
/// `Inline` TickPlacement shows the inline TickBar with one tick per `TickFrequency`.
#[test]
fn slider_fluent_states_and_tick_bars() {
    use uno_styling::framework_theming::{FixedSystemSettings, clear_system_settings, install_system_settings};
    install_system_settings(std::sync::Arc::new(FixedSystemSettings::light()));
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(218.0)).expect("Width");
    slider.set_value(PropertyIndex(PROP_SLIDER_TICKFREQUENCY), Value::F64(25.0)).expect("TickFrequency");
    slider.set_value(PropertyIndex(PROP_SLIDER_TICKPLACEMENT), Value::Enum(4)).expect("TickPlacement Inline");
    window.load(&host(&slider, None, None));
    let thumb = part(&slider, "HorizontalThumb");
    let background = || thumb.get_value(PropertyIndex(PROP_CONTROL_BACKGROUND));
    let normal = background();
    assert!(matches!(normal, Value::Object(_)), "SliderThumbBackground resolves with an accent colour");
    assert!(VisualStateManager::go_to_state(&slider, "PointerOver", false));
    // AccentFillColorSecondaryBrush shares the accent colour at a lower opacity: compare brushes.
    let (Value::Object(normal), Value::Object(over)) = (&normal, &background()) else { panic!("brushes") };
    assert!(!normal.ptr_eq(over), "PointerOver animates the thumb background to another brush");
    assert_eq!(brush_color(&Value::Object(over.clone())), brush_color(&Value::Object(normal.clone())));

    let tick_bar = part(&slider, "HorizontalInlineTickBar");
    assert_eq!(tick_bar.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0));
    assert_eq!(part(&slider, "TopTickBar").get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1));
    // 0..100 by 25: four intervals over a 200 px visual range (50 px apart) and the first tick.
    let ticks = uno_element::Panel::children(&tick_bar).map(|children| uno_element::UIElementCollection::size(&children));
    assert_eq!(ticks, Some(5));
    clear_system_settings();
}

fn brush_color(value: &Value) -> Option<uno_types::Color> {
    match value {
        Value::Object(brush) => uno_props::SolidColorBrush::color(brush),
        _ => None,
    }
}

/// Uno `When_Slider_Tooltip_Opens_After_Dynamic_Theme_Switch_Foreground_Matches_Theme`
/// (Given_ElementTheme.cs): the Slider's default thumb ToolTip takes its Fluent foreground from
/// the theme of the element it opens for, before and after a dynamic theme switch.
#[test]
fn when_slider_tooltip_opens_after_dynamic_theme_switch_foreground_matches_theme() {
    use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_BORDER_CHILD, PROP_CONTROL_FOREGROUND, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_TEXTBLOCK_FOREGROUND};
    let window = Window::new(800.0, 600.0);
    let slider = Slider::create();
    RangeBase::set_value(&slider, 50.0).expect("Value");
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(300.0)).expect("Width");
    let container = uno_element::Border::create();
    container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(1)).expect("Light");
    container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(400.0)).expect("Width");
    container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(200.0)).expect("Height");
    container
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(uno_props::SolidColorBrush::from_string("#FFFFFFFF").expect("brush")))
        .expect("Background");
    container.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(slider.clone())).expect("Child");
    window.load(&container);

    let thumb = part(&slider, "HorizontalThumb");
    let tooltip = uno_element::tool_tip_service::get_actual_tool_tip(&thumb).expect("Slider thumb should have a ToolTip");
    let average = |value: Value| {
        let color = brush_color(&value).expect("a SolidColorBrush");
        (u32::from(color.r) + u32::from(color.g) + u32::from(color.b)) / 3
    };

    uno_element::ToolTip::set_is_open(&tooltip, true).expect("open");
    window.idle();
    let light = average(tooltip.get_value(PropertyIndex(PROP_CONTROL_FOREGROUND)));
    assert!(light < 100, "Light theme ToolTip foreground is dark: {light}");
    uno_element::ToolTip::set_is_open(&tooltip, false).expect("close");
    window.idle();

    container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(2)).expect("Dark");
    window.idle();
    uno_element::ToolTip::set_is_open(&tooltip, true).expect("reopen");
    window.idle();
    let dark = average(tooltip.get_value(PropertyIndex(PROP_CONTROL_FOREGROUND)));
    assert!(dark > 200, "Dark theme ToolTip foreground is light: {dark}");
    let Value::Object(text_block) = uno_element::ContentControl::content(&tooltip) else { panic!("TextBlock content") };
    let text = average(text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)));
    assert!(text > 200, "the TextBlock inherits the light foreground: {text}");
    uno_element::ToolTip::set_is_open(&tooltip, false).expect("close");
}

/// The Fluent Slider template's thumbs use `{StaticResource SliderThumbStyle}`, defined in the
/// template root Grid's `Resources` (Slider_themeresources.xaml). The template-scope lookup
/// finds it, so the thumb gets that style's template (the `-2` margin outer Border with
/// `SliderThumbCornerRadius` 10 around the `SliderInnerThumb` Ellipse) and BorderThickness 1,
/// not the generic Thumb style.
#[test]
fn fluent_slider_thumb_uses_slider_thumb_style() {
    use uno_meta::tables::{PROP_BORDER_CORNERRADIUS, PROP_CONTROL_BORDERTHICKNESS};
    use uno_props::StructValue;
    use uno_types::{CornerRadius, Thickness};
    let _ = uno_xaml::take_deferred_errors();
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    window.load(&host(&slider, None, None));
    let unresolved: Vec<String> = uno_xaml::take_deferred_errors()
        .iter()
        .map(ToString::to_string)
        .filter(|error| error.contains("SliderThumbStyle"))
        .collect();
    assert!(unresolved.is_empty(), "SliderThumbStyle resolves: {unresolved:?}");

    let thumb = part(&slider, "HorizontalThumb");
    assert!(matches!(thumb.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE)), Value::Object(_)), "Style set");
    assert_eq!(
        thumb.get_value(PropertyIndex(PROP_CONTROL_BORDERTHICKNESS)),
        Value::Struct(StructValue::Thickness(Thickness { left: 1.0, top: 1.0, right: 1.0, bottom: 1.0 })),
        "SliderThumbStyle BorderThickness"
    );
    assert!(Control::get_template_child(&thumb, "SliderInnerThumb").is_some(), "SliderThumbStyle template");
    let outer = Control::template_root(&thumb).expect("thumb template root");
    assert_eq!(
        outer.get_value(PropertyIndex(PROP_BORDER_CORNERRADIUS)),
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 10.0,
            top_right: 10.0,
            bottom_right: 10.0,
            bottom_left: 10.0
        })),
        "SliderThumbCornerRadius"
    );
}
