//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_ControlTemplate_Event.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_DataTemplate_Event.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_DataTemplate_Event_OtherControl.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_DataTemplate_Event_OtherControl_DataTemplate.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Controls/FrameworkElement_ItemsPanelTemplate_Event.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/When_Transition_Modifies_SubProperty.xaml.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs

#[path = "fixtures/events/mod.rs"]
mod code;
#[path = "generated/events/mod.rs"]
mod generated;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    ContentPresenter, ContentRoot, FrameworkElement, Page, TextBlock, VisualStateManager,
    activate_type,
    automation::{FrameworkElementAutomationPeer, uia_pattern_provider::invoke},
    composition_target,
};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::SizeF;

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
