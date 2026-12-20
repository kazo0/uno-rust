//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Xaml/Test_Control.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/MyResourceLoader.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/VisualStateUserControlWithTrigger.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/VisualStateUserControlWithoutTrigger.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/StylesTestControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs

#[path = "generated/ported_resources/mod.rs"]
mod generated;

use generated::test_control::TestControl;
use std::rc::Rc;
use std::sync::Arc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, Page, activate_type};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{
    Application, ResourceDictionary as Dictionary,
    framework_theming::{self, FixedSystemSettings},
    resource_resolver,
};
use uno_types::SizeF;

type Object = Strong<DependencyObject>;
fn object(value: Value) -> Object {
    let Value::Object(obj) = value else {
        panic!("expected object, got {value:?}")
    };
    obj
}
fn app_resources() -> Object {
    generated::register_all();
    resource_resolver::set_custom_resource_loader(Some(|key, _, _| match key {
        "ThisKeyJustReturnsNull" => None,
        "OverlyConvolutedDictionaryLookup" => {
            Some(Value::Str("Test_Dictionary_Isolated.xaml".into()))
        }
        "TapestryHereOnMySkin" => Some(Value::Str("Map of the victories I win".into())),
        _ => panic!("unexpected key {key}"),
    }));
    let app = activate_type(generated::app::register()).expect("compiled application");
    let dict = object(app.get_value(PropertyIndex(PROP_APPLICATION_RESOURCES)));
    Application::set_resources(&dict).expect("install app resources");
    Application::resources()
}

fn assert_brush(value: Value, color: &str) {
    let brush = object(value);
    assert_eq!(brush.type_index(), TypeIndex(TYPE_SOLIDCOLORBRUSH));
    assert_eq!(
        SolidColorBrush::color(&brush),
        Some(uno_types::color_from_string(color).expect("color"))
    );
}

fn setup() {
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings::light()));
    Dictionary::merge(
        &app_resources(),
        &uno_theme_fluent::install().expect("Fluent"),
    )
    .expect("merge");
}

fn create<T: 'static>(register: fn() -> TypeIndex) -> (Object, Rc<T>) {
    let obj = activate_type(register()).expect("compiled component");
    let component = Page::component(&obj)
        .expect("component")
        .downcast::<T>()
        .expect("component type");
    (obj, component)
}

fn attach(obj: &Object) -> (ContentRoot, DispatcherQueue) {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });

    let root = ContentRoot::new();
    root.set_size(SizeF {
        width: 1000.,
        height: 1000.,
    });
    root.set_root_visual(Some(obj.clone())).expect("attach");
    (root, queue)
}

#[test]
fn when_system_theme_resource_light() {
    setup();
    let (obj, control) = create::<TestControl>(generated::test_control::register);
    let _root = attach(&obj);
    assert_brush(
        control
            .test_text_block
            .get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        "#DE000000",
    );
}

use generated::{
    test_page::TestPage, test_page_other::TestPageOther,
    theme_resource_in_visual_states_page::ThemeResourceInVisualStatesPage,
};
use uno_element::{AdaptiveTrigger, Control, VisualStateGroup, VisualStateManager};
use uno_meta::metadata_api::property_by_name;

fn dark() {
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings::dark()));
    framework_theming::notify_system_settings_changed();
}

fn get(obj: &Object, name: &str) -> Value {
    obj.get_value(property_by_name(obj.type_index(), name).expect(name))
}

#[test]
fn when_system_theme_resource_dark() {
    setup();
    dark();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    let _root = attach(&obj);
    assert_brush(get(&c.test_text_block, "Foreground"), "#DEFFFFFF");
}

#[test]
fn when_app_theme_resource_default() {
    setup();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    let _root = attach(&obj);
    assert_brush(get(&c.test_border, "Background"), "LemonChiffon");
}

#[test]
fn when_app_theme_resource_light() {
    setup();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    let _root = attach(&obj);
    assert_eq!(
        Application::requested_theme(),
        uno_styling::application::APPLICATION_THEME_LIGHT
    );
    assert_brush(get(&c.test_border, "BorderBrush"), "RosyBrown");
}

fn text(control: &Object, name: &str) -> Value {
    get(
        &Control::get_template_child(control, name).expect(name),
        "Text",
    )
}
impl TestControl {
    fn apply_templates(&self) {
        Control::apply_template(&self.inline_template_control).expect("inline");
        Control::apply_template(&self.template_from_resource_control).expect("resource");
    }
    fn assert_initial_text(&self) {
        assert_eq!(
            text(&self.inline_template_control, "TextBlock2"),
            Value::Str("LocalVisualTree".into())
        );
        assert_eq!(
            text(&self.template_from_resource_control, "TextBlock2"),
            Value::Str("OuterVisualTree".into())
        );
        for control in [
            &self.inline_template_control,
            &self.template_from_resource_control,
        ] {
            assert_eq!(
                text(control, "TextBlock4"),
                Value::Str("ApplicationLevel".into())
            );
        }
    }
}

#[test]
fn when_inherited_in_template_applied() {
    setup();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    c.apply_templates();
    Control::apply_template(&obj).expect("user control");
    c.assert_initial_text();
}

#[test]
fn when_inherited_in_template_applied_xaml_scope() {
    setup();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    c.apply_templates();
    c.assert_initial_text();
    let _root = attach(&obj);
    for control in [
        &c.inline_template_control,
        &c.template_from_resource_control,
    ] {
        assert_eq!(
            text(control, "TextBlock2"),
            Value::Str("LocalVisualTree".into())
        );
    }
}

#[test]
fn when_theme_changed() {
    setup();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    let (root, _queue) = attach(&obj);
    uno_element::update_layout(&root).expect("layout");
    let control = &c.template_from_resource_control;
    assert_eq!(
        text(control, "TextBlock6"),
        Value::Str("LocalVisualTreeLight".into())
    );
    dark();
    assert_eq!(
        text(control, "TextBlock6"),
        Value::Str("LocalVisualTreeDark".into())
    );
}

#[test]
fn when_theme_changed_resource_key() {
    setup();
    let (obj, c) = create::<TestPageOther>(generated::test_page_other::register);
    let _root = attach(&obj);
    let red = || {
        SolidColorBrush::color(&object(get(
            &c.resource_key_themed_text_block,
            "Foreground",
        )))
        .expect("color")
        .r
    };
    assert!(red() < 100);
    dark();
    assert!(red() > 200);
}

#[test]
fn when_theme_changed_from_setter_library() {
    setup();
    assert!(uno_styling::register_library_generic(
        "Uno.UI.Tests.ViewLibrary",
        &generated::generic::build()
    ));
    let (obj, c) = create::<TestPage>(generated::test_page::register);
    let _root = attach(&obj);
    let tag = |name| get(&c.my_ext_control, name);
    assert_eq!(tag("MyTagThemed1"), Value::Str("ExtLight".into()));
    assert_eq!(tag("MyTagThemed2"), Value::Str("ExtLight".into()));
    dark();
    assert_eq!(tag("MyTagThemed1"), Value::Str("ExtDark".into()));
    assert_eq!(tag("MyTagThemed2"), Value::Str("ExtLight".into()));
}

fn visual_states(test: impl FnOnce(&Object, &Object)) {
    setup();
    let (obj, page) = create::<ThemeResourceInVisualStatesPage>(
        generated::theme_resource_in_visual_states_page::register,
    );
    let (_root, queue) = attach(&obj);
    let control = &page.visual_states_test_control;
    Control::apply_template(control).expect("template");
    queue.pump(0).expect("idle");
    let inner = Control::get_template_child(control, "MyControl").expect("MyControl");
    test(control, &inner);
}

fn go_to(control: &Object, state: &str) {
    assert!(
        VisualStateManager::go_to_state(control, state, false),
        "{state}"
    );
    uno_xaml::uno_anim::time_manager::tick(0);
}

#[test]
fn when_visual_states_keyframe_theme_changed_reapplied() {
    visual_states(|control, inner| {
        go_to(control, "ActiveMidground");
        assert_brush(get(inner, "Midground"), "DarkGreen");
        go_to(control, "NormalMidground");
        dark();
        go_to(control, "ActiveMidground");
        assert_brush(get(inner, "Midground"), "LightGreen");
    });
}
#[test]
fn when_visual_states_double_animation_theme_changed_reapplied() {
    visual_states(|control, inner| {
        go_to(control, "HighArduousness");
        assert_eq!(get(inner, "Arduousness"), Value::F64(29.));
        go_to(control, "NormalArduousness");
        dark();
        go_to(control, "HighArduousness");
        assert_eq!(get(inner, "Arduousness"), Value::F64(47.));
    });
}
#[test]
fn when_theme_resource_in_visual_states_setter_theme_changed() {
    visual_states(|control, inner| {
        go_to(control, "HighPilleability");
        assert_eq!(get(inner, "Pilleability"), Value::F64(29.));
        dark();
        assert_eq!(get(inner, "Pilleability"), Value::F64(47.));
    });
}
#[test]
fn when_theme_resource_in_visual_states_setter_theme_changed_reapplied() {
    visual_states(|control, inner| {
        go_to(control, "HighPilleability");
        assert_eq!(get(inner, "Pilleability"), Value::F64(29.));
        go_to(control, "NormalPilleability");
        assert_eq!(get(inner, "Pilleability"), Value::F64(0.));
        dark();
        go_to(control, "HighPilleability");
        assert_eq!(get(inner, "Pilleability"), Value::F64(47.));
    });
}

use generated::{
    visual_state_user_control_with_trigger::VisualStateUserControlWithTrigger as WithTrigger,
    visual_state_user_control_without_trigger::VisualStateUserControlWithoutTrigger as WithoutTrigger,
};

enum ButtonMode {
    Task,
    Message,
}
impl ButtonMode {
    fn apply(self, control: &Object) -> bool {
        VisualStateManager::go_to_state(
            control,
            match self {
                Self::Task => "TaskMode",
                Self::Message => "MessageMode",
            },
            false,
        )
    }
}

fn is_current(group: &Object, state: &Object) -> bool {
    VisualStateGroup::current_state(group).is_some_and(|current| current.ptr_eq(state))
}
impl WithoutTrigger {
    fn set_mode(&self, control: &Object, mode: ButtonMode) -> bool {
        mode.apply(control)
    }
    fn is_task_state(&self) -> bool {
        is_current(&self.mode_states, &self.task_mode)
    }
    fn is_message_state(&self) -> bool {
        is_current(&self.mode_states, &self.message_mode)
    }
    fn assert_message_visible(&self) {
        assert!(self.is_message_state());
        assert_eq!(get(&self.message_text, "Visibility"), Value::Enum(0));
        assert_eq!(get(&self.task_text, "Visibility"), Value::Enum(1));
    }
}
impl WithTrigger {
    fn set_mode(&self, control: &Object, mode: ButtonMode) -> bool {
        mode.apply(control)
    }
    fn is_task_state(&self) -> bool {
        is_current(&self.mode_states, &self.task_mode)
    }
    fn is_message_state(&self) -> bool {
        is_current(&self.mode_states, &self.message_mode)
    }
    fn is_trigger_state(&self) -> bool {
        is_current(&self.mode_states, &self.trigger_mode)
    }
    fn set_trigger_size(&self, size: f64) {
        AdaptiveTrigger::set_min_window_width(&self.window_size_trigger, size)
            .expect("trigger width");
    }
}
#[test]
fn when_visual_state_in_user_control_no_trigger() {
    generated::register_all();
    let (obj, c) =
        create::<WithoutTrigger>(generated::visual_state_user_control_without_trigger::register);
    let last = c.set_mode(&obj, ButtonMode::Task);
    assert!(c.is_task_state());
    let (root, queue) = attach(&obj);
    assert!(c.is_task_state());
    assert_eq!(get(&c.task_text, "Visibility"), Value::Enum(0));
    assert_eq!(get(&c.message_text, "Visibility"), Value::Enum(1));
    assert!(last);
    let last = c.set_mode(&obj, ButtonMode::Message);
    queue.pump(0).expect("idle");
    c.assert_message_visible();
    assert!(last);
    let (obj, c) =
        create::<WithoutTrigger>(generated::visual_state_user_control_without_trigger::register);
    assert!(c.set_mode(&obj, ButtonMode::Message));
    assert!(c.is_message_state());
    root.set_root_visual(Some(obj.clone()))
        .expect("load second control");
    assert!(c.set_mode(&obj, ButtonMode::Message));
    c.assert_message_visible();
}

fn task_control() -> (Object, Rc<WithTrigger>) {
    generated::register_all();
    let (obj, c) =
        create::<WithTrigger>(generated::visual_state_user_control_with_trigger::register);
    assert!(c.set_mode(&obj, ButtonMode::Task));
    assert!(c.is_task_state());
    (obj, c)
}

fn override_trigger(obj: &Object, c: &WithTrigger, queue: &DispatcherQueue) {
    let last = c.set_mode(obj, ButtonMode::Message);
    queue.pump(0).expect("idle");
    assert!(c.is_message_state());
    assert_eq!(get(&c.message_text, "Visibility"), Value::Enum(0));
    assert!(!c.is_trigger_state());
    assert!(last);
}

#[test]
fn when_visual_state_in_user_control_with_trigger_max() {
    let (obj, c) = task_control();
    c.set_trigger_size(100_000.);
    let (_root, queue) = attach(&obj);
    assert!(c.is_task_state());
    assert!(!c.is_trigger_state());
    override_trigger(&obj, &c, &queue);
}

#[test]
fn when_visual_state_in_user_control_with_trigger_min() {
    let (obj, c) = task_control();
    let (_root, queue) = attach(&obj);
    assert!(c.is_trigger_state());
    override_trigger(&obj, &c, &queue);
}
