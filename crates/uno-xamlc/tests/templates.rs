//! Compare generated recipes and loader recipes through the public runtime APIs.
#[path = "generated/templates/mod.rs"]
mod generated;

use std::sync::Arc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Control, Frame, FrameworkElement, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{FixedSystemSettings, framework_theming as theming};
use uno_types::Color;
use uno_xaml::XamlReader;

type Object = Strong<DependencyObject>;
const STYLED: &str = include_str!("fixtures/templates/StyledPage.xaml");
const DICTIONARIES: &str = include_str!("fixtures/templates/Dictionaries.xaml");
const DATA: &str = include_str!("fixtures/templates/DataTemplates.xaml");

#[test]
fn dictionary_and_data_recipes_compile() {
    for markup in [DICTIONARIES, DATA] {
        XamlReader::load(markup, None).expect("valid loader fixture");
        let result = compile(markup);
        assert!(result.is_ok(), "expected compiled recipe, got {result:?}");
    }
}

fn object(value: Value) -> Object {
    let Value::Object(obj) = value else {
        panic!("expected object")
    };
    obj
}

fn navigate(ty: TypeIndex) -> Object {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, ty, None).expect("navigate"));
    queue.pump(0).expect("UI thread");
    object(Frame::content(&frame))
}

fn color(obj: &DependencyObject, prop: u32) -> Color {
    SolidColorBrush::color(&object(obj.get_value(PropertyIndex(prop)))).expect("brush color")
}

fn exercise(page: &Object) -> [Color; 6] {
    let button = FrameworkElement::find_name(page, "Action").expect("button");
    let surface = FrameworkElement::find_name(page, "Surface").expect("page border");
    Control::apply_template(&button).expect("apply");
    let root = Control::get_template_child(&button, "Root").expect("root");
    let presenter = Control::get_template_child(&button, "ContentPresenter").expect("presenter");
    assert_eq!(root.type_index(), TypeIndex(TYPE_BORDER));
    assert_eq!(presenter.type_index(), TypeIndex(TYPE_CONTENTPRESENTER));
    assert_eq!(color(&presenter, PROP_CONTENTPRESENTER_BACKGROUND).b, 255);
    let groups = VisualStateManager::visual_state_groups(&root);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        VisualStateGroup::name(&groups[0]).as_deref(),
        Some("CommonStates")
    );
    let names: Vec<_> = VisualStateGroup::states(&groups[0])
        .iter()
        .map(|s| VisualState::name(s).expect("state name"))
        .collect();
    assert_eq!(names, ["Normal", "PointerOver", "Pressed"]);
    let initial = color(&root, PROP_BORDER_BACKGROUND);
    assert_eq!(initial, color(&button, PROP_CONTROL_BACKGROUND));
    button
        .set_value(
            PropertyIndex(PROP_CONTROL_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("Red").expect("red")),
        )
        .expect("set");
    let bound = color(&root, PROP_BORDER_BACKGROUND);
    assert_ne!(initial, bound);
    assert_eq!(bound, color(&button, PROP_CONTROL_BACKGROUND));
    assert!(VisualStateManager::go_to_state(
        &button,
        "PointerOver",
        false
    ));
    assert_ne!(bound, color(&root, PROP_BORDER_BACKGROUND));
    let snapshot = |theme| {
        let low = color(&surface, PROP_BORDER_BACKGROUND);
        let medium = color(&root, PROP_BORDER_BACKGROUND);
        assert_eq!(color(&root, PROP_BORDER_BORDERBRUSH), low);
        for (key, actual) in [
            ("SystemControlBackgroundBaseLowBrush", low),
            ("SystemControlHighlightBaseMediumBrush", medium),
        ] {
            let expected =
                object(theming::built_in_system_resource(key, theme, false).expect("system brush"));
            assert_eq!(Some(actual), SolidColorBrush::color(&expected));
        }
        (low, medium)
    };
    theming::register_theme_root(page);
    let (light, over) = snapshot(Theme::Light);
    theming::install_system_settings(Arc::new(FixedSystemSettings::dark()));
    theming::notify_system_settings_changed();
    let (dark, dark_over) = snapshot(Theme::Dark);
    assert_ne!(light, dark);
    assert_ne!(over, dark_over);
    theming::unregister_theme_root(page);
    [initial, bound, light, over, dark, dark_over]
}

#[test]
fn tracer_styled_page_template_and_theme_flip() {
    generated::register_all();
    theming::install_system_settings(Arc::new(FixedSystemSettings::light()));
    let compiled = exercise(&navigate(generated::styled_page::register()));
    theming::install_system_settings(Arc::new(FixedSystemSettings::light()));
    let loaded = exercise(&XamlReader::load(STYLED, None).expect("load"));
    assert_eq!(compiled, loaded);
    assert!(uno_xaml::take_deferred_errors().is_empty());
    theming::clear_system_settings();
}

fn compile(text: &str) -> Result<(), uno_xamlc::CompileError> {
    let dir = std::env::temp_dir().join(format!(
        "xamlc-templates-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).expect("directory");
    std::fs::write(dir.join("Example.xaml"), text).expect("fixture");
    let result = uno_xamlc::generate(&uno_xamlc::Job {
        xaml_dir: dir.clone(),
        out_dir: dir.join("out"),
        profile: uno_xaml::namespace::PlatformProfile::WebAssembly,
        types_file: None,
    });
    std::fs::remove_dir_all(dir).expect("remove fixture");
    result
}

#[test]
fn control_template_rejects_x_bind_at_the_attribute() {
    let error = compile(&STYLED.replace("{TemplateBinding Background}", "{x:Bind Background}"))
        .expect_err("x:Bind");
    assert!(error.message().contains("x:Bind"), "{error}");
    assert_eq!(error.position().line, 10);
    assert!(error.position().column > 1);
}
