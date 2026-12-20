//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Xaml/Test_Control.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/MyResourceLoader.cs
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
