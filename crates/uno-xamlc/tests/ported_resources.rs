//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Xaml/Test_Control.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/MyResourceLoader.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/VisualStateUserControlWithTrigger.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/VisualStateUserControlWithoutTrigger.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/StylesTestControl.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/BooleanToBrushConverter.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Xaml/Subclassed_Dictionary.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Controls/ThemeResource_Named_ResourceDictionary_Override.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Controls/When_xName_In_Dictionary_Reference_Equality.xaml.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs

#[path = "generated/ported_resources/mod.rs"]
mod generated;

use generated::{
    test_control::TestControl, test_page::TestPage, test_page_other::TestPageOther,
    theme_resource_in_visual_states_page::ThemeResourceInVisualStatesPage,
    visual_state_user_control_with_trigger::VisualStateUserControlWithTrigger as WithTrigger,
    visual_state_user_control_without_trigger::VisualStateUserControlWithoutTrigger as WithoutTrigger,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use uno_base::{Strong, Weak};
use uno_binding::{ValueConverter, ValueConverterObject};
use uno_dispatch::DispatcherQueue;
use uno_element::{
    AdaptiveTrigger, ContentRoot, Control, DataTemplate, DependencyObjectCollection,
    GradientStopCollection, Page, VisualStateGroup, VisualStateManager, activate_type,
};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_by_name},
    tables::*,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, StructValue, Theme, Value};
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
    register_types();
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
    assert_brush(get(&control.test_text_block, "Foreground"), "#DE000000");
}

fn switch_to_dark() {
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings::dark()));
    framework_theming::notify_system_settings_changed();
}

fn get(obj: &Object, name: &str) -> Value {
    obj.get_value(property_by_name(obj.type_index(), name).expect(name))
}

#[test]
fn when_system_theme_resource_dark() {
    setup();
    switch_to_dark();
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
    switch_to_dark();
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
    switch_to_dark();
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
    switch_to_dark();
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
        switch_to_dark();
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
        switch_to_dark();
        go_to(control, "HighArduousness");
        assert_eq!(get(inner, "Arduousness"), Value::F64(47.));
    });
}

#[test]
fn when_theme_resource_in_visual_states_setter_theme_changed() {
    visual_states(|control, inner| {
        go_to(control, "HighPilleability");
        assert_eq!(get(inner, "Pilleability"), Value::F64(29.));
        switch_to_dark();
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
        switch_to_dark();
        go_to(control, "HighPilleability");
        assert_eq!(get(inner, "Pilleability"), Value::F64(47.));
    });
}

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

struct BooleanToBrushConverter(Weak<DependencyObject>);

impl ValueConverter for BooleanToBrushConverter {
    fn convert(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        let Value::Bool(b) = value else {
            return Ok(Some(Value::Null));
        };
        Ok(self
            .0
            .upgrade()
            .map(|obj| get(&obj, if *b { "TrueValue" } else { "FalseValue" })))
    }
    fn convert_back(
        &self,
        _: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        Err("ConvertBack is not supported".into())
    }
}

struct MyConverter(Object);
impl ValueConverter for MyConverter {
    fn convert(
        &self,
        _: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        let first = object(DependencyObjectCollection::get_at(&self.0, 0).expect("Values[0]"));
        Ok(Some(get(&first, "Value")))
    }
    fn convert_back(
        &self,
        value: &Value,
        ty: TypeIndex,
        parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        self.convert(value, ty, parameter, language)
    }
}

fn register_factory(name: &str, create: fn(TypeIndex) -> Object) {
    let ty = type_by_name(name).expect(name);
    uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: ty,
        base: uno_element::find_vtable(ty),
        create: Some(create),
        ..ClassVTable::EMPTY
    })));
}

fn register_types() {
    generated::register_all();
    register_factory("Uno.UI.Tests.App.Views.BooleanToBrushConverter", |ty| {
        let obj = DependencyObject::with_type(ty, uno_element::find_vtable(ty).expect("class"));
        let converter: Rc<dyn ValueConverter> = Rc::new(BooleanToBrushConverter(obj.downgrade()));
        obj.set_class_data(converter);
        obj
    });
    register_factory("Uno.UI.Tests.App.Xaml.MyConverter", |ty| {
        let obj = DependencyObject::with_type(ty, uno_element::find_vtable(ty).expect("class"));
        let list = DependencyObjectCollection::create();
        obj.set_value(
            property_by_name(ty, "Values").expect("Values"),
            Value::Object(list.clone()),
        )
        .expect("list");
        let converter: Rc<dyn ValueConverter> = Rc::new(MyConverter(list));
        obj.set_class_data(converter);
        obj
    });
}

fn source(name: &str) -> Object {
    let dict = Dictionary::create();
    let uri = format!(
        "ms-appx:///Windows_UI_Xaml/Controls/ThemeResource_Named_ResourceDictionary_Override_{name}.xaml"
    );
    Dictionary::set_source(&dict, &uri).expect("Source");
    object(Dictionary::load_source(&dict).expect("dictionary"))
}

#[test]
fn theme_resource_named_resource_dictionary_override() {
    use generated::theme_resource_named_resource_dictionary_override as page;
    setup();
    register_factory(
        "Uno.UI.Tests.Windows_UI_Xaml.Controls.ThemeResource_Named_ResourceDictionary_Override_Custom",
        |ty| {
            thread_local! {
                static RED: Cell<bool> = const { Cell::new(false) };
            }
            let color = RED.with(|red| {
                red.set(!red.get());
                if red.get() { "Red" } else { "Green" }
            });
            let dict = Dictionary::create_subclass(uno_element::find_vtable(ty).expect("class"));
            let brush = source("MyBrush");
            Dictionary::merge(&brush, &source(color)).expect("color");
            Dictionary::merge(&dict, &brush).expect("brush");
            dict
        },
    );
    let (obj, c) = create::<page::ThemeResourceNamedResourceDictionaryOverride>(page::register);
    let _root = attach(&obj);
    assert_brush(get(&c.border01, "Background"), "Red");
    assert_brush(get(&c.border02, "Background"), "Blue");
    assert_brush(get(&c.border03, "Background"), "Green");
}

fn subclass() -> Object {
    register_types();
    activate_type(generated::subclassed_dictionary::register()).expect("Subclassed_Dictionary")
}

fn lookup(dict: &Object, key: &str) -> Value {
    Dictionary::lookup(dict, &key.into(), Theme::Light, false).expect(key)
}

fn resources(obj: &Object) -> Object {
    object(get(obj, "Resources"))
}

#[test]
fn when_by_type_from_code() {
    let dict = subclass();
    assert_eq!(
        lookup(&dict, "ProblemFreePhilosophy"),
        Value::Str("Hakuna Matata".into())
    );
    assert_brush(lookup(&dict, "PerilousColorBrush"), "WhiteSmoke");
    assert_eq!(
        lookup(&dict, "NeverBotheredMeAnyway"),
        Value::Str("The Cold".into())
    );
}

#[test]
fn when_by_type_with_template() {
    let dict = subclass();
    let template = object(lookup(&dict, "UproariousTemplate"));
    assert_eq!(template.type_index(), TypeIndex(TYPE_DATATEMPLATE));
    let content = DataTemplate::load_content(&template).expect("template content");
    assert_eq!(content.type_index(), TypeIndex(TYPE_CHECKBOX));
}

#[test]
fn when_nested_static_resource() {
    let dict = subclass();
    let converter = object(lookup(&dict, "InnerResourceConverter"));
    assert_eq!(
        Some(converter.type_index()),
        type_by_name("Uno.UI.Tests.App.Xaml.MyConverter")
    );
    let brush = object(lookup(&dict, "PerilousColorBrush"));
    let text = lookup(&dict, "ProblemFreePhilosophy");
    let values = object(get(&converter, "Values"));
    let first = object(DependencyObjectCollection::get_at(&values, 0).expect("Values[0]"));
    assert!(brush.ptr_eq(&object(get(&first, "Value"))));
    assert_eq!(text, get(&converter, "Value"));
    let result = ValueConverterObject::converter(&converter)
        .expect("converter")
        .convert(&Value::Null, TypeIndex(0), &Value::Null, "")
        .expect("convert")
        .expect("brush");
    assert!(brush.ptr_eq(&object(result)));
}

#[test]
fn when_by_x_name_and_key_in_element_resources() {
    setup();
    let (obj, c) = create::<TestControl>(generated::test_control::register);
    let stops = |brush| GradientStopCollection::size(&object(get(brush, "GradientStops")));
    assert_eq!(stops(&c.subliminal_gradient_brush_by_name), 2);
    let brush = object(lookup(&resources(&obj), "SubliminalGradientBrush"));
    assert_eq!(brush.type_index(), TypeIndex(TYPE_LINEARGRADIENTBRUSH));
    assert_eq!(stops(&brush), 2);
    assert!(brush.ptr_eq(&c.subliminal_gradient_brush_by_name));
}

#[test]
fn when_x_name_in_dictionary_reference_equality() {
    use generated::when_x_name_in_dictionary_reference_equality as page;
    setup();
    let (obj, c) = create::<page::WhenXNameInDictionaryReferenceEquality>(page::register);
    // When_xName_In_Dictionary_Reference_Equality.xaml.cs, after InitializeComponent.
    c.mutable_brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(
                uno_types::color_from_string("Green").expect("color"),
            )),
        )
        .expect("MutableBrush.Color");
    let dict = resources(&obj);
    assert!(Dictionary::contains_key(
        &dict,
        &"MutableBrush".into(),
        Theme::Light,
        false
    ));
    assert!(
        c.mutable_brush
            .ptr_eq(&object(lookup(&dict, "MutableBrush")))
    );
    let background = get(&c.test_border, "Background");
    assert!(c.mutable_brush.ptr_eq(&object(background.clone())));
    assert_brush(background, "Green");
}

#[test]
fn when_direct_local_assignation_from_source() {
    setup();
    let (_obj, c) = create::<TestPage>(generated::test_page::register);
    assert_brush(
        lookup(&resources(&c.test_stack_panel), "NotInAppResources"),
        "Cyan",
    );
}

#[test]
fn when_external_source() {
    setup();
    let (_obj, c) = create::<TestPage>(generated::test_page::register);
    assert_brush(
        lookup(&resources(&c.test_relative_panel), "BituminousColorBrush"),
        "SlateGray",
    );
}

#[test]
fn when_local_source_absolute() {
    setup();
    let (_obj, c) = create::<TestPage>(generated::test_page::register);
    assert_brush(
        lookup(&resources(&c.test_border), "FerociousColorBrush"),
        "Fuchsia",
    );
}

#[test]
fn when_resource_in_merged_source_xaml_element() {
    setup();
    let (_obj, c) = create::<TestControl>(generated::test_control::register);
    assert_brush(
        lookup(&resources(&c.test_grid), "AbominableColorBrush"),
        "Teal",
    );
}

fn set_context(text: &Object, b: bool) {
    text.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        Value::Bool(b),
    )
    .expect("DataContext");
}

#[test]
fn when_local_dictionary_intra_reference() {
    setup();
    let (_obj, c) = create::<TestControl>(generated::test_control::register);
    set_context(&c.test_text_block2, false);
    assert_brush(get(&c.test_text_block2, "Foreground"), "LimeGreen");
}

#[test]
fn when_local_lexically_forward() {
    setup();
    let (_obj, c) = create::<TestPage>(generated::test_page::register);
    set_context(&c.test_text_block2, true);
    assert_brush(get(&c.test_text_block2, "Foreground"), "MidnightBlue");
}

#[test]
fn when_merged_dictionary_local() {
    setup();
    assert!(!Dictionary::contains_key(
        &Application::resources(),
        &"NotInAppResources".into(),
        Theme::Light,
        false
    ));
    let (_obj, c) = create::<TestControl>(generated::test_control::register);
    set_context(&c.test_text_block2, true);
    assert_brush(get(&c.test_text_block2, "Foreground"), "Orange");
}

#[test]
fn when_merged_dictionary_style() {
    setup();
    assert!(!Dictionary::contains_key(
        &Application::resources(),
        &"NotInAppResources".into(),
        Theme::Light,
        false
    ));
    let (obj, c) = create::<TestPage>(generated::test_page::register);
    let (root, _queue) = attach(&obj);
    uno_element::update_layout(&root).expect("layout");
    assert_brush(get(&c.test_progress_ring, "Foreground"), "Fuchsia");
}

#[test]
fn when_merged_xaml_by_type() {
    setup();
    let (_obj, c) = create::<TestPage>(generated::test_page::register);
    assert_eq!(
        get(&c.test_subclassed_dictionary_text_block, "Text"),
        Value::Str("Hakuna Matata".into())
    );
}

#[test]
fn when_xaml_by_type_ref_equality() {
    setup();
    let (_obj, c) = create::<TestPageOther>(generated::test_page_other::register);
    assert_eq!(
        resources(&c.test_grid1).type_index(),
        generated::subclassed_dictionary::register()
    );
    let first = get(&c.test_border1, "Background");
    let second = get(&c.test_border2, "Background");
    assert_brush(first.clone(), "WhiteSmoke");
    assert_brush(second.clone(), "WhiteSmoke");
    assert!(!object(first).ptr_eq(&object(second)));
}

// uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_StaticResource.cs:393-403,
// When_Implicit_Conversion: a string resource on an object property (KeySpline).
#[test]
fn when_implicit_conversion() {
    setup();
    let (obj, _c) = create::<TestPage>(generated::test_page::register);
    let frame = object(lookup(&resources(&obj), "FineSpline"));
    let spline = object(get(&frame, "KeySpline"));
    let point = |x, y| Value::Struct(StructValue::Point(uno_types::Point { x, y }));
    assert_eq!(get(&spline, "ControlPoint1"), point(0.6, 0.));
    assert_eq!(get(&spline, "ControlPoint2"), point(0., 0.7));
}
