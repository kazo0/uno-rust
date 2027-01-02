//! DataTemplate binding through both the DataContext and phasing host contracts.
#[path = "fixtures/xbind_templates/TextDecorationsBinding.xaml.rs"]
mod decorations;
pub use decorations::TextDecorationsBindingCode;
#[path = "generated/xbind_templates/mod.rs"]
pub mod generated;
#[path = "fixtures/xbind_templates/UserControl_WriteOnlyProperty_UserControl.xaml.rs"]
mod write_only;
#[path = "fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml.rs"]
mod null_view_model;
pub use null_view_model::TextBoxXBindTwoWayNullViewModelCode;
#[path = "fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml.rs"]
mod two_way_text;
pub use two_way_text::{Vm, WhenTwoWayTextBindingCode};

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    ContentControl, ContentRoot, DataTemplate, FrameworkElement, ItemCollection, ItemsControl,
    TextBlock, VisualTreeHelper, activate, activate_type,
    repeater::{ItemsRepeater, PHASE_REACHED_END, get_data_template_component},
};
use uno_host::HostCallbacks;
use uno_meta::{
    metadata_api::{PropertyIndex, property_by_name},
    tables::*,
};
use uno_props::{DependencyObject, Value};

type Object = Strong<DependencyObject>;

fn queue() -> DispatcherQueue {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let q = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    q
}

fn load(page: &Object) -> ContentRoot {
    let window = ContentRoot::new();
    window.set_size(uno_types::SizeF {
        width: 500.0,
        height: 2000.0,
    });
    window.set_root_visual(Some(page.clone())).unwrap();
    uno_element::update_layout(&window).unwrap();
    window
}

fn item(name: &str) -> Object {
    let obj = activate("fixtures.ItemModel").unwrap();
    obj.set_value(
        property_by_name(obj.type_index(), "Name").unwrap(),
        Value::Str(name.into()),
    )
    .unwrap();
    obj
}

fn host(page: &Object, name: &str) -> Object {
    FrameworkElement::find_name(page, name).unwrap()
}

#[test]
fn api_and_compiled_item_types_use_metadata_and_release_observers() {
    let _q = queue();
    let page = activate_type(generated::content_host::register()).unwrap();
    let context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    let api = DataTemplate::load_content(&host(&page, "Api")).unwrap();
    let source = TextBlock::create();
    let text = PropertyIndex(PROP_TEXTBLOCK_TEXT);
    let before = source.property_changed_callback_count(text);
    api.set_value(context, Value::Object(source.clone()))
        .unwrap();
    TextBlock::set_text(&source, Value::Str("updated".into())).unwrap();
    assert_eq!(TextBlock::text(&api), Value::Str("updated".into()));
    assert_eq!(source.property_changed_callback_count(text), before + 1);
    drop(api);
    assert_eq!(source.property_changed_callback_count(text), before);

    let compiled = DataTemplate::load_content(&host(&page, "Compiled")).unwrap();
    let width = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
    page.set_value(width, Value::F64(71.0)).unwrap();
    compiled
        .set_value(context, Value::Object(page.clone()))
        .unwrap();
    assert_eq!(compiled.get_value(width), Value::F64(71.0));
}

/// The listener on the DataContext belongs to the port, see `xbind.rs`.
#[test]
fn a_template_hears_of_its_context_where_the_app_does_not() {
    let _q = queue();
    let root = DataTemplate::load_content(&content_template()).unwrap();
    let context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    let _quiet = uno_props::handler_nesting::without_app_listeners();
    root.set_value(context, Value::Object(item("A"))).unwrap();
    assert_eq!(TextBlock::text(&root), Value::Str("A".into()));
}

fn content_template() -> Object {
    let page = activate_type(generated::content_host::register()).unwrap();
    let host = host(&page, "Host");
    let Value::Object(template) =
        host.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE))
    else {
        panic!("template")
    };
    template
}

#[test]
fn tracer_content_template_xbind_follows_content() {
    let q = queue();
    let page = activate_type(generated::content_host::register()).unwrap();
    let control = host(&page, "Host");
    ContentControl::set_content(&control, Value::Object(item("A"))).unwrap();
    let _window = load(&page);
    q.pump(0).unwrap();
    let root = ContentControl::content_template_root(&control).unwrap();
    assert_eq!(TextBlock::text(&root), Value::Str("A".into()));
    ContentControl::set_content(&control, Value::Object(item("B"))).unwrap();
    q.pump(1).unwrap();
    assert!(
        ContentControl::content_template_root(&control)
            .unwrap()
            .ptr_eq(&root)
    );
    assert_eq!(TextBlock::text(&root), Value::Str("B".into()));
    ContentControl::set_content(
        &control,
        Value::Object(uno_element::DependencyObjectCollection::create()),
    )
    .unwrap();
    q.pump(2).unwrap();
    assert_eq!(
        TextBlock::text(&root),
        root.default_value_for(PropertyIndex(PROP_TEXTBLOCK_TEXT))
    );
}

#[test]
fn dropping_root_releases_context_slot() {
    let _q = queue();
    let template = content_template();
    let before = generated::helpers::events::live_slots();
    let root = DataTemplate::load_content(&template).unwrap();
    assert_eq!(generated::helpers::events::live_slots(), before + 1);
    let weak = root.downgrade();
    drop(root);
    assert!(weak.upgrade().is_none());
    assert_eq!(generated::helpers::events::live_slots(), before);
}

fn child(root: &Object, index: i32) -> Object {
    VisualTreeHelper::get_child(root, index).unwrap()
}

fn text(root: &Object, index: i32) -> Value {
    TextBlock::text(&child(root, index))
}

fn repeater_page() -> (Object, Object) {
    let page = activate_type(generated::repeater_phases::register()).unwrap();
    let repeater = host(&page, "Repeater");
    (page, repeater)
}

#[test]
fn repeater_drains_sparse_phases_and_reuses_roots() {
    let _q = queue();
    let (page, repeater) = repeater_page();
    let source = ItemCollection::create();
    let models: Vec<_> = (0..50).map(|i| item(&format!("item {i}"))).collect();
    for model in &models {
        ItemCollection::append(&source, Value::Object(model.clone()));
    }
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).unwrap();
    let window = load(&page);
    let roots: Vec<_> = (0..50)
        .map(|i| ItemsRepeater::try_get_element(&repeater, i).expect("realized"))
        .collect();
    let empty = child(&roots[0], 1).default_value_for(PropertyIndex(PROP_TEXTBLOCK_TEXT));
    for (i, root) in roots.iter().enumerate() {
        assert_eq!(text(root, 0), Value::Str(format!("item {i}").into()));
        assert_eq!(text(root, 1), empty);
        assert_eq!(text(root, 2), empty);
    }
    // An inherited context must not run the later phases or replace the item.
    repeater
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            Value::Object(item("outer")),
        )
        .unwrap();
    assert!(uno_element::prepare_frame(&window, 16_000_000).unwrap());
    assert!(
        roots
            .iter()
            .any(|r| text(r, 2) != empty && text(r, 1) == empty)
    );
    for time in 2..=6 {
        uno_element::prepare_frame(&window, time * 16_000_000).unwrap();
    }
    for (i, root) in roots.iter().enumerate() {
        for index in 0..3 {
            assert_eq!(text(root, index), Value::Str(format!("item {i}").into()));
        }
    }
    ItemCollection::clear(&source);
    uno_element::update_layout(&window).unwrap();
    let name = property_by_name(models[0].type_index(), "Name").unwrap();
    assert!(
        models
            .iter()
            .all(|m| m.property_changed_callback_count(name) == 0)
    );
    ItemCollection::append(&source, Value::Object(item("new")));
    uno_element::update_layout(&window).unwrap();
    let reused = ItemsRepeater::try_get_element(&repeater, 0).unwrap();
    assert!(roots.iter().any(|r| r.ptr_eq(&reused)));
    assert_eq!(text(&reused, 0), Value::Str("new".into()));
    assert_eq!(text(&reused, 1), empty);
    assert_eq!(text(&reused, 2), empty);
    uno_element::prepare_frame(&window, 120_000_000).unwrap();
    assert_eq!(text(&reused, 1), Value::Str("new".into()));
    assert_eq!(text(&reused, 2), Value::Str("new".into()));
}

#[test]
fn phase_zero_detaches_and_recycle_rearms_context() {
    let _q = queue();
    let (_page, repeater) = repeater_page();
    let template = ItemsRepeater::item_template(&repeater).unwrap();
    let root = DataTemplate::load_content(&template).unwrap();
    let context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    let component = get_data_template_component(&root).unwrap();
    let a = item("first");
    let name = property_by_name(a.type_index(), "Name").unwrap();
    let value = Value::Object(a.clone());
    assert_eq!(component.process_bindings(&value, 0, 0), 1);
    assert_eq!(root.property_changed_callback_count(context), 0);
    root.set_value(context, Value::Object(item("ignored")))
        .unwrap();
    assert_eq!(text(&root, 0), Value::Str("first".into()));
    assert_eq!(component.process_bindings(&value, -1, 1), 3);
    assert_eq!(text(&root, 2), Value::Str("first".into()));
    assert_ne!(text(&root, 1), Value::Str("first".into()));
    assert_eq!(component.process_bindings(&value, -1, 3), PHASE_REACHED_END);
    child(&root, 2)
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_TEXT),
            Value::Str("edited".into()),
        )
        .unwrap();
    assert_eq!(a.get_value(name), Value::Str("edited".into()));
    assert_eq!(text(&root, 0), Value::Str("edited".into()));
    assert_eq!(text(&root, 1), Value::Str("first".into()));
    component.recycle();
    assert_eq!(root.property_changed_callback_count(context), 1);
    assert_eq!(a.property_changed_callback_count(name), 0);
    root.set_value(context, Value::Object(item("next")))
        .unwrap();
    for i in 0..3 {
        assert_eq!(text(&root, i), Value::Str("next".into()));
    }
}

#[test]
fn list_and_grid_apply_all_phases_on_context_change() {
    let _q = queue();
    let page = activate_type(generated::list_hosts::register()).unwrap();
    let views = [host(&page, "ListViewHost"), host(&page, "GridViewHost")];
    for view in &views {
        for i in 0..5 {
            ItemCollection::append(
                &ItemsControl::items(view),
                Value::Object(item(&format!("row {i}"))),
            );
        }
    }
    let _window = load(&page);
    for view in views {
        for i in 0..5 {
            let container = ItemsControl::container_from_index(&view, i).unwrap();
            let root = ContentControl::content_template_root(&container).unwrap();
            for child in 0..2 {
                assert_eq!(text(&root, child), Value::Str(format!("row {i}").into()));
            }
            root.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
                Value::I32(1),
            )
            .unwrap();
            assert_eq!(text(&root, 0), Value::Str("missing".into()));
        }
    }
}

fn invalid(markup: &str, token: &str, reason: &str) {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xbind_templates");
    let job = uno_xamlc::Job {
        xaml_dir: dir.clone(),
        code_behind_dir: Some(dir.clone()),
        types_file: Some(dir.join("xamlc-types.json")),
        theme: None,
        class_less_name: None,
        rust_types_file: None,
        out_dir: Default::default(),
        profile: Some(uno_xaml::namespace::PlatformProfile::SkiaDesktop),
    };
    let header = include_str!("fixtures/xbind_templates/ContentHost.xaml")
        .split("    <ContentControl")
        .next()
        .unwrap();
    let source = format!("{header}{markup}\n</Page>");
    let column = markup.find(token).unwrap() + 1;
    let err = uno_xamlc::compile(&job, &[("ContentHost.xaml".into(), source)].into())
        .unwrap_err()
        .to_string();
    assert!(
        err.starts_with(&format!("ContentHost.xaml:4:{column}:")) && err.contains(reason),
        "{err}"
    );
}

#[test]
fn phase_outside_template() {
    invalid(r#"<TextBlock x:Phase="1"/>"#, "x:Phase", "DataTemplate");
}
#[test]
fn non_integer_phase() {
    invalid(
        r#"<DataTemplate x:DataType="local:ItemModel"><TextBlock x:Phase="late"/></DataTemplate>"#,
        "x:Phase",
        "integer",
    );
}
#[test]
fn missing_data_type() {
    invalid(
        r#"<DataTemplate><TextBlock Text="{x:Bind Name}"/></DataTemplate>"#,
        "Text=",
        "x:DataType",
    );
}
#[test]
fn control_template_binding() {
    invalid(
        r#"<ControlTemplate><TextBlock Text="{x:Bind Name}"/></ControlTemplate>"#,
        "Text=",
        "ControlTemplate",
    );
    invalid(
        r#"<ControlTemplate><Button Click="{x:Bind Click}"/></ControlTemplate>"#,
        "Click=",
        "ControlTemplate",
    );
}
#[test]
fn native_struct_data_type() {
    invalid(
        r#"<DataTemplate x:DataType="local:NativeItem"><TextBlock Text="{x:Bind Name}"/></DataTemplate>"#,
        "x:DataType",
        "DependencyObject",
    );
}
#[test]
fn unknown_item_property() {
    invalid(
        r#"<DataTemplate x:DataType="local:ItemModel"><TextBlock Text="{x:Bind Absent}"/></DataTemplate>"#,
        "Absent",
        "unknown member",
    );
}

struct Strict;
impl uno_binding::ValueConverter for Strict {
    fn convert(
        &self,
        value: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        parameter: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        if *parameter == Value::Str("refuse".into()) {
            return Err("refused".into());
        }
        Ok(Some(value.clone()))
    }
    fn convert_back(
        &self,
        _: &Value,
        _: uno_meta::metadata_api::TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        panic!("no two-way binding uses this converter")
    }
}

/// WR-08 in a DataTemplate.
#[test]
fn a_broken_converter_is_recorded_with_its_key_and_position() {
    use uno_props::diagnostics::{self, DiagnosticKind};
    let _q = queue();
    diagnostics::set_strict(true);
    uno_styling::ResourceDictionary::insert(
        &uno_styling::Application::resources(),
        "Strict".into(),
        Value::Object(uno_binding::ValueConverterObject::wrap(std::rc::Rc::new(
            Strict,
        ))),
    );
    let page = activate_type(generated::converter_template::register()).unwrap();
    let root = DataTemplate::load_content(&host(&page, "Item")).unwrap();
    // The lookup starts at the target, so the page's resources need the live tree.
    page.set_value(
        PropertyIndex(PROP_USERCONTROL_CONTENT),
        Value::Object(root.clone()),
    )
    .unwrap();
    let _window = load(&page);
    assert_eq!(diagnostics::take_records().len(), 0);
    root.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        Value::Object(item("text")),
    )
    .unwrap();
    let source = include_str!("fixtures/xbind_templates/ConverterTemplate.xaml");
    let records: Vec<_> = diagnostics::take_records()
        .iter()
        .map(|r| {
            assert_eq!(r.kind, DiagnosticKind::BindingConvertFailed, "{r}");
            let at = r.position.as_ref().expect("position");
            (r.key_or_path.clone(), at.file.clone(), at.line, at.column)
        })
        .collect();
    // The second, third and fourth TextBlock.
    let expected: Vec<_> = source
        .lines()
        .zip(1..)
        .filter(|(line, _)| line.contains("Converter="))
        .zip(["", "NoSuch", "Brush", "Strict"])
        .skip(1)
        .map(|((line, number), key)| {
            let column = line.find("Converter=").unwrap() as u32 + 1;
            let file = "ConverterTemplate.xaml".to_owned();
            (key.to_owned(), file, number, column)
        })
        .collect();
    assert_eq!(records, expected);
    assert_eq!(text(&root, 0), Value::Str("text".into()));
    assert_eq!(text(&root, 1), Value::Str("fallback".into()));
    assert_eq!(text(&root, 2), Value::Null);
    assert_eq!(text(&root, 3), Value::Str("fallback".into()));
}

const DATA_CONTEXT: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);

/// T-9-65 in a DataTemplate.
#[test]
fn a_value_that_a_target_refuses_is_reported() {
    use uno_props::diagnostics::{self, DiagnosticKind};
    let _q = queue();
    let page = activate_type(generated::refused_template::register()).unwrap();
    let root = DataTemplate::load_content(&host(&page, "Delayed")).unwrap();
    let delay = PropertyIndex(PROP_REPEATBUTTON_DELAY);
    let button = child(&root, 0);
    let model = |wait: i32| {
        let obj = activate("fixtures.DelayModel").unwrap();
        let set = |name, value| {
            obj.set_value(property_by_name(obj.type_index(), name).unwrap(), value)
                .unwrap();
        };
        set("Name", Value::Str(format!("wait {wait}").into()));
        set("Wait", Value::I32(wait));
        obj
    };
    let set_wait = |obj: &Object, wait| {
        let property = property_by_name(obj.type_index(), "Wait").unwrap();
        obj.set_value(property, Value::I32(wait)).unwrap();
    };
    let refused = || -> Vec<String> {
        diagnostics::take_records()
            .iter()
            .map(|r| {
                assert_eq!(r.kind, DiagnosticKind::BindingSetterFailed, "{r}");
                format!("{} at {}", r.key_or_path, r.position.as_ref().unwrap())
            })
            .collect()
    };
    let place = ["Wait at RefusedTemplate.xaml:7:31"];
    assert!(!diagnostics::strict());
    diagnostics::take_records();

    // Refused at the first evaluation. The next binding is evaluated.
    let first = model(-1);
    root.set_value(DATA_CONTEXT, Value::Object(first.clone()))
        .unwrap();
    assert_eq!(button.get_value(delay), button.default_value_for(delay));
    assert_eq!(text(&root, 1), Value::Str("wait -1".into()));
    assert_eq!(refused(), place);
    // Refused after a valid value.
    set_wait(&first, 7);
    set_wait(&first, -1);
    assert_eq!(button.get_value(delay), Value::I32(7));
    assert_eq!(refused(), place);
    set_wait(&first, 9);
    assert_eq!(button.get_value(delay), Value::I32(9));
    // Refused from a new DataContext.
    root.set_value(DATA_CONTEXT, Value::Object(model(-2)))
        .unwrap();
    assert_eq!(button.get_value(delay), Value::I32(9));
    assert_eq!(text(&root, 1), Value::Str("wait -2".into()));
    assert_eq!(refused(), place);
}

/// WR-06 in a DataTemplate: the binding of the old item does not run again.
#[test]
fn a_replaced_item_does_not_write_its_target_again() {
    use std::cell::RefCell;
    thread_local! {
        static NEXT: RefCell<Option<(Object, Object, Object)>> = const { RefCell::new(None) };
    }
    extern "C" fn replace(
        _: *mut std::ffi::c_void,
        _: *const DependencyObject,
        _: *const uno_props::PropertyChange,
    ) {
        if let Some((root, old, new)) = NEXT.take() {
            let name = property_by_name(old.type_index(), "Name").unwrap();
            old.set_value(name, Value::Str("old again".into())).unwrap();
            root.set_value(DATA_CONTEXT, Value::Object(new)).unwrap();
        }
    }
    let _q = queue();
    let page = activate_type(generated::refused_template::register()).unwrap();
    let root = DataTemplate::load_content(&host(&page, "Delayed")).unwrap();
    let old = activate("fixtures.DelayModel").unwrap();
    let new = activate("fixtures.DelayModel").unwrap();
    let name = property_by_name(old.type_index(), "Name").unwrap();
    new.set_value(name, Value::Str("new".into())).unwrap();
    root.set_value(DATA_CONTEXT, Value::Object(old.clone()))
        .unwrap();
    assert_eq!(old.property_changed_callback_count(name), 1);
    child(&root, 1).register_property_changed_callback(
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        replace,
        std::ptr::null_mut(),
    );
    NEXT.set(Some((root.clone(), old.clone(), new)));
    old.set_value(name, Value::Str("old".into())).unwrap();
    assert_eq!(text(&root, 1), Value::Str("new".into()));
    assert_eq!(old.property_changed_callback_count(name), 0);
}

/// As `an_edit_is_written_when_the_root_visual_is_removed` in xbind.rs, in a DataTemplate.
#[test]
fn an_edit_in_a_template_is_written_when_its_page_leaves() {
    use uno_element::{FocusState, UIElement, text_editing::TextBox};
    let q = queue();
    let page = activate_type(generated::edit_template::register()).unwrap();
    let control = host(&page, "Host");
    let model = |text: &str| {
        let obj = activate("fixtures.DelayModel").unwrap();
        let name = property_by_name(obj.type_index(), "Name").unwrap();
        obj.set_value(name, Value::Str(text.into())).unwrap();
        obj
    };
    let name = |obj: &Object| obj.get_value(property_by_name(obj.type_index(), "Name").unwrap());
    let str = |text: &str| Value::Str(text.into());
    let (old, new) = (model("old"), model("new"));
    ContentControl::set_content(&control, Value::Object(old.clone())).unwrap();
    let window = load(&page);
    q.pump(0).unwrap();
    let editor = ContentControl::content_template_root(&control).unwrap();
    let edit = |text: &str| {
        assert!(UIElement::focus(&editor, FocusState::Programmatic));
        q.pump(0).unwrap();
        TextBox::set_text(&editor, text).unwrap();
    };
    edit("typed");
    assert_eq!(name(&old), str("old"));
    window.set_root_visual(None).unwrap();
    assert_eq!(name(&old), str("typed"));

    window.set_root_visual(Some(page.clone())).unwrap();
    uno_element::update_layout(&window).unwrap();
    q.pump(0).unwrap();
    // The TextBox has the focus already when the binding of the new item is made.
    edit("dropped");
    ContentControl::set_content(&control, Value::Object(new.clone())).unwrap();
    q.pump(0).unwrap();
    assert_eq!(TextBox::text(&editor), "new");
    TextBox::set_text(&editor, "second").unwrap();
    window.set_root_visual(None).unwrap();
    q.pump(0).unwrap();
    assert_eq!(name(&new), str("second"));
    assert_eq!(name(&old), str("typed"));
}
