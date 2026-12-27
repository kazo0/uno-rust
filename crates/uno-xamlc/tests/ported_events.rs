//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_ControlTemplate_Event.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_DataTemplate_Event.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_DataTemplate_Event_OtherControl.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_DataTemplate_Event_OtherControl_DataTemplate.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_ItemsPanelTemplate_Event.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/When_Transition_Modifies_SubProperty.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/TestPages/ColorAnimationPage.xaml.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs

#[path = "fixtures/events/mod.rs"]
mod code;
#[path = "generated/events/mod.rs"]
mod generated;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    ContentPresenter, ContentRoot, FrameworkElement, Page, TextBlock, UIElement,
    VisualStateManager, VisualTreeHelper, activate_type,
    automation::{FrameworkElementAutomationPeer, uia_pattern_provider::invoke},
    composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::application::APPLICATION_THEME_DARK;
use uno_styling::{Application, ResourceDictionary};
use uno_types::{Color, SizeF};

type Object = Strong<DependencyObject>;

struct Window {
    queue: DispatcherQueue,
    root: ContentRoot,
    page: Object,
}

impl Window {
    fn new(register: fn() -> TypeIndex) -> Self {
        extern "C" fn noop(_: *mut std::ffi::c_void) {}
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        generated::register_all();
        Application::set_resources(&uno_theme_fluent::install().unwrap()).unwrap();
        let page = activate_type(register()).unwrap();
        let root = ContentRoot::new();
        root.set_size(SizeF {
            width: 400.,
            height: 300.,
        });
        Self { queue, root, page }
    }

    fn load(&self) {
        self.root.set_root_visual(Some(self.page.clone())).unwrap();
        self.frame(0);
    }

    fn frame(&self, time: u64) {
        composition_target::prepare_frame(&self.root, time).unwrap();
        self.queue.pump(time).unwrap();
    }

    /// Enters `state` and lets the time go on to `seconds`.
    fn go(&self, state: &str, seconds: u64) {
        assert!(VisualStateManager::go_to_state(&self.page, state, true), "{state}");
        self.wait(seconds);
    }

    /// Two frames, the second one at `seconds`.
    fn wait(&self, seconds: u64) {
        self.frame(seconds * 1_000_000_000 - 500_000_000);
        self.frame(seconds * 1_000_000_000);
    }

    /// The `Fill` of the shape `name` is `expected`, and so is its middle pixel at `seconds`.
    #[track_caller]
    fn expect_fill(&self, name: &str, seconds: u64, expected: &str) {
        let expected = SolidColorBrush::color(&SolidColorBrush::from_string(expected).unwrap()).unwrap();
        let shape = FrameworkElement::find_name(&self.page, name).unwrap();
        let Value::Object(brush) = shape.get_value(PropertyIndex(PROP_SHAPE_FILL)) else {
            panic!("no Fill")
        };
        let factory = SkiaDrawingFactory::load_default().unwrap();
        let frame = composition_target::frame(&self.root, &factory, seconds * 1_000_000_000).unwrap();
        let mut target = factory.create_software_target(400, 300).unwrap();
        uno_composition::frame_snapshot::replay(&frame, target.session());
        let (origin, size) = (UIElement::transform_to_visual(&shape, None), UIElement::render_size(&shape));
        let x = (origin.offset_x + f64::from(size.width) / 2.0) as usize;
        let y = (origin.offset_y + f64::from(size.height) / 2.0) as usize;
        let pixels = target.read_pixels();
        let at = (y * 400 + x) * 4;
        let pixel = Color { r: pixels[at], g: pixels[at + 1], b: pixels[at + 2], a: pixels[at + 3] };
        assert_eq!((SolidColorBrush::color(&brush).unwrap(), pixel), (expected, expected), "{name}");
    }
}

fn assert_checked(
    register: fn() -> TypeIndex,
    count: &'static std::thread::LocalKey<std::cell::Cell<usize>>,
) {
    let window = Window::new(register);
    window.load();
    assert_eq!(count.get(), 0);
    window
        .page
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            Value::Bool(true),
        )
        .unwrap();
    assert_eq!(count.get(), 1);
}

#[test]
fn when_data_template_event() {
    assert_checked(
        generated::framework_element_data_template_event::register,
        &code::data_template::COUNT,
    );
}

#[test]
fn when_control_template_event() {
    assert_checked(
        generated::framework_element_control_template_event::register,
        &code::control_template::COUNT,
    );
}

#[test]
fn when_items_panel_template_event() {
    let window = Window::new(generated::framework_element_items_panel_template_event::register);
    assert_eq!(code::items_panel_template::COUNT.get(), 0);
    window.load();
    assert_eq!(code::items_panel_template::COUNT.get(), 1);
}

#[test]
fn when_data_template_event_other_control() {
    use generated::framework_element_data_template_event_other_control::{
        FrameworkElementDataTemplateEventOtherControl, register,
    };
    use generated::framework_element_data_template_event_other_control_data_template::FrameworkElementDataTemplateEventOtherControlDataTemplate;
    let window = Window::new(register);
    let sut = Page::component(&window.page)
        .unwrap()
        .downcast::<FrameworkElementDataTemplateEventOtherControl>()
        .unwrap();
    let other = Page::component(&sut.test_control)
        .unwrap()
        .downcast::<FrameworkElementDataTemplateEventOtherControlDataTemplate>()
        .unwrap();
    let Value::Object(resources) = sut
        .test_control
        .get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("resources")
    };
    let Value::Object(template) =
        ResourceDictionary::lookup_own(&resources, &"testTemplate".into()).unwrap()
    else {
        panic!("template")
    };
    ContentPresenter::set_content_template(&sut.my_content_presenter, Some(&template)).unwrap();
    window.load();
    assert!(matches!(TextBlock::text(&other.test_text_block),Value::Str(s) if &*s == "Fired!"));
}

#[test]
fn when_transition_modifies_sub_property_of_property_set_by_previous_state() {
    let window = Window::new(generated::when_transition_modifies_subproperty::register);
    let find = |name| FrameworkElement::find_name(&window.page, name).unwrap();
    let control = find("control");
    let border = find("SUT_BackgroundBorder");
    let color = || {
        let Value::Object(brush) = border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
            panic!("border background")
        };
        SolidColorBrush::color(&brush).unwrap()
    };
    assert!(VisualStateManager::go_to_state(&control, "Green", true));
    window.load();
    let green = SolidColorBrush::color(&SolidColorBrush::from_string("Green").unwrap()).unwrap();
    let red = SolidColorBrush::color(&SolidColorBrush::from_string("Red").unwrap()).unwrap();
    assert_eq!(color(), green);
    for (i, (button, expected)) in [
        ("RedButton", red),
        ("GreenButton", green),
        ("RedButton", red),
    ]
    .into_iter()
    .enumerate()
    {
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&find(button)).unwrap();
        invoke::invoke(&peer).unwrap();
        // Start the transition clock, then advance by the upstream one-second delay.
        for ms in [0, 1000] {
            window.frame((i as u64 * 1000 + ms) * 1_000_000);
        }
        assert_eq!(color(), expected);
    }
}

/// The compiled twin of the two tests of Given_ColorAnimationUsingKeyFrames.cs, which run on the
/// loaded page in uno-theme-fluent/tests/brush_animations.rs.
#[test]
fn the_color_animations_of_a_compiled_page_follow_the_theme() {
    let window = Window::new(generated::color_animation_page::register);
    window.load();
    for rectangle in ["Rect3", "Rect4"] {
        window.expect_fill(rectangle, 0, "Red");
    }
    window.go("State1", 1);
    for rectangle in ["Rect3", "Rect4"] {
        window.expect_fill(rectangle, 1, "Green");
    }
    Application::set_requested_theme(APPLICATION_THEME_DARK).unwrap();
    window.wait(2);
    for rectangle in ["Rect3", "Rect4"] {
        window.expect_fill(rectangle, 2, "Blue");
    }
    // The second button goes to State2.
    let panel = FrameworkElement::find_name(&window.page, "Rect3").unwrap().parent().unwrap();
    let buttons = VisualTreeHelper::get_child(&panel, 2).unwrap();
    let button = VisualTreeHelper::get_child(&buttons, 1).unwrap();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).unwrap();
    invoke::invoke(&peer).unwrap();
    window.wait(3);
    for rectangle in ["Rect3", "Rect4"] {
        window.expect_fill(rectangle, 3, "Red");
    }
}

/// The loaded twin is in uno-theme-fluent/tests/brush_animations.rs.
#[test]
fn an_animated_themed_fill_of_a_compiled_page_survives_a_theme_change() {
    let window = Window::new(generated::themed_fill_page::register);
    window.load();
    window.go("On", 1);
    window.expect_fill("R", 1, "Lime");
    window.expect_fill("Other", 1, "Red");
    Application::set_requested_theme(APPLICATION_THEME_DARK).unwrap();
    window.wait(2);
    window.expect_fill("R", 2, "Lime");
    window.expect_fill("Other", 2, "Yellow");
    window.go("Off", 3);
    window.expect_fill("R", 3, "Yellow");
    window.expect_fill("Other", 3, "Yellow");
}
