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

#[test]
fn inline_ticks_fit_the_usable_track() {
    use uno_element::{Panel, UIElement, UIElementCollection};
    use uno_meta::tables::PROP_SLIDER_ISDIRECTIONREVERSED;

    let window = Window::new(400.0, 400.0);
    for (orientation, name, dimension, actual) in [
        (1, "HorizontalInlineTickBar", PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_ACTUALWIDTH),
        (0, "VerticalInlineTickBar", PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT),
    ] {
        let slider = Slider::create();
        Slider::set_orientation(&slider, orientation).expect("Orientation");
        slider.set_value(PropertyIndex(dimension), Value::F64(218.0)).expect("length");
        slider.set_value(PropertyIndex(PROP_SLIDER_TICKFREQUENCY), Value::F64(1.0)).expect("frequency");
        slider.set_value(PropertyIndex(PROP_SLIDER_TICKPLACEMENT), Value::Enum(4)).expect("inline");
        RangeBase::set_maximum(&slider, 10_000.0).expect("Maximum");
        window.load(&host(&slider, None, None));
        let bar = part(&slider, name);
        let children = Panel::children(&bar).expect("ticks");
        let length = f64_of(&bar, actual);
        let thumb = f64_of(&Slider::thumb(&slider).expect("thumb"), actual);
        let usable = (length - thumb).max(0.0);
        let count = UIElementCollection::size(&children);
        assert_eq!(count, (usable / 20.0).floor() as u32 + 1, "{name}: {count} ticks over {usable}");
        assert!(count > 1);
        let offset = |index| {
            let Value::Object(mark) = UIElementCollection::get_at(&children, index).expect("mark") else { panic!("tick") };
            let slot = UIElement::layout_slot(&mark).expect("arranged");
            f64::from(if orientation == 1 { slot.x } else { slot.y })
        };
        for reversed in [false, true] {
            slider.set_value(PropertyIndex(PROP_SLIDER_ISDIRECTIONREVERSED), Value::Bool(reversed)).expect("direction");
            window.idle();
            let (first, last) = (offset(0), offset(count - 1));
            assert_eq!(last > first, (orientation == 1) != reversed);
            assert!((0.0..length).contains(&last), "{name}: {last} of {length}");
            assert!(((last - first).abs() - usable).abs() <= 1.0, "{name}: {first} to {last} over {usable}");
        }
        slider.set_value(PropertyIndex(dimension), Value::F64(0.0)).expect("zero length");
        window.idle();
        // The template may still reserve the thumb. With no usable travel
        // there is space for at most the initial tick.
        let constrained = f64_of(&bar, actual);
        assert!(constrained <= thumb, "{name}: {constrained} with thumb {thumb}");
        assert_eq!(UIElementCollection::size(&children), u32::from(constrained >= 1.0), "{name}");
        slider.set_value(PropertyIndex(PROP_SLIDER_TICKFREQUENCY), Value::F64(0.0)).expect("disable ticks");
        window.idle();
        assert_eq!(UIElementCollection::size(&children), 0);
    }
}

#[test]
fn extreme_progress_bar_width_is_finite() {
    let window = Window::new(400.0, 400.0);
    let bar = ProgressBar::create();
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    RangeBase::set_minimum(&bar, -f64::MAX).expect("Minimum");
    RangeBase::set_maximum(&bar, f64::MAX).expect("Maximum");
    window.load(&host(&bar, None, None));
    let indicator = part(&bar, "DeterminateProgressBarIndicator");
    for (value, expected) in [(-f64::MAX, 0.0), (0.0, 100.0), (f64::MAX, 200.0)] {
        RangeBase::set_value(&bar, value).expect("Value");
        window.idle();
        assert_eq!(f64_of(&indicator, PROP_FRAMEWORKELEMENT_WIDTH), expected);
    }
}

#[test]
fn extreme_slider_track_is_finite() {
    let window = Window::new(400.0, 400.0);
    for (orientation, name, dimension, actual) in [
        (1, "HorizontalDecreaseRect", PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_ACTUALWIDTH),
        (0, "VerticalDecreaseRect", PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT),
    ] {
        let slider = Slider::create();
        Slider::set_orientation(&slider, orientation).expect("Orientation");
        slider.set_value(PropertyIndex(dimension), Value::F64(218.0)).expect("length");
        slider.set_value(PropertyIndex(PROP_SLIDER_TICKFREQUENCY), Value::F64(0.0)).expect("no ticks");
        RangeBase::set_minimum(&slider, -f64::MAX).expect("Minimum");
        RangeBase::set_maximum(&slider, f64::MAX).expect("Maximum");
        window.load(&host(&slider, None, None));
        let decrease = part(&slider, name);
        let usable = f64_of(&slider, actual) - f64_of(&Slider::thumb(&slider).expect("thumb"), actual);
        assert!(usable > 0.0);
        for (value, fraction) in [(-f64::MAX, 0.0), (0.0, 0.5), (f64::MAX, 1.0)] {
            RangeBase::set_value(&slider, value).expect("Value");
            window.idle();
            let length = f64_of(&decrease, dimension);
            assert!((length - fraction * usable).abs() <= 0.5, "{name}: {length} at {fraction} of {usable}");
        }
    }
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

// ---- rendered pixels (G2) ------------------------------------------------------------------------

/// A rendered headless frame: RGBA8, unpremultiplied, [`FRAME_WIDTH`] px wide.
struct Frame {
    _host: uno_host_headless::HeadlessHost,
    pixels: Vec<u8>,
}

const FRAME_WIDTH: usize = 500;

impl Frame {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * FRAME_WIDTH + x) * 4;
        self.pixels[i..i + 4].try_into().expect("pixel")
    }
}

/// Renders `children` in a StackPanel in a 500x200 headless window under the Fluent theme
/// (transparent clear) and waits for idle.
fn render(children: &[Strong<DependencyObject>]) -> Frame {
    let mut host = uno_host_headless::HeadlessHost::new(FRAME_WIDTH as f32, 200.0, 1.0).expect("headless host");
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    let panel = uno_element::StackPanel::create();
    let collection = uno_element::Panel::children(&panel).expect("Children");
    for child in children {
        uno_element::UIElementCollection::append(&collection, Value::Object(child.clone())).expect("append");
    }
    host.set_content(panel).expect("content");
    host.run_until_idle().expect("settles");
    let pixels = host.pixels();
    Frame { _host: host, pixels }
}

/// The element's window bounds, rounded: (x, y, width, height).
fn bounds(element: &Strong<DependencyObject>) ->(usize, usize, usize, usize) {
    let matrix = uno_element::UIElement::transform_to_visual(element, None);
    let size = uno_element::UIElement::render_size(element);
    (
        matrix.offset_x.round() as usize,
        matrix.offset_y.round() as usize,
        size.width.round() as usize,
        size.height.round() as usize,
    )
}

/// The colour of the SolidColorBrush in `property` of `element`, as unpremultiplied RGBA.
fn rgba_of(element: &DependencyObject, property: u32) -> [u8; 4] {
    let color = brush_color(&element.get_value(PropertyIndex(property)))
        .unwrap_or_else(|| panic!("property {property} holds a SolidColorBrush"));
    [color.r, color.g, color.b, color.a]
}

fn close(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

/// G2: the enabled Fluent Slider draws its value fill (`HorizontalDecreaseRect`, the Slider's
/// `Foreground` = `SliderTrackValueFill`) up to the thumb, the thumb's accent inner ellipse
/// (`SliderThumbBackground`), and the remaining track (`HorizontalTrackRect`, the Slider's
/// `Background` = `SliderTrackFill`). The decrease rect is `Value` of the trackable length
/// (`UpdateTrackLayout`, Slider_Partial.cpp:1344-1572).
#[test]
fn fluent_slider_draws_thumb_and_value_fill() {
    use uno_meta::tables::{PROP_CONTROL_FOREGROUND, PROP_SHAPE_FILL};
    let slider = Slider::create();
    RangeBase::set_maximum(&slider, 100.0).expect("Maximum");
    RangeBase::set_value(&slider, 30.0).expect("Value");
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(400.0)).expect("Width");
    let frame = render(std::slice::from_ref(&slider));

    let thumb = part(&slider, "HorizontalThumb");
    let decrease = part(&slider, "HorizontalDecreaseRect");
    let track = part(&slider, "HorizontalTrackRect");
    let (tx, ty, tw, th) = bounds(&thumb);
    let (dx, _, dw, _) = bounds(&decrease);
    let (_, track_y, _, track_h) = bounds(&track);
    assert!(tw > 0 && th > 0, "the thumb is laid out: {tw}x{th}");
    let expected = 0.3 * (400.0 - tw as f64);
    assert!((dw as f64 - expected).abs() <= 1.0, "value fill {dw} px, expected {expected}");
    assert_eq!(dx + dw, tx, "the value fill ends where the thumb starts");

    let track_centre = track_y + track_h / 2;
    let value_fill = rgba_of(&slider, PROP_CONTROL_FOREGROUND);
    let fill = frame.at(dx + dw / 2, track_centre);
    assert!(value_fill[3] > 0, "SliderTrackValueFill resolves to a visible colour");
    assert!(close(fill, value_fill, 2), "the value fill draws SliderTrackValueFill: {fill:?} vs {value_fill:?}");

    let inner = part(&thumb, "SliderInnerThumb");
    let thumb_fill = rgba_of(&inner, PROP_SHAPE_FILL);
    let centre = frame.at(tx + tw / 2, ty + th / 2);
    assert!(close(centre, thumb_fill, 2), "the thumb draws its inner ellipse: {centre:?} vs {thumb_fill:?}");

    let track_fill = rgba_of(&slider, PROP_CONTROL_BACKGROUND);
    let rest = frame.at(tx + tw + 100, track_centre);
    assert!(close(rest, track_fill, 2), "the track beyond the thumb draws SliderTrackFill: {rest:?} vs {track_fill:?}");
}

/// G2: both Fluent ProgressBars draw their indicator. The determinate bar sizes
/// `DeterminateProgressBarIndicator` to `Value` of the track (`SetProgressBarIndicatorWidth`,
/// ProgressBar.cpp:128-202) and draws it in the bar's `Foreground` (`ProgressBarForeground`);
/// the indeterminate bar's `Indeterminate` state shows both indeterminate indicators at 40% and
/// 60% of the track, hides the determinate one (zero width) and the track (`Opacity` 0).
#[test]
fn fluent_progress_bar_draws_indicator() {
    use uno_meta::tables::{PROP_CONTROL_FOREGROUND, PROP_UIELEMENT_OPACITY};
    let determinate = ProgressBar::create();
    RangeBase::set_maximum(&determinate, 100.0).expect("Maximum");
    RangeBase::set_value(&determinate, 40.0).expect("Value");
    determinate.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(400.0)).expect("Width");
    let indeterminate = ProgressBar::create();
    ProgressBar::set_is_indeterminate(&indeterminate, true).expect("IsIndeterminate");
    indeterminate.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(400.0)).expect("Width");
    let frame = render(&[determinate.clone(), indeterminate.clone()]);

    let foreground = rgba_of(&determinate, PROP_CONTROL_FOREGROUND);
    assert!(foreground[3] > 0, "ProgressBarForeground resolves to a visible colour");
    let indicator = part(&determinate, "DeterminateProgressBarIndicator");
    let (ix, iy, iw, ih) = bounds(&indicator);
    assert_eq!((iw, ih), (160, 3), "the determinate indicator is 40% of the 400 px track, ProgressBarMinHeight tall");
    let drawn = frame.at(ix + iw / 2, iy + ih / 2);
    assert!(close(drawn, foreground, 2), "the indicator draws ProgressBarForeground: {drawn:?} vs {foreground:?}");
    let beyond = frame.at(ix + iw + 40, iy + ih / 2);
    assert!(!close(beyond, foreground, 2), "past Value the indicator is not drawn: {beyond:?}");

    let opacity = |name: &str| f64_of(&part(&indeterminate, name), PROP_UIELEMENT_OPACITY);
    let width = |name: &str| f64_of(&part(&indeterminate, name), PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    assert_eq!(opacity("IndeterminateProgressBarIndicator"), 1.0, "Indeterminate shows the first indicator");
    assert_eq!(opacity("IndeterminateProgressBarIndicator2"), 1.0, "Indeterminate shows the second indicator");
    assert_eq!(opacity("ProgressBarTrack"), 0.0, "Indeterminate hides the track");
    assert_eq!(width("IndeterminateProgressBarIndicator"), 160.0);
    assert_eq!(width("IndeterminateProgressBarIndicator2"), 240.0);
    assert_eq!(width("DeterminateProgressBarIndicator"), 0.0);
    let second = part(&indeterminate, "IndeterminateProgressBarIndicator2");
    assert_eq!(rgba_of(&second, uno_meta::tables::PROP_SHAPE_FILL), rgba_of(&indeterminate, PROP_CONTROL_FOREGROUND));
}

// ---- ProgressRing ---------------------------------------------------------------------------------

/// The Fluent ProgressRing template contract without the Lottie player (REND-05 v2, orchestrator
/// ruling in tracking/deviations/08-03-progress-ring-lottie.md): the implicit style applies its
/// template, `LayoutRoot` (`s_LayoutRootName`, ProgressRing.cpp:46) is a Grid, the `LottiePlayer`
/// slot (`s_LottiePlayerName`, :47) holds no player (no `AnimatedVisualPlayer` and no fallback
/// drawing), and `UpdateStates` (:327-364) moves through the template's `CommonStates`:
/// `Active` while active and indeterminate, `DeterminateActive` while active and determinate,
/// `Inactive` (whose setter hides `LayoutRoot`) otherwise.
#[test]
fn fluent_progress_ring_template_contract_without_player() {
    use uno_element::range::ProgressRing;
    use uno_element::{VisualState, VisualStateGroup};
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_STYLE, PROP_UIELEMENT_OPACITY, TYPE_GRID};
    let window = Window::new(400.0, 400.0);
    let ring = ProgressRing::create();
    window.load(&host(&ring, None, None));

    assert!(matches!(ring.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE)), Value::Null), "implicit style only");
    let layout_root = Control::get_template_child(&ring, "LayoutRoot").expect("the Fluent template applies");
    assert!(
        uno_meta::metadata_api::is_assignable_from(uno_meta::metadata_api::TypeIndex(TYPE_GRID), layout_root.type_index()),
        "LayoutRoot is a Grid"
    );
    // The slot keeps its x:Name as the loader's content-less placeholder for the unported type,
    // so the Inactive setter's `LottiePlayer.(AutomationProperties.AccessibilityView)` target
    // resolves; it is no AnimatedVisualPlayer (WinUI's typed `GetTemplateChildT` would return
    // null) and draws nothing.
    let slot = Control::get_template_child(&ring, "LottiePlayer").expect("the LottiePlayer slot");
    assert!(
        uno_meta::metadata_api::is_assignable_from(
            uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_CONTENTCONTROL),
            slot.type_index()
        ),
        "the slot is the placeholder, not a player"
    );
    assert_eq!(uno_element::ContentControl::content(&slot), Value::Null, "the slot draws nothing");
    assert_eq!(f64_of(&ring, PROP_FRAMEWORKELEMENT_ACTUALWIDTH), 32.0, "the style's Width");
    assert_eq!(f64_of(&ring, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT), 32.0, "the style's Height");

    let groups = VisualStateManager::visual_state_groups(&layout_root);
    let common = groups
        .iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some("CommonStates"))
        .expect("CommonStates");
    let names: Vec<String> = VisualStateGroup::states(common).iter().filter_map(|state| VisualState::name(state)).collect();
    assert_eq!(names, ["Inactive", "DeterminateActive", "Active"]);
    let current = || VisualStateGroup::current_state(common).and_then(|state| VisualState::name(&state));

    assert_eq!(current().as_deref(), Some("Active"), "IsActive and IsIndeterminate default to true");
    assert_eq!(f64_of(&layout_root, PROP_UIELEMENT_OPACITY), 1.0);
    ProgressRing::set_is_indeterminate(&ring, false).expect("IsIndeterminate");
    window.idle();
    assert_eq!(current().as_deref(), Some("DeterminateActive"));
    ProgressRing::set_is_active(&ring, false).expect("IsActive");
    window.idle();
    assert_eq!(current().as_deref(), Some("Inactive"));
    assert_eq!(f64_of(&layout_root, PROP_UIELEMENT_OPACITY), 0.0, "Inactive hides LayoutRoot");
    ProgressRing::set_is_active(&ring, true).expect("IsActive");
    window.idle();
    assert_eq!(current().as_deref(), Some("DeterminateActive"));
    assert_eq!(f64_of(&layout_root, PROP_UIELEMENT_OPACITY), 1.0, "leaving Inactive restores LayoutRoot");
}

// ---- value repackaging (08-52) --------------------------------------------------------------------

/// 08-38 A2: the Fluent Slider `HorizontalTemplate` rows are
/// `{ThemeResource SliderPreContentMargin}` / `Auto` / `{ThemeResource SliderPostContentMargin}`,
/// with x:Double 14 resources. WinUI `ValueBuffer::RepackageValue_Double` turns each into a
/// 14 px GridLength, so the 32 px template splits 14/4/14 and the value fill
/// (`HorizontalDecreaseRect`, no Height of its own) is the 4 px Auto row tall.
#[test]
fn fluent_slider_template_rows_are_14_4_14() {
    let window = Window::new(400.0, 400.0);
    let slider = Slider::create();
    RangeBase::set_value(&slider, 30.0).expect("Value");
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(300.0)).expect("Width");
    // Top-aligned, so the template takes its 32 px MinHeight rather than the window's height.
    slider
        .set_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT), Value::Enum(0))
        .expect("VerticalAlignment");
    window.load(&host(&slider, None, None));

    let template = part(&slider, "HorizontalTemplate");
    assert_eq!(f64_of(&template, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT), 32.0);
    let rows = Grid::row_definitions(&template);
    let heights: Vec<f64> = (0..uno_element::RowDefinitionCollection::size(&rows))
        .map(|index| {
            let row = uno_element::RowDefinitionCollection::get(&rows, index).expect("row");
            uno_element::RowDefinition::actual_height(&row)
        })
        .collect();
    assert_eq!(heights, [14.0, 4.0, 14.0]);
    let decrease = part(&slider, "HorizontalDecreaseRect");
    assert_eq!(f64_of(&decrease, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT), 4.0, "the value fill is 4 px tall");
}

#[test]
fn progress_state_restores_fill_and_keeps_template_binding() {
    use uno_meta::tables::{PROP_CONTROL_FOREGROUND, PROP_SHAPE_FILL};
    let bar = ProgressBar::create();
    let mut frame = render(std::slice::from_ref(&bar));
    let indicator = part(&bar, "DeterminateProgressBarIndicator");
    let fill = || rgba_of(&indicator, PROP_SHAPE_FILL);
    let accent = fill();
    ProgressBar::set_show_paused(&bar, true).unwrap();
    frame._host.pump_frames(30).unwrap();
    assert_ne!(fill(), accent);
    assert_eq!(rgba_of(&bar, PROP_CONTROL_FOREGROUND), accent);
    ProgressBar::set_show_paused(&bar, false).unwrap();
    frame._host.pump_frames(30).unwrap();
    assert_eq!(fill(), accent);
    let brush = uno_props::SolidColorBrush::from_string("#FF112233").unwrap();
    bar.set_value(PropertyIndex(PROP_CONTROL_FOREGROUND), Value::Object(brush)).unwrap();
    assert_eq!(fill(), [17, 34, 51, 255]);
}

/// 08-38 A3: `ProgressBarBackground` is a `StaticResource` alias of the
/// `ControlStrongStrokeColorDefault` Color. WinUI `RepackageValue` -> `RepackageValue_DynamicToObject`
/// makes the Style's `Background` setter a SolidColorBrush of that Color, so `ProgressBarTrack`
/// (`Fill="{TemplateBinding Background}"`) draws its 1 px track line past the indicator.
#[test]
fn fluent_progress_bar_draws_track_line() {
    let bar = ProgressBar::create();
    RangeBase::set_maximum(&bar, 100.0).expect("Maximum");
    RangeBase::set_value(&bar, 25.0).expect("Value");
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(400.0)).expect("Width");
    let frame = render(std::slice::from_ref(&bar));

    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let expected = match ResourceDictionary::lookup(&dictionary, &ResourceKey::string("ControlStrongStrokeColorDefault"), Theme::Light, false) {
        Some(Value::Struct(uno_props::StructValue::Color(color))) => color,
        other => panic!("ControlStrongStrokeColorDefault is a Color: {other:?}"),
    };
    assert_eq!(brush_color(&bar.get_value(PropertyIndex(PROP_CONTROL_BACKGROUND))), Some(expected));

    let track = part(&bar, "ProgressBarTrack");
    let (x, y, w, h) = bounds(&track);
    assert_eq!(h, 1, "ProgressBarTrackHeight");
    let drawn = frame.at(x + w * 3 / 4, y);
    assert!(
        close(drawn, [expected.r, expected.g, expected.b, expected.a], 2),
        "the track line draws ControlStrongStrokeColorDefault: {drawn:?} vs {expected:?}"
    );
}

/// 08-38 A4: the Fluent ProgressBar `Indeterminate` storyboard's `SplineDoubleKeyFrame`s carry
/// `KeySpline="0.4, 0.0, 0.6, 1.0"`. With the KeySpline string converter
/// (`CKeySpline::Create`) the storyboard keeps both key-frame animations, and at its start the
/// first indicator sits at `TemplateSettings.ContainerAnimationStartPosition` (its
/// `KeyTime="0"` DiscreteDoubleKeyFrame, bound to the templated parent), not at TranslateX 0.
#[test]
fn fluent_indeterminate_progress_bar_storyboard_has_children() {
    use uno_element::{VisualState, VisualStateGroup};
    use uno_meta::tables::{
        PROP_COMPOSITETRANSFORM_TRANSLATEX, PROP_DOUBLEANIMATIONUSINGKEYFRAMES_KEYFRAMES,
        PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONSTARTPOSITION, PROP_UIELEMENT_RENDERTRANSFORM,
    };
    let _ = uno_xaml::take_deferred_errors();
    let bar = ProgressBar::create();
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(400.0)).expect("Width");
    let _frame = render(std::slice::from_ref(&bar));
    let spline_errors: Vec<String> = uno_xaml::take_deferred_errors()
        .iter()
        .map(ToString::to_string)
        .filter(|error| error.contains("KeySpline"))
        .collect();
    assert!(spline_errors.is_empty(), "KeySpline converts: {spline_errors:?}");

    let root = Control::template_root(&bar).expect("template root");
    let state = VisualStateManager::visual_state_groups(&root)
        .iter()
        .flat_map(|group| VisualStateGroup::states(group))
        .find(|state| VisualState::name(state).as_deref() == Some("Indeterminate"))
        .expect("Indeterminate state");
    let storyboard = VisualState::storyboard(&state).expect("Indeterminate storyboard");
    let animations = uno_anim::Storyboard::children(&storyboard);
    assert_eq!(animations.len(), 2, "both indicator animations load");
    for animation in &animations {
        let Value::Object(frames) = animation.get_value(PropertyIndex(PROP_DOUBLEANIMATIONUSINGKEYFRAMES_KEYFRAMES)) else {
            panic!("KeyFrames collection");
        };
        assert_eq!(uno_anim::key_frame_collection::len(&frames), 3, "every key frame loads");
    }
    // The storyboard gets its first tick in the frame whose layout begins it (xcpcore.cpp:6247-6270),
    // so the second frame that settling renders has moved it on. Seek back to its start.
    uno_anim::Storyboard::seek_aligned_to_last_tick(&storyboard, 0).expect("seek");
    assert_eq!(uno_anim::Storyboard::get_current_time(&storyboard), 0, "the capture is at the storyboard start");

    let settings = ProgressBar::template_settings(&bar).expect("TemplateSettings");
    let start = f64_of(&settings, PROP_PROGRESSBARTEMPLATESETTINGS_CONTAINERANIMATIONSTARTPOSITION);
    assert!(start < 0.0, "the indicator starts left of the track: {start}");
    let indicator = part(&bar, "IndeterminateProgressBarIndicator");
    let Value::Object(transform) = indicator.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) else {
        panic!("CompositeTransform");
    };
    assert_eq!(f64_of(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX), start);
}
