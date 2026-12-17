//! Data templates realising items and content (TMPL-05): the minimal non-virtualizing
//! `ItemsControl`, `DataTemplateSelector`, the implicit `DataTemplateKey` fallback, the
//! `ContentPresenter` content-template order, `ItemsPanel`, `ItemContainerStyle` and
//! `GroupStyle` storage.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ItemsControl_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DataTemplateSelector_Partial.cpp
//!
//! Ported upstream rows keep their Uno names (snake_case). Uno's `ItemsSource = new[] {..}`
//! arrays become `ItemCollection` sources (the value system's observable collection), XAML
//! templates become code recipes, and Uno's internal `ItemsPanelRoot` setter becomes a measure
//! pass that realises the default presenter's panel.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_binding::{BindableObject, ExternalObjectReference, PropertyChangeFn, SourceError};
use uno_element::{
    Border, ContentPresenter, DataTemplate, ItemCollection, ItemsControl, ItemsPresenter, Panel,
    TemplateContext, TemplateFactory, TextBlock, UIElementCollection,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_TEXTBLOCK_TEXT;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

fn window() -> SizeF {
    SizeF {
        width: 400.0,
        height: 300.0,
    }
}

fn text(value: &str) -> Value {
    Value::Str(Rc::from(value))
}

/// A view-model with fixed fields (Uno's anonymous/POCO test items).
struct Model {
    fields: RefCell<BTreeMap<&'static str, Value>>,
}

impl Model {
    fn value(fields: &[(&'static str, Value)]) -> Value {
        Value::Object(ExternalObjectReference::wrap(Rc::new(Model {
            fields: RefCell::new(fields.iter().cloned().collect()),
        })))
    }
}

impl BindableObject for Model {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok(self.fields.borrow().get(name).cloned())
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

fn named(name: &str) -> Value {
    Model::value(&[("Name", text(name))])
}

/// A source collection holding `items`.
fn source(items: &[Value]) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for item in items {
        ItemCollection::append(&collection, item.clone());
    }
    collection
}

thread_local! {
    static TEMPLATE_COUNT: Cell<u32> = const { Cell::new(0) };
}

fn template_count() -> u32 {
    TEMPLATE_COUNT.with(Cell::get)
}

/// `<DataTemplate><Border><TextBlock Text="{Binding Name}"/></Border></DataTemplate>`.
fn name_card(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    TEMPLATE_COUNT.with(|count| count.set(count.get() + 1));
    let text_block = TextBlock::create();
    uno_binding::set_binding(
        &text_block,
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        &uno_binding::Binding::with_path("Name"),
    );
    let border = Border::create();
    Border::set_child(&border, Some(&text_block)).expect("Border.Child");
    border
}

/// The TextBlock inside a `name_card` realised in `container`.
fn card_text(container: &DependencyObject) -> Value {
    let border = ContentPresenter::child(container).expect("realised template root");
    let text_block = Border::child(&border).expect("TextBlock");
    TextBlock::text(&text_block)
}

fn panel_of(control: &DependencyObject) -> Strong<DependencyObject> {
    ItemsControl::items_panel_root(control).expect("items panel realised")
}

fn children_of(panel: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let children = Panel::children(panel).expect("panel children");
    (0..UIElementCollection::size(&children))
        .filter_map(|index| match UIElementCollection::get_at(&children, index) {
            Ok(Value::Object(child)) => Some(child),
            _ => None,
        })
        .collect()
}

/// Tracer (TMPL-05): an ItemsControl realises bound items through an ItemTemplate with a
/// per-item DataContext.
#[test]
fn item_template_realises_each_item_with_its_data_context() {
    let root = TestRoot::new(window(), 1.0);
    let items = [named("Ada"), named("Grace"), named("Edsger")];
    let control = ItemsControl::create();
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(name_card))))
        .expect("ItemTemplate");
    ItemsControl::set_items_source(&control, Value::Object(source(&items))).expect("ItemsSource");
    root.set_content(&control);
    root.layout().expect("layout");

    let panel = panel_of(&control);
    let containers = children_of(&panel);
    assert_eq!(containers.len(), 3, "one container per item");
    for (container, (item, name)) in containers
        .iter()
        .zip(items.iter().zip(["Ada", "Grace", "Edsger"]))
    {
        assert_eq!(ContentPresenter::content(container), *item);
        assert_eq!(
            container.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT)),
            *item,
            "the container's DataContext is its item"
        );
        assert_eq!(card_text(container), text(name));
    }
    assert!(
        ItemsControl::items_presenter(&control).is_some_and(|presenter| ItemsPresenter::items_panel(&presenter)
            .is_some_and(|p| p.ptr_eq(&panel))),
        "the default ItemsPresenter hosts the panel"
    );
}

#[test]
fn items_source_add_creates_one_container_and_keeps_the_others() {
    let root = TestRoot::new(window(), 1.0);
    let items = [named("Ada"), named("Grace"), named("Edsger")];
    let source = source(&items);
    let control = ItemsControl::create();
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(name_card))))
        .expect("ItemTemplate");
    ItemsControl::set_items_source(&control, Value::Object(source.clone())).expect("ItemsSource");
    root.set_content(&control);
    root.layout().expect("layout");
    let before = children_of(&panel_of(&control));
    let roots: Vec<_> = before
        .iter()
        .map(|container| ContentPresenter::child(container).expect("root"))
        .collect();
    let count = template_count();

    ItemCollection::append(&source, named("Barbara"));
    root.layout().expect("layout");

    let after = children_of(&panel_of(&control));
    assert_eq!(after.len(), 4);
    assert_eq!(template_count(), count + 1, "only the new item realises its template");
    for ((old, new), root) in before.iter().zip(&after).zip(&roots) {
        assert!(old.ptr_eq(new), "existing containers are kept");
        assert!(ContentPresenter::child(new).is_some_and(|r| r.ptr_eq(root)));
    }
    assert_eq!(card_text(&after[3]), text("Barbara"));
    assert_eq!(ItemCollection::size(&ItemsControl::items(&control)), 4, "Items mirrors the source");
}
