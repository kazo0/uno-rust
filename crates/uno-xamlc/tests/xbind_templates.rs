//! DataTemplate binding through both the DataContext and phasing host contracts.
#[path = "generated/xbind_templates/mod.rs"]
mod generated;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    ContentControl, ContentRoot, DataTemplate, FrameworkElement, TextBlock, activate, activate_type,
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
