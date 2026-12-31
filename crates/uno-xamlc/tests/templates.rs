//! Compare generated recipes and loader recipes through the public runtime APIs.
#[path = "generated/templates/mod.rs"]
mod generated;

use std::sync::Arc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Control, DataTemplate, Frame, FrameworkElement, FrameworkTemplate, ItemsPanelTemplate,
    TextBlock, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{FixedSystemSettings, framework_theming as theming};
use uno_styling::{
    ResourceDictionary as Dictionary, ResourceKey, Setter, SetterBaseCollection, Style,
};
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

fn own(dict: &Object, key: impl Into<ResourceKey>) -> Object {
    object(Dictionary::lookup_own(dict, &key.into()).expect("local resource"))
}

#[test]
fn dictionary_scopes_styles_and_sharing_match_loader() {
    let compiled = generated::dictionaries::build();
    let loaded = XamlReader::load(DICTIONARIES, None).expect("dictionary");
    for dict in [&compiled, &loaded] {
        assert_eq!(Dictionary::merged_count(dict), 1);
        let merged = Dictionary::merged_at(dict, 0).expect("merged");
        assert!(Dictionary::lookup_own(dict, &"Merged".into()).is_none());
        assert!(Dictionary::lookup_own(&merged, &"Base".into()).is_none());
        assert!(Dictionary::lookup_own(dict, &"Surface".into()).is_none());
        // Resolve both styles before the base, which is defined later in the outer dictionary.
        let implicit = own(dict, TypeIndex(TYPE_BUTTON));
        let inner = own(&merged, "Merged");
        let base = own(dict, "Base");
        for (style, count) in [(&implicit, 1), (&inner, 0), (&base, 1)] {
            assert_eq!(style.type_index(), TypeIndex(TYPE_STYLE));
            assert_eq!(Style::target_type(style), Some(TypeIndex(TYPE_BUTTON)));
            assert_eq!(SetterBaseCollection::len(&Style::setters(style)), count);
        }
        assert!(Style::based_on(&base).is_none());
        for style in [&implicit, &inner] {
            assert!(Style::based_on(style).expect("base").ptr_eq(&base));
        }
        let height = SetterBaseCollection::get_at(&Style::setters(&implicit), 0).expect("height");
        assert!(matches!(Setter::value(&height), Value::F64(42.0)));
        let padding = SetterBaseCollection::get_at(&Style::setters(&base), 0).expect("padding");
        assert!(
            matches!(Setter::value(&padding),Value::Struct(uno_props::StructValue::Thickness(t)) if t.left == 8.0)
        );
        let shared = own(dict, "SharedBrush");
        assert!(shared.ptr_eq(&own(dict, "SharedBrush")));
        assert!(shared.ptr_eq(&own(dict, "Alias")));
        assert!(!own(dict, "FreshBrush").ptr_eq(&own(dict, "FreshBrush")));
        for (name, theme, hc) in [
            ("Light", Theme::Light, false),
            ("Default", Theme::Dark, false),
            ("HighContrast", Theme::Light, true),
        ] {
            let slot = Dictionary::theme_dictionary(dict, name).expect("theme dictionary");
            let surface = own(&slot, "Surface");
            assert_eq!(surface.type_index(), TypeIndex(TYPE_SOLIDCOLORBRUSH));
            let themed =
                object(Dictionary::lookup(dict, &"Themed".into(), theme, hc).expect("theme alias"));
            assert!(themed.ptr_eq(&surface), "{name}");
            let reference = Dictionary::theme_dictionary(&loaded, name).expect("loaded theme");
            assert_eq!(
                SolidColorBrush::color(&surface),
                SolidColorBrush::color(&own(&reference, "Surface"))
            );
        }
    }
    for key in ["SharedBrush", "FreshBrush", "Alias"] {
        assert_eq!(
            own(&compiled, key).type_index(),
            own(&loaded, key).type_index()
        );
        assert_eq!(
            SolidColorBrush::color(&own(&compiled, key)),
            SolidColorBrush::color(&own(&loaded, key))
        );
    }
    assert!(uno_xaml::take_deferred_errors().is_empty());
}

#[test]
fn data_and_panel_templates_have_private_instances() {
    let compiled = navigate(generated::data_templates::register());
    let loaded = XamlReader::load(DATA, None).expect("load");
    for page in [&compiled, &loaded] {
        let host = FrameworkElement::find_name(page, "Host").expect("host");
        let items = FrameworkElement::find_name(page, "Items").expect("items");
        assert_eq!(host.type_index(), TypeIndex(TYPE_CONTENTCONTROL));
        assert_eq!(items.type_index(), TypeIndex(TYPE_ITEMSCONTROL));
        let data = object(host.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE)));
        let root = DataTemplate::load_content(&data).expect("template root");
        let other = DataTemplate::load_content(&data).expect("second root");
        assert_eq!(root.type_index(), TypeIndex(TYPE_STACKPANEL));
        let title = FrameworkElement::find_name(&root, "Title").expect("title");
        assert!(!title.ptr_eq(&FrameworkElement::find_name(&other, "Title").expect("other title")));
        assert!(matches!(TextBlock::text(&title),Value::Str(text) if &*text=="From template"));
        assert_eq!(color(&title, PROP_TEXTBLOCK_FOREGROUND).g, 128);
        assert!(FrameworkElement::find_name(page, "Title").is_none());
        let template = object(items.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSPANEL)));
        let panel = ItemsPanelTemplate::load_content(&template, &items).expect("panel");
        assert_eq!(panel.type_index(), TypeIndex(TYPE_GRID));
        assert!(FrameworkElement::find_name(page, "PanelRoot").is_none());
    }
    assert!(uno_xaml::take_deferred_errors().is_empty());
}

#[test]
fn dictionary_errors_are_positioned() {
    let source = DICTIONARIES.replace(
        "<ResourceDictionary>",
        "<ResourceDictionary Source=\"other.xaml\">",
    );
    let error = compile(&source).expect_err("Source");
    assert!(error.message().contains("dictionary URIs"), "{error}");
    assert_eq!(error.position().line, 15);
    assert!(error.position().column > 1);
    let error = compile(&DICTIONARIES.replace("FreshBrush", "SharedBrush")).expect_err("duplicate");
    assert!(
        error.message().contains("duplicate resource key"),
        "{error}"
    );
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
    let template = Control::template(&button).expect("control template");
    let origin = FrameworkTemplate::origin(&template).expect("template origin");
    assert_eq!((origin.line, origin.column), (9, 21));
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
    let normal = &VisualStateGroup::states(&groups[0])[0];
    assert_eq!(VisualState::state_triggers(normal).len(), 1);
    assert_eq!(
        VisualState::storyboard(normal)
            .expect("storyboard")
            .type_index(),
        TypeIndex(TYPE_STORYBOARD)
    );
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
        profile: Some(uno_xaml::namespace::PlatformProfile::WebAssembly),
        code_behind_dir: None,
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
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
